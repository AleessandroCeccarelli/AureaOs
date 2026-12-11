// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Explicit cache retention and teardown for renderer-owned artwork.

use super::GlesDesktopArtworkCache;

impl GlesDesktopArtworkCache {
    /// Retains only the supplied keys for one dynamic artwork family.
    ///
    /// This keeps frequently refreshed previews from consuming the bounded
    /// renderer cache with obsolete buffer revisions.
    pub(crate) fn retain_asset_keys(
        &mut self,
        asset_id: &'static str,
        retained: &[crate::desktop::DesktopIconTextureKey],
    ) {
        self.textures
            .retain(|key, _| key.asset_id != asset_id || retained.contains(key));
    }

    /// Releases every artwork texture owned by this renderer-local cache.
    pub fn clear(&mut self) {
        self.textures.clear();
    }

    /// Returns the number of retained artwork variants.
    pub fn len(&self) -> usize {
        self.textures.len()
    }

    /// Returns whether no artwork textures are retained.
    pub fn is_empty(&self) -> bool {
        self.textures.is_empty()
    }
}
