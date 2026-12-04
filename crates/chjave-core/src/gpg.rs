//! Encrypting and decrypting, by asking GnuPG.
//!
//! Chjave runs the `gpg` program, exactly as `pass` does. The private key
//! never leaves GnuPG: its agent holds it and asks for the passphrase itself.
//!
//! GnuPG speaks two languages on its error output: sentences for people,
//! which change with the system language, and lines starting with
//! `[GNUPG:]` for programs, which never change. We ask for the second
//! (`--status-fd`) and read only that to understand what happened.

use std::env;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use zeroize::Zeroizing;

use crate::error::{Error, Result};

/// Where GnuPG usually lives when `PATH` does not say. A Mac app started
/// from the Finder gets a short `PATH` that leaves Homebrew out.
const USUAL_FOLDERS: &[&str] = &[
    "/opt/homebrew/bin",
    "/usr/local/bin",
    "/usr/local/MacGPG2/bin",
    "/usr/bin",
];

/// The `gpg` program on this machine.
#[derive(Debug, Clone)]
pub struct Gpg {
    program: PathBuf,
}

/// A key pair whose private half is on this machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    /// The full fingerprint, 40 hexadecimal characters.
    pub fingerprint: String,
    /// "Name <email>", as written in the key.
    pub user_id: String,
    /// Unix time.
    pub created: Option<u64>,
    pub expires: Option<u64>,
}

impl Gpg {
    /// Finds `gpg`: `$CHJAVE_GPG`, then `PATH`, then the usual folders.
    pub fn find() -> Result<Self> {
        if let Some(program) = env::var_os("CHJAVE_GPG") {
            return Ok(Self {
                program: program.into(),
            });
        }
        find_program(&["gpg", "gpg2"], USUAL_FOLDERS)
            .map(|program| Self { program })
            .ok_or(Error::GpgMissing)
    }

    pub fn program(&self) -> &Path {
        &self.program
    }

    /// "2.4.7", for diagnostics.
    pub fn version(&self) -> Result<String> {
        let output = self.command().arg("--version").output()?;
        let text = String::from_utf8_lossy(&output.stdout);
        let first = text.lines().next().unwrap_or_default();
        Ok(first.rsplit(' ').next().unwrap_or_default().to_string())
    }

    /// Decrypts a file. The result is wiped from memory when dropped.
    pub fn decrypt(&self, file: &Path) -> Result<Zeroizing<Vec<u8>>> {
        let output = self
            .command()
            .args([
                "--quiet",
                "--batch",
                "--yes",
                "--status-fd",
                "2",
                "--decrypt",
            ])
            .arg(file)
            .output()?;
        let plaintext = Zeroizing::new(output.stdout);
        let status = Status::read(&output.stderr);
        if output.status.success() && status.has("DECRYPTION_OKAY") {
            Ok(plaintext)
        } else {
            Err(status.into_error())
        }
    }

    /// Encrypts `plaintext` for `recipients` and writes it to `file`.
    ///
    /// The file appears in one step: the content goes to a temporary file
    /// first, which then takes the final name. A crash never leaves half an
    /// entry behind.
    pub fn encrypt(&self, plaintext: &[u8], recipients: &[String], file: &Path) -> Result<()> {
        if recipients.is_empty() {
            return Err(Error::NoRecipients);
        }
        let temporary = file.with_extension("gpg.tmp");
        let mut command = self.command();
        // The same options as `pass`.
        command.args([
            "--quiet",
            "--batch",
            "--yes",
            "--status-fd",
            "2",
            "--compress-algo=none",
            "--no-encrypt-to",
            "--encrypt",
            "--output",
        ]);
        command.arg(&temporary);
        for recipient in recipients {
            command.arg("--recipient").arg(recipient);
        }

        let output = run_with_input(&mut command, plaintext)?;
        if !output.status.success() {
            let _ = fs::remove_file(&temporary);
            return Err(Status::read(&output.stderr).into_error());
        }
        fs::rename(&temporary, file)?;
        Ok(())
    }

    /// The key pairs whose private half is here.
    pub fn secret_keys(&self) -> Result<Vec<Key>> {
        let output = self
            .command()
            .args(["--batch", "--with-colons", "--list-secret-keys"])
            .output()?;
        Ok(parse_keys(&String::from_utf8_lossy(&output.stdout)))
    }

