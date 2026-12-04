//! A water plant's control wall, double-exposed on lime phosphor.
//!
//! Everything is drawn twice: the picture, and a dim ghost of it a couple of
//! cells out of register. Three bright beams cut the screen from its top row to
//! its bottom row. The whole width is one diagram: intake lines come in off the
//! left edge through their filters, gather in a collector, and feed a network
//! that runs from an inlet bus down through valve nodes to an outlet. Fluid
//! pulses through every open pipe, and a closed valve cuts off everything
//! downstream of it.
//!
//! The scene acquires its signal on the way in: the ghost starts far off and
//! slides into register while the pipes fill from the left edge. Every forty
//! seconds a trace: a reticle drops onto one intake's filter, then follows a
//! contaminant through the pipes, leaving a lit trail and a callout riding
//! beside it. V-03 slams shut in front of it, the picture tears, and a purge
//! sweep crosses the screen, erasing the trail and snapping it all back. Only
//! the chips, the valves, the callout and the barcode paint a background.

use std::collections::VecDeque;

use ratatui::buffer::{Buffer, Cell};
use ratatui::layout::Rect;
use ratatui::style::Color;

use super::kit::{Canvas, Rgb, color, hash, mix, ramp, shift_row, typed};

/// The beams, the reticle, and a pulse at its peak.
const HOT: Rgb = (240, 255, 190);
/// Live text and lit chips.
const LIME: Rgb = (198, 255, 40);
/// Body text and pipes.
const GREEN: Rgb = (150, 210, 20);
/// Frames, quiet labels, dead pipes.
const MOSS: Rgb = (70, 110, 10);
/// The out-of-register copy.
const SHADE: Rgb = (34, 56, 6);
/// Text on lime.
const INK: Rgb = (12, 20, 0);
/// The callout's glass, dark enough to hide the pipes behind it.
const GLASS: Rgb = (8, 14, 0);

/// Signal acquisition: the ghost slides into register.
const BOOT: u64 = 110;
/// The first trace, then one every `TRACE_CYCLE`.
const TRACE_FIRST: u64 = 900;
const TRACE_CYCLE: u64 = 2400;
const TRACE_TICKS: u64 = 440;
/// Inside a trace: the reticle drops and locks on, follows the contaminant to
/// the gate, the gate slams and the picture tears, the purge sweeps, it settles.
const DROP: u64 = 50;
const LOCK: u64 = 80;
const SLAM: u64 = 240;
const TEAR: u64 = 310;
const SWEEP: u64 = 390;

/// Where the beams sit, as shares of the width either side of their centre.
const BEAMS: [f32; 3] = [-0.058, 0.012, 0.058];
/// Their centre, as a share of the width, when there are no intakes to sit among.
const BEAM_CENTRE: f32 = 0.4625;

/// Valves: position in the network (0..1 each way), and the readout beside them.
const VALVES: [(f32, f32, &str); 8] = [
    (0.10, 0.36, "V-01"),
    (0.28, 0.24, "V-02"),
    (0.46, 0.36, "V-03"),
    (0.64, 0.24, "V-04"),
    (0.88, 0.36, "V-05"),
    (0.28, 0.58, "V-06"),
    (0.10, 0.70, "V-07"),
    (0.46, 0.62, "V-08"),
];

/// The valve that slams shut in front of a contaminant.
const GATE: usize = 2;
/// The inlet bus, the outlet bus, and where the outlet ends.
const BUS: f32 = 0.10;
const LOW_BUS: f32 = 0.90;
const OUTLET: f32 = 0.92;

pub(crate) fn paint(buf: &mut Buffer, area: Rect, age: u64) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let mut c = Canvas::new(buf, area);
    let trace = Trace::at(age);
    let layout = Layout::new(c.w, c.h);
    header(&mut c, &layout, &trace, age);
    let track = layout
        .plan
        .and_then(|plan| plant(&mut c, plan, layout.intakes, &trace, age));
    footer(&mut c, &layout, age);
    ghost(&mut c, &trace, age);
    beams(
        &mut c,
        layout.beam_centre(),
        layout.clear_of_header(),
        &trace,
        age,
    );
    if let Some(track) = &track {
        reticle(&mut c, &trace, track);
    }
    tears(&mut c, &trace, age);
}

// ---------------------------------------------------------------- the trace

struct Trace {
    /// Ticks into a trace, if one is on.
    t: Option<u64>,
    /// Which trace this is, counting from the first; it picks the intake.
    n: u64,
}

impl Trace {
    fn at(age: u64) -> Self {
        let since = age.checked_sub(TRACE_FIRST);
        Self {
            t: since
                .map(|since| since % TRACE_CYCLE)
                .filter(|t| *t < TRACE_TICKS),
            n: since.map_or(0, |since| since / TRACE_CYCLE),
        }
    }

