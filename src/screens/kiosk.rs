//! A sign-in kiosk on teal glass that turns its loading screen into its
//! sign-in screen.
//!
//! Loading, a faceted diamond mark sits over a block of data glyphs, with
//! LOADING CONTENT under it and a glowing bar along the bottom carrying hex,
//! a serial and a barcode. The glyphs churn as noise until a front sweeps
//! across and settles them.
//!
//! Then the pieces become the sign-in screen: the block's dots squash into
//! the two rules of the passphrase field, the bar narrows and rises into the
//! ENTER button, and the mark glides into the user's tile. The clock, the
//! user and the footer type in, the passphrase types itself, ENTER presses,
//! and the button fills while it signs in. Then it all runs backwards into
//! the loading screen for the next user. Only the bar (or button) and the
//! tile paint a background.

use chrono::{Datelike, Local, Timelike};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::kit::{Bx, Canvas, Rgb, hash, hash01, mix, ramp, typed};

/// The bar, the button, the tile.
const GLOW: Rgb = (225, 252, 255);
/// Type, settled glyphs.
const CYAN: Rgb = (110, 225, 240);
/// Outlines, the cursor.
const TEAL: Rgb = (40, 150, 170);
/// Unsettled noise, the unfilled button.
const SLATE: Rgb = (25, 85, 100);
/// Type on the glow.
const INK: Rgb = (6, 48, 60);

const COPYRIGHT: &str = "© CORVANE-OS CORPORATION. ALL RIGHTS RESERVED";
const REVISION: &str = "SYSTEM REV 417 082 663 0918";
const SERIAL: &str = "VKLINE 63A9-QQRN-7HTX-B4M2";
const USERS: [&str; 4] = [
    "TAVIN_7731508",
    "ODELL_2045519",
    "MARSH_6602874",
    "IVES_9130462",
];
const DAYS: [&str; 7] = ["MON", "TUE", "WED", "THU", "FRI", "SAT", "SUN"];
/// Characters in a passphrase.
const PASS: usize = 11;

/// One visitor: loading, sign-in, signing in, and back.
const CYCLE: u64 = 1800;
/// The bar's text types in at the start of each cycle.
const BAR_TEXT: u64 = 40;
/// The settling front crosses the block.
const SETTLE: u64 = 60;
const SETTLED: u64 = 600;
/// Loading turns into sign-in.
const MORPH: u64 = 640;
const MORPHED: u64 = 700;
/// The clock, the user and the footer type in.
const TYPE_IN: u64 = 710;
/// The passphrase types itself, a character every so often.
const KEYS: u64 = 840;
const KEY_GAP: u64 = 24;
/// ENTER goes down, then the button fills.
const PRESS: u64 = 1180;
const PRESSED: u64 = 1196;
const SIGNED: u64 = 1520;
/// The sign-in untypes, then turns back into loading.
const TYPE_OUT: u64 = 1700;
const UNMORPH: u64 = 1740;

pub(crate) fn paint(buf: &mut Buffer, area: Rect, age: u64) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let mut c = Canvas::new(buf, area);
    let layout = Layout::new(c.w, c.h);
    let (t, n) = (age % CYCLE, age / CYCLE);
    // How far loading has turned into sign-in: 0 loading, 1 signing in.
    let morph = if t >= UNMORPH {
        1.0 - ease(ramp(t, UNMORPH, CYCLE - UNMORPH))
    } else {
        ease(ramp(t, MORPH, MORPHED - MORPH))
    };
    let mut dots = Dots::new(c.w, c.h);
    block(&mut dots, &layout, t, n, age, morph);
    dots.flush(&mut c);
    if morph >= 1.0 {
        field(&mut c, &layout, t, n);
    }
    bar(&mut c, &layout, t, n, age, morph);
    mark(&mut c, &layout, age, morph);
    if morph <= 0.0 {
        let label = if t >= SETTLED {
            "CONTENT LOADED"
        } else {
            "LOADING CONTENT"
        };
        // A slow breath while it loads, not a blink.
        let breath = if t >= SETTLED {
            1.0
        } else {
            0.6 + 0.4 * ((age as f32 / 90.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5)
        };
        let shown = typed(label, ramp(age, 50, 20));
        let x = layout.block.right() + 1 - label.chars().count() as i32;
        c.text(
            x,
            layout.block.bottom() + 1,
            shown,
            mix(SLATE, CYAN, breath),
        );
    }
    if morph >= 1.0 {
        sign_in(&mut c, &layout, t, n);
    }
}

