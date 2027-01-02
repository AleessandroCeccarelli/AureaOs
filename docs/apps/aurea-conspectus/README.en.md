<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- AureaOS — Conspectus -->
<!-- Copyright (C) 2026 Alessandro Ceccarelli -->

# Conspectus

Conspectus is the AureaOS viewer for PDF documents, images and plain text, with printing. It plays the role that Preview plays on macOS. *Conspectus* is Latin for "view, survey, sight of the whole".

**Status: first window.** The core, the PDF back end, page operations, the viewer logic and a first window that opens a PDF (with a password card for protected files) exist and are tested. Printing is there but untried against a real CUPS, and Word, Excel, text and images are not shown in the window yet. Nothing here is verified on AureaOS.

## Scope

Conspectus opens a file, shows it, lets the user move around it and print it. It is a viewer first; editing is added in later phases.

| Area | Roma 1.0 intent | Today |
|---|---|---|
| Open | Images (JPEG, PNG, BMP, TIFF, WebP, AVIF), PDF, plain text; type decided from the file content, not its name | Type detection, image decoding (through `aurea-media`) and text loading exist |
| View | Fit page, fit width, actual size, zoom steps 5 %–800 %, rotate in quarter turns, page navigation | View state exists (no window) |
| PDF | Page rendering, thumbnails sidebar, text selection and copy, search | Page rendering works in the back end; the rest is not implemented |
| Print | Printer, copies, paper, orientation, scale, page range, two-sided | Settings and their validation exist; sending to a printer does not |
| Export | Save as PDF, export an image in another format | Not implemented |
| Office | Read-only preview of Word, spreadsheet and presentation files | Word, Excel and CSV are read and laid out as PDF pages; no window yet; presentations not started |
| Edit (later) | Annotate, highlight, fill forms, sign, crop, adjust colour, reorder or merge pages | Not started |

Out of scope: video and audio (Visio and a future audio application own those). Office documents are in scope as a read-only preview, later.

## Files Conspectus opens

The type is decided from the file content, not the extension. "Works now" means the code path exists and is unit-tested in the sandbox; none of it is verified on AureaOS.

| Family | Format | Status |
|---|---|---|
| Documents | PDF (pages, zoom, rotation) | Back end works (`aurea-conspectus-pdf`, `hayro`); no window yet. Password-protected files: Conspectus reports that a password is needed, the application asks for it, and `open_with_password` opens the file (right and wrong passwords are told apart so the dialog can ask again; the password is never stored or logged). Files that only restrict printing or copying open without asking. Forms, annotations, text selection and search are not implemented |
| Images | JPEG, PNG, BMP, TIFF, WebP | Decoding works through `aurea-media` (first page only for multi-page TIFF) |
| Images | AVIF | Recognised; decoding needs the optional `heif` feature of `aurea-media`, which is off by default |
| Images | GIF (still frame), HEIC/HEIF, ICO | Planned; the media service does not decode them as stills yet |
| Images | Animated GIF/WebP/APNG | Planned; the media service has an animation decoder, Conspectus does not use it yet |
| Images | SVG | Planned (pure-Rust renderer to be chosen) |
| Images | Camera RAW | Later, through a maintained system library behind an adapter |
| Text | Plain text of any extension (logs, source code, Markdown, JSON, CSV, configuration files) | Works: shown as text, UTF-8 or Latin-1, up to 16 MiB; Markdown is not rendered |
| Text | RTF | Candidate; not decided |

Office files, as a read-only preview. The readers exist in `aurea-conspectus-office` (43 tests) and `aurea-conspectus-layout` (28 tests) turns what they read into PDF pages that the PDF back end draws. The application window that connects the two does not exist yet, so nothing is visible to the user:

