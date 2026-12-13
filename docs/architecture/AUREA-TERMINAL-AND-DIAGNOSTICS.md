<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Aurea Terminal and System Diagnostics

## Status

Product and architecture direction for Roma 1.0. AureaOS contains a command-line diagnostic collector (`aurea-diagnose`) and recovery TTY foundations. Aurea Terminal's modular core/runtime is now under active implementation and includes PTY/session management, screen and scrollback models, selection/export, search primitives, completion, tabs, preferences, a shared Clipboard bridge, and semantic commands/shortcuts. The native application shell, visible menus, command dispatch, integrated diagnostic center and full end-to-end workflows remain separate integration work. See [Aurea Terminal Implementation](AUREA-TERMINAL-IMPLEMENTATION.md) for the current technical status.

The implementation architecture, dependency evaluation and delivery acceptance criteria are maintained in [Aurea Terminal Implementation](AUREA-TERMINAL-IMPLEMENTATION.md). That document is the implementation source of truth; this document continues to define the broader Terminal and Diagnostics product boundary.

## Product role

Aurea Terminal is the native terminal application for advanced users, developers and administrators. It provides a familiar interactive shell while following AureaOS Human Interfaces, security boundaries and accessibility requirements.

Aurea Terminal is not required for ordinary desktop operations. Settings, Wallet, networking, updates, files and other everyday tasks must have graphical workflows.

Terminal and diagnostics are related but separate capabilities:

- Terminal provides an interactive command-line session.
- Aurea Diagnostics provides guided, read-only system inspection and report collection.
- The terminal may launch diagnostic commands, but diagnostics must also be available through a friendly graphical entry point without requiring shell knowledge.

## Terminal requirements

- Native Wayland desktop application, Rust-first and modular.
- Start the user's configured login shell through a PTY; do not implement a private shell language.
- Support multiple tabs and windows, scrollback, selection, copy/paste, search in output, font scaling and accessible keyboard navigation.
- Respect system theme, typography, reduced motion and localization.
- Preserve normal shell behavior and standard CLI compatibility.
- Clearly distinguish user commands from commands requiring elevated privileges.
- Never silently run commands as root; use the standard system authorization flow and show the requested operation.
- Do not capture or upload terminal contents to Aurea Intelligence by default.
- Terminal content sent to AI must be explicitly selected by the user, previewed and disclosed.

The terminal emulator, PTY/session lifecycle, shell process, profile/settings and UI presentation must be separate modules. Avoid putting process management or PTY I/O in the UI event loop.

## Terminal data integrity and session history

The terminal must not impose an arbitrary line-count limit on selection, copy, or session export. Copying ten lines and copying a thousand lines must follow the same user-visible operation and must never silently truncate the selected text.

This requirement is distinct from scrollback retention and from the Wayland clipboard transport:

- **Selection and copy:** preserve the complete selected UTF-8 text, including line breaks, Unicode, combining marks and emoji. Do not truncate by line count. Apply explicit byte/resource safeguards only where required to protect the session, and report failures instead of silently shortening content.
- **Clipboard transfer:** use Wayland data-device source transfer with non-blocking, incremental writes. Do not block the UI/event loop while a receiving application consumes clipboard data. Handle receiver closure, partial writes and cancellation.
- **Scrollback:** use a configurable, resource-aware history policy. Keep visible history independent from the copy limit: retention policy must never truncate text that is still available in the selected/exported session. A future disk-backed history may extend retention without unbounded RAM use.
- **Session export:** provide a complete plain-text export of retained session output, with clear indication if the user requests output older than the retained history. Export must not silently omit content.
- **Large selections:** process large copies and exports incrementally where practical. Memory pressure, I/O errors and clipboard cancellation must produce explicit feedback and must not freeze the terminal UI.
- **Session separation:** each tab owns its own PTY, emulator state, scrollback and process lifecycle. Copying or exporting one tab must not mix output from another tab.

The terminal is a normal Linux terminal first. It must not depend on ChatGPT, network access, a remote service or an AureaOS diagnostics UI to provide correct copy, paste, selection, scrollback and export behavior.

## Aurea Diagnostics

Aurea Diagnostics is a system-owned read-only inspection service with both graphical and CLI entry points. It reuses existing trusted system sources such as systemd, journal, kernel interfaces, udev, DRM inventory, Mesa/EGL/GLES package metadata and the existing Aurea desktop logs.

