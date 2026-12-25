# Manufacturer tablet profiles and configuration provenance

## Purpose

AureaOS must prefer configuration data published by the hardware manufacturer when
that data is genuinely available for the connected model and can be applied through
the native Wayland input stack. A profile must never be labelled "Wacom official"
merely because it mentions Wacom hardware.

## What the Wacom documentation establishes

Wacom's manuals document an **Import Expert Settings** feature for XML files.
Those files can contain application-specific assignments for controls such as
ExpressKeys, Touch Rings/Strips, Radial Menus, pen buttons and eraser behavior.
The same manuals explicitly say that some files may be created by software
developers, and that files may be available from Wacom's regional website.
Therefore the XML format is not, by itself, proof that a profile was authored
or validated by Wacom.

References:

- Wacom, *Intuos Pro User's Manual*, "Importing Expert Settings":
  https://cdn.wacom.com/u/productsupport/manuals/0x0314/User%27s%20Manual.pdf
- Wacom, *Interactive Pen Display User's Manual*, "Importing Expert Settings":
  https://cdn.wacom.com/f/manual/0x005b/UM-EN.pdf

The documented import feature belongs to Wacom's tablet control-panel
software. The manuals do not define a portable Linux/Wayland profile schema,
nor do they establish that those XML files can be applied directly by
AureaOS. Wacom Center device settings and its backup/restore workflow must
likewise not be treated as a Linux interchange format without a documented
specification.

## Required provenance classes

Every future imported or bundled profile must retain its source classification:

1. **Manufacturer** — published by Wacom (or the relevant device maker) for the
   identified model, with a verifiable official source URL and retrieval/version
   information.
2. **Application vendor** — published by an application developer for that
   application and model. This includes XML Expert Settings authored by a
   software vendor; it is not manufacturer-originated.
3. **Community** — third-party configuration with its author and source URL.
4. **User** — imported or manually configured by the local user.

The UI and logs must display provenance honestly. Unknown provenance is never
promoted to Manufacturer.

## Import and application rules

- Match a profile to a real device identity (manufacturer/vendor ID, product ID
  and model identifier where available). Do not apply a model-specific profile
  based only on a display name.
- Validate every field against the capabilities reported for that connected
  device. Unsupported buttons, rings, strips, axes or actions are ignored or
  rejected; they are never synthesized.
- Import must be previewable and reversible. Back up the current per-device
  profile before replacing any settings, and change only fields explicitly
  present in the imported profile.
- Reject malformed, oversized, unknown-version or unsupported profile data
  without changing the active or persisted profile.
- Never execute imported content, shell commands, scripts, macros or arbitrary
  paths. A profile is data only.
- Preserve the native Wayland tablet protocol for application-owned pen events.
  Do not introduce X11/Xwayland, `xsetwacom`, a proprietary event transport,
  or a second input stack to apply settings.
- Do not parse Wacom Expert Settings XML until its actual schema and semantics
  are documented or verified against authentic sample files. Do not guess XML
  element names or map unknown Wacom control-panel actions to AureaOS actions.

## Current AureaOS integration boundary

AureaOS already stores per-device pen preferences and tablet calibration
separately, keyed by stable physical identity. The current pen preference model
covers the pressure response curve, tip action, two barrel-button actions and
eraser action. Tablet calibration covers active area, rotation and aspect
handling.

These native structures are not a complete representation of Wacom's
application-specific ExpressKey, Touch Ring/Strip or Radial Menu configuration.
Do not claim that Wacom's full control-panel feature set is imported or
supported by the current profile store.

When an authentic, compatible manufacturer profile becomes available, add a
small importer/adapter that converts only explicitly supported settings into
the existing native per-device profile services. Keep source metadata separate
from the applied runtime settings so that provenance survives import and
subsequent user edits.

## Current verified status

- Wacom documents XML Expert Settings for application-specific control
  assignments.
- Some such XML files may be authored by application developers; authorship
  must be checked per file.
- The documentation points users to regional Wacom websites for files that
  may be available, but this research has not verified a current, downloadable
  manufacturer-authored profile catalog for a specific Wacom model.
- No Wacom XML profile has been imported into AureaOS. No unsupported format
  or model-specific default has been invented.


## Wacom manufacturer-authored application settings

Wacom Support explicitly states that it offers application-specific settings
selected by Wacom experts. In the Wacom driver, these settings are associated
with supported applications and loaded when the application is opened. This is
a real manufacturer-originated source and should be preferred over community
presets when the same application/device combination is available.

Official reference:
https://support.wacom.com/hc/en-us/articles/1500006337502-Removing-and-Restoring-Wacom-Application-Specific-Settings

However, this documentation describes behavior inside Wacom's Windows/macOS
driver and control panel. It does not publish the settings as a portable
Wayland profile, provide a public catalogue/API for AureaOS, or define a
conversion format. AureaOS must not copy guessed values from screenshots or
translate undocumented driver data.

Wacom Center also documents application-specific customization for pen
buttons, pen tip, ExpressKeys, Touch/Rocker rings, on-screen shortcuts,
Touch & gestures and Touch strips, depending on the device:
https://101.wacom.com/UserHelp/en/AppSpecificSettings_Full.htm

Its Backup & restore documentation says that a restored backup applies
settings to all devices:
https://101.wacom.com/userhelp/en/WCBackupRestore.htm

That backup is a Wacom Center restore mechanism, not a documented
cross-platform interchange format. It must not be imported by AureaOS without
a published format specification and safe compatibility mapping.

## AureaOS capability mapping for Wacom hardware

The implementation must distinguish a device's physical feature inventory
from the subset that AureaOS can currently configure or route:

| Wacom feature | AureaOS handling | Import/configuration rule |
|---|---|---|
| Pen pressure | Native pen pressure capability and per-device response curve | Apply only when pressure is reported by the connected device |
| Pen tilt, distance and rotation | Native tablet-tool protocol data when exposed by the backend | Preserve reported values; do not infer missing axes |
| Pen tip and two standard barrel buttons | Per-device pen actions for desktop-owned interactions; application-owned events remain native Wayland events | Validate each action against the actual button/capability |
| Physical eraser | Separate eraser action and native eraser tool type | Do not treat it as a generic barrel button |
| Active area, rotation and aspect mapping | Per-device tablet calibration | Keep calibration separate from vendor application presets |
| ExpressKeys, Touch/Rocker rings, Touch strips and Radial Menu | Not currently configurable through the verified legacy compositor backend tablet-tool event path | Do not import or expose actions until a real event/control path exists |
| Tablet Pad buttons/rings/strips | Hardware may be detected, but usable capabilities are deliberately not advertised because legacy compositor backend lacks the required pad event interface in the current integration | No fake controls or event synthesis |

The device descriptor's vendor and product IDs and privacy-preserving physical
identity are useful matching inputs, but they are not enough to prove that a
particular model-specific preset is compatible. A profile must also carry a
verified model identifier/source association and be checked against the live
capability inventory.

## Next implementation gate

Do not build a generic Wacom XML importer from the file extension alone.
First obtain an authentic sample from an official Wacom source and a documented
schema (or a verifiable specification). Then implement a bounded parser for
the documented subset, preserve source/provenance metadata, preview the
changes, and apply only settings represented by AureaOS's real native services.
If no compatible official file/schema is available, retain the native
capability-driven defaults and report that no importable manufacturer profile
is available.
