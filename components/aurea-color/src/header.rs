// SPDX-License-Identifier: GPL-3.0-or-later
// AureaOS — Color Management

use std::collections::HashSet;

use crate::MAX_PROFILE_SIZE;

const MAX_ICC_TAG_COUNT: usize = 4096;

/// Validated ICC tag table entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IccTag {
    pub signature: [u8; 4],
    pub offset: usize,
    pub size: usize,
}

/// Parsed fields needed to classify and safely inspect an ICC profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IccHeader {
    declared_size: usize,
    pub version: [u8; 4],
    pub device_class: [u8; 4],
    pub color_space: [u8; 4],
    pub connection_space: [u8; 4],
    pub manufacturer: [u8; 4],
    pub model: [u8; 4],
    tags: Vec<IccTag>,
}

/// Safe summary that does not expose borrowed or unchecked file offsets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IccProfileSummary {
    pub declared_size: usize,
    pub version: [u8; 4],
    pub device_class: [u8; 4],
    pub color_space: [u8; 4],
    pub connection_space: [u8; 4],
    pub manufacturer: [u8; 4],
    pub model: [u8; 4],
    pub tag_count: usize,
}

/// ICC structural validation failures.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IccHeaderError {
    TooSmall,
    TooLarge { maximum_bytes: usize },
    DeclaredSizeMismatch,
    InvalidSignature,
    InvalidTagTable,
    InvalidTagRange,
    NonZeroReservedBytes,
}

impl IccHeader {
    /// Parses the 128-byte ICC header and validates every tag-table range.
    pub fn parse(bytes: &[u8]) -> Result<Self, IccHeaderError> {
        if bytes.len() < 132 {
            return Err(IccHeaderError::TooSmall);
        }
        if bytes.len() > MAX_PROFILE_SIZE {
            return Err(IccHeaderError::TooLarge {
                maximum_bytes: MAX_PROFILE_SIZE,
            });
        }
        let declared_size = read_u32(bytes, 0)? as usize;
        if declared_size != bytes.len() || declared_size < 132 {
            return Err(IccHeaderError::DeclaredSizeMismatch);
        }
        if &bytes[36..40] != b"acsp" {
            return Err(IccHeaderError::InvalidSignature);
        }
        if bytes[100..128].iter().any(|byte| *byte != 0) {
            return Err(IccHeaderError::NonZeroReservedBytes);
        }
        let count = read_u32(bytes, 128)? as usize;
        if count > MAX_ICC_TAG_COUNT {
            return Err(IccHeaderError::InvalidTagTable);
        }
        let table_size = count
            .checked_mul(12)
            .ok_or(IccHeaderError::InvalidTagTable)?;
        let table_end = 132_usize
            .checked_add(table_size)
            .ok_or(IccHeaderError::InvalidTagTable)?;
        if table_end > declared_size {
            return Err(IccHeaderError::InvalidTagTable);
        }
        let mut tags = Vec::with_capacity(count);
        let mut signatures = HashSet::with_capacity(count);
        let mut ranges = Vec::with_capacity(count);
        for index in 0..count {
            let start = 132 + index * 12;
            let mut signature = [0_u8; 4];
            signature.copy_from_slice(&bytes[start..start + 4]);
            if !signatures.insert(signature) {
                return Err(IccHeaderError::InvalidTagTable);
            }
            let offset = read_u32(bytes, start + 4)? as usize;
            let size = read_u32(bytes, start + 8)? as usize;
            let end = offset
                .checked_add(size)
                .ok_or(IccHeaderError::InvalidTagRange)?;
            if size == 0 || offset < table_end || offset % 4 != 0 || end > declared_size {
                return Err(IccHeaderError::InvalidTagRange);
            }
            ranges.push((offset, end));
            tags.push(IccTag {
                signature,
                offset,
                size,
            });
        }
        ranges.sort_unstable();
        for pair in ranges.windows(2) {
            let (previous_start, previous_end) = pair[0];
            let (next_start, next_end) = pair[1];
            let identical_shared_data = previous_start == next_start && previous_end == next_end;
            if next_start < previous_end && !identical_shared_data {
                return Err(IccHeaderError::InvalidTagRange);
            }
        }
        Ok(Self {
            declared_size,
            version: copy_signature(bytes, 8),
            device_class: copy_signature(bytes, 12),
            color_space: copy_signature(bytes, 16),
            connection_space: copy_signature(bytes, 20),
            manufacturer: copy_signature(bytes, 48),
            model: copy_signature(bytes, 52),
            tags,
        })
    }

