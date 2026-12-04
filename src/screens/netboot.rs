//! A generator unit's console booting over the network, on cyan glass.
//!
//! The left side is two panes of figures: the memory the boot image is being
//! written into, and the live socket it arrives on. The right side has a
//! slanted outline wordmark over a band of throughput bars, and under them the
//! boot log beside a ledger of packets. Function keys run along the bottom.
//!
//! Each image comes in block by block, drawn as hash marks under LOADING.
//! Partway through, the transfer stalls: the bars flatline, timeouts pile up
//! as amber Ts, and the note in the corner says there's an issue with loading
//! content. F6 presses itself, the lost blocks are fetched again, and the load
//! finishes. A checksum sweep runs down the memory pane, the kernel starts, and
//! the log collapses like a tube switching off before the next image. Only
//! the rows being written, scanned or swept, the refetch and the pressed key
//! paint a background.

use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;

use super::kit::{Bx, Canvas, Rgb, frame, glyph, hash, hash01, mix, ramp, recolor, typed};

/// Glints, the newest of anything, the sweep's text.
const FOAM: Rgb = (214, 252, 255);
/// Text and figures.
const CYAN: Rgb = (92, 214, 226);
/// Secondary text and frames.
const TEAL: Rgb = (44, 140, 152);
/// Rules, empty slots, the idle bars.
const DEEP: Rgb = (18, 66, 74);
/// The background under the row being written.
const WELL: Rgb = (5, 30, 36);
/// Timeouts: the one warm colour.
const AMBER: Rgb = (255, 184, 72);
/// Type on a lit key.
const SOOT: Rgb = (4, 16, 18);

const WORD: &str = "ARMATURE";
const SERVER: &str = "10.0.6.2";

/// The power-on: the tube opens and the frames trace in.
const BOOT: u64 = 90;
/// One image, from the first broadcast to the next.
const CYCLE: u64 = 1560;
/// The transfer starts.
const LOADING: u64 = 140;
/// Ticks of transfer, the stall aside.
const ACTIVE: f32 = 600.0;
/// From the stall: the timeouts pile up, F6 goes down, the lost blocks come
/// back, and the transfer moves on.
const TIMEOUTS: u64 = 92;
const NETCOR: u64 = 100;
const REFETCH: u64 = 112;
const REFETCHED: u64 = 152;
const STALL: u64 = 160;
const LOADED: u64 = LOADING + ACTIVE as u64 + STALL;
const VERIFY: u64 = 1040;
const VERIFIED: u64 = 1200;
/// The kernel takes over and the log switches off.
const JUMP: u64 = 1400;
const JUMPED: u64 = 1440;

pub(crate) fn paint(buf: &mut Buffer, area: Rect, age: u64) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let mut c = Canvas::new(buf, area);
    let layout = Layout::new(c.w, c.h);
    let run = Run::at(age);
    let image = Image::new(run.n);
    let load = Load::new(layout.cells(), &image);
    if let Some(b) = layout.memory {
        memory(&mut c, b, &run, &load, &image, age);
    }
    if let Some(b) = layout.socket {
        socket(&mut c, b, &run, &load, age);
    }
    if let Some(b) = layout.header {
        header(&mut c, b, &layout, &run, &load, &image, age);
    }
    if let Some(b) = layout.body {
        body(&mut c, b, &layout, &run, &load, &image, age);
    }
    keys(&mut c, &layout, &run, &load, age);
    roll(&mut c, age);
    if age < 26 {
        let whole = Bx {
            x: 0,
            y: 0,
            w: c.w,
            h: c.h,
        };
        tube(&mut c, whole, ramp(age, 0, 26));
    }
}

// ---------------------------------------------------------------- the run

/// Where the scene is: ticks into the current image's cycle, none during the
/// power-on, and which image this is.
struct Run {
    t: Option<u64>,
    n: u64,
}

impl Run {
    fn at(age: u64) -> Self {
        match age.checked_sub(BOOT) {
            Some(since) => Self {
                t: Some(since % CYCLE),
                n: since / CYCLE,
            },
            None => Self { t: None, n: 0 },
        }
    }
}

/// The image this cycle loads: what the server handed out, and where it
/// stalls.
struct Image {
    host: u32,
    /// How far into the transfer the stall comes, 0 to 1.
    stall: f32,
    /// How many blocks the stall loses.
    run: i32,
    bytes: u64,
    version: String,
}

impl Image {
    fn new(n: u64) -> Self {
        let roll = hash(n as i32, 0, 0xB007);
        Self {
            host: 100 + roll % 120,
            stall: 0.3 + 0.3 * hash01(n as i32, 1, 0xB007),
            run: 5 + ((roll >> 8) % 4) as i32,
            bytes: 11_000_000 + u64::from(roll % 900_000) * 4,
            version: format!("4.9.{}", 100 + (roll >> 12) % 60),
        }
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    /// Before the transfer, after it, or during the power-on.
    Quiet,
    Moving,
    /// Timeouts, before F6.
    Stalled,
    /// F6 is down and the lost blocks come back.
    Recovering,
}

#[derive(Clone, Copy, PartialEq)]
enum Block {
    Pending,
    Timeout,
    /// Landed this many ticks ago.
    Landed(u64),
}

/// The transfer over `cells` hash marks: it runs evenly, stalls for a while
/// at `stall_at` and loses `run` marks there, then gets them back.
struct Load {
    cells: i32,
    stall_at: i32,
    run: i32,
    per: f32,
}

impl Load {
    fn new(cells: i32, image: &Image) -> Self {
        let cells = cells.max(8);
        let run = image.run.min(cells / 4).max(1);
        Self {
            cells,
            stall_at: ((cells - run) as f32 * image.stall) as i32,
            run,
            per: ACTIVE / (cells - run) as f32,
        }
    }

