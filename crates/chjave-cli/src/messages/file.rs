//! What `chjave file` says, and what the other commands say about files.

use chjave_core::dev::quote;

use super::Messages;
use crate::history::Kind;
use crate::lang::Lang;
use crate::style::clean;

impl Messages {
    pub(super) fn file_about(&self) -> &'static str {
        self.pick(
            "Keep files with an entry: a contract, a .p8 key, recovery codes.",
            "Garder des fichiers avec une entrée : un contrat, une clé .p8, des codes de secours.",
        )
    }

    pub(super) fn file_examples(&self) -> Vec<(&'static str, &'static str)> {
        vec![
            (
                "chjave file ls clients/aurore",
                self.pick("the files of an entry", "les fichiers d'une entrée"),
            ),
            (
                "chjave file add clients/aurore contract.pdf",
                self.pick("encrypt one and keep it", "en chiffrer un et le garder"),
            ),
            (
                "chjave file get clients/aurore contract.pdf -o .",
                self.pick("write it in this folder", "l'écrire dans ce dossier"),
            ),
            (
                "chjave file get dev/apple key.p8 | …",
                self.pick("in a pipe: its content", "dans un pipe : son contenu"),
            ),
            (
                "chjave file rm clients/aurore contract.pdf",
                self.pick("delete it", "le supprimer"),
            ),
        ]
    }

    pub(super) fn file_option(&self, argument: &str) -> &'static str {
        match argument {
            "action" => self.pick("ls, add, get or rm", "ls, add, get ou rm"),
            "path" => self.pick(
                "the entry the files are kept with",
                "l'entrée avec laquelle sont gardés les fichiers",
            ),
            "file" => self.pick(
                "add: a file of this machine; get, rm: the name of a file of the entry",
                "add : un fichier de cette machine ; get, rm : le nom d'un fichier de l'entrée",
            ),
            "name" => self.pick(
                "add: keep it under another name",
                "add : le garder sous un autre nom",
            ),
            "replace" => self.pick(
                "add: take the place of the file with this name",
                "add : prendre la place du fichier qui a ce nom",
            ),
            "keep_both" => self.pick(
                "add: if the name is taken, keep both files",
                "add : si le nom est pris, garder les deux fichiers",
            ),
            "output" => self.pick(
                "get: the file or folder to write to, or - for the standard output",
                "get : le fichier ou le dossier où écrire, ou - pour la sortie standard",
            ),
            "force" => self.pick(
                "get: write over a file that is already there",
                "get : écraser un fichier déjà là",
            ),
            "yes" => self.pick(
                "rm: do not ask to confirm (for scripts)",
                "rm : ne pas demander de confirmer (pour les scripts)",
            ),
            _ => "",
        }
    }

    pub fn file_wrong_option(&self, option: &str, verb: &str) -> String {
        match self.lang {
            Lang::En => format!("{option} only goes with chjave {verb}."),
            Lang::Fr => format!("{option} ne va qu'avec chjave {verb}."),
        }
    }

    pub fn file_ls_takes_an_entry(&self) -> &'static str {
        self.pick(
            "chjave file ls takes an entry, and nothing else.",
            "chjave file ls prend une entrée, et rien d'autre.",
        )
    }

    /// "1.2 MB", "340 bytes". In thousands, as the Finder counts.
    pub fn file_size(&self, bytes: u64) -> String {
        let (value, unit) = match bytes {
            0..1_000 => {
                return self.count(bytes as usize, ("byte", "bytes"), ("octet", "octets"));
            }
            1_000..1_000_000 => (bytes as f64 / 1e3, self.pick("KB", "Ko")),
            _ => (bytes as f64 / 1e6, self.pick("MB", "Mo")),
        };
        let number = if value < 10.0 {
            format!("{value:.1}")
        } else {
            format!("{value:.0}")
        };
        match self.lang {
            Lang::En => format!("{number} {unit}"),
            Lang::Fr => format!("{} {unit}", number.replace('.', ",")),
        }
    }

    pub fn file_none(&self, path: &str) -> String {
        match self.lang {
            Lang::En => format!("No file is kept with {path}."),
            Lang::Fr => format!("Aucun fichier n'est gardé avec {path}."),
        }
    }

    pub fn file_to_add_one(&self) -> &'static str {
        self.pick("To add one: ", "Pour en ajouter un : ")
    }

    pub fn file_cannot_read(&self, file: &str) -> String {
        match self.lang {
            Lang::En => format!("{file} cannot be read."),
            Lang::Fr => format!("Impossible de lire {file}."),
        }
    }

    pub fn file_cannot_write(&self, file: &str) -> String {
        match self.lang {
            Lang::En => format!("{file} cannot be written."),
            Lang::Fr => format!("Impossible d'écrire {file}."),
        }
    }

    pub fn file_not_a_file(&self, file: &str) -> String {
        match self.lang {
            Lang::En => format!("{file} is not a file."),
            Lang::Fr => format!("{file} n'est pas un fichier."),
        }
    }

    pub fn file_is_big(&self, size: &str) -> String {
        match self.lang {
            Lang::En => format!("This file is big: {size}."),
            Lang::Fr => format!("Ce fichier est gros : {size}."),
        }
    }

    pub fn file_too_big(&self, size: &str, limit: &str) -> String {
        match self.lang {
            Lang::En => format!("This file is too big: {size}. The limit is {limit}."),
            Lang::Fr => format!("Ce fichier est trop gros : {size}. La limite est de {limit}."),
        }
    }

    /// Why there is a limit.
    pub fn file_kept_for_ever(&self) -> &'static str {
        self.pick(
            "Git keeps every file for ever, even deleted: everyone who syncs this store downloads it.",
            "Git garde chaque fichier pour toujours, même supprimé : tous ceux qui synchronisent ce coffre le téléchargent.",
        )
    }

    pub fn file_add_anyway(&self) -> &'static str {
        self.pick("Add it anyway?", "L'ajouter quand même ?")
    }

    pub fn file_name_is_readable(&self) -> &'static str {
        self.pick(
            "The content is encrypted, not the name: whoever has the repository can read it.",
            "Le contenu est chiffré, pas le nom : toute personne qui a le dépôt peut le lire.",
        )
    }

    pub fn file_name_question(&self) -> &'static str {
        self.pick("Name of the file", "Nom du fichier")
    }

    pub fn file_name_rule(&self) -> &'static str {
        self.pick(
            "A file name has no slash and does not start with a dot.",
            "Un nom de fichier n'a pas de barre oblique et ne commence pas par un point.",
        )
    }

    pub fn file_invalid_name(&self, name: &str) -> String {
        match self.lang {
            Lang::En => format!("“{}” cannot be the name of a file.", clean(name)),
            Lang::Fr => format!("« {} » ne peut pas être le nom d'un fichier.", clean(name)),
        }
    }

    pub fn file_other_name(&self) -> &'static str {
        self.pick("To give it another: ", "Pour lui en donner un autre : ")
    }

    pub fn file_name_is_taken(&self, path: &str, name: &str) -> String {
        match self.lang {
            Lang::En => format!("{path} already has a file named {name}."),
            Lang::Fr => format!("{path} a déjà un fichier nommé {name}."),
        }
    }

    pub fn file_exists(&self, name: &str) -> String {
        match self.lang {
            Lang::En => format!("A file named {name} is already there."),
            Lang::Fr => format!("Un fichier nommé {name} est déjà là."),
        }
    }

    pub fn file_exists_options(&self) -> &'static str {
        self.pick(
            "Add --replace to take its place, or --keep-both.",
            "Ajoute --replace pour prendre sa place, ou --keep-both pour garder les deux.",
        )
    }

    pub fn file_choice_replace(&self) -> &'static str {
        self.pick("replace it", "le remplacer")
    }

    pub fn file_choice_keep_both(&self, name: &str) -> String {
        match self.lang {
            Lang::En => format!("keep both: this one becomes {name}"),
            Lang::Fr => format!("garder les deux : celui-ci devient {name}"),
        }
    }

    pub fn file_choice_nothing(&self) -> &'static str {
        self.pick("change nothing", "ne rien changer")
    }

    pub fn file_what_to_do(&self) -> &'static str {
        self.pick("What to do?", "Que faire ?")
    }

    pub fn file_added(&self, name: &str, path: &str) -> String {
        match self.lang {
            Lang::En => format!("{name} added to {path}"),
            Lang::Fr => format!("{name} ajouté à {path}"),
        }
    }

    pub fn file_replaced(&self, name: &str, path: &str) -> String {
        match self.lang {
            Lang::En => format!("{name} replaced in {path}"),
            Lang::Fr => format!("{name} remplacé dans {path}"),
        }
    }

    pub fn file_not_found(&self, name: &str) -> String {
        match self.lang {
            Lang::En => format!("No file named {}.", clean(name)),
            Lang::Fr => format!("Aucun fichier nommé {}.", clean(name)),
        }
    }

    pub fn file_say_where(&self, path: &str, name: &str) -> String {
        let command = format!("chjave file get {} {} -o", quote(path), quote(&clean(name)));
        match self.lang {
            Lang::En => format!("Say where to write it: {command} . for this folder."),
            Lang::Fr => format!("Dis où l'écrire : {command} . pour ce dossier."),
        }
    }

    pub fn file_is_binary(&self, path: &str, name: &str) -> String {
        let name = clean(name);
        let command = format!("chjave file get {} {} -o .", quote(path), quote(&name));
        match self.lang {
            Lang::En => {
                format!("{name} is not text: nothing to read on a terminal. To save it: {command}")
            }
            Lang::Fr => format!(
                "{name} n'est pas du texte : rien à lire dans un terminal. Pour l'enregistrer : {command}"
            ),
        }
    }

    pub fn file_output_exists(&self, file: &str) -> String {
        match self.lang {
            Lang::En => format!("{file} is already there. Nothing was written."),
            Lang::Fr => format!("{file} existe déjà. Rien n'a été écrit."),
        }
    }

    pub fn file_use_force(&self) -> &'static str {
        self.pick(
            "Add --force to write over it.",
            "Ajoute --force pour l'écraser.",
        )
    }

    pub fn file_saved(&self, name: &str, output: &str) -> String {
        match self.lang {
            Lang::En => format!("{name} written to {output}"),
            Lang::Fr => format!("{name} écrit dans {output}"),
        }
    }

    pub fn file_now_in_clear(&self) -> &'static str {
        self.pick(
            "It is no longer encrypted there: delete it when you are done.",
            "Il n'y est plus chiffré : supprime-le quand tu as fini.",
        )
    }

    pub fn file_will_delete(&self, name: &str, path: &str, others: &[String]) -> String {
        let who = self.for_you_and(others);
        match self.lang {
            Lang::En => format!("You are about to delete {name} from {path}{who}."),
            Lang::Fr => format!("Tu vas supprimer {name} dans {path}{who}."),
        }
    }

    pub fn file_history_keeps(&self) -> &'static str {
        self.pick(
            "The history keeps it, encrypted: deleting a file does not take it out of the repository.",
            "L'historique le garde, chiffré : supprimer un fichier ne l'enlève pas du dépôt.",
        )
    }

    /// The label of the files on the card of an entry.
    pub fn label_files(&self) -> &'static str {
        self.pick("files", "fichiers")
    }

    /// "file added: contract.pdf", in the history.
    pub fn log_files(&self, kind: Kind, names: &[String], previous: &str) -> String {
        let is_one = names.len() == 1;
        let what = match (kind, is_one) {
            (Kind::FileAdded, true) => self.pick("file added", "fichier ajouté"),
            (Kind::FileAdded, false) => self.pick("files added", "fichiers ajoutés"),
            (Kind::FileReplaced, true) => self.pick("file replaced", "fichier remplacé"),
            (Kind::FileReplaced, false) => self.pick("files replaced", "fichiers remplacés"),
            (Kind::FileRenamed, _) => self.pick("file renamed", "fichier renommé"),
            (_, true) => self.pick("file deleted", "fichier supprimé"),
            (_, false) => self.pick("files deleted", "fichiers supprimés"),
        };
        let names: Vec<String> = names.iter().map(|name| clean(name)).collect();
        let mut text = self.log_with_fields(what, &names.join(", "));
        if kind == Kind::FileRenamed {
            let previous = clean(previous);
            text.push_str(&match self.lang {
                Lang::En => format!(", was {previous}"),
                Lang::Fr => format!(", était {previous}"),
            });
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_as_in_the_finder() {
        let (en, fr) = (Messages::new(Lang::En), Messages::new(Lang::Fr));
        assert_eq!(en.file_size(1), "1 byte");
        assert_eq!(fr.file_size(340), "340 octets");
        assert_eq!(en.file_size(1_234), "1.2 KB");
        assert_eq!(fr.file_size(1_234_567), "1,2 Mo");
        assert_eq!(fr.file_size(25_000_000), "25 Mo");
    }

    #[test]
    fn a_change_of_files_is_told() {
        let (en, fr) = (Messages::new(Lang::En), Messages::new(Lang::Fr));
        let names =
            |names: &[&str]| -> Vec<String> { names.iter().map(ToString::to_string).collect() };
        assert_eq!(
            fr.log_files(Kind::FileAdded, &names(&["a.pdf", "b.pdf"]), ""),
            "fichiers ajoutés : a.pdf, b.pdf"
        );
        assert_eq!(
            en.log_files(Kind::FileRenamed, &names(&["b.pdf"]), "a.pdf"),
            "file renamed: b.pdf, was a.pdf"
        );
    }
}
