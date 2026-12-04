use crate::Screen;
use crate::keys::Action;

/// The loop advances about sixty ticks a second.
pub const TICKS_PER_SECOND: u64 = 60;
/// How long a scene plays before shuffle moves on.
pub const SHUFFLE_SECONDS: u64 = 45;

/// Which scene is up, and whether its clock is running.
pub struct App {
    screen: Screen,
    tick: u64,
    /// Ticks since the current scene came up, so a scene can play its entrance.
    age: u64,
    playing: bool,
    hint: bool,
    shuffle: Option<Shuffle>,
    /// The scenes the shuffle and the arrow keys move through, in order.
    lineup: Vec<Screen>,
    /// `(installed, available)` while the update prompt is up.
    update: Option<(String, String)>,
    /// Set when the viewer accepts the update; the loop ends so it can run.
    restart_for_update: bool,
}

/// Plays the scenes in random order, a new one every `SHUFFLE_SECONDS`.
struct Shuffle {
    state: u64,
    /// The tick the current scene came up on.
    since: u64,
}

impl Shuffle {
    /// xorshift64*: plenty for picking a scene, and no dependency.
    fn next(&mut self) -> u64 {
        self.state ^= self.state >> 12;
        self.state ^= self.state << 25;
        self.state ^= self.state >> 27;
        self.state.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    /// A scene from `lineup` other than `current`, when there is another.
    fn pick(&mut self, lineup: &[Screen], current: Option<Screen>) -> Screen {
        let others: Vec<Screen> = lineup
            .iter()
            .copied()
            .filter(|screen| Some(*screen) != current)
            .collect();
        if others.is_empty() {
            return current
                .or(lineup.first().copied())
                .unwrap_or(Screen::ALL[0]);
        }
        let index = usize::try_from(self.next() % others.len() as u64).unwrap_or(0);
        others[index]
    }
}

impl App {
    /// One scene, held until the viewer moves on.
    #[must_use]
    pub fn new(screen: Screen) -> Self {
        Self {
            screen,
            tick: 0,
            age: 0,
            playing: true,
            hint: true,
            shuffle: None,
            lineup: Screen::lineup(true),
            update: None,
            restart_for_update: false,
        }
    }

    /// A random scene, then another every `SHUFFLE_SECONDS`. `seed` picks the order.
    #[must_use]
    pub fn shuffled(seed: u64) -> Self {
        // xorshift never leaves zero, so a zero seed gets a fixed odd one.
        let mut shuffle = Shuffle {
            state: seed | 1,
            since: 0,
        };
        let screen = shuffle.pick(&Screen::ALL, None);
        Self {
            shuffle: Some(shuffle),
            ..Self::new(screen)
        }
    }

    /// Only the corporate scenes from here on, for the shuffle and the arrow
    /// keys. A darker scene the shuffle picked gives way to one of them; one
    /// asked for by name stays up until the viewer moves on.
    #[must_use]
    pub fn corporate_only(mut self) -> Self {
        self.lineup = Screen::lineup(false);
        if let Some(shuffle) = &mut self.shuffle
            && !self.screen.corporate()
        {
            self.screen = shuffle.pick(&self.lineup, None);
            self.age = 0;
        }
        self
    }

    /// The scenes this session moves through.
    #[must_use]
    pub fn lineup(&self) -> &[Screen] {
        &self.lineup
    }

    #[must_use]
    pub fn screen(&self) -> Screen {
        self.screen
    }

    #[must_use]
    pub fn tick(&self) -> u64 {
        self.tick
    }

    /// Ticks since the current scene came up. Pause holds it too.
    #[must_use]
    pub fn age(&self) -> u64 {
        self.age
    }

    #[must_use]
    pub fn playing(&self) -> bool {
        self.playing
    }

    #[must_use]
    pub fn hint(&self) -> bool {
        self.hint
    }

    #[must_use]
    pub fn shuffling(&self) -> bool {
        self.shuffle.is_some()
    }

    /// Puts up the update prompt: `installed` is running, `available` is on GitHub.
    pub fn offer_update(&mut self, installed: String, available: String) {
        self.update = Some((installed, available));
    }

    #[must_use]
    pub fn update(&self) -> Option<(&str, &str)> {
        self.update
            .as_ref()
            .map(|(installed, available)| (installed.as_str(), available.as_str()))
    }

    /// The viewer took the update: install it and restart once the terminal is back.
    #[must_use]
    pub fn wants_update(&self) -> bool {
        self.restart_for_update
    }

    /// One frame. A paused scene stays on the frame it paused on, and shuffle waits with it.
    pub fn advance(&mut self) {
        if !self.playing {
            return;
        }
        self.tick = self.tick.wrapping_add(1);
        self.age = self.age.wrapping_add(1);
        let tick = self.tick;
        if let Some(shuffle) = &mut self.shuffle
            && tick.wrapping_sub(shuffle.since) >= SHUFFLE_SECONDS * TICKS_PER_SECOND
        {
            shuffle.since = tick;
            let next = shuffle.pick(&self.lineup, Some(self.screen));
            if next != self.screen {
                self.screen = next;
                self.age = 0;
            }
        }
    }

