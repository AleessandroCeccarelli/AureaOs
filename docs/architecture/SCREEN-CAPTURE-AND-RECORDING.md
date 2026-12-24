<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Screen Capture and Recording

**Status:** Partial source implementation — capture contracts, session runtime, bounded frame worker/inbox, broker-backed authorization adapter and an initial compositor GLES2/EGL screenshot path exist. Full service/portal/UI integration, active output-loop wiring, asynchronous recording readback, PipeWire audio and encoding remain incomplete.  
**Scope:** AureaOS Roma 1.0 desktop, shell, compositor, capture service and portal backend

## 1. Purpose

AureaOS must provide system-integrated screenshots and screen recording without compromising the Wayland security model, compositor responsiveness or the project's GLES2/EGL rendering architecture.

Screenshot and recording share source discovery, authorization, geometry and session lifecycle. They must not become one monolithic subsystem: image export, video encoding and audio capture have separate pipelines and failure modes.

## 2. Component ownership

| Component | Responsibility | Must not own |
|---|---|---|
| Aurea Shell | Entry points, source-selection UI, global shortcut dispatch, recording indicator, pause/stop controls and user feedback | GPU readback, encoding, muxing or audio device ownership |
| Aurea Compositor | Authoritative Wayland surface/output state, source geometry, capture eligibility and authorized final-frame delivery | File dialogs, media encoding, audio mixing or persistent user policy |
| Aurea Capture Service | Session orchestration, authorization checks, source lifetime, cancellation, pipeline coordination and output handoff | Window management or a second graphics renderer |
| Video pipeline | Frame pacing, timestamps, bounded buffering, encoding and container muxing | Wayland permission decisions |
| Audio pipeline | PipeWire source selection, stream lifecycle, timestamps and optional track mixing | Screen-source authorization |
| XDG Portal backend | Sandboxed request mediation, user consent, source selection and narrowly scoped results | Unrestricted host capture access |

The service may initially be a modular part of the desktop workspace. A separate crate or daemon should be introduced only when its process boundary, privilege model and IPC contract are justified. Do not create speculative crates merely to make the architecture diagram look complete.

## 3. Capture sources and user experience

### Screenshots

Planned source types:
- Full display, with an explicit output choice on multi-display systems.
- Active window.
- User-selected window.
- User-selected rectangular area.

PNG is the initial target format. Additional formats require a concrete user need and validated export support.

### Screen recording

Planned source types:
- One selected display or a supported set of displays.
- Active or user-selected window.
- User-selected area, provided geometry can be tracked correctly for the entire session.

Audio choices are independent:
- No audio.
- System/output audio.
- Microphone.
- System audio plus microphone.

System audio and microphone must be independently authorized and represented as separate sources. When both are captured, preserve synchronization and support separate tracks when the selected container allows it. Mixing may be an explicit option, not an irreversible default.

The user controls start, pause/resume where implemented, and stop. The shell displays a persistent recording indicator and a direct stop action in Quick Settings. A recording must never run invisibly. Do not advertise controls or formats before their runtime path exists.

## 4. Frame acquisition and OpenGL ES boundary

The compositor is the authority for which outputs and surfaces exist and for their committed geometry. Capture must use the final AureaOS-composed frame for display capture; window and area capture additionally require reliable source geometry and clipping.

Native capture must:
- Reuse the existing OpenGL ES renderer and composition results.
- Avoid a second renderer and avoid introducing OpenGL.
- Use asynchronous GPU-to-CPU transfer where CPU encoding requires readback.
- Use a bounded staging-buffer pool/ring and explicit synchronization rather than blocking every present.
- Apply backpressure or controlled frame dropping when encoding cannot keep up; memory use must remain bounded.
- Timestamp frames from a monotonic clock and preserve frame order.
- Define cursor inclusion as an explicit capture mode.
- Handle output scale, transform, hotplug, window movement, resizing, destruction and subsurface changes.

A future zero-copy or DMA-BUF path may be evaluated, but must be justified by actual renderer, encoder and driver compatibility. It is not a prerequisite for the first safe implementation.

The Wayland `ext-image-copy-capture-v1` protocol may be evaluated as it matures and as Smithay support is verified. It is not a required dependency while staging. Do not build on deprecated `wlr-screencopy`.