| Format | Plan |
|---|---|
| Word (`.docx`) | **Reader works:** paragraphs, headings (found by style name, so translated Word files work), bold/italic/underline/strike, lists (bulleted or numbered), tables, page breaks, page size and margins; pictures, charts and drawings become labelled placeholders. Not read: headers, footers, footnotes, comments, text boxes, fonts and sizes defined by styles. `.odt`: planned |
| Spreadsheets (`.xlsx`, `.csv`) | **Reader works:** visible sheets, shared and inline text, numbers shown with their format (decimals, percent, thousands, dates as ISO 8601), booleans, errors, column widths; formulas show the result Excel stored and are not recalculated; merged cells, charts and pictures are not shown. CSV: delimiter guessed, quotes, UTF-8 or Latin-1. `.ods`: planned |
| Presentations (`.pptx`, `.odp`) | Recognised; reader not started. One slide per page: text, shapes and images |
| Password-protected Office files | Same password dialog as PDF; encrypted Office packages need their own decryption work |

Be clear with users: this is a faithful-as-possible *preview*, not Word or Excel. Layout can differ from the original, and anything Conspectus cannot draw (macros, complex charts, some fonts and effects) is shown as a labelled placeholder, never silently dropped. Legacy binary formats (`.doc`, `.xls`, `.ppt`) are not planned. LibreOffice is not bundled and not used behind the scenes, because of the Rust-only rule and the no-third-party-applications scope of the image.

Not opened, by decision: video and audio (Visio and a future audio application), archives and other binary files. Such a file gets a plain "this file type is not supported" message and is never shown as garbled text.

## Parity with macOS Preview

Conspectus follows what Preview does on macOS, adapted to AureaOS (own themes, fonts and localization catalog; Wayland only). Status is honest: no row works for a person yet because the application has no window.

| Preview feature | Target | Status |
|---|---|---|
| Thumbnails sidebar / Miniature | Roma 1.0 | Not started |
| Contact sheet / Provini | Later | Not started |
| Table of contents / Indice | Roma 1.0 | Not started |
| Zoom, fit width/page, rotate, page navigation | Roma 1.0 | Core state done (`ViewState`); no window |
| Open password-protected PDF | Roma 1.0 | Done in the PDF back end (password dialog still needs the window) |
| Find in document / Cerca | Roma 1.0 | Not started |
| Text selection and copy | Roma 1.0 | Not started |
| Highlight, underline, notes | Roma 1.0 | Not started |
| Markup: shapes, text, sketch, signature | Later | Not started |
| Form filling | Later | Not started |
| Crop, adjust colour and size, instant alpha (images) | Later | Not started |
| Reorder, rotate, delete, insert, merge pages | Roma 1.0 | Library done (`aurea-conspectus-pages`, 19 tests); no window, no thumbnails to drag |
| Export to JPEG, PNG, TIFF, PDF; reduce file size | Roma 1.0 | Not started; Save as PDF from any document via the layout crate is the planned path |
| Encrypt PDF on export | Later | Not started |
| Slideshow | Later | Not started |
| Share | Roma 1.0 | Not started; goes through the platform share service |
| Print with preview and page ranges | Roma 1.0 | Settings validation done (`PrintSettings`, `PageRange`); CUPS back end and dialog not started |
| Import from scanner | Later | Not started; uses the scanners set up in System Settings (SANE) |

Printers and scanners are **not** managed in Conspectus. CUPS (printing) and SANE (scanning) are set up in the *Printers & Scanners* section of System Settings; Conspectus lists the devices configured there. Space-bar previews of files in the file manager are a separate feature: [Quick Look](../../architecture/AUREA-QUICK-LOOK.md).

## Architecture

