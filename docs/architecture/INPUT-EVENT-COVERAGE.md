# SPDX-License-Identifier: GPL-3.0-or-later

# AureaOS — Input Event Coverage Audit

**Status:** source/API audit, not runtime validation  
**Backend baseline:** legacy compositor backend / legacy compositor backend-reexported input 0.9.1 / libinput 1.21 API minimum  
**Source/API audit last reviewed:** 4 December 2026  
**Hardware observation added:** 10 December 2026

## Purpose

Record which input event families are represented by legacy compositor backend and how AureaOS currently routes them. Device capability detection must not be confused with event delivery or feature support.

## legacy compositor backend event surface

legacy compositor backend `backend::input::InputEvent` includes:

- Device lifecycle: `DeviceAdded`, `DeviceRemoved`
- Keyboard: `Keyboard`
- Relative and absolute pointer motion: `PointerMotion`, `PointerMotionAbsolute`
- Pointer buttons and axes: `PointerButton`, `PointerAxis`
- Swipe, pinch and hold gesture begin/update/end events
- Touch down, motion, up, cancel and frame events
- Tablet tool axis, proximity, tip and button events
- Switch changes: `SwitchToggle`
- Backend-specific `Special`

**There is no TabletPad event variant or TabletPad event trait in the legacy compositor backend input event enum pinned by AureaOS.** The device capability `DeviceCapability::TabletPad` exists, but that capability alone does not provide pad button/ring/strip event delivery through this enum.

This is a legacy compositor backend integration limitation, not a Linux/libinput hardware limitation. libinput defines a separate `LIBINPUT_DEVICE_CAP_TABLET_PAD` capability and distinct pad button, ring and strip event families; these events are independent of pen proximity. AureaOS currently receives events through legacy compositor backend's normalized `InputEvent` path, which does not expose those pad events at the pinned revision. Do not add guessed variants or claim pad control support without a verified event source and lifecycle path.

## AureaOS routing status

| Event family | Current handling | Status |
|---|---|---|
| Device add/remove | Device registry, touchpad setup, tablet-tool cleanup | Routed |
| Keyboard | Compositor keyboard handler | Routed |
| Relative pointer motion | Acceleration/settings and compositor pointer handler | Routed |
| Pointer buttons | Compositor button handler | Routed |
| Pointer axes | Compositor scroll handler | Routed |
| Swipe/pinch/hold | Gesture handlers | Routed |
| Touchscreen | Calibrated output extent and touch handlers | Routed |
| Tablet tool | Proximity, axes, tip and tool buttons | Routed |
| Absolute pointer motion | Per-device output assignment; automatic fallback only with one enabled output; multi-output routing requires an explicit assignment | Routed with configuration requirement |
| Switch toggle | State-change diagnostic only; no lid/tablet-mode policy | Not implemented |
| Tablet pad controls | No corresponding legacy compositor backend InputEvent path | Not available through this event API |
| Special backend events | No AureaOS policy | Ignored |

## Native input dependency policy — 2026-11-25

- legacy compositor backend is an ordinary crates.io Rust dependency, pinned to `=0.7.0`; Cargo fetches it and records the exact resolved crate graph in `Cargo.lock`. AureaOS does not copy legacy compositor backend source into its repository.
- The compositor activates legacy compositor backend's `backend_libinput` only for the native DRM backend and uses legacy compositor backend's re-exported `input 0.9.1` types. A redundant direct `input 0.10.0` dependency previously created a second crate instance and did not unify features with legacy compositor backend; it has been removed from the workspace manifest and lockfile.
- Fedora Linux 45's packaged libinput version is checked by the native compatibility CI job. The compositor must use only APIs exposed by the pinned legacy compositor backend dependency; do not infer availability from newer standalone `input` crate versions.

## Source changes in this audit

- Connected `PointerMotionAbsolute` to the compositor. A single enabled output provides an unambiguous target and allows output-local coordinates to be mapped into global logical coordinates. Multi-output layouts remain blocked until per-device output assignment is available.
- Added explicit `SwitchToggle` handling. It records device, switch and state. Power/session policy for lid close and tablet mode remains outside the compositor input router.
- Kept the final wildcard for future/non-actionable backend variants; the known absolute and switch cases are no longer silently swallowed.

## Follow-up implementation sequence

1. Expose the existing per-device absolute-pointer output assignment through trusted display/input settings and persist the user's selection; do not guess a monitor on multi-output desktops.
2. Define ownership and policy for lid-close and tablet-mode switches in the session/power-management layer; the compositor should consume resulting state, not own power policy.
3. Revisit tablet-pad support only if legacy compositor backend adds a supported event path or AureaOS adopts a separately verified libinput integration that does not fork/patch blindly.
4. Keep tool buttons distinct from tablet-pad buttons: current tablet-tool button routing does not imply pad support.

## Native ingress and keyboard seat boundary — 23 December 2026

The Linux-native input backend now carries device-generation identity and
per-device event sequence numbers into the compositor. The native dispatcher
rejects stale generations, out-of-order samples and events from devices that
are no longer registered. Relative pointer motion, pointer buttons and axes,
keyboard transitions, touch, recognized gestures and tablet-tool samples have
native routing paths; tablet-pad samples are available only through the
separate libinput integration and must not be confused with legacy compositor backend's
missing tablet-pad event variants.

Keyboard ownership is split deliberately at the protocol boundary:
AureaOS owns per-device XKB interpretation, shared logical-seat XKB state,
multi-keyboard physical ownership and disconnect release synthesis. The
existing legacy compositor backend keyboard object still owns the published Wayland keyboard
resource, focus, serial generation, shortcut filtering, client delivery and
repeat advertisement. Native logical transitions are adapted into that
resource through `handle_native_keyboard_input`. This is an incremental
ownership boundary, not a completed legacy compositor backend keyboard-seat replacement.

Do not remove the legacy compositor backend keyboard adapter until AureaOS has an interoperable
Wayland resource/focus/serial/repeat implementation and end-to-end coverage
for multiple keyboards, modifier changes, lock keys, client focus changes,
shortcut consumption, key repeat and hot-unplug. No build, test, CI or
hardware validation is claimed by this audit entry.

## AureaOS-owned keyboard and pointer transition contracts — 25 December 2026

The native input dispatcher no longer imports legacy compositor backend key-state or pointer
button-state types. The compositor exposes two AureaOS-owned transition
vocabularies:

- `AureaKeyState` represents physical keyboard press/release transitions.
- `AureaPointerButtonState` represents physical pointer-button
  press/release transitions.

The keyboard and pointer policy handlers consume these AureaOS types. The
conversion to the legacy protocol adapter's state enum happens only at the
final Wayland delivery boundary. The native dispatcher therefore does not
depend on legacy compositor backend input enums.

This does **not** mean the seat has been migrated: pointer focus, grabs,
serial allocation, keyboard resource publication, client delivery and repeat
scheduling still use legacy compositor backend protocol adapters. Those responsibilities must
move into separate AureaOS services before the remaining adapter can be
removed. No tests, builds, CI or hardware validation are claimed here.

## Verification



## Device inventory distinction — 2026-11-24

AureaOS now distinguishes `InputDeviceKind::Tablet` (a pen/tablet-tool device with routed tool events) from `InputDeviceKind::TabletPad` (a pad-only device). Pad-only devices remain visible in the pointing-device inventory and retain their discovered pad capability counts, but they are not accepted by pen calibration or tablet-to-output assignment APIs. Devices exposing both `TabletTool` and `TabletPad` are classified as `Tablet`, with pad capabilities retained in the descriptor. This is inventory accuracy only; legacy compositor backend still provides no pad-control event route.

## Tablet output disconnect policy — 2026-11-24

Pen-tablet output mappings now follow the same no-surprise rule as touchscreen mappings. When an explicitly assigned output disconnects, the assignment is retained as unavailable and the tablet resolves to no target; it is not silently changed to the full desktop or another remaining output. An explicit reassignment restores routing, while an explicit unassignment restores the default full-desktop mode. Device removal clears both the assignment and unavailable state. This is a source-level policy change; runtime behavior remains pending grouped Fedora validation.

