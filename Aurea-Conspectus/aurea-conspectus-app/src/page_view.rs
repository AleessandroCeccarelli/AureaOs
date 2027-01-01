// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::collections::HashSet;

use aurea_conspectus_core::{PageSize, RasterPage, Rotation, ViewState, Viewport, ZoomMode};
use aurea_conspectus_viewer::{CacheKey, Colors, PageCache, PageLayout, Scroll, compose};

/// Space between pages and around them, in logical pixels.
const GAP: f32 = 12.0;
const MARGIN: f32 = 16.0;
/// Drawn pages kept in memory.
const CACHE_BYTES: usize = 256 * 1024 * 1024;
/// Pages drawn ahead of and behind the ones in view.
const PREFETCH: usize = 1;
/// The page "being read" is the one at this fraction of the window height.
const READING_LINE: f32 = 0.35;

/// A document shown as one column of pages that scrolls continuously. Pure
/// state: it knows nothing about windows or threads. It says which pictures
/// it wants ([`PageView::wanted`]), takes them when they are drawn
/// ([`PageView::accept`]) and composes the frame it has.
pub struct PageView {
    sizes: Vec<PageSize>,
    /// The page the zoom modes are measured on: the widest one, so the
    /// scale does not change while scrolling between pages of other sizes.
    reference: PageSize,
    view: ViewState,
    scroll: Scroll,
    layout: PageLayout,
    cache: PageCache,
    requested: HashSet<CacheKey>,
    generation: u64,
    width: u32,
    height: u32,
    device_scale: u32,
    /// The window has told its size at least once; before that the layout
    /// is a placeholder and there is no place to keep.
    sized: bool,
    dirty: bool,
}

impl PageView {
    /// A view of pages of these sizes (1/96 inch pixels); fits the width.
    pub fn new(sizes: Vec<PageSize>) -> Self {
        let reference = sizes
            .iter()
            .copied()
            .max_by(|a, b| a.width.total_cmp(&b.width))
            .unwrap_or(PageSize {
                width: 816.0,
                height: 1056.0,
            });
        let mut view = ViewState::new(sizes.len());
        view.set_zoom(ZoomMode::FitWidth);
        let mut page_view = Self {
            layout: PageLayout::new(&[], Rotation::None, 1.0, 1.0, 0.0, 0.0),
            sizes,
            reference,
            view,
            scroll: Scroll::default(),
            cache: PageCache::new(CACHE_BYTES),
            requested: HashSet::new(),
            generation: 0,
            width: 1,
            height: 1,
            device_scale: 1,
            sized: false,
            dirty: true,
        };
        page_view.rebuild(0.0);
        page_view
    }

    pub fn page_count(&self) -> usize {
        self.sizes.len()
    }

    /// The page being read, 0-based.
    pub fn current_page(&self) -> usize {
        self.view.current_page()
    }

    pub fn zoom(&self) -> ZoomMode {
        self.view.zoom()
    }

    pub fn rotation(&self) -> Rotation {
        self.view.rotation()
    }

    /// Device pixels per page pixel right now.
    pub fn render_scale(&self) -> f32 {
        self.logical_scale() * self.device_scale as f32
    }

    fn logical_scale(&self) -> f32 {
        self.view.scale(self.reference, self.logical_viewport())
    }

    fn logical_viewport(&self) -> Viewport {
        let scale = self.device_scale as f32;
        Viewport {
            width: (self.width as f32 / scale - 2.0 * MARGIN).max(1.0),
            height: (self.height as f32 / scale - 2.0 * MARGIN).max(1.0),
        }
    }

    /// The area the pages are shown in, in device pixels.
    pub fn resize(&mut self, width: u32, height: u32, device_scale: u32) {
        let (width, height, device_scale) = (width.max(1), height.max(1), device_scale.max(1));
        if self.sized
            && (width, height, device_scale) == (self.width, self.height, self.device_scale)
        {
            return;
        }
        self.width = width;
        self.height = height;
        self.device_scale = device_scale;
        let first = !self.sized;
        self.sized = true;
        self.rebuild(if first { 0.0 } else { height as f32 / 2.0 });
    }

    /// Lays the pages out again at the current zoom, keeping what is at
    /// row `focus_y` of the window where it is.
    fn rebuild(&mut self, focus_y: f32) {
        let scale = self.render_scale();
        let device = self.device_scale as f32;
        let layout = PageLayout::new(
            &self.sizes,
            self.view.rotation(),
            scale,
            self.width as f32,
            GAP * device,
            MARGIN * device,
        );
        let viewport = (self.width as f32, self.height as f32);
        self.scroll = if self.sized
            && self.layout.page_count() == layout.page_count()
            && layout.page_count() > 0
        {
            self.scroll
                .after_zoom(&self.layout, &layout, focus_y, viewport)
        } else {
            self.scroll.clamped(layout.content_size(), viewport)
        };
        self.layout = layout;
        self.generation += 1;
        self.requested.clear();
        self.update_current_page();
        self.dirty = true;
    }

