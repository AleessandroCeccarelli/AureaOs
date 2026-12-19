# Touchscreen Profiles

Status: durable touchscreen calibration and serial-qualified touchscreen-to-monitor assignment persistence are implemented in source. Hardware validation and the Settings UI remain outstanding.

## Calibration

Touchscreen calibration is stored independently from tablet calibration at:

- `$XDG_CONFIG_HOME/aureaos/input/touchscreens.toml`, when XDG_CONFIG_HOME is set.
- Otherwise `$HOME/.config/aureaos/input/touchscreens.toml`.

Profiles are keyed by the stable physical input-device identity. Runtime
InputDeviceId values and event-node names are never persisted. The six affine
coefficients are validated for finite values and an invertible transform
before they can be stored or restored. Writes use versioned TOML, owner-only
permissions on Unix, temporary-file replacement and sync. A malformed or
unsupported file is preserved read-only; failed writes do not update runtime
calibration.

A device without a reliable persistent identity remains usable with the
identity transform, but cannot claim durable calibration.

## Touchscreen-to-monitor assignment

The DRM discovery path collects validated EDID metadata and a canonical
GPU/connector sysfs path. The server now retains this evidence against current
runtime OutputIds during both initial cold-boot output setup and later hotplug
reconciliation. Both paths use the same discovery observation used to register
the logical output, avoiding a second EDID read. OutputId itself remains
transient and must never be serialized as a monitor preference.

A new `DisplayIdentityEvidence::persistent_unit_key` helper creates a
connector-independent key only when EDID supplies a unit serial. The key
contains manufacturer, product code and a hex-encoded serial; connector path
is excluded so a monitor can move between ports. Model-only evidence returns
no persistent key. Before restoring any remembered assignment, the current
outputs must be checked for duplicate unit keys. A duplicate is ambiguous and
must require manual selection.

The DRM identity registry now exposes a conservative live-key resolver: it
returns a runtime OutputId only when exactly one connected output reports the
remembered serial-qualified key, and reports duplicate matches as ambiguous.
It also identifies outputs whose evidence is insufficient for durable mapping.

The touchscreen assignment service now receives the unique serial-qualified
monitor-key set from the DRM server. It persists assignments in
`$XDG_CONFIG_HOME/aureaos/input/touchscreen-outputs.toml` (or the
matching `$HOME/.config` path), keyed by the touchscreen's stable physical
identity and the monitor's serial-qualified unit key. The store uses a
versioned TOML document, restrictive file permissions, atomic replacement,
and rollback on write failure.

On cold boot and display hotplug, saved assignments are restored only when
the remembered monitor key matches exactly one live output. Duplicate monitor
serials are excluded from the restore map; absent monitors leave the saved
preference intact without redirecting touch to another display. The compositor
suspends routing for a remembered but unavailable/ambiguous target, preventing
the single-monitor fallback from sending touches to the wrong screen. Newly
connected touchscreens also reconcile against the current identity map.

A manually selected monitor without trustworthy serial evidence remains a
session-only assignment. If the touchscreen itself has no stable identity,
its assignment also remains session-only. No automatic mapping is inferred
from connector names, model-only EDID, or runtime OutputIds.

## Verification

Source-level test cases exist for unique resolution across connector changes,
duplicate serial ambiguity, and model-only evidence. They have not been
executed. No build, CI, ISO or hardware validation has been run for this
increment.


### Monitor identity resolution outcomes

The live DRM identity registry distinguishes four outcomes when restoring a saved touchscreen-to-monitor association:

- `Unique`: exactly one connected output has the saved manufacturer/product/serial identity.
- `Ambiguous`: more than one connected output reports the same serial-qualified identity; no automatic assignment is made.
- `NeedsReview`: no serial-qualified match exists, but a connected output reports the same manufacturer and product without a usable serial. The user must confirm the physical monitor; model similarity is not treated as identity.
- `NotFound`: neither an exact unit identity nor a model-only candidate is currently present.

The model-only case never triggers automatic routing. Runtime output IDs and connector paths remain excluded from persisted monitor identity.

The compositor's cold-boot and hotplug reconciliation now consumes these
resolver outcomes directly. `Unique` is restored only if the output is
still enabled; `Ambiguous`, `NeedsReview`, and `NotFound`
suspend that touchscreen's saved route while preserving the preference on
disk. The same reconciliation runs after a DRM device is removed, so a
previously valid route cannot remain active against a stale output. The
assignment store exposes only its saved physical-identity pairs to this
resolver; transient output IDs are never written back.

