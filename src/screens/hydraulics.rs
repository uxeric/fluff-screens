//! A hydraulic system's access console, on orange glass.
//!
//! The left side holds four reservoirs, each a gridded tank with a funnel
//! bottom, a battery and a percentage over it, and readouts pointing at its
//! surface and its reserve line. The right side is the system's card: what it
//! is, its serial, the access signature and code, the maker's mark, and four
//! signature slots; under it a standard's badge, a barcode and hex.
//!
//! The four signatures decode one by one, their text scrambling until it
//! locks. Once all four are in, a dashed target line appears in each tank and
//! the pumps run: the liquid rises or falls to meet it, rippling, with bubbles
//! where it's filling, while the readouts roll. Later the signatures expire
//! one at a time, and the next cycle brings new targets. Only the liquid and
//! the badge paint a background.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::kit::{Bx, Canvas, Rgb, frame, glyph, hash, hash01, mix, ramp, typed};

/// Lines and text.
const FLARE: Rgb = (255, 140, 48);
/// Highlights, bubbles, target lines.
const GLOW: Rgb = (255, 196, 140);
/// Secondary text.
const RUST: Rgb = (190, 88, 24);
/// Dim frames, expired slots, empty cells.
const CINDER: Rgb = (96, 40, 10);
/// The liquid, its grid, and its surface.
const LIQUID: Rgb = (170, 70, 20);
const GRID: Rgb = (120, 46, 10);
const MENISCUS: Rgb = (214, 104, 38);
/// Type on the badge.
const INK: Rgb = (26, 10, 2);

const MAKER: [&str; 2] = ["CORVANE FLUID", "ENGINEERING"];
const SERIAL: &str = "61.07.CV7.012";
const SIGNATURE: &str = "PROTOCOL 21A";
const VERSION: &str = "VERSION 3.11.0720.07";
const STOCK: &str = "88K2.F07C.3310.D";
const NOTICE: [&str; 2] = [
    "ONLY HS-12 CERTIFIED AND GRADE 4 PLANT OFFICERS ARE",
    "ALLOWED TO OPERATE, OPEN OR SWITCH OFF THIS DEVICE.",
];
/// Each tank's capacity, for its readouts.
const CAPACITY: [f32; 4] = [420.0, 410.0, 480.0, 465.0];
/// Where the reserve line sits, as a share of the tank.
const RESERVE: f32 = 0.19;

/// The console wakes and the tanks fill.
const BOOT: u64 = 120;
/// One cycle: signatures, the pumps, the signatures lapsing.
const CYCLE: u64 = 1800;
/// Each signature decodes over this, the next starting this far after.
const SIGN: u64 = 30;
const DECODE: u64 = 40;
const SIGN_GAP: u64 = 70;
/// The targets go up, then each tank moves to its own, staggered.
const COMMAND: u64 = 360;
const PUMP: u64 = 400;
const PUMP_GAP: u64 = 60;
const PUMP_TICKS: u64 = 600;
/// The signatures lapse, one at a time.
const EXPIRE: u64 = 1500;
const EXPIRE_GAP: u64 = 40;

pub(crate) fn paint(buf: &mut Buffer, area: Rect, age: u64) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let mut c = Canvas::new(buf, area);
    let layout = Layout::new(c.w, c.h);
    let run = Run::at(age);
    notice(&mut c, &layout, age);
    for (i, v) in layout.vessels.iter().enumerate() {
        vessel(&mut c, v, i, &run, age);
    }
    if let Some(b) = layout.card {
        card(&mut c, b, layout.roomy, &run, age);
    }
    if let Some(y) = layout.badge {
        badge(&mut c, layout.card.map_or(2, |b| b.x), y, layout.w, age);
    }
    if let Some(y) = layout.stock {
        c.text(2, y, typed(STOCK, ramp(age, 80, 30)), RUST);
    }
}

// ---------------------------------------------------------------- the run

struct Run {
    /// Ticks into the current cycle; none while the console wakes.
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

    /// How signature slot `k` stands.
    fn slot(&self, k: usize) -> Slot {
        let Some(t) = self.t else {
            return Slot::Empty;
        };
        let start = SIGN + k as u64 * SIGN_GAP;
        match t {
            t if t >= EXPIRE + k as u64 * EXPIRE_GAP => Slot::Lapsed,
            t if t >= start + DECODE => Slot::Accepted(t - start - DECODE),
            t if t >= start => Slot::Decoding((t - start) as f32 / DECODE as f32),
            _ => Slot::Empty,
        }
    }

