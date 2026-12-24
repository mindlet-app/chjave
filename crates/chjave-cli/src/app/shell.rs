//! What the person's terminal knows: its folders of programs, its shell.
//!
//! An app is not started by a terminal, so it does not have its `PATH`. The
//! only one that knows it is the person's shell, once it has read its files:
//! it is started for a moment, as a terminal does, and asked. Those files
//! are never changed, nor read here.

use std::env;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::thread;
use std::time::Duration;

/// Shell files can be slow; past that, one does without.
const SHELL_LIMIT: Duration = Duration::from_secs(4);
/// The most that is read from a program.
const MAX_OUTPUT: u64 = 64 * 1024;

const BEGIN: &str = "chjave-path-begins";
const END: &str = "chjave-path-ends";

/// The shell of the person. An app gets it from macOS.
pub fn shell() -> PathBuf {
    env::var_os("SHELL")
        .map(PathBuf::from)
        .filter(|shell| shell.is_absolute())
        .unwrap_or_else(|| "/bin/zsh".into())
}

/// The folders where the terminal looks for programs, in its order. None
/// when the shell does not say.
pub fn path_folders(shell: &Path) -> Option<Vec<PathBuf>> {
    // Words every shell understands. The files of the person may print what
    // they like before: the answer is between two marks.
    let ask = format!("/bin/echo {BEGIN}; /usr/bin/printenv PATH; /bin/echo {END}");
    let said = output(
        Command::new(shell).args(["-l", "-i", "-c", &ask]),
        END,
        SHELL_LIMIT,
    )?;
    between_marks(&said)
}

fn between_marks(said: &str) -> Option<Vec<PathBuf>> {
    let (_, rest) = said.split_once(BEGIN)?;
    let (path, _) = rest.split_once(END)?;
    let folders: Vec<PathBuf> = env::split_paths(path.trim())
        .filter(|folder| folder.is_absolute())
        .collect();
    (!folders.is_empty()).then_some(folders)
}

/// What a program prints, up to the word `last` or its end. None when it
/// takes longer than `limit`.
///
/// Not always its end: the files of a shell may start an agent that keeps
/// the output open for as long as the session.
pub fn output(command: &mut Command, last: &str, limit: Duration) -> Option<String> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    #[cfg(unix)]
    {
        // A group of its own: stopping it stops what it started too.
        use std::os::unix::process::CommandExt;
        command.process_group(0);
    }
    let mut child = command.spawn().ok()?;
    let out = child.stdout.take()?;
    let last = last.to_string();
    let (send, receive) = mpsc::channel();
    thread::spawn(move || {
        let _ = send.send(read_until(out, &last));
    });
    let text = receive.recv_timeout(limit).ok();
    #[cfg(unix)]
    if text.is_none()
        && let Ok(group) = i32::try_from(child.id())
    {
        // SAFETY: a plain system call. The group is the one made above, and
        // its first process was not waited for yet: the number is still its.
        unsafe { libc::killpg(group, libc::SIGKILL) };
    }
    let _ = child.kill();
    let _ = child.wait();
    text
}

fn read_until(out: impl Read, last: &str) -> String {
    let mut out = out.take(MAX_OUTPUT);
    let mut text = Vec::new();
    let mut piece = [0; 4096];
    loop {
        match out.read(&mut piece) {
            Ok(0) | Err(_) => break,
            Ok(length) => text.extend_from_slice(&piece[..length]),
        }
        if String::from_utf8_lossy(&text).contains(last) {
            break;
        }
    }
    String::from_utf8_lossy(&text).into_owned()
}

/// The line that adds `~/.local/bin` to the terminal, and the file it goes
/// in, for this shell.
pub fn path_line(shell: &Path) -> (&'static str, &'static str) {
    const EXPORT: &str = "export PATH=\"$HOME/.local/bin:$PATH\"";
    match shell.file_name().and_then(|name| name.to_str()) {
        Some("fish") => ("fish_add_path ~/.local/bin", "~/.config/fish/config.fish"),
        Some("bash") => (EXPORT, "~/.bash_profile"),
        Some("zsh") => (EXPORT, "~/.zshrc"),
        _ => (EXPORT, "~/.profile"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_path_is_found_among_what_a_shell_prints() {
        let said = format!("Welcome!\n{BEGIN}\n/a/bin:relative:/b/bin\n{END}\nBye");
        assert_eq!(
            between_marks(&said),
            Some(vec![PathBuf::from("/a/bin"), PathBuf::from("/b/bin")])
        );
        assert_eq!(between_marks("nothing"), None);
        assert_eq!(between_marks(&format!("{BEGIN}\n\n{END}")), None);
    }

    #[cfg(unix)]
    #[test]
    fn a_program_that_never_ends_is_not_waited_for() {
        let start = std::time::Instant::now();
        let said = |script: &str, limit: Duration| {
            output(Command::new("/bin/sh").args(["-c", script]), "end", limit)
        };
        let long = Duration::from_secs(20);
        assert_eq!(
            said("sleep 30 | sleep 30", Duration::from_millis(200)),
            None
        );
        assert_eq!(said("echo hello", long).as_deref(), Some("hello\n"));
        // An agent left behind holds the output.
        assert_eq!(said("sleep 3 & echo end", long).as_deref(), Some("end\n"));
        assert!(start.elapsed() < Duration::from_secs(3));
    }

    #[test]
    fn each_shell_has_its_line() {
        assert_eq!(path_line(Path::new("/bin/zsh")).1, "~/.zshrc");
        assert!(
            path_line(Path::new("/opt/homebrew/bin/fish"))
                .0
                .starts_with("fish_add_path")
        );
    }
}
