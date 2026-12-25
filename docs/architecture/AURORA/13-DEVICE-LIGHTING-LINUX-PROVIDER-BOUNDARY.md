<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA Device Lighting — Linux Provider Boundary

**Status:** architecture decision for the next implementation stage. This
document defines ownership and adapter boundaries; it does not implement a
Linux provider, grant device permissions, or claim hardware compatibility.
No build, test, CI, ISO or hardware validation is part of this stage.

## Decision

The public `aurea-device-lighting` crate remains hardware-neutral and
dependency-free. Linux discovery, device access and protocol translation
belong in a separate platform adapter. Protocol-specific implementations
belong behind narrow provider interfaces.

Device Lighting is independent of Input. It must not import
`aurea-input`, `aurea-input-linux`, libinput types, keyboard event types or
Input's device registry. Input and Device Lighting may observe the same
physical peripheral, but each service owns its own runtime endpoint identity,
capability view, state and removal lifecycle.

A shared lower-level platform inventory may be considered only if an actual
second consumer and common lifecycle contract are identified. Do not create a
generic device manager merely to avoid two independent discovery paths.

## Ownership map

| Concern | Owner | Boundary |
|---|---|---|
| Lighting commands, capability meaning and reported lighting state | Device Lighting | `aurea-device-lighting` public contract |
| Linux candidate discovery and hotplug observation | Linux Device Lighting adapter | Linux-only implementation |
| LED class attribute interpretation | LED provider | Reads only attributes actually exposed |
| Platform keyboard-backlight controls | Platform backlight provider | Exact platform interface and authorization |
| Raw HID report protocol | One protocol-specific provider | Exact supported device/protocol revisions |
| Seat activation and session-scoped device-node access | Aurea Session | Existing session authority |
| Sysfs attribute authorization | Explicit platform permission mechanism | Not `AureaSession::open_device` |
| Provider registration, endpoint generations and shutdown | AURORA runtime composition | No domain policy duplication |
| Settings and OSD presentation | Settings and Shell | Device Lighting clients only |

## Target dependency direction

```text
Settings / Shell
       |
       v
aurea-device-lighting public contract
       |
       v
Device Lighting service implementation
       |
       v
narrow provider interface
       |
       v
Linux Device Lighting adapter
       |
       +---- LED class provider
       +---- verified platform backlight provider
       +---- isolated protocol-specific HID provider
       |
       +---- Aurea Session (only for session-managed device nodes)
       +---- explicit sysfs permission mechanism (only for sysfs controls)

Input service ---------------------- independent domain
       |
       +---- Linux Input adapter
```

The diagram describes dependency direction, not a requirement to create every
crate immediately. Do not add a generic provider registry, IPC transport or
cross-service event bus before the runtime composition and real consumer
requirements are mapped.

## Provider boundary

A provider is responsible for one coherent, verifiable interface family. It
must:

1. Discover only endpoints belonging to its interface family.
2. Produce an AureaOS-owned opaque endpoint ID and a new generation for each
   runtime lifetime.
3. Publish only capabilities confirmed by readable descriptors or successful
   interface queries.
4. Validate every command against the current endpoint generation, observed
   capabilities, zone map and command limits.
5. Return the resulting hardware state only when it has been read back or
   otherwise authoritatively confirmed. A successful write alone must not be
   described as a verified read-back state.
6. Stop accepting commands as soon as removal or loss of access is observed.
7. Release descriptors, registrations, watches and pending work on removal,
   pause and shutdown.
8. Return provider-neutral domain errors while keeping raw Linux errors and
   device paths in private diagnostics.
9. Never infer support from a product name, VID/PID, keyboard presence or
   another service's capability list.
10. Fail closed for unknown report layouts, revisions, attributes and
    permission states.

A provider must not own user preferences, animation policy, global brightness
policy or Settings presentation. Those are Device Lighting domain policy or
consumer presentation concerns.

## Linux mechanism boundaries

### LED class

`/sys/class/leds` is a candidate standard provider surface for individual
LEDs. A provider may expose only the operations represented by the actual
attributes of a discovered LED, such as a readable brightness range or
supported trigger list. It must not translate the existence of an LED class
entry into a claim of RGB, per-key, zone or keyboard-backlight support.

LED class entries can represent indicators unrelated to peripheral
illumination. The adapter needs a conservative classification policy and
must preserve an unknown category when the association cannot be established.

### Backlight class

`/sys/class/backlight` describes display backlight control. It is not a
generic keyboard-backlight interface. Display brightness remains owned by
Aurea Display/brightness policy. Device Lighting must not claim or take over
these endpoints merely because their names contain a device vendor or model.

A platform keyboard backlight may be exposed through a separate LED-class
entry or a documented platform-specific interface. It must be classified
from that interface's semantics, not guessed from its name.

### HIDRAW

`/dev/hidraw*` exposes raw HID reports; it does not define a universal
lighting protocol. HIDRAW is therefore a transport used by a provider, not a
standalone generic RGB provider.

