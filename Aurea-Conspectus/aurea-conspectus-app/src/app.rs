// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use std::{
    path::Path,
    sync::{Arc, mpsc::Receiver},
    time::{Duration, Instant},
};

use aurea_app_window::{
    App, ClickCount, ClickTracker, Context, Event, Frame, Modifiers, PaintInfo, PointerButton,
    PointerEvent, ScrollDelta, WindowConfig, WindowState, edge_at,
};
use aurea_desktop_api::appearance::{AppearanceSnapshot, ColorScheme};
use aurea_file_chooser_client::FileChooser;
use aurea_human_interfaces::localization::{ConspectusText, Locale};
use aurea_ui_paint::{Canvas, Rect};

use crate::{
    Command, Converter, PageView, RenderWorker,
    bar::{self, BAR_HEIGHT, BarContent, BarHit},
    card::{self, PasswordAction, PasswordCard},
    command_for,
    document::{self, Opened, Outcome},
    opening::{self, Answer, Asking},
    palette::Palette,
    print_card::{PrintAction, PrintCard},
    printing::Printing,
    text::{FontFeed, Typography},
};

/// Logical pixels one wheel detent scrolls.
const WHEEL_STEP: f32 = 60.0;
/// Width of the grab border when the window draws its own frame.
const RESIZE_BORDER: f64 = 5.0;
/// How long a passing message stays in the bar.
const NOTICE_TIME: Duration = Duration::from_secs(4);

struct Shown {
    name: String,
    printable: Option<Arc<Vec<u8>>>,
    view: PageView,
    worker: RenderWorker,
}

enum Content {
    Empty,
    Message { name: String, text: ConspectusText },
    Password { card: PasswordCard, bytes: Vec<u8> },
    Document(Box<Shown>),
}

/// The Conspectus window.
pub struct ConspectusApp {
    face: Typography,
    fonts: Option<Box<dyn FontFeed>>,
    converter: Converter,
    printing: Box<dyn Printing>,
    chooser: Option<Arc<dyn FileChooser>>,
    asking: Option<Asking>,
    dropping: bool,
    print: Option<PrintCard>,
    notice: Option<(ConspectusText, Instant)>,
    locale: Locale,
    palette: Palette,
    appearance: Option<Receiver<AppearanceSnapshot>>,
    content: Content,
    size: (u32, u32),
    scale: u32,
    state: WindowState,
    modifiers: Modifiers,
    pointer: Option<(f32, f32)>,
    hovered: Option<BarHit>,
    clicks: ClickTracker,
    shown_title: String,
    dirty: bool,
}

impl ConspectusApp {
    /// A window showing `file`, or the empty window when there is none.
    pub fn new(
        face: Typography,
        fonts: Option<Box<dyn FontFeed>>,
        converter: Converter,
        printing: Box<dyn Printing>,
        locale: Locale,
        appearance: Option<Receiver<AppearanceSnapshot>>,
        file: Option<&Path>,
    ) -> Self {
        let mut app = Self {
            face,
            fonts,
            converter,
            printing,
            chooser: None,
            asking: None,
            dropping: false,
            print: None,
            notice: None,
            locale,
            palette: Palette::for_scheme(ColorScheme::Light),
            appearance,
            content: Content::Empty,
            size: (960, 640),
            scale: 1,
            state: WindowState::default(),
            modifiers: Modifiers::default(),
            pointer: None,
            hovered: None,
            clicks: ClickTracker::default(),
            shown_title: String::new(),
            dirty: true,
        };
        app.drain_appearance();
        if let Some(path) = file {
            let outcome = document::open(path, &app.converter);
            app.apply(outcome);
        }
        app
    }

    /// Lets Ctrl+O ask the user for a file through `chooser`. Without one the
    /// window says opening is not available instead of showing a dead key.
    pub fn with_chooser(mut self, chooser: Arc<dyn FileChooser>) -> Self {
        self.chooser = Some(chooser);
        self
    }

