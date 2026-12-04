//! What an entry holds once decrypted.
//!
//! `pass` stores free text. By convention the first line is the password,
//! and the lines below are `key: value` pairs, an `otpauth://` address for
//! two-factor codes, or plain notes. This module reads that text into named
//! fields, in any order, and writes it back.

use std::fmt;

use zeroize::{Zeroize, ZeroizeOnDrop};

/// The content of an entry. Wiped from memory when dropped.
#[derive(Clone, Default, PartialEq, Eq, Zeroize, ZeroizeOnDrop)]
pub struct Secret {
    pub password: String,
    pub username: Option<String>,
    pub url: Option<String>,
    /// The `otpauth://` address that two-factor codes are computed from.
    pub otp_uri: Option<String>,
    /// Every other line, kept as written.
    pub notes: String,
}

/// The names people give to the username line, in several tools and languages.
const USERNAME_KEYS: &[&str] = &["username", "user", "login", "email", "identifiant"];
const URL_KEYS: &[&str] = &["url", "website", "site", "adresse"];
const OTP_KEYS: &[&str] = &["otpauth", "otp", "totp"];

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
        secret.notes = notes.join("\n").trim().to_string();
        secret
    }

    /// Writes the entry back as text, in one fixed order: password, username,
    /// address, two-factor setup, notes. `pass` and `pass-otp` read it as is.
    pub fn to_text(&self) -> String {
        let mut text = String::new();
        text.push_str(&self.password);
        text.push('\n');
        if let Some(username) = non_empty(&self.username) {
            text.push_str(&format!("username: {username}\n"));
        }
        if let Some(url) = non_empty(&self.url) {
            text.push_str(&format!("url: {url}\n"));
        }
        if let Some(otp_uri) = non_empty(&self.otp_uri) {
            text.push_str(otp_uri);
            text.push('\n');
        }
        if !self.notes.trim().is_empty() {
            text.push_str(self.notes.trim());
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
        assert_eq!(secret.to_text(), "hunter2\n");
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
        assert_eq!(Secret::parse(text).to_text(), text);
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
