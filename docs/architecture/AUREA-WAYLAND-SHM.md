<!-- SPDX-License-Identifier: GPL-3.0-or-later -->

# Wayland shared memory (`wl_shm`)

**Status:** implemented in `Aurea-Platform/aurea-wayland/src/shm/`, 27 December 2026. Unit-tested (28 tests in the crate); the request handlers in `dispatch.rs` are compiled but have not been driven by a real client yet.

`wl_shm` is how a client gives the compositor pixels without a GPU: it sends a file descriptor, the compositor cuts `wl_buffer`s out of it, and a surface commit attaches one. Until this module existed no client could create a `wl_buffer`, so no surface could carry content.

## Files, one responsibility each

| File | Responsibility |
| --- | --- |
| `limits.rs` | Hard bounds: pool 512 MiB, 1 GiB and 64 pools per client, 1024 buffers per pool, 16384 px per side |
| `format.rs` | Accepted formats: `Argb8888` and `Xrgb8888` (the two every client must support) |
| `geometry.rs` | Validates a buffer rectangle against its pool with checked arithmetic |
| `storage.rs` | Reads the pool file; never maps it |
| `accounting.rs` | Per-client memory and pool budgets, returned automatically when a reservation drops |
| `pool.rs` | One pool, shared by its buffers; grows, never shrinks |
| `buffer.rs` | One `wl_buffer`: its slot in the pool, geometry and format |
| `pixels.rs` | The frame copied out for the renderer, and read failures |
| `manager.rs` | Global publication and client reconciliation |
| `dispatch.rs` | `wl_shm`, `wl_shm_pool` and `wl_buffer` requests |

## Decisions

- **No `mmap`.** A client that truncates its file after sharing it makes a mapped read raise `SIGBUS`, which kills the compositor unless a signal handler repairs it. Reading with `pread` turns the same attack into a short read, reported as `ShmReadError::Truncated`, and the module needs no `unsafe`. The price is one copy per read. If the renderer later needs zero-copy access, add a guarded mapping behind the same `ShmBufferObjectData::read_pixels` interface.
- **Budgets follow ownership.** A reservation is held by the pool and released when the last buffer and the pool object are gone, so a disconnect needs no special bookkeeping; `reconcile_client` only drops an idle entry.
- **Refusals still create objects.** Wayland requires every `new_id` to be initialized, so a refused pool or buffer is created empty and the client receives the protocol error. Requests on it do nothing.
- **Errors.** Bad size, descriptor or rectangle post `wl_shm` errors (`invalid_fd`, `invalid_stride`, `invalid_format`). Exceeding a budget ends the connection with `wl_display.error.no_memory`, through `display_error.rs`.

## Using it from the renderer

A surface commit retains the attached `WlBuffer`. The renderer calls `aurea_wayland::shm_buffer(&buffer)` to get its `ShmBufferObjectData`, then `info()` for the size and `read_pixels()` for a copy. A `Truncated` error means the client broke its own pool: report it as a client fault, do not draw stale content. Releasing the buffer back to the client (`wl_buffer.release`) remains with the presentation owner, as in `AUREA-WAYLAND-SURFACE-LIFECYCLE-AND-BUFFER-OWNERSHIP.md`.

## Not done

`wl_output`, DMA-BUF (`linux-dmabuf`), `wl_shm` version 2, further formats and a protocol-level test with a real client.

Along the way three compile errors that were already in the tree were fixed: `display_error.rs` replaces three uses of `wl_display::Error` (which `wayland-server` does not generate), `SurfaceCommitSnapshot::frame_callbacks()` was added, and `WaylandEventSources::register` now requires `WaylandClientLifecycle` on its state type, as `WaylandServer::dispatch_clients` already did.
