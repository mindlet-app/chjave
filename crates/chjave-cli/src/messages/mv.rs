//! What `chjave mv` says.

use super::Messages;
use crate::lang::Lang;

impl Messages {
    pub(super) fn mv_about(&self) -> &'static str {
        self.pick(
            "Rename or move an entry, or a whole folder.",
            "Renommer ou déplacer une entrée, ou un dossier entier.",
        )
    }

    pub(super) fn mv_examples(&self) -> Vec<(&'static str, &'static str)> {
        vec![
            (
                "chjave mv perso/notion mindlet/",
                self.pick("move an entry to a folder", "ranger une entrée ailleurs"),
            ),
            (
                "chjave mv mindlet/gh mindlet/github",
                self.pick("give it another name", "lui donner un autre nom"),
            ),
            (
                "chjave mv clients/ archive/clients",
                self.pick("move a folder", "déplacer un dossier"),
            ),
        ]
    }

    pub(super) fn mv_option(&self, argument: &str) -> &'static str {
        match argument {
            "from" => self.pick(
                "the entry or folder to move (clients/ is always the folder)",
                "l'entrée ou le dossier à déplacer (clients/ désigne toujours le dossier)",
            ),
            "to" => self.pick(
                "its new name; a folder that exists, or ends with /, receives it",
                "son nouveau nom ; un dossier qui existe, ou finit par /, le reçoit",
            ),
            "yes" => self.pick(
                "do not ask when other people will read the entry",
                "ne rien demander quand d'autres personnes liront l'entrée",
            ),
            _ => "",
        }
    }

    pub fn label_path(&self) -> &'static str {
        self.pick("path", "chemin")
    }

    pub fn mv_same(&self, path: &str) -> String {
        match self.lang {
            Lang::En => format!("{path} is already there: nothing to move."),
            Lang::Fr => format!("{path} est déjà là : rien à déplacer."),
        }
    }

    pub fn mv_inside_itself(&self, folder: &str) -> String {
        match self.lang {
            Lang::En => format!("{folder} cannot go inside itself."),
            Lang::Fr => format!("{folder} ne peut pas aller dans lui-même."),
        }
    }

    /// "this entry", "these 3 entries".
    fn these_entries(&self, n: usize) -> String {
        match (self.lang, n) {
            (Lang::En, 1) => "this entry".to_string(),
            (Lang::En, n) => format!("these {n} entries"),
            (Lang::Fr, 1) => "cette entrée".to_string(),
            (Lang::Fr, n) => format!("ces {n} entrées"),
        }
    }

    pub fn mv_gained(&self, names: &[String], entries: usize) -> String {
        let (who, what) = (self.list(names), self.these_entries(entries));
        match self.lang {
            Lang::En => format!("{who} will be able to read {what}."),
            Lang::Fr if names.len() == 1 => format!("{who} pourra lire {what}."),
            Lang::Fr => format!("{who} pourront lire {what}."),
        }
    }

    pub fn mv_lost(&self, names: &[String], entries: usize) -> String {
        let (who, what) = (self.list(names), self.these_entries(entries));
        match self.lang {
            Lang::En => format!("{who} will no longer be able to read {what}."),
            Lang::Fr if names.len() == 1 => format!("{who} ne pourra plus lire {what}."),
            Lang::Fr => format!("{who} ne pourront plus lire {what}."),
        }
    }

    pub fn mv_locked_out(&self, entries: usize) -> String {
        let what = self.these_entries(entries);
        match self.lang {
            Lang::En => format!(
                "You will not be able to read {what} any more: that folder is not encrypted for your key."
            ),
            Lang::Fr => format!(
                "Tu ne pourras plus lire {what} : ce dossier n'est pas chiffré pour ta clé."
            ),
        }
    }

    pub fn mv_lost_keep_the_past(&self) -> &'static str {
        self.pick(
            "Whoever loses access still opens the old versions, in the history of the repository.",
            "Qui perd l'accès ouvre toujours les anciennes versions, dans l'historique du dépôt.",
        )
    }

    /// "" is the store itself.
    pub fn mv_changes_repository(&self, from: &str, to: &str, entries: usize) -> String {
        let place = |space: &str| match self.lang {
            _ if space.is_empty() => self.pick("your own store", "ton propre coffre").to_string(),
            Lang::En => format!("the space {space}"),
            Lang::Fr => format!("l'espace {space}"),
        };
        let (from, to) = (place(from), place(to));
        match (self.lang, entries) {
            (Lang::En, 1) => format!("This entry goes from {from} to {to}."),
            (Lang::En, n) => format!("These {n} entries go from {from} to {to}."),
            (Lang::Fr, 1) => format!("Cette entrée passe de {from} à {to}."),
            (Lang::Fr, n) => format!("Ces {n} entrées passent de {from} à {to}."),
        }
    }

    pub fn mv_name_is_seen(&self, space: &str) -> String {
        match self.lang {
            Lang::En => format!("Whoever has the repository of {space} sees the new name."),
            Lang::Fr => format!("Qui a le dépôt de {space} voit le nouveau nom."),
        }
    }

    /// `from` is the space it leaves, "" for the store itself.
    pub fn mv_leaves_its_past(&self, from: &str, entries: usize) -> String {
        let (en, fr) = match entries {
            1 => (
                "The old name and the old versions stay",
                "L'ancien nom et les anciennes versions restent",
            ),
            _ => (
                "The old names and the old versions stay",
                "Les anciens noms et les anciennes versions restent",
            ),
        };
        match self.lang {
            Lang::En if from.is_empty() => format!("{en} in the history of your own store."),
            Lang::En => format!("{en} in the history of {from}, for whoever could read them."),
            Lang::Fr if from.is_empty() => {
                format!("{fr} dans l'historique de ton propre coffre.")
            }
            Lang::Fr => format!("{fr} dans l'historique de {from}, pour qui pouvait les lire."),
        }
    }

    /// `is_encrypted_again` when somebody gains or loses it.
    pub fn mv_question(&self, gained: &[String], is_encrypted_again: bool) -> String {
        if !is_encrypted_again {
            return self.pick("Move it?", "Déplacer ?").to_string();
        }
        let who = self.list(gained);
        match self.lang {
            Lang::En if gained.is_empty() => "Move, and encrypt again?".to_string(),
            Lang::Fr if gained.is_empty() => "Déplacer, et chiffrer à nouveau ?".to_string(),
            Lang::En => format!("Move, and encrypt for {who} too?"),
            Lang::Fr => format!("Déplacer, et chiffrer pour {who} aussi ?"),
        }
    }

    /// "encrypted for 2 people".
    pub fn for_people(&self, n: usize) -> String {
        let people = self.people(n);
        match self.lang {
            Lang::En => format!("encrypted for {people}"),
            Lang::Fr => format!("chiffré pour {people}"),
        }
    }

    pub fn people(&self, n: usize) -> String {
        self.count(n, ("person", "people"), ("personne", "personnes"))
    }

    pub fn moved(&self, from: &str, to: &str, same_folder: bool) -> String {
        match (self.lang, same_folder) {
            (Lang::En, true) => format!("{from} renamed to {to}"),
            (Lang::En, false) => format!("{from} moved to {to}"),
            (Lang::Fr, true) => format!("{from} renommé en {to}"),
            (Lang::Fr, false) => format!("{from} déplacé vers {to}"),
        }
    }
}
