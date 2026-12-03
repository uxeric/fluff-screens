//! An amber trading terminal on old phosphor glass.
//!
//! A peach title bar runs edge to edge across the top. Under it, range chips and
//! a date span, then a live bar chart: thin glowing bars stream in from the right
//! with a price tag riding the axis, and a ticker tape crawls along the bottom.
//! Every twelve seconds the range flips, the dates and prices roll like a
//! split-flap board, and the bars re-form in a wave. Now and then a crosshair
//! hunts across the chart.
//!
//! The clock in the title bar is the real local time, and the date span runs from
//! the start of the selected range to today.
//!
//! The one big moment: a market warning. The bars cascade to the floor, the
//! glass jolts, and WARNING fills the chart in giant scanlined letters over a
//! volatility notice and a countdown, then the market grows back. The scene warms
//! up from deep red like a cold tube, and the corners fall off like curved glass.
//! Only the title bar, the selected chip and the price tag paint a background.

use chrono::{Datelike, Local, Months, NaiveDate, Timelike};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

use super::kit::{Canvas, Rgb, hash, hash01, mix, ramp, recolor, shift_row, typed};

/// The title bar, and the selected chip.
const PEACH: Rgb = (255, 228, 180);
/// Text on peach.
const INK: Rgb = (60, 22, 0);
/// The title.
const TITLE: Rgb = (200, 90, 10);
/// Bar bodies, live labels.
const AMBER: Rgb = (255, 176, 72);
/// Bar tips and the warning letters.
const HOT: Rgb = (255, 240, 214);
/// Frames, gridline labels.
const EMBER: Rgb = (150, 70, 10);
/// Gridlines and guides.
const SMOKE: Rgb = (84, 36, 4);
/// What a cold tube glows before it warms.
const COLD: Rgb = (90, 10, 0);

/// Warm-up and the build.
const BOOT: u64 = 120;
/// A new bar arrives this often.
const BAR_TICKS: u64 = 24;
/// The range chip moves on this often.
const RANGE_TICKS: u64 = 720;
/// The first warning, then one every `ALERT_CYCLE`.
const ALERT_FIRST: u64 = 1260;
const ALERT_CYCLE: u64 = 3000;
const ALERT_TICKS: u64 = 420;
/// Inside a warning: the cascade, then the letters, then the regrowth.
const CRASH: u64 = 48;
const REGROW: u64 = 360;

/// How far back a range reaches from today.
enum Span {
    Months(u32),
    YearToDate,
    Since(i32, u32, u32),
}

struct Range {
    chip: &'static str,
    span: Span,
    /// The price at the chart's floor and ceiling.
    low: f32,
    high: f32,
    salt: u32,
}

const RANGES: [Range; 6] = [
    Range {
        chip: "1M",
        span: Span::Months(1),
        low: 5.98,
        high: 6.10,
        salt: 0x1A01,
    },
    Range {
        chip: "3M",
        span: Span::Months(3),
        low: 5.80,
        high: 6.30,
        salt: 0x1A03,
    },
    Range {
        chip: "6M",
        span: Span::Months(6),
        low: 5.40,
        high: 6.40,
        salt: 0x1A06,
    },
    Range {
        chip: "YTD",
        span: Span::YearToDate,
        low: 5.90,
        high: 6.15,
        salt: 0x1AD7,
    },
    Range {
        chip: "1Y",
        span: Span::Months(12),
        low: 4.80,
        high: 6.80,
        salt: 0x1A12,
    },
    Range {
        chip: "ALL",
        span: Span::Since(2009, 3, 9),
        low: 1.00,
        high: 9.00,
        salt: 0x1AA1,
    },
];

/// The screenshot opens on YTD.
const FIRST_RANGE: u64 = 3;

const TICKERS: [(&str, f32); 10] = [
    ("KSTL", 6.07),
    ("ORBX", 112.40),
    ("VNTA", 18.92),
    ("HLCN", 241.15),
    ("ZEPH", 3.38),
    ("MRDN", 57.60),
    ("QSAR", 9.71),
    ("TALO", 88.04),
    ("NOVK", 14.26),
    ("AURM", 402.90),
];

