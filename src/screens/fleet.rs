//! A cab fleet's maintenance terminal, in cyan glass.
//!
//! A light title bar runs edge to edge across the top. Under it, on the left, a
//! ghosted logo, a three-stage procedure bar and a dot-matrix block; on the
//! right, two log panels that never stop scrolling. Each time the scene comes up
//! it powers on like an old monitor and the terminal traces itself in.
//!
//! The procedure loops: analysis sweeps the empty block, calculation fills it
//! with braille dots, transfer lifts it away row by row, and a slab unfolds to
//! announce the transfer. Rows tear sideways now and then, and an interference
//! band rolls down the glass. Only the title bar, the slab, the highlighted log
//! row and the marker digits paint a background.

use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

type Rgb = (u8, u8, u8);

/// The title bar and the slab.
const GLASS: Rgb = (168, 238, 246);
/// Text on glass.
const INK: Rgb = (4, 30, 38);
/// Log data and live labels.
const TEXT: Rgb = (120, 222, 236);
/// Panel frames.
const LINE: Rgb = (58, 170, 188);
/// Quiet labels.
const DIM: Rgb = (32, 108, 122);
/// The logo and the dots not yet computed.
const GHOST: Rgb = (18, 56, 64);
/// A character being written.
const HOT: Rgb = (226, 255, 255);

/// The power-on and the build take this long; the procedure starts after.
const BOOT: u64 = 150;
const ANALYSIS: u64 = 300;
const CALCULATION: u64 = 540;
const TRANSFER: u64 = 240;
const COMPLETE: u64 = 150;
const CYCLE: u64 = ANALYSIS + CALCULATION + TRANSFER + COMPLETE;

const TITLE: [&str; 3] = [
    "KESTREL MAINTENANCE SOFTWARE V13.006",
    "KESTREL MAINT V13.006",
    "KESTREL",
];
const BARS: [char; 8] = ['▌', '▐', '▍', '▎', '▏', '█', '┃', '│'];
const UNIT: &str = "UNIT 0451  BAY 07";
const SPINE: &str = "00451 07 22 19 KS 00451 07 22 19 KS";

const LOGS: Feed = Feed {
    title: "TIME LOGS",
    footer: "",
    salt: 0x10C5,
    pace: Pace::Steady(8),
    trace: 16,
    highlight: true,
};

const NAV: Feed = Feed {
    title: "NAVIGATION",
    footer: "SOCKET C-3",
    salt: 0x2A7E,
    pace: Pace::Bursts {
        window: 300,
        rows: 30,
        every: 3,
    },
    trace: 22,
    highlight: false,
};

pub(crate) fn paint(buf: &mut Buffer, area: Rect, age: u64) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let mut canvas = Canvas::new(buf, area);
    let layout = Layout::new(canvas.w, canvas.h);
    let procedure = Procedure::at(age);
    title_bar(&mut canvas, age);
    let mut blocks = 4096;
    if let Some(left) = layout.left {
        blocks = left_column(&mut canvas, left, &layout, &procedure, age).unwrap_or(blocks);
    }
    if let Some(panel) = layout.logs {
        feed(&mut canvas, panel, &LOGS, age);
    }
    if let Some(panel) = layout.nav {
        feed(&mut canvas, panel, &NAV, age);
    }
    margins(&mut canvas, &layout, age);
    if procedure.stage == Stage::Complete {
        backdrop(&mut canvas, procedure.ticks);
        slab(&mut canvas, procedure.ticks, blocks);
    }
    roll(&mut canvas, age);
    tear(&mut canvas, age);
    power_on(&mut canvas, age);
}

// ---------------------------------------------------------------- canvas

struct Canvas<'a> {
    buf: &'a mut Buffer,
    area: Rect,
    w: i32,
    h: i32,
}

impl<'a> Canvas<'a> {
    fn new(buf: &'a mut Buffer, area: Rect) -> Self {
        Self {
            buf,
            area,
            w: i32::from(area.width),
            h: i32::from(area.height),
        }
    }

    fn cell(&mut self, x: i32, y: i32) -> Option<&mut Cell> {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return None;
        }
        let cx = self.area.x.checked_add(u16::try_from(x).ok()?)?;
        let cy = self.area.y.checked_add(u16::try_from(y).ok()?)?;
        self.buf.cell_mut((cx, cy))
    }

    fn put(&mut self, x: i32, y: i32, ch: char, fg: Rgb) {
        if let Some(cell) = self.cell(x, y) {
            cell.set_char(ch).set_fg(color(fg));
        }
    }

    fn put_on(&mut self, x: i32, y: i32, ch: char, fg: Rgb, bg: Rgb) {
        if let Some(cell) = self.cell(x, y) {
            cell.set_char(ch).set_fg(color(fg)).set_bg(color(bg));
        }
    }

    fn bold(&mut self, x: i32, y: i32) {
        if let Some(cell) = self.cell(x, y) {
            cell.set_style(Style::new().add_modifier(Modifier::BOLD));
        }
    }

    fn blank(&mut self, x: i32, y: i32) -> bool {
        let w = self.w;
        let h = self.h;
        if x < 0 || y < 0 || x >= w || y >= h {
            return false;
        }
        self.cell(x, y)
            .is_some_and(|cell| cell.symbol() == " " && cell.bg == Color::Reset)
    }

    /// Writes `text` from `x`; returns the column after it.
    fn text(&mut self, x: i32, y: i32, text: &str, fg: Rgb) -> i32 {
        let mut column = x;
        for ch in text.chars() {
            self.put(column, y, ch, fg);
            column += 1;
        }
        column
    }

    fn text_bold(&mut self, x: i32, y: i32, text: &str, fg: Rgb) -> i32 {
        let end = self.text(x, y, text, fg);
        for column in x..end {
            self.bold(column, y);
        }
        end
    }
}

