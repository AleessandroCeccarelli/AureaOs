// SPDX-License-Identifier: GPL-3.0-or-later
// Migrated test module from Aurea-Platform/aurea-compositor/src/render/text.rs.
#[test]
    fn emoji_presentation_selectors_are_respected() {
        assert!(!super::is_emoji_grapheme("©"));
        assert!(super::is_emoji_grapheme("©️"));
        assert!(!super::is_emoji_grapheme("©︎"));
        assert!(super::is_emoji_grapheme("™️"));
    }

    #[test]
    fn keycaps_flags_and_zwj_sequences_are_classified_as_single_emoji_runs() {
        for grapheme in ["1️⃣", "🇮🇹", "👩‍💻", "👨‍👩‍👧‍👦", "👍🏽"]
        {
            assert!(super::is_emoji_grapheme(grapheme), "{grapheme}");
        }
        assert!(!super::is_emoji_grapheme("A"));
        assert!(!super::is_emoji_grapheme("e\u{301}"));
    }

    #[test]
    fn font_runs_keep_combining_sequences_together_and_group_fallback_faces() {
        let text = "Ae\u{301}漢B";
        let runs = super::font_runs(text, |grapheme| if grapheme == "漢" { 1 } else { 0 });

        assert_eq!(
            runs,
            vec![(0, false, 0..4), (1, false, 4..7), (0, false, 7..8)]
        );
        for (_, _, range) in runs {
            assert!(text.is_char_boundary(range.start));
            assert!(text.is_char_boundary(range.end));
        }
    }

    #[test]
    fn font_runs_keep_emoji_zwj_sequences_and_regional_flags_atomic() {
        let text = "A👩‍💻🇮🇹B";
        let mut observed = Vec::new();
        let runs = super::font_runs(text, |grapheme| {
            observed.push(grapheme.to_owned());
            if grapheme == "👩‍💻" || grapheme == "🇮🇹" {
                1
            } else {
                0
            }
        });

        assert_eq!(observed, vec!["A", "👩‍💻", "🇮🇹", "B"]);
        assert_eq!(
            runs,
            vec![(0, false, 0..1), (1, true, 1..20), (0, false, 20..21)]
        );
        for (_, _, range) in runs {
            assert!(text.is_char_boundary(range.start));
            assert!(text.is_char_boundary(range.end));
        }
    }

    #[test]
    fn bidi_resolves_mixed_direction_runs_and_preserves_ltr_order() {
        let mixed = concat!["אבג", " ", "abc"];
        let runs = super::bidi_visual_runs(mixed);
        assert!(
            runs.iter()
                .any(|(_, d)| *d == super::TextDirection::RightToLeft)
        );
        assert!(
            runs.iter()
                .any(|(_, d)| *d == super::TextDirection::LeftToRight)
        );
        let ltr = "AureaOS desktop";
        assert_eq!(
            super::bidi_visual_runs(ltr),
            vec![(0..ltr.len(), super::TextDirection::LeftToRight)]
        );
    }

    #[test]
    fn bidi_runs_preserve_utf8_boundaries_across_paragraphs_and_numbers() {
        let text = concat!["אבג 123", "\n", "AureaOS"];
        let runs = super::bidi_visual_runs(text);
        assert!(runs.len() >= 2);
        for (range, _) in runs {
            assert!(text.is_char_boundary(range.start));
            assert!(text.is_char_boundary(range.end));
            assert!(range.start < range.end);
        }
    }

    #[test]
    fn bidi_empty_input_has_no_visual_runs() {
        assert!(super::bidi_visual_runs("").is_empty());
    }
    #[test]
    fn rtl_fallback_runs_are_visited_in_visual_order() {
        let text = "אב漢";
        let runs = super::directional_font_runs(text, super::TextDirection::RightToLeft, |g| {
            if g == "漢" { 1 } else { 0 }
        });
        assert_eq!(runs, vec![(1, false, 4..7), (0, false, 0..4)]);
    }
    #[test]
    fn empty_text_does_not_require_font_loading() {
        let mut pixels = vec![0; 4];
        assert!(super::draw_ui_text(&mut pixels, 1, 1, "", 0, 1, 12.0, [0; 3]).is_ok());
    }

    #[test]
    fn invalid_canvas_and_size_are_rejected_before_font_loading() {
        let mut pixels = vec![0; 4];
        assert!(super::draw_ui_text(&mut pixels, 0, 1, "A", 0, 1, 12.0, [0; 3]).is_err());
        assert!(super::draw_ui_text(&mut pixels, 1, 1, "A", 0, 1, f32::NAN, [0; 3]).is_err());
        assert!(
            super::draw_ui_text(
                &mut pixels,
                i32::MAX as usize + 1,
                1,
                "A",
                0,
                1,
                12.0,
                [0; 3],
            )
            .is_err()
        );
    }
