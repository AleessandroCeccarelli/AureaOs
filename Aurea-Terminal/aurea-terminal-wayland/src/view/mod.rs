// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Display-independent controller for one terminal window.
//!
//! The Wayland host only forwards events here and presents the returned
//! pixels. Files: `geometry` (surface to grid), `painter` (frame rendering),
//! `drag` (selection state), `keys`, `pointer` and `commands` (behavior).

mod commands;
mod drag;
mod geometry;
mod keys;
mod painter;
mod pointer;
mod tabs;

use aurea_desktop_api::application::ApplicationContext;
use aurea_terminal_app::{AureaTerminalApplication, TerminalPastePayload, TerminalPasteWorker};
use aurea_terminal_core::{KeyModifiers, TerminalSize};
use aurea_terminal_runtime::TerminalSessionId;

use crate::RenderViewport;
use crate::chrome::TabSpec;
use crate::font_backend::FontBackendError;
use crate::input::{ClickTracker, WheelAccumulator};
use drag::SelectionDrag;
use geometry::geometry_for;
use painter::Painter;

pub use geometry::points_to_pixels;

/// What the window host must do after an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostRequest {
    None,
    ToggleFullscreen,
    Close,
}

/// Why the view could not start or resize.
#[derive(Debug)]
pub enum ViewError {
    Font(FontBackendError),
    Geometry(aurea_terminal_core::GeometryError),
    Application(aurea_terminal_app::TerminalApplicationError),
}

impl std::fmt::Display for ViewError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Font(error) => write!(formatter, "font: {error}"),
            Self::Geometry(error) => write!(formatter, "geometry: {error}"),
            Self::Application(error) => write!(formatter, "terminal: {error}"),
        }
    }
}

impl std::error::Error for ViewError {}

type PasteReceiver = TerminalPasteWorker;

pub struct TerminalView {
    app: AureaTerminalApplication,
    painter: Painter,
    width: u32,
    height: u32,
    columns: u16,
    rows: u16,
    drag: SelectionDrag,
    clicks: ClickTracker,
    wheel: WheelAccumulator,
    paste: Option<PasteReceiver>,
    modifiers: KeyModifiers,
    pointer: (f64, f64),
    dirty: bool,
    status: Option<String>,
    wayland_paste_target: Option<TerminalSessionId>,
    wayland_paste_requested: bool,
    wayland_copy_payload: Option<String>,
}

impl TerminalView {
    /// Start the first shell sized to a `width` x `height` pixel surface.
    pub fn new(width: u32, height: u32) -> Result<Self, ViewError> {
        Self::new_with_context(width, height, &ApplicationContext::default())
    }

    /// Start Terminal with the capabilities granted by the trusted application launcher.
    ///
    /// The view stores only the application-facing capability; it never creates
    /// a Clipboard provider, IPC listener or independent clipboard state.
    pub fn new_with_context(
        width: u32,
        height: u32,
        context: &ApplicationContext,
    ) -> Result<Self, ViewError> {
        let initial = aurea_terminal_runtime::TerminalPreferences::default();
        let painter = Painter::new(initial.font_size_points()).map_err(ViewError::Font)?;
        let geometry = geometry_for(
            width,
            height.saturating_sub(painter.strip_height()),
            painter.metrics(),
        )
        .map_err(ViewError::Geometry)?;
        let size: TerminalSize = geometry.terminal_size();
        let mut app = AureaTerminalApplication::from_application(size, context);
        app.start().map_err(ViewError::Application)?;
        Ok(Self {
            app,
            painter,
            width,
            height,
            columns: size.columns(),
            rows: size.rows(),
            drag: SelectionDrag::default(),
            clicks: ClickTracker::default(),
            wheel: WheelAccumulator::default(),
            paste: None,
            modifiers: KeyModifiers::default(),
            pointer: (0.0, 0.0),
            dirty: true,
            status: None,
            wayland_paste_target: None,
            wayland_paste_requested: false,
            wayland_copy_payload: None,
        })
    }

    /// Latest user-visible problem (clipboard unavailable, PTY error...).
    pub fn status(&self) -> Option<&str> {
        self.status.as_deref()
    }

    /// Whether anything changed since the last `take_dirty`.
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// Track a new surface size and resize the PTY to the matching grid.
    pub fn resize(&mut self, width: u32, height: u32) {
        if (width, height) == (self.width, self.height) {
            return;
        }
        self.width = width;
        self.height = height;
        self.apply_geometry();
    }

    fn apply_geometry(&mut self) {
        match geometry_for(
            self.width,
            self.height.saturating_sub(self.painter.strip_height()),
            self.painter.metrics(),
        ) {
            Ok(geometry) => {
                let size = geometry.terminal_size();
                self.columns = size.columns();
                self.rows = size.rows();
                for (_, result) in self.app.resize_to_geometry(geometry) {
                    if let Err(error) = result {
                        self.status = Some(format!("resize: {error}"));
                    }
                }
            }
            Err(error) => self.status = Some(format!("geometry: {error}")),
        }
        self.dirty = true;
    }

