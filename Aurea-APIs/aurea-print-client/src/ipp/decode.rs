// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Print Client
// Copyright (C) 2026 Alessandro Ceccarelli

use super::{
    tag::{GroupTag, ValueTag},
    value::{Attribute, Group, Value},
};

/// A decoded IPP response.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Response {
    pub status: u16,
    pub request_id: u32,
    pub groups: Vec<Group>,
}

impl Response {
    /// The groups with the given delimiter tag, in order.
    pub fn groups_of(&self, tag: GroupTag) -> impl Iterator<Item = &Group> {
        self.groups.iter().filter(move |group| group.tag == tag.0)
    }
}

/// Reads bytes without ever going past the end.
struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let end = self.at.checked_add(count)?;
        let slice = self.bytes.get(self.at..end)?;
        self.at = end;
        Some(slice)
    }

    fn byte(&mut self) -> Option<u8> {
        self.take(1).map(|bytes| bytes[0])
    }

    fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|b| u16::from_be_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Option<u32> {
        self.take(4)
            .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }
}

/// The most attributes one response may hold; a real printer list is far
/// below this and a hostile answer cannot make the client allocate forever.
const MAX_ATTRIBUTES: usize = 20_000;

/// Decodes a response body. `None` when it is malformed or truncated.
pub fn parse_response(bytes: &[u8]) -> Option<Response> {
    let mut reader = Reader { bytes, at: 0 };
    reader.take(2)?; // version
    let status = reader.u16()?;
    let request_id = reader.u32()?;
    let mut groups: Vec<Group> = Vec::new();
    let mut count = 0_usize;
    loop {
        let tag = reader.byte()?;
        if tag == GroupTag::END.0 {
            break;
        }
        if tag < 0x10 {
            groups.push(Group {
                tag,
                attributes: Vec::new(),
            });
            continue;
        }
        // An attribute: it must belong to a group.
        let group = groups.last_mut()?;
        count += 1;
        if count > MAX_ATTRIBUTES {
            return None;
        }
        let name_length = usize::from(reader.u16()?);
        let name = reader.take(name_length)?;
        let value_length = usize::from(reader.u16()?);
        let value = Value::from_wire(ValueTag(tag), reader.take(value_length)?);
        if name.is_empty() {
            // An additional value of the previous attribute.
            group.attributes.last_mut()?.values.push(value);
        } else {
            group.attributes.push(Attribute {
                name: String::from_utf8_lossy(name).into_owned(),
                values: vec![value],
            });
        }
    }
    Some(Response {
        status,
        request_id,
        groups,
    })
}