    /// Returns whether the event loop should keep running.
    #[must_use]
    pub fn apply(&mut self, action: Action) -> bool {
        match action {
            Action::Quit => false,
            Action::Back if self.update.is_some() => {
                self.update = None;
                true
            }
            Action::Back => false,
            Action::Confirm if self.update.is_some() => {
                self.restart_for_update = true;
                false
            }
            Action::Confirm => true,
            Action::TogglePause => {
                self.playing = !self.playing;
                true
            }
            Action::Next => {
                self.step(1);
                true
            }
            Action::Prev => {
                self.step(-1);
                true
            }
            Action::ToggleHint => {
                self.hint = !self.hint;
                true
            }
        }
    }

    /// The scene `by` places along the lineup, wrapping at the ends.
    fn step(&mut self, by: isize) {
        let len = self.lineup.len() as isize;
        if len == 0 {
            return;
        }
        let at = self
            .lineup
            .iter()
            .position(|screen| *screen == self.screen)
            .map_or(if by > 0 { 0 } else { len - 1 }, |at| {
                (at as isize + by).rem_euclid(len)
            });
        self.screen = self.lineup[at as usize];
        self.restart_shuffle();
    }

    /// A scene picked by hand starts from its entrance and gets its full turn
    /// before shuffle moves on.
    fn restart_shuffle(&mut self) {
        self.age = 0;
        if let Some(shuffle) = &mut self.shuffle {
            shuffle.since = self.tick;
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

    #[test]
    fn shuffle_moves_on_after_its_turn_and_a_named_scene_stays() {
        let turn = SHUFFLE_SECONDS * TICKS_PER_SECOND;
        let mut shuffled = App::shuffled(7);
        assert!(shuffled.shuffling());
        let mut pinned = App::new(Screen::Skull);
        assert!(!pinned.shuffling());
        let mut changes = 0;
        let mut last = shuffled.screen();
        for _ in 0..turn * 3 {
            shuffled.advance();
            pinned.advance();
            if shuffled.screen() != last {
                changes += 1;
                last = shuffled.screen();
            }
        }
        assert_eq!(pinned.screen(), Screen::Skull);
        if Screen::ALL.len() > 1 {
            assert_eq!(changes, 3, "a new scene every {turn} ticks");
        } else {
            assert_eq!(changes, 0, "one scene has nowhere to go");
        }
    }

    #[test]
    fn a_new_scene_starts_its_own_clock() {
        let mut app = App::new(Screen::ALL[0]);
        for _ in 0..90 {
            app.advance();
        }
        assert_eq!((app.tick(), app.age()), (90, 90));
        assert!(app.apply(Action::Next));
        assert_eq!((app.tick(), app.age()), (90, 0));
        app.advance();
        assert_eq!(app.age(), 1);

        let turn = SHUFFLE_SECONDS * TICKS_PER_SECOND;
        let mut shuffled = App::shuffled(5);
        let first = shuffled.screen();
        for _ in 0..turn {
            shuffled.advance();
        }
        if shuffled.screen() == first {
            assert_eq!(shuffled.age(), turn, "the same scene keeps its clock");
        } else {
            assert_eq!(shuffled.age(), 0, "the shuffle restarts the clock");
        }
    }

    #[test]
    fn the_update_prompt_takes_enter_and_esc_and_the_scene_plays_on() {
        let mut app = App::new(Screen::Skull);
        assert!(
            app.apply(Action::Confirm),
            "enter does nothing without a prompt"
        );
        assert!(!app.wants_update());

        app.offer_update("df4f736".into(), "6159bba".into());
        assert_eq!(app.update(), Some(("df4f736", "6159bba")));
        app.advance();
        assert_eq!(app.tick(), 1, "the scene keeps playing under the prompt");
        assert!(app.apply(Action::Back), "esc closes the prompt");
        assert_eq!(app.update(), None);
        assert!(!app.apply(Action::Back), "with no prompt, esc quits");

        let mut app = App::new(Screen::Skull);
        app.offer_update("df4f736".into(), "6159bba".into());
        assert!(
            !app.apply(Action::Confirm),
            "enter ends the loop to install"
        );
        assert!(app.wants_update());
    }

    #[test]
    fn corporate_only_keeps_the_skull_out_of_the_shuffle_and_the_arrows() {
        let turn = SHUFFLE_SECONDS * TICKS_PER_SECOND;
        for seed in 0..8 {
            let mut app = App::shuffled(seed).corporate_only();
            let mut seen = vec![app.screen()];
            for _ in 0..turn * 6 {
                app.advance();
                seen.push(app.screen());
            }
            for _ in 0..Screen::ALL.len() * 2 {
                assert!(app.apply(Action::Next));
                seen.push(app.screen());
                assert!(app.apply(Action::Prev));
                assert!(app.apply(Action::Prev));
                seen.push(app.screen());
            }
            assert!(seen.iter().all(|screen| screen.corporate()), "{seen:?}");
        }
        let mut held = App::new(Screen::Skull).corporate_only();
        assert_eq!(held.screen(), Screen::Skull, "asked for by name, it plays");
        assert!(held.apply(Action::Next));
        assert!(held.screen().corporate());
        assert!(held.apply(Action::Next));
        assert!(
            held.screen().corporate(),
            "and the arrows don't bring it back"
        );
        assert!(
            !App::new(Screen::Skull)
                .lineup()
                .iter()
                .all(|s| s.corporate())
        );
    }

    #[test]
    fn shuffle_waits_while_paused() {
        let turn = SHUFFLE_SECONDS * TICKS_PER_SECOND;
        let mut app = App::shuffled(3);
        assert!(app.apply(Action::TogglePause));
        for _ in 0..turn * 2 {
            app.advance();
        }
        assert_eq!(app.tick(), 0);
    }
}