/// 5×7 letters for the warning.
const FONT: [(char, [u8; 7]); 6] = [
    (
        'W',
        [
            0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b10101, 0b01010,
        ],
    ),
    (
        'A',
        [
            0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001,
        ],
    ),
    (
        'R',
        [
            0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001,
        ],
    ),
    (
        'N',
        [
            0b10001, 0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001,
        ],
    ),
    (
        'I',
        [
            0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110,
        ],
    ),
    (
        'G',
        [
            0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111,
        ],
    ),
];

/// Today and the time, read once a frame from the local clock.
struct Wall {
    today: NaiveDate,
    stamp: String,
}

const DAYS: [&str; 7] = [
    "MONDAY",
    "TUESDAY",
    "WEDNESDAY",
    "THURSDAY",
    "FRIDAY",
    "SATURDAY",
    "SUNDAY",
];
const MONTHS: [&str; 12] = [
    "JAN", "FEB", "MAR", "APR", "MAY", "JUN", "JUL", "AUG", "SEP", "OCT", "NOV", "DEC",
];

impl Wall {
    fn now() -> Self {
        let now = Local::now();
        let (pm, hour) = now.hour12();
        let day = DAYS[now.weekday().num_days_from_monday() as usize];
        Self {
            today: now.date_naive(),
            stamp: format!(
                "{day} {hour}:{:02}{}",
                now.minute(),
                if pm { "PM" } else { "AM" }
            ),
        }
    }

    /// The first day the range covers.
    fn start(&self, span: &Span) -> NaiveDate {
        match *span {
            Span::Months(months) => self.today.checked_sub_months(Months::new(months)),
            Span::YearToDate => NaiveDate::from_ymd_opt(self.today.year(), 1, 1),
            Span::Since(year, month, day) => NaiveDate::from_ymd_opt(year, month, day),
        }
        .unwrap_or(self.today)
    }
}

/// "JUN 29", or "MAR 09 2009" when the span crosses into another year.
fn date(day: NaiveDate, year: bool) -> String {
    let month = MONTHS[day.month0() as usize];
    if year {
        format!("{month} {:02} {}", day.day(), day.year())
    } else {
        format!("{month} {:02}", day.day())
    }
}

pub(crate) fn paint(buf: &mut Buffer, area: Rect, age: u64) {
    if area.width == 0 || area.height == 0 {
        return;
    }
    let mut c = Canvas::new(buf, area);
    let layout = Layout::new(c.w, c.h);
    let clock = Clock::at(age);
    let wall = Wall::now();
    title_bar(&mut c, &wall, age);
    if let Some(y) = layout.chips {
        chips(&mut c, y, &clock, &wall, age);
    }
    if let Some(chart) = layout.chart {
        draw_chart(&mut c, chart, &clock, &wall, age);
    }
    if let Some(y) = layout.tape {
        tape(&mut c, y, &clock, age);
    }
    jolt(&mut c, &clock);
    phosphor(&mut c, age);
}

// ---------------------------------------------------------------- clock

struct Clock {
    /// Ticks the market has been open: the scene's age less every warning so far.
    /// Bars and ranges run on this, so a warning freezes them.
    open: u64,
    /// Which range is showing, and since when.
    range: usize,
    since_range: u64,
    previous: usize,
    /// Ticks into a warning, if one is on.
    alert: Option<u64>,
}

impl Clock {
    fn at(age: u64) -> Self {
        let paused = age.checked_sub(ALERT_FIRST).map_or(0, |since| {
            since / ALERT_CYCLE * ALERT_TICKS + (since % ALERT_CYCLE).min(ALERT_TICKS)
        });
        let open = age - paused;
        let turns = open / RANGE_TICKS;
        let index = |turn: u64| ((FIRST_RANGE + turn) % RANGES.len() as u64) as usize;
        let alert = age
            .checked_sub(ALERT_FIRST)
            .map(|since| since % ALERT_CYCLE)
            .filter(|t| *t < ALERT_TICKS);
        Self {
            open,
            range: index(turns),
            since_range: open % RANGE_TICKS + if turns == 0 { RANGE_TICKS } else { 0 },
            previous: index(turns.saturating_sub(1)),
            alert,
        }
    }

    fn range(&self) -> &'static Range {
        &RANGES[self.range]
    }
}

// ---------------------------------------------------------------- layout

#[derive(Clone, Copy)]
struct Chart {
    /// The left and right frame columns, and the top frame row.
    left: i32,
    right: i32,
    top: i32,
    /// The floor: the bottom row bars stand on.
    floor: i32,
}