## Pen-tablet motion and monitor gaps — 2026-11-24

When a tablet is mapped to the full desktop, the rectangular calibration extent can span empty gaps between non-adjacent or offset monitors. Tablet coordinates are now constrained against the actual enabled output rectangles after calibration. A point falling in a gap is moved to the nearest valid output edge, following the same geometry policy already used by relative pointer motion. For a tablet explicitly mapped to one output, the candidate geometry is restricted to that output, so the pen cannot escape its assigned display. This does not change touchscreen transforms. Generic absolute-pointer routing is now available only on single-output desktops; multi-output routing still awaits explicit assignment.


## Touch cancellation semantics — 2026-11-25

- legacy compositor backend provides `TouchHandle::cancel` as a seat-wide operation; it does not expose per-device cancellation.
- AureaOS now applies an explicit **seat-wide cancellation policy**: a `TouchCancel` is acted on only when the originating device owns at least one active slot. The compositor then clears every active physical-to-seat slot mapping and emits exactly one `TouchHandle::cancel` for the seat.
- This intentionally cancels concurrent contacts from other touchscreens too. That is required to keep the server's aggregated Wayland seat state consistent with the protocol event. Their physical contacts may still be down, but no stale slot remains; subsequent motion/up events are ignored until a fresh down allocates a new slot.
- A cancel from a device with no active slot is ignored, so a spurious/late event cannot cancel another device's live sequence.
- Device removal reuses the same cancellation path before clearing the remaining per-device settings and mappings.


## Historical touchpad interaction profile — 2026-11-25

The gesture mapping in this historical section is superseded by the
**AureaOS touchpad gesture standard — 2026-12-19** below. Do not treat this
older three-finger workspace mapping or four-finger Overview pinch as active
defaults. The current policy uses four-finger horizontal workspace navigation
and reserves three-finger horizontal swipes for application switching once
that semantic action is integrated.

Tap-to-click, tap-and-drag and disable-while-typing remain per-device
libinput settings, with capability-aware status reporting.

Mouse handling remains standards-based: left/right/middle and additional buttons where exposed, relative/absolute motion, vertical/horizontal wheel axes, acceleration profile/speed and per-device settings. Gaming-specific DPI buttons, vendor macros or aim-assist features are not assumed; those are hardware/vendor-specific and should only appear when reliably exposed by libinput.



## Historical touchpad gesture map — 2026-11-25

This mapping is superseded in full by the authoritative **AureaOS touchpad gesture standard — 2026-12-19** below. The older three-finger workspace and App Exposé defaults are not active policy.


## AureaOS touchpad gesture standard — 2026-12-19

This section supersedes the earlier 25 November gesture maps above. There is one
authoritative default gesture policy; older mappings must not remain active as
parallel defaults.

### Point & Click

- One-finger tap: primary click.
- Two-finger tap: secondary click (the same semantic action as mouse right-click
  and the desktop context menu).
- A tap is a short contact sequence without a scroll/gesture movement. It must
  not be interpreted as a secondary click after a two-finger scroll or pinch.
- The default libinput tap-button mapping is Left/Right/Middle, and the default
  click method is Clickfinger, so two-finger taps resolve to the secondary
  button where the device supports the corresponding libinput configuration.
- Physical clickpad button areas remain governed by the device's supported
  click method; tap mapping does not replace physical button behavior.

### Scroll, zoom and navigation

The default semantic mappings below are now connected to the compositor runtime. This is a source-level implementation record; hardware validation remains pending.

- Two-finger movement: vertical or horizontal content scrolling; never desktop
  workspace navigation.
- Two-finger pinch: application zoom through the native Wayland pointer-gesture
  path where supported by the application.
- Three-finger swipe up: AureaOS Overview (connected to the existing Shell panel).
- Three-finger swipe down: Show Desktop; the compositor temporarily minimizes the
  visible windows on the active workspace and restores that exact set on the next
  invocation. This uses the existing WindowManager minimize/restore lifecycle.
- Three-finger swipe left/right: cycle keyboard focus through visible applications
  on the active workspace using the existing stacking order and focus path.
- Four-finger swipe left/right: previous/next virtual workspace.
- Rotation and any additional gesture are exposed only when the hardware,
  libinput and the application path actually provide the required data.

The compositor now resolves all four standard swipe actions directly:
workspace navigation, Overview, Show Desktop and application switching.
Application switching uses the existing WindowManager stacking order and
keyboard-focus operation. Show Desktop uses the existing minimize/restore
lifecycle and retains only the surfaces hidden by its own activation. App
Exposé remains a separate panel action and is not bound to a default touchpad
gesture. These are source-level connections; hardware behavior has not yet
been validated.

### Settings and interaction ownership

Settings will expose familiar actions (enable/disable or choose an action) and
animated gesture previews. They will not expose arbitrary finger counts,
raw movement thresholds or a gesture recorder. Hardware/driver capability
limits determine which controls appear. Mouse, touchpad, touchscreen and pen
settings remain separate pages over the existing device/profile services.

Two-finger tap must use the existing libinput tap/button path and the existing
secondary-click desktop action router. Do not add a second tap recognizer,
private event transport or duplicate context-menu implementation. Gesture
recognition and desktop action dispatch remain single-owner responsibilities.

## Keyboard fallback for touchpad navigation — 2026-11-25

Desktop navigation is available without a touchpad. The global keyboard resolver uses the same semantic actions as the touchpad interaction path:

- `Super + Ctrl + Left`: previous virtual workspace.
- `Super + Ctrl + Right`: next virtual workspace.
- `Super + Ctrl + Up`: request AureaOS Overview.
- `Super + Ctrl + Down`: request App Exposé.

The compositor consumes recognized press, repeat and matching release events so these global combinations are not leaked to the focused application. Unrecognized combinations continue through the normal Wayland keyboard path. The workspace bindings call the compositor workspace switch operation; Overview and App Exposé are sent to the shell using the existing desktop-interaction channel.

This provides equivalent keyboard access for a mouse-and-keyboard setup. The visible Overview and App Exposé surfaces remain separate shell presentation work. The bindings are defaults; a user-facing shortcut customization interface is not yet implemented.



## Pointing-device hot-unplug ordering and identity — 2026-11-25

- On `DeviceRemoved`, AureaOS now clears active gesture ownership, cancels any active touchscreen contacts, synthesizes releases for buttons still held by that device, removes interaction/calibration/output-routing state and clears per-device pointer/touchpad preferences before removing the device from the live inventory.
- The backend then removes the cached touchpad apply record and retained libinput handle, and finally reconciles the seat's touchscreen capability. This ordering avoids relying on an inventory entry that has already been deleted while protocol state is being cleaned up.
- Device IDs are deterministic hashes of the current kernel input sysname. They are session/runtime identifiers, not persistent physical-device identities: event-node numbering may change across reboot or reconnect. Per-device overrides are runtime state and must not be treated as durable hardware profiles.


## Pointing-device reclassification and lifecycle ownership — 2026-11-25

- Discovery now registers devices through the compositor's `PointerManager` boundary; the raw registry mutation methods are crate-private so server dispatch cannot bypass per-device preference reconciliation.
- When an existing sysname is re-announced with a different device kind, `PointerManager` reconciles overrides: mouse pointer preferences may remain valid when a touchpad becomes a mouse, touchpad-only preferences and apply reports are cleared, and pointer preferences are cleared when the device is no longer a mouse/touchpad.
- A unified compositor disconnect method first clears compositor/protocol state (including pending button releases and active contacts/gestures), then the manager removes preferences, button bookkeeping and the inventory entry. The server subsequently drops cached touchpad handles/reports and reconciles the seat touch capability.

### Unsupported re-announcement cleanup — 2026-11-25


### Ignore queued events after device removal — 2026-11-25

Pointer motion, buttons, axes, swipe/pinch/hold gestures, touchscreen contact events and touch-frame notifications are now dispatched only while their sysname-derived device ID remains in the pointing-device inventory. This prevents a late queued event from recreating pressed-button or gesture state after `DeviceRemoved` has completed cleanup. Keyboard and tablet-tool paths remain owned by their separate lifecycle handlers. Source changes are committed; runtime validation remains pending.

