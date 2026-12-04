//! A refinery field tablet copying a sensor log into a sealed ledger, on a
//! gold LCD.
//!
//! The top holds a certification notice beside a small logo and a hatched
//! strip, then the file's copyright comment beside a big V tile. Under that
//! the log fills two columns of timestamped readings over a huge ghost page
//! number, and a framed ledger on the right takes a copy of each one. A footer
//! names the company; a badge and a serial run along the bottom.
//!
//! Each reading, a moment after it's logged, lifts out of its column and flies
//! into the ledger trailing light. Once a page, a copy lands garbled: it blinks
//! flagged until it's sent again. When the page is full a stamp slams PAGE nn
//! SEALED onto the ledger and the tile inverts, then a wipe clears the page and
//! the ghost number rolls on to the next. Only the ghost, the tile, the strip,
//! the badge, the flagged copy and the stamp paint a background.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::kit::{Bx, Canvas, Rgb, frame, glyph, hash, mix, ramp, recolor, typed};

/// Text and readings.
const GOLD: Rgb = (255, 198, 92);
/// Secondary text, the copied rows.
const BRASS: Rgb = (196, 140, 52);
/// Frames and rules.
const UMBER: Rgb = (104, 66, 22);
/// The ghost page number, and its soft edge.
const GHOST: Rgb = (58, 34, 8);
const HAZE: Rgb = (34, 20, 5);
/// Flights, the newest row, the glare.
const LUMEN: Rgb = (255, 238, 196);
/// Type on gold.
const PITCH: Rgb = (22, 13, 3);

const COMPANY: &str = "VALENCE PETROCHEMICAL";
const SERIAL: &str = "VLF-8K2Q-77MR-QX0D-HJ4N";
const NOTICE: [&str; 2] = [
    "ONLY CL-7 CERTIFIED SITE OFFICERS AND GRADE 5 INSPECTORS ARE",
    "ALLOWED TO HANDLE, OPEN OR SHUT DOWN THIS DEVICE.",
];
const COMMENT: [&str; 5] = [
    "/* COPYRIGHT (C) VALENCE PETROCHEMICAL - ALL RIGHTS RESERVED",
    " * COPYING THIS FILE BY ANY MEANS WITHOUT LEAVE IS PROHIBITED",
    " * PROPRIETARY AND CONFIDENTIAL",
    " * WRITTEN BY R. HALLORAN <HALLORAN@VLNC-OPS.NET>, OCTOBER 2058",
    " */",
];

/// The tablet wakes: frames, the notice, the comment, the tile.
const BOOT: u64 = 120;
/// One page, from its first reading to the next page's.
const PAGE: u64 = 1800;
/// The readings arrive evenly across this.
const FILL: u64 = 1500;
/// A reading lifts this long after it's logged, and flies this long.
const LIFT: u64 = 30;
const FLIGHT: u64 = 20;
/// A garbled copy is sent again this long after it lands.
const RECHECK: u64 = 80;
/// The stamp, its slam, and the wipe after.
const SEAL: u64 = 1590;
const SLAM: u64 = 10;
const WIPE: u64 = 1710;
const WIPED: u64 = 1770;

pub(crate) fn paint(buf: &mut Buffer, area: Rect, age: u64) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let mut c = Canvas::new(buf, area);
    let layout = Layout::new(c.w, c.h);
    let page = Page::at(age);
    let book = Book::new(&layout, page.n);
    ghost(&mut c, &layout, &page, age);
    shell(&mut c, &layout, age);
    if let Some(t) = page.t {
        log(&mut c, &layout, &book, t);
        if let Some(b) = layout.ledger {
            ledger(&mut c, b, &book, cleared(&layout, t), t);
        }
        flights(&mut c, &layout, &book, t);
        if let Some(b) = layout.ledger {
            stamp(&mut c, b, page.n, cleared(&layout, t), t);
        }
        wipe(&mut c, &layout, t);
    }
    if let Some(b) = layout.tile {
        tile(&mut c, b, &page, age);
    }
    glare(&mut c, age);
}

// ---------------------------------------------------------------- the page

struct Page {
    /// Ticks into the current page; none while the tablet wakes.
    t: Option<u64>,
    n: u64,
}