impl Chart {
    fn rows(self) -> i32 {
        self.floor - self.top
    }

    fn cols(self) -> i32 {
        self.right - self.left - 1
    }

    /// The row a value from 0 (floor) to 1 (ceiling) reaches.
    fn row_of(self, value: f32) -> i32 {
        self.floor - ((value * self.rows() as f32).round() as i32 - 1).max(0)
    }
}

struct Layout {
    chips: Option<i32>,
    chart: Option<Chart>,
    tape: Option<i32>,
}

impl Layout {
    fn new(w: i32, h: i32) -> Self {
        let roomy = h >= 16;
        let chips = (h >= 8).then_some(if roomy { 2 } else { 1 });
        let tape = (h >= 10).then_some(h - 1);
        let top = chips.map_or(1, |y| y + if roomy { 2 } else { 1 });
        let floor = tape.map_or(h - 1, |y| y - if roomy { 2 } else { 1 });
        let margin = if w >= 80 { 3 } else { 1 };
        let axis = if w >= 40 { 9 } else { 0 };
        let chart = Chart {
            left: margin,
            right: w - 1 - axis - if axis > 0 { 0 } else { margin },
            top,
            floor,
        };
        Self {
            chips,
            chart: (chart.rows() >= 3 && chart.cols() >= 8).then_some(chart),
            tape,
        }
    }
}

// ---------------------------------------------------------------- the bar across the top

fn title_bar(c: &mut Canvas, wall: &Wall, age: u64) {
    let w = c.w;
    for x in 0..w {
        c.put_on(x, 0, ' ', INK, PEACH);
    }
    let stamp = &wall.stamp;
    let title = "MARKET DATA";
    let title_len = title.len() as i32;
    let title_x = (w - title_len) / 2;
    let menu = w >= 24;
    if title_x > stamp.len() as i32 + 3 {
        c.text(2, 0, typed(stamp, ramp(age, 20, 16)), mix(INK, PEACH, 0.25));
    }
    c.text_bold(title_x.max(1), 0, typed(title, ramp(age, 6, 22)), TITLE);
    if menu {
        for x in w - 5..w - 1 {
            c.put_on(x, 0, ' ', PEACH, INK);
        }
        c.put_on(w - 3, 0, '≡', PEACH, INK);
        c.bold(w - 3, 0);
    }
}

// ---------------------------------------------------------------- chips and dates

fn chips(c: &mut Canvas, y: i32, clock: &Clock, wall: &Wall, age: u64) {
    let build = ramp(age, 14, 30);
    if build <= 0.0 {
        return;
    }
    let mut x = 3.min(c.w - 1);
    let compact = c.w < 60;
    if !compact {
        x = c.text(x, y, typed("TIMELINE", build * 2.0), EMBER) + 1;
    }
    let paused = clock.alert.is_some();
    let shown = (build * RANGES.len() as f32).ceil() as usize;
    for (index, range) in RANGES.iter().enumerate().take(shown) {
        let selected = index == clock.range;
        if compact && !selected {
            continue;
        }
        if selected {
            // A selection lands with a brief white flare, then settles to peach.
            let press = 1.0 - ramp(clock.since_range, 0, 10);
            let bg = if paused {
                mix(PEACH, SMOKE, 0.6)
            } else {
                mix(PEACH, HOT, press)
            };
            // The same width as an outlined chip, filled.
            let end = x + 3 + range.chip.len() as i32;
            for column in x..=end {
                c.put_on(column, y, ' ', INK, bg);
            }
            for (offset, ch) in range.chip.chars().enumerate() {
                c.put_on(x + 2 + offset as i32, y, ch, INK, bg);
                c.bold(x + 2 + offset as i32, y);
            }
            x = end + 2;
        } else {
            x = tag(c, x, y, range.chip) + 1;
        }
    }
    // The date span on the right, rolling like a split-flap board on each change.
    let start = wall.start(&clock.range().span);
    let year = start.year() != wall.today.year();
    let from = flap(&date(start, year), clock.since_range, clock.range as u32);
    let to = date(wall.today, year);
    let pieces = [
        ("FROM ", false),
        (from.as_str(), true),
        (" TO ", false),
        (to.as_str(), true),
    ];
    let width: i32 = pieces
        .iter()
        .map(|(text, boxed)| text.chars().count() as i32 + if *boxed { 4 } else { 0 })
        .sum();
    let mut right = c.w - 3 - width;
    if right < x + 2 {
        return;
    }
    let dates = ramp(age, 30, 20);
    for (text, boxed) in pieces {
        let text = typed(text, dates);
        if boxed {
            right = tag(c, right, y, text);
        } else {
            right = c.text(right, y, text, EMBER);
        }
    }
}