### Tablet-tool hot-unplug filtering — 2026-11-25

- Tablet-tool proximity, axis, tip and button events are now checked against the live pointing-device inventory before they reach legacy compositor backend. Queued events arriving after removal are discarded, so they cannot recreate tablet/tool state.
- Tablet seat removal now uses the device kind captured in the registered descriptor at connection time. It no longer relies on tablet capabilities being present again in the `DeviceRemoved` payload, which may already have lost metadata.
- Commits: `e77f86a` (stale tablet-tool event filtering), `48a55af` (registered identity for tablet removal).
- legacy compositor backend documentation confirms that touch focus is established on `TouchHandle::down`; the focus passed to `motion` is for drag-and-drop targeting and does not retarget the active contact. The existing touchscreen motion path therefore remains unchanged.

### Multi-tablet tool ownership — 2026-11-25

- The compositor now records which physical tablet devices have been observed using each Wayland tablet-tool descriptor.
- On device removal, a tool is removed only after its last associated tablet disconnects. This avoids leaving stale pen/eraser tools advertised after unplug, while preserving a uniquely identified pen that is still associated with another connected tablet.
- Tool ownership is cleared when the tablet seat becomes empty.
- Commits: `7272e04` (ownership state), `35cf3b5` (disconnect cleanup).
- This covers tablet-tool lifecycle only. legacy compositor backend explicitly does not implement tablet-pad support in its tablet abstraction; pad buttons, rings and strips remain unavailable through the current backend and must not be advertised as working.



### Touchpad capability classification — 2026-11-25

- Touchpad discovery now considers libinput scroll-method support in addition to gesture events, tap configuration and disable-while-typing support.
- This prevents scroll-only touchpads from being misclassified as ordinary mice when a driver exposes no tap/DWT/gesture capability.
- The backend configuration path reuses the same discovery predicate, avoiding disagreement between inventory classification and setting application.
- Commits: `f6c9cf8` (classification), `ff722e3` (shared policy), `908a00c` (explicit configuration result type).


## Simultaneous pointing devices and shared pointer seat

AureaOS uses one Wayland seat/pointer stream while retaining independent
physical-device identities and per-device state. Mouse, touchpad, touchscreen,
tablet tool and tablet pad discovery must not select an exclusive "active"
device. Events from every registered source are accepted and merged through
the compositor's seat; device-specific settings, pressed-button bookkeeping,
touch contacts, tablet tools and lifecycle cleanup remain scoped to their
originating device wherever the protocol permits.

Disconnecting or reclassifying one device must not remove another device or
reset its configuration. Touchpad profile reapplication after session resume
invalidates and retries each touchpad independently; a successful profile on
one device is not discarded merely because another device needs recovery.

Direct-touch routing is intentionally separate from relative pointer motion:
with multiple displays, each touchscreen requires an explicit display
assignment rather than guessing which monitor should receive its coordinates.


## Device-scoped touchscreen cancellation

A libinput TouchCancel or touchscreen disconnect must not cancel contacts from
every other touchscreen. legacy compositor backend exposes Wayland touch cancellation at seat
scope, while libinput reports cancellation per physical device. AureaOS now
removes only the affected device's slot mappings and emits per-contact Wayland
up events for those slots, then sends one touch frame. Contacts belonging to
other physical devices remain active and retain their seat-wide slot IDs.

This is an intentional compatibility compromise: Wayland has no per-device
`wl_touch.cancel` event. Synthesized up events preserve unrelated contacts,
although a client may observe them as ordinary contact completion rather than
a device-specific cancellation.


## Shared physical pointer-button aggregation

The Wayland seat exposes one pointer button state even when several physical
mice or touchpads are connected. AureaOS now aggregates held buttons across
physical devices: the first device pressing a button emits the seat press, and
the seat release is emitted only after the final device releases it. Disconnect
cleanup likewise releases only buttons no remaining device holds. This prevents
one mouse from releasing a left/right/middle button that another mouse is
still physically holding.


## Wacom pen and eraser lifecycle

Tablet tools are tracked independently from their physical tablet devices. The
tool descriptor identifies the tool type (including pen, pencil, brush,
airbrush, mouse, lens and eraser) and its optional axes: pressure, distance,
tilt, rotation, slider and wheel. AureaOS forwards the axes reported by
libinput and preserves the Wayland tablet-tool stream independently of the
ordinary mouse pointer.

A unique pen may be observed on more than one compatible tablet over time.
The tool registry therefore distinguishes physical ownership from the active
proximity source: only the tablet currently reporting proximity may send axis,
tip and tool-button events for that pen. Moving a pen to another tablet closes
the previous proximity session before activating the new source. Removing a
tablet closes only the active pen sessions originating from that tablet and
keeps a shared tool advertised while another tablet still owns it.

legacy compositor backend's tablet abstraction does not implement tablet-pad input. The
tablet-tool path supports pen/eraser buttons, but pad buttons, rings and strips
are not yet routed. They must remain reported as unsupported until a backend
and protocol implementation is added.


## Mouse baseline and session lifecycle

The native libinput backend is registered in the Calloop event loop, and the
Wayland seat pointer is initialized during compositor startup. A discovered
mouse is registered in the shared pointing-device inventory before its events
are accepted. Relative motion is applied in global logical coordinates and
constrained to enabled outputs; button events are delivered through the shared
seat pointer, and vertical/horizontal axis data (including high-resolution
v120 values and source/direction metadata) is forwarded as one scroll frame.
The primary button also performs click-to-focus/raise on the surface beneath
the pointer.

Physical button holds are aggregated across connected mice and touchpads. On
device removal, only buttons no remaining device holds are released. On native
session pause (for example, a VT switch), AureaOS now releases all remaining
logical pointer buttons while the session is still active, preventing stuck
buttons when libinput cannot report the physical release.

This describes implemented source paths, not proof of hardware compatibility.
buttons, wheel, horizontal wheel where present, unplug/reconnect and VT
switching) remain pending.


## Mouse desktop context-menu behavior

A primary click on the empty desktop selects the item under the pointer or
clears the selection; a same-item double-click emits the existing activation
intent. A secondary (right) click on the empty desktop selects the item under
the pointer (or clears selection on empty space) and asks the shell to show its
desktop context menu. Right-clicks over application surfaces remain ordinary
Wayland pointer-button events so applications retain their own context menus.
Secondary clicks reset, rather than advance, the desktop double-click tracker.


## Absolute pointer display assignment — 2026-11-25

 
### Desktop context-menu dismissal — 2026-11-25

The desktop context-menu request now has a shared open-state bit and a dedicated `DismissContextMenu` interaction. Escape is intercepted only while that menu is open, including its matching key release; otherwise Escape is forwarded to the focused Wayland client. A primary click on the desktop canvas or any click on an application surface dismisses the desktop menu. A secondary click on the desktop updates its anchor position. The Shell closes only the ContextMenu panel, not Overview/App Exposé.


### Desktop context-menu layout contract — 2026-11-25

A technology-independent menu layout contract now defines the initial four desktop commands and logical row hit regions. `DesktopContextMenuLayout::command_at` resolves only actionable rows; padding remains part of the panel but does not activate an item. Placement is constrained to the target output using the shared desktop panel geometry helper.


### Context-menu command handoff — 2026-11-25

The shared desktop interaction contract now carries a typed `ContextMenuCommandSelected` event. The command exposes a canonical Italian label (`Usa come sfondo` for wallpaper selection). ShellRuntime closes the menu and queues the command for its owning service; it does not perform filesystem or settings operations itself.



### Context-menu row hit-testing — 2026-11-25

The compositor now shares the menu's global logical anchor and reconstructs its output-constrained DesktopContextMenuLayout during pointer input. A left press over an actionable row sends ContextMenuCommandSelected; a press in menu padding dismisses without action. A press outside dismisses the menu and continues through normal pointer routing. The press and matching release are consumed whenever the menu itself is hit, preventing click-through to a mapped Wayland surface.



## Native cursor first-frame guarantee — 2026-11-25



## Pointer placement after output hot-unplug during a client grab — 2026-11-26