    /// True if the private half of `key` (fingerprint, id or email) is here.
    pub fn has_secret_key(&self, key: &str) -> bool {
        self.command()
            .args(["--batch", "--with-colons", "--list-secret-keys", key])
            .output()
            .is_ok_and(|output| output.status.success())
    }

    /// The public key `key`, if GnuPG knows it.
    pub fn public_key(&self, key: &str) -> Option<Key> {
        let output = self
            .command()
            .args(["--batch", "--with-colons", "--list-keys", key])
            .output()
            .ok()?;
        parse_keys(&String::from_utf8_lossy(&output.stdout))
            .into_iter()
            .next()
    }

    fn command(&self) -> Command {
        let mut command = Command::new(&self.program);
        command.stdin(Stdio::null());
        command
    }
}

/// Looks for a program by name in `PATH`, then in `fallback` folders.
pub(crate) fn find_program(names: &[&str], fallback: &[&str]) -> Option<PathBuf> {
    let from_path = env::var_os("PATH")
        .map(|path| env::split_paths(&path).collect::<Vec<_>>())
        .unwrap_or_default();
    let folders = from_path
        .into_iter()
        .chain(fallback.iter().map(PathBuf::from));
    for folder in folders {
        for name in names {
            let candidate = folder.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

/// Runs a command, feeding `input` to it, and waits for it to end.
pub(crate) fn run_with_input(command: &mut Command, input: &[u8]) -> std::io::Result<Output> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    // Dropping the handle closes the pipe: the program sees the end of input.
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(input)?;
    }
    child.wait_with_output()
}

/// What GnuPG reported, split into its two languages.
struct Status {
    /// The `[GNUPG:]` lines, without that prefix.
    machine: Vec<String>,
    /// Everything else: what a person would read in a terminal.
    human: String,
}

// The part of a GnuPG error number that says what went wrong.
// The names are those of libgpg-error.
const BAD_PASSPHRASE: u32 = 11;
const NO_PIN_ENTRY: u32 = 85;
const NO_PIN_ENTRY_PROGRAM: u32 = 86;
const CANCELED: u32 = 99;
const FULLY_CANCELED: u32 = 197;
const NO_AGENT: u32 = 77;

impl Status {
    fn read(stderr: &[u8]) -> Self {
        let text = String::from_utf8_lossy(stderr);
        let (machine, human): (Vec<&str>, Vec<&str>) =
            text.lines().partition(|line| line.starts_with("[GNUPG:] "));
        Self {
            machine: machine
                .into_iter()
                .map(|line| line["[GNUPG:] ".len()..].to_string())
                .collect(),
            human: human.join("\n").trim().to_string(),
        }
    }

    fn has(&self, keyword: &str) -> bool {
        self.find(keyword).is_some()
    }

    /// The arguments of the first status line that starts with `keyword`.
    fn find(&self, keyword: &str) -> Option<&str> {
        self.machine.iter().find_map(|line| {
            let rest = line.strip_prefix(keyword)?;
            (rest.is_empty() || rest.starts_with(' ')).then(|| rest.trim())
        })
    }

    /// The error numbers GnuPG gave, reduced to their meaningful part.
    fn error_codes(&self) -> impl Iterator<Item = u32> + '_ {
        self.machine
            .iter()
            .filter(|line| line.starts_with("ERROR ") || line.starts_with("FAILURE "))
            .filter_map(|line| line.split(' ').nth(2)?.parse::<u32>().ok())
            .map(|code| code & 0xffff)
    }

    fn into_error(self) -> Error {
        let locked = |detail: &str| Error::KeyLocked {
            detail: detail.to_string(),
        };
        for code in self.error_codes() {
            match code {
                CANCELED | FULLY_CANCELED => return locked("the passphrase prompt was cancelled"),
                BAD_PASSPHRASE => return locked("the passphrase is wrong"),
                NO_PIN_ENTRY | NO_PIN_ENTRY_PROGRAM | NO_AGENT => {
                    return locked("nothing could ask for the passphrase");
                }
                _ => {}
            }
        }
        if let Some(arguments) = self.find("INV_RECP") {
            let key = arguments.split(' ').nth(1).unwrap_or_default();
            return Error::RecipientUnusable {
                key: key.to_string(),
            };
        }
        if let Some(key) = self.find("NO_SECKEY") {
            return Error::KeyMissing {
                key: key.to_string(),
            };
        }
        Error::Gpg {
            message: self.human,
        }
    }
}

