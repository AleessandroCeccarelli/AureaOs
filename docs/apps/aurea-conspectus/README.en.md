<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- AureaOS — Conspectus -->
<!-- Copyright (C) 2026 Alessandro Ceccarelli -->

# Conspectus

Conspectus is the AureaOS viewer for PDF documents, images and plain text, with printing. It plays the role that Preview plays on macOS. *Conspectus* is Latin for "view, survey, sight of the whole".

**Status: foundation only.** The presentation-independent core exists and is unit-tested. There is no window yet, no PDF reader and no printing. Nothing here is verified on AureaOS.

## Scope

Conspectus opens a file, shows it, lets the user move around it and print it. It is a viewer first; editing is added in later phases.

| Area | Roma 1.0 intent | Today |
|---|---|---|
| Open | Images (JPEG, PNG, BMP, TIFF, WebP, AVIF), PDF, plain text; type decided from the file content, not its name | Type detection, image decoding (through `aurea-media`) and text loading exist |
| View | Fit page, fit width, actual size, zoom steps 5 %–800 %, rotate in quarter turns, page navigation | View state exists (no window) |
| PDF | Page rendering, thumbnails sidebar, text selection and copy, search | Not implemented; back end not yet chosen in code |
| Print | Printer, copies, paper, orientation, scale, page range, two-sided | Settings and their validation exist; sending to a printer does not |
| Export | Save as PDF, export an image in another format | Not implemented |
| Edit (later) | Annotate, highlight, fill forms, sign, crop, adjust colour, reorder or merge pages | Not started |

Out of scope: office formats (Word, spreadsheets, presentations), video and audio (Visio and a future audio application own those).

## Architecture

- `Aurea-Conspectus/aurea-conspectus-core` — no window, renderer or printer. File type detection, image and text documents, view state (page, zoom, rotation), print settings and page ranges.
- Planned: a PDF back end crate behind a small page-source contract, a print back end crate, and the native Wayland application crate. They depend on the core, never the reverse.
- Images use the existing `aurea-media` decoder under its limits; decoding runs on a worker, never on the interface thread.

### Decisions recorded

- **Rust only.** The PDF reader must be Rust. Candidates that wrap C or C++ libraries (PDFium, MuPDF) are not considered. A pure Rust renderer such as `hayro` (0.10.0, Apache-2.0 OR MIT, no unsafe code, CPU only) is the selected candidate.

  **Evaluation, 30 December 2026 (scratch program outside the repository, release build, x86_64 sandbox):** three generated PDFs (a three-page ReportLab file with accented text, vector shapes and transparency; a pdfLaTeX page with maths; a LibreOffice page with bold/italic text and a table) opened in under 0.2 ms and rendered at 150 % in 3–7 ms per page. Text, accents, the euro sign, maths symbols, tables, transparency and vector fills looked correct. **Not yet tested:** scanned/image-only files, encrypted files, CJK text, forms and annotations, very large files, and speed on the Lenovo 330-15AST. The back end stays behind the page-source contract so it can be replaced.
- **Printing** is expected to produce a PDF and hand it to CUPS, in line with the planned printer management tool. The printer list and queue belong to that tool, not to Conspectus.
- **Honest controls.** A control whose service is missing (no printer, no PDF back end) is not shown as working.
- **Localization and appearance.** All user-facing text goes through the localization catalog; the window follows the AureaOS theme and fonts. The core contains no user-facing strings except error `Display` text, which the application must map to catalog entries.

## Tests

`Aurea-Conspectus/aurea-conspectus-core/tests/core/` (31): detection, image, text, view and print.
