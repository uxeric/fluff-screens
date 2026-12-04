//! A credit-cleaning terminal on ice-blue glass.
//!
//! On the left, the credit slot and a kernel log scrolling up beside it; on the
//! right, an outlined QUARANTINE title, network boot lines, and a band of dot
//! noise the scanner sweeps; under that, the scrub passes, the boot image's
//! details, and a drive spinning on the far right. Function keys run along the
//! bottom.
//!
//! The scene cleans one credit chip after another. A tainted chip slides into
//! the slot stamped QUARANTINED, its amount rolling like a slot machine. Six
//! scrub passes run while the disc spins up and the scan head cleans the dot
//! band behind it; the digits lock in one by one. Then the screen dims and a
//! dialog opens to say so, its OK presses itself, and the clean chip leaves for
//! the next. Only the chips, the dialog and the pressed keys paint a background.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::kit::{Canvas, Rgb, hash, hash01, mix, ramp, recolor, shift_row, typed};

/// The title, the scan head, the dialog's header bar.
const ICE: Rgb = (214, 236, 255);
/// Body text and live dots.
const BLUE: Rgb = (120, 176, 240);
/// Frames and quiet labels.
const STEEL: Rgb = (58, 104, 168);
/// Spent dots, empty gauges.
const DEEP: Rgb = (26, 48, 90);
/// The dialog's glass, dark enough to hide what's behind it.
const GLASS: Rgb = (7, 14, 30);
/// A clean chip.
const LIME: Rgb = (186, 236, 52);
/// A tainted one.
const SOUR: Rgb = (128, 160, 40);
/// Text on a chip.
const INK: Rgb = (14, 26, 6);
/// Text on the header bar.
const NAVY: Rgb = (8, 18, 40);

/// The boot: frames trace in, the title etches, the log races.
const BOOT: u64 = 120;
/// One chip, start to finish.
const CYCLE: u64 = 1500;
/// Inside a cycle: the chip arrives, six passes scrub it, the dialog opens and
/// waits, OK presses, the dialog closes, and the chip leaves.
const INTAKE: u64 = 90;
const PASS: u64 = 100;
const PASSES: [&str; 6] = [
    "CHECKSUM WALK",
    "SERIAL TRACE",
    "OWNER CHAIN",
    "TAINT SWEEP",
    "LEDGER REWRITE",
    "SEAL",
];
const SCANNED: u64 = INTAKE + PASS * PASSES.len() as u64;
const OPENED: u64 = SCANNED + 20;
const PRESS: u64 = 1050;
const CLOSE: u64 = PRESS + 12;
const CLOSED: u64 = CLOSE + 14;
const LEAVE: u64 = 1420;

pub(crate) fn paint(buf: &mut Buffer, area: Rect, age: u64) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let mut c = Canvas::new(buf, area);
    let wash = Wash::at(age);
    let credit = Credit::new(wash.n);
    let layout = Layout::new(c.w, c.h);
    if let Some(slot) = layout.slot {
        slot_chip(&mut c, slot, &wash, &credit, age);
    }
    if let Some(log) = layout.log {
        kernel_log(&mut c, log, age);
    }
    if let Some(top) = layout.top {
        header(&mut c, top, &wash, age);
    }
    if let Some(lower) = layout.lower {
        lower_panel(&mut c, lower, &wash, &credit, age);
    }
    keys(&mut c, &layout, age);
    if let Some(open) = wash.dialog() {
        dialog(&mut c, &layout, open, &wash, &credit, age);
    }
}

// ---------------------------------------------------------------- the wash

struct Wash {
    /// Ticks into the current chip's cycle; none during the boot.
    t: Option<u64>,
    /// Which chip this is, counting from the first.
    n: u64,
}

impl Wash {
    fn at(age: u64) -> Self {
        match age.checked_sub(BOOT) {
            Some(since) => Self {
                t: Some(since % CYCLE),
                n: since / CYCLE,
            },
            None => Self { t: None, n: 0 },
        }
    }

    /// The pass running and how far through it, while the scrub is on.
    fn pass(&self) -> Option<(usize, f32)> {
        let t = self.t?.checked_sub(INTAKE)?;
        (t < SCANNED - INTAKE).then(|| ((t / PASS) as usize, (t % PASS) as f32 / PASS as f32))
    }

    /// How far through the whole scrub, 0 to 1.
    fn scrub(&self) -> f32 {
        self.t.map_or(0.0, |t| ramp(t, INTAKE, SCANNED - INTAKE))
    }

    fn clean(&self) -> bool {
        self.t.is_some_and(|t| t >= SCANNED)
    }

    /// How open the dialog is, while it's up.
    fn dialog(&self) -> Option<f32> {
        let t = self.t?;
        if (SCANNED..CLOSED).contains(&t) {
            Some(if t < CLOSE {
                ramp(t, SCANNED, OPENED - SCANNED)
            } else {
                1.0 - ramp(t, CLOSE, CLOSED - CLOSE)
            })
        } else {
            None
        }
    }
}

/// Whose credit, and how much.
struct Credit {
    customer: String,
    amount: &'static str,
}

impl Credit {
    fn new(n: u64) -> Self {
        const AMOUNTS: [&str; 7] = [
            "50 000", "12 500", "75 000", "8 250", "120 000", "33 300", "9 999",
        ];
        let roll = hash(n as i32, 0, 0xC0DE);
        let letter = |shift: u32| char::from(b'A' + ((roll >> shift) % 26) as u8);
        Self {
            customer: format!("#{}{}{:06}", letter(3), letter(9), roll % 1_000_000),
            amount: AMOUNTS[(roll >> 17) as usize % AMOUNTS.len()],
        }
    }
}

