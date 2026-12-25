# AureaOS Input Precision and Professional Peripherals

Status: implementation in progress  
Target: AureaOS 1.0 Roma  
Backend: Linux/libinput provider; AureaOS input service and Wayland delivery adapter


### System Settings device inventory — 19 December 2026

The native System Settings Pointing page receives its device list from the
compositor's existing `PointingDeviceService`. Each render frame carries an
immutable snapshot of connected pointing devices and their discovered
capabilities. The artwork cache revision includes that inventory, so connect,
disconnect and capability changes invalidate the displayed page.

The page currently presents detected device names, device classes and only
capabilities reported by the descriptor. This is an inventory presentation,
not yet the complete Mouse, Touchpad, Touchscreen and Pen settings experience:
editable controls, per-device selection, live configuration actions and the
dedicated Pen controls still require implementation. Do not label those
controls as available until their service actions are connected.

## Design contract

AureaOS must support ordinary desktop pointing devices and professional digitizers without applying one device class's policy to another.

### Relative mouse and touchpad motion

- Adaptive/flat acceleration and pointer speed are policies for relative mouse and touchpad devices only.
- Preserve the backend's floating-point deltas. Do not round to integer pixels in the input path.
- Keep accelerated and unaccelerated deltas distinct. The latter is used for shake-to-locate so user pointer acceleration does not distort motion detection.
- Reject non-finite samples before they can contaminate the shared seat cursor coordinates.
- Do not synchronously print or format diagnostics for every Nth motion sample in the high-frequency event path. Such writes can block the event loop and introduce jitter on high-polling-rate devices.
- Do not arbitrarily coalesce or throttle input samples. Any future batching must preserve event ordering, timestamps, button transitions and tablet axis changes.

### Scroll wheels and high-resolution devices

- Preserve horizontal and vertical scroll independently.
- Forward both continuous axis values and libinput's v120 values to the Wayland pointer axis frame.
- Preserve axis source and relative direction.
- Never convert high-resolution wheel input to coarse detents in the compositor. Applications receive the Wayland axis information and decide how to consume it.
- Device support must be advertised only from verified backend capability data; do not infer it from a marketing name such as MX Master.

### Pen tablets and digitizers

- Tablet-tool events use the dedicated legacy compositor backend tablet protocol path, not mouse acceleration.
- Preserve absolute coordinates, pressure, distance, tilt, rotation, slider/wheel values and tool button transitions when the backend reports changes.
- Keep pen tip and barrel-button state associated with the originating physical tablet; close proximity and synthesize releases on disconnect.
- Keep per-tablet output assignment and calibration independent. A disconnected display must not silently redirect a tablet to another monitor.
- The current code has per-device calibration/output mapping, a tablet-tool ownership registry and durable physical-device keyed calibration profiles. Persisting tablet-to-monitor assignment remains separate because runtime output IDs are not stable physical monitor identities.
- Touchscreen calibration and touchscreen-to-monitor assignment now have separate durable stores. Monitor restoration requires a unique EDID serial-qualified unit identity; ambiguous or missing targets suspend touch routing rather than falling back to another display.
- Verify eraser and per-tool capabilities from the actual tablet tool descriptor before exposing them in Settings; do not guess from vendor/product strings.
- Tablet Pad buttons, rings and strips are independent controls and must retain their physical control identity.
- Pen pressure curves and per-tool button mappings must be device-scoped settings; do not apply a profile to a different tablet or tool.

### Touchscreens

- Keep touch contacts distinct by stable per-device contact/slot identity and preserve down, motion, up, cancel and frame ordering.
- Support simultaneous contacts without collapsing them into pointer motion.
- Keep touchscreen calibration and output mapping separate from pen-tablet calibration.
- Reject invalid coordinates and avoid silently redirecting contacts when a mapped display disappears.

### Multiple devices

- Maintain independent device identity, preferences and physical button state.
- Aggregate duplicate physical button holds at the shared Wayland seat: only the first press and final release should cross the seat boundary.
- Reconnection must restore preferences only when a reliable physical identity is available. Session IDs and eventN names are not persistent identities.

## Work completed in this block

