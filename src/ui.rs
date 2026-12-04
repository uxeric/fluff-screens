use ratatui::Frame;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};

use crate::state::App;
use crate::theme;

pub fn render(frame: &mut Frame, app: &App) {
    let area = frame.area();
    let hint = show_hint(app, area);
    let picture = if hint {
        Rect {
            height: area.height - 1,
            ..area
        }
    } else {
        area
    };
    app.screen()
        .paint(frame.buffer_mut(), picture, app.tick(), app.age());
    if hint {
        paint_hint(frame.buffer_mut(), area, app);
    }
    if let Some((installed, available)) = app.update() {
        paint_update(frame.buffer_mut(), picture, installed, available);
    }
}

/// The update offer, a small box over the middle of the scene. The scene plays on
/// around it. On a screen too small for the box, one line says the same.
fn paint_update(buf: &mut Buffer, area: Rect, installed: &str, available: &str) {
    let pal = theme::pal();
    let text = Style::new().fg(pal.text);
    let ghost = Style::new().fg(pal.ghost);
    let key = text.add_modifier(Modifier::BOLD);
    let lines: [Vec<(&str, Style)>; 3] = [
        vec![("A new version of fluff is ready.", text)],
        vec![(installed, ghost), ("  ━━▶  ", key), (available, key)],
        vec![
            ("enter", key),
            (" update and restart", ghost),
            ("    esc", key),
            (" keep watching", ghost),
        ],
    ];
    let span_width = |line: &[(&str, Style)]| -> u16 {
        let count: usize = line.iter().map(|(text, _)| text.chars().count()).sum();
        u16::try_from(count).unwrap_or(u16::MAX)
    };
    let widest = lines.iter().map(|line| span_width(line)).max().unwrap_or(0);
    let width = widest.saturating_add(8);
    let height = 8;
    if area.width < width || area.height < height {
        let y = area.y + area.height / 2;
        clear(buf, Rect::new(area.x, y, area.width, 1.min(area.height)));
        let short = format!("fluff {available} is ready: enter updates, esc closes");
        put(buf, area.x, area.x + area.width, y, &short, text);
        return;
    }
    let rect = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    clear(buf, rect);
    let right = rect.x + rect.width - 1;
    let bottom = rect.y + rect.height - 1;
    for x in rect.x..=right {
        let (top, low) = match x {
            _ if x == rect.x => ('╭', '╰'),
            _ if x == right => ('╮', '╯'),
            _ => ('─', '─'),
        };
        buf[(x, rect.y)].set_style(ghost).set_char(top);
        buf[(x, bottom)].set_style(ghost).set_char(low);
    }
    for y in rect.y + 1..bottom {
        buf[(rect.x, y)].set_style(ghost).set_char('│');
        buf[(right, y)].set_style(ghost).set_char('│');
    }
    put(buf, rect.x + 2, right, rect.y, " update ", key);
    for (line, y) in lines.iter().zip([rect.y + 2, rect.y + 3, rect.y + 5]) {
        let mut x = rect.x + (rect.width - span_width(line)) / 2;
        for (text, style) in line {
            put(buf, x, right, y, text, *style);
            x = x.saturating_add(u16::try_from(text.chars().count()).unwrap_or(0));
        }
    }
}

/// Blanks cells to the terminal's own background.
fn clear(buf: &mut Buffer, rect: Rect) {
    for y in rect.y..rect.y + rect.height {
        for x in rect.x..rect.x + rect.width {
            buf[(x, y)].reset();
        }
    }
}

fn show_hint(app: &App, area: Rect) -> bool {
    app.hint() && area.height >= 12 && area.width >= 24
}

fn paint_hint(buf: &mut Buffer, area: Rect, app: &App) {
    let y = area.y + area.height - 1;
    let end = area.x + area.width;
    for x in area.x..end {
        buf[(x, y)].reset();
    }
    let style = Style {
        fg: Some(theme::pal().ghost),
        ..Style::default()
    };
    let left = app.screen().name();
    let right = if app.playing() {
        "space pause  ·  ← →  ·  q quit"
    } else {
        "paused  ·  ← →  ·  q quit"
    };
    put(buf, area.x, end, y, left, style);
    let right_len = u16::try_from(right.chars().count()).unwrap_or(u16::MAX);
    let left_len = u16::try_from(left.chars().count()).unwrap_or(0);
    if left_len.saturating_add(2).saturating_add(right_len) <= area.width {
        put(buf, end - right_len, end, y, right, style);
    }
}

