//! Apply selected property changes by copying untouched source byte ranges.

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::ops::Range;

use crate::document::{Attribute, Document, LR, Node, RDF, XML, local_name};
use crate::error::malformed;
use crate::render::{Property, Value, attr_text, element, language_item, properties};
use crate::{Result, XmpPatch};

/// Result of merging a patch into an existing UTF-8 sidecar.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Merged {
    /// Complete result, preserving the bytes outside modified ranges.
    pub bytes: Vec<u8>,
    /// Whether any bytes need to be written.
    pub changed: bool,
}

#[derive(Default)]
struct Changes {
    ranges: Vec<(Range<usize>, String)>,
    attributes: String,
    children: String,
}

impl Changes {
    fn remove(&mut self, span: Range<usize>) {
        self.ranges.push((span, String::new()));
    }

    fn insert(&mut self, at: usize, text: String) {
        self.ranges.push((at..at, text));
    }

    fn render(self, doc: &Document<'_>) -> Result<Vec<u8>> {
        let mut edits = self.ranges;
        edits.sort_by_key(|(range, _)| (range.start, range.end));
        let mut result = Vec::with_capacity(doc.source.len());
        let mut offset = 0;
        for (range, replacement) in edits {
            if range.start < offset {
                return Err(malformed(range.start, "overlapping property edits"));
            }
            result.extend_from_slice(&doc.source.as_bytes()[offset..range.start]);
            result.extend_from_slice(replacement.as_bytes());
            offset = range.end;
        }
        result.extend_from_slice(&doc.source.as_bytes()[offset..]);
        Ok(result)
    }
}

/// Rewrites only managed properties present in the patch.
pub fn merge_into(existing: &[u8], patch: &XmpPatch, _toolkit: &str) -> Result<Merged> {
    if patch.is_empty() {
        return Ok(Merged {
            bytes: existing.to_vec(),
            changed: false,
        });
    }
    let doc = Document::read(existing)?;
    let descriptions: Vec<_> = doc.descriptions().collect();
    let first = *descriptions
        .first()
        .ok_or_else(|| malformed(0, "no rdf description in sidecar"))?;
    let primary = &doc.nodes[first];
    let mut bindings = doc.bindings(first);
    let mut changes = Changes::default();

    for property in properties(patch) {
        rewrite_property(&doc, &descriptions, &property, &mut bindings, &mut changes);
    }
    if let Some(subject) = &patch.subject {
        prune_hierarchies(&doc, &descriptions, subject, &mut changes);
    }

    if !changes.attributes.is_empty() {
        let attrs = std::mem::take(&mut changes.attributes);
        changes.insert(primary.head_insert, attrs);
    }
    if !changes.children.is_empty() {
        let children = std::mem::take(&mut changes.children);
        if primary.empty {
            changes.ranges.push((
                primary.head_insert..primary.span.end,
                format!(">{children}\n  </{}>", primary.name),
            ));
        } else {
            changes.insert(primary.close, format!("{children}\n  "));
        }
    }
    if changes.ranges.is_empty() {
        return Ok(Merged {
            bytes: existing.to_vec(),
            changed: false,
        });
    }
    let bytes = changes.render(&doc)?;
    let changed = bytes != existing;
    Ok(Merged { bytes, changed })
}

fn rewrite_property(
    doc: &Document<'_>,
    descriptions: &[usize],
    property: &Property,
    bindings: &mut BTreeMap<String, String>,
    changes: &mut Changes,
) {
    let PropertyOccurrences { attrs, nodes } = occurrences(doc, descriptions, property);
    match &property.value {
        Value::Attribute(value) => {
            if let Some(value) = value {
                if attrs.len() == 1
                    && nodes.is_empty()
                    && attrs[0].0 == descriptions[0]
                    && attrs[0].1.value == *value
                {
                    return;
                }
                let prefix = prefix(
                    bindings,
                    property.prefix,
                    property.uri,
                    &mut changes.attributes,
                );
                let _ = write!(
                    changes.attributes,
                    " {prefix}:{}=\"{}\"",
                    property.name,
                    attr_text(value)
                );
            }
            for (_, attr) in attrs {
                changes.remove(attr.span.clone());
            }
            for (_, node) in nodes {
                changes.remove(node.span.clone());
            }
        }
        Value::Language(value) => {
            for (_, attr) in attrs {
                changes.remove(attr.span.clone());
            }
            if rewrite_languages(doc, descriptions[0], &nodes, value.as_deref(), changes) {
                add_element(property, bindings, changes);
            }
        }
        Value::Sequence(_, values) => {
            if attrs.is_empty()
                && nodes.len() == 1
                && nodes[0].0 == descriptions[0]
                && doc.list(nodes[0].1).is_some_and(|list| {
                    list.children
                        .iter()
                        .map(|&id| &doc.nodes[id])
                        .filter(|node| node.named(RDF, "li"))
                        .map(|node| node.text.as_str())
                        .eq(values.iter().map(String::as_str))
                })
            {
                return;
            }
            for (_, attr) in attrs {
                changes.remove(attr.span.clone());
            }
            for (_, node) in nodes {
                changes.remove(node.span.clone());
            }
            if !values.is_empty() {
                add_element(property, bindings, changes);
            }
        }
    }
}