Each HID provider must have a documented protocol specification or verified
implementation reference, explicit device/interface matching, report length
and value validation, supported revision rules, permission checks, bounded
I/O and removal handling. Unknown devices and unknown report revisions must
remain unsupported. Vendor/product identifiers are selectors for a known
protocol implementation, never proof that arbitrary commands are safe.

Do not add HIDRAW access to the neutral API crate. Do not add guessed vendor
commands or a broad "try common RGB protocols" fallback.

### udev and sysfs discovery

udev/sysfs are discovery and lifecycle mechanisms. They do not themselves
provide lighting commands. The Linux adapter may monitor add/remove/change
events and inspect relevant attributes, but it must distinguish a physical
device, an interface, and a lighting endpoint. One physical device can expose
multiple interfaces; one interface can expose multiple logical zones.

Kernel node names, sysfs paths and raw file descriptors are ephemeral
implementation details. They must not be exposed as persistent public IDs or
saved user preferences.

## Permissions and session lifecycle

Aurea Session currently owns the active seat and session-managed device-node
registrations through libseat. Its `open_device` path is appropriate only
for device nodes that participate in that session access model. A HIDRAW
provider must use this authority when the HIDRAW node is session-managed and
the session policy permits it.

Sysfs attributes are not character-device nodes. They must not be opened
through `AureaSession::open_device` or treated as if libseat authorized them.
Any writable sysfs path requires a separately designed, narrowly scoped
permission mechanism. Where systemd/logind provides a documented operation
for a specific subsystem, it may be evaluated as an adapter mechanism; it
does not establish blanket permission for every LED or peripheral attribute.

No provider may require the desktop process to run as root, add blanket
write access to all of `/sys` or `/dev/hidraw*`, or weaken permissions to
make unsupported hardware appear functional. Authorization failures are
reported as unavailable/permission denied and do not trigger privilege
escalation attempts.

On seat pause, providers must stop device I/O and invalidate operations whose
access depends on the inactive session. On resume, access is reacquired
through the owning authority and the endpoint is reconciled before commands
resume. On hot-unplug, the endpoint generation is retired and stale commands
must fail.

## Lifecycle and event semantics

The service owns the authoritative endpoint state. A Linux adapter reports
observations; it does not publish user-facing policy events independently.

The implementation must eventually define, before runtime integration:

- endpoint discovered, capability changed, endpoint unavailable and endpoint
  removed transitions;
- monotonically changing endpoint generation on each new lifetime;
- command ordering and behavior when a command races with removal;
- bounded discovery/event queues and overflow recovery;
- snapshot reconciliation after adapter restart or missed udev events;
- cancellation and cleanup for in-flight HID operations;
- behavior during session pause, resume and shutdown.

A consumer must be able to request a fresh service snapshot. A lost hotplug
notification must not leave Settings showing a device as permanently
controllable.

## Implementation sequence

1. Keep the public contract unchanged while this boundary is reviewed.
2. Inventory the actual supported Linux interfaces and their permissions on
   the target platform; distinguish documented ABI from device-specific
   behavior.
3. Decide whether LED class and platform keyboard backlight can share one
   focused provider or require separate providers, based on their semantics
   and permissions.
4. Specify endpoint generations, hotplug reconciliation, pause/resume and
   command/removal ordering in the Device Lighting service lifecycle.
5. Only then add the smallest Linux adapter/provider structure required by
   verified interfaces.
6. Add a protocol-specific HID provider only when a concrete supported device
   family and authoritative protocol description are selected.
7. Integrate provider registration with AURORA runtime after its composition
   and shutdown contract is established.
8. Connect Settings and OSD only as service clients.

Do not create empty crates for hypothetical providers, add platform
dependencies to `aurea-device-lighting`, or implement a generic hardware
abstraction that duplicates udev, libinput, HID or kernel facilities.

## Explicit non-goals

- Reimplementing kernel drivers, udev, libinput, libseat or HID infrastructure.
- Making all USB/Bluetooth keyboards lighting-controllable.
- Treating display brightness as peripheral lighting.
- Treating vendor/product IDs as proof of feature support.
- Putting hardware access in Settings, Shell, compositor or Input.
- Adding proprietary protocol guesses or root-only workarounds.
- Starting build, test, CI, ISO or hardware qualification during architecture
  reconstruction.

## Related Aurea Session ownership contract

Session-managed device-node access and the distinction between consumer descriptors and libseat registrations are specified in [Aurea Session — Domain Device Access and Resource Ownership](26-SESSION-DOMAIN-DEVICE-ACCESS-OWNERSHIP.md). Sysfs authorization remains separate.

## References

- [Linux LED class](https://docs.kernel.org/leds/leds-class.html)
- [Linux backlight support](https://docs.kernel.org/gpu/backlight.html)
- [Linux HIDRAW](https://docs.kernel.org/hid/hidraw.html)
- [systemd-logind D-Bus API](https://www.freedesktop.org/software/systemd/man/latest/org.freedesktop.login1.html)
- [AURORA contracts and events](03-CONTRACTS-AND-EVENTS.md)
- [AURORA platform adapters](04-PLATFORM-ADAPTERS.md)
- [AURORA Device Lighting service](12-DEVICE-LIGHTING-SERVICE.md)
