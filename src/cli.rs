use crate::Screen;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// One scene held, or with no scene the lineup in random order, a new one
    /// every 45 seconds. The lineup leaves out the skull and its kind unless
    /// `all` is set.
    Play {
        scene: Option<Screen>,
        all: bool,
    },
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
  fluff --all        the same, with the skull in the mix too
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

The shuffle and the arrow keys leave out the skull unless you add --all.
Naming it plays it either way: fluff skull.

A scene you pick with the arrow keys plays its full 45 seconds before the
shuffle moves on. Paused, fluff uses no CPU and the shuffle waits.

When there's a newer version on GitHub, fluff offers it as it starts:
enter updates and restarts, esc closes the offer.

Environment:
  FLUFF_ALL=1                same as --all, every time
  FLUFF_LEGACY_KEYS=1        skip the kitty keyboard protocol
  FLUFF_NO_UPDATE_CHECK=1    don't check GitHub for a newer version
";

/// `args` is the process arguments without argv0. `all` is the default from
/// `FLUFF_ALL`; `--all` turns it on for this run.
pub fn parse(args: &[String], all: bool) -> Result<Command, String> {
    let flagged = args.iter().any(|arg| arg == "--all");
    let rest: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|arg| *arg != "--all")
        .collect();
    let all = all || flagged;
    match rest.as_slice() {
        [] => Ok(Command::Play { scene: None, all }),
        ["--list" | "-l"] => Ok(Command::List),
        [_] if flagged && rest[0].starts_with('-') => {
            Err("--all goes with a scene name, with --list, or on its own".to_string())
        }
        ["--help" | "-h"] => Ok(Command::Help),
        ["--version" | "-V"] => Ok(Command::Version),
        ["--update"] => Ok(Command::Update),
        [name] if !name.starts_with('-') => Screen::parse(name)
            .map(|scene| Command::Play {
                scene: Some(scene),
                all,
            })
            .ok_or_else(|| format!("unknown scene `{name}` (fluff --list shows them)")),
        [other] => Err(format!("unknown option `{other}` (try fluff --help)")),
        _ => Err("fluff takes one scene name at most (try fluff --help)".to_string()),
    }
}

/// Every scene, one a line; the ones the shuffle leaves out without `--all`
/// say so.
#[must_use]
pub fn list() -> String {
    let mut out = String::new();
    for screen in Screen::ALL {
        out.push_str(screen.name());
        if !screen.corporate() {
            out.push_str("  (only with --all, or by name)");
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

    fn names() -> Vec<String> {
        list()
            .lines()
            .filter_map(|line| line.split_whitespace().next())
            .map(str::to_string)
            .collect()
    }

    #[test]
    fn no_args_shuffles_and_the_list_names_every_scene() {
        assert_eq!(
            parse(&args(&[]), false).unwrap(),
            Command::Play {
                scene: None,
                all: false
            }
        );
        assert_eq!(names().len(), Screen::ALL.len());
        let skull = list()
            .lines()
            .find(|line| line.starts_with("skull"))
            .expect("the skull is listed")
            .to_string();
        assert!(skull.contains("--all"), "{skull}");
    }

    #[test]
    fn a_named_screen_and_the_usage_errors() {
        assert_eq!(
            parse(&args(&["skull"]), false).unwrap(),
            Command::Play {
                scene: Some(Screen::Skull),
                all: false
            }
        );
        assert_eq!(parse(&args(&["--list"]), false).unwrap(), Command::List);
        assert_eq!(parse(&args(&["--help"]), false).unwrap(), Command::Help);
        assert_eq!(parse(&args(&["-V"]), false).unwrap(), Command::Version);
        assert!(
            parse(&args(&["nope"]), false)
                .unwrap_err()
                .contains("unknown scene")
        );
        assert!(
            parse(&args(&["--nope"]), false)
                .unwrap_err()
                .contains("unknown option")
        );
        assert!(parse(&args(&["skull", "extra"]), false).is_err());
    }

    #[test]
    fn all_comes_from_the_flag_or_the_environment() {
        let all = Command::Play {
            scene: None,
            all: true,
        };
        assert_eq!(parse(&args(&["--all"]), false).unwrap(), all);
        assert_eq!(parse(&args(&[]), true).unwrap(), all);
        assert_eq!(
            parse(&args(&["market", "--all"]), false).unwrap(),
            Command::Play {
                scene: Some(Screen::Market),
                all: true
            }
        );
        assert_eq!(
            parse(&args(&["--all", "--list"]), false).unwrap(),
            Command::List
        );
        assert!(parse(&args(&["--all", "--help"]), false).is_err());
    }
}
