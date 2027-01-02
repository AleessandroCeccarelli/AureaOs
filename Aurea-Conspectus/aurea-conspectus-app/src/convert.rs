// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::{DocumentError, TextDocument};
use aurea_conspectus_layout::{
    FontSet, Labels, Layout, Slot, layout_text, layout_word, layout_workbook,
};
use aurea_conspectus_office::{
    OfficeError, OfficeKind, Sheet, Workbook, detect_office, read_csv, read_docx, read_xlsx,
};
use aurea_font_services::{FontCatalog, FontFaceStyle, FontRequest, FontWeight};
use aurea_human_interfaces::localization::{ConspectusText, Locale};

/// Why a file could not be turned into pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conversion {
    /// The file is fine but this window cannot lay it out (no fonts yet, or a
    /// kind that has a reader but no layout).
    NotShownYet,
    /// A password-protected Office package.
    Encrypted,
    Failed(DocumentError),
}

/// Turns text, Word and spreadsheet files into PDF pages, the one form the
/// window shows. Fonts come from the AureaOS font catalog; the words the
/// layout writes on a page come from the localization catalog.
pub struct Converter {
    fonts: Option<FontSet>,
    labels: Labels,
}

impl Converter {
    pub fn new(fonts: Option<FontSet>, locale: Locale) -> Self {
        Self {
            fonts,
            labels: Labels {
                image: ConspectusText::LabelImage.resolve(locale).to_owned(),
                chart: ConspectusText::LabelChart.resolve(locale).to_owned(),
                drawing: ConspectusText::LabelDrawing.resolve(locale).to_owned(),
            },
        }
    }

    /// A converter that lays out with the faces of the system catalog: the
    /// primary face for regular text and its family's bold, italic and bold
    /// italic. The catalog has no monospace role yet, so monospace text uses
    /// the regular face. `None` when the catalog has no TrueType face.
    pub fn from_catalog(catalog: &FontCatalog, locale: Locale) -> Self {
        Self::new(fonts_from_catalog(catalog), locale)
    }

    /// Whether text, Word and Excel files can be laid out.
    pub fn can_lay_out(&self) -> bool {
        self.fonts.is_some()
    }

    pub fn text(&self, bytes: &[u8], title: &str) -> Result<Layout, Conversion> {
        let fonts = self.fonts.as_ref().ok_or(Conversion::NotShownYet)?;
        let document = TextDocument::open(bytes).map_err(Conversion::Failed)?;
        Ok(layout_text(&document, fonts, Some(title)))
    }

    /// A comma- or tab-separated file shown as a one-sheet workbook.
    pub fn delimited(&self, bytes: &[u8], name: &str) -> Result<Layout, Conversion> {
        let fonts = self.fonts.as_ref().ok_or(Conversion::NotShownYet)?;
        let sheet: Sheet = read_csv(bytes, name).map_err(office_error)?;
        Ok(layout_workbook(
            &Workbook {
                sheets: vec![sheet],
            },
            fonts,
            Some(name),
        ))
    }

    /// A Word or Excel package; `Ok(None)` when `bytes` is not an Office file.
    pub fn office(&self, bytes: &[u8], title: &str) -> Result<Option<Layout>, Conversion> {
        let kind = match detect_office(bytes) {
            Ok(Some(kind)) => kind,
            Ok(None) | Err(OfficeError::NotThisFormat) => return Ok(None),
            Err(error) => return Err(office_error(error)),
        };
        let fonts = self.fonts.as_ref().ok_or(Conversion::NotShownYet)?;
        match kind {
            OfficeKind::Word => {
                let document = read_docx(bytes).map_err(office_error)?;
                Ok(Some(layout_word(
                    &document,
                    fonts,
                    &self.labels,
                    Some(title),
                )))
            }
            OfficeKind::Spreadsheet => {
                let workbook = read_xlsx(bytes).map_err(office_error)?;
                Ok(Some(layout_workbook(&workbook, fonts, Some(title))))
            }
            OfficeKind::Presentation => Err(Conversion::NotShownYet),
        }
    }
}

fn office_error(error: OfficeError) -> Conversion {
    match error {
        OfficeError::Encrypted => Conversion::Encrypted,
        OfficeError::TooLarge => Conversion::Failed(DocumentError::TooLarge),
        OfficeError::NotThisFormat => Conversion::Failed(DocumentError::Unsupported),
        OfficeError::Corrupt => Conversion::Failed(DocumentError::Corrupt),
    }
}

fn fonts_from_catalog(catalog: &FontCatalog) -> Option<FontSet> {
    let primary = catalog.primary_face()?;
    let family = primary.info().family.clone();
    let mut fonts = FontSet::new(primary.font_data().to_vec())?;
    let styles = [
        (Slot::Bold, 700, FontFaceStyle::Normal),
        (Slot::Italic, 400, FontFaceStyle::Italic),
        (Slot::BoldItalic, 700, FontFaceStyle::Italic),
    ];
    for (slot, weight, style) in styles {
        let wanted = FontRequest {
            family: Some(family.clone()),
            weight: Some(FontWeight(weight)),
            style: Some(style),
            ..FontRequest::default()
        };
        let Some(face) = catalog.match_face(&wanted) else {
            continue;
        };
        // Only a face that really is the asked look: never fake a style with
        // the regular face (the layout falls back on its own when empty).
        let info = face.info();
        let is_bold = info.weight.0 >= 600;
        let is_italic = info.style != FontFaceStyle::Normal;
        if is_bold == matches!(slot, Slot::Bold | Slot::BoldItalic)
            && is_italic == matches!(slot, Slot::Italic | Slot::BoldItalic)
        {
            fonts.set(slot, face.font_data().to_vec());
        }
    }
    Some(fonts)
}