Output topology changes must not forcibly terminate an active Wayland pointer grab. The compositor now records a deferred pointer recenter when an output-driven placement request is blocked by a grab. Output reconciliation also detects when the current pointer location becomes invalid under the new enabled-output union while a grab is active and marks placement for retry. After each Calloop dispatch, the DRM event loop checks the pending flag; once legacy compositor backend has released the grab, the pointer is centered on an enabled output and all output frames are requested. The retry is event-loop driven and does not add a timer or poll while no placement is pending. This is source-level lifecycle hardening only; physical hot-unplug and popup-grab validation remain pending.


## Per-device pointer preference and shake isolation — 2026-11-26



## Live pointer preference channel — 2026-11-26

- Added a technology-independent `PointerSettingsController` and `PointerSettingsCommand` to the desktop API.
- The shell owns the controller and exposes a device-scoped `set_pointer_settings` entry point. The compositor receives commands through its Calloop-owned channel; unknown devices and non-mouse devices are rejected.
- Accepted settings update the compositor's per-device pointer profile and are applied immediately to the retained live libinput handle. Handles are removed on disconnect/reclassification; acceleration is reapplied after session activation.
- The shell-to-compositor channel is wired through the application, desktop factory, compositor factory and Wayland server. No Settings UI was added.
- Pointer speed/profile controls and double-click timing remain deferred to the future System Settings input page alongside touchpad preferences. The desktop double-click interval remains unchanged.



## Mouse buttons, wheel and input-session restoration — 2026-11-26

- Standard auxiliary mouse buttons (`BTN_SIDE`, `BTN_EXTRA`, `BTN_FORWARD`, `BTN_BACK`) already arrive through the common libinput `PointerButton` event and are forwarded with their original Linux button codes to the Wayland seat. Desktop context-menu hit testing now claims only primary/secondary clicks; auxiliary buttons are never swallowed by the desktop menu. Added unit coverage for this routing boundary.
- The compositor now retains live libinput handles for connected mice only while registered. Pointer preference commands apply acceleration settings immediately to that handle. Device removal and reclassification clear the retained handle.
- On libseat session activation (for example, returning from another VT), saved mouse acceleration is reapplied to all retained mouse handles; touchpad acceleration is also restored through its separate retained-device registry. Existing held-button release on pause and device-removal cleanup remain in place.

## Startup pointer placement and shake-to-locate — 2026-11-26

The DRM builder initializes the seat pointer, publishes initial outputs, and centers the pointer on the first enabled output before opening the Wayland socket. The seat starts with a named default cursor, and the native cursor renderer has a first-frame upload guarantee. The centering helper operates in global logical coordinates, including non-zero and negative output origins. It currently selects the first enabled output in registry order; a persistent user-selected primary display is not yet represented.


## Native cursor locate trail

The locate gesture records up to three recent global logical pointer positions. Samples are throttled to one every 24 ms and fade linearly over 220 ms. The immutable render-scene snapshot carries these samples to a dedicated OpenGL ES trail geometry module, which reuses native cursor hotspot handling, output transforms, fractional scaling and per-output clipping. A separate fragment shader receives per-impression opacity through fragment-stage push constants; the trail is composited immediately before the live native cursor. The compositor event loop continues 16 ms frame scheduling while either the locate animation or trail lifetime is active. Client-provided Wayland cursor surfaces and normal surface rendering keep their existing pipeline.


## Desktop double-click timing control — 2026-11-26


## Global desktop pointer behavior preferences — 2026-11-26



## Touchpad gesture actions through the Shell — 2026-11-26

Completed swipe, pinch and hold sequences are resolved per input device by the compositor interaction engine. Cancelled sequences are discarded; device removal clears both active sequences and queued actions. A single owner protects the Wayland seat gesture stream, while normalized events are forwarded to focused Wayland clients through the pointer-gestures protocol.

AureaOS desktop bindings are resolved separately: horizontal three-finger swipes switch workspace in the compositor; three-finger vertical swipes request Overview or App Exposé; four-finger pinch requests Overview; single-finger hold requests the context menu at the current logical pointer position. Overview, App Exposé and context-menu requests are sent through the desktop interaction channel and applied to Shell-owned DesktopPanelState. Workspace changes are also mirrored to Shell state.


Important presentation boundary: DesktopPanelState records which surface should be shown and its context-menu position; it is not itself a renderer. The native Overview, App Exposé and context-menu OpenGL ES presentation/hit-testing paths must be completed and validated separately before claiming that these gestures visibly open finished panels. No hardware or grouped build validation has been performed.


## Native desktop panel presentation audit — 2026-11-26

The compositor rendering path has been checked against the Shell gesture state:

- **Context menu:** this is already connected to the OpenGL ES composition path. `AureaCompositor::render_scene` captures its output-constrained layout and theme; `OpenGL ESSurfaceCompositor` requests the theme-specific pre-rasterized artwork, obtains a cached texture binding, computes output-local geometry and draws it after ordinary Wayland surfaces. Client cursor surfaces and the compositor cursor remain above it. Pointer hit testing uses the same logical menu layout and sends command/dismiss interactions to the Shell.
- **Asset dependency:** context-menu presentation requires the generated `icons/generated/context-menu/context-menu-{light,dark}-256.rgba` payload beneath `/usr/share/aureaos/human-interfaces` (or `AUREA_HUMAN_INTERFACES_ROOT` for development). If loading fails, the current renderer logs the failure and skips the menu draw; the interaction state and hit regions can still exist. The generated asset payload and visual appearance must be verified separately.
- **Overview and App Exposé:** completed gestures reach the Shell and update `DesktopPanelState`, but the compositor render scene has no corresponding panel snapshot, layout, texture preparation or draw pass. These panels are therefore not visually implemented by the current OpenGL ES path. A shared panel presentation contract and actual panel content/layout are still required; do not report the gesture-to-state wiring as a visible panel.

Next implementation step: define an immutable, technology-independent panel presentation snapshot (active panel, output-local placement and panel-specific content) shared from Shell to compositor; then implement separate bounded artwork/content preparation and OpenGL ES draw passes for Overview and App Exposé. Keep context-menu command hit testing and visual geometry sourced from the same layout contract.


## Shared panel presentation snapshot — 2026-11-26

The Shell-to-compositor panel state now has a frame-safe shared projection:

- `DesktopInteractionSender` publishes the active panel kind (Overview, App Exposé or Context Menu) through an owned, lock-protected snapshot whenever the corresponding interaction is accepted by the channel.
- Dismissing the context menu or selecting a context-menu command clears the active-panel projection; opening Overview or App Exposé replaces the previous panel and clears the context-menu anchor.
- `AureaCompositor::render_scene` samples the active kind and stores it in immutable `RenderScene` state. A render backend can now distinguish panel requests without reaching into Shell state or retaining a lock during GPU work.

This is the presentation contract/wiring layer only. No Overview or App Exposé layout, window-thumbnail model, OpenGL ES texture upload, draw pass, or panel-specific hit testing has been implemented yet. The renderer must still consume this snapshot and build the actual visual surfaces. Context-menu drawing continues through its existing dedicated geometry/asset path.

## Window preview geometry for Overview and App Exposé — 2026-11-26

Added a technology-independent DesktopWindowPreviewLayout to the Desktop API. It accepts stable window identifiers and source logical dimensions, then calculates output-global logical preview rectangles for a configurable grid. The layout preserves each source aspect ratio, supports configurable columns/margins/gaps, and safely skips invalid source dimensions or identifiers. The same contract can be used by Overview and App Exposé without duplicating geometry rules in the OpenGL ES renderer.


## AureaOS 1.0 pointing-device scope decision — 2026-11-26

For the first release acceptance scope, native mouse and touchpad handling are in scope. The existing touchscreen contact path remains supported as a separate absolute-input family. Wacom pen/tablet and Tablet Pad features are deferred and are not blockers for closing the 1.0 mouse/touchpad block. legacy compositor backend's missing Tablet Pad event path remains documented; no unsupported pad controls are advertised.

The source-level audit confirms separate persistent physical-device profiles for mouse and touchpad, separate live Shell-to-compositor settings channels, global double-click interval persistence, capability-aware touchpad apply reports, and session-reactivation reapplication. The System Settings UI is a later presentation task; backend contracts are present but user-facing controls are not yet complete.


