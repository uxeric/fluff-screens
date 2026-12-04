//! A key-vault terminal searching a wall of codes, in electric blue.
//!
//! A copyright line and a row of function keys sit over a title rule naming
//! the terminal and the directory it's in, with the key it's looking for at
//! the right. Under that, a wall of codes in columns: three framed pairs on
//! lit glass, then plain columns. A footer rule carries hex and a serial.
//!
//! The wall rains in, then the search runs: the columns scroll like reels at
//! their own speeds while a scan bar sweeps down. One at a time a character
//! of the key is found somewhere on the wall, lights up, and flies up into
//! the slot. With all eleven in the reels stop, the whole key's row lights
//! across the wall, and F5 presses itself. Then a wave sweeps the wall into
//! the next directory's codes. Only the keys, the glass, the scan bar and
//! the found characters paint a background.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::kit::{Canvas, Rgb, color, hash, mix, ramp, typed};

/// Found characters, the key caps.
const FROST: Rgb = (234, 244, 255);
/// The codes.
const AZURE: Rgb = (150, 190, 255);
/// Frames, rules, the faint codes.
const COBALT: Rgb = (40, 70, 190);
/// The glass behind the framed pairs.
const GLASS: Rgb = (8, 18, 56);
/// The scan bar and the key's row.
const ABYSS: Rgb = (14, 30, 88);
/// Type on a key cap.
const INK: Rgb = (10, 20, 50);

const COPYRIGHT: &str = "© TERRANE SYSTEMS CORPORATION. ALL RIGHTS RESERVED";
const TITLE: &str = "KVX TERMINAL";
const SERIAL: &str = "KESTRAN 71QX-BBRT-4LMN-Z2W8";
const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ0123456789";
/// Characters in a code, and in the key.
const CODE: usize = 11;

/// One directory: the search, the key found, the sweep into the next.
const CYCLE: u64 = 1500;
/// The wall rains in over this.
const RAIN: u64 = 70;
/// The reels start, a character is found every so often, then the reels stop.
const SEEK: u64 = 60;
const FIND: u64 = 100;
const FIND_GAP: u64 = 64;
const FLIGHT: u64 = 16;
const FOUND: u64 = 800;
/// F5 goes down when the key is found.
const PRESS: u64 = 24;
/// The wave into the next directory.
const SWEEP: u64 = 1300;
const SWEPT: u64 = 1390;

pub(crate) fn paint(buf: &mut Buffer, area: Rect, age: u64) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let mut c = Canvas::new(buf, area);
    let layout = Layout::new(c.w, c.h);
    let (t, n) = (age % CYCLE, age / CYCLE);
    let search = Search::new(&layout, n);
    chrome(&mut c, &layout, &search, t, n, age);
    wall(&mut c, &layout, &search, t, n, age);
    flights(&mut c, &layout, &search, t, n);
}

// ---------------------------------------------------------------- the codes

fn letter(roll: u32) -> char {
    char::from(ALPHABET[roll as usize % ALPHABET.len()])
}

/// Code `i` of column `k` in directory `n`.
fn code(n: u64, k: i32, i: i64) -> Vec<char> {
    (0..CODE)
        .map(|j| letter(hash(k * 100_003 + i as i32, n as i32, j as u32 + 0xC0)))
        .collect()
}

/// The key directory `n` is looking for.
fn key(n: u64) -> Vec<char> {
    (0..CODE)
        .map(|j| letter(hash(j as i32, n as i32, 0x6E7)))
        .collect()
}

/// The directory's path.
fn path(n: u64) -> String {
    format!("< /SRV/VAULT/CHOWN/KDX/{}", 40517 + n)
}

/// How far column `k`'s reel has turned by `t`: it runs from the start of
/// the search until the key is found, each column at its own pace.
fn turned(k: i32, n: u64, t: u64) -> i64 {
    let running = t.clamp(SEEK, FOUND) - SEEK;
    let pace = 18 + hash(k, n as i32, 0x5EED) % 40;
    (running / u64::from(pace)) as i64
}

/// Where each of the key's characters turns up, and the key itself.
struct Search {
    /// For each character of the key: when it's found, its column, which
    /// code, and where in the code.
    finds: Vec<(u64, i32, i64, usize)>,
    /// The column and code the whole key sits in once it's found.
    home: Option<(i32, i64)>,
}