// ---------------------------------------------------------------- layout

/// A box in canvas cells. `x + w - 1` is its right column.
#[derive(Clone, Copy, Debug)]
struct Bx {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

impl Bx {
    fn right(self) -> i32 {
        self.x + self.w - 1
    }

    fn bottom(self) -> i32 {
        self.y + self.h - 1
    }
}

struct Layout {
    w: i32,
    h: i32,
    gutter: i32,
    /// The first row under the title bar.
    top: i32,
    /// The last row of the panels.
    bottom: i32,
    left: Option<Bx>,
    logs: Option<Bx>,
    nav: Option<Bx>,
}

impl Layout {
    fn new(w: i32, h: i32) -> Self {
        let gutter = if w >= 100 {
            4
        } else if w >= 60 {
            2
        } else {
            1
        };
        let gap = if w >= 100 { 3 } else { 1 };
        let top = if h >= 24 { 2 } else { 1 };
        let below = if h >= 30 {
            3
        } else if h >= 16 {
            1
        } else {
            0
        };
        let bottom = h - 1 - below;
        let inner = w - 2 * gutter;
        let mut layout = Self {
            w,
            h,
            gutter,
            top,
            bottom,
            left: None,
            logs: None,
            nav: None,
        };
        let tall = bottom - top + 1;
        if tall < 3 || inner < 8 {
            return layout;
        }
        let column = |x: i32, width: i32| Bx {
            x,
            y: top,
            w: width,
            h: tall,
        };
        if w >= 70 && tall >= 8 {
            let room = inner - 2 * gap;
            let left = room * 40 / 100;
            let logs = (room - left) / 2;
            let nav = room - left - logs;
            layout.left = Some(column(gutter, left));
            layout.logs = Some(column(gutter + left + gap, logs));
            layout.nav = Some(column(gutter + left + gap + logs + gap, nav));
        } else if inner >= 36 {
            let logs = (inner - gap) / 2;
            layout.logs = Some(column(gutter, logs));
            layout.nav = Some(column(gutter + logs + gap, inner - gap - logs));
        } else {
            layout.logs = Some(column(gutter, inner));
        }
        layout
    }

    fn mid(&self) -> i32 {
        (self.top + self.bottom) / 2
    }
}

// ---------------------------------------------------------------- clock

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    Boot,
    Analysis,
    Calculation,
    Transfer,
    Complete,
}

struct Procedure {
    stage: Stage,
    /// How far through the stage, 0 to 1.
    t: f32,
    /// Ticks into the stage.
    ticks: u64,
}

impl Procedure {
    fn at(age: u64) -> Self {
        let Some(since) = age.checked_sub(BOOT) else {
            return Self {
                stage: Stage::Boot,
                t: age as f32 / BOOT as f32,
                ticks: age,
            };
        };
        let mut left = since % CYCLE;
        for (stage, length) in [
            (Stage::Analysis, ANALYSIS),
            (Stage::Calculation, CALCULATION),
            (Stage::Transfer, TRANSFER),
            (Stage::Complete, COMPLETE),
        ] {
            if left < length {
                return Self {
                    stage,
                    t: left as f32 / length as f32,
                    ticks: left,
                };
            }
            left -= length;
        }
        Self {
            stage: Stage::Complete,
            t: 1.0,
            ticks: COMPLETE,
        }
    }

    /// The procedure bar, 0 to 1: a third per working stage.
    fn bar(&self) -> f32 {
        match self.stage {
            Stage::Boot => 0.0,
            Stage::Analysis => self.t / 3.0,
            Stage::Calculation => (1.0 + self.t) / 3.0,
            Stage::Transfer => (2.0 + self.t) / 3.0,
            Stage::Complete => 1.0,
        }
    }
}

/// 0 before `start`, 1 after `start + length`.
fn ramp(age: u64, start: u64, length: u64) -> f32 {
    match age.checked_sub(start) {
        None => 0.0,
        Some(t) if t >= length => 1.0,
        Some(t) => t as f32 / length as f32,
    }
}

fn typed(text: &str, reveal: f32) -> &str {
    let count = text.chars().count();
    let keep = ((count as f32) * reveal.clamp(0.0, 1.0)).ceil() as usize;
    let end = text
        .char_indices()
        .nth(keep)
        .map_or(text.len(), |(index, _)| index);
    &text[..end]
}

// ---------------------------------------------------------------- title bar

