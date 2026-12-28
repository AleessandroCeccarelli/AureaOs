// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Wayland Services
// Copyright (C) 2026 Alessandro Ceccarelli

//! Hard bounds applied to every client, independent of any preference.

/// Largest single pool.
pub const MAX_SHM_POOL_BYTES: u64 = 512 * 1024 * 1024;
/// Total pool memory one client may hold at once.
pub const MAX_SHM_BYTES_PER_CLIENT: u64 = 1024 * 1024 * 1024;
/// Pools one client may hold at once.
pub const MAX_SHM_POOLS_PER_CLIENT: usize = 64;
/// Buffers that may exist in one pool at once.
pub const MAX_SHM_BUFFERS_PER_POOL: usize = 1024;
/// Largest buffer width or height, in pixels (covers 8K with room to spare).
pub const MAX_SHM_BUFFER_DIMENSION: u32 = 16_384;
