mod fleet;
mod skull;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

/// Scenes the `fluff` binary can open. A bare `fluff` shuffles through all of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Skull,
    Fleet,
}

impl Screen {
    pub const ALL: [Screen; 2] = [Screen::Skull, Screen::Fleet];

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "skull" => Some(Self::Skull),
            "fleet" => Some(Self::Fleet),
            _ => None,
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Skull => "skull",
            Self::Fleet => "fleet",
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
        }
    }

    /// `tick` counts from launch; `age` from when this scene came up.
    pub(crate) fn paint(self, buf: &mut Buffer, area: Rect, tick: u64, age: u64) {
        match self {
            Self::Skull => skull::paint(buf, area, tick),
            Self::Fleet => fleet::paint(buf, area, age),
        }
    }
}
