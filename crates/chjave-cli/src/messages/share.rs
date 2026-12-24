//! What `chjave share` says.

use super::Messages;
use crate::lang::Lang;

impl Messages {
    pub(super) fn share_about(&self) -> &'static str {
        self.pick(
            "See who reads a folder, add someone, take someone off.",
            "Voir qui lit un dossier, ajouter une personne, en retirer une.",
        )
    }

    pub(super) fn share_examples(&self) -> Vec<(&'static str, &'static str)> {
        vec![
            ("chjave share", self.pick("who reads what", "qui lit quoi")),
            (
                "chjave share clients",
                self.pick("the people of a folder", "les personnes d'un dossier"),
            ),
            (
                "chjave share clients --with camille.asc",
                self.pick(
                    "add someone, from their public key",
                    "ajouter une personne, par sa clé publique",
                ),
            ),
            (
                "chjave share clients --revoke camille",
                self.pick(
                    "take someone off, and see what to change",
                    "retirer une personne, et voir quoi changer",
                ),
            ),
            (
                "chjave share --export-key me.asc",
                self.pick(
                    "your public key, to give to others",
                    "ta clé publique, à donner aux autres",
                ),
            ),
        ]
    }

    pub(super) fn share_option(&self, argument: &str) -> &'static str {
        match argument {
            "folder" => self.pick(
                "the folder (/ for the whole store)",
                "le dossier (/ pour tout le coffre)",
            ),
            "with" => self.pick(
                "add the person whose public key is in this file",
                "ajouter la personne dont la clé publique est dans ce fichier",
            ),
            "fingerprint" => self.pick(
                "the fingerprint its owner read to you, whole (for scripts)",
                "l'empreinte que la personne t'a lue, en entier (pour les scripts)",
            ),
            "revoke" => self.pick(
                "take this person off: a name, an address or a key",
                "retirer cette personne : un nom, une adresse ou une clé",
            ),
            "export_key" => self.pick(
                "write your public key to this file",
                "écrire ta clé publique dans ce fichier",
            ),
            "key" => self.pick(
                "which of your keys to export: its address or fingerprint",
                "laquelle de tes clés exporter : son adresse ou son empreinte",
            ),
            "yes" => self.pick(
                "do not ask to confirm (for scripts)",
                "ne pas demander de confirmer (pour les scripts)",
            ),
            _ => "",
        }
    }

    // --- who reads what

    pub fn label_folder(&self) -> &'static str {
        self.pick("folder", "dossier")
    }

    pub fn share_is_an_entry(&self, path: &str) -> String {
        match self.lang {
            Lang::En => format!("{path} is an entry: folders are shared, not entries."),
            Lang::Fr => format!("{path} est une entrée : on partage un dossier, pas une entrée."),
        }
    }

    pub fn share_follows_above(&self) -> &'static str {
        self.pick(
            "A folder that is not listed follows the one above it.",
            "Un dossier absent de la liste suit celui du dessus.",
        )
    }

    pub fn share_to_see_one(&self) -> &'static str {
        self.pick(
            "Its people and their keys: ",
            "Ses personnes et leurs clés : ",
        )
    }

    pub fn share_follows(&self, above: &str, is_store: bool) -> String {
        match (self.lang, is_store) {
            (Lang::En, _) => format!("It follows the list of {above}."),
            (Lang::Fr, true) => "Il suit la liste de tout le coffre.".to_string(),
            (Lang::Fr, false) => format!("Il suit la liste de {above}."),
        }
    }

    pub fn share_your_key(&self) -> &'static str {
        self.pick("your key", "ta clé")
    }

    pub fn share_checked_on(&self, date: &str) -> String {
        match self.lang {
            Lang::En => format!("checked on {date}"),
            Lang::Fr => format!("vérifiée le {date}"),
        }
    }

    pub fn share_not_checked(&self) -> &'static str {
        self.pick("fingerprint not checked", "empreinte non vérifiée")
    }

    pub fn share_unknown_key(&self) -> &'static str {
        self.pick("key unknown here", "clé inconnue ici")
    }

    pub fn share_cannot_write(&self) -> &'static str {
        self.pick(
            "Without every key, you cannot write in this folder.",
            "Sans toutes les clés, tu ne peux pas écrire dans ce dossier.",
        )
    }

    /// Before a command.
    pub fn share_ask_for_the_key(&self) -> &'static str {
        self.pick(
            "Ask for the missing one, then: ",
            "Demande celle qui manque, puis : ",
        )
    }

    /// Before a command, when GnuPG cannot encrypt for a reader.
    pub fn share_see_the_readers(&self) -> &'static str {
        self.pick(
            "To see whose key is missing: ",
            "Pour voir la clé de qui manque : ",
        )
    }

    /// A folder inside the one that changes, which decides for itself.
    pub fn share_apart(&self, folder: &str) -> String {
        match self.lang {
            Lang::En => format!("{folder} has a list of its own: nothing changes there."),
            Lang::Fr => format!("{folder} a sa propre liste : rien n'y change."),
        }
    }

    pub fn share_own_list(&self, folder: &str, above: &str) -> String {
        match self.lang {
            Lang::En => {
                format!("{folder} followed the list of {above}: from now on it has its own.")
            }
            Lang::Fr => {
                format!("{folder} suivait la liste de {above} : il aura désormais la sienne.")
            }
        }
    }

    // --- adding someone

    pub fn share_file_unreadable(&self, file: &str) -> String {
        match self.lang {
            Lang::En => format!("I cannot read {file}."),
            Lang::Fr => format!("Je ne peux pas lire {file}."),
        }
    }

    pub fn share_no_key_in(&self, file: &str) -> String {
        match self.lang {
            Lang::En => format!("There is no public key in {file}."),
            Lang::Fr => format!("Il n'y a pas de clé publique dans {file}."),
        }
    }

    pub fn share_how_to_get_a_key(&self) -> &'static str {
        self.pick(
            "The person writes theirs with: chjave share --export-key me.asc",
            "La personne écrit la sienne avec : chjave share --export-key moi.asc",
        )
    }

    pub fn share_several_keys(&self, count: usize) -> String {
        match self.lang {
            Lang::En => format!("This file holds {count} keys."),
            Lang::Fr => format!("Ce fichier contient {count} clés."),
        }
    }

    pub fn share_one_key(&self) -> &'static str {
        self.pick(
            "Ask for a file with one key only: it must be clear which one was read to you.",
            "Demande un fichier avec une seule clé : il faut savoir laquelle on t'a lue.",
        )
    }

    pub fn share_private_key(&self) -> String {
        self.pick(
            "This file holds a private key. Nothing was imported.",
            "Ce fichier contient une clé privée. Rien n'a été importé.",
        )
        .to_string()
    }

    pub fn share_private_key_why(&self) -> &'static str {
        self.pick(
            "Whoever has it can read everything its owner reads. Delete the file, tell them, and ask for the public key.",
            "Qui la possède lit tout ce que lit son propriétaire. Supprime ce fichier, préviens la personne, et demande la clé publique.",
        )
    }

    pub fn share_strange_name(&self) -> String {
        self.pick(
            "The name in this key holds hidden characters. Nothing was imported.",
            "Le nom écrit dans cette clé contient des caractères cachés. Rien n'a été importé.",
        )
        .to_string()
    }

    pub fn share_strange_name_why(&self) -> &'static str {
        self.pick(
            "They can make it look like another one on a screen.",
            "Ils peuvent la faire passer pour une autre à l'écran.",
        )
    }

    pub fn share_key_expired(&self, name: &str) -> String {
        match self.lang {
            Lang::En => format!("The key of {name} has expired."),
            Lang::Fr => format!("La clé de {name} a expiré."),
        }
    }

    pub fn share_key_expired_why(&self) -> &'static str {
        self.pick(
            "Its owner can extend it, then send it again.",
            "Son propriétaire peut la prolonger, puis la renvoyer.",
        )
    }

    pub fn share_already_there(&self, name: &str, folder: &str) -> String {
        match self.lang {
            Lang::En => format!("{name} already reads {folder}, with this key."),
            Lang::Fr => format!("{name} lit déjà {folder}, avec cette clé."),
        }
    }

    /// The same address, another key: a new key, or somebody pretending.
    pub fn share_other_key(&self, name: &str, folder: &str) -> String {
        match self.lang {
            Lang::En => {
                format!("{name} already reads {folder}, with another key. Ask why there are two.")
            }
            Lang::Fr => format!(
                "{name} lit déjà {folder}, avec une autre clé. Demande pourquoi il y en a deux."
            ),
        }
    }

    pub fn share_key_in(&self, file: &str) -> String {
        match self.lang {
            Lang::En => format!("The key in {file}:"),
            Lang::Fr => format!("La clé de {file} :"),
        }
    }

    pub fn share_read_it_aloud(&self, name: &str, characters: usize) -> String {
        match self.lang {
            Lang::En => format!(
                "Call {name}: they read you the {characters} characters of their fingerprint, you compare."
            ),
            Lang::Fr => format!(
                "Appelle {name} : on te lit les {characters} caractères de son empreinte, tu compares."
            ),
        }
    }

    /// Why the name on a key is not enough. `in_space`: it was left in the
    /// repository of the space, where all its people write.
    pub fn share_why_aloud(&self, in_space: bool) -> &'static str {
        if in_space {
            return self.pick(
                "Whoever reaches the repository can leave a key there, under any name.",
                "Qui a accès au dépôt peut y laisser une clé, sous n'importe quel nom.",
            );
        }
        self.pick(
            "A file can be swapped on its way, and the name in it proves nothing.",
            "Un fichier peut être échangé en route, et le nom écrit dedans ne prouve rien.",
        )
    }

    pub fn share_was_it_read(&self, name: &str, characters: usize) -> String {
        match self.lang {
            Lang::En => format!(
                "Did {name} read you these {characters} characters aloud, and are they the same?"
            ),
            Lang::Fr => format!(
                "{name} t'a lu ces {characters} caractères de vive voix, et ce sont les mêmes ?"
            ),
        }
    }

    pub fn share_call_first(&self, name: &str) -> String {
        match self.lang {
            Lang::En => format!("Nothing was shared. Call {name} first, then come back."),
            Lang::Fr => format!("Rien n'a été partagé. Appelle d'abord {name}, puis reviens."),
        }
    }

    pub fn share_give_the_fingerprint(&self) -> String {
        self.pick(
            "Nothing was shared: --yes cannot say that the fingerprint was checked. Give the one its owner read to you: --fingerprint",
            "Rien n'a été partagé : --yes ne peut pas dire que l'empreinte a été vérifiée. Donne celle que la personne t'a lue : --fingerprint",
        )
        .to_string()
    }

    pub fn share_fingerprint_too_short(&self, characters: usize) -> String {
        match self.lang {
            Lang::En => format!(
                "Give the whole fingerprint, {characters} characters: its end alone can be imitated."
            ),
            Lang::Fr => format!(
                "Donne l'empreinte entière, {characters} caractères : sa fin seule peut être imitée."
            ),
        }
    }

    pub fn share_fingerprint_differs(&self, name: &str) -> String {
        match self.lang {
            Lang::En => format!("This is not the key of {name}: the fingerprint is another one."),
            Lang::Fr => format!("Ce n'est pas la clé de {name} : l'empreinte est différente."),
        }
    }

    pub fn share_fingerprint_differs_why(&self) -> &'static str {
        self.pick(
            "Nothing was shared. The key was swapped, or it is an old one: ask its owner.",
            "Rien n'a été partagé. La clé a été échangée, ou elle est ancienne : demande à la personne.",
        )
    }

    pub fn share_what_they_read(&self, name: &str, folder: &str, entries: usize) -> String {
        match (self.lang, entries) {
            (Lang::En, 0) => format!("{name} will read whatever is added to {folder}."),
            (Lang::Fr, 0) => format!("{name} lira tout ce qui sera ajouté dans {folder}."),
            (Lang::En, n) => format!(
                "{name} will read {}, and whatever is added to {folder}.",
                self.entries(n)
            ),
            (Lang::Fr, n) => format!(
                "{name} lira {}, et tout ce qui sera ajouté dans {folder}.",
                self.entries(n)
            ),
        }
    }

    pub fn share_names_are_visible(&self) -> &'static str {
        self.pick(
            "Of the other folders, whoever has the repository only sees the names of the entries.",
            "Des autres dossiers, qui a le dépôt ne voit que les noms des entrées.",
        )
    }

    /// Before a command.
    pub fn share_only_this_folder(&self) -> &'static str {
        self.pick(
            "To give the repository of this folder alone: ",
            "Pour donner le dépôt de ce dossier seul : ",
        )
    }

    pub fn share_question(&self, folder: &str, name: &str) -> String {
        match self.lang {
            Lang::En => format!("Share {folder} with {name}?"),
            Lang::Fr => format!("Partager {folder} avec {name} ?"),
        }
    }

    pub fn share_encrypting(&self, entries: usize) -> String {
        let entries = self.entries(entries);
        match self.lang {
            Lang::En => format!("Encrypting {entries}…"),
            Lang::Fr => format!("Chiffrement de {entries}…"),
        }
    }

    pub fn share_done(&self, folder: &str, name: &str) -> String {
        match self.lang {
            Lang::En => format!("{folder} shared with {name}"),
            Lang::Fr => format!("{folder} partagé avec {name}"),
        }
    }

    pub fn share_needs_repository(&self, name: &str, remote: &str) -> String {
        match self.lang {
            Lang::En => {
                format!("{name} also needs access to the repository: {remote}")
            }
            Lang::Fr => {
                format!("{name} doit aussi avoir accès au dépôt : {remote}")
            }
        }
    }

    pub fn share_key_learned(&self, name: &str, folder: &str) -> String {
        match self.lang {
            Lang::En => format!("The key of {name} is known here: you can write in {folder}"),
            Lang::Fr => format!("La clé de {name} est connue ici : tu peux écrire dans {folder}"),
        }
    }

    // --- taking someone off

    pub fn revoke_nobody(&self, wanted: &str, folder: &str) -> String {
        match self.lang {
            Lang::En => format!("Nobody called “{wanted}” reads {folder}. Those who do:"),
            Lang::Fr => {
                format!("Personne du nom de « {wanted} » ne lit {folder}. Ceux qui le lisent :")
            }
        }
    }

    pub fn revoke_several(&self, wanted: &str, count: usize) -> String {
        match self.lang {
            Lang::En => {
                format!("“{wanted}” can be {count} people. Give the key of the one you mean:")
            }
            Lang::Fr => {
                format!("« {wanted} » peut désigner {count} personnes. Donne la clé de la bonne :")
            }
        }
    }

    pub fn revoke_keeps_what_was_read(&self, name: &str) -> String {
        match self.lang {
            Lang::En => {
                format!("Taking {name} off does not take back what they could already read.")
            }
            Lang::Fr => {
                format!("Retirer {name} ne reprend pas ce que cette personne a déjà pu lire.")
            }
        }
    }

    pub fn revoke_old_versions(&self, name: &str) -> String {
        match self.lang {
            Lang::En => format!("The key of {name} still opens the versions kept in the history."),
            Lang::Fr => {
                format!("La clé de {name} ouvre toujours les versions gardées dans l'historique.")
            }
        }
    }

    pub fn revoke_to_change(&self, entries: usize) -> String {
        match (self.lang, entries) {
            (Lang::En, 1) => "Afterwards, change this password on its site:".to_string(),
            (Lang::En, n) => format!("Afterwards, change these {n} passwords on their sites:"),
            (Lang::Fr, 1) => "Ensuite, change ce mot de passe sur son site :".to_string(),
            (Lang::Fr, n) => format!("Ensuite, change ces {n} mots de passe sur leurs sites :"),
        }
    }

    pub fn revoke_question(&self, name: &str, folder: &str) -> String {
        match self.lang {
            Lang::En => format!("Take {name} off {folder}?"),
            Lang::Fr => format!("Retirer {name} de {folder} ?"),
        }
    }

    pub fn revoke_done(&self, name: &str, folder: &str) -> String {
        match self.lang {
            Lang::En => format!("{name} no longer reads {folder}"),
            Lang::Fr => format!("{name} ne lit plus {folder}"),
        }
    }

    pub fn revoke_encrypted_again(&self, entries: usize) -> String {
        self.count(
            entries,
            ("entry encrypted again", "entries encrypted again"),
            ("entrée chiffrée à nouveau", "entrées chiffrées à nouveau"),
        )
    }

    pub fn revoke_now_change(&self) -> &'static str {
        self.pick(
            "Now the passwords, one by one: ",
            "Maintenant les mots de passe, un par un : ",
        )
    }

    pub fn revoke_repository(&self, name: &str, remote: &str) -> String {
        match self.lang {
            Lang::En => format!("Take the access of {name} to the repository away too: {remote}"),
            Lang::Fr => format!("Retire aussi à {name} l'accès au dépôt : {remote}"),
        }
    }

    // --- giving one's own key

    pub fn export_exists(&self, file: &str) -> String {
        match self.lang {
            Lang::En => format!("{file} exists already: I do not write over it."),
            Lang::Fr => format!("{file} existe déjà : je n'écris pas par-dessus."),
        }
    }

    pub fn export_several(&self, count: usize) -> String {
        match self.lang {
            Lang::En => format!("You have {count} keys. Say which one to give:"),
            Lang::Fr => format!("Tu as {count} clés. Dis laquelle donner :"),
        }
    }

    pub fn export_done(&self, file: &str) -> String {
        match self.lang {
            Lang::En => format!("Your public key is in {file}"),
            Lang::Fr => format!("Ta clé publique est dans {file}"),
        }
    }

    pub fn export_send_it(&self) -> &'static str {
        self.pick(
            "Send the file as you like: it holds nothing secret.",
            "Envoie le fichier comme tu veux : il ne contient rien de secret.",
        )
    }

    pub fn export_read_aloud(&self, characters: usize) -> String {
        match self.lang {
            Lang::En => format!(
                "Then read these {characters} characters aloud, on the phone or face to face."
            ),
            Lang::Fr => format!(
                "Puis lis ces {characters} caractères de vive voix, au téléphone ou en face."
            ),
        }
    }
}
