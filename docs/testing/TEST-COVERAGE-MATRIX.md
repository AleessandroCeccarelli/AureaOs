# AureaOS test coverage matrix

This document records the current automated test coverage and the areas that still
need dedicated coverage. Tests are source code only until they are executed on the
Fedora development machine; no result is implied by the presence of a test.

## Added coverage in the current test expansion

| Workspace crate | Source area | Coverage |
|---|---|---|
| `aurea-capture` | `tests/frame.rs` | Frame dimensions, stride, padding, buffer length, arithmetic overflow, RGBA/BGRA |
| `aurea-capture` | `tests/frame_queue.rs` | Zero limits, queue capacity, byte budget, timestamp ordering, draining and accounting |
| `aurea-capture` | `tests/inbox.rs` | Session isolation, close semantics, queue full, contention, poisoned locks, worker access |
| `aurea-color` | `tests/header.rs` | ICC header boundaries, signature, reserved bytes, tag count, duplicate tags, invalid ranges, overlap and shared payloads |
| `aurea-color` | `tests/storage.rs` | Exact round-trip, content deduplication, invalid/oversized input, tampering, missing entries, removal and symlink protection |
| `aurea-color` | `tests/profile_catalog.rs` | Import lifecycle, idempotency, system protection, export, assignment policy, subscriptions, removal constraints and neutral fallback |
| `aurea-desktop-api` | `tests/power.rs` | Stable identifiers and complete request-state transition matrix |
| `aurea-shell` | `locale_preferences_store.rs` | Supported locale round-trip, unknown tags and private atomic persistence |
| `aurea-desktop` | `tests/keyboard_layout_store.rs` | Layout and variant parsing, invalid fields, missing file and persistence |
| `aurea-desktop` | `tests/color_configuration_manager.rs` | Display/configuration validation, assignment lifecycle, disconnect/reconnect and persistence |
| `aurea-media` | `tests/decoder.rs` | Empty/oversized input, PNG decode, RGBA output, dimension/pixel/output limits and malformed data |
| `aurea-media` | `tests/worker.rs` | Bounded queue contract, oversized requests, decode errors, successful decode and cloned handles |
| `aurea-human-interfaces` | `tests/geometry.rs` | Half-open hit testing, negative origins, empty/oversized rectangles, saturation and insets |
| `aurea-power-manager` | `tests/manager.rs` | Caller validation, ownership, Shell authorization, confirmation, backend success/failure, cancellation and expiry |

The current expansion adds 109 individual test cases across 14 dedicated test files under each crate's `tests/unit/` directory. Production implementation files contain only test-module wiring where private implementation access is required; test bodies remain outside `src/`.
Existing tests in the compositor, Shell, Desktop API, Human Interfaces and other
modules remain in place; this matrix is not a claim that those areas are complete.

## Existing areas with test modules

The repository already contains tests for compositor tiling and Snap Layouts,
window-management preferences, EDID and HDR metadata parsing, pointer/touchpad
behavior, Shell night-light scheduling, Dock layout and transitions, Human
Interfaces layout, and additional Desktop API contracts.

## Compositor manager regression and stress sources

| Compositor area | Test source | Coverage added |
|---|---|---|
| Pointer manager | `input/pointing/manager/tests.rs` | Preference isolation, device reclassification, disconnect cleanup and coexistence of pointing-device classes. |
| Mouse button service | `aurea-input/src/mouse_buttons.rs` | Auxiliary-button discovery, mapping latch across press/release, and shared-seat button aggregation. |
| Desktop manager | `desktop/manager/tests.rs` | Workspace wallpaper isolation, initial wallpaper propagation, snapshot selection and theme/background independence. |
| Desktop manager stress | `desktop/manager/stress.rs` | 20,000 workspace/snapshot switches and 10,000 appearance/workspace updates. |
| Render scene | `render/scene/tests.rs` via `render/scene/mod.rs` | Existing scene snapshot behavior tests retained under the nested scene module. |
| Window manager | `window_manager/mod.rs` and child modules | Existing facade-level behavior tests retained; state and tab-group implementation modules are private nested modules. |

All entries describe source coverage only. None of these suites has been executed as part of this refactor.

## Fedora execution plan

Run the default workspace suite first:

```bash
cargo test --workspace --locked
```

Then exercise the native compositor feature set separately:

```bash
cargo test -p aurea-compositor --features drm --locked
```

If the Fedora image-build environment has the required HEIF development library
available, also run:

```bash
cargo test -p aurea-media --features heif --locked
```

These commands are a plan only. No tests or CI jobs were run while preparing this
coverage expansion.

## Remaining high-value coverage

- Compositor integration across native Wayland, DRM/KMS, GBM/EGL and output hotplug.
- Wayland protocol behavior for configure/ack, focus, popup, drag, resize and teardown.
- D-Bus authorization and power-service transport failure/reconnection.
- Crash-safe persistence, concurrent writers and recovery for each user settings store.
- Real-world image corpus tests for JPEG, PNG, BMP, TIFF, WebP and optional AVIF/HEIF.
- Capture lifecycle transitions, permission revocation and producer/consumer race stress.
- End-to-end color transforms against known ICC reference vectors and display assignment policy.
- Shell interaction sequences spanning Launcher, Dock, workspaces, power confirmation and settings.

Tests must remain focused on observable contracts and failure boundaries. Avoid
duplicating assertions that merely restate implementation details.
