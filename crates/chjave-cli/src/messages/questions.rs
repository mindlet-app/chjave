//! What every command that asks for a yes says.

use super::Messages;

impl Messages {
    /// A script did not say yes to something that needs it.
    pub fn needs_yes(&self) -> String {
        self.pick(
            "Nothing was done: there is nobody to answer. Add --yes to confirm.",
            "Rien n'a été fait : il n'y a personne pour répondre. Ajoute --yes pour confirmer.",
        )
        .to_string()
    }

    pub fn nothing_changed(&self) -> &'static str {
        self.pick("Nothing was changed.", "Rien n'a été changé.")
    }
}