    fn ask_for_file(&mut self) {
        if self.asking.is_some() {
            return;
        }
        match &self.chooser {
            Some(chooser) => {
                let request = opening::open_request(self.locale);
                self.asking = Some(Asking::start(chooser.clone(), request));
            }
            None => self.tell(ConspectusText::OpenUnavailable),
        }
    }

    fn tell(&mut self, text: ConspectusText) {
        self.notice = Some((text, Instant::now()));
        self.dirty = true;
    }

    /// Opens what was dropped on the window: the first file of the drag.
    fn open_dropped(&mut self, paths: Vec<std::path::PathBuf>) {
        if let Some(path) = paths.first() {
            self.print = None;
            let outcome = document::open(path, &self.converter);
            self.apply(outcome);
        }
    }

    fn poll_chooser(&mut self) {
        let Some(asking) = &self.asking else { return };
        match asking.poll() {
            Answer::Waiting => {}
            Answer::Cancelled => self.asking = None,
            Answer::Failed => {
                self.asking = None;
                self.tell(ConspectusText::OpenUnavailable);
            }
            Answer::Chosen(path) => {
                self.asking = None;
                self.print = None;
                let outcome = document::open(&path, &self.converter);
                self.apply(outcome);
            }
        }
    }

    fn title(&self) -> String {
        match &self.content {
            Content::Document(shown) => shown.name.clone(),
            Content::Message { name, .. } => name.clone(),
            Content::Password { card, .. } => card.name().to_owned(),
            Content::Empty => ConspectusText::AppName.resolve(self.locale).to_owned(),
        }
    }

    fn apply(&mut self, outcome: Outcome) {
        self.content = match outcome {
            Outcome::Opened(Opened {
                name,
                source,
                sizes,
                printable,
            }) => {
                let mut view = PageView::new(sizes);
                let (width, height) = self.content_device_size();
                view.resize(width, height, self.scale);
                Content::Document(Box::new(Shown {
                    name,
                    printable,
                    view,
                    worker: RenderWorker::spawn(source),
                }))
            }
            Outcome::NeedsPassword { name, bytes, wrong } => Content::Password {
                card: PasswordCard::new(name, wrong),
                bytes,
            },
            Outcome::Failed { name, text } => Content::Message { name, text },
        };
        self.dirty = true;
    }

    /// The area below the bar, in logical pixels.
    fn content_area(&self) -> Rect {
        Rect::new(
            0.0,
            BAR_HEIGHT,
            self.size.0 as f32,
            (self.size.1 as f32 - BAR_HEIGHT).max(1.0),
        )
    }

    fn content_device_size(&self) -> (u32, u32) {
        let area = self.content_area();
        (
            (area.width as u32 * self.scale).max(1),
            (area.height as u32 * self.scale).max(1),
        )
    }

    fn drain_appearance(&mut self) {
        let Some(receiver) = &self.appearance else {
            return;
        };
        let mut latest = None;
        while let Ok(snapshot) = receiver.try_recv() {
            latest = Some(snapshot);
        }
        if let Some(snapshot) = latest {
            let palette = Palette::for_appearance(&snapshot);
            if palette != self.palette {
                self.palette = palette;
                self.dirty = true;
            }
        }
    }

    fn run(&mut self, command: Command, context: &mut Context) {
        if command == Command::Close {
            context.close();
            return;
        }
        if command == Command::Open {
            self.ask_for_file();
            return;
        }
        let Content::Document(shown) = &mut self.content else {
            return;
        };
        let view = &mut shown.view;
        let middle = view_middle(self.size.1, self.scale);
        match command {
            Command::ScrollUp => view.scroll_by(0.0, -WHEEL_STEP * self.scale as f32 / 2.0),
            Command::ScrollDown => view.scroll_by(0.0, WHEEL_STEP * self.scale as f32 / 2.0),
            Command::PageUp => view.scroll_screens(-0.9),
            Command::PageDown => view.scroll_screens(0.9),
            Command::Top => view.scroll_to_top(),
            Command::Bottom => view.scroll_to_bottom(),
            Command::PreviousPage => {
                view.previous_page();
            }
            Command::NextPage => {
                view.next_page();
            }
            Command::ZoomIn => view.zoom_in(middle),
            Command::ZoomOut => view.zoom_out(middle),
            Command::FitWidth => view.set_zoom(aurea_conspectus_core::ZoomMode::FitWidth, middle),
            Command::FitPage => view.set_zoom(aurea_conspectus_core::ZoomMode::FitPage, middle),
            Command::ActualSize => {
                view.set_zoom(aurea_conspectus_core::ZoomMode::ActualSize, middle)
            }
            Command::RotateRight => view.rotate(true),
            Command::RotateLeft => view.rotate(false),
            Command::Print => {
                self.open_print();
                return;
            }
            Command::Open | Command::Close => {}
        }
        self.dirty = true;
    }

