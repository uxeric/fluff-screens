//! A store's access terminal in cold cyan, confirming a customer.
//!
//! A glowing bar across the top names the screen and the network serving
//! it; one across the bottom carries the status and the build. Under the
//! top bar, the provider's box with its mark, a banner of hatched tiles with
//! the customer's number, and the brand's mark. Below that, a grid of
//! category tiles, each a barcode with its digits and a label.
//!
//! A selection hops between the tiles, a beam reading each barcode it lands
//! on, until ENTER presses on one. A dialog grows out of that tile asking
//! the customer to confirm their account. The highlight runs over the four
//! ways to do it, settles on one, and the dialog scans: a retina, a strand
//! of DNA, or a fingerprint for the chip. Confirmed, the dialog shrinks back
//! into the tile, which opens. Only the bars, the selected tile, the dialog
//! and its highlighted option paint a background.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::kit::{
    Bx, Canvas, Dots, Rgb, frame, glyph, hash, hash01, mix, pixels, ramp, recolor, typed,
};

/// The bars, the highlight, the brightest dots.
const GLOW: Rgb = (225, 250, 255);
/// Type, barcodes.
const CYAN: Rgb = (100, 215, 245);
/// Frames and rules.
const AZURE: Rgb = (45, 140, 190);
/// Hatching, faint digits.
const DUSK: Rgb = (22, 70, 100);
/// Type on the glow.
const INK: Rgb = (5, 35, 55);
/// The dialog's glass.
const PANE: Rgb = (6, 26, 42);

const SCREEN: &str = "STORE ACCESS SCREEN";
const NETWORK: &str = "PROVIDED BY VESPER-NET V10.6";
const BUILD: &str = "BUILD 7.02.31958.K4";
const STORE: &str = "SUNDRY/9";
const BRAND: &str = "OMNI";
const BRAND_LINE: &str = "C O M M E R C E";
const CATEGORIES: [&str; 8] = [
    "DRUGSTORE",
    "IMPLANTS",
    "OPTICS",
    "SKIN",
    "SOFTWARE",
    "ROBOTICS",
    "E-MANUALS",
    "MEDICINE",
];
const OPTIONS: [&str; 4] = [
    "CHIP ID AUTHENTICATION",
    "RETINA SCAN",
    "DNA SCAN",
    "CONTACT SUPPORT",
];
/// What each way of confirming says while it scans.
const SCANS: [&str; 3] = ["READING CHIP ID", "SCANNING RETINA", "SEQUENCING DNA"];

/// The interface loads, once, at launch.
const BOOT: u64 = 120;
/// One customer.
const CYCLE: u64 = 1800;
/// The selection hops between tiles, a beam reading each.
const HOP: u64 = 60;
const HOP_GAP: u64 = 80;
const HOPS: u64 = 5;
const BEAM: u64 = 40;
/// ENTER presses, and the dialog grows out of the tile.
const PICK: u64 = 500;
const OPEN: u64 = 520;
const OPENED: u64 = 556;
/// The highlight runs over the options, then one presses.
const HOVER: u64 = 640;
const HOVER_GAP: u64 = 36;
const PRESS: u64 = 800;
const PRESSED: u64 = 816;
/// The scan.
const VERIFY: u64 = 820;
const VERIFIED: u64 = 1240;
/// The dialog shrinks back into the tile, which opens.
const CLOSE: u64 = 1400;
const CLOSED: u64 = 1436;
/// The selection clears for the next customer.
const CLEAR: u64 = 1740;

