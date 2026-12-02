<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Linux Naming and Filesystem Conventions

## Purpose

AureaOS is a Fedora-based Linux distribution and desktop environment. Its components must integrate as good Linux citizens: use established Linux, systemd, Wayland, XDG and freedesktop.org names and locations wherever those conventions apply.

AureaOS branding belongs in product identity, user-visible names and genuinely project-owned interfaces. It must not replace standard names for shared concepts, file formats, protocols, directories, service roles or desktop metadata.

This document is the naming and filesystem policy for existing components and all future work. It describes the target conventions; it does not claim that every integration listed below is already implemented.

## Core naming rules

1. **Prefer the standard name first.** Use the exact names defined by Linux kernel interfaces, Fedora packaging, systemd, Wayland protocols, XDG specifications and freedesktop.org standards.
2. **Brand only what AureaOS owns.** Use the `aurea-` prefix for AureaOS-specific executables, services, libraries, configuration namespaces and private APIs when a collision-free name is needed. Use `aureaos` for the distribution ID and product identity.
3. **Do not rename standard concepts.** A desktop entry remains a desktop entry; a user configuration directory remains `~/.config`; an Xcursor theme remains an Xcursor theme. Do not invent AureaOS-only replacements for established mechanisms.
4. **Use canonical spelling and case.** Linux paths are case-sensitive. System paths and machine-readable identifiers should use lowercase ASCII, with hyphens for multiword names unless the relevant specification prescribes another exact spelling. Preserve exact case where a specification requires it (for example, desktop theme directory names and user-visible product names).
5. **Keep one canonical name.** Compatibility aliases may be provided at interoperability boundaries, but must resolve to one canonical implementation and must not create parallel configuration or behavior.
6. **Names must describe function, not implementation history.** Do not preserve temporary names such as `new-`, `legacy-`, `test-`, `v2-` or technology names after the underlying design has changed.
7. **Never change a standardized name by guesswork.** Check the relevant specification and Fedora package/file conventions before adding or renaming an installed object.

## Linux filesystem layout

Use the Fedora filesystem layout and package ownership conventions:

| Object | Canonical location / convention |
|---|---|
| Distribution identity | `/usr/lib/os-release`; `ID=aureaos`, `ID_LIKE=fedora` |
| User-facing commands | `/usr/bin/<command>` |
| Private implementation helpers | `/usr/libexec/aureaos/<helper>` (or a Fedora-approved component-specific libexec directory) |
| Vendor systemd units | `/usr/lib/systemd/system/<unit>` |
| Local administrator systemd overrides | `/etc/systemd/system/<unit>.d/` |
| System-wide application entries | `/usr/share/applications/<app-id>.desktop` |
| Application icons | `/usr/share/icons/<theme>/<size>/<category>/<icon-name>.<ext>` |
| Icon theme metadata | `/usr/share/icons/<theme>/index.theme` |
| Cursor themes | `/usr/share/icons/<theme>/cursors/<xcursor-name>` |
| Application metadata | `/usr/share/metainfo/<app-id>.metainfo.xml` |
| Shared MIME definitions | `/usr/share/mime/` |
| System configuration | `/etc/<component>/` |
| Vendor read-only data | `/usr/share/<component>/` |
| Variable state | `/var/lib/<component>/` |
| Logs | systemd journal by default; dedicated files only when required |
| Runtime sockets and transient state | `$XDG_RUNTIME_DIR` |
| User configuration | `$XDG_CONFIG_HOME` (default `~/.config`) |
| User data | `$XDG_DATA_HOME` (default `~/.local/share`) |
| User cache | `$XDG_CACHE_HOME` (default `~/.cache`) |
| User state | `$XDG_STATE_HOME` (default `~/.local/state`) |
| User applications | `$XDG_DATA_HOME/applications/` |
| User autostart | `$XDG_CONFIG_HOME/autostart/` |

The exact location must follow the relevant Fedora packaging policy and upstream specification. Do not use `/usr/local` for files installed and owned by the AureaOS distribution package; that hierarchy is reserved for local administrator-installed software. Do not write persistent application state into the source tree, current working directory, `/tmp` or `/run`.

## Executables, services and systemd

- Use lowercase hyphenated executable names, for example `aurea-desktop` and `aurea-live-session`.
- Public commands belong in `/usr/bin`; private session helpers belong in `/usr/libexec/aureaos`.
- Use the standard systemd unit suffixes: `.service`, `.socket`, `.target`, `.timer`, `.path`, and so on.
- Name a project-owned unit by its actual role, with the AureaOS prefix where necessary to avoid collisions (for example, `aurea-desktop.service`). Do not create private substitutes for standard systemd targets or services.
- Vendor unit files are installed in `/usr/lib/systemd/system`; `/etc/systemd/system` is for administrator configuration, enablement links and overrides. Use systemctl and systemd's native enablement/masking mechanisms rather than hand-invented service discovery.
- Use documented unit dependencies and ordering. Do not use a custom startup daemon when a native systemd unit or target expresses the lifecycle correctly.
- Use the journal for service diagnostics. Do not create permanent debug-log files by default.

## Wayland, XDG and freedesktop interoperability