- `Aurea-Conspectus/aurea-conspectus-core` — no window, renderer or printer. File type detection, image and text documents, view state (page, zoom, rotation), print settings and page ranges.
- `Aurea-Conspectus/aurea-conspectus-pdf` — the PDF back end. It implements the core's `PageSource` contract (page count, page size, render a page at a scale) and is the only crate that knows `hayro`. Pages are limited to 64 megapixels and 16384 pixels a side.
- `Aurea-Conspectus/aurea-conspectus-office` — reads CSV, Excel and Word files into a plain model (sheets of formatted cells; paragraphs, tables, placeholders). It never runs macros, follows links or loads external data. Packages are limited to 256 MiB and each part to 128 MiB after decompression; a sheet may hold 4 million cells; XML entity declarations are ignored, so entity bombs cannot grow.
- `Aurea-Conspectus/aurea-conspectus-layout` — lays Word documents, workbooks (CSV and Excel) and plain text out as PDF pages. The PDF is the one interchange form: the same pages are viewed (by the PDF back end), printed (the PDF goes to CUPS) and saved ("Save as PDF" is the file itself). Text is searchable and copyable. The caller supplies the fonts (the application gets them from the AureaOS font service; TrueType outlines only, no `.otf`/CFF yet) and every word the layout writes on a page ("image", "chart"), so nothing is hard-coded. Limits: justified text is set left-aligned, table columns are equally wide, a table row taller than a page is cut, only the first line of a spreadsheet cell is shown and longer text is cut at the cell edge, whole fonts are embedded (larger files than a subset), and a conversion stops at 5000 pages and says so.
- `Aurea-Conspectus/aurea-conspectus-pages` — page operations on PDF files (`lopdf`, pure Rust): rotate, delete, reorder, extract, insert pages of another document and merge. One call, `arrange`, covers reorder/delete/extract. The page tree is rebuilt flat after every page gets the size and rotation it inherited, so pages look the same afterwards; a refused operation changes nothing. Password-protected files open with the password and are written back **without** protection (encrypting on export is a separate feature). Limits: annotations on moved pages are kept only as far as `lopdf` keeps them; bookmarks (outline) are not renumbered yet; no page-labels handling. 19 tests in `tests/pages/`, read back with the real PDF renderer.
- `Aurea-Conspectus/aurea-conspectus-viewer` — what a window needs between a document and the screen, without a window or a drawing library: pages stacked for continuous scrolling (centred, gap and margin, rotation), scrolling kept inside the content, zoom that keeps the point under the pointer in place, a cache of drawn pages with a byte budget (least recently used out; a stand-in at the nearest scale while the right picture is drawn) and the composition of one frame of premultiplied BGRA pixels, ready to hand to `aurea-app-window`. Everything is in device pixels. 19 tests in `tests/viewer/`. Limits: one page per row (no two-page or single-page mode yet); no text, buttons or sidebar, which need the shared UI painting layer that does not exist yet.
- `Aurea-Conspectus/aurea-conspectus-app` — the Conspectus window, built on the shared `aurea-app-window` (window model and Wayland back end) and `aurea-ui-paint` (drawing and text), so it shares its plumbing with every AureaOS application. Binary `aurea-conspectus [file.pdf]`. It opens a PDF, an image (JPEG, PNG, BMP, TIFF, WebP, AVIF), plain text, a CSV file, a Word (`.docx`) or an Excel (`.xlsx`) document in continuous scroll with a top bar (file name, "page / pages", minimize/maximize/close when the window draws its own frame, drag to move, double click to maximize). Pages are drawn on a worker thread and the window never waits for them; colours come from the AureaOS theme tokens and follow the system light/dark setting live; every word comes from the localization catalog (`ConspectusText`, six languages). A password-protected PDF shows a password card (dots, Enter to open, Esc to cancel, wrong-password line; the typed text is wiped after use and never logged). Keys: Space / Page Up / Page Down / arrows scroll and step through pages, Home / End, Ctrl+plus / Ctrl+minus / Ctrl+0 (actual size) / Ctrl+8 (fit width) / Ctrl+9 (fit page) zoom, Ctrl+wheel zooms at the pointer, Ctrl+R / Ctrl+L turn the document, Ctrl+W / Ctrl+Q close. 83 tests in `tests/app/` (pages, scrolling, zoom, worker, keys, password card, bar, opening, and whole-window runs of events and painting); the binary was also started against a headless Weston and stayed up. **Not verified:** real keyboard and pointer input on a real compositor, HiDPI, AureaOS hardware. Printing: Ctrl+P opens a print card over the page (Up/Down choose the printer, Tab moves between controls, Enter prints, Esc cancels; copies, page range such as `1-3, 5`, two-sided, landscape). It lists the printers the system has through the shared `aurea-print-client` and sends the document as PDF to CUPS; a password-protected PDF is printed from an unprotected copy made in memory. An image prints as one A4 page made from it (`layout_image`: portrait or landscape to suit the picture, fitted inside 12.7 mm margins, centred, proportions kept, transparency over white, pixels stored losslessly); without a print service the card says it is not available. Network printers set up in System Settings appear in the list marked as such, and one that the service reports unreachable is shown but cannot be chosen. Language comes from the session (`LC_ALL`, `LC_MESSAGES`, `LANG`, as in the Terminal and the Shell; read when the window starts, no live change yet because the system has no cross-process language API for applications); every colour comes from the theme tokens (a token the theme lacks is drawn magenta, and a test keeps that from happening), and reduced transparency removes the card scrim and shadow; high-contrast overrides are not applied yet because the token resolver only has the base light and dark values. Sending blocks the window while the service answers (local socket, normally instant). **Not tried against a real CUPS.** Paper: "Automatic" (the printer's own paper) or one of A4, A3, A5, Letter, Legal, offered only when the chosen printer lists it (Up/Down/Left/Right or a click step through them; changing printer drops a size the new one lacks). Not done: scale other than fit, print preview, job progress. Text, CSV, Word and Excel are laid out into PDF pages first (on opening, on the interface thread, so a very large file makes the window wait), with the catalog's primary face and its bold and italic; the catalog has no monospace role yet, so monospace text uses the regular face. Images are drawn on white at the asked scale (pixels averaged when shrinking, interpolated when enlarging). Password-protected Word and Excel files say that reading them is not available yet; PowerPoint is recognised but not shown. Ctrl+O asks the system for a file through the shared `aurea-file-chooser-client` (XDG FileChooser portal, on its own thread so the window never waits; the title and filters follow the session language; cancelling changes nothing, and without the portal the bar says so). A file dragged onto the window opens (the first one; the page dims and a card says "Drop to open" while the drag is over the window; only file drags are accepted, through the shared window model). Limits: no search or selection, no thumbnails sidebar, no annotations, no icons; square corners for a window that draws its own frame on the bottom; fonts and emoji come only from the AureaOS font service (`aurea-font-client` catalog snapshot, live-replaced on a new generation, with the system glyph and emoji fallback through `aurea-ui-paint`'s `TextRunManager`); the window never scans font directories and, without the service, says so and stops. The system typography preference is not applied yet (the catalog's primary face is used).
- Planned: a print back end crate (the Wayland application crate now exists). They depend on the core, never the reverse.
- Images use the existing `aurea-media` decoder under its limits; decoding runs on a worker, never on the interface thread.

### Decisions recorded

- **Rust only.** The PDF reader must be Rust. Candidates that wrap C or C++ libraries (PDFium, MuPDF) are not considered. A pure Rust renderer such as `hayro` (0.10.0, Apache-2.0 OR MIT, no unsafe code, CPU only) is the selected candidate.

  **Evaluation, 30 December 2026 (scratch program outside the repository, release build, x86_64 sandbox):** three generated PDFs (a three-page ReportLab file with accented text, vector shapes and transparency; a pdfLaTeX page with maths; a LibreOffice page with bold/italic text and a table) opened in under 0.2 ms and rendered at 150 % in 3–7 ms per page. Text, accents, the euro sign, maths symbols, tables, transparency and vector fills looked correct. **Not yet tested:** scanned/image-only files, encrypted files, CJK text, forms and annotations, very large files, and speed on the Lenovo 330-15AST. The back end stays behind the page-source contract so it can be replaced.
- **Printing** is expected to produce a PDF and hand it to CUPS, in line with the planned printer management tool. The printer list and queue belong to that tool, not to Conspectus.
- **Honest controls.** A control whose service is missing (no printer, no PDF back end) is not shown as working.
- **Localization and appearance.** All user-facing text goes through the localization catalog; the window follows the AureaOS theme and fonts. The core contains no user-facing strings except error `Display` text, which the application must map to catalog entries.

## Tests

`aurea-conspectus-core/tests/core/` (35): detection, image, text, view, print, raster pages. `aurea-conspectus-pdf/tests/pdf/` (11): opening and drawing PDFs built inside the tests, and password-protected PDFs (AES-128, AES-256, owner password only). `aurea-conspectus-layout/tests/layout/` (28): the layout is drawn with the real PDF back end and the pixels are checked (margins, page size, headings, lists, tables, alignment, wrapping, page limit). They need a TrueType font on the machine (Liberation, DejaVu or Noto) and are skipped with a message when there is none.