// ---------------------------------------------------------------- layout

#[derive(Clone, Copy)]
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
    /// The credit slot, top left.
    slot: Option<Bx>,
    /// The kernel log under it.
    log: Option<Bx>,
    /// The title, the network lines and the scan band.
    top: Option<Bx>,
    /// The passes, the boot details and the drive.
    lower: Option<Bx>,
}

impl Layout {
    fn new(w: i32, h: i32) -> Self {
        let mut layout = Self {
            w,
            h,
            slot: None,
            log: None,
            top: None,
            lower: None,
        };
        // The function keys take the row over the hint.
        let floor = if h >= 12 { h - 3 } else { h - 1 };
        let left = if w >= 100 && h >= 24 { w * 31 / 100 } else { 0 };
        if left > 0 {
            layout.slot = Some(Bx {
                x: 1,
                y: 1,
                w: left,
                h: 9,
            });
            if floor - 11 >= 6 {
                layout.log = Some(Bx {
                    x: 1,
                    y: 11,
                    w: left,
                    h: floor - 11 + 1,
                });
            }
        }
        let x = if left > 0 { left + 2 } else { 1 };
        let width = w - 1 - x;
        if width < 20 || floor < 6 {
            return layout;
        }
        let split = if h >= 24 { h * 40 / 100 } else { floor / 2 + 1 };
        layout.top = Some(Bx {
            x,
            y: 0,
            w: width,
            h: split,
        });
        if floor - split >= 5 {
            layout.lower = Some(Bx {
                x,
                y: split,
                w: width,
                h: floor - split + 1,
            });
        }
        layout
    }
}

/// A frame that traces itself in from its top-left corner as `reveal` goes 0 to 1.
fn frame(c: &mut Canvas, b: Bx, fg: Rgb, reveal: f32) {
    if b.w < 2 || b.h < 2 {
        return;
    }
    let mut cells: Vec<(i32, i32, char)> = Vec::new();
    for x in b.x..=b.right() {
        cells.push((x, b.y, '─'));
    }
    for y in b.y..=b.bottom() {
        cells.push((b.right(), y, '│'));
    }
    for x in (b.x..=b.right()).rev() {
        cells.push((x, b.bottom(), '─'));
    }
    for y in (b.y..=b.bottom()).rev() {
        cells.push((b.x, y, '│'));
    }
    let shown = (cells.len() as f32 * reveal) as usize;
    for &(x, y, ch) in cells.iter().take(shown) {
        let ch = match (x == b.x, x == b.right(), y == b.y, y == b.bottom()) {
            (true, _, true, _) => '┌',
            (_, true, true, _) => '┐',
            (true, _, _, true) => '└',
            (_, true, _, true) => '┘',
            _ => ch,
        };
        c.put(x, y, ch, fg);
    }
}

// ---------------------------------------------------------------- the credit chip

/// How a chip is showing.
#[derive(Clone, Copy, PartialEq)]
enum Chip {
    /// Tainted: the amount rolls and the stamp is on; `settled` of the digits
    /// have locked in.
    Tainted {
        settled: f32,
    },
    Clean,
}

/// A lime chip `b.w` wide and seven rows deep, its barcode under it.
fn chip(c: &mut Canvas, b: Bx, state: Chip, credit: &Credit, n: u64, age: u64) {
    let bg = match state {
        Chip::Tainted { .. } => SOUR,
        Chip::Clean => LIME,
    };
    let faint = mix(INK, bg, 0.55);
    for y in b.y..b.y + 7 {
        for x in b.x..=b.right() {
            c.put_on(x, y, ' ', INK, bg);
        }
    }
    // The chain-link security print, top left.
    let print = (b.w / 3).clamp(4, 16);
    for row in 0..2 {
        for i in 0..print {
            let ch = if (i + row) % 2 == 0 { '╱' } else { '╲' };
            c.put_on(b.x + 1 + i, b.y + row, ch, faint, bg);
        }
    }
    let logo = "NOVACRED+";
    let lx = b.right() - logo.len() as i32;
    for (i, ch) in logo.chars().enumerate() {
        c.put_on(lx + i as i32, b.y, ch, INK, bg);
        c.bold(lx + i as i32, b.y);
    }
    let small = "BONDED CURRENCY";
    if b.w >= 34 {
        let sx = b.right() - small.len() as i32;
        for (i, ch) in small.chars().enumerate() {
            c.put_on(sx + i as i32, b.y + 1, ch, faint, bg);
        }
    }
    let on_chip = |c: &mut Canvas, x: i32, y: i32, text: &str, fg: Rgb| {
        for (i, ch) in text.chars().enumerate() {
            if x + (i as i32) < b.right() {
                c.put_on(x + i as i32, y, ch, fg, bg);
            }
        }
    };
    let customer = format!("▕CUSTOMER {}▏", credit.customer);
    on_chip(c, b.x + 1, b.y + 3, &customer, INK);
    on_chip(c, b.x + 1, b.y + 4, "BONDED LEDGER 7", faint);
    on_chip(c, b.x + 1, b.y + 5, "LATEST UPDATE", faint);
    // The amount, in big digits when there's room. A tainted chip's digits roll
    // until the scrub locks them in, the last ones last.
    let settled = match state {
        Chip::Tainted { settled } => settled,
        Chip::Clean => 1.0,
    };
    let digits: Vec<char> = credit
        .amount
        .chars()
        .enumerate()
        .map(|(i, ch)| {
            let lock = hash01(i as i32, n as i32, 0x10C) * 0.8 + 0.1;
            if ch == ' ' || settled >= lock {
                ch
            } else {
                char::from(b'0' + (hash(i as i32, (age / 3) as i32, 0x5107) % 10) as u8)
            }
        })
        .collect();
    let big_width: i32 = digits.iter().map(|ch| if *ch == ' ' { 2 } else { 4 }).sum();
    let left_text = 18;
    if b.w >= left_text + big_width + 5 {
        let mut x = b.right() - 3 - big_width;
        for ch in &digits {
            if *ch == ' ' {
                x += 2;
                continue;
            }
            big_digit(c, x, b.y + 3, *ch, bg);
            x += 4;
        }
        on_chip(c, b.right() - 2, b.y + 5, "CR", INK);
    } else {
        let amount: String = digits.iter().collect();
        let text = format!("{amount} CR");
        let x = b.right() - text.chars().count() as i32;
        if x > b.x + left_text {
            on_chip(c, x, b.y + 4, &text, INK);
            for i in 0..text.chars().count() as i32 {
                c.bold(x + i, b.y + 4);
            }
        }
    }
    // The barcode under the chip: it jitters while the chip is tainted.
    const BARS: [char; 6] = ['▌', '▐', '█', '▍', ' ', '▎'];
    let shake = match state {
        Chip::Tainted { .. } => (age / 4) as i32,
        Chip::Clean => 0,
    };
    for row in 0..2 {
        for x in b.x..=b.right() {
            let pick = hash(x - b.x + shake * 7, row + n as i32 * 3, 0xBA4C);
            c.put(x, b.y + 7 + row, BARS[pick as usize % BARS.len()], bg);
        }
    }
    match state {
        Chip::Tainted { .. } => {
            let stamp = " QUARANTINED ";
            let x = b.x + (b.w - stamp.len() as i32) / 2;
            for (i, ch) in stamp.chars().enumerate() {
                c.put_on(x + i as i32, b.y + 2, ch, LIME, INK);
                c.bold(x + i as i32, b.y + 2);
            }
        }
        Chip::Clean => {}
    }
}