fn ease(p: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    p * p * (3.0 - 2.0 * p)
}

fn lerp(a: i32, b: i32, p: f32) -> i32 {
    (a as f32 + (b - a) as f32 * p).round() as i32
}

// ---------------------------------------------------------------- layout

struct Layout {
    w: i32,
    /// The mark while loading, 11 by 6; none on a short screen.
    mark: Option<(i32, i32)>,
    /// The data glyphs: 4 rows of braille.
    block: Bx,
    /// The bar along the bottom.
    bar: Bx,
    /// The user's tile, 9 by 4, and the row their name sits on.
    tile: Option<(i32, i32)>,
    user_y: i32,
    /// The passphrase field, 3 rows; the button sits under it.
    field: Bx,
    button: Bx,
    clock: Option<i32>,
    footer: i32,
}

impl Layout {
    fn new(w: i32, h: i32) -> Self {
        let roomy = h >= 16 && w >= 24;
        let panel = (w / 3).clamp(16, 48).min(w - 6).max(4);
        let cx = w / 2;
        let bw = (panel - 8).max(4);
        // Loading: the mark, a gap, the block, its label.
        let stack = if roomy { 12 } else { 5 };
        let top = ((h - 2 - stack) / 2).max(0);
        let mark = roomy.then_some((cx - 5, top));
        let by = if roomy { top + 7 } else { top };
        let block = Bx {
            x: cx - bw / 2,
            y: by,
            w: bw,
            h: 4,
        };
        let footer = h - 2;
        let bar = Bx {
            x: 2,
            y: footer,
            w: (w - 4).max(1),
            h: 1,
        };
        // Sign-in: the tile and name, a gap, the field, the button.
        let ty = ((h - 9) / 2).max(if roomy { 2 } else { 0 });
        let fx = cx - panel / 2;
        let field = Bx {
            x: fx,
            y: ty + 5,
            w: panel,
            h: 3,
        };
        Self {
            w,
            mark,
            block,
            bar,
            tile: roomy.then_some((fx, ty)),
            user_y: ty + if roomy { 1 } else { 3 },
            field,
            button: Bx {
                x: fx,
                y: ty + 8,
                w: panel,
                h: 1,
            },
            clock: (h >= 12).then_some(1),
            footer,
        }
    }
}

// ---------------------------------------------------------------- dots

/// A braille layer over the whole screen, with a brightness per cell.
struct Dots {
    w: i32,
    h: i32,
    bits: Vec<u8>,
    level: Vec<u8>,
}

impl Dots {
    fn new(w: i32, h: i32) -> Self {
        let size = (w.max(0) * h.max(0)) as usize;
        Self {
            w,
            h,
            bits: vec![0; size],
            level: vec![0; size],
        }
    }

    /// Lights the dot at (`x`, `y`) in dots: 2 across and 4 down a cell.
    fn set(&mut self, x: i32, y: i32, level: u8) {
        let (cx, cy) = (x.div_euclid(2), y.div_euclid(4));
        if cx < 0 || cy < 0 || cx >= self.w || cy >= self.h {
            return;
        }
        let (dx, dy) = (x.rem_euclid(2), y.rem_euclid(4));
        let bit = match (dx, dy) {
            (0, 3) => 0x40,
            (1, 3) => 0x80,
            (0, dy) => 1 << dy,
            (_, dy) => 8 << dy,
        };
        let i = (cy * self.w + cx) as usize;
        self.bits[i] |= bit;
        self.level[i] = self.level[i].max(level);
    }

    fn flush(&self, c: &mut Canvas) {
        for y in 0..self.h {
            for x in 0..self.w {
                let i = (y * self.w + x) as usize;
                if self.bits[i] == 0 {
                    continue;
                }
                let ch = char::from_u32(0x2800 + u32::from(self.bits[i])).unwrap_or(' ');
                let fg = match self.level[i] {
                    0 => SLATE,
                    1 => TEAL,
                    2 => CYAN,
                    _ => GLOW,
                };
                c.put(x, y, ch, fg);
                if self.level[i] >= 3 {
                    c.bold(x, y);
                }
            }
        }
    }
}

// ---------------------------------------------------------------- the block

