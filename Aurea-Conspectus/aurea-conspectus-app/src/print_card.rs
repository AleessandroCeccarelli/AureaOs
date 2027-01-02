// SPDX-License-Identifier: GPL-3.0-or-later
//
// AureaOS — Conspectus
// Copyright (C) 2026 Alessandro Ceccarelli

use aurea_app_window::{KeyEvent, Keysym};
use aurea_conspectus_core::{Orientation as CoreOrientation, PaperSize, PrintError, PrintSettings};
use aurea_human_interfaces::localization::{ConspectusText, Locale};
use aurea_print_client::{Connection, Orientation, PrintRequest, Printer, Scale, Sides};
use aurea_ui_paint::{Canvas, Radii, Rect};

use crate::{palette::Palette, text::Typography};

const CARD_WIDTH: f32 = 440.0;
const PADDING: f32 = 24.0;
const ROW_HEIGHT: f32 = 32.0;
const VISIBLE_ROWS: usize = 4;
const CONTROL_HEIGHT: f32 = 34.0;
const BUTTON_WIDTH: f32 = 96.0;
const LONGEST_RANGE: usize = 64;

/// Which control has the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Printers,
    Copies,
    Range,
    Paper,
    TwoSided,
    Landscape,
}

const ORDER: [Field; 6] = [
    Field::Printers,
    Field::Copies,
    Field::Range,
    Field::Paper,
    Field::TwoSided,
    Field::Landscape,
];

/// What a key or click did to the print card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrintAction {
    Nothing,
    /// Paint again.
    Changed,
    Print,
    Cancel,
}

/// The paper sizes the card offers, with the keyword the print service uses
/// for the size. A size is offered only when the chosen printer lists it.
const PAPERS: [(&str, &str, PaperSize); 5] = [
    ("A4", "iso_a4_", PaperSize::A4),
    ("A3", "iso_a3_", PaperSize::A3),
    ("A5", "iso_a5_", PaperSize::A5),
    ("Letter", "na_letter_", PaperSize::Letter),
    ("Legal", "na_legal_", PaperSize::Legal),
];

struct Row {
    media: Vec<String>,
    name: String,
    label: String,
    ready: bool,
}

/// The print card: choose a printer and the options, then print. It holds
/// only choices; sending the job is the window's business.
pub struct PrintCard {
    rows: Vec<Row>,
    selected: Option<usize>,
    first_visible: usize,
    copies: u16,
    range: String,
    /// Index into `PAPERS`; `None` lets the printer use its own paper.
    paper: Option<usize>,
    two_sided: bool,
    landscape: bool,
    focus: Field,
    error: Option<ConspectusText>,
    /// No service: the card explains and cannot print.
    offline: bool,
}

/// Where the parts of the card are, in logical pixels.
struct Layout {
    card: Rect,
    list: Rect,
    minus: Rect,
    plus: Rect,
    range: Rect,
    paper: Rect,
    two_sided: Rect,
    landscape: Rect,
    cancel: Rect,
    print: Rect,
}

impl PrintCard {
    /// `locale` words the network and not-reachable marks in the list. A
    /// printer that is not accepting jobs or cannot be reached is shown but
    /// cannot be chosen.
    pub fn new(printers: &[Printer], locale: Locale) -> Self {
        let usable = |printer: &Printer| printer.accepting_jobs && !printer.offline;
        let rows: Vec<Row> = printers
            .iter()
            .map(|printer| {
                let mut label = printer.display_name().to_owned();
                if printer.offline {
                    label.push_str(" · ");
                    label.push_str(ConspectusText::PrintOffline.resolve(locale));
                } else if printer.connection == Connection::Network {
                    label.push_str(" · ");
                    label.push_str(ConspectusText::PrintNetwork.resolve(locale));
                }
                Row {
                    media: printer.media.clone(),
                    name: printer.name.clone(),
                    label,
                    ready: usable(printer),
                }
            })
            .collect();
        let selected = printers
            .iter()
            .position(|printer| printer.is_default && usable(printer))
            .or_else(|| printers.iter().position(usable));
        let mut card = Self {
            rows,
            selected,
            first_visible: 0,
            copies: 1,
            range: String::new(),
            paper: None,
            two_sided: false,
            landscape: false,
            focus: Field::Printers,
            error: None,
            offline: false,
        };
        card.keep_selection_visible();
        card
    }

