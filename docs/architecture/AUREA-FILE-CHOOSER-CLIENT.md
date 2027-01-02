<!-- SPDX-License-Identifier: GPL-3.0-or-later -->
<!-- AureaOS — File Chooser Client -->
<!-- Copyright (C) 2026 Alessandro Ceccarelli -->

# File Chooser Client

- Status: API foundation (`Aurea-APIs/aurea-file-chooser-client`, 10 tests). Tested against a fake portal on a private D-Bus; **not yet tried against a real desktop portal**, and nothing is verified on AureaOS.

## What it is

One shared way for every AureaOS application — and third-party ones — to ask the user for a file. The application describes what it can open (a title in the user's language and file-type filters); the system shows its own chooser and the application receives only the path the user picked. Applications never draw a file chooser of their own and never browse the disk to find files.

It speaks the standard XDG `org.freedesktop.portal.FileChooser` portal (`OpenFile`), the same channel GTK, Qt and Flatpak applications use, so the chooser is the system's and keeps working when file access becomes scoped (see the privacy and access-control architecture: user-selected file scopes, not broad path trust).

## Use

| Call | What it does |
|---|---|
| `PortalFileChooser::session()` | The chooser on the user's session bus |
| `FileChooser::open(&OpenRequest)` | Waits for the user: `Choice::Chosen(path)` or `Choice::Cancelled`; an error only when the portal is missing, refuses, or answers nonsense |
| `file_uri_to_path(uri)` | The local path a `file://` URI names; other schemes, other hosts and escaped NULs are refused |

The call blocks until the user answers, so an application makes it from a worker thread. Applications take the `FileChooser` trait, not the portal, so tests can answer without a desktop. Requests are checked before anything is sent (title length, no NUL, filters with at least one pattern); each request has its own token.

## Not done

- Choosing several files, choosing a folder, saving (`SaveFile`), and a default folder or current file.
- A parent-window hint (`wayland:` handle through xdg-foreign): the chooser is modal but not attached to the window.
- A test against a real portal, and Aurea-specific scoped file portals (still planned).
