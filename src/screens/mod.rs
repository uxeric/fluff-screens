mod fleet;
mod kit;
mod market;
mod skull;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

/// Scenes the `fluff` binary can open. A bare `fluff` shuffles through all of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Skull,
    Fleet,
    Market,
}

impl Screen {
    pub const ALL: [Screen; 3] = [Screen::Skull, Screen::Fleet, Screen::Market];

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "skull" => Some(Self::Skull),
            "fleet" => Some(Self::Fleet),
            "market" => Some(Self::Market),
            _ => None,
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Skull => "skull",
            Self::Fleet => "fleet",
            Self::Market => "market",
        }
    }

    #[must_use]
    pub fn next(self) -> Self {
        Self::ALL[(self.index() + 1) % Self::ALL.len()]
    }

    #[must_use]
    pub fn prev(self) -> Self {
        let index = self.index();
        let previous = if index == 0 {
            Self::ALL.len() - 1
        } else {
            index - 1
        };
        Self::ALL[previous]
    }

    fn index(self) -> usize {
        match self {
            Self::Skull => 0,
            Self::Fleet => 1,
            Self::Market => 2,
        }
    }

    /// `tick` counts from launch; `age` from when this scene came up.
    pub(crate) fn paint(self, buf: &mut Buffer, area: Rect, tick: u64, age: u64) {
        match self {
            Self::Skull => skull::paint(buf, area, tick),
            Self::Fleet => fleet::paint(buf, area, age),
            Self::Market => market::paint(buf, area, age),
        }
    }
}
