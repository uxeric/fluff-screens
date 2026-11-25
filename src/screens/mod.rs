mod skull;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

/// Scenes the `fluff` binary can open. `ALL[0]` is the one a bare `fluff` launches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Skull,
}

impl Screen {
    pub const ALL: [Screen; 1] = [Screen::Skull];

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "skull" => Some(Self::Skull),
            _ => None,
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Skull => "skull",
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
        }
    }

    pub(crate) fn paint(self, buf: &mut Buffer, area: Rect, tick: u64) {
        match self {
            Self::Skull => skull::paint(buf, area, tick),
        }
    }
}
