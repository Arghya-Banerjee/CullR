//! Namespace-resolved XML with byte spans for lossless rewriting.

use std::{collections::BTreeMap, ops::Range};

use quick_xml::{escape::unescape, events::Event, name::ResolveResult, reader::NsReader};

use crate::{Result, error::malformed};

pub(crate) const RDF: &str = "http://www.w3.org/1999/02/22-rdf-syntax-ns#";
pub(crate) const DC: &str = "http://purl.org/dc/elements/1.1/";
pub(crate) const XMP: &str = "http://ns.adobe.com/xap/1.0/";
pub(crate) const CULLR: &str = "http://cullr.local/ns/1.0/";
pub(crate) const LR: &str = "http://ns.adobe.com/lightroom/1.0/";
pub(crate) const XML: &str = "http://www.w3.org/XML/1998/namespace";

#[derive(Debug)]
pub(crate) struct Attribute {
    pub(crate) namespace: String,
    pub(crate) name: String,
    pub(crate) value: String,
    pub(crate) span: Range<usize>,
}

#[derive(Debug)]
pub(crate) struct Node {
    pub(crate) namespace: String,
    pub(crate) name: String,
    pub(crate) span: Range<usize>,
    pub(crate) head_insert: usize,
    pub(crate) close: usize,
    pub(crate) empty: bool,
    pub(crate) attributes: Vec<Attribute>,
    pub(crate) children: Vec<usize>,
    pub(crate) text: String,
    parent: Option<usize>,
}

impl Node {
    pub(crate) fn named(&self, uri: &str, local: &str) -> bool {
        self.namespace == uri && local_name(&self.name) == local
    }

    pub(crate) fn attribute(&self, uri: &str, local: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|attr| attr.namespace == uri && local_name(&attr.name) == local)
            .map(|attr| attr.value.as_str())
    }
}

#[derive(Debug)]
pub(crate) struct Document<'a> {
    pub(crate) source: &'a str,
    pub(crate) nodes: Vec<Node>,
}

