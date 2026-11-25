//! Red skull, sampled one half-block pixel at a time.
//!
//! Skull space is centred on the face: +x is right, +y is down, and the cranium and chin
//! sit near ±1. Empty pixels are left as `Color::Reset` so the terminal background shows through.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Color;

/// Forehead eye first, then the two sockets. Its drip is the long one.
const EYES: [Eye; 3] = [
    Eye {
        x: 0.0,
        y: -0.50,
        rx: 0.085,
        ry: 0.145,
        drip: 1.28,
        phase: 0.4,
    },
    Eye {
        x: -0.30,
        y: 0.00,
        rx: 0.15,
        ry: 0.11,
        drip: 0.62,
        phase: 1.7,
    },
    Eye {
        x: 0.32,
        y: 0.03,
        rx: 0.16,
        ry: 0.12,
        drip: 0.74,
        phase: 2.8,
    },
];

struct Eye {
    x: f32,
    y: f32,
    rx: f32,
    ry: f32,
    drip: f32,
    phase: f32,
}

struct Fit {
    x0: i32,
    y0: i32,
    width: i32,
    height: i32,
}

struct Sample {
    x: f32,
    y: f32,
    py: i32,
    nx: f32,
    ny: f32,
    tick: u64,
}

pub(crate) fn paint(buf: &mut Buffer, area: Rect, tick: u64) {
    let Some(fit) = fit(area) else {
        clear(buf, area);
        return;
    };
    for row in 0..area.height {
        for col in 0..area.width {
            let px = i32::from(col);
            let py = i32::from(row) * 2;
            let top = sample(px, py, &fit, tick);
            let bottom = sample(px, py + 1, &fit, tick);
            let Some(x) = area.x.checked_add(col) else {
                continue;
            };
            let Some(y) = area.y.checked_add(row) else {
                continue;
            };
            write_cell(&mut buf[(x, y)], top, bottom);
        }
    }
}

fn clear(buf: &mut Buffer, area: Rect) {
    for row in 0..area.height {
        for col in 0..area.width {
            let Some(x) = area.x.checked_add(col) else {
                continue;
            };
            let Some(y) = area.y.checked_add(row) else {
                continue;
            };
            buf[(x, y)].reset();
        }
    }
}

/// The lower pixel of a full cell is the cell background. That is the glyph, not a fill:
/// a cell with no ink is reset so the terminal background shows through.
fn write_cell(cell: &mut ratatui::buffer::Cell, top: Option<Color>, bottom: Option<Color>) {
    cell.reset();
    match (top, bottom) {
        (None, None) => {}
        (Some(color), None) => {
            cell.set_char('▀').set_fg(color);
        }
        (None, Some(color)) => {
            cell.set_char('▄').set_fg(color);
        }
        (Some(top), Some(bottom)) => {
            cell.set_char('▀').set_fg(top).set_bg(bottom);
        }
    }
}

fn fit(area: Rect) -> Option<Fit> {
    let pixels_wide = i32::from(area.width);
    let pixels_high = i32::from(area.height) * 2;
    if pixels_wide < 8 || pixels_high < 8 {
        return None;
    }
    let max_width = pixels_wide - 2;
    let max_height = pixels_high - 2;
    // The face is taller than it is wide. Half-blocks make the pixels square.
    let (width, height) = if max_width * 100 / 72 > max_height {
        (max_height * 72 / 100, max_height)
    } else {
        (max_width, max_width * 100 / 72)
    };
    if width < 8 || height < 8 {
        return None;
    }
    Some(Fit {
        x0: (pixels_wide - width) / 2,
        y0: (pixels_high - height) / 2,
        width,
        height,
    })
}

fn sample(px: i32, py: i32, fit: &Fit, tick: u64) -> Option<Color> {
    if px < fit.x0 || py < fit.y0 || px >= fit.x0 + fit.width || py >= fit.y0 + fit.height {
        return None;
    }
    let local_x = px - fit.x0;
    let local_y = py - fit.y0;
    shade(Sample {
        x: (local_x as f32 + 0.5) / fit.width as f32 * 2.0 - 1.0,
        y: (local_y as f32 + 0.5) / fit.height as f32 * 2.2 - 1.1,
        py,
        nx: 2.0 / fit.width as f32,
        ny: 2.2 / fit.height as f32,
        tick,
    })
}

fn shade(sample: Sample) -> Option<Color> {
    let x = sample.x + glitch_shift(sample.y, sample.tick);
    let y = sample.y;
    if let Some(color) = eye_at(x, y, sample.tick) {
        return Some(color);
    }
    if let Some(color) = drip_at(x, y, sample.tick, sample.nx, sample.ny) {
        return Some(color);
    }
    if nose(x, y) || mouth_void(x, y) || !skull(x, y) {
        return None;
    }
    if scanline_gap(sample.py, sample.tick) && !tooth(x, y) {
        return None;
    }
    Some(body(x, y, sample.nx, sample.ny, sample.tick))
}

fn eye_at(x: f32, y: f32, tick: u64) -> Option<Color> {
    let mut brightest = 0.0_f32;
    for eye in EYES {
        let pulse = 0.82 + 0.18 * (tick as f32 * 0.18 + eye.phase).sin();
        let distance = ellipse(x, y, eye.x, eye.y, eye.rx, eye.ry);
        if distance < 1.0 {
            brightest = brightest.max((1.0 - distance).powf(0.45) * pulse);
        }
    }
    (brightest > 0.02).then(|| eye_rgb(brightest))
}

