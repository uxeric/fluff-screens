//! Drawing helpers the text-mode scenes share: a clipped canvas in scene
//! coordinates, colour mixing, hashing for deterministic noise, and timing.

use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};

pub(crate) type Rgb = (u8, u8, u8);

pub(crate) struct Canvas<'a> {
    buf: &'a mut Buffer,
    area: Rect,
    pub(crate) w: i32,
    pub(crate) h: i32,
}

impl<'a> Canvas<'a> {
    pub(crate) fn new(buf: &'a mut Buffer, area: Rect) -> Self {
        Self {
            buf,
            area,
            w: i32::from(area.width),
            h: i32::from(area.height),
        }
    }

    pub(crate) fn cell(&mut self, x: i32, y: i32) -> Option<&mut Cell> {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return None;
        }
        let cx = self.area.x.checked_add(u16::try_from(x).ok()?)?;
        let cy = self.area.y.checked_add(u16::try_from(y).ok()?)?;
        self.buf.cell_mut((cx, cy))
    }

    pub(crate) fn put(&mut self, x: i32, y: i32, ch: char, fg: Rgb) {
        if let Some(cell) = self.cell(x, y) {
            cell.set_char(ch).set_fg(color(fg));
        }
    }

    pub(crate) fn put_on(&mut self, x: i32, y: i32, ch: char, fg: Rgb, bg: Rgb) {
        if let Some(cell) = self.cell(x, y) {
            cell.set_char(ch).set_fg(color(fg)).set_bg(color(bg));
        }
    }

    pub(crate) fn bold(&mut self, x: i32, y: i32) {
        if let Some(cell) = self.cell(x, y) {
            cell.set_style(Style::new().add_modifier(Modifier::BOLD));
        }
    }

    pub(crate) fn blank(&mut self, x: i32, y: i32) -> bool {
        let w = self.w;
        let h = self.h;
        if x < 0 || y < 0 || x >= w || y >= h {
            return false;
        }
        self.cell(x, y)
            .is_some_and(|cell| cell.symbol() == " " && cell.bg == Color::Reset)
    }

    /// Writes `text` from `x`; returns the column after it.
    pub(crate) fn text(&mut self, x: i32, y: i32, text: &str, fg: Rgb) -> i32 {
        let mut column = x;
        for ch in text.chars() {
            self.put(column, y, ch, fg);
            column += 1;
        }
        column
    }

    pub(crate) fn text_bold(&mut self, x: i32, y: i32, text: &str, fg: Rgb) -> i32 {
        let end = self.text(x, y, text, fg);
        for column in x..end {
            self.bold(column, y);
        }
        end
    }
}

/// 0 before `start`, 1 after `start + length`.
pub(crate) fn ramp(age: u64, start: u64, length: u64) -> f32 {
    match age.checked_sub(start) {
        None => 0.0,
        Some(t) if t >= length => 1.0,
        Some(t) => t as f32 / length as f32,
    }
}

pub(crate) fn typed(text: &str, reveal: f32) -> &str {
    let count = text.chars().count();
    let keep = ((count as f32) * reveal.clamp(0.0, 1.0)).ceil() as usize;
    let end = text
        .char_indices()
        .nth(keep)
        .map_or(text.len(), |(index, _)| index);
    &text[..end]
}

/// Slides row `y` sideways by `shift` cells, tinting what moved toward `tint`.
pub(crate) fn shift_row(c: &mut Canvas, y: i32, shift: i32, tint: Rgb, amount: f32) {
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
            cell.set_fg(color(mix((r, g, b), tint, amount)));
        }
    }
}

/// Runs `f` over every true-colour foreground and background on the canvas.
pub(crate) fn recolor(c: &mut Canvas, mut f: impl FnMut(i32, i32, Rgb) -> Rgb) {
    for y in 0..c.h {
        for x in 0..c.w {
            if let Some(cell) = c.cell(x, y) {
                if let Color::Rgb(r, g, b) = cell.fg {
                    cell.set_fg(color(f(x, y, (r, g, b))));
                }
                if let Color::Rgb(r, g, b) = cell.bg {
                    cell.set_bg(color(f(x, y, (r, g, b))));
                }
            }
        }
    }
}

pub(crate) fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    let t = t.clamp(0.0, 1.0);
    let channel =
        |from: u8, to: u8| (f32::from(from) + (f32::from(to) - f32::from(from)) * t).round() as u8;
    (channel(a.0, b.0), channel(a.1, b.1), channel(a.2, b.2))
}