    /// Drain buffered PTY output and finished pastes. Returns `Close` when the
    /// last shell has exited.
    pub fn poll(&mut self) -> HostRequest {
        let mut exited = Vec::new();
        for (id, result) in self.app.poll(64) {
            match result {
                Ok(update) => {
                    self.dirty |= update.screen_changed;
                    if let Some(error) = update.errors.into_iter().next() {
                        self.status = Some(error);
                    }
                    if update.exit.is_some() || update.output_closed {
                        exited.push(id);
                    }
                }
                Err(error) => self.status = Some(format!("{error}")),
            }
        }
        for id in exited {
            let _ = self.app.close_tab(id);
            if self
                .paste
                .as_ref()
                .is_some_and(|paste| paste.target() == id)
            {
                // A paste belongs to the tab that requested it. Closing that
                // tab cancels the stream rather than keeping a worker alive or
                // allowing a later tab to inherit the pending operation.
                self.paste = None;
            }
            self.dirty = true;
        }
        self.poll_paste();
        if self.app.tab_snapshots().is_empty() {
            HostRequest::Close
        } else {
            HostRequest::None
        }
    }

    /// Render the current frame as ARGB8888 bytes.
    pub fn paint(&mut self) -> Option<Vec<u8>> {
        let snapshot = self.app.active_render_snapshot()?;
        let viewport = self.render_viewport(snapshot.total_rows());
        let selection = self
            .app
            .active_session_id()
            .and_then(|id| self.app.selection(id));
        match self.painter.paint(
            &snapshot,
            viewport,
            selection,
            &self.tab_specs(),
            self.width,
            self.height,
        ) {
            Ok(bytes) => Some(bytes),
            Err(error) => {
                self.status = Some(format!("render: {error:?}"));
                None
            }
        }
    }

    /// Tabs as the strip presents them.
    fn tab_specs(&self) -> Vec<TabSpec<TerminalSessionId>> {
        self.app
            .tab_snapshots()
            .into_iter()
            .enumerate()
            .map(|(index, tab)| TabSpec {
                id: tab.id,
                title: tab
                    .title
                    .filter(|title| !title.is_empty())
                    .unwrap_or_else(|| format!("Terminal {}", index + 1)),
                active: tab.is_active,
            })
            .collect()
    }

    fn render_viewport(&self, total_rows: usize) -> RenderViewport {
        let rows = usize::from(self.rows);
        let first_row = self
            .app
            .active_session_id()
            .and_then(|id| self.app.viewport(id))
            .map_or(total_rows.saturating_sub(rows), |viewport| {
                viewport.visible_range(total_rows, rows).start
            });
        RenderViewport {
            first_row,
            visible_rows: rows,
        }
    }

    /// First visible row in combined history coordinates.
    fn first_visible_row(&self) -> usize {
        self.app
            .active_total_rows()
            .map_or(0, |total| self.render_viewport(total).first_row)
    }

    /// Forward window focus to applications that asked for focus reports.
    /// Deliver text received from the standard Wayland selection to the active PTY.
    pub fn take_wayland_copy_payload(&mut self) -> Option<String> {
        self.wayland_copy_payload.take()
    }

    pub fn copy_selection_for_wayland(&mut self) {
        self.wayland_copy_payload = self.app.selected_text(true);
    }

    /// Pin a Wayland paste to the active terminal tab.
    ///
    /// Returns false when another Wayland paste is already pending or no
    /// terminal tab is available; callers can then report the rejected action.
    pub fn request_wayland_paste(&mut self) -> bool {
        if self.wayland_paste_target.is_some() {
            return false;
        }
        let Some(target) = self.app.active_session_id() else {
            return false;
        };
        self.wayland_paste_target = Some(target);
        self.wayland_paste_requested = true;
        true
    }

    pub fn cancel_wayland_paste_request(&mut self) {
        self.wayland_paste_target = None;
        self.wayland_paste_requested = false;
    }

    pub fn take_wayland_paste_request(&mut self) -> bool {
        std::mem::take(&mut self.wayland_paste_requested)
    }

    pub fn paste_external_text(&mut self, text: String) {
        let Some(target) = self.wayland_paste_target.take() else {
            return;
        };
        let payload = TerminalPastePayload { target, text };
        match self.app.deliver_paste(payload) {
            Ok(true) => self.status = None,
            Ok(false) => self.status = Some("paste: target terminal tab no longer exists".into()),
            Err(error) => self.status = Some(format!("paste: {error:?}")),
        }
        self.dirty = true;
    }

    pub fn set_external_clipboard_error(&mut self, error: String) {
        self.status = Some(error);
        self.dirty = true;
    }

    pub fn set_focus(&mut self, focused: bool) {
        if !focused {
            // A transfer belongs to the focused terminal view. Do not let a
            // late worker result survive a window focus transition.
            self.paste = None;
            self.cancel_wayland_paste_request();
        }
        if let Err(error) = self.app.send_focus(focused) {
            self.status = Some(format!("{error}"));
        }
    }
}

#[cfg(test)]
#[path = "../../tests/unit/view_tests.rs"]
mod tests;