fn drip_at(x: f32, y: f32, tick: u64, nx: f32, ny: f32) -> Option<Color> {
    let mut brightest = 0.0_f32;
    for eye in EYES {
        let start = eye.y + eye.ry * 0.35;
        if y < start {
            continue;
        }
        let length = eye.drip + 0.035 * (tick as f32 * 0.05 + eye.phase).sin();
        let distance = y - start;
        if length <= 0.0 || distance > length {
            continue;
        }
        let along = distance / length;
        let half = (eye.rx * 0.18 * (1.0 - along)).max(nx * 0.75);
        if (x - eye.x).abs() > half {
            continue;
        }
        let fade = (1.0 - along).powf(0.55);
        let bead_at = (tick as f32 * 0.03 + eye.phase).rem_euclid(1.0) * length;
        let bead = (1.0 - (distance - bead_at).abs() / (ny * 3.0)).clamp(0.0, 1.0);
        brightest = brightest.max((fade * 0.8 + bead * 0.7).clamp(0.0, 1.0));
    }
    (brightest > 0.05).then(|| drip_rgb(brightest))
}

fn body(x: f32, y: f32, nx: f32, ny: f32, tick: u64) -> Color {
    let mut level = if rim(x, y, nx, ny) { 0.9 } else { 0.5 };
    level *= 1.0 - 0.75 * cheek_hollow(x, y);
    if y < -0.62 {
        level = level.max(0.72);
    }
    if tooth(x, y) {
        level = level.max(0.84);
    }
    level *= 0.9 + 0.1 * (tick as f32 * 0.08).sin();
    red(level)
}

fn skull(x: f32, y: f32) -> bool {
    // The cranium is an ellipse. The jaw starts at that ellipse's width on the
    // cheek line and narrows to the chin, so the outline does not step or spike.
    const CHEEK: f32 = 0.08;
    const CHIN: f32 = 0.96;
    if !(-0.90..CHIN).contains(&y) {
        return false;
    }
    let cranium_half = |at: f32| {
        let ey = (at + 0.28) / 0.56;
        if ey.abs() >= 1.0 {
            0.0
        } else {
            0.76 * (1.0 - ey * ey).sqrt()
        }
    };
    let half = if y <= CHEEK {
        cranium_half(y)
    } else {
        let t = (y - CHEEK) / (CHIN - CHEEK);
        let cheek = cranium_half(CHEEK);
        0.12 + (cheek - 0.12) * (1.0 - t).powf(0.75)
    };
    half > 0.0 && x.abs() <= half
}

fn rim(x: f32, y: f32, nx: f32, ny: f32) -> bool {
    let dx = nx * 1.6;
    let dy = ny * 1.6;
    skull(x, y) && !(skull(x - dx, y) && skull(x + dx, y) && skull(x, y - dy) && skull(x, y + dy))
}

fn cheek_hollow(x: f32, y: f32) -> f32 {
    let one = |cx: f32, cy: f32| {
        let distance = ellipse(x, y, cx, cy, 0.18, 0.13);
        if distance < 1.0 { 1.0 - distance } else { 0.0 }
    };
    one(-0.32, 0.20).max(one(0.34, 0.22))
}

fn nose(x: f32, y: f32) -> bool {
    if !(0.18..0.44).contains(&y) {
        return false;
    }
    let t = (y - 0.18) / 0.26;
    let half = 0.018 + t * 0.10;
    x.abs() <= half
}

fn in_mouth(x: f32, y: f32) -> bool {
    if !(0.50..0.76).contains(&y) {
        return false;
    }
    let t = (y - 0.50) / 0.26;
    let half = 0.30 * (1.0 - (t - 0.35).powi(2) * 1.4).max(0.0);
    x.abs() <= half
}

fn tooth(x: f32, y: f32) -> bool {
    if !in_mouth(x, y) || (0.60..0.66).contains(&y) {
        return false;
    }
    let slot = (x + 0.30) / 0.60 * 6.0;
    if !(0.0..6.0).contains(&slot) {
        return false;
    }
    (0.22..0.78).contains(&slot.fract())
}

fn mouth_void(x: f32, y: f32) -> bool {
    in_mouth(x, y) && !tooth(x, y)
}

fn scanline_gap(py: i32, tick: u64) -> bool {
    (py as u64 + tick / 5).is_multiple_of(2)
}

fn glitch_shift(y: f32, tick: u64) -> f32 {
    let cycle = tick % 220;
    if !(14..22).contains(&cycle) {
        return 0.0;
    }
    let band = ((tick / 220) % 5) as f32 * 0.22 - 0.45;
    if (y - band).abs() < 0.04 {
        if cycle.is_multiple_of(2) {
            0.035
        } else {
            -0.028
        }
    } else {
        0.0
    }
}

fn ellipse(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> f32 {
    let ex = (x - cx) / rx;
    let ey = (y - cy) / ry;
    ex * ex + ey * ey
}

fn eye_rgb(level: f32) -> Color {
    let t = level.clamp(0.0, 1.0);
    Color::Rgb(255, channel(28.0 + 208.0 * t), channel(18.0 + 196.0 * t))
}

fn drip_rgb(level: f32) -> Color {
    let t = level.clamp(0.0, 1.0);
    Color::Rgb(
        channel(150.0 + 105.0 * t),
        channel(4.0 + 24.0 * t),
        channel(8.0 + 14.0 * t),
    )
}

fn red(level: f32) -> Color {
    let t = level.clamp(0.0, 1.0);
    Color::Rgb(
        channel(64.0 + 170.0 * t),
        channel(18.0 * t * t),
        channel(4.0 + 16.0 * t),
    )
}

fn channel(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}
