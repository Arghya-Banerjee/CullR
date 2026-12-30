//! Deterministic XML for new packets and patched properties.

use std::fmt::Write as _;

use cullr_core::{Label, PickStatus};
use quick_xml::escape::escape;

use crate::XmpPatch;
use crate::document::{CULLR, DC, RDF, XMP};

pub(crate) enum Value {
    Attribute(Option<String>),
    Language(Option<String>),
    Sequence(&'static str, Vec<String>),
}

pub(crate) struct Property {
    pub(crate) uri: &'static str,
    pub(crate) prefix: &'static str,
    pub(crate) name: &'static str,
    pub(crate) value: Value,
}

pub(crate) fn properties(patch: &XmpPatch) -> Vec<Property> {
    let mut properties = Vec::new();
    let mut add = |uri, prefix, name, value| {
        properties.push(Property {
            uri,
            prefix,
            name,
            value,
        });
    };
    if let Some(rating) = patch.rating {
        add(
            XMP,
            "xmp",
            "Rating",
            Value::Attribute(Some(rating.stars().to_string())),
        );
    }
    if let Some(label) = &patch.label {
        let text = match label {
            Label::None => None,
            Label::Color(color) => Some(color.lightroom_name().to_owned()),
            Label::Custom(name) => Some(name.clone()),
        };
        add(XMP, "xmp", "Label", Value::Attribute(text));
    }
    if let Some(pick) = patch.pick {
        let text = match pick {
            PickStatus::Picked => Some("Pick".into()),
            PickStatus::Rejected => Some("Reject".into()),
            PickStatus::Unflagged => None,
        };
        add(CULLR, "cullr", "PickStatus", Value::Attribute(text));
    }
    for (name, text) in [("title", &patch.title), ("description", &patch.description)] {
        if let Some(text) = text {
            add(DC, "dc", name, Value::Language(nonempty(Some(text))));
        }
    }
    if let Some(subject) = &patch.subject {
        add(DC, "dc", "subject", Value::Sequence("Bag", subject.clone()));
    }
    if let Some(creator) = &patch.creator {
        add(
            DC,
            "dc",
            "creator",
            Value::Sequence("Seq", nonempty(creator.as_ref()).into_iter().collect()),
        );
    }
    if let Some(rights) = &patch.rights {
        add(
            DC,
            "dc",
            "rights",
            Value::Language(nonempty(rights.as_ref())),
        );
    }
    properties
}

fn nonempty(value: Option<&String>) -> Option<String> {
    value.filter(|text| !text.is_empty()).cloned()
}

/// Renders a complete XMP packet. The toolkit may be a version or a Cullr toolkit string.
pub fn render_new(patch: &XmpPatch, toolkit: &str) -> String {
    let toolkit = if toolkit.starts_with("Cullr ") {
        toolkit.to_owned()
    } else {
        format!("Cullr {toolkit}")
    };
    let mut output = format!(
        "<x:xmpmeta xmlns:x=\"adobe:ns:meta/\" x:xmptk=\"{}\">\n <rdf:RDF xmlns:rdf=\"{RDF}\">\n  <rdf:Description rdf:about=\"\"\n    xmlns:xmp=\"{XMP}\"\n    xmlns:dc=\"{DC}\"\n    xmlns:crs=\"http://ns.adobe.com/camera-raw-settings/1.0/\"\n    xmlns:cullr=\"{CULLR}\"",
        escape(&toolkit),
    );
    let mut body = String::new();
    for property in properties(patch) {
        let name = format!("{}:{}", property.prefix, property.name);
        match &property.value {
            Value::Attribute(Some(text)) => {
                let _ = write!(output, "\n   {name}=\"{}\"", attr_text(text));
            }
            _ => element(&mut body, &name, "rdf", &property.value),
        }
    }
    output.push('>');
    output.push_str(&body);
    output.push_str("\n  </rdf:Description>\n </rdf:RDF>\n</x:xmpmeta>\n");
    output
}

pub(crate) fn attr_text(text: &str) -> String {
    escape(text)
        .replace('\t', "&#9;")
        .replace('\n', "&#10;")
        .replace('\r', "&#13;")
}

pub(crate) fn language_item(item_name: &str, text: &str) -> String {
    format!(
        "<{item_name} xml:lang=\"x-default\">{}</{item_name}>",
        escape(text)
    )
}

pub(crate) fn element(output: &mut String, name: &str, rdf: &str, value: &Value) {
    match value {
        Value::Language(Some(text)) => {
            let li = language_item(&format!("{rdf}:li"), text);
            let _ = write!(
                output,
                "\n   <{name}>\n    <{rdf}:Alt>\n     {li}\n    </{rdf}:Alt>\n   </{name}>"
            );
        }
        Value::Sequence(list, values) if !values.is_empty() => {
            let _ = write!(output, "\n   <{name}>\n    <{rdf}:{list}>");
            for text in values {
                let _ = write!(output, "\n     <{rdf}:li>{}</{rdf}:li>", escape(text));
            }
            let _ = write!(output, "\n    </{rdf}:{list}>\n   </{name}>");
        }
        _ => {}
    }
}