fn put(buf: &mut Buffer, mut x: u16, end: u16, y: u16, text: &str, style: Style) {
    for ch in text.chars() {
        if x >= end {
            break;
        }
        buf[(x, y)].set_style(style).set_char(ch);
        x = x.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::Terminal;
    use ratatui::backend::TestBackend;
    use ratatui::style::Color;

    use crate::Screen;
    use crate::keys::Action;
    use crate::state::App;
    use crate::theme::{self, Palette};

    fn draw(app: &App, width: u16, height: u16) -> Terminal<TestBackend> {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("terminal");
        terminal.draw(|frame| render(frame, app)).expect("draw");
        terminal
    }

    fn cell(terminal: &Terminal<TestBackend>, x: u16, y: u16) -> &ratatui::buffer::Cell {
        terminal.backend().buffer().cell((x, y)).expect("cell")
    }

    fn is_hot(color: Color) -> bool {
        match color {
            Color::Rgb(r, g, b) => r > 220 && g > 140 && b > 100,
            _ => false,
        }
    }

    fn is_red(color: Color) -> bool {
        match color {
            Color::Rgb(r, g, b) => r > 80 && r > g.saturating_mul(2) && r > b.saturating_mul(2),
            _ => false,
        }
    }

    fn cell_hot(cell: &ratatui::buffer::Cell) -> bool {
        is_hot(cell.fg) || is_hot(cell.bg)
    }

    fn cell_red(cell: &ratatui::buffer::Cell) -> bool {
        is_red(cell.fg) || is_red(cell.bg)
    }

    /// Drips are lit filaments, brighter than the dim glass rim and the smudge.
    fn cell_bright_red(cell: &ratatui::buffer::Cell) -> bool {
        let bright = |color: Color| matches!(color, Color::Rgb(r, ..) if r > 150) && is_red(color);
        bright(cell.fg) || bright(cell.bg)
    }

    #[derive(Clone, Debug)]
    struct Eye {
        x: f32,
        y: f32,
        bottom: u16,
    }

    fn eyes(terminal: &Terminal<TestBackend>) -> Vec<Eye> {
        let area = terminal.backend().buffer().area();
        let mut seen = vec![false; usize::from(area.width) * usize::from(area.height)];
        let mut found = Vec::new();
        for y in 0..area.height {
            for x in 0..area.width {
                let index = usize::from(y) * usize::from(area.width) + usize::from(x);
                if seen[index] || !cell_hot(cell(terminal, x, y)) {
                    continue;
                }
                let mut stack = vec![(x, y)];
                seen[index] = true;
                let mut members = Vec::new();
                while let Some((cx, cy)) = stack.pop() {
                    members.push((cx, cy));
                    for dy in -1..=1 {
                        for dx in -1..=1 {
                            if dx == 0 && dy == 0 {
                                continue;
                            }
                            let nx = i32::from(cx) + dx;
                            let ny = i32::from(cy) + dy;
                            if nx < 0
                                || ny < 0
                                || nx >= i32::from(area.width)
                                || ny >= i32::from(area.height)
                            {
                                continue;
                            }
                            let nx = u16::try_from(nx).expect("non-negative");
                            let ny = u16::try_from(ny).expect("non-negative");
                            let next = usize::from(ny) * usize::from(area.width) + usize::from(nx);
                            if seen[next] || !cell_hot(cell(terminal, nx, ny)) {
                                continue;
                            }
                            seen[next] = true;
                            stack.push((nx, ny));
                        }
                    }
                }
                let count = members.len() as f32;
                let ex = members.iter().map(|(px, _)| f32::from(*px)).sum::<f32>() / count;
                let ey = members.iter().map(|(_, py)| f32::from(*py)).sum::<f32>() / count;
                let bottom = members.iter().map(|(_, py)| *py).max().expect("cluster");
                found.push(Eye {
                    x: ex,
                    y: ey,
                    bottom,
                });
            }
        }
        found.sort_by(|left, right| left.y.total_cmp(&right.y).then(left.x.total_cmp(&right.x)));
        found
    }

    fn forehead_above(eyes: &[Eye]) {
        assert_eq!(eyes.len(), 3, "centroids: {eyes:?}");
        let top = &eyes[0];
        let mut lower = [eyes[1].clone(), eyes[2].clone()];
        lower.sort_by(|left, right| left.x.total_cmp(&right.x));
        assert!(
            top.y + 2.0 < lower[0].y && top.y + 2.0 < lower[1].y,
            "the third eye sits on the forehead: {eyes:?}"
        );
        assert!(
            lower[0].x + 3.0 < top.x && top.x + 3.0 < lower[1].x,
            "the forehead eye is between the sockets: {eyes:?}"
        );
        assert!(
            (lower[0].y - lower[1].y).abs() < 6.0,
            "the sockets sit on one line: {eyes:?}"
        );
    }

    fn red_cells(terminal: &Terminal<TestBackend>) -> usize {
        let area = terminal.backend().buffer().area();
        let mut count = 0;
        for y in 0..area.height {
            for x in 0..area.width {
                if cell_red(cell(terminal, x, y)) {
                    count += 1;
                }
            }
        }
        count
    }

    fn drip_reach(terminal: &Terminal<TestBackend>, eye: &Eye) -> u16 {
        let area = terminal.backend().buffer().area();
        let col = eye.x.round() as u16;
        let mut last = eye.bottom;
        let mut seen = false;
        for y in (eye.bottom + 1)..area.height.saturating_sub(1) {
            let near = (col.saturating_sub(1)..=col.saturating_add(1)).any(|x| {
                x < area.width
                    && cell_bright_red(cell(terminal, x, y))
                    && !cell_hot(cell(terminal, x, y))
            });
            if near {
                seen = true;
                last = y;
            } else if seen && y > last.saturating_add(2) {
                break;
            }
        }
        last.saturating_sub(eye.bottom)
    }

    fn row_text(terminal: &Terminal<TestBackend>, y: u16) -> String {
        let width = terminal.backend().buffer().area().width;
        (0..width).map(|x| cell(terminal, x, y).symbol()).collect()
    }

    #[test]
    fn the_skull_has_three_eyes_each_with_a_drip() {
        for (width, height) in [(80, 24), (120, 40), (200, 60)] {
            let app = App::new(Screen::Skull);
            let terminal = draw(&app, width, height);
            let eyes = eyes(&terminal);
            forehead_above(&eyes);
            let reaches: Vec<u16> = eyes.iter().map(|eye| drip_reach(&terminal, eye)).collect();
            assert!(
                reaches.iter().all(|reach| *reach >= 3),
                "{width}x{height} drips {reaches:?} eyes {eyes:?}"
            );
            let columns: Vec<i32> = eyes.iter().map(|eye| eye.x.round() as i32).collect();
            assert!(
                columns[1].abs_diff(columns[2]) >= 4,
                "{width}x{height} sockets share a drip: {columns:?}"
            );
        }
    }

    #[test]
    fn the_cranium_is_scanlined_and_the_margin_stays_clear() {
        let app = App::new(Screen::Skull);
        let terminal = draw(&app, 100, 40);
        let area = terminal.backend().buffer().area();
        let corner = cell(&terminal, 0, 0);
        assert_eq!(
            (corner.symbol(), corner.fg, corner.bg),
            (" ", Color::Reset, Color::Reset)
        );
        let opposite = cell(&terminal, area.width - 1, 0);
        assert_eq!((opposite.symbol(), opposite.bg), (" ", Color::Reset));

        let mut striped = 0;
        for y in 0..area.height {
            for x in 0..area.width {
                let cell = cell(&terminal, x, y);
                if matches!(cell.symbol(), "▀" | "▄") && cell.bg == Color::Reset && is_red(cell.fg)
                {
                    striped += 1;
                }
            }
        }
        assert!(
            striped > 20,
            "scanline gaps showed up as {striped} half-blocks"
        );
    }

    #[test]
    fn motion_keeps_the_three_eyes() {
        let calm = draw(&App::new(Screen::Skull), 80, 24);
        let calm_red = red_cells(&calm);
        assert!(calm_red > 40, "the skull body is {calm_red} cells");
        forehead_above(&eyes(&calm));
        let mut moved = false;
        for step in 1..48 {
            let mut app = App::new(Screen::Skull);
            for _ in 0..step {
                app.advance();
            }
            let frame = draw(&app, 80, 24);
            forehead_above(&eyes(&frame));
            let torn = red_cells(&frame);
            assert!(
                torn * 2 > calm_red,
                "tick {step} dropped the body to {torn} from {calm_red}"
            );
            if (0..calm.backend().buffer().area().height).any(|y| {
                (0..calm.backend().buffer().area().width).any(|x| {
                    let before = cell(&calm, x, y);
                    let after = cell(&frame, x, y);
                    before.symbol() != after.symbol()
                        || before.fg != after.fg
                        || before.bg != after.bg
                })
            }) {
                moved = true;
            }
        }
        assert!(moved, "48 frames were identical");
    }

    #[test]
    fn the_skull_stays_red_when_the_theme_is_blue() {
        theme::set(Palette {
            text: Color::Rgb(0, 0, 255),
            ghost: Color::Rgb(0, 0, 180),
        });
        let terminal = draw(&App::new(Screen::Skull), 80, 24);
        assert!(red_cells(&terminal) > 40, "theme blue replaced the skull");
        let eyes = eyes(&terminal);
        forehead_above(&eyes);
        for eye in &eyes {
            let sample = cell(&terminal, eye.x.round() as u16, eye.y.round() as u16);
            assert!(cell_hot(sample), "eye core picked up the theme: {sample:?}");
        }
    }

    #[test]
    fn the_hint_sits_on_the_bottom_row_without_a_background() {
        let mut app = App::new(Screen::Skull);
        let terminal = draw(&app, 80, 24);
        let bottom = row_text(&terminal, 23);
        assert!(bottom.contains("skull"), "{bottom}");
        assert!(bottom.contains('q'), "{bottom}");
        assert!(bottom.contains("pause"), "{bottom}");
        for x in 0..80 {
            assert_eq!(
                cell(&terminal, x, 23).bg,
                Color::Reset,
                "hint cell {x} paints a background"
            );
        }
        assert!(app.apply(Action::TogglePause));
        let paused = draw(&app, 80, 24);
        let bottom = row_text(&paused, 23);
        assert!(bottom.contains("paused"), "{bottom}");
        assert!(!bottom.contains("space pause"), "{bottom}");

        let mut hidden = App::new(Screen::Skull);
        assert!(hidden.apply(Action::ToggleHint));
        let bare = draw(&hidden, 80, 24);
        assert!(!row_text(&bare, 23).contains("quit"), "the hint stayed up");

        let short = draw(&App::new(Screen::Skull), 40, 8);
        assert!(
            !row_text(&short, 7).contains("quit"),
            "a short screen gave itself to the hint"
        );
        assert!(red_cells(&short) > 10, "a short screen lost the skull");
    }

    fn aged(screen: Screen, age: u64) -> App {
        let mut app = App::new(screen);
        for _ in 0..age {
            app.advance();
        }
        app
    }

    fn screen_text(terminal: &Terminal<TestBackend>) -> String {
        let height = terminal.backend().buffer().area().height;
        (0..height)
            .map(|y| row_text(terminal, y))
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn the_title_bars_span_the_whole_top_row() {
        for (screen, title) in [(Screen::Fleet, "KESTREL"), (Screen::Market, "MARKET DATA")] {
            for (width, height) in [(80, 24), (120, 40), (200, 60)] {
                let terminal = draw(&aged(screen, 400), width, height);
                for x in 0..width {
                    assert_ne!(
                        cell(&terminal, x, 0).bg,
                        Color::Reset,
                        "{screen:?} {width}x{height}: column {x} of the title bar is bare"
                    );
                }
                assert!(row_text(&terminal, 0).contains(title), "{screen:?}");
            }
        }
    }

    #[test]
    fn the_market_streams_then_warns_and_freezes_its_range() {
        let bars = |terminal: &Terminal<TestBackend>| {
            screen_text(terminal)
                .chars()
                .filter(|ch| matches!(ch, '┃' | '╻'))
                .count()
        };
        let open = draw(&aged(Screen::Market, 450), 120, 40);
        let text = screen_text(&open);
        assert!(text.contains("YTD") && text.contains("FROM"), "{text}");
        assert!(bars(&open) > 100, "only {} bar cells", bars(&open));
        assert!(!text.contains("VOLATILITY"));
        let later = draw(&aged(Screen::Market, 450 + 48), 120, 40);
        assert_ne!(
            screen_text(&open),
            screen_text(&later),
            "the chart stood still"
        );

        let warned = draw(&aged(Screen::Market, 1450), 120, 40);
        let text = screen_text(&warned);
        assert!(text.contains("EXTREME VOLATILITY DETECTED"), "{text}");
        assert!(text.contains("MARKET WARNING"), "{text}");
        assert_eq!(bars(&warned), 0, "bars stood through the warning");
        let frozen = draw(&aged(Screen::Market, 1600), 120, 40);
        assert_eq!(
            row_text(&warned, 2),
            row_text(&frozen, 2),
            "the range moved during the warning"
        );
        let back = draw(&aged(Screen::Market, 1800), 120, 40);
        assert!(bars(&back) > 100, "the market never came back");
    }

    #[test]
    fn the_fleet_logs_keep_scrolling() {
        let before = draw(&aged(Screen::Fleet, 400), 120, 40);
        let after = draw(&aged(Screen::Fleet, 440), 120, 40);
        let text = screen_text(&before);
        assert!(
            text.contains("TIME LOGS") && text.contains("NAVIGATION"),
            "{text}"
        );
        let times = text.matches(':').count();
        assert!(times > 40, "only {times} log times on screen");
        let rows = |terminal: &Terminal<TestBackend>| -> Vec<String> {
            (3..36).map(|y| row_text(terminal, y)).collect()
        };
        assert_ne!(rows(&before), rows(&after), "the logs stood still");
    }

    #[test]
    fn the_fleet_powers_on_then_runs_its_procedure_to_a_transfer() {
        let lit = |terminal: &Terminal<TestBackend>| {
            let area = terminal.backend().buffer().area();
            (0..area.height - 1)
                .flat_map(|y| (0..area.width).map(move |x| (x, y)))
                .filter(|(x, y)| {
                    let cell = cell(terminal, *x, *y);
                    cell.symbol() != " " || cell.bg != Color::Reset
                })
                .count()
        };
        let dark = draw(&aged(Screen::Fleet, 0), 120, 40);
        let running = draw(&aged(Screen::Fleet, 750), 120, 40);
        assert!(
            lit(&dark) <= 120,
            "the first frame lit {} cells",
            lit(&dark)
        );
        assert!(lit(&running) > 120 * 40 / 4, "the terminal never built");
        assert!(screen_text(&running).contains("CALCULATION"));
        assert!(!screen_text(&running).contains("TRANSFER COMPLETE"));
        let done = draw(&aged(Screen::Fleet, 1290), 120, 40);
        assert!(screen_text(&done).contains("TRANSFER COMPLETE"));
    }

    #[test]
    fn the_pipeline_beams_run_from_the_top_row_to_the_bottom_row() {
        let beam = |terminal: &Terminal<TestBackend>, x: u16, y: u16| {
            let cell = cell(terminal, x, y);
            matches!(cell.symbol(), "┃" | "│")
                && matches!(cell.fg, Color::Rgb(r, g, b) if r > 220 && g > 240 && b > 150)
        };
        for (width, height) in [(80, 24), (160, 50), (200, 60)] {
            let terminal = draw(&aged(Screen::Pipeline, 520), width, height);
            let bottom = height - 2;
            let full: Vec<u16> = (0..width)
                .filter(|x| beam(&terminal, *x, 0) && beam(&terminal, *x, bottom))
                .collect();
            assert!(
                full.len() >= 3,
                "{width}x{height}: beams touching both ends at {full:?}"
            );
        }
    }

    #[test]
    fn the_pipeline_traces_a_contaminant_then_purges_and_its_text_stays_clean() {
        let calm = draw(&aged(Screen::Pipeline, 520), 160, 50);
        assert!(
            row_text(&calm, 1).contains("CERTIFIED AND SAFE STATUS: NOMINAL"),
            "the ghost got into the text: {}",
            row_text(&calm, 1)
        );
        let text = screen_text(&calm);
        assert!(text.contains("FLOW") && text.contains("V-03"), "{text}");
        let flowing = draw(&aged(Screen::Pipeline, 530), 160, 50);
        assert_ne!(
            screen_text(&calm),
            screen_text(&flowing),
            "the pipes stood still"
        );

        let found = screen_text(&draw(&aged(Screen::Pipeline, 940), 160, 50));
        assert!(found.contains("CONTAMINANT AT IN-"), "{found}");
        let isolated = screen_text(&draw(&aged(Screen::Pipeline, 1160), 160, 50));
        assert!(isolated.contains("GATE V-03  SHUT"), "{isolated}");
        let settled = screen_text(&draw(&aged(Screen::Pipeline, 1310), 160, 50));
        assert!(settled.contains("FLOW RESTORED"), "{settled}");
    }

    #[test]
    fn a_traced_contaminant_closes_on_the_gate_and_stops_there() {
        let to_gate = |age: u64| -> u32 {
            let text = screen_text(&draw(&aged(Screen::Pipeline, age), 160, 50));
            let end = text
                .find(" M TO V-03")
                .expect("the status counts down to the gate");
            let start = text[..end].rfind(' ').map_or(0, |space| space + 1);
            text[start..end].parse().expect("a distance")
        };
        let (early, later, arrived) = (to_gate(1000), to_gate(1080), to_gate(1139));
        assert!(
            early > later && later > arrived,
            "{early}, {later}, {arrived}"
        );
        assert!(arrived <= 1, "it stopped {arrived} short of the gate");
    }

    #[test]
    fn quarantine_scrubs_a_chip_then_says_so_and_moves_on() {
        // The boot runs to 120; each chip's cycle counts from there.
        let at = |t: u64| screen_text(&draw(&aged(Screen::Quarantine, 120 + t), 160, 50));
        let arriving = at(150);
        assert!(arriving.contains("QUARANTINED"), "{arriving}");
        assert!(arriving.contains("SCRUBBING #"), "{arriving}");
        assert!(!arriving.contains("Cleaning complete."), "{arriving}");
        let done = at(800);
        assert!(done.contains("Cleaning complete."), "{done}");
        assert!(done.contains("OK") && done.contains("BACKLOG"), "{done}");
        assert!(
            !done.contains("QUARANTINED"),
            "the clean chip lost its stamp"
        );
        let after = at(1200);
        assert!(after.contains("CLEARED #"), "{after}");
        assert!(!after.contains("Cleaning complete."), "the dialog closed");
        for (width, height) in [(80, 24), (120, 36)] {
            let small = screen_text(&draw(&aged(Screen::Quarantine, 120 + 800), width, height));
            assert!(
                small.contains("Cleaning complete."),
                "{width}x{height}: {small}"
            );
        }
    }

    #[test]
    fn netboot_stalls_recovers_then_boots_and_switches_off() {
        // The power-on runs to 90; each image's cycle counts from there.
        let mut app = App::new(Screen::Netboot);
        let mut seen: Vec<(u64, String)> = Vec::new();
        for age in 0..=90 + 1500 {
            if age % 10 == 0 {
                seen.push((age, screen_text(&draw(&app, 160, 50))));
            }
            app.advance();
        }
        let first = |needle: &str| {
            seen.iter()
                .find(|(_, text)| text.contains(needle))
                .map(|(age, _)| *age)
                .unwrap_or_else(|| panic!("never showed {needle}"))
        };
        let loading = first("loading content");
        let issue = first("issue with loading content");
        let refetch = first("NETCOR: RE-REQUESTING");
        let done = first("DONE");
        let verified = first("VERIFYING CHECKSUM ............ OK");
        let kernel = first("STARTING KERNEL");
        assert!(
            loading < issue && issue < refetch && refetch < done,
            "{loading} {issue} {refetch} {done}"
        );
        assert!(
            done < verified && verified < kernel,
            "{done} {verified} {kernel}"
        );
        let stalled = &seen.iter().find(|(age, _)| *age == issue).expect("seen").1;
        assert!(stalled.contains("TIMEOUT ON BLOCK"), "{stalled}");
        // After the kernel starts, the log switches off and waits.
        let (_, last) = seen.last().expect("frames");
        assert!(!last.contains("STARTING KERNEL"), "{last}");
        assert!(last.contains("kernel running"), "{last}");
    }

    #[test]
    fn the_ledger_copies_flags_a_bad_copy_then_seals_the_page() {
        // The tablet wakes by 120; each page takes 1800 ticks from there.
        let mut app = App::new(Screen::Ledger);
        let mut seen: Vec<(u64, String)> = Vec::new();
        for age in 0..=120 + 1800 + 20 {
            if age % 10 == 0 {
                seen.push((age, screen_text(&draw(&app, 160, 50))));
            }
            app.advance();
        }
        let first = |needle: &str| {
            seen.iter()
                .find(|(_, text)| text.contains(needle))
                .map(|(age, _)| *age)
                .unwrap_or_else(|| panic!("never showed {needle}"))
        };
        let flagged = first("≠");
        let sealed = first("PAGE 07 SEALED");
        assert!(flagged < sealed, "{flagged} {sealed}");
        let at_seal = &seen
            .iter()
            .find(|(age, _)| *age == sealed + 20)
            .expect("seen")
            .1;
        assert!(
            at_seal.contains("S E A L E D"),
            "the tile turns over: {at_seal}"
        );
        assert!(
            !at_seal.contains("≠"),
            "the bad copy was sent again: {at_seal}"
        );
        // A copy in the ledger carries the clock its reading went in at.
        let mid = &seen
            .iter()
            .find(|(age, _)| *age == 120 + 600)
            .expect("seen")
            .1;
        let copies = mid
            .lines()
            .filter(|line| line.matches(':').count() >= 2)
            .count();
        assert!(copies > 5, "copies sit beside the log: {mid}");
        // The next page starts clean.
        let (_, last) = seen.last().expect("frames");
        assert!(!last.contains("SEALED"), "{last}");
        assert!(last.contains("L E D G E R"), "{last}");
    }

    #[test]
    fn stages_climb_to_the_summit_skipping_two_then_the_next_stage_starts() {
        // The display wakes by 100; each stage takes 1500 ticks from there.
        let at = |t: u64| screen_text(&draw(&aged(Screen::Stages, 100 + t), 160, 50));
        let climbing = at(400);
        assert!(climbing.contains("STAGE 03 IN PROGRESS"), "{climbing}");
        assert!(climbing.contains("STAGE 02 COMPLETE"), "{climbing}");
        // At the summit every channel but the two bypassed has its step, so
        // its code shows twice: in the list and over its bar.
        let summit = at(1250);
        let stepped = (1..=10)
            .filter(|ch: &u8| {
                let code = format!("LV{ch:02}.{}", char::from(b'A' + ch - 1));
                summit.matches(&code).count() == 2
            })
            .count();
        assert_eq!(stepped, 8, "{summit}");
        assert!(summit.contains("STAGE 03 COMPLETE"), "{summit}");
        let next = at(1500 + 60);
        assert!(next.contains("STAGE 04 IN PROGRESS"), "{next}");
        assert!(!next.contains("STAGE 01"), "the oldest pill left: {next}");
    }

    #[test]
    fn hydraulics_takes_four_signatures_then_pumps_then_they_lapse() {
        // The console wakes by 120; each cycle takes 1800 ticks from there.
        let at = |t: u64| screen_text(&draw(&aged(Screen::Hydraulics, 120 + t), 160, 50));
        let signing = at(150);
        assert!(signing.contains("PROTOCOL 21A  2 OF 4"), "{signing}");
        assert!(signing.contains("AWAITING"), "{signing}");
        let open = at(700);
        assert!(open.contains("PROTOCOL 21A  OPEN"), "{open}");
        assert!(!open.contains("AWAITING"), "{open}");
        // The readouts move while the pumps run.
        let readings = |text: &str| -> Vec<String> {
            text.split('◁')
                .skip(1)
                .filter_map(|rest| rest.split_whitespace().next())
                .map(str::to_string)
                .collect()
        };
        assert_ne!(readings(&at(500)), readings(&at(900)), "the levels moved");
        let lapsed = at(1700);
        assert!(lapsed.contains("PROTOCOL 21A  LAPSED"), "{lapsed}");
        assert!(lapsed.contains("LAPSED"), "{lapsed}");
    }

    #[test]
    fn the_vault_finds_the_key_presses_f5_then_moves_on() {
        // Each directory takes 1500 ticks, from launch.
        let at = |t: u64| screen_text(&draw(&aged(Screen::Vault, t), 160, 50));
        let slot = |text: &str| -> String {
            let rest = text.split("SEEK ▕").nth(1).expect("the slot shows");
            rest.chars().take(11).collect()
        };
        let searching = at(300);
        assert!(searching.contains("/KDX/40517"), "{searching}");
        let partial = slot(&searching);
        assert!(partial.contains('·'), "still missing characters: {partial}");
        let key = slot(&at(900));
        assert!(!key.contains('·'), "the key is whole: {key}");
        assert!(
            key.starts_with(partial.trim_end_matches('·')),
            "{partial} → {key}"
        );
        // The whole key shows on the wall too, once.
        assert_eq!(at(900).matches(key.as_str()).count(), 2, "{key}");
        // The wall moves while the search runs, and stops once it's found.
        assert_ne!(at(200), at(260));
        assert_eq!(at(1000), at(1100));
        let next = at(1450);
        assert!(next.contains("/KDX/40518"), "{next}");
        assert_ne!(slot(&next), key);
    }

    #[test]
    fn the_kiosk_loads_turns_into_sign_in_and_signs_in() {
        // Each visitor takes 1800 ticks, from launch.
        let at = |t: u64| screen_text(&draw(&aged(Screen::Kiosk, t), 160, 50));
        let loading = at(300);
        assert!(loading.contains("LOADING CONTENT"), "{loading}");
        assert!(loading.contains("VKLINE 63A9-QQRN-7HTX-B4M2"), "{loading}");
        assert!(!loading.contains("ENTER"), "{loading}");
        assert!(at(620).contains("CONTENT LOADED"));
        let sign_in = at(1000);
        assert!(sign_in.contains("TAVIN_7731508"), "{sign_in}");
        assert!(sign_in.contains("ENTER"), "{sign_in}");
        assert!(sign_in.contains("SYSTEM REV"), "{sign_in}");
        assert!(sign_in.contains('●'), "{sign_in}");
        assert!(!sign_in.contains("LOADING"), "{sign_in}");
        assert!(at(1350).contains("SIGNING IN"));
        assert!(at(1600).contains("SIGNED IN"));
        // The next visitor.
        assert!(at(1800 + 300).contains("LOADING CONTENT"));
        assert!(at(1800 + 1000).contains("ODELL_2045519"));
    }

    #[test]
    fn the_store_picks_a_category_confirms_the_account_and_opens_it() {
        // Each customer takes 1800 ticks, from launch.
        let at = |t: u64| screen_text(&draw(&aged(Screen::Store, t), 160, 50));
        let browsing = at(300);
        for text in [
            "STORE ACCESS SCREEN",
            "INTERFACE LOADED",
            "DRUGSTORE",
            "MEDICINE",
        ] {
            assert!(browsing.contains(text), "{text}: {browsing}");
        }
        assert!(browsing.contains("ENTER"), "a tile is selected: {browsing}");
        assert!(!browsing.contains("CONFIRM YOUR ACCOUNT"), "{browsing}");
        let asking = at(700);
        assert!(asking.contains("CONFIRM YOUR ACCOUNT"), "{asking}");
        assert!(asking.contains("RETINA SCAN"), "{asking}");
        assert!(asking.contains("AWAITING CONFIRMATION"), "{asking}");
        // The first customer confirms by retina, the next by DNA.
        assert!(at(1000).contains("SCANNING RETINA"));
        assert!(at(1800 + 1000).contains("SEQUENCING DNA"));
        let opened = at(1500);
        assert!(opened.contains("ACCESS GRANTED: "), "{opened}");
        assert!(opened.contains("OPEN"), "{opened}");
        assert!(!opened.contains("CONFIRM YOUR ACCOUNT"), "{opened}");
    }

    #[test]
    fn every_scene_draws_at_any_size() {
        let ages = [0, 5, 40, 160, 600, 1000, 1290, 3170];
        for screen in Screen::ALL {
            for app in ages.iter().map(|age| aged(screen, *age)) {
                for width in [1, 2, 5, 9, 13, 20, 33, 47, 61, 75, 99] {
                    for height in [1, 2, 3, 5, 8, 11, 14, 17, 23, 31] {
                        draw(&app, width, height);
                    }
                }
            }
        }
    }

    #[test]
    fn the_update_prompt_shows_both_versions_over_the_scene() {
        for (width, height) in [(80, 24), (160, 50)] {
            let mut app = App::new(Screen::Skull);
            app.offer_update("df4f736".into(), "6159bba".into());
            let terminal = draw(&app, width, height);
            let text = screen_text(&terminal);
            assert!(text.contains("A new version of fluff is ready."), "{text}");
            assert!(text.contains("df4f736  ━━▶  6159bba"), "{text}");
            assert!(text.contains("enter update and restart"), "{text}");
            assert!(red_cells(&terminal) > 40, "the scene still shows around it");
        }
        let mut app = App::new(Screen::Fleet);
        app.offer_update("df4f736".into(), "6159bba".into());
        let tiny = screen_text(&draw(&app, 40, 10));
        assert!(tiny.contains("6159bba is ready"), "{tiny}");
        for (width, height) in [(1, 1), (3, 2), (12, 4)] {
            draw(&app, width, height);
        }
    }

    #[test]
    #[ignore = "writes frames for tools/look.py"]
    fn look_frames() {
        let dir = std::env::var("FLUFF_LOOK").unwrap_or_else(|_| "/tmp/fluff-look".to_string());
        std::fs::create_dir_all(&dir).expect("look dir");
        // FLUFF_LOOK_TICKS=0,240,480 picks the frames. FLUFF_LOOK_SIZE=110x32 sets
        // their size (default 160x50) and hides the hint row.
        let size = std::env::var("FLUFF_LOOK_SIZE").ok().and_then(|size| {
            let (width, height) = size.split_once('x')?;
            Some((width.trim().parse().ok()?, height.trim().parse().ok()?))
        });
        let (width, height) = size.unwrap_or((160, 50));
        let picked: Vec<(String, u64, u16, u16)> = std::env::var("FLUFF_LOOK_TICKS")
            .map(|ticks| {
                ticks
                    .split(',')
                    .filter_map(|tick| tick.trim().parse().ok())
                    .map(|tick| (format!("wide-{tick:05}"), tick, width, height))
                    .collect()
            })
            .unwrap_or_default();
        let frames = if picked.is_empty() {
            vec![
                ("wide-0".to_string(), 0, 160, 50),
                ("wide-240".to_string(), 240, 160, 50),
                ("wide-480".to_string(), 480, 160, 50),
                ("wide-720".to_string(), 720, 160, 50),
                ("term-0".to_string(), 0, 80, 24),
            ]
        } else {
            picked
        };
        // FLUFF_LOOK_SCREEN=fleet picks the scene (default skull).
        let screen = std::env::var("FLUFF_LOOK_SCREEN")
            .ok()
            .and_then(|name| Screen::parse(&name))
            .unwrap_or(Screen::Skull);
        for (name, tick, width, height) in frames {
            let mut app = App::new(screen);
            if size.is_some() {
                assert!(app.apply(Action::ToggleHint));
            }
            for _ in 0..tick {
                app.advance();
            }
            let terminal = draw(&app, width, height);
            let path = format!("{dir}/{name}.json");
            std::fs::write(&path, dump(terminal.backend().buffer())).expect("write frame");
        }
    }

    fn dump(buf: &ratatui::buffer::Buffer) -> String {
        let area = buf.area();
        let mut out = format!(
            "{{\"width\":{},\"height\":{},\"cells\":[",
            area.width, area.height
        );
        let mut first = true;
        for y in 0..area.height {
            for x in 0..area.width {
                let cell = buf.cell((x, y)).expect("cell");
                if cell.symbol() == " " && cell.fg == Color::Reset && cell.bg == Color::Reset {
                    continue;
                }
                if !first {
                    out.push(',');
                }
                first = false;
                out.push_str(&format!(
                    "{{\"x\":{x},\"y\":{y},\"s\":{},\"fg\":{},\"bg\":{}}}",
                    json_str(cell.symbol()),
                    json_color(cell.fg),
                    json_color(cell.bg),
                ));
            }
        }
        out.push_str("]}");
        out
    }

    fn json_str(text: &str) -> String {
        let mut out = String::from("\"");
        for ch in text.chars() {
            match ch {
                '\\' => out.push_str("\\\\"),
                '"' => out.push_str("\\\""),
                other => out.push(other),
            }
        }
        out.push('"');
        out
    }

    fn json_color(color: Color) -> String {
        match color {
            Color::Rgb(r, g, b) => format!("[{r},{g},{b}]"),
            _ => "null".to_string(),
        }
    }
}