    /// How hard the line is pushing, 0 to 1: it backs up behind the gate.
    fn pressure(&self) -> f32 {
        match self.t {
            Some(t) if t < LOCK => 0.0,
            Some(t) if t < SLAM => 0.5 * (t - LOCK) as f32 / (SLAM - LOCK) as f32,
            Some(t) if t < SWEEP => 1.0,
            Some(t) => 1.0 - (t - SWEEP) as f32 / (TRACE_TICKS - SWEEP) as f32,
            None => 0.0,
        }
    }

    /// The column the purge sweep has reached, as a share of the width.
    fn sweep(&self) -> Option<f32> {
        self.t
            .filter(|t| (TEAR..SWEEP).contains(t))
            .map(|t| (t - TEAR) as f32 / (SWEEP - TEAR) as f32)
    }

    /// The picture is out of register at this share of the width.
    fn torn(&self, across: f32) -> bool {
        match self.t {
            Some(t) if (SLAM..TEAR).contains(&t) => true,
            Some(_) => self.sweep().is_some_and(|reach| across > reach),
            None => false,
        }
    }

    /// The gate is shut from the slam until the purge has passed.
    fn gated(&self) -> bool {
        self.t.is_some_and(|t| (SLAM..SWEEP).contains(&t))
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

    /// The cell at a share of the box each way.
    fn at(self, fx: f32, fy: f32) -> (i32, i32) {
        (
            self.x + (fx * (self.w - 1) as f32).round() as i32,
            self.y + (fy * (self.h - 1) as f32).round() as i32,
        )
    }
}

struct Layout {
    w: i32,
    h: i32,
    /// The network, with its status strip on top.
    plan: Option<Bx>,
    /// The intakes run from the left edge to this column, where they gather.
    intakes: Option<i32>,
}

impl Layout {
    fn new(w: i32, h: i32) -> Self {
        let top = if h >= 20 { 4 } else { 2 };
        let bottom = h - if h >= 16 { 3 } else { 1 };
        let tall = bottom - top + 1;
        let mut layout = Self {
            w,
            h,
            plan: None,
            intakes: None,
        };
        if tall < 8 {
            return layout;
        }
        // The network takes more of a narrow screen.
        let plan_x = if w >= 90 {
            w * 56 / 100
        } else if w >= 50 {
            w * 45 / 100
        } else {
            2
        };
        if w - 3 - plan_x >= 20 {
            layout.plan = Some(Bx {
                x: plan_x,
                y: top,
                w: w - 3 - plan_x,
                h: tall,
            });
            layout.intakes = (plan_x >= 15).then_some(plan_x - 3);
        }
        layout
    }
}

impl Layout {
    /// Halfway between the end of the filter chips and the collector, so the
    /// beams fall in the open stretch of the intake lines.
    fn beam_centre(&self) -> f32 {
        self.intakes
            .map_or(BEAM_CENTRE * self.w as f32, |collector| {
                (filter_x(collector) + 4 + collector) as f32 / 2.0
            })
    }
}

impl Layout {
    /// The first column right of the header text and its ghost, which sits up
    /// to three columns over.
    fn clear_of_header(&self) -> Option<i32> {
        if self.w < 40 || self.h < 6 {
            return None;
        }
        let longest = if self.h >= 20 {
            AUTHORIZED.len()
        } else {
            NOMINAL.len()
        };
        Some(5 + longest as i32 + 4)
    }
}

/// The header's two lines.
const NOMINAL: &str = "CERTIFIED AND SAFE STATUS: NOMINAL";
const REVIEW: &str = "CERTIFIED AND SAFE STATUS: REVIEW";
const AUTHORIZED: &str = "AUTHORIZED PERSONNEL ONLY. ACCESS IS LOGGED";

/// Where the filter chips start on the intake lines.
fn filter_x(collector: i32) -> i32 {
    (collector * 22 / 100).max(2)
}

/// The network's drawing area, under its status strip.
fn graph(plan: Bx) -> Bx {
    Bx {
        x: plan.x,
        y: plan.y + 3,
        w: plan.w,
        h: plan.h - 4,
    }
}

// ---------------------------------------------------------------- header and footer

fn header(c: &mut Canvas, layout: &Layout, trace: &Trace, age: u64) {
    if layout.h < 6 {
        return;
    }
    let reveal = ramp(age, 10, 40);
    let status = if trace.t.is_some() { REVIEW } else { NOMINAL };
    if layout.w >= 40 {
        c.put(3, 1, '■', GREEN);
        c.text(5, 1, typed(status, reveal), GREEN);
        if layout.h >= 20 {
            c.text(5, 2, typed(AUTHORIZED, reveal), MOSS);
        }
    }
    // The plant's code block, top right: a barcode that never quite holds still.
    let width = 18.min(layout.w / 4);
    if width < 8 || layout.w < 60 {
        return;
    }
    let x0 = layout.w - 4 - width;
    const QUADS: [char; 8] = ['▖', '▗', '▘', '▝', '▚', '▞', '▙', '▟'];
    for row in 0..2 {
        for x in x0..x0 + width {
            let shimmer = hash(x, row + (age / 7) as i32 * 2, 0x9A11);
            let pick = if shimmer.is_multiple_of(6) {
                shimmer
            } else {
                hash(x, row, 0x9A11)
            };
            let ch = QUADS[(pick >> 5) as usize % QUADS.len()];
            c.put_on(x, row + 1, ch, INK, LIME);
        }
    }
    c.text(x0, 3, typed("C15F.1080   STATION 14", reveal), MOSS);
}

fn footer(c: &mut Canvas, layout: &Layout, age: u64) {
    if layout.h < 16 {
        return;
    }
    let y = layout.h - 2;
    let reveal = ramp(age, 40, 30);
    c.text(3, y, typed("1544.B", reveal), MOSS);
    if let Some(plan) = layout.plan {
        c.text(plan.x + 2, y, typed("HALDANE AGRICHEM", reveal), GREEN);
        if plan.w >= 30 {
            c.text(plan.right() - 8, y, typed("OC 1.6 RC", reveal), MOSS);
        }
    }
}

// ---------------------------------------------------------------- pipes

const UP: u8 = 1;
const DOWN: u8 = 2;
const LEFT: u8 = 4;
const RIGHT: u8 = 8;

/// Pipe cells over the whole canvas, as bitmasks of the directions they run.
struct Pipes {
    w: i32,
    h: i32,
    masks: Vec<u8>,
}

impl Pipes {
    fn new(w: i32, h: i32) -> Self {
        Self {
            w,
            h,
            masks: vec![0; (w.max(0) * h.max(0)) as usize],
        }
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| (y * self.w + x) as usize)
    }