    fn update_current_page(&mut self) {
        let row = self.scroll.y + self.height as f32 * READING_LINE;
        self.view.go_to(self.layout.page_at(row));
    }

    pub fn set_zoom(&mut self, zoom: ZoomMode, focus_y: f32) {
        self.view.set_zoom(zoom);
        self.rebuild(focus_y);
    }

    pub fn zoom_in(&mut self, focus_y: f32) {
        self.view.zoom_in(self.reference, self.logical_viewport());
        self.rebuild(focus_y);
    }

    pub fn zoom_out(&mut self, focus_y: f32) {
        self.view.zoom_out(self.reference, self.logical_viewport());
        self.rebuild(focus_y);
    }

    pub fn rotate(&mut self, clockwise: bool) {
        if clockwise {
            self.view.rotate_clockwise();
        } else {
            self.view.rotate_counter_clockwise();
        }
        self.rebuild(self.height as f32 / 2.0);
    }

    /// Scrolls by device pixels.
    pub fn scroll_by(&mut self, dx: f32, dy: f32) {
        let before = self.scroll;
        self.scroll = self.scroll.by(
            dx,
            dy,
            self.layout.content_size(),
            (self.width as f32, self.height as f32),
        );
        if self.scroll != before {
            self.update_current_page();
            self.dirty = true;
        }
    }

    /// Scrolls by a fraction of the window height (1.0 is a screenful).
    pub fn scroll_screens(&mut self, screens: f32) {
        self.scroll_by(0.0, self.height as f32 * screens);
    }

    pub fn scroll_to_top(&mut self) {
        self.scroll_by(0.0, -self.scroll.y);
    }

    pub fn scroll_to_bottom(&mut self) {
        let end = self.layout.content_size().1;
        self.scroll_by(0.0, end);
    }

    /// Brings the top of `page` to the top of the window; `false` when there
    /// is no such page.
    pub fn go_to_page(&mut self, page: usize) -> bool {
        if page >= self.sizes.len() {
            return false;
        }
        self.scroll = self.scroll.to_page(
            &self.layout,
            page,
            MARGIN * self.device_scale as f32,
            (self.width as f32, self.height as f32),
        );
        self.view.go_to(page);
        self.dirty = true;
        true
    }

    pub fn next_page(&mut self) -> bool {
        self.go_to_page(self.current_page() + 1)
    }

    pub fn previous_page(&mut self) -> bool {
        // Half way down a page, "previous" first returns to its top.
        let top = self
            .layout
            .rect(self.current_page())
            .map_or(0.0, |rect| rect.y);
        if self.scroll.y > top + 1.0 {
            return self.go_to_page(self.current_page());
        }
        self.current_page() > 0 && self.go_to_page(self.current_page() - 1)
    }

    /// The pictures to have drawn now, nearest to the middle of the window
    /// first, and the generation they belong to. A picture is named once;
    /// after a zoom, rotation or resize the generation changes and what is
    /// still needed is named again.
    pub fn wanted(&mut self) -> (u64, Vec<CacheKey>) {
        let visible = self
            .layout
            .visible(self.scroll.y, self.scroll.y + self.height as f32);
        for page in visible.clone() {
            self.cache.mark_used(page);
        }
        let first = visible.start.saturating_sub(PREFETCH);
        let last = (visible.end + PREFETCH).min(self.sizes.len());
        let middle = self.scroll.y + self.height as f32 / 2.0;
        let mut pages: Vec<usize> = (first..last).collect();
        pages.sort_by(|a, b| {
            let distance = |page: &usize| {
                self.layout.rect(*page).map_or(f32::MAX, |rect| {
                    ((rect.y + rect.height / 2.0) - middle).abs()
                })
            };
            distance(a).total_cmp(&distance(b))
        });
        let scale = self.render_scale();
        let rotation = self.view.rotation();
        let mut keys = Vec::new();
        for page in pages {
            let key = CacheKey::new(page, scale, rotation);
            if !self.cache.contains(key) && self.requested.insert(key) {
                keys.push(key);
            }
        }
        (self.generation, keys)
    }

    /// A drawn page arrived; `None` is a page that could not be drawn (it
    /// stays blank and is not asked for again at this zoom).
    pub fn accept(&mut self, key: CacheKey, raster: Option<RasterPage>) {
        if let Some(raster) = raster {
            self.requested.remove(&key);
            self.cache.insert(key, raster);
            self.dirty = true;
        }
    }

    /// Whether something changed since the last call.
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// One frame of the viewport, premultiplied BGRA.
    pub fn compose(&self, colors: Colors) -> Vec<u8> {
        let scale = self.render_scale();
        let rotation = self.view.rotation();
        compose(
            self.width,
            self.height,
            self.scroll,
            &self.layout,
            colors,
            |page| self.cache.nearest_ref(page, rotation, scale),
        )
    }

    /// Where a page is in the stack (device pixels), for hit testing.
    pub fn page_rect(&self, page: usize) -> Option<aurea_conspectus_viewer::Rect> {
        self.layout.rect(page)
    }

    pub fn scroll_offset(&self) -> (f32, f32) {
        (self.scroll.x, self.scroll.y)
    }
}
