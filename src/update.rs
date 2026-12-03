//! Finds out whether GitHub has a newer fluff than the one installed, and installs it.
//!
//! `install.sh` records the commit it built in `~/.local/share/fluff/installed-rev`.
//! On launch, a background thread asks the repository for its HEAD; when the two
//! differ, the scene offers to update. Without the record (a build from a checkout
//! with local changes, or `cargo run`) there is nothing to compare, so no check runs.

use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

const REPO: &str = "https://github.com/uxeric/fluff-screens.git";
const INSTALL_URL: &str = "https://raw.githubusercontent.com/uxeric/fluff-screens/HEAD/install.sh";
/// A slow or offline network gives up quietly after this.
const CHECK_TIMEOUT: Duration = Duration::from_secs(8);

fn data_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".local/share")))
        .map(|dir| dir.join("fluff"))
}

/// The short commit `install.sh` built, if it recorded one.
#[must_use]
pub fn installed_rev() -> Option<String> {
    let rev = std::fs::read_to_string(data_dir()?.join("installed-rev")).ok()?;
    let rev = rev.trim();
    (!rev.is_empty()).then(|| rev.to_string())
}

/// Hashes of different lengths name the same commit when one starts with the other.
#[must_use]
pub fn is_newer(installed: &str, remote: &str) -> bool {
    !remote.starts_with(installed) && !installed.starts_with(remote)
}

/// Starts the check in the background. The receiver gets `(installed, remote)`
/// only when there's something newer; it disconnects otherwise.
#[must_use]
pub fn spawn_check() -> Option<Receiver<(String, String)>> {
    if cfg!(test) || std::env::var_os("FLUFF_NO_UPDATE_CHECK").is_some() {
        return None;
    }
    let installed = installed_rev()?;
    let (sender, receiver) = channel();
    std::thread::spawn(move || {
        if let Some(remote) = remote_rev()
            && is_newer(&installed, &remote)
        {
            let _ = sender.send((installed, remote));
        }
    });
    Some(receiver)
}

fn remote_rev() -> Option<String> {
    let repo = std::env::var("FLUFF_REPO").unwrap_or_else(|_| REPO.to_string());
    let mut child = Command::new("git")
        .args(["ls-remote", &repo, "HEAD"])
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let started = Instant::now();
    loop {
        match child.try_wait().ok()? {
            Some(status) if status.success() => break,
            Some(_) => return None,
            None if started.elapsed() > CHECK_TIMEOUT => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
            None => std::thread::sleep(Duration::from_millis(100)),
        }
    }
    let mut out = String::new();
    child.stdout.take()?.read_to_string(&mut out).ok()?;
    let sha = out.split_whitespace().next()?;
    (sha.len() >= 7).then(|| sha[..7].to_string())
}

/// Downloads and runs the installer, which rebuilds fluff in place.
///
/// # Errors
/// When `bash` can't be started.
pub fn run_installer() -> std::io::Result<ExitStatus> {
    let url = std::env::var("FLUFF_INSTALL_URL").unwrap_or_else(|_| INSTALL_URL.to_string());
    Command::new("bash")
        .arg("-c")
        .arg(format!("curl -fsSL '{url}' | bash"))
        .status()
}

/// Runs the installer, then replaces this process with the new fluff, same
/// arguments. Returns only on failure, with a message and an exit code.
#[must_use]
pub fn install_and_restart(args: &[String]) -> (String, u8) {
    // Before the installer runs: once the binary is replaced, /proc/self/exe
    // points at the deleted file.
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(err) => {
            return (
                format!("could not find where fluff is installed ({err}); nothing was updated."),
                1,
            );
        }
    };
    match run_installer() {
        Ok(status) if status.success() => {}
        Ok(status) => {
            let code = status.code().and_then(|code| u8::try_from(code).ok());
            return (
                "the update did not finish; your previous version is still installed.".to_string(),
                code.unwrap_or(1).max(1),
            );
        }
        Err(err) => {
            return (
                format!("could not run the installer ({err}); nothing was updated."),
                1,
            );
        }
    }
    use std::os::unix::process::CommandExt;
    let err = Command::new(&exe).args(args).exec();
    (
        format!(
            "updated, but could not restart {} ({err}). Run fluff again.",
            exe.display()
        ),
        1,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_different_remote_commit_is_newer_but_a_prefix_match_is_not() {
        assert!(is_newer("df4f736", "6159bba"));
        assert!(!is_newer("df4f736", "df4f736"));
        assert!(
            !is_newer("df4f7361", "df4f736"),
            "a longer local hash of the same commit"
        );
        assert!(!is_newer("df4f736", "df4f736a"));
    }

    #[test]
    fn tests_never_check_the_network() {
        assert!(spawn_check().is_none());
    }

    #[test]
    fn restarting_after_an_update_runs_the_new_binary_that_replaced_this_one() {
        if std::env::var_os("FLUFF_RESTART_CHILD").is_some() {
            let url = std::env::var("FLUFF_INSTALL_URL").unwrap_or_default();
            assert!(url.starts_with("file://"), "never the real installer");
            let (message, code) = install_and_restart(&["fleet".to_string()]);
            eprintln!("{message}");
            std::process::exit(i32::from(code));
        }
        let dir = std::env::temp_dir().join(format!("fluff-restart-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("scratch dir");
        let running = dir.join("fluff");
        let marker = dir.join("restarted");
        std::fs::copy(std::env::current_exe().expect("test binary"), &running).expect("copy");
        std::fs::write(
            dir.join("new-fluff"),
            format!("#!/bin/sh\necho \"$0 $*\" > '{}'\n", marker.display()),
        )
        .expect("new binary");
        std::fs::write(
            dir.join("install.sh"),
            format!(
                "install -m755 '{}' '{}'\n",
                dir.join("new-fluff").display(),
                running.display()
            ),
        )
        .expect("installer");
        let out = Command::new(&running)
            .args([
                "--exact",
                "update::tests::restarting_after_an_update_runs_the_new_binary_that_replaced_this_one",
                "--nocapture",
            ])
            .env("FLUFF_RESTART_CHILD", "1")
            .env(
                "FLUFF_INSTALL_URL",
                format!("file://{}", dir.join("install.sh").display()),
            )
            .output()
            .expect("run the copy");
        let restarted = std::fs::read_to_string(&marker).ok();
        let stderr = String::from_utf8_lossy(&out.stderr).to_string();
        std::fs::remove_dir_all(&dir).expect("clean up");
        assert_eq!(
            restarted,
            Some(format!("{} fleet\n", running.display())),
            "the installed binary runs with the same arguments; stderr: {stderr}"
        );
    }
}
