# Pen Tablet Profiles

Status: persistent calibration implemented; persistent monitor binding pending stable output identity plumbing.

## Persisted tablet settings

Profiles are stored at:

- `$XDG_CONFIG_HOME/aureaos/input/tablets.toml`, when XDG_CONFIG_HOME is set.
- Otherwise `$HOME/.config/aureaos/input/tablets.toml`.

Each profile is keyed by the privacy-preserving physical tablet identity produced by input discovery, not by the session-scoped `InputDeviceId` or `eventN` name.

The current profile contains:
- Normalized active area `[x, y, width, height]`.
- Rotation (0, 90, 180 or 270 degrees).
- Aspect handling (stretch or preserve).
- Physical tablet aspect ratio used by calibration.

The existing calibration constructor validates all values before they can be restored. Files use a format version, owner-only permissions on Unix, temporary-file replacement, file sync and directory sync. Malformed, invalid or newer-format files are opened read-only and are never overwritten. A failed write rolls back the in-memory profile-store mutation.

## Reconnection and reset

When a tablet is discovered with a reliable persistent identity, its saved calibration is restored into the runtime calibration map. Devices without a stable identity still work with session-only calibration; the compositor does not guess identity from a device name.

Changing calibration updates the active runtime profile and attempts to persist it. Reset removes both the runtime override and the stored profile.

## Monitor assignment: deliberate safety boundary

Tablet-to-output assignment currently remains session-scoped.

The compositor's `OutputId` is explicitly a runtime DRM topology identifier, not a persistent physical-monitor identity. Persisting that integer would risk mapping a tablet to the wrong display after reboot, GPU/connector changes or hotplug. The logical `DisplayOutput` currently does not retain the validated physical connector identity evidence discovered by DRM.

Do not serialize `OutputId` as a long-term monitor preference. The next implementation step is to carry a stable monitor identity (preferably validated EDID identity plus connector-path disambiguation) through DRM discovery into the output registry, then persist the tablet-to-monitor association against that identity. If identity is unavailable or ambiguous, keep the assignment session-only and require the user to choose again.

## Verification

## Pen response and control profiles

Pen preferences are stored independently at:

- `$XDG_CONFIG_HOME/aureaos/input/pens.toml`, when XDG_CONFIG_HOME is set.
- Otherwise `$HOME/.config/aureaos/input/pens.toml`.

Profiles use the same privacy-preserving physical identity as tablet discovery. They contain a normalized cubic-Bezier pressure response curve and semantic actions for the tip, two barrel buttons and eraser. The curve has fixed endpoints, validated finite control points and monotonic x/y coordinates. Pressure evaluation uses a bounded binary search and rejects non-finite samples.

A tablet without a reliable persistent identity receives a session-only profile. The runtime manager does not persist preferences under an event node or session ID. Durable writes use versioned TOML, owner-only permissions, temporary-file replacement and sync; malformed or unsupported profile files are preserved read-only. Failed writes leave the active session preferences unchanged.

These preferences do not manufacture hardware capabilities. Settings must show pressure, tilt, rotation, eraser and physical controls only when the discovered tablet/tool descriptor confirms that the specific device supports them. Axis delivery remains on the native AureaOS tablet-tool event path; pen profiles are policy applied above that path.
