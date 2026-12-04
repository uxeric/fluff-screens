//! A staged process climbing level by level, on a yellow display.
//!
//! A yellow title bar holds the unit's serial; hex codes and a barcode run
//! beside it. Down the left, ten channels, each on the row of its step. In the
//! middle a staircase climbs from below the base level to the top right, under
//! a stack of stage pills; on the right, a tall dot column streams beside a
//! line of vertical hex. A copyright runs along the foot.
//!
//! Each stage climbs the staircase one channel at a time: a bright trace runs
//! from the last lit step along and up to the next, and that step's bar
//! extrudes with its label typing in above. Two channels each stage are
//! bypassed and the trace jumps them. The stage pill fills as it climbs. At
//! the summit a ripple runs up the steps and the pill reads COMPLETE; then the
//! bars fall to the base, the next stage's pill drops in on top, and the hex
//! codes reroll. Only the title bar, the pills and the active channel paint a
//! background.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::kit::{Bx, Canvas, Rgb, frame, hash, hash01, mix, ramp, typed};

/// Bars, the title bar.
const SUN: Rgb = (255, 214, 64);
/// Text.
const STRAW: Rgb = (232, 190, 70);
/// Secondary text, the filled gauge.
const OCHRE: Rgb = (170, 128, 30);
/// Rules and frames.
const BRONZE: Rgb = (92, 66, 14);
/// Unlit dots.
const SHADOW: Rgb = (36, 26, 4);
/// The top steps, traces, ripples.
const HOT: Rgb = (255, 246, 214);
/// Type on yellow.
const INK: Rgb = (24, 16, 0);
/// Inside a pill.
const BED: Rgb = (44, 32, 6);

const SERIAL: &str = "HALVER 4K7Q-TTRN-2WBX-M8D1";
const COPYRIGHT: &str = "© ORRIN-VALE CORPORATION. ALL RIGHTS RESERVED";
const CHANNELS: i32 = 10;

/// The display wakes: the title bar, the list, the frame.
const BOOT: u64 = 100;
/// One stage, from its pill dropping in to the next one's.
const STAGE: u64 = 1500;
/// The new pill drops in and the stack shifts down.
const DROP: u64 = 40;
/// The climb: each step gets this long, a trace, then its bar, then its label.
const CLIMB: u64 = 60;
const STEP: u64 = 108;
const TRACE: u64 = 24;
const EXTRUDE: u64 = 22;
const LABEL: u64 = 12;
const SUMMIT: u64 = CLIMB + STEP * CHANNELS as u64;
/// The ripple up the lit steps, and the pill turning COMPLETE.
const RIPPLE: u64 = SUMMIT + 10;
const DONE: u64 = RIPPLE + 8 * CHANNELS as u64 + 20;
/// The bars fall, the top one first.
const COLLAPSE: u64 = DONE + 20;
const FALL: u64 = 30;

pub(crate) fn paint(buf: &mut Buffer, area: Rect, age: u64) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let mut c = Canvas::new(buf, area);
    let layout = Layout::new(c.w, c.h);
    let run = Run::at(age);
    header(&mut c, &layout, &run, age);
    if let Some(stair) = &layout.stair {
        let climb = Climb::new(run.n);
        base(&mut c, stair, age);
        channels(&mut c, &layout, stair, &run, &climb, age);
        if let Some(t) = run.t {
            steps(&mut c, stair, &climb, t);
        }
    }
    if let Some((x, y)) = layout.pills {
        pills(&mut c, x, y, &run, age);
    }
    if let Some(b) = layout.stream {
        stream(&mut c, b, &run, age);
    }
    footer(&mut c, &layout, age);
}

// ---------------------------------------------------------------- the run

struct Run {
    /// Ticks into the current stage; none while the display wakes.
    t: Option<u64>,
    n: u64,
}

impl Run {
    fn at(age: u64) -> Self {
        match age.checked_sub(BOOT) {
            Some(since) => Self {
                t: Some(since % STAGE),
                n: since / STAGE,
            },
            None => Self { t: None, n: 0 },
        }
    }

    /// How far up the staircase the stage is, 0 to 1, draining as it falls.
    fn level(&self) -> f32 {
        let Some(t) = self.t else {
            return 0.0;
        };
        if t < COLLAPSE {
            ramp(t, CLIMB, SUMMIT - CLIMB)
        } else {
            1.0 - ramp(t, COLLAPSE, 9 * 8 + FALL)
        }
    }
}

/// The number on stage `n`'s pill.
fn number(n: u64) -> u64 {
    (n + 3) % 100
}

