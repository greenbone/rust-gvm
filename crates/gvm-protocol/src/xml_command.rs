// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Greenbone AG

//! GMP XML command builder.
//!
//! Mirrors python-gvm's `XmlCommand` class for constructing GMP XML requests.

use std::collections::BTreeMap;

use crate::request::Request;
use crate::xml_name::is_xml_name;
use crate::ProtocolError;

/// A builder for GMP XML commands.
///
/// Element names and attribute keys are checked at serialization, including
/// those on nested elements. Use [`Self::try_to_bytes`] for caller-supplied names:
/// the legacy [`Request::to_bytes`] method panics if a name is invalid.
/// XML namespace bindings are not checked.
///
///
/// # Example
/// ```ignore
/// use gvm_protocol::{XmlCommand, Request};
///
/// let cmd = XmlCommand::new("get_tasks")
///     .attribute("usage_type", "scan")
///     .attribute("details", "1");
/// assert_eq!(
///     String::from_utf8(cmd.to_bytes()).unwrap(),
///     r#"<get_tasks details="1" usage_type="scan"/>"#
/// );
/// ```
#[derive(Debug, Clone)]
pub struct XmlCommand {
    name: String,
    attributes: BTreeMap<String, String>,
    children: Vec<XmlElement>,
}

/// A child element within an XML command.
#[derive(Debug, Clone)]
pub struct XmlElement {
    name: String,
    attributes: BTreeMap<String, String>,
    text: Option<String>,
    children: Vec<XmlElement>,
}

impl XmlCommand {
    /// Create a new XML command with the given element name.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            attributes: BTreeMap::new(),
            children: Vec::new(),
        }
    }

    /// Set an attribute on the command element.
    #[must_use]
    pub fn attribute(mut self, key: &str, value: &str) -> Self {
        self.attributes.insert(key.to_string(), value.to_string());
        self
    }

    /// Set an attribute on the command element (mutable reference version).
    pub fn set_attribute(&mut self, key: &str, value: &str) -> &mut Self {
        self.attributes.insert(key.to_string(), value.to_string());
        self
    }

    /// Add a child element with text content.
    #[must_use]
    pub fn child_with_text(mut self, name: &str, text: &str) -> Self {
        self.children.push(XmlElement {
            name: name.to_string(),
            attributes: BTreeMap::new(),
            text: Some(text.to_string()),
            children: Vec::new(),
        });
        self
    }

    /// Add a child element with text content (mutable reference version).
    pub fn add_element_with_text(&mut self, name: &str, text: &str) -> &mut Self {
        self.children.push(XmlElement {
            name: name.to_string(),
            attributes: BTreeMap::new(),
            text: Some(text.to_string()),
            children: Vec::new(),
        });
        self
    }

    /// Add a child element with an attribute (e.g., `<target id="123"/>`).
    #[must_use]
    pub fn child_with_attr(mut self, name: &str, attr_key: &str, attr_val: &str) -> Self {
        let mut attrs = BTreeMap::new();
        attrs.insert(attr_key.to_string(), attr_val.to_string());
        self.children.push(XmlElement {
            name: name.to_string(),
            attributes: attrs,
            text: None,
            children: Vec::new(),
        });
        self
    }

    /// Add a child element and return a mutable reference to it for further building.
    ///
    /// # Panics
    /// Panics if the just-pushed child cannot be retrieved, which would indicate
    /// internal vector corruption.
    pub fn add_element(&mut self, name: &str) -> &mut XmlElement {
        self.children.push(XmlElement {
            name: name.to_string(),
            attributes: BTreeMap::new(),
            text: None,
            children: Vec::new(),
        });
        self.children.last_mut().expect("just pushed")
    }

    /// Add GMP filter attributes.
    pub fn add_filter(
        &mut self,
        filter_string: Option<&str>,
        filter_id: Option<&str>,
    ) -> &mut Self {
        if let Some(f) = filter_string {
            self.attributes.insert("filter".to_string(), f.to_string());
        }
        if let Some(id) = filter_id {
            self.attributes
                .insert("filt_id".to_string(), id.to_string());
        }
        self
    }

    /// Get the command name.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Check if the command has any children.
    #[must_use]
    pub fn has_children(&self) -> bool {
        !self.children.is_empty()
    }

    /// Serialize this command after validating all element names and attribute keys.
    ///
    /// # Errors
    /// Returns [`ProtocolError::InvalidState`] if a structural name is not an
    /// XML 1.0 Name. No bytes are produced in that case.
    pub fn try_to_bytes(&self) -> Result<Vec<u8>, ProtocolError> {
        validate_names(&self.name, &self.attributes)?;
        for child in &self.children {
            child.validate_names()?;
        }

        let mut buf = String::with_capacity(256);
        buf.push('<');
        buf.push_str(&self.name);
        for (k, v) in &self.attributes {
            buf.push(' ');
            buf.push_str(k);
            buf.push_str("=\"");
            xml_escape_into(&mut buf, v, XmlValueContext::Attribute);
            buf.push('"');
        }
        if self.children.is_empty() {
            buf.push_str("/>");
        } else {
            buf.push('>');
            for child in &self.children {
                child.write_to(&mut buf);
            }
            buf.push_str("</");
            buf.push_str(&self.name);
            buf.push('>');
        }
        Ok(buf.into_bytes())
    }
}

