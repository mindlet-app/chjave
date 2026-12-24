//! What is said of the spaces: the folders with a repository of their own.

use super::Messages;
use crate::lang::Lang;

impl Messages {
    /// The part of the store no space holds.
    pub fn space_personal(&self) -> &'static str {
        self.pick("personal", "personnel")
    }

    pub fn space_here_only(&self) -> String {
        match self.lang {
            Lang::En => format!("on {} only", self.here()),
            Lang::Fr => format!("sur {} seulement", self.here()),
        }
    }

    /// `is_partial` when the other repositories were synced.
    pub fn not_synced(&self, spaces: &[String], is_partial: bool) -> String {
        let names = spaces.join(", ");
        match (self.lang, is_partial) {
            (Lang::En, false) => format!("Not synced: {names}."),
            (Lang::En, true) => format!("Not synced: {names}. The rest is."),
            (Lang::Fr, false) => format!("Pas synchronisé : {names}."),
            (Lang::Fr, true) => format!("Pas synchronisé : {names}. Le reste l'est."),
        }
    }

    pub fn space_to_leave(&self) -> String {
        match self.lang {
            Lang::En => format!("To take it off {}: ", self.here()),
            Lang::Fr => format!("Pour l'enlever de {} : ", self.here()),
        }
    }

    /// Where a sync went, when it is more than one place.
    pub fn repositories(&self, count: usize) -> String {
        match self.lang {
            Lang::En => format!("{count} repositories"),
            Lang::Fr => format!("{count} dépôts"),
        }
    }
}
