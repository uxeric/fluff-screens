use std::io::{self, IsTerminal, stdout};
use std::process::ExitCode;
use std::sync::mpsc::TryRecvError;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::cursor::{Hide, Show};
use ratatui::crossterm::event::{
    self, KeyboardEnhancementFlags, PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
    supports_keyboard_enhancement,
};

use fluff_screens::cli::{self, Command};
use fluff_screens::keys;
use fluff_screens::state::App;
use fluff_screens::theme;
use fluff_screens::ui;
use fluff_screens::update;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let corporate =
        std::env::var_os("FLUFF_CORPORATE").is_some_and(|value| !value.is_empty() && value != "0");
    match cli::parse(&args, corporate) {
        Ok(Command::Help) => {
            println!("{}", cli::HELP);
            ExitCode::SUCCESS
        }
        Ok(Command::Version) => {
            let rev = update::installed_rev()
                .unwrap_or_else(|| "not installed by install.sh".to_string());
            println!("fluff {} ({rev})", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        Ok(Command::Update) => match update::run_installer() {
            Ok(status) => {
                let code = status.code().and_then(|code| u8::try_from(code).ok());
                ExitCode::from(code.unwrap_or(1))
            }
            Err(err) => {
                eprintln!("fluff: could not run the installer ({err})");
                ExitCode::from(1)
            }
        },
        Ok(Command::List { corporate }) => {
            print!("{}", cli::list(corporate));
            ExitCode::SUCCESS
        }
        Ok(Command::Play { scene, corporate }) => {
            if !stdout().is_terminal() {
                eprintln!("fluff: not a terminal");
                return ExitCode::from(1);
            }
            let mut app = match scene {
                Some(screen) => App::new(screen),
                None => App::shuffled(seed()),
            };
            if corporate {
                app = app.corporate_only();
            }
            match launch(&mut app) {
                Ok(()) if app.wants_update() => {
                    // Only returns if the install or the restart failed.
                    let (message, code) = update::install_and_restart(&args);
                    eprintln!("fluff: {message}");
                    ExitCode::from(code)
                }
                Ok(()) => ExitCode::SUCCESS,
                Err(err) => {
                    eprintln!("fluff: {err}");
                    ExitCode::from(1)
                }
            }
        }
        Err(message) => {
            eprintln!("fluff: {message}");
            ExitCode::from(2)
        }
    }
}

/// Different every run: the clock's nanoseconds mixed with the process id.
fn seed() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_nanos() as u64);
    nanos ^ u64::from(std::process::id()).rotate_left(32)
}

fn launch(app: &mut App) -> io::Result<()> {
    theme::set(theme::load_omarchy());
    let mut terminal = Terminal::new(CrosstermBackend::new(stdout()))?;
    let session = Session::enter()?;
    let result = event_loop(&mut terminal, app);
    drop(session);
    result
}

/// Restores the terminal on every exit path, including a panic in the loop.
struct Session {
    raw: bool,
    enhanced: bool,
}

impl Session {
    fn enter() -> io::Result<Self> {
        execute!(stdout(), EnterAlternateScreen, Hide)?;
        if let Err(err) = enable_raw_mode() {
            let _ = execute!(stdout(), Show, LeaveAlternateScreen);
            return Err(err);
        }
        let mut session = Self {
            raw: true,
            enhanced: false,
        };
        // Kitty's protocol reports modifiers the classic encoding collapses. An unanswered query
        // blocks for about two seconds, so this runs only after the alternate screen is up.
        let enhanced = std::env::var_os("FLUFF_LEGACY_KEYS").is_none()
            && supports_keyboard_enhancement().unwrap_or(false);
        if enhanced {
            execute!(
                stdout(),
                PushKeyboardEnhancementFlags(
                    KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES
                        | KeyboardEnhancementFlags::REPORT_EVENT_TYPES
                        | KeyboardEnhancementFlags::REPORT_ALTERNATE_KEYS
                        | KeyboardEnhancementFlags::REPORT_ALL_KEYS_AS_ESCAPE_CODES
                )
            )?;
            session.enhanced = true;
        }
        Ok(session)
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if self.enhanced {
            let _ = execute!(stdout(), PopKeyboardEnhancementFlags);
        }
        if self.raw {
            let _ = disable_raw_mode();
        }
        let _ = execute!(stdout(), Show, LeaveAlternateScreen);
    }
}

fn event_loop(
    terminal: &mut Terminal<CrosstermBackend<io::Stdout>>,
    app: &mut App,
) -> io::Result<()> {
    let mut check = update::spawn_check();
    loop {
        if let Some(receiver) = &check {
            match receiver.try_recv() {
                Ok((installed, available)) => {
                    app.offer_update(installed, available);
                    check = None;
                }
                Err(TryRecvError::Disconnected) => check = None,
                Err(TryRecvError::Empty) => {}
            }
        }
        terminal.draw(|frame| ui::render(frame, app))?;
        // A playing scene polls. Pause blocks on read so a still screen costs no CPU,
        // except for a few looks a second while the update check is still out.
        let event = if app.playing() {
            if !event::poll(Duration::from_millis(16))? {
                app.advance();
                continue;
            }
            event::read()?
        } else if check.is_some() {
            if !event::poll(Duration::from_millis(200))? {
                continue;
            }
            event::read()?
        } else {
            event::read()?
        };
        if let Some(action) = keys::on_event(event)
            && !app.apply(action)
        {
            break;
        }
        if app.playing() {
            app.advance();
        }
    }
    Ok(())
}