/// The content for visitor `n`: glyphs 5 dots wide and 7 tall, in two lines.
fn content(n: u64, i: i32, j: i32) -> bool {
    i % 6 != 5 && j % 8 != 7 && hash(i, j, n as u32 ^ 0xC0DE) % 100 < 52
}

/// The data glyphs: noise settling into the content while loading, then
/// squashed into the field's rules and back.
fn block(dots: &mut Dots, layout: &Layout, t: u64, n: u64, age: u64, morph: f32) {
    let b = layout.block;
    let (wide, tall) = (b.w * 2, b.h * 4);
    if morph <= 0.0 {
        // The block arrives at launch, thinning in.
        let arrive = ramp(age, 30, 40);
        let front = ease(ramp(t, SETTLE, SETTLED - SETTLE)) * (wide + 6) as f32 - 3.0;
        for j in 0..tall {
            for i in 0..wide {
                let (x, y) = (b.x * 2 + i, b.y * 4 + j);
                if hash01(i, j, 0xA77) > arrive {
                    continue;
                }
                let d = i as f32 - front;
                if d < -2.0 {
                    if content(n, i, j) {
                        dots.set(x, y, 2);
                    }
                } else if d <= 2.0 {
                    // The front: bright, and busy.
                    if hash(i, j, (t / 2) as u32) % 100 < 60 {
                        dots.set(x, y, 3);
                    }
                } else if hash(i, j, (t / 3) as u32 ^ 0x5EED) % 100 < 38 {
                    dots.set(x, y, u8::from(hash(i, j, 7).is_multiple_of(5)));
                }
            }
        }
        return;
    }
    if morph >= 1.0 {
        return;
    }
    // In flight: each dot of the content heads for the field's top or
    // bottom rule, staggered a little. On the way back it's the next
    // visitor's noise, spreading out of the rules.
    let f = layout.field;
    let back = t >= UNMORPH;
    for j in 0..tall {
        for i in 0..wide {
            let on = if back {
                hash(i, j, (n + 1) as u32 ^ 0x5EED) % 100 < 38
            } else {
                content(n, i, j)
            };
            if !on {
                continue;
            }
            let delay = hash01(i, j, 0xDE1);
            let p = ease((morph * 1.4 - delay * 0.4).clamp(0.0, 1.0));
            let (sx, sy) = (b.x * 2 + i, b.y * 4 + j);
            let tx = f.x * 2 + i * f.w / b.w.max(1);
            let ty = if j < tall / 2 {
                f.y * 4 + 1
            } else {
                f.bottom() * 4 + 1
            };
            let level = if (0.2..0.8).contains(&p) { 3 } else { 2 };
            dots.set(lerp(sx, tx, p), lerp(sy, ty, p), level);
        }
    }
}

// ---------------------------------------------------------------- the bar

fn bar(c: &mut Canvas, layout: &Layout, t: u64, n: u64, age: u64, morph: f32) {
    let (from, to) = (layout.bar, layout.button);
    // At launch it opens from the middle.
    let open = ease(ramp(age, 0, 40));
    let mid = from.x + from.w / 2;
    let (x0, x1, y) = (
        lerp(lerp(mid, from.x, open), to.x, morph),
        lerp(lerp(mid, from.right(), open), to.right(), morph),
        lerp(from.y, to.y, morph),
    );
    if open <= 0.0 {
        return;
    }
    halo(c, x0, x1, y);
    if morph >= 1.0 {
        button(c, to, t);
        return;
    }
    for x in x0..=x1 {
        c.put_on(x, y, ' ', INK, GLOW);
    }
    if morph > 0.0 {
        return;
    }
    // Hex, the serial, and a barcode with more hex at the right end.
    let reveal = ramp(t, 0, BAR_TEXT).min(ramp(age, 40, BAR_TEXT));
    let hex = |seed: u32, count: i32| -> String {
        (0..count)
            .map(|k| format!("{:04X}", hash(k, n as i32, seed) % 0x10000))
            .collect::<Vec<_>>()
            .join(" ")
    };
    let left = hex(0xB1, 6);
    c.text(x0 + 2, y, typed(&left, reveal), INK);
    let tail = hex(0xB2, 3);
    let code_w = 18;
    let tail_x = x1 - 1 - tail.len() as i32;
    let code_x = tail_x - 1 - code_w;
    let serial_x = code_x - 3 - SERIAL.len() as i32;
    let left_end = x0 + 2 + left.len() as i32 + 2;
    if code_x > left_end {
        c.text(tail_x, y, typed(&tail, reveal), INK);
        for k in 0..code_w {
            let bars = ['▌', '▐', '█', '▍', '▎', ' ', '▊'];
            let ch = bars[hash(k, n as i32, 0xBA2) as usize % bars.len()];
            if (k as f32) < reveal * code_w as f32 {
                c.put_on(code_x + k, y, ch, INK, GLOW);
            }
        }
    }
    if serial_x > left_end {
        c.text(serial_x, y, typed(SERIAL, reveal), INK);
    }
}