/// One 3x5 digit in half-block pixels, three rows tall, ink on the chip.
fn big_digit(c: &mut Canvas, x: i32, y: i32, ch: char, bg: Rgb) {
    const DIGITS: [[u8; 5]; 10] = [
        [0b111, 0b101, 0b101, 0b101, 0b111],
        [0b010, 0b110, 0b010, 0b010, 0b111],
        [0b111, 0b001, 0b111, 0b100, 0b111],
        [0b111, 0b001, 0b111, 0b001, 0b111],
        [0b101, 0b101, 0b111, 0b001, 0b001],
        [0b111, 0b100, 0b111, 0b001, 0b111],
        [0b111, 0b100, 0b111, 0b101, 0b111],
        [0b111, 0b001, 0b010, 0b010, 0b010],
        [0b111, 0b101, 0b111, 0b101, 0b111],
        [0b111, 0b101, 0b111, 0b001, 0b111],
    ];
    let Some(glyph) = ch.to_digit(10).map(|d| DIGITS[d as usize]) else {
        return;
    };
    let lit = |col: i32, py: i32| -> bool {
        (0..5).contains(&py) && glyph[py as usize] & (0b100 >> col) != 0
    };
    for row in 0..3 {
        for col in 0..3 {
            let (top, bottom) = (lit(col, row * 2), lit(col, row * 2 + 1));
            let ch = match (top, bottom) {
                (true, true) => '█',
                (true, false) => '▀',
                (false, true) => '▄',
                (false, false) => ' ',
            };
            c.put_on(x + col, y + row, ch, INK, bg);
        }
    }
}

/// The slot: the chip slides in from the left, waits out its scrub, and
/// leaves the way it came once it's clean.
fn slot_chip(c: &mut Canvas, slot: Bx, wash: &Wash, credit: &Credit, age: u64) {
    let Some(t) = wash.t else {
        // Before the first chip, an empty slot.
        let reveal = ramp(age, 20, 60);
        frame(c, Bx { h: 7, ..slot }, DEEP, reveal);
        c.text(
            slot.x + 2,
            slot.y + 3,
            typed("AWAITING CREDIT", reveal),
            STEEL,
        );
        return;
    };
    let arrive = 1.0 - (1.0 - ramp(t, 0, 40)).powi(3);
    let leave = ramp(t, LEAVE, CYCLE - LEAVE).powi(2);
    let offset = ((1.0 - arrive + leave) * (slot.w + 4) as f32) as i32;
    let state = if wash.clean() {
        Chip::Clean
    } else {
        Chip::Tainted {
            settled: wash.scrub(),
        }
    };
    chip(
        c,
        Bx {
            x: slot.x - offset,
            ..slot
        },
        state,
        credit,
        wash.n,
        age,
    );
}

// ---------------------------------------------------------------- the kernel log

