<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Capture–Compositor Adapter

**Status:** CPU-frame delivery boundary implemented; separate screenshot-only GLES2/EGL readback path implemented; session-to-publisher wiring and recording-grade acquisition remain incomplete.  
**Scope:** Session-scoped handoff from the active AureaOS GLES2/EGL compositor to `aurea-capture`

## 1. Responsibility boundary

The compositor is authoritative for the final desktop scene and output geometry. The capture core owns session coordination, bounded frame queues and downstream processing. This adapter connects the two only after a renderer/backend has produced an owned CPU frame.

The active code in `Aurea-Platform/aurea-compositor/src/capture.rs` provides `CompositorCapturePublisher`:

- binds to the `CaptureSessionId` carried by one `CaptureFrameInbox`;
- accepts only already-owned `CaptureFrame` values;
- submits through the inbox's non-blocking, bounded handoff;
- propagates queue-full, closed, contention and unavailable outcomes;
- can close the session inbox, while leaving draining and finalization to the capture worker.

This remains a delivery boundary, not a capture-session or pixel-acquisition service. The compositor's separate screenshot adapter is described in the capture implementation section of [Screen Capture and Recording](SCREEN-CAPTURE-AND-RECORDING.md); it is not automatically connected to this publisher.

## 2. Active renderer constraints

The production display path is GLES2/EGL with GBM/KMS presentation. `Aurea-Platform/aurea-compositor/src/compositor/rendering.rs` prepares the shared AureaOS `RenderScene` and delegates rendering to a `RenderBackend`. The native server path uses the compositor GLES output backend and per-output presenters.

The presenter owns the swapchain and KMS submission lifecycle. In-flight presentation buffers must remain under compositor/KMS ownership until their page-flip lifecycle completes. Capture must never retain, map, sample, or repurpose a scanout buffer after it has been submitted for presentation.

The compositor now has a separate capture-owned offscreen target pool, ordered-scene rendering and synchronous RGBA8 readback for an explicit one-shot screenshot operation. That path uses the existing compositor GLES2/EGL renderer and does not read from the KMS swapchain. It is not a continuous recording path: readback can block, and it is not wired automatically into the active output loop, capture-session inbox or user-facing screenshot workflow.

The normal `render_output` callback still indicates presentation progress only; it does not provide CPU pixels and must not be treated as a captured frame.

## 3. Implemented acquisition boundary and remaining work

The current source-level screenshot path provides:

1. A bounded capture-owned offscreen target pool per output.
2. Reuse of the same ordered scene preparation used by physical output presentation.
3. Rendering through the active compositor GLES2/EGL renderer, without reading or retaining a KMS-owned scanout buffer.
4. Explicit one-shot synchronous RGBA8 readback with format, dimensions and byte-length validation.
5. Conversion into an owned technology-independent `CaptureFrame`.

The screenshot adapter checks an authenticated application context and current screen-capture grant before preparing the scene. It rejects recording, window and region requests. It is not invoked by the normal DRM frame loop.

Remaining integration work is deliberately separate:

- Map a requested `DisplayId` to the correct physical output.
- Associate the result with the correct authorized capture session.
- Publish completed CPU frames through `CompositorCapturePublisher::try_publish`.
- Complete the user-facing screenshot and file-output workflow.
- Design and validate genuinely non-blocking readback before continuous recording is considered.

Do not insert synchronous GPU waits or CPU mapping into the presentation-critical path. Any future asynchronous staging mechanism must be verified against the active GLES2/EGL implementation and target drivers; do not infer support from a different renderer version or graphics backend.

## 4. Ownership, backpressure and lifecycle

Resource limits must independently bound:

- capture targets and their total allocation per output;
- any future pending GPU readbacks and staging memory;
- completed CPU frames waiting in the capture inbox;
- the number of sessions and outputs allowed to capture concurrently.

A saturated pool or inbox skips a frame and records the reason. No queue may grow without limit, and no lock acquisition on the presentation path may block. The current inbox uses a non-blocking mutex attempt and rejects submissions on contention.

Output resize, scale change, transform change, hotplug, device loss, session stop and permission revocation must prevent new submissions and retire GPU resources only after all outstanding work has completed or has been safely cancelled. Closing the inbox prevents later CPU-frame submissions; it does not by itself cancel in-flight GPU work or finalize an encoder.

## 5. Security boundary

- A publisher is created for one capture inbox and inherits that inbox's session identity.
- Session authorization and revocation remain the responsibility of the desktop API and capture runtime.
- The compositor must expose no general-purpose renderer memory or scanout handles to applications.
- The capture service remains responsible for authorization revalidation, draining, encoding and output destination policy.
- Secure authentication surfaces and lock-screen content remain excluded from capture.

## 6. Implementation status

| Capability | Status |
|---|---|
| Technology-independent owned `CaptureFrame` | Implemented |
| Bounded session-bound `CaptureFrameInbox` | Implemented |
| Non-blocking compositor publisher | Implemented |
| Capture-owned GLES2/EGL target pool | Implemented |
| Ordered-scene offscreen rendering | Implemented |
| Synchronous RGBA8 one-shot screenshot readback | Implemented; screenshot/correctness use only |
| Non-blocking asynchronous readback for recording | Not implemented |
| Native screenshot result wired to the capture-session inbox | Not wired |
| Complete user-facing screenshot/file-output workflow | Not implemented |
| Continuous recording, audio and encoding pipeline | Not implemented |

The detailed renderer implementation and resource-lifetime constraints belong to the compositor capture adapter and are summarized in [Screen Capture and Recording](SCREEN-CAPTURE-AND-RECORDING.md). The end-to-end feature scope and service boundaries are maintained in [Screen Capture and Recording](SCREEN-CAPTURE-AND-RECORDING.md).

## 7. Validation sequence

Before connecting the shell, portal, PNG writer or video encoder, validate in separate feature blocks:

1. Capture target pool bounds, output reconfiguration and device-loss retirement.
2. Frame format, stride, timestamp monotonicity and conversion.
3. Screenshot authorization, output selection, session association and publisher delivery.
4. Backpressure, dropped-frame accounting and session revocation.
5. A genuinely non-blocking readback design before any continuous recording integration.
6. Real hardware capture under sustained presentation load.

Do not treat source-level screenshot primitives as proof of end-to-end screenshot or recording availability.
