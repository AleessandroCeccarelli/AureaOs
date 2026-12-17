// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS
// Copyright (C) 2026 Alessandro Ceccarelli

//! protocol resources operations for AureaCompositor.

use super::*;

impl AureaCompositor {
    pub(crate) fn authorize_trusted_input_method_client(&self, client_id: ClientId) {
        *self
            .trusted_input_method_client
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(client_id);
    }

    /// Returns the shared session clipboard provider, when supplied by the Shell.
    pub(crate) fn clipboard_provider(
        &self,
    ) -> Option<Arc<dyn aurea_desktop_api::clipboard::ClipboardProvider>> {
        self.clipboard_provider.as_ref().map(Arc::clone)
    }

    /// Maps a Wayland client identity to a provider-issued clipboard capability.
    pub(crate) fn clipboard_client_id(
        &mut self,
        client_id: ClientId,
    ) -> Option<aurea_desktop_api::clipboard::ClipboardClientId> {
        // The Shell input-method client is inserted through a private
        // socketpair. Peer credentials on that transport identify the
        // socketpair creator, not an independently launched application.
        // It is a trusted compositor-internal client, never a Clipboard app.
        if self
            .trusted_input_method_client
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            == Some(&client_id)
        {
            return None;
        }
        if let Some(id) = self.clipboard_clients.get(&client_id) {
            return Some(*id);
        }
        let provider = self.clipboard_provider.as_ref()?;
        let id = provider.register_client().ok()?;
        self.clipboard_clients.insert(client_id, id);
        Some(id)
    }

    /// Explicitly revokes a disconnected Wayland client's clipboard capability.
    pub(crate) fn unregister_clipboard_client(&mut self, client: ClientId) {
        if let Some(id) = self.clipboard_clients.remove(&client)
            && let Some(provider) = self.clipboard_provider.as_ref()
        {
            provider.unregister_client(id);
        }
    }

    /// Returns Smithay's Wayland data-device protocol state.
    pub(crate) fn wayland_data_device_state(
        &self,
    ) -> &smithay::wayland::selection::data_device::DataDeviceState {
        &self.data_device_state
    }

    /// Returns the Smithay shared-memory protocol state.
    pub(crate) fn wayland_shm_state(&self) -> &ShmState {
        &self.shm_state
    }

    /// Returns Smithay's linux-dmabuf protocol delegate state.
    #[cfg(feature = "drm")]
    pub(crate) fn wayland_dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.dmabuf_state
    }

    /// Updates per-surface DMA-BUF ownership without prematurely releasing a buffer
    /// that is still attached to another Wayland surface.
    #[cfg(feature = "drm")]
    pub(crate) fn update_dmabuf_buffer_lifecycle(&mut self, root: &WlSurface) {
        crate::render::surface_tree::update_surface_tree_dmabuf_buffer_lifecycle(
            root,
            &mut self.dmabuf_buffer_uses,
        );
    }

    /// Forgets registry ownership after the client destroys its wl_buffer resource.
    #[cfg(feature = "drm")]
    pub(crate) fn dmabuf_buffer_destroyed(
        &mut self,
        buffer: &smithay::reexports::wayland_server::protocol::wl_buffer::WlBuffer,
    ) {
        self.dmabuf_buffer_uses.buffer_destroyed(buffer);
    }

    /// Returns the last published feedback main-device identity, retained across VT pause.
    #[cfg(feature = "drm")]
    pub(crate) fn dmabuf_main_device(&self) -> Option<libc::dev_t> {
        self.dmabuf_main_device
    }

    /// Clears active DMA-BUF import targets while retaining the published protocol identity.
    #[cfg(feature = "drm")]
    pub(crate) fn clear_dmabuf_formats(&mut self) {
        self.dmabuf_formats = smithay::backend::allocator::format::FormatSet::default();
    }

    /// Checks the exact FourCC/modifier pair against active GLES import support.
    #[cfg(feature = "drm")]
    pub(crate) fn supports_dmabuf_format(
        &self,
        format: smithay::backend::allocator::Format,
    ) -> bool {
        self.dmabuf_formats.contains(&format)
    }

    /// Publishes linux-dmabuf feedback derived from active GLES renderers.
    #[cfg(feature = "drm")]
    pub(crate) fn initialize_dmabuf_global(
        &mut self,
        display: &DisplayHandle,
        formats: smithay::backend::allocator::format::FormatSet,
        feedback: DmabufFeedback,
        main_device: libc::dev_t,
    ) -> bool {
        self.dmabuf_formats = formats;
        self.dmabuf_main_device = Some(main_device);
        if let Some(global) = self.dmabuf_global.as_ref() {
            self.dmabuf_state.set_default_feedback(global, &feedback);
            return true;
        }
        self.dmabuf_global = Some(
            self.dmabuf_state
                .create_global_with_default_feedback::<Self>(display, &feedback),
        );
        true
    }
}