    fn mask(&self, x: i32, y: i32) -> u8 {
        self.index(x, y).map_or(0, |index| self.masks[index])
    }

    fn mark(&mut self, x: i32, y: i32, bits: u8) {
        if let Some(index) = self.index(x, y) {
            self.masks[index] |= bits;
        }
    }

    /// An axis-aligned run: across then down when the ends differ both ways.
    fn run(&mut self, (x0, y0): (i32, i32), (x1, y1): (i32, i32)) {
        let (a, b) = (x0.min(x1), x0.max(x1));
        for x in a..=b {
            let mut bits = 0;
            if x > a {
                bits |= LEFT;
            }
            if x < b {
                bits |= RIGHT;
            }
            self.mark(x, y0, bits);
        }
        let (a, b) = (y0.min(y1), y0.max(y1));
        for y in a..=b {
            let mut bits = 0;
            if y > a {
                bits |= UP;
            }
            if y < b {
                bits |= DOWN;
            }
            self.mark(x1, y, bits);
        }
        if y0 != y1 && x0 != x1 {
            self.mark(x1, y0, if y1 > y0 { DOWN } else { UP });
        }
    }

    /// The cells joined to this one by pipe.
    fn links(&self, x: i32, y: i32) -> impl Iterator<Item = (i32, i32)> + '_ {
        let here = self.mask(x, y);
        [
            (UP, DOWN, 0, -1),
            (DOWN, UP, 0, 1),
            (LEFT, RIGHT, -1, 0),
            (RIGHT, LEFT, 1, 0),
        ]
        .into_iter()
        .filter(move |(bit, back, dx, dy)| here & bit != 0 && self.mask(x + dx, y + dy) & back != 0)
        .map(move |(_, _, dx, dy)| (x + dx, y + dy))
    }

    /// Steps from the nearest source along connected pipe, never through a
    /// blocked cell; -1 where the fluid can't reach.
    fn distances(&self, from: &[(i32, i32)], blocked: &[(i32, i32)]) -> Vec<i32> {
        let mut seen = vec![-1; self.masks.len()];
        let mut queue = VecDeque::new();
        for &(x, y) in from {
            if let Some(start) = self.index(x, y) {
                seen[start] = 0;
                queue.push_back((x, y));
            }
        }
        while let Some((x, y)) = queue.pop_front() {
            let steps = self.index(x, y).map_or(0, |index| seen[index]);
            for (nx, ny) in self.links(x, y) {
                if blocked.contains(&(nx, ny)) {
                    continue;
                }
                if let Some(next) = self.index(nx, ny)
                    && seen[next] < 0
                {
                    seen[next] = steps + 1;
                    queue.push_back((nx, ny));
                }
            }
        }
        seen
    }

    /// The shortest way along pipe from one cell to another, both ends included;
    /// empty when they aren't joined.
    fn route(&self, from: (i32, i32), to: (i32, i32)) -> Vec<(i32, i32)> {
        let mut came: Vec<Option<(i32, i32)>> = vec![None; self.masks.len()];
        let Some(start) = self.index(from.0, from.1) else {
            return Vec::new();
        };
        came[start] = Some(from);
        let mut queue = VecDeque::from([from]);
        while let Some(here) = queue.pop_front() {
            if here == to {
                let mut path = vec![to];
                let mut at = to;
                while at != from {
                    let Some(back) = self.index(at.0, at.1).and_then(|index| came[index]) else {
                        return Vec::new();
                    };
                    at = back;
                    path.push(at);
                }
                path.reverse();
                return path;
            }
            for next in self.links(here.0, here.1) {
                if let Some(index) = self.index(next.0, next.1)
                    && came[index].is_none()
                {
                    came[index] = Some(here);
                    queue.push_back(next);
                }
            }
        }
        Vec::new()
    }
}

