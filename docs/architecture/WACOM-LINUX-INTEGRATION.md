# Wacom and professional tablet integration on AureaOS

## Architectural decision

AureaOS is Wayland-only. Wacom support must use the Linux tablet stack that
Wacom itself helps develop: Linux kernel Wacom support, libinput for the
Wayland compositor path, and native Wayland tablet events for applications.
Do not add `xf86-input-wacom`, `xsetwacom`, Xorg configuration, or an X11
compatibility path.

Wacom's Linux developer documentation describes this stack and identifies
libwacom as a tablet-property database used by desktop control panels. It also
states that Wacom contributes to the Linux kernel driver and the open-source
Linux tablet stack.

Official references:

- Wacom Developer Documentation, Linux driver stack overview:
  https://developer-docs.wacom.com/docs/icbt/linux/building-driver/bldg-driver-overview/
- Wacom Developer Documentation, Linux component reference:
  https://developer-docs.wacom.com/docs/icbt/linux/building-driver/bldg-driver-reference/

## Separate hardware facts from user configuration

The implementation must keep three data layers distinct:

1. **Live capabilities** — what the kernel/libinput/AureaOS input path actually
   reports for the connected device and tool. This remains the authority for
   whether an input event or setting can be used now.
2. **Model metadata** — descriptive facts from a model database such as
   libwacom: model name/class, physical dimensions, layout and documented
   hardware feature inventory. This enriches Settings and mapping decisions,
   but must never override missing live capabilities.
3. **User profile** — AureaOS-owned settings such as pressure response, tip
   and barrel actions, eraser behavior, active area, rotation and monitor
   mapping. These remain persisted by AureaOS against stable physical identity.

A model database is not a manufacturer application preset. libwacom data can
help identify the tablet and describe its physical layout, but it does not
provide Wacom Center's per-application ExpressKey/Radial Menu configuration.

## libwacom integration boundary

The libwacom database is a useful Linux-native source for Wacom model metadata.
Red Hat's documentation describes how the GNOME Wacom panel and libinput use
libwacom because some tablet properties cannot be obtained by querying the
device itself. It also documents that a missing model definition can lead to
incomplete capability information or incorrect screen mapping.

Reference:
https://docs.redhat.com/en/documentation/red_hat_enterprise_linux/10/html/administering_rhel_by_using_the_gnome_desktop_environment/tablets

AureaOS should evaluate a small optional libwacom metadata adapter with these
constraints:

- Match by bus/vendor/product identity, not display name alone.
- Treat a missing database entry as "model metadata unavailable", not as an
  unsupported tablet.
- Keep live libinput/legacy compositor backend capabilities authoritative for event delivery.
- Never enable a button, ring, strip, axis or tool solely because a database
  entry says the model family may support it.
- Expose database-derived physical dimensions/layout as descriptive metadata
  and use them only where the relevant mapping calculation is well-defined.
- Keep the compositor operational if libwacom or its data package is absent.
- Do not silently download or replace device definitions at runtime.
- Preserve upstream license and attribution for any bundled database content.

Before adding a runtime dependency, verify the Fedora package/library version,
available C API and Rust FFI strategy against the target Fedora release. Do not
introduce an unverified crate or link dependency into the compositor.

## Manufacturer-originated application presets

Wacom's proprietary Windows/macOS driver and Wacom Center provide
application-specific settings and backup/restore behavior. Those settings are
not documented as a portable Linux/Wayland interchange format.

AureaOS must therefore not attempt to import Wacom Center backups or
application-specific XML files without an authentic sample and a documented
schema. A profile is classified as Manufacturer only when its source is
verifiably published by Wacom for the identified model/application. A
third-party XML file remains Application vendor or Community according to its
actual author.

The provenance and safe-import rules are maintained in
`docs/development/MANUFACTURER-TABLET-PROFILES.md`.

## Current AureaOS support boundary

- Pen pressure curve and the configured tip, barrel and eraser actions are
  AureaOS per-device preferences.
- Tablet active area, rotation and aspect handling are AureaOS calibration.
- Application-owned pen input continues through native Wayland tablet events.
- ExpressKeys, Touch/Rocker rings, strips and Radial Menu are not to be
  advertised as configurable until a verified input/control event path exists.
- Linux/libinput supports a distinct Tablet Pad capability and button,
  ring and strip event families. The legacy compositor backend revision pinned by AureaOS
  does not expose those events through its normalized input event enum or
  tablet-seat abstraction. This is an AureaOS backend-integration gap, not a
  claim that Linux or libinput lacks pad support.
- Do not simulate Pad controls or infer their events from model metadata. A
  future implementation must use a verified event source, preserve device
  identity and hot-unplug cleanup, and route the controls to an explicit
  AureaOS/Wayland action policy.
- Model metadata from libwacom enriches inventory only; it is not a substitute
  for live Tablet Pad event delivery or capability reporting.

## Implementation sequence

