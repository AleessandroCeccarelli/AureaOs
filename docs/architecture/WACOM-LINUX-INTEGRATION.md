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

1. **Live capabilities** — what the kernel/libinput/Smithay path actually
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
- Keep live libinput/Smithay capabilities authoritative for event delivery.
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
- Smithay 0.7 currently has no integrated Tablet Pad event path in AureaOS;
  do not simulate Pad controls.
- Model metadata from libwacom is a future enrichment layer, not a substitute
  for missing Tablet Pad events or live capability reporting.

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
