// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! Wayland shared-memory protocol integration.

#[cfg(feature = "drm")]
use smithay::{
    backend::allocator::dmabuf::Dmabuf,
    delegate_dmabuf,
    wayland::dmabuf::{DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier},
};
use smithay::{
    delegate_shm,
    reexports::wayland_server::protocol::wl_buffer::WlBuffer,
    wayland::{
        buffer::BufferHandler,
        shm::{ShmHandler, ShmState},
    },
};

use crate::AureaCompositor;

impl BufferHandler for AureaCompositor {
    fn buffer_destroyed(&mut self, _buffer: &WlBuffer) {
        // SHM snapshots own copied pixels. DMA-BUF surface ownership and
        // pending GPU/scanout work are tracked until the matching frame boundary.
        #[cfg(feature = "drm")]
        self.dmabuf_buffer_destroyed(_buffer);
    }
}

impl ShmHandler for AureaCompositor {
    fn shm_state(&self) -> &ShmState {
        self.wayland_shm_state()
    }
}

delegate_shm!(AureaCompositor);

#[cfg(feature = "drm")]
impl DmabufHandler for AureaCompositor {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        self.wayland_dmabuf_state()
    }

    fn dmabuf_imported(
        &mut self,
        _global: &DmabufGlobal,
        dmabuf: Dmabuf,
        notifier: ImportNotifier,
    ) {
        use smithay::backend::allocator::Buffer;

        // Check the advertised FourCC/modifier pair and the complete plane
        // metadata, then probe EGL with this exact allocation before accepting
        // the Wayland import. A format-list match alone is not an import test.
        if !self.supports_dmabuf_format(dmabuf.format())
            || crate::render::dmabuf_layout::DmabufImportLayout::from_dmabuf(&dmabuf).is_err()
            || !self.can_import_dmabuf(&dmabuf)
        {
            notifier.failed();
            return;
        }

        let _ = notifier.successful::<Self>();
    }
}

#[cfg(feature = "drm")]
delegate_dmabuf!(AureaCompositor);