## Device replacement identity boundary — 26 November 2026

The lifecycle audit found that a repeated libinput `DeviceAdded` for an
existing sysname reset runtime state only when the classified device kind
changed. If the same sysname was re-announced for a different physical unit
of the same kind, old per-device state could survive. Registration now also
treats conflicting non-empty stable identity fields (persistent ID, vendor ID,
or product ID) as a replacement boundary. The compositor releases held
buttons and cancels device-owned input state before registering the new
descriptor. Missing identity fields alone do not force a reset, avoiding
unnecessary teardown when libinput supplies additional metadata later.

still pending. Physical hot-unplug/replug validation is also pending.


## Per-device preference persistence contract — 2026-11-26

Mouse and touchpad preference updates are accepted only for a currently registered device of the matching class. When the descriptor provides a stable physical identity, the profile store must persist the new profile before the runtime profile is changed. A storage error rejects the update and preserves the previous runtime settings; it must not be reported as a successful live update. If no reliable persistent identity is available, settings may be changed for the current connection/session but are not claimed to be durable.

Default reset values are represented by the standard `PointerSettings::default()` and `TouchpadSettings::default()` values. Saving these values creates/updates an explicit default-valued per-device profile; it does not delete the physical-device profile. A future UI must present this distinction consistently.

## Overview and App Exposé presentation increment — 2 December 2026

The DRM/GLES output path now draws a compositor-owned dimming layer and a bounded panel plate for Overview and App Exposé. The native pointer remains above both layers. The panel plate now hosts bounded live thumbnails from committed SHM buffers found throughout mapped toplevel surface trees. Until full tree composition is implemented, the largest available buffer is used as a representative image; DMA-BUF-only windows remain outside the CPU thumbnail path.

Escape now sends the explicit `DismissActivePanel` interaction. This is separate from `DismissContextMenu`, which retains its narrower context-menu semantics. ShellRuntime closes the active transient panel for the former and only closes ContextMenu for the latter.


### Panel pointer isolation — 2 December 2026



## Live window previews — 2026-12-02

- Overview and App Exposé now collect bounded thumbnails from committed SHM snapshots throughout mapped toplevel surface trees. The largest available buffer represents each window until full tree composition is implemented. Thumbnails preserve aspect ratio and are limited to 256 × 256 pixels; at most 12 mapped windows are presented in one panel.
- The GLES artwork cache uploads those snapshots and draws them inside the panel using the shared output-local logical preview grid. The former illustrative colored tiles have been removed. Obsolete preview textures are released when their windows disappear or no eligible SHM preview remains.
- A primary click inside a preview resolves the same grid geometry, raises and focuses the matching mapped toplevel, and dismisses the panel. Other primary/secondary clicks dismiss the panel and remain consumed, so they cannot activate an application underneath.
- Windows whose visible content is DMA-BUF-only are not yet represented by this CPU thumbnail path. They remain visible in the ordinary Wayland scene; GPU-side thumbnail capture and producer synchronization are still outstanding. Window titles, close controls and drag/reorder are not implemented.

### Overview preview refresh — 2026-12-02


### Subsurface-aware preview fallback — 2026-12-02


### Escape routing boundary — 2 December 2026

The global Escape binding is now conditional at execution time: it dismisses a compositor-owned desktop panel only while one is active. With no panel open, the shortcut handler returns control to normal keyboard delivery so focused Wayland applications retain their Escape key behavior. This is a source-level correction; grouped build and input validation remain pending.

### Bounded thumbnail conversion — 2 December 2026

Thumbnail generation now converts only the source pixels selected by the downsampling grid. It no longer clones and converts the entire client SHM allocation before producing a 256 × 256 preview, avoiding a potentially large transient allocation on each Overview refresh. Pixel-format conversion follows the same native-endian ARGB/XRGB interpretation as the existing full-buffer conversion path. Regression/build validation remains part of the grouped verification block.


## Physical desktop observation — 7–8 December 2026

The desktop was observed running on the Lenovo during this session. The user reported that the Super key and keyboard Launcher entry worked, while the touchpad required two taps in the tested Launcher path and a physical lower-right click worked reliably. This observation is not a full input-event audit and does not establish that all gesture, button, tap-to-click or device-removal paths work. See [Touchpad Compatibility](TOUCHPAD-COMPATIBILITY.md) for the specific single-tap requirement and investigation boundary.

The event-family tables above remain source/API coverage assessments. A source route, semantic action or capability bit must not be marked as physically verified solely because the desktop was visible on one machine.


## Native touchscreen desktop interaction — 18 December 2026

AureaOS adopts a Windows 11-inspired direct-touch desktop model. Touch is a
first-class input source, not a mouse emulation layer. Ordinary activation
must be consistent across mouse, touchscreen and keyboard, while touch keeps
its native contact identity, absolute coordinates and multi-contact semantics.

### Required interaction contract

- A single intentional tap activates the same semantic desktop action as a
  primary pointer click. Examples include the Launcher mark, pinned
  applications, running applications, window previews and system controls.
- A press followed by movement beyond the configured tap threshold is a
  manipulation/drag, not an activation. The release must not also activate
  the original target.
- A long press requests the same contextual command surface as a secondary
  pointer action, unless the target defines a more specific accessible action.
- Contact ownership is stable from down to up. Moving a finger across another
  target must not silently retarget the original contact.
- Multi-touch contacts remain independent and continue to be delivered through
  the native Wayland touch protocol to application surfaces. Desktop gesture
  recognition must not steal contacts already owned by an application.
- Desktop hit testing and rendering must consume the same canonical geometry.
  Touch target bounds may be larger than visible glyphs, but must not overlap
  neighboring actions ambiguously.
- Touchscreen display assignment, calibration, rotation and output transforms
  remain authoritative; no pointer-coordinate approximation may bypass them.
- Touch activation must not synthesize duplicate pointer clicks for Wayland
  applications that already receive the native touch sequence.

### Implementation boundary and current status

The current source path detects touchscreen devices, maps calibrated absolute
coordinates to the assigned output, tracks physical contact slots and forwards
native down/motion/up/cancel/frame events through legacy compositor backend. This is native
Wayland touch delivery, not yet desktop-wide touch activation.

The desktop pointer-button handler contains compositor-owned hit testing and
semantic actions for Launcher/Dock controls, Quick Settings, previews, menus
and other panels. The touchscreen path does not yet invoke that same
desktop-action layer. Therefore touch activation of those compositor-owned
controls is not considered complete.

The next implementation work is to extract a device-independent desktop
activation/hit-test boundary from pointer-button dispatch, then route a
qualified single-touch tap through that boundary. The recognizer must track
per-device/per-slot origin, current position, elapsed time, movement threshold,
cancellation and target ownership. It must leave native Wayland application
touch sequences untouched and must not emit a second pointer click to clients.

After ordinary activation is complete, add long-press/context-menu behavior,
touch-sized hit-target policy, direct-manipulation scrolling, and system-level
multi-touch gestures. Gesture precedence must be centralized so application
touch, edge navigation, panel scrolling, window dragging and system gestures
cannot claim the same contact sequence simultaneously.

### Verification status

This section is an implementation contract and source audit, not a claim of
completed touch activation or physical touchscreen validation. No Dock changes
or Clipboard changes are part of this workstream.

## Unified desktop input coordinator — 18 December 2026

AureaOS adopts one device-independent interaction coordinator with four
provider entry points: mouse, touchpad, pen/tablet, and touchscreen. The
coordinator is the shared policy and arbitration boundary; it is not a
replacement for the native protocols used to communicate with Wayland clients.

### Responsibilities

- Each provider adapter translates its hardware-specific event stream into
  normalized input samples while preserving source identity and capabilities.
- The coordinator owns cross-device policy: interaction ownership, gesture
  precedence, cancellation, target semantics, activation thresholds, and
  dispatch of device-independent desktop intents.
- The desktop action layer executes an intent once. Mouse, touchpad, pen and
  touchscreen must not each implement their own copy of Launcher, panel,
  window-preview, context-menu or system-control actions.
