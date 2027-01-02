// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Print Client
// Copyright (C) 2026 Alessandro Ceccarelli

use super::tag::{GroupTag, Operation, VERSION, ValueTag};

/// Builds one IPP request. Attribute names and values are checked against
/// the wire limits (a length is 16 bits) as they are added.
pub struct RequestBuilder {
    bytes: Vec<u8>,
    error: bool,
}

impl RequestBuilder {
    /// A request for `operation` with the mandatory charset and language
    /// already in the operation group.
    pub fn new(operation: Operation, request_id: u32) -> Self {
        let mut bytes = Vec::with_capacity(512);
        bytes.extend_from_slice(&VERSION);
        bytes.extend_from_slice(&operation.0.to_be_bytes());
        bytes.extend_from_slice(&request_id.to_be_bytes());
        let mut builder = Self {
            bytes,
            error: false,
        };
        builder.group(GroupTag::OPERATION);
        builder.text(ValueTag::CHARSET, "attributes-charset", "utf-8");
        builder.text(ValueTag::LANGUAGE, "attributes-natural-language", "en");
        builder
    }

    /// Starts a new attribute group.
    pub fn group(&mut self, tag: GroupTag) -> &mut Self {
        self.bytes.push(tag.0);
        self
    }

    fn attribute(&mut self, tag: ValueTag, name: &str, value: &[u8]) {
        let (Ok(name_length), Ok(value_length)) =
            (u16::try_from(name.len()), u16::try_from(value.len()))
        else {
            self.error = true;
            return;
        };
        self.bytes.push(tag.0);
        self.bytes.extend_from_slice(&name_length.to_be_bytes());
        self.bytes.extend_from_slice(name.as_bytes());
        self.bytes.extend_from_slice(&value_length.to_be_bytes());
        self.bytes.extend_from_slice(value);
    }

    /// A text-like attribute (keyword, name, URI, MIME type...).
    pub fn text(&mut self, tag: ValueTag, name: &str, value: &str) -> &mut Self {
        self.attribute(tag, name, value.as_bytes());
        self
    }

    /// Further values of the attribute just added (an empty name).
    pub fn more_text(&mut self, tag: ValueTag, value: &str) -> &mut Self {
        self.attribute(tag, "", value.as_bytes());
        self
    }

    pub fn integer(&mut self, name: &str, value: i32) -> &mut Self {
        self.attribute(ValueTag::INTEGER, name, &value.to_be_bytes());
        self
    }

    pub fn enumeration(&mut self, name: &str, value: i32) -> &mut Self {
        self.attribute(ValueTag::ENUM, name, &value.to_be_bytes());
        self
    }

    pub fn boolean(&mut self, name: &str, value: bool) -> &mut Self {
        self.attribute(ValueTag::BOOLEAN, name, &[u8::from(value)]);
        self
    }

    /// A range of integers; an empty `name` adds a value to the attribute
    /// just written.
    pub fn range(&mut self, name: &str, lower: i32, upper: i32) -> &mut Self {
        let mut value = [0_u8; 8];
        value[..4].copy_from_slice(&lower.to_be_bytes());
        value[4..].copy_from_slice(&upper.to_be_bytes());
        self.attribute(ValueTag::RANGE, name, &value);
        self
    }

    /// Ends the attributes. `None` when a value did not fit the wire format.
    pub fn finish(mut self, document: &[u8]) -> Option<Vec<u8>> {
        if self.error {
            return None;
        }
        self.bytes.push(GroupTag::END.0);
        self.bytes.extend_from_slice(document);
        Some(self.bytes)
    }
}