    fn stall(&self) -> u64 {
        LOADING + (self.stall_at as f32 * self.per) as u64
    }

    fn lost(&self, i: i32) -> bool {
        (self.stall_at..self.stall_at + self.run).contains(&i)
    }

    /// When mark `i` lands for good.
    fn landed(&self, i: i32) -> u64 {
        let stall = self.stall();
        if i < self.stall_at {
            LOADING + (i as f32 * self.per) as u64
        } else if self.lost(i) {
            let step = (REFETCHED - REFETCH) as f32 / self.run as f32;
            stall + REFETCH + ((i - self.stall_at) as f32 * step) as u64
        } else {
            stall + STALL + ((i - self.stall_at - self.run) as f32 * self.per) as u64
        }
    }

    /// When a lost mark's timeout shows.
    fn timed_out(&self, i: i32) -> u64 {
        let step = (TIMEOUTS - 8) / self.run as u64;
        self.stall() + 8 + (i - self.stall_at) as u64 * step
    }

    fn block(&self, i: i32, t: u64) -> Block {
        let landed = self.landed(i);
        if t >= landed {
            Block::Landed(t - landed)
        } else if self.lost(i) && t >= self.timed_out(i) {
            Block::Timeout
        } else {
            Block::Pending
        }
    }

    fn phase(&self, t: u64) -> Phase {
        let stall = self.stall();
        match t {
            t if !(LOADING..LOADED).contains(&t) => Phase::Quiet,
            t if t < stall || t >= stall + STALL => Phase::Moving,
            t if t < stall + NETCOR => Phase::Stalled,
            _ => Phase::Recovering,
        }
    }

    /// How many marks are in, 0 to `cells`.
    fn count(&self, t: u64) -> i32 {
        (0..self.cells)
            .filter(|&i| matches!(self.block(i, t), Block::Landed(_)))
            .count() as i32
    }

    fn timeouts(&self, t: u64) -> i32 {
        (0..self.cells)
            .filter(|&i| self.block(i, t) == Block::Timeout)
            .count() as i32
    }

    /// The block number a mark stands for.
    fn number(&self, i: i32) -> i32 {
        1 + i * 37
    }

    /// Throughput at `t`, 0 to 1, with some grain to it.
    fn rate(&self, t: u64, grain: f32) -> f32 {
        match self.phase(t) {
            Phase::Moving => 0.52 + 0.4 * grain,
            Phase::Recovering if t >= self.stall() + REFETCH => 0.8 + 0.2 * grain,
            Phase::Recovering | Phase::Stalled => 0.0,
            Phase::Quiet => 0.05 * grain,
        }
    }
}

// ---------------------------------------------------------------- layout

struct Layout {
    w: i32,
    h: i32,
    /// The memory the image goes into, top left.
    memory: Option<Bx>,
    /// The socket it comes in on, under that.
    socket: Option<Bx>,
    /// The wordmark, the note and the bars.
    header: Option<Bx>,
    /// The log and the ledger.
    body: Option<Bx>,
    /// The wordmark's letter pitch, or 0 for the plain title.
    pitch: i32,
    bars: i32,
}

/// The wordmark's rows: a 7-pixel letter with its ring is nine pixels high.
const WORD_ROWS: i32 = 5;

impl Layout {
    fn new(w: i32, h: i32) -> Self {
        let mut layout = Self {
            w,
            h,
            memory: None,
            socket: None,
            header: None,
            body: None,
            pitch: 0,
            bars: 0,
        };
        // The keys take the row over the hint.
        let floor = if h >= 12 { h - 3 } else { h - 1 };
        let left = if w >= 100 && h >= 24 { w * 28 / 100 } else { 0 };
        if left > 0 {
            let top = (floor + 1) * 56 / 100;
            layout.memory = Some(Bx {
                x: 1,
                y: 0,
                w: left,
                h: top,
            });
            if floor + 1 - top >= 6 {
                layout.socket = Some(Bx {
                    x: 1,
                    y: top,
                    w: left,
                    h: floor + 1 - top,
                });
            }
        }
        let x = if left > 0 { left + 2 } else { 1 };
        let width = w - 1 - x;
        if width < 20 || floor < 4 {
            return layout;
        }
        let inner = width - 4;
        let span = |pitch: i32| WORD.len() as i32 * pitch + WORD_ROWS - 1;
        layout.pitch = match () {
            _ if h < 28 => 0,
            _ if inner >= span(8) => 8,
            _ if inner >= span(7) => 7,
            _ => 0,
        };
        layout.bars = if h >= 36 { 3 } else { 2 };
        let mut tall = if layout.pitch > 0 {
            WORD_ROWS + 3 + layout.bars
        } else {
            3 + layout.bars
        };
        if floor + 1 - tall < 5 {
            // Short: the bars give way, then the header goes.
            layout.bars = 1;
            tall = 4;
            if floor + 1 - tall < 4 {
                layout.body = Some(Bx {
                    x,
                    y: 0,
                    w: width,
                    h: floor + 1,
                });
                return layout;
            }
        }
        layout.header = Some(Bx {
            x,
            y: 0,
            w: width,
            h: tall,
        });
        layout.body = Some(Bx {
            x,
            y: tall,
            w: width,
            h: floor + 1 - tall,
        });
        layout
    }