impl Search {
    fn new(layout: &Layout, n: u64) -> Self {
        let cols = layout.columns.len() as i32;
        let rows = layout.rows();
        if cols == 0 || rows < 3 {
            return Self {
                finds: Vec::new(),
                home: None,
            };
        }
        let finds = (0..CODE)
            .map(|j| {
                let at = FIND + j as u64 * FIND_GAP;
                let roll = hash(j as i32, n as i32, 0xF1D);
                let k = (roll % cols as u32) as i32;
                let row = 1 + ((roll >> 8) % (rows as u32 - 2)) as i64;
                (
                    at,
                    k,
                    turned(k, n, at) + row,
                    ((roll >> 16) as usize) % CODE,
                )
            })
            .collect();
        let roll = hash(0, n as i32, 0x403E);
        let k = (roll % cols as u32) as i32;
        let row = 1 + ((roll >> 8) % (rows as u32 - 2)) as i64;
        Self {
            finds,
            home: Some((k, turned(k, n, FOUND) + row)),
        }
    }

    /// How many of the key's characters are in by `t`.
    fn found(&self, t: u64) -> usize {
        self.finds
            .iter()
            .filter(|(at, ..)| t >= at + FLIGHT)
            .count()
    }
}

// ---------------------------------------------------------------- layout

/// A column of codes: its x, and whether it's in a framed pair.
#[derive(Clone, Copy)]
struct Column {
    x: i32,
    framed: bool,
}

struct Layout {
    w: i32,
    columns: Vec<Column>,
    /// The framed pairs, as their outer left and right x.
    pairs: Vec<(i32, i32)>,
    /// The wall's top and bottom rows: the frames' rules.
    top: i32,
    bottom: i32,
    keys: Option<i32>,
    title: Option<i32>,
    footer: Option<i32>,
}

impl Layout {
    fn new(w: i32, h: i32) -> Self {
        let tall = h >= 12;
        let footer = tall.then_some(h - 2);
        let keys = (h >= 10).then_some(1);
        let title = (h >= 8).then_some(if keys.is_some() { 2 } else { 0 });
        let top = title.map_or(0, |y| y + 1);
        let bottom = footer.map_or(h - 1, |y| y - 1);
        let mut layout = Self {
            w,
            columns: Vec::new(),
            pairs: Vec::new(),
            top,
            bottom,
            keys,
            title,
            footer,
        };
        let code = CODE as i32;
        // A framed pair is two codes with a gap, padded and ruled each side;
        // a plain column is a code and its gap.
        let pair_w = code * 2 + 6;
        let plain_w = code + 2;
        let room = w - 4;
        let choice = [(3, 3), (3, 2), (2, 2), (2, 1), (1, 1), (1, 0), (0, 1)]
            .into_iter()
            .find(|&(pairs, plain)| pairs * (pair_w + 2) + plain * plain_w <= room);
        let Some((pairs, plain)) = choice else {
            return layout;
        };
        let used = pairs * (pair_w + 2) + plain * plain_w;
        let blocks = pairs + plain;
        let spare = (room - used) / blocks.max(1);
        let mut x = 2 + spare / 2;
        for _ in 0..pairs {
            layout.pairs.push((x, x + pair_w - 1));
            layout.columns.push(Column {
                x: x + 2,
                framed: true,
            });
            layout.columns.push(Column {
                x: x + 4 + code,
                framed: true,
            });
            x += pair_w + 2 + spare;
        }
        for _ in 0..plain {
            layout.columns.push(Column {
                x: x + 1,
                framed: false,
            });
            x += plain_w + spare;
        }
        layout
    }

    /// Rows of codes between the rules.
    fn rows(&self) -> i32 {
        (self.bottom - self.top - 1).max(0)
    }
}

// ---------------------------------------------------------------- the chrome

fn chrome(c: &mut Canvas, layout: &Layout, search: &Search, t: u64, n: u64, age: u64) {
    let notice = if layout.w >= COPYRIGHT.chars().count() as i32 + 4 {
        COPYRIGHT
    } else {
        COPYRIGHT.split('.').next().unwrap_or(COPYRIGHT)
    };
    c.text(2, 0, typed(notice, ramp(age, 0, 30)), AZURE);
    if let Some(y) = layout.keys {
        keys(c, layout.w, y, t, age);
    }
    if let Some(y) = layout.title {
        // The rule, the terminal's name, the path, and the slot.
        let reach = 1 + ((layout.w - 2) as f32 * ramp(age, 10, 30)) as i32;
        for x in 1..reach {
            c.put(x, y, '─', COBALT);
        }
        c.text(4, y, &format!(" {TITLE} "), AZURE);
        let shown = if t >= SWEEP { path(n + 1) } else { path(n) };
        let reveal = if t >= SWEEP {
            ramp(t, SWEEP, SWEPT - SWEEP)
        } else {
            ramp(age, 20, 30)
        };
        let slot_w = CODE as i32 + 8;
        let px = (layout.w / 2 - shown.len() as i32 / 2).max(TITLE.len() as i32 + 8);
        if px + shown.len() as i32 + 2 < layout.w - slot_w - 2 {
            c.text(px, y, &format!(" {} ", typed(&shown, reveal)), AZURE);
        }
        let sx = layout.w - 2 - slot_w;
        if sx > TITLE.len() as i32 + 8 {
            slot(c, sx, y, search, t, n);
        }
    }
    if let Some(y) = layout.footer {
        for x in 1..layout.w - 1 {
            c.put(x, y, '─', COBALT);
        }
        let hex: String = (0..6)
            .map(|k| format!("{:04X}", hash(k, n as i32, 0x4E7) % 0x10000))
            .collect::<Vec<_>>()
            .join(" ");
        c.text(3, y, &format!(" {hex} "), AZURE);
        let x = layout.w - 4 - SERIAL.len() as i32;
        if x > 36 {
            c.text(x, y, &format!(" {SERIAL} "), AZURE);
        }
    }
}