/// An outlined tag with a space either side of its text. Returns the column after it.
fn tag(c: &mut Canvas, x: i32, y: i32, text: &str) -> i32 {
    c.put(x, y, '▕', EMBER);
    let end = c.text(x + 2, y, text, AMBER);
    c.put(end + 1, y, '▏', EMBER);
    end + 2
}

/// A split-flap roll: each character spins through the board, then lands, left to right.
fn flap(target: &str, since: u64, seed: u32) -> String {
    const BOARD: &[u8] = b"0123456789ABCDEFGHJKLMNPRSTUVWXYZ";
    target
        .chars()
        .enumerate()
        .map(|(index, ch)| {
            let lands = 6 + index as u64 * 3;
            if ch == ' ' || ch == '.' || since >= lands {
                ch
            } else {
                let spin = hash(index as i32, (since / 2) as i32, seed);
                BOARD[spin as usize % BOARD.len()] as char
            }
        })
        .collect()
}

// ---------------------------------------------------------------- the chart

fn draw_chart(c: &mut Canvas, chart: Chart, clock: &Clock, wall: &Wall, age: u64) {
    frame(c, chart, age);
    gridlines(c, chart, clock, age);
    let bars = bars(chart);
    let mut newest = None;
    for k in 0..bars {
        let x = chart.right - 2 - 2 * k;
        let level = height(clock, age, k, bars);
        bar(c, chart, x, level);
        if k == 0 {
            newest = Some(level);
        }
    }
    if let Some(level) = newest {
        price_tag(c, chart, clock, age, level);
    }
    crosshair(c, chart, clock, wall, age, bars);
    if let Some(t) = clock.alert
        && (CRASH..REGROW + 30).contains(&t)
    {
        warning(c, chart, t);
    }
}

fn bars(chart: Chart) -> i32 {
    (chart.cols() - 1) / 2
}

fn frame(c: &mut Canvas, chart: Chart, age: u64) {
    // The frame draws from the top-right corner, across, then down both sides.
    let reach = ramp(age, 18, 30);
    let across = ((chart.right - chart.left) as f32 * reach) as i32;
    for x in chart.right - across..=chart.right {
        c.put(x, chart.top, '─', EMBER);
    }
    if reach >= 1.0 {
        c.put(chart.left, chart.top, '┌', EMBER);
        c.put(chart.right, chart.top, '┐', EMBER);
    }
    let down = ramp(age, 36, 20);
    let depth = (chart.rows() as f32 * down) as i32;
    for y in chart.top + 1..=chart.top + depth {
        c.put(chart.left, y, '│', EMBER);
        c.put(chart.right, y, '│', EMBER);
    }
}

fn gridlines(c: &mut Canvas, chart: Chart, clock: &Clock, age: u64) {
    let reach = ramp(age, 30, 30);
    let range = clock.range();
    // Labels roll when the range changes, and scramble through a warning.
    let rolled = match clock.alert {
        Some(t) if t < REGROW => t,
        Some(t) => t - REGROW,
        None => clock.since_range,
    };
    for step in 1..=4 {
        let value = step as f32 * 0.2;
        let y = chart.row_of(value);
        let span = ((chart.cols() as f32) * reach) as i32;
        for x in chart.right - span..chart.right {
            if c.blank(x, y) {
                c.put(x, y, '─', SMOKE);
            }
        }
        if age < 40 {
            continue;
        }
        let price = range.low + value * (range.high - range.low);
        let label = flap(&trim(price), rolled, step);
        c.text(chart.right + 2, y, &label, EMBER);
    }
}

