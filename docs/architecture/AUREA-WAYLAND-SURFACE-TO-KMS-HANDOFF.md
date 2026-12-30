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
- `KmsTokenPageFlipRouter` indexes pending submissions by the exact nonzero 64-bit kernel-echoed `user_data` token; CRTC is only an admission guard and cross-check.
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

The former CRTC-only correlation limitation has been closed inside the KMS service:

- `KmsPresentationCoordinator` submits through the Rust atomic UAPI adapter with a unique nonzero token in `drm_mode_atomic.user_data`.
- The raw DRM event decoder preserves the full 64-bit `user_data`, CRTC ID, frame sequence and timestamp.
- `KmsTokenPageFlipRouter` resolves by exact token first and checks the CRTC only as a consistency condition.
- The coordinator validates output lifecycle and active device/output generations before consuming the event; unknown tokens, mismatches and stale generations leave pending ownership intact.

The `drm-rs` high-level `PageFlipEvent` still does not expose the token, so the KMS path deliberately uses its bounded raw UAPI event decoder rather than the lossy high-level parser. The remaining integration gap is outside the token algorithm: the desktop composition root must own the Calloop event source and serialize decoded events into `KmsManager`; source removal, pending-event drain and descriptor close must have an explicit quiescence boundary before a device activation is considered retired.

### Current Desktop event-owner finding (30 December 2026)

### Normal page-flip retirement is distinct from output detach

### Exact target provenance is available from the paired completion

### Display normal framebuffer retirement API implemented

The Display service now has a normal frame-replacement retirement path separate from output detach:

- `DisplayDeviceRuntime::retire_completed_framebuffer` consumes the exact token-correlated completion and its paired `KmsPresentation`.
- It checks the active device generation, completion/presentation/submission sequence equality, registered framebuffer source output and generation, presentation-target identity and generation, and active output/target CRTC generations.
- It destroys only the prior framebuffer returned by `KmsPresentation.retired`; a presentation with no prior framebuffer is a no-op.
- `DisplayFramebufferRegistry::retire_after_scanout_completed` is a distinct semantic entry point and does not change output membership or mode ownership.
- Failed DRM destruction restores the guard in the registry and retains a bounded-by-owned-guards pending retirement entry. The concrete GBM/KMS adapter exposes retry methods.
- After successful destruction, Display releases the matching framebuffer lifecycle lease. If that accounting release fails, the guard is not destroyed again; a separate pending-release counter is included in framebuffer lease consistency and blocks device close until retried.

This completes the Display-owned normal framebuffer retirement primitive. It does not yet connect the Desktop Calloop DRM callback to this API: `components/aurea-desktop/src/composition/display/owner.rs` still discards the successful `KmsPageFlipDispatch` result. That integration must preserve the paired completion/presentation and provide a reliable retry trigger for retained destroy failures before it can be considered complete.


The completion result carries more provenance than `KmsPresentation.retired` alone. Both `KmsTokenPageFlipCompletion` and the multi-CRTC progress completion contain the immutable `KmsPendingSubmission`, including device generation, logical output ID/generation, presentation-target ID/generation, CRTC and submission sequence. The paired `KmsPresentation.retired` supplies the exact old framebuffer ID and its completed sequence.

Therefore the Display normal-retirement operation can be designed around the pair, not a caller-supplied framebuffer ID alone. It must reject a missing retired buffer, sequence mismatch, device-generation mismatch, target/generation mismatch, and any framebuffer guard whose registered target provenance does not match the completion. For multi-CRTC dispatch, each progress item is one completed physical target and must be processed independently.

The remaining ownership issue is lifecycle accounting after irreversible guard destruction. The detached-target state already retains a retry count for this exact situation, but normal frame replacement cannot reuse that output-detach state. Display needs a separate pending framebuffer-lease-release counter (included in `validate_framebuffer_lease_consistency` and device-close gating), or an equivalent retryable owner record. Only after successful guard destruction may the framebuffer lifecycle lease be released; if that release fails, the obligation must remain represented and retryable.