struct PropertyOccurrences<'a> {
    attrs: Vec<(usize, &'a Attribute)>,
    nodes: Vec<(usize, &'a Node)>,
}

fn occurrences<'a>(
    doc: &'a Document<'_>,
    descriptions: &[usize],
    property: &Property,
) -> PropertyOccurrences<'a> {
    let mut attrs = Vec::new();
    let mut nodes = Vec::new();
    for &id in descriptions {
        let description = &doc.nodes[id];
        attrs.extend(
            description
                .attributes
                .iter()
                .filter(|attr| {
                    attr.namespace == property.uri && local_name(&attr.name) == property.name
                })
                .map(|attr| (id, attr)),
        );
        nodes.extend(
            description
                .children
                .iter()
                .map(|&child| &doc.nodes[child])
                .filter(|node| node.named(property.uri, property.name))
                .map(|node| (id, node)),
        );
    }
    PropertyOccurrences { attrs, nodes }
}

fn rewrite_languages(
    doc: &Document<'_>,
    first: usize,
    occurrences: &[(usize, &Node)],
    replacement: Option<&str>,
    changes: &mut Changes,
) -> bool {
    let mut remaining = replacement;
    for &(parent, node) in occurrences {
        let Some(list) = doc.list(node).filter(|list| list.named(RDF, "Alt")) else {
            changes.remove(node.span.clone());
            continue;
        };
        let (defaults, retained): (Vec<_>, Vec<_>) = list
            .children
            .iter()
            .map(|&id| &doc.nodes[id])
            .partition(|item| {
                item.named(RDF, "li")
                    && item
                        .attribute(XML, "lang")
                        .is_some_and(|lang| lang.eq_ignore_ascii_case("x-default"))
            });
        let value = if parent == first {
            remaining.take()
        } else {
            None
        };
        if let Some(value) = value {
            if let Some((default, duplicates)) = defaults.split_first() {
                if default.text != value {
                    changes
                        .ranges
                        .push((default.span.clone(), language_item(&default.name, value)));
                }
                for duplicate in duplicates {
                    changes.remove(duplicate.span.clone());
                }
            } else {
                let item_name = list
                    .name
                    .split_once(':')
                    .map_or_else(|| "li".to_owned(), |(prefix, _)| format!("{prefix}:li"));
                let item = language_item(&item_name, value);
                if list.empty {
                    changes.ranges.push((
                        list.head_insert..list.span.end,
                        format!(">{item}</{}>", list.name),
                    ));
                } else {
                    changes.insert(list.close, item);
                }
            }
        } else if !defaults.is_empty() && retained.is_empty() && node.children.len() == 1 {
            changes.remove(node.span.clone());
        } else {
            for default in defaults {
                changes.remove(default.span.clone());
            }
        }
    }
    remaining.is_some()
}

fn add_element(
    property: &Property,
    bindings: &mut BTreeMap<String, String>,
    changes: &mut Changes,
) {
    let dc = prefix(
        bindings,
        property.prefix,
        property.uri,
        &mut changes.attributes,
    );
    let rdf = prefix(bindings, "rdf", RDF, &mut changes.attributes);
    element(
        &mut changes.children,
        &format!("{dc}:{}", property.name),
        &rdf,
        &property.value,
    );
}

fn prefix(
    bindings: &mut BTreeMap<String, String>,
    preferred: &str,
    uri: &str,
    attributes: &mut String,
) -> String {
    if let Some((name, _)) = bindings
        .iter()
        .find(|(_, existing)| existing.as_str() == uri)
    {
        return name.clone();
    }
    let mut name = preferred.to_owned();
    let mut suffix = 0;
    while bindings.contains_key(&name) {
        suffix += 1;
        name = format!("{preferred}{suffix}");
    }
    let _ = write!(attributes, " xmlns:{name}=\"{uri}\"");
    bindings.insert(name.clone(), uri.to_owned());
    name
}

fn prune_hierarchies(
    doc: &Document<'_>,
    descriptions: &[usize],
    subject: &[String],
    changes: &mut Changes,
) {
    let keywords: HashSet<_> = subject
        .iter()
        .map(|keyword| keyword.to_lowercase())
        .collect();
    let keep = |text: &str| {
        let leaf = text.rsplit('|').next().unwrap_or_default();
        keywords.contains(&leaf.to_lowercase())
    };
    for &id in descriptions {
        let description = &doc.nodes[id];
        for attr in &description.attributes {
            if attr.namespace == LR
                && local_name(&attr.name) == "hierarchicalSubject"
                && !keep(&attr.value)
            {
                changes.remove(attr.span.clone());
            }
        }
        for &id in &description.children {
            let node = &doc.nodes[id];
            if !node.named(LR, "hierarchicalSubject") {
                continue;
            }
            if let Some(list) = doc.list(node) {
                for id in &list.children {
                    let item = &doc.nodes[*id];
                    if item.named(RDF, "li") && !keep(&item.text) {
                        changes.remove(item.span.clone());
                    }
                }
            } else if !keep(&node.text) {
                changes.remove(node.span.clone());
            }
        }
    }
}
