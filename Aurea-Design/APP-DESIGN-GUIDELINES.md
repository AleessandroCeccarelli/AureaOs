<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AureaOS Application Design Guidelines

**Status:** Design specification  
**Scope:** First-party AureaOS applications and compatible third-party applications  
**Canonical visual foundation:** `design-system/tokens/index.css`  
**Keyboard conventions:** `design-system/KEYBOARD-AND-COMMAND-CONVENTIONS.md`

## 1. Purpose

The system-wide ownership and integration rules are defined in [Visual Consistency and App Integration](VISUAL-CONSISTENCY-AND-APP-INTEGRATION.md). This document supplies application-level conventions beneath that shared contract.

AureaOS applications must feel like parts of one operating system and remain immediately understandable to people familiar with Windows 11 desktop software.

Windows 11 is the primary aesthetic reference. First-party applications share its visual grammar: neutral light/dark surfaces, familiar blue accent, restrained gradients, layered soft shadows, rounded geometry, subtle borders, selective translucent materials and short polished transitions. The canonical semantic tokens—not application-local palettes—supply the values.

macOS is the primary coherence and integration reference. First-party applications must feel and behave as parts of one system through shared components, consistent window chrome, common menus and commands, coordinated notifications, unified preferences, stable interaction states and deep access to shared OS capabilities. This is not limited to visual similarity: the same capability must have one authoritative provider and one public contract, rather than private app-specific copies.

KDE Plasma may inform selected functional choices such as dock behavior and desktop flexibility, without introducing a competing visual language.

These references guide design principles, not copying. AureaOS owns its artwork, branding, symbols, typography and implementation. Do not copy proprietary logos, artwork or exact branded assets, and do not move familiar controls or rename standard commands merely to appear different.

## 2. Core rules

- Preserve established desktop mental models wherever practical.
- Keep the same command in the same menu and use the same wording across applications.
- Use familiar keyboard shortcuts by default.
- Use shared components and semantic tokens.
- Keep window controls and title-bar behavior consistent.
- Prioritize readability over transparency, blur or decoration.
- Support keyboard, pointer, accessibility and both system themes.
- Do not imitate system-level UI inside ordinary applications.

## 3. Window structure

First-party windows use a shared structure with application identity, predictable title area, standard minimize/maximize-restore/close controls and consistent hit targets.

Window controls must not be independently relocated, renamed or redesigned by each application. Maximize/restore uses one predictable control and state. Closing must respect unsaved work.

The native window framework and compositor own window behavior; application content must not imitate system decorations.

## 4. Standard application menus

All first-party applications share one canonical menu-bar structure. The common menus are always present, use the same labels, appear in the same order and expose the same shared commands in the same relative order:

1. **File**
2. **Edit**
3. **View**
4. **Navigate**
5. **Window**
6. **Help**

Italian labels are **File**, **Modifica**, **Visualizza**, **Vai**, **Finestra** and **Aiuto**. Localization changes labels only; it never changes menu order, command meaning or placement.

The common menus are not omitted or reordered just because an application has few commands. If a command is unavailable in the current context, keep its canonical position and show it disabled with a concise explanation where useful. Do not leave an empty top-level menu: each application must provide the shared baseline commands appropriate to its role, and unsupported contextual actions may be disabled.

### Shared command placement

Commands shared by applications always belong to the same menu and retain the same order within that menu:

- **File:** New (where the app has a meaningful new item), Open (where applicable), Save / Save As (where applicable), page or item actions, Close.
- **Edit:** Undo, Redo, Cut, Copy, Paste, Select All, Find. Keep this order for the commands the application supports.
- **View:** Reload/Refresh where applicable, zoom or text size, appearance-related view choices, panels and visibility.
- **Navigate:** Back, Forward, Up/Parent, Go to Location and navigation history where applicable.
- **Window:** New Window, Minimize, Zoom/Maximize, Move/Organize Windows, and the list of open windows where supported.
- **Help:** Help Contents, Keyboard Shortcuts, About.

Within a menu, shared commands must keep the same wording, order, separators, icons and shortcut hints across applications. A command that performs the same operation must never move to a different menu in another application.

### Application-specific extensions

Applications may add commands that are genuinely specific to their workflow. Add them inside the relevant canonical menu after the shared commands, separated by a divider. Do not duplicate or rename a shared command.

A dedicated application-specific top-level menu is allowed only when it groups a substantial set of operations that cannot be placed clearly in a canonical menu. It must appear after **View** and before **Navigate**, use a concise product-specific label, and follow the same typography, spacing, menu width rules and interaction states. For example, Aurea Terminal may add **Tabs** in this position for New Tab, Close Tab, Reopen Closed Tab and tab navigation. Other applications do not add a Tabs menu unless they genuinely provide tab workflows.

