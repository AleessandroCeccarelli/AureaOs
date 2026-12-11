<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Capture–Compositor Adapter

**Status:** CPU-frame delivery boundary implemented; native scene readback planned  
**Scope:** Session-scoped handoff from the active Smithay GLES2/EGL compositor to `aurea-capture`

## 1. Responsibility boundary

The compositor is authoritative for the final desktop scene and output geometry. The capture core owns session coordination, bounded frame queues and downstream processing. This adapter connects the two only after a renderer/backend has produced an owned CPU frame.

The active code in `Aurea-Platform/aurea-compositor/src/capture.rs` provides `CompositorCapturePublisher`:

- binds to the `CaptureSessionId` carried by one `CaptureFrameInbox`;
- accepts only already-owned `CaptureFrame` values;
- submits through the inbox's non-blocking, bounded handoff;
- propagates queue-full, closed, contention and unavailable outcomes;
- can close the session inbox, while leaving draining and finalization to the capture worker.

This is a delivery boundary, not a pixel acquisition implementation. It does not create GPU targets, read renderer memory, allocate staging buffers, or start a capture session.

## 2. Active renderer constraints

The production display path is Smithay GLES2/EGL with GBM/KMS presentation. `Aurea-Platform/aurea-compositor/src/compositor/rendering.rs` prepares the shared AureaOS `RenderScene` and delegates rendering to a `RenderBackend`. The native server path uses `SmithayGlesOutputBackend` and Smithay output presenters.

The presenter owns the swapchain and KMS submission lifecycle. In-flight presentation buffers must remain under Smithay/KMS ownership until their page-flip lifecycle completes. The capture adapter must never retain, map, sample, or repurpose a scanout buffer after it has been submitted for presentation.

There is currently no active final-scene GPU readback path and no capture-owned render target in the Smithay GLES backend. The existing `render_output` callback completion indicates presentation progress; it does not provide CPU pixels and must not be treated as a captured frame.

## 3. Required native acquisition design

The next renderer integration must provide a capture-owned target whose lifetime is independent of the KMS swapchain:

1. Allocate a small, bounded pool of capture targets per output only while an authorized session requires them.
2. Render the same final scene into the presentation target and the dedicated capture target, using the active Smithay GLES2/EGL renderer and a supported render path.
3. Never add a second renderer or read back from a buffer currently owned by KMS.
4. Use a bounded asynchronous readback/staging mechanism supported by the active GLES/EGL stack and driver. Do not insert a synchronous GPU wait or CPU mapping into the presentation-critical path.
5. Keep each target leased until GPU work has completed and the pixels have been copied into owned CPU memory.
6. Construct a validated `CaptureFrame` with explicit dimensions, stride, pixel format and monotonic timestamp.
7. Call `CompositorCapturePublisher::try_publish`. Queue saturation or lock contention skips that capture frame; it must not delay presentation.

The exact target and readback APIs must be selected only after inspecting the Smithay 0.7 GLES renderer interfaces used by this repository. Do not infer support for a readback API from a different Smithay version or from another graphics backend.

## 4. Ownership, backpressure and lifecycle

Resource limits must independently bound:

- capture targets and their total allocation per output;
- pending GPU readbacks and staging memory;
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
| Smithay final-scene capture target | Not implemented |
| GLES2/EGL asynchronous GPU readback | Not implemented |
| Native compositor-to-publisher pixel delivery | Not wired |
| Encoder and screenshot file output | Not implemented |

The publisher deliberately accepts CPU frames rather than inventing a renderer callback that cannot currently supply pixels. The next implementation block is the Smithay GLES2/EGL capture-target/readback design, followed by wiring completed frames into this publisher.

## 7. Validation sequence

When native acquisition is implemented, validate in separate feature blocks:

1. Smithay renderer capability and resource-lifetime review for the exact pinned version.
2. Capture target pool bounds, output reconfiguration and device-loss retirement.
3. Asynchronous readback ordering and safe target reuse.
4. Frame format, stride, timestamp monotonicity and conversion.
5. Backpressure, dropped-frame accounting and session revocation.
6. Real hardware capture under sustained presentation load.

Do not connect the shell, portal, PNG writer or video encoder until this boundary and its GPU resource lifecycle are validated.