- Removed synchronous stderr logging from relative motion, pointer-button and scroll-event hot paths in the compositor/libinput dispatch. Device discovery/removal diagnostics remain event-scoped.
- Added finite-value validation for accelerated and unaccelerated motion samples. Valid sub-pixel floating-point values remain untouched.
- Made the dispatch path explicitly apply pointer acceleration only to registered mouse and touchpad devices. Tablet and touchscreen classes cannot inherit this policy accidentally.
- Made pointer and touchpad profile stores roll back their in-memory change when persistence fails, so the live profile cache cannot diverge from the on-disk profile.
- Confirmed the existing scroll dispatch passes horizontal/vertical continuous values, horizontal/vertical v120 values, source and relative direction to the compositor's axis-frame implementation.
- Confirmed the tablet path already forwards pressure, distance, tilt, rotation, slider and wheel changes through legacy compositor backend's tablet tool handle.
- Expanded the provider-side pen sample contract to preserve independently reported pressure, distance, tilt, rotation, slider and wheel axes, and introduced distinct tablet-pad button, ring and strip samples.

## Remaining implementation work

- Complete the full mouse path for additional buttons, horizontal/high-resolution wheels, per-device mappings and settings.
- Complete touchpad gesture recognition, configurable gesture actions and a device-specific Settings page.
- Complete touchscreen multi-contact lifecycle edge cases and expose the existing calibration/display-assignment services through the Shell settings API. Durable monitor reassignment and missing/ambiguous-target suspension are implemented in source.
- Complete pen and Tablet Pad settings: the per-tablet pressure response curve and durable pen profile store are implemented. A Shell-owned `PenSettingsController` now sends per-device profile changes through the compositor startup contract and Calloop event loop; only registered Tablet devices are accepted, and accepted profiles are persisted by the compositor's device-scoped store. The Settings UI still needs to enumerate pen devices and expose these controls. The configured pen-tip action applies on the desktop canvas; the two standard Linux barrel buttons (`BTN_STYLUS`/`BTN_STYLUS2`) use their per-device configured desktop action at the last calibrated tool position. Physical tools identified by legacy compositor backend as `TabletToolType::Eraser` now use the separate `eraser_action` preference rather than `tip_action`. The default Eraser action deliberately leaves desktop behavior unchanged while native Wayland clients receive the tool's eraser type. Application-owned tip/barrel events remain native Wayland tablet events. Middle-click and Undo/Redo still need meaningful desktop/focused-application routing; the second barrel button therefore defaults to Disabled rather than the currently unsupported MiddleClick action. Tablet Pad buttons, rings and strips still require a verified native event path before controls can be offered.
- Add Settings navigation and controls only when the corresponding service operations are connected; do not mark a page Ready merely because it is registered.
- Persist tablet-to-monitor mapping only after stable physical monitor identity is available. Until then, keep it session-scoped and ask the user to select again when identity is ambiguous.
- Perform the physical hardware acceptance pass after implementation is complete. Do not claim hardware validation from code inspection.

## Hardware validation matrix

1. Logitech MX Master 4 or equivalent advanced mouse, including high-resolution horizontal/vertical wheel behavior and all reported side buttons.
2. Standard USB and Bluetooth mice at more than one polling rate.
3. Touchpads with tap, click, two-finger scroll, edge scroll and supported multi-finger gestures.
4. Touchscreen with simultaneous contacts, cancellation, rotation and multi-monitor mapping.
5. Wacom pen with pressure, tilt, rotation, eraser and barrel buttons where the specific model supports them.
6. Tablet Pad with buttons, rings and strips where the specific model supports them.
7. Tablet plus mouse plus touchpad plus touchscreen connected concurrently.
8. Tablet mapped to one monitor in a multi-monitor layout, including disconnect/reconnect of the assigned monitor.
9. Disconnect/reconnect of each peripheral while buttons, contacts or pen proximity are active.

Do not claim a particular polling rate, DPI, button, gesture, pen axis or feature is supported until libinput/device capability data or physical testing confirms it.

## Settings and release scope

Mouse, touchpad, touchscreen, pen and Tablet Pad are all part of the intended AureaOS input scope. Wacom and other professional digitizers are not deferred by product policy. Implementation readiness must remain explicit: an unfinished Settings page or an unverified hardware capability must not be presented as complete.

All device configuration remains native to the Wayland/libinput/legacy compositor backend stack. AureaOS must not introduce an X11/Xwayland input path or a parallel proprietary event transport.


### Pen profile presentation in System Settings — 19 December 2026

