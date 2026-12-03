use crate::Screen;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// Every scene in random order, a new one every 45 seconds.
    Shuffle,
    /// One scene, held.
    Launch(Screen),
    List,
    Help,
    Version,
    /// Download and install the latest version.
    Update,
}

pub const HELP: &str = "\
fluff: full-screen terminal scenes

Usage:
  fluff              play the scenes in random order, a new one every 45 seconds
  fluff <scene>      play one scene and stay on it
  fluff --list       list the scenes
  fluff --help       show this help
  fluff --version    show the installed version
  fluff --update     download and install the latest version

Keys:
  q, esc, ctrl-c     quit
  space              pause and resume
  left, right, h, l  previous and next scene
  tab, shift-tab     next and previous scene
  ?                  hide or show the hint line

A scene you pick with the arrow keys plays its full 45 seconds before the
shuffle moves on. Paused, fluff uses no CPU and the shuffle waits.

When there's a newer version on GitHub, fluff offers it as it starts:
enter updates and restarts, esc closes the offer.

Environment:
  FLUFF_LEGACY_KEYS=1        skip the kitty keyboard protocol
  FLUFF_NO_UPDATE_CHECK=1    don't check GitHub for a newer version
";

/// `args` is the process arguments without argv0.
pub fn parse(args: &[String]) -> Result<Command, String> {
    match args {
        [] => Ok(Command::Shuffle),
        [flag] if flag == "--help" || flag == "-h" => Ok(Command::Help),
        [flag] if flag == "--version" || flag == "-V" => Ok(Command::Version),
        [flag] if flag == "--list" || flag == "-l" => Ok(Command::List),
        [flag] if flag == "--update" => Ok(Command::Update),
        [name] if !name.starts_with('-') => Screen::parse(name)
            .map(Command::Launch)
            .ok_or_else(|| format!("unknown scene `{name}` (fluff --list shows them)")),
        [other] => Err(format!("unknown option `{other}` (try fluff --help)")),
        _ => Err("fluff takes one scene name at most (try fluff --help)".to_string()),
    }
}

#[must_use]
pub fn list() -> String {
    let mut out = String::new();
    for screen in Screen::ALL {
        out.push_str(screen.name());
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| (*part).to_string()).collect()
    }

    #[test]
    fn no_args_shuffles_and_the_list_names_every_scene() {
        assert_eq!(parse(&args(&[])).unwrap(), Command::Shuffle);
        assert_eq!(list().lines().count(), Screen::ALL.len());
        assert!(list().lines().any(|line| line == "skull"));
    }

    #[test]
    fn a_named_screen_and_the_usage_errors() {
        assert_eq!(
            parse(&args(&["skull"])).unwrap(),
            Command::Launch(Screen::Skull)
        );
        assert_eq!(parse(&args(&["--list"])).unwrap(), Command::List);
        assert_eq!(parse(&args(&["--help"])).unwrap(), Command::Help);
        assert_eq!(parse(&args(&["-V"])).unwrap(), Command::Version);
        assert!(
            parse(&args(&["nope"]))
                .unwrap_err()
                .contains("unknown scene")
        );
        assert!(
            parse(&args(&["--nope"]))
                .unwrap_err()
                .contains("unknown option")
        );
        assert!(parse(&args(&["skull", "extra"])).is_err());
    }
}