    /// Returns a metadata-only snapshot.
    pub fn summary(&self) -> IccProfileSummary {
        IccProfileSummary {
            declared_size: self.declared_size,
            version: self.version,
            device_class: self.device_class,
            color_space: self.color_space,
            connection_space: self.connection_space,
            manufacturer: self.manufacturer,
            model: self.model,
            tag_count: self.tags.len(),
        }
    }

    /// Returns validated tag entries.
    pub fn tags(&self) -> &[IccTag] {
        &self.tags
    }
}

fn read_u32(bytes: &[u8], offset: usize) -> Result<u32, IccHeaderError> {
    let end = offset.checked_add(4).ok_or(IccHeaderError::TooSmall)?;
    let slice = bytes.get(offset..end).ok_or(IccHeaderError::TooSmall)?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

fn copy_signature(bytes: &[u8], offset: usize) -> [u8; 4] {
    [
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ]
}


#[cfg(test)]
mod tests {
    use super::{IccHeader, IccHeaderError};

    fn profile_with_tags(tags: &[( [u8; 4], u32, u32)], total_size: usize) -> Vec<u8> {
        let table_end = 132 + tags.len() * 12;
        let mut bytes = vec![0_u8; total_size.max(table_end)];
        let size = bytes.len() as u32;
        bytes[0..4].copy_from_slice(&size.to_be_bytes());
        bytes[8..12].copy_from_slice(&[4, 0x30, 0, 0]);
        bytes[12..16].copy_from_slice(b"mntr");
        bytes[16..20].copy_from_slice(b"RGB ");
        bytes[20..24].copy_from_slice(b"XYZ ");
        bytes[36..40].copy_from_slice(b"acsp");
        bytes[48..52].copy_from_slice(b"TEST");
        bytes[52..56].copy_from_slice(b"MODL");
        bytes[128..132].copy_from_slice(&(tags.len() as u32).to_be_bytes());
        for (index, (signature, offset, length)) in tags.iter().enumerate() {
            let start = 132 + index * 12;
            bytes[start..start + 4].copy_from_slice(signature);
            bytes[start + 4..start + 8].copy_from_slice(&offset.to_be_bytes());
            bytes[start + 8..start + 12].copy_from_slice(&length.to_be_bytes());
        }
        bytes
    }

    fn minimal_profile() -> Vec<u8> {
        profile_with_tags(&[], 132)
    }

    #[test]
    fn parses_minimal_profile_and_preserves_header_metadata() {
        let parsed = IccHeader::parse(&minimal_profile()).unwrap();
        let summary = parsed.summary();
        assert_eq!(summary.declared_size, 132);
        assert_eq!(summary.device_class, *b"mntr");
        assert_eq!(summary.color_space, *b"RGB ");
        assert_eq!(summary.connection_space, *b"XYZ ");
        assert_eq!(summary.manufacturer, *b"TEST");
        assert_eq!(summary.model, *b"MODL");
        assert_eq!(summary.tag_count, 0);
        assert!(parsed.tags().is_empty());
    }

    #[test]
    fn rejects_every_truncated_header_boundary() {
        let valid = minimal_profile();
        for length in [0, 1, 36, 39, 99, 127, 128, 131] {
            assert_eq!(IccHeader::parse(&valid[..length]), Err(IccHeaderError::TooSmall));
        }
    }

    #[test]
    fn rejects_declared_size_mismatch_in_both_directions() {
        let mut smaller = minimal_profile();
        smaller[0..4].copy_from_slice(&131_u32.to_be_bytes());
        assert_eq!(IccHeader::parse(&smaller), Err(IccHeaderError::DeclaredSizeMismatch));

        let mut larger = minimal_profile();
        larger[0..4].copy_from_slice(&133_u32.to_be_bytes());
        assert_eq!(IccHeader::parse(&larger), Err(IccHeaderError::DeclaredSizeMismatch));
    }

    #[test]
    fn rejects_wrong_icc_signature_and_nonzero_reserved_bytes() {
        let mut bad_signature = minimal_profile();
        bad_signature[36..40].copy_from_slice(b"nope");
        assert_eq!(IccHeader::parse(&bad_signature), Err(IccHeaderError::InvalidSignature));

        let mut bad_reserved = minimal_profile();
        bad_reserved[127] = 1;
        assert_eq!(IccHeader::parse(&bad_reserved), Err(IccHeaderError::NonZeroReservedBytes));
    }

    #[test]
    fn rejects_tag_table_that_exceeds_declared_profile() {
        let mut bytes = minimal_profile();
        bytes[128..132].copy_from_slice(&1_u32.to_be_bytes());
        assert_eq!(IccHeader::parse(&bytes), Err(IccHeaderError::InvalidTagTable));
    }

    #[test]
    fn rejects_duplicate_tag_signatures() {
        let bytes = profile_with_tags(
            &[( *b"desc", 156, 4), (*b"desc", 160, 4)],
            164,
        );
        assert_eq!(IccHeader::parse(&bytes), Err(IccHeaderError::InvalidTagTable));
    }

    #[test]
    fn rejects_zero_length_unaligned_and_pre_table_tag_payloads() {
        let zero = profile_with_tags(&[(*b"desc", 156, 0)], 156);
        assert_eq!(IccHeader::parse(&zero), Err(IccHeaderError::InvalidTagRange));

        let unaligned = profile_with_tags(&[(*b"desc", 157, 4)], 161);
        assert_eq!(IccHeader::parse(&unaligned), Err(IccHeaderError::InvalidTagRange));

        let before_table = profile_with_tags(&[(*b"desc", 132, 4)], 156);
        assert_eq!(IccHeader::parse(&before_table), Err(IccHeaderError::InvalidTagRange));
    }

    #[test]
    fn rejects_payloads_that_overflow_or_extend_past_profile_end() {
        let outside = profile_with_tags(&[(*b"desc", 156, 8)], 160);
        assert_eq!(IccHeader::parse(&outside), Err(IccHeaderError::InvalidTagRange));

        let mut overflow = profile_with_tags(&[(*b"desc", 156, 4)], 160);
        overflow[136..140].copy_from_slice(&u32::MAX.to_be_bytes());
        assert_eq!(IccHeader::parse(&overflow), Err(IccHeaderError::InvalidTagRange));
    }

    #[test]
    fn rejects_partially_overlapping_tag_payloads() {
        let bytes = profile_with_tags(
            &[(*b"desc", 156, 8), (*b"cprt", 160, 8)],
            168,
        );
        assert_eq!(IccHeader::parse(&bytes), Err(IccHeaderError::InvalidTagRange));
    }

    #[test]
    fn allows_distinct_tags_to_share_identical_payload_bytes() {
        let bytes = profile_with_tags(
            &[(*b"desc", 156, 8), (*b"cprt", 156, 8)],
            164,
        );
        let parsed = IccHeader::parse(&bytes).unwrap();
        assert_eq!(parsed.tags().len(), 2);
        assert_eq!(parsed.tags()[0].offset, parsed.tags()[1].offset);
        assert_eq!(parsed.tags()[0].size, parsed.tags()[1].size);
    }

    #[test]
    fn rejects_tag_count_above_safety_limit_before_allocating_table() {
        let mut bytes = minimal_profile();
        bytes[128..132].copy_from_slice(&4097_u32.to_be_bytes());
        assert_eq!(IccHeader::parse(&bytes), Err(IccHeaderError::InvalidTagTable));
    }
}