pub(crate) fn paint(buf: &mut Buffer, area: Rect, age: u64) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let mut c = Canvas::new(buf, area);
    let layout = Layout::new(c.w, c.h);
    let (t, n) = (age % CYCLE, age / CYCLE);
    let picked = selection(&layout, n, t);
    if let Some(header) = &layout.header {
        provider(&mut c, header.provider, age);
        banner(&mut c, header, t, n, age);
        if let Some((x, y)) = header.brand {
            brand(&mut c, x, y, age);
        }
    }
    for (k, &b) in layout.tiles.iter().enumerate() {
        tile(
            &mut c,
            b,
            k,
            picked.filter(|&(i, _)| i == k).map(|(_, at)| at),
            t,
            age,
        );
    }
    // The dialog: grown out of the picked tile and shrunk back into it.
    let grow = if t >= CLOSE {
        1.0 - ease(ramp(t, CLOSE, CLOSED - CLOSE))
    } else {
        ease(ramp(t, OPEN, OPENED - OPEN))
    };
    if grow > 0.0 {
        recolor(&mut c, |_, _, rgb| mix(rgb, (0, 0, 0), 0.55 * grow));
    }
    bars(&mut c, &layout, t, n, age);
    if grow > 0.0
        && let Some((k, _)) = picked
        && let Some(&from) = layout.tiles.get(k)
    {
        let to = layout.modal;
        let b = Bx {
            x: lerp(from.x, to.x, grow),
            y: lerp(from.y, to.y, grow),
            w: lerp(from.w, to.w, grow),
            h: lerp(from.h, to.h, grow),
        };
        if grow < 1.0 {
            for y in b.y..=b.bottom() {
                for x in b.x..=b.right() {
                    c.put_on(x, y, ' ', CYAN, PANE);
                }
            }
            frame(&mut c, b, GLOW, 1.0);
        } else {
            dialog(&mut c, to, t, n);
        }
    }
}

fn ease(p: f32) -> f32 {
    let p = p.clamp(0.0, 1.0);
    p * p * (3.0 - 2.0 * p)
}

fn lerp(a: i32, b: i32, p: f32) -> i32 {
    (a as f32 + (b - a) as f32 * p).round() as i32
}

fn centered(c: &mut Canvas, x0: i32, x1: i32, y: i32, text: &str, fg: Rgb) {
    let len = text.chars().count() as i32;
    c.text(x0 + (x1 - x0 + 1 - len) / 2, y, text, fg);
}

/// The customer's number for visitor `n`.
fn customer(n: u64) -> String {
    let letter = |k: i32| char::from(b'A' + (hash(k, n as i32, 0xC57) % 26) as u8);
    format!(
        "#{}{}{:06}",
        letter(0),
        letter(1),
        hash(2, n as i32, 0xC57) % 1_000_000
    )
}

/// Which way customer `n` confirms: an index into OPTIONS.
fn method(n: u64) -> usize {
    [1, 2, 0][n as usize % 3]
}

// ---------------------------------------------------------------- layout

struct Header {
    provider: Bx,
    /// The banner's tiles start here, three rows tall; the customer's number
    /// sits under it.
    banner: Bx,
    brand: Option<(i32, i32)>,
}

struct Layout {
    w: i32,
    top: i32,
    bottom: i32,
    header: Option<Header>,
    tiles: Vec<Bx>,
    cols: i32,
    modal: Bx,
}