1. Confirm Fedora's libwacom runtime and data packages, ABI and license.
2. Add a narrow optional model-metadata adapter, isolated from input event
   dispatch and from the existing user-profile stores.
3. Resolve a connected tablet by bus/vendor/product identity and expose the
   matched model metadata in the read-only device inventory.
4. Compare database metadata with live backend capabilities and report
   discrepancies without silently enabling functionality.
5. Only then consider using physical dimensions/layout for calibration
   assistance. Keep the existing user-controlled calibration as authoritative.
6. Treat application-specific manufacturer presets as a separate future
   importer requiring authentic source files and a documented compatible
   format.

No hardware support claim is complete until the corresponding physical device
has been tested. Do not run builds or tests until the video block is complete,
as required by the current development sequence.

## Fedora 45 API and packaging decision

The Fedora 45 package metadata currently identifies libwacom 2.19.0-2.fc45,
with the runtime shared object ABI `libwacom.so.9`. The development package
provides `libwacom.h`, `libwacom.so` and `pkgconfig(libwacom)`; the runtime
package depends on `libwacom-data`. The upstream project documents the
library under the HPND license, matching Fedora's package metadata.

References:

- Fedora 45 libwacom: https://packages.fedoraproject.org/pkgs/libwacom/libwacom/fedora-45.html
- Fedora 45 libwacom-devel: https://packages.fedoraproject.org/pkgs/libwacom/libwacom-devel/fedora-45.html
- Upstream API: https://linuxwacom.github.io/libwacom/libwacom_8h.html
- Upstream device API: https://linuxwacom.github.io/libwacom/group__devices.html

The upstream API supports database creation/destruction, device lookup by
input-event path or vendor/product ID, and read-only getters for model name,
physical dimensions, touch/stylus presence, button/key counts and strips.
Prefer lookup by the actual `/dev/input/event*` path when the backend can
provide that exact node: this lets libwacom apply its bus-aware match rules.
Do not use name-only matching. If only vendor/product IDs are available,
record that the lookup is less specific and never infer bus-specific features.

The runtime and data packages are distinct from the development package.
AureaOS image packaging should therefore treat the runtime library and its
database as one optional runtime capability; `libwacom-devel` is a build-time
requirement only when the adapter is compiled. The adapter must report
metadata unavailable if the library or database is absent, rather than
failing compositor startup.

The ABI is confirmed at the Fedora package level, but the Rust FFI boundary,
exact event-node access from the pinned legacy compositor backend/libinput version, ownership
and error cleanup still require implementation review. No adapter or runtime
dependency is claimed to be integrated yet.

## Device-node resolution in the pinned legacy compositor backend version

The legacy compositor backend revision pinned by AureaOS (`de538167e1b59220bb46b7c934cc7dec4148d82a`)
exposes the libinput device sysname through its generic device ID and exposes a
sysfs path through `Device::syspath()`. It does not expose a `/dev/input`
node path through the generic device trait. The udev-backed implementation
resolves the sysfs device from the input subsystem and sysname.

AureaOS now has a small discovery helper, `device_node_path`, which resolves
the actual devnode with udev's `Device::devnode()`. The future libwacom adapter
must use this resolved path and pass it to `libwacom_new_from_path`; it must
not synthesize a node from a device display name or use `syspath()` as if it
were a character-device path. If udev cannot resolve a devnode, model metadata
remains unavailable and normal input handling continues.

This is groundwork only: no libwacom FFI, runtime loading, metadata inventory
fields or model lookup has been integrated yet.

## Optional runtime adapter implementation

The compositor now includes a narrow adapter in
`Aurea-Platform/aurea-compositor/src/input/pointing/libwacom.rs`. It loads
Fedora's libwacom ABI 9 at runtime through `libloading`, so the compositor is
not linked directly against libwacom and can continue without its runtime
package. The adapter opens the database, looks up the actual udev-resolved
input event node with `WFALLBACK_NONE`, copies model metadata into AureaOS-owned
Rust values, then releases the libwacom device and database handles.

The discovery path attaches this metadata only to Tablet and TabletPad device
descriptors. Mouse, touchpad and touchscreen discovery is unchanged. Unknown
models, unavailable symbols, missing library/database, invalid paths and
invalid UTF-8 model strings do not interrupt device discovery; they leave the
optional metadata absent. Metadata remains descriptive and does not add
TabletPad event capabilities or activate any unimplemented control.

The adapter currently requires the Fedora 45 ABI 9 symbols for model name,
usable area dimensions in millimetres, buttons, keys, rings, strips, dials,
stylus, touch and reversible orientation. The millimetre getters are from
libwacom 2.19; this matches the selected Fedora 45 package baseline. The
adapter is part of the compositor's DRM feature and uses dynamic loading, not
a mandatory link-time dependency.

This is the first runtime integration, not a hardware validation claim. The
next review must inspect the API and error-handling paths, verify packaging of
the runtime `libwacom` and `libwacom-data` packages in the live image, and only
after the video block is complete run the agreed build/tests and physical
tablet checks.
