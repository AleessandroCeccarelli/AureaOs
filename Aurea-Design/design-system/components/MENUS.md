<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Menu Specification

**Status:** Design specification
**Related rules:** `../../APP-DESIGN-GUIDELINES.md`

## Application menu bar

First-party desktop applications use the same familiar category names and order:

1. File
2. Edit
3. View
4. Navigate
5. Window
6. Help

Italian labels: File, Modifica, Visualizza, Vai, Finestra, Aiuto.

A category may be omitted only when it has no meaningful commands. Do not rename, reorder or replace shared categories with application-specific synonyms. Do not show empty menus.

## Command placement

Keep shared commands in stable locations across applications:
- Undo, redo, cut, copy, paste, select all: Edit.
- Layout, zoom, visibility and presentation: View.
- Location/search navigation: Navigate.
- Window arrangement and switching: Window.
- Documentation, support and version information: Help.

Application-specific commands belong in the closest relevant category. Contextual actions may also appear in right-click menus. Do not duplicate the same command under conflicting names.

## Menu item anatomy

**Every actionable menu row uses a Fluent interface icon on the left, followed immediately by its text label.** This applies consistently to application menu dropdowns, context menus and window menus; do not mix icon-only rows with text-only rows within the same menu family. The icon and label form one aligned hit target.

Use the same semantic icon for the same command everywhere. Initial mappings from the retained Fluent catalog include:
- Cut → `EditCut` (Fluent Cut).
- Copy → `EditCopy` (Fluent Copy).
- Paste → `Clipboard` (Fluent Clipboard; use only as the semantic paste affordance).
- Create Folder → `FolderNew` (Fluent Folder Add).
- Open Folder → `FolderOpen` (Fluent Folder Open).
- Delete → `EditDelete` (Fluent Delete).
- Settings → `PreferencesSystem` (Fluent Settings).

These are interface glyphs, not application identity marks. Resolve them through Human Interfaces semantic names; never hard-code upstream SVG paths in an app. The canonical command-to-glyph and category-to-glyph mappings live in `components/aurea-human-interfaces/src/menus.rs` as `MenuCommandPresentation` and `MenuCategoryPresentation`. The canonical command-label catalog lives in `components/aurea-human-interfaces/src/localization/menu_text.rs`; resolve labels through `MenuCommandPresentation::label(locale)` rather than embedding strings in applications. Both mappings are shared by first-party menu bars, contextual menus and window menus. Prefer the Regular variant for ordinary rows and Filled for selected/active emphasis where the component's state design calls for it. Keep a fixed icon column, consistent optical size and baseline; labels begin at the same x-position. Optional shortcuts align in a trailing column, and submenu/state indicators occupy their own trailing slots.

An item may also contain an optional shortcut, submenu indicator and checked/state indicator. Group related commands and avoid unnecessary separators.

### Keyboard shortcut labels

In every application menu bar dropdown (File, Edit, View, Navigate, Window,
Help and app-specific menus), render the command's assigned keyboard shortcut
in a dedicated trailing column, right-aligned consistently across all rows.
For example, the Italian Edit menu displays "Copia" on the left and "Ctrl+C"
on the right. Use the shortcut from the canonical
`MenuCommandPresentation.shortcut` metadata; never hard-code a second mapping
inside an application or renderer.

Show a shortcut only when that command actually has an assigned, supported
binding. Do not display guessed shortcuts, placeholders or disabled bindings
as if they worked. Keep the label visible for a disabled command only when the
shortcut remains a valid binding for that application and context.

Do not repeat shortcut labels in context menus. Context menus remain compact
and task-focused; the main application menus are the discoverability surface
for keyboard commands.

## Surface and appearance

Floating menus use a shared elevated surface with a subtle border, rounded corners and soft shadow. The design takes interaction cues from modern desktop conventions, but AureaOS must retain its own visual identity rather than reproduce another vendor's exact menu geometry, spacing, surfaces or animations. Aurea menus use the Aurea theme tokens, a slightly warmer neutral surface and a restrained Aurea accent for focus/selection; a very fine tricolour detail may appear only on branded surfaces, never as decoration on every row. A restrained translucent material may be used for menus detached from dense content, but menu text and icons remain crisp and high-contrast. Use shared material tokens only where the backdrop and compositor support them; otherwise use an opaque elevated surface. Avoid bright gradients inside menu rows.

