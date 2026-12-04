mod fleet;
mod hydraulics;
mod kiosk;
mod kit;
mod ledger;
mod market;
mod netboot;
mod pipeline;
mod quarantine;
mod skull;
mod stages;
mod store;
mod vault;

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
    Ledger,
    Stages,
    Hydraulics,
    Vault,
    Kiosk,
    Store,
}

impl Screen {
    pub const ALL: [Screen; 12] = [
        Screen::Skull,
        Screen::Fleet,
        Screen::Market,
        Screen::Pipeline,
        Screen::Quarantine,
        Screen::Netboot,
        Screen::Ledger,
        Screen::Stages,
        Screen::Hydraulics,
        Screen::Vault,
        Screen::Kiosk,
        Screen::Store,
    ];

    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "skull" => Some(Self::Skull),
            "fleet" => Some(Self::Fleet),
            "market" => Some(Self::Market),
            "pipeline" => Some(Self::Pipeline),
            "quarantine" => Some(Self::Quarantine),
            "netboot" => Some(Self::Netboot),
            "ledger" => Some(Self::Ledger),
            "stages" => Some(Self::Stages),
            "hydraulics" => Some(Self::Hydraulics),
            "vault" => Some(Self::Vault),
            "kiosk" => Some(Self::Kiosk),
            "store" => Some(Self::Store),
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
            Self::Ledger => "ledger",
            Self::Stages => "stages",
            Self::Hydraulics => "hydraulics",
            Self::Vault => "vault",
            Self::Kiosk => "kiosk",
            Self::Store => "store",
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
            Self::Ledger => ledger::paint(buf, area, age),
            Self::Stages => stages::paint(buf, area, age),
            Self::Hydraulics => hydraulics::paint(buf, area, age),
            Self::Vault => vault::paint(buf, area, age),
            Self::Kiosk => kiosk::paint(buf, area, age),
            Self::Store => store::paint(buf, area, age),
        }
    }
}
