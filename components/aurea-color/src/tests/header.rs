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