fn title_bar(c: &mut Canvas, age: u64) {
    let w = c.w;
    let wipe = ramp(age, 8, 20);
    let reach = (wipe * w as f32).ceil() as i32;
    // A glint slides along the glass every seven seconds.
    let glint = (age % 420) as f32 / 60.0 * (w as f32 + 24.0) - 12.0;
    for x in 0..reach.min(w) {
        let near = (1.0 - (x as f32 - glint).abs() / 8.0).max(0.0);
        let mut bg = mix(GLASS, HOT, 0.55 * near * near);
        if wipe < 1.0 && x + 1 == reach {
            bg = HOT;
        }
        c.put_on(x, 0, ' ', INK, bg);
    }
    let title = TITLE
        .iter()
        .copied()
        .find(|title| title.chars().count() as i32 + 4 <= w)
        .unwrap_or("");
    let shown = typed(title, ramp(age, 12, 20));
    let end = c.text_bold(2, 0, shown, INK);
    let unit_x = (w * 48 / 100).max(end + 3);
    let unit_end = if unit_x + UNIT.len() as i32 + 3 <= w {
        c.text(unit_x, 0, typed(UNIT, ramp(age, 18, 16)), INK)
    } else {
        end
    };
    // A shimmering barcode fills the right end of the bar.
    let from = (w * 72 / 100).max(unit_end + 3);
    let to = w - 3;
    for x in from..to {
        if x >= reach {
            break;
        }
        let shimmer = hash(x, (age / 5) as i32 + x % 3, 0xBA5C);
        let fixed = hash(x, 0, 0xBA5C);
        let pick = if shimmer.is_multiple_of(5) {
            shimmer
        } else {
            fixed
        };
        let ch = BARS[(pick >> 4) as usize % BARS.len()];
        if let Some(cell) = c.cell(x, 0) {
            cell.set_char(ch).set_fg(color(INK));
        }
    }
    if to + 1 < reach {
        c.put(to + 1, 0, '▐', INK);
    }
}

// ---------------------------------------------------------------- frames

fn perimeter(b: Bx) -> Vec<(i32, i32, char)> {
    let mut points = Vec::new();
    if b.w < 2 || b.h < 2 {
        return points;
    }
    let (r, d) = (b.right(), b.bottom());
    points.push((b.x, b.y, '┌'));
    for x in b.x + 1..r {
        points.push((x, b.y, '─'));
    }
    points.push((r, b.y, '┐'));
    for y in b.y + 1..d {
        points.push((r, y, '│'));
    }
    points.push((r, d, '┘'));
    for x in (b.x + 1..r).rev() {
        points.push((x, d, '─'));
    }
    points.push((b.x, d, '└'));
    for y in (b.y + 1..d).rev() {
        points.push((b.x, y, '│'));
    }
    points
}

/// A box frame that traces itself in, clockwise from the top left corner.
fn frame(c: &mut Canvas, b: Bx, reveal: f32) {
    let points = perimeter(b);
    let shown = (reveal.clamp(0.0, 1.0) * points.len() as f32).ceil() as usize;
    for (index, (x, y, ch)) in points.iter().take(shown).enumerate() {
        let fg = if reveal < 1.0 && index + 3 >= shown {
            HOT
        } else {
            LINE
        };
        c.put(*x, *y, *ch, fg);
    }
}

fn rule(c: &mut Canvas, b: Bx, y: i32) {
    c.put(b.x, y, '├', LINE);
    for x in b.x + 1..b.right() {
        c.put(x, y, '─', LINE);
    }
    c.put(b.right(), y, '┤', LINE);
}

// ---------------------------------------------------------------- log feeds

struct Feed {
    title: &'static str,
    footer: &'static str,
    salt: u32,
    pace: Pace,
    /// When the frame starts tracing in.
    trace: u64,
    highlight: bool,
}

enum Pace {
    /// One row every so many ticks, forever.
    Steady(u64),
    /// A burst of `rows`, one every `every` ticks, at the start of each window.
    Bursts { window: u64, rows: u64, every: u64 },
}

impl Pace {
    /// Rows written so far, and how much of the next one is typed, if it's being typed.
    fn written(&self, age: u64) -> (u64, Option<f32>) {
        match *self {
            Self::Steady(every) => (age / every, Some((age % every) as f32 / every as f32)),
            Self::Bursts {
                window,
                rows,
                every,
            } => {
                let done = age / window * rows;
                let into = age % window;
                if into < rows * every {
                    (
                        done + into / every,
                        Some((into % every) as f32 / every as f32),
                    )
                } else {
                    (done + rows, None)
                }
            }
        }
    }
}