The approved Aurea Terminal menu bar is therefore **File · Edit · View · Tabs · Navigate · Window · Help**. Its Tabs menu is an application-specific extension; the six common menus remain unchanged.

Contextual commands may also appear in right-click menus, but shared commands retain the same label, icon, shortcut and relative ordering as their menu-bar counterparts.

## 5. Context menus

Right-click opens a context menu for the selected object or current surface. Menus appear near the pointer when possible, stay within screen bounds and use the same typography, icons, separators, shadows and interaction states throughout AureaOS.

Use familiar command wording. Do not create application-specific visual menu languages. Destructive actions must be clearly distinguished and must not be placed beside routine actions without separation.

## 6. Shared visual language

Use semantic tokens from `design-system/tokens/index.css` for surfaces, text, borders, accent, focus, status, shadows, radii and spacing.

Light, Dark and Automatic appearance follow the system setting. First-party applications update together when the system appearance changes. Both themes must preserve the same hierarchy and interaction model.

Use transparency and blur selectively for floating surfaces, menus and panels. Application content areas prioritize stable contrast. Effects must degrade gracefully when reduced or unavailable.

Typography and icons use approved AureaOS resources. **An application icon is only the application's own symbol on a transparent canvas.** Never place it inside a square, circle, rounded-square, tile, frame, plate or decorative container; never apply an automatic mask or background behind it. This applies equally to third-party identities and all first-party AureaOS applications. Use the same canonical symbol in the Launcher, Dock, desktop and application listings. Interface-action glyphs remain a separate Fluent-inspired symbol family and must not be confused with application marks. Do not reuse another operating system's icon artwork.

## 7. Interaction and motion

Buttons, fields, lists, menus and tabs must define default, hover, focus, pressed, selected, disabled and applicable loading/error states. Do not rely on color alone.

Animations are brief and purposeful. All first-party applications respect reduced motion. Essential operations remain available by keyboard and pointer, with visible focus and logical focus order.

Use the shared shortcut policy. Applications must not intercept global shell shortcuts.

## 8. Launcher and desktop integration

The launcher is owned by the desktop shell. It opens from the Aurea A dock mark or Super key and provides immediate search, pinned applications and a discoverable full application list.

Applications integrate through standard desktop metadata, approved icons and stable application identity. They must not create competing global launchers or docks.

## 9. Dialogs and notifications

Use shared dialog and notification components where available. Dialogs have clear titles, concise explanations and explicit actions. Default and cancel actions must be predictable. Destructive actions are clearly distinguished.

Notifications follow system policy and are presented by the shell. Applications must not create fake system alerts, security prompts or system panels.

## 10. Third-party compatibility

AureaOS must preserve compatibility with Flatpak and other supported third-party applications. Integration levels are:

- **Native:** application uses AureaOS components and APIs.
- **Theme-aware:** application retains its toolkit while following supported system theme, icons and accessibility settings.
- **Compatible:** upstream appearance remains, while window behavior, launching, keyboard use and scaling work correctly.

Never break application functionality, sandboxing or permissions to force visual uniformity.

## 11. Accessibility and conformance

First-party applications must provide keyboard navigation, visible focus, accessible names and roles, scalable text, adequate contrast, reduced-motion support, localized strings and predictable command meanings.

Before approval, verify:
- [ ] Standard menu names and ordering.
- [ ] Familiar command placement and wording.
- [ ] Standard window controls.
- [ ] Shared tokens and both themes.
- [ ] Keyboard shortcuts and no global shortcut conflicts.
- [ ] Context menus and dialogs follow shared behavior.
- [ ] Reduced motion and accessibility behavior.
- [ ] No duplicate launcher, dock or fake system surfaces.

**Principle:** applications may express their purpose through content and workflow, but shared desktop conventions remain stable across AureaOS.


## 12. Shared menu command contract

First-party applications should use `aurea_desktop_api::menus` for canonical menu categories, stable command identities, shortcut hints and contextual availability. The same semantic command must be used by the Edit menu, context menu and keyboard shortcut dispatcher.

Context menus are built from the focused control or selected object:
- Text controls expose Undo, Redo, Cut, Copy, Paste and Select All according to their live capabilities.
- File items expose Open, Cut, Copy, Rename, Delete to Trash and Properties according to the item type and permission state.
- Folder backgrounds expose Paste, Create Folder, Refresh and Properties as supported.

Disabled commands stay visible in their canonical position where the product specification requires them, but the application must revalidate the target and permissions when the user activates a command. The compositor must not synthesize text edits or filesystem operations on behalf of an application.