impl XmlElement {
    /// Set an attribute on this element.
    pub fn set_attribute(&mut self, key: &str, value: &str) -> &mut Self {
        self.attributes.insert(key.to_string(), value.to_string());
        self
    }

    /// Set the text content of this element.
    pub fn set_text(&mut self, text: &str) -> &mut Self {
        self.text = Some(text.to_string());
        self
    }

    /// Add a child element and return a mutable reference to it.
    ///
    /// # Panics
    /// Panics if the just-pushed child cannot be retrieved, which would indicate
    /// internal vector corruption.
    pub fn add_child(&mut self, name: &str) -> &mut XmlElement {
        self.children.push(XmlElement {
            name: name.to_string(),
            attributes: BTreeMap::new(),
            text: None,
            children: Vec::new(),
        });
        self.children.last_mut().expect("just pushed")
    }

    /// Add a child element with text content.
    pub fn add_child_with_text(&mut self, name: &str, text: &str) -> &mut Self {
        self.children.push(XmlElement {
            name: name.to_string(),
            attributes: BTreeMap::new(),
            text: Some(text.to_string()),
            children: Vec::new(),
        });
        self
    }

    fn validate_names(&self) -> Result<(), ProtocolError> {
        validate_names(&self.name, &self.attributes)?;
        for child in &self.children {
            child.validate_names()?;
        }
        Ok(())
    }

    fn write_to(&self, buf: &mut String) {
        buf.push('<');
        buf.push_str(&self.name);
        for (k, v) in &self.attributes {
            buf.push(' ');
            buf.push_str(k);
            buf.push_str("=\"");
            xml_escape_into(buf, v, XmlValueContext::Attribute);
            buf.push('"');
        }
        if self.text.is_none() && self.children.is_empty() {
            buf.push_str("/>");
        } else {
            buf.push('>');
            if let Some(ref t) = self.text {
                xml_escape_into(buf, t, XmlValueContext::Text);
            }
            for child in &self.children {
                child.write_to(buf);
            }
            buf.push_str("</");
            buf.push_str(&self.name);
            buf.push('>');
        }
    }
}

impl Request for XmlCommand {
    fn to_bytes(&self) -> Vec<u8> {
        self.try_to_bytes().expect("invalid XML command structure")
    }

    fn try_to_bytes(&self) -> Result<Vec<u8>, ProtocolError> {
        Self::try_to_bytes(self)
    }
}

