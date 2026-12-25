//! Encrypting and decrypting, by asking GnuPG.
//!
//! Chjave runs the `gpg` program, exactly as `pass` does. The private key
//! never leaves GnuPG: its agent holds it and asks for the passphrase itself.
//!
//! GnuPG speaks two languages on its error output: sentences for people,
//! which change with the system language, and lines starting with
//! `[GNUPG:]` for programs, which never change. We ask for the second
//! (`--status-fd`) and read only that to understand what happened.

use std::collections::HashMap;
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

/// How the private half of a new key is protected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protection {
    /// GnuPG asks the person for a passphrase, in its own dialog. Chjave
    /// never sees it.
    Passphrase,
    /// No passphrase. For tests: anyone who copies the key can use it.
    None,
}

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
    /// "ed25519", "rsa4096"… Empty when GnuPG did not say.
    pub algorithm: String,
}

/// How sure one must be that a line of `.gpg-id` means a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strictness {
    /// As GnuPG reads it, the last 8 digits or a part of the name included.
    /// Among keys that are already trusted here.
    Loose,
    /// 16 digits at least, or the whole address. For a key that came from
    /// outside: its maker writes the name they like, and can choose the last
    /// 8 digits. They can write any address too, so this says who the key
    /// claims to be, and its fingerprint is still to check.
    Strict,
}

impl Key {
    /// The name to say: "Ada Example" for "Ada Example (work)
    /// <ada@example.com>". A key with only an address is called by it.
    pub fn name(&self) -> &str {
        let before = self.user_id.split('<').next().unwrap_or_default().trim();
        let comment = before.strip_suffix(')').and_then(|text| text.rfind('('));
        let name = comment.map_or(before, |start| before[..start].trim_end());
        if name.is_empty() {
            self.email().unwrap_or(self.user_id.trim())
        } else {
            name
        }
    }

    /// The address in the user id, if it has one.
    pub fn email(&self) -> Option<&str> {
        address_in(&self.user_id)
    }

    /// The end of the fingerprint, enough to tell keys apart at a glance:
    /// "A828 3691 723D CDD4". Not to check whose key it is: see `spoken`.
    pub fn short_id(&self) -> String {
        let start = self.fingerprint.len().saturating_sub(16);
        groups_of_four(self.fingerprint.get(start..).unwrap_or_default()).join(" ")
    }

    /// The whole fingerprint as its owner reads it aloud: two lines of five
    /// groups of four. The same shape everywhere, so that both people look
    /// at the same thing.
    pub fn spoken(&self) -> Vec<String> {
        let groups = groups_of_four(&self.fingerprint);
        groups
            .chunks(groups.len().div_ceil(2).max(1))
            .map(|line| line.join(" "))
            .collect()
    }

    /// Whether `line`, as written in `.gpg-id`, means this key. The id of a
    /// subkey does too, but only GnuPG knows those.
    pub fn is_named_by(&self, line: &str, strictness: Strictness) -> bool {
        is_named_by(line, strictness, &[&self.fingerprint], &[&self.user_id])
    }
}

/// Whether `line`, a line of `.gpg-id` or an argument for GnuPG, means the
/// key with these fingerprints (its own and those of its subkeys, in
/// capitals) and these user ids.
pub(crate) fn is_named_by(
    line: &str,
    strictness: Strictness,
    fingerprints: &[impl AsRef<str>],
    user_ids: &[impl AsRef<str>],
) -> bool {
    if let Some(id) = id_in(line) {
        return (strictness == Strictness::Loose || id.len() >= 16)
            && fingerprints
                .iter()
                .any(|fingerprint| fingerprint.as_ref().ends_with(&id));
    }
    let line = line.trim();
    let is_address = line.contains('@') && !line.starts_with('@') && !line.contains(' ');
    if is_address || line.starts_with('<') {
        let address = line.trim_matches(['<', '>']);
        return user_ids.iter().any(|user_id| {
            address_in(user_id.as_ref()).is_some_and(|known| known.eq_ignore_ascii_case(address))
        });
    }
    let part = line.to_lowercase();
    strictness == Strictness::Loose
        && !part.is_empty()
        && user_ids
            .iter()
            .any(|user_id| user_id.as_ref().to_lowercase().contains(&part))
}

