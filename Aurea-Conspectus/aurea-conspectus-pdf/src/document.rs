// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_conspectus_core::{
    DocumentError, PageSize, PageSource, RasterPage, RenderError, render_dimensions,
};
use hayro::hayro_interpret::InterpreterSettings;
use hayro::hayro_syntax::{DecryptionError, LoadPdfError, Pdf};
use hayro::vello_cpu::color::palette::css::WHITE;
use hayro::{PixmapSettings, RenderCache, RenderSettings, render};

/// PDF points are 1/72 inch; Conspectus pages are measured in 1/96 inch.
const POINTS_TO_PIXELS: f32 = 96.0 / 72.0;

/// An open PDF document.
pub struct PdfDocument {
    pdf: Pdf,
    page_count: usize,
}

impl PdfDocument {
    /// Reads a PDF that needs no password. A file that does need one is
    /// reported as [`DocumentError::PasswordRequired`]: the application then
    /// asks the user and calls [`PdfDocument::open_with_password`].
    pub fn open(bytes: Vec<u8>) -> Result<Self, DocumentError> {
        Self::load(bytes, "", DocumentError::PasswordRequired)
    }

    /// Reads a PDF with the password the user typed. A wrong password is
    /// [`DocumentError::WrongPassword`], so the dialog can ask again. The
    /// password is only used for this call; it is not kept or logged.
    pub fn open_with_password(bytes: Vec<u8>, password: &str) -> Result<Self, DocumentError> {
        Self::load(bytes, password, DocumentError::WrongPassword)
    }

    fn load(
        bytes: Vec<u8>,
        password: &str,
        protected: DocumentError,
    ) -> Result<Self, DocumentError> {
        if bytes.is_empty() {
            return Err(DocumentError::Empty);
        }
        let pdf = Pdf::new_with_password(bytes, password).map_err(|error| match error {
            LoadPdfError::Decryption(DecryptionError::PasswordProtected) => protected,
            LoadPdfError::Decryption(DecryptionError::UnsupportedAlgorithm) => {
                DocumentError::UnsupportedEncryption
            }
            LoadPdfError::Decryption(_) | LoadPdfError::Invalid => DocumentError::Corrupt,
        })?;
        let page_count = pdf.pages().len();
        if page_count == 0 {
            return Err(DocumentError::Corrupt);
        }
        Ok(Self { pdf, page_count })
    }
}

impl PageSource for PdfDocument {
    fn page_count(&self) -> usize {
        self.page_count
    }

    fn page_size(&self, page: usize) -> Option<PageSize> {
        let (width, height) = self.pdf.pages().get(page)?.render_dimensions();
        Some(PageSize {
            width: width * POINTS_TO_PIXELS,
            height: height * POINTS_TO_PIXELS,
        })
    }

    fn render(&self, page: usize, scale: f32) -> Result<RasterPage, RenderError> {
        let pages = self.pdf.pages();
        let page = pages.get(page).ok_or(RenderError::NoSuchPage)?;
        let size = self.page_size_of(page);
        let (width, height) = render_dimensions(size, scale).ok_or(RenderError::TooLarge)?;
        // The renderer works in whole 16-bit pixels.
        if width > u32::from(u16::MAX) || height > u32::from(u16::MAX) {
            return Err(RenderError::TooLarge);
        }
        let factor = scale * POINTS_TO_PIXELS;
        let pixmap = render(
            page,
            &RenderCache::new(),
            &InterpreterSettings::default(),
            &RenderSettings::default(),
            &PixmapSettings {
                x_scale: factor,
                y_scale: factor,
                bg_color: WHITE,
            },
        );
        RasterPage::new(
            u32::from(pixmap.width()),
            u32::from(pixmap.height()),
            pixmap.data_as_u8_slice().to_vec(),
        )
        .ok_or(RenderError::Backend)
    }
}

impl PdfDocument {
    fn page_size_of(&self, page: &hayro::hayro_syntax::page::Page<'_>) -> PageSize {
        let (width, height) = page.render_dimensions();
        PageSize {
            width: width * POINTS_TO_PIXELS,
            height: height * POINTS_TO_PIXELS,
        }
    }
}