    /// The ledger's width inside the body, or 0 when there's no room.
    fn ledger(&self) -> i32 {
        match self.body {
            Some(b) if b.w >= 90 => (b.w * 36 / 100).clamp(28, 44),
            _ => 0,
        }
    }

    /// The log's width inside the body.
    fn log_w(&self) -> i32 {
        let ledger = self.ledger();
        self.body
            .map_or(0, |b| b.w - 4 - if ledger > 0 { ledger + 1 } else { 0 })
    }

    /// The hash-mark grid: columns and rows.
    fn grid(&self) -> (i32, i32) {
        let Some(b) = self.body else {
            return (8, 1);
        };
        let cols = ((self.log_w() - 4) / 2).clamp(4, 36);
        let rows = ((b.h - 8) / 2).clamp(1, 12);
        (cols, rows)
    }

    fn cells(&self) -> i32 {
        let (cols, rows) = self.grid();
        cols * rows
    }
}

// ---------------------------------------------------------------- the left panes

/// Seconds since launch as minutes and seconds, the way the panes stamp
/// things.
fn stamp(age: u64) -> String {
    let secs = age / 60;
    format!("{:02}.{:02}", secs / 60 % 60, secs % 60)
}

/// A figure for a cell of a pane: a digit, or a dot most of the time.
fn figure(x: i32, y: i32, n: u32) -> char {
    let roll = hash(x, y, n);
    if roll % 5 < 2 {
        char::from(b'0' + (roll >> 8) as u8 % 10)
    } else {
        '.'
    }
}

/// The memory the image is written into, a row for each slice of it. Rows
/// fill as their blocks land; the stall's rows go amber; the checksum sweep
/// runs down them and marks each one OK.
fn memory(c: &mut Canvas, b: Bx, run: &Run, load: &Load, image: &Image, age: u64) {
    frame(c, b, TEAL, ramp(age, 20, 60));
    let rows = b.h - 4;
    let inner = b.w - 4;
    if rows < 1 || inner < 20 || age < 50 {
        return;
    }
    let reveal = ramp(age, 50, 40);
    let t = run.t;
    let digits = ((inner - 8 - 7) / 2).clamp(0, 10);
    let sweep = t.map(|t| ramp(t, VERIFY, VERIFIED - VERIFY));
    let swept = sweep.map_or(0, |s| (s * rows as f32) as i32);
    let sweeping = t.is_some_and(|t| (VERIFY..VERIFIED).contains(&t));
    for row in 0..rows {
        let y = b.y + 1 + row;
        if (row as f32) / rows as f32 > reveal {
            break;
        }
        let first = row * load.cells / rows;
        let last = ((row + 1) * load.cells / rows).max(first + 1);
        let blocks: Vec<Block> = (first..last)
            .map(|i| t.map_or(Block::Pending, |t| load.block(i, t)))
            .collect();
        let landed = blocks
            .iter()
            .filter(|b| matches!(b, Block::Landed(_)))
            .count();
        let fresh = blocks
            .iter()
            .filter_map(|b| match b {
                Block::Landed(since) => Some(*since),
                _ => None,
            })
            .min();
        let lost = blocks.contains(&Block::Timeout);
        let full = landed == blocks.len();
        let writing = landed > 0 && !full;
        let (fg, bg) = match () {
            _ if sweeping && row == swept => (FOAM, Some(mix(WELL, TEAL, 0.55))),
            _ if lost => (AMBER, None),
            _ if writing => (FOAM, Some(WELL)),
            _ if full && fresh.is_some_and(|since| since < 24) => (FOAM, None),
            _ if full => (CYAN, None),
            _ => (DEEP, None),
        };
        if let Some(bg) = bg {
            for x in b.x + 1..b.right() {
                c.put_on(x, y, ' ', fg, bg);
            }
        }
        let put = |c: &mut Canvas, x: i32, text: &str, fg: Rgb| {
            for (k, ch) in text.chars().enumerate() {
                let x = x + k as i32;
                match bg {
                    Some(bg) => c.put_on(x, y, ch, fg, bg),
                    None => c.put(x, y, ch, fg),
                }
            }
        };
        let seed = image.version.len() as u32 + run.n as u32 * 977;
        let value = if full || writing || lost {
            format!("0.{:05}", hash(row, 0, seed) % 100_000)
        } else {
            "·······".to_string()
        };
        put(c, b.x + 2, &value, fg);
        for k in 0..digits {
            // A row being written fills in from the left.
            let ch = if full
                || lost
                || (writing && (k as usize) < landed * digits as usize / blocks.len())
            {
                if lost && k % 3 == 1 {
                    'T'
                } else {
                    figure(row, k, seed)
                }
            } else {
                '·'
            };
            put(c, b.x + 11 + k * 2, &ch.to_string(), fg);
        }
        let tail = if row < swept
            || (!sweeping && sweep.is_some_and(|s| s >= 1.0) && t.is_some_and(|t| t < JUMPED))
        {
            " OK  ".to_string()
        } else if full {
            stamp(age.saturating_sub(fresh.unwrap_or(0)))
        } else {
            "--.--".to_string()
        };
        let tail_fg = if row < swept { FOAM } else { fg };
        put(c, b.right() - 6, &tail, tail_fg);
    }
    // The foot: where the image goes, and how much of it is in.
    let y = b.bottom() - 1;
    for x in b.x + 1..b.right() {
        c.put(x, y - 1, '─', DEEP);
    }
    let count = t.map_or(0, |t| load.count(t));
    let pages = format!("{}/{}", count * 85 / load.cells, 85);
    c.text(b.x + 2, y, typed("LOAD 12000000", reveal), TEAL);
    c.text(b.right() - 1 - pages.len() as i32, y, &pages, TEAL);
}

/// The socket the image arrives on: figures turning over, each at its own
/// pace, a scan line drifting down, and everything frozen while it stalls.
fn socket(c: &mut Canvas, b: Bx, run: &Run, load: &Load, age: u64) {
    frame(c, b, TEAL, ramp(age, 30, 60));
    let rows = b.h - 4;
    let inner = b.w - 4;
    if rows < 1 || inner < 20 || age < 60 {
        return;
    }
    let phase = run.t.map_or(Phase::Quiet, |t| load.phase(t));
    let stalled = phase == Phase::Stalled;
    // Frozen at the moment it stalled.
    let now = match (stalled, run.t) {
        (true, Some(t)) => age - (t - load.stall()),
        _ => age,
    };
    let digits = ((inner - 8 - 7) / 2).clamp(0, 10);
    let scan = (age / 9 % (rows as u64 + 6)) as i32;
    for row in 0..rows {
        let y = b.y + 1 + row;
        if (row as f32) / rows as f32 > ramp(age, 60, 40) {
            break;
        }
        let pace = 20 + hash(row, 0, 0x50C) % 70;
        let turn = (now / u64::from(pace)) as u32;
        let since = now % u64::from(pace);
        let fg = match () {
            _ if stalled => TEAL,
            _ if since < 6 => FOAM,
            _ if phase == Phase::Quiet => TEAL,
            _ => CYAN,
        };
        let bg = (row == scan && !stalled).then_some(WELL);
        let put = |c: &mut Canvas, x: i32, text: &str, fg: Rgb| {
            for (k, ch) in text.chars().enumerate() {
                match bg {
                    Some(bg) => c.put_on(x + k as i32, y, ch, fg, bg),
                    None => c.put(x + k as i32, y, ch, fg),
                }
            }
        };
        if let Some(bg) = bg {
            for x in b.x + 1..b.right() {
                c.put_on(x, y, ' ', fg, bg);
            }
        }
        put(
            c,
            b.x + 2,
            &format!("0.{:05}", hash(row, turn as i32, 0x50C) % 100_000),
            fg,
        );
        for k in 0..digits {
            let ch = figure(row * 31 + k, turn as i32, 0x50D);
            put(c, b.x + 11 + k * 2, &ch.to_string(), fg);
        }
        let mark = if stalled && row % 3 == 0 { " T   " } else { "" };
        if mark.is_empty() {
            put(c, b.right() - 6, &stamp(now - since), fg);
        } else {
            put(c, b.right() - 6, mark, AMBER);
        }
    }
    let y = b.bottom() - 1;
    for x in b.x + 1..b.right() {
        c.put(x, y - 1, '─', DEEP);
    }
    let peer = format!("PEER {SERVER}:69");
    c.text(b.x + 2, y, &peer, TEAL);
    let window = match phase {
        Phase::Stalled => "WIN 0".to_string(),
        Phase::Quiet => "IDLE".to_string(),
        _ => format!("WIN {}", 4 + hash(0, (age / 30) as i32, 0x3E) % 5),
    };
    let fg = if stalled { AMBER } else { TEAL };
    c.text(b.right() - 1 - window.len() as i32, y, &window, fg);
}

// ---------------------------------------------------------------- the header

/// The wordmark: heavy letters leaning right inside a thin outline, etched
/// in on the way up, with a glint that crosses them now and then. Returns its
/// width.
fn wordmark(c: &mut Canvas, x: i32, y: i32, pitch: i32, age: u64) -> i32 {
    let glyphs: Vec<[u8; 7]> = WORD.chars().filter_map(glyph).collect();
    let width = glyphs.len() as i32 * pitch;
    let stroke = |px: i32, py: i32| -> bool {
        let (letter, lx) = (px.div_euclid(pitch), px.rem_euclid(pitch) - 1);
        let ly = py - 1;
        let Some(glyph) = glyphs.get(letter as usize) else {
            return false;
        };
        (0..5).contains(&lx) && (0..7).contains(&ly) && glyph[ly as usize] & (0b10000 >> lx) != 0
    };
    // Strokes two pixels wide, for weight, where that doesn't close a gap.
    let heavy = |px: i32, py: i32| stroke(px, py) || (stroke(px - 1, py) && !stroke(px + 1, py));
    let etch = ramp(age, 30, 70) * (width + WORD_ROWS + 4) as f32;
    // The glint: a bright bar leaning against the letters, across in a second,
    // every nine seconds.
    let glint = (age > BOOT && age % 540 < 60)
        .then(|| -8.0 + (age % 540) as f32 / 60.0 * (width + 16) as f32);
    for row in 0..WORD_ROWS {
        let lean = WORD_ROWS - 1 - row;
        for col in 0..width {
            let at = col + lean;
            if at as f32 > etch {
                continue;
            }
            let mut face = if etch - (at as f32) < 3.0 { FOAM } else { CYAN };
            if let Some(g) = glint {
                // The bar leans the other way to the letters.
                let d = (at as f32 - row as f32 * 1.5 - g).abs();
                if d < 3.0 {
                    face = mix(FOAM, CYAN, d / 3.0);
                }
            }
            let pixel = |py: i32| -> Option<Rgb> { heavy(col, py).then_some(face) };
            let (x, y) = (x + at, y + row);
            match (pixel(row * 2), pixel(row * 2 + 1)) {
                (Some(top), Some(bottom)) if top == bottom => c.put(x, y, '█', top),
                (Some(top), Some(bottom)) => c.put_on(x, y, '▀', top, bottom),
                (Some(top), None) => c.put(x, y, '▀', top),
                (None, Some(bottom)) => c.put(x, y, '▄', bottom),
                (None, None) => {}
            }
        }
    }
    width + WORD_ROWS - 1
}

fn header(c: &mut Canvas, b: Bx, layout: &Layout, run: &Run, load: &Load, image: &Image, age: u64) {
    frame(c, b, TEAL, ramp(age, 10, 60));
    let mut y = b.y + 1;
    // Without room for the wordmark, the name in plain capitals: spaced out
    // when that still leaves room for the longest note beside it.
    let plain = if b.w - 4 >= WORD.len() as i32 * 2 - 1 + 2 + 27 {
        WORD.chars().map(String::from).collect::<Vec<_>>().join(" ")
    } else {
        WORD.to_string()
    };
    if layout.pitch > 0 {
        wordmark(c, b.x + 2, y, layout.pitch, age);
        y += WORD_ROWS;
    } else if b.h >= 4 {
        c.text_bold(b.x + 2, y, typed(&plain, ramp(age, 30, 40)), CYAN);
        y += 1;
    }
    // The note sits right-aligned on the row over the bars, or beside the
    // plain title.
    let note_y = if layout.pitch > 0 { y } else { b.y + 1 };
    let clear = if layout.pitch > 0 {
        0
    } else {
        plain.chars().count() as i32 + 1
    };
    if let Some((note, fg)) = note(run, load, image, age) {
        let x = b.right() - 1 - note.chars().count() as i32;
        if x > b.x + 2 + clear {
            c.text(x, note_y, &note, fg);
        }
    }
    if layout.pitch > 0 {
        y += 1;
    }
    let rows = (b.bottom() - y).min(layout.bars);
    if rows > 0 {
        bars(
            c,
            Bx {
                x: b.x + 2,
                y,
                w: b.w - 4,
                h: rows,
            },
            load,
            age,
        );
    }
    // A stall shakes the wordmark: a row slips sideways, tinted amber.
    let phase = run.t.map_or(Phase::Quiet, |t| load.phase(t));
    if phase == Phase::Stalled && layout.pitch > 0 && age % 40 < 4 {
        let row = b.y + 1 + (hash(0, (age / 40) as i32, 0x6A7) % WORD_ROWS as u32) as i32;
        let shove = if (age / 40).is_multiple_of(2) { 3 } else { -2 };
        slip(c, b, row, shove, AMBER, 0.85);
    }
}

/// Slides row `y` of `b`'s inside sideways by `shift`, tinting what moved
/// toward `tint`; what's outside the box stays put.
fn slip(c: &mut Canvas, b: Bx, y: i32, shift: i32, tint: Rgb, amount: f32) {
    let row: Vec<Cell> = (b.x + 1..b.right())
        .map(|x| c.cell(x, y).map(|cell| cell.clone()).unwrap_or_default())
        .collect();
    for (k, x) in (b.x + 1..b.right()).enumerate() {
        let from = k as i32 - shift;
        let Some(cell) = c.cell(x, y) else {
            continue;
        };
        match row.get(from as usize).filter(|_| from >= 0) {
            Some(source) => {
                *cell = source.clone();
                if let ratatui::style::Color::Rgb(r, g, b) = cell.fg {
                    cell.set_fg(super::kit::color(mix((r, g, b), tint, amount)));
                }
            }
            None => {
                cell.reset();
            }
        }
    }
}

/// The note in the header's corner: what the console thinks of the load.
fn note(run: &Run, load: &Load, image: &Image, age: u64) -> Option<(String, Rgb)> {
    if age < 70 {
        return None;
    }
    let Some(t) = run.t else {
        return Some(("powering up".to_string(), TEAL));
    };
    let stall = load.stall();
    Some(match load.phase(t) {
        Phase::Moving => (
            format!("loading content {}%", load.count(t) * 100 / load.cells),
            CYAN,
        ),
        Phase::Stalled => {
            // A slow pulse, once a second.
            let lit = (t - stall) % 60 < 36;
            (
                "issue with loading content".to_string(),
                if lit { AMBER } else { mix(AMBER, DEEP, 0.55) },
            )
        }
        Phase::Recovering => (format!("re-requesting {} blocks", load.run), FOAM),
        Phase::Quiet if t < 40 => ("looking for a server".to_string(), TEAL),
        Phase::Quiet if t < LOADING => (format!("leased 10.0.6.{}", image.host), TEAL),
        Phase::Quiet if t < VERIFIED => ("content loaded, checking it".to_string(), CYAN),
        Phase::Quiet if t < JUMP => ("image checks out".to_string(), CYAN),
        Phase::Quiet => ("kernel running".to_string(), TEAL),
    })
}

/// Throughput bars, oldest on the left, two columns a sample. The newest bar
/// is lit; a stall flatlines them in amber.
fn bars(c: &mut Canvas, b: Bx, load: &Load, age: u64) {
    if age < 60 {
        return;
    }
    const EIGHTHS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let samples = b.w / 2;
    let shown = (ramp(age, 60, 50) * samples as f32) as i32;
    for k in 0..samples.min(shown) {
        let back = (samples - 1 - k) as u64 * 3;
        let Some(then) = age.checked_sub(back) else {
            continue;
        };
        let was = Run::at(then);
        let grain = hash01(k, (then / 3) as i32, 0xBA5);
        let (rate, phase) = match was.t {
            Some(t) => (load.rate(t, grain), load.phase(t)),
            None => (0.05 * grain, Phase::Quiet),
        };
        let x = b.x + k * 2;
        let fg = match () {
            _ if k == samples - 1 => FOAM,
            _ if phase == Phase::Stalled => AMBER,
            _ if phase == Phase::Quiet => DEEP,
            _ => CYAN,
        };
        let height = rate * (b.h * 8) as f32;
        for row in 0..b.h {
            let y = b.bottom() - row;
            let fill = (height - (row * 8) as f32).clamp(0.0, 8.0) as usize;
            let ch = match fill {
                0 if row == 0 => '▁',
                0 => continue,
                n => EIGHTHS[n - 1],
            };
            c.put(x, y, ch, fg);
        }
    }
}

// ---------------------------------------------------------------- the body

/// A row of the log: a line, a row of the hash-mark grid, or the line under
/// the grid that says how the transfer is going.
enum Row {
    Line(String, Rgb),
    Grid(i32),
}

fn body(c: &mut Canvas, b: Bx, layout: &Layout, run: &Run, load: &Load, image: &Image, age: u64) {
    frame(c, b, TEAL, ramp(age, 20, 60));
    let ledger = layout.ledger();
    if ledger > 0 && b.h >= 4 {
        let x = b.right() - 1 - ledger;
        for y in b.y + 1..b.bottom() {
            c.put(x, y, '│', DEEP);
        }
        c.put(x, b.y, '┬', TEAL);
        c.put(x, b.bottom(), '┴', TEAL);
        packets(
            c,
            Bx {
                x: x + 2,
                y: b.y + 1,
                w: ledger - 2,
                h: b.h - 2,
            },
            load,
            age,
        );
    }
    let Some(t) = run.t else {
        return;
    };
    let log = Bx {
        x: b.x + 2,
        y: b.y + 1,
        w: layout.log_w(),
        h: b.h - 2,
    };
    if log.w < 12 || log.h < 1 {
        return;
    }
    if t >= JUMPED {
        // The kernel has the machine; the console waits with a cursor.
        if (t - JUMPED) % 60 < 30 {
            c.put(log.x, log.y, '▁', CYAN);
        }
        return;
    }
    let (cols, grid_rows) = layout.grid();
    let mut rows: Vec<Row> = Vec::new();
    for (at, line) in lines(image, t) {
        if t < at {
            break;
        }
        let reveal = ramp(t, at, 10);
        let fg = if t - at < 20 { FOAM } else { CYAN };
        let line = typed(&line, reveal).to_string();
        let grid = line == "LOADING:";
        for (k, part) in wrap(&line, log.w as usize).into_iter().enumerate() {
            let part = if k > 0 { format!("  {part}") } else { part };
            rows.push(Row::Line(part, fg));
        }
        if grid && t >= LOADING {
            for row in 0..grid_rows {
                rows.push(Row::Grid(row));
            }
            if let Some((line, fg)) = progress(load, t) {
                for part in wrap(&line, log.w as usize) {
                    rows.push(Row::Line(part, fg));
                }
            }
        }
    }
    // The newest rows stay in view; the oldest scroll off the top.
    let skip = rows.len().saturating_sub(log.h as usize);
    for (k, row) in rows.iter().skip(skip).enumerate() {
        let y = log.y + k as i32;
        match row {
            Row::Line(text, fg) => {
                c.text(log.x, y, text, *fg);
            }
            Row::Grid(row) => {
                for col in 0..cols {
                    let i = row * cols + col;
                    let x = log.x + 2 + col * 2;
                    match load.block(i, t) {
                        Block::Pending => c.put(x, y, '·', DEEP),
                        Block::Timeout => {
                            c.put(x, y, 'T', AMBER);
                            c.bold(x, y);
                        }
                        Block::Landed(since) if load.lost(i) && since < 6 => {
                            c.put_on(x, y, '━', SOOT, FOAM);
                        }
                        Block::Landed(since) if load.lost(i) && since < 40 => {
                            c.put(x, y, '━', FOAM);
                        }
                        Block::Landed(since) if since < 10 => c.put(x, y, '━', FOAM),
                        Block::Landed(_) => c.put(x, y, '━', CYAN),
                    }
                }
            }
        }
    }
    if t >= JUMP {
        tube(
            c,
            Bx {
                x: b.x + 1,
                y: b.y + 1,
                w: log.w + 2,
                h: b.h - 2,
            },
            1.0 - ramp(t, JUMP, JUMPED - JUMP),
        );
    }
}

/// The log's lines and when each goes up.
fn lines(image: &Image, t: u64) -> Vec<(u64, String)> {
    let host = format!("10.0.6.{}", image.host);
    let bytes = image.bytes;
    let mut lines = vec![
        (0, "BOOTP BROADCAST 1".to_string()),
        (20, "BOOTP BROADCAST 2".to_string()),
        (40, format!("DHCP CLIENT BOUND TO ADDRESS {host}")),
        (58, "USING GW0 ETHERNET DEVICE".to_string()),
        (
            76,
            format!("TFTP FROM SERVER {SERVER}; OUR IP ADDRESS IS {host}"),
        ),
        (94, "FILENAME 'GW600/UIMAGE'.".to_string()),
        (110, "LOAD ADDRESS: 0X12000000".to_string()),
        (126, "LOADING:".to_string()),
        (LOADED + 8, "DONE".to_string()),
        (
            LOADED + 22,
            format!("BYTES TRANSFERRED = {bytes} ({bytes:X} HEX)"),
        ),
        (
            LOADED + 46,
            "## BOOTING KERNEL FROM LEGACY IMAGE AT 12000000 ...".to_string(),
        ),
        (
            LOADED + 60,
            format!("   IMAGE NAME:   GW600-{}", image.version),
        ),
        (
            LOADED + 74,
            "   IMAGE TYPE:   ARM LINUX KERNEL IMAGE (LZ4 COMPRESSED)".to_string(),
        ),
        (
            LOADED + 88,
            format!(
                "   DATA SIZE:    {} BYTES = {:.1} MIB",
                bytes - 64,
                (bytes - 64) as f32 / 1_048_576.0
            ),
        ),
        (LOADED + 102, "   LOAD ADDRESS: 01080000".to_string()),
        (LOADED + 116, "   ENTRY POINT:  01080000".to_string()),
    ];
    // The checksum line grows its dots through the sweep, then says OK.
    let dots = (ramp(t, VERIFY, VERIFIED - VERIFY) * 12.0) as usize;
    let verdict = if t >= VERIFIED { " OK" } else { "" };
    lines.push((
        VERIFY,
        format!("   VERIFYING CHECKSUM {}{verdict}", ".".repeat(dots)),
    ));
    lines.extend([
        (
            VERIFIED + 16,
            "## RAMDISK START ADDR = 0X13A40000, LEN = 0X3C1200".to_string(),
        ),
        (
            VERIFIED + 32,
            "## FLAT DEVICE TREE START ADDR = 0X13E10000, LEN = 0X4C29".to_string(),
        ),
        (VERIFIED + 64, "STARTING KERNEL ...".to_string()),
    ]);
    lines
}

/// The line under the grid while the transfer runs.
fn progress(load: &Load, t: u64) -> Option<(String, Rgb)> {
    let stall = load.stall();
    let first = load.number(load.stall_at);
    match load.phase(t) {
        Phase::Moving => {
            let count = load.count(t);
            let speed = 1.3 + 0.4 * hash01(0, (t / 20) as i32, 0x5EED);
            Some((
                format!(
                    "RECEIVING BLOCK {} OF {}   {speed:.1} MIB/S",
                    load.number(count),
                    load.number(load.cells)
                ),
                TEAL,
            ))
        }
        Phase::Stalled => {
            let ts = load.timeouts(t);
            let marks = vec!["T"; ts as usize].join(" ");
            Some((
                format!("{marks}  TIMEOUT ON BLOCK {first}, RETRY {ts}"),
                AMBER,
            ))
        }
        Phase::Recovering if t < stall + REFETCH => Some((
            format!("NETCOR: RE-REQUESTING {} BLOCKS FROM {SERVER}", load.run),
            FOAM,
        )),
        Phase::Recovering => {
            let back = (load.stall_at..load.stall_at + load.run)
                .filter(|&i| matches!(load.block(i, t), Block::Landed(_)))
                .count();
            Some((
                format!("NETCOR: RECOVERED {back} OF {} BLOCKS", load.run),
                FOAM,
            ))
        }
        Phase::Quiet => None,
    }
}

/// Splits `line` at spaces into pieces no wider than `width`, keeping its
/// indent on every piece.
fn wrap(line: &str, width: usize) -> Vec<String> {
    let body = line.trim_start_matches(' ');
    let indent = line.len() - body.len();
    let width = width.saturating_sub(indent).max(4);
    let mut parts = vec![String::new()];
    for word in body.split(' ') {
        let len = parts.last().map_or(0, |last| last.chars().count());
        if len > 0 && len + 1 + word.chars().count() > width {
            parts.push(String::new());
        }
        let last = parts.last_mut().expect("never empty");
        if !last.is_empty() {
            last.push(' ');
        }
        last.extend(word.chars().take(width));
    }
    parts
        .into_iter()
        .map(|part| format!("{}{part}", " ".repeat(indent)))
        .collect()
}

/// The packet ledger, newest at the bottom, scrolling up: a row for each
/// packet in, quiet keepalives either side of the transfer, and through the
/// stall nothing but a row for each timeout, then one for each block fetched
/// again.
fn packets(c: &mut Canvas, b: Bx, load: &Load, age: u64) {
    if b.w < 20 || age < BOOT {
        return;
    }
    const EVERY: u64 = 6;
    let row = |n: u64| -> Option<(String, Rgb)> {
        let at = n * EVERY;
        let t = Run::at(at).t?;
        let window = t..t + EVERY;
        let lost = load.stall_at..load.stall_at + load.run;
        match load.phase(t) {
            Phase::Stalled => lost
                .clone()
                .find(|&i| window.contains(&load.timed_out(i)))
                .map(|i| {
                    (
                        format!("T  TIMEOUT {:>5}   {}", load.number(i), stamp(at)),
                        AMBER,
                    )
                }),
            Phase::Recovering => lost
                .clone()
                .find(|&i| window.contains(&load.landed(i)))
                .map(|i| {
                    (
                        format!("RECOVERED {:>5}   {}", load.number(i), stamp(at)),
                        FOAM,
                    )
                }),
            Phase::Moving => {
                let digits: String = (0..3)
                    .map(|d| format!(" {}", figure(n as i32, d, 0x1ED)))
                    .collect();
                Some((
                    format!(
                        "{:.5}{digits}   {}",
                        hash01(n as i32, 0, 0x1EE) * 1.4,
                        stamp(at)
                    ),
                    CYAN,
                ))
            }
            // Keepalives, now and then.
            Phase::Quiet => n
                .is_multiple_of(5)
                .then(|| (format!("0.00000 . . .   {}", stamp(at)), DEEP)),
        }
    };
    let mut y = b.bottom();
    let mut n = age / EVERY;
    let mut newest = true;
    let floor = n.saturating_sub(b.h as u64 * 4 + 60);
    while y >= b.y && n > floor {
        if let Some((text, fg)) = row(n) {
            let fg = match () {
                _ if newest && fg == CYAN => FOAM,
                _ if newest && fg == DEEP => TEAL,
                _ => fg,
            };
            let x = b.right() - text.chars().count() as i32;
            c.text(x.max(b.x), y, &text, fg);
            y -= 1;
            newest = false;
        }
        n -= 1;
    }
}

// ---------------------------------------------------------------- the keys

fn keys(c: &mut Canvas, layout: &Layout, run: &Run, load: &Load, age: u64) {
    if layout.h < 12 {
        return;
    }
    const LABELS: [&str; 10] = [
        "Help", "Menu", "View", "Edit", "Copy", "NetCor", "Mview", "Delete", "PullOn", "Quit",
    ];
    // F6 goes down for the refetch.
    let pressed = run.t.is_some_and(|t| {
        let at = load.stall() + NETCOR;
        (at..at + 24).contains(&t)
    });
    let y = layout.h - 2;
    let slot = (layout.w - 2) / 10;
    let reveal = ramp(age, 70, 30);
    for (i, label) in LABELS.iter().enumerate() {
        let x = 1 + i as i32 * slot;
        let after = c.text(x, y, typed(&format!("F{}", i + 1), reveal), TEAL);
        let room = slot - (after - x) - 1;
        if room < 5 || reveal < 1.0 {
            continue;
        }
        let shown: String = label.chars().take((room - 2) as usize).collect();
        if pressed && i == 5 {
            for k in 0..room {
                c.put_on(after + k, y, ' ', SOOT, CYAN);
            }
            c.text(after + 1, y, &shown, SOOT);
            for k in 0..room {
                c.bold(after + k, y);
            }
        } else {
            c.put(after, y, '▕', TEAL);
            c.text(after + 1, y, &shown, CYAN);
            c.put(after + room - 1, y, '▏', TEAL);
        }
    }
}

// ---------------------------------------------------------------- the glass

/// A faint bright band rolling down the glass, as a filmed tube shows.
fn roll(c: &mut Canvas, age: u64) {
    if c.h < 8 {
        return;
    }
    const PERIOD: u64 = 480;
    let travel = (c.h + 8) as f32;
    let centre = (age % PERIOD) as f32 / PERIOD as f32 * travel - 4.0;
    recolor(c, |_, y, rgb| {
        let d = (y as f32 - centre).abs();
        if d >= 3.0 {
            rgb
        } else {
            mix(rgb, FOAM, 0.16 * (1.0 - d / 3.0))
        }
    });
}

/// A tube opening or closing over `b`: shut (0) it's dark; it opens as a dot
/// that stretches into a bright line, and the line into the picture, squashed
/// toward the middle and washed bright until it's all the way open (1).
fn tube(c: &mut Canvas, b: Bx, open: f32) {
    if open >= 1.0 || b.w < 1 || b.h < 1 {
        return;
    }
    let across = (open / 0.3).min(1.0);
    let tall = ((open - 0.3) / 0.7).max(0.0);
    let rows: Vec<Vec<Cell>> = (b.y..=b.bottom())
        .map(|y| {
            (b.x..=b.right())
                .map(|x| c.cell(x, y).map(|cell| cell.clone()).unwrap_or_default())
                .collect()
        })
        .collect();
    let mid = (b.y + b.bottom()) as f32 / 2.0;
    let half = b.h as f32 / 2.0 * tall;
    for y in b.y..=b.bottom() {
        let d = y as f32 - mid;
        let source = if tall > 0.0 {
            (mid + d / tall).round() as i32 - b.y
        } else {
            -1
        };
        for x in b.x..=b.right() {
            let Some(cell) = c.cell(x, y) else {
                continue;
            };
            if d.abs() <= half + 0.5 && (0..b.h).contains(&source) {
                *cell = rows[source as usize][(x - b.x) as usize].clone();
            } else {
                cell.reset();
            }
        }
    }
    if tall > 0.0 {
        let wash = (1.0 - tall).powi(2);
        recolor(c, |x, y, rgb| {
            if x >= b.x && x <= b.right() && y >= b.y && y <= b.bottom() {
                mix(rgb, FOAM, wash)
            } else {
                rgb
            }
        });
    }
    if tall < 0.12 {
        let y = mid.round() as i32;
        let reach = (across * b.w as f32 / 2.0).max(0.5);
        let centre = b.x as f32 + b.w as f32 / 2.0;
        for x in b.x..=b.right() {
            let d = (x as f32 + 0.5 - centre).abs();
            if d <= reach {
                let fg = mix(FOAM, TEAL, d / reach.max(1.0));
                c.put(x, y, '━', fg);
            }
        }
    }
}
