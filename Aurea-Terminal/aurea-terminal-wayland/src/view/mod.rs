// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Aurea Terminal view controller
// Copyright (C) 2026 Alessandro Ceccarelli

//! Display-independent controller for one terminal window.
//!
//! The Wayland host only forwards events here and presents the returned
//! pixels. Files: `geometry` (surface to grid), `painter` (frame rendering),
//! `drag` (selection state), `keys`, `pointer` and `commands` (behavior).

mod appearance;
mod commands;
mod context_menu;
mod copy_chord;
mod cursor;
mod drag;
mod dropdown_input;
mod frontend_actions;
mod geometry;
mod keys;
mod link_hover;
mod notifications;
mod overlay_input;
mod painter;
mod password;
mod pointer;
mod preference_changes;
mod prompt_jump;
mod scrollbar;
mod tabs;
mod window_frame;

use aurea_terminal_app::AureaTerminalApplication;
use aurea_terminal_core::{KeyModifiers, TerminalSize};
use aurea_terminal_runtime::TerminalSessionId;

use crate::RenderViewport;
use crate::chrome::{CaptionButton, FrameState, ResizeEdge, TabSpec};
use crate::dropdown::DropdownState;
use crate::font_backend::FontBackendError;
use crate::input::{ClickTracker, WheelAccumulator};
use crate::overlay::Overlay;
use drag::SelectionDrag;
use geometry::{content_area, geometry_for};
use painter::Painter;

pub use geometry::points_to_pixels;
pub use window_frame::PointerCursor;

/// What the window host must do after an event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostRequest {
    None,
    ToggleFullscreen,
    Close,
    /// Open another Terminal window.
    NewWindow,
    Minimize,
    ToggleMaximize,
    /// Start an interactive move (the window is dragged by empty chrome).
    Move,
    /// Start an interactive resize from a border or corner.
    Resize(ResizeEdge),
    /// The user clicked a notification: take focus with the token the view holds.
    Activate,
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

pub struct TerminalView {
    app: AureaTerminalApplication,
    painter: Painter,
    /// Surface size in logical pixels; frames are `scale` times larger.
    width: u32,
    height: u32,
    scale: u32,
    columns: u16,
    rows: u16,
    drag: SelectionDrag,
    clicks: ClickTracker,
    /// Double click on a tab renames it.
    tab_clicks: ClickTracker,
    wheel: WheelAccumulator,
    modifiers: KeyModifiers,
    pointer: (f64, f64),
    dirty: bool,
    status: Option<String>,
    wayland_paste_target: Option<TerminalSessionId>,
    wayland_paste_requested: bool,
    wayland_copy_payload: Option<String>,
    overlay: Overlay,
    dropdown: Option<DropdownState>,
    pending_request: HostRequest,
    read_only: bool,
    last_find: (String, aurea_terminal_screen::SearchOptions),
    /// Names the user gave to tabs; they win over the title the program sets.
    custom_titles: std::collections::HashMap<TerminalSessionId, String>,
    frame: FrameState,
    caption_hover: Option<CaptionButton>,
    caption_pressed: Option<CaptionButton>,
    password_dots: usize,
    focused: bool,
    notifier: Option<std::sync::Arc<dyn aurea_desktop_api::notifications::NotificationProvider>>,
    long_commands: crate::notify::LongCommandTracker<TerminalSessionId>,
    /// The service's answers about the notifications Terminal published.
    notification_events:
        Option<std::sync::mpsc::Receiver<aurea_notification_client::NotificationEvent>>,
    notification_links: crate::notify::NotificationLinks<TerminalSessionId>,
    activation_token: Option<String>,
    cursor_epoch: std::time::Instant,
    cursor_shown: bool,
    appearance: Option<appearance::AppearanceFeed>,
    typography: Option<appearance::TypographyFeed>,
    persisted_preferences: aurea_terminal_runtime::TerminalPreferences,
}

impl TerminalView {
    /// Start the first shell sized to a `width` x `height` pixel surface.
    pub fn new(width: u32, height: u32) -> Result<Self, ViewError> {
        Self::with_preferences(
            width,
            height,
            aurea_terminal_runtime::TerminalPreferences::default(),
        )
    }

