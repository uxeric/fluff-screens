mod fleet;
mod kit;
mod market;
mod netboot;
mod pipeline;
mod quarantine;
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
    Quarantine,
    Netboot,
}

impl Screen {
    pub const ALL: [Screen; 6] = [
        Screen::Skull,
        Screen::Fleet,
        Screen::Market,
        Screen::Pipeline,
        Screen::Quarantine,
        Screen::Netboot,
    ];

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "skull" => Some(Self::Skull),
            "fleet" => Some(Self::Fleet),
            "market" => Some(Self::Market),
            "pipeline" => Some(Self::Pipeline),
            "quarantine" => Some(Self::Quarantine),
            "netboot" => Some(Self::Netboot),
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
            Self::Quarantine => "quarantine",
            Self::Netboot => "netboot",
        }
    }

    /// Fit for an office: everything but the skull and anything as dark. These
    /// are the ones the shuffle plays unless it's asked for all of them.
    #[must_use]
    pub fn corporate(self) -> bool {
        !matches!(self, Self::Skull)
    }

    /// The scenes in play: the corporate ones, or with `all` every one.
    #[must_use]
    pub fn lineup(all: bool) -> Vec<Self> {
        Self::ALL
            .into_iter()
            .filter(|screen| all || screen.corporate())
            .collect()
    }

    /// `tick` counts from launch; `age` from when this scene came up.
    pub(crate) fn paint(self, buf: &mut Buffer, area: Rect, tick: u64, age: u64) {
        match self {
            Self::Skull => skull::paint(buf, area, tick),
            Self::Fleet => fleet::paint(buf, area, age),
            Self::Market => market::paint(buf, area, age),
            Self::Pipeline => pipeline::paint(buf, area, age),
            Self::Quarantine => quarantine::paint(buf, area, age),
            Self::Netboot => netboot::paint(buf, area, age),
        }
    }
}