/// The slot: the key so far, a dot for each character still missing; lit
/// once it's whole.
fn slot(c: &mut Canvas, x: i32, y: i32, search: &Search, t: u64, n: u64) {
    let key = key(n);
    let found = if t >= SWEEP { 0 } else { search.found(t) };
    let done = found == CODE;
    let end = c.text(x, y, " SEEK ▕", AZURE);
    for (j, ch) in key.iter().enumerate() {
        let x = end + j as i32;
        if j < found {
            if done {
                c.put_on(x, y, *ch, INK, FROST);
            } else {
                c.put(x, y, *ch, FROST);
                c.bold(x, y);
            }
        } else {
            c.put(x, y, '·', COBALT);
        }
    }
    c.text(end + CODE as i32, y, "▏ ", AZURE);
}

fn keys(c: &mut Canvas, w: i32, y: i32, t: u64, age: u64) {
    const LABELS: [&str; 10] = [
        "Help", "Menu", "View", "Edit", "Copy", "NetCon", "Mkdir", "Delete", "PullDn", "Quit",
    ];
    let slot = (w - 2) / 10;
    let reveal = ramp(age, 20, 30);
    let pressed = (FOUND..FOUND + PRESS).contains(&t);
    for (i, label) in LABELS.iter().enumerate() {
        let x = 1 + i as i32 * slot;
        // Narrow, the cap sits right against its number.
        let gap = i32::from(slot >= 10);
        let after = c.text(x, y, typed(&format!("F{}", i + 1), reveal), AZURE) + gap;
        let room = slot - (after - x) - 1;
        if room < 3 || reveal < 1.0 {
            continue;
        }
        let shown: String = label.chars().take((room - 1) as usize).collect();
        let (fg, bg) = if pressed && i == 4 {
            (FROST, COBALT)
        } else {
            (INK, FROST)
        };
        for k in 0..room {
            c.put_on(after + k, y, ' ', fg, bg);
        }
        for (k, ch) in shown.chars().enumerate() {
            c.put_on(after + 1 + k as i32, y, ch, fg, bg);
        }
    }
}

// ---------------------------------------------------------------- the wall