/// Step `s` counts up from the bottom: 0 is LV10, below the base; 9 is LV01,
/// the summit.
fn channel(s: i32) -> i32 {
    CHANNELS - s
}

/// The two channels a stage bypasses.
struct Climb {
    skipped: [i32; 2],
}

impl Climb {
    fn new(n: u64) -> Self {
        let roll = hash(n as i32, 0, 0x5E1F);
        let a = 1 + (roll % 8) as i32;
        let mut b = 1 + ((roll >> 8) % 8) as i32;
        if (b - a).abs() < 2 {
            b = (a + 3) % 8 + 1;
        }
        Self { skipped: [a, b] }
    }

    fn skipped(&self, s: i32) -> bool {
        self.skipped.contains(&s)
    }

    fn start(s: i32) -> u64 {
        CLIMB + s as u64 * STEP
    }

    /// The lit step under `s`, if any.
    fn below(&self, s: i32) -> Option<i32> {
        (0..s).rev().find(|&k| !self.skipped(k))
    }
}

// ---------------------------------------------------------------- layout

struct Stair {
    /// Each step's left edge, and the bar's width.
    x0: i32,
    dx: i32,
    bar: i32,
    /// Rows apart, and the label row of each channel by step.
    pitch: i32,
    top: i32,
    base: i32,
    right: i32,
}

impl Stair {
    fn label_y(&self, s: i32) -> i32 {
        let ch = channel(s);
        if ch == CHANNELS {
            self.base + 1
        } else {
            self.top + (ch - 1) * self.pitch
        }
    }

    /// The bar sits under its label, or on the label's row when rows are
    /// short.
    fn bar_y(&self, s: i32) -> i32 {
        self.label_y(s) + i32::from(self.pitch >= 2)
    }

    fn x(&self, s: i32) -> i32 {
        self.x0 + s * self.dx
    }
}

struct Layout {
    w: i32,
    /// The title bar's width.
    title: i32,
    /// The channel list's x.
    list: Option<i32>,
    stair: Option<Stair>,
    /// The pills' top-left.
    pills: Option<(i32, i32)>,
    /// The dot column's frame.
    stream: Option<Bx>,
    footer: i32,
}

impl Layout {
    fn new(w: i32, h: i32) -> Self {
        let footer = if h >= 12 { h - 2 } else { h - 1 };
        let mut layout = Self {
            w,
            title: (w * 58 / 100).max(1),
            list: None,
            stair: None,
            pills: None,
            stream: None,
            footer,
        };
        let top = 3;
        let bottom = footer - 2;
        let rows = bottom - top + 1;
        if w < 40 || rows < 13 {
            // No room for the staircase: just the stage pills.
            if w >= 30 && rows >= 5 {
                layout.pills = Some((2, top));
            }
            return layout;
        }
        // Rows per channel: nine above the base, the base, then the tenth.
        let pitch = ((rows - 5) / 8).clamp(1, 4);
        let stream_w = match w {
            w if w >= 120 => 14,
            w if w >= 80 => 10,
            _ => 0,
        };
        let right = w - 2 - if stream_w > 0 { stream_w + 4 } else { 0 };
        if stream_w > 0 {
            layout.stream = Some(Bx {
                x: right + 2,
                y: top,
                w: stream_w,
                h: bottom - top,
            });
        }
        let list = 2;
        layout.list = Some(list);
        let x0 = list + 12;
        let dx = ((right - x0) / 11).max(3);
        let base = top + 8 * pitch + if pitch >= 2 { 2 } else { 1 };
        layout.stair = Some(Stair {
            x0,
            dx,
            bar: dx + dx / 4,
            pitch,
            top,
            base,
            right,
        });
        // The pills sit over the low steps, clear of the high ones.
        if pitch >= 2 && x0 + dx + 30 < x0 + 7 * dx {
            layout.pills = Some((x0 + dx, top));
        }
        layout
    }
}

// ---------------------------------------------------------------- the header and footer

/// Four hex words for stage `n`, rolling over while its pill drops in.
fn codes(n: u64, t: Option<u64>) -> String {
    let settling = t.is_some_and(|t| t < DROP);
    (0..9)
        .map(|k| {
            let value = hash(k, n as i32, 0xC0DE) % 0x10000;
            if settling && !hash(k, t.unwrap_or(0) as i32 / 3, 0x5C).is_multiple_of(3) {
                format!(
                    "{:04X}",
                    hash(k, (t.unwrap_or(0) / 3) as i32, 0x5D) % 0x10000
                )
            } else {
                format!("{value:04X}")
            }
        })
        .collect::<Vec<_>>()
        .chunks(5)
        .map(|words| words.join(" "))
        .collect::<Vec<_>>()
        .join("   ")
}