/// Reads `gpg --with-colons` output: one record per line, fields split by
/// colons. `sec`/`pub` open a key, `fpr` gives its fingerprint, `uid` its name.
fn parse_keys(listing: &str) -> Vec<Key> {
    let mut keys: Vec<Key> = Vec::new();
    let mut expects_fingerprint = false;
    for line in listing.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        match fields.first().copied() {
            Some("sec" | "pub") => {
                keys.push(Key {
                    fingerprint: String::new(),
                    user_id: String::new(),
                    created: fields.get(5).and_then(|field| field.parse().ok()),
                    expires: fields.get(6).and_then(|field| field.parse().ok()),
                });
                expects_fingerprint = true;
            }
            Some("fpr") if expects_fingerprint => {
                if let (Some(key), Some(fingerprint)) = (keys.last_mut(), fields.get(9)) {
                    key.fingerprint = fingerprint.to_string();
                }
                expects_fingerprint = false;
            }
            Some("uid") => {
                if let (Some(key), Some(user_id)) = (keys.last_mut(), fields.get(9))
                    && key.user_id.is_empty()
                {
                    key.user_id = unescape(user_id);
                }
            }
            _ => {}
        }
    }
    keys
}

/// GnuPG writes a colon inside a name as `\x3a`.
fn unescape(field: &str) -> String {
    let mut result = String::new();
    let mut rest = field;
    while let Some(position) = rest.find("\\x") {
        result.push_str(&rest[..position]);
        let code = rest.get(position + 2..position + 4);
        match code.and_then(|code| u8::from_str_radix(code, 16).ok()) {
            Some(byte) => {
                result.push(byte as char);
                rest = &rest[position + 4..];
            }
            None => {
                result.push_str("\\x");
                rest = &rest[position + 2..];
            }
        }
    }
    result.push_str(rest);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_key_listing() {
        let listing = "\
sec:u:255:22:A8283691723DCDD4:1764806400:1827878400::u:::scESC:::+::ed25519:::0:
fpr:::::::::0123456789ABCDEF0123A8283691723DCDD4:
grp:::::::::AAAA:
uid:u::::1764806400::HASH::Ada Example <ada@example.com>::::::::::0:
ssb:u:255:18:1111111111111111:1764806400::::::e:::+::cv25519::
fpr:::::::::FFFFFFFFFFFFFFFFFFFFFFFF1111111111111111:
";
        let keys = parse_keys(listing);
        assert_eq!(keys.len(), 1);
        assert_eq!(keys[0].fingerprint, "0123456789ABCDEF0123A8283691723DCDD4");
        assert_eq!(keys[0].user_id, "Ada Example <ada@example.com>");
        assert_eq!(keys[0].created, Some(1764806400));
        assert_eq!(keys[0].expires, Some(1827878400));
    }

    #[test]
    fn a_missing_private_key_is_named() {
        let status = Status::read(
            b"[GNUPG:] ENC_TO A8283691723DCDD4 18 0\n\
              [GNUPG:] NO_SECKEY A8283691723DCDD4\n\
              gpg: decryption failed: No secret key\n\
              [GNUPG:] DECRYPTION_FAILED\n",
        );
        assert!(matches!(
            status.into_error(),
            Error::KeyMissing { key } if key == "A8283691723DCDD4"
        ));
    }

    #[test]
    fn a_cancelled_prompt_means_locked() {
        // 83886179 = source 5 (pinentry) << 24 | code 99 (cancelled).
        let status = Status::read(b"[GNUPG:] ERROR pkdecrypt_failed 83886179\n");
        assert!(matches!(status.into_error(), Error::KeyLocked { .. }));
    }

    #[test]
    fn anything_else_keeps_what_gnupg_said() {
        let status = Status::read(b"gpg: something unusual\n[GNUPG:] FAILURE decrypt 1\n");
        assert!(matches!(
            status.into_error(),
            Error::Gpg { message } if message == "gpg: something unusual"
        ));
    }

    #[test]
    fn unescapes_colons_in_names() {
        assert_eq!(unescape("a\\x3ab"), "a:b");
        assert_eq!(unescape("plain"), "plain");
    }
}
