use crate::Screen;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Launch(Screen),
    List,
    Help,
    Version,
}

pub const HELP: &str = "\
fluff — full-screen terminal scenes

Usage:
  fluff [screen]     open a scene (default: the first one)
  fluff --list       list scenes
  fluff --help
  fluff --version

Keys:
  q, esc, ctrl-c     quit
  space              pause and resume
  left, right, h, l  previous and next scene
  tab, shift-tab     next and previous scene
  ?                  hide or show the hint line

The first scene is skull. While it plays, the loop polls at 16 ms.
Space pauses it and the loop blocks, so a paused screen uses no CPU.

Environment:
  FLUFF_LEGACY_KEYS=1    skip the kitty keyboard protocol
";

/// `args` is the process arguments without argv0.
pub fn parse(args: &[String]) -> Result<Command, String> {
    match args {
        [] => Ok(Command::Launch(Screen::ALL[0])),
        [flag] if flag == "--help" || flag == "-h" => Ok(Command::Help),
        [flag] if flag == "--version" || flag == "-V" => Ok(Command::Version),
        [flag] if flag == "--list" => Ok(Command::List),
        [name] if !name.starts_with('-') => Screen::parse(name)
            .map(Command::Launch)
            .ok_or_else(|| format!("unknown screen `{name}`")),
        [other] => Err(format!("unknown argument `{other}`")),
        _ => Err("too many arguments".to_string()),
    }
}

#[must_use]
pub fn list() -> String {
    let mut out = String::new();
    for (index, screen) in Screen::ALL.iter().enumerate() {
        out.push_str(screen.name());
        if index == 0 {
            out.push_str("    first");
        }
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
    fn no_args_opens_the_first_screen() {
        assert_eq!(parse(&args(&[])).unwrap(), Command::Launch(Screen::ALL[0]));
        assert_eq!(Screen::ALL[0], Screen::Skull);
        assert!(list().starts_with("skull    first\n"));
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
                .contains("unknown screen")
        );
        assert!(
            parse(&args(&["--nope"]))
                .unwrap_err()
                .contains("unknown argument")
        );
        assert!(parse(&args(&["skull", "extra"])).is_err());
    }
}
