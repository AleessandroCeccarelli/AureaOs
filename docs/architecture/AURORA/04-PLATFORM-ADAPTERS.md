<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# AURORA Platform Adapters

Adapters connect AureaOS-owned services to the maintained platform substrate.
They are narrow, replaceable boundaries.

An adapter may discover capabilities, acquire resources, translate external
identifiers/events into AureaOS types and execute documented platform
operations. It must not own product policy, become a second source of domain
state, expose framework types in public APIs or retain resources after
disconnect/shutdown.

## Platform providers

- Linux kernel interfaces, HID, evdev and udev for device discovery.
- libinput for normalized pointer, touch and tablet event streams.
- DRM/KMS for physical display configuration and scanout.
- GBM and EGL with the system graphics implementation for buffer allocation
  and rendering context integration.
- libseat/logind for session and device access.
- PipeWire, systemd, D-Bus and NetworkManager for their respective domains.

These are provider mechanisms, not service owners. Fedora supplies the kernel,
firmware, Mesa and system libraries. AureaOS owns display policy, output
identity, modeset transactions, frame scheduling, presentation state,
resource lifetime and recovery.

## Display ownership model

- **Aurea Session** owns seat activation and the authoritative open/close
  registration for device descriptors.
- **Aurea DRM** owns kernel-device identity, discovered-device inventory and
  typed observations of DRM resources. It does not own a session descriptor.
- **Aurea Display** owns logical output identity, monitor policy, topology,
  layout, mode selection and user-facing configuration.
- **Aurea KMS runtime** owns the concrete DRM resource lifecycle, atomic
  request construction, page-flip completion, scanout retirement, rollback
  and hot-unplug sequencing. It consumes Aurea Session and Aurea DRM services.
- **Aurea Graphics** owns GBM/EGL resource coordination and renderer lifecycle.
  Mesa remains the implementation of the graphics APIs.
- **Aurea Compositor** produces a render scene and submits a frame request; it
  does not own DRM device discovery, KMS object lifetime or display policy.

The service contracts use AureaOS-owned identifiers and values. The
`aurea-kms` crate owns per-output in-flight frame state, completion matching,
scanout-buffer retirement and mode-transaction progression. It wraps
descriptors supplied by Aurea Session with direct drm-rs interfaces and reads
connector, CRTC, plane and timing inventories without legacy compositor backend. It discovers
object property names, current values, mutability and atomic capability
directly from the kernel. Required write properties are resolved by exact
kernel name and rejected when missing, ambiguous, immutable or not atomic;
property IDs remain scoped to the current object/descriptor and are not
persisted across device recreation. The Linux adapter converts a resolved
nonzero property ID into drm-rs's typed property handle only at the point of
request construction; zero is rejected. Native mode blobs are created from the
selected DRM mode and held by an RAII owner tied to the device descriptor.
The owner must remain alive while MODE_ID references the blob; destruction is
explicitly available when the caller needs to observe kernel errors. The Linux
adapter registers both single-buffer allocations through the legacy FB API
and planar allocations through DRM ADDFB2. KmsFramebuffer and
KmsPlanarFramebuffer keep their backing allocations alive and destroy the
framebuffer registration before releasing them. Their lifetime must extend
until KMS has detached them from every plane and scanout completion makes
release safe. The planar path checks that the MODIFIERS flag agrees with the
backing buffer's modifier before issuing the ioctl; plane format/modifier
compatibility is checked against the selected DRM plane by Aurea KMS. The current native plane scan now reads GETPLANE's supported pixel
formats and possible-CRTC bitmask. This legacy format list is explicitly
treated as modifier-less capability only; it is not evidence that a plane
accepts a particular explicit modifier. The DRM IN_FORMATS property blob is now read from the plane's current
property catalog and parsed with bounds-checked offsets/counts. Its format
bitmasks are expanded into explicit format/modifier pairs; malformed,
truncated, unsupported-version, nonzero-reserved-flags, misaligned or overlapping arrays,
and out-of-range blobs are rejected. A plane
without IN_FORMATS is not treated as supporting explicit modifiers. Aurea KMS exposes a pure plane selector that checks the selected CRTC bit,
the exact pixel format, and either the modifier-less GETPLANE list or an
exact IN_FORMATS format/modifier pair. Reserved planes are excluded; an
explicit modifier is never accepted merely because its pixel format appears
in the legacy list. The native capability collector now reads each plane's CRTC mask, legacy
format list and IN_FORMATS combinations into one data-only snapshot; absence
of IN_FORMATS means no explicit modifier combinations are advertised, while
malformed property data aborts the scan instead of silently weakening checks. These scans are observational. The adapter validates
requests with TEST_ONLY and submits validated requests asynchronously with
NONBLOCK and PAGE_FLIP_EVENT. Kernel validation is repeated at submission
time because device state may change between validation and commit.

