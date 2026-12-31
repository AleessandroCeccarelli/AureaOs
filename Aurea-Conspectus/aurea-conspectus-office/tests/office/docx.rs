// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_office::{
    Align, Block, Inline, OfficeError, ParagraphKind, Placeholder, read_docx,
};

use crate::support::package;

const NS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:wp="x" xmlns:mc="y""#;

fn document(body: &str) -> Vec<u8> {
    package(&[(
        "word/document.xml",
        &format!("<w:document {NS}><w:body>{body}</w:body></w:document>"),
    )])
}

fn with_parts(body: &str, extra: &[(&str, &str)]) -> Vec<u8> {
    let xml = format!("<w:document {NS}><w:body>{body}</w:body></w:document>");
    let mut parts = vec![("word/document.xml", xml.as_str())];
    parts.extend_from_slice(extra);
    package(&parts)
}

fn paragraphs(bytes: &[u8]) -> Vec<aurea_conspectus_office::Paragraph> {
    read_docx(bytes)
        .unwrap()
        .blocks
        .into_iter()
        .filter_map(|block| match block {
            Block::Paragraph(p) => Some(p),
            _ => None,
        })
        .collect()
}

#[test]
fn paragraph_text_and_entities_are_read() {
    let bytes = document(r#"<w:p><w:r><w:t>Tom &amp; Jerry &lt;3 &#233;</w:t></w:r></w:p>"#);
    assert_eq!(read_docx(&bytes).unwrap().plain_text(), "Tom & Jerry <3 é");
}

#[test]
fn bold_italic_underline_and_strike_are_kept_per_run() {
    let bytes = document(
        r#"<w:p><w:r><w:rPr><w:b/><w:i w:val="1"/></w:rPr><w:t>a</w:t></w:r>
        <w:r><w:rPr><w:u w:val="single"/><w:strike/></w:rPr><w:t>b</w:t></w:r>
        <w:r><w:rPr><w:b w:val="0"/></w:rPr><w:t>c</w:t></w:r></w:p>"#,
    );
    let p = &paragraphs(&bytes)[0];
    let runs: Vec<_> = p
        .inlines
        .iter()
        .map(|i| match i {
            Inline::Text(r) => (r.text.as_str(), r.bold, r.italic, r.underline, r.strike),
            _ => unreachable!(),
        })
        .collect();
    assert_eq!(
        runs,
        [
            ("a", true, true, false, false),
            ("b", false, false, true, true),
            ("c", false, false, false, false),
        ]
    );
}

#[test]
fn neighbouring_runs_with_the_same_look_are_joined() {
    let bytes = document(r#"<w:p><w:r><w:t>Ro</w:t></w:r><w:r><w:t>ma</w:t></w:r></w:p>"#);
    let p = &paragraphs(&bytes)[0];
    assert_eq!(p.inlines.len(), 1);
    assert_eq!(p.plain_text(), "Roma");
}

#[test]
fn tabs_and_line_breaks_become_characters() {
    let bytes =
        document(r#"<w:p><w:r><w:t>a</w:t><w:tab/><w:t>b</w:t><w:br/><w:t>c</w:t></w:r></w:p>"#);
    assert_eq!(paragraphs(&bytes)[0].plain_text(), "a\tb\nc");
}

#[test]
fn a_page_break_becomes_its_own_block() {
    let bytes = document(
        r#"<w:p><w:r><w:t>a</w:t><w:br w:type="page"/></w:r></w:p><w:p><w:r><w:t>b</w:t></w:r></w:p>"#,
    );
    let blocks = read_docx(&bytes).unwrap().blocks;
    assert!(matches!(blocks[1], Block::PageBreak));
    assert_eq!(blocks.len(), 3);
}

#[test]
fn headings_are_found_by_style_name_even_when_the_id_is_translated() {
    let styles = r#"<w:styles ><w:style w:type="paragraph" w:styleId="Titolo1"><w:name w:val="heading 1"/></w:style>
    <w:style w:type="paragraph" w:styleId="Titolo"><w:name w:val="Title"/></w:style>
    <w:style w:type="character" w:styleId="Enfasi"><w:name w:val="heading 2"/></w:style></w:styles>"#;
    let bytes = with_parts(
        r#"<w:p><w:pPr><w:pStyle w:val="Titolo"/></w:pPr><w:r><w:t>T</w:t></w:r></w:p>
        <w:p><w:pPr><w:pStyle w:val="Titolo1"/></w:pPr><w:r><w:t>H</w:t></w:r></w:p>
        <w:p><w:pPr><w:pStyle w:val="Enfasi"/></w:pPr><w:r><w:t>n</w:t></w:r></w:p>"#,
        &[("word/styles.xml", styles)],
    );
    let kinds: Vec<_> = paragraphs(&bytes).iter().map(|p| p.kind).collect();
    assert_eq!(
        kinds,
        [
            ParagraphKind::Title,
            ParagraphKind::Heading(1),
            ParagraphKind::Normal
        ]
    );
}

#[test]
fn lists_are_bulleted_or_numbered_by_their_numbering_definition() {
    let numbering = format!(
        r#"<w:numbering {NS}>
        <w:abstractNum w:abstractNumId="0"><w:lvl w:ilvl="0"><w:numFmt w:val="decimal"/></w:lvl>
        <w:lvl w:ilvl="1"><w:numFmt w:val="bullet"/></w:lvl></w:abstractNum>
        <w:num w:numId="7"><w:abstractNumId w:val="0"/></w:num></w:numbering>"#
    );
    let item = |level: u8, id: &str| {
        format!(
            r#"<w:p><w:pPr><w:numPr><w:ilvl w:val="{level}"/><w:numId w:val="{id}"/></w:numPr></w:pPr><w:r><w:t>x</w:t></w:r></w:p>"#
        )
    };
    let body = [item(0, "7"), item(1, "7"), item(0, "0")].concat();
    let bytes = with_parts(&body, &[("word/numbering.xml", &numbering)]);
    let kinds: Vec<_> = paragraphs(&bytes).iter().map(|p| p.kind).collect();
    assert_eq!(
        kinds,
        [
            ParagraphKind::ListItem {
                level: 0,
                ordered: true
            },
            ParagraphKind::ListItem {
                level: 1,
                ordered: false
            },
            ParagraphKind::Normal,
        ]
    );
}

#[test]
fn alignment_is_read() {
    let body = ["center", "right", "both", "left"]
        .iter()
        .map(|a| format!(r#"<w:p><w:pPr><w:jc w:val="{a}"/></w:pPr></w:p>"#))
        .collect::<String>();
    let aligns: Vec<_> = paragraphs(&document(&body))
        .iter()
        .map(|p| p.align)
        .collect();
    assert_eq!(
        aligns,
        [Align::Center, Align::Right, Align::Justify, Align::Left]
    );
}

#[test]
fn tables_keep_rows_cells_and_their_paragraphs() {
    let bytes = document(
        r#"<w:tbl><w:tr><w:tc><w:p><w:r><w:t>A</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>B</w:t></w:r></w:p><w:p><w:r><w:t>B2</w:t></w:r></w:p></w:tc></w:tr>
        <w:tr><w:tc><w:p><w:r><w:t>C</w:t></w:r></w:p></w:tc><w:tc><w:p/></w:tc></w:tr></w:tbl>
        <w:p><w:r><w:t>after</w:t></w:r></w:p>"#,
    );
    let doc = read_docx(&bytes).unwrap();
    let Block::Table(table) = &doc.blocks[0] else {
        panic!("a table comes first");
    };
    assert_eq!(table.rows.len(), 2);
    assert_eq!(table.rows[0].len(), 2);
    assert_eq!(table.rows[0][1].len(), 2);
    assert_eq!(doc.plain_text(), "A\nB\nB2\nC\n\nafter");
    assert!(matches!(doc.blocks[1], Block::Paragraph(_)));
}

#[test]
fn a_table_inside_a_cell_is_flattened_into_that_cell() {
    let bytes = document(
        r#"<w:tbl><w:tr><w:tc><w:tbl><w:tr><w:tc><w:p><w:r><w:t>x</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>y</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p/></w:tc></w:tr></w:tbl>"#,
    );
    let doc = read_docx(&bytes).unwrap();
    assert_eq!(doc.blocks.len(), 1);
    assert_eq!(doc.plain_text(), "x | y\n");
}

#[test]
fn pictures_and_charts_are_labelled_placeholders_and_not_counted_twice() {
    let bytes = document(
        r#"<w:p><w:r><w:t>see </w:t></w:r>
        <w:r><mc:AlternateContent><mc:Choice><w:drawing><wp:inline><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"/></a:graphic></wp:inline></w:drawing></mc:Choice>
        <mc:Fallback><w:pict/></mc:Fallback></mc:AlternateContent></w:r>
        <w:r><w:drawing><a:graphic><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart"/></a:graphic></w:drawing></w:r></w:p>"#,
    );
    let p = &paragraphs(&bytes)[0];
    let placeholders: Vec<_> = p
        .inlines
        .iter()
        .filter_map(|i| match i {
            Inline::Placeholder(kind) => Some(*kind),
            _ => None,
        })
        .collect();
    assert_eq!(placeholders, [Placeholder::Image, Placeholder::Chart]);
    assert_eq!(p.plain_text(), "see ");
}

#[test]
fn deleted_text_and_field_instructions_are_not_shown() {
    let bytes = document(
        r#"<w:p><w:r><w:t>keep</w:t></w:r><w:del><w:r><w:delText>gone</w:delText></w:r></w:del>
        <w:r><w:instrText> PAGE </w:instrText></w:r></w:p>"#,
    );
    assert_eq!(read_docx(&bytes).unwrap().plain_text(), "keep");
}

#[test]
fn page_size_and_margins_come_from_the_last_section() {
    let bytes = document(
        r#"<w:p/><w:sectPr><w:pgSz w:w="12240" w:h="15840"/><w:pgMar w:top="720" w:right="1440" w:bottom="720" w:left="1440"/></w:sectPr>"#,
    );
    let page = read_docx(&bytes).unwrap().page;
    assert_eq!((page.width, page.height), (612.0, 792.0));
    assert_eq!((page.margin_top, page.margin_left), (36.0, 72.0));
}

#[test]
fn without_a_section_the_page_is_a4_with_normal_margins() {
    let page = read_docx(&document("<w:p/>")).unwrap().page;
    assert_eq!(
        (page.width, page.height, page.margin_left),
        (595.0, 842.0, 72.0)
    );
}

#[test]
fn hostile_xml_is_not_expanded_and_does_not_panic() {
    let bomb = r#"<?xml version="1.0"?><!DOCTYPE w [<!ENTITY a "aaaaaaaaaa"><!ENTITY b "&a;&a;&a;&a;&a;&a;">]>
    <w:document xmlns:w="x"><w:body><w:p><w:r><w:t>&b;ok</w:t></w:r></w:p></w:body></w:document>"#;
    let bytes = package(&[("word/document.xml", bomb)]);
    assert_eq!(read_docx(&bytes).unwrap().plain_text(), "&b;ok");
}

#[test]
fn damaged_document_xml_is_corrupt() {
    let bytes = package(&[("word/document.xml", "<w:document><w:body><w:p")]);
    assert_eq!(read_docx(&bytes).unwrap_err(), OfficeError::Corrupt);
}
