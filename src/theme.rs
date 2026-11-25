use std::cell::Cell;
use std::path::PathBuf;

use ratatui::style::Color;

/// Hint-line colours. Scene art does not read this: a skull stays the colour it was drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub text: Color,
    pub ghost: Color,
}

pub const BUILTIN: Palette = Palette {
    text: Color::Rgb(0xE6, 0xDC, 0xD8),
    ghost: Color::Rgb(0x8A, 0x74, 0x74),
};

thread_local! {
    static CURRENT: Cell<Palette> = const { Cell::new(BUILTIN) };
}

#[must_use]
pub fn pal() -> Palette {
    CURRENT.with(|palette| palette.get())
}

pub fn set(palette: Palette) {
    CURRENT.with(|current| current.set(palette));
}

/// Omarchy writes the live theme to `$HOME/.local/state`, not `$XDG_STATE_HOME`.
#[must_use]
pub fn load_omarchy() -> Palette {
    let Some(home) = std::env::var_os("HOME") else {
        return BUILTIN;
    };
    let path = PathBuf::from(home).join(".local/state/omarchy/current/theme/colors.toml");
    let Ok(text) = std::fs::read_to_string(path) else {
        return BUILTIN;
    };
    from_omarchy(&text).unwrap_or(BUILTIN)
}

/// Reads `#rrggbb` only. Other theme formats are skipped.
pub fn from_omarchy(text: &str) -> Option<Palette> {
    let table: toml::Table = text.parse().ok()?;
    let foreground = hex(table.get("foreground")?)?;
    let ghost = table
        .get("muted")
        .and_then(hex)
        .unwrap_or_else(|| mix(foreground, (0, 0, 0), 0.45));
    Some(Palette {
        text: rgb(foreground),
        ghost: rgb(ghost),
    })
}

fn hex(value: &toml::Value) -> Option<(u8, u8, u8)> {
    let text = value.as_str()?.strip_prefix('#')?;
    if text.len() != 6 {
        return None;
    }
    let byte = |index: usize| u8::from_str_radix(&text[index..index + 2], 16).ok();
    Some((byte(0)?, byte(2)?, byte(4)?))
}

fn mix(from: (u8, u8, u8), to: (u8, u8, u8), t: f32) -> (u8, u8, u8) {
    let channel =
        |left: u8, right: u8| (f32::from(left) + (f32::from(right) - f32::from(left)) * t).round();
    (
        channel(from.0, to.0) as u8,
        channel(from.1, to.1) as u8,
        channel(from.2, to.2) as u8,
    )
}

fn rgb(color: (u8, u8, u8)) -> Color {
    Color::Rgb(color.0, color.1, color.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hint_colours_follow_foreground_and_muted() {
        let palette = from_omarchy(
            "background = \"#101010\"\nforeground = \"#ddeeff\"\nmuted = \"#445566\"\naccent = \"rgba(1, 2, 3, 1)\"\n",
        )
        .expect("palette");
        assert_eq!(palette.text, Color::Rgb(0xDD, 0xEE, 0xFF));
        assert_eq!(palette.ghost, Color::Rgb(0x44, 0x55, 0x66));
    }

    #[test]
    fn a_theme_without_foreground_is_ignored() {
        assert!(from_omarchy("muted = \"#445566\"\n").is_none());
        let palette = from_omarchy("foreground = \"#ffffff\"\n").expect("palette");
        assert_eq!(palette.text, Color::Rgb(0xFF, 0xFF, 0xFF));
        assert_ne!(palette.ghost, palette.text);
    }
}
