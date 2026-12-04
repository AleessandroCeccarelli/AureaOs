# SPDX-License-Identifier: GPL-3.0-or-later

# AureaOS — Input Event Coverage Audit

**Status:** source/API audit, not runtime validation  
**Backend baseline:** Smithay 0.7.0 / Smithay-reexported input 0.9.1 / libinput 1.21 API minimum  
**Last reviewed:** 4 December 2026

## Purpose

Record which input event families are represented by Smithay 0.7 and how AureaOS currently routes them. Device capability detection must not be confused with event delivery or feature support.

## Smithay 0.7 event surface

Smithay 0.7 `backend::input::InputEvent` includes:

- Device lifecycle: `DeviceAdded`, `DeviceRemoved`
- Keyboard: `Keyboard`
- Relative and absolute pointer motion: `PointerMotion`, `PointerMotionAbsolute`
- Pointer buttons and axes: `PointerButton`, `PointerAxis`
- Swipe, pinch and hold gesture begin/update/end events
- Touch down, motion, up, cancel and frame events
- Tablet tool axis, proximity, tip and button events
- Switch changes: `SwitchToggle`
- Backend-specific `Special`

**There is no TabletPad event variant or TabletPad event trait in this Smithay 0.7 input event enum.** The device capability `DeviceCapability::TabletPad` exists, but that capability alone does not provide pad button/ring/strip event delivery through this enum. Do not add guessed variants or claim pad control support without a different verified API/backend path.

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
| Tablet pad controls | No corresponding Smithay 0.7 InputEvent path | Not available through this event API |
| Special backend events | No AureaOS policy | Ignored |

## Native input dependency policy — 2026-11-25

- Smithay is an ordinary crates.io Rust dependency, pinned to `=0.7.0`; Cargo fetches it and records the exact resolved crate graph in `Cargo.lock`. AureaOS does not copy Smithay source into its repository.
- The compositor activates Smithay's `backend_libinput` only for the native DRM backend and uses Smithay's re-exported `input 0.9.1` types. A redundant direct `input 0.10.0` dependency previously created a second crate instance and did not unify features with Smithay; it has been removed from the workspace manifest and lockfile.
- Fedora Linux 45's packaged libinput version is checked by the native compatibility CI job. The compositor must use only APIs exposed by the pinned Smithay 0.7.0 dependency; do not infer availability from newer standalone `input` crate versions.

## Source changes in this audit

- Connected `PointerMotionAbsolute` to the compositor. A single enabled output provides an unambiguous target and allows output-local coordinates to be mapped into global logical coordinates. Multi-output layouts remain blocked until per-device output assignment is available.
- Added explicit `SwitchToggle` handling. It records device, switch and state. Power/session policy for lid close and tablet mode remains outside the compositor input router.
- Kept the final wildcard for future/non-actionable backend variants; the known absolute and switch cases are no longer silently swallowed.

## Follow-up implementation sequence

1. Expose the existing per-device absolute-pointer output assignment through trusted display/input settings and persist the user's selection; do not guess a monitor on multi-output desktops.
2. Define ownership and policy for lid-close and tablet-mode switches in the session/power-management layer; the compositor should consume resulting state, not own power policy.
3. Revisit tablet-pad support only if Smithay adds a supported event path or AureaOS adopts a separately verified libinput integration that does not fork/patch blindly.
4. Keep tool buttons distinct from tablet-pad buttons: current tablet-tool button routing does not imply pad support.

## Verification

Current automated validation: CI run `47317532112` passed Fedora 45 compilation, DRM/GLES feature checks, workspace tests, formatting and dependency audit for the source state before the final dependency cleanup. The dependency cleanup is being revalidated by the current CI run. This does not certify physical input delivery. Keyboard, pointer, touch, gesture, tablet and multi-output behavior still require a grouped session on the target Lenovo; tablet-pad controls remain unavailable through Smithay 0.7's `InputEvent` API.


## Device inventory distinction — 2026-11-24

AureaOS now distinguishes `InputDeviceKind::Tablet` (a pen/tablet-tool device with routed tool events) from `InputDeviceKind::TabletPad` (a pad-only device). Pad-only devices remain visible in the pointing-device inventory and retain their discovered pad capability counts, but they are not accepted by pen calibration or tablet-to-output assignment APIs. Devices exposing both `TabletTool` and `TabletPad` are classified as `Tablet`, with pad capabilities retained in the descriptor. This is inventory accuracy only; Smithay 0.7 still provides no pad-control event route.

## Tablet output disconnect policy — 2026-11-24