impl Page {
    fn at(age: u64) -> Self {
        match age.checked_sub(BOOT) {
            Some(since) => Self {
                t: Some(since % PAGE),
                n: since / PAGE,
            },
            None => Self { t: None, n: 0 },
        }
    }
}

/// The number the ghost shows for page `n`.
fn number(n: u64) -> u64 {
    (7 + n) % 100
}

/// What a page holds: `slots` readings, laid down the columns in turn, and
/// which copy lands garbled.
struct Book {
    n: u64,
    slots: i32,
    rows: i32,
    garbled: Option<i32>,
    /// How many rows the ledger shows.
    shelf: i32,
}

impl Book {
    fn new(layout: &Layout, n: u64) -> Self {
        let rows = layout.rows.max(1);
        let slots = (rows * layout.columns.len() as i32).max(1);
        let shelf = layout.ledger.map_or(0, |b| b.h - 2);
        let garbled = (shelf >= 6 && slots >= 12)
            .then(|| slots / 5 + (hash(n as i32, 0, 0x6A5B) % (slots as u32 / 2)) as i32);
        Self {
            n,
            slots,
            rows,
            garbled,
            shelf,
        }
    }

    fn logged(&self, k: i32) -> u64 {
        k as u64 * FILL / self.slots as u64
    }

    fn lift(&self, k: i32) -> u64 {
        self.logged(k) + LIFT
    }

    fn landed(&self, k: i32) -> u64 {
        self.lift(k) + FLIGHT
    }

    /// When the garbled copy goes again, and lands.
    fn resent(&self) -> Option<(u64, u64)> {
        let k = self.garbled?;
        let at = self.landed(k) + RECHECK;
        Some((at, at + FLIGHT))
    }

    /// How many copies have landed by `t`.
    fn shelved(&self, t: u64) -> i32 {
        (0..self.slots).filter(|&k| self.landed(k) <= t).count() as i32
    }

    /// The first copy the ledger shows, once `count` have landed.
    fn top(&self, count: i32) -> i32 {
        (count - self.shelf).max(0)
    }

    /// Reading `k`: its clock, and the figures when it's more than a time mark.
    fn reading(&self, k: i32) -> (String, Option<String>) {
        let n = self.n as i32;
        let secs = self.n as u32 * 600 + 17 + k as u32 * 4 + hash(k, n, 0x71E) % 3;
        let clock = format!("{:02}:{:02}", secs / 60 % 60, secs % 60);
        let roll = hash(k, n, 0x4EAD);
        if roll % 10 < 3 {
            return (clock, None);
        }
        let whole = [0, 0, 0, 1, 2, 3, 4][(roll >> 4) as usize % 7];
        let digit = |shift: u32| (hash(k, n, 0xD161) >> shift) % 10;
        let figures = format!(
            "{whole}.{:05}  {} . {} {} {} {}",
            (roll >> 8) % 100_000,
            digit(0),
            digit(4),
            digit(8),
            digit(12),
            digit(16)
        );
        (clock, Some(figures))
    }

    /// How reading `k` shows in column `col`: the first column leaves the
    /// clock off its figures.
    fn logline(&self, k: i32, col: usize) -> String {
        match self.reading(k) {
            (clock, None) => clock,
            (_, Some(figures)) if col == 0 => figures,
            (clock, Some(figures)) => format!("{clock} {figures}"),
        }
    }

    /// How reading `k` shows in the ledger: always with its clock.
    fn copy(&self, k: i32) -> String {
        match self.reading(k) {
            (clock, None) => clock,
            (clock, Some(figures)) => format!("{clock} {figures}"),
        }
    }
}

/// `text` with its figures scrambled, turning over as `t` goes.
fn scramble(text: &str, k: i32, t: u64) -> String {
    text.chars()
        .enumerate()
        .map(|(i, ch)| {
            if !ch.is_ascii_digit() {
                return ch;
            }
            let roll = hash(i as i32, k, (t / 4) as u32);
            match roll % 7 {
                0 => '#',
                1 => '?',
                _ => char::from(b'0' + (roll >> 8) as u8 % 10),
            }
        })
        .collect()
}