pub(crate) fn color(rgb: Rgb) -> Color {
    Color::Rgb(rgb.0, rgb.1, rgb.2)
}

pub(crate) fn hash(x: i32, y: i32, n: u32) -> u32 {
    let mut mixed = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA6B)
        ^ n.wrapping_mul(0xC2B2_AE35);
    mixed ^= mixed >> 16;
    mixed = mixed.wrapping_mul(0x7FEB_352D);
    mixed ^= mixed >> 15;
    mixed
}

pub(crate) fn hash01(x: i32, y: i32, n: u32) -> f32 {
    (hash(x, y, n) & 0xFFFF) as f32 / 65535.0
}

/// A box in scene cells.
#[derive(Clone, Copy)]
pub(crate) struct Bx {
    pub(crate) x: i32,
    pub(crate) y: i32,
    pub(crate) w: i32,
    pub(crate) h: i32,
}

impl Bx {
    pub(crate) fn right(self) -> i32 {
        self.x + self.w - 1
    }

    pub(crate) fn bottom(self) -> i32 {
        self.y + self.h - 1
    }
}

/// A frame that traces itself in from its top-left corner as `reveal` goes 0 to 1.
pub(crate) fn frame(c: &mut Canvas, b: Bx, fg: Rgb, reveal: f32) {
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

/// 5x7 digits and capitals for titles, one row a byte, the leftmost pixel the
/// high bit of five. Only the letters some title spells.
pub(crate) fn glyph(ch: char) -> Option<[u8; 7]> {
    Some(match ch {
        '0' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        '1' => [
            0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        '2' => [
            0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111,
        ],
        '3' => [
            0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        '4' => [
            0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010,
        ],
        '5' => [
            0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110,
        ],
        '6' => [
            0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110,
        ],
        '7' => [
            0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000,
        ],
        '8' => [
            0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110,
        ],
        '9' => [
            0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100,
        ],
        'A' => [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
        'B' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110,
        ],
        'C' => [
            0b01111, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b01111,
        ],
        'D' => [
            0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110,
        ],
        'E' => [
            0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111,
        ],
        'G' => [
            0b01111, 0b10000, 0b10000, 0b10011, 0b10001, 0b10001, 0b01111,
        ],
        'I' => [
            0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
        'K' => [
            0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001,
        ],
        'L' => [
            0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111,
        ],
        'M' => [
            0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001,
        ],
        'N' => [
            0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001,
        ],
        'O' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'Q' => [
            0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101,
        ],
        'R' => [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
        'S' => [
            0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110,
        ],
        'T' => [
            0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100,
        ],
        'U' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110,
        ],
        'V' => [
            0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b01010, 0b00100,
        ],
        'W' => [
            0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001,
        ],
        _ => return None,
    })
}

/// A braille layer over the whole screen, with a brightness per cell.
pub(crate) struct Dots {
    w: i32,
    h: i32,
    bits: Vec<u8>,
    level: Vec<u8>,
}

impl Dots {
    pub(crate) fn new(w: i32, h: i32) -> Self {
        let size = (w.max(0) * h.max(0)) as usize;
        Self {
            w,
            h,
            bits: vec![0; size],
            level: vec![0; size],
        }
    }

    /// Lights the dot at (`x`, `y`) in dots: 2 across and 4 down a cell.
    pub(crate) fn set(&mut self, x: i32, y: i32, level: u8) {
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

    /// Draws the lit cells, each in `palette[level]`; the brightest bold.
    pub(crate) fn flush(&self, c: &mut Canvas, palette: [Rgb; 4]) {
        for y in 0..self.h {
            for x in 0..self.w {
                let i = (y * self.w + x) as usize;
                if self.bits[i] == 0 {
                    continue;
                }
                let ch = char::from_u32(0x2800 + u32::from(self.bits[i])).unwrap_or(' ');
                let fg = palette[usize::from(self.level[i].min(3))];
                c.put(x, y, ch, fg);
                if self.level[i] >= 3 {
                    c.bold(x, y);
                }
            }
        }
    }
}

/// Pixels in half blocks: `w` by `h` pixels from (`x`, `y`) in cells.
pub(crate) fn pixels(
    c: &mut Canvas,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    on: impl Fn(i32, i32) -> bool,
    fg: Rgb,
) {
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
