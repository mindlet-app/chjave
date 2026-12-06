//! Two-factor codes (TOTP, RFC 6238).
//!
//! A site gives a secret once, inside an `otpauth://` address. From that
//! secret and the current time, both sides compute the same short code,
//! which changes every 30 seconds. Nothing travels over the network.

use data_encoding::BASE32_NOPAD;
use hmac::{Hmac, KeyInit, Mac};
use percent_encoding::{AsciiSet, NON_ALPHANUMERIC, percent_decode_str, utf8_percent_encode};
use sha1::Sha1;
use sha2::{Sha256, Sha512};
use zeroize::{Zeroize, ZeroizeOnDrop};

use crate::error::{Error, Result};

/// The hash a site asks for. Nearly all of them use SHA-1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Zeroize)]
pub enum Algorithm {
    Sha1,
    Sha256,
    Sha512,
}

/// A two-factor setup, ready to compute codes.
#[derive(Clone, Zeroize, ZeroizeOnDrop)]
pub struct Totp {
    secret: Vec<u8>,
    algorithm: Algorithm,
    digits: u32,
    period: u64,
    /// The site, as it names itself: "GitHub".
    pub issuer: Option<String>,
    /// The account on that site: "me@example.com".
    pub account: Option<String>,
}

/// A code, and how long it stays valid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Code {
    pub code: String,
    /// Seconds before the code changes.
    pub remaining: u64,
    /// How long each code lives, usually 30 seconds.
    pub period: u64,
}

impl Totp {
    /// Reads an `otpauth://totp/…` address.
    pub fn from_uri(uri: &str) -> Result<Self> {
        let invalid = |reason: &str| Error::InvalidOtp {
            reason: reason.to_string(),
        };
        let rest = uri
            .trim()
            .strip_prefix("otpauth://")
            .ok_or_else(|| invalid("the address does not start with otpauth://"))?;
        let (kind_and_label, query) = rest.split_once('?').unwrap_or((rest, ""));
        let (kind, label) = kind_and_label
            .split_once('/')
            .unwrap_or((kind_and_label, ""));
        if !kind.eq_ignore_ascii_case("totp") {
            return Err(invalid("only time-based codes (totp) are supported"));
        }

        // The label is "Issuer:account" or just "account".
        let label = decode(label);
        let (mut issuer, account) = match label.split_once(':') {
            Some((issuer, account)) => {
                (Some(issuer.trim().to_string()), account.trim().to_string())
            }
            None => (None, label.trim().to_string()),
        };

        let mut totp = Totp {
            secret: Vec::new(),
            algorithm: Algorithm::Sha1,
            digits: 6,
            period: 30,
            issuer: None,
            account: Some(account).filter(|account| !account.is_empty()),
        };
        for pair in query.split('&').filter(|pair| !pair.is_empty()) {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            let value = decode(value);
            match key.to_ascii_lowercase().as_str() {
                "secret" => totp.secret = decode_secret(&value)?,
                "issuer" => issuer = Some(value),
                "algorithm" => {
                    totp.algorithm = match value.to_ascii_uppercase().as_str() {
                        "SHA1" => Algorithm::Sha1,
                        "SHA256" => Algorithm::Sha256,
                        "SHA512" => Algorithm::Sha512,
                        _ => return Err(invalid("unknown algorithm")),
                    }
                }
                "digits" => {
                    totp.digits = value
                        .parse()
                        .ok()
                        .filter(|digits| (6..=8).contains(digits))
                        .ok_or_else(|| invalid("digits must be 6, 7 or 8"))?
                }
                "period" => {
                    totp.period = value
                        .parse()
                        .ok()
                        .filter(|period| *period > 0)
                        .ok_or_else(|| invalid("period must be a positive number"))?
                }
                _ => {}
            }
        }
        if totp.secret.is_empty() {
            return Err(invalid("the secret is missing"));
        }
        totp.issuer = issuer.filter(|issuer| !issuer.is_empty());
        Ok(totp)
    }

