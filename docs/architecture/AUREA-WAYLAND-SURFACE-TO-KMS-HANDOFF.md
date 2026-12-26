<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Wayland Surface to KMS Handoff

**Status:** integration contract and source-review findings. This document connects the Wayland surface/buffer ownership contract to the existing Aurea KMS implementation. It does not claim that a renderer or end-to-end presentation path exists.

## 1. Purpose

Define the boundary between a committed Wayland surface buffer use and physical output presentation without creating a second KMS lifecycle inside Wayland.

The governing rule is:

**Wayland owns protocol attachment and client release semantics. The renderer owns imported representations and GPU reads. KMS owns framebuffer registration, output submission, page-flip completion and scanout retirement.**

A single buffer may be referenced simultaneously by several of these owners. Each owner must retain its own explicit lease/reference until its own access has ended.

## 2. Source-backed current KMS capabilities

The current repository already contains useful KMS lifecycle components:

- `KmsOutputLifecycle` retains one current and one pending framebuffer per output and retires the previous current framebuffer only after the matching AureaOS submission sequence completes.
- `KmsPresentationCoordinator` coordinates atomic submission, per-output lifecycle and page-flip routing.
- `KmsPageFlipRouter` allows one pending submission per CRTC.
- `KmsFramebuffer` and `KmsPlanarFramebuffer` own a DRM framebuffer registration together with the backing allocation. Their explicit destroy operation returns the allocation only after framebuffer destruction succeeds. Their Drop fallback deliberately retains/leaks backing storage if framebuffer destruction fails.
- `KmsPresentationCoordinator::disconnect_after_scanout_disabled` returns current and pending framebuffer IDs only after its caller asserts that scanout was successfully disabled.

These are valuable KMS-owned mechanisms. Wayland must consume their lifecycle outcomes; it must not reproduce their current/pending scanout maps or framebuffer retirement rules.

## 3. Important integration gap: framebuffer identity is not buffer ownership

The KMS output lifecycle tracks `DrmFramebufferId` values. It does not own the concrete `KmsFramebuffer` guard or the client buffer-use lease.

Therefore the future Display owner must retain a strong mapping from each live framebuffer registration to its concrete guard/backing allocation. A retired framebuffer ID is only permission to begin framebuffer destruction after the KMS completion condition is met. It is not proof that the framebuffer has already been destroyed, that its backing allocation has been returned, or that a Wayland client buffer can be released.

The sequence is:

1. KMS reports that a prior framebuffer is no longer the current scanout after a matching page-flip completion, or after confirmed scanout disable.
2. Display finds the concrete framebuffer guard for that ID.
3. Display successfully destroys the DRM framebuffer registration.
4. Only then can the guard return its backing allocation.
5. The renderer and every other consumer must independently have relinquished their references.
6. Wayland may send the client release notification only when the buffer-use record has no remaining consumer leases and all required synchronization has completed.

If framebuffer destruction fails, keep the guard/backing ownership unresolved and report the failure. Do not send a client release based only on the KMS retired-ID result.

## 4. Copy rendering and direct scanout are different paths

### Copy/composition rendering

The renderer imports or maps the client buffer and reads it to produce an AureaOS-owned output buffer.

- The Wayland buffer-use lease remains held until the renderer has completed every read.
- The output buffer then follows its own KMS framebuffer and scanout lifecycle.
- The client buffer may be released after renderer read completion and any other consumers complete; it does not need to remain attached to KMS if KMS scans out a distinct output buffer.
- The renderer's GPU completion must be established through the selected graphics API synchronization mechanism, not inferred from CPU submission return.

### Direct scanout

KMS scans out a framebuffer backed by the client buffer or by a directly imported allocation that aliases the same storage.

- The Wayland buffer-use lease remains held while the display engine may scan out that allocation.
- The exact framebuffer guard and backing allocation remain alive through pending and current scanout.
- A matching page-flip completion that replaces the framebuffer, or a confirmed scanout disable, is required before KMS retirement begins.
- The client buffer cannot be released until all KMS and other consumer leases have completed.
- Direct scanout eligibility is a later policy decision; it must not be enabled until format, modifier, plane, transform, clipping, synchronization and output compatibility are validated.

The two paths must not share a single ambiguous boolean such as `frame_done`.

## 5. Critical page-flip correlation limitation

The current KMS source has a specific limitation that must be resolved before hotplug/recovery integration:

- `KmsPageFlipRouter` stores pending submissions by CRTC ID and allows one pending sequence per CRTC.
- The DRM event decoder currently exposes page-flip CRTC ID, kernel frame sequence and timestamp.
- The `drm` crate's `PageFlipEvent` type exposes those three fields; it does not expose a per-submission opaque token.
- The AureaOS submission sequence is therefore associated with the next page-flip event for that CRTC, not independently echoed and verified by a unique kernel event cookie.

This is adequate only while the invariant “exactly one outstanding page flip for this CRTC, with no stale event crossing output/device lifecycle generations” is guaranteed.

A teardown currently removes the CRTC route after scanout disable. If the same CRTC is registered again while an old event from the previous lifecycle could still be delivered on the same DRM event stream, a CRTC-only router cannot distinguish that stale event from the new generation's completion.

### Required resolution before implementation

1. Give each DRM device activation and each output/CRTC registration a monotonically changing AureaOS generation.
2. Bind every pending presentation to device generation, output generation, CRTC identity and AureaOS submission sequence.
3. Do not accept a completion for a generation that has been retired.
4. Define and implement a source-backed event-stream quiescence/reinitialization boundary before reusing a CRTC route after teardown.
5. If the existing DRM API cannot provide a reliable event cookie, do not pretend that a userspace sequence is present in the kernel event. Keep the one-pending-per-CRTC rule and make generation retirement/quiescence explicit.
6. Do not release pending/current buffers when removing a route. Release them only after the KMS disable/recovery path has established that scanout and pending event ownership are resolved.

Whether the selected DRM UAPI path can carry a unique per-commit event token must be verified against the actual atomic commit API and driver behavior before choosing a stronger correlation scheme. No fabricated token may be treated as kernel-confirmed.

## 6. Output generations and stale references

The future Display domain must assign a generation to each output lifecycle. A generation changes when an output is removed and recreated, or when device reactivation invalidates its kernel objects.

Every scene/output submission must carry the generation it was built against. Before KMS submission, Display verifies that the output generation is still current. Completion, retirement and release records carry the same generation. A stale completion cannot mutate a new output's current/pending state.

DRM object IDs and framebuffer IDs are scoped to a device/descriptor lifecycle. They must not be reused across device reactivation as though they identify the same kernel objects.

Generation checks are an additional identity guard; they do not replace actual kernel event-stream quiescence or scanout-disable confirmation.

## 7. Wayland release is the join of all consumer completions

A Wayland buffer-use record must collect completion from every consumer that acquired it:

- renderer CPU/GPU read lease;
- KMS direct-scanout lease, if the client allocation is scanned out;
- any additional protocol-defined or internal consumer that retains the allocation.

Only when all required leases are complete may the Wayland service issue the corresponding release notification. The Wayland owner should receive explicit completion messages identified by buffer-use ID and generation; it must not inspect KMS maps or renderer internals.

The record must tolerate duplicate, delayed and stale completion messages without decrementing ownership twice or releasing a newer buffer use.

## 8. Required implementation order

1. Resolve the KMS page-flip event-generation/quiescence gap.
2. Define stable Wayland surface ID, committed generation and per-commit buffer-use ID.
3. Define the Wayland-owned buffer-use lease and multi-consumer completion join.
4. Define renderer read lease and synchronization completion.
5. Define Display-owned framebuffer guard registry keyed by device/output generation and framebuffer identity.
6. Connect KMS retirement outcomes to concrete framebuffer guard destruction.
7. Connect renderer/KMS completion to Wayland buffer-use completion.
8. Only after these contracts are implemented and reviewed, add real buffer import, surface state application and presentation.

Do not implement direct scanout before copy rendering and resource lifetime are proven coherent. Do not use the KMS output state as a substitute for Wayland surface state.

## 9. Normative event identity

The page-flip token and output-generation requirements are defined in [KMS Presentation Event Identity](AUREA-KMS-PRESENTATION-EVENT-IDENTITY.md). This contract supersedes any assumption that CRTC-only routing is sufficient for teardown/recreation safety.

## 10. Related contracts

- [Wayland Surface Lifecycle and Buffer Ownership](AUREA-WAYLAND-SURFACE-LIFECYCLE-AND-BUFFER-OWNERSHIP.md)
- [Native Scene and Display Presentation](AUREA-NATIVE-SCENE-AND-DISPLAY-PRESENTATION.md)
- [Display DRM/KMS Resource Ownership and Teardown](AURORA/29-DISPLAY-DRM-KMS-RESOURCE-OWNERSHIP.md)
- [Compositor Reconstruction Boundary](AUREA-COMPOSITOR-MODULE-BOUNDARIES.md)

No source implementation, build, test, CI, ISO or hardware verification is authorized by this contract alone.