    /// A card for when the print service cannot be reached.
    pub fn offline() -> Self {
        let mut card = Self::new(&[], Locale::default());
        card.offline = true;
        card.error = Some(ConspectusText::PrintUnavailable);
        card
    }

    /// The text of each printer row, in list order.
    pub fn printer_labels(&self) -> Vec<&str> {
        self.rows.iter().map(|row| row.label.as_str()).collect()
    }

    pub fn selected_name(&self) -> Option<&str> {
        self.selected.map(|index| self.rows[index].name.as_str())
    }

    pub fn copies(&self) -> u16 {
        self.copies
    }

    pub fn focus(&self) -> Field {
        self.focus
    }

    pub fn error(&self) -> Option<ConspectusText> {
        self.error
    }

    pub fn show_error(&mut self, error: ConspectusText) {
        self.error = Some(error);
    }

    fn keep_selection_visible(&mut self) {
        if let Some(selected) = self.selected {
            if selected < self.first_visible {
                self.first_visible = selected;
            } else if selected >= self.first_visible + VISIBLE_ROWS {
                self.first_visible = selected + 1 - VISIBLE_ROWS;
            }
        }
    }

    fn select(&mut self, index: usize) -> bool {
        if index >= self.rows.len() || !self.rows[index].ready || self.selected == Some(index) {
            return false;
        }
        self.selected = Some(index);
        self.keep_selection_visible();
        if self
            .paper
            .is_some_and(|paper| !self.papers().contains(&paper))
        {
            self.paper = None;
        }
        true
    }

    /// The paper sizes the chosen printer lists, as indexes into `PAPERS`.
    fn papers(&self) -> Vec<usize> {
        let Some(row) = self.selected.map(|index| &self.rows[index]) else {
            return Vec::new();
        };
        (0..PAPERS.len())
            .filter(|index| {
                row.media
                    .iter()
                    .any(|keyword| keyword.starts_with(PAPERS[*index].1))
            })
            .collect()
    }

    /// The printer's own keyword for the chosen size.
    fn paper_keyword(&self) -> Option<String> {
        let index = self.paper?;
        let row = &self.rows[self.selected?];
        row.media
            .iter()
            .find(|keyword| keyword.starts_with(PAPERS[index].1))
            .cloned()
    }