## 5. Audio and media pipeline

PipeWire is the audio transport. WirePlumber manages device policy and routing. System audio is captured from an explicitly authorized monitor/loopback source; microphone capture uses a separately selected input source.

Do not assume the XDG ScreenCast portal video stream automatically includes system audio. Audio authorization and source acquisition are separate.

GStreamer is the planned encoding and muxing framework because it provides a reusable media pipeline, but the implementation must validate:
- Installed encoder and muxer capabilities.
- Hardware encoder availability and stability.
- Software fallback on supported hardware.
- Codec and container licensing and redistribution obligations.
- Audio/video timestamp synchronization and drift.
- Device removal, stream errors and graceful finalization.

Do not hard-code a codec as universally available. Select from tested capabilities. MP4 and Matroska are candidate containers; codec defaults remain a release decision after packaging and licensing review.

For simultaneous system and microphone capture, prefer separate audio tracks where supported. If a mixed track is offered, expose it as a deliberate user choice and define gain/clipping behavior.

## 6. Security and privacy requirements

- Every capture session requires an explicit user-mediated grant.
- Screen, microphone and system-audio permissions are distinct.
- Sandboxed applications receive only the selected stream or destination grant, never unrestricted access to compositor memory or host paths.
- The shell maintains an unmistakable recording indicator and a direct stop action for the whole active session.
- Stop and revocation must terminate source access and close the associated streams.
- Lock-screen and secure authentication surfaces must not be captured. Capture must stop or enter a defined safe suspended state before sensitive session UI is exposed.
- Treat client metadata, window titles, source requests and destination names as untrusted input.
- Use private, permission-restricted temporary storage; clean incomplete temporary output on cancellation and recover safely after process failure.
- Do not persist capture grants across sessions unless a future specification and explicit user-facing policy justify it.
- Avoid recording the capture-selection overlay before the user confirms the source. The recording indicator itself must remain visible on the desktop while recording.

## 7. XDG portal interoperability

The portal backend is the supported integration boundary for Flatpak and other sandboxed clients.

Implement XDG Screenshot and ScreenCast interfaces according to the versions actually supported by AureaOS. Use system-controlled source selection and return only contract-authorized results or PipeWire streams. Report unsupported source types, cursor modes, persistence and options accurately.

Use the document portal or an equivalent user-mediated destination flow for sandboxed output. Cancellation, denial, revocation, client exit and compositor/output loss are first-class outcomes.

Portal compatibility must be verified against real Flatpak clients; implementing an internal native capture action does not by itself establish portal compatibility.

## 8. Output, resource and failure policy

- Screenshot output: PNG initially.
- Recording output: candidate MP4 or Matroska, with codecs selected by validated runtime capability.
- Hardware encoding is an optimization, never a requirement for correctness.
- CPU, GPU and memory use must be bounded, with configurable quality/frame-rate limits where appropriate.
- Disk-full, permission-denied, source-disconnected, encoder-failed and application-exited cases must produce understandable errors.
- Finalization must flush and close the container when possible; incomplete output must not be mistaken for a valid completed recording.

## 9. Modular implementation direction

Keep each responsibility in a small module, following the AureaOS rule “one file, one responsibility”. Candidate internal boundaries (names are illustrative, not a mandate to create all files immediately):

- capture session lifecycle
- authorization and grants
- source discovery and geometry
- compositor frame adapter
- asynchronous GLES2/EGL readback
- screenshot PNG export
- video frame scheduling and timestamps
- GStreamer encoder/muxer adapter
- PipeWire audio source adapter
- audio/video synchronization
- portal request handling
- output destination and temporary-file lifecycle

Do not place all capture logic in `aurea-compositor`, `aurea-shell` or `aurea-desktop-api`. The shared API should contain only contracts genuinely shared across components.

## 10. Verification requirements


- Full-display, active-window, selected-window and area geometry.
- Multi-monitor scale, transform, hotplug and removal.
- Window movement, resize, unmap and destruction during capture.
- Subsurface changes and cursor inclusion modes.
- GLES2/EGL asynchronous readback, synchronization, backpressure and bounded memory.
- Frame timestamp ordering and audio/video drift.
- Microphone and system-audio permissions independently and together.
- Audio device removal and PipeWire restart.
- Cancellation, denial, revocation, client exit and service failure.
- Disk-full and encoder/muxer failure, including safe output finalization.
- Lock-screen and secure-surface exclusion.
- Portal behavior with real sandboxed clients.
- Keyboard-only operation and persistent stop access.