/// The fingerprint, or the end of one, that `line` gives: 8, 16, 40 or 64
/// digits, with or without "0x", spaces between them or the "!" that asks
/// for one subkey. In capitals.
fn id_in(line: &str) -> Option<String> {
    let line = line.trim();
    let line = line.strip_suffix('!').unwrap_or(line);
    let digits = line
        .strip_prefix("0x")
        .or_else(|| line.strip_prefix("0X"))
        .unwrap_or(line);
    let id: String = digits.split_whitespace().collect();
    (matches!(id.len(), 8 | 16 | 40 | 64) && id.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .then(|| id.to_ascii_uppercase())
}

/// The address in a user id: in "Ada <ada@example.com>", or alone.
pub(crate) fn address_in(user_id: &str) -> Option<&str> {
    let address = match user_id.split_once('<') {
        Some((_, rest)) => rest.split_once('>')?.0.trim(),
        None => user_id.trim(),
    };
    (address.contains('@') && !address.contains(char::is_whitespace)).then_some(address)
}

fn groups_of_four(digits: &str) -> Vec<String> {
    let digits: Vec<char> = digits.chars().collect();
    digits
        .chunks(4)
        .map(|group| group.iter().collect())
        .collect()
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

    /// Decrypts an encrypted entry given as bytes: an old version, read from
    /// the history. Wiped from memory when dropped.
    pub fn decrypt_data(&self, ciphertext: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        let mut command = self.command();
        command.args([
            "--quiet",
            "--batch",
            "--yes",
            "--status-fd",
            "2",
            "--decrypt",
        ]);
        let output = run_with_input(&mut command, ciphertext)?;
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
        let ciphertext = self.encrypt_data(plaintext, recipients)?;
        crate::files::write_atomically(file, &ciphertext)
    }

    /// `plaintext` encrypted for `recipients`, as bytes.
    pub fn encrypt_data(&self, plaintext: &[u8], recipients: &[String]) -> Result<Vec<u8>> {
        if recipients.is_empty() {
            return Err(Error::NoRecipients);
        }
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
            "-",
        ]);
        for recipient in recipients {
            command.arg("--recipient").arg(recipient);
        }

        let output = run_with_input(&mut command, plaintext)?;
        if !output.status.success() || output.stdout.is_empty() {
            return Err(Status::read(&output.stderr).into_error());
        }
        Ok(output.stdout)
    }

    /// Every public key GnuPG knows, the person's own included.
    pub fn public_keys(&self) -> Result<Vec<Key>> {
        let output = self
            .command()
            .args(["--batch", "--with-colons", "--list-keys"])
            .output()?;
        Ok(parse_keys(&String::from_utf8_lossy(&output.stdout)))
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

    /// The keys in an exported public key (`.asc` text or binary), read
    /// without adding them to GnuPG.
    pub fn read_keys(&self, data: &[u8]) -> Result<Vec<Key>> {
        let mut command = self.command();
        command.args([
            "--batch",
            "--with-colons",
            "--import-options",
            "show-only",
            "--import",
        ]);
        let output = run_with_input(&mut command, data)?;
        let keys = parse_keys(&String::from_utf8_lossy(&output.stdout));
        if keys.is_empty() {
            return Err(Error::NoKeyFound);
        }
        Ok(keys)
    }

    /// Adds the public keys of `data` to GnuPG. Returns their fingerprints.
    pub fn import_public(&self, data: &[u8]) -> Result<Vec<String>> {
        let mut command = self.command();
        command.args(["--batch", "--status-fd", "2", "--import"]);
        let output = run_with_input(&mut command, data)?;
        let status = Status::read(&output.stderr);
        let mut imported: Vec<String> = status
            .find_all("IMPORT_OK")
            .filter_map(|arguments| arguments.split(' ').nth(1))
            .map(str::to_string)
            .collect();
        imported.dedup();
        if imported.is_empty() {
            return Err(Error::NoKeyFound);
        }
        Ok(imported)
    }

    /// Says, for this Mac only, that the key `fingerprint` was checked with
    /// its owner: a local signature, which GnuPG needs before encrypting
    /// for it. GnuPG may ask for the passphrase of your own key.
    pub fn certify(&self, fingerprint: &str) -> Result<()> {
        let output = self
            .command()
            .args(["--batch", "--yes", "--status-fd", "2", "--quick-lsign-key"])
            .arg(fingerprint)
            .output()?;
        if !output.status.success() {
            return Err(Status::read(&output.stderr).into_error());
        }
        Ok(())
    }

    /// When each of these keys was certified by one of your keys, Unix
    /// time, by fingerprint: the most recent signature made with a key whose
    /// private half is here.
    pub fn certified(&self, fingerprints: &[&str]) -> HashMap<String, u64> {
        let mine: Vec<String> = self
            .secret_keys()
            .unwrap_or_default()
            .into_iter()
            .map(|key| key.fingerprint)
            .collect();
        let listed = self
            .command()
            .args(["--batch", "--with-colons", "--list-sigs"])
            .args(fingerprints)
            .output();
        listed.map_or_else(
            |_| HashMap::new(),
            |output| parse_certified(&String::from_utf8_lossy(&output.stdout), &mine),
        )
    }

    /// Creates a key pair for "name <email>": an Ed25519 key to sign and a
    /// Curve25519 key to encrypt, without expiry. Returns the new key.
    pub fn generate_key(&self, name: &str, email: &str, protection: Protection) -> Result<Key> {
        let mut command = self.command();
        command.args(["--batch", "--status-fd", "2"]);
        if protection == Protection::None {
            command.args(["--pinentry-mode", "loopback", "--passphrase", ""]);
        }
        let user_id = format!("{} <{}>", name.trim(), email.trim());
        let output = command
            .args(["--quick-generate-key", &user_id])
            .args(["future-default", "default", "never"])
            .output()?;
        let status = Status::read(&output.stderr);
        // "KEY_CREATED B <fingerprint>": B for both halves.
        let created = status
            .find("KEY_CREATED")
            .and_then(|arguments| arguments.split(' ').nth(1))
            .map(str::to_string);
        match created {
            Some(fingerprint) if output.status.success() => self
                .secret_keys()?
                .into_iter()
                .find(|key| key.fingerprint == fingerprint)
                .ok_or(Error::KeyMissing { key: fingerprint }),
            _ => Err(status.into_error()),
        }
    }

    /// Writes the private key `fingerprint` to `file`, as text. The copy is
    /// protected by the same passphrase as the key: GnuPG asks for it.
    ///
    /// This is the backup that brings a store back on another machine.
    pub fn export_secret_key(&self, fingerprint: &str, file: &Path) -> Result<()> {
        let output = self
            .command()
            .args(["--batch", "--yes", "--armor", "--status-fd", "2"])
            .arg("--output")
            .arg(file)
            .args(["--export-secret-keys", fingerprint])
            .output()?;
        let written = fs::metadata(file).is_ok_and(|metadata| metadata.len() > 0);
        if !output.status.success() || !written {
            let _ = fs::remove_file(file);
            return Err(Status::read(&output.stderr).into_error());
        }
        // Readable by its owner only.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(file, fs::Permissions::from_mode(0o600))?;
        }
        Ok(())
    }

    /// Writes the public key `fingerprint` to `file`, as text. It opens
    /// nothing: it is what someone needs to share a folder with its owner.
    pub fn export_public_key(&self, fingerprint: &str, file: &Path) -> Result<()> {
        fs::write(file, self.public_key_text(fingerprint)?)?;
        Ok(())
    }

    /// The public key `fingerprint`, as text.
    pub fn public_key_text(&self, fingerprint: &str) -> Result<Vec<u8>> {
        let output = self
            .command()
            .args([
                "--batch",
                "--armor",
                "--status-fd",
                "2",
                "--export",
                fingerprint,
            ])
            .output()?;
        // GnuPG says all is well for a key it does not have, and gives nothing.
        if !output.status.success() || output.stdout.is_empty() {
            return Err(Error::KeyMissing {
                key: fingerprint.to_string(),
            });
        }
        Ok(output.stdout)
    }

    /// Reads keys from a backup file into GnuPG. Returns the key pairs it
    /// brought whose private half is now here, marked as the person's own.
    pub fn import_keys(&self, file: &Path) -> Result<Vec<Key>> {
        let output = self
            .command()
            .args(["--batch", "--status-fd", "2", "--import"])
            .arg(file)
            .output()?;
        let status = Status::read(&output.stderr);
        // "IMPORT_OK <what changed> <fingerprint>", once per key and half.
        let imported: Vec<&str> = status
            .find_all("IMPORT_OK")
            .filter_map(|arguments| arguments.split(' ').nth(1))
            .collect();
        if !output.status.success() || imported.is_empty() {
            return Err(status.into_error());
        }
        let keys: Vec<Key> = self
            .secret_keys()?
            .into_iter()
            .filter(|key| imported.contains(&key.fingerprint.as_str()))
            .collect();
        // GnuPG refuses to encrypt for a key nobody vouched for. A key whose
        // private half you hold is yours: say so ("6" is ultimate trust).
        let trust: String = keys
            .iter()
            .map(|key| format!("{}:6:\n", key.fingerprint))
            .collect();
        let mut command = self.command();
        command.args(["--batch", "--import-ownertrust"]);
        run_with_input(&mut command, trust.as_bytes())?;
        Ok(keys)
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
    let stdin = child.stdin.take();
    std::thread::scope(|scope| {
        // Written while the answer is read: a program that answers before
        // the end of a big input would otherwise wait for us, and we for it.
        // Dropping the handle closes the pipe: it sees the end of input.
        let written = scope.spawn(move || match stdin {
            Some(mut stdin) => stdin.write_all(input),
            None => Ok(()),
        });
        let output = child.wait_with_output()?;
        match written.join() {
            // It may stop reading early, and say why in its output.
            Ok(Err(error)) if error.kind() != std::io::ErrorKind::BrokenPipe => Err(error),
            _ => Ok(output),
        }
    })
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
        self.machine
            .iter()
            .find_map(|line| arguments_of(line, keyword))
    }

    /// The arguments of every status line that starts with `keyword`.
    fn find_all<'a>(&'a self, keyword: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.machine
            .iter()
            .filter_map(move |line| arguments_of(line, keyword))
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

