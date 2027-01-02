// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Print Client
// Copyright (C) 2026 Alessandro Ceccarelli

use super::tag::ValueTag;

/// One value of an attribute, decoded by its tag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    Integer(i32),
    Boolean(bool),
    Enum(i32),
    /// Keyword, name, text, URI, charset, language and MIME types: all text.
    Text(String),
    Range(i32, i32),
    /// A type this client does not read, kept as raw bytes.
    Other(u8, Vec<u8>),
}

impl Value {
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }

    pub fn as_integer(&self) -> Option<i32> {
        match self {
            Self::Integer(value) | Self::Enum(value) => Some(*value),
            _ => None,
        }
    }

    pub fn as_boolean(&self) -> Option<bool> {
        match self {
            Self::Boolean(value) => Some(*value),
            _ => None,
        }
    }

    pub(crate) fn from_wire(tag: ValueTag, bytes: &[u8]) -> Self {
        let integer = || <[u8; 4]>::try_from(bytes).ok().map(i32::from_be_bytes);
        match tag {
            ValueTag::INTEGER => {
                integer().map_or_else(|| Self::Other(tag.0, bytes.to_vec()), Self::Integer)
            }
            ValueTag::ENUM => {
                integer().map_or_else(|| Self::Other(tag.0, bytes.to_vec()), Self::Enum)
            }
            ValueTag::BOOLEAN => match bytes {
                [byte] => Self::Boolean(*byte != 0),
                _ => Self::Other(tag.0, bytes.to_vec()),
            },
            ValueTag::RANGE if bytes.len() == 8 => Self::Range(
                i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]),
                i32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]),
            ),
            // Text-like tags: 0x40..=0x4F are all character strings.
            ValueTag(code) if (0x40..=0x4F).contains(&code) => {
                Self::Text(String::from_utf8_lossy(bytes).into_owned())
            }
            ValueTag(code) => Self::Other(code, bytes.to_vec()),
        }
    }
}

/// A named attribute with one or more values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attribute {
    pub name: String,
    pub values: Vec<Value>,
}

/// The attributes between two group delimiters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Group {
    pub tag: u8,
    pub attributes: Vec<Attribute>,
}

impl Group {
    pub fn get(&self, name: &str) -> Option<&Attribute> {
        self.attributes
            .iter()
            .find(|attribute| attribute.name == name)
    }

    pub fn text(&self, name: &str) -> Option<&str> {
        self.get(name)?.values.first()?.as_text()
    }

    pub fn integer(&self, name: &str) -> Option<i32> {
        self.get(name)?.values.first()?.as_integer()
    }

    pub fn boolean(&self, name: &str) -> Option<bool> {
        self.get(name)?.values.first()?.as_boolean()
    }

    /// Every text value of an attribute (for multi-valued keywords).
    pub fn texts(&self, name: &str) -> Vec<String> {
        self.get(name)
            .map(|attribute| {
                attribute
                    .values
                    .iter()
                    .filter_map(|value| value.as_text().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default()
    }
}
