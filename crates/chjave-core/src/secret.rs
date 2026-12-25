//! What an entry holds once decrypted.
//!
//! `pass` stores free text. By convention the first line is the password,
//! and the lines below are `key: value` pairs, an `otpauth://` address for
//! two-factor codes, or plain notes. This module reads that text into named
//! fields, in any order, and writes it back.
//!
//! A secret for developers (an API key, a token) is an entry like any
//! other, with two more lines: `env: STRIPE_SECRET_KEY`, the variable a
//! program reads it from, and `expires: 2027-03-01`, the day it stops
//! working. `pass` shows them as two lines of notes: nothing breaks.

use std::fmt;

use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

/// The content of an entry. Wiped from memory when dropped.
#[derive(Clone, Default, PartialEq, Eq, Zeroize, ZeroizeOnDrop)]
pub struct Secret {
    pub password: String,
    pub username: Option<String>,
    pub url: Option<String>,
    /// The `otpauth://` address that two-factor codes are computed from.
    pub otp_uri: Option<String>,
    /// The environment variable a program reads the password from:
    /// `STRIPE_SECRET_KEY`. What makes an entry a secret for developers.
    pub env: Option<String>,
    /// The day the secret stops working, as written: `2027-03-01`.
    /// `crate::dev::Day` reads it.
    pub expires: Option<String>,
    /// Every other line, kept as written.
    pub notes: String,
}

/// The names people give to the username line, in several tools and languages.
const USERNAME_KEYS: &[&str] = &["username", "user", "login", "email", "identifiant"];
const URL_KEYS: &[&str] = &["url", "website", "site", "adresse"];
const OTP_KEYS: &[&str] = &["otpauth", "otp", "totp"];
const ENV_KEYS: &[&str] = &["env"];
const EXPIRES_KEYS: &[&str] = &["expires", "expiry", "expiration", "expire"];

impl Secret {
    /// Reads the decrypted text of an entry.
    pub fn parse(text: &str) -> Self {
        let mut lines = text.lines();
        // Field by field: a type that wipes itself on drop cannot be built
        // from the pieces of another one.
        let mut secret = Secret::default();
        secret.password = lines.next().unwrap_or_default().to_string();
        let mut notes = Vec::new();

        for line in lines {
            if line.trim_start().starts_with("otpauth://") && secret.otp_uri.is_none() {
                secret.otp_uri = Some(line.trim().to_string());
                continue;
            }
            if let Some((key, value)) = line.split_once(':') {
                let key = key.trim().to_lowercase();
                let value = value.trim();
                if !value.is_empty() {
                    if USERNAME_KEYS.contains(&key.as_str()) && secret.username.is_none() {
                        secret.username = Some(value.to_string());
                        continue;
                    }
                    if URL_KEYS.contains(&key.as_str()) && secret.url.is_none() {
                        secret.url = Some(value.to_string());
                        continue;
                    }
                    if ENV_KEYS.contains(&key.as_str()) && secret.env.is_none() {
                        secret.env = Some(value.to_string());
                        continue;
                    }
                    if EXPIRES_KEYS.contains(&key.as_str()) && secret.expires.is_none() {
                        secret.expires = Some(value.to_string());
                        continue;
                    }
                    if OTP_KEYS.contains(&key.as_str())
                        && value.starts_with("otpauth://")
                        && secret.otp_uri.is_none()
                    {
                        secret.otp_uri = Some(value.to_string());
                        continue;
                    }
                }
            }
            notes.push(line);
        }

        // Blank lines around the notes carry nothing.
        secret.notes = Zeroizing::new(notes.join("\n")).trim().to_string();
        secret
    }

    /// Writes the entry back as text, in one fixed order: password, username,
    /// address, variable, expiry, two-factor setup, notes. `pass` and
    /// `pass-otp` read it as is.
    pub fn to_text(&self) -> Zeroizing<String> {
        let mut lines = vec![("", self.password.as_str())];
        let fields = [
            ("username: ", &self.username),
            ("url: ", &self.url),
            ("env: ", &self.env),
            ("expires: ", &self.expires),
            // `pass-otp` looks for the address alone on its line.
            ("", &self.otp_uri),
        ];
        for (label, value) in fields {
            lines.extend(non_empty(value).map(|value| (label, value)));
        }
        let notes = self.notes.trim();
        if !notes.is_empty() {
            lines.push(("", notes));
        }
        // All its room at once: a text that grows moves, and leaves behind
        // copies that nothing wipes.
        let length = lines
            .iter()
            .map(|(label, value)| label.len() + value.len() + 1);
        let mut text = Zeroizing::new(String::with_capacity(length.sum()));
        for (label, value) in lines {
            text.push_str(label);
            text.push_str(value);
            text.push('\n');
        }
        text
    }

