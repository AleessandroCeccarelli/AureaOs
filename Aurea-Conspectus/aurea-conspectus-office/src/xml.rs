// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

//! A small, safe XML tokenizer for OOXML parts.
//!
//! It reports start tags (with attributes), end tags and text. Names have
//! their namespace prefix removed. Entity declarations are never expanded, so
//! "billion laughs" files cannot grow; only the five predefined entities and
//! numeric references are decoded. An empty tag yields a start and an end.

use crate::OfficeError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Token {
    Start {
        name: String,
        attrs: Vec<(String, String)>,
    },
    End {
        name: String,
    },
    Text(String),
}

impl Token {
    /// The value of attribute `key` (prefix-less) on a start tag.
    pub(crate) fn attr(&self, key: &str) -> Option<&str> {
        match self {
            Self::Start { attrs, .. } => attrs
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.as_str()),
            _ => None,
        }
    }
}

pub(crate) struct XmlReader<'a> {
    text: &'a str,
    pos: usize,
    pending_end: Option<String>,
}

impl<'a> XmlReader<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Result<Self, OfficeError> {
        let bytes = bytes.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(bytes);
        let text = std::str::from_utf8(bytes).map_err(|_| OfficeError::Corrupt)?;
        Ok(Self {
            text,
            pos: 0,
            pending_end: None,
        })
    }

    pub(crate) fn next_token(&mut self) -> Result<Option<Token>, OfficeError> {
        if let Some(name) = self.pending_end.take() {
            return Ok(Some(Token::End { name }));
        }
        loop {
            let rest = &self.text[self.pos..];
            if rest.is_empty() {
                return Ok(None);
            }
            if !rest.starts_with('<') {
                let end = rest.find('<').unwrap_or(rest.len());
                let raw = &rest[..end];
                self.pos += end;
                return Ok(Some(Token::Text(decode_entities(raw))));
            }
            if rest.starts_with("<!--") {
                self.skip_to("-->", 4)?;
            } else if let Some(body) = rest.strip_prefix("<![CDATA[") {
                let end = body.find("]]>").ok_or(OfficeError::Corrupt)?;
                self.pos += 9 + end + 3;
                return Ok(Some(Token::Text(body[..end].to_owned())));
            } else if rest.starts_with("<?") {
                self.skip_to("?>", 2)?;
            } else if rest.starts_with("<!") {
                self.skip_declaration()?;
            } else if rest.starts_with("</") {
                let end = rest.find('>').ok_or(OfficeError::Corrupt)?;
                let name = local(rest[2..end].trim());
                self.pos += end + 1;
                return Ok(Some(Token::End { name }));
            } else {
                return self.start_tag().map(Some);
            }
        }
    }

    fn skip_to(&mut self, marker: &str, from: usize) -> Result<(), OfficeError> {
        let rest = &self.text[self.pos..];
        let end = rest[from..].find(marker).ok_or(OfficeError::Corrupt)?;
        self.pos += from + end + marker.len();
        Ok(())
    }

    /// Skips `<!DOCTYPE ...>`, including an internal subset.
    fn skip_declaration(&mut self) -> Result<(), OfficeError> {
        let rest = &self.text[self.pos..];
        let mut depth = 0usize;
        for (index, ch) in rest.char_indices() {
            match ch {
                '[' => depth += 1,
                ']' => depth = depth.saturating_sub(1),
                '>' if depth == 0 => {
                    self.pos += index + 1;
                    return Ok(());
                }
                _ => {}
            }
        }
        Err(OfficeError::Corrupt)
    }

    fn start_tag(&mut self) -> Result<Token, OfficeError> {
        let rest = &self.text[self.pos + 1..];
        let bytes = rest.as_bytes();
        let mut i = 0;
        while i < bytes.len() && !is_space(bytes[i]) && bytes[i] != b'>' && bytes[i] != b'/' {
            i += 1;
        }
        let name = local(&rest[..i]);
        if name.is_empty() {
            return Err(OfficeError::Corrupt);
        }
        let mut attrs = Vec::new();
        loop {
            while i < bytes.len() && is_space(bytes[i]) {
                i += 1;
            }
            match bytes.get(i) {
                None => return Err(OfficeError::Corrupt),
                Some(b'>') => {
                    self.pos += 1 + i + 1;
                    return Ok(Token::Start { name, attrs });
                }
                Some(b'/') => {
                    if bytes.get(i + 1) != Some(&b'>') {
                        return Err(OfficeError::Corrupt);
                    }
                    self.pos += 1 + i + 2;
                    self.pending_end = Some(name.clone());
                    return Ok(Token::Start { name, attrs });
                }
                Some(_) => {
                    let start = i;
                    while i < bytes.len() && bytes[i] != b'=' && !is_space(bytes[i]) {
                        i += 1;
                    }
                    let key = local(&rest[start..i]);
                    while i < bytes.len() && is_space(bytes[i]) {
                        i += 1;
                    }
                    if bytes.get(i) != Some(&b'=') {
                        return Err(OfficeError::Corrupt);
                    }
                    i += 1;
                    while i < bytes.len() && is_space(bytes[i]) {
                        i += 1;
                    }
                    let quote = *bytes.get(i).ok_or(OfficeError::Corrupt)?;
                    if quote != b'"' && quote != b'\'' {
                        return Err(OfficeError::Corrupt);
                    }
                    i += 1;
                    let value_start = i;
                    while i < bytes.len() && bytes[i] != quote {
                        i += 1;
                    }
                    if i >= bytes.len() {
                        return Err(OfficeError::Corrupt);
                    }
                    attrs.push((key, decode_entities(&rest[value_start..i])));
                    i += 1;
                }
            }
        }
    }
}

fn is_space(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

/// `w:p` -> `p`.
fn local(name: &str) -> String {
    name.rsplit(':').next().unwrap_or(name).to_owned()
}

fn decode_entities(raw: &str) -> String {
    if !raw.contains('&') {
        return raw.to_owned();
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let Some(end) = rest.find(';').filter(|end| *end <= 12) else {
            out.push('&');
            rest = &rest[1..];
            continue;
        };
        let entity = &rest[1..end];
        let decoded = match entity {
            "lt" => Some('<'),
            "gt" => Some('>'),
            "amp" => Some('&'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => entity.strip_prefix('#').and_then(|number| {
                let code = match number.strip_prefix(['x', 'X']) {
                    Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                    None => number.parse().ok()?,
                };
                char::from_u32(code)
            }),
        };
        match decoded {
            Some(ch) => {
                out.push(ch);
                rest = &rest[end + 1..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}
