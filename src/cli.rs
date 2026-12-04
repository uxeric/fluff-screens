use crate::Screen;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    /// One scene held, or with no scene every scene in random order, a new one
    /// every 45 seconds. `corporate` leaves out the skull and its kind.
    Play {
        scene: Option<Screen>,
        corporate: bool,
    },
    List {
        corporate: bool,
    },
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
  fluff --corporate  play only the office-friendly scenes: no skull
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

--corporate also works with a scene name and with --list, and the arrow
keys stay among the corporate scenes.

A scene you pick with the arrow keys plays its full 45 seconds before the
shuffle moves on. Paused, fluff uses no CPU and the shuffle waits.

When there's a newer version on GitHub, fluff offers it as it starts:
enter updates and restarts, esc closes the offer.

Environment:
  FLUFF_CORPORATE=1          same as --corporate, every time
  FLUFF_LEGACY_KEYS=1        skip the kitty keyboard protocol
  FLUFF_NO_UPDATE_CHECK=1    don't check GitHub for a newer version
";

/// `args` is the process arguments without argv0. `corporate` is the default
/// from `FLUFF_CORPORATE`; `--corporate` turns it on for this run.
pub fn parse(args: &[String], corporate: bool) -> Result<Command, String> {
    let flagged = args.iter().any(|arg| arg == "--corporate");
    let rest: Vec<&str> = args
        .iter()
        .map(String::as_str)
        .filter(|arg| *arg != "--corporate")
        .collect();
    let corporate = corporate || flagged;
    match rest.as_slice() {
        [] => Ok(Command::Play {
            scene: None,
            corporate,
        }),
        ["--list" | "-l"] => Ok(Command::List { corporate }),
        [_] if flagged && rest[0].starts_with('-') => {
            Err("--corporate goes with a scene name, with --list, or on its own".to_string())
        }
        ["--help" | "-h"] => Ok(Command::Help),
        ["--version" | "-V"] => Ok(Command::Version),
        ["--update"] => Ok(Command::Update),
        [name] if !name.starts_with('-') => {
            let Some(scene) = Screen::parse(name) else {
                return Err(format!("unknown scene `{name}` (fluff --list shows them)"));
            };
            if corporate && !scene.corporate() {
                let why = if flagged {
                    "--corporate"
                } else {
                    "FLUFF_CORPORATE"
                };
                return Err(format!(
                    "`{name}` isn't a corporate scene, and {why} leaves it out \
                     (fluff --list --corporate shows the ones it keeps)"
                ));
            }
            Ok(Command::Play {
                scene: Some(scene),
                corporate,
            })
        }
        [other] => Err(format!("unknown option `{other}` (try fluff --help)")),
        _ => Err("fluff takes one scene name at most (try fluff --help)".to_string()),
    }
}

#[must_use]
pub fn list(corporate: bool) -> String {
    let mut out = String::new();
    for screen in Screen::lineup(corporate) {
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
        assert_eq!(
            parse(&args(&[]), false).unwrap(),
            Command::Play {
                scene: None,
                corporate: false
            }
        );
        assert_eq!(list(false).lines().count(), Screen::ALL.len());
        assert!(list(false).lines().any(|line| line == "skull"));
    }

    #[test]
    fn a_named_screen_and_the_usage_errors() {
        assert_eq!(
            parse(&args(&["skull"]), false).unwrap(),
            Command::Play {
                scene: Some(Screen::Skull),
                corporate: false
            }
        );
        assert_eq!(
            parse(&args(&["--list"]), false).unwrap(),
            Command::List { corporate: false }
        );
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
    fn corporate_leaves_the_skull_out_from_the_flag_or_the_environment() {
        let corporate = Command::Play {
            scene: None,
            corporate: true,
        };
        assert_eq!(parse(&args(&["--corporate"]), false).unwrap(), corporate);
        assert_eq!(parse(&args(&[]), true).unwrap(), corporate);
        assert_eq!(
            parse(&args(&["--corporate", "market"]), false).unwrap(),
            Command::Play {
                scene: Some(Screen::Market),
                corporate: true
            }
        );
        assert_eq!(
            parse(&args(&["--list", "--corporate"]), false).unwrap(),
            Command::List { corporate: true }
        );
        assert!(!list(true).lines().any(|line| line == "skull"));
        assert_eq!(list(true).lines().count(), Screen::ALL.len() - 1);
        let flagged = parse(&args(&["skull", "--corporate"]), false).unwrap_err();
        assert!(flagged.contains("--corporate leaves it out"), "{flagged}");
        let set = parse(&args(&["skull"]), true).unwrap_err();
        assert!(set.contains("FLUFF_CORPORATE"), "{set}");
        assert!(parse(&args(&["--corporate", "--help"]), false).is_err());
    }
}