    /// Like [`Self::new`], starting from the user's saved preferences.
    pub fn with_preferences(
        width: u32,
        height: u32,
        initial: aurea_terminal_runtime::TerminalPreferences,
    ) -> Result<Self, ViewError> {
        let mut painter = Painter::new(initial.font_size_points()).map_err(ViewError::Font)?;
        painter.set_color_scheme(initial.color_scheme());
        let (grid_width, grid_height) = content_area(width, height, painter.strip_height_px(), 1);
        let geometry = geometry_for(grid_width, grid_height, painter.metrics())
            .map_err(ViewError::Geometry)?;
        let size: TerminalSize = geometry.terminal_size();
        let mut app = AureaTerminalApplication::with_preferences(size, initial.clone());
        app.start().map_err(ViewError::Application)?;
        Ok(Self {
            app,
            painter,
            width,
            height,
            scale: 1,
            columns: size.columns(),
            rows: size.rows(),
            drag: SelectionDrag::default(),
            clicks: ClickTracker::default(),
            tab_clicks: ClickTracker::default(),
            wheel: WheelAccumulator::default(),
            modifiers: KeyModifiers::default(),
            pointer: (0.0, 0.0),
            dirty: true,
            status: None,
            wayland_paste_target: None,
            wayland_paste_requested: false,
            wayland_copy_payload: None,
            overlay: Overlay::None,
            dropdown: None,
            pending_request: HostRequest::None,
            read_only: false,
            last_find: (
                String::new(),
                aurea_terminal_screen::SearchOptions::default(),
            ),
            custom_titles: std::collections::HashMap::new(),
            frame: FrameState::default(),
            caption_hover: None,
            caption_pressed: None,
            password_dots: 0,
            focused: true,
            notifier: None,
            long_commands: crate::notify::LongCommandTracker::default(),
            notification_events: None,
            notification_links: crate::notify::NotificationLinks::default(),
            activation_token: None,
            cursor_epoch: std::time::Instant::now(),
            cursor_shown: true,
            appearance: None,
            typography: None,
            persisted_preferences: initial,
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

    /// Integer output scale of the surface (HiDPI); re-measures fonts and the grid.
    pub fn set_scale(&mut self, scale: u32) {
        let scale = scale.max(1);
        if scale == self.scale {
            return;
        }
        self.scale = scale;
        if let Err(error) = self.painter.set_scale(scale) {
            self.status = Some(format!("font: {error}"));
        }
        self.apply_geometry();
    }

    pub fn scale(&self) -> u32 {
        self.scale
    }

    /// Frame size in device pixels.
    pub fn pixel_size(&self) -> (u32, u32) {
        (self.width * self.scale, self.height * self.scale)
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
        let (grid_width, grid_height) = content_area(
            self.width * self.scale,
            self.height * self.scale,
            self.painter.strip_height_px(),
            self.scale,
        );
        match geometry_for(grid_width, grid_height, self.painter.metrics()) {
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
        self.poll_appearance();
        self.tick_cursor_blink();
        let mut exited = Vec::new();
        for (id, result) in self.app.poll(64) {
            match result {
                Ok(update) => {
                    self.dirty |= update.screen_changed;
                    self.track_shell_events(id, &update.shell_events);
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
        self.poll_notification_events();
        for id in exited {
            self.long_commands.forget(id);
            self.notification_links.forget_tab(id);
            let _ = self.app.close_tab(id);
            self.dirty = true;
        }
        if self.pending_request != HostRequest::None {
            std::mem::replace(&mut self.pending_request, HostRequest::None)
        } else if self.app.tab_snapshots().is_empty() {
            HostRequest::Close
        } else {
            HostRequest::None
        }
    }

    /// Render the current frame as ARGB8888 bytes.
    pub fn paint(&mut self) -> Option<Vec<u8>> {
        self.prune_custom_titles();
        let snapshot = self.app.active_render_snapshot()?;
        let viewport = self.render_viewport(snapshot.total_rows());
        let selection = self
            .app
            .active_session_id()
            .and_then(|id| self.app.selection(id));
        let (matches, current) = self.search_highlights();
        self.painter.set_search(matches, current);
        let result = self.painter.paint(
            &snapshot,
            viewport,
            selection,
            &self.tab_specs(),
            self.width * self.scale,
            self.height * self.scale,
        );
        match result {
            Ok(mut bytes) => {
                self.painter
                    .paint_overlay(&mut bytes, self.pixel_size(), &self.overlay);
                let accent = self.painter.palette().accent;
                self.paint_link_underline(&mut bytes, accent);
                let cursor = snapshot.cursor();
                if let Some(row) = snapshot
                    .cursor_history_row()
                    .checked_sub(viewport.first_row)
                {
                    // Same light foreground as terminal text: the chrome text color
                    // is dark in the light theme and vanishes on the dark canvas.
                    let mark = self.painter.palette().terminal_foreground;
                    self.paint_password_dots(&mut bytes, (cursor.column, row), mark);
                    if cursor.visible {
                        let typed = if self.password_prompt_active() {
                            self.password_dots
                        } else {
                            0
                        };
                        let column = (cursor.column + typed).min(usize::from(self.columns) - 1);
                        let color = self.painter.palette().terminal_cursor;
                        self.paint_cursor(&mut bytes, (column, row), color);
                    }
                }
                if let (Some((layout, entries)), Some(state)) =
                    (self.dropdown_layout(), self.dropdown)
                {
                    self.painter.paint_dropdown(
                        &mut bytes,
                        self.width * self.scale,
                        &layout,
                        &entries,
                        state.hovered,
                    );
                }
                self.paint_read_only_mark(&mut bytes);
                self.paint_window_frame(&mut bytes);
                Some(bytes)
            }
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
                title: self
                    .custom_titles
                    .get(&tab.id)
                    .cloned()
                    .or(tab.title)
                    .filter(|title| !title.is_empty())
                    .unwrap_or_else(|| {
                        format!(
                            "{} {}",
                            crate::labels::text(
                                aurea_human_interfaces::localization::TerminalText::TerminalName
                            ),
                            index + 1
                        )
                    }),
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
        match self.app.paste_text(target, &text) {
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
        self.focused = focused;
        self.restart_cursor_blink();
        if !focused {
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