## 11. Implementation status

The technology-independent `aurea-capture` crate now contains an initial implementation foundation:

- Capture request and target types for screenshot and recording operations.
- A single-session coordinator with explicit authorization, lifecycle transitions and separate screen/system-audio/microphone grants.
- Validated owned RGBA8/BGRA8 frame data with dimensions, stride and monotonic timestamp metadata.
- A non-blocking frame queue with both a frame-count limit and a strict queued-byte limit. New frames are rejected and counted when either limit is reached.

These primitives do not yet acquire screen pixels or audio. They do not implement a compositor adapter, PNG output, video encoding, PipeWire capture, portal backend or user interface.

The active compositor path is Smithay GLES2/EGL with GBM/KMS presentation. The renderer prepares an AureaOS `RenderScene` and delegates it to the active output backend; the native server uses Smithay output presenters whose swapchain and KMS submission lifecycle remain owned by Smithay.

There is currently no active asynchronous GPU readback primitive, capture-owned render target, bounded target pool or final-scene capture path in the active Smithay renderer. The scanout/presentation buffers must not be sampled, mapped or retained for capture after KMS takes ownership. Frame callback completion is not a source of CPU pixels.

The compositor now exposes a small `CompositorCapturePublisher` boundary. It binds to one session-bound `CaptureFrameInbox` and submits only fully-owned CPU `CaptureFrame` values through the inbox's non-blocking bounded path. This adapter does not acquire pixels, allocate GPU resources, or wire capture into `render_output`; it is ready for use only after a future backend readback has produced an owned frame.

The next renderer work must inspect the exact pinned Smithay 0.7 GLES2/EGL interfaces and establish a dedicated capture target independent of KMS scanout, bounded asynchronous readback and safe target retirement. Do not restore the historical OpenGL ES-specific renderer implementation or introduce a second renderer.



### Permission revocation lifecycle

The capture core now has a distinct terminal `Revoked` state and `CaptureCoordinator::revoke_authorization` transition for active sessions. The application API's `AuthorizedCaptureProvider::revalidate_session_for` re-checks the screen grant and the requested system-audio/microphone grants during a session. Broker errors are treated as missing authorization. When a required grant is no longer active, the adapter transitions the coordinator to `Revoked` and synchronously invokes the injected `CaptureSourceController::stop_sources` hook.

The capture worker is required to call revalidation before accepting each frame/audio batch. A concrete source controller must stop and release all source streams before returning. This contract does not yet have a PipeWire or compositor implementation and is not currently connected to a running capture worker; until that wiring exists, no runtime revocation behavior is claimed.


### Backend-independent capture runtime

`aurea-capture` now includes `CaptureRuntime`, which owns the single-session coordinator and delegates source operations to a `CaptureSourceController`. The runtime sequences authorization, source startup, pause/resume, stop/finalization, cancellation and revocation. A failed partial startup triggers a cleanup attempt; shutdown failures are returned explicitly. The source-controller contract reports typed adapter errors and requires `stop_sources` to release all resources owned by the session before returning.

This runtime does not create worker threads, schedule frames, acquire compositor images, open PipeWire streams or encode output. Concrete source adapters and the capture worker must be implemented separately. The permission-aware application API remains responsible for obtaining and periodically revalidating grants before frame/audio data is accepted.


### Bounded frame worker pump

The capture core now provides a caller-driven `CaptureFrameWorker` with a bounded per-call batch size. Before each batch it invokes an injected `CaptureBatchAuthorizer`; only then does it dequeue frames and pass owned frame data to an injected `CaptureFrameSink`. Queue order is preserved and the worker does not wait for new frames. Authorization loss has a distinct terminal worker state. Sink and authorization adapter failures stop further processing; frames not yet handed to the sink remain in the queue.