fn glyph(mask: u8) -> char {
    match mask {
        0 => ' ',
        m if m == UP | DOWN || m == UP || m == DOWN => '│',
        m if m == LEFT | RIGHT || m == LEFT || m == RIGHT => '─',
        m if m == DOWN | RIGHT => '┌',
        m if m == DOWN | LEFT => '┐',
        m if m == UP | RIGHT => '└',
        m if m == UP | LEFT => '┘',
        m if m == UP | DOWN | RIGHT => '├',
        m if m == UP | DOWN | LEFT => '┤',
        m if m == LEFT | RIGHT | DOWN => '┬',
        m if m == LEFT | RIGHT | UP => '┴',
        _ => '┼',
    }
}

/// The heavy version of a pipe glyph, for fluid that's lit up.
fn heavy(ch: char) -> char {
    match ch {
        '│' => '┃',
        '─' => '━',
        '┌' => '┏',
        '┐' => '┓',
        '└' => '┗',
        '┘' => '┛',
        '├' => '┣',
        '┤' => '┫',
        '┬' => '┳',
        '┴' => '┻',
        '┼' => '╋',
        ch => ch,
    }
}

/// How bright the fluid is this many steps from its source: slugs travel
/// outward, faster as the pressure climbs.
fn pulse(distance: i32, trace: &Trace, age: u64) -> f32 {
    let phase = age as f32 * (0.22 + 0.5 * trace.pressure());
    let wave = (distance as f32 - phase).rem_euclid(7.0) / 7.0;
    (1.0 - wave * 4.0).max(0.0)
}

/// Whether valve `n` is shut: one cycles out for maintenance now and then,
/// and the gate shuts on a contaminant.
fn shut(n: usize, trace: &Trace, age: u64) -> bool {
    if trace.t.is_some() {
        return n == GATE && trace.gated();
    }
    let window = (age / 480 % 100_000) as i32;
    let pick = hash(window, 0, 0x5A1E) as usize % (VALVES.len() * 3);
    pick == n && age % 480 < 300
}

// ---------------------------------------------------------------- the plant

/// What the reticle follows in a trace.
struct Track {
    /// The filter the contaminant came in through.
    filter: (i32, i32),
    /// Where the contaminant is now.
    slug: (i32, i32),
}

