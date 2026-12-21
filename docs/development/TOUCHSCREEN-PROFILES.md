# Touchscreen Profiles

Status: durable touchscreen calibration and serial-qualified touchscreen-to-monitor assignment persistence are implemented in source. The guided calibration flow is wired into the compositor and Settings artwork: it displays the five-point progress map, captures a contact on release, supports cancellation and confirmation, and discards provisional sessions when the assigned monitor disconnects. Hardware validation and the complete Settings experience (including explicit touchscreen-to-monitor selection and candidate-result review) remain outstanding.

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


The guided calibration session is provisional. It collects five normalized
raw-device measurements, one for each displayed target. A contact is accepted
on release; an interrupted or cancelled contact does not advance the sequence.
The affine candidate is held separately from the active profile and is only
persisted through the validated profile path after explicit confirmation.
Disconnecting the assigned monitor discards the in-progress session. This
source-level flow still requires physical verification, particularly on rotated
outputs and devices with unusual touch coordinate ranges.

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



## Settings integration boundary — 21 December 2026

The touchscreen command path is already connected end to end at the source
boundary: the Shell creates and attaches the existing
`TouchscreenController`; the compositor receives its command channel and
drains calibration, reset, output-assignment and unassignment requests from
the Calloop event loop. The compositor resolves shared `DisplayId` values
against its live display inventory and converts them to private runtime
`OutputId` values internally. Device-kind, connection and enabled-output
validation remain compositor-owned.

This means the next Settings increment must reuse the existing controller
methods. It must not add another touchscreen command channel, persist runtime
IDs in the Shell, or move calibration/output policy into the renderer.

The native Pointing page shows touchscreen inventory and reported
capabilities. A per-touchscreen **Reset calibration** action is now rendered
on the device card and routed through the existing compositor reset method.
The action is capability-scoped to actual touchscreen descriptors and uses
the same ordered inventory and artwork coordinate transform for drawing and
hit testing. It consumes the click and requests a fresh frame after a
successful reset.

Still outstanding:
- the selected physical monitor and an explicit monitor selector;
- presentation of the effective calibration state;
- a guided calibration interaction with preview, confirmation and cancel;
- clear unavailable/ambiguous-monitor and persistence-error feedback.

The guided flow must collect calibration points without changing the active
profile until the candidate affine transform has been validated and the user
confirms it. Cancel must leave the previous profile untouched. Monitor
selection must list only currently connected, enabled outputs and must never
silently choose a replacement when a remembered physical identity is
ambiguous or unavailable.

No build, tests, CI, ISO or hardware validation was run for this documentation
update.


## Calibration fitting primitive — 21 December 2026

The compositor now exposes `TouchscreenCalibration::fit_from_samples`, a
least-squares affine fit for normalized measured/target coordinate pairs.
Three non-collinear points are the mathematical minimum; additional samples
reduce measurement noise. Inputs must be finite and normalized to the unit
square. The resulting six coefficients pass through the existing determinant
and finite-value validation before a profile can be used.

Unit coverage has been added for recovery of a known transform from five
targets, insufficient samples, collinear samples and invalid coordinates.
These tests have been authored but not executed. This is the numerical
foundation only: it does not yet collect touch events, show calibration
targets, preview a candidate, or persist a profile before explicit user
confirmation. The existing active calibration remains unchanged until the
future Settings flow calls the compositor's persistence method.


## Guided calibration capture session — 21 December 2026

Added a compositor-side, per-device capture-session primitive for the guided touchscreen calibration flow. It presents a balanced five-target pattern (four inset corners and centre), accepts normalized measurements in order, and produces a provisional least-squares candidate only after all targets are captured. Candidate inspection and confirmation are separate operations; confirmation returns the candidate for the existing validated persistence path, while cancellation or device removal discards the session. A session never mutates the active calibration map or persistent profile by itself. This is the capture/state-machine foundation only: physical touch-event interception, target presentation, preview UI, and end-to-end Shell/controller wiring remain to be integrated. Tests were added but not run.