The existing `tools/iso/scripts/aurea-diagnose` collector gathers OS/kernel and boot state, failed units, Aurea desktop service and journal details, CPU, memory, block devices, PCI/USB inventory, network link/address state, rfkill, audio endpoints, libinput devices, installed firmware inventory, DRM devices and drivers, display connector status/modes and EDID byte counts (not EDID contents), graphics runtime packages, seat/logind status, SELinux denials and coredump indexes. It also captures root/live-filesystem mount and capacity, available power-supply and thermal-zone telemetry, active inhibitors, current-boot and previous-boot suspend/resume and device hotplug events when the journal is persistent, and the state of NetworkManager, udev, PipeWire and WirePlumber. Aurea Shield inventory includes installed Fedora ClamAV package versions, ClamD/FreshClam unit state, private socket presence and ownership, signature database file inventory, and the read-only result of the explicit ClamD profile check when the provisioning utility is installed. Journal sections are bounded; MAC addresses are redacted in network-link output. The timestamped report is written under `/var/log/aureaos/diagnostics`. It remains a read-only diagnostic snapshot, not a complete interactive terminal or a GUI diagnostics center. It can contain machine, hardware, network and power-state details; review it before sharing.

The next design should split reusable collection logic from presentation and provide:

- A concise system overview: OS build, kernel, session state, uptime and failed services.
- Hardware inventory: CPU, memory, storage, graphics, displays, audio, network and firmware/driver state, using available system interfaces.
- Boot and session timeline with clear timestamps and failure stages.
- Aurea Desktop health: shell/compositor state, output inventory, renderer summary and recent relevant errors.
- Suspend/resume and hotplug event history.
- Storage and memory capacity summaries without reading user document contents.
- A guided report generator with preview, redaction and explicit export/share.
- Copyable commands for advanced investigation.

Diagnostic collection must be bounded by time, output size and resource use. It must not read Wallet vault data, passwords, passkeys, browser history, personal documents or clipboard contents. Coredump collection should report metadata/index only by default; core contents require a separate explicit action and warning.

## Privacy and security

- Default diagnostics are read-only and do not modify system state.
- Privileged inspection uses a narrow system service or polkit-authorized helper; never grant the GUI blanket root access.
- Reports redact or omit secrets, access tokens, private keys, Wi-Fi credentials, network identifiers and personal paths where practical.
- Before sharing a report, show exactly what it contains and allow the user to remove sections.
- Do not automatically upload reports to Aurea Intelligence, GitHub or external services.
- Logs and reports must never contain Wallet secrets or raw authentication material.
- Destructive repair commands are not part of the read-only diagnostics capability. A future repair workflow must present a typed action, explain impact, request confirmation and use a system-owned API.

## Aurea Intelligence integration

Aurea Intelligence may explain a user-selected diagnostic report or selected terminal output. It receives only the explicitly selected content after disclosure. It must not silently inspect the terminal session, run arbitrary shell commands, or gain elevated privileges.

AI-proposed remediation must be translated into a typed, reviewable operation. Consequential changes require explicit confirmation and execution through the owning AureaOS service. A model must never execute arbitrary command strings with elevated privileges.

## Delivery sequence

1. Preserve and document the current `aurea-diagnose` behavior and privacy boundary.
2. Extract bounded diagnostic collection into reusable modules without changing the boot-critical path.
3. Add machine-readable diagnostic result types and a stable Aurea Desktop API contract.
4. Add a graphical Aurea Diagnostics surface with overview, sections, report preview and export controls.
5. Implement Aurea Terminal as an independent application with PTY lifecycle, tabs, profiles, scrollback and accessibility.
6. Connect terminal and diagnostics to the shared logging and system-status APIs.
7. Add explicit user-selected report explanation through Aurea Intelligence.
8. Validate unprivileged behavior, polkit prompts, report redaction, bounded collection, PTY lifecycle, suspend/resume and multi-monitor operation.

## Acceptance criteria

- [ ] A user can open a terminal without requiring administrator privileges.
- [ ] The terminal launches the configured user shell and does not replace standard shell behavior.
- [ ] Terminal I/O and process lifecycle never block the compositor.
- [ ] Core diagnostics are available graphically without terminal knowledge.
- [ ] Existing `aurea-diagnose` collection remains read-only and bounded.
- [ ] Diagnostic reports exclude credential vault contents and authentication secrets.
- [ ] Reports are previewed and redacted before export or sharing.
- [ ] Privileged inspection is narrow and explicitly authorized.
- [ ] AI can analyze only user-selected diagnostic/terminal content and cannot execute arbitrary privileged commands.

## Explicit non-goals

- No mandatory terminal use for normal desktop tasks.
- No GUI process running as root.
- No automatic terminal transcript upload.
- No unrestricted AI-to-shell bridge.
- No automatic sharing of system reports.
- No diagnostic path that accesses Aurea Secure Vault contents.