/// The glow bleeding off the bar onto the glass above and below it.
fn halo(c: &mut Canvas, x0: i32, x1: i32, y: i32) {
    for x in x0..=x1 {
        if c.blank(x, y - 1) {
            c.put(x, y - 1, '▁', SLATE);
        }
        if c.blank(x, y + 1) {
            c.put(x, y + 1, '▔', SLATE);
        }
    }
}

/// The bar as the ENTER button: lit, pressed, then filling as it signs in.
fn button(c: &mut Canvas, b: Bx, t: u64) {
    let fill = ease(ramp(t, PRESSED, SIGNED - PRESSED));
    let label = if t >= SIGNED {
        "SIGNED IN"
    } else if t >= PRESSED {
        "SIGNING IN"
    } else {
        "ENTER"
    };
    let lx = b.x + (b.w - label.len() as i32) / 2;
    let pressed = (PRESS..PRESSED).contains(&t);
    let edge = b.x + (fill * b.w as f32).round() as i32;
    for x in b.x..=b.right() {
        let lit = if t >= PRESSED { x < edge } else { !pressed };
        let (fg, bg) = if lit { (INK, GLOW) } else { (GLOW, SLATE) };
        let ch = label
            .chars()
            .nth((x - lx) as usize)
            .filter(|_| x >= lx)
            .unwrap_or(' ');
        c.put_on(x, b.y, ch, fg, bg);
        if !lit && ch != ' ' {
            c.bold(x, b.y);
        }
    }
}

// ---------------------------------------------------------------- the mark

/// The mark, 11 pixels square: a diamond outline round a smaller one, whose
/// left half is a solid facet.
fn diamond(x: i32, y: i32) -> bool {
    let d = (x - 5).abs() + (y - 5).abs();
    d == 5 || d == 3 || (d < 3 && x <= 5)
}

/// The mark on the tile, 7 pixels square.
fn tiny(x: i32, y: i32) -> bool {
    let d = (x - 3).abs() + (y - 3).abs();
    (0..7).contains(&x) && (d == 3 || (d <= 1 && x <= 3))
}

/// Pixels in half blocks: `w` by `h` pixels from (`x`, `y`) in cells.
fn pixels(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, on: impl Fn(i32, i32) -> bool, fg: Rgb) {
    for row in 0..(h + 1) / 2 {
        for col in 0..w {
            let (top, bottom) = (on(col, row * 2), row * 2 + 1 < h && on(col, row * 2 + 1));
            let ch = match (top, bottom) {
                (true, true) => '█',
                (true, false) => '▀',
                (false, true) => '▄',
                (false, false) => continue,
            };
            c.put(x + col, y + row, ch, fg);
        }
    }
}

fn mark(c: &mut Canvas, layout: &Layout, age: u64, morph: f32) {
    let (Some((mx, my)), Some((tx, ty))) = (layout.mark, layout.tile) else {
        return;
    };
    if morph > 0.85 {
        // Arrived: the tile, lit, with the mark cut out of it.
        let flare = 1.0 - ramp((morph * 100.0) as u64, 85, 15);
        let bg = mix(GLOW, (255, 255, 255), flare);
        for row in 0..4 {
            for col in 0..9 {
                c.put_on(tx + col, ty + row, ' ', INK, bg);
            }
        }
        for row in 0..4 {
            for col in 0..9 {
                let on = |py: i32| tiny(col - 1, py - 1);
                let (top, bottom) = (on(row * 2), on(row * 2 + 1));
                let ch = match (top, bottom) {
                    (true, true) => '█',
                    (true, false) => '▀',
                    (false, true) => '▄',
                    (false, false) => continue,
                };
                c.put_on(tx + col, ty + row, ch, INK, bg);
            }
        }
        return;
    }
    // At launch it draws in, pixel by pixel.
    let reveal = ramp(age, 20, 50);
    let (x, y) = (lerp(mx, tx, morph), lerp(my, ty, morph));
    let fg = if morph > 0.0 { GLOW } else { CYAN };
    pixels(
        c,
        x,
        y,
        11,
        11,
        |px, py| diamond(px, py) && hash01(px, py, 0xD1A) < reveal,
        fg,
    );
}