    fn open_print(&mut self) {
        let Content::Document(shown) = &self.content else {
            return;
        };
        if shown.printable.is_none() {
            self.notice = Some((ConspectusText::CannotPrintThis, Instant::now()));
        } else {
            self.print = Some(match self.printing.printers() {
                Ok(printers) => PrintCard::new(&printers, self.locale),
                Err(_) => PrintCard::offline(),
            });
        }
        self.dirty = true;
    }

    fn print_action(&mut self, action: PrintAction) {
        match action {
            PrintAction::Nothing => {}
            PrintAction::Changed => self.dirty = true,
            PrintAction::Cancel => {
                self.print = None;
                self.dirty = true;
            }
            PrintAction::Print => self.send_job(),
        }
    }

    fn send_job(&mut self) {
        let (Some(card), Content::Document(shown)) = (&mut self.print, &self.content) else {
            return;
        };
        let Some(pdf) = shown.printable.clone() else {
            return;
        };
        let pdf: &[u8] = &pdf;
        self.dirty = true;
        let request = match card.request(&shown.name, shown.view.page_count()) {
            Ok(request) => request,
            Err(text) => return card.show_error(text),
        };
        match self.printing.submit(&request, pdf) {
            Ok(_) => {
                self.print = None;
                self.notice = Some((ConspectusText::PrintSent, Instant::now()));
            }
            Err(aurea_print_client::PrintClientError::Unavailable(_)) => {
                card.show_error(ConspectusText::PrintUnavailable);
            }
            Err(_) => card.show_error(ConspectusText::PrintFailed),
        }
    }

    fn password_action(&mut self, action: PasswordAction, context: &mut Context) {
        match action {
            PasswordAction::Nothing => {}
            PasswordAction::Changed => self.dirty = true,
            PasswordAction::Cancel => context.close(),
            PasswordAction::Submit => {
                let Content::Password { card, bytes } = &mut self.content else {
                    return;
                };
                let mut typed = card.take_password();
                let name = card.name().to_owned();
                let bytes = std::mem::take(bytes);
                let outcome = document::open_with_password(name, bytes, &typed);
                typed.clear();
                self.apply(outcome);
            }
        }
    }

    fn pointer_button(&mut self, time_ms: u32, x: f32, y: f32, context: &mut Context) {
        let (width, height) = (self.size.0 as f64, self.size.1 as f64);
        let resizable =
            self.state.draws_own_frame() && !self.state.maximized && !self.state.fullscreen;
        if resizable
            && let Some(edge) = edge_at((x as f64, y as f64), (width, height), RESIZE_BORDER)
        {
            context.begin_resize(edge);
            return;
        }
        if let Some(hit) = bar::hit(x, y, self.size.0 as f32, self.state) {
            match hit {
                BarHit::Minimize => context.minimize(),
                BarHit::Maximize => context.toggle_maximize(),
                BarHit::Close => context.close(),
                BarHit::Drag => {
                    if self.clicks.press(time_ms, x as f64, y as f64) == ClickCount::Double {
                        context.toggle_maximize();
                    } else {
                        context.begin_move();
                    }
                }
            }
            return;
        }
        if self.print.is_some() {
            let area = self.content_area();
            let action = self
                .print
                .as_mut()
                .map_or(PrintAction::Nothing, |card| card.click(area, x, y));
            self.print_action(action);
            return;
        }
        if let Content::Password { card, .. } = &self.content {
            let action = card.click(self.content_area(), x, y);
            self.password_action(action, context);
        }
    }