    /// The chosen size's name, or `None` for the printer's own paper.
    pub fn paper(&self) -> Option<&'static str> {
        self.paper.map(|index| PAPERS[index].0)
    }

    /// Steps through "printer's own paper" and the sizes it offers.
    fn step_paper(&mut self, step: isize) -> bool {
        let mut choices = vec![None];
        choices.extend(self.papers().into_iter().map(Some));
        if choices.len() == 1 {
            return false;
        }
        let at = choices.iter().position(|c| *c == self.paper).unwrap_or(0) as isize;
        let next = (at + step).rem_euclid(choices.len() as isize) as usize;
        self.paper = choices[next];
        true
    }

    /// Moves the selection to the next ready printer in `step` direction.
    fn step_printer(&mut self, step: isize) -> bool {
        let Some(mut at) = self
            .selected
            .map(|i| i as isize)
            .or(Some(-step.signum().min(0) - 1 + 1))
        else {
            return false;
        };
        loop {
            at += step;
            if at < 0 || at >= self.rows.len() as isize {
                return false;
            }
            if self.rows[at as usize].ready {
                return self.select(at as usize);
            }
        }
    }

    fn set_copies(&mut self, copies: u16) -> bool {
        let copies = copies.clamp(1, 999);
        let changed = copies != self.copies;
        self.copies = copies;
        changed
    }

    fn cycle_focus(&mut self, backwards: bool) {
        let at = ORDER.iter().position(|f| *f == self.focus).unwrap_or(0);
        let next = if backwards {
            (at + ORDER.len() - 1) % ORDER.len()
        } else {
            (at + 1) % ORDER.len()
        };
        self.focus = ORDER[next];
    }

    pub fn key(&mut self, key: &KeyEvent) -> PrintAction {
        let changed = |yes: bool| {
            if yes {
                PrintAction::Changed
            } else {
                PrintAction::Nothing
            }
        };
        match key.keysym {
            Keysym::Escape => return PrintAction::Cancel,
            Keysym::Return | Keysym::KP_Enter if !self.offline => return PrintAction::Print,
            Keysym::Tab => {
                self.cycle_focus(key.modifiers.shift);
                return PrintAction::Changed;
            }
            Keysym::ISO_Left_Tab => {
                self.cycle_focus(true);
                return PrintAction::Changed;
            }
            _ => {}
        }
        self.error = self.error.filter(|_| self.offline);
        match self.focus {
            Field::Printers => match key.keysym {
                Keysym::Down => changed(self.step_printer(1)),
                Keysym::Up => changed(self.step_printer(-1)),
                _ => PrintAction::Nothing,
            },
            Field::Copies => match key.keysym {
                Keysym::Up | Keysym::plus | Keysym::KP_Add => {
                    changed(self.set_copies(self.copies + 1))
                }
                Keysym::Down | Keysym::minus | Keysym::KP_Subtract => {
                    changed(self.set_copies(self.copies.saturating_sub(1)))
                }
                _ => PrintAction::Nothing,
            },
            Field::Range => self.range_key(key),
            Field::Paper => match key.keysym {
                Keysym::Down | Keysym::Right | Keysym::space => changed(self.step_paper(1)),
                Keysym::Up | Keysym::Left => changed(self.step_paper(-1)),
                _ => PrintAction::Nothing,
            },
            Field::TwoSided | Field::Landscape => {
                if key.keysym == Keysym::space {
                    if self.focus == Field::TwoSided {
                        self.two_sided = !self.two_sided;
                    } else {
                        self.landscape = !self.landscape;
                    }
                    PrintAction::Changed
                } else {
                    PrintAction::Nothing
                }
            }
        }
    }

    fn range_key(&mut self, key: &KeyEvent) -> PrintAction {
        if key.keysym == Keysym::BackSpace {
            return if self.range.pop().is_some() {
                PrintAction::Changed
            } else {
                PrintAction::Nothing
            };
        }
        let modifiers = key.modifiers;
        if modifiers.control || modifiers.alt || modifiers.logo {
            return PrintAction::Nothing;
        }
        let Some(text) = key.text.as_deref() else {
            return PrintAction::Nothing;
        };
        let mut changed = false;
        for character in text.chars() {
            let allowed = character.is_ascii_digit() || matches!(character, ',' | '-' | ' ');
            if allowed && self.range.len() < LONGEST_RANGE {
                self.range.push(character);
                changed = true;
            }
        }
        if changed {
            PrintAction::Changed
        } else {
            PrintAction::Nothing
        }
    }

    fn layout(&self, area: Rect) -> Layout {
        let list_height = if self.rows.is_empty() {
            ROW_HEIGHT * 2.0
        } else {
            ROW_HEIGHT * self.rows.len().min(VISIBLE_ROWS) as f32
        };
        let height = PADDING * 2.0
            + 24.0 // title
            + 20.0 + list_height // printers
            + 12.0 + CONTROL_HEIGHT // copies
            + 12.0 + CONTROL_HEIGHT // range
            + 12.0 + CONTROL_HEIGHT // paper
            + 12.0 + CONTROL_HEIGHT // options
            + 28.0 // error line
            + BUTTON_WIDTH * 0.0 + CONTROL_HEIGHT;
        let card = Rect {
            x: area.x + ((area.width - CARD_WIDTH) / 2.0).max(0.0),
            y: area.y + ((area.height - height) / 2.0).max(0.0),
            width: CARD_WIDTH.min(area.width),
            height: height.min(area.height),
        };
        let inner = card.x + PADDING;
        let width = card.width - PADDING * 2.0;
        let mut y = card.y + PADDING + 24.0 + 20.0;
        let list = Rect {
            x: inner,
            y,
            width,
            height: list_height,
        };
        y += list_height + 12.0;
        let stepper = |x: f32| Rect {
            x,
            y,
            width: CONTROL_HEIGHT,
            height: CONTROL_HEIGHT,
        };
        let plus = stepper(inner + width - CONTROL_HEIGHT);
        let minus = stepper(inner + width - CONTROL_HEIGHT * 2.0 - 48.0);
        y += CONTROL_HEIGHT + 12.0;
        let range = Rect {
            x: inner + width * 0.5,
            y,
            width: width * 0.5,
            height: CONTROL_HEIGHT,
        };
        y += CONTROL_HEIGHT + 12.0;
        let paper = Rect {
            x: inner + width * 0.5,
            y,
            width: width * 0.5,
            height: CONTROL_HEIGHT,
        };
        y += CONTROL_HEIGHT + 12.0;
        let two_sided = Rect {
            x: inner,
            y,
            width: width * 0.5,
            height: CONTROL_HEIGHT,
        };
        let landscape = Rect {
            x: inner + width * 0.5,
            ..two_sided
        };
        let buttons_y = card.bottom() - PADDING - CONTROL_HEIGHT;
        let print = Rect {
            x: card.right() - PADDING - BUTTON_WIDTH,
            y: buttons_y,
            width: BUTTON_WIDTH,
            height: CONTROL_HEIGHT,
        };
        let cancel = Rect {
            x: print.x - 8.0 - BUTTON_WIDTH,
            ..print
        };
        Layout {
            card,
            list,
            minus,
            plus,
            range,
            paper,
            two_sided,
            landscape,
            cancel,
            print,
        }
    }

    pub fn click(&mut self, area: Rect, x: f32, y: f32) -> PrintAction {
        let layout = self.layout(area);
        if layout.print.contains(x, y) {
            return if self.offline {
                PrintAction::Nothing
            } else {
                PrintAction::Print
            };
        }
        if layout.cancel.contains(x, y) {
            return PrintAction::Cancel;
        }
        self.error = self.error.filter(|_| self.offline);
        if layout.list.contains(x, y) {
            self.focus = Field::Printers;
            let row = self.first_visible + ((y - layout.list.y) / ROW_HEIGHT) as usize;
            self.select(row);
            return PrintAction::Changed;
        }
        if layout.minus.contains(x, y) {
            self.focus = Field::Copies;
            self.set_copies(self.copies.saturating_sub(1));
            return PrintAction::Changed;
        }
        if layout.plus.contains(x, y) {
            self.focus = Field::Copies;
            self.set_copies(self.copies + 1);
            return PrintAction::Changed;
        }
        if layout.range.contains(x, y) {
            self.focus = Field::Range;
            return PrintAction::Changed;
        }
        if layout.paper.contains(x, y) {
            self.focus = Field::Paper;
            self.step_paper(1);
            return PrintAction::Changed;
        }
        if layout.two_sided.contains(x, y) {
            self.focus = Field::TwoSided;
            self.two_sided = !self.two_sided;
            return PrintAction::Changed;
        }
        if layout.landscape.contains(x, y) {
            self.focus = Field::Landscape;
            self.landscape = !self.landscape;
            return PrintAction::Changed;
        }
        PrintAction::Nothing
    }

    /// The request for a document of `page_count` pages, or the reason the
    /// choices cannot be sent.
    pub fn request(
        &self,
        job_name: &str,
        page_count: usize,
    ) -> Result<PrintRequest, ConspectusText> {
        let settings = PrintSettings {
            printer: self.selected_name().map(str::to_owned),
            copies: self.copies,
            paper: self.paper.map_or(PaperSize::A4, |index| PAPERS[index].2),
            orientation: if self.landscape {
                CoreOrientation::Landscape
            } else {
                CoreOrientation::Portrait
            },
            range_text: self.range.clone(),
            two_sided: self.two_sided,
            ..PrintSettings::default()
        };
        let mut pages = settings.validate(page_count).map_err(|error| match error {
            PrintError::NoPrinter => ConspectusText::PrintChoosePrinter,
            _ => ConspectusText::PrintBadRange,
        })?;
        pages.sort_unstable();
        pages.dedup();
        let printer = self
            .selected_name()
            .ok_or(ConspectusText::PrintChoosePrinter)?;
        let mut request = PrintRequest::new(printer, job_name);
        request.copies = self.copies;
        request.orientation = if self.landscape {
            Orientation::Landscape
        } else {
            Orientation::Portrait
        };
        request.sides = match (self.two_sided, self.landscape) {
            (false, _) => Sides::OneSided,
            (true, false) => Sides::TwoSidedLongEdge,
            (true, true) => Sides::TwoSidedShortEdge,
        };
        request.media = self.paper_keyword();
        request.scale = Scale::Fit;
        if pages.len() != page_count {
            request.page_ranges = ranges(&pages);
        }
        Ok(request)
    }

    pub fn paint(
        &self,
        canvas: &mut Canvas,
        face: &mut Typography,
        palette: &Palette,
        locale: Locale,
        area: Rect,
    ) {
        canvas.fill_rect(area, palette.scrim);
        let layout = self.layout(area);
        let card = layout.card;
        canvas.fill_rounded_rect(
            Rect {
                y: card.y + 4.0,
                ..card
            },
            Radii::all(12.0),
            palette.shadow,
        );
        canvas.fill_rounded_rect(card, Radii::all(12.0), palette.card);
        canvas.stroke_rounded_rect(card, Radii::all(12.0), 1.0, palette.border);

        let inner = card.x + PADDING;
        let width = card.width - PADDING * 2.0;
        let text = |id: ConspectusText| id.resolve(locale);
        let mut baseline = card.y + PADDING + face.ascent();
        face.draw(
            canvas,
            inner,
            baseline,
            text(ConspectusText::PrintTitle),
            palette.text,
        );
        baseline += 24.0;
        face.draw(
            canvas,
            inner,
            baseline,
            text(ConspectusText::PrintPrinter),
            palette.subdued_text,
        );

        self.paint_list(canvas, face, palette, locale, &layout);

        let centre = |face: &Typography, r: Rect| {
            r.y + (r.height - face.line_height()) / 2.0 + face.ascent()
        };
        let copies_y = centre(face, layout.minus);
        face.draw(
            canvas,
            inner,
            copies_y,
            text(ConspectusText::PrintCopies),
            palette.text,
        );
        stepper_button(
            canvas,
            face,
            palette,
            layout.minus,
            "−",
            self.focus == Field::Copies,
        );
        let number = self.copies.to_string();
        let number_x = layout.minus.right() + (48.0 - face.measure(&number)) / 2.0;
        face.draw(canvas, number_x, copies_y, &number, palette.text);
        stepper_button(
            canvas,
            face,
            palette,
            layout.plus,
            "+",
            self.focus == Field::Copies,
        );

        let range_y = centre(face, layout.range);
        let label = face.fit(text(ConspectusText::PrintRange), width * 0.5 - 12.0);
        face.draw(canvas, inner, range_y, &label, palette.text);
        canvas.fill_rounded_rect(layout.range, Radii::all(6.0), palette.background);
        let ring = if self.focus == Field::Range {
            palette.accent
        } else {
            palette.border
        };
        canvas.stroke_rounded_rect(layout.range, Radii::all(6.0), 1.0, ring);
        let shown = face.fit(&self.range, layout.range.width - 20.0);
        face.draw(canvas, layout.range.x + 10.0, range_y, &shown, palette.text);

        let paper_y = centre(face, layout.paper);
        let label = face.fit(text(ConspectusText::PrintPaper), width * 0.5 - 12.0);
        face.draw(canvas, inner, paper_y, &label, palette.text);
        canvas.fill_rounded_rect(layout.paper, Radii::all(6.0), palette.background);
        let ring = if self.focus == Field::Paper {
            palette.accent
        } else {
            palette.border
        };
        canvas.stroke_rounded_rect(layout.paper, Radii::all(6.0), 1.0, ring);
        let chosen = self
            .paper()
            .unwrap_or_else(|| text(ConspectusText::PrintPaperAuto));
        let shown = face.fit(chosen, layout.paper.width - 20.0);
        face.draw(canvas, layout.paper.x + 10.0, paper_y, &shown, palette.text);

        checkbox(
            canvas,
            face,
            palette,
            layout.two_sided,
            text(ConspectusText::PrintTwoSided),
            self.two_sided,
            self.focus == Field::TwoSided,
        );
        checkbox(
            canvas,
            face,
            palette,
            layout.landscape,
            text(ConspectusText::PrintLandscape),
            self.landscape,
            self.focus == Field::Landscape,
        );

        if let Some(error) = self.error {
            let y = layout.cancel.y - 12.0 - face.line_height() + face.ascent();
            let line = face.fit(text(error), width);
            face.draw(canvas, inner, y, &line, palette.critical);
        }
        button(
            canvas,
            face,
            palette,
            layout.cancel,
            text(ConspectusText::Cancel),
            false,
        );
        button(
            canvas,
            face,
            palette,
            layout.print,
            text(ConspectusText::PrintTitle),
            !self.offline,
        );
    }

    fn paint_list(
        &self,
        canvas: &mut Canvas,
        face: &mut Typography,
        palette: &Palette,
        locale: Locale,
        layout: &Layout,
    ) {
        let list = layout.list;
        canvas.fill_rounded_rect(list, Radii::all(6.0), palette.background);
        let ring = if self.focus == Field::Printers {
            palette.accent
        } else {
            palette.border
        };
        canvas.stroke_rounded_rect(list, Radii::all(6.0), 1.0, ring);
        if self.rows.is_empty() {
            let message = if self.offline {
                ConspectusText::PrintUnavailable
            } else {
                ConspectusText::PrintNoPrinters
            };
            let lines = face.wrap(message.resolve(locale), list.width - 24.0);
            for (index, line) in lines.iter().take(2).enumerate() {
                let y = list.y + 8.0 + index as f32 * face.line_height() + face.ascent();
                face.draw(canvas, list.x + 12.0, y, line, palette.subdued_text);
            }
            return;
        }
        for (slot, index) in (self.first_visible..self.rows.len())
            .take(VISIBLE_ROWS)
            .enumerate()
        {
            let row = &self.rows[index];
            let rect = Rect {
                x: list.x + 2.0,
                y: list.y + slot as f32 * ROW_HEIGHT + 1.0,
                width: list.width - 4.0,
                height: ROW_HEIGHT - 2.0,
            };
            let chosen = self.selected == Some(index);
            if chosen {
                canvas.fill_rounded_rect(rect, Radii::all(4.0), palette.accent);
            }
            let ink = if chosen {
                palette.on_accent
            } else if row.ready {
                palette.text
            } else {
                palette.subdued_text
            };
            let y = rect.y + (rect.height - face.line_height()) / 2.0 + face.ascent();
            let label = face.fit(&row.label, rect.width - 20.0);
            face.draw(canvas, rect.x + 10.0, y, &label, ink);
        }
    }
}