- Use standard Wayland protocol/interface names and standard protocol XML wherever a protocol exists. Project-specific protocols must be namespaced, documented, versioned and capability-scoped.
- Set session metadata using the standard XDG environment variables and values. `XDG_SESSION_TYPE=wayland` identifies the session; `XDG_SESSION_DESKTOP` and `XDG_CURRENT_DESKTOP` identify the desktop environment using the established desktop identifier conventions.
- Install desktop launchers as valid Desktop Entry files with reverse-DNS application IDs where applicable. Use standard keys such as `Name`, `Exec`, `TryExec`, `Icon`, `Type`, `Categories`, `MimeType` and `StartupWMClass` only with their specified meanings.
- Use AppStream component IDs and metainfo locations for application metadata.
- Use shared-mime-info MIME types and standard `mimeapps.list` association behavior. Do not invent private file-type identifiers when a registered MIME type exists.
- Use XDG user directories and respect `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_CACHE_HOME`, `XDG_STATE_HOME` and `XDG_RUNTIME_DIR`. Never hard-code `~/.config` or `~/.local/share` when the corresponding variable is set.
- Use XDG Autostart for user-session applications where appropriate; use systemd units for system/session lifecycle services.
- Use Desktop Notifications and XDG Desktop Portal interfaces for application-facing notifications and privileged desktop capabilities. Do not expose private shell internals as a substitute.

## Themes, icons, cursors, fonts and artwork

- Follow the freedesktop icon theme specification for theme directory structure, `index.theme`, inheritance, icon lookup and scalable/fixed-size directories.
- Use standard icon names for standard actions and objects (for example, `folder`, `user-home`, `document-open`, `edit-copy`, `dialog-warning`, `user-trash`). AureaOS may supply its own artwork for those names. Use `aurea-*` names only for genuinely AureaOS-specific product icons.
- Use standard Xcursor cursor role names and aliases (for example, `left_ptr`, `default`, `pointer`, `text`, `crosshair`, `wait`, `progress`, `not-allowed`, `grab`, `grabbing`, `move`, `ew-resize`, `ns-resize`, `nwse-resize`, `nesw-resize`). Map aliases to the same semantic artwork; do not invent nonstandard names where a standard role exists.
- Theme names are product-owned identifiers and may be branded (for example, `AureaOS-Light` and `AureaOS-Dark`), while the theme format, paths and cursor names remain standard.
- Install fonts in standard font directories and provide valid fontconfig metadata/cache integration. Never use a private font lookup mechanism where fontconfig already provides the required behavior.
- Keep source artwork and build-time generators in the repository; install only the runtime assets required by the desktop.

## Configuration and identifiers

- Configuration files use the format and location defined by the relevant subsystem (systemd, fontconfig, GTK settings where applicable, XDG, MIME, portals, etc.).
- Project-specific configuration belongs under `/etc/aureaos/` for system policy or `$XDG_CONFIG_HOME/aureaos/` for per-user preferences.
- Use stable, documented, lowercase identifiers for machine interfaces. Use reverse-DNS IDs for applications and D-Bus well-known names/interfaces (for example, `org.aureaos.Desktop`) when those standards require them.
- Use standard D-Bus interfaces before adding a private interface. Private D-Bus names must use the `org.aureaos` namespace and document ownership, activation, permissions and compatibility.
- Environment variables are uppercase with an `AUREA_` prefix only when they are genuinely project-specific. Do not shadow or redefine standard `XDG_`, `WAYLAND_`, `DBUS_`, `SYSTEMD_` or kernel environment variables.

## Dependency and compatibility principle

AureaOS must use Fedora's supported packages, system libraries, kernel interfaces and service managers for their intended roles. It must not duplicate functionality already provided by Linux, systemd, Mesa, libinput, udev, libseat, fontconfig, D-Bus, XDG or freedesktop components without a documented technical reason.

AureaOS is Wayland-native. Xcursor and other inherited freedesktop asset formats are compatibility formats, not a requirement to install or run an X11 server or XWayland.

## Existing-code audit and migration policy

Before adding a new installed object or renaming an existing one:

1. Search the whole repository for the current name, path, environment variable, service reference, package manifest, installer rule, documentation and validation assertion.
2. Identify the governing Linux/Fedora/XDG/freedesktop specification and its exact canonical name.
3. Classify the object as standard, AureaOS-owned, compatibility alias or obsolete.
4. For a nonconforming AureaOS-owned object, define one canonical target and a migration plan covering producers, consumers, packaging, upgrades, user configuration and rollback.
5. Keep compatibility aliases only where existing user data or external applications need them; document a removal policy.
6. Update source, image staging, unit files, desktop metadata, documentation and validators together as one coherent change block.
7. Do not mass-rename files or public identifiers solely for visual consistency. Preserve public APIs unless a deliberate versioned migration is justified.

The first audit targets the Live image installation paths and systemd unit placement, executable paths, XDG session metadata, icon-theme metadata, cursor aliases, application IDs and user configuration storage. The audit must report confirmed deviations separately from decisions that still require checking against Fedora packaging policy.

## Scope and status

This is a binding engineering convention for future AureaOS work. It is not evidence that every listed path or integration has already been migrated. The repository's implementation and the Fedora 45 target image must be audited in batches, with compatibility preserved and validation performed after each complete migration block.
