//! A red scanline hologram of a skull, drawn with half-block pixels.
//!
//! Skull space is centred on the face: +x is right, +y is down, the crown sits at
//! -1 and the chin at about +0.72. The skull fills nearly the whole height, crown
//! to chin, and stretches sideways toward the edges, and every other pixel row of
//! the art is a scanline.
//!
//! Glitch beams flash in bursts, vertical and full height, like the ones in
//! `examples/skull.mp4`. Every half minute to minute and a half the skull lunges:
//! the print tears, the eyes go out, then the face slams forward over a red flood
//! and pulls back, then cackles. Now and then it chuckles to itself. Empty pixels
//! are `Color::Reset`, so the terminal background shows through.

use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::Color;

/// The art's extent across: the left temple to the curl on the right cheek.
const LEFT: f32 = -0.72;
const RIGHT: f32 = 0.68;
/// The art's extent down: the crown to the chin.
const TOP: f32 = -1.0;
const BOTTOM: f32 = 0.74;
/// Share of the screen the skull may take: nearly all the height, a little less
/// of the width so the cheeks don't graze the frame.
const FILL_HIGH: f32 = 0.985;
const FILL_WIDE: f32 = 0.96;
/// How far the skull may stretch past its natural proportions to reach the
/// edges. Much past this the eyes smear into bars and it stops reading as a face.
const MAX_STRETCH: f32 = 1.6;
/// Glitch beams land within this distance of the centre line.
const BEAM_REACH: f32 = 0.6;
/// The event loop polls every 16 ms.
const TICKS_PER_SECOND: f32 = 60.0;
/// Below this a pixel is left to the terminal background.
const FLOOR: f32 = 0.14;

/// Forehead eye first, then the left and right sockets.
const EYES: [Eye; 3] = [
    Eye {
        x: -0.04,
        y: -0.50,
        rx: 0.115,
        ry: 0.105,
        spray: 0.0,
        crescent: true,
        phase: 0.4,
    },
    Eye {
        x: -0.34,
        y: -0.16,
        rx: 0.17,
        ry: 0.095,
        spray: -1.0,
        crescent: false,
        phase: 1.9,
    },
    Eye {
        x: 0.30,
        y: -0.15,
        rx: 0.165,
        ry: 0.095,
        spray: 0.4,
        crescent: false,
        phase: 3.1,
    },
];

/// Straight filaments under the eyes, stopping short of the chin; the
/// forehead's are mid-length.
const DRIPS: [Drip; 8] = [
    Drip {
        x: -0.075,
        y0: -0.46,
        y1: 0.08,
        phase: 0.1,
    },
    Drip {
        x: -0.035,
        y0: -0.44,
        y1: 0.27,
        phase: 0.55,
    },
    Drip {
        x: 0.005,
        y0: -0.45,
        y1: 0.15,
        phase: 0.8,
    },
    Drip {
        x: -0.35,
        y0: -0.12,
        y1: 0.62,
        phase: 0.3,
    },
    Drip {
        x: -0.295,
        y0: -0.12,
        y1: 0.30,
        phase: 0.95,
    },
    Drip {
        x: 0.245,
        y0: -0.11,
        y1: 0.02,
        phase: 0.45,
    },
    Drip {
        x: 0.31,
        y0: -0.11,
        y1: 0.46,
        phase: 0.0,
    },
    Drip {
        x: 0.36,
        y0: -0.11,
        y1: 0.18,
        phase: 0.7,
    },
];

struct Eye {
    x: f32,
    y: f32,
    rx: f32,
    ry: f32,
    /// Which side the bloom sprays toward: -1 left, +1 right.
    spray: f32,
    /// The forehead eye burns white down its right side.
    crescent: bool,
    phase: f32,
}

struct Drip {
    x: f32,
    y0: f32,
    y1: f32,
    phase: f32,
}

