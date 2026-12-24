//! What `chjave log` says.

use super::Messages;
use crate::lang::Lang;

impl Messages {
    pub(super) fn log_about(&self) -> &'static str {
        self.pick(
            "Show what changed, when and by whom: in the store, a folder or an entry.",
            "Voir ce qui a changé, quand et par qui : dans le coffre, un dossier ou une entrée.",
        )
    }

    pub(super) fn log_examples(&self) -> Vec<(&'static str, &'static str)> {
        vec![
            (
                "chjave log",
                self.pick("the last changes", "les derniers changements"),
            ),
            (
                "chjave log mindlet/github",
                self.pick("the versions of an entry", "les versions d'une entrée"),
            ),
            (
                "chjave restore mindlet/github --to v3",
                self.pick("go back to one of them", "revenir à l'une d'elles"),
            ),
        ]
    }

    pub(super) fn log_option(&self, argument: &str) -> &'static str {
        match argument {
            "path" => self.pick(
                "an entry or a folder (the whole store without it)",
                "une entrée ou un dossier (tout le coffre sans lui)",
            ),
            "limit" => self.pick(
                "how many changes to show (20 for a folder or the store)",
                "combien de changements montrer (20 pour un dossier ou le coffre)",
            ),
            _ => "",
        }
    }

    pub fn log_no_history(&self) -> &'static str {
        self.pick(
            "This store has no history.",
            "Ce coffre n'a pas d'historique.",
        )
    }

    pub fn log_no_history_why(&self) -> &'static str {
        self.pick(
            "Git keeps it, and this folder is not a Git repository. To make it one: chjave init",
            "C'est Git qui le garde, et ce dossier n'est pas un dépôt Git. Pour en faire un : chjave init",
        )
    }

    pub fn log_nothing_yet(&self) -> &'static str {
        self.pick("Nothing changed yet.", "Rien n'a encore changé.")
    }

    pub fn log_versions(&self, n: usize) -> String {
        self.count(n, ("version", "versions"), ("version", "versions"))
    }

    pub fn log_current_mark(&self) -> &'static str {
        self.pick(" current ", " actuelle ")
    }

    pub fn log_deleted_mark(&self) -> &'static str {
        self.pick(" deleted ", " supprimée ")
    }

    pub fn log_to_go_back(&self) -> &'static str {
        self.pick("To go back to a version: ", "Pour revenir à une version : ")
    }

    pub fn log_to_bring_back(&self) -> &'static str {
        self.pick("To bring it back: ", "Pour la faire revenir : ")
    }

    pub fn log_older(&self) -> &'static str {
        self.pick("Older: ", "Plus ancien : ")
    }

    pub fn log_moved(&self, from: &str, to: &str) -> String {
        match self.lang {
            Lang::En => format!("{from} is now called {to}."),
            Lang::Fr => format!("{from} s'appelle maintenant {to}."),
        }
    }

    pub fn log_its_history(&self) -> &'static str {
        self.pick("Its history: ", "Son historique : ")
    }

    pub fn log_whole_store(&self) -> &'static str {
        self.pick("the whole store", "tout le coffre")
    }

    /// "edited: password, notes".
    pub fn log_with_fields(&self, what: &str, fields: &str) -> String {
        match self.lang {
            Lang::En => format!("{what}: {fields}"),
            Lang::Fr => format!("{what} : {fields}"),
        }
    }

    pub fn log_imported(&self, count: &str) -> String {
        match self.lang {
            Lang::En => format!("{count} entries imported"),
            Lang::Fr => format!("{count} entrées importées"),
        }
    }

    pub fn log_renamed(&self, from: &str, same_folder: bool) -> String {
        match (self.lang, same_folder) {
            (Lang::En, true) => format!("renamed from {from}"),
            (Lang::En, false) => format!("moved from {from}"),
            (Lang::Fr, true) => format!("renommé, était {from}"),
            (Lang::Fr, false) => format!("déplacé depuis {from}"),
        }
    }

    pub fn log_shared(&self, person: &str) -> String {
        match self.lang {
            Lang::En => format!("shared with {person}"),
            Lang::Fr => format!("partagé avec {person}"),
        }
    }

    pub fn log_unshared(&self, person: &str) -> String {
        match self.lang {
            Lang::En => format!("no longer shared with {person}"),
            Lang::Fr => format!("plus partagé avec {person}"),
        }
    }

    pub fn log_joined(&self, person: &str) -> String {
        match self.lang {
            Lang::En => format!("joined by {person}"),
            Lang::Fr => format!("rejoint par {person}"),
        }
    }

    pub fn log_brought_back(&self) -> &'static str {
        self.pick("brought back", "revenu")
    }
}