fn feed(c: &mut Canvas, b: Bx, feed: &Feed, age: u64) {
    frame(c, b, ramp(age, feed.trace, 30));
    if b.h < 4 || b.w < 4 {
        return;
    }
    let inner = b.w - 2;
    let built = age >= feed.trace + 30;
    let header = b.h >= 7;
    let footer = b.h >= 12;
    let mut first = b.y + 1;
    if header {
        c.text_bold(
            b.x + 1,
            b.y + 1,
            typed(feed.title, ramp(age, feed.trace + 24, 16)),
            TEXT,
        );
        if built {
            rule(c, b, b.y + 2);
        }
        first = b.y + 3;
    }
    let mut last = b.bottom() - 1;
    if footer {
        if built {
            rule(c, b, b.bottom() - 2);
        }
        c.text_bold(
            b.x + 1,
            b.bottom() - 1,
            typed(feed.footer, ramp(age, 100, 20)),
            TEXT,
        );
        last = b.bottom() - 3;
    }
    let rows = last - first + 1;
    if rows < 1 {
        return;
    }
    // The log is already full when the scene comes up: start well past zero.
    let (written, typing) = feed.pace.written(age);
    let written = written + 1000;
    let newest = if typing.is_some() {
        written
    } else {
        written - 1
    };
    let reveal = ramp(age, feed.trace + 34, 80);
    let visible = (reveal * rows as f32).ceil() as i32;
    let highlight = if feed.highlight {
        highlighted(feed, age, rows)
    } else {
        None
    };
    for row in 0..rows.min(visible) {
        let y = first + row;
        let from_bottom = rows - 1 - row;
        let record = newest - from_bottom as u64;
        let lit = highlight == Some(record);
        if lit {
            for x in b.x + 1..b.right() {
                c.put_on(x, y, ' ', INK, LINE);
            }
        }
        let fg = if lit {
            INK
        } else {
            match from_bottom {
                0 => HOT,
                1 => mix(TEXT, HOT, 0.45),
                2 => mix(TEXT, HOT, 0.2),
                _ => TEXT,
            }
        };
        let pieces = entry(feed.salt, record, inner);
        let total: usize = pieces.iter().map(|(_, text)| text.chars().count()).sum();
        let mut budget = match (from_bottom, typing) {
            (0, Some(t)) => ((total as f32) * t).ceil() as usize,
            _ => total,
        };
        let mut cursor = b.x + 1;
        for (column, text) in &pieces {
            let take = text.chars().count().min(budget);
            budget -= take;
            let shown: String = text.chars().take(take).collect();
            cursor = c.text(b.x + 1 + column, y, &shown, fg);
            if lit {
                for x in b.x + 1 + column..cursor {
                    if let Some(cell) = c.cell(x, y) {
                        cell.set_bg(color(LINE));
                    }
                }
            }
            if budget == 0 {
                break;
            }
        }
        if from_bottom == 0 {
            // The write cursor: racing while typing, a slow blink while idle.
            let blink = typing.is_some() || (age / 30).is_multiple_of(2);
            if blink && cursor < b.right() {
                c.put(cursor, y, '▌', HOT);
            }
        }
    }
    // Where the panel's centre line meets the frame, a short stub, as on the glass.
    if built && b.h >= 16 && inner >= 30 {
        let y = (b.y + b.bottom()) / 2;
        for x in b.right() - 4..b.right() - 1 {
            if c.blank(x, y) {
                c.put(x, y, '─', DIM);
            }
        }
    }
}

/// The record picked out in a highlight bar, held while it scrolls up.
fn highlighted(feed: &Feed, age: u64, rows: i32) -> Option<u64> {
    const WINDOW: u64 = 420;
    const HOLD: u64 = 220;
    if age % WINDOW >= HOLD || age < BOOT {
        return None;
    }
    let start = age - age % WINDOW;
    let (written, _) = feed.pace.written(start);
    let back = u64::try_from(rows / 4).unwrap_or(0);
    Some(written + 1000 - back)
}

/// One log line, as `(column, text)` pieces sized to the panel's inner width.
fn entry(salt: u32, record: u64, inner: i32) -> Vec<(i32, String)> {
    let n = (record % 1_000_000) as i32;
    let roll = hash(n, 1, salt);
    // The log cycles through a handful of readings, with a stranger now and then.
    let reading = if roll.is_multiple_of(7) {
        6 + (roll >> 3) % 3
    } else {
        (record % 6) as u32
    };
    let seed = hash(reading as i32, 2, salt);
    let lead = format!("{}.{:05}", seed % 7, (seed >> 3) % 100_000);
    let digits: Vec<u32> = (0..5).map(|i| (seed >> (4 + i * 4)) % 10).collect();
    let time = format!("{:02}:{:02}", 1 + (seed >> 24) % 3, (seed >> 9) % 60);
    let glitch = roll % 13 == 5;
    let mut pieces = Vec::new();
    if glitch {
        if inner >= 22 {
            pieces.push((
                4,
                format!("{lead} {} . {} {}", digits[0] % 7, digits[1], digits[2]),
            ));
        } else if inner >= 12 {
            pieces.push((3, lead));
        }
        return pieces;
    }
    if inner >= 29 {
        pieces.push((1, lead));
        pieces.push((
            10,
            format!(
                "{} . {} {} {} {}",
                digits[0] % 7,
                digits[1],
                digits[2],
                digits[3],
                digits[4]
            ),
        ));
        pieces.push((inner - 6, time));
    } else if inner >= 22 {
        pieces.push((1, lead));
        pieces.push((
            9,
            format!(
                "{}.{}{}{}{}",
                digits[0] % 7,
                digits[1],
                digits[2],
                digits[3],
                digits[4]
            ),
        ));
        pieces.push((inner - 6, time));
    } else if inner >= 14 {
        pieces.push((1, lead));
        pieces.push((inner - 6, time));
    } else if inner >= 6 {
        pieces.push((0, time));
    }
    pieces
}

// ---------------------------------------------------------------- left column

/// Draws the logo, the procedure and the dot matrix; returns the matrix's block count.
fn left_column(
    c: &mut Canvas,
    left: Bx,
    layout: &Layout,
    procedure: &Procedure,
    age: u64,
) -> Option<usize> {
    let rows = left.h;
    let mut blocks = None;
    if rows >= 17 {
        // The logo only gets room when the dot matrix has plenty.
        let progress_y = if rows >= 32 {
            left.y + rows * 44 / 100
        } else {
            left.y
        };
        logo(c, left, progress_y - 1, age);
        progress(c, left, progress_y, procedure, age);
        let footer_y = left.bottom() - 2;
        let matrix = Bx {
            x: left.x,
            y: progress_y + 6,
            w: left.w,
            h: footer_y - 1 - (progress_y + 6),
        };
        if matrix.h >= 4 {
            blocks = Some(dots(c, matrix, procedure, age));
        }
        footer(c, left, footer_y, layout, age);
    } else if rows >= 11 {
        progress(c, left, left.y, procedure, age);
        let matrix = Bx {
            x: left.x,
            y: left.y + 6,
            w: left.w,
            h: left.bottom() - (left.y + 6) + 1,
        };
        if matrix.h >= 4 {
            blocks = Some(dots(c, matrix, procedure, age));
        }
    } else {
        progress(c, left, left.y, procedure, age);
    }
    blocks
}