Pen-tablet output mappings now follow the same no-surprise rule as touchscreen mappings. When an explicitly assigned output disconnects, the assignment is retained as unavailable and the tablet resolves to no target; it is not silently changed to the full desktop or another remaining output. An explicit reassignment restores routing, while an explicit unassignment restores the default full-desktop mode. Device removal clears both the assignment and unavailable state. This is a source-level policy change; runtime behavior remains pending grouped Fedora validation.

## Pen-tablet motion and monitor gaps — 2026-11-24

When a tablet is mapped to the full desktop, the rectangular calibration extent can span empty gaps between non-adjacent or offset monitors. Tablet coordinates are now constrained against the actual enabled output rectangles after calibration. A point falling in a gap is moved to the nearest valid output edge, following the same geometry policy already used by relative pointer motion. For a tablet explicitly mapped to one output, the candidate geometry is restricted to that output, so the pen cannot escape its assigned display. This does not change touchscreen transforms. Generic absolute-pointer routing is now available only on single-output desktops; multi-output routing still awaits explicit assignment.


## Touch cancellation semantics — 2026-11-25

- Smithay 0.7 provides `TouchHandle::cancel` as a seat-wide operation; it does not expose per-device cancellation.
- AureaOS now applies an explicit **seat-wide cancellation policy**: a `TouchCancel` is acted on only when the originating device owns at least one active slot. The compositor then clears every active physical-to-seat slot mapping and emits exactly one `TouchHandle::cancel` for the seat.
- This intentionally cancels concurrent contacts from other touchscreens too. That is required to keep the server's aggregated Wayland seat state consistent with the protocol event. Their physical contacts may still be down, but no stale slot remains; subsequent motion/up events are ignored until a fresh down allocates a new slot.
- A cancel from a device with no active slot is ignored, so a spurious/late event cannot cancel another device's live sequence.
- Device removal reuses the same cancellation path before clearing the remaining per-device settings and mappings.
- The slot registry exposes `clear_all` to make the seat-wide reset explicit and has a unit test proving that contacts from all devices are removed.
- This is a source-level correction only. No build, Cargo check, rustfmt, test execution or hardware validation was performed; grouped validation remains pending.


## Touchpad interaction profile — 2026-11-25

AureaOS adopts a macOS-inspired touchpad profile while keeping the behavior native to Linux/libinput and Wayland rather than emulating macOS drivers:

- One-finger movement controls the pointer; ordinary mouse buttons and wheel events retain standard libinput semantics.
- Two-finger scrolling is handled by the existing axis path. Natural scrolling remains a per-device preference and is applied only when the hardware/driver supports it.
- Pinch and swipe sequences continue to be forwarded through the Wayland pointer-gestures protocol to applications that support them.
- Three-finger horizontal swipes switch workspaces; three-finger upward swipes open AureaOS Overview. Direction and minimum-distance checks prevent short or predominantly vertical movement from accidentally switching workspaces.
- Four-finger pinch remains an Overview shortcut as an additional gesture.
- Tap-to-click, tap-and-drag and disable-while-typing remain per-device libinput settings, with capability-aware status reporting.

The three-finger upward swipe requests Overview, and the three-finger downward swipe requests App Exposé. Both bindings are part of `GestureProfile` and have focused tests for direction, dominant axis and minimum movement threshold. The compositor routes these semantic requests through the existing shell interaction channel; the shell currently stores the requested panel state, while the finished visual panel surfaces remain separate presentation work. Launchpad-style gestures, configurable finger counts, gesture sensitivity UI and user-editable per-device gesture profiles are not yet implemented.

Mouse handling remains standards-based: left/right/middle and additional buttons where exposed, relative/absolute motion, vertical/horizontal wheel axes, acceleration profile/speed and per-device settings. Gaming-specific DPI buttons, vendor macros or aim-assist features are not assumed; those are hardware/vendor-specific and should only appear when reliably exposed by libinput.

No build, Cargo check, rustfmt or test execution was performed for this source update; grouped validation remains pending.


## Touchpad gesture map — 2026-11-25

The default navigation gestures are:

- **Three fingers, swipe left:** move to the next virtual desktop/workspace.
- **Three fingers, swipe right:** move to the previous virtual desktop/workspace.
- **Three fingers, swipe up:** request AureaOS Overview.
- **Three fingers, swipe down:** request the App Exposé-style panel.
- **Four fingers, pinch:** request AureaOS Overview as an alternative.
- **Two fingers, scroll:** scroll content vertically or horizontally; it does not switch workspaces.

Horizontal navigation is already resolved by `GestureProfile`: a negative accumulated horizontal delta selects `NextWorkspace`, while a positive delta selects `PreviousWorkspace`. Vertical gestures are distinguished by their dominant axis and minimum movement threshold, so an ordinary diagonal or short scroll should not trigger a desktop action.