fn header(c: &mut Canvas, layout: &Layout, run: &Run, age: u64) {
    // The title bar grows in from the left.
    let reach = 1 + ((layout.title - 1) as f32 * ramp(age, 0, 30)) as i32;
    for y in 0..2.min(c.h) {
        for x in 1..reach {
            c.put_on(x, y, ' ', INK, SUN);
        }
    }
    if age >= 30 && c.h >= 2 {
        let shown: String = SERIAL
            .chars()
            .take((layout.title - 3).max(0) as usize)
            .collect();
        for (k, ch) in typed(&shown, ramp(age, 30, 20)).chars().enumerate() {
            c.put_on(2 + k as i32, 1, ch, INK, SUN);
        }
    }
    // The barcode, then the stage's codes under it.
    let x = layout.title + 2;
    let room = layout.w - 1 - x;
    if room > 6 && age >= 20 {
        let shown = (room as f32 * ramp(age, 20, 30)) as i32;
        for k in 0..shown {
            let ch = ['▌', '▐', '█', '▍', '▎', '│', ' '][hash(k, 0, 0xBA7) as usize % 7];
            c.put(x + k, 0, ch, STRAW);
        }
        if c.h >= 2 {
            let line: String = codes(run.n, run.t).chars().take(room as usize).collect();
            c.text(x, 1, typed(&line, ramp(age, 30, 30)), STRAW);
        }
    }
}

fn footer(c: &mut Canvas, layout: &Layout, age: u64) {
    if layout.footer < 3 {
        return;
    }
    let reveal = ramp(age, 60, 30);
    let end = c.text(2, layout.footer, typed(COPYRIGHT, reveal), OCHRE);
    // A strip of barcode runs out from it to the right.
    let start = end.max(COPYRIGHT.chars().count() as i32 + 2) + 4;
    if age >= 70 {
        for x in start..layout.w - 2 {
            let ch = ['│', '▏', '▎', ' ', '▍'][hash(x, 1, 0xBA8) as usize % 5];
            c.put(x, layout.footer, ch, BRONZE);
        }
    }
}

// ---------------------------------------------------------------- the channels and the staircase

/// The base line across the staircase, with its pill.
fn base(c: &mut Canvas, stair: &Stair, age: u64) {
    let reach = stair.x0 - 2 + ((stair.right - stair.x0 + 2) as f32 * ramp(age, 50, 40)) as i32;
    for x in stair.x0 - 2..reach {
        c.put(x, stair.base, '─', OCHRE);
    }
    if age >= 90 {
        let label = "╡ BASE LEVEL ╞";
        let x = stair.x0 + (stair.right - stair.x0) / 2 - 7;
        c.text(x, stair.base, label, STRAW);
    }
}

/// The channel list: each on the row of its step, with a short rule under
/// its number. The running channel is lit; bypassed ones go dim.
fn channels(c: &mut Canvas, layout: &Layout, stair: &Stair, run: &Run, climb: &Climb, age: u64) {
    let Some(x) = layout.list else {
        return;
    };
    let current = run.t.and_then(|t| {
        (CLIMB..SUMMIT)
            .contains(&t)
            .then(|| ((t - CLIMB) / STEP) as i32)
    });
    for s in 0..CHANNELS {
        let ch = channel(s);
        let y = stair.label_y(s);
        let reveal = ramp(age, 30 + ch as u64 * 6, 12);
        let code = format!("LV{ch:02}.{}", char::from(b'A' + (ch - 1) as u8));
        let tag = format!("{}", 29 + ch);
        let lit = run.t.is_some_and(|t| t >= Climb::start(s) + TRACE);
        if current == Some(s) && !climb.skipped(s) {
            for (k, chr) in code.chars().enumerate() {
                c.put_on(x + k as i32, y, chr, INK, SUN);
            }
        } else {
            let fg = match () {
                _ if climb.skipped(s) && lit => BRONZE,
                _ if lit => STRAW,
                _ => OCHRE,
            };
            c.text(x, y, typed(&code, reveal), fg);
        }
        c.text(
            x + 7,
            y + i32::from(stair.pitch >= 2) / 2,
            typed(&tag, reveal),
            OCHRE,
        );
        if stair.pitch >= 2 && reveal >= 1.0 {
            for k in 6..11 {
                c.put(x + k, y + 1, '▔', BRONZE);
            }
        }
    }
}