/// What follows `keyword` on a status line, or nothing if the line is about
/// something else ("IMPORT_OK" must not match "IMPORT_OKAY").
fn arguments_of<'a>(line: &'a str, keyword: &str) -> Option<&'a str> {
    let rest = line.strip_prefix(keyword)?;
    (rest.is_empty() || rest.starts_with(' ')).then(|| rest.trim())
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
                    algorithm: algorithm(&fields),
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

/// The algorithm of a `pub` record: its curve, or RSA and its length.
fn algorithm(fields: &[&str]) -> String {
    if let Some(curve) = fields.get(16).filter(|curve| !curve.is_empty()) {
        return curve.to_string();
    }
    let length = fields.get(2).copied().unwrap_or_default();
    match fields.get(3).copied() {
        Some("1" | "2" | "3") => format!("rsa{length}"),
        Some("17") => format!("dsa{length}"),
        _ => String::new(),
    }
}

/// The date of the newest signature on each key of `listing` made by one of
/// `mine` (fingerprints), by fingerprint, its own signatures left out.
fn parse_certified(listing: &str, mine: &[String]) -> HashMap<String, u64> {
    let mut dates: HashMap<String, u64> = HashMap::new();
    let mut own = String::new();
    for line in listing.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        match fields.first().copied() {
            Some("pub") => own.clear(),
            // The first one after "pub"; the others are its subkeys.
            Some("fpr") if own.is_empty() => {
                own = fields.get(9).copied().unwrap_or_default().to_string()
            }
            Some("sig") => {
                let signer = fields.get(4).copied().unwrap_or_default();
                let date = fields.get(5).and_then(|field| field.parse::<u64>().ok());
                let by_me = !signer.is_empty()
                    && !own.ends_with(signer)
                    && mine.iter().any(|fingerprint| fingerprint.ends_with(signer));
                if by_me && let Some(date) = date {
                    let newest = dates.entry(own.clone()).or_default();
                    *newest = date.max(*newest);
                }
            }
            _ => {}
        }
    }
    dates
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
        assert_eq!(keys[0].algorithm, "ed25519");
        assert_eq!(keys[0].name(), "Ada Example");
        assert_eq!(keys[0].email(), Some("ada@example.com"));
    }

    #[test]
    fn finds_when_a_key_was_certified() {
        let listing = "\
pub:f:255:22:51C077E29B4F1A6D:1764806400:::-:::scESC::::::ed25519:::0:
fpr:::::::::00000000000000000000000051C077E29B4F1A6D:
uid:f::::1764806400::HASH::Ada <a@example.com>::::::::::0:
sig:::22:51C077E29B4F1A6D:1764806400::::Ada <a@example.com>:13x::::::8:
sig:::22:A8283691723DCDD4:1773446400::::Ada Example <ada@example.com>:10l::::::8:
pub:-:255:22:2222222222222222:1764806400:::-:::scESC::::::ed25519:::0:
fpr:::::::::0000000000000000000000002222222222222222:
uid:-::::1764806400::HASH::Nour <n@example.com>::::::::::0:
sig:::22:2222222222222222:1764806400::::Nour <n@example.com>:13x::::::8:
";
        let mine = ["0123456789ABCDEF0123A8283691723DCDD4".to_string()];
        let ada = "00000000000000000000000051C077E29B4F1A6D".to_string();
        assert_eq!(
            parse_certified(listing, &mine),
            HashMap::from([(ada, 1773446400)])
        );
        assert!(parse_certified(listing, &[]).is_empty());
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

    fn key(user_id: &str) -> Key {
        Key {
            fingerprint: "0123456789ABCDEF01234567A8283691723DCDD4".to_string(),
            user_id: user_id.to_string(),
            created: None,
            expires: None,
            algorithm: String::new(),
        }
    }

    #[test]
    fn a_key_is_called_by_a_name_or_an_address() {
        let address = Some("ada@example.com");
        for (user_id, name, email) in [
            ("Ada Example <ada@example.com>", "Ada Example", address),
            (
                "Ada Example (work) <ada@example.com>",
                "Ada Example",
                address,
            ),
            // Only the comment goes, not a part of the name.
            (
                "Ada (Lova) Example <ada@example.com>",
                "Ada (Lova) Example",
                address,
            ),
            ("(work) <ada@example.com>", "ada@example.com", address),
            ("<ada@example.com>", "ada@example.com", address),
            ("ada@example.com", "ada@example.com", address),
            ("Ada Example", "Ada Example", None),
            ("Ada <>", "Ada", None),
            ("", "", None),
        ] {
            let key = key(user_id);
            assert_eq!((key.name(), key.email()), (name, email), "{user_id}");
        }
    }

    #[test]
    fn a_fingerprint_is_cut_for_the_eye_and_for_the_voice() {
        let mut key = key("Ada");
        assert_eq!(key.short_id(), "A828 3691 723D CDD4");
        assert_eq!(
            key.spoken(),
            ["0123 4567 89AB CDEF 0123", "4567 A828 3691 723D CDD4"]
        );
        key.fingerprint = "ABCD".to_string();
        assert_eq!(key.short_id(), "ABCD");
        assert_eq!(key.spoken(), ["ABCD"]);
        key.fingerprint.clear();
        assert_eq!(key.spoken(), Vec::<String>::new());
    }

    #[test]
    fn a_line_of_the_list_may_mean_a_key_in_several_ways() {
        use Strictness::{Loose, Strict};

        let key = key("Ada Example <ada@example.com>");
        for (line, loose, strict) in [
            ("0123456789ABCDEF01234567A8283691723DCDD4", true, true),
            (
                "0123 4567 89AB CDEF 0123  4567 A828 3691 723D CDD4",
                true,
                true,
            ),
            ("a8283691723dcdd4", true, true),
            ("0xA8283691723DCDD4!", true, true),
            ("ADA@example.com", true, true),
            ("<ada@example.com>", true, true),
            // Too little to go by when the key came from outside.
            ("723DCDD4", true, false),
            ("Ada", true, false),
            ("@example.com", true, false),
            // Another key.
            ("51C077E29B4F1A6D", false, false),
            ("ada@example.org", false, false),
            ("da@example.com", false, false),
            ("Nour", false, false),
            ("", false, false),
        ] {
            assert_eq!(
                (key.is_named_by(line, Loose), key.is_named_by(line, Strict)),
                (loose, strict),
                "{line}"
            );
        }
        // Without an address, a line that has none does not mean the key.
        assert!(!self::key("Ada").is_named_by("", Loose));
    }

    #[test]
    fn unescapes_colons_in_names() {
        assert_eq!(unescape("a\\x3ab"), "a:b");
        assert_eq!(unescape("plain"), "plain");
    }
}