The compositor applies workspace changes directly. Overview and App Exposé are sent to the shell as semantic requests; the shell currently stores the requested panel state. The finished visual panel surfaces are a separate presentation task and are not claimed complete. User-configurable gesture counts and sensitivity remain future work.

No build, Cargo check, rustfmt or tests were run; grouped validation remains pending.


## Keyboard fallback for touchpad navigation — 2026-11-25

Desktop navigation is available without a touchpad. The global keyboard resolver uses the same semantic actions as the touchpad interaction path:

- `Super + Ctrl + Left`: previous virtual workspace.
- `Super + Ctrl + Right`: next virtual workspace.
- `Super + Ctrl + Up`: request AureaOS Overview.
- `Super + Ctrl + Down`: request App Exposé.

The compositor consumes recognized press, repeat and matching release events so these global combinations are not leaked to the focused application. Unrecognized combinations continue through the normal Wayland keyboard path. The workspace bindings call the compositor workspace switch operation; Overview and App Exposé are sent to the shell using the existing desktop-interaction channel.

This provides equivalent keyboard access for a mouse-and-keyboard setup. The visible Overview and App Exposé surfaces remain separate shell presentation work. The bindings are defaults; a user-facing shortcut customization interface is not yet implemented.

No build, Cargo check, rustfmt, test execution or hardware validation was run. Grouped validation remains pending.


## Pointing-device hot-unplug ordering and identity — 2026-11-25

- On `DeviceRemoved`, AureaOS now clears active gesture ownership, cancels any active touchscreen contacts, synthesizes releases for buttons still held by that device, removes interaction/calibration/output-routing state and clears per-device pointer/touchpad preferences before removing the device from the live inventory.
- The backend then removes the cached touchpad apply record and retained libinput handle, and finally reconciles the seat's touchscreen capability. This ordering avoids relying on an inventory entry that has already been deleted while protocol state is being cleaned up.
- Device IDs are deterministic hashes of the current kernel input sysname. They are session/runtime identifiers, not persistent physical-device identities: event-node numbering may change across reboot or reconnect. Per-device overrides are runtime state and must not be treated as durable hardware profiles.
- Focused source tests cover deterministic ID derivation for equal sysnames and distinct IDs for the current test sysnames, plus PointerManager button/preference isolation and cleanup. Hash collisions remain theoretically possible, as with any 64-bit hash; no persistent identity guarantee is made.
- No build, Cargo check, rustfmt, test execution or hardware hot-unplug/reconnect validation was run. Grouped validation remains pending.


## Pointing-device reclassification and lifecycle ownership — 2026-11-25

- Discovery now registers devices through the compositor's `PointerManager` boundary; the raw registry mutation methods are crate-private so server dispatch cannot bypass per-device preference reconciliation.
- When an existing sysname is re-announced with a different device kind, `PointerManager` reconciles overrides: mouse pointer preferences may remain valid when a touchpad becomes a mouse, touchpad-only preferences and apply reports are cleared, and pointer preferences are cleared when the device is no longer a mouse/touchpad.
- A unified compositor disconnect method first clears compositor/protocol state (including pending button releases and active contacts/gestures), then the manager removes preferences, button bookkeeping and the inventory entry. The server subsequently drops cached touchpad handles/reports and reconciles the seat touch capability.
- Added focused source tests for preference reconciliation, stale touchpad report removal and manager disconnect cleanup. These tests are not yet compiled or executed.
- No build, Cargo check, rustfmt, test execution or hardware hotplug validation was run. Grouped validation remains pending.

### Unsupported re-announcement cleanup — 2026-11-25

When libinput re-announces a sysname whose capabilities no longer classify it as a supported pointing device, the dispatch path now retires any prior pointing registration through `disconnect_pointing_device`. It also removes cached touchpad handles and applied-setting state, then refreshes seat touchscreen capability. This closes the stale-registration case where `DeviceAdded` previously produced no descriptor and therefore skipped lifecycle cleanup. A manager regression test covers disconnecting and reconnecting the same session ID and verifies that button and per-device preference state do not leak into the new connection. Source tests added; not executed in this change.

### Ignore queued events after device removal — 2026-11-25

Pointer motion, buttons, axes, swipe/pinch/hold gestures, touchscreen contact events and touch-frame notifications are now dispatched only while their sysname-derived device ID remains in the pointing-device inventory. This prevents a late queued event from recreating pressed-button or gesture state after `DeviceRemoved` has completed cleanup. Keyboard and tablet-tool paths remain owned by their separate lifecycle handlers. Source changes are committed; runtime validation remains pending.

### Tablet-tool hot-unplug filtering — 2026-11-25