/// The fleet's mark, a scanlined hex nut, ghosted into the glass with its name.
fn logo(c: &mut Canvas, left: Bx, until: i32, age: u64) {
    let rows = until - left.y;
    if rows < 8 {
        return;
    }
    let reveal = ramp(age, 60, 70);
    if reveal <= 0.0 {
        return;
    }
    let word_y = left.y + rows * 3 / 4;
    let art_rows = word_y - 2 - left.y;
    let radius = (art_rows as f32 * 2.0 * 0.38).min(left.w as f32 * 0.27);
    let centre_x = (left.x + left.w * 45 / 100) as f32;
    let centre_y = (left.y + art_rows / 2 + 1) as f32 * 2.0;
    let rise = 0.866 * radius;
    for y in left.y..word_y - 1 {
        for x in left.x..=left.right() {
            let mut halves = [false; 2];
            for (half, on) in halves.iter_mut().enumerate() {
                let py = y * 2 + half as i32;
                // Scanlines: every other pixel row is dark.
                if py % 2 == 1 {
                    continue;
                }
                let dx = (x as f32 + 0.5 - centre_x).abs();
                let dy = (py as f32 + 0.5 - centre_y).abs();
                let hex = dy <= rise && dx * 0.866 + dy * 0.5 <= rise;
                let hole = dx * dx + dy * dy < (0.48 * radius).powi(2);
                *on = hex && !hole && hash01(x, py, 0x1060) < reveal;
            }
            match halves {
                [true, true] => c.put(x, y, '█', GHOST),
                [true, false] => c.put(x, y, '▀', GHOST),
                [false, true] => c.put(x, y, '▄', GHOST),
                [false, false] => {}
            }
        }
    }
    let word = "K E S T R E L";
    let len = word.chars().count() as i32;
    let x = centre_x as i32 - len / 2;
    c.text_bold(x, word_y, typed(word, reveal), mix(GHOST, DIM, 0.35));
}

fn progress(c: &mut Canvas, left: Bx, y: i32, procedure: &Procedure, age: u64) {
    let b = Bx {
        x: left.x,
        y: y + 1,
        w: left.w,
        h: 4,
    };
    let reveal = ramp(age, 30, 30);
    c.text(
        left.x,
        y,
        typed("PROCEDURE PROGRESS", ramp(age, 70, 20)),
        DIM,
    );
    frame(c, b, reveal);
    if reveal < 1.0 || b.w < 12 {
        return;
    }
    let inner = b.w - 2;
    let split = b.x + 1 + inner * 2 / 3;
    c.put(split, b.y, '┬', LINE);
    c.put(split, b.y + 1, '│', LINE);
    c.put(split, b.y + 2, '│', LINE);
    c.put(split, b.bottom(), '┴', LINE);
    let fill = procedure.bar();
    let lead = b.x + 1 + (fill * inner as f32) as i32;
    for x in b.x + 1..b.right() {
        if x == split {
            continue;
        }
        if x < lead {
            c.put(x, b.y + 1, '▀', GLASS);
        } else if x == b.x + 1 + inner / 3 {
            c.put(x, b.y + 1, '╻', DIM);
        }
    }
    if procedure.stage != Stage::Boot && procedure.stage != Stage::Complete {
        // Bright tabs ride the leading edge above and below the box.
        let tab = lead.clamp(b.x + 1, b.right() - 1);
        c.put(tab, b.y + 1, '▀', HOT);
        c.put(tab, b.y, '▄', GLASS);
        c.put(tab, b.bottom(), '▀', GLASS);
    }
    let percent = format!("{:03}%", (fill * 100.0).round() as i32);
    c.text(
        b.right() + 1 - percent.len() as i32,
        y,
        &percent,
        if procedure.stage == Stage::Boot {
            DIM
        } else {
            TEXT
        },
    );
    // The long labels need a third of the bar each, and a space after.
    let short = inner / 3 < 13;
    let pick = |full: &'static str, brief: &'static str| if short { brief } else { full };
    let transfer = pick("TRANSFER", "XFER");
    let labels = [
        (b.x + 1, pick("ANALYSIS", "SCAN"), Stage::Analysis),
        (
            b.x + 1 + inner / 3 + 1,
            pick("CALCULATION", "CALC"),
            Stage::Calculation,
        ),
        (
            split + 1 + (b.right() - split - 1 - transfer.len() as i32) / 2,
            transfer,
            Stage::Transfer,
        ),
    ];
    let order = |stage: Stage| match stage {
        Stage::Boot => 0,
        Stage::Analysis => 1,
        Stage::Calculation => 2,
        Stage::Transfer => 3,
        Stage::Complete => 4,
    };
    for (index, (x, label, stage)) in labels.iter().enumerate() {
        // Labels that would run into the next one stay off.
        let next = labels.get(index + 1).map_or(b.right(), |next| next.0);
        let end = if index == 1 { split } else { next };
        if x + label.len() as i32 >= end {
            continue;
        }
        let fg = match order(procedure.stage).cmp(&order(*stage)) {
            std::cmp::Ordering::Less => DIM,
            std::cmp::Ordering::Equal => HOT,
            std::cmp::Ordering::Greater => TEXT,
        };
        c.text_bold(*x, b.y + 2, label, fg);
    }
}

