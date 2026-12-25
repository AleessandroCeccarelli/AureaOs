<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Clipboard IPC protocol — superseded

> **Obsolete design. Do not implement or extend this protocol.**

This document describes a former AureaOS-specific Clipboard IPC architecture. It is retained temporarily as historical context only and is not part of the current system contract.

The current architecture has one live Clipboard endpoint: the Wayland compositor's legacy compositor backend data-device implementation. Applications publish and request MIME-typed selections through the standard Wayland protocol. There is no AureaOS Clipboard Unix socket, private application SDK, parallel provider, or Clipboard-specific permission-consent workflow for ordinary Copy/Paste.

Clipboard History is not part of the core Clipboard. Any future history feature must be proposed and designed as a separate optional component, without reintroducing this protocol or duplicating ownership of the live selection.

The authoritative design is [AUREAOS-CLIPBOARD-AND-HISTORY.md](AUREAOS-CLIPBOARD-AND-HISTORY.md).