## Behavior

Support pointer hover, keyboard focus, pressed, checked and disabled states. Arrow keys navigate; Enter activates; Escape closes the current menu level. Focus returns to the invoking control. Menus stay within screen bounds and open in predictable directions.

Context menus appear near the pointer when possible and expose actions relevant to the clicked object or surface.

## Application-owned context requests

A right-click inside an application surface belongs to the focused application,
not to the desktop background menu. The application (or its framework adapter)
must build a `ContextMenuModel` from its current selection, focused control,
service availability and permissions, then present it through the shared menu
presentation contract. The compositor must not inspect arbitrary client text,
file selections or private application state to guess which commands apply.

Use the supplied constructors (`for_text`, `for_file_item`,
`for_archive_item`, `for_volume`, `for_folder_background`) when their
capability model matches; otherwise construct a model from explicit
`MenuCommandItem` values and named sections. Disabled commands are
discoverability hints only. The owning service must revalidate the target,
permissions and current capability when a command is invoked.

The Desktop API now defines `ApplicationContextMenuRequest` and
`ApplicationContextMenuInvocation` as transport-independent contracts. A
request binds the menu model and global anchor to an authenticated
`ApplicationId`, rejects empty menus, more than 15 commands and duplicate
command identities, and exposes read-only accessors. The identity must be
resolved by the trusted service from the IPC peer; it must never be accepted
from an application-supplied identity field. The invocation records the
application and shared `MenuCommandInvocation` with ContextMenu origin.

These contracts are the typed boundary only. They do not yet provide an IPC
endpoint, application registration/subscription, compositor presentation
channel or asynchronous command reply. Those integrations must preserve the
authenticated caller identity and route the selected command back to the
requesting application. Do not describe this API contract alone as an
end-to-end application context-menu implementation.

The desktop background menu is shell-owned and uses
`ContextMenuModel::for_desktop_background`. It must not be reused for a file
manager selection or an application text field. Applications that do not yet
integrate the shared request/presentation path continue to own their own
Wayland popup and must not be intercepted by the compositor.

## Themes and accessibility

Use shared menu surface, border, shadow, typography and focus tokens. Expose menu roles, item names, checked state and shortcuts to assistive technology. Maintain readable contrast in both themes and support reduced transparency.


## Context-aware command availability

The shared Desktop API defines stable menu categories and semantic commands in `aurea_desktop_api::menus`. Menu bars and context menus must reference the same command identity; they must not implement separate copy/cut/paste behavior.

The context model is capability-driven:
- Text selection: Undo, Redo, Cut, Copy, Paste and Select All. Unsupported actions remain visible but disabled.
- File item: Open, Cut, Copy, Rename, Delete to Trash and Properties.
- Folder background: Paste, Create Folder, Refresh and Properties.

The application computes the context from its actual focused control, selection and permissions. A menu item being visible does not grant permission to execute it. The owning application revalidates the target and capability at activation time.

The menu model is independent of drawing and input toolkit. The shared UI implementation must provide hover, keyboard focus, pressed and disabled states, keyboard navigation, Escape dismissal, focus restoration, output-bound placement and both system themes.


## Runtime context-menu geometry

`ContextMenuModel` now separates `primary_items` from named secondary
`sections`. Primary commands are explicit model data and must never be inferred
from their position in a flattened list. The compatibility `items()` view
preserves the combined order for consumers that still need a linear sequence.
Sections carry semantic kinds (Open, FileActions, ArchiveActions, VolumeActions,
SurfaceActions, Properties, TextEditing), allowing the renderer to draw stable
separators and the primary command strip without reinterpreting command names.