    /// The code that is valid at `unix_seconds`.
    pub fn code_at(&self, unix_seconds: u64) -> Code {
        let counter = (unix_seconds / self.period).to_be_bytes();
        let hash = match self.algorithm {
            Algorithm::Sha1 => sign::<Hmac<Sha1>>(&self.secret, &counter),
            Algorithm::Sha256 => sign::<Hmac<Sha256>>(&self.secret, &counter),
            Algorithm::Sha512 => sign::<Hmac<Sha512>>(&self.secret, &counter),
        };

        // "Dynamic truncation" (RFC 4226): the last 4 bits of the hash say
        // where to read 31 bits, and the code is their last digits.
        let offset = (hash[hash.len() - 1] & 0x0f) as usize;
        let number = u32::from_be_bytes([
            hash[offset] & 0x7f,
            hash[offset + 1],
            hash[offset + 2],
            hash[offset + 3],
        ]);
        let code = number % 10u32.pow(self.digits);

        Code {
            code: format!("{code:0width$}", width = self.digits as usize),
            remaining: self.period - unix_seconds % self.period,
            period: self.period,
        }
    }
}

/// What a name may keep as it is in an address: letters, digits, `-._~`.
const ENCODED: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'.')
    .remove(b'_')
    .remove(b'~');

/// What a person pastes when a site turns on two-factor codes: the
/// `otpauth://` address hidden in the QR code, or the secret printed under
/// it ("Can't scan the code? Enter this key"). Gives back an address that
/// works, built from `issuer`, the name of the entry, when only the secret
/// came.
pub fn address(text: &str, issuer: &str) -> Result<String> {
    let text = text.trim();
    if text.starts_with("otpauth-migration://") {
        // The export of Google Authenticator: several accounts, encoded.
        return Err(Error::InvalidOtp {
            reason: "an export of Google Authenticator, not the address of one account".to_string(),
        });
    }
    if text.starts_with("otpauth://") {
        Totp::from_uri(text)?;
        return Ok(text.to_string());
    }
    let secret = clean_secret(text);
    // 16 letters of base 32 are 80 bits, the least any site gives. A code
    // of 6 digits typed by mistake is never taken for a secret.
    if secret.len() < 16 {
        return Err(Error::InvalidOtp {
            reason: "too short to be a secret".to_string(),
        });
    }
    decode_secret(&secret)?;
    let issuer = issuer.trim();
    if issuer.is_empty() {
        return Ok(format!("otpauth://totp/?secret={secret}"));
    }
    let name = utf8_percent_encode(issuer, ENCODED);
    Ok(format!(
        "otpauth://totp/{name}?secret={secret}&issuer={name}"
    ))
}

fn sign<M: Mac + KeyInit>(key: &[u8], message: &[u8]) -> Vec<u8> {
    // An HMAC accepts a key of any length, so this cannot fail.
    let mut mac = <M as KeyInit>::new_from_slice(key).expect("HMAC accepts any key length");
    mac.update(message);
    mac.finalize().into_bytes().to_vec()
}

/// Sites print the secret in base 32, often in lower case, with spaces.
fn decode_secret(text: &str) -> Result<Vec<u8>> {
    let cleaned = clean_secret(text);
    BASE32_NOPAD
        .decode(cleaned.as_bytes())
        .map_err(|_| Error::InvalidOtp {
            reason: "the secret is not valid base 32".to_string(),
        })
}

fn clean_secret(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_whitespace() && *c != '-' && *c != '=')
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