    /// The names of the fields that differ from `other`. Names only, never
    /// values: this is what the history of the store records, in clear.
    pub fn changed_fields(&self, other: &Secret) -> Vec<&'static str> {
        let mut changed = Vec::new();
        if self.password != other.password {
            changed.push("password");
        }
        if non_empty(&self.username) != non_empty(&other.username) {
            changed.push("username");
        }
        if non_empty(&self.url) != non_empty(&other.url) {
            changed.push("url");
        }
        if non_empty(&self.env) != non_empty(&other.env) {
            changed.push("env");
        }
        if non_empty(&self.expires) != non_empty(&other.expires) {
            changed.push("expires");
        }
        if non_empty(&self.otp_uri) != non_empty(&other.otp_uri) {
            changed.push("otp");
        }
        if self.notes.trim() != other.notes.trim() {
            changed.push("notes");
        }
        changed
    }

    pub fn has_otp(&self) -> bool {
        non_empty(&self.otp_uri).is_some()
    }

    /// The variable of a secret for developers, if it is one.
    pub fn env(&self) -> Option<&str> {
        non_empty(&self.env)
    }

    /// The expiry, as written, if there is one.
    pub fn expires(&self) -> Option<&str> {
        non_empty(&self.expires)
    }
}

fn non_empty(value: &Option<String>) -> Option<&str> {
    value.as_deref().map(str::trim).filter(|v| !v.is_empty())
}

/// Never prints the password or the two-factor secret, even in a debug log.
impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Secret")
            .field("password", &"<hidden>")
            .field("username", &self.username)
            .field("url", &self.url)
            .field("otp_uri", &self.otp_uri.as_ref().map(|_| "<hidden>"))
            .field("env", &self.env)
            .field("expires", &self.expires)
            .field("notes", &format_args!("{} characters", self.notes.len()))
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_fields_in_any_order() {
        let secret = Secret::parse(
            "hunter2\nurl: github.com\nrecovery codes: in the safe\n\
             otpauth://totp/GitHub:me?secret=JBSWY3DPEHPK3PXP\nLogin: me@example.com\n",
        );
        assert_eq!(secret.password, "hunter2");
        assert_eq!(secret.username.as_deref(), Some("me@example.com"));
        assert_eq!(secret.url.as_deref(), Some("github.com"));
        assert!(
            secret
                .otp_uri
                .as_deref()
                .unwrap()
                .starts_with("otpauth://totp/")
        );
        assert_eq!(secret.notes, "recovery codes: in the safe");
    }

    #[test]
    fn a_password_alone_is_an_entry() {
        let secret = Secret::parse("hunter2");
        assert_eq!(secret.password, "hunter2");
        assert_eq!(secret.username, None);
        assert_eq!(secret.to_text().as_str(), "hunter2\n");
    }

    #[test]
    fn reads_the_address_of_an_otp_line_with_a_key() {
        let secret = Secret::parse("pw\notpauth: otpauth://totp/x?secret=JBSWY3DPEHPK3PXP");
        assert_eq!(
            secret.otp_uri.as_deref(),
            Some("otpauth://totp/x?secret=JBSWY3DPEHPK3PXP")
        );
        assert!(secret.notes.is_empty());
    }

    #[test]
    fn writes_what_it_read() {
        let text = "hunter2\nusername: me\nurl: example.com\n\
                    otpauth://totp/x?secret=JBSWY3DPEHPK3PXP\nline one\nline two\n";
        let written = Secret::parse(text).to_text();
        assert_eq!(written.as_str(), text);
        // It never had to grow, which would leave copies in memory.
        assert_eq!(written.capacity(), written.len());
    }

    #[test]
    fn reads_and_writes_a_secret_for_developers() {
        let text = "sk_test_123\nEnv: STRIPE_SECRET_KEY\nexpires: 2027-03-01\nfor the shop\n";
        let secret = Secret::parse(text);
        assert_eq!(secret.password, "sk_test_123");
        assert_eq!(secret.env(), Some("STRIPE_SECRET_KEY"));
        assert_eq!(secret.expires(), Some("2027-03-01"));
        assert_eq!(secret.notes, "for the shop");
        assert_eq!(
            secret.to_text().as_str(),
            "sk_test_123\nenv: STRIPE_SECRET_KEY\nexpires: 2027-03-01\nfor the shop\n"
        );
        let mut other = secret.clone();
        other.expires = Some("2028-01-01".into());
        assert_eq!(other.changed_fields(&secret), ["expires"]);
    }

    #[test]
    fn keeps_a_url_with_a_scheme_whole() {
        let secret = Secret::parse("pw\nurl: https://example.com/login");
        assert_eq!(secret.url.as_deref(), Some("https://example.com/login"));
    }

    #[test]
    fn debug_output_hides_the_secrets() {
        let secret = Secret::parse("hunter2\notpauth://totp/x?secret=JBSWY3DPEHPK3PXP");
        let printed = format!("{secret:?}");
        assert!(!printed.contains("hunter2"));
        assert!(!printed.contains("JBSWY3DPEHPK3PXP"));
    }
}
