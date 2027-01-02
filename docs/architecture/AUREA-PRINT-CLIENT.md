<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- AureaOS — Print Client -->
<!-- Copyright (C) 2026 Alessandro Ceccarelli -->

# Print Client

- Status: API foundation (`Aurea-APIs/aurea-print-client`, 17 tests). Tested against a scripted print service on a Unix socket; **not yet tried against a real CUPS**, and nothing is verified on AureaOS.
- Decision (30 December 2026): CUPS is the printing service. Printers are installed and managed in the Printers & Scanners section of System Settings; applications only use them.

## What it is

One shared API through which every AureaOS application — and third-party ones — lists printers and prints. An application hands it a finished **PDF** and the user's choices; CUPS does the rest. PDF is the interchange form, which is also why Conspectus lays text, Word and Excel out as PDF first.

| Call | What it does |
|---|---|
| `PrintClient::system()` | The client of the running system, acting for the logged-in user |
| `printers()` | Printers with name, description, location, state, whether they accept jobs, colour, two-sided, paper keywords, and which one is the default |
| `default_printer()` | The default queue name, or `None` |
| `submit(request, pdf)` | Sends the PDF; returns the job number |
| `job(id)` / `cancel(id)` | Follows or cancels a job |

`PrintRequest` carries copies (1–999), one or two sided (long or short edge), orientation, paper keyword, 1-based page ranges, collation and scale (default, fit, or 10–400 %). The request is validated before anything is sent; a bad request never reaches the service.

## How it talks

- IPP 2.0 over HTTP on CUPS's **local Unix socket** (`/run/cups/cups.sock`) only. It never opens a network connection, and it does not read `CUPS_SERVER`.
- **Network printers** reach applications as CUPS queues: CUPS talks to the printer (IPP, IPPS, raw socket, LPD, a queue shared by another computer), the client only talks to CUPS. Each `Printer` says how it is reached (`connection`: `Local`, `Network`, `Unknown`, from the queue's `device-uri` scheme, else the `printer-type` remote bit) and whether the service reports it unreachable (`offline`, from `printer-state-reasons`: `offline-report`, `connecting-to-device`, `shutdown`). Finding and adding network printers (DNS-SD, IPP Everywhere) belongs to System Settings.
- Written in Rust with the standard library only: no libcups, no C code.
- Queue names go into the request path, so they are restricted (no spaces, `/`, `#`, `?`, `%`, control characters); the document must start with `%PDF-`; answers are read with size limits, and a malformed or hostile answer is refused instead of followed.
- It does not install, remove or configure printers, and it has no print dialog: the dialog belongs to each application's own window (Conspectus builds its own on this API).

## Not done

- Printer installation and status pages (System Settings).
- Authentication prompts for printers that need a password.
- Reading what a printer supports beyond paper, sides and colour (resolution, trays, finishing).
- Watching the queue for changes; a caller polls `job()`.
- A test against a real CUPS.
