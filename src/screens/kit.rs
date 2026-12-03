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