The compositor now creates one `KmsOutputRouteRegistry` when a DRM
device is successfully opened and registered with Aurea Session. Registries
are keyed by canonical `DrmDeviceIdentity`, so connector/CRTC assignments
from different devices cannot share a namespace. Device teardown first
checks that the registry is empty and refuses to remove the device owner or
close the session descriptor while any output route remains registered.
After libseat confirms descriptor close, the empty registry is removed.
Output discovery still does not publish routes: publication/replacement must
be connected to successful atomic commits, and individual routes must be
removed only after scanout detachment is confirmed.

The Linux adapter decodes page-flip, vblank and unknown DRM events from a
readable descriptor. Aurea KMS correlates page-flip completions to its own
submission sequence per CRTC, keeping the kernel frame counter distinct from
AureaOS transaction identity. It now also provides a Calloop readiness source
that watches a duplicate of the session-owned descriptor. The event loop must
invoke event decoding only from the readable callback. The source factory is
available, but registration in the compositor's live device lifecycle,
completion delivery, rollback execution and resource allocation remain
outstanding. The compositor's connector-to-CRTC choice now delegates to the
pure `aurea-kms::select_crtc` policy using typed Aurea DRM identifiers. Aurea
KMS also owns a data-only `KmsOutputRouteRegistry` for publishing active
output/connector/CRTC/mode assignments after a successful kernel transaction;
it rejects duplicate output, connector and CRTC ownership. The registry
does not issue ioctls or claim a requested route is active before the caller
confirms the transaction. The final native handle lookup and temporary
legacy compositor backend surface construction remain in the legacy presentation path. The existing surface initialization and presentation lifecycle
still use legacy compositor backend and have not been migrated by the discovery change.

Native kernel object numbers may be retained as opaque numeric identifiers,
but legacy compositor backend types, aliases, re-exports and compatibility adapters are
forbidden.

## Native Linux DRM card discovery adapter

The `aurea-drm-linux` crate now owns read-only udev enumeration of DRM card
nodes. It filters candidates by the requested seat (defaulting an absent
`ID_SEAT` property to `seat0`), excludes render nodes and non-card DRM
objects, derives the candidate's kernel device identity from node metadata,
and records the PCI `boot_vga` preference when available. Results are sorted
by device-node path and primary selection is deterministic: the first
boot-VGA candidate, otherwise the first sorted card.

This adapter is discovery-only. It never opens a DRM node, creates a DRM
client, or owns a libseat registration. A discovered path is only a candidate:
the Desktop composition owner must open it through the one Aurea Session,
derive identity again from the opened descriptor, and reject any mismatch
before constructing `LinuxDrmDevice` or invoking Display discovery. A path
must never be treated as proof that the opened descriptor refers to the same
device.

The crate now also provides `DrmCardMonitor`, a nonblocking, seat-scoped
udev monitor for DRM card nodes. It reports typed add/change/remove/bind/
unbind/unknown observations with the udev sequence number, card sysname,
optional devnode and kernel device-number identity. Connector nodes are
excluded using the same card-node predicate as initial enumeration. The
monitor exposes its borrowed FD and drains at most 256 queued events per
readable callback, preserving level-triggered readiness when more remain.
Composition must create the monitor before its initial inventory scan, then
reconcile queued observations after that scan before treating the initial
snapshot as current. The udev sequence number is retained for ordering and
diagnostics; it is not, by itself, proof that no event was missed.

Desktop now owns the monitor through `DrmHotplugOwner`. It duplicates the
monitor FD into the existing Calloop loop and the readiness callback only
drains observations into a bounded 1,024-event queue. Queue overflow discards
partial event detail and sets an explicit full-rescan requirement; it never
silently treats an incomplete event list as authoritative. Because a lost
Remove/Add pair makes descriptor continuity ambiguous even when Linux reuses
the same device number, queue overflow also forces the active owner through
safe teardown and fresh Session admission after the inventory snapshot.

The worker consumes the queue in the runtime post-dispatch hook, after all
readiness callbacks have returned. It compares the active device identity
against a fresh seat inventory and explicit Remove observations. A matching
removal currently invokes the existing `DisplayDeviceOwner::shutdown`
sequence. That sequence unregisters the DRM event source, recovers pending
KMS event routes and retries completed-framebuffer retirement, then attempts
GBM teardown and Display close.