/// The data block: braille dots in a woven pattern. Returns the block count.
fn dots(c: &mut Canvas, b: Bx, procedure: &Procedure, age: u64) -> usize {
    frame(c, b, ramp(age, 40, 40));
    let cols = b.w - 2;
    let rows = b.h - 3;
    if cols < 2 || rows < 1 {
        return 0;
    }
    let total = usize::try_from(cols * rows).unwrap_or(0);
    if age < 80 {
        return total;
    }
    let top = b.y + 2;
    let cell_at = |index: usize| -> (i32, i32) {
        let index = i32::try_from(index).unwrap_or(0);
        (b.x + 1 + index % cols, top + index / cols)
    };
    let counter = |c: &mut Canvas, text: String| {
        c.text(b.right() - text.len() as i32, b.y + 1, &text, TEXT);
    };
    match procedure.stage {
        Stage::Boot => {}
        Stage::Analysis => {
            // Two passes of a scanning beam leave the pattern ghosted behind them.
            let sweep = (procedure.t * 2.0).fract();
            let pass = if procedure.t < 0.5 { 0 } else { 1 };
            let beam = b.x + 1 + (sweep * cols as f32) as i32;
            for index in 0..total {
                let (x, y) = cell_at(index);
                if x < beam || pass == 1 {
                    let glyph = pattern(x - b.x, y - top);
                    let fg = if pass == 1 && x < beam {
                        mix(GHOST, DIM, 0.4)
                    } else {
                        GHOST
                    };
                    c.put(x, y, glyph, fg);
                }
            }
            for y in top..top + rows {
                c.put(beam, y, '┃', HOT);
                c.put(beam - 1, y, '▐', mix(TEXT, GHOST, 0.4));
            }
            counter(c, format!("SCAN {}/2", pass + 1));
        }
        Stage::Calculation => {
            let done = ((procedure.t * total as f32) as usize).min(total);
            for index in 0..total {
                let (x, y) = cell_at(index);
                let glyph = pattern(x - b.x, y - top);
                if index < done {
                    let behind = done - index;
                    let fg = if behind <= 8 {
                        mix(TEXT, HOT, 1.0 - behind as f32 / 9.0)
                    } else {
                        TEXT
                    };
                    c.put(x, y, glyph, fg);
                } else if index == done {
                    let noise = hash(x, y, age as u32);
                    c.put(x, y, braille((noise & 0xFF) as u8), HOT);
                } else {
                    c.put(x, y, glyph, GHOST);
                }
            }
            counter(c, format!("{done:04}/{total:04}"));
        }
        Stage::Transfer => {
            // Rows lift away from the top, each one flaring as it goes.
            let gone = procedure.t * rows as f32;
            let leaving = gone as i32;
            let eaten = gone.fract();
            for index in 0..total {
                let (x, y) = cell_at(index);
                let row = y - top;
                if row < leaving {
                    continue;
                }
                let glyph = pattern(x - b.x, y - top);
                if row == leaving {
                    let column = (x - b.x - 1) as f32 / cols as f32;
                    if column < eaten {
                        continue;
                    }
                    c.put(x, y, glyph, mix(TEXT, HOT, 0.8));
                } else {
                    c.put(x, y, glyph, TEXT);
                }
            }
            let sent = ((procedure.t * total as f32) as usize).min(total);
            counter(c, format!("TX {sent:04}/{total:04}"));
        }
        Stage::Complete => counter(c, format!("{total:04} SENT")),
    }
    total
}

/// One braille cell of the woven pattern at block cell (x, y).
fn pattern(x: i32, y: i32) -> char {
    let mut bits = 0u8;
    for (dx, dy, bit) in BRAILLE {
        let gx = x * 2 + dx;
        let gy = y * 4 + dy;
        if weave(gx, gy) {
            bits |= bit;
        }
    }
    braille(bits)
}

const BRAILLE: [(i32, i32, u8); 8] = [
    (0, 0, 0x01),
    (0, 1, 0x02),
    (0, 2, 0x04),
    (1, 0, 0x08),
    (1, 1, 0x10),
    (1, 2, 0x20),
    (0, 3, 0x40),
    (1, 3, 0x80),
];

fn braille(bits: u8) -> char {
    char::from_u32(0x2800 + u32::from(bits)).unwrap_or(' ')
}

/// Diamonds on a checkerboard of dots, with the odd block flipped like data.
fn weave(gx: i32, gy: i32) -> bool {
    if (gx + gy) % 2 != 0 {
        return false;
    }
    let u = gx.rem_euclid(8) - 4;
    let v = gy.rem_euclid(8) - 4;
    let ring = u.abs() + v.abs();
    let block = hash(gx.div_euclid(8), gy.div_euclid(8), 0xDA7A);
    let on = match block % 4 {
        0 => ring == 2 || ring == 6,
        1 => ring == 4 || ring == 0,
        2 => ring <= 2 || ring == 6,
        _ => ring == 2 || ring == 4,
    };
    on != hash(gx, gy, 0x0B17).is_multiple_of(17)
}