/// The intakes, the network and the trace through them. Returns what the
/// reticle should follow while a trace is on.
fn plant(c: &mut Canvas, plan: Bx, intakes: Option<i32>, trace: &Trace, age: u64) -> Option<Track> {
    let graph = graph(plan);
    if graph.h < 7 {
        return None;
    }
    // A short network keeps one row of valves feeding the outlet straight.
    let full = graph.h >= 18 && graph.w >= 40;
    // A narrow one keeps every other valve, so they don't touch.
    let shown: Vec<usize> = if full {
        (0..VALVES.len()).collect()
    } else if graph.w >= 40 {
        vec![0, 1, 2, 3, 4]
    } else {
        vec![0, 2, 4]
    };
    let mut pipes = Pipes::new(c.w, c.h);
    let inlet = graph.at(0.0, BUS);
    pipes.run(inlet, graph.at(0.97, BUS));
    let at: Vec<(i32, i32)> = VALVES
        .iter()
        .map(|(fx, fy, _)| graph.at(*fx, if full { *fy } else { 0.42 }))
        .collect();
    // Each upper valve hangs off the inlet bus; the lower ones off the valve above.
    for &n in shown.iter().filter(|n| **n < 5) {
        pipes.run((at[n].0, inlet.1), at[n]);
    }
    // The outlet bus gathers the lower valves.
    let low = graph.at(0.0, LOW_BUS).1;
    let outlet = graph.at(OUTLET, LOW_BUS);
    if full {
        pipes.run(at[1], at[5]);
        pipes.run(at[0], at[6]);
        pipes.run(at[2], at[7]);
        pipes.run((at[6].0, low), outlet);
        pipes.run(at[6], (at[6].0, low));
        pipes.run(at[7], (at[7].0, low));
        pipes.run(at[5], (at[5].0, at[7].1));
        pipes.run((at[5].0, at[7].1), at[7]);
    } else {
        pipes.run((at[0].0, low), outlet);
        for &n in &[0, 2, 4] {
            pipes.run(at[n], (at[n].0, low));
        }
    }
    // The intakes come in off the left edge and gather in a collector that
    // rises to the inlet. The first runs straight in along the bus.
    let rows: Vec<i32> = match intakes {
        Some(_) => {
            let span = graph.bottom() - 2 - inlet.1;
            let gap = (span / 4).clamp(3, 8);
            (0..5)
                .map(|k| inlet.1 + k * gap)
                .take_while(|y| *y <= inlet.1 + span)
                .collect()
        }
        None => Vec::new(),
    };
    let sources: Vec<(i32, i32)> = match intakes {
        Some(collector) => {
            for &y in &rows {
                pipes.run((0, y), (collector, y));
            }
            if let Some(&last) = rows.last() {
                pipes.run((collector, last), (collector, inlet.1));
            }
            pipes.run((collector, inlet.1), inlet);
            rows.iter().map(|y| (0, *y)).collect()
        }
        None => vec![inlet],
    };
    let blocked: Vec<(i32, i32)> = shown
        .iter()
        .copied()
        .filter(|n| shut(*n, trace, age))
        .flat_map(|n| [at[n], (at[n].0, at[n].1 + 1)])
        .collect();
    let steps = pipes.distances(&sources, &blocked);
    // On the way in the pipes fill from their sources.
    let grow = ramp(age, 30, 80);
    let pulse_at = |distance: i32| -> f32 {
        if distance < 0 {
            return 0.0;
        }
        pulse(distance, trace, age)
    };
    for y in 0..c.h {
        for x in 0..c.w {
            let mask = pipes.mask(x, y);
            if mask == 0 {
                continue;
            }
            let distance = steps[(y * c.w + x) as usize];
            if distance > (grow * 400.0) as i32 {
                continue;
            }
            let pulse = pulse_at(distance);
            let fg = if distance < 0 {
                MOSS
            } else {
                mix(GREEN, HOT, pulse)
            };
            // A slug of fluid shows as a heavier stretch of pipe.
            let ch = match glyph(mask) {
                ch @ ('─' | '│') if pulse > 0.5 => heavy(ch),
                ch => ch,
            };
            c.put(x, y, ch, fg);
        }
    }

    // The trace: which intake, the way to the gate, and how far along it is.
    // The first trace comes in on the middle intake, so it climbs the collector.
    let pick = ((trace.n * 2 + 2) % sources.len().max(1) as u64) as usize;
    let source = sources.get(pick).copied().unwrap_or(inlet);
    let filter_x = intakes.map_or(inlet.0, filter_x);
    let filter = (filter_x + 2, source.1);
    // The contaminant shows up in the filter and runs on from there.
    let route = trace
        .t
        .map(|_| pipes.route(filter, at[GATE]))
        .unwrap_or_default();
    let stop = route.len().saturating_sub(2);
    let head = trace.t.map_or(0, |t| {
        let s = ramp(t, LOCK, SLAM - LOCK);
        ((s * s * (3.0 - 2.0 * s)) * stop as f32) as usize
    });
    let ahead = stop - head.min(stop);
    if let Some(t) = trace.t
        && (LOCK..SWEEP).contains(&t)
    {
        let reach = trace.sweep().map(|reach| (reach * c.w as f32) as i32);
        for (i, &(x, y)) in route.iter().enumerate().take(head + 1) {
            // The purge washes the trail away behind it.
            if reach.is_some_and(|reach| x < reach) {
                continue;
            }
            let behind = (head - i) as f32;
            let fg = mix(LIME, HOT, (1.0 - behind / 14.0).max(0.0));
            let ch = heavy(glyph(pipes.mask(x, y)));
            if i + 1 >= head {
                c.put_on(x, y, ch, INK, HOT);
            } else {
                c.put(x, y, ch, fg);
            }
        }
    }

    // The intakes' furniture: a name over each line, a reading under it, a filter on it.
    if intakes.is_some() {
        let gap = if rows.len() < 2 { 8 } else { rows[1] - rows[0] };
        for (k, &y) in rows.iter().enumerate() {
            if gap >= 3 {
                c.text(2, y - 1, &format!("IN-{}", k + 1), MOSS);
            }
            if gap >= 4 {
                let rate = 84.0 + (age as f32 / 55.0 + k as f32 * 1.7).sin() * 6.0;
                c.text(2, y + 1, &format!("{rate:.0} L/MIN"), GREEN);
            }
            if age < 50 {
                continue;
            }
            let alarm = k == pick && trace.t.is_some_and(|t| t < SWEEP);
            let throb = 0.5 + 0.5 * (age as f32 * std::f32::consts::TAU / 60.0).sin();
            let bg = if alarm {
                mix(GREEN, HOT, throb)
            } else {
                mix(
                    GREEN,
                    LIME,
                    steps
                        .get((y * c.w + filter_x) as usize)
                        .map_or(0.0, |d| pulse_at(*d)),
                )
            };
            for (offset, ch) in format!(" F{} ", k + 1).chars().enumerate() {
                c.put_on(filter_x + offset as i32, y, ch, INK, bg);
            }
        }
    }

    // Labels run down the drops beside the pipe.
    for (n, (column, row)) in at.iter().enumerate().take(5) {
        if !shown.contains(&n) {
            continue;
        }
        let label = format!("PRS {:.1}", 2.0 + n as f32 * 0.3 + trace.pressure() * 2.6);
        let room = row - inlet.1 - 2;
        for (i, ch) in label.chars().take(room.max(0) as usize).enumerate() {
            c.put(column + 1, inlet.1 + 1 + i as i32, ch, MOSS);
        }
    }
    for (n, (x, y)) in at.iter().enumerate() {
        if !shown.contains(&n) {
            continue;
        }
        let pulse = steps
            .get((y * c.w + x) as usize)
            .map_or(0.0, |d| pulse_at(*d));
        let named = graph.w >= 50 || full;
        valve(c, *x, *y, n, shut(n, trace, age), pulse, named, trace, age);
    }
    // The outlet, and two rectifiers reading off the right side.
    c.put_on(outlet.0, outlet.1, '▙', INK, LIME);
    c.put_on(outlet.0 + 1, outlet.1, '▟', INK, LIME);
    c.text(outlet.0 + 3, outlet.1, "13-54", GREEN);
    if full && graph.w >= 40 {
        for (n, fy) in [0.52, 0.66].into_iter().enumerate() {
            let (x, y) = graph.at(0.6, fy);
            let value = 9088.0 - n as f32 * 2.0 + (age as f32 / 40.0 + n as f32).sin() * 3.0;
            c.text(x, y, "RECTIFIER", MOSS);
            c.put(x + 1, y + 1, '▕', MOSS);
            let end = c.text(x + 3, y + 1, &format!("{value:.0} C"), LIME);
            c.put(end + 1, y + 1, '▏', MOSS);
        }
    }

    // The status strip over the network: a valve readout, the status line, a destination.
    let reveal = ramp(age, 25, 40);
    let y = plan.y;
    c.text(plan.x + 14, y, typed("PIPELINE", reveal), MOSS);
    c.put(plan.x, y + 1, '▕', MOSS);
    c.text(plan.x + 1, y + 1, typed("VALVE 12A", reveal), LIME);
    c.put(plan.x + 10, y + 1, '▏', MOSS);
    let status_x = plan.x + 13;
    let status_w = plan.w - 13 - 9;
    if status_w >= 12 {
        c.put(status_x, y + 1, '▕', MOSS);
        let message = status(trace, pick, ahead, age);
        let shown: String = message.chars().take((status_w - 2) as usize).collect();
        c.text(status_x + 1, y + 1, typed(&shown, reveal), GREEN);
        c.put(status_x + status_w - 1, y + 1, '▏', MOSS);
        c.text(plan.right() - 6, y + 1, "▕→ 2B▏", MOSS);
    }

    trace.t.map(|_| Track {
        filter,
        slug: route.get(head).copied().unwrap_or(filter),
    })
}