impl Layout {
    fn new(w: i32, h: i32) -> Self {
        let margin = i32::from(h >= 30);
        let (top, bottom) = (margin, h - 1 - margin);
        let start = top + 2;
        let room = bottom - 1 - start;
        let header_on = room >= 7 + 1 + 12 && w >= 64;
        let head = if header_on {
            7 + 1 + i32::from(room >= 34)
        } else {
            0
        };
        let left = room - head;
        let rows = if left >= 12 {
            2
        } else if left >= 6 {
            1
        } else {
            0
        };
        let gap_y = if left >= 24 { 2 } else { i32::from(left >= 13) };
        // Taller barcodes where there's room for them.
        let bars = ((left - (rows - 1).max(0) * gap_y) / rows.max(1) - 5).clamp(1, 4);
        let th = 5 + bars;
        let cols = if w >= 64 {
            4
        } else if w >= 30 {
            2
        } else {
            1
        };
        let tw = ((w - 4 - (cols - 1) * 3) / cols).clamp(4, 30);
        let total = cols * tw + (cols - 1) * 3;
        let x0 = (w - total) / 2;
        let used = head + rows * th + (rows - 1).max(0) * gap_y;
        let y0 = start + ((room - used) / 2).max(0);
        let header = header_on.then(|| {
            let provider = Bx {
                x: x0,
                y: y0,
                w: 20,
                h: 7,
            };
            let brand = (total >= 96).then_some((x0 + total - 23, y0));
            let right = brand.map_or(x0 + total, |(x, _)| x - 3);
            let space = right - provider.right() - 4;
            let count = (space / 5).clamp(0, 12);
            let bw = count * 5 - 1;
            let bx = provider.right() + 3 + (space - bw) / 2;
            Header {
                provider,
                banner: Bx {
                    x: bx,
                    y: y0 + 1,
                    w: bw.max(0),
                    h: 3,
                },
                brand,
            }
        });
        let ty = y0 + head;
        let mut tiles = Vec::new();
        for row in 0..rows {
            for col in 0..cols {
                if tiles.len() < CATEGORIES.len() {
                    tiles.push(Bx {
                        x: x0 + col * (tw + 3),
                        y: ty + row * (th + gap_y),
                        w: tw,
                        h: th,
                    });
                }
            }
        }
        let mw = (w - 6).clamp(10, 62);
        // The scan gets more rows on a tall screen.
        let mh = if h >= 30 { 13 } else { 11 }.min(h - 2).max(3);
        Self {
            w,
            top,
            bottom,
            header,
            tiles,
            cols,
            modal: Bx {
                x: (w - mw) / 2,
                y: (h - mh) / 2,
                w: mw,
                h: mh,
            },
        }
    }
}

/// The selected tile and when the selection landed on it, if any: a walk
/// between neighbours that ends where ENTER presses.
fn selection(layout: &Layout, n: u64, t: u64) -> Option<(usize, u64)> {
    let count = layout.tiles.len() as i32;
    if count == 0 || !(HOP..CLEAR).contains(&t) {
        return None;
    }
    let cols = layout.cols.max(1);
    let hops = ((t - HOP) / HOP_GAP + 1).min(HOPS);
    let mut at = (hash(0, n as i32, 0x5E1) % count as u32) as i32;
    for k in 1..hops {
        let moves = [-1, 1, -cols, cols];
        let start = hash(k as i32, n as i32, 0x407) as usize;
        for m in 0..4 {
            let step = moves[(start + m) % 4];
            let next = at + step;
            let same_row = step.abs() != 1 || next / cols == at / cols;
            if (0..count).contains(&next) && same_row {
                at = next;
                break;
            }
        }
    }
    Some((at as usize, HOP + (hops - 1) * HOP_GAP))
}

// ---------------------------------------------------------------- the chrome

fn bars(c: &mut Canvas, layout: &Layout, t: u64, n: u64, age: u64) {
    let open = ease(ramp(age, 0, 30));
    let reach = 1 + ((layout.w - 3) as f32 * open) as i32;
    let reveal = ramp(age, 20, 30);
    let status = if age < BOOT {
        format!(
            "LOADING INTERFACE {:>3}%",
            (ramp(age, 0, BOOT) * 100.0) as u32
        )
    } else if (CLOSED..CLEAR).contains(&t) {
        let k = selection(layout, n, t).map_or(0, |(k, _)| k);
        format!("ACCESS GRANTED: {}", CATEGORIES[k])
    } else if (OPEN..CLOSE).contains(&t) {
        if t >= VERIFIED {
            "ACCOUNT CONFIRMED".to_string()
        } else {
            "AWAITING CONFIRMATION".to_string()
        }
    } else {
        "INTERFACE LOADED".to_string()
    };
    for (y, left, right) in [
        (layout.top, SCREEN.to_string(), NETWORK),
        (layout.bottom, status, BUILD),
    ] {
        if y < 0 || (y == layout.bottom && layout.bottom <= layout.top) {
            continue;
        }
        for x in 1..reach {
            c.put_on(x, y, ' ', INK, GLOW);
        }
        let end = c.text(3, y, typed(&left, reveal), INK);
        let rx = layout.w - 3 - right.len() as i32;
        if rx > end + 2 {
            c.text(rx, y, typed(right, reveal), INK);
        }
        for x in 3..end {
            c.bold(x, y);
        }
    }
}

