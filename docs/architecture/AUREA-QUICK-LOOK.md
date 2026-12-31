<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- AureaOS — Quick Look -->
<!-- Copyright (C) 2026 Alessandro Ceccarelli -->

# Quick Look

- Status: API foundation (`Aurea-APIs/aurea-quicklook`, 17 tests). No preview window, no Fides integration and no media playback yet; nothing is verified on AureaOS.
- Product decision (30 December 2026): as on macOS, selecting a file and pressing the Space bar shows a preview of it; pressing Space or Esc puts it away. It works for images, text, audio and video, and also for PDF and office documents.

## Behaviour

| Situation | Result |
|---|---|
| Space on a selection in the file manager | Preview opens on the first selected item |
| Space or Esc while the preview is open | Preview closes |
| Left / Up, Right / Down while it is open | Previous / next selected item; stops at the ends |
| Arrows in the file manager while the preview is open | The selection moves there and the preview follows it |
| Selection becomes empty | Preview closes |
| Space while a text field has the keyboard (rename box, search field) | Types a space; Quick Look is not triggered |
| Other keys while open | Passed to the file manager |

A folder or a file of a kind Quick Look does not know gets an **information card** (name, size, type, dates), never an error and never garbled content.

## What each kind shows

| Kind | Today | Shown by |
|---|---|---|
| Image (JPEG, PNG, BMP, TIFF, WebP; AVIF with the `heif` feature) | Content | Conspectus image pipeline |
| PDF | Content, first page, page navigation | Conspectus PDF back end |
| Text | Content | Conspectus text layout |
| Word, spreadsheet (CSV, Excel) | Content, as the read-only office preview | Conspectus office readers and layout |
| Presentation | Information card ("no reader yet") | — |
| Audio, video | Information card ("media playback is not ready") | Media service playback when it exists; Visio is the default video application |
| GIF, HEIC, SVG, ICO, RAW | Information card until the media service decodes them | — |

Rules:
- What is shown is decided by `aurea_quicklook::support(kind)`. When playback or a reader arrives, that table changes and nothing else does.
- The interface must not draw play buttons, scrubbers or page controls for a card that cannot use them: a service that is not available is never shown as working.
- The file kind comes from the file's first bytes, never from its name alone. The name only separates audio from video in containers that hold both (Ogg, Matroska, MP4).
- ZIP packages (Word, Excel, PowerPoint) are told apart by reading the package; the file manager reads the whole file for that, off its interface thread.

## Architecture

- `aurea-quicklook` (API crate): `classify`, `classify_package`, `support`, `QuickLookItem`, and the `QuickLook` state machine (`press_space`, `handle_key`, `selection_changed`). It has no window, no file access and no rendering; third-party file managers can use it as is.
- The preview window is a small separate window drawn with the Conspectus pipeline; the file manager only asks it to show an item. It offers "Open" (default application: Conspectus for documents and images, Visio for video) and "Share" (Aurea Share).
- Rendering never runs on the interface thread, shows the first page or the first screenful only, and is cancelled when the preview closes or moves to another item.
- Fides is the first caller. Space must not be intercepted as a global shortcut; it belongs to the file manager (see the keyboard shortcut policy).

## Safety

Preview opens files read-only and never runs anything inside them: no macros, no scripts, no links followed, no external data loaded. The same size and decompression limits as Conspectus apply. A damaged file gives an information card with the reason.

## Accessibility and localization

The window announces the file name and "n of total". Every word on screen, including the reasons on information cards, comes from the localization catalog; the API returns reasons as codes (`Unavailable`), not sentences.

## Open points

- Preview window and Fides integration.
- Media playback (GStreamer is the selected framework; see the media service document).
- Remember window size per kind; zoom controls inside the preview.
- Whether to also offer a Windows-style alternative binding. Space only for now, as on macOS.