The native Pointing page now receives the effective per-device `PenSettings`
profile from the compositor for each connected tablet. It presents the
pressure-curve control points and configured tip, barrel and eraser actions.
Barrel-button details are shown only when the tablet reports pen buttons;
eraser details are shown only when the eraser capability is reported. The
pressure curve is identified as unavailable when the device does not report
pressure support.

This is a read-only profile presentation. Live editing controls and their
user interaction routing are still pending; updates must use the existing
Shell-to-compositor `PenSettingsController` and must not bypass capability
validation or the persistent per-device store.


### Pen tip action control in System Settings — 19 December 2026

The Pointing page now has one live pen control: clicking the detail row of a
connected tablet cycles its desktop-owned tip action between primary and
secondary click. The handler resolves the same stable device ordering used by
the artwork and persists the changed profile through the compositor's existing
per-device pen settings store. It does not synthesize pointer events for
application-owned tablet contacts.

This is intentionally a narrow first editable control. Barrel-button mappings,
eraser mapping, pressure-curve editing, and dedicated Mouse/Touchpad/
Touchscreen/Pen subpages remain outstanding. The UI must not imply that these
controls are already configurable.


### Additional editable pen controls — 19 December 2026

The native Settings card now exposes independent click targets for the pen
tip, the two barrel buttons, the physical eraser and the pressure response.
Barrel-button targets are active only when the tablet reports pen buttons;
the eraser target is active only when the eraser capability is reported.
Each desktop action cycles through primary click, secondary click and
disabled; no unsupported middle-click, undo or redo behavior is advertised.

The pressure row cycles between three validated response presets (linear,
soft and firm) and is available only when pressure is reported. All changes
are persisted through the existing per-device pen profile store. These are
preset selectors, not a free-form Bezier editor. The controls affect
desktop-owned pen interactions; application-owned tablet protocol events
remain native and are not rewritten.


### Direct pressure-curve coordinate editing — 19 December 2026

The pressure row is now divided into four independent hit targets for the
cubic-Bezier control-point coordinates P1.X, P1.Y, P2.X and P2.Y. A click
advances only the selected coordinate in 0.05 increments, wrapping at the
normalized range boundary. Each candidate is passed through
`PenPressureCurve::new`; invalid or non-monotonic combinations are skipped,
so the stored response remains finite, normalized and invertible.

This provides direct on-device curve tuning without a separate modal or
synthetic pointer routing. The editor remains a click-step control rather
than a drag graph; finer continuous adjustment can be added after the native
Settings interaction model supports pointer capture for these controls.


### Bidirectional pressure-curve coordinate controls — 19 December 2026

Each of the four pressure-curve coordinate hit targets now has two directions:
the left half decreases the selected coordinate and the right half increases
it, in 0.05 steps. Values are clamped to the normalized [0, 1] range instead
of wrapping from one boundary to the other. The renderer labels both
directions. Candidate curves still pass through `PenPressureCurve::new`;
invalid/non-monotonic candidates are skipped. This remains a click-step editor,
not a continuous drag graph.


### Expanded pointing-device capability inventory — 19 December 2026

The Pointing inventory now distinguishes the mouse capabilities that matter
for daily use: middle and side buttons, vertical and horizontal wheels, and
high-resolution scrolling. Touchpad cards additionally list the detailed
libinput-reported feature/configuration capabilities available on that
device, including tap, tap-and-drag, two-finger and edge scrolling, natural
scrolling, typing suppression, clickfinger/button areas, middle-button
emulation and multi-finger tap availability. These labels describe reported
device/backend support; they do not imply that every listed preference is
already editable in Settings.


### Live touchpad preference snapshot in System Settings — 19 December 2026

The immutable render scene now captures the effective per-device
`TouchpadSettings` profile alongside the connected-device inventory. The
Pointing page can therefore display the active values for tap-to-click,
two-finger scrolling, natural scrolling and disable-while-typing from the
same profile used by the compositor/libinput path. The artwork cache revision
includes these profiles, so a preference update cannot leave stale values
painted on the page. This is a read-only status presentation milestone; it
does not yet claim that these four controls are editable in the Settings UI.


### Touchpad tap-to-click control in System Settings — 19 December 2026

The Pointing page now exposes a native switch on each detected touchpad card
for tap-to-click. The hit target is resolved against the same ordered device
inventory used to draw the cards, then updates only that device's persisted
profile. The compositor event loop reconciles compositor-owned profile changes
against retained libinput handles, so the switch is not merely a visual state
change. The existing per-setting apply report remains the source of truth for
whether libinput accepted the requested configuration. Other touchpad
preferences are still not editable from this page.