// ---------------------------------------------------------------- sign-in

/// The field's outline, and the passphrase typing itself in.
fn field(c: &mut Canvas, layout: &Layout, t: u64, n: u64) {
    let f = layout.field;
    let (x1, y1) = (f.right(), f.bottom());
    for x in f.x..=x1 {
        c.put(x, f.y, '─', TEAL);
        c.put(x, y1, '─', TEAL);
    }
    for y in f.y + 1..y1 {
        c.put(f.x, y, '│', TEAL);
        c.put(x1, y, '│', TEAL);
    }
    c.put(f.x, f.y, '┌', TEAL);
    c.put(x1, f.y, '┐', TEAL);
    c.put(f.x, y1, '└', TEAL);
    c.put(x1, y1, '┘', TEAL);
    if t >= UNMORPH {
        return;
    }
    let y = f.y + 1;
    let x = f.x + 2;
    let room = (f.w - 5).max(0) as usize;
    // Each key lands a little off the beat, shows for a moment, then masks.
    let mut typed_keys = 0;
    for k in 0..PASS.min(room) {
        let at = KEYS + k as u64 * KEY_GAP + u64::from(hash(k as i32, n as i32, 0x7E7) % 14);
        if t < at || t >= TYPE_OUT {
            break;
        }
        let ch = if t - at < 8 {
            char::from(
                b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789"[hash(k as i32, n as i32, 0xC4A) as usize % 32],
            )
        } else {
            '●'
        };
        c.put(x + k as i32, y, ch, CYAN);
        typed_keys = k + 1;
    }
    // The cursor: steady while typing, blinking once a second otherwise.
    let typing = (KEYS..KEYS + PASS as u64 * KEY_GAP + 20).contains(&t);
    if t < PRESS && (typing || (t / 30).is_multiple_of(2)) {
        c.put(x + typed_keys as i32, y, '▏', GLOW);
    }
}

/// The clock, the user's name and the footer.
fn sign_in(c: &mut Canvas, layout: &Layout, t: u64, n: u64) {
    let reveal = if t >= TYPE_OUT {
        1.0 - ramp(t, TYPE_OUT, UNMORPH - TYPE_OUT)
    } else {
        ramp(t, TYPE_IN, 30)
    };
    if let Some(y) = layout.clock {
        let now = Local::now();
        let (pm, hour) = now.hour12();
        let day = DAYS[now.weekday().num_days_from_monday() as usize];
        let stamp = format!(
            "{day}  {hour}:{:02} {}",
            now.minute(),
            if pm { "PM" } else { "AM" }
        );
        let x = layout.w / 2 - stamp.len() as i32 / 2;
        c.text(x, y, typed(&stamp, reveal), CYAN);
    }
    // The name decodes, settling a letter at a time.
    let user = USERS[n as usize % USERS.len()];
    let x = layout.tile.map_or(layout.field.x, |(tx, _)| tx + 11);
    let settle = ramp(t, TYPE_IN + 20, 50);
    let shown: String = user
        .chars()
        .enumerate()
        .map(|(k, ch)| {
            if (k as f32) < settle * user.len() as f32 {
                ch
            } else {
                char::from(
                    b"ABCDEFGHJKLMNPQRSTUVWXYZ0123456789_"
                        [hash(k as i32, (t / 3) as i32, 0x05E) as usize % 35],
                )
            }
        })
        .collect();
    c.text_bold(x, layout.user_y, typed(&shown, reveal), CYAN);
    // The footer, where the bar was.
    let y = layout.footer;
    if y > layout.button.y {
        let notice = if layout.w >= (COPYRIGHT.chars().count() + REVISION.len()) as i32 + 8 {
            COPYRIGHT
        } else {
            COPYRIGHT.split('.').next().unwrap_or(COPYRIGHT)
        };
        c.text(2, y, typed(notice, reveal), TEAL);
        let rx = layout.w - 2 - REVISION.len() as i32;
        if rx > 2 + notice.chars().count() as i32 + 2 {
            c.text(rx, y, typed(REVISION, reveal), CYAN);
        }
    }
}