This is deliberately a worker pump contract, not a background thread or executor. The future capture service must schedule calls away from the compositor/presentation path, implement an authorizer that delegates to `AuthorizedCaptureProvider::revalidate_session_for`, and provide concrete screenshot/video sinks. No compositor readback, PipeWire stream, PNG/GStreamer output or shell recording UI is connected by this module.


### Broker-backed worker authorization adapter

`aurea-desktop-api` now provides `BrokerCaptureBatchAuthorizer`. It checks the active screen grant and, for recordings, the exact system-audio and/or microphone grants selected by the immutable capture request before each worker batch. A missing grant stops the session's source controller before the worker is told authorization was denied. Broker errors also stop source access and fail closed.

The adapter does not own the capture coordinator and therefore does not itself transition the session record to `Revoked`. The capture service must treat `AuthorizationDenied` as a revocation event, synchronize the session lifecycle through `CaptureRuntime::revoke` (or its equivalent owner-side transition), and must not schedule further batches. If source shutdown fails, the adapter reports the failure as unavailable; the service must retain the session as unsafe-to-resume and retry cleanup. This is a permission-to-worker bridge, not a running daemon or a concrete compositor/PipeWire source implementation.


### Session-bound non-blocking frame inbox

The capture core now includes `CaptureFrameInbox`, a bounded, session-bound handoff shared by a frame producer and the capture worker. A producer must supply the exact session ID and uses a non-blocking try-lock operation. Wrong-session frames, closed sessions, lock contention and queue saturation are reported distinctly; none of these conditions waits for the encoder or compositor presentation loop.

The worker can process the inbox through the same non-blocking lock. If authorization or sink processing moves the worker out of its Running state, the inbox is marked closed while the queue lock is still held, preventing a producer from racing in another frame after the worker has stopped. The inbox uses the existing bounded `CaptureFrameQueue`; it does not introduce a second queue or an unbounded channel.

The desktop API re-exports the renderer-neutral frame, inbox and session types. This establishes the CPU-frame handoff boundary. A separate Smithay GLES2/EGL implementation now also provides a bounded per-output offscreen target pool, ordered-scene rendering, synchronous RGBA8 readback and an initial authorization-checked screenshot adapter. That adapter is not yet invoked by the active output loop or a portal/service, and it does not publish frames into a finalized capture session. No PNG output or media encoding is claimed.


Worker shutdown must close the inbox only after all queued frames have been delivered. If frames remain or the inbox lock is contended, shutdown reports that condition and remains retryable; it must not report a stopped worker while frames are pending or producers can still enqueue. Authorization or sink failures close the inbox under the same lock used for queue access, so no post-failure producer race can append frames.


### Smithay GLES2/EGL offscreen capture design

The pinned Smithay 0.7.0 API provides offscreen `GlesRenderbuffer`/`GlesTexture` targets and `ExportMem` copy/map operations. AureaOS now has a checked per-output target allocation budget and target pool, ordered-scene offscreen rendering, and synchronous readback prototype. These are source-level primitives; the active output loop and capture-session lifecycle do not yet invoke the complete path.

The public memory-export interface does not establish deferred asynchronous readback. The renderer is thread-affine and must remain on its owning Calloop thread; a worker thread cannot safely call into it. The initial prototype must measure the copy/map synchronization cost and remain outside continuous recording until a genuinely non-blocking transfer mechanism is verified for the actual GLES2/EGL context and driver. See [Smithay GLES2/EGL Capture Target Design](SMITHAY-GLES-CAPTURE-DESIGN.md).

### Compositor CPU-frame delivery boundary

The compositor now has `CompositorCapturePublisher`, a session-scoped adapter over `CaptureFrameInbox`. It accepts an already-owned CPU frame and delegates to the bounded, non-blocking inbox. Queue saturation, contention, a closed session and unavailable inbox state are surfaced to the producer; none should block presentation.

This is the CPU-frame handoff boundary. The compositor also has a separate source-level screenshot adapter that can render and read back an authorized output scene, but it is not yet wired into the active output loop, capture-session inbox or user-facing screenshot service. See [Capture–Compositor Adapter](CAPTURE-COMPOSITOR-ADAPTER.md) and [Smithay GLES2/EGL Capture Target Design](SMITHAY-GLES-CAPTURE-DESIGN.md) for the ownership constraints and remaining integration sequence.
