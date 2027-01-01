// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Shared Font Services
// Copyright (C) 2026 Alessandro Ceccarelli

use std::sync::Arc;

use crate::{
    error::FontServiceResult,
    face::FontFaceInfo,
};

/// One validated face emitted by a platform font inventory adapter.
#[derive(Debug, Clone)]
pub struct FontSourceFace {
    pub info: FontFaceInfo,
    pub bytes: Arc<[u8]>,
    pub primary: bool,
}

/// Backend-neutral boundary implemented by bundled, system and user font sources.
///
/// Sources stream faces into the supplied visitor. They must not materialize an
/// unbounded inventory before the catalog can enforce its resource limits.
pub trait FontCatalogSource {
    fn enumerate_faces(
        &self,
        visit: &mut dyn FnMut(FontSourceFace) -> FontServiceResult<()>,
    ) -> FontServiceResult<usize>;
}