fn footer(c: &mut Canvas, left: Bx, y: i32, layout: &Layout, age: u64) {
    let b = Bx {
        x: left.x,
        y,
        w: left.w,
        h: 3,
    };
    frame(c, b, ramp(age, 50, 30));
    let reveal = ramp(age, 90, 30);
    let name = "FLEET 0451";
    let version = "SW VERSION K4C.1STN.45C.4544.6";
    let name_x = b.right() - name.len() as i32;
    if b.x + 1 + version.len() as i32 + 2 < name_x {
        c.text(b.x + 1, y + 1, typed(version, reveal), DIM);
    }
    c.text_bold(name_x, y + 1, typed(name, reveal), TEXT);
    if layout.bottom + 1 < layout.h {
        let code = "CS8RF2TPS";
        c.text_bold(
            b.right() + 1 - code.len() as i32,
            b.bottom() + 1,
            typed(code, reveal),
            TEXT,
        );
    }
}

// ---------------------------------------------------------------- margins

fn margins(c: &mut Canvas, layout: &Layout, age: u64) {
    let reveal = ramp(age, 90, 50);
    if reveal <= 0.0 {
        return;
    }
    let tall = layout.bottom - layout.top;
    // Vertical code up the left edge, read bottom to top.
    if layout.gutter >= 4 && tall >= 16 {
        let length = (tall / 2).min(SPINE.chars().count() as i32);
        let start = layout.mid() + length / 2;
        let shown = typed(SPINE, reveal);
        for (index, ch) in shown.chars().take(length as usize).enumerate() {
            c.put(1, start - index as i32, ch, DIM);
        }
    }
    if layout.gutter >= 4 && tall >= 16 {
        marker(c, 1, layout.top + tall * 18 / 100, '1');
        marker(c, layout.w - 3, layout.top + tall * 14 / 100, '2');
    }
    // Stubs tie the columns together at mid height.
    let y = layout.mid();
    let columns: Vec<Bx> = [layout.left, layout.logs, layout.nav]
        .into_iter()
        .flatten()
        .collect();
    if tall >= 16 {
        for pair in columns.windows(2) {
            for x in pair[0].right() + 1..pair[1].x {
                c.put(x, y, '─', DIM);
            }
        }
    }
    // Small print under the panels.
    if layout.bottom + 1 < layout.h {
        if let Some(nav) = layout.nav {
            c.text(nav.x + 1, layout.bottom + 1, typed("LINKED", reveal), DIM);
            if layout.bottom + 2 < layout.h && nav.w >= 16 {
                marker(c, nav.x + nav.w / 5, layout.bottom + 2, '3');
            }
        }
        if let Some(logs) = layout.logs
            && layout.bottom + 2 < layout.h
        {
            let ack = "13 ACK ◂━";
            let x = logs.right() - 4;
            c.text(x, layout.bottom + 2, typed(ack, reveal), DIM);
        }
    }
}

fn marker(c: &mut Canvas, x: i32, y: i32, digit: char) {
    c.put(x, y, '•', TEXT);
    c.put_on(x + 1, y, digit, INK, TEXT);
    c.bold(x + 1, y);
}

// ---------------------------------------------------------------- the slab

/// "Transfer complete", unfolding from a hairline across the middle and folding back.
fn slab(c: &mut Canvas, ticks: u64, blocks: usize) {
    let width = (c.w - 4).min(56);
    if width < 12 || c.h < 7 {
        return;
    }
    let wide = ramp(ticks, 0, 8) * (1.0 - ramp(ticks, 142, 8));
    let open = ramp(ticks, 8, 6) * (1.0 - ramp(ticks, 134, 8));
    let centre_x = c.w / 2;
    let centre_y = c.h / 2;
    if open <= 0.0 {
        let half = (wide * width as f32 / 2.0) as i32;
        for x in centre_x - half..centre_x + half {
            c.put(x, centre_y, '━', HOT);
        }
        return;
    }
    let height = ((7.0 * open).round() as i32).max(1);
    let b = Bx {
        x: centre_x - width / 2,
        y: centre_y - height / 2,
        w: width,
        h: height,
    };
    for y in b.y..=b.bottom() {
        for x in b.x..=b.right() {
            c.put_on(x, y, ' ', INK, GLASS);
        }
    }
    if height < 7 {
        return;
    }
    let edges = [
        (b.x, b.y, '┏'),
        (b.right(), b.y, '┓'),
        (b.x, b.bottom(), '┗'),
        (b.right(), b.bottom(), '┛'),
    ];
    for x in b.x + 1..b.right() {
        c.put(x, b.y, '━', INK);
        c.put(x, b.bottom(), '━', INK);
    }
    for y in b.y + 1..b.bottom() {
        c.put(b.x, y, '┃', INK);
        c.put(b.right(), y, '┃', INK);
    }
    for (x, y, ch) in edges {
        c.put(x, y, ch, INK);
    }
    let reveal = ramp(ticks, 16, 24);
    c.text_bold(b.x + 3, b.y + 1, typed("TRANSFER COMPLETE", reveal), INK);
    c.text(
        b.x + 3,
        b.y + 2,
        typed("FLEET 0451  UNIT 7C", reveal),
        mix(INK, GLASS, 0.45),
    );
    let detail = format!("{blocks} BLOCKS SENT   CHECKSUM OK");
    let detail = if detail.chars().count() as i32 + 6 <= width {
        detail
    } else {
        format!("{blocks} SENT")
    };
    c.text(b.x + 3, b.y + 3, typed(&detail, ramp(ticks, 30, 24)), INK);
    // The same barcode as the title bar, printing as a receipt.
    let printed = ramp(ticks, 44, 30);
    let reach = b.x + 3 + (printed * (width - 6) as f32) as i32;
    for x in b.x + 3..reach {
        c.put(
            x,
            b.y + 5,
            BARS[(hash(x, 1, 0xBA5C) >> 4) as usize % BARS.len()],
            INK,
        );
    }
    // A square that blinks once a second, the terminal waiting on nothing.
    if ticks >= 40 && (ticks / 30).is_multiple_of(2) {
        c.put(b.right() - 3, b.y + 1, '■', INK);
    }
}