/// Consecutive pages as inclusive 1-based ranges.
fn ranges(pages: &[usize]) -> Vec<(u32, u32)> {
    let mut out: Vec<(u32, u32)> = Vec::new();
    for &page in pages {
        let number = page as u32 + 1;
        match out.last_mut() {
            Some(last) if last.1 + 1 == number => last.1 = number,
            _ => out.push((number, number)),
        }
    }
    out
}

fn stepper_button(
    canvas: &mut Canvas,
    face: &mut Typography,
    palette: &Palette,
    rect: Rect,
    label: &str,
    focused: bool,
) {
    canvas.fill_rounded_rect(rect, Radii::all(6.0), palette.background);
    let ring = if focused {
        palette.accent
    } else {
        palette.border
    };
    canvas.stroke_rounded_rect(rect, Radii::all(6.0), 1.0, ring);
    let x = rect.x + (rect.width - face.measure(label)) / 2.0;
    let y = rect.y + (rect.height - face.line_height()) / 2.0 + face.ascent();
    face.draw(canvas, x, y, label, palette.text);
}

fn checkbox(
    canvas: &mut Canvas,
    face: &mut Typography,
    palette: &Palette,
    rect: Rect,
    label: &str,
    on: bool,
    focused: bool,
) {
    let side = 18.0;
    let boxed = Rect {
        x: rect.x,
        y: rect.y + (rect.height - side) / 2.0,
        width: side,
        height: side,
    };
    if on {
        canvas.fill_rounded_rect(boxed, Radii::all(4.0), palette.accent);
        canvas.stroke_line(
            (boxed.x + 4.0, boxed.y + 9.0),
            (boxed.x + 8.0, boxed.y + 13.0),
            1.6,
            palette.on_accent,
        );
        canvas.stroke_line(
            (boxed.x + 8.0, boxed.y + 13.0),
            (boxed.x + 14.0, boxed.y + 5.0),
            1.6,
            palette.on_accent,
        );
    } else {
        let ring = if focused {
            palette.accent
        } else {
            palette.border
        };
        canvas.stroke_rounded_rect(boxed, Radii::all(4.0), 1.0, ring);
    }
    if focused && on {
        canvas.stroke_rounded_rect(boxed, Radii::all(4.0), 1.0, palette.text);
    }
    let label = face.fit(label, rect.width - side - 16.0);
    let y = rect.y + (rect.height - face.line_height()) / 2.0 + face.ascent();
    face.draw(canvas, rect.x + side + 10.0, y, &label, palette.text);
}

fn button(
    canvas: &mut Canvas,
    face: &mut Typography,
    palette: &Palette,
    rect: Rect,
    label: &str,
    primary: bool,
) {
    let (fill, ink) = if primary {
        (palette.accent, palette.on_accent)
    } else {
        (palette.background, palette.text)
    };
    canvas.fill_rounded_rect(rect, Radii::all(6.0), fill);
    if !primary {
        canvas.stroke_rounded_rect(rect, Radii::all(6.0), 1.0, palette.border);
    }
    let label = face.fit(label, rect.width - 12.0);
    let x = rect.x + (rect.width - face.measure(&label)) / 2.0;
    let y = rect.y + (rect.height - face.line_height()) / 2.0 + face.ascent();
    face.draw(canvas, x, y, &label, ink);
}
