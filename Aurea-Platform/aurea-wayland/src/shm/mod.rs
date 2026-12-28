// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! wl_shm: client-provided shared-memory pools and the buffers cut from them.
//!
//! Each file owns one responsibility:
//!
//! - `limits`: hard bounds on pools, buffers and per-client memory
//! - `format`: the pixel formats AureaOS accepts
//! - `geometry`: validation of a buffer's rectangle inside its pool
//! - `storage`: reading the pool's file without mapping it
//! - `accounting`: per-client memory and pool budgets
//! - `pool`: one pool, shared by the buffers cut from it
//! - `buffer`: one `wl_buffer` backed by a pool region
//! - `pixels`: a copied frame handed to the renderer
//! - `manager`: global publication and client reconciliation
//! - `dispatch`: the protocol requests
//!
//! The pool file is never mapped. A client that truncates its file after
//! sharing it can make a mapped read raise SIGBUS and kill the compositor;
//! `pread` just returns a short read, which is reported as an error instead.

mod accounting;
mod buffer;
mod dispatch;
mod format;
mod geometry;
mod limits;
mod manager;
mod pixels;
mod pool;
mod storage;

pub use buffer::{ShmBufferInfo, ShmBufferObjectData};
pub use format::ShmFormat;
pub use geometry::{GeometryError, ShmBufferGeometry};
pub use limits::{
    MAX_SHM_BUFFER_DIMENSION, MAX_SHM_BUFFERS_PER_POOL, MAX_SHM_BYTES_PER_CLIENT,
    MAX_SHM_POOL_BYTES, MAX_SHM_POOLS_PER_CLIENT,
};
pub use pixels::{ShmPixels, ShmReadError};
pub use pool::ShmPoolObjectData;

pub(crate) use manager::ShmManager;

#[cfg(test)]
#[path = "../../tests/unit/shm_support.rs"]
pub(crate) mod test_support;

use wayland_server::{Resource, protocol::wl_buffer::WlBuffer};

/// The shared-memory description of `buffer`, if it came from wl_shm.
/// Surface commits retain the `WlBuffer`; the renderer calls this to read it.
pub fn shm_buffer(buffer: &WlBuffer) -> Option<&ShmBufferObjectData> {
    buffer.data::<ShmBufferObjectData>()
}

/// Highest wl_shm version implemented. Version 1 publishes the formats.
pub const AUREA_WL_SHM_VERSION: u32 = 1;
