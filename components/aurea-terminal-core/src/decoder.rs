// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal Core
// Copyright (C) 2026 Alessandro Ceccarelli

/// Incremental UTF-8 decoder preserving incomplete multi-byte sequences
/// across PTY output chunks. Invalid sequences become the replacement glyph.
#[derive(Default)]
pub struct Utf8Decoder {
    pending: Vec<u8>,
}

impl Utf8Decoder {
    pub fn new() -> Self { Self::default() }

    pub fn push(&mut self, bytes: &[u8]) -> Vec<char> {
        let mut input = std::mem::take(&mut self.pending);
        input.extend_from_slice(bytes);
        let mut output = Vec::new();
        let mut offset = 0;

        while offset < input.len() {
            match std::str::from_utf8(&input[offset..]) {
                Ok(valid) => {
                    output.extend(valid.chars());
                    offset = input.len();
                }
                Err(error) => {
                    let valid_end = offset + error.valid_up_to();
                    if valid_end > offset {
                        output.extend(
                            std::str::from_utf8(&input[offset..valid_end])
                                .expect("validated UTF-8 prefix")
                                .chars(),
                        );
                    }
                    offset = valid_end;
                    match error.error_len() {
                        Some(length) => {
                            output.push('\u{fffd}');
                            offset += length;
                        }
                        None => {
                            self.pending.extend_from_slice(&input[offset..]);
                            break;
                        }
                    }
                }
            }
        }
        output
    }

    pub fn finish(&mut self) -> Vec<char> {
        if self.pending.is_empty() { return Vec::new(); }
        self.pending.clear();
        vec!['\u{fffd}']
    }
}

#[cfg(test)]
mod tests {
    use super::Utf8Decoder;

    #[test]
    fn preserves_split_multibyte_character() {
        let mut decoder = Utf8Decoder::new();
        assert!(decoder.push(&[0xF0, 0x9F, 0x98]).is_empty());
        assert_eq!(decoder.push(&[0x80]), vec!['😀']);
    }

    #[test]
    fn replaces_invalid_sequences_without_losing_following_text() {
        let mut decoder = Utf8Decoder::new();
        assert_eq!(decoder.push(&[b'A', 0xFF, b'B']), vec!['A', '\u{fffd}', 'B']);
    }
}