/// While the slab is up, the rest of the glass sinks back.
fn backdrop(c: &mut Canvas, ticks: u64) {
    let sink = 0.6 * ramp(ticks, 4, 10) * (1.0 - ramp(ticks, 132, 14));
    if sink <= 0.0 {
        return;
    }
    for y in 0..c.h {
        for x in 0..c.w {
            if let Some(cell) = c.cell(x, y) {
                if let Color::Rgb(r, g, b) = cell.fg {
                    cell.set_fg(color(mix((r, g, b), (0, 0, 0), sink)));
                }
                if let Color::Rgb(r, g, b) = cell.bg {
                    cell.set_bg(color(mix((r, g, b), (0, 0, 0), sink)));
                }
            }
        }
    }
}

// ---------------------------------------------------------------- glass effects

/// An interference band rolls down the glass every ten seconds.
fn roll(c: &mut Canvas, age: u64) {
    const PERIOD: u64 = 600;
    const TRAVEL: u64 = 200;
    let local = age % PERIOD;
    if local >= TRAVEL || age < BOOT {
        return;
    }
    let band = local as f32 / TRAVEL as f32 * (c.h as f32 + 8.0) - 4.0;
    for y in 0..c.h {
        let near = 1.0 - (y as f32 - band).abs() / 2.5;
        if near <= 0.0 {
            continue;
        }
        for x in 0..c.w {
            if let Some(cell) = c.cell(x, y)
                && let Color::Rgb(r, g, b) = cell.fg
            {
                cell.set_fg(color(mix((r, g, b), HOT, 0.35 * near)));
            }
        }
    }
}

/// Every few seconds a strip of rows jumps sideways for a fraction of a second.
fn tear(c: &mut Canvas, age: u64) {
    if age < BOOT || c.h < 2 {
        return;
    }
    let window = (age / 200 % 100_000) as i32;
    let local = age % 200;
    let roll = hash(window, 7, 0x7EA2);
    let start = 30 + u64::from(roll % 140);
    let length = 6 + u64::from((roll >> 8) % 8);
    let Some(t) = local.checked_sub(start) else {
        return;
    };
    if t >= length {
        return;
    }
    let rows = 1 + (roll >> 12) % 3;
    let first = ((roll >> 16) % c.h.unsigned_abs()) as i32;
    for row in 0..rows as i32 {
        let jig = hash(window, (t / 2) as i32 + row * 7, 0x51D3);
        let size = 1 + (jig % 6) as i32;
        let shift = if jig & 0x100 == 0 { size } else { -size };
        shift_row(c, first + row, shift);
    }
}

fn shift_row(c: &mut Canvas, y: i32, shift: i32) {
    if y < 0 || y >= c.h {
        return;
    }
    let row: Vec<Cell> = (0..c.w)
        .map(|x| c.cell(x, y).map(|cell| cell.clone()).unwrap_or_default())
        .collect();
    for x in 0..c.w {
        let from = x - shift;
        let Some(cell) = c.cell(x, y) else {
            continue;
        };
        if from < 0 || from >= row.len() as i32 {
            cell.reset();
            continue;
        }
        *cell = row[from as usize].clone();
        if let Color::Rgb(r, g, b) = cell.fg {
            cell.set_fg(color(mix((r, g, b), HOT, 0.3)));
        }
    }
}

/// The scene comes up like a tube warming: a hairline across the middle that
/// splits and opens to the edges.
fn power_on(c: &mut Canvas, age: u64) {
    if age >= 16 {
        return;
    }
    let mid = c.h / 2;
    if age < 6 {
        let half = (c.w as f32 / 2.0 * (age + 1) as f32 / 6.0) as i32;
        for x in c.w / 2 - half..c.w / 2 + half {
            c.put(x, mid, '━', HOT);
        }
        return;
    }
    let t = (age - 6) as f32 / 10.0;
    let reach = (t * c.h as f32 / 2.0) as i32;
    let fg = mix(HOT, DIM, t);
    for y in [mid - reach, mid + reach] {
        for x in 0..c.w {
            if c.blank(x, y) {
                c.put(x, y, '─', fg);
            }
        }
    }
}

// ---------------------------------------------------------------- helpers

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    let channel =
        |from: u8, to: u8| (f32::from(from) + (f32::from(to) - f32::from(from)) * t).round() as u8;
    (channel(a.0, b.0), channel(a.1, b.1), channel(a.2, b.2))
}

fn color(rgb: Rgb) -> Color {
    Color::Rgb(rgb.0, rgb.1, rgb.2)
}

fn hash(x: i32, y: i32, n: u32) -> u32 {
    let mut mixed = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA6B)
        ^ n.wrapping_mul(0xC2B2_AE35);
    mixed ^= mixed >> 16;
    mixed = mixed.wrapping_mul(0x7FEB_352D);
    mixed ^= mixed >> 15;
    mixed
}

fn hash01(x: i32, y: i32, n: u32) -> f32 {
    (hash(x, y, n) & 0xFFFF) as f32 / 65535.0
}
