// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — aurea-input-linux
// Copyright (C) 2026 Alessandro Ceccarelli

use super::*;

const RULES: &str = r#"
    <xkbConfigRegistry>
      <layoutList>
        <layout>
          <configItem>
            <name>it</name>
            <shortDescription>ita</shortDescription>
            <description>Italiano</description>
          </configItem>
          <variantList>
            <variant>
              <configItem>
                <name>nodeadkeys</name>
                <description>Italiano senza tasti morti</description>
              </configItem>
            </variant>
          </variantList>
        </layout>
        <layout>
          <configItem>
            <name>us</name>
            <shortDescription>eng</shortDescription>
            <description>English (US)</description>
          </configItem>
        </layout>
      </layoutList>
    </xkbConfigRegistry>
"#;

#[test]
fn parses_base_layouts_and_variants() {
    let layouts = parse_xkb_layout_catalogue(RULES).unwrap();
    assert_eq!(layouts.len(), 3);
    assert!(layouts.iter().any(|entry| {
        entry.id.layout() == "it"
            && entry.id.variant().is_none()
            && entry.display_name == "Italiano"
    }));
    assert!(layouts.iter().any(|entry| {
        entry.id.layout() == "it"
            && entry.id.variant() == Some("nodeadkeys")
            && entry.display_name == "Italiano — Italiano senza tasti morti"
    }));
}

#[test]
fn rejects_malformed_or_empty_catalogues() {
    assert_eq!(
        parse_xkb_layout_catalogue("<not-xkb/>"),
        Err(XkbCatalogueError::InvalidXml)
    );
    assert_eq!(
        parse_xkb_layout_catalogue("<xkbConfigRegistry><layoutList/></xkbConfigRegistry>"),
        Err(XkbCatalogueError::EmptyCatalogue)
    );
}

#[test]
fn does_not_invent_language_tags_from_xkb_metadata() {
    let layouts = parse_xkb_layout_catalogue(RULES).unwrap();
    assert!(layouts.iter().all(|entry| entry.language_tag.is_none()));
}