- A protocol-delivery layer remains responsible for native Wayland delivery.
  Pointer events stay pointer events; touch stays wl_touch; pen stays on the
  Wayland tablet protocol. Normalizing input for desktop policy must not
  flatten these distinct client-facing protocols into synthetic mouse input.

### Four provider entry points

1. **Mouse adapter** — relative/absolute motion, physical buttons, wheel and
   button lifecycle. It contributes pointer samples and primary/secondary
   activation intents while retaining normal pointer delivery to clients.
2. **Touchpad adapter** — pointer motion, tap/click state, scroll and libinput
   swipe/pinch/hold gestures. It preserves touchpad-specific gesture
   metadata and forwards supported native pointer-gesture protocol events
   independently of desktop intent resolution.
3. **Pen/tablet adapter** — proximity, tip, barrel buttons, absolute position,
   pressure, tilt, rotation and tool identity. It preserves pen-specific
   precision and pressure semantics; hovering is not a click, and tip contact
   is not converted into a touchscreen contact.
4. **Touchscreen adapter** — independent contact IDs/slots, absolute
   coordinates, contact lifecycle, cancellation and multi-touch geometry.
   It supports direct manipulation and touch-specific recognition without
   generating synthetic pointer events for application surfaces.

### Arbitration and ownership rules

- Every interaction sequence receives one owner at its beginning: an
  application surface, a compositor-owned control, or a system gesture.
  Ownership remains stable until completion or cancellation.
- A sequence already delivered to an application is not reclaimed midway by
  a desktop gesture. System edge gestures may claim a sequence only under an
  explicit, documented reservation policy.
- Competing recognizers are resolved centrally by priority and eligibility;
  the same movement cannot simultaneously scroll a panel, drag a window and
  trigger workspace navigation.
- A completed physical action produces at most one desktop semantic action.
  Native protocol delivery is separate and is not a second semantic action.
- Device removal, session pause, focus loss and protocol cancellation release
  all coordinator-owned state for the affected source without cancelling
  unrelated contacts or devices.
- Hit testing, visual geometry and enlarged accessible target geometry share
  one layout contract. Provider adapters do not invent their own hit regions.

### Migration sequence

1. Introduce the coordinator's source-neutral types and per-sequence ownership
   state, with focused unit tests for arbitration and cancellation.
2. Add thin adapters around the existing mouse, touchpad, tablet and
   touchscreen event paths. Keep current protocol delivery intact.
3. Extract compositor-owned hit testing/actions from pointer-button dispatch
   into a shared desktop action router. Route mouse activation through it
   first, preserving existing behavior.
4. Connect touchscreen tap and long-press recognition to the same router;
   then add pen tip/barrel semantics and touchpad gesture intents.
5. Add touch-sized target geometry, direct-manipulation scrolling/inertia,
   pinch behavior and system gestures only after ownership arbitration is
   established.
6. Verify each provider independently, then cross-device contention and
   cancellation on real hardware.

### Current implementation status

PointerManager currently owns device inventory, settings and physical button
bookkeeping. InteractionEngine currently resolves touchpad-style gestures.
Mouse, touchpad, tablet and touchscreen protocol paths are still distributed
across compositor modules. These existing services are useful building
blocks, but neither one is yet the unified four-provider interaction
coordinator described above. No completed migration or hardware validation
is implied by this design contract.


### Implementation progress — 18 December 2026

The compositor now owns an `InteractionCoordinator` and connects native
touchscreen down/motion/up/cancel and physical-device removal to per-contact
ownership. Physical slot identity is exposed as a stable coordinator sequence
key. The initial owner is selected from the down-time surface hit test and is
not recalculated to change ownership during movement.

A separate `TouchContactTracker` now qualifies short stationary taps,
movement beyond an 8-logical-pixel slop threshold, and held contacts beyond
500 ms. The tracker handles 32-bit timestamp wraparound and per-device
cancellation. Long-press recognition is evaluated both on motion samples and through a
monotonic deadline poll in the compositor runtime, so a stationary contact
can cross the threshold without another hardware event. The current result
is still diagnostic only: it is not yet routed to a context-menu action.

Desktop-canvas actions now pass through a shared semantic boundary:
mouse primary/secondary actions and touchscreen qualified tap/long-press call
the same router for item selection/activation and desktop context-menu
requests. The router receives logical coordinates and an already-resolved
desktop action; it does not synthesize pointer events or replace native
Wayland protocol delivery. Application-owned contacts remain native wl_touch
sequences and never generate synthetic pointer clicks.

Desktop-canvas tap and long-press actions are suppressed while a Shell panel,
Snap Assist or the desktop context menu owns the visible interaction layer.
This prevents those known panel states from being treated as empty desktop
space. The shared router covers desktop-canvas selection and context-menu
semantics. The visible Launcher mark is now also resolved through shared
hit-testing based on the Dock presentation geometry and animation offset;
both mouse and direct touchscreen tap invoke the same Launcher action. A
hidden Dock does not expose a clickable Launcher target. This does not yet
route Quick Settings, pinned/running application entries, window previews,
caption controls or the remaining compositor-rendered controls through the
shared action layer. Compositor chrome that is not represented by a Wayland
surface must not be mistaken for the desktop canvas. The changes have not
yet been compiled or validated on physical touchscreen hardware.


### Touchpad coordinator bridge — 18 December 2026

The native libinput swipe, pinch and hold lifecycle now also enters the shared
interaction coordinator. Each physical touchpad uses independent sequence
keys for swipe, pinch and hold; begin claims the sequence as a system-owned
touchpad interaction, updates are checked against the original provider, and
normal completion or cancellation releases that sequence. Device disconnect
continues to clear all sequences for that device through the existing
coordinator cancellation path.

This is an incremental bridge, not completion of the touchpad provider:
relative pointer motion, tap/click, scrolling, and arbitration between
touchpad gestures and other active providers still need to be migrated. The
existing legacy compositor backend pointer-gesture delivery remains intact and is not duplicated.
No build or hardware validation has been run for this increment.


### Mouse and touchpad button sequence bridge — 18 December 2026

Physical pointer-button press/release events now enter the shared coordinator
when their registered device is classified as a mouse or touchpad. Each
device/button pair receives its own sequence key. The initial owner is
captured from the current native pointer hit test (application surface or
desktop), and the matching release closes the same provider-owned sequence.
This tracking runs alongside the existing pointer-button handler; it does not
replace or synthesize Wayland pointer events. Auxiliary buttons remain part
of the same physical lifecycle.

This does not yet unify pointer motion, wheel/axis scrolling, touchpad tap
recognition or desktop action dispatch. Those remain separate migration work.


### Pointer motion and scroll provider boundaries — 18 December 2026

Relative pointer motion and native pointer-axis events now pass through explicit
provider-boundary hooks before the existing compositor handlers. The hooks
resolve the registered physical device and preserve its mouse or touchpad
classification. They are observational at this stage: they do not alter
acceleration, axis values, source, direction, high-resolution wheel data,
Wayland delivery, or interaction ownership.

This is deliberately not described as completed motion/scroll arbitration.
The next migration step is to make the provider adapters consume typed
normalized samples and feed meaningful motion/scroll intents into the shared
policy layer, while retaining the existing native protocol path. Pen/tablet
event lifecycle remains separate and is the next provider family to integrate.


### Pen proximity lifecycle bridge — 18 December 2026

Native tablet-tool proximity now enters the shared interaction coordinator as a
pen-owned physical-device sequence. Axis, tip and tool-button samples validate
against that active proximity sequence; proximity-out closes it. When a
uniquely identified tool moves from one physical tablet to another, the prior
device's coordinator sequence is closed before the new source is activated.
Device removal continues to cancel any remaining device-owned sequences.

This bridge tracks proximity ownership only. Pressure, distance, tilt,
rotation, slider and wheel continue to be delivered through legacy compositor backend's native
tablet-tool protocol and are not converted into pointer or touchscreen events.
Tip/barrel semantic desktop actions and per-tool sequence arbitration remain
future work. No build or hardware validation has been run for this increment.


### Per-tool pen sequence identity — 18 December 2026