/// The provider's box: its mark, a diamond with a beam and two weights, and
/// the store's name.
fn provider(c: &mut Canvas, b: Bx, age: u64) {
    let reveal = ramp(age, 30, 40);
    frame(c, b, AZURE, reveal);
    if reveal < 1.0 {
        return;
    }
    c.text(b.x + 2, b.y, " PROVIDER ", CYAN);
    let mark = |x: i32, y: i32| {
        let d = (x - 3).abs() + (y - 3).abs();
        d == 3 || (y == 3 && (1..=5).contains(&x)) || (x == 3 && (y == 1 || y == 5))
    };
    pixels(c, b.x + (b.w - 7) / 2, b.y + 1, 7, 7, mark, GLOW);
    centered(c, b.x, b.right(), b.bottom() - 1, STORE, CYAN);
}

/// The banner of hatched tiles, with a glint across it at the start of each
/// customer, and the customer's number decoding under it.
fn banner(c: &mut Canvas, header: &Header, t: u64, n: u64, age: u64) {
    let b = header.banner;
    let glint = (t < 90).then(|| (t as f32 / 90.0 * (b.w + 12) as f32) as i32 - 6);
    let tiles = (b.w + 1) / 5;
    let mut dots = Dots::new(c.w, c.h);
    for k in 0..tiles {
        // At launch each tile flips in after the last.
        if age < 40 + k as u64 * 5 {
            continue;
        }
        // A slanted box, 6 dots wide and 12 tall, leaning right, hatched.
        let bright = hash(k, n as i32 % 4, 0xBA7) % 3;
        for dy in 0..12 {
            let lean = (11 - dy) / 3;
            for dx in 0..7 {
                let x = b.x * 2 + k * 10 + dx + lean;
                let y = b.y * 4 + dy;
                let edge = dx == 0 || dx == 6 || dy == 0 || dy == 11;
                let hatch = (dx + dy + k) % 3 == 0;
                if !(edge || hatch) {
                    continue;
                }
                let mut level = if edge { 2 } else { bright.min(2) as u8 };
                if let Some(g) = glint
                    && (x / 2 - b.x + dy / 4 - g).abs() <= 1
                {
                    level = 3;
                }
                dots.set(x, y, level);
            }
        }
    }
    dots.flush(c, [DUSK, AZURE, CYAN, GLOW]);
    let y = b.y + 4;
    let number = customer(n);
    let settle = ramp(t, 0, 40).min(ramp(age, 60, 40));
    let shown: String = number
        .chars()
        .enumerate()
        .map(|(k, ch)| {
            if k == 0 || (k as f32) < settle * number.len() as f32 {
                ch
            } else {
                char::from(b'0' + (hash(k as i32, (t / 3) as i32, 0xD1) % 10) as u8)
            }
        })
        .collect();
    let end = c.text(b.x, y, &format!("CUSTOMER {shown}"), CYAN);
    for x in b.x..end {
        c.put(x, y + 1, '▔', AZURE);
    }
    // A strip of barcode after it, to the banner's end.
    for x in end + 3..=b.right() {
        let ch = ['▌', '▐', '█', '▎', '▊', ' '][hash(x, n as i32, 0x57) as usize % 6];
        c.put(x, y, ch, AZURE);
    }
}