const LOG: [&str; 16] = [
    "DAD_INIT",
    "GE2D WORKQUEUE MONITOR START",
    "FRAME BUFFER MEMORY ASSIGNED AT PHY:0X06100000",
    "INIT FBDEV BPP IS :32",
    "CLEAR FRAMEBUFFER MEMORY",
    "DRD PROBE OK",
    "DRD_EXT_INIT",
    "VOUT2 INIT MODULE ENTER",
    "AMLVIDEO-000: V4L2 DEVICE REGISTERED AS VIDEO10",
    "AMLVIDEO-001: V4L2 DEVICE REGISTERED AS VIDEO11",
    "VIDEO CAPTURE BOARD VER 1.0 SUCC.",
    "SWITCH_VPU_MEM_PD: DI PRE OFF",
    "KEYS_DEVNO=F400000",
    "SECURITYKEY: DEVICE AML_KEYS CREATED",
    "IONVIDEO-000: V4L2 DEVICE REGISTERED AS VIDEO13",
    "UNIFYKEY: DEVICE UNIFYKEYS CREATED",
];

/// When log line `k` goes up: a burst through the boot, then steadier.
fn emitted(k: u64) -> u64 {
    if k < 30 { k * 4 } else { BOOT + (k - 30) * 24 }
}

/// How many log lines are up at `age`.
fn lines_at(age: u64) -> u64 {
    if age < BOOT {
        age / 4 + 1
    } else {
        30 + (age - BOOT) / 24 + 1
    }
}

/// Log line `k`: a kernel message, or a scrub note when it went up mid-scrub.
fn log_line(k: u64) -> String {
    let stamp = 1.612794 + k as f32 * 0.00731;
    let wash = Wash::at(emitted(k));
    let message = match wash.pass() {
        Some((pass, _)) if k.is_multiple_of(2) => {
            format!("SCRUB PASS {}: {}", pass + 1, PASSES[pass])
        }
        Some((pass, _)) => format!(
            "TAINT MAP 0X{:04X} CLEARED, {} LEFT",
            hash(k as i32, 1, 0x7A1) % 0xFFFF,
            PASSES.len() - pass - 1
        ),
        None => LOG[(k as usize * 7) % LOG.len()].to_string(),
    };
    format!("[ {stamp:.6}@0] {message}")
}