/// The line in the network's status box.
fn status(trace: &Trace, intake: usize, ahead: usize, age: u64) -> String {
    let flow = 412.0 + (age as f32 / 60.0).sin() * 9.0;
    match trace.t {
        None => format!("FLOW {flow:.0} L/MIN   PRESSURE 2.1 BAR"),
        Some(t) if t < LOCK => format!("CONTAMINANT AT IN-{}   LOCKING ON", intake + 1),
        Some(t) if t < SLAM => format!("TRACING   {ahead} M TO V-03"),
        Some(t) if t < TEAR => "ISOLATED AT V-03   SIGNAL DESYNC".to_string(),
        Some(t) if t < SWEEP => "PURGING LINE 3   RESYNCING".to_string(),
        Some(_) => "LINE 3 CLEAN   FLOW RESTORED".to_string(),
    }
}

/// A valve: a lit two-row block with its bars, its name beside it.
#[allow(clippy::too_many_arguments)]
fn valve(
    c: &mut Canvas,
    x: i32,
    y: i32,
    n: usize,
    closed: bool,
    pulse: f32,
    named: bool,
    trace: &Trace,
    age: u64,
) {
    if age < 50 {
        return;
    }
    let alarm = n == GATE && trace.t.is_some_and(|t| t < SWEEP);
    // A valve in alarm throbs once a second.
    let throb = 0.5 + 0.5 * (age as f32 * std::f32::consts::TAU / 60.0).sin();
    let bg = if alarm {
        mix(GREEN, HOT, throb)
    } else if closed {
        MOSS
    } else {
        mix(GREEN, LIME, 0.4 + 0.6 * pulse)
    };
    let bars = if closed { " ━━━ " } else { " ┃ ┃ " };
    for row in 0..2 {
        for (offset, ch) in bars.chars().enumerate() {
            c.put_on(x - 2 + offset as i32, y + row, ch, INK, bg);
        }
    }
    if named {
        let (_, _, name) = VALVES[n];
        c.text(x + 4, y + 1, name, if alarm { HOT } else { GREEN });
    }
}

// ---------------------------------------------------------------- the reticle