/// The brand's mark: its name in big type, spaced small under it.
fn brand(c: &mut Canvas, x: i32, y: i32, age: u64) {
    let reveal = ramp(age, 50, 40);
    for (i, ch) in BRAND.chars().enumerate() {
        let Some(rows) = glyph(ch) else {
            continue;
        };
        pixels(
            c,
            x + i as i32 * 6,
            y,
            5,
            7,
            |px, py| {
                rows[py as usize] >> (4 - px) & 1 == 1
                    && hash01(px + i as i32 * 6, py, 0xB4) < reveal
            },
            GLOW,
        );
    }
    c.text(x + 2, y + 5, typed(BRAND_LINE, reveal), CYAN);
}

// ---------------------------------------------------------------- the tiles

/// A category: a barcode, its digits, its label. Selected, the label lights
/// and ENTER shows under it; a beam reads the barcode as the selection
/// lands.
fn tile(c: &mut Canvas, b: Bx, k: usize, landed: Option<u64>, t: u64, age: u64) {
    let start = 40 + k as u64 * 8;
    let reveal = ramp(age, start, 12);
    let hop_flash = landed.is_some_and(|at| t < at + 10);
    frame(c, b, if hop_flash { GLOW } else { AZURE }, reveal);
    if reveal < 1.0 || b.w < 4 {
        return;
    }
    let (x0, x1) = (b.x + 1, b.right() - 1);
    let k = k as i32;
    // The beam across the barcode.
    let beam = landed
        .filter(|&at| t < at + BEAM)
        .map(|at| x0 + (ramp(t, at, BEAM) * (x1 - x0) as f32) as i32);
    let bars = ['▌', '▐', '█', '▍', '▎', '▊', '▏', ' '];
    for x in x0..=x1 {
        let ch = bars[hash(k, x - b.x, 0xBC) as usize % bars.len()];
        let fg = match beam {
            Some(bx) if x == bx => GLOW,
            Some(bx) if x == bx - 1 => mix(CYAN, GLOW, 0.5),
            _ => CYAN,
        };
        for y in b.y + 1..=b.bottom() - 4 {
            c.put(x, y, ch, fg);
        }
    }
    let digits: String = (0..(x1 - x0 + 1).min(15))
        .map(|i| char::from(b'0' + (hash(k, i, 0xD16) % 10) as u8))
        .collect();
    let (digits_y, rule, label_y) = (b.bottom() - 3, b.bottom() - 2, b.bottom() - 1);
    centered(c, x0, x1, digits_y, &digits, AZURE);
    if let Some(bx) = beam {
        c.put(bx, digits_y, '│', GLOW);
    }
    c.put(b.x, rule, '├', AZURE);
    c.put(b.right(), rule, '┤', AZURE);
    for x in x0..=x1 {
        c.put(x, rule, '─', AZURE);
    }
    let label: String = CATEGORIES[k as usize]
        .chars()
        .take((x1 - x0 + 1) as usize)
        .collect();
    if landed.is_some() {
        for x in b.x..=b.right() {
            c.put_on(x, label_y, ' ', INK, GLOW);
        }
        centered(c, x0, x1, label_y, &label, INK);
        // ENTER under it: pressed for a moment when it's picked, OPEN once
        // the account is confirmed.
        let pressed = (PICK..PICK + 12).contains(&t);
        let (fg, bg) = if pressed { (GLOW, AZURE) } else { (INK, GLOW) };
        for x in b.x..=b.right() {
            c.put_on(x, b.bottom(), ' ', fg, bg);
        }
        let word = if t >= CLOSED { "OPEN" } else { "ENTER" };
        centered(c, x0, x1, b.bottom(), word, fg);
        for x in x0..=x1 {
            c.bold(x, b.bottom());
            c.bold(x, label_y);
        }
    } else {
        centered(c, x0, x1, label_y, &label, CYAN);
    }
}

// ---------------------------------------------------------------- the dialog

