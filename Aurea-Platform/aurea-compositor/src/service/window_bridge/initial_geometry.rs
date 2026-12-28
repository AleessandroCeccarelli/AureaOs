// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Native compositor
// Copyright (C) 2026 Alessandro Ceccarelli

//! Where a window starts.

use aurea_windowing::WindowGeometry;

/// Every window is registered with this rectangle. It is a placeholder: the
/// placement policy (cascading, centering, remembered positions) and the
/// configure round trip with the client replace it once they exist.
pub fn initial_geometry() -> WindowGeometry {
    WindowGeometry::new(0, 0, 800, 600)
}