// ---------------------------------------------------------------- layout

struct Layout {
    w: i32,
    /// The outer frame.
    shell: Bx,
    /// The notice's rows.
    notice: Vec<i32>,
    /// Rules across the shell.
    rules: Vec<i32>,
    /// The comment's rows, and the tile beside it.
    comment: Option<Bx>,
    tile: Option<Bx>,
    /// The rows the log and the ledger share.
    data: Bx,
    /// The x of each log column.
    columns: Vec<i32>,
    rows: i32,
    ledger: Option<Bx>,
    footer: Option<i32>,
    /// The badge and serial under the shell.
    base: Option<i32>,
}

impl Layout {
    fn new(w: i32, h: i32) -> Self {
        let shell = Bx {
            x: 0,
            y: 0,
            w,
            h: if h >= 12 { h - 2 } else { h },
        };
        let mut layout = Self {
            w,
            shell,
            notice: Vec::new(),
            rules: Vec::new(),
            comment: None,
            tile: None,
            data: Bx {
                x: 1,
                y: 1,
                w: (w - 2).max(0),
                h: (shell.h - 2).max(0),
            },
            columns: vec![2],
            rows: (shell.h - 2).max(0),
            ledger: None,
            footer: None,
            base: (h >= 12).then_some(h - 2),
        };
        if w < 30 || shell.h < 8 {
            return layout;
        }
        let mut y = 1;
        layout.notice = if shell.h >= 22 { vec![1, 2] } else { vec![1] };
        y += layout.notice.len() as i32;
        layout.rules.push(y);
        y += 1;
        // The comment only when it leaves the log a good run of rows.
        if shell.h >= 30 {
            layout.comment = Some(Bx {
                x: 2,
                y,
                w: w - 4,
                h: 6,
            });
            if w >= 90 {
                layout.tile = Some(Bx {
                    x: shell.right() - 2 - 22,
                    y,
                    w: 22,
                    h: 6,
                });
            }
            y += 6;
            layout.rules.push(y);
            y += 1;
        }
        let footer = shell.bottom() - 1;
        layout.footer = Some(footer);
        layout.rules.push(footer - 1);
        layout.data = Bx {
            x: 1,
            y,
            w: w - 2,
            h: (footer - 1 - y).max(0),
        };
        let wide = match w {
            w if w >= 100 => (w * 24 / 100).clamp(30, 40),
            w if w >= 64 => 30,
            _ => 0,
        };
        let mut right = shell.right() - 2;
        if wide > 0 && layout.data.h >= 5 {
            let b = Bx {
                x: shell.right() - 1 - wide,
                y: layout.data.y,
                w: wide,
                h: layout.data.h,
            };
            layout.ledger = Some(b);
            right = b.x - 2;
        }
        // The log's columns: the second takes the clock too, so it's wider.
        let room = right - 2;
        layout.columns = if room >= 20 + 4 + 26 {
            vec![2, 2 + (room / 2).max(24)]
        } else {
            vec![2]
        };
        layout.rows = layout.data.h;
        layout
    }

    /// The log's side of the data rows: everything left of the ledger.
    fn log_area(&self) -> Bx {
        let right = self.ledger.map_or(self.shell.right() - 1, |b| b.x - 1);
        Bx {
            x: self.data.x,
            y: self.data.y,
            w: right - self.data.x,
            h: self.data.h,
        }
    }
}

// ---------------------------------------------------------------- the shell