fn dialog(c: &mut Canvas, b: Bx, t: u64, n: u64) {
    for y in b.y..=b.bottom() {
        for x in b.x..=b.right() {
            c.put_on(x, y, ' ', CYAN, PANE);
        }
    }
    frame(c, b, AZURE, 1.0);
    let (x0, x1) = (b.x + 1, b.right() - 1);
    // The header strip: the store, the brand, and a barcode that runs while
    // it scans.
    for x in b.x..=b.right() {
        c.put_on(x, b.y, ' ', INK, GLOW);
    }
    let end = c.text_bold(b.x + 2, b.y, STORE, INK);
    let end = c.text_bold(end + 2, b.y, &format!("{BRAND}+"), INK);
    let scroll = if (VERIFY..VERIFIED).contains(&t) {
        (t / 3) as i32
    } else {
        0
    };
    for x in (end + 3).max(b.right() - 18)..b.right() {
        let ch = ['▌', '▐', '█', '▎', '▊', ' '][hash(x + scroll, 0, 0xD1A) as usize % 6];
        c.put_on(x, b.y, ch, INK, GLOW);
    }
    if b.h < 11 {
        return;
    }
    let choice = method(n);
    let message = if t >= VERIFIED {
        "ACCOUNT CONFIRMED".to_string()
    } else if t >= VERIFY {
        let p = ramp(t, VERIFY, VERIFIED - VERIFY);
        format!("{}  {:>3}%", SCANS[choice], (p * 100.0) as u32)
    } else {
        "CONFIRM YOUR ACCOUNT".to_string()
    };
    let fg = if t >= VERIFIED { GLOW } else { CYAN };
    let shown = typed(&message, ramp(t, OPENED, 30));
    let len = message.chars().count() as i32;
    c.text(x0 + (x1 - x0 + 1 - len) / 2, b.y + 2, shown, fg);
    // The scan, in braille, under the message.
    if t >= VERIFY {
        let area = Bx {
            x: x0 + 2,
            y: b.y + 3,
            w: x1 - x0 - 3,
            h: b.h - 8,
        };
        let mut dots = Dots::new(c.w, c.h);
        scan(&mut dots, area, choice, t);
        let flash = 1.0 - ramp(t, VERIFIED, 40);
        let palette = if t >= VERIFIED {
            let lit = mix(CYAN, GLOW, flash);
            [lit, lit, lit, GLOW]
        } else {
            [DUSK, AZURE, CYAN, GLOW]
        };
        dots.flush(c, palette);
    }
    // The options, two by two.
    let mid = b.x + b.w / 2;
    let rule = b.bottom() - 4;
    for y in [rule, rule + 2] {
        c.put(b.x, y, '├', AZURE);
        c.put(b.right(), y, '┤', AZURE);
        for x in x0..=x1 {
            c.put(x, y, '─', AZURE);
        }
    }
    c.put(mid, rule, '┬', AZURE);
    c.put(mid, rule + 1, '│', AZURE);
    c.put(mid, rule + 2, '┼', AZURE);
    c.put(mid, rule + 3, '│', AZURE);
    c.put(mid, b.bottom(), '┴', AZURE);
    let path = [0, 1, 3, 2, choice];
    let hovered = (t >= HOVER).then(|| path[(((t - HOVER) / HOVER_GAP) as usize).min(4)]);
    for (i, option) in OPTIONS.iter().enumerate() {
        let y = rule + 1 + 2 * (i as i32 / 2);
        let (ox0, ox1) = if i % 2 == 0 {
            (x0, mid - 1)
        } else {
            (mid + 1, x1)
        };
        let label: String = option
            .chars()
            .take((ox1 - ox0 - 1).max(0) as usize)
            .collect();
        let on = hovered == Some(i) && t < VERIFY;
        let pressed = on && (PRESS..PRESSED).contains(&t);
        let chosen = i == choice && t >= VERIFY;
        let (fg, bg) = if pressed {
            (GLOW, AZURE)
        } else if on {
            (INK, GLOW)
        } else {
            (if chosen { GLOW } else { CYAN }, PANE)
        };
        for x in ox0..=ox1 {
            c.put_on(x, y, ' ', fg, bg);
        }
        let reveal = ramp(t, OPENED + 10, 30);
        centered(c, ox0, ox1, y, typed(&label, reveal), fg);
        if on || chosen {
            for x in ox0..=ox1 {
                c.bold(x, y);
            }
        }
    }
}