The tablet-tool registry now assigns a stable, device-local coordinator
sequence to each observed tool descriptor. Pen and eraser tools reported by
the same physical tablet therefore no longer compete for one shared
device-level sequence. A uniquely identified tool moving between tablets
closes the old device/tool sequence and opens the new one. Device removal
releases the registry identities while the compositor's device-disconnect
path cancels any remaining coordinator state.

This is still proximity-lifecycle ownership, not tip-down or barrel-button
desktop action arbitration. Native tablet-tool protocol delivery and all
reported axes remain unchanged. No build or hardware validation has been run.


### Pen tool unplug cleanup and tip-contact lifecycle — 18 December 2026

Tablet removal now returns each tool's stable coordinator sequence identity,
allowing the compositor to close an active pen-proximity sequence before
discarding its physical registration. An active tip-contact sequence is also
cancelled on unplug. Tip-down and tip-up are tracked as a separate interaction
lifetime, distinct from proximity, while the native Wayland tablet-tool
tip events continue to be delivered unchanged.

Tip contact now resolves its semantic owner at physical tip-down using the
native tablet event's calibrated logical position and the compositor scene:
a hit Wayland surface is application-owned; otherwise the contact is
classified as desktop-owned. That owner is retained for the tip-contact
sequence until tip-up or device removal. The high-bit sequence namespace
keeps the tip-contact identity distinct from the registry's monotonically
allocated proximity identity. Native Wayland tablet-tool tip events remain
unchanged; no synthetic pointer events are generated. Barrel-button press/release now receives an independent coordinator sequence
per physical tool/button. A button pressed while the tip is down inherits the
frozen tip-contact owner; a button pressed while hovering remains system-owned.
The original legacy compositor backend tablet-tool button event is still delivered unchanged.
A completed desktop-owned tip contact now routes one primary activation
through the shared desktop action layer, first checking the same visible
Launcher target used by mouse and touchscreen, then falling back to desktop
canvas selection/activation. Application-owned tip contacts do not trigger a
second desktop action and remain on the native Wayland tablet-tool path.
Pen-driven dragging and context-menu semantics remain pending. No build or
hardware validation has been run for this increment.


## Linux-native integration rule — 18 December 2026

This rule is normative for the Input workstream and all future desktop input
features.

AureaOS owns desktop interaction policy and presentation; it does not replace
the Linux input stack or create a parallel device/protocol ecosystem.

- **Kernel and libinput remain authoritative** for physical device discovery,
  capabilities, event decoding, calibration facilities exposed by the stack,
  and device lifecycle.
- **legacy compositor backend and Wayland remain authoritative** for native seat state, protocol
  delivery, surface focus, pointer/touch/tablet semantics and client
  interoperability.
- **AureaOS policy code** may arbitrate desktop gestures, choose system actions,
  coordinate ownership and route semantic intents to the Shell. It must not
  duplicate device drivers, reimplement protocol delivery, or emit synthetic
  pointer events to disguise touch or pen input.
- Prefer an existing Linux/Wayland protocol or legacy compositor backend API whenever it
  expresses the required behavior. If support is missing, first verify
  upstream capabilities and compatible extensions. Any AureaOS-specific code
  must be limited to desktop policy that has no suitable standard mechanism.
- Provider adapters must remain thin and preserve the original source,
  capabilities, device identity and native event semantics. The coordinator
  must not become a second event transport or a private application API.
- Do not claim a capability is supported merely because a device advertises
  it. Confirm that the pinned legacy compositor backend/libinput path actually delivers the
  required event and that Wayland clients receive the correct native protocol.
- Do not bypass legacy compositor backend's output transforms, focus rules, seat aggregation,
  cancellation semantics or lifecycle handling to make a desktop interaction
  appear to work.

The acceptance criterion is interoperability: standard Wayland applications
must continue to receive ordinary native pointer, touch and tablet events,
while AureaOS desktop policy can consume only the interactions it legitimately
owns. This contract does not authorize X11/Xwayland, C++ bridges, private
input sockets or a parallel protocol.

Implementation status remains incremental. This rule documents the boundary;
it does not assert that every provider has completed migration or hardware
validation.


### Native pointer sample decoding — 18 December 2026

The mouse and touchpad provider boundaries now receive the actual relative
motion deltas and horizontal/vertical axis amounts from the existing
libinput dispatch path. They classify these values into the existing typed
MouseSample and TouchpadSample variants. For motion, both accelerated and
unaccelerated deltas remain available at the boundary; native pointer handling
continues to receive the original libinput values unchanged. Scroll direction,
source metadata, v120 values and native Wayland axis delivery remain owned by
the existing legacy compositor backend/compositor path.

This is a real provider-decoding step, not yet gesture arbitration or a new
scroll engine: the typed samples are currently diagnostic inputs to the
coordinator bridge. No native protocol is replaced, and no parallel event
transport is introduced. Build and runtime verification remain pending.


### Typed mouse and touchpad provider samples — 18 December 2026

The provider bridge now decodes native pointer button events into distinct
mouse or touchpad button samples, without pretending a physical touchpad
button press is a finger tap. Swipe and pinch updates are represented by
update-specific sample variants containing only fields exposed by the native
libinput update event; finger-count metadata remains associated with gesture
begin events rather than being fabricated during updates. These samples are
currently traced at the provider boundary while the existing legacy compositor backend handlers
continue native delivery. They are not yet consumed by a desktop gesture
policy engine, and runtime verification remains pending.


### Complete native touchpad gesture samples — 18 December 2026