### Touchpad tap-and-drag control in System Settings — 19 December 2026

A second per-device switch now controls tap-and-drag. The control is drawn
only when the touchpad descriptor reports tap-and-drag support, and its hit
target repeats the same capability check before changing the profile. The
new `with_tap_and_drag` builder updates only that preference; the existing
compositor reconciliation path applies the resulting profile to the retained
libinput device and records the apply report. No gesture or pointer event is
synthesized by the Settings control.


### Additional live touchpad preferences in System Settings — 19 December 2026

The per-device Touchpad card now exposes capability-gated switches for
natural scrolling and disable-while-typing, alongside the previously added
tap-to-click and tap-and-drag controls. Both artwork and hit testing check the
device's reported touchpad capabilities before presenting or accepting a
change. The profile builder changes only the selected preference, and the
existing compositor reconciliation path applies the complete profile to the
retained libinput device. Devices that do not report a capability do not get
an interactive control for it. No hardware validation has been performed.


### Two-finger scrolling control in System Settings — 19 December 2026

The Touchpad card now exposes a compact two-finger scrolling switch when the
connected device reports libinput support for `ScrollMethod::TwoFinger`.
The control updates only that device's preference profile and uses the
existing libinput configuration path. Enabling two-finger scrolling clears
the mutually exclusive edge-scrolling preference in the profile; disabling
the setting requests `NoScroll` unless another supported scroll method is
selected. Natural scrolling remains a separate preference. This is a
capability-gated configuration control, not a claim of hardware validation.


### Edge-scrolling selection in System Settings — 19 December 2026

Touchpad cards now expose a separate edge-scrolling switch when libinput reports
`ScrollMethod::Edge` support. It is capability-gated and changes only the
selected touchpad profile. Selecting edge scrolling clears the two-finger
scroll preference; selecting two-finger scrolling clears edge scrolling.
The backend therefore receives one unambiguous libinput scroll method, while
natural scrolling remains an independent direction preference. No hardware
validation has been performed.


### Touchpad pointer-speed controls in System Settings — 19 December 2026

Touchpad cards now expose small decrement/increment controls for pointer speed
when libinput reports pointer-acceleration configuration support. Each click
changes the selected device's speed preference by ten percentage points,
clamped by the API to the supported -100% to +100% range. The live update uses
the existing per-device profile reconciliation and libinput configuration
path. This control does not alter mouse speed or other touchpads. No hardware
validation has been performed.


### Touchpad speed slider interaction — 19 December 2026

The pointer-speed adjustment in System Settings is now presented as a horizontal
slider with a visible percentage and a centered zero point. Pressing the track
and moving the pointer updates the selected touchpad's per-device speed profile
within the -100% to +100% bounds. The compositor retains slider ownership for
the primary-button drag and ends it on button release; updates continue through
the existing libinput reconciliation path. The slider is shown only when the
device reports pointer-acceleration configuration support. No hardware
validation has been performed.


### Touchpad control layout and capability gating — 19 December 2026

The speed slider track no longer overlaps the disable-while-typing label; that
label and its hit target have been moved to the right-hand control column.
Tap-to-click is drawn and accepts input only when the connected touchpad reports
that libinput exposes tap configuration. While dragging the speed slider, the
percentage now clamps at either end of the track rather than stopping as soon
as the pointer leaves the visible track bounds. The active drag remains limited
to the touchpad card row and ends on primary-button release. Hardware validation
is still pending.


### Touchpad acceleration profile selector — 19 December 2026

System Settings now exposes a compact per-touchpad acceleration selector:
Device Default (Auto), Adaptive, and Flat. The Auto choice restores libinput's
device default when available; Adaptive and Flat are enabled only when the
specific device reports the corresponding acceleration profile. Unsupported
choices remain visibly muted and cannot be selected. A selection updates the
stored device-scoped TouchpadSettings profile and is applied by the existing
live libinput reconciliation path. The speed slider remains an independent
control. Hardware validation is pending.


### Touchpad handedness and middle-button emulation controls — 19 December 2026

