mod fleet;
mod kit;
mod market;
mod pipeline;
mod skull;

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;

/// Scenes the `fluff` binary can open. A bare `fluff` shuffles through all of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    Skull,
    Fleet,
    Market,
    Pipeline,
}

impl Screen {
    pub const ALL: [Screen; 4] = [
        Screen::Skull,
        Screen::Fleet,
        Screen::Market,
        Screen::Pipeline,
    ];

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "skull" => Some(Self::Skull),
            "fleet" => Some(Self::Fleet),
            "market" => Some(Self::Market),
            "pipeline" => Some(Self::Pipeline),
            _ => None,
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Skull => "skull",
            Self::Fleet => "fleet",
            Self::Market => "market",
            Self::Pipeline => "pipeline",
        }
    }

    /// Fit for an office: everything but the skull and anything as dark.
    #[must_use]
    pub fn corporate(self) -> bool {
        !matches!(self, Self::Skull)
    }

    /// The scenes in play: all of them, or only the corporate ones.
    #[must_use]
    pub fn lineup(corporate: bool) -> Vec<Self> {
        Self::ALL
            .into_iter()
            .filter(|screen| !corporate || screen.corporate())
            .collect()
    }

    /// `tick` counts from launch; `age` from when this scene came up.
    pub(crate) fn paint(self, buf: &mut Buffer, area: Rect, tick: u64, age: u64) {
        match self {
            Self::Skull => skull::paint(buf, area, tick),
            Self::Fleet => fleet::paint(buf, area, age),
            Self::Market => market::paint(buf, area, age),
            Self::Pipeline => pipeline::paint(buf, area, age),
        }
    }
}
