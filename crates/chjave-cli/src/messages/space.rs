//! What is said of the spaces: the folders with a repository of their own.

use super::Messages;
use crate::lang::Lang;

impl Messages {
    /// The part of the store no space holds.
    pub fn space_personal(&self) -> &'static str {
        self.pick("personal", "personnel")
    }

    /// GnuPG cannot encrypt for someone whose key came with a space, and was
    /// not checked with them yet.
    pub fn space_key_unchecked(&self, space: &str, name: &str) -> String {
        match self.lang {
            Lang::En => format!(
                "It is the key of {name}, who reads {space}. It came with the space: compare its fingerprint with them first."
            ),
            Lang::Fr => format!(
                "C'est la clé de {name}, qui lit {space}. Elle est venue avec l'espace : compare d'abord son empreinte avec cette personne."
            ),
        }
    }

    pub fn to_check_it(&self) -> &'static str {
        self.pick("To check it: ", "Pour la vérifier : ")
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

    // --- the help. An action is named with its command: "space share".

    pub(super) fn space_about(&self, action: &str) -> &'static str {
        match action {
            "list" => self.pick(
                "See the shared folders, what is left to send, who asks to read.",
                "Voir les dossiers partagés, ce qui reste à envoyer, qui demande à lire.",
            ),
            "share" => self.pick(
                "Give a folder a repository of its own, and invite someone.",
                "Donner à un dossier son propre dépôt, et inviter quelqu'un.",
            ),
            "join" => self.pick(
                "Bring the shared folder of somebody else.",
                "Faire venir le dossier partagé de quelqu'un d'autre.",
            ),
            "invite" => self.pick(
                "Open the repository of a space to an account of GitHub.",
                "Ouvrir le dépôt d'un espace à un compte GitHub.",
            ),
            "accept" => self.pick(
                "Let someone who joined read a space, once their key is checked.",
                "Laisser lire quelqu'un qui a rejoint un espace, une fois sa clé vérifiée.",
            ),
            "leave" => self.pick(
                "Take a space off this computer. The others keep it.",
                "Enlever un espace de cet ordinateur. Les autres le gardent.",
            ),
            _ => self.pick(
                "Share a folder through a repository of its own.",
                "Partager un dossier avec son propre dépôt.",
            ),
        }
    }

    pub(super) fn space_examples(&self, action: &str) -> Vec<(&'static str, &'static str)> {
        match action {
            "list" => Vec::new(),
            "share" => vec![
                (
                    "chjave space share clients --with nour",
                    self.pick(
                        "on GitHub, private, and invite nour",
                        "sur GitHub, en privé, et inviter nour",
                    ),
                ),
                (
                    "chjave space share clients --owner aurore",
                    self.pick("in an organization", "dans une organisation"),
                ),
                (
                    "chjave space share clients --url git@example.com:clients.git",
                    self.pick(
                        "in an empty repository, anywhere",
                        "dans un dépôt vide, où tu veux",
                    ),
                ),
            ],
            "join" => vec![
                (
                    "chjave space join",
                    self.pick("the invitations of GitHub", "les invitations de GitHub"),
                ),
                (
                    "chjave space join aurore/pass-clients --as work/clients",
                    self.pick("this one, under this name", "celui-ci, sous ce nom"),
                ),
            ],
            "invite" => vec![(
                "chjave space invite clients nour",
                self.pick(
                    "they see the names, and ask to read",
                    "la personne voit les noms, et demande à lire",
                ),
            )],
            "accept" => vec![(
                "chjave space accept clients",
                self.pick(
                    "they read you their fingerprint, you compare",
                    "la personne te lit son empreinte, tu compares",
                ),
            )],
            "leave" => vec![(
                "chjave space leave clients",
                self.pick(
                    "asks first; you can join again",
                    "demande avant ; tu peux revenir",
                ),
            )],
            _ => vec![
                (
                    "chjave space",
                    self.pick(
                        "the spaces, and who asks to read",
                        "les espaces, et qui demande à lire",
                    ),
                ),
                (
                    "chjave space share clients --with nour",
                    self.pick("share a folder", "partager un dossier"),
                ),
                (
                    "chjave space join",
                    self.pick("answer an invitation", "répondre à une invitation"),
                ),
                (
                    "chjave space accept clients",
                    self.pick("let them read", "laisser lire"),
                ),
            ],
        }
    }

    pub(super) fn space_option(&self, action: &str, argument: &str) -> &'static str {
        match (action, argument) {
            ("share", "folder") => self.pick(
                "the folder; created if it does not exist",
                "le dossier ; créé s'il n'existe pas",
            ),
            ("share", "with") => {
                self.pick("invite this account of GitHub", "inviter ce compte GitHub")
            }
            ("share", "url") => self.pick(
                "an empty repository that exists already",
                "un dépôt vide, qui existe déjà",
            ),
            ("share", "name") => self.pick(
                "the name of the repository on GitHub (pass-clients)",
                "le nom du dépôt sur GitHub (pass-clients)",
            ),
            ("share", "owner") => self.pick(
                "the account or organization that holds it (yours)",
                "le compte ou l'organisation qui le garde (le tien)",
            ),
            ("join", "address") => self.pick(
                "its address, or owner/name on GitHub; without it, your invitations",
                "son adresse, ou propriétaire/nom sur GitHub ; sans elle, tes invitations",
            ),
            ("join", "folder") => self.pick(
                "the name of the folder here (the one of the repository)",
                "le nom du dossier ici (celui du dépôt)",
            ),
            ("invite" | "accept" | "leave", "space") => {
                self.pick("the shared folder", "le dossier partagé")
            }
            ("invite", "login") => self.pick("an account of GitHub", "un compte GitHub"),
            ("accept", "fingerprint") => self.share_option("fingerprint"),
            ("leave", "force") => self.pick(
                "even if the repository no longer answers: what is here is lost",
                "même si le dépôt ne répond plus : ce qui est ici est perdu",
            ),
            (_, "yes") => self.pick(
                "do not ask to confirm (for scripts)",
                "ne pas demander de confirmer (pour les scripts)",
            ),
            _ => "",
        }
    }

    // --- what several of them say

    pub fn label_repository(&self) -> &'static str {
        self.pick("repository", "dépôt")
    }

    pub fn label_invited(&self) -> &'static str {
        self.pick("invited", "invité")
    }

    /// In the place of a name, in a command to type.
    pub fn space_a_folder(&self) -> &'static str {
        self.pick("FOLDER", "DOSSIER")
    }

    pub fn word_address(&self) -> &'static str {
        self.pick("ADDRESS", "ADRESSE")
    }

    pub fn space_not_one(&self, folder: &str) -> String {
        match self.lang {
            Lang::En => format!("{folder} is not a space."),
            Lang::Fr => format!("{folder} n'est pas un espace."),
        }
    }

    pub fn space_those_there(&self) -> &'static str {
        self.pick("Those you have: ", "Ceux que tu as : ")
    }

    pub fn space_to_make_one(&self) -> &'static str {
        self.pick("To make one: ", "Pour en faire un : ")
    }

    pub fn space_no_gh(&self) -> &'static str {
        self.pick(
            "GitHub's program is not installed here.",
            "Le programme de GitHub n'est pas installé ici.",
        )
    }

    pub fn space_install_gh(&self) -> &'static str {
        self.pick(
            "Install it, then sign in: brew install gh, gh auth login.",
            "Installe-le, puis connecte-toi : brew install gh, gh auth login.",
        )
    }

    pub fn space_gh_signed_out(&self) -> String {
        match self.lang {
            Lang::En => format!("GitHub is not signed in on {}.", self.here()),
            Lang::Fr => format!("GitHub n'est pas connecté sur {}.", self.here()),
        }
    }

    pub fn space_sign_in_gh(&self) -> &'static str {
        self.pick("Run: gh auth login.", "Lance : gh auth login.")
    }

    pub fn space_or_give_an_address(&self) -> &'static str {
        self.pick(
            "Or give the address of a repository.",
            "Ou donne l'adresse d'un dépôt.",
        )
    }

    pub fn space_not_a_login(&self, typed: &str) -> String {
        match self.lang {
            Lang::En => format!("“{typed}” cannot be an account of GitHub."),
            Lang::Fr => format!("« {typed} » ne peut pas être un compte GitHub."),
        }
    }

    pub fn space_what_they_see(&self, login: &str) -> String {
        match self.lang {
            Lang::En => format!(
                "{login} sees the names of the entries first, and reads them once you have checked their key."
            ),
            Lang::Fr => format!(
                "{login} voit d'abord les noms des entrées, et les lit une fois sa clé vérifiée par toi."
            ),
        }
    }

    /// Before the command somebody else types.
    pub fn space_on_their_side(&self) -> &'static str {
        self.pick("On their computer: ", "Sur son ordinateur : ")
    }

    pub fn space_then_here(&self) -> &'static str {
        self.pick(
            "Then here, to let them read: ",
            "Puis ici, pour laisser lire : ",
        )
    }

    pub fn space_give_access_there(&self) -> &'static str {
        self.pick(
            "Give them access where the repository is. Then, on their computer: ",
            "Donne l'accès là où est le dépôt. Puis, sur l'autre ordinateur : ",
        )
    }

    // --- the list

    pub fn space_none(&self) -> &'static str {
        self.pick(
            "No space yet: the whole store is yours alone, in one repository.",
            "Pas encore d'espace : tout le coffre est dans un seul dépôt, le tien.",
        )
    }

    pub fn space_to_share_one(&self) -> &'static str {
        self.pick("To share a folder: ", "Pour partager un dossier : ")
    }

    pub fn space_to_join_one(&self) -> &'static str {
        self.pick("To join someone: ", "Pour rejoindre quelqu'un : ")
    }

    pub fn space_asks_to_read(&self, name: &str, folder: &str) -> String {
        match self.lang {
            Lang::En => format!("{name} joined {folder} and asks to read it."),
            Lang::Fr => format!("{name} a rejoint {folder} et demande à le lire."),
        }
    }

    /// Before a command.
    pub fn space_call_then(&self) -> &'static str {
        self.pick("Call them, then: ", "Appelle cette personne, puis : ")
    }

    pub fn space_key_to_check(&self, name: &str, folder: &str) -> String {
        match self.lang {
            Lang::En => {
                format!(
                    "The key of {name} is in {folder}. Check it once, then you can write there."
                )
            }
            Lang::Fr => format!(
                "La clé de {name} est dans {folder}. Vérifie-la une fois, et tu pourras y écrire."
            ),
        }
    }

    pub fn space_keys_are_there(&self) -> &'static str {
        self.pick(
            "The missing one is in the space, to check with its owner: ",
            "Celle qui manque est dans l'espace, à vérifier avec la personne : ",
        )
    }

    pub fn space_waiting(&self, folder: &str) -> String {
        match self.lang {
            Lang::En => format!("You see the names of {folder}, not the secrets yet."),
            Lang::Fr => format!("Tu vois les noms de {folder}, pas encore les secrets."),
        }
    }

    pub fn space_read_yours(&self) -> &'static str {
        self.pick(
            "Call someone who is in the space, and read them your fingerprint:",
            "Appelle quelqu'un qui est dans l'espace, et lis-lui ton empreinte :",
        )
    }

    // --- share

    pub fn space_not_the_whole_store(&self) -> String {
        self.pick(
            "The whole store already has its repository. Choose a folder to share.",
            "Tout le coffre a déjà son dépôt. Choisis un dossier à partager.",
        )
        .to_string()
    }

    pub fn space_with_needs_github(&self) -> String {
        self.pick(
            "--with invites through GitHub, and this address is somewhere else.",
            "--with invite avec GitHub, et cette adresse est ailleurs.",
        )
        .to_string()
    }

    pub fn space_bad_repository_name(&self, name: &str) -> String {
        match self.lang {
            Lang::En if name.is_empty() => {
                "Say how to call the repository on GitHub: --name".to_string()
            }
            Lang::Fr if name.is_empty() => {
                "Dis comment appeler le dépôt sur GitHub : --name".to_string()
            }
            Lang::En => format!("GitHub does not accept “{name}”: letters, digits, - and _ only."),
            Lang::Fr => {
                format!("GitHub n'accepte pas « {name} » : lettres, chiffres, - et _ seulement.")
            }
        }
    }

    pub fn space_empty_for_now(&self) -> &'static str {
        self.pick("empty for now", "vide pour l'instant")
    }

    pub fn space_private(&self) -> &'static str {
        self.pick("private", "privé")
    }

    pub fn space_what_it_does(&self) -> [&'static str; 2] {
        [
            self.pick(
                "The folder gets its own Git repository.",
                "Le dossier reçoit son propre dépôt Git.",
            ),
            self.pick(
                "Whoever you invite sees that one, never the rest of your store.",
                "Qui tu invites voit celui-là, jamais le reste de ton coffre.",
            ),
        ]
    }

    /// They read the folder in the repository it is about to leave.
    pub fn space_others_join_too(&self, names: &[String]) -> String {
        let who = self.list(names);
        match (self.lang, names.len()) {
            (Lang::En, 1) => format!("{who} reads it already: they will have to join it."),
            (Lang::En, _) => format!("{who} read it already: they will have to join it."),
            (Lang::Fr, 1) => format!("{who} le lit déjà : cette personne devra le rejoindre."),
            (Lang::Fr, _) => format!("{who} le lisent déjà : ces personnes devront le rejoindre."),
        }
    }

    pub fn space_starts_today(&self) -> &'static str {
        self.pick(
            "Its history starts today: the old versions stay in the one of your store.",
            "Son historique commence aujourd'hui : les anciennes versions restent dans celui de ton coffre.",
        )
    }

    pub fn space_other_owners(&self) -> &'static str {
        self.pick(
            "To put it in an organization: ",
            "Pour le mettre dans une organisation : ",
        )
    }

    pub fn space_share_question(&self, folder: &str) -> String {
        match self.lang {
            Lang::En => format!("Share {folder}?"),
            Lang::Fr => format!("Partager {folder} ?"),
        }
    }

    pub fn space_sharing(&self) -> &'static str {
        self.pick("Creating the repository…", "Création du dépôt…")
    }

    pub fn space_shared(&self, folder: &str, remote: &str) -> String {
        match self.lang {
            Lang::En => format!("{folder} is shared on {remote}"),
            Lang::Fr => format!("{folder} est partagé sur {remote}"),
        }
    }

    pub fn space_one_invited(&self, login: &str) -> String {
        match self.lang {
            Lang::En => format!("{login} invited"),
            Lang::Fr => format!("{login} sur invitation"),
        }
    }

    pub fn space_to_invite(&self) -> &'static str {
        self.pick("To invite someone: ", "Pour inviter quelqu'un : ")
    }

    pub fn space_already_shared(&self, folder: &str, remote: &str) -> String {
        match self.lang {
            Lang::En => format!("{folder} is already shared on {remote}."),
            Lang::Fr => format!("{folder} est déjà partagé sur {remote}."),
        }
    }

    pub fn space_shared_elsewhere(&self, folder: &str, remote: &str) -> String {
        match self.lang {
            Lang::En => format!("{folder} is already shared on {remote}. Nothing was changed."),
            Lang::Fr => format!("{folder} est déjà partagé sur {remote}. Rien n'a été changé."),
        }
    }

    pub fn space_choose_an_empty_one(&self) -> &'static str {
        self.pick(
            "Choose another name (--name), or an empty repository (--url).",
            "Choisis un autre nom (--name), ou un dépôt vide (--url).",
        )
    }

    /// Something stopped after the folder got its repository here.
    pub fn space_waits_for_its_repository(&self, folder: &str) -> String {
        match self.lang {
            Lang::En => format!(
                "{folder} is on {} only for now. Nothing is lost.",
                self.here()
            ),
            Lang::Fr => format!(
                "{folder} est sur {} seulement, pour l'instant. Rien n'est perdu.",
                self.here()
            ),
        }
    }

    pub fn space_to_go_on(&self) -> &'static str {
        self.pick("To go on from here: ", "Pour reprendre ici : ")
    }

    // --- invite

    pub fn space_has_no_repository(&self, folder: &str) -> String {
        match self.lang {
            Lang::En => format!("{folder} is on {} only.", self.here()),
            Lang::Fr => format!("{folder} est sur {} seulement.", self.here()),
        }
    }

    pub fn space_to_give_it_one(&self) -> &'static str {
        self.pick("To give it a repository: ", "Pour lui donner un dépôt : ")
    }

    pub fn space_not_on_github(&self, folder: &str, remote: &str) -> String {
        match self.lang {
            Lang::En => format!("{folder} is on {remote}: only GitHub lets me invite."),
            Lang::Fr => format!("{folder} est sur {remote} : je ne sais inviter que sur GitHub."),
        }
    }

    pub fn space_invite_question(&self, folder: &str, login: &str) -> String {
        match self.lang {
            Lang::En => format!("Invite {login} to {folder}?"),
            Lang::Fr => format!("Inviter {login} dans {folder} ?"),
        }
    }

    pub fn space_invited(&self, login: &str, folder: &str) -> String {
        match self.lang {
            Lang::En => format!("Invitation to {folder} sent to {login}"),
            Lang::Fr => format!("Invitation à {folder} envoyée à {login}"),
        }
    }

    pub fn space_no_such_account(&self, login: &str) -> String {
        match self.lang {
            Lang::En => format!("GitHub could not invite {login}."),
            Lang::Fr => format!("GitHub n'a pas pu inviter {login}."),
        }
    }

    pub fn space_no_such_account_why(&self, repository: &str) -> String {
        match self.lang {
            Lang::En => format!(
                "There is no such account, or yours does not manage {repository}. Nobody was invited."
            ),
            Lang::Fr => format!(
                "Ce compte n'existe pas, ou le tien ne gère pas {repository}. Personne n'a été invité."
            ),
        }
    }

    // --- accept

    /// Where a key was found.
    pub fn space_in(&self, folder: &str) -> String {
        match self.lang {
            Lang::En => format!("the space {folder}"),
            Lang::Fr => format!("l'espace {folder}"),
        }
    }

    pub fn space_nobody_asks(&self, folder: &str) -> String {
        match self.lang {
            Lang::En => format!("Nobody asks to read {folder}."),
            Lang::Fr => format!("Personne ne demande à lire {folder}."),
        }
    }

    pub fn space_how_to_ask(&self) -> &'static str {
        self.pick(
            "The person joins first, on their computer: chjave space join",
            "La personne le rejoint d'abord, sur son ordinateur : chjave space join",
        )
    }

    pub fn space_several_ask(&self, folder: &str, names: &[String]) -> String {
        let who = self.list(names);
        match self.lang {
            Lang::En => format!("Several keys wait in {folder}: {who}."),
            Lang::Fr => format!("Plusieurs clés attendent dans {folder} : {who}."),
        }
    }

    pub fn space_which_person(&self) -> &'static str {
        self.pick("Whose key do you check?", "La clé de qui vérifies-tu ?")
    }

    pub fn space_no_such_key(&self, folder: &str) -> String {
        match self.lang {
            Lang::En => format!("No key in {folder} has this fingerprint."),
            Lang::Fr => format!("Aucune clé de {folder} n'a cette empreinte."),
        }
    }

    // --- join

    pub fn space_no_invitation(&self, account: &str) -> String {
        match self.lang {
            Lang::En => format!("GitHub holds no invitation for {account}."),
            Lang::Fr => format!("GitHub n'a pas d'invitation pour {account}."),
        }
    }

    pub fn space_with_an_address(&self) -> &'static str {
        self.pick(
            "Ask for one. Or, with an address: ",
            "Demandes-en une. Ou, avec une adresse : ",
        )
    }

    pub fn space_invited_to(&self, repositories: &str) -> String {
        match self.lang {
            Lang::En => format!("You are invited to {repositories}."),
            Lang::Fr => format!("On t'invite dans {repositories}."),
        }
    }

    pub fn space_to_join_it(&self) -> &'static str {
        self.pick("Say which one: ", "Dis lequel : ")
    }

    pub fn space_from(&self, login: &str) -> String {
        match self.lang {
            Lang::En => format!("{login} invites you"),
            Lang::Fr => format!("{login} t'invite"),
        }
    }

    pub fn space_join_question(&self) -> &'static str {
        self.pick("Join it?", "Rejoindre ?")
    }

    /// Beside an invitation to a repository that does not look like one
    /// Chjave made.
    pub fn space_not_made_here(&self) -> &'static str {
        self.pick("not made by Chjave", "pas créé par Chjave")
    }

    pub fn space_which_invitation(&self) -> &'static str {
        self.pick("Which one do you join?", "Lequel rejoins-tu ?")
    }

    pub fn space_name_taken(&self, folder: &str) -> String {
        match self.lang {
            Lang::En => format!("Your store already uses the name {folder}."),
            Lang::Fr => format!("Le nom {folder} sert déjà dans ton coffre."),
        }
    }

    pub fn space_choose_another_name(&self) -> &'static str {
        self.pick("Choose another one: --as", "Choisis-en un autre : --as")
    }

    pub fn space_which_name(&self) -> &'static str {
        self.pick(
            "What do you call this folder here?",
            "Comment appelles-tu ce dossier ici ?",
        )
    }

    pub fn space_fetching(&self, remote: &str) -> String {
        match self.lang {
            Lang::En => format!("Fetching {remote}…"),
            Lang::Fr => format!("Récupération de {remote}…"),
        }
    }

    pub fn space_joined(&self, folder: &str) -> String {
        match self.lang {
            Lang::En => format!("{folder} is here"),
            Lang::Fr => format!("{folder} est là"),
        }
    }

    pub fn space_request_not_sent(&self) -> &'static str {
        self.pick(
            "Your key did not leave: nobody can see yet that you ask to read.",
            "Ta clé n'est pas partie : personne ne voit encore que tu demandes à lire.",
        )
    }

    /// Before the command of the person who lets you in.
    pub fn space_they_then_type(&self) -> &'static str {
        self.pick(
            "Your request waits for them in the app, or with: ",
            "Ta demande les attend dans l'app, ou avec : ",
        )
    }

    pub fn space_you_read_but(&self, names: &[String]) -> String {
        let who = self.list(names);
        match self.lang {
            Lang::En => {
                format!("You can read it. To write there, check the key of {who}.")
            }
            Lang::Fr => {
                format!("Tu peux le lire. Pour y écrire, vérifie la clé de {who}.")
            }
        }
    }

    // --- leave

    /// It is nowhere else.
    pub fn space_would_be_lost(&self, entries: usize) -> String {
        match (self.lang, entries) {
            (Lang::En, 1) => "Its entry would be lost.".to_string(),
            (Lang::En, n) => format!("Its {n} entries would be lost."),
            (Lang::Fr, 1) => "Son entrée serait perdue.".to_string(),
            (Lang::Fr, n) => format!("Ses {n} entrées seraient perdues."),
        }
    }

    pub fn space_may_be_lost(&self, entries: usize) -> String {
        match (self.lang, entries) {
            (Lang::En, 1) => "If nobody else has this space, its entry is lost.".to_string(),
            (Lang::En, n) => {
                format!("If nobody else has this space, its {n} entries are lost.")
            }
            (Lang::Fr, 1) => {
                "Si personne d'autre n'a cet espace, son entrée est perdue.".to_string()
            }
            (Lang::Fr, n) => {
                format!("Si personne d'autre n'a cet espace, ses {n} entrées sont perdues.")
            }
        }
    }

    pub fn space_the_others_keep_it(&self, entries: usize) -> String {
        let here = self.here();
        match (self.lang, entries) {
            (Lang::En, 1) => format!(
                "Its entry leaves {here}. The repository and the others keep it, and you can join again."
            ),
            (Lang::En, n) => format!(
                "Its {n} entries leave {here}. The repository and the others keep them, and you can join again."
            ),
            (Lang::Fr, 1) => format!(
                "Son entrée quitte {here}. Le dépôt et les autres la gardent, et tu peux revenir."
            ),
            (Lang::Fr, n) => format!(
                "Ses {n} entrées quittent {here}. Le dépôt et les autres les gardent, et tu peux revenir."
            ),
        }
    }

    pub fn space_leave_question(&self, folder: &str) -> String {
        let here = self.here();
        match self.lang {
            Lang::En => format!("Take {folder} off {here}?"),
            Lang::Fr => format!("Retirer {folder} de {here} ?"),
        }
    }

    pub fn space_checking(&self, remote: &str) -> String {
        match self.lang {
            Lang::En => format!("Checking that {remote} has everything…"),
            Lang::Fr => format!("Vérification que {remote} a tout…"),
        }
    }

    pub fn space_left(&self, folder: &str) -> String {
        let here = self.here();
        match self.lang {
            Lang::En => format!("{folder} is off {here}"),
            Lang::Fr => format!("{folder} n'est plus sur {here}"),
        }
    }

    pub fn space_to_come_back(&self) -> &'static str {
        self.pick("To come back: ", "Pour revenir : ")
    }

    pub fn space_not_recorded(&self, folder: &str, files: usize) -> String {
        match (self.lang, files) {
            (Lang::En, 1) => {
                format!("A file of {folder} was changed by hand, and is in no history.")
            }
            (Lang::En, n) => {
                format!("{n} files of {folder} were changed by hand, and are in no history.")
            }
            (Lang::Fr, 1) => {
                format!(
                    "Un fichier de {folder} a changé à la main, et n'est dans aucun historique."
                )
            }
            (Lang::Fr, n) => format!(
                "{n} fichiers de {folder} ont changé à la main, et ne sont dans aucun historique."
            ),
        }
    }

    pub fn space_to_see_them(&self) -> &'static str {
        self.pick("To see: ", "Pour voir : ")
    }

    /// The repository did not confirm that it has everything.
    pub fn space_still_here(&self, folder: &str, entries: usize) -> String {
        let lost = self.space_may_be_lost(entries);
        match self.lang {
            Lang::En => format!("{folder} is still here. {lost}"),
            Lang::Fr => format!("{folder} est toujours là. {lost}"),
        }
    }

    /// Before a command.
    pub fn space_leave_anyway(&self) -> &'static str {
        self.pick("To take it off anyway: ", "Pour le retirer quand même : ")
    }
}
