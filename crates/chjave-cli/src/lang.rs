//! Which language to speak to the person.
//!
//! Only what a person reads is translated. Commands, options and JSON keys
//! stay in English whatever the language: a script must not break because
//! the Mac is in French.

use std::env;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    En,
    Fr,
}

impl Lang {
    /// Reads the language the way every Unix program does: `LC_ALL`, then
    /// `LC_MESSAGES`, then `LANG`. A Mac often sets none of them in a
    /// terminal: then, and only then, we ask the system which language the
    /// person chose in System Settings. English when nothing says otherwise.
    pub fn detect() -> Self {
        let from_environment = ["LC_ALL", "LC_MESSAGES", "LANG"]
            .into_iter()
            .find_map(|name| env::var(name).ok().filter(|value| !value.is_empty()));
        match from_environment {
            Some(locale) => Self::from_locale(&locale),
            None => system_language().map_or(Lang::En, |locale| Self::from_locale(&locale)),
        }
    }

    /// "fr_FR.UTF-8", "fr-FR" and "fr" are French. Everything else,
    /// including "C" and "POSIX", is English.
    pub fn from_locale(locale: &str) -> Self {
        let language = locale
            .split(['_', '-', '.', '@'])
            .next()
            .unwrap_or_default();
        if language.eq_ignore_ascii_case("fr") {
            Lang::Fr
        } else {
            Lang::En
        }
    }
}

/// The first language of System Settings › Language & Region, on a Mac.
#[cfg(target_os = "macos")]
fn system_language() -> Option<String> {
    let output = std::process::Command::new("/usr/bin/defaults")
        .args(["read", "-g", "AppleLanguages"])
        .stdin(std::process::Stdio::null())
        .output()
        .ok()?;
    first_of_list(&String::from_utf8_lossy(&output.stdout))
}

#[cfg(not(target_os = "macos"))]
fn system_language() -> Option<String> {
    None
}

/// `defaults` prints a list like `(\n    "fr-FR",\n    "en-FR"\n)`.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
fn first_of_list(text: &str) -> Option<String> {
    text.lines()
        .map(|line| line.trim().trim_end_matches(',').trim_matches('"'))
        .find(|line| !line.is_empty() && *line != "(" && *line != ")")
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_a_locale() {
        assert_eq!(Lang::from_locale("fr_FR.UTF-8"), Lang::Fr);
        assert_eq!(Lang::from_locale("fr-CA"), Lang::Fr);
        assert_eq!(Lang::from_locale("fr"), Lang::Fr);
        assert_eq!(Lang::from_locale("en_US.UTF-8"), Lang::En);
        assert_eq!(Lang::from_locale("C"), Lang::En);
        assert_eq!(Lang::from_locale("de_DE"), Lang::En);
        assert_eq!(Lang::from_locale("fro"), Lang::En);
    }

    #[test]
    fn reads_the_first_language_of_the_system_list() {
        assert_eq!(
            first_of_list("(\n    \"fr-FR\",\n    \"en-FR\"\n)\n").as_deref(),
            Some("fr-FR")
        );
        assert_eq!(first_of_list("(\n)\n"), None);
    }
}