- Tablet-tool proximity, axis, tip and button events are now checked against the live pointing-device inventory before they reach Smithay. Queued events arriving after removal are discarded, so they cannot recreate tablet/tool state.
- Tablet seat removal now uses the device kind captured in the registered descriptor at connection time. It no longer relies on tablet capabilities being present again in the `DeviceRemoved` payload, which may already have lost metadata.
- Commits: `e77f86a` (stale tablet-tool event filtering), `48a55af` (registered identity for tablet removal).
- Smithay 0.7 documentation confirms that touch focus is established on `TouchHandle::down`; the focus passed to `motion` is for drag-and-drop targeting and does not retarget the active contact. The existing touchscreen motion path therefore remains unchanged.
- No build, Cargo check, rustfmt, test execution or physical-device hot-unplug validation was run. Grouped validation remains pending.

### Multi-tablet tool ownership — 2026-11-25

- The compositor now records which physical tablet devices have been observed using each Wayland tablet-tool descriptor.
- On device removal, a tool is removed only after its last associated tablet disconnects. This avoids leaving stale pen/eraser tools advertised after unplug, while preserving a uniquely identified pen that is still associated with another connected tablet.
- Tool ownership is cleared when the tablet seat becomes empty.
- Commits: `7272e04` (ownership state), `35cf3b5` (disconnect cleanup).
- This covers tablet-tool lifecycle only. Smithay 0.7 explicitly does not implement tablet-pad support in its tablet abstraction; pad buttons, rings and strips remain unavailable through the current backend and must not be advertised as working.
- No build, Cargo check, rustfmt, test execution or physical-device validation was run. Grouped validation remains pending.



### Touchpad capability classification — 2026-11-25

- Touchpad discovery now considers libinput scroll-method support in addition to gesture events, tap configuration and disable-while-typing support.
- This prevents scroll-only touchpads from being misclassified as ordinary mice when a driver exposes no tap/DWT/gesture capability.
- The backend configuration path reuses the same discovery predicate, avoiding disagreement between inventory classification and setting application.
- Added focused source tests for scroll-only recognition and rejection of devices with no touchpad-specific configuration.
- Commits: `f6c9cf8` (classification), `ff722e3` (shared policy), `908a00c` (explicit configuration result type).
- No build, Cargo check, rustfmt, test execution or hardware validation was performed; grouped validation remains pending.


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
every other touchscreen. Smithay 0.7 exposes Wayland touch cancellation at seat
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