impl<'a> Document<'a> {
    pub(crate) fn read(bytes: &'a [u8]) -> Result<Self> {
        let bytes = bytes.strip_prefix(&[0xef, 0xbb, 0xbf]).unwrap_or(bytes);
        let source =
            std::str::from_utf8(bytes).map_err(|error| malformed(error.valid_up_to(), &error))?;
        let mut reader = NsReader::from_reader(bytes);
        reader.config_mut().check_comments = true;
        let mut nodes = Vec::<Node>::new();
        let mut stack = Vec::<usize>::new();
        let mut saw_root = false;

        loop {
            let at = reader.buffer_position() as usize;
            let event = reader.read_event().map_err(|error| malformed(at, &error))?;
            let end = reader.buffer_position() as usize;
            match event {
                Event::Start(ref tag) | Event::Empty(ref tag) => {
                    let empty = matches!(event, Event::Empty(_));
                    let parent = stack.last().copied();
                    if parent.is_none() && std::mem::replace(&mut saw_root, true) {
                        return Err(malformed(at, "multiple root elements"));
                    }

                    let qname = tag.name();
                    let name = qname.as_ref();
                    let (resolved, _) = reader.resolver().resolve_element(qname);
                    let namespace = read_namespace(resolved, at)?;
                    let mut cursor = at + 1 + name.len();
                    let mut attributes = Vec::new();
                    for attribute in tag.attributes() {
                        let attribute = attribute.map_err(|error| malformed(cursor, &error))?;
                        let key = attribute.key.as_ref();
                        let value = unescape(attribute.value.as_ref())
                            .map_err(|error| malformed(cursor, &error))?
                            .into_owned();
                        let (resolved, _) = reader.resolver().resolve_attribute(attribute.key);
                        let remaining = &bytes[cursor..end];
                        let leading =
                            &remaining[..remaining.len() - remaining.trim_ascii_start().len()];
                        // An attribute edit must leave the preceding line and its ending intact.
                        let start = leading
                            .iter()
                            .rposition(|&byte| matches!(byte, b'\r' | b'\n'))
                            .map_or(cursor, |line_end| cursor + line_end + 1);
                        cursor += remaining
                            .iter()
                            .position(|&byte| byte == b'=')
                            .ok_or_else(|| malformed(cursor, "missing equals after attribute"))?
                            + 1;
                        cursor += bytes[cursor..end]
                            .iter()
                            .take_while(|byte| byte.is_ascii_whitespace())
                            .count();
                        cursor += attribute.value.len() + 2;
                        if cursor >= end {
                            return Err(malformed(start, "invalid attribute range"));
                        }
                        let namespace = if key == "xmlns" || key.starts_with("xmlns:") {
                            String::new()
                        } else {
                            read_namespace(resolved, start)?
                        };
                        attributes.push(Attribute {
                            namespace,
                            name: key.to_owned(),
                            value,
                            span: start..cursor,
                        });
                    }

                    let id = nodes.len();
                    let head_insert = end - if empty { 2 } else { 1 };
                    nodes.push(Node {
                        namespace,
                        name: name.to_owned(),
                        span: at..end,
                        head_insert,
                        close: head_insert,
                        empty,
                        attributes,
                        children: Vec::new(),
                        text: String::new(),
                        parent,
                    });
                    if let Some(parent) = parent {
                        nodes[parent].children.push(id);
                    }
                    if !empty {
                        stack.push(id);
                    }
                }
                Event::End(_) => {
                    let id = stack
                        .pop()
                        .ok_or_else(|| malformed(at, "unexpected closing tag"))?;
                    nodes[id].close = at;
                    nodes[id].span.end = end;
                }
                Event::Text(_) | Event::GeneralRef(_) => {
                    let raw = &source[at..end];
                    if let Some(&id) = stack.last() {
                        let value = unescape(raw).map_err(|error| malformed(at, &error))?;
                        nodes[id].text.push_str(&value);
                    } else if !raw.trim().is_empty() {
                        return Err(malformed(at, "text outside the root element"));
                    }
                }
                Event::CData(data) => {
                    let id = stack
                        .last()
                        .copied()
                        .ok_or_else(|| malformed(at, "CDATA outside the root element"))?;
                    nodes[id].text.push_str(&data);
                }
                Event::Eof => {
                    if !saw_root || !stack.is_empty() {
                        return Err(malformed(at, "incomplete XML document"));
                    }
                    return Ok(Self { source, nodes });
                }
                _ => {}
            }
        }
    }

    pub(crate) fn descriptions(&self) -> impl Iterator<Item = usize> + '_ {
        self.nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| {
                node.named(RDF, "Description")
                    && node
                        .parent
                        .is_some_and(|id| self.nodes[id].named(RDF, "RDF"))
            })
            .map(|(id, _)| id)
    }

    pub(crate) fn bindings(&self, mut id: usize) -> BTreeMap<String, String> {
        let mut bindings = BTreeMap::new();
        loop {
            let node = &self.nodes[id];
            for attr in &node.attributes {
                if let Some(prefix) = attr.name.strip_prefix("xmlns:") {
                    bindings
                        .entry(prefix.to_owned())
                        .or_insert_with(|| attr.value.clone());
                }
            }
            let Some(parent) = node.parent else {
                return bindings;
            };
            id = parent;
        }
    }

    pub(crate) fn list(&self, node: &Node) -> Option<&Node> {
        node.children
            .iter()
            .map(|&id| &self.nodes[id])
            .find(|child| {
                child.namespace == RDF && matches!(local_name(&child.name), "Alt" | "Bag" | "Seq")
            })
    }
}

pub(crate) fn local_name(name: &str) -> &str {
    name.rsplit_once(':').map_or(name, |(_, local)| local)
}

fn read_namespace(resolved: ResolveResult<'_>, at: usize) -> Result<String> {
    match resolved {
        ResolveResult::Bound(uri) => Ok(uri.as_ref().to_owned()),
        ResolveResult::Unbound => Ok(String::new()),
        ResolveResult::Unknown(prefix) => Err(malformed(at, &format!("unbound prefix {prefix}"))),
    }
}
