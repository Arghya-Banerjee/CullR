//! Collect editable metadata from RDF descriptions.

use cullr_core::PickStatus;

use crate::document::{CULLR, DC, Document, LR, Node, RDF, XML, XMP, local_name};
use crate::{LangAlt, Result, XmpData};

/// Read managed XMP properties from UTF-8 XML.
pub fn parse_xmp(bytes: &[u8]) -> Result<XmpData> {
    let doc = Document::read(bytes)?;
    let mut data = XmpData::default();
    for id in doc.descriptions() {
        let description = &doc.nodes[id];
        for attr in &description.attributes {
            property(
                &mut data,
                &doc,
                &attr.namespace,
                local_name(&attr.name),
                &attr.value,
                None,
            );
        }
        for &id in &description.children {
            let node = &doc.nodes[id];
            property(
                &mut data,
                &doc,
                &node.namespace,
                local_name(&node.name),
                &node.text,
                doc.list(node),
            );
        }
    }
    Ok(data)
}

fn property(
    data: &mut XmpData,
    doc: &Document<'_>,
    uri: &str,
    name: &str,
    text: &str,
    list: Option<&Node>,
) {
    let items = list
        .into_iter()
        .flat_map(|node| &node.children)
        .map(|&id| &doc.nodes[id])
        .filter(|node| node.named(RDF, "li"));
    match (uri, name) {
        (XMP, "Rating") => data.rating = data.rating.or_else(|| text.trim().parse().ok()),
        (XMP, "Label") => {
            data.label.get_or_insert_with(|| text.to_owned());
        }
        (CULLR, "PickStatus") => {
            data.pick = data.pick.or(match text.trim() {
                "Pick" => Some(PickStatus::Picked),
                "Reject" => Some(PickStatus::Rejected),
                "Unflagged" => Some(PickStatus::Unflagged),
                _ => None,
            });
        }
        (DC, "title") => language(&mut data.title, list.is_some(), items, text),
        (DC, "description") => language(&mut data.description, list.is_some(), items, text),
        (DC, "rights") => language(&mut data.rights, list.is_some(), items, text),
        (DC, "subject") => sequence(&mut data.subject, list.is_some(), items, text),
        (DC, "creator") => sequence(&mut data.creator, list.is_some(), items, text),
        (LR, "hierarchicalSubject") => {
            sequence(&mut data.hierarchical_subject, list.is_some(), items, text);
        }
        _ => {}
    }
}

fn language<'a>(dest: &mut LangAlt, list: bool, items: impl Iterator<Item = &'a Node>, text: &str) {
    if list {
        dest.alternatives.extend(items.map(|item| {
            (
                item.attribute(XML, "lang").unwrap_or_default().to_owned(),
                item.text.clone(),
            )
        }));
    } else {
        dest.alternatives
            .push(("x-default".to_owned(), text.to_owned()));
    }
}

fn sequence<'a>(
    dest: &mut Vec<String>,
    list: bool,
    items: impl Iterator<Item = &'a Node>,
    text: &str,
) {
    if list {
        dest.extend(items.map(|item| item.text.clone()));
    } else if !text.is_empty() {
        dest.push(text.to_owned());
    }
}