`DesktopContextMenuLayout::at_with_model` consumes the structured model and
assigns one horizontal hit cell per primary action, followed by full-width
secondary rows. It preserves section identity in each row's
`DesktopContextMenuRegion`, inserts vertical spacing between groups, and
retains explicit Enabled/Disabled state. The explicit `at_with_items` entry point remains available for deliberately flat legacy layouts. Disabled rows
remain present for discoverability but cannot produce an activation from
pointer hit testing. The desktop-background constructor now uses the structured model directly. File, text-selection, archive and volume producers still need to supply their own capability-aware models before those richer layouts can appear on screen.

The current DRM artwork presenter now understands the row region: primary
action glyphs are centered inside their horizontal hit cells, while secondary
glyphs retain the aligned leading icon column. The legacy four desktop labels
are deliberately rendered only for legacy menu layouts, preventing unrelated
desktop labels from appearing on structured file/text/archive/volume menus.
Fluent assets for the current shared file-action catalog are preloaded for both
themes and supported output scales. Command-specific labels are now centralized in the Human Interfaces localization catalog for all seven currently supported locales (Italian, US/UK English, German, French, Spanish and Portuguese). `MenuCommandPresentation::label(locale)` is the shared lookup path. The runtime producer that supplies structured models to the compositor and dynamic label rendering remain open integration tasks.

The compositor-to-Shell interaction now carries the shared `MenuCommand`
identity directly. It no longer translates through a desktop-only command enum.
The `at` constructor preserves the four existing desktop-background actions through a structured SurfaceActions section. Selection-aware menu composition for file, text, archive and volume contexts remains separate integration work. The Shell closes the transient menu
and forwards commands to their owning service; this handoff alone does not
execute filesystem operations or imply that a service is connected.


## File manager and volume actions

The shared command catalog includes familiar, discoverable file-manager actions:
- **Open Terminal here** on folders and directory backgrounds, when the terminal
  service is available and the caller is authorized.
- **Extract here** and **Extract to…** on recognized archive formats when the
  archive service supports the format.
- **Compress to…** for supported file and folder selections.
- **Format…** and **Eject** on eligible volumes only.

Archive commands are modeled separately from ordinary file actions so the file
manager can expose them only for recognized archive items. Volume commands use
an explicit capability model. Formatting must remain disabled unless a trusted
storage service confirms that the target is eligible and the caller has the
required authorization. Before execution, the UI must show the exact device,
volume label, filesystem and destructive effect, require an explicit
confirmation, and route the operation through a privileged storage service.
Never format a mounted system/root volume or infer authorization from menu
visibility. Eject/unmount must also be coordinated with active users and
mounted filesystems.

These are shared command and presentation contracts; they do not claim that
terminal launching, archive operations or volume management are already
connected to their owning services.


## Windows 11 command ordering baseline

AureaOS adopts Windows 11's command hierarchy rather than copying every
application's menu verbatim. The current File Explorer guidance places the
everyday file actions (Cut, Copy, Paste, Rename, Share and Delete) in the
primary area. Object-specific actions follow, with related Open/Open with
commands grouped together. Less frequent actions and Properties remain lower
in the menu. Context menus must stay concise, and third-party extensions must
not interrupt built-in command groups.

For AureaOS file selections, the shared model order is:
- **Primary strip:** Cut, Copy, Rename, Share, Delete.
- **Open section:** Open and Open with.
- **File actions section:** Copy path, Pin to Quick Access, Create shortcut,
  Print (where supported), Open Terminal here, and Compress to… (where supported).
- **Properties section:** Properties.

Archive selections preserve the same primary actions, then offer Open/Open
with, Extract here, Extract to…, Copy path and Properties. Volume menus expose
Open, Share when supported, Eject, Format and Properties; Format remains a
privileged destructive action with a confirmation flow.

The primary actions are intended to be presented in the compact top command
strip, with the remaining actions in ordered menu sections. The current
semantic model establishes their sequence; the compositor's separate visual
primary-strip and separator rendering is still to be implemented.

For application menu bars, AureaOS keeps stable shared categories (File, Edit,
View, Navigate, Window, Help), but command contents and optional categories
remain application-specific. This follows Microsoft's guidance to choose a
menu bar when an application has enough categories, use contextual surfaces
for object-specific secondary commands, and expose frequent commands more
directly when practical. There is no single universal Windows app-menu command
sequence that should be imposed on every application.
