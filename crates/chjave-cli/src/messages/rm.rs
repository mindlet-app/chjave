//! What `chjave rm` says.

use chjave_core::dev::quote;

use super::Messages;
use crate::lang::Lang;

impl Messages {
    pub(super) fn rm_about(&self) -> &'static str {
        self.pick(
            "Delete an entry, or a whole folder with -r.",
            "Supprimer une entrée, ou un dossier entier avec -r.",
        )
    }

    pub(super) fn rm_examples(&self) -> Vec<(&'static str, &'static str)> {
        vec![
            (
                "chjave rm mindlet/heroku",
                self.pick("delete an entry", "supprimer une entrée"),
            ),
            (
                "chjave rm -r clients/aurore",
                self.pick(
                    "a folder: its name is asked to confirm",
                    "un dossier : son nom est demandé pour confirmer",
                ),
            ),
            (
                "chjave restore mindlet/heroku",
                self.pick("bring it back", "la faire revenir"),
            ),
        ]
    }

    pub(super) fn rm_option(&self, argument: &str) -> &'static str {
        match argument {
            "path" => self.pick(
                "the entry or folder to delete",
                "l'entrée ou le dossier à supprimer",
            ),
            "recursive" => self.pick(
                "delete a folder, with everything in it",
                "supprimer un dossier, avec tout ce qu'il contient",
            ),
            "yes" => self.pick(
                "do not ask to confirm (for scripts)",
                "ne pas demander de confirmer (pour les scripts)",
            ),
            _ => "",
        }
    }

    /// ", for you and for Camille": nothing when nobody else reads it.
    pub(super) fn for_you_and(&self, others: &[String]) -> String {
        let who = self.list(others);
        match self.lang {
            _ if others.is_empty() => String::new(),
            Lang::En => format!(", for you and for {who}"),
            Lang::Fr => format!(", pour toi et pour {who}"),
        }
    }

    pub fn rm_will_delete(&self, path: &str, others: &[String]) -> String {
        let who = self.for_you_and(others);
        match self.lang {
            Lang::En => format!("You are about to delete {path}{who}."),
            Lang::Fr => format!("Tu vas supprimer {path}{who}."),
        }
    }

    pub fn rm_will_delete_folder(&self, folder: &str, n: usize, others: &[String]) -> String {
        let (entries, who) = (self.entries(n), self.for_you_and(others));
        match self.lang {
            Lang::En => format!("You are about to delete the folder {folder}, {entries}{who}."),
            Lang::Fr => format!("Tu vas supprimer le dossier {folder}, {entries}{who}."),
        }
    }

    pub fn rm_history_keeps(&self) -> &'static str {
        self.pick(
            "The history keeps the last version. To bring it back:",
            "L'historique garde la dernière version. Pour la faire revenir :",
        )
    }

    pub fn rm_history_keeps_all(&self) -> &'static str {
        self.pick(
            "The history keeps them. To bring them all back:",
            "L'historique les garde. Pour tout faire revenir :",
        )
    }

    pub fn rm_no_way_back(&self) -> &'static str {
        self.pick(
            "This store has no history: nothing will bring it back.",
            "Ce coffre n'a pas d'historique : rien ne fera revenir ce qui part.",
        )
    }

    pub fn rm_if_it_leaked(&self) -> &'static str {
        self.pick(
            "If this password leaked, change it on the site too.",
            "Si ce mot de passe a fui, change-le aussi sur le site.",
        )
    }

    pub fn rm_question(&self, path: &str) -> String {
        match self.lang {
            Lang::En => format!("Delete {path}?"),
            Lang::Fr => format!("Supprimer {path} ?"),
        }
    }

    pub fn rm_type_the_name(&self, folder: &str) -> String {
        match self.lang {
            Lang::En => format!("To delete everything, type the name of the folder ({folder}):"),
            Lang::Fr => format!("Pour tout supprimer, tape le nom du dossier ({folder}) :"),
        }
    }

    pub fn rm_done(&self, path: &str) -> String {
        match self.lang {
            Lang::En => format!("{path} deleted"),
            Lang::Fr => format!("{path} supprimé"),
        }
    }

    pub fn rm_is_a_folder(&self, folder: &str, n: usize) -> String {
        let entries = self.entries(n);
        match self.lang {
            Lang::En => format!("{folder} is a folder, with {entries}. Nothing was deleted."),
            Lang::Fr => format!("{folder} est un dossier, avec {entries}. Rien n'a été supprimé."),
        }
    }

    /// `space` is the folder itself, or one inside it.
    pub fn rm_is_a_space(&self, folder: &str, space: &str) -> String {
        match self.lang {
            Lang::En if folder == space => {
                format!("{folder} is a space, shared with its own repository. Nothing was deleted.")
            }
            Lang::En => format!("{folder} holds the space {space}. Nothing was deleted."),
            Lang::Fr if folder == space => {
                format!(
                    "{folder} est un espace, partagé avec son propre dépôt. Rien n'a été supprimé."
                )
            }
            Lang::Fr => format!("{folder} contient l'espace {space}. Rien n'a été supprimé."),
        }
    }

    /// "3 others", at the end of a list cut short.
    pub fn and_others(&self, n: usize) -> String {
        self.count(n, ("other", "others"), ("autre", "autres"))
    }

    pub fn rm_needs_recursive(&self, folder: &str, names: &[String]) -> String {
        let command = format!("chjave rm -r {}", quote(folder));
        let what = if names.is_empty() {
            String::new()
        } else {
            format!("{}. ", self.list(names))
        };
        match self.lang {
            Lang::En => format!("{what}To delete it all: {command}"),
            Lang::Fr => format!("{what}Pour tout supprimer : {command}"),
        }
    }
}