fn decode(text: &str) -> String {
    percent_decode_str(text).decode_utf8_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The secrets of the RFC 6238 test vectors, in base 32.
    const SHA1: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";
    const SHA256: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZA";
    const SHA512: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQGEZDGNA";

    fn code(secret: &str, algorithm: &str, time: u64) -> String {
        let uri = format!("otpauth://totp/x?secret={secret}&algorithm={algorithm}&digits=8");
        Totp::from_uri(&uri).unwrap().code_at(time).code
    }

    #[test]
    fn matches_the_rfc_6238_vectors() {
        assert_eq!(code(SHA1, "SHA1", 59), "94287082");
        assert_eq!(code(SHA256, "SHA256", 59), "46119246");
        assert_eq!(code(SHA512, "SHA512", 59), "90693936");
        assert_eq!(code(SHA1, "SHA1", 1111111109), "07081804");
        assert_eq!(code(SHA256, "SHA256", 1234567890), "91819424");
        assert_eq!(code(SHA512, "SHA512", 20000000000), "47863826");
    }

    #[test]
    fn six_digits_and_thirty_seconds_by_default() {
        let totp = Totp::from_uri("otpauth://totp/x?secret=JBSWY3DPEHPK3PXP").unwrap();
        let code = totp.code_at(65);
        assert_eq!(code.code.len(), 6);
        assert_eq!(code.period, 30);
        assert_eq!(code.remaining, 25);
    }

    #[test]
    fn reads_the_issuer_and_the_account() {
        let totp = Totp::from_uri(
            "otpauth://totp/GitHub:me%40example.com?secret=jbsw y3dp ehpk 3pxp&issuer=GitHub",
        )
        .unwrap();
        assert_eq!(totp.issuer.as_deref(), Some("GitHub"));
        assert_eq!(totp.account.as_deref(), Some("me@example.com"));
    }

    #[test]
    fn refuses_what_it_cannot_compute() {
        assert!(Totp::from_uri("https://example.com").is_err());
        assert!(Totp::from_uri("otpauth://hotp/x?secret=JBSWY3DPEHPK3PXP").is_err());
        assert!(Totp::from_uri("otpauth://totp/x").is_err());
        assert!(Totp::from_uri("otpauth://totp/x?secret=not base 32 !").is_err());
    }

    #[test]
    fn takes_the_secret_alone() {
        let uri = address("jbsw y3dp ehpk 3pxp", "Digital Ocean").unwrap();
        assert_eq!(
            uri,
            "otpauth://totp/Digital%20Ocean?secret=JBSWY3DPEHPK3PXP&issuer=Digital%20Ocean"
        );
        let totp = Totp::from_uri(&uri).unwrap();
        assert_eq!(totp.issuer.as_deref(), Some("Digital Ocean"));
        let alone = Totp::from_uri("otpauth://totp/x?secret=JBSWY3DPEHPK3PXP").unwrap();
        assert_eq!(totp.code_at(59), alone.code_at(59));
        assert_eq!(
            address("JBSWY3DPEHPK3PXP", "digitalocean.com").unwrap(),
            "otpauth://totp/digitalocean.com?secret=JBSWY3DPEHPK3PXP&issuer=digitalocean.com"
        );
        assert_eq!(
            address("JBSWY3DPEHPK3PXP", " ").unwrap(),
            "otpauth://totp/?secret=JBSWY3DPEHPK3PXP"
        );
    }

    #[test]
    fn keeps_an_address_as_it_came() {
        let uri = "otpauth://totp/GitHub:me?secret=JBSWY3DPEHPK3PXP&issuer=GitHub";
        assert_eq!(address(&format!("  {uri}\n"), "ignored").unwrap(), uri);
    }

    #[test]
    fn refuses_what_is_not_a_secret() {
        assert!(address("482913", "x").is_err());
        assert!(address("mot de passe 0189 !", "x").is_err());
        assert!(address("otpauth-migration://offline?data=abc", "x").is_err());
        assert!(address("otpauth://totp/x", "x").is_err());
        assert!(address("", "x").is_err());
    }

    #[test]
    fn reads_the_address_a_qr_code_holds() {
        // The shape DigitalOcean gives, every parameter spelled out.
        let uri = "otpauth://totp/Exemple%20Cloud:camille%40exemple.fr?algorithm=SHA1&digits=6&issuer=Exemple%20Cloud&period=30&secret=JBSWY3DPEHPK3PXP";
        assert_eq!(address(uri, "ignored").unwrap(), uri);
        let totp = Totp::from_uri(uri).unwrap();
        assert_eq!(totp.issuer.as_deref(), Some("Exemple Cloud"));
        assert_eq!(totp.account.as_deref(), Some("camille@exemple.fr"));
        let short = Totp::from_uri("otpauth://totp/x?secret=JBSWY3DPEHPK3PXP").unwrap();
        assert_eq!(totp.code_at(1_000_000), short.code_at(1_000_000));
    }
}