fn wall(c: &mut Canvas, layout: &Layout, search: &Search, t: u64, n: u64, age: u64) {
    let rows = layout.rows();
    if rows < 1 || layout.columns.is_empty() {
        return;
    }
    let (top, bottom) = (layout.top, layout.bottom);
    // The glass and frames of the pairs.
    for &(x0, x1) in &layout.pairs {
        for y in top + 1..bottom {
            for x in x0 + 1..x1 {
                c.put_on(x, y, ' ', AZURE, GLASS);
            }
            c.put(x0, y, '│', COBALT);
            c.put(x1, y, '│', COBALT);
        }
        for x in x0..=x1 {
            c.put(x, top, '─', COBALT);
            c.put(x, bottom, '─', COBALT);
        }
        c.put(x0, top, '┌', COBALT);
        c.put(x1, top, '┐', COBALT);
        c.put(x0, bottom, '└', COBALT);
        c.put(x1, bottom, '┘', COBALT);
    }
    let seeking = (SEEK..FOUND).contains(&t);
    // The scan bar sweeps down while the search runs.
    let scan = seeking.then(|| top + 1 + ((t / 5) % rows as u64) as i32);
    // Once found, the key's row lights across the wall.
    let home_row = search.home.and_then(|(k, i)| {
        (FOUND..SWEEP).contains(&t).then(|| {
            let shown = i - turned(k, n, t);
            top + 1 + shown as i32
        })
    });
    // The wave front, sweeping left to right into the next directory.
    let wave =
        (t >= SWEEP).then(|| (ramp(t, SWEEP, SWEPT - SWEEP) * (layout.w + 12) as f32) as i32 - 6);
    // The key's row flares as F5 goes down, then settles.
    let bar = if (FOUND..FOUND + PRESS).contains(&t) {
        COBALT
    } else {
        ABYSS
    };
    let key_n = key(n);
    for (k, column) in layout.columns.iter().enumerate() {
        let k = k as i32;
        let offset = turned(k, n, t);
        for row in 0..rows {
            let y = top + 1 + row;
            // The rain on the way in: each column's head falls at its own
            // pace, lit, and the codes settle in behind it.
            let fall = (age as i32 - k * 4) as f32 * (0.5 + 0.1 * (k % 3) as f32);
            if age < RAIN + 40 && (row as f32) > fall {
                continue;
            }
            let head = age < RAIN + 40 && (fall - row as f32) < 1.5;
            let base_bg = if scan == Some(y) {
                Some(ABYSS)
            } else if home_row == Some(y) {
                Some(bar)
            } else if column.framed {
                Some(GLASS)
            } else {
                None
            };
            let index = offset + row as i64;
            let is_home = search.home == Some((k, index)) && t >= FOUND;
            let old = if is_home {
                key_n.clone()
            } else {
                code(n, k, index)
            };
            let next = code(n + 1, k, row as i64);
            for j in 0..CODE {
                let x = column.x + j as i32;
                let mut fg = if head { FROST } else { AZURE };
                let mut bg = base_bg;
                // Behind the wave the next directory's codes; at its front,
                // noise.
                let front = wave.map(|front| x - front);
                if let Some(d) = front
                    && d < -2
                {
                    let fg = if hash(x, y, 0xD1).is_multiple_of(9) {
                        mix(AZURE, COBALT, 0.6)
                    } else {
                        AZURE
                    };
                    match bg {
                        Some(bg) => c.put_on(x, y, next[j], fg, bg),
                        None => c.put(x, y, next[j], fg),
                    }
                    continue;
                }
                let mut ch = old[j];
                if let Some(d) = front
                    && d <= 2
                {
                    ch = letter(hash(x, y, (t / 2) as u32));
                    fg = if d.abs() <= 1 { FROST } else { AZURE };
                    if d.abs() <= 1 {
                        bg = Some(COBALT);
                    }
                }
                // A character the search found: it stays lit on the wall,
                // riding its reel, until the key is whole.
                let found = (t < SWEEP)
                    .then(|| {
                        search.finds.iter().position(|&(at, fk, fi, fj)| {
                            t >= at && fk == k && fi == index && fj == j
                        })
                    })
                    .flatten();
                if let Some(which) = found {
                    ch = key_n[which];
                    if t < FOUND {
                        fg = INK;
                        bg = Some(FROST);
                    } else {
                        fg = FROST;
                    }
                }
                if is_home && front.is_none_or(|d| d > 2) {
                    fg = INK;
                    bg = Some(FROST);
                }
                // The faint codes: a few cells dimmer, so the wall has grain.
                if bg.is_none() && hash(x, y, 0xD1).is_multiple_of(9) && !head {
                    fg = mix(AZURE, COBALT, 0.6);
                }
                match bg {
                    Some(bg) => c.put_on(x, y, ch, fg, bg),
                    None => c.put(x, y, ch, fg),
                }
                if fg == FROST || fg == INK {
                    c.bold(x, y);
                }
            }
        }
    }
    // Fill the gaps in a lit row too, so the bar reads as one.
    for (y, fill) in [(scan, ABYSS), (home_row, bar)] {
        let Some(y) = y.filter(|&y| y > top && y < bottom) else {
            continue;
        };
        for x in 1..layout.w - 1 {
            if let Some(cell) = c.cell(x, y)
                && cell.symbol() == " "
            {
                cell.set_bg(color(fill));
            }
        }
    }
}

/// Each character as it's found flies from its cell up to its place in the
/// slot.
fn flights(c: &mut Canvas, layout: &Layout, search: &Search, t: u64, n: u64) {
    let Some(title) = layout.title else {
        return;
    };
    let slot_x = layout.w - 2 - (CODE as i32 + 8) + 7;
    for (j, &(at, k, index, pos)) in search.finds.iter().enumerate() {
        if !(at..at + FLIGHT).contains(&t) {
            continue;
        }
        let Some(column) = layout.columns.get(k as usize) else {
            continue;
        };
        let (sx, sy) = (
            column.x + pos as i32,
            layout.top + 1 + (index - turned(k, n, t)) as i32,
        );
        let (dx, dy) = (slot_x + j as i32, title);
        let p = (t - at) as f32 / FLIGHT as f32;
        let e = p * p * (3.0 - 2.0 * p);
        let x = (sx as f32 + (dx - sx) as f32 * e).round() as i32;
        let y = (sy as f32 + (dy - sy) as f32 * e).round() as i32;
        c.put(x, y, key(n)[j], FROST);
        c.bold(x, y);
    }
}