fn shell(c: &mut Canvas, layout: &Layout, age: u64) {
    let s = layout.shell;
    frame(c, s, UMBER, ramp(age, 0, 50));
    let drawn = ramp(age, 20, 30);
    for &y in &layout.rules {
        let reach = s.x + 1 + ((s.w - 2) as f32 * drawn) as i32;
        for x in s.x + 1..reach.min(s.right()) {
            c.put(x, y, '─', UMBER);
        }
        if drawn >= 1.0 {
            c.put(s.x, y, '├', UMBER);
            c.put(s.right(), y, '┤', UMBER);
        }
    }
    if age < 10 {
        return;
    }
    // The notice, beside the logo; the hatched strip on the right.
    let strip = (s.w / 4).clamp(0, 34);
    let strip_x = s.right() - 2 - strip;
    if let Some(&y) = layout.notice.first() {
        logo(c, 2, y, layout.notice.len() as i32);
        let x = 7;
        let room = (strip_x - 2 - x).max(0) as usize;
        for (i, (&y, line)) in layout.notice.iter().zip(NOTICE).enumerate() {
            let shown = words(line, room);
            let reveal = ramp(age, 12 + i as u64 * 12, 30);
            c.text(x, y, typed(&shown, reveal), BRASS);
        }
        if strip >= 8 && age >= 30 {
            hatch(c, strip_x, y, strip - 3);
            c.put_on(s.right() - 3, y, '█', GOLD, GOLD);
        }
    }
    if let Some(b) = layout.comment {
        let right = layout.tile.map_or(b.right(), |tile| tile.x - 2);
        let room = (right - b.x).max(0) as usize;
        for (i, line) in COMMENT.iter().enumerate() {
            let start = 40 + i as u64 * 14;
            let shown: String = line.chars().take(room).collect();
            let fg = if age < start + 24 { LUMEN } else { GOLD };
            c.text(b.x, b.y + i as i32, typed(&shown, ramp(age, start, 14)), fg);
        }
    }
    if let Some(y) = layout.footer {
        let reveal = ramp(age, 80, 30);
        c.text(
            s.x + 2,
            y,
            typed(&format!("{COMPANY} 2061-2074"), reveal),
            GOLD,
        );
    }
    if let Some(y) = layout.base
        && age >= 90
    {
        badge(c, 1, y);
        let x = layout.w - 2 - SERIAL.len() as i32;
        if x > 18 {
            c.text(x, y, SERIAL, BRASS);
        }
    }
}