pub(crate) fn paint(buf: &mut Buffer, area: Rect, tick: u64) {
    let fit = Fit::new(area);
    let scare = Scare::at(tick);
    let laugh = Laugh::at(tick);
    let flash = if scare.storm {
        Some(storm(tick))
    } else if scare.running {
        None
    } else {
        flash(tick)
    };
    for row in 0..area.height {
        for col in 0..area.width {
            let (top, bottom) = match &fit {
                Some(fit) => {
                    let px = i32::from(col);
                    let py = i32::from(row) * 2;
                    (
                        shade(fit, px, py, &scare, &laugh, flash.as_ref(), tick),
                        shade(fit, px, py + 1, &scare, &laugh, flash.as_ref(), tick),
                    )
                }
                None => (None, None),
            };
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

/// The lower pixel of a full cell is the cell background. That is the glyph, not a fill:
/// a cell with no ink is reset so the terminal background shows through.
fn write_cell(cell: &mut Cell, top: Option<Color>, bottom: Option<Color>) {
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

// ---------------------------------------------------------------------------
// Fit

/// Where skull space sits on the screen. Across and down have their own scales,
/// so the skull can stretch toward the edges of a wide terminal.
struct Fit {
    /// Screen centre, in pixels.
    cx: f32,
    cy: f32,
    /// Skull space at the screen centre.
    mid_x: f32,
    mid_y: f32,
    /// Skull units per pixel, across and down.
    tx: f32,
    ty: f32,
}

impl Fit {
    fn new(area: Rect) -> Option<Self> {
        let wide = f32::from(area.width);
        let high = f32::from(area.height) * 2.0;
        let tall = high * FILL_HIGH / (BOTTOM - TOP);
        let broad = wide * FILL_WIDE / (RIGHT - LEFT);
        // Fill the height and stretch sideways as far as reads as a face. On a
        // narrow terminal the width decides, and the height may stretch a little.
        let across = broad.min(tall * MAX_STRETCH);
        let down = tall.min(across * 1.3);
        if across < 4.0 || down < 4.0 {
            return None;
        }
        Some(Self {
            cx: wide / 2.0,
            cy: high / 2.0,
            mid_x: (LEFT + RIGHT) / 2.0,
            mid_y: (TOP + BOTTOM) / 2.0,
            tx: 1.0 / across,
            ty: 1.0 / down,
        })
    }

    /// The skull-space point under a pixel. During a scare the view zooms toward
    /// the eyes, shakes, and tears sideways in slices. Laughing, the head bobs up.
    fn hit(&self, px: i32, py: i32, scare: &Scare, laugh: &Laugh) -> Hit {
        let sx = px as f32 + 0.5 + scare.shake as f32;
        let sy = py as f32 + 0.5;
        // At rest the screen centre shows the middle of the skull; fully zoomed
        // it shows the eyes.
        let pull = ((scare.zoom - 1.0) / (LUNGE_ZOOM - 1.0)).clamp(0.0, 1.0);
        let focus_x = self.mid_x + (FOCUS.0 - self.mid_x) * pull;
        let focus_y = self.mid_y + (FOCUS.1 - self.mid_y) * pull;
        let fx = self.tx / scare.zoom;
        let fy = self.ty / scare.zoom;
        let mut x = focus_x + (sx - self.cx) * fx;
        let y = focus_y + (sy - self.cy) * fy + laugh.lift;
        let row = ((y + 1.0) / self.ty).floor() as i32;
        x += scare.tear_at(row);
        Hit {
            x,
            y,
            col: (x / self.tx).floor() as i32,
            row,
            tx: self.tx,
            ty: self.ty,
            fx,
            fy,
        }
    }
}

/// One pixel in skull space.
#[derive(Clone, Copy)]
struct Hit {
    x: f32,
    y: f32,
    /// Art pixel indices from the centre line and the crown, for noise that stays
    /// put. Scanlines count `row`.
    col: i32,
    row: i32,
    /// Skull units per art pixel, which sets the size of printed detail.
    tx: f32,
    ty: f32,
    /// Skull units this screen pixel covers. Smaller than `tx`, `ty` while zoomed.
    fx: f32,
    fy: f32,
}

impl Hit {
    fn on_art(self) -> bool {
        (LEFT..=RIGHT).contains(&self.x) && (-1.0..=1.0).contains(&self.y)
    }

    /// Whether a vertical line at `x`, `half` wide, passes through this pixel.
    /// A line thinner than a pixel still lands on exactly one column.
    fn on_line(self, x: f32, half: f32) -> bool {
        (self.x - x).abs() <= half.max(self.fx * 0.5)
    }
}

// ---------------------------------------------------------------------------
// Shading

enum Glow {
    /// Final colour: a hot core or a burning rim.
    Paint(Color),
    /// A level on the red ramp, for the bloom.
    Level(f32),
}

fn shade(
    fit: &Fit,
    px: i32,
    py: i32,
    scare: &Scare,
    laugh: &Laugh,
    flash: Option<&Flash>,
    tick: u64,
) -> Option<Color> {
    if scare.dark {
        return None;
    }
    let hit = fit.hit(px, py, scare, laugh);
    // In the flood the print turns to shadow, so the blazing eyes are all that's lit.
    let shadow = scare.flood > 0.4;
    match ink(hit, scare, laugh, flash, tick) {
        Some(Glow::Paint(color)) => Some(color),
        Some(Glow::Level(_)) if shadow => Some(Color::Rgb(14, 0, 0)),
        Some(Glow::Level(level)) => Some(red(level)),
        None if scare.flood > 0.05 => {
            // The flood is scanlined too: every other screen row runs darker.
            let row = if py.rem_euclid(2) == 0 { 1.0 } else { 0.55 };
            let f = scare.flood * row;
            Some(Color::Rgb(channel(24.0 + 176.0 * f), 0, channel(8.0 * f)))
        }
        None => None,
    }
}

/// The skull's own light at a point: an eye's colour, a red level, or nothing.
fn ink(hit: Hit, scare: &Scare, laugh: &Laugh, flash: Option<&Flash>, tick: u64) -> Option<Glow> {
    if !hit.on_art() {
        return None;
    }
    let mut level = match eye(hit, scare, laugh, tick) {
        Some(Glow::Paint(color)) => return Some(Glow::Paint(color)),
        Some(Glow::Level(glow)) => glow,
        None => 0.0,
    };
    level = level.max(drip(hit, tick));
    let beam = flash.map_or(Beam::NONE, |flash| flash.beam(hit));
    // A wide beam shoves the scanlines sideways; the eyes and drips stay put.
    let shoved = Hit {
        x: hit.x + beam.shove,
        ..hit
    };
    level = level.max(features(shoved, laugh.drop, tick));
    level = level.max(scanline(shoved, laugh.drop, tick));
    if beam.fill > 0.0 {
        level = if level > FLOOR {
            (level * 1.3 + 0.08).min(1.0)
        } else {
            0.5
        };
    }
    if beam.edge {
        level = level.max(0.93);
    }
    // The whole print brightens a touch while a burst is flashing.
    if flash.is_some() {
        level *= 1.06;
    }
    (level > FLOOR).then_some(Glow::Level(level))
}

fn eye(hit: Hit, scare: &Scare, laugh: &Laugh, tick: u64) -> Option<Glow> {
    if scare.eyes == Eyes::Out {
        return None;
    }
    let seconds = tick as f32 / TICKS_PER_SECOND;
    let mut bloom = 0.0_f32;
    let squint = laugh.amount;
    for eye in &EYES {
        let ex = (hit.x - eye.x) / eye.rx;
        // Laughing, the eyes narrow and their lower edge bows up into a ^.
        let ey = (hit.y - eye.y) / (eye.ry * (1.0 - 0.3 * squint));
        let d = (ex * ex + ey * ey).sqrt();
        let shut = squint > 0.25 && ey > 1.3 * ex * ex - 0.25 + (1.0 - squint) * 2.0;
        let pulse = 0.5 + 0.5 * (seconds * 1.7 + eye.phase).sin();
        let core = 0.56 + 0.06 * pulse;
        // However small the skull, the centre pixel of each eye burns.
        let centre = (hit.x - eye.x).abs() <= hit.fx * 0.5 && (hit.y - eye.y).abs() <= hit.fy * 0.5;
        if shut && d < 1.0 {
            continue;
        }
        if scare.eyes == Eyes::Blaze && d < 1.12 {
            // Lunging, the eyes burn white to the rim and a little past it.
            let heat = (1.0 - d / 1.12).clamp(0.0, 1.0);
            return Some(Glow::Paint(Color::Rgb(
                255,
                channel(205.0 + 50.0 * heat),
                channel(180.0 + 70.0 * heat),
            )));
        }
        if eye.crescent && ex > 0.3 && d < 0.94 {
            return Some(Glow::Paint(Color::Rgb(255, 214, 194)));
        }
        if d < core || centre {
            let heat = (1.0 - d / core).clamp(0.0, 1.0);
            return Some(Glow::Paint(Color::Rgb(
                255,
                channel(152.0 + 86.0 * heat),
                channel(118.0 + 88.0 * heat),
            )));
        }
        if d < 1.0 {
            let edge = 1.0 - (d - core) / (1.0 - core);
            return Some(Glow::Paint(Color::Rgb(
                255,
                channel(66.0 + 46.0 * edge),
                channel(42.0 + 20.0 * edge),
            )));
        }
        // Sprayed bloom: dots that thin out with distance and lean to one side.
        let reach = 1.5 + 0.08 * pulse;
        if d < reach {
            let side = (ex / d * eye.spray).clamp(-1.0, 1.0);
            let odds = (reach - d) / (reach - 1.0) * (0.75 + 0.3 * side);
            // The spray reseeds a few times a second, each eye on its own beat,
            // so the bloom fizzes without the whole face flickering at once.
            let beat = (tick + (eye.phase * 10.0) as u64) / 11 % 64;
            let seed = 40 + u32::try_from(beat).unwrap_or(0);
            if hash01(hit.col, hit.row, seed) < odds {
                bloom = bloom.max(0.5 + 0.35 * (reach - d) / (reach - 1.0));
            }
        }
    }
    (bloom > 0.0).then_some(Glow::Level(bloom))
}

fn drip(hit: Hit, tick: u64) -> f32 {
    let seconds = tick as f32 / TICKS_PER_SECOND;
    let half = hit.tx * 0.35;
    let mut level = 0.0_f32;
    for drip in &DRIPS {
        if !(drip.y0..drip.y1).contains(&hit.y) || !hit.on_line(drip.x, half) {
            continue;
        }
        let along = (hit.y - drip.y0) / (drip.y1 - drip.y0);
        // A bright slug slides down each filament.
        let head = (seconds / 3.2 + drip.phase).rem_euclid(1.0);
        let slug = (1.0 - (along - head).abs() * 9.0).clamp(0.0, 1.0);
        level = level.max(0.86 - 0.14 * along + 0.18 * slug);
    }
    level
}

/// Solid shapes in the print: the forehead bar, the lit bridge of the
/// nose, the teeth, the chin line, and the smudge beside the teeth. The lower
/// teeth and the chin ride on the jaw, which `drop` lowers.
fn features(hit: Hit, drop: f32, tick: u64) -> f32 {
    let (x, y) = (hit.x, hit.y);
    let grain = hash01(hit.col, hit.row, 7);
    if (0.15..0.235).contains(&x) && (-0.97..-0.64).contains(&y) {
        return 0.8 + 0.12 * grain;
    }
    if inside(
        x,
        y,
        &[(0.01, -0.36), (0.11, -0.40), (0.30, 0.10), (0.17, 0.14)],
    ) {
        return 0.68 + 0.2 * grain;
    }
    if let Some(level) = teeth(hit, drop) {
        return level;
    }
    let jaw = hit.ty * 0.5;
    if (x - 0.19).abs() < 0.07 && (y - drop - 0.72).abs() < jaw {
        let segment = (x / (hit.tx * 3.0)).floor() as i32;
        if hash01(segment, 3, 21) < 0.72 {
            return 0.5;
        }
    }
    let smudge = ellipse(x, y, -0.12, 0.34, 0.17, 0.12);
    if smudge < 1.0 {
        let seed = 30 + u32::try_from(tick / 11 % 16).unwrap_or(0);
        if hash01(hit.col / 2, hit.row, seed) < 0.32 * (1.0 - smudge) {
            return 0.32;
        }
    }
    0.0
}

/// Two rows of blocky teeth, each tooth a stack of short dashes. The upper row
/// is fixed to the skull; the lower row rides on the jaw, `drop` below it.
fn teeth(hit: Hit, drop: f32) -> Option<f32> {
    let (x, y) = (hit.x, hit.y);
    if !(0.04..0.40).contains(&x) {
        return None;
    }
    let row = if (0.21..0.37).contains(&y) {
        0
    } else if (0.42..0.58).contains(&(y - drop)) {
        1
    } else {
        return None;
    };
    let pitch = 0.072;
    let slot = ((x - 0.04) / pitch).floor() as i32;
    let n = hash(slot, row, 9);
    if n.is_multiple_of(9) {
        return None;
    }
    let within = ((x - 0.04) / pitch).fract();
    if !(0.1..0.8).contains(&within) {
        return None;
    }
    // The teeth sit on the same scanlines as the cranium.
    if hit.row.rem_euclid(2) == 1 || hash01(hit.col / 2, hit.row, 10 + row as u32) < 0.08 {
        return None;
    }
    Some(0.72 + 0.08 * ((n >> 8) % 3) as f32)
}

/// The cranium and the jaw: broken horizontal scanlines whose density follows
/// the light. Every other pixel row is a line, counted from the crown.
fn scanline(hit: Hit, drop: f32, tick: u64) -> f32 {
    if hit.row.rem_euclid(2) == 1 {
        return 0.0;
    }
    let row = hit.row.div_euclid(2);
    let rag = (hash01(row, 0, 11) - 0.5) * 0.07;
    let density = cranium(hit.x + rag, hit.y).max(mandible(hit.x + rag, hit.y - drop));
    if density <= 0.0 {
        return 0.0;
    }
    // A few lines re-randomise now and then, so the print never sits still.
    let restless = hash01(row, i32::try_from(tick / 9).unwrap_or(0), 14) < 0.05;
    let seed = if restless { 15 } else { 13 };
    let dash = hit.tx * 3.5;
    let offset = hash01(row, 1, 12) * dash;
    let segment = ((hit.x + offset) / dash).floor() as i32;
    if density < hash01(segment, row, seed) * 0.85 + 0.05 {
        return 0.0;
    }
    0.16 + 0.8 * density
}

/// Scanline density inside the skull, zero outside it.
fn cranium(x: f32, y: f32) -> f32 {
    let dome = superellipse(x, y, 0.0, -0.5, 0.66, 0.48, 2.8);
    let parts = [
        dome,
        ellipse(x, y, -0.50, -0.22, 0.20, 0.18),
        ellipse(x, y, -0.40, -0.05, 0.24, 0.16),
        ellipse(x, y, 0.40, -0.12, 0.22, 0.19),
    ];
    let depth = parts
        .iter()
        .map(|d| 1.0 - d.sqrt())
        .fold(f32::MIN, f32::max);
    let ear = ear(x, y);
    if depth <= 0.0 && ear <= 0.0 {
        return 0.0;
    }
    let cuts = [
        ellipse(x, y, -0.70, -0.42, 0.09, 0.07),
        ellipse(x, y, 0.68, -0.30, 0.06, 0.07),
        ellipse(x, y, -0.03, 0.03, 0.12, 0.15),
        ellipse(x, y, 0.13, -0.36, 0.10, 0.12),
    ];
    if cuts.iter().any(|d| *d < 1.0) {
        return 0.0;
    }
    for eye in &EYES {
        let socket = if eye.crescent { 1.3 } else { 1.4 };
        if ellipse(x, y, eye.x, eye.y, eye.rx * socket, eye.ry * socket) < 1.0 {
            return 0.0;
        }
    }
    if depth <= 0.0 {
        return ear;
    }
    let mut level = 0.38 + 0.56 * smoothstep(-0.45, 0.4, x);
    level *= 1.0 - 0.45 * bump(ellipse(x, y, -0.22, -0.70, 0.24, 0.17));
    if depth < 0.14 {
        level += 0.22;
    }
    let spill = EYES
        .iter()
        .map(|eye| bump(ellipse(x, y, eye.x, eye.y, eye.rx * 2.4, eye.ry * 2.8)))
        .fold(0.0, f32::max);
    (level + 0.35 * spill).min(1.0)
}

/// The lower jaw: a dim U of scanlines that cups the teeth, from under the
/// cheeks round to the chin. It's what drops when the skull laughs.
fn mandible(x: f32, y: f32) -> f32 {
    if y < 0.16 {
        return 0.0;
    }
    let d = ellipse(x, y, 0.12, 0.36, 0.37, 0.33).sqrt();
    if !(0.8..1.0).contains(&d) {
        return 0.0;
    }
    // Brighter toward the chin, where the light from above catches it.
    0.3 + 0.25 * smoothstep(0.3, 0.65, y)
}

/// The curl on the right cheek: an open ring with a tail.
fn ear(x: f32, y: f32) -> f32 {
    let (dx, dy) = (x - 0.58, y - 0.06);
    let r = (dx * dx + dy * dy).sqrt();
    let angle = dy.atan2(dx);
    if (r - 0.06).abs() < 0.026 && !(1.6..2.9).contains(&angle) {
        return 0.6;
    }
    if (0.53..0.58).contains(&x) && (0.12..0.2).contains(&y) {
        return 0.5;
    }
    0.0
}

// ---------------------------------------------------------------------------
// Glitch beams

/// One flash of a glitch burst.
struct Flash {
    x: f32,
    kind: Kind,
    width: f32,
    shove: f32,
}

enum Kind {
    /// Two hairlines a couple of texels apart.
    Pair,
    /// Three hairlines, unevenly spaced.
    Triple,
    /// A wide translucent band with bright edges that shoves the art inside it.
    Band,
}

struct Beam {
    edge: bool,
    fill: f32,
    shove: f32,
}

impl Beam {
    const NONE: Beam = Beam {
        edge: false,
        fill: 0.0,
        shove: 0.0,
    };
}

impl Flash {
    fn beam(&self, hit: Hit) -> Beam {
        let t = hit.tx;
        let line = |x: f32| hit.on_line(x, t * 0.4);
        match self.kind {
            Kind::Pair => Beam {
                edge: line(self.x) || line(self.x + t * 2.5),
                ..Beam::NONE
            },
            Kind::Triple => Beam {
                edge: line(self.x) || line(self.x + t * 2.5) || line(self.x + t * 6.5),
                ..Beam::NONE
            },
            Kind::Band => {
                let half = self.width * t * 0.5;
                let offset = hit.x - self.x;
                if offset.abs() > half + hit.fx * 0.5 {
                    return Beam::NONE;
                }
                Beam {
                    edge: line(self.x - half) || line(self.x + half),
                    fill: 1.0,
                    shove: self.shove * t,
                }
            }
        }
    }
}

/// Bursts of one- and two-frame flashes, each somewhere new on the skull, with
/// quiet stretches of a second or more between them.
fn flash(tick: u64) -> Option<Flash> {
    const CYCLE: u64 = 150;
    let burst = tick / CYCLE;
    let seed = i32::try_from(burst % 100_000).unwrap_or(0);
    if hash(seed, 0, 31).is_multiple_of(4) {
        return None;
    }
    let start = 12 + u64::from(hash(seed, 1, 31) % 100);
    let length = 8 + u64::from(hash(seed, 2, 31) % 12);
    let local = (tick % CYCLE).checked_sub(start)?;
    if local >= length || local % 3 == 2 {
        return None;
    }
    let step = i32::try_from(local / 3).unwrap_or(0);
    let n = hash(seed, step + 3, 32);
    if n.is_multiple_of(5) {
        return None;
    }
    let x = (hash01(seed, step + 3, 33) * 2.0 - 1.0) * BEAM_REACH;
    let kind = match n % 7 {
        0 | 1 => Kind::Band,
        2 | 3 => Kind::Triple,
        _ => Kind::Pair,
    };
    let shove = if n.is_multiple_of(2) { 2.0 } else { -2.0 };
    Some(Flash {
        x,
        kind,
        width: 5.0 + (n % 5) as f32,
        shove,
    })
}

/// A burst-of-everything beam for the scare: a new one every frame, anywhere.
fn storm(tick: u64) -> Flash {
    let seed = i32::try_from(tick % 100_000).unwrap_or(0);
    let n = hash(seed, 0, 41);
    let kind = match n % 3 {
        0 => Kind::Band,
        1 => Kind::Triple,
        _ => Kind::Pair,
    };
    Flash {
        x: (hash01(seed, 1, 41) * 2.0 - 1.0) * BEAM_REACH,
        kind,
        width: 6.0 + (n % 9) as f32,
        shove: if n.is_multiple_of(2) { 4.0 } else { -4.0 },
    }
}

// ---------------------------------------------------------------------------
// The scare

/// How long a scare lasts: warning, lunge, retreat, a beat of black.
const SCARE_TICKS: u64 = 70;
/// Scares are scheduled once per minute-long cycle, somewhere in its back half.
const SCARE_CYCLE: u64 = 3600;
/// How close the lunge gets: the eyes and teeth fill the screen.
const LUNGE_ZOOM: f32 = 1.9;
/// What the lunge zooms toward: between the forehead eye and the sockets.
const FOCUS: (f32, f32) = (-0.02, -0.2);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Eyes {
    Lit,
    Out,
    Blaze,
}

/// What the scare is doing to this frame. Outside a scare everything is at rest.
struct Scare {
    running: bool,
    /// Ticks since the scare began.
    t: u64,
    zoom: f32,
    /// The red wash behind the skull, 0 to 1. It rises once and fades: one flash,
    /// never a strobe.
    flood: f32,
    /// How hard the print tears into sideways slices, 0 to 1.
    tear: f32,
    /// Horizontal camera shake, in pixels.
    shake: i32,
    eyes: Eyes,
    /// Beams every frame instead of the usual bursts.
    storm: bool,
    /// The cut to black before the skull comes back.
    dark: bool,
}

impl Scare {
    const REST: Scare = Scare {
        running: false,
        t: 0,
        zoom: 1.0,
        flood: 0.0,
        tear: 0.0,
        shake: 0,
        eyes: Eyes::Lit,
        storm: false,
        dark: false,
    };

    fn at(tick: u64) -> Self {
        let Some(t) = since_scare(tick) else {
            return Self::REST;
        };
        if t >= SCARE_TICKS {
            return Self::REST;
        }
        let running = Self {
            running: true,
            t,
            ..Self::REST
        };
        match t {
            // Warning: the print starts tearing, beams storm, the eyes stutter
            // and then go out.
            0..18 => Self {
                tear: t as f32 / 18.0,
                storm: true,
                eyes: if t >= 10 || (t >= 4 && t % 3 == 0) {
                    Eyes::Out
                } else {
                    Eyes::Lit
                },
                ..running
            },
            // Lunge: the face slams forward over the flood, eyes blazing.
            18..30 => {
                let p = (t - 18) as f32 / 12.0;
                const SHAKE: [i32; 6] = [4, -3, 3, -2, 2, -1];
                Self {
                    zoom: LUNGE_ZOOM - 0.3 * p,
                    flood: 1.0 - 0.3 * p,
                    tear: 0.6,
                    shake: SHAKE[usize::try_from((t - 18) % 6).unwrap_or(0)],
                    eyes: Eyes::Blaze,
                    storm: true,
                    ..running
                }
            }
            // Retreat: it eases back to where it was while the flood drains away.
            30..58 => {
                let p = (t - 30) as f32 / 28.0;
                let ease = 1.0 - (1.0 - p).powi(3);
                Self {
                    zoom: (LUNGE_ZOOM - 0.3) + (1.0 - (LUNGE_ZOOM - 0.3)) * ease,
                    flood: 0.7 * (1.0 - p) * (1.0 - p),
                    tear: 0.5 * (1.0 - p),
                    eyes: if p < 0.3 { Eyes::Blaze } else { Eyes::Lit },
                    storm: t % 4 == 0,
                    ..running
                }
            }
            _ => Self {
                dark: true,
                ..running
            },
        }
    }

    /// Sideways shift for an art row: slices of three rows jump left or right,
    /// re-dealt every other frame.
    fn tear_at(&self, row: i32) -> f32 {
        if self.tear <= 0.0 {
            return 0.0;
        }
        let slice = row.div_euclid(3);
        let deal = i32::try_from(self.t / 2).unwrap_or(0);
        if hash01(slice, deal, 62) > 0.45 {
            return 0.0;
        }
        (hash01(slice, deal, 61) * 2.0 - 1.0) * self.tear * 0.18
    }
}

/// Where this minute's scare starts, in ticks into the cycle. Each cycle's scare
/// lands 25 to 55 seconds in, so they come 30 to 90 seconds apart and never in
/// the first 25 seconds.
fn scare_start(tick: u64) -> u64 {
    let cycle = i32::try_from(tick / SCARE_CYCLE % 100_000).unwrap_or(0);
    1500 + u64::from(hash(cycle, 0, 51) % 1800)
}

/// Ticks since this cycle's scare began, if it has.
fn since_scare(tick: u64) -> Option<u64> {
    (tick % SCARE_CYCLE).checked_sub(scare_start(tick))
}

// ---------------------------------------------------------------------------
// The laugh

/// The cackle that follows every scare: it got you, and it knows it.
const CACKLE_TICKS: u64 = 150;
/// A chuckle to itself, about once every half minute.
const CHUCKLE_TICKS: u64 = 80;
const CHUCKLE_CYCLE: u64 = 1800;
/// One "ha": the jaw opens and snaps shut about six times a second.
const HA_TICKS: u64 = 10;
/// How far the jaw drops on a full "ha", in skull units.
const JAW_DROP: f32 = 0.2;

/// What the laugh is doing to this frame. Outside a laugh everything is at rest.
struct Laugh {
    /// How hard it's laughing, 0 to 1: it builds in and trails off.
    amount: f32,
    /// How far the jaw hangs open.
    drop: f32,
    /// How far the head has bobbed up.
    lift: f32,
}

impl Laugh {
    const REST: Laugh = Laugh {
        amount: 0.0,
        drop: 0.0,
        lift: 0.0,
    };

    fn at(tick: u64) -> Self {
        if let Some(t) = since_scare(tick) {
            // Right after the scare's beat of black, the face comes back cackling.
            if let Some(l) = t.checked_sub(SCARE_TICKS)
                && l < CACKLE_TICKS
            {
                return Self::shape(l, CACKLE_TICKS, 1.0);
            }
            // No chuckle crowding the scare or its cackle.
            if t < SCARE_TICKS + CACKLE_TICKS + 120 {
                return Self::REST;
            }
        } else if scare_start(tick) - tick % SCARE_CYCLE < CHUCKLE_TICKS + 60 {
            return Self::REST;
        }
        let cycle = i32::try_from(tick / CHUCKLE_CYCLE % 100_000).unwrap_or(0);
        // Five to twenty-five seconds into each half minute.
        let start = 300 + u64::from(hash(cycle, 0, 71) % 1200);
        match (tick % CHUCKLE_CYCLE).checked_sub(start) {
            Some(l) if l < CHUCKLE_TICKS => Self::shape(l, CHUCKLE_TICKS, 0.8),
            _ => Self::REST,
        }
    }

    /// `l` ticks into a laugh `length` long, at `strength`.
    fn shape(l: u64, length: u64, strength: f32) -> Self {
        let build = (l as f32 / 8.0).min(1.0);
        let fade = ((length - l) as f32 / 24.0).min(1.0);
        let amount = build * fade * strength;
        // Each "ha" opens quickly and snaps shut.
        let phase = (l % HA_TICKS) as f32 / HA_TICKS as f32;
        let open = (phase * std::f32::consts::PI).sin().powf(1.2);
        let drop = amount * JAW_DROP * (0.25 + 0.75 * open);
        Self {
            amount,
            drop,
            // The head tips back as the jaw drops, so the chin stays on screen.
            lift: amount * (0.012 + 0.02 * open) + drop * 0.5,
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers

/// Point in a convex polygon given in either winding.
fn inside(x: f32, y: f32, points: &[(f32, f32)]) -> bool {
    let mut sign = 0.0_f32;
    for (i, &(ax, ay)) in points.iter().enumerate() {
        let (bx, by) = points[(i + 1) % points.len()];
        let cross = (bx - ax) * (y - ay) - (by - ay) * (x - ax);
        if cross != 0.0 {
            if sign != 0.0 && cross.signum() != sign {
                return false;
            }
            sign = cross.signum();
        }
    }
    true
}

/// Squared normalised distance from an ellipse centre: below 1 is inside.
fn ellipse(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> f32 {
    let ex = (x - cx) / rx;
    let ey = (y - cy) / ry;
    ex * ex + ey * ey
}

/// Like `ellipse`, with flatter sides for higher `power`. Returned squared to match.
fn superellipse(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32, power: f32) -> f32 {
    let ex = ((x - cx) / rx).abs().powf(power);
    let ey = ((y - cy) / ry).abs().powf(power);
    (ex + ey).powf(2.0 / power)
}

/// 1 at the centre of an `ellipse` value, 0 at its edge.
fn bump(squared: f32) -> f32 {
    (1.0 - squared.sqrt()).clamp(0.0, 1.0)
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn red(level: f32) -> Color {
    let t = level.clamp(0.0, 1.0);
    Color::Rgb(
        channel(55.0 + 200.0 * t),
        channel(4.0 + 36.0 * t * t),
        channel(3.0 + 26.0 * t * t),
    )
}

fn channel(value: f32) -> u8 {
    value.round().clamp(0.0, 255.0) as u8
}

fn hash(x: i32, y: i32, n: u32) -> u32 {
    let mut mixed = (x as u32).wrapping_mul(0x9E37_79B1)
        ^ (y as u32).wrapping_mul(0x85EB_CA6B)
        ^ n.wrapping_mul(0xC2B2_AE35);
    mixed ^= mixed >> 16;
    mixed = mixed.wrapping_mul(0x7FEB_352D);
    mixed ^= mixed >> 15;
    mixed
}

fn hash01(x: i32, y: i32, n: u32) -> f32 {
    (hash(x, y, n) & 0xFFFF) as f32 / 65535.0
}