    fn accepted(&self) -> usize {
        (0..4)
            .filter(|&k| matches!(self.slot(k), Slot::Accepted(_)))
            .count()
    }

    /// Tank `i`'s level, 0 to 1, and where it's headed while it moves.
    fn level(&self, i: usize, age: u64) -> (f32, Option<f32>) {
        let from = target(i, self.n);
        let Some(t) = self.t else {
            return (from * ramp(age, 40, 80), None);
        };
        let to = target(i, self.n + 1);
        let start = PUMP + i as u64 * PUMP_GAP;
        let p = ramp(t, start, PUMP_TICKS);
        let eased = p * p * (3.0 - 2.0 * p);
        let level = from + (to - from) * eased;
        let aiming = (COMMAND..start + PUMP_TICKS + 40).contains(&t);
        (level, aiming.then_some(to))
    }

    /// Whether tank `i` is filling right now.
    fn filling(&self, i: usize) -> bool {
        let Some(t) = self.t else {
            return false;
        };
        let start = PUMP + i as u64 * PUMP_GAP;
        (start..start + PUMP_TICKS).contains(&t) && target(i, self.n + 1) > target(i, self.n)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Slot {
    Empty,
    Decoding(f32),
    /// Accepted this many ticks ago.
    Accepted(u64),
    Lapsed,
}

/// Where tank `i` stands at the start of cycle `n`.
fn target(i: usize, n: u64) -> f32 {
    0.16 + 0.76 * hash01(i as i32, n as i32, 0x1EE7)
}

/// A reading as the console prints it: one decimal, with a comma.
fn reading(value: f32) -> String {
    format!("{value:.1}").replace('.', ",")
}

/// The code for cycle `n`.
fn code(n: u64) -> String {
    let roll = hash(n as i32, 0, 0xC0D3);
    let letters: String = (0..3)
        .map(|k| char::from(b'A' + ((roll >> (k * 5)) % 26) as u8))
        .collect();
    format!(
        "{}.{:02}{}.{}{}.{letters}",
        200 + roll % 700,
        (roll >> 8) % 100,
        char::from(b'A' + ((roll >> 13) % 6) as u8),
        char::from(b'A' + ((roll >> 17) % 6) as u8),
        (roll >> 21) % 10,
    )
}

/// `text` scrambled from the right while `p` is under 1: the locked part
/// grows from the left.
fn decode(text: &str, p: f32, seed: u64) -> String {
    let locked = (text.chars().count() as f32 * p) as usize;
    text.chars()
        .enumerate()
        .map(|(i, ch)| {
            if i < locked || ch == ' ' {
                ch
            } else {
                let roll = hash(i as i32, seed as i32, 0x5C4A);
                char::from(b"#%&*0123456789ABCDEFXZ"[roll as usize % 22])
            }
        })
        .collect()
}

// ---------------------------------------------------------------- layout

/// One tank: its body's frame, the funnel under it, and its head over it.
#[derive(Clone, Copy)]
struct Tank {
    body: Bx,
    funnel: i32,
    /// The battery's row, and whether the percentage gets its own box.
    head: i32,
    boxed: bool,
}

struct Layout {
    w: i32,
    notice: bool,
    vessels: Vec<Tank>,
    card: Option<Bx>,
    /// Fields in boxes with labels over them, or one line each.
    roomy: bool,
    badge: Option<i32>,
    stock: Option<i32>,
}

impl Layout {
    fn new(w: i32, h: i32) -> Self {
        let floor = if h >= 12 { h - 3 } else { h - 1 };
        let mut layout = Self {
            w,
            notice: h >= 20 && w >= 40,
            vessels: Vec::new(),
            card: None,
            roomy: false,
            badge: None,
            stock: (h >= 12).then_some(h - 2),
        };
        let top = if layout.notice { 4 } else { 1 };
        // The card takes the right side when there's room for it.
        let card_w = if w >= 84 {
            (w * 42 / 100).clamp(36, 68)
        } else {
            0
        };
        let left_w = w - card_w - if card_w > 0 { 4 } else { 0 };
        if card_w > 0 {
            let badge = h >= 30;
            let bottom = if badge { floor - 4 } else { floor };
            let b = Bx {
                x: w - 2 - card_w,
                y: 1,
                w: card_w,
                h: bottom - 1 + 1,
            };
            if b.h >= 10 {
                layout.roomy = b.h >= 36 && b.w >= 46;
                layout.card = Some(b);
                if badge {
                    layout.badge = Some(bottom + 1);
                }
            }
        }
        // The tanks: two by two when they fit, else a row of four, else two.
        let rows_h = floor - top;
        let fits = |rows: i32| rows_h / rows >= 11;
        let (cols, rows) = match () {
            _ if fits(2) && left_w >= 40 => (2, 2),
            _ if fits(1) && left_w >= 80 => (4, 1),
            _ if fits(1) && left_w >= 36 => (2, 1),
            _ => return layout,
        };
        let cell_w = left_w / cols;
        let cell_h = rows_h / rows;
        for k in 0..cols * rows {
            let (cx, cy) = (2 + (k % cols) * cell_w, top + (k / cols) * cell_h);
            let boxed = cell_h >= 18;
            let head = if boxed { 4 } else { 1 };
            let width = (cell_w * 36 / 100).clamp(6, 16);
            let funnel = (width / 4).max(2);
            // The body, its bottom rule, the funnel and its tip, and a row clear.
            let body_h = cell_h - head - funnel - 3;
            if body_h < 4 {
                return layout;
            }
            layout.vessels.push(Tank {
                body: Bx {
                    x: cx + 1,
                    y: cy + head,
                    w: width,
                    h: body_h,
                },
                funnel,
                head: cy,
                boxed,
            });
        }
        layout
    }
}

// ---------------------------------------------------------------- the notice

fn notice(c: &mut Canvas, layout: &Layout, age: u64) {
    if !layout.notice {
        return;
    }
    // The logo: two offset squares, the front one solid.
    if age >= 10 {
        c.text(2, 1, "▛▀▜", RUST);
        c.text(2, 2, "▙▄▟", RUST);
        c.put_on(3, 1, '▄', FLARE, FLARE);
    }
    let room = (layout.card.map_or(layout.w, |b| b.x) - 9).max(0) as usize;
    for (i, line) in NOTICE.iter().enumerate() {
        let shown: String = line.chars().take(room).collect();
        c.text(
            7,
            1 + i as i32,
            typed(&shown, ramp(age, 14 + i as u64 * 12, 30)),
            RUST,
        );
    }
}

// ---------------------------------------------------------------- the tanks

fn vessel(c: &mut Canvas, v: &Tank, i: usize, run: &Run, age: u64) {
    let b = v.body;
    let reveal = ramp(age, 10 + i as u64 * 8, 50);
    if reveal <= 0.0 {
        return;
    }
    let (level, aim) = run.level(i, age);
    let percent = (level * 100.0).round() as i32;
    let low = percent < 30;
    let line = if low { RUST } else { FLARE };
    // The body, open at the bottom into the funnel.
    frame(c, Bx { h: b.h + 1, ..b }, line, reveal);
    for x in [b.x, b.right()] {
        c.put(x, b.bottom() + 1, '│', line);
    }
    c.put(b.x, b.bottom() + 1, '└', line);
    c.put(b.right(), b.bottom() + 1, '┘', line);
    if reveal < 1.0 {
        return;
    }
    for r in 0..v.funnel {
        let inset = (r + 1) * b.w / 2 / (v.funnel + 1);
        let y = b.bottom() + 2 + r;
        c.put(b.x + inset, y, '╲', line);
        c.put(b.right() - inset, y, '╱', line);
    }
    c.put(b.x + b.w / 2, b.bottom() + 2 + v.funnel, '▼', line);
    // The head: a battery and the percentage.
    let segments = (level * 4.0).ceil() as i32;
    let head_fg = if low { RUST } else { FLARE };
    c.put(b.x, v.head, '▕', head_fg);
    for k in 0..4 {
        let (ch, fg) = if k < segments {
            ('█', head_fg)
        } else {
            ('░', CINDER)
        };
        c.put(b.x + 1 + k, v.head, ch, fg);
    }
    c.put(b.x + 5, v.head, '▏', head_fg);
    c.put(b.x + 6, v.head, '╸', head_fg);
    let label = format!("{percent}%");
    if v.boxed {
        let w = (b.w - 2).max(label.len() as i32 + 4);
        frame(
            c,
            Bx {
                x: b.x,
                y: v.head + 1,
                w,
                h: 3,
            },
            head_fg,
            1.0,
        );
        c.text_bold(b.x + 2, v.head + 2, &label, if low { RUST } else { GLOW });
    } else {
        c.text_bold(b.x + 9, v.head, &label, if low { RUST } else { GLOW });
    }
    liquid(c, v, i, level, aim, run, age);
    readouts(c, v, i, level, low);
}

/// The liquid: gridded, its surface rippling harder while it moves, bubbles
/// rising where it fills, and a dashed line where it's headed.
fn liquid(c: &mut Canvas, v: &Tank, i: usize, level: f32, aim: Option<f32>, run: &Run, age: u64) {
    let b = v.body;
    let (x0, x1) = (b.x + 1, b.right() - 1);
    let rows = b.h;
    let floor = b.bottom();
    let moving = aim.is_some_and(|to| (to - level).abs() > 0.004);
    let amp = if moving { 0.45 } else { 0.2 };
    let surface = level * (rows * 2) as f32;
    for x in x0..=x1 {
        let wave = amp * ((x as f32) * 0.55 + age as f32 * 0.1 + i as f32).sin();
        let height = surface + wave;
        for r in 0..rows {
            let y = floor - r;
            let fill = (height - (r * 2) as f32).clamp(0.0, 2.0);
            if fill >= 1.5 {
                let near_top = height - (r * 2) as f32 <= 3.0;
                let ch = if (x - x0) % 3 == 2 { '┼' } else { '─' };
                let bg = if near_top {
                    mix(LIQUID, MENISCUS, 0.5)
                } else {
                    LIQUID
                };
                c.put_on(x, y, ch, GRID, bg);
            } else if fill >= 0.5 {
                c.put(x, y, '▄', MENISCUS);
            }
        }
    }
    // Bubbles rise through a filling tank.
    if run.filling(i) {
        let top = floor - (surface / 2.0) as i32;
        let depth = floor - top;
        for k in 0..((x1 - x0) / 3).max(1) {
            let x = x0 + (hash(k, i as i32, 0xB0B) % (x1 - x0 + 1) as u32) as i32;
            let speed = 6 + hash(k, i as i32, 0xB0C) % 6;
            if depth < 2 {
                break;
            }
            let rise = ((age / u64::from(speed)) as i32 + k * 7) % depth;
            let y = floor - rise;
            if y > top {
                c.put_on(x, y, '°', GLOW, LIQUID);
            }
        }
    }
    // Where it's headed.
    if let Some(to) = aim {
        let y = floor - ((to * (rows * 2) as f32) / 2.0) as i32;
        let lit = age % 60 < 40;
        for x in x0..=x1 {
            if (x - x0) % 2 == 0
                && lit
                && let Some(cell) = c.cell(x, y)
            {
                cell.set_char('╌').set_fg(super::kit::color(GLOW));
            }
        }
    }
}

/// The readouts beside a tank: its surface, and its reserve line.
fn readouts(c: &mut Canvas, v: &Tank, i: usize, level: f32, low: bool) {
    let b = v.body;
    let x = b.right() + 2;
    let rows = b.h;
    let row = |share: f32| b.bottom() - ((share * (rows * 2) as f32) / 2.0) as i32;
    let surface = row(level).clamp(b.y + 1, b.bottom());
    let reserve = row(RESERVE).clamp(b.y + 1, b.bottom());
    let fg = if low { RUST } else { FLARE };
    c.text(
        x,
        surface,
        &format!("◁{}", reading(level * CAPACITY[i])),
        fg,
    );
    if reserve != surface {
        c.text(
            x,
            reserve,
            &format!("◁{}", reading(RESERVE * CAPACITY[i])),
            RUST,
        );
    }
}

// ---------------------------------------------------------------- the card

fn card(c: &mut Canvas, b: Bx, roomy: bool, run: &Run, age: u64) {
    frame(c, b, FLARE, ramp(age, 0, 60));
    if age < 50 {
        return;
    }
    let reveal = ramp(age, 50, 40);
    let x = b.x + 3;
    let status = match (run.t, run.accepted()) {
        (None, _) => "LOCKED".to_string(),
        (Some(t), _) if t >= EXPIRE => "LAPSED".to_string(),
        (Some(_), 4) => "OPEN".to_string(),
        (Some(_), n) => format!("{n} OF 4"),
    };
    let access = format!("{SIGNATURE}  {status}");
    let code = match run.t {
        Some(t) if t < 30 => decode(&code(run.n), t as f32 / 30.0, t / 2),
        _ => code(run.n),
    };
    let fields: [(&str, String); 4] = [
        ("FRAMEWORK", "HYDRAULIC SYSTEM".to_string()),
        ("SERIAL NUMBER", SERIAL.to_string()),
        ("ACCESS SIGNATURE", access),
        ("CODE", code),
    ];
    let mut y = b.y + 1;
    if roomy {
        brand(c, b.right() - 2, b.y + 2, age);
        for (label, value) in &fields {
            c.text(x, y, typed(label, reveal), RUST);
            let w = (value.chars().count() as i32 + 6).max(22);
            frame(
                c,
                Bx {
                    x,
                    y: y + 1,
                    w,
                    h: 3,
                },
                FLARE,
                reveal,
            );
            let fg = if *label == "ACCESS SIGNATURE" && run.accepted() == 4 {
                GLOW
            } else {
                FLARE
            };
            c.text(x + 3, y + 2, typed(value, reveal), fg);
            y += 5;
        }
    } else {
        // The small mark only when the big one won't fit under the slots.
        let big = b.bottom() - 2 - (y + 4 + 1 + 5) >= 8 && b.w >= 40;
        if b.w >= 30 && !big {
            let mark = "◆ CV7";
            c.text_bold(b.right() - 1 - mark.chars().count() as i32, y, mark, GLOW);
        }
        for (label, value) in &fields {
            c.text(x, y, typed(label, reveal), RUST);
            let vx = x + 18;
            let room = (b.right() - 1 - vx).max(0) as usize;
            let shown: String = value.chars().take(room).collect();
            c.text(vx, y, typed(&shown, reveal), FLARE);
            y += 1;
        }
        y += 1;
    }
    // The signature slots.
    let foot = b.bottom() - 2;
    if roomy && foot - y >= 12 {
        let panel = Bx {
            x,
            y: y + 1,
            w: b.w - 6,
            h: 12,
        };
        c.text(x, y, typed("SIGNATURES", reveal), RUST);
        frame(c, panel, RUST, reveal);
        let half = (panel.w - 4) / 2;
        for k in 0..4 {
            // Down the first column, then the second, as they're numbered.
            let (col, row) = ((k / 2) as i32, (k % 2) as i32);
            let sx = panel.x + 2 + col * half;
            let sy = panel.y + 2 + row * 5;
            slot(c, sx, sy, half - 2, k, run, true);
        }
    } else {
        for k in 0..4 {
            if y + k as i32 >= foot {
                break;
            }
            slot(c, x, y + k as i32, b.w - 6, k, run, false);
        }
    }
    // A compact card with rows to spare gets the maker's mark under the
    // slots.
    let after = y + 5;
    if !roomy && b.bottom() - 2 - after >= 8 && b.w >= 40 {
        let mid = after + (b.bottom() - 2 - after - 8) / 2;
        brand(c, b.right() - 3, mid, age);
    }
    if foot > y {
        c.text(x, b.bottom() - 1, typed(VERSION, reveal), RUST);
        let vx = b.right() - 2 - VERSION.len() as i32;
        if vx > x + VERSION.len() as i32 + 2 {
            c.text(vx, b.bottom() - 1, typed(VERSION, reveal), RUST);
        }
    }
}

/// Signature slot `k`: its number, a box with the signature in it, and a
/// caption under. It decodes in, holds bright, and goes dim when it lapses.
fn slot(c: &mut Canvas, x: i32, y: i32, w: i32, k: usize, run: &Run, boxed: bool) {
    let state = run.slot(k);
    let (text, fg, edge) = match state {
        Slot::Empty => ("".to_string(), CINDER, CINDER),
        Slot::Decoding(p) => (
            decode(SIGNATURE, p, run.t.unwrap_or(0) / 2 + k as u64),
            GLOW,
            if (run.t.unwrap_or(0) / 3).is_multiple_of(2) {
                FLARE
            } else {
                RUST
            },
        ),
        Slot::Accepted(since) if since < 16 => (SIGNATURE.to_string(), GLOW, GLOW),
        Slot::Accepted(_) => (SIGNATURE.to_string(), FLARE, FLARE),
        Slot::Lapsed => (SIGNATURE.to_string(), CINDER, CINDER),
    };
    let caption = match state {
        Slot::Lapsed => "LAPSED",
        Slot::Empty => "AWAITING",
        _ => "ACCESS SIGNATURE",
    };
    c.text_bold(x, y + i32::from(boxed), &format!("{}", k + 1), edge);
    if boxed {
        let bw = (w - 3).min(22);
        frame(
            c,
            Bx {
                x: x + 2,
                y,
                w: bw,
                h: 3,
            },
            edge,
            1.0,
        );
        c.text(x + 4, y + 1, &text, fg);
        let cap_x = x + 2 + (bw - caption.len() as i32) / 2;
        c.text(
            cap_x,
            y + 3,
            caption,
            if state == Slot::Lapsed { CINDER } else { RUST },
        );
    } else {
        let end = c.text(x + 3, y, &format!("{text:<14}"), fg);
        if end + caption.len() as i32 <= x + w {
            c.text(end, y, caption, RUST);
        }
    }
}

/// The maker's mark, right-aligned at `right`: a four-point star and the
/// letters CV7 in outline, the maker's name under them.
fn brand(c: &mut Canvas, right: i32, y: i32, age: u64) {
    let reveal = ramp(age, 60, 40);
    let word: Vec<[u8; 7]> = "CV7".chars().filter_map(glyph).collect();
    let pitch = 7;
    let width = word.len() as i32 * pitch;
    let stroke = |px: i32, py: i32| -> bool {
        let (letter, lx, ly) = (px.div_euclid(pitch), px.rem_euclid(pitch) - 1, py - 1);
        word.get(letter as usize).is_some_and(|g| {
            (0..5).contains(&lx) && (0..7).contains(&ly) && g[ly as usize] & (0b10000 >> lx) != 0
        })
    };
    let ring = |px: i32, py: i32| {
        !stroke(px, py) && (-1..=1).any(|dy| (-1..=1).any(|dx| stroke(px + dx, py + dy)))
    };
    let x0 = right - width;
    for row in 0..5 {
        for col in 0..width {
            let (top, low) = (ring(col, row * 2), ring(col, row * 2 + 1));
            let ch = match (top, low) {
                (true, true) => '█',
                (true, false) => '▀',
                (false, true) => '▄',
                (false, false) => continue,
            };
            if (col as f32) <= reveal * width as f32 {
                c.put(x0 + col, y + row, ch, GLOW);
            }
        }
    }
    // The star: a cross of thin arms with a solid heart, to the left.
    let sx = x0 - 6;
    let star = ["  ▲  ", "  █  ", "◀███▶", "  █  ", "  ▼  "];
    if reveal >= 1.0 {
        for (r, line) in star.iter().enumerate() {
            for (k, ch) in line.chars().enumerate() {
                if ch != ' ' {
                    c.put(sx + k as i32, y + r as i32, ch, FLARE);
                }
            }
        }
        for (r, line) in MAKER.iter().enumerate() {
            let lx = right - line.len() as i32;
            c.text(lx, y + 6 + r as i32, line, RUST);
        }
    }
}

// ---------------------------------------------------------------- the badge

/// The standard's badge, a barcode under it, and a row of hex.
fn badge(c: &mut Canvas, x: i32, y: i32, w: i32, age: u64) {
    if age < 90 {
        return;
    }
    let right = w - 3;
    let span = (right - x + 1).min(54);
    for row in 0..2 {
        for k in 0..span {
            c.put_on(x + k, y + row, ' ', INK, FLARE);
        }
    }
    let on = |c: &mut Canvas, x: i32, y: i32, text: &str| {
        for (k, ch) in text.chars().enumerate() {
            c.put_on(x + k as i32, y, ch, INK, FLARE);
        }
    };
    on(c, x + 1, y, "▕HS▕12▏");
    on(c, x + 1, y + 1, "STANDARD");
    if span >= 24 {
        on(c, x + 10, y, "7TQRAXN2209");
    }
    if span >= 50 {
        on(c, x + 24, y, "INFRASTRUCTURE SYSTEMS");
        on(c, x + 24, y + 1, "FOR INDUSTRIAL USE");
    }
    for k in 0..span.min(32) {
        let ch = ['▌', '▐', '█', '▍', '│', '▎'][hash(k, 2, 0xBA9) as usize % 6];
        c.put(x + k, y + 2, ch, FLARE);
    }
    let hex: String = (0..7)
        .map(|k| format!("{:04X}.", hash(k, 3, 0x4E5) % 0x10000))
        .collect::<Vec<_>>()
        .join(" ");
    let shown: String = hex.chars().take(span.max(0) as usize).collect();
    c.text(x, y + 3, &shown, RUST);
}