fn validate_names(name: &str, attributes: &BTreeMap<String, String>) -> Result<(), ProtocolError> {
    if !is_xml_name(name) {
        return Err(ProtocolError::InvalidState(
            "invalid XML element name".into(),
        ));
    }
    if attributes.keys().any(|key| !is_xml_name(key)) {
        return Err(ProtocolError::InvalidState(
            "invalid XML attribute key".into(),
        ));
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum XmlValueContext {
    Text,
    Attribute,
}

/// XML-escape a string without losing whitespace during XML 1.0 normalization.
fn xml_escape_into(buf: &mut String, s: &str, context: XmlValueContext) {
    for c in s.chars() {
        match c {
            '&' => buf.push_str("&amp;"),
            '<' => buf.push_str("&lt;"),
            '>' => buf.push_str("&gt;"),
            '"' => buf.push_str("&quot;"),
            '\'' => buf.push_str("&apos;"),
            '\r' => buf.push_str("&#13;"),
            '\n' if matches!(context, XmlValueContext::Attribute) => buf.push_str("&#10;"),
            '\t' if matches!(context, XmlValueContext::Attribute) => buf.push_str("&#9;"),
            _ => buf.push(c),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;
    use quick_xml::{events::Event, Reader, XmlVersion};

    use crate::{resolve_xml_reference, StreamingXmlEvent, StreamingXmlReader};

    // CMD-001
    #[test]
    fn test_simple_command() {
        let cmd = XmlCommand::new("get_version");
        assert_eq!(
            String::from_utf8(cmd.to_bytes()).expect("valid utf8"),
            "<get_version/>"
        );
    }

    // CMD-002
    #[test]
    fn test_command_with_attribute() {
        let cmd = XmlCommand::new("get_tasks").attribute("task_id", "a1");
        assert_eq!(
            String::from_utf8(cmd.to_bytes()).expect("valid utf8"),
            r#"<get_tasks task_id="a1"/>"#
        );
    }

    // CMD-003
    #[test]
    fn test_command_with_child_text() {
        let cmd = XmlCommand::new("create_task").child_with_text("name", "foo");
        assert_eq!(
            String::from_utf8(cmd.to_bytes()).expect("valid utf8"),
            "<create_task><name>foo</name></create_task>"
        );
    }

    // CMD-004
    #[test]
    fn test_command_with_attr_child() {
        let cmd = XmlCommand::new("create_task").child_with_attr("target", "id", "0");
        assert_eq!(
            String::from_utf8(cmd.to_bytes()).expect("valid utf8"),
            r#"<create_task><target id="0"/></create_task>"#
        );
    }

    // CMD-010
    #[test]
    fn test_special_chars_escaped() {
        let cmd = XmlCommand::new("create_task").child_with_text("name", "a<b>&c\"d");
        let xml = String::from_utf8(cmd.to_bytes()).expect("valid utf8");
        assert!(xml.contains("a&lt;b&gt;&amp;c&quot;d"));
    }

    #[test]
    fn xml_whitespace_round_trips_in_text_and_attributes() {
        let value = "a\rb\r\nc\nd\te";
        let mut cmd = XmlCommand::new("root").attribute("value", value);
        cmd.add_element("child")
            .set_attribute("value", value)
            .set_text(value);

        let xml = String::from_utf8(cmd.to_bytes()).expect("valid utf8");
        assert_eq!(
            xml,
            "<root value=\"a&#13;b&#13;&#10;c&#10;d&#9;e\">\
             <child value=\"a&#13;b&#13;&#10;c&#10;d&#9;e\">a&#13;b&#13;\nc\nd\te</child></root>"
        );

        let mut reader = Reader::from_str(&xml);
        for expected_name in ["root", "child"] {
            let Event::Start(element) = reader.read_event().unwrap() else {
                panic!("expected opening element");
            };
            assert_eq!(element.name().as_ref(), expected_name);
            let attribute = element.try_get_attribute("value").unwrap().unwrap();
            assert_eq!(
                attribute.normalized_value(XmlVersion::Implicit1_0).unwrap(),
                value
            );
        }

        let mut parsed_text = String::new();
        loop {
            match reader.read_event().unwrap() {
                Event::Text(text) => parsed_text.push_str(&text.xml10_content()),
                Event::GeneralRef(reference) => {
                    parsed_text.push_str(&resolve_xml_reference(reference.as_ref()).unwrap());
                }
                Event::End(element) if element.name().as_ref() == "child" => break,
                _ => panic!("expected child text or closing tag"),
            }
        }
        assert_eq!(parsed_text, value);
    }

    // CMD-011
    #[test]
    fn test_utf8_preserved() {
        let cmd = XmlCommand::new("create_task").child_with_text("name", "Tëst Tàsk");
        let xml = String::from_utf8(cmd.to_bytes()).expect("valid utf8");
        assert!(xml.contains("Tëst Tàsk"));
    }

    // CMD-007
    #[test]
    fn test_filter_string() {
        let mut cmd = XmlCommand::new("get_tasks");
        cmd.add_filter(Some("name=foo"), None);
        let xml = String::from_utf8(cmd.to_bytes()).expect("valid utf8");
        assert!(xml.contains(r#"filter="name=foo""#));
    }

    // CMD-008
    #[test]
    fn test_filter_id() {
        let mut cmd = XmlCommand::new("get_tasks");
        cmd.add_filter(None, Some("f1"));
        let xml = String::from_utf8(cmd.to_bytes()).expect("valid utf8");
        assert!(xml.contains(r#"filt_id="f1""#));
    }

    #[test]
    fn test_set_attribute_mutable() {
        let mut cmd = XmlCommand::new("get_tasks");
        cmd.set_attribute("details", "1");
        let xml = String::from_utf8(cmd.to_bytes()).expect("valid utf8");
        assert!(xml.contains("details=\"1\""));
    }

    #[test]
    fn test_child_with_attr() {
        let cmd = XmlCommand::new("create_task").child_with_attr("target", "id", "abc-123");
        let xml = String::from_utf8(cmd.to_bytes()).expect("valid utf8");
        assert!(xml.contains("<target id=\"abc-123\"/>"));
    }

    #[test]
    fn test_add_element_with_text() {
        let mut cmd = XmlCommand::new("create_task");
        cmd.add_element_with_text("name", "My Task");
        cmd.add_element_with_text("comment", "A comment");
        let xml = String::from_utf8(cmd.to_bytes()).expect("valid utf8");
        assert!(xml.contains("<name>My Task</name>"));
        assert!(xml.contains("<comment>A comment</comment>"));
    }

    #[test]
    fn test_add_filter_with_filter_id() {
        let mut cmd = XmlCommand::new("get_tasks");
        cmd.add_filter(None, Some("filter-uuid-123"));
        let xml = String::from_utf8(cmd.to_bytes()).expect("valid utf8");
        assert!(xml.contains("filt_id=\"filter-uuid-123\""));
    }

    #[test]
    fn test_add_filter_with_both() {
        let mut cmd = XmlCommand::new("get_tasks");
        cmd.add_filter(Some("name=foo"), Some("filter-uuid"));
        let xml = String::from_utf8(cmd.to_bytes()).expect("valid utf8");
        assert!(xml.contains("filter=\"name=foo\""));
        assert!(xml.contains("filt_id=\"filter-uuid\""));
    }

    #[test]
    fn test_add_filter_with_neither() {
        let mut cmd = XmlCommand::new("get_tasks");
        cmd.add_filter(None, None);
        let xml = String::from_utf8(cmd.to_bytes()).expect("valid utf8");
        assert!(!xml.contains("filter="));
        assert!(!xml.contains("filt_id="));
    }

    #[test]
    fn test_name() {
        let cmd = XmlCommand::new("get_version");
        assert_eq!(cmd.name(), "get_version");
    }

    #[test]
    fn test_has_children() {
        let cmd = XmlCommand::new("get_version");
        assert!(!cmd.has_children());

        let cmd_with = XmlCommand::new("create_task").child_with_text("name", "T");
        assert!(cmd_with.has_children());
    }

    #[test]
    fn test_element_set_attribute() {
        let mut cmd = XmlCommand::new("create_task");
        let elem = cmd.add_element("target");
        elem.set_attribute("id", "target-123");
        let xml = String::from_utf8(cmd.to_bytes()).expect("valid utf8");
        assert!(xml.contains("<target id=\"target-123\""));
    }

    #[test]
    fn test_element_set_text() {
        let mut cmd = XmlCommand::new("create_task");
        let elem = cmd.add_element("name");
        elem.set_text("Dynamic Name");
        let xml = String::from_utf8(cmd.to_bytes()).expect("valid utf8");
        assert!(xml.contains("<name>Dynamic Name</name>"));
    }

    #[test]
    fn test_element_add_child() {
        let mut cmd = XmlCommand::new("create_task");
        let elem = cmd.add_element("preferences");
        let child = elem.add_child("preference");
        child.set_text("value1");
        let xml = String::from_utf8(cmd.to_bytes()).expect("valid utf8");
        assert!(xml.contains("<preferences><preference>value1</preference></preferences>"));
    }

    #[test]
    fn test_element_add_child_with_text() {
        let mut cmd = XmlCommand::new("create_task");
        let elem = cmd.add_element("preferences");
        elem.add_child_with_text("pref1", "val1");
        elem.add_child_with_text("pref2", "val2");
        let xml = String::from_utf8(cmd.to_bytes()).expect("valid utf8");
        assert!(xml.contains("<pref1>val1</pref1>"));
        assert!(xml.contains("<pref2>val2</pref2>"));
    }

    #[test]
    fn invalid_names_are_rejected_at_every_structural_level() {
        for name in ["", "two words", "quote\"here", "1item", "\u{b7}name"] {
            let bad_root = XmlCommand::new(name);
            let bad_root_key = XmlCommand::new("root").attribute(name, "value");
            let bad_child = XmlCommand::new("root").child_with_text(name, "value");
            let mut bad_child_key = XmlCommand::new("root");
            bad_child_key
                .add_element("child")
                .add_child("nested")
                .set_attribute(name, "value");
            let mut bad_nested_child = XmlCommand::new("root");
            bad_nested_child
                .add_element("child")
                .add_child_with_text(name, "value");

            for command in [
                bad_root,
                bad_root_key,
                bad_child,
                bad_child_key,
                bad_nested_child,
            ] {
                assert!(matches!(
                    command.try_to_bytes(),
                    Err(ProtocolError::InvalidState(_))
                ));
            }
        }
    }

    #[test]
    #[should_panic(expected = "invalid XML command structure")]
    fn legacy_to_bytes_rejects_invalid_structure() {
        XmlCommand::new("two words").to_bytes();
    }

    #[test]
    fn valid_xml_names_keep_their_original_spelling() {
        let cmd = XmlCommand::new("p:_root1")
            .attribute("xmlns:p", "urn:example")
            .child_with_attr("café.測試-2", "p:a\u{0301}\u{b7}b", "value");
        assert_eq!(
            cmd.try_to_bytes().unwrap(),
            "<p:_root1 xmlns:p=\"urn:example\"><café.測試-2 p:a\u{0301}\u{b7}b=\"value\"/></p:_root1>"
                .as_bytes()
        );
    }

    proptest! {
        #[test]
        fn accepted_names_round_trip_as_structure(
            (name, known_valid) in prop_oneof![
                any::<String>().prop_map(|name| (name, false)),
                "[A-Za-z_é測𐀀][A-Za-z_é測𐀀0-9.·-]{0,20}"
                    .prop_map(|name| (name, true)),
            ],
        ) {
            let cmd = XmlCommand::new(&name)
                .attribute(&name, "root value")
                .child_with_attr(&name, &name, "child value");
            let result = cmd.try_to_bytes();
            prop_assert!(!known_valid || result.is_ok());
            if let Ok(bytes) = result {
                let mut reader = StreamingXmlReader::new();
                let (consumed, events) = reader.feed_frame_events(&bytes).unwrap();
                prop_assert_eq!(consumed, bytes.len());
                prop_assert!(reader.is_complete());

                let [
                    StreamingXmlEvent::Start { element: root, depth: 1 },
                    StreamingXmlEvent::Empty { element: child, depth: 2 },
                    StreamingXmlEvent::End { name: end_name, depth: 1 },
                ] = events.as_slice() else {
                    return Err(TestCaseError::fail("expected exactly one root and child"));
                };
                prop_assert_eq!(&root.name, &name);
                prop_assert_eq!(&child.name, &name);
                prop_assert_eq!(end_name, &name);
                prop_assert_eq!(&root.attributes, &[(name.clone(), "root value".into())]);
                prop_assert_eq!(&child.attributes, &[(name, "child value".into())]);
            }
        }


        #[test]
        fn xml_escape_output_stays_parseable(input in any::<String>()) {
            let xml = String::from_utf8(
                XmlCommand::new("root")
                    .child_with_text("value", &input)
                    .to_bytes(),
            )
            .expect("valid utf8");

            let mut reader = Reader::from_str(&xml);
            let mut saw_root = false;

            loop {
                match reader.read_event() {
                    Ok(Event::Start(_)) => saw_root = true,
                    Ok(Event::Eof) => break,
                    Ok(_) => {}
                    Err(error) => panic!("escaped XML was not parseable: {error}"),
                }
            }

            prop_assert!(saw_root);
        }
    }
}