/// The steps: traces running up, bars extruding, labels typing in; at the
/// summit a ripple; then the bars falling to the base.
fn steps(c: &mut Canvas, stair: &Stair, climb: &Climb, t: u64) {
    for s in 0..CHANNELS {
        if climb.skipped(s) {
            continue;
        }
        let start = Climb::start(s);
        if t < start {
            break;
        }
        trace(c, stair, climb, s, t - start);
        if t < start + TRACE {
            continue;
        }
        let x = stair.x(s);
        let mut y = stair.bar_y(s);
        let height = s as f32 / (CHANNELS - 1) as f32;
        let mut fg = mix(SUN, HOT, height * 0.85);
        // The ripple up the steps at the summit.
        let ripple = RIPPLE + s as u64 * 8;
        if (ripple..ripple + 8).contains(&t) {
            fg = HOT;
        }
        // The fall: top first, accelerating to the base and fading as it goes.
        let falls = COLLAPSE + (CHANNELS - 1 - s) as u64 * 8;
        let mut label = true;
        if t >= falls {
            let p = ramp(t, falls, FALL);
            if p >= 1.0 {
                continue;
            }
            let drop = (stair.base - y).max(0) as f32 * p * p;
            y += drop.round() as i32;
            fg = mix(fg, BRONZE, p);
            label = false;
        }
        let grown = ramp(t, start + TRACE, EXTRUDE);
        let reach = ((stair.bar as f32) * grown).round() as i32;
        for k in 0..reach {
            let edge = k == reach - 1 && grown < 1.0;
            c.put(x + k, y, '█', if edge { HOT } else { fg });
            // A soft glow under the bar, where there's a row to spare.
            if stair.pitch >= 3 && y < stair.base - 1 {
                c.put(x + k, y + 1, '▀', mix(fg, SHADOW, 0.88));
            }
        }
        if label && stair.pitch >= 2 {
            let ch = channel(s);
            let code = format!("LV{ch:02}.{}", char::from(b'A' + (ch - 1) as u8));
            let reveal = ramp(t, start + TRACE + EXTRUDE, LABEL);
            let lit = if (ripple..ripple + 8).contains(&t) {
                HOT
            } else {
                STRAW
            };
            c.text(x + 1, y - 1, typed(&code, reveal), lit);
        }
    }
}

/// The trace into step `s`, `since` ticks after it set off: along from the
/// end of the lit step below, then up, a bright head with a fading tail.
fn trace(c: &mut Canvas, stair: &Stair, climb: &Climb, s: i32, since: u64) {
    if since >= TRACE + 8 {
        return;
    }
    let (fx, fy) = match climb.below(s) {
        Some(k) => (stair.x(k) + stair.bar, stair.bar_y(k)),
        None => (stair.x0 - 3, stair.bar_y(s)),
    };
    let (tx, ty) = (stair.x(s), stair.bar_y(s));
    let mut path: Vec<(i32, i32, char)> = Vec::new();
    for x in fx..tx {
        path.push((x, fy, '━'));
    }
    if ty < fy {
        path.push((tx, fy, '┛'));
        for y in (ty + 1..fy).rev() {
            path.push((tx, y, '┃'));
        }
        path.push((tx, ty, '┏'));
    }
    if path.is_empty() {
        return;
    }
    let head = (ramp(since, 0, TRACE) * (path.len() + 6) as f32) as i32;
    for (i, &(x, y, ch)) in path.iter().enumerate() {
        let back = head - i as i32;
        let fg = match back {
            0 => HOT,
            1..=2 => SUN,
            3..=6 => mix(OCHRE, BRONZE, (back - 3) as f32 / 4.0),
            _ => continue,
        };
        c.put(x, y, ch, fg);
    }
}

// ---------------------------------------------------------------- the pills

/// One pill: dark inside, capped, `fill` of it yellow from the left, and a
/// square beside it.
fn pill(c: &mut Canvas, x: i32, y: i32, text: &str, fill: f32, square: Option<Rgb>, fade: f32) {
    const W: i32 = 24;
    let edge = mix(OCHRE, BRONZE, fade);
    let bed = mix(BED, SHADOW, fade);
    let filled = (fill * (W - 2) as f32).round() as i32;
    c.put(x, y, '▐', edge);
    for k in 0..W - 2 {
        let bg = if k < filled { SUN } else { bed };
        c.put_on(x + 1 + k, y, ' ', INK, bg);
    }
    c.put(x + W - 1, y, '▌', edge);
    for (k, ch) in text.chars().enumerate() {
        let k = k as i32 + 1;
        let (fg, bg) = if k < filled {
            (INK, SUN)
        } else {
            (mix(STRAW, BRONZE, fade), bed)
        };
        c.put_on(x + 1 + k, y, ch, fg, bg);
    }
    if let Some(square) = square {
        c.put(x + W + 1, y, '█', mix(square, BRONZE, fade));
    }
}

