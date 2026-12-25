//! What `chjave edit` says.

use chjave_core::dev::quote;

use super::Messages;
use crate::lang::Lang;

impl Messages {
    pub(super) fn edit_about(&self) -> &'static str {
        self.pick(
            "Change an entry: on a card in a terminal, from options in a script.",
            "Modifier une entrée : sur sa fiche dans un terminal, par des options dans un script.",
        )
    }

    pub(super) fn edit_examples(&self) -> Vec<(&'static str, &'static str)> {
        vec![
            (
                "chjave edit mindlet/ovh",
                self.pick("the card, field by field", "la fiche, champ par champ"),
            ),
            (
                "chjave edit mindlet/ovh --gen -c",
                self.pick("a new password, copied", "un nouveau mot de passe, copié"),
            ),
            (
                "chjave edit mindlet/ovh --user ops@example.com --url ''",
                self.pick(
                    "one field changed, one taken away",
                    "un champ changé, un autre retiré",
                ),
            ),
            (
                "… | chjave edit mindlet/ovh --password-stdin",
                self.pick(
                    "a password you already have",
                    "un mot de passe que tu as déjà",
                ),
            ),
        ]
    }

    pub(super) fn edit_option(&self, argument: &str) -> &'static str {
        match argument {
            "path" => self.pick(
                "the entry, such as mindlet/github",
                "l'entrée, par exemple mindlet/github",
            ),
            "user" => self.pick(
                "the new username ('' takes it away)",
                "le nouvel identifiant ('' le retire)",
            ),
            "url" => self.pick(
                "the new address of the site ('' takes it away)",
                "la nouvelle adresse du site ('' la retire)",
            ),
            "gen" => self.pick("generate a new password", "générer un nouveau mot de passe"),
            "password_stdin" => self.pick(
                "read the password from the first line of the standard input",
                "lire le mot de passe sur la première ligne de l'entrée standard",
            ),
            "otp_stdin" => self.pick(
                "read the otpauth:// address, or the secret alone, from the next line",
                "lire l'adresse otpauth://, ou la clé secrète seule, sur la ligne suivante",
            ),
            "no_otp" => self.pick("take the 2FA code away", "retirer le code 2FA"),
            "env" => self.pick(
                "the variable programs read it from ('' takes it away)",
                "la variable où les programmes le lisent ('' la retire)",
            ),
            "expires" => self.pick(
                "the day it stops working, such as 2027-03-01 ('' takes it away)",
                "le jour où il cesse de marcher, par exemple 2027-03-01 ('' le retire)",
            ),
            "notes_stdin" => self.pick(
                "replace the notes with the lines left on the standard input",
                "remplacer les notes par les lignes qui restent sur l'entrée standard",
            ),
            "clip" => self.pick(
                "copy the password once the entry is saved",
                "copier le mot de passe une fois l'entrée enregistrée",
            ),
            _ => "",
        }
    }

    /// The name of a field in a list of changes: "password, expiry".
    /// `field` is the name the history keeps, the same in every language.
    pub fn changed_field(&self, field: &str) -> &'static str {
        match field {
            "password" => self.label_password(),
            "username" => self.label_username(),
            "url" => self.label_url(),
            "otp" => self.label_otp(),
            "env" => self.label_env(),
            "expires" => self.pick("expiry", "expiration"),
            "notes" => self.label_notes(),
            _ => "?",
        }
    }

    pub fn edited(&self, path: &str) -> String {
        match self.lang {
            Lang::En => format!("{path} edited"),
            Lang::Fr => format!("{path} modifié"),
        }
    }

    pub fn edit_same(&self, path: &str) -> String {
        match self.lang {
            Lang::En => format!("{path} is as it was: nothing to save."),
            Lang::Fr => format!("{path} n'a pas changé : rien à enregistrer."),
        }
    }

    pub fn edit_new_password_copied(&self) -> &'static str {
        self.pick("New password copied", "Nouveau mot de passe copié")
    }

    pub fn edit_kept_in_history(&self) -> &'static str {
        self.pick(
            "The previous version stays in the history: ",
            "La version d'avant reste dans l'historique : ",
        )
    }

    pub fn edit_nothing_said(&self, path: &str) -> String {
        let path = quote(path);
        match self.lang {
            Lang::En => format!(
                "Without a terminal, say what to change: chjave edit {path} --user ops@example.com"
            ),
            Lang::Fr => format!(
                "Sans terminal, dis ce qui change : chjave edit {path} --user ops@example.com"
            ),
        }
    }

    pub fn edit_stdin_is_terminal(&self) -> String {
        self.pick(
            "--password-stdin, --otp-stdin and --notes-stdin read the standard input: give it through a pipe or a file.",
            "--password-stdin, --otp-stdin et --notes-stdin lisent l'entrée standard : donne-la par un pipe ou un fichier.",
        )
        .to_string()
    }

    pub fn edit_key_file(&self, path: &str) -> String {
        match self.lang {
            Lang::En => format!("{path} is a key file: it has no fields to edit."),
            Lang::Fr => format!("{path} est un fichier de clé : il n'a pas de champs à modifier."),
        }
    }

    pub fn edit_key_file_why(&self) -> &'static str {
        self.pick(
            "A line added to it would break it. Delete it, then add the new file with chjave add --from-file.",
            "Une ligne ajoutée le casserait. Supprime-le, puis ajoute le nouveau fichier avec chjave add --from-file.",
        )
    }

    // --- the card

    pub fn edit_new(&self) -> &'static str {
        self.pick("new", "nouveau")
    }

    pub fn edit_not_saved(&self) -> &'static str {
        self.pick("not saved yet", "pas encore enregistré")
    }

    pub fn edit_paste_otp(&self) -> String {
        self.pick(
            "paste the otpauth:// address or the secret from the site",
            "colle l'adresse otpauth:// ou la clé secrète du site",
        )
        .to_string()
    }

    pub fn edit_add_a_line(&self) -> String {
        self.pick(
            "a line to add to the notes",
            "une ligne à ajouter aux notes",
        )
        .to_string()
    }

    pub fn edit_empty_removes(&self) -> String {
        self.pick("empty, ↵ takes it away", "vide, ↵ le retire")
            .to_string()
    }

    pub fn key_choose(&self) -> &'static str {
        self.pick("choose", "choisir")
    }

    pub fn key_keep(&self) -> &'static str {
        self.pick("keep", "garder")
    }

    pub fn key_generate(&self) -> &'static str {
        self.pick("generate", "générer")
    }

    pub fn key_take_away(&self) -> &'static str {
        self.pick("take away", "retirer")
    }

    pub fn to_give_it_one(&self) -> &'static str {
        self.pick("To give it one: ", "Pour en ajouter un : ")
    }
}
