use crate::Screen;
use crate::keys::Action;

/// Which scene is up, and whether its clock is running.
pub struct App {
    screen: Screen,
    tick: u64,
    playing: bool,
    hint: bool,
}

impl App {
    #[must_use]
    pub fn new(screen: Screen) -> Self {
        Self {
            screen,
            tick: 0,
            playing: true,
            hint: true,
        }
    }

    #[must_use]
    pub fn screen(&self) -> Screen {
        self.screen
    }

    #[must_use]
    pub fn tick(&self) -> u64 {
        self.tick
    }

    #[must_use]
    pub fn playing(&self) -> bool {
        self.playing
    }

    #[must_use]
    pub fn hint(&self) -> bool {
        self.hint
    }

    /// One frame. A paused scene stays on the frame it paused on.
    pub fn advance(&mut self) {
        if self.playing {
            self.tick = self.tick.wrapping_add(1);
        }
    }

    /// Returns whether the event loop should keep running.
    #[must_use]
    pub fn apply(&mut self, action: Action) -> bool {
        match action {
            Action::Quit => false,
            Action::TogglePause => {
                self.playing = !self.playing;
                true
            }
            Action::Next => {
                self.screen = self.screen.next();
                true
            }
            Action::Prev => {
                self.screen = self.screen.prev();
                true
            }
            Action::ToggleHint => {
                self.hint = !self.hint;
                true
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pause_stops_the_clock_and_quit_stops_the_loop() {
        let mut app = App::new(Screen::Skull);
        assert!(app.playing());
        app.advance();
        assert_eq!(app.tick(), 1);
        assert!(app.apply(Action::TogglePause));
        assert!(!app.playing());
        app.advance();
        assert_eq!(app.tick(), 1);
        assert!(app.apply(Action::TogglePause));
        app.advance();
        assert_eq!(app.tick(), 2);
        assert!(!app.apply(Action::Quit));
    }

    #[test]
    fn next_and_prev_wrap_the_screen_list() {
        let mut app = App::new(Screen::ALL[0]);
        assert!(app.apply(Action::Prev));
        assert_eq!(
            app.screen(),
            *Screen::ALL.last().expect("at least one screen")
        );
        assert!(app.apply(Action::Next));
        assert_eq!(app.screen(), Screen::ALL[0]);
        assert!(app.hint());
        assert!(app.apply(Action::ToggleHint));
        assert!(!app.hint());
    }
}