The per-device Touchpad card now exposes independent controls for left-handed
button mapping and middle-button emulation. Each control is rendered only when
the connected touchpad reports the corresponding libinput configuration
capability. Hit testing repeats the capability check and updates only the
selected device's persisted TouchpadSettings profile through the existing
compositor reconciliation path. The click-method selector and these two
switches occupy separate hit regions aligned with their rendered controls.
Hardware validation remains pending.


### Advanced touchpad tap controls in System Settings — 19 December 2026

Touchpad cards now include a dedicated advanced row for the tap-button map
(Left/Right/Middle or Left/Middle/Right) and tap-drag lock. The map is shown
only when libinput reports at least one tap finger; drag lock additionally
requires tap-and-drag support. The same row retains capability-gated
left-handed mapping and middle-button emulation. The card layout was expanded
to keep the controls separate from the click-method selector and existing
scroll/speed controls, with matching per-device hit targets. Changes flow
through the existing persisted TouchpadSettings profile and live compositor
reconciliation path. Physical hardware validation remains pending.

Disable-while-trackpointing remains intentionally unavailable: the pinned
legacy compositor backend / input 0.9.1 API does not expose the required setter. The UI
must not advertise this option until the backend dependency/API path supports
it without introducing a second incompatible input crate.


### Per-mouse acceleration and speed controls — 19 December 2026

System Settings now receives the effective PointerSettings profile for each
connected mouse through the immutable render-scene snapshot. Mouse cards expose
Adaptive/Flat acceleration and independent speed decrement/increment controls
in ten-percentage-point steps, bounded to libinput's -100% to +100% range.
The controls are shown only when device discovery confirms
config_accel_is_available(); devices without that capability do not receive
misleading controls. Updates are persisted against the selected physical mouse
identity and reconciled with libinput on its next real pointer-motion event;
the apply adapter avoids redundant configuration when values already match.
Touchpad profiles remain separate and are not modified by mouse controls.

This is the first mouse-settings slice, not completion of advanced mouse
support. Per-button remapping, vendor-specific controls, extra-button action
assignment, and high-resolution horizontal/vertical wheel preferences remain
outstanding. Standard back/forward button capability continues to be reported
from actual evdev button support. No build, test suite, or physical-hardware
validation has been run.



### Per-mouse auxiliary button discovery and mapping — 19 December 2026

The compositor now records auxiliary mouse button codes only after an actual
libinput button event from a registered mouse. System Settings presents the
observed physical codes and their current actions; selecting a slot cycles
through pass-through, primary, secondary, middle, back, forward and disabled.
The action is latched on physical press and retained until the matching release,
so changing a mapping while a button is held cannot produce a mismatched
release. Mappings are stored by stable physical device identity; devices without
one retain session-only behavior.

The event path continues to forward native Wayland button events using the
resolved semantic code. Disabled mappings suppress both press and release.
Disconnect cleanup releases held seat buttons and discards the device's
session state. The UI does not claim that unobserved auxiliary controls exist.

### Scroll-wheel capability interpretation

Mouse scroll capabilities are learned from actual libinput axis events and
recorded per connected device: vertical axis, horizontal axis and high-resolution
increments are independent observations. The compositor forwards continuous
axis values, v120 values, source and relative direction unchanged to the
Wayland axis-frame path.

A horizontal axis is not sufficient evidence of a physically distinct
thumb-wheel: libinput exposes the resulting axis motion, but this event path
does not reliably identify whether it came from a tilt wheel, a thumb wheel,
or another horizontal scrolling control. Settings must therefore describe the
observed horizontal scroll axis, not invent a hardware-specific wheel label.
Per-device mouse wheel preferences are now part of the durable
PointerSettings profile: scroll speed is bounded to 0.25x–4.0x and natural
scrolling is independently selectable. The profile store keeps the original
format version and supplies defaults when loading older entries, so existing
pointer profiles remain readable. System Settings exposes the controls only
for mice whose real event history has confirmed a vertical, horizontal or
high-resolution scroll axis. The compositor applies speed and direction to
both continuous axis amounts and v120 increments before routing the event.
When natural scrolling is enabled it also inverts legacy compositor backend's per-axis
`AxisRelativeDirection` metadata (Identical/Inverted), so Wayland clients
receive direction metadata consistent with the transformed values. Touchpad
axis events are deliberately left unchanged. The controls update the
same per-device profile used by the event path and persist by stable physical
identity. Hardware validation remains pending; no build or test suite was run
for this milestone.