A further source review shows that the existing Display framebuffer-destruction path is specifically keyed to a confirmed output/target detach. `DisplayDeviceRuntime::retire_detached_output_framebuffers` consumes the retained detached-target queue and marks its framebuffer guards destroyed before logical output retirement.

That is not yet a normal frame-replacement API. In ordinary presentation, `KmsPresentation` returns the previous framebuffer as `retired` after the matching page flip, but there is no corresponding Display operation in the current owner path that accepts that exact retired framebuffer and destroys its guard while keeping the output generation active.

The next implementation must add a separate, narrowly scoped normal-retirement operation (or an equivalent existing-owner path if one is found) with these checks:

- exact device identity and active device generation;
- exact presentation target and target generation;
- exact framebuffer ID returned by the completed KMS presentation;
- the framebuffer is no longer current or pending in KMS;
- concrete guard destruction succeeds before the Display framebuffer lifecycle lease is released;
- on destruction failure, the exact guard remains registered and the retirement obligation remains retryable.

Do not route a normal page-flip through the output-detach queue: that would conflate frame replacement with output removal and could accidentally retire output membership or mode ownership. Multi-CRTC completion must be handled per completed physical target; a partial batch progress event is not evidence that the remaining targets have retired their prior framebuffers.

This also clarifies the current dependency order: first implement the Display-owned normal framebuffer retirement boundary, then preserve and route page-flip results from the Desktop event callback, and only then attach direct-scanout BufferUse lease completion. Renderer-read completion remains a separate, still-unimplemented consumer path.


The Desktop DRM callback now preserves and consumes the token-correlated KMS presentation result directly on the serialized compositor owner thread:

- `DisplayDeviceRuntime::dispatch_kms_event` returns `Option<KmsPageFlipDispatch>`.
- `components/aurea-desktop/src/composition/display/owner.rs` now matches both `SingleCrtc` and `MultiCrtc` results and passes the exact completion together with its paired `KmsPresentation` to `retire_completed_kms_framebuffer`. Multi-CRTC progress is processed per physical CRTC completion; it is not treated as an all-target completion.
- Display validates the completion/presentation sequence and device/output/target generations, then destroys only the exact prior framebuffer returned by KMS. A presentation without a retired framebuffer is a no-op.
- A successful DRM destroy releases the corresponding Display framebuffer lifecycle lease. A failed destroy keeps the concrete guard and retirement obligation in Display; it is not treated as a successful release.
- The callback propagates a retirement error through the Calloop source result, causing the existing owner-thread teardown/recovery path to run. After the DRM source is unregistered and pending KMS routes are recovered, `DisplayDeviceOwner::shutdown` retries retained framebuffer destruction and then retries any lease releases whose framebuffer destruction already succeeded. These are separate operations, so an irreversible destroy is never repeated merely because lifecycle accounting failed.
- If either retry still fails, Display retains the exact guard or lease obligation and shutdown remains blocked. `worker_entry` now keeps subsequent recovery attempts in teardown mode instead of re-entering normal event dispatch; the existing exact Shell recovery command triggers another owner shutdown attempt. No timer or independent retry thread is introduced.

The scene/render side is still not a valid place to attach client-buffer completion: `AUREA-NATIVE-SCENE-AND-DISPLAY-PRESENTATION.md` describes the renderer-to-KMS presentation path as not established. No Wayland lease should be completed from a page-flip result alone.

### Remaining requirements before end-to-end use

1. Bind `KmsGenerationAuthority` activation/deactivation to the actual session-backed device open and fully-drained close lifecycle.
2. Register/remove the DRM event source on the serialized compositor owner thread and prevent callbacks after device-generation retirement.
3. Preserve exact pending token and framebuffer ownership across disable, hot-unplug and partial teardown; an event-source removal is not itself proof of scanout disable.
4. Retire Display framebuffer guards only after exact KMS completion or confirmed scanout disable and successful framebuffer destruction.
5. Connect renderer and Wayland buffer-use completion independently; do not infer client release from KMS retirement alone.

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
