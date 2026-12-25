//! What `chjave restore` says.

use chjave_core::dev::quote;

use super::Messages;
use crate::lang::Lang;

impl Messages {
    pub(super) fn restore_about(&self) -> &'static str {
        self.pick(
            "Go back to an old version of an entry, or bring back one that was deleted.",
            "Revenir à une ancienne version d'une entrée, ou en faire revenir une supprimée.",
        )
    }

    pub(super) fn restore_examples(&self) -> Vec<(&'static str, &'static str)> {
        vec![
            (
                "chjave restore mindlet/github",
                self.pick("choose a version", "choisir une version"),
            ),
            (
                "chjave restore mindlet/github --to v3",
                self.pick(
                    "this one: chjave log gives their numbers",
                    "celle-ci : chjave log donne leurs numéros",
                ),
            ),
            (
                "chjave restore mindlet/github --to v3 --field password",
                self.pick("its password only", "son mot de passe seulement"),
            ),
            (
                "chjave restore mindlet/heroku",
                self.pick(
                    "an entry or a folder that was deleted",
                    "une entrée ou un dossier supprimé",
                ),
            ),
        ]
    }

    pub(super) fn restore_option(&self, argument: &str) -> &'static str {
        match argument {
            "path" => self.pick(
                "the entry, still there or deleted; or a deleted folder",
                "l'entrée, encore là ou supprimée ; ou un dossier supprimé",
            ),
            "to" => self.pick(
                "the version: its number (v3) or the start of its commit",
                "la version : son numéro (v3) ou le début de son commit",
            ),
            "field" => self.pick(
                "bring back this field only (repeatable): password, username, url, otp, notes, env, expires",
                "ne ramener que ce champ (répétable) : password, username, url, otp, notes, env, expires",
            ),
            "yes" => self.pick(
                "do not ask to confirm (for scripts)",
                "ne pas demander de confirmer (pour les scripts)",
            ),
            _ => "",
        }
    }

    pub fn restore_only_one(&self, path: &str) -> String {
        match self.lang {
            Lang::En => format!("{path} has a single version: there is nothing to go back to."),
            Lang::Fr => format!("{path} n'a qu'une version : il n'y a rien à ramener."),
        }
    }

    pub fn restore_say_which(&self, path: &str) -> String {
        let path = quote(path);
        match self.lang {
            Lang::En => format!(
                "Without a terminal, say which version: chjave restore {path} --to v1 --yes"
            ),
            Lang::Fr => {
                format!("Sans terminal, dis quelle version : chjave restore {path} --to v1 --yes")
            }
        }
    }

    pub fn restore_no_version(&self, path: &str, wanted: &str, count: usize) -> String {
        let command = format!("chjave log {}", quote(path));
        match self.lang {
            Lang::En => format!(
                "{path} has no version “{wanted}”. It has {count}, from v1 to v{count}: {command}"
            ),
            Lang::Fr => format!(
                "{path} n'a pas de version « {wanted} ». Il y en a {count}, de v1 à v{count} : {command}"
            ),
        }
    }

    pub fn restore_no_field(&self, path: &str) -> String {
        match self.lang {
            Lang::En => format!("{path} was deleted: it comes back whole, without --field."),
            Lang::Fr => format!("{path} a été supprimé : il revient en entier, sans --field."),
        }
    }

    pub fn restore_folder_lost_nothing(&self, folder: &str) -> String {
        match self.lang {
            Lang::En => {
                format!("{folder} is a folder, and nothing was deleted with it. Name an entry.")
            }
            Lang::Fr => {
                format!("{folder} est un dossier, et rien n'a été supprimé avec. Donne une entrée.")
            }
        }
    }

    pub fn restore_folder_is_whole(&self, folder: &str) -> String {
        match self.lang {
            Lang::En => {
                format!("{folder} is a folder: it comes back whole, without --to nor --field.")
            }
            Lang::Fr => {
                format!("{folder} est un dossier : il revient en entier, sans --to ni --field.")
            }
        }
    }

    /// Before the reason why the rest did not follow.
    pub fn restore_some_back(&self, paths: &[String]) -> String {
        let paths = paths.join(", ");
        match self.lang {
            Lang::En => format!("Only these are back: {paths}"),
            Lang::Fr => format!("Seules celles-ci sont revenues : {paths}"),
        }
    }

    pub fn restore_same(&self, path: &str, number: usize) -> String {
        match self.lang {
            Lang::En => format!("{path} is already as in v{number}: nothing to restore."),
            Lang::Fr => format!("{path} est déjà comme dans la v{number} : rien à restaurer."),
        }
    }

    pub fn restore_title(&self, path: &str, date: &str) -> String {
        match self.lang {
            Lang::En => format!("You put {path} back as it was on {date}"),
            Lang::Fr => format!("Tu remets {path} comme le {date}"),
        }
    }

    pub fn word_by(&self, author: &str) -> String {
        match self.lang {
            Lang::En => format!("by {author}"),
            Lang::Fr => format!("par {author}"),
        }
    }

    pub fn restore_unchanged(&self) -> &'static str {
        self.pick("unchanged", "inchangé")
    }

    pub fn restore_none(&self) -> &'static str {
        self.pick("nothing", "rien")
    }

    /// A secret, told apart without showing it: by the version that wrote
    /// it.
    pub fn restore_the_one_of(&self, number: usize, date: &str, author: &str) -> String {
        match self.lang {
            Lang::En => format!("the one of v{number} ({date}, {author})"),
            Lang::Fr => format!("celui de la v{number} ({date}, {author})"),
        }
    }

    pub fn restore_nothing_lost(&self, current: usize) -> String {
        match self.lang {
            Lang::En => {
                format!("Nothing is lost: today's version stays in the history (v{current}).")
            }
            Lang::Fr => format!(
                "Rien n'est perdu : la version d'aujourd'hui reste dans l'historique (v{current})."
            ),
        }
    }

    pub fn restore_site_does_not_change(&self) -> &'static str {
        self.pick(
            "The site does not change: its password stays the one of today.",
            "Le site ne change pas : son mot de passe reste celui d'aujourd'hui.",
        )
    }

    pub fn restore_question(&self) -> &'static str {
        self.pick("Restore?", "Restaurer ?")
    }

    pub fn restored(&self, path: &str) -> String {
        match self.lang {
            Lang::En => format!("{path} restored"),
            Lang::Fr => format!("{path} restauré"),
        }
    }

    pub fn restore_now(&self, number: usize) -> String {
        match self.lang {
            Lang::En => format!("now v{number}"),
            Lang::Fr => format!("c'est maintenant la v{number}"),
        }
    }

    pub fn restore_to_undo(&self) -> &'static str {
        self.pick("To undo: ", "Pour annuler : ")
    }

    pub fn restore_a_version(&self) -> &'static str {
        self.pick(
            "To go back to one of its versions: ",
            "Pour revenir à une de ses versions : ",
        )
    }

    pub fn restore_is_back(&self, path: &str) -> String {
        match self.lang {
            Lang::En => format!("{path} is back"),
            Lang::Fr => format!("{path} est revenu"),
        }
    }

    pub fn restore_as_on(&self, date: &str, author: &str, number: usize) -> String {
        match self.lang {
            Lang::En => format!("As on {date}, by {author} (v{number})."),
            Lang::Fr => format!("Comme le {date}, par {author} (v{number})."),
        }
    }

    pub fn restore_not_for_you(&self) -> String {
        self.pick(
            "This version was not encrypted for your key.",
            "Cette version n'était pas chiffrée pour ta clé.",
        )
        .to_string()
    }

    pub fn restore_not_for_you_why(&self) -> String {
        self.pick(
            "Only those who could read it then can bring it back.",
            "Seules les personnes qui la lisaient alors peuvent la faire revenir.",
        )
        .to_string()
    }

    pub fn key_see_changes(&self) -> &'static str {
        self.pick("see what changes", "voir ce qui change")
    }
}