/// Splits `line` at spaces into pieces no wider than `width`.
fn wrap(line: &str, width: usize) -> Vec<String> {
    let mut parts = vec![String::new()];
    for word in line.split(' ') {
        let last = parts.last_mut().expect("never empty");
        let len = last.chars().count();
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
}

/// The log, right-aligned and scrolling up, with a row of hex along its foot.
fn kernel_log(c: &mut Canvas, b: Bx, age: u64) {
    frame(c, b, STEEL, ramp(age, 0, 70));
    if b.h < 4 {
        return;
    }
    let rows = b.h - 4;
    let count = lines_at(age);
    let inner = (b.w - 3).max(8) as usize;
    // Fill from the bottom up, newest first; a long line wraps onto a second
    // row, both right-aligned, as the kernel prints it.
    let mut y = b.y + rows;
    let mut k = count;
    while y > b.y && k > 0 {
        k -= 1;
        let line = log_line(k);
        // The newest line types itself in.
        let reveal = ramp(age, emitted(k), 8);
        let line = typed(&line, reveal);
        let fg = if k + 1 == count { ICE } else { BLUE };
        for part in wrap(line, inner).iter().rev() {
            if y <= b.y {
                break;
            }
            let x = b.right() - 1 - part.chars().count() as i32;
            c.text(x, y, part, fg);
            y -= 1;
        }
    }
    // The foot: hex words that turn over now and then, and a page counter.
    let y = b.bottom() - 1;
    for x in b.x + 1..b.right() {
        c.put(x, y - 1, '─', DEEP);
    }
    let mut x = b.x + 2;
    let page = format!("{}-90", 552 + age / 600);
    let stop = b.right() - 2 - page.len() as i32;
    let mut word = 0;
    while x + 9 < stop {
        let roll = hash(word, (age / 90) as i32, 0x4E7);
        c.text(x, y, &format!("{roll:08X}"), STEEL);
        x += 10;
        word += 1;
    }
    c.text(stop + 1, y, &page, STEEL);
}

// ---------------------------------------------------------------- the title and the scan band

/// 5x7 capitals for the title, drawn as outlines.
const FONT: [(char, [u8; 7]); 8] = [
    (
        'Q',
        [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
        ],
    ),
    (
        'U',
        [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
    ),
    (
        'A',
        [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
    ),
    (
        'R',
        [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
    ),
    (
        'N',
        [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
    ),
    (
        'T',
        [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
    ),
    (
        'I',
        [
            0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
    ),
    (
        'E',
        [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
    ),
];

/// Each letter is the ring of pixels just outside its strokes, 7 by 9, set 8
/// columns apart, or 7 where room is short.
const TITLE_ROWS: i32 = 5;

/// The title in outline, etched in left to right on the way in, with a bright
/// head where the etch is. Returns the columns it took.
fn title(c: &mut Canvas, x: i32, y: i32, word: &str, pitch: i32, age: u64) -> i32 {
    let glyphs: Vec<[u8; 7]> = word
        .chars()
        .filter_map(|ch| FONT.iter().find(|(k, _)| *k == ch).map(|(_, g)| *g))
        .collect();
    let width = glyphs.len() as i32 * pitch;
    let stroke = |px: i32, py: i32| -> bool {
        // Pixel coordinates within the word: each letter sits one pixel in.
        let (letter, lx) = (px.div_euclid(pitch), px.rem_euclid(pitch) - 1);
        let ly = py - 1;
        let Some(glyph) = glyphs.get(letter as usize) else {
            return false;
        };
        (0..5).contains(&lx) && (0..7).contains(&ly) && glyph[ly as usize] & (0b10000 >> lx) != 0
    };
    let ring = |px: i32, py: i32| -> bool {
        if stroke(px, py) {
            return false;
        }
        (-1..=1).any(|dy| (-1..=1).any(|dx| stroke(px + dx, py + dy)))
    };
    let etch = ramp(age, 10, 90) * (width + 4) as f32;
    for row in 0..TITLE_ROWS {
        for col in 0..width {
            if col as f32 > etch {
                continue;
            }
            let near = etch - col as f32;
            let fg = if near < 3.0 {
                mix(ICE, (255, 255, 255), 0.6)
            } else {
                ICE
            };
            let (top, bottom) = (ring(col, row * 2), ring(col, row * 2 + 1));
            let ch = match (top, bottom) {
                (true, true) => '█',
                (true, false) => '▀',
                (false, true) => '▄',
                (false, false) => continue,
            };
            c.put(x + col, y + row, ch, fg);
        }
    }
    width
}

fn header(c: &mut Canvas, b: Bx, wash: &Wash, age: u64) {
    frame(c, b, STEEL, ramp(age, 0, 70));
    if b.h < 4 {
        return;
    }
    let inner = b.w - 4;
    let mut y = b.y + 1;
    let word = "QUARANTINE";
    let pitch = if inner >= word.len() as i32 * 8 { 8 } else { 7 };
    let width = word.len() as i32 * pitch;
    let reveal = ramp(age, 40, 60);
    if inner >= width && b.h >= TITLE_ROWS + 6 {
        title(c, b.x + 2, y, word, pitch, age);
        // Now and then the etched title slips a couple of columns.
        if age % 420 < 6 && age > BOOT {
            let shove = if age.is_multiple_of(2) { 2 } else { -2 };
            shift_row(c, y + 1 + (age / 420 % 3) as i32, shove, ICE, 0.0);
        }
        // The server's address beside the title, when it fits.
        if inner - width >= 34 {
            let x = b.x + 2 + width + 3;
            c.text(x, y, typed("TFTP FROM SERVER 10.4.0.104", reveal), BLUE);
            c.text(
                x,
                y + 1,
                typed("OUR IP ADDRESS IS 10.4.0.105", reveal),
                BLUE,
            );
            c.text(x, y + 2, typed("LOAD ADDRESS: 0X12000000", reveal), BLUE);
        }
        y += TITLE_ROWS + 1;
    } else {
        c.text_bold(b.x + 2, y, typed("Q U A R A N T I N E", reveal), ICE);
        y += 2;
    }
    // Two columns of boot lines under the title.
    let column = inner / 2;
    let fit = |text: &str| -> String { text.chars().take((column - 2).max(0) as usize).collect() };
    let left = [
        "© ORDINAL WORKS. SCRUB IT IF YOU CAN",
        "WASHING CREDIT SINCE 2061. CLEAN RECORD",
    ];
    let right = [
        "BOOTP BROADCAST 1",
        "DHCP CLIENT BOUND TO ADDRESS 10.4.0.105",
        "USING MESON_ETHERNET DEVICE",
    ];
    // The band takes what's left under the boot lines, up to eight rows; on a
    // short panel the boot lines give way to it.
    let room = b.bottom() - 2 - y;
    let lines = if room >= 6 { 3 } else { 0 };
    let band_rows = (room - lines - 1).clamp(0, 8);
    let left = &left[..left.len().min(lines as usize)];
    let right = &right[..right.len().min(lines as usize)];
    for (i, line) in left.iter().enumerate() {
        if y + (i as i32) < b.bottom() - band_rows - 1 {
            c.text(b.x + 2, y + i as i32, typed(&fit(line), reveal), BLUE);
        }
    }
    for (i, line) in right.iter().enumerate() {
        if y + (i as i32) < b.bottom() - band_rows - 1 {
            c.text(
                b.x + 2 + column,
                y + i as i32,
                typed(&fit(line), reveal),
                BLUE,
            );
        }
    }
    if band_rows > 0 {
        band(c, b, band_rows, wash, age);
    }
}

/// The scan band: braille dot noise across the panel's foot. While the scrub
/// runs, a head sweeps it once a pass: dense, restless noise ahead of it,
/// sparse calm dots behind.
fn band(c: &mut Canvas, b: Bx, rows: i32, wash: &Wash, age: u64) {
    let y0 = b.bottom() - rows;
    let (x0, x1) = (b.x + 2, b.right() - 2);
    let span = (x1 - x0).max(1) as f32;
    let head = wash.pass().map(|(_, along)| x0 + (along * span) as i32);
    let label = match (wash.pass(), wash.clean()) {
        (Some(_), _) => format!("scanning {:.0}%", wash.scrub() * 100.0),
        (None, true) => "clean".to_string(),
        (None, false) if wash.t.is_some() => "queued".to_string(),
        _ => "idle".to_string(),
    };
    let reveal = ramp(age, 60, 40);
    c.text(
        x1 - label.chars().count() as i32 + 1,
        y0 - 1,
        typed(&label, reveal),
        BLUE,
    );
    if age < 60 {
        return;
    }
    let calm = if wash.clean() { 0.08 } else { 0.3 };
    for y in y0..y0 + rows {
        for x in x0..=x1 {
            let (density, fg, churn) = match head {
                Some(head) if (x - head).abs() <= 1 => (0.95, ICE, 1),
                Some(head) if x > head => (0.6, BLUE, 2),
                Some(_) => (0.12, DEEP, 40),
                None => (calm, STEEL, 25),
            };
            let tick = (age / churn) as i32;
            let mut bits = 0u32;
            for dot in 0..8 {
                if hash01(x * 8 + dot, y * 131 + tick, 0xD075) < density {
                    bits |= 1 << dot;
                }
            }
            if let Some(ch) = char::from_u32(0x2800 + bits) {
                c.put(x, y, ch, fg);
            }
        }
    }
}

// ---------------------------------------------------------------- the lower panel

fn lower_panel(c: &mut Canvas, b: Bx, wash: &Wash, credit: &Credit, age: u64) {
    frame(c, b, STEEL, ramp(age, 10, 70));
    if b.h < 5 {
        return;
    }
    // The drive takes the right side when there's room for it.
    let drive_w = if b.w >= 90 && b.h >= 16 { 28 } else { 0 };
    if drive_w > 0 {
        drive(
            c,
            Bx {
                x: b.right() - drive_w,
                y: b.y + 1,
                w: drive_w - 1,
                h: b.h - 2,
            },
            wash,
            age,
        );
    }
    let mid = Bx {
        x: b.x + 2,
        y: b.y + 2,
        w: b.w - 4 - drive_w,
        h: b.h - 3,
    };
    let details = [
        "IMAGE TYPE:   ARM LINUX KERNEL IMAGE (LZ4 COMPRESSED)",
        "DATA SIZE:    7533340 BYTES = 7.2 MIB",
        "LOAD ADDRESS: 00008000",
        "ENTRY POINT:  00008000",
        "VERIFYING CHECKSUM... OK",
        "RAMDISK START ADDR = 0X12730000, LEN = 0X3EE800",
        "FLAT DEVICE TREE START ADDR = 0X12B1E800, LEN = 0X43F9",
    ];
    let room_for_details = mid.h >= PASSES.len() as i32 + 3 + details.len() as i32;
    passes(c, mid, wash, credit, age);
    if room_for_details {
        let y0 = mid.bottom() - details.len() as i32 + 1;
        for (i, line) in details.iter().enumerate() {
            let reveal = ramp(age, 50 + i as u64 * 8, 20);
            let shown: String = line.chars().take(mid.w.max(0) as usize).collect();
            c.text(mid.x, y0 + i as i32, typed(&shown, reveal), STEEL);
        }
    }
}

/// The scrub, pass by pass: a bar for each, the running one lit.
fn passes(c: &mut Canvas, b: Bx, wash: &Wash, credit: &Credit, age: u64) {
    if b.w < 30 || b.h < 3 {
        return;
    }
    let reveal = ramp(age, 70, 30);
    let headline = match wash.t {
        None => "AWAITING CREDIT".to_string(),
        Some(_) if wash.clean() => format!("CLEARED {}   {} CR", credit.customer, credit.amount),
        Some(t) if t < INTAKE => format!("INTAKE {}   QUARANTINED", credit.customer),
        Some(_) => format!("SCRUBBING {}   {} CR", credit.customer, credit.amount),
    };
    c.text_bold(b.x, b.y, typed(&headline, reveal), ICE);
    let bar = (b.w - 26).clamp(6, 24);
    for (i, name) in PASSES.iter().enumerate() {
        let y = b.y + 2 + i as i32;
        if y > b.bottom() {
            break;
        }
        let done = match (wash.pass(), wash.clean()) {
            (_, true) => 1.0,
            (Some((pass, along)), _) if pass == i => along,
            (Some((pass, _)), _) if pass > i => 1.0,
            _ => 0.0,
        };
        let running = wash.pass().is_some_and(|(pass, _)| pass == i);
        let fg = if running {
            ICE
        } else if done >= 1.0 {
            BLUE
        } else {
            STEEL
        };
        let x = c.text(b.x, y, typed(&format!("{} {name:<15}", i + 1), reveal), fg);
        if age < 100 {
            continue;
        }
        let filled = (done * bar as f32).round() as i32;
        for k in 0..bar {
            let (ch, tone) = if k < filled {
                ('█', fg)
            } else {
                ('░', DEEP)
            };
            c.put(x + 1 + k, y, ch, tone);
        }
        let state = if done >= 1.0 {
            "OK".to_string()
        } else if running {
            format!("{:>3.0}%", done * 100.0)
        } else {
            String::new()
        };
        c.text(x + 2 + bar, y, &state, fg);
    }
}

/// The drive: its card of details, and a disc spinning under a seeking arm.
fn drive(c: &mut Canvas, b: Bx, wash: &Wash, age: u64) {
    let reveal = ramp(age, 60, 40);
    let info = [
        "OKAPI MICRO",
        "CHIPSET FAMILY",
        "DRIVER VERSION: 610.500",
        "SIGNATURE: ******",
        "SEAL: KX 051-578466",
    ];
    for (i, line) in info.iter().enumerate() {
        c.text(b.x + 1, b.y + 1 + i as i32, typed(line, reveal), BLUE);
    }
    let card = Bx {
        x: b.x,
        y: b.y + 7,
        w: b.w,
        h: b.h - 7,
    };
    if card.h < 8 {
        return;
    }
    frame(c, card, STEEL, ramp(age, 30, 60));
    // A strip of barcode across the card's top.
    for x in card.x + 2..card.right() - 1 {
        let ch = ['▌', '▐', '│', '▍'][hash(x, 0, 0xC4D) as usize % 4];
        c.put(x, card.y + 1, ch, ICE);
    }
    let radius = ((card.w - 4) / 2).min(card.h - 4).min(13);
    if radius < 4 || age < 40 {
        return;
    }
    let (cx, cy) = (
        (card.x + card.w / 2) as f32,
        ((card.y + 3) * 2 + radius) as f32,
    );
    let r = radius as f32;
    let spin = spin(age);
    let t = wash.t.unwrap_or(0) as f32;
    // The arm parks off the platter, and seeks across it while the scrub runs.
    let swing = match wash.pass() {
        Some(_) => -2.3 + 0.25 * (t * 0.13).sin(),
        None => -1.62,
    };
    let pivot = (cx + r * 0.95, cy + r * 0.95);
    let tip = (
        pivot.0 + r * 1.05 * swing.cos(),
        pivot.1 + r * 1.05 * swing.sin(),
    );
    let pixel = |px: f32, py: f32| -> Option<Rgb> {
        let (dx, dy) = (px - cx, py - cy);
        // The arm, over the platter.
        let (ax, ay) = (tip.0 - pivot.0, tip.1 - pivot.1);
        let along =
            (((px - pivot.0) * ax + (py - pivot.1) * ay) / (ax * ax + ay * ay)).clamp(0.0, 1.0);
        let (nx, ny) = (pivot.0 + ax * along - px, pivot.1 + ay * along - py);
        if nx * nx + ny * ny < 0.7 {
            return Some(ICE);
        }
        if (px - pivot.0).powi(2) + (py - pivot.1).powi(2) < 4.5 {
            return Some(BLUE);
        }
        let d = (dx * dx + dy * dy).sqrt() / r;
        if d > 1.0 {
            return None;
        }
        if d < 0.08 {
            return Some(ICE);
        }
        if d < 0.2 {
            return None;
        }
        let angle = dy.atan2(dx);
        let shine = ((2.0 * (angle - spin)).cos().max(0.0)).powi(5);
        let groove = if (d * 14.0).fract() < 0.18 { 0.75 } else { 1.0 };
        let base = mix(STEEL, BLUE, d);
        let rim = if d > 0.94 { 0.5 } else { 0.0 };
        Some(mix(
            mix(base, ICE, (shine * 0.9 + rim).min(1.0)),
            DEEP,
            1.0 - groove,
        ))
    };
    let top = card.y + 3;
    for row in 0..(radius + 2) {
        let y = top + row;
        if y >= card.bottom() {
            break;
        }
        for x in card.x + 1..card.right() {
            let (px, py0) = (x as f32 + 0.5, (y * 2) as f32 + 0.5);
            let (upper, lower) = (pixel(px, py0), pixel(px, py0 + 1.0));
            match (upper, lower) {
                (Some(u), Some(l)) => c.put_on(x, y, '▀', u, l),
                (Some(u), None) => c.put(x, y, '▀', u),
                (None, Some(l)) => c.put(x, y, '▄', l),
                (None, None) => {}
            }
        }
    }
}

/// How far the disc has turned by `age`: it idles, spins up for the scrub,
/// and spins down after.
fn spin(age: u64) -> f32 {
    let speed = |t: u64| -> f64 {
        let up = f64::from(ramp(t, INTAKE - 30, 60));
        let down = f64::from(ramp(t, SCANNED, 90));
        0.03 + 0.32 * (up - down).max(0.0)
    };
    let boot = age.min(BOOT) as f64 * 0.03;
    let Some(since) = age.checked_sub(BOOT) else {
        return (boot % std::f64::consts::TAU) as f32;
    };
    let per_cycle: f64 = (0..CYCLE).map(speed).sum();
    let partial: f64 = (0..since % CYCLE).map(speed).sum();
    let turned = boot + per_cycle * (since / CYCLE) as f64 + partial;
    (turned % std::f64::consts::TAU) as f32
}

// ---------------------------------------------------------------- the keys

fn keys(c: &mut Canvas, layout: &Layout, age: u64) {
    if layout.h < 12 {
        return;
    }
    const LABELS: [&str; 10] = [
        "Help", "Menu", "View", "Edit", "Copy", "NetCon", "Mkdir", "Delete", "PullDn", "Quit",
    ];
    let y = layout.h - 2;
    let slot = (layout.w - 2) / 10;
    let reveal = ramp(age, 80, 30);
    for (i, label) in LABELS.iter().enumerate() {
        let x = 1 + i as i32 * slot;
        let key = format!("F{}", i + 1);
        let after = c.text(x, y, typed(&key, reveal), STEEL);
        let room = slot - (after - x) - 2;
        if room < 5 || reveal < 1.0 {
            continue;
        }
        c.put(after, y, '▕', STEEL);
        let shown: String = label.chars().take((room - 2) as usize).collect();
        c.text(after + 1, y, &shown, BLUE);
        c.put(after + room - 1, y, '▏', STEEL);
    }
}

// ---------------------------------------------------------------- the dialog

/// The dialog that reports a clean chip. It opens like a tube warming up, a
/// line first and then its height, over a screen dimmed behind it; its OK
/// presses itself, and it folds back to a line.
fn dialog(c: &mut Canvas, layout: &Layout, open: f32, wash: &Wash, credit: &Credit, age: u64) {
    let Some(t) = wash.t else {
        return;
    };
    // Centre it over the middle of the lower panel, riding up over the band.
    let (span_x, span_w) = match (layout.lower, layout.top) {
        (Some(lower), _) => {
            let drive = if lower.w >= 90 && lower.h >= 16 {
                28
            } else {
                0
            };
            (lower.x, lower.w - drive)
        }
        (None, Some(top)) => (top.x, top.w),
        _ => (0, layout.w),
    };
    let full = span_w >= 54 && layout.h >= 30;
    let w = if full {
        60.min(span_w - 2)
    } else {
        (span_w - 2).min(44)
    };
    let h = if full { 21 } else { 9 };
    if w < 24 || layout.h < h + 3 {
        return;
    }
    let cx = span_x + span_w / 2;
    let cy = layout.lower.map_or(layout.h / 2, |lower| lower.y + 4);
    let y0 = (cy - h / 2).clamp(1, layout.h - 2 - h);
    // Dim everything behind it.
    let dim = 1.0 - 0.55 * open;
    recolor(c, |_, _, (r, g, b)| {
        (
            (f32::from(r) * dim) as u8,
            (f32::from(g) * dim) as u8,
            (f32::from(b) * dim) as u8,
        )
    });
    let wide = ((open * 2.0).min(1.0) * w as f32).max(2.0) as i32;
    let tall = (((open * 2.0 - 1.0).max(0.0)) * (h - 1) as f32) as i32 + 1;
    let (bx, by) = (cx - wide / 2, y0 + (h - tall) / 2);
    for y in by..by + tall {
        for x in bx..bx + wide {
            c.put_on(x, y, ' ', BLUE, GLASS);
        }
    }
    if tall < 2 {
        for x in bx..bx + wide {
            c.put_on(x, by, '━', ICE, GLASS);
        }
        return;
    }
    let b = Bx {
        x: bx,
        y: by,
        w: wide,
        h: tall,
    };
    for x in b.x..=b.right() {
        c.put_on(x, b.y, '─', BLUE, GLASS);
        c.put_on(x, b.bottom(), '─', BLUE, GLASS);
    }
    for y in b.y..=b.bottom() {
        c.put_on(b.x, y, '│', BLUE, GLASS);
        c.put_on(b.right(), y, '│', BLUE, GLASS);
    }
    for (x, y, ch) in [
        (b.x, b.y, '┌'),
        (b.right(), b.y, '┐'),
        (b.x, b.bottom(), '└'),
        (b.right(), b.bottom(), '┘'),
    ] {
        c.put_on(x, y, ch, BLUE, GLASS);
    }
    if open < 1.0 {
        return;
    }
    // The header bar.
    for x in b.x + 1..b.right() {
        c.put_on(x, b.y + 1, ' ', NAVY, ICE);
    }
    let header = format!("NOVACRED+  ▕V85▏ ▕QX-{}▏", &credit.customer[3..]);
    for (i, ch) in header.chars().enumerate() {
        let x = b.x + 2 + i as i32;
        if x < b.right() {
            c.put_on(x, b.y + 1, ch, NAVY, ICE);
            if i < 9 {
                c.bold(x, b.y + 1);
            }
        }
    }
    let on_glass = |c: &mut Canvas, x: i32, y: i32, text: &str, fg: Rgb, bold: bool| {
        for (i, ch) in text.chars().enumerate() {
            c.put_on(x + i as i32, y, ch, fg, GLASS);
            if bold {
                c.bold(x + i as i32, y);
            }
        }
    };
    let reveal = ramp(t, OPENED, 40);
    let lines = [
        "Cleaning complete.",
        "The credit is clean and ready to spend.",
    ];
    for (i, line) in lines.iter().enumerate() {
        let shown = typed(line, reveal);
        let x = b.x + (b.w - line.chars().count() as i32) / 2;
        on_glass(
            c,
            x,
            b.y + 3 + i as i32,
            shown,
            if i == 0 { ICE } else { BLUE },
            i == 0,
        );
    }
    if full {
        let notes = [
            "PROTOCOL",
            "6320-A44",
            "",
            "ONLY BONDED",
            "OFFICERS MAY",
            "HANDLE THIS",
            "DEVICE.",
        ];
        for (i, note) in notes.iter().enumerate() {
            let fg = if i < 2 { BLUE } else { STEEL };
            on_glass(c, b.x + 2, b.y + 7 + i as i32, note, fg, i < 2);
        }
        chip(
            c,
            Bx {
                x: b.x + 15,
                y: b.y + 6,
                w: b.w - 17,
                h: 9,
            },
            Chip::Clean,
            credit,
            wash.n,
            age,
        );
    }
    // The buttons: OK waits, lit, then presses itself.
    let y = b.bottom() - 3;
    let half = (b.w - 2) / 2;
    let pressed = (PRESS..CLOSE).contains(&t);
    for (i, label) in ["OK", "BACKLOG"].iter().enumerate() {
        let x0 = b.x + 1 + i as i32 * half;
        let x1 = x0 + half - 1;
        let lit = i == 0;
        let edge = if lit { ICE } else { STEEL };
        for x in x0..=x1 {
            c.put_on(x, y, '─', edge, GLASS);
            c.put_on(x, y + 2, '─', edge, GLASS);
        }
        c.put_on(x0, y + 1, '│', edge, GLASS);
        c.put_on(x1, y + 1, '│', edge, GLASS);
        let bg = if lit && pressed { ICE } else { GLASS };
        for x in x0 + 1..x1 {
            c.put_on(x, y + 1, ' ', NAVY, bg);
        }
        let fg = if lit && pressed {
            NAVY
        } else if lit {
            ICE
        } else {
            BLUE
        };
        let x = x0 + (half - label.len() as i32) / 2;
        for (k, ch) in label.chars().enumerate() {
            c.put_on(x + k as i32, y + 1, ch, fg, bg);
            if lit {
                c.bold(x + k as i32, y + 1);
            }
        }
    }
}