The provider boundary now records gesture begin metadata (finger count),
update values (swipe deltas or pinch scale/rotation), and end metadata
(including libinput's cancellation flag) for swipe, pinch and hold. Begin,
update and end remain separate lifecycle stages, and each sequence retains
its original coordinator owner until termination. The native legacy compositor backend gesture
handlers still receive the same libinput event values. This closes the typed
sample lifecycle at the adapter boundary; it does not yet implement desktop
action arbitration or alter which gestures clients receive.


### Transactional touchpad gesture ownership — 18 December 2026

The native pointer-gesture owner now reports whether it actually accepted a
begin or end transition. The libinput dispatch path claims or releases the
shared interaction-coordinator sequence only when that native lifecycle
transition succeeds. A second gesture rejected while another gesture owns the
seat can therefore no longer leave a phantom coordinator sequence. Native
Wayland gesture delivery remains unchanged for accepted sequences. This
synchronizes two existing ownership records; it does not introduce another
gesture recognizer or protocol.


### Coordinator-first touchpad arbitration — 18 December 2026

Touchpad gesture begin now reserves the shared coordinator sequence before
asking the existing legacy compositor backend gesture owner to start native delivery. If legacy compositor backend
rejects the begin, the reservation is rolled back immediately. Update events
are forwarded to native gesture handling only after the coordinator confirms
the original sequence is still active. End events continue to release the
coordinator only after the native owner accepts the matching end. This makes
the shared coordinator the first policy gate while retaining legacy compositor backend as the
native Wayland protocol authority. The implementation is still pending build
and device verification; no claim of completed hardware arbitration is made.

### Pen tip protocol release under mapping failure — 18 December 2026

The native tablet tip transition is no longer conditional on successful output
mapping. Tip-down is always delivered to legacy compositor backend; when no calibrated logical
position is available, the coordinator records a neutral System owner rather
than guessing Application or Desktop. Tip-up is always delivered before
optional semantic routing and always attempts to close the matching coordinator
sequence. A desktop activation is emitted only when the original owner was
Desktop and a valid release position exists. This prevents a temporary output
or calibration mapping failure from leaving a Wayland client with a stuck
tablet tip. Build and hardware verification remain pending.

### Shared desktop activation across pointing providers — 19 December 2026

Mouse primary activation, touchscreen taps and pen tip taps now converge on
one compositor-owned semantic entry point after each provider has established
that the desktop canvas owns the interaction. The common path checks the
visible Dock Launcher target first, then applies the existing desktop-canvas
selection and double-activation policy. It does not synthesize pointer events
or replace native wl_pointer, wl_touch or tablet-tool delivery.

Mouse secondary click and touchscreen long-press continue to use the same
desktop context-menu semantic action and layout/anchor contract. Application-
owned touch and pen contacts remain on their native Wayland protocol paths;
desktop actions are never duplicated for application-owned sequences.

This is an incremental consistency step, not completion of the full
four-provider coordinator migration. Pointer motion, scroll, window chrome,
Dock hit testing, panel controls and pen barrel-button policy still have
provider-specific routing that must be consolidated through shared semantic
actions where their physical meaning matches. Hardware capability and native
protocol support remain authoritative. No build, test, CI, ISO or hardware
validation has been run for this increment.


### Single-activation contract for Launcher and Dock — 19 December 2026

The Launcher uses toggle semantics, not double-click semantics: one primary
activation opens it while closed, and one further primary activation on its
Dock mark closes it while open. The Launcher model already implements this
open/close toggle and clears transient search state on close. The shared
compositor Launcher hit-test now applies Dock reveal policy before checking
its animated visible bounds, so direct touch and pen do not require a first
"wake-up" tap followed by a second activation.

Every interactive Dock target must have a single-primary-activation contract:
one click/tap activates the target exactly once. This includes pinned app
entries, running-app entries, window previews, Launcher, Quick Settings,
clock/Date & Time, and other visible controls. A target must not require a
double click, and a reveal gesture must not consume the same activation when
the target is visibly hit-testable. Repeated press/release delivery must be
consumed per physical sequence so one action cannot be dispatched twice.

Current implementation boundary: the full Dock target routing in
compositor/pointer_button.rs is still mouse/pointer-specific. The shared
Launcher reveal/activation path is now used by desktop-owned touchscreen and
pen taps, but the remaining Dock controls and app/window entries have not yet
been migrated to shared location-based semantic routing for touch and pen.
Do not describe all Dock controls as cross-device complete until that work is
done. Preserve native wl_pointer, wl_touch and tablet-tool delivery to
application surfaces; do not synthesize pointer events to fake parity.

No build, tests, CI, ISO or hardware validation was run for this increment.

### Touchscreen focus semantics — legacy compositor backend — 19 December 2026

The `TouchHandle::down` call establishes the focus target for a touch slot.
legacy compositor backend explicitly documents that `TouchHandle::motion` does not update
that focus: its focus argument is available for finding drag-and-drop targets.
AureaOS may therefore recompute `touchscreen_focus(location)` for motion
without transferring an active contact to the surface currently underneath
it. Keep the original down-time focus behavior and do not remove the motion
hit-test unless the compositor also implements an explicit drag-and-drop
policy that needs it. This is an API-level source verification, not hardware
validation.


### Durable touchscreen calibration — 19 December 2026

Touchscreen affine calibration is now stored separately from tablet calibration
in `~/.config/aureaos/input/touchscreens.toml` (or the active
`XDG_CONFIG_HOME`). Profiles are keyed by the provider's stable physical
device identity, never by the compositor's session-scoped InputDeviceId.
A newly connected touchscreen restores its profile when that identity is
available. Calibration changes are validated before persistence, written
atomically with restrictive file permissions, and applied to runtime state
only after a successful save. Reset also persists before clearing runtime
state. If the backend cannot provide a stable identity, or the preferences
file cannot be safely loaded or written, the operation fails rather than
pretending the setting is durable.

Touchscreen-to-monitor assignment is persisted only when both the
touchscreen and monitor have verified stable physical identities. The Shell
controller accepts the shared runtime DisplayId, and the compositor resolves
it through the live display inventory before applying the assignment; the
compositor's private OutputId never crosses the shared API boundary. When
stable identity evidence is unavailable, the assignment is session-only and
any older durable preference for that touchscreen is removed rather than
silently restored later. Ambiguous monitor identity never triggers automatic
rerouting.

The Shell-to-compositor command channel now carries calibration, reset,
monitor assignment and unassignment requests into the Calloop event loop.
The compositor validates the connected device kind and target output before
applying them. The System Settings UI does not yet expose these operations:
device-specific calibration/assignment status, monitor choices and the
guided calibration flow remain outstanding.

No build, tests, CI, ISO or hardware validation was run for this increment.


## Mouse settings and observed scroll capabilities — 2026-12-19

- Mouse acceleration and speed controls in System Settings now use the same
  960×600 artwork coordinate space as their rendered controls. A supported
  control click is consumed by Settings, so it cannot also activate a window
  underneath. The duplicated mouse hit-test branch has been removed.
- Horizontal and vertical wheel capabilities are added to a mouse descriptor
  only after libinput emits a real event for that axis. High-resolution scroll
  is reported only after a sub-detent or fractional v120 increment is observed.
  Capability changes are published through the pointing-device inventory, so
  trusted Settings clients can refresh without guessing from product names.
- Raw auxiliary button codes remain forwarded unchanged to Wayland clients.
  Per-button remapping and mouse-specific wheel behavior controls are still
  outstanding; this change reports observed hardware behavior and does not
  claim those advanced controls are implemented.
- No build, test suite, or physical-device validation has been run for this
  change set.


### Per-mouse auxiliary button mapping — 2026-12-19

AureaOS now exposes a shared semantic mapping contract for auxiliary physical
mouse buttons (Linux button codes 0x113 through 0x11f). Supported actions are
Pass-through, Primary, Secondary, Middle, Back, Forward and Disabled. The
default is Pass-through, preserving the original physical code for native
Wayland clients. Primary, secondary and middle physical buttons are not
configurable through this auxiliary mapping API.

The compositor resolves the action on press and latches the resulting logical
button until the matching physical release. This prevents a settings change
between press and release from leaving a logical button held or releasing a
different button. Disabled events are suppressed as a complete physical
sequence. Device removal clears runtime mappings and latched transitions.

Mappings are persisted by stable physical device identity in
`~/.config/aureaos/input/pointer-buttons.toml` (or the active
`XDG_CONFIG_HOME`) using atomic replacement. Devices without a stable
identity retain session-only mappings. The compositor exposes a settings API,
but the graphical per-device controls have not yet been connected.

No build, tests, CI, ISO or physical-hardware validation has been run for this
increment.


Store hardening follow-up (19 December 2026): the configuration path now resolves directly from `XDG_CONFIG_HOME`, falling back to `~/.config`; the atomically replaced temporary file is explicitly set to mode `0600` on Unix. Loading rejects empty stable device identities and auxiliary button codes outside `0x113..=0x11f`, preserving the existing read-only-on-invalid-file behavior. Device disconnect now also clears runtime and latched mappings while retaining the persistent profile.

### Observed auxiliary mouse buttons — 2026-12-19

The compositor records auxiliary button codes only when a registered mouse emits a real libinput pointer-button event. The per-device list is sorted for deterministic Settings presentation and is cleared on disconnect. This avoids advertising buttons inferred from a model name or from the generic side-button capability. It is runtime observation only; persistent action mappings remain in the dedicated pointer-button store. The Settings snapshot and learn-button interaction are the next integration step.


### Mouse button assignments in Settings — 2026-12-19

The Pointing Settings snapshot now carries each connected mouse's observed auxiliary button codes together with the effective configured action. Each detected button is rendered as an aligned, individually clickable slot on its mouse card. A primary-button click cycles that slot through PassThrough, Primary, Secondary, Middle, Back, Forward, and Disabled; the selected action is persisted through the per-device mapping store when a stable hardware identity is available. The interaction consumes the click so it cannot fall through to the desktop. Devices without a stable identity retain the mapping for the current session only.


### Aggregated remapped mouse-button lifetimes — 2026-12-20

Mapped pointer delivery now preserves both identities through the compositor:
the physical button code from libinput and the logical button selected by the
per-device mapping. Seat state is aggregated by physical source rather than
only by logical button. If two physical buttons (or buttons on two mice) map
to the same logical action, the first press is delivered once and the logical
release is delayed until the final physical source releases it. Disconnect
removes that device's physical contributions and synthesizes a logical release
only when no other device still holds the same action.

The mapping remains latched from physical press through its matching release;
changing a setting mid-press cannot change the release identity. Disabled
buttons remain suppressed. This change does not alter native pass-through
button codes or intercept auxiliary buttons in desktop chrome.

No build, tests, CI, ISO or physical-hardware validation was run for this
increment.