This is not yet a complete safe hot-unplug implementation for an active
scanning device. The lower-level blocking atomic scanout-disable and
generation-retirement primitives exist, but Desktop shutdown does not yet
orchestrate them across every published output. The worker now checks its
global `DisplayTopologyOwner` registry before teardown and refuses to close
the DRM owner or admit a replacement while any logical outputs for that
device remain published. This fail-closed guard prevents the global registry
from retaining stale output identities after descriptor close. It is a safety
boundary, not the completed retirement coordinator. The event itself never
proves scanout disabled and never authorizes framebuffer or GBM release.

The next required work is to integrate the descriptor-scoped physical
scanout snapshot, exact atomic disable plan, TEST_ONLY validation, blocking
disable completion evidence, KMS detach, framebuffer destruction and output
generation retirement into Display owner shutdown. Only after that chain
succeeds may the worker return the Session token and admit a replacement.
The current policy remains one active primary DRM card; multi-GPU activation,
output-route re-publication, Session pause/resume restoration and hardware
qualification remain outstanding. No build, test, CI, ISO or hardware
validation was performed.

## Current implementation boundary

`aurea-session`, `aurea-drm` and `aurea-kms` provide the session, device identity /
inventory and direct DRM UAPI foundations. Output discovery in the compositor now
queries connector, encoder, CRTC, property and EDID data through a duplicated
session-owned descriptor wrapped by `aurea_kms::LinuxDrmDevice`; this path no
longer queries DRM resources through legacy compositor backend's device FD. The duplicate is
short-lived and does not replace Aurea Session's authoritative registration. `aurea-drm` also defines typed, backend-neutral
observations for connector, CRTC, plane and framebuffer identifiers, display
timings and resource snapshots. These are value contracts only: no descriptor,
kernel object, event source or KMS operation is hidden inside them.

Historical compositor-owned primary-GPU discovery and hotplug handling
used the native `udev` crate before the dedicated `aurea-drm-linux` adapter
and the current Desktop/Calloop owner were introduced. The active implementation
now uses `DrmCardInventoryManager`, `DrmCardMonitor` and
`DrmHotplugOwner`; it does not route lifecycle work through legacy
compositor-backend DRM node or presentation types.

legacy compositor backend still owns the opened DRM device abstraction and its notifier, as well
as KMS surfaces/presenters and GLES integration. Those implementations are
not accepted as AureaOS services and are scheduled for removal, not
preservation behind a facade. **legacy compositor backend has not yet been removed from the
repository.**

## Replacement order

1. Replace legacy compositor backend udev discovery with direct udev enumeration and monitoring;
   preserve seat filtering, primary-device policy and safe remove handling.
2. Replace legacy compositor backend device/notifier ownership with direct DRM descriptors opened
   and closed through Aurea Session, plus AureaOS event delivery.
3. Move device, notifier, output, surface and renderer registries to
   `DrmDeviceIdentity`; paths remain discovery metadata only.
4. Implement AureaOS KMS runtime operations against the kernel DRM UAPI:
   resource scan, atomic capability discovery, atomic commit, page-flip
   completion, buffer retirement, rollback and hot-unplug.
5. Complete native atomic modeset assembly from the resolved connector, CRTC\n   and plane property catalogs, including mode-blob and framebuffer lifetime.\n   The current builder emits connector routing, CRTC mode/active state and\n   primary-plane framebuffer, source rectangle (16.16 fixed point) and\n   destination rectangle writes. Source dimensions are range-checked before\n   encoding; validate with TEST_ONLY before any real commit.\n6. Connect GBM/EGL through Aurea Graphics resource ownership and explicit
   capability contracts; do not reimplement Mesa, GBM or EGL.
7. Move scene-to-frame submission to AureaOS-owned render/presentation
   contracts. Remove legacy compositor backend render elements and protocol integration rather
   than recreating a general-purpose compositor framework.
8. Delete legacy compositor backend imports, dependency declarations, lockfile entries and
   obsolete modules only when their replacement is complete. No transitional
   compatibility layer is permitted.

No ISO build is a gate for this architectural work. Hardware qualification
comes after the native service path is complete.

For GPU replacement, driver compatibility, graphics-device selection and
multi-GPU boundaries, see [GPU Platform Integration and Compatibility](31-GPU-PLATFORM-INTEGRATION-AND-COMPATIBILITY.md).