/// The scan for way `choice`, drawn into `area` as it runs.
fn scan(dots: &mut Dots, area: Bx, choice: usize, t: u64) {
    let (w, h) = (area.w * 2, area.h * 4);
    if w < 8 {
        return;
    }
    let (ox, oy) = (area.x * 2, area.y * 4);
    let p = ramp(t, VERIFY, VERIFIED - VERIFY);
    let (cx, cy) = (ox + w / 2, oy + h / 2);
    // Nothing strays out of the area.
    let mut set = |x: i32, y: i32, level: u8| {
        if (ox..ox + w).contains(&x) && (oy..oy + h).contains(&y) {
            dots.set(x, y, level);
        }
    };
    match choice {
        // The retina: an eye, its iris turning, a beam sweeping up and down.
        1 => {
            let rx = (w / 2 - 2).min(26);
            for dx in -rx..=rx {
                let f = dx as f32 / rx as f32;
                let lid = ((1.0 - f * f) * (h as f32 / 2.0 - 0.5)).round() as i32;
                set(cx + dx, cy - lid, 2);
                set(cx + dx, cy + lid, 2);
            }
            let spin = t as f32 * 0.08;
            for step in 0..32 {
                let a = step as f32 / 32.0 * std::f32::consts::TAU;
                if (step + (spin as i32)) % 8 < 6 {
                    let x = cx + (a.cos() * h as f32 * 0.7).round() as i32;
                    let y = cy + (a.sin() * h as f32 * 0.35).round() as i32;
                    set(x, y, 2);
                }
                let x = cx + (a.cos() * h as f32 * 0.3).round() as i32;
                let y = cy + (a.sin() * h as f32 * 0.16).round() as i32;
                set(x, y, 3);
            }
            let sweep = (p * 6.0).fract();
            let row = if (p * 6.0) as i32 % 2 == 0 {
                sweep
            } else {
                1.0 - sweep
            };
            let y = oy + (row * (h - 1) as f32) as i32;
            for dx in -rx - 2..=rx + 2 {
                set(cx + dx, y, 3);
            }
        }
        // The DNA: a double helix turning, lit as far as it's read.
        2 => {
            let read = (p * w as f32) as i32;
            for i in 0..w {
                let phase = i as f32 * 0.32 + t as f32 * 0.1;
                let a = (phase.sin() * (h as f32 / 2.0 - 1.0)).round() as i32;
                let level = if i < read { 3 } else { 1 };
                set(ox + i, cy + a, level);
                set(ox + i, cy - a, level.min(2));
                if i % 4 == 0 {
                    for y in (cy - a.abs())..=(cy + a.abs()) {
                        set(ox + i, y, if i < read { 2 } else { 0 });
                    }
                }
            }
            if read < w {
                for y in oy..oy + h {
                    set(ox + read, y, 3);
                }
            }
        }
        // The chip's fingerprint: ridges, read from the bottom up.
        _ => {
            let line = oy + h - 1 - (p * h as f32) as i32;
            for r in (2..=h + 2).step_by(3) {
                for step in 0..96 {
                    let a = step as f32 / 96.0 * std::f32::consts::TAU;
                    if hash(r, step / 6, 0xF1).is_multiple_of(5) {
                        continue;
                    }
                    let x = cx + (a.cos() * r as f32 * 1.6).round() as i32;
                    let y = cy + 2 + (a.sin() * r as f32 * 0.55).round() as i32;
                    if y < oy || y >= oy + h {
                        continue;
                    }
                    set(x, y, if y > line { 2 } else { 1 });
                }
            }
            for x in cx - 26..=cx + 26 {
                set(x, line, 3);
            }
        }
    }
}