    fn scroll(&mut self, delta: ScrollDelta) {
        if self.print.is_some() {
            return;
        }
        let Content::Document(shown) = &mut self.content else {
            return;
        };
        let logical = if delta.value120 != 0 {
            delta.value120 as f32 / 120.0 * WHEEL_STEP
        } else {
            delta.pixels as f32
        };
        if self.modifiers.control {
            let focus = self
                .pointer
                .map_or(view_middle(self.size.1, self.scale), |(_, y)| {
                    ((y - BAR_HEIGHT).max(0.0)) * self.scale as f32
                });
            if logical > 0.0 {
                shown.view.zoom_out(focus);
            } else if logical < 0.0 {
                shown.view.zoom_in(focus);
            }
        } else {
            shown.view.scroll_by(0.0, logical * self.scale as f32);
        }
        self.dirty = true;
    }
}

fn view_middle(height: u32, scale: u32) -> f32 {
    height as f32 * scale as f32 / 2.0
}

impl App for ConspectusApp {
    fn config(&self) -> WindowConfig {
        let mut config = WindowConfig::new("org.aureaos.Conspectus", self.title());
        config.size = (960, 720);
        config.min_size = (420, 320);
        config.tick = Some(Duration::from_millis(16));
        config
    }

    fn event(&mut self, event: Event, context: &mut Context) {
        match event {
            Event::Resized {
                width,
                height,
                scale,
                state,
            } => {
                self.size = (width, height);
                self.scale = scale.max(1);
                self.state = state;
                let (device_width, device_height) = self.content_device_size();
                if let Content::Document(shown) = &mut self.content {
                    shown.view.resize(device_width, device_height, self.scale);
                }
                self.dirty = true;
            }
            Event::Focus(_) => {}
            Event::Modifiers(modifiers) => self.modifiers = modifiers,
            Event::Key(key) => {
                if let Some(card) = &mut self.print {
                    let action = card.key(&key);
                    self.print_action(action);
                } else if let Content::Password { card, .. } = &mut self.content {
                    let action = card.key(&key);
                    self.password_action(action, context);
                } else if let Some(command) = command_for(&key) {
                    self.run(command, context);
                }
            }
            Event::Pointer(PointerEvent::Entered { x, y } | PointerEvent::Moved { x, y }) => {
                let (x, y) = (x as f32, y as f32);
                self.pointer = Some((x, y));
                let hovered = bar::hit(x, y, self.size.0 as f32, self.state)
                    .filter(|hit| *hit != BarHit::Drag);
                if hovered != self.hovered {
                    self.hovered = hovered;
                    self.dirty = true;
                }
            }
            Event::Pointer(PointerEvent::Left) => {
                self.pointer = None;
                if self.hovered.take().is_some() {
                    self.dirty = true;
                }
            }
            Event::Pointer(PointerEvent::Button {
                time_ms,
                button: PointerButton::Left,
                pressed: true,
                x,
                y,
            }) => self.pointer_button(time_ms, x as f32, y as f32, context),
            Event::Pointer(PointerEvent::Button { .. }) => {}
            Event::Scroll(delta) => self.scroll(delta),
            Event::DropHover(over) => {
                if self.dropping != over {
                    self.dropping = over;
                    self.dirty = true;
                }
            }
            Event::FilesDropped(paths) => {
                self.dropping = false;
                self.open_dropped(paths);
            }
        }
    }