/// "6.05", "6.1", "6": prices the way the board prints them.
fn trim(price: f32) -> String {
    let text = format!("{price:.2}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// One stretch of the market: clusters of rising and falling bars with quiet gaps.
fn level(salt: u32, index: i64) -> f32 {
    let i = (index % 1_000_000) as i32;
    let block = i.div_euclid(14);
    let within = i.rem_euclid(14);
    let length = 6 + (hash(block, 3, salt) % 7) as i32;
    if within >= length {
        return if hash(i, 4, salt).is_multiple_of(3) {
            0.04 + 0.06 * hash01(i, 5, salt)
        } else {
            0.0
        };
    }
    let shape = (std::f32::consts::PI * (within as f32 + 0.5) / length as f32).sin();
    let peak = 0.3 + 0.55 * hash01(block, 6, salt);
    let mut value = shape.powf(0.8) * peak * (0.55 + 0.45 * hash01(i, 7, salt));
    if hash(i, 8, salt).is_multiple_of(9) {
        value = (value * 1.6).min(0.94);
    }
    value.max(0.05)
}

/// Bar `k` from the right: its height, 0 to 1, after the range wave,
/// the build, the live wiggle and any warning.
fn height(clock: &Clock, age: u64, k: i32, bars: i32) -> f32 {
    let newest = (clock.open / BAR_TICKS) as i64 + 10_000;
    let index = newest - i64::from(k);
    // 0 at the left edge, 1 at the right.
    let across = 1.0 - k as f32 / bars.max(1) as f32;
    let now = level(clock.range().salt, index);
    let mut value = if clock.since_range < 60 {
        // The new range washes in from the left, dipping as it passes.
        let before = level(RANGES[clock.previous].salt, index);
        let wave = ((clock.since_range as f32 - across * 30.0) / 14.0).clamp(0.0, 1.0);
        let dip = 1.0 - 0.7 * (wave * std::f32::consts::PI).sin();
        (before + (now - before) * wave) * dip
    } else {
        now
    };
    if k == 0 {
        // The live bar climbs as its trades come in, and never quite sits still.
        let into = (clock.open % BAR_TICKS) as f32 / BAR_TICKS as f32;
        value *= 0.35 + 0.65 * into.sqrt();
        value += 0.025 * (age as f32 * 0.37).sin() * value.min(1.0);
    }
    let grow = ((age as f32 - 50.0 - across * 50.0) / 20.0).clamp(0.0, 1.0);
    value *= grow;
    if let Some(t) = clock.alert {
        value *= match t {
            // The cascade runs from the newest bar back to the oldest.
            t if t < CRASH => 1.0 - ((t as f32 - (1.0 - across) * 32.0) / 10.0).clamp(0.0, 1.0),
            t if t < REGROW => 0.0,
            t => ((t - REGROW) as f32 - across * 40.0).clamp(0.0, 16.0) / 16.0,
        };
    }
    value.clamp(0.0, 1.0)
}

/// A thin glowing bar: an amber body under a white-hot tip.
fn bar(c: &mut Canvas, chart: Chart, x: i32, value: f32) {
    let halves = (value * chart.rows() as f32 * 2.0).round() as i32;
    if halves <= 0 {
        return;
    }
    let full = halves / 2;
    let half = halves % 2 == 1;
    for j in 0..full {
        let y = chart.floor - j;
        let fg = if !half && j == full - 1 {
            HOT
        } else if j >= full - 2 {
            mix(AMBER, HOT, 0.45)
        } else {
            AMBER
        };
        c.put(x, y, '┃', fg);
    }
    if half {
        c.put(x, chart.floor - full, '╻', HOT);
    }
}

/// The latest price: a tag on the axis and a dashed line back across the chart.
fn price_tag(c: &mut Canvas, chart: Chart, clock: &Clock, age: u64, level: f32) {
    if age < BOOT {
        return;
    }
    let range = clock.range();
    let (y, label) = match clock.alert {
        Some(t) if (CRASH / 2..REGROW).contains(&t) => (chart.floor, " WARN ".to_string()),
        _ => {
            let price = range.low + level.max(0.0) * (range.high - range.low);
            (chart.row_of(level.max(0.02)), format!(" {price:.4}"))
        }
    };
    for x in chart.left + 1..chart.right - 2 {
        if c.blank(x, y) && (x + (age / 6) as i32) % 3 != 0 {
            c.put(x, y, '╌', SMOKE);
        }
    }
    c.put(chart.right, y, '┤', AMBER);
    let mut x = chart.right + 1;
    for ch in label.chars() {
        c.put_on(x, y, ch, INK, AMBER);
        c.bold(x, y);
        x += 1;
    }
    if x < c.w {
        c.put_on(x, y, ' ', INK, AMBER);
    }
}

/// Every fourteen seconds a crosshair hunts across the chart and reads a bar out.
fn crosshair(c: &mut Canvas, chart: Chart, clock: &Clock, wall: &Wall, age: u64, bars: i32) {
    const PERIOD: u64 = 840;
    const START: u64 = 300;
    const HOLD: u64 = 240;
    if age < BOOT || clock.alert.is_some() || bars < 4 {
        return;
    }
    let Some(t) = (age % PERIOD).checked_sub(START).filter(|t| *t < HOLD) else {
        return;
    };
    let hunt = (age / PERIOD % 100_000) as i32;
    let pick = |n: i32| 1 + (hash(hunt, n, 0xC205) % (bars.max(2) as u32 - 1)) as i32;
    // Two stops: glide to one bar, then the next, easing in and out.
    let (from, to, local) = if t < HOLD / 2 {
        (pick(0), pick(1), t)
    } else {
        (pick(1), pick(2), t - HOLD / 2)
    };
    let ease = {
        let s = (local as f32 / 40.0).clamp(0.0, 1.0);
        s * s * (3.0 - 2.0 * s)
    };
    let k = (from as f32 + (to - from) as f32 * ease).round() as i32;
    let x = chart.right - 2 - 2 * k;
    for y in chart.top + 1..=chart.floor {
        if c.blank(x, y) {
            c.put(x, y, '┊', EMBER);
        }
    }
    if ease < 1.0 {
        return;
    }
    let newest = (clock.open / BAR_TICKS) as i64 + 10_000;
    let index = newest - i64::from(k);
    let range = clock.range();
    let price = range.low + level(range.salt, index) * (range.high - range.low);
    // The newest bar is today and the oldest the range's first day.
    let start = wall.start(&range.span);
    let days = (wall.today - start).num_days().max(1);
    let back = days * i64::from(k) / i64::from(bars.max(1));
    let day = wall.today - chrono::Days::new(back.unsigned_abs());
    let readout = format!(" {}  {price:.4} ", date(day, false));
    let len = readout.chars().count() as i32;
    let rx = if x + 2 + len < chart.right {
        x + 2
    } else {
        x - 2 - len
    };
    let ry = chart.top + 1;
    c.put(rx - 1, ry, '▕', AMBER);
    let end = c.text(rx, ry, &readout, HOT);
    c.put(end, ry, '▏', AMBER);
    c.put(x, ry, '◆', HOT);
}

/// WARNING in giant scanlined letters, a slow pulse, and the notice under it.
fn warning(c: &mut Canvas, chart: Chart, t: u64) {
    let word = "WARNING";
    let letters = word.len() as i32;
    let span_cells = letters * 6 - 1;
    let scale = ((chart.cols() as f32 * 0.86) / span_cells as f32)
        .min(chart.rows() as f32 * 2.0 * 0.62 / 7.0)
        .floor() as i32;
    let local = t - CRASH;
    let leaving = (REGROW + 30).saturating_sub(t);
    if scale >= 1 {
        let width = span_cells * scale;
        let height_px = 7 * scale;
        let left = chart.left + 1 + (chart.cols() - width) / 2;
        let top_px = (chart.top + 1) * 2 + (chart.rows() * 2 - height_px) / 2 - scale;
        // Printed in from the top, dissolved out at the end.
        let printed = ((local as f32 / 24.0) * height_px as f32) as i32;
        let dissolve = 1.0 - (leaving as f32 / 30.0).min(1.0);
        let pulse = 0.5 + 0.5 * ((local as f32) * std::f32::consts::TAU / 60.0).cos();
        let fg = mix(AMBER, HOT, 0.35 + 0.65 * pulse);
        for (n, ch) in word.chars().enumerate() {
            let Some((_, rows)) = FONT.iter().find(|(glyph, _)| *glyph == ch) else {
                continue;
            };
            let gx = left + n as i32 * 6 * scale;
            for py in 0..height_px {
                // Scanlines: every other pixel row stays dark, once the letters are
                // big enough to keep their shape without it.
                if (scale > 1 && py % 2 == 1) || py > printed {
                    continue;
                }
                let row = rows[(py / scale) as usize];
                for px in 0..5 * scale {
                    if row & (0b10000 >> (px / scale)) == 0 {
                        continue;
                    }
                    let x = gx + px;
                    let y_px = top_px + py;
                    if hash01(x, y_px, 0xD155) < dissolve {
                        continue;
                    }
                    let edge = py + 1 >= printed && local < 24;
                    c.put(
                        x,
                        y_px / 2,
                        if y_px % 2 == 0 { '▀' } else { '▄' },
                        if edge { HOT } else { fg },
                    );
                }
            }
        }
        let note_y = (top_px + height_px) / 2 + 2;
        if note_y < chart.floor && local > 30 {
            let left_secs = REGROW.saturating_sub(t).div_ceil(60);
            let note = format!("EXTREME VOLATILITY DETECTED   TRADING RESUMES IN {left_secs}s");
            let note = if note.len() as i32 + 2 <= chart.cols() {
                note
            } else {
                format!("RESUMES IN {left_secs}s")
            };
            let x = chart.left + 1 + (chart.cols() - note.len() as i32) / 2;
            c.text(x, note_y, typed(&note, ramp(local, 30, 20)), AMBER);
        }
    } else {
        let x = chart.left + 1 + (chart.cols() - letters) / 2;
        c.text_bold(x, (chart.top + chart.floor) / 2, word, HOT);
    }
}

// ---------------------------------------------------------------- the tape

fn tape(c: &mut Canvas, y: i32, clock: &Clock, age: u64) {
    if age < 60 {
        return;
    }
    let mut strip: Vec<(char, Rgb)> = Vec::new();
    let mut push = |text: &str, fg: Rgb| strip.extend(text.chars().map(|ch| (ch, fg)));
    if clock
        .alert
        .is_some_and(|t| (CRASH / 2..REGROW).contains(&t))
    {
        for _ in 0..4 {
            push("▲ MARKET WARNING ", HOT);
            push("EXTREME VOLATILITY   ", EMBER);
        }
    } else {
        for (n, (symbol, base)) in TICKERS.iter().enumerate() {
            let drift = ((age as f32 / 300.0) + n as f32 * 1.7).sin();
            let change = drift * (1.2 + n as f32 * 0.15);
            let price = base * (1.0 + change / 100.0);
            push(symbol, AMBER);
            push(&format!(" {price:>7.2} "), EMBER);
            if change >= 0.0 {
                push(&format!("▲{change:4.2}%"), HOT);
            } else {
                push(&format!("▼{:4.2}%", -change), mix(EMBER, AMBER, 0.3));
            }
            push("     ", EMBER);
        }
    }
    let len = strip.len();
    if len == 0 {
        return;
    }
    let offset = (age / 4) as usize;
    let reveal = ((age - 60) as f32 / 40.0).min(1.0);
    let reach = (reveal * c.w as f32) as i32;
    for x in 0..reach.min(c.w) {
        let (ch, fg) = strip[(offset + x as usize) % len];
        c.put(x, y, ch, fg);
    }
}

// ---------------------------------------------------------------- the glass

/// The warning hits like a slap: the whole picture jumps sideways for a moment.
fn jolt(c: &mut Canvas, clock: &Clock) {
    const KICKS: [i32; 8] = [3, -2, 2, -1, 1, -1, 0, 0];
    let Some(t) = clock.alert else {
        return;
    };
    let Some(&shift) = KICKS.get((t / 2) as usize) else {
        return;
    };
    if shift == 0 {
        return;
    }
    for y in 0..c.h {
        // Alternate rows kick a little less, which reads as tearing.
        let kick = if y % 2 == 0 {
            shift
        } else {
            shift - shift.signum()
        };
        shift_row(c, y, kick, HOT, 0.2);
    }
}

/// A tube warming from deep red to amber, and corners that fall off like curved glass.
fn phosphor(c: &mut Canvas, age: u64) {
    let warm = ramp(age, 0, 60);
    let (w, h) = (c.w as f32, c.h as f32);
    recolor(c, |x, y, rgb| {
        let dx = (x as f32 + 0.5) / w * 2.0 - 1.0;
        let dy = (y as f32 + 0.5) / h * 2.0 - 1.0;
        let falloff = (1.0 - 0.2 * (dx * dx * 0.6 + dy * dy * 0.8)).clamp(0.72, 1.0);
        let lit = mix(COLD, rgb, 0.25 + 0.75 * warm);
        let dim = |v: u8| (f32::from(v) * falloff * (0.35 + 0.65 * warm)).round() as u8;
        (dim(lit.0), dim(lit.1), dim(lit.2))
    });
}