/// A targeting reticle: it drops from the screen's edges onto the filter the
/// contaminant came in through, locks on, then rides the contaminant down to
/// the gate, with a callout beside it.
fn reticle(c: &mut Canvas, trace: &Trace, track: &Track) {
    let Some(t) = trace.t else {
        return;
    };
    if t >= TEAR {
        return;
    }
    let drop = ramp(t, 0, DROP);
    let ease = 1.0 - (1.0 - drop).powi(3);
    let (w, h) = (c.w as f32, c.h as f32);
    let target = if t < LOCK { track.filter } else { track.slug };
    let lerp = |from: f32, to: f32| from + (to - from) * ease;
    let cx = lerp(w / 2.0, target.0 as f32).round() as i32;
    let cy = lerp(h / 2.0, target.1 as f32).round() as i32;
    let hw = lerp(w / 2.0 - 1.0, 5.0).round() as i32;
    let hh = lerp(h / 2.0 - 1.0, 2.0).round() as i32;
    let (left, right, top, bottom) = (cx - hw, cx + hw, cy - hh, cy + hh);
    for (x, y, corner, dx, dy) in [
        (left, top, '┏', 1, 1),
        (right, top, '┓', -1, 1),
        (left, bottom, '┗', 1, -1),
        (right, bottom, '┛', -1, -1),
    ] {
        c.put(x, y, corner, HOT);
        c.put(x + dx, y, '━', HOT);
        if hh >= 2 {
            c.put(x, y + dy, '┃', HOT);
        }
    }
    let tag = if t < DROP {
        "ACQUIRING"
    } else if t < LOCK {
        "LOCKED"
    } else if t < SLAM {
        "TRACKING"
    } else {
        "HELD"
    };
    c.text_bold(left, top - 1, tag, HOT);

    // The callout rides beside the reticle, on whichever side has room.
    if c.w < 60 || c.h < 16 || t < DROP {
        return;
    }
    const WIDE: i32 = 30;
    const TALL: i32 = 5;
    let open = ((WIDE as f32) * ramp(t, DROP, 12)) as i32;
    let on_right = right + 4 + WIDE < c.w;
    let x0 = if on_right {
        right + 4
    } else {
        (left - 4 - WIDE).max(0)
    };
    let y0 = (cy - TALL / 2).clamp(1, c.h - 1 - TALL);
    // The leader joins them across the gap.
    if (y0 + 1..y0 + TALL - 1).contains(&cy) {
        let (from, to) = if on_right {
            (right + 1, x0)
        } else {
            (x0 + WIDE, left)
        };
        for x in from..to {
            c.put(x, cy, '─', GREEN);
        }
    }
    let grow_from = if on_right { x0 } else { x0 + WIDE - open };
    for y in y0..y0 + TALL {
        for x in grow_from..grow_from + open {
            let edge_x = x == x0 || x == x0 + WIDE - 1;
            let ch = match (y == y0, y == y0 + TALL - 1, edge_x) {
                (true, _, true) if x == x0 => '╭',
                (true, _, true) => '╮',
                (_, true, true) if x == x0 => '╰',
                (_, true, true) => '╯',
                (true, _, false) | (_, true, false) => '─',
                (false, false, true) => '│',
                _ => ' ',
            };
            c.put_on(x, y, ch, GREEN, GLASS);
        }
    }
    if open < WIDE {
        return;
    }
    let reveal = ramp(t, DROP + 12, 30);
    let turbidity = 12.0 + 30.0 * ramp(t, LOCK, SLAM - LOCK) + (t as f32 / 7.0).sin() * 0.6;
    let lines = [
        ("CONTAMINANT  ORGANIC".to_string(), LIME),
        (format!("TURBIDITY  {turbidity:.1} NTU"), GREEN),
        (
            if t < SLAM {
                "GATE V-03  OPEN".to_string()
            } else {
                "GATE V-03  SHUT".to_string()
            },
            if t < SLAM { GREEN } else { HOT },
        ),
    ];
    for (row, (line, fg)) in lines.iter().enumerate() {
        let y = y0 + 1 + row as i32;
        for (i, ch) in typed(line, reveal).chars().enumerate() {
            c.put_on(x0 + 2 + i as i32, y, ch, *fg, GLASS);
        }
    }
}

// ---------------------------------------------------------------- the exposure