    fn tick(&mut self, context: &mut Context) {
        self.drain_appearance();
        self.poll_chooser();
        if let Some(fonts) = &mut self.fonts
            && let Some(manager) = fonts.replacement()
            && let Ok(face) = Typography::new(manager)
        {
            self.face = face;
            self.dirty = true;
        }
        if let Content::Document(shown) = &mut self.content {
            for done in shown.worker.poll() {
                shown.view.accept(done.key, done.raster);
            }
            let (generation, wanted) = shown.view.wanted();
            if !wanted.is_empty() {
                shown.worker.request(generation, &wanted);
            }
        }
        if self
            .notice
            .is_some_and(|(_, since)| since.elapsed() >= NOTICE_TIME)
        {
            self.notice = None;
            self.dirty = true;
        }
        let title = self.title();
        if title != self.shown_title {
            context.set_title(title.clone());
            self.shown_title = title;
        }
    }

    fn needs_paint(&self) -> bool {
        self.dirty || matches!(&self.content, Content::Document(shown) if shown.view.is_dirty())
    }

    fn paint(&mut self, info: PaintInfo) -> Frame {
        self.dirty = false;
        let (device_width, device_height) = info.device_size();
        let scale = info.scale;
        let mut pixels = vec![0_u8; device_width as usize * device_height as usize * 4];
        let area = Rect::new(
            0.0,
            BAR_HEIGHT,
            info.width as f32,
            (info.height as f32 - BAR_HEIGHT).max(1.0),
        );
        let row_bytes = device_width as usize * 4;
        let top_rows = ((BAR_HEIGHT as u32 * scale) as usize).min(device_height as usize);

        if let Content::Document(shown) = &mut self.content {
            let _ = shown.view.take_dirty();
            let composed = shown.view.compose(self.palette.page_colors());
            let expected = row_bytes * (device_height as usize - top_rows);
            if composed.len() == expected {
                pixels[top_rows * row_bytes..].copy_from_slice(&composed);
            }
        }

        let Some(mut canvas) = Canvas::new(&mut pixels, device_width, device_height, scale) else {
            return blank(device_width, device_height);
        };
        if !matches!(self.content, Content::Document(_)) {
            canvas.set_clip(Some(area));
            canvas.fill_rect(area, self.palette.background);
            canvas.set_clip(None);
        }
        match &self.content {
            Content::Empty => card::paint_message(
                &mut canvas,
                &mut self.face,
                &self.palette,
                area,
                ConspectusText::OpenHint.resolve(self.locale),
                self.palette.subdued_text,
            ),
            Content::Message { text, .. } => card::paint_message(
                &mut canvas,
                &mut self.face,
                &self.palette,
                area,
                text.resolve(self.locale),
                self.palette.text,
            ),
            Content::Password { card, .. } => card.paint(
                &mut canvas,
                &mut self.face,
                &self.palette,
                self.locale,
                area,
            ),
            Content::Document(_) => {}
        }

        if let Some(card) = &self.print {
            card.paint(
                &mut canvas,
                &mut self.face,
                &self.palette,
                self.locale,
                area,
            );
        }

        if self.dropping {
            card::paint_drop_hint(
                &mut canvas,
                &mut self.face,
                &self.palette,
                area,
                ConspectusText::DropToOpen.resolve(self.locale),
            );
        }

        let title = self.title();
        let position = if let Some((text, _)) = self.notice {
            text.resolve(self.locale).to_owned()
        } else {
            match &self.content {
                Content::Document(shown) => ConspectusText::PageOf
                    .resolve(self.locale)
                    .replace("{page}", &(shown.view.current_page() + 1).to_string())
                    .replace("{count}", &shown.view.page_count().to_string()),
                _ => String::new(),
            }
        };
        bar::paint(
            &mut canvas,
            &mut self.face,
            &self.palette,
            &BarContent {
                title: &title,
                position: &position,
            },
            self.state,
            self.hovered,
        );
        Frame::new(device_width, device_height, pixels)
            .unwrap_or_else(|_| blank(device_width.max(1), device_height.max(1)))
    }
}

fn blank(width: u32, height: u32) -> Frame {
    Frame::solid(width.max(1), height.max(1), [0, 0, 0, 255])
        .expect("a frame of at least one pixel")
}