/// As many of `line`'s words as fit in `room` columns.
fn words(line: &str, room: usize) -> String {
    let mut out = String::new();
    for word in line.split(' ') {
        let len = out.chars().count();
        let more = word.chars().count() + usize::from(len > 0);
        if len + more > room {
            break;
        }
        if len > 0 {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

/// The logo: a V cut out of a gold block, `rows` high.
fn logo(c: &mut Canvas, x: i32, y: i32, rows: i32) {
    for row in 0..rows {
        for k in 0..4 {
            c.put_on(x + k, y + row, ' ', PITCH, BRASS);
        }
    }
    if rows >= 2 {
        c.put_on(x, y, '╲', PITCH, BRASS);
        c.put_on(x + 3, y, '╱', PITCH, BRASS);
        c.put_on(x + 1, y + 1, '╲', PITCH, BRASS);
        c.put_on(x + 2, y + 1, '╱', PITCH, BRASS);
    } else {
        c.put_on(x + 1, y, '╲', PITCH, BRASS);
        c.put_on(x + 2, y, '╱', PITCH, BRASS);
    }
}

/// A gold strip hatched in dark, like a security print.
fn hatch(c: &mut Canvas, x: i32, y: i32, w: i32) {
    for k in 0..w {
        let ch = ['╱', '╲', '▞', '▚', '╳'][hash(k, 0, 0x4A7C) as usize % 5];
        c.put_on(x + k, y, ch, PITCH, GOLD);
    }
}

/// The standard's badge: CL in gold, 7 boxed beside it, and the word.
fn badge(c: &mut Canvas, x: i32, y: i32) {
    for (k, ch) in " CL ".chars().enumerate() {
        c.put_on(x + k as i32, y, ch, PITCH, GOLD);
        c.bold(x + k as i32, y);
    }
    c.put(x + 4, y, '▕', GOLD);
    c.text_bold(x + 5, y, "7", GOLD);
    c.put(x + 6, y, '▏', GOLD);
    c.text(x + 8, y, "STANDARD", BRASS);
}

/// The big tile: a V of two parallel strokes, gold on dark, over a dark band
/// that names it. While a page is sealed it inverts and says so.
fn tile(c: &mut Canvas, b: Bx, page: &Page, age: u64) {
    let shown = ramp(age, 60, 40);
    if shown <= 0.0 {
        return;
    }
    let sealed = page.t.is_some_and(|t| (SEAL + SLAM..WIPE).contains(&t));
    let (face, ink) = if sealed { (PITCH, GOLD) } else { (GOLD, PITCH) };
    let rows = (b.h as f32 * shown).ceil() as i32;
    let art = b.h - 1;
    // The V: two stripes down each side, meeting at the bottom.
    let inner = b.w - 2;
    let stroke = |cx: i32, py: i32| -> bool {
        let depth = (art * 2) as f32;
        let along = py as f32 / depth;
        let half = inner as f32 / 2.0;
        let edge = (half - 1.0) * (1.0 - along);
        let d = (cx as f32 + 0.5 - half).abs();
        let gap = edge - d;
        (0.0..1.6).contains(&gap) || (2.6..4.2).contains(&gap)
    };
    for row in 0..rows.min(art) {
        for k in 0..b.w {
            let (x, y) = (b.x + k, b.y + row);
            if k == 0 || k == b.w - 1 {
                c.put_on(x, y, ' ', ink, face);
                continue;
            }
            let (top, bottom) = (stroke(k - 1, row * 2), stroke(k - 1, row * 2 + 1));
            let (fg, bg) = (
                if top { ink } else { face },
                if bottom { ink } else { face },
            );
            c.put_on(x, y, '▀', fg, bg);
        }
    }
    if rows >= b.h {
        let y = b.bottom();
        for k in 0..b.w {
            c.put_on(b.x + k, y, ' ', face, ink);
        }
        let label = if sealed { "S E A L E D" } else { "L E D G E R" };
        let x = b.x + (b.w - label.len() as i32) / 2;
        for (k, ch) in label.chars().enumerate() {
            c.put_on(x + k as i32, y, ch, face, ink);
            c.bold(x + k as i32, y);
        }
    }
}

// ---------------------------------------------------------------- the ghost

/// The page number, huge and faint behind the log, swaying a little like a
/// reflection; between pages it rolls up to the next.
fn ghost(c: &mut Canvas, layout: &Layout, page: &Page, age: u64) {
    let area = layout.log_area();
    if area.h < 6 || area.w < 24 || age < 40 {
        return;
    }
    // A pixel is `s` half-rows tall and `s` cells wide: about square.
    let s = ((area.h * 2) * 7 / 10 / 7).min(area.w / 12).max(1);
    let digit_w = 6 * s;
    let tall = 7 * s;
    let shown = number(page.n);
    let next = number(page.n + 1);
    let roll = page.t.map_or(0.0, |t| ramp(t, WIPE + 20, 60));
    let lift = (roll * (tall + 2 * s) as f32) as i32;
    let sway = ((age as f32 * 0.004).sin() * 2.0).round() as i32;
    let x0 = area.x + (area.w - 2 * digit_w + s) / 2 + sway;
    let y0 = (area.y * 2) + (area.h * 2 - tall) / 2;
    let reveal = ramp(age, 40, 60);
    let core = |hx: i32, hy: i32| -> bool {
        // Half-row `hy` from the top of the screen, cell `hx`.
        let (value, top) = if hy < y0 - lift + tall + s {
            (shown, y0 - lift)
        } else if lift > 0 {
            (next, y0 - lift + tall + 2 * s)
        } else {
            return false;
        };
        let (dx, dy) = (hx - x0, hy - top);
        if dx < 0 || dy < 0 || dy >= tall {
            return false;
        }
        let digit = dx / digit_w;
        let px = (dx % digit_w) / s;
        if digit > 1 || px >= 5 {
            return false;
        }
        let ch = char::from(b'0' + ((value / if digit == 0 { 10 } else { 1 }) % 10) as u8);
        glyph(ch).is_some_and(|g| g[(dy / s) as usize] & (0b10000 >> px) != 0)
    };
    let tone = |hx: i32, hy: i32| -> Option<Rgb> {
        if core(hx, hy) {
            Some(GHOST)
        } else if core(hx - 1, hy) || core(hx + 1, hy) || core(hx, hy - 1) || core(hx, hy + 1) {
            Some(HAZE)
        } else {
            None
        }
    };
    let bottom = area.y + ((area.h as f32) * reveal) as i32;
    for y in area.y..bottom.min(area.y + area.h) {
        for x in area.x..area.x + area.w {
            match (tone(x, y * 2), tone(x, y * 2 + 1)) {
                (Some(top), Some(low)) if top == low => c.put_on(x, y, ' ', top, top),
                (Some(top), Some(low)) => c.put_on(x, y, '▀', top, low),
                (Some(top), None) => c.put(x, y, '▀', top),
                (None, Some(low)) => c.put(x, y, '▄', low),
                (None, None) => {}
            }
        }
    }
}

// ---------------------------------------------------------------- the log and the ledger

/// The log: readings down the first column, then the next, each typed in and
/// lit while it's new.
fn log(c: &mut Canvas, layout: &Layout, book: &Book, t: u64) {
    let edge = cleared(layout, t);
    for k in 0..book.slots {
        let logged = book.logged(k);
        if t < logged {
            break;
        }
        let col = (k / book.rows) as usize;
        let Some(&x) = layout.columns.get(col) else {
            break;
        };
        let y = layout.data.y + k % book.rows;
        if y < edge {
            continue;
        }
        let line = book.logline(k, col);
        let fg = match t - logged {
            age if age < 12 => LUMEN,
            // It glows again as its copy lifts off.
            age if (LIFT..LIFT + 10).contains(&age) => LUMEN,
            _ => GOLD,
        };
        c.text(x, y, typed(&line, ramp(t, logged, 8)), fg);
    }
}

/// The ledger: the copies that have landed, newest at the bottom once it's
/// full. The garbled one blinks flagged until its second copy lands.
fn ledger(c: &mut Canvas, b: Bx, book: &Book, edge: i32, t: u64) {
    frame(c, b, BRASS, 1.0);
    if book.shelf < 1 {
        return;
    }
    let count = book.shelved(t);
    let top = book.top(count);
    let width = (b.w - 4).max(0) as usize;
    for k in top..count {
        let y = b.y + 1 + (k - top);
        if y < edge {
            continue;
        }
        let since = t - book.landed(k);
        let copy: String = book.copy(k).chars().take(width).collect();
        let garbled = book.garbled == Some(k);
        let resent = book.resent();
        match resent {
            Some((_, back)) if garbled && t < back => {
                let text = scramble(&copy, k, t);
                // Flagged: a slow blink, once a second.
                if (t - book.landed(k)) % 60 < 30 {
                    for x in b.x + 1..b.right() {
                        c.put_on(x, y, ' ', PITCH, GOLD);
                    }
                    for (i, ch) in text.chars().enumerate() {
                        c.put_on(b.x + 2 + i as i32, y, ch, PITCH, GOLD);
                    }
                } else {
                    c.text(b.x + 2, y, &text, GOLD);
                }
                c.put(b.x, y, '≠', LUMEN);
            }
            Some((_, back)) if garbled && t < back + 30 => {
                c.text(b.x + 2, y, &copy, LUMEN);
            }
            _ => {
                let fg = if since < 14 { LUMEN } else { BRASS };
                c.text(b.x + 2, y, &copy, fg);
            }
        }
    }
}

/// The copies in the air: each flies from its row in the log to its row in
/// the ledger, easing in and out, with two fading copies trailing it.
fn flights(c: &mut Canvas, layout: &Layout, book: &Book, t: u64) {
    let Some(b) = layout.ledger else {
        return;
    };
    if t >= WIPED || book.shelf < 1 {
        return;
    }
    let mut trips: Vec<(i32, u64, bool)> = (0..book.slots)
        .filter(|&k| (book.lift(k)..book.landed(k)).contains(&t))
        .map(|k| (k, book.lift(k), book.garbled == Some(k)))
        .collect();
    if let (Some(k), Some((at, back))) = (book.garbled, book.resent())
        && (at..back).contains(&t)
    {
        trips.push((k, at, false));
    }
    for (k, at, garbled) in trips {
        let col = (k / book.rows) as usize;
        let Some(&sx) = layout.columns.get(col) else {
            continue;
        };
        let sy = layout.data.y + k % book.rows;
        // Where it lands: its own row while that's on the shelf, else the
        // bottom one.
        let count = book.shelved(t).max(k + 1);
        let row = (k - book.top(count)).clamp(0, book.shelf - 1);
        let (dx, dy) = (b.x + 2, b.y + 1 + row);
        let copy: String = book.copy(k).chars().take((b.w - 4) as usize).collect();
        let text = if garbled { scramble(&copy, k, t) } else { copy };
        for (lag, fg) in [(0.16, UMBER), (0.08, BRASS), (0.0, LUMEN)] {
            let p = ((t - at) as f32 / FLIGHT as f32 - lag).clamp(0.0, 1.0);
            if lag > 0.0 && p <= 0.0 {
                continue;
            }
            let e = p * p * (3.0 - 2.0 * p);
            let x = (sx as f32 + (dx - sx) as f32 * e).round() as i32;
            // A slight arc, up and over.
            let arc = (p * std::f32::consts::PI).sin() * 2.0;
            let y = (sy as f32 + (dy - sy) as f32 * e - arc).round() as i32;
            if lag > 0.0 {
                // The trail only lights what's empty, so it doesn't smear
                // the log it passes over.
                for (i, ch) in text.chars().enumerate() {
                    if c.blank(x + i as i32, y) {
                        c.put(x + i as i32, y, ch, fg);
                    }
                }
            } else {
                c.text(x, y, &text, fg);
            }
        }
    }
}

/// The seal: an outline slams down onto the ledger from wide, then the stamp
/// sits there, gold, until the wipe.
fn stamp(c: &mut Canvas, b: Bx, n: u64, edge: i32, t: u64) {
    if !(SEAL..WIPED).contains(&t) || b.w < 22 || b.h < 7 {
        return;
    }
    let label = format!("PAGE {:02} SEALED", number(n));
    let w = (label.len() as i32 + 6).min(b.w - 2);
    let (x, y) = (b.x + (b.w - w) / 2, b.y + (b.h - 3) / 2);
    if y < edge {
        return;
    }
    if t < SEAL + SLAM {
        let grow = ((1.0 - ramp(t, SEAL, SLAM)) * 8.0).round() as i32;
        let outline = Bx {
            x: x - grow,
            y: y - grow / 3,
            w: w + grow * 2,
            h: 3 + (grow / 3) * 2,
        };
        frame(c, outline, LUMEN, 1.0);
        return;
    }
    for row in 0..3 {
        for k in 0..w {
            c.put_on(x + k, y + row, ' ', PITCH, GOLD);
        }
    }
    for k in 1..w - 1 {
        c.put_on(x + k, y, '▀', PITCH, GOLD);
        c.put_on(x + k, y + 2, '▄', PITCH, GOLD);
    }
    let lx = x + (w - label.len() as i32) / 2;
    for (k, ch) in label.chars().enumerate() {
        c.put_on(lx + k as i32, y + 1, ch, PITCH, GOLD);
        c.bold(lx + k as i32, y + 1);
    }
}

/// The row the wipe has cleared down to: rows above it stay empty.
fn cleared(layout: &Layout, t: u64) -> i32 {
    let d = layout.data;
    d.y + (ramp(t, WIPE, WIPED - WIPE) * (d.h + 1) as f32) as i32
}

/// The wipe between pages: a bright rule runs down the data rows, and nothing
/// above it is drawn.
fn wipe(c: &mut Canvas, layout: &Layout, t: u64) {
    if !(WIPE..WIPED).contains(&t) {
        return;
    }
    let d = layout.data;
    let edge = cleared(layout, t);
    if edge < d.y + d.h {
        for x in d.x..d.x + d.w {
            c.put(x, edge, '━', LUMEN);
        }
    }
}

// ---------------------------------------------------------------- the glass

/// A soft glare drifting across the glass on a slant.
fn glare(c: &mut Canvas, age: u64) {
    const PERIOD: u64 = 1500;
    let travel = c.w as f32 + c.h as f32 * 2.2 + 40.0;
    let at = (age % PERIOD) as f32 / PERIOD as f32 * travel - 20.0;
    recolor(c, |x, y, rgb| {
        let d = (x as f32 + y as f32 * 2.2 - at).abs();
        if d >= 10.0 {
            rgb
        } else {
            mix(rgb, LUMEN, 0.1 * (1.0 - d / 10.0))
        }
    });
}