/// Copies every drawn cell a few columns over, dimly, wherever the glass is
/// open. In a tear the copy flies far out, and a second one joins it.
fn ghost(c: &mut Canvas, trace: &Trace, age: u64) {
    let boot = 1.0 - ramp(age, 0, BOOT);
    let drift = (age as f32 / 90.0).sin();
    let base = (2.0 + drift + 22.0 * boot * boot).round() as i32;
    let jitter = |n: i32| (hash((age / 3) as i32, n, 0x6057) % 5) as i32 - 2;
    let torn_shift = 11 + jitter(0);
    let torn_rise = jitter(1);
    let (cw, ch) = (c.w, c.h);
    let snapshot: Vec<Cell> = (0..ch)
        .flat_map(|y| (0..cw).map(move |x| (x, y)))
        .map(|(x, y)| c.cell(x, y).map(|cell| cell.clone()).unwrap_or_default())
        .collect();
    let drawn = |x: i32, y: i32| -> Option<&Cell> {
        if x < 0 || y < 0 || x >= cw || y >= ch {
            return None;
        }
        let cell = &snapshot[(y * cw + x) as usize];
        (cell.symbol() != " " || cell.bg != Color::Reset).then_some(cell)
    };
    let w = cw as f32;
    let mut writes = Vec::new();
    for y in 0..ch {
        for x in 0..cw {
            // Only open glass takes the copy: never the space inside a word.
            if drawn(x, y).is_some() || drawn(x - 1, y).is_some() || drawn(x + 1, y).is_some() {
                continue;
            }
            let across = x as f32 / w;
            let offsets: &[(i32, i32, f32)] = if trace.torn(across) {
                &[
                    (torn_shift, torn_rise, 0.0),
                    (-torn_shift / 2, -torn_rise, 0.4),
                ]
            } else {
                &[(base, 1, 0.0)]
            };
            for &(dx, dy, fade) in offsets {
                if let Some(source) = drawn(x - dx, y - dy) {
                    let tone = if trace.torn(across) {
                        mix(MOSS, SHADE, fade)
                    } else {
                        SHADE
                    };
                    writes.push((x, y, source.symbol().to_string(), tone));
                    break;
                }
            }
        }
    }
    for (x, y, symbol, tone) in writes {
        if let Some(cell) = c.cell(x, y) {
            cell.set_symbol(&symbol).set_fg(color(tone));
        }
    }
}

/// Three beams from the top row to the bottom row, drifting, now and then
/// jumping; in a tear there are six, and the purge gathers them into a sweep.
/// `clear` is the leftmost column the first beam may take, so it keeps off the
/// header text, when there's room for that.
fn beams(c: &mut Canvas, centre: f32, clear: Option<i32>, trace: &Trace, age: u64) {
    let w = c.w as f32;
    let arrive = ramp(age, 0, 80);
    let mut columns: Vec<(i32, bool)> = Vec::new();
    for (n, offset) in BEAMS.iter().enumerate() {
        let drift = (age as f32 / 240.0 + n as f32 * 1.3).sin() * 1.5;
        let window = (age / 150 % 100_000) as i32;
        let roll = hash(window, n as i32, 0xBEA3);
        let jump = if (age % 150) < 6 && roll.is_multiple_of(3) {
            (roll >> 4) as i32 % 9 - 4
        } else {
            0
        };
        let home = centre + offset * w + drift;
        // On the way in, the beams slide in from the right edge.
        let mut x = (home + (w - home) * (1.0 - arrive) * (1.0 - arrive)).round() as i32 + jump;
        // The first beam stays right of the header text, unless that would put
        // it on top of the next beam.
        let next = centre + BEAMS[1] * w - 2.0;
        if n == 0
            && let Some(clear) = clear
            && (clear as f32) < next
        {
            x = x.max(clear);
        }
        columns.push((x, n != 1));
        if trace.t.is_some_and(|t| (SLAM..TEAR).contains(&t)) {
            let echo = (hash((age / 4) as i32, n as i32, 0xEC40) % 20) as i32 - 10;
            columns.push((x + 14 + echo, false));
        }
    }
    if let Some(reach) = trace.sweep() {
        let x = (reach * (w + 4.0)) as i32 - 2;
        for offset in -1..=1 {
            columns.push((x + offset, offset == 0));
        }
    }
    for (x, thick) in columns {
        for y in 0..c.h {
            // A faint break here and there, like the beams in the reference,
            // but never at the ends: they always reach the top and bottom rows.
            if y > 0 && y < c.h - 1 && hash(x, y / 3, 0xB0B).is_multiple_of(23) {
                continue;
            }
            // Pipes run in front of the beams.
            if crosses_pipe(c, x, y) {
                continue;
            }
            c.put(x, y, if thick { '┃' } else { '│' }, HOT);
            if thick && c.blank(x + 1, y) {
                c.put(x + 1, y, '│', MOSS);
            }
        }
    }
}

/// Whether a pipe runs across this cell, its own and not the ghost's.
fn crosses_pipe(c: &mut Canvas, x: i32, y: i32) -> bool {
    c.cell(x, y).is_some_and(|cell| {
        cell.fg != color(SHADE)
            && cell
                .symbol()
                .chars()
                .next()
                .is_some_and(|ch| "─━┬┴┼┳┻╋".contains(ch))
    })
}

/// While the picture is out of register, rows tear sideways too.
fn tears(c: &mut Canvas, trace: &Trace, age: u64) {
    let Some(t) = trace.t else {
        return;
    };
    if !(SLAM..TEAR).contains(&t) {
        return;
    }
    let step = (age / 3) as i32;
    for n in 0..3 {
        let roll = hash(step, n, 0x7EA5);
        let y = (roll % c.h.unsigned_abs().max(1)) as i32;
        let shift = (roll >> 8) as i32 % 13 - 6;
        shift_row(c, y, shift, HOT, 0.25);
    }
}