Smithay 0.7's tablet abstraction does not implement tablet-pad input. The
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
Build/test validation and physical mouse checks (movement, left/right/middle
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

Implementation note — 2026-11-25: `pointer_button.rs` now calls the desktop hit-test path for primary clicks on empty space and for secondary clicks before requesting the context menu. Window surfaces still take precedence. The shell currently stores the context-menu request and logical pointer position only; the actual graphical menu surface and its actions are not implemented yet. Source commit: `80483c23`.

## Absolute pointer display assignment — 2026-11-25

Absolute pointer motion now resolves the originating device through a dedicated per-device output map. On a single-output desktop, an unassigned device retains the safe automatic fallback. On multi-monitor desktops, an explicit assignment is required; events are ignored rather than routed to an arbitrary display. The compositor exposes assign, unassign and resolve operations, validates that the device advertises pointer motion and that the selected output is enabled, and removes mappings when the device or output is removed. A stale output assignment is not silently redirected. Focused map tests cover single-output fallback, explicit assignment, stale-output handling, reassignment, unassignment and device removal. These tests are source additions only and have not been compiled or executed; physical absolute-pointer testing remains pending.
 
### Desktop context-menu dismissal — 2026-11-25

The desktop context-menu request now has a shared open-state bit and a dedicated `DismissContextMenu` interaction. Escape is intercepted only while that menu is open, including its matching key release; otherwise Escape is forwarded to the focused Wayland client. A primary click on the desktop canvas or any click on an application surface dismisses the desktop menu. A secondary click on the desktop updates its anchor position. The Shell closes only the ContextMenu panel, not Overview/App Exposé.

This is input/state behavior, not a rendered menu. The native panel renderer and menu-item hit testing/actions remain unimplemented. Source tests were added but not executed; no build/fmt/check was run.

### Desktop context-menu layout contract — 2026-11-25

A technology-independent menu layout contract now defines the initial four desktop commands and logical row hit regions. `DesktopContextMenuLayout::command_at` resolves only actionable rows; padding remains part of the panel but does not activate an item. Placement is constrained to the target output using the shared desktop panel geometry helper.

This is source-level API groundwork only. The compositor does not yet consume this layout for pointer hit testing, and selecting a row does not yet dispatch a shell command. The OpenGL ES panel renderer and visible menu remain incomplete. Tests were added but not executed; no build, fmt or check was run.

### Context-menu command handoff — 2026-11-25

The shared desktop interaction contract now carries a typed `ContextMenuCommandSelected` event. The command exposes a canonical Italian label (`Usa come sfondo` for wallpaper selection). ShellRuntime closes the menu and queues the command for its owning service; it does not perform filesystem or settings operations itself.

This establishes semantic dispatch only. Pointer hit-testing against the visible menu and the actual command services are still pending. Source tests were added but not executed; no build/fmt/check was run.


### Context-menu row hit-testing — 2026-11-25

The compositor now shares the menu's global logical anchor and reconstructs its output-constrained DesktopContextMenuLayout during pointer input. A left press over an actionable row sends ContextMenuCommandSelected; a press in menu padding dismisses without action. A press outside dismisses the menu and continues through normal pointer routing. The press and matching release are consumed whenever the menu itself is hit, preventing click-through to a mapped Wayland surface.

This is semantic input routing only. The menu has light/dark SVG masters and a Noto Sans host-rasterization script, but the RGBA assets have not been generated/inspected and the OpenGL ES frame renderer does not yet draw the panel. The menu remains invisible until that renderer and asset-loading path are integrated. No build/fmt/check/tests were run.


## Native cursor first-frame guarantee — 2026-11-25

The compositor-owned arrow texture is a required part of the desktop's initial pointer presentation. Its 32×32 RGBA upload is now completed once before the first frame that needs it, rather than leaving an upload fence pending and relying on a later mouse event to request another frame. This prevents the startup-centering frame from clearing the output without drawing the arrow when the pointer is otherwise idle. The texture remains cached for the OpenGL ES device lifetime; subsequent frames do not upload it again. This is a source-level correction only. The grouped Fedora build/check/test and physical pointer validation remain pending.


## Pointer placement after output hot-unplug during a client grab — 2026-11-26

Output topology changes must not forcibly terminate an active Wayland pointer grab. The compositor now records a deferred pointer recenter when an output-driven placement request is blocked by a grab. Output reconciliation also detects when the current pointer location becomes invalid under the new enabled-output union while a grab is active and marks placement for retry. After each Calloop dispatch, the DRM event loop checks the pending flag; once Smithay has released the grab, the pointer is centered on an enabled output and all output frames are requested. The retry is event-loop driven and does not add a timer or poll while no placement is pending. This is source-level lifecycle hardening only; physical hot-unplug and popup-grab validation remain pending.


## Per-device pointer preference and shake isolation — 2026-11-26

Relative motion now carries its originating `InputDeviceId` through the compositor handler. Acceleration already uses the effective per-device pointer profile; shake-to-locate now uses the same per-device preference rather than reading only the global default. `PointerShakeManager` keeps independent unaccelerated-motion histories per physical device and drops that history on disconnect or when the feature is disabled for that device. This prevents alternating movement from two separate mice/touchpads from being combined into a false shake gesture. Source tests cover interleaved-device isolation and device-specific cleanup; they have not been executed.


## Live pointer preference channel — 2026-11-26

- Added a technology-independent `PointerSettingsController` and `PointerSettingsCommand` to the desktop API.
- The shell owns the controller and exposes a device-scoped `set_pointer_settings` entry point. The compositor receives commands through its Calloop-owned channel; unknown devices and non-mouse devices are rejected.
- Accepted settings update the compositor's per-device pointer profile and are applied immediately to the retained live libinput handle. Handles are removed on disconnect/reclassification; acceleration is reapplied after session activation.
- The shell-to-compositor channel is wired through the application, desktop factory, compositor factory and Wayland server. No Settings UI was added.
- Pointer speed/profile controls and double-click timing remain deferred to the future System Settings input page alongside touchpad preferences. The desktop double-click interval remains unchanged.
- Source changes only. No Cargo build, rustfmt, tests or physical-device validation were run.



## Mouse buttons, wheel and input-session restoration — 2026-11-26

- Standard auxiliary mouse buttons (`BTN_SIDE`, `BTN_EXTRA`, `BTN_FORWARD`, `BTN_BACK`) already arrive through the common libinput `PointerButton` event and are forwarded with their original Linux button codes to the Wayland seat. Desktop context-menu hit testing now claims only primary/secondary clicks; auxiliary buttons are never swallowed by the desktop menu. Added unit coverage for this routing boundary.
- Vertical and horizontal wheel input is already delivered as Wayland axis frames. The dispatch preserves continuous values, high-resolution `v120` values, source type and relative direction. Existing axis tests cover finite-value filtering and representable `v120` conversion.
- The compositor now retains live libinput handles for connected mice only while registered. Pointer preference commands apply acceleration settings immediately to that handle. Device removal and reclassification clear the retained handle.
- On libseat session activation (for example, returning from another VT), saved mouse acceleration is reapplied to all retained mouse handles; touchpad acceleration is also restored through its separate retained-device registry. Existing held-button release on pause and device-removal cleanup remain in place.
- Hotplug, physical side-button behavior, wheel behavior and VT suspend/resume still require hardware validation. No build, rustfmt, cargo check or tests were run in this source-editing session.

## Startup pointer placement and shake-to-locate — 2026-11-26

The DRM builder initializes the seat pointer, publishes initial outputs, and centers the pointer on the first enabled output before opening the Wayland socket. The seat starts with a named default cursor, and the native cursor renderer has a first-frame upload guarantee. The centering helper operates in global logical coordinates, including non-zero and negative output origins. It currently selects the first enabled output in registry order; a persistent user-selected primary display is not yet represented.

Shake-to-locate is implemented for relative pointer motion and enabled by default. It consumes unaccelerated deltas and maintains independent histories per physical device. Mouse and touchpad events share this relative-motion path; libinput swipe/pinch gestures remain separate. The visual response includes temporary enlargement and a fading trail behind the compositor-owned cursor. The trail does not replace or alter client-provided Wayland cursor surfaces. Source-level tests exist but have not been executed. Hardware validation, Cargo build/check and tests remain pending.

## Native cursor locate trail

The locate gesture records up to three recent global logical pointer positions. Samples are throttled to one every 24 ms and fade linearly over 220 ms. The immutable render-scene snapshot carries these samples to a dedicated OpenGL ES trail geometry module, which reuses native cursor hotspot handling, output transforms, fractional scaling and per-output clipping. A separate fragment shader receives per-impression opacity through fragment-stage push constants; the trail is composited immediately before the live native cursor. The compositor event loop continues 16 ms frame scheduling while either the locate animation or trail lifetime is active. Client-provided Wayland cursor surfaces and normal surface rendering keep their existing pipeline.


## Desktop double-click timing control — 2026-11-26

The desktop click tracker no longer hard-codes its interval in the comparison path. It now stores an interval per compositor instance, defaults to 400 ms, and exposes compositor setter/getter methods in milliseconds. Values are clamped to 150–1000 ms; changing the interval clears a pending first click so two clicks measured under different policies cannot be combined. The spatial threshold remains 4 logical pixels. Unit tests were added for runtime interval changes and clamping. This is a compositor control surface, not yet a Settings UI or persisted user preference. No build or tests were run.

## Global desktop pointer behavior preferences — 2026-11-26

Added a dedicated `DesktopPointerBehaviorSettings` API and channel, separate from per-device mouse/touchpad profiles. The Shell runtime now sends global behavior updates through the desktop composition root to the compositor event loop. The compositor persists the double-click interval in `$XDG_CONFIG_HOME/aureaos/input/desktop-pointer.toml` (or `~/.config/aureaos/input/desktop-pointer.toml`), using versioned TOML, restrictive file permissions and atomic replacement. The default remains 400 ms; values are clamped to 150–1000 ms. The saved preference is restored during compositor startup. Settings UI and physical hardware validation remain pending. No build or tests were run.


## Touchpad gesture actions through the Shell — 2026-11-26

Completed swipe, pinch and hold sequences are resolved per input device by the compositor interaction engine. Cancelled sequences are discarded; device removal clears both active sequences and queued actions. A single owner protects the Wayland seat gesture stream, while normalized events are forwarded to focused Wayland clients through the pointer-gestures protocol.

AureaOS desktop bindings are resolved separately: horizontal three-finger swipes switch workspace in the compositor; three-finger vertical swipes request Overview or App Exposé; four-finger pinch requests Overview; single-finger hold requests the context menu at the current logical pointer position. Overview, App Exposé and context-menu requests are sent through the desktop interaction channel and applied to Shell-owned DesktopPanelState. Workspace changes are also mirrored to Shell state.

Shell runtime tests cover compositor-originated panel requests, context-menu position, workspace synchronization and event-loop delivery. A further event-loop test was added for the complete sequence of Overview, App Exposé and context menu. These tests have not been executed.

Important presentation boundary: DesktopPanelState records which surface should be shown and its context-menu position; it is not itself a renderer. The native Overview, App Exposé and context-menu OpenGL ES presentation/hit-testing paths must be completed and validated separately before claiming that these gestures visibly open finished panels. No hardware or grouped build validation has been performed.


## Native desktop panel presentation audit — 2026-11-26

The compositor rendering path has been checked against the Shell gesture state:

- **Context menu:** this is already connected to the OpenGL ES composition path. `AureaCompositor::render_scene` captures its output-constrained layout and theme; `OpenGL ESSurfaceCompositor` requests the theme-specific pre-rasterized artwork, obtains a cached texture binding, computes output-local geometry and draws it after ordinary Wayland surfaces. Client cursor surfaces and the compositor cursor remain above it. Pointer hit testing uses the same logical menu layout and sends command/dismiss interactions to the Shell.
- **Asset dependency:** context-menu presentation requires the generated `icons/generated/context-menu/context-menu-{light,dark}-256.rgba` payload beneath `/usr/share/aureaos/human-interfaces` (or `AUREA_HUMAN_INTERFACES_ROOT` for development). If loading fails, the current renderer logs the failure and skips the menu draw; the interaction state and hit regions can still exist. The generated asset payload and visual appearance must be verified separately.
- **Overview and App Exposé:** completed gestures reach the Shell and update `DesktopPanelState`, but the compositor render scene has no corresponding panel snapshot, layout, texture preparation or draw pass. These panels are therefore not visually implemented by the current OpenGL ES path. A shared panel presentation contract and actual panel content/layout are still required; do not report the gesture-to-state wiring as a visible panel.
- **Validation boundary:** source-level tests cover gesture dispatch, Shell event-loop state changes and context-menu geometry. No build, automated test run, generated-asset visual inspection or physical monitor test was performed during this audit.

Next implementation step: define an immutable, technology-independent panel presentation snapshot (active panel, output-local placement and panel-specific content) shared from Shell to compositor; then implement separate bounded artwork/content preparation and OpenGL ES draw passes for Overview and App Exposé. Keep context-menu command hit testing and visual geometry sourced from the same layout contract.


## Shared panel presentation snapshot — 2026-11-26

The Shell-to-compositor panel state now has a frame-safe shared projection:

- `DesktopInteractionSender` publishes the active panel kind (Overview, App Exposé or Context Menu) through an owned, lock-protected snapshot whenever the corresponding interaction is accepted by the channel.
- Dismissing the context menu or selecting a context-menu command clears the active-panel projection; opening Overview or App Exposé replaces the previous panel and clears the context-menu anchor.
- `AureaCompositor::render_scene` samples the active kind and stores it in immutable `RenderScene` state. A render backend can now distinguish panel requests without reaching into Shell state or retaining a lock during GPU work.
- A Desktop API regression test covers the transitions and context-menu anchor lifecycle.

This is the presentation contract/wiring layer only. No Overview or App Exposé layout, window-thumbnail model, OpenGL ES texture upload, draw pass, or panel-specific hit testing has been implemented yet. The renderer must still consume this snapshot and build the actual visual surfaces. Context-menu drawing continues through its existing dedicated geometry/asset path.

## Window preview geometry for Overview and App Exposé — 2026-11-26

Added a technology-independent DesktopWindowPreviewLayout to the Desktop API. It accepts stable window identifiers and source logical dimensions, then calculates output-global logical preview rectangles for a configurable grid. The layout preserves each source aspect ratio, supports configurable columns/margins/gaps, and safely skips invalid source dimensions or identifiers. The same contract can be used by Overview and App Exposé without duplicating geometry rules in the OpenGL ES renderer.

The model is currently a geometry primitive only: it is not yet populated from mapped XDG toplevels, does not capture or upload thumbnail textures, and is not connected to pointer hit testing or a OpenGL ES draw pass. Context-menu presentation remains separate. Unit tests were added for aspect-ratio preservation, global output origins, invalid inputs and insufficient layout space; they have not been executed. No build or formatting command was run.

## AureaOS 1.0 pointing-device scope decision — 2026-11-26

For the first release acceptance scope, native mouse and touchpad handling are in scope. The existing touchscreen contact path remains supported as a separate absolute-input family. Wacom pen/tablet and Tablet Pad features are deferred and are not blockers for closing the 1.0 mouse/touchpad block. Smithay 0.7's missing Tablet Pad event path remains documented; no unsupported pad controls are advertised.

The source-level audit confirms separate persistent physical-device profiles for mouse and touchpad, separate live Shell-to-compositor settings channels, global double-click interval persistence, capability-aware touchpad apply reports, and session-reactivation reapplication. The System Settings UI is a later presentation task; backend contracts are present but user-facing controls are not yet complete.

**Release status:** source implementation and static audit substantially complete; grouped Fedora build, tests and physical-device validation remain mandatory before declaring the pointer operationally verified. 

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

Source-level change only; grouped Rust formatting, compilation, and tests are
still pending. Physical hot-unplug/replug validation is also pending.


## Per-device preference persistence contract — 2026-11-26

Mouse and touchpad preference updates are accepted only for a currently registered device of the matching class. When the descriptor provides a stable physical identity, the profile store must persist the new profile before the runtime profile is changed. A storage error rejects the update and preserves the previous runtime settings; it must not be reported as a successful live update. If no reliable persistent identity is available, settings may be changed for the current connection/session but are not claimed to be durable.

Default reset values are represented by the standard `PointerSettings::default()` and `TouchpadSettings::default()` values. Saving these values creates/updates an explicit default-valued per-device profile; it does not delete the physical-device profile. A future UI must present this distinction consistently.

## Overview and App Exposé presentation increment — 2 December 2026

The DRM/GLES output path now draws a compositor-owned dimming layer and a bounded panel plate for Overview and App Exposé. The native pointer remains above both layers. The panel plate now hosts bounded live thumbnails from committed SHM buffers found throughout mapped toplevel surface trees. Until full tree composition is implemented, the largest available buffer is used as a representative image; DMA-BUF-only windows remain outside the CPU thumbnail path.

Escape now sends the explicit `DismissActivePanel` interaction. This is separate from `DismissContextMenu`, which retains its narrower context-menu semantics. ShellRuntime closes the active transient panel for the former and only closes ContextMenu for the latter.

No build, formatting, Cargo check, automated tests or hardware validation were run for this increment; they remain grouped for the agreed validation block.

### Panel pointer isolation — 2 December 2026

Primary and secondary pointer presses are now consumed while Overview or App Exposé is active. The matching physical release is consumed as well, so neither half of the click reaches a Wayland client underneath the compositor-owned overlay. The shared consumed-button registry is named for desktop panels rather than only the context menu. Live SHM preview hit testing and activation are now implemented using the same output-local preview grid as rendering. Clicks outside a preview dismiss the panel and remain consumed; Escape remains an additional dismissal path. No tests or build checks were run for this increment.


## Live window previews — 2026-12-02

- Overview and App Exposé now collect bounded thumbnails from committed SHM snapshots throughout mapped toplevel surface trees. The largest available buffer represents each window until full tree composition is implemented. Thumbnails preserve aspect ratio and are limited to 256 × 256 pixels; at most 12 mapped windows are presented in one panel.
- The GLES artwork cache uploads those snapshots and draws them inside the panel using the shared output-local logical preview grid. The former illustrative colored tiles have been removed. Obsolete preview textures are released when their windows disappear or no eligible SHM preview remains.
- A primary click inside a preview resolves the same grid geometry, raises and focuses the matching mapped toplevel, and dismisses the panel. Other primary/secondary clicks dismiss the panel and remain consumed, so they cannot activate an application underneath.
- Windows whose visible content is DMA-BUF-only are not yet represented by this CPU thumbnail path. They remain visible in the ordinary Wayland scene; GPU-side thumbnail capture and producer synchronization are still outstanding. Window titles, close controls and drag/reorder are not implemented.
- This is a source-level implementation. No build, test, CI or physical DRM validation was run in this change block.

### Overview preview refresh — 2026-12-02

Window preview identities now include each root SHM surface's committed snapshot revision as well as its stable surface identity. When a client damages or replaces its buffer, the GLES texture key changes and the Overview uploads the new thumbnail instead of retaining the first frame indefinitely. Pointer hit-testing continues to use the stable surface identity and shared preview geometry; the buffer revision is intentionally not part of input identity. Build, test, CI, and physical-output validation remain pending for the end of this development block.

### Subsurface-aware preview fallback — 2026-12-02

Overview preview discovery now traverses each mapped toplevel's committed SHM surface tree. If the root surface has no SHM buffer but a child surface does, the compositor chooses the largest available SHM buffer as a bounded representative preview and hashes all traversed surface identities/revisions so child updates invalidate the cached texture. This is an interim fallback, not a pixel-accurate composition of the entire subsurface tree: positioning, stacking and multiple child buffers are not yet merged into one thumbnail. DMA-BUF-only trees remain excluded; importing them into an off-screen target requires a separate renderer-owned capture/synchronization lifecycle. Build, tests, CI and physical DRM validation remain pending.

### Escape routing boundary — 2 December 2026

The global Escape binding is now conditional at execution time: it dismisses a compositor-owned desktop panel only while one is active. With no panel open, the shortcut handler returns control to normal keyboard delivery so focused Wayland applications retain their Escape key behavior. This is a source-level correction; grouped build and input validation remain pending.

### Bounded thumbnail conversion — 2 December 2026

Thumbnail generation now converts only the source pixels selected by the downsampling grid. It no longer clones and converts the entire client SHM allocation before producing a 256 × 256 preview, avoiding a potentially large transient allocation on each Overview refresh. Pixel-format conversion follows the same native-endian ARGB/XRGB interpretation as the existing full-buffer conversion path. Regression/build validation remains part of the grouped verification block.