/// The stage pills, newest on top: the running one fills as the climb rises
/// and reads COMPLETE at the summit. A new stage's pill drops in and shoves
/// the stack down, and the oldest slides away.
fn pills(c: &mut Canvas, x: i32, top: i32, run: &Run, age: u64) {
    let Some(t) = run.t else {
        return;
    };
    // The stack shifts down a place, the oldest fading as it goes, then the
    // new stage's pill types itself in on top.
    let half = DROP / 2;
    let moved = ramp(t, 0, half);
    for k in 0..4 {
        // Entry k is the stage k before the running one; the stack starts
        // full, as if two stages ran before the display woke.
        let stage = number(run.n) as i64 - k as i64;
        if stage < 1 || (k == 0 && t < half) || (k == 3 && moved >= 1.0) {
            continue;
        }
        let y = if k == 0 {
            top
        } else {
            top + 2 * (k - 1) + (2.0 * moved).round() as i32
        };
        let fade = if k == 3 { moved } else { 0.0 };
        let running = k == 0 && t < DONE;
        let text = if running {
            format!("STAGE {stage:02} IN PROGRESS")
        } else {
            format!("STAGE {stage:02} COMPLETE")
        };
        let fill = if running { run.level() } else { 0.0 };
        // The running pill's square blinks, once a second.
        let square = if running {
            (age % 60 < 30).then_some(SUN)
        } else {
            Some(OCHRE)
        };
        let text = if k == 0 {
            typed(&text, ramp(t, half, half)).to_string()
        } else {
            text
        };
        pill(c, x, y, &text, fill, square, fade);
    }
}

// ---------------------------------------------------------------- the stream

/// The dot column: a gauge that fills with the stage, dots streaming down it,
/// and hex running down beside it.
fn stream(c: &mut Canvas, b: Bx, run: &Run, age: u64) {
    frame(c, b, BRONZE, ramp(age, 40, 40));
    if age < 60 || b.h < 4 || b.w < 4 {
        return;
    }
    let inner = Bx {
        x: b.x + 1,
        y: b.y + 1,
        w: b.w - 2,
        h: b.h - 2,
    };
    let dots_h = inner.h * 4;
    let level = (run.level() * dots_h as f32) as i32;
    for y in inner.y..inner.y + inner.h {
        for x in inner.x..inner.x + inner.w {
            let mut bits = 0u32;
            for col in 0..2 {
                let dc = (x - inner.x) * 2 + col;
                let speed = 0.12 + 0.3 * hash01(dc, 0, 0xD20);
                let phase = hash(dc, 1, 0xD21) % 200;
                for drop in 0..2 {
                    let at = ((age as f32 * speed) as i32 + phase as i32 + drop * 97)
                        % (dots_h + 12)
                        - 6;
                    for row in 0..4 {
                        let dy = (y - inner.y) * 4 + row;
                        if (0..3).contains(&(at - dy)) {
                            let bit = match (col, row) {
                                (0, 3) => 6,
                                (1, 3) => 7,
                                (0, r) => r,
                                (_, r) => 3 + r,
                            };
                            bits |= 1 << bit;
                        }
                    }
                }
            }
            let depth = inner.y + inner.h - y;
            let full = depth * 4 <= level;
            let (ch, fg) = match (bits, full) {
                (0, true) => ('⣿', OCHRE),
                (_, true) => ('⣿', HOT),
                (0, false) => ('⣿', SHADOW),
                (bits, false) => (char::from_u32(0x2800 + bits).unwrap_or(' '), STRAW),
            };
            c.put(x, y, ch, fg);
        }
    }
    // The hex beside it, one character a row, running down.
    let hex: Vec<char> = codes(run.n, None).replace("   ", " ").chars().collect();
    let x = b.right() + 2;
    let scroll = (age / 20) as usize;
    for k in 0..b.h {
        let i = (k as usize + hex.len() * 4 - scroll % hex.len()) % hex.len();
        c.put(x, b.y + k, hex[i], OCHRE);
    }
    // Live, under it.
    let y = b.bottom() + 1;
    let dot = if age % 60 < 30 { SUN } else { BRONZE };
    let label = "LIVE STREAM";
    let lx = b.right() + 2 - label.len() as i32;
    c.put(lx - 2, y, '●', dot);
    c.text(lx, y, label, STRAW);
}
