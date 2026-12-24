//! Every sentence a person reads, in English and in French, side by side.
//!
//! No command writes a sentence itself: it asks this catalogue for one by
//! name (`m.copied(path)`). So a translation can be read and corrected in
//! one place, and adding a language means adding a case here, nothing
//! elsewhere.
//!
//! The French is the one of the mockups: "tu", short sentences, and
//! Chjave says "je". A sentence without parameters is a `&'static str`;
//! one that carries a name or a number is built on demand.
//!
//! What a program reads (commands, options, `--field` names, JSON keys)
//! is not here: it is English everywhere and never changes.
//!
//! The newer commands keep their sentences in a file of their own, in
//! `messages/`.

mod edit;
mod file;
mod log;
mod mv;
mod questions;
mod restore;
mod rm;
mod share;
mod space;

use chjave_core::expand::TemplateProblem;

use crate::cli::Field;
use crate::commands::add::form::Step;
use crate::exit::Exit;
use crate::history::Kind;
use crate::lang::Lang;

// Not `Copy` on purpose: it is passed around by reference, `&Messages`.
#[derive(Debug, Clone)]
pub struct Messages {
    lang: Lang,
}

impl Messages {
    pub fn new(lang: Lang) -> Self {
        Self { lang }
    }

    /// The sentence in the current language.
    fn pick(&self, en: &'static str, fr: &'static str) -> &'static str {
        match self.lang {
            Lang::En => en,
            Lang::Fr => fr,
        }
    }

    fn is_french(&self) -> bool {
        self.lang == Lang::Fr
    }

    /// "this Mac" on a Mac, "this machine" elsewhere.
    fn here(&self) -> &'static str {
        if cfg!(target_os = "macos") {
            self.pick("this Mac", "ce Mac")
        } else {
            self.pick("this machine", "cette machine")
        }
    }

    /// "A", "A and B", "A, B and C".
    fn list(&self, names: &[String]) -> String {
        let and = self.pick(" and ", " et ");
        match names {
            [] => String::new(),
            [one] => one.clone(),
            [first @ .., last] => format!("{}{and}{last}", first.join(", ")),
        }
    }

    /// A count with its noun: "1 entry", "23 entries". In French zero is
    /// singular: "0 entrée".
    fn count(&self, n: usize, en: (&str, &str), fr: (&str, &str)) -> String {
        match self.lang {
            Lang::En => format!("{n} {}", if n == 1 { en.0 } else { en.1 }),
            Lang::Fr => format!("{n} {}", if n <= 1 { fr.0 } else { fr.1 }),
        }
    }

    // ------------------------------------------------------------ words

    pub fn tagline(&self) -> &'static str {
        self.pick(
            "your passwords in the terminal. An interface for pass.",
            "tes mots de passe dans le terminal. Une interface pour pass.",
        )
    }

    pub fn entries(&self, n: usize) -> String {
        self.count(n, ("entry", "entries"), ("entrée", "entrées"))
    }

    pub fn folders(&self, n: usize) -> String {
        self.count(n, ("folder", "folders"), ("dossier", "dossiers"))
    }

    pub fn characters(&self, n: usize) -> String {
        self.count(n, ("character", "characters"), ("caractère", "caractères"))
    }

    pub fn digits(&self, n: usize) -> String {
        self.count(n, ("digit", "digits"), ("chiffre", "chiffres"))
    }

    /// The strength of a generated password: exact, so rounded plainly.
    pub fn bits(&self, entropy: f64) -> String {
        format!("{:.0} bits", entropy)
    }

    /// The strength of a typed password: a guess, and said so.
    pub fn about_bits(&self, entropy: f64) -> String {
        match self.lang {
            Lang::En => format!("about {entropy:.0} bits"),
            Lang::Fr => format!("environ {entropy:.0} bits"),
        }
    }

    /// What a random password is made of.
    pub fn families(&self, digits: bool, symbols: bool) -> String {
        let mut families = vec![self.pick("letters", "lettres")];
        if digits {
            families.push(self.pick("digits", "chiffres"));
        }
        if symbols {
            families.push(self.pick("symbols", "symboles"));
        }
        families.join(", ")
    }

    pub fn pin_advice(&self) -> &'static str {
        self.pick(
            "for a code, not for an account",
            "pour un code, pas pour un compte",
        )
    }

    pub fn yes_no(&self, yes: bool) -> &'static str {
        if yes {
            self.pick("yes", "oui")
        } else {
            self.pick("no", "non")
        }
    }

    /// "[Y/n]": the capital is what Enter alone answers.
    pub fn yes_no_choices(&self, default: bool) -> String {
        match (self.lang, default) {
            (Lang::En, true) => "[Y/n]",
            (Lang::En, false) => "[y/N]",
            (Lang::Fr, true) => "[O/n]",
            (Lang::Fr, false) => "[o/N]",
        }
        .to_string()
    }

    /// Reads a yes or a no. Both languages are understood in both.
    pub fn read_yes_no(&self, answer: &str) -> Option<bool> {
        match answer {
            "y" | "yes" | "o" | "oui" => Some(true),
            "n" | "no" | "non" => Some(false),
            _ => None,
        }
    }

    pub fn word_sent(&self) -> &'static str {
        self.pick("sent", "envoyé")
    }

    pub fn word_system(&self) -> &'static str {
        self.pick("the system", "le système")
    }

    pub fn word_detail(&self) -> &'static str {
        self.pick("detail", "détail")
    }

    // ------------------------------------------------------------ dates

    pub fn just_now(&self) -> String {
        self.pick("just now", "à l'instant").to_string()
    }

    pub fn minutes_ago(&self, n: u64) -> String {
        match self.lang {
            Lang::En => format!("{n} min ago"),
            Lang::Fr => format!("il y a {n} min"),
        }
    }

    pub fn hours_ago(&self, n: u64) -> String {
        match self.lang {
            Lang::En => format!("{n} h ago"),
            Lang::Fr => format!("il y a {n} h"),
        }
    }

    pub fn today(&self) -> String {
        self.pick("today", "aujourd'hui").to_string()
    }

    pub fn yesterday(&self) -> String {
        self.pick("yesterday", "hier").to_string()
    }

    /// The name of a day. 0 is Monday.
    pub fn weekday(&self, monday_zero: i8) -> String {
        const EN: [&str; 7] = [
            "Monday",
            "Tuesday",
            "Wednesday",
            "Thursday",
            "Friday",
            "Saturday",
            "Sunday",
        ];
        const FR: [&str; 7] = [
            "lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche",
        ];
        let index = monday_zero.clamp(0, 6) as usize;
        self.pick(EN[index], FR[index]).to_string()
    }

    /// "Nov 12" or "Nov 12, 2026"; "12 nov." or "12 nov. 2026".
    pub fn date(&self, day: i8, month: i8, year: Option<i16>) -> String {
        const EN: [&str; 12] = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ];
        const FR: [&str; 12] = [
            "janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.",
            "nov.", "déc.",
        ];
        let index = (month.clamp(1, 12) - 1) as usize;
        match (self.lang, year) {
            (Lang::En, Some(year)) => format!("{} {day}, {year}", EN[index]),
            (Lang::En, None) => format!("{} {day}", EN[index]),
            (Lang::Fr, Some(year)) => format!("{day} {} {year}", FR[index]),
            (Lang::Fr, None) => format!("{day} {}", FR[index]),
        }
    }

    /// "Nov 12, 2026 by Ada".
    pub fn date_by(&self, date: &str, author: &str) -> String {
        match self.lang {
            Lang::En => format!("{date} by {author}"),
            Lang::Fr => format!("{date} par {author}"),
        }
    }

    // ------------------------------------------------------------ copying

    pub fn copied(&self, path: &str) -> String {
        match self.lang {
            Lang::En => format!("{path} copied"),
            Lang::Fr => format!("{path} copié"),
        }
    }

    pub fn otp_copied(&self, path: &str) -> String {
        match self.lang {
            Lang::En => format!("2FA code for {path} copied"),
            Lang::Fr => format!("code 2FA de {path} copié"),
        }
    }

    pub fn field_copied(&self, label: &str, path: &str) -> String {
        match self.lang {
            Lang::En => format!("{label} for {path} copied"),
            Lang::Fr => format!("{label} de {path} copié"),
        }
    }

    pub fn password_copied(&self) -> String {
        self.pick("password copied", "mot de passe copié")
            .to_string()
    }

    pub fn pin_copied(&self) -> String {
        self.pick("code copied", "code copié").to_string()
    }

    pub fn cleared_in(&self, seconds: u64) -> String {
        match self.lang {
            Lang::En => format!("cleared from the clipboard in {seconds} s"),
            Lang::Fr => format!("effacé du presse-papiers dans {seconds} s"),
        }
    }

    pub fn it_changes_in(&self, seconds: u64) -> String {
        match self.lang {
            Lang::En => format!("it changes in {seconds} s"),
            Lang::Fr => format!("il change dans {seconds} s"),
        }
    }

    pub fn changes_in(&self, seconds: u64) -> String {
        match self.lang {
            Lang::En => format!("changes in {seconds} s"),
            Lang::Fr => format!("change dans {seconds} s"),
        }
    }

    pub fn clipboard_failed(&self) -> &'static str {
        self.pick(
            "I could not copy to the clipboard.",
            "Je n'ai pas pu copier dans le presse-papiers.",
        )
    }

    // ------------------------------------------------------------ labels

    pub fn label_password(&self) -> &'static str {
        self.pick("password", "mot de passe")
    }

    pub fn label_username(&self) -> &'static str {
        self.pick("username", "identifiant")
    }

    pub fn label_url(&self) -> &'static str {
        self.pick("website", "site web")
    }

    pub fn label_otp(&self) -> &'static str {
        self.pick("2fa code", "code 2fa")
    }

    pub fn label_notes(&self) -> &'static str {
        "notes"
    }

    pub fn label_env(&self) -> &'static str {
        "variable"
    }

    pub fn label_expires(&self) -> &'static str {
        self.pick("expires", "expire le")
    }

    pub fn label_readers(&self) -> &'static str {
        self.pick("readable by", "lisible par")
    }

    pub fn label_modified(&self) -> &'static str {
        self.pick("modified", "modifié")
    }

    pub fn label_store(&self) -> &'static str {
        self.pick("store", "coffre")
    }

    pub fn label_key(&self) -> &'static str {
        self.pick("key", "clé")
    }

    pub fn label_remote(&self) -> &'static str {
        self.pick("remote", "dépôt")
    }

    pub fn label_remote_long(&self) -> &'static str {
        self.pick("remote", "dépôt distant")
    }

    pub fn label_sync(&self) -> &'static str {
        self.pick("sync", "synchro")
    }

    pub fn label_clipboard(&self) -> &'static str {
        self.pick("clipboard", "presse-papiers")
    }

    /// The name of a field in a sentence: "username for x copied".
    pub fn field_label(&self, field: Field) -> &'static str {
        match field {
            Field::Password => self.label_password(),
            Field::Username => self.label_username(),
            Field::Url => self.label_url(),
            Field::Otp => self.label_otp(),
            Field::Notes => self.label_notes(),
            Field::Env => self.label_env(),
            Field::Expires => self.label_expires(),
        }
    }

    /// "in 86 days", "tomorrow".
    pub fn expires_in(&self, days: i64) -> String {
        match (self.lang, days) {
            (Lang::En, 1) => "tomorrow".to_string(),
            (Lang::En, _) => format!("in {days} days"),
            (Lang::Fr, 1) => "demain".to_string(),
            (Lang::Fr, _) => format!("dans {days} jours"),
        }
    }

    /// "2 keys expire soon", for `total` keys of which some `expired`.
    pub fn keys_due(&self, expired: usize, total: usize) -> String {
        let keys = self.count(total, ("key", "keys"), ("clé", "clés"));
        match (self.lang, expired, total) {
            (Lang::En, 0, 1) => format!("{keys} expires soon"),
            (Lang::En, 0, _) => format!("{keys} expire soon"),
            (Lang::Fr, 0, 1) => format!("{keys} expire bientôt"),
            (Lang::Fr, 0, _) => format!("{keys} expirent bientôt"),
            (Lang::En, ..) if expired == total => format!("{keys} expired"),
            (Lang::Fr, 1, 1) => format!("{keys} a expiré"),
            (Lang::Fr, ..) if expired == total => format!("{keys} ont expiré"),
            (Lang::En, ..) => format!("{keys} to renew"),
            (Lang::Fr, ..) => format!("{keys} à renouveler"),
        }
    }

    pub fn and_more(&self, n: usize) -> String {
        match self.lang {
            Lang::En => format!("and {n} more"),
            Lang::Fr => format!("et {n} de plus"),
        }
    }

    /// "expired today", "expired 4 days ago".
    pub fn expired_ago(&self, days: i64) -> String {
        match (self.lang, days) {
            (Lang::En, 0) => "expires today".to_string(),
            (Lang::En, 1) => "expired yesterday".to_string(),
            (Lang::En, _) => format!("expired {days} days ago"),
            (Lang::Fr, 0) => "expire aujourd'hui".to_string(),
            (Lang::Fr, 1) => "expiré hier".to_string(),
            (Lang::Fr, _) => format!("expiré depuis {days} jours"),
        }
    }

    pub fn bad_variable_name(&self, name: &str) -> String {
        match self.lang {
            Lang::En => format!(
                "“{name}” cannot be a variable name: letters, digits and _, not starting with a digit."
            ),
            Lang::Fr => format!(
                "« {name} » ne peut pas être un nom de variable : des lettres, des chiffres et _, sans commencer par un chiffre."
            ),
        }
    }

    pub fn bad_day(&self, day: &str) -> String {
        match self.lang {
            Lang::En => format!("“{day}” is not a date. Write it as 2027-03-01."),
            Lang::Fr => format!("« {day} » n'est pas une date. Écris-la comme 2027-03-01."),
        }
    }

    // ------------------------------------------------------------ show

    pub fn hidden_lines(&self, n: usize) -> String {
        match (self.lang, n) {
            (Lang::En, 1) => "1 hidden line".to_string(),
            (Lang::En, _) => format!("{n} hidden lines"),
            (Lang::Fr, 0 | 1) => format!("{n} ligne masquée"),
            (Lang::Fr, _) => format!("{n} lignes masquées"),
        }
    }

    pub fn hint_clip(&self) -> &'static str {
        self.pick("-c copies the password", "-c copie le mot de passe")
    }

    pub fn hint_reveal(&self) -> &'static str {
        self.pick("--reveal shows it", "--reveal l'affiche")
    }

    pub fn hint_otp(&self) -> &'static str {
        self.pick("chjave otp gives the code", "chjave otp donne le code")
    }

    pub fn no_such_field(&self, path: &str, name: &str) -> String {
        match self.lang {
            Lang::En => format!("{path} has no “{name}” field."),
            Lang::Fr => format!("{path} n'a pas de champ « {name} »."),
        }
    }

    // ------------------------------------------------------------ ls

    pub fn no_such_folder(&self, folder: &str) -> String {
        match self.lang {
            Lang::En => format!("There is no “{folder}” folder in the store."),
            Lang::Fr => format!("Aucun dossier « {folder} » dans le coffre."),
        }
    }

    pub fn shared_with(&self, names: &[String]) -> String {
        match self.lang {
            Lang::En => format!("shared with {}", self.list(names)),
            Lang::Fr => format!("partagé avec {}", self.list(names)),
        }
    }

    pub fn folder_shared_with(&self, folder: &str, names: &[String]) -> String {
        match self.lang {
            Lang::En => format!("{folder}/ is shared with {}", self.list(names)),
            Lang::Fr => format!("{folder}/ est partagé avec {}", self.list(names)),
        }
    }

    pub fn encrypted_for(&self, names: &[String]) -> String {
        match self.lang {
            Lang::En => format!("encrypted for {}", self.list(names)),
            Lang::Fr => format!("chiffré pour {}", self.list(names)),
        }
    }

    // ------------------------------------------------------------ sync, status

    pub fn received(&self) -> String {
        self.pick("↓ received", "↓ reçu").to_string()
    }

    pub fn sent(&self) -> String {
        self.pick("↑ sent", "↑ envoyé").to_string()
    }

    pub fn changes(&self, n: usize) -> String {
        self.count(n, ("change", "changes"), ("changement", "changements"))
    }

    /// "2 changes from Ada". French elides before a vowel: "d'Ada".
    pub fn changes_from(&self, n: usize, authors: &[&str]) -> String {
        let names: Vec<String> = authors.iter().map(|name| name.to_string()).collect();
        let list = self.list(&names);
        match self.lang {
            Lang::En => format!("{} from {list}", self.changes(n)),
            Lang::Fr => {
                let vowel = list.chars().next().is_some_and(|c| {
                    "aeiouyhàâéèêëîïôöùûü".contains(c.to_lowercase().next().unwrap_or(c))
                });
                let of = if vowel { "d'" } else { "de " };
                format!("{} {of}{list}", self.changes(n))
            }
        }
    }

    pub fn change_kind(&self, kind: Kind) -> &'static str {
        match kind {
            Kind::Added => self.pick("added", "ajouté"),
            Kind::Edited => self.pick("edited", "modifié"),
            Kind::Removed => self.pick("removed", "supprimé"),
            Kind::Renamed => self.pick("renamed", "renommé"),
            Kind::Restored => self.pick("restored", "restauré"),
            Kind::Settled => self.pick("conflict settled", "conflit réglé"),
            Kind::Imported => self.pick("imported", "importé"),
            Kind::Shared => self.pick("shared", "partagé"),
            Kind::Unshared => self.pick("someone taken off", "accès retiré"),
            Kind::Opened => self.pick("made a space", "devenu un espace"),
            Kind::Joined => self.pick("joined", "rejoint"),
            Kind::Left => self.pick("left", "retiré"),
            // With the names of the files: see `log_files`.
            Kind::FileAdded | Kind::FileReplaced | Kind::FileRemoved | Kind::FileRenamed => {
                self.pick("files changed", "fichiers modifiés")
            }
            Kind::Other => "",
        }
    }

    pub fn up_to_date(&self) -> &'static str {
        self.pick("Up to date", "À jour")
    }

    /// How long something took: "1.4 s", with a comma in French.
    pub fn took(&self, seconds: f64) -> String {
        let text = format!("{seconds:.1} s");
        if self.is_french() {
            text.replace('.', ",")
        } else {
            text
        }
    }

    pub fn connecting(&self, remote: &str) -> String {
        match self.lang {
            Lang::En => format!("connecting to {remote}…"),
            Lang::Fr => format!("connexion à {remote}…"),
        }
    }

    pub fn not_sent_offline(&self, host: &str) -> String {
        match self.lang {
            Lang::En => format!("Not sent yet: {host} is not answering."),
            Lang::Fr => format!("Pas encore envoyé : {host} ne répond pas."),
        }
    }

    pub fn not_sent_conflict(&self) -> String {
        self.pick(
            "Not sent yet: the same entry changed on both sides.",
            "Pas encore envoyé : la même entrée a changé des deux côtés.",
        )
        .to_string()
    }

    pub fn not_sent_other(&self) -> String {
        self.pick(
            "Not sent yet: Git failed.",
            "Pas encore envoyé : Git a échoué.",
        )
        .to_string()
    }

    /// "3 changes to send.", as a sentence.
    pub fn to_send_sentence(&self, n: usize) -> String {
        match self.lang {
            Lang::En => format!("{} to send.", self.changes(n)),
            Lang::Fr => format!("{} à envoyer.", self.changes(n)),
        }
    }

    /// "3 to send", on its badge.
    pub fn to_send(&self, n: usize) -> String {
        match self.lang {
            Lang::En => format!("{n} to send"),
            Lang::Fr => format!("{n} à envoyer"),
        }
    }

    pub fn to_receive(&self, n: usize) -> String {
        match self.lang {
            Lang::En => format!("{n} to receive"),
            Lang::Fr => format!("{n} à recevoir"),
        }
    }

    pub fn status_up_to_date(&self) -> &'static str {
        self.pick("up to date", "à jour")
    }

    pub fn synced(&self) -> &'static str {
        self.pick("synced", "synchronisé")
    }

    pub fn last_sync(&self, when: &str) -> String {
        match self.lang {
            Lang::En => format!("last sync {when}"),
            Lang::Fr => format!("dernière synchro {when}"),
        }
    }

    pub fn uncommitted(&self, n: usize) -> String {
        self.count(
            n,
            ("uncommitted file", "uncommitted files"),
            ("fichier non enregistré", "fichiers non enregistrés"),
        )
    }

    pub fn status_no_repository(&self) -> &'static str {
        self.pick("no Git repository", "pas de dépôt Git")
    }

    pub fn status_no_remote(&self) -> &'static str {
        self.pick("no remote", "pas de dépôt distant")
    }

    /// The mockup says "they will leave by themselves when the network is
    /// back". Nothing runs in the background here, so this says what is
    /// true: the next change tries again.
    pub fn status_will_leave(&self) -> &'static str {
        self.pick(
            "They will leave with the next change, or now with",
            "Ils partiront au prochain changement, ou tout de suite avec",
        )
    }

    // ------------------------------------------------------------ selector

    pub fn picker_placeholder(&self) -> &'static str {
        self.pick("Search for an entry", "Chercher une entrée")
    }

    pub fn picker_no_match(&self) -> &'static str {
        self.pick("No entry matches.", "Aucune entrée ne correspond.")
    }

    /// What the list hides above and below what it shows.
    pub fn picker_more(&self, above: usize, below: usize) -> String {
        let up = match self.lang {
            Lang::En => format!("↑ {above} above"),
            Lang::Fr => format!("↑ {above} au-dessus"),
        };
        let down = match self.lang {
            Lang::En => format!("↓ {below} more"),
            Lang::Fr => format!("↓ {below} de plus"),
        };
        match (above, below) {
            (0, _) => down,
            (_, 0) => up,
            _ => format!("{up} · {down}"),
        }
    }

    pub fn key_copy(&self) -> &'static str {
        self.pick("copy", "copier")
    }

    pub fn key_otp(&self) -> &'static str {
        self.pick("2fa code", "code 2fa")
    }

    pub fn key_quit(&self) -> &'static str {
        self.pick("quit", "quitter")
    }

    pub fn store_is_empty(&self) -> &'static str {
        self.pick("The store is empty.", "Le coffre est vide.")
    }

    pub fn to_add_an_entry(&self) -> &'static str {
        self.pick("To add an entry: ", "Pour ajouter une entrée : ")
    }

    // ------------------------------------------------------------ add

    pub fn add_title(&self) -> &'static str {
        self.pick("New entry", "Nouvelle entrée")
    }

    pub fn add_label(&self, step: Step) -> &'static str {
        match step {
            Step::Path => self.pick("path", "chemin"),
            Step::Username => self.label_username(),
            Step::Url => self.label_url(),
            Step::Password => self.label_password(),
            Step::Otp => self.label_otp(),
        }
    }

    pub fn add_path_example(&self) -> String {
        self.pick("folder/name", "dossier/nom").to_string()
    }

    pub fn add_path_needed(&self) -> String {
        self.pick(
            "Give a path, for example mindlet/sentry.",
            "Donne un chemin, par exemple mindlet/sentry.",
        )
        .to_string()
    }

    pub fn add_optional(&self) -> String {
        self.pick("optional, ↵ to skip", "facultatif, ↵ pour passer")
            .to_string()
    }

    pub fn add_type_it(&self) -> String {
        self.pick("type it, it is not shown", "saisis-le, il ne s'affiche pas")
            .to_string()
    }

    pub fn add_paste_otp(&self) -> String {
        self.pick(
            "paste the otpauth:// address or the secret from the site, or ↵ to skip",
            "colle l'adresse otpauth:// ou la clé secrète du site, ou ↵ pour passer",
        )
        .to_string()
    }

    pub fn add_otp_invalid(&self) -> String {
        self.pick(
            "This is neither an otpauth:// address nor a secret.",
            "Ce n'est ni une adresse otpauth:// ni une clé secrète.",
        )
        .to_string()
    }

    pub fn add_generated(&self) -> &'static str {
        self.pick("generated", "généré")
    }

    pub fn add_typed(&self) -> &'static str {
        self.pick("typed", "saisi")
    }

    pub fn add_recognised(&self) -> &'static str {
        self.pick("recognised", "reconnu")
    }

    /// "6 digits, every 30 s".
    pub fn add_otp_shape(&self, digits: usize, period: u64) -> String {
        match self.lang {
            Lang::En => format!("{}, every {period} s", self.digits(digits)),
            Lang::Fr => format!("{}, toutes les {period} s", self.digits(digits)),
        }
    }

    pub fn key_next(&self) -> &'static str {
        self.pick("next", "suivant")
    }

    pub fn key_complete(&self) -> &'static str {
        self.pick("complete", "compléter")
    }

    pub fn key_back(&self) -> &'static str {
        self.pick("back", "revenir")
    }

    pub fn key_cancel(&self) -> &'static str {
        self.pick("cancel", "annuler")
    }

    pub fn key_type(&self) -> &'static str {
        self.pick("type it", "saisir")
    }

    pub fn key_regenerate(&self) -> &'static str {
        self.pick("regenerate", "régénérer")
    }

    pub fn key_save(&self) -> &'static str {
        self.pick("save", "enregistrer")
    }

    pub fn added(&self, path: &str) -> String {
        match self.lang {
            Lang::En => format!("{path} added"),
            Lang::Fr => format!("{path} ajouté"),
        }
    }

    pub fn add_password_copied(&self) -> &'static str {
        self.pick("Password copied", "Mot de passe copié")
    }

    pub fn add_cancelled(&self) -> &'static str {
        self.pick(
            "Cancelled, nothing was written.",
            "Annulé, rien n'a été écrit.",
        )
    }

    pub fn add_path_missing(&self) -> String {
        self.pick(
            "The path of the entry is missing: chjave add mindlet/sentry --gen",
            "Il manque le chemin de l'entrée : chjave add mindlet/sentry --gen",
        )
        .to_string()
    }

    pub fn add_stdin_is_terminal(&self) -> String {
        self.pick(
            "--password-stdin and --otp-stdin read the standard input: give it through a pipe or a file.",
            "--password-stdin et --otp-stdin lisent l'entrée standard : donne-la par un pipe ou un fichier.",
        )
        .to_string()
    }

    pub fn add_empty_password(&self) -> String {
        self.pick(
            "The password received on the standard input is empty.",
            "Le mot de passe reçu sur l'entrée standard est vide.",
        )
        .to_string()
    }

    // ------------------------------------------------------------ errors

    pub fn what_happened(&self) -> &'static str {
        self.pick("What happened", "Ce qui s'est passé")
    }

    pub fn what_to_do(&self) -> &'static str {
        self.pick("What to do", "Quoi faire")
    }

    /// "gpg says: “…”": the original message, quoted.
    pub fn tool_said(&self, tool: &str, message: &str) -> String {
        match self.lang {
            Lang::En => format!("{tool} says: “{message}”"),
            Lang::Fr => format!("{tool} dit : « {message} »"),
        }
    }

    pub fn not_found(&self, path: &str) -> String {
        match self.lang {
            Lang::En => format!("{path} does not exist."),
            Lang::Fr => format!("{path} n'existe pas."),
        }
    }

    pub fn did_you_mean(&self) -> &'static str {
        self.pick("Did you mean:", "Tu voulais peut-être :")
    }

    pub fn see_everything(&self) -> &'static str {
        self.pick("See everything: ", "Tout voir : ")
    }

    pub fn entry_exists(&self, path: &str) -> String {
        match self.lang {
            Lang::En => format!("{path} already exists."),
            Lang::Fr => format!("{path} existe déjà."),
        }
    }

    pub fn to_see_it(&self) -> &'static str {
        self.pick("To see it: ", "Pour le voir : ")
    }

    pub fn invalid_name(&self, path: &str) -> String {
        match self.lang {
            Lang::En => format!("“{path}” is not a valid entry name."),
            Lang::Fr => format!("« {path} » n'est pas un nom d'entrée valide."),
        }
    }

    pub fn invalid_name_rule(&self) -> &'static str {
        self.pick(
            "A name looks like folder/name, with no leading dot and no space around it.",
            "Un nom ressemble à dossier/nom, sans point au début ni espace autour.",
        )
    }

    pub fn store_missing(&self, place: &str) -> String {
        match self.lang {
            Lang::En => format!("There is no password store at {place}."),
            Lang::Fr => format!("Aucun coffre à {place}."),
        }
    }

    pub fn to_create_one(&self) -> &'static str {
        self.pick("To create one: ", "Pour en créer un : ")
    }

    pub fn store_unreadable(&self, place: &str) -> String {
        match self.lang {
            Lang::En => format!("I cannot read the store at {place}."),
            Lang::Fr => format!("Je n'arrive pas à lire le coffre à {place}."),
        }
    }

    pub fn gpg_missing(&self) -> &'static str {
        self.pick("GnuPG is not installed.", "GnuPG n'est pas installé.")
    }

    pub fn to_install_it(&self) -> &'static str {
        self.pick("To install it: ", "Pour l'installer : ")
    }

    pub fn key_missing(&self, key: &str) -> String {
        match self.lang {
            Lang::En => format!("The private key {key} is not on {}.", self.here()),
            Lang::Fr => format!("La clé privée {key} n'est pas sur {}.", self.here()),
        }
    }

    pub fn key_missing_why(&self) -> String {
        self.pick(
            "This entry is encrypted for a key whose private half is not here.",
            "Cette entrée est chiffrée pour une clé dont la moitié privée n'est pas ici.",
        )
        .to_string()
    }

    pub fn to_see_your_keys(&self) -> &'static str {
        self.pick("To see your keys: ", "Pour voir tes clés : ")
    }

    pub fn no_usable_key(&self) -> String {
        match self.lang {
            Lang::En => format!("No private key on {} opens the store.", self.here()),
            Lang::Fr => format!("Aucune clé privée sur {} n'ouvre le coffre.", self.here()),
        }
    }

    pub fn locked_no_prompt(&self) -> &'static str {
        self.pick(
            "Your key is locked, and I could not ask you for the passphrase.",
            "Ta clé est verrouillée, et je n'ai pas pu te demander la phrase secrète.",
        )
    }

    pub fn locked_no_prompt_why(&self, over_ssh: bool) -> String {
        match (self.lang, over_ssh) {
            (Lang::En, true) => {
                "You are connected over SSH. gpg-agent found no terminal to ask the question in."
            }
            (Lang::En, false) => {
                "gpg-agent found no window and no terminal to ask the question in."
            }
            (Lang::Fr, true) => {
                "Tu es connecté en SSH. gpg-agent n'a trouvé aucun terminal où poser la question."
            }
            (Lang::Fr, false) => {
                "gpg-agent n'a trouvé ni fenêtre ni terminal où poser la question."
            }
        }
        .to_string()
    }

    pub fn locked_cancelled(&self) -> &'static str {
        self.pick(
            "You cancelled the passphrase prompt.",
            "Tu as annulé la demande de phrase secrète.",
        )
    }

    pub fn locked_wrong(&self) -> &'static str {
        self.pick(
            "The passphrase is wrong.",
            "La phrase secrète n'est pas la bonne.",
        )
    }

    pub fn nothing_decrypted(&self) -> &'static str {
        self.pick("Nothing was decrypted.", "Rien n'a été déchiffré.")
    }

    pub fn no_recipients(&self) -> String {
        self.pick(
            "The store does not say who to encrypt for.",
            "Le coffre ne dit pas pour qui chiffrer.",
        )
        .to_string()
    }

    pub fn no_recipients_why(&self) -> String {
        self.pick(
            "Its .gpg-id file is missing.",
            "Il manque son fichier .gpg-id.",
        )
        .to_string()
    }

    pub fn to_repair(&self) -> &'static str {
        self.pick("To repair: ", "Pour réparer : ")
    }

    pub fn recipient_unusable(&self, key: &str) -> String {
        match self.lang {
            Lang::En => format!("I cannot encrypt for the key {key}."),
            Lang::Fr => format!("Je ne peux pas chiffrer pour la clé {key}."),
        }
    }

    pub fn recipient_unusable_why(&self) -> &'static str {
        self.pick(
            "Its public key is missing, expired, or not marked as trusted.",
            "Sa clé publique manque, a expiré, ou n'est pas marquée comme fiable.",
        )
    }

    pub fn to_see_what_gpg_says(&self) -> &'static str {
        self.pick(
            "To see what GnuPG says about it: ",
            "Pour voir ce qu'en dit GnuPG : ",
        )
    }

    pub fn no_key_found(&self) -> String {
        self.pick(
            "This file holds no public key.",
            "Ce fichier ne contient aucune clé publique.",
        )
        .to_string()
    }

    pub fn last_own_key(&self) -> String {
        self.pick(
            "That would leave no key of yours to open this folder.",
            "Il ne resterait plus aucune de tes clés pour ouvrir ce dossier.",
        )
        .to_string()
    }

    pub fn gpg_failed(&self) -> String {
        self.pick("GnuPG failed.", "GnuPG a échoué.").to_string()
    }

    pub fn no_otp(&self, path: &str) -> String {
        match self.lang {
            Lang::En => format!("{path} has no 2FA code."),
            Lang::Fr => format!("{path} n'a pas de code 2FA."),
        }
    }

    pub fn no_otp_here(&self) -> String {
        self.pick(
            "This entry has no 2FA code.",
            "Cette entrée n'a pas de code 2FA.",
        )
        .to_string()
    }

    pub fn invalid_otp(&self) -> String {
        self.pick(
            "The 2FA setup of this entry is not valid.",
            "Le réglage 2FA de cette entrée n'est pas valide.",
        )
        .to_string()
    }

    pub fn git_missing(&self) -> &'static str {
        self.pick("Git is not installed.", "Git n'est pas installé.")
    }

    pub fn not_a_repository(&self) -> &'static str {
        self.pick(
            "The store is not a Git repository.",
            "Le coffre n'est pas un dépôt Git.",
        )
    }

    pub fn nothing_to_sync(&self) -> &'static str {
        self.pick("There is nothing to sync.", "Il n'y a rien à synchroniser.")
    }

    pub fn to_make_it_one(&self) -> &'static str {
        self.pick("To make it one: ", "Pour en faire un dépôt : ")
    }

    pub fn no_remote(&self) -> &'static str {
        self.pick(
            "The store has no remote.",
            "Le coffre n'a pas de dépôt distant.",
        )
    }

    pub fn to_add_one(&self) -> &'static str {
        self.pick("To add one", "Pour en ajouter un")
    }

    pub fn offline(&self, host: &str) -> String {
        match self.lang {
            Lang::En => format!("I cannot reach {host}."),
            Lang::Fr => format!("Je n'arrive pas à joindre {host}."),
        }
    }

    /// The mockup says "no answer after 10 s". The core does not tell a
    /// timeout from a refusal, so this only says what is known.
    pub fn offline_why(&self, host: &str) -> String {
        match self.lang {
            Lang::En => format!("{host} is not answering. You are probably offline."),
            Lang::Fr => format!("{host} ne répond pas. Tu es sans doute hors ligne."),
        }
    }

    pub fn offline_nothing_lost(&self, pending: usize) -> String {
        let here = self.here();
        match (self.lang, pending) {
            (Lang::En, 0) => format!("Nothing is lost: everything is saved on {here}."),
            (Lang::En, 1) => format!("Nothing is lost: your change is saved on {here}."),
            (Lang::En, n) => format!("Nothing is lost: your {n} changes are saved on {here}."),
            (Lang::Fr, 0) => format!("Rien n'est perdu : tout est enregistré sur {here}."),
            (Lang::Fr, 1) => {
                format!("Rien n'est perdu : ton changement est enregistré sur {here}.")
            }
            (Lang::Fr, n) => {
                format!("Rien n'est perdu : tes {n} changements sont enregistrés sur {here}.")
            }
        }
    }

    pub fn offline_do_nothing(&self) -> &'static str {
        self.pick(
            "Nothing. Searching, copying and editing work without network.",
            "Rien. Chercher, copier et modifier marchent sans réseau.",
        )
    }

    /// As for `status_will_leave`: nothing sends in the background.
    pub fn offline_retry(&self) -> &'static str {
        self.pick(
            "Sending resumes with the next change, or now with",
            "L'envoi repartira au prochain changement, ou tout de suite avec",
        )
    }

    pub fn conflict(&self) -> &'static str {
        self.pick(
            "The same entry changed on both sides.",
            "La même entrée a changé des deux côtés.",
        )
    }

    pub fn conflict_why(&self) -> String {
        self.pick(
            "The store was left as it was: nothing is lost, nothing is sent.",
            "Le coffre est resté comme il était : rien n'est perdu, rien n'est envoyé.",
        )
        .to_string()
    }

    pub fn conflict_by_hand(&self) -> String {
        self.pick(
            "The Chjave app settles it field by field: Sync, then Settle the conflict. Or by hand, with Git:",
            "L'app Chjave le règle champ par champ : Synchro, puis Régler le conflit. Ou à la main, avec Git :",
        )
        .to_string()
    }

    pub fn space_overlap(&self, path: &str) -> String {
        match self.lang {
            Lang::En => format!("{path} already touches a space: one cannot hold another."),
            Lang::Fr => {
                format!("{path} touche déjà à un espace : l’un ne peut pas contenir l’autre.")
            }
        }
    }

    pub fn access_denied(&self) -> &'static str {
        self.pick(
            "The repository does not let you in.",
            "Le dépôt ne t'ouvre pas.",
        )
    }

    pub fn access_denied_why(&self) -> &'static str {
        self.pick(
            "It is gone, or you do not have access to it.",
            "Il n'existe plus, ou tu n'y as pas accès.",
        )
    }

    pub fn not_a_store(&self) -> String {
        self.pick(
            "This repository holds no passwords.",
            "Ce dépôt ne contient pas de mots de passe.",
        )
        .to_string()
    }

    pub fn remote_not_empty(&self) -> String {
        self.pick("This repository is not empty.", "Ce dépôt n’est pas vide.")
            .to_string()
    }

    pub fn unsent_changes(&self) -> String {
        self.pick(
            "Some changes were not sent yet.",
            "Des changements ne sont pas encore partis.",
        )
        .to_string()
    }

    pub fn to_send_them(&self) -> &'static str {
        self.pick("To send them: ", "Pour les envoyer : ")
    }

    pub fn github_failed(&self) -> String {
        self.pick("GitHub refused.", "GitHub a refusé.").to_string()
    }

    pub fn git_failed(&self) -> String {
        self.pick("Git failed.", "Git a échoué.").to_string()
    }

    pub fn unexpected(&self) -> String {
        self.pick("Unexpected error.", "Erreur inattendue.")
            .to_string()
    }

    // ------------------------------------------------------------ a command badly written

    pub fn usage_unknown_option(&self, argument: &str) -> String {
        match self.lang {
            Lang::En => format!("Unknown option: {argument}"),
            Lang::Fr => format!("Option inconnue : {argument}"),
        }
    }

    pub fn usage_missing(&self, argument: &str) -> String {
        match self.lang {
            Lang::En => format!("Missing: {argument}"),
            Lang::Fr => format!("Il manque : {argument}"),
        }
    }

    pub fn usage_bad_value(&self, argument: &str, value: &str) -> String {
        match self.lang {
            Lang::En => format!("Invalid value for {argument}: “{value}”"),
            Lang::Fr => format!("Valeur refusée pour {argument} : « {value} »"),
        }
    }

    pub fn usage_conflict(&self, argument: &str, other: &str) -> String {
        match self.lang {
            Lang::En => format!("{argument} cannot be used with {other}."),
            Lang::Fr => format!("{argument} ne va pas avec {other}."),
        }
    }

    pub fn usage_valid_values(&self) -> &'static str {
        self.pick("Possible values: ", "Valeurs possibles : ")
    }

    pub fn usage_did_you_mean(&self) -> &'static str {
        self.pick("Did you mean: ", "Tu voulais peut-être : ")
    }

    pub fn usage_see_help(&self) -> &'static str {
        self.pick("All the help: ", "Toute l'aide : ")
    }

    pub fn no_such_help(&self, topic: &str) -> String {
        match self.lang {
            Lang::En => format!("There is no help about “{topic}”."),
            Lang::Fr => format!("Pas d'aide sur « {topic} »."),
        }
    }

    // ------------------------------------------------------------ help

    pub fn help_examples(&self) -> &'static str {
        self.pick("Examples", "Exemples")
    }

    pub fn help_commands(&self) -> &'static str {
        self.pick("Commands", "Commandes")
    }

    /// The commands a command has: those of `chjave space`.
    pub fn help_actions(&self) -> &'static str {
        self.pick("Actions", "Actions")
    }

    pub fn help_options(&self) -> &'static str {
        "Options"
    }

    pub fn help_arguments(&self) -> &'static str {
        "Arguments"
    }

    pub fn help_usage(&self) -> &'static str {
        "Usage"
    }

    pub fn group_read(&self) -> &'static str {
        self.pick("read", "lire")
    }

    pub fn group_write(&self) -> &'static str {
        self.pick("write", "écrire")
    }

    pub fn group_dev(&self) -> &'static str {
        self.pick("develop", "développer")
    }

    pub fn group_past(&self) -> &'static str {
        self.pick("history", "historique")
    }

    pub fn group_share(&self) -> &'static str {
        self.pick("share", "partager")
    }

    pub fn group_sync(&self) -> &'static str {
        self.pick("sync", "synchroniser")
    }

    pub fn group_setup(&self) -> &'static str {
        self.pick("setup", "régler")
    }

    pub fn help_flag_long(&self) -> &'static str {
        self.pick(
            "this help · chjave <command> --help for details",
            "cette aide · chjave <commande> --help pour le détail",
        )
    }

    pub fn help_exit_codes(&self) -> &'static str {
        self.pick("Exit codes", "Codes de sortie")
    }

    pub fn help_trouble(&self) -> &'static str {
        self.pick("Trouble?", "Un souci ?")
    }

    /// The examples that open `chjave --help` (mockup 22).
    pub fn overview_examples(&self) -> [(&'static str, &'static str); 5] {
        [
            (
                "chjave",
                self.pick(
                    "search for an entry, copy its password",
                    "chercher une entrée, copier son mot de passe",
                ),
            ),
            (
                "chjave show mindlet/github",
                self.pick(
                    "see an entry, password masked",
                    "voir une entrée, mot de passe masqué",
                ),
            ),
            (
                "chjave otp mindlet/github -c",
                self.pick("copy the 2FA code", "copier le code 2FA"),
            ),
            (
                "chjave add",
                self.pick(
                    "create an entry, step by step",
                    "créer une entrée, pas à pas",
                ),
            ),
            (
                "chjave sync",
                self.pick(
                    "send and receive the changes",
                    "envoyer et recevoir les changements",
                ),
            ),
        ]
    }

    pub fn short_help_why(&self) -> &'static str {
        self.pick(
            "Without a terminal nobody can choose an entry. Name it:",
            "Sans terminal, il n'y a personne pour choisir une entrée. Nomme-la :",
        )
    }

    pub fn short_help_commands(&self) -> [(&'static str, &'static str); 4] {
        [
            (
                self.pick("chjave show <path>", "chjave show <chemin>"),
                self.pick("the password, alone", "le mot de passe, seul"),
            ),
            (
                self.pick("chjave otp <path>", "chjave otp <chemin>"),
                self.pick("the 2FA code", "le code 2FA"),
            ),
            (
                "chjave ls",
                self.pick("one path per line", "un chemin par ligne"),
            ),
            ("chjave --help", self.pick("all the help", "toute l'aide")),
        ]
    }

    /// What each exit code means (mockup 28).
    pub fn exit_meaning(&self, exit: Exit) -> &'static str {
        match exit {
            Exit::Ok => self.pick("everything went well", "tout s'est bien passé"),
            Exit::Error => self.pick("unexpected error", "erreur inattendue"),
            Exit::Usage => self.pick("command badly written", "commande mal écrite"),
            Exit::NotFound => self.pick("entry not found", "entrée introuvable"),
            Exit::Key => self.pick("key locked or missing", "clé verrouillée ou absente"),
            Exit::Remote => self.pick("remote unreachable", "dépôt injoignable"),
            Exit::Conflict => self.pick("conflict to settle", "conflit à régler"),
            Exit::NotStarted => self.pick(
                "chjave run could not start the program",
                "chjave run n'a pas pu lancer le programme",
            ),
            Exit::Interrupted => self.pick("interrupted by ctrl-c", "interrompu par ctrl-c"),
        }
    }

    /// One line about a command, for `chjave <command> --help`.
    pub fn command_about(&self, command: &str) -> &'static str {
        match command {
            "show" => self.pick(
                "See an entry. The password is masked unless you ask.",
                "Voir une entrée. Le mot de passe est masqué, sauf si tu le demandes.",
            ),
            "otp" => self.pick(
                "Give the 2FA code of an entry, and how long it lasts.",
                "Donner le code 2FA d'une entrée, et le temps qu'il lui reste.",
            ),
            "ls" => self.pick(
                "List the entries, as a tree. Nothing is decrypted.",
                "Lister les entrées, en arbre. Rien n'est déchiffré.",
            ),
            "add" => self.pick(
                "Create an entry: step by step on a terminal, from options in a script.",
                "Créer une entrée : pas à pas dans un terminal, par des options dans un script.",
            ),
            "edit" => self.edit_about(),
            "mv" => self.mv_about(),
            "rm" => self.rm_about(),
            "log" => self.log_about(),
            "restore" => self.restore_about(),
            "share" => self.share_about(),
            "file" => self.file_about(),
            "space" => self.space_about(""),
            // An action of `chjave space`: "space invite".
            action if action.starts_with("space ") => self.space_about(&action[6..]),
            "gen" => self.pick(
                "Make a password and print it. It is stored nowhere.",
                "Fabriquer un mot de passe et l'afficher. Il n'est rangé nulle part.",
            ),
            "run" => self.pick(
                "Start a program with its secrets in its environment, and nowhere else.",
                "Lancer un programme avec ses secrets dans son environnement, et nulle part ailleurs.",
            ),
            "env" => self.pick(
                "Print the variables of chjave run as export lines, for a shell or direnv.",
                "Écrire les variables de chjave run en lignes export, pour un shell ou direnv.",
            ),
            "hook" => self.pick(
                "Print what connects Chjave to direnv: a project then loads its secrets with use chjave.",
                "Écrire ce qui relie Chjave à direnv : un projet charge alors ses secrets avec use chjave.",
            ),
            "sync" => self.pick(
                "Receive then send the changes of the store.",
                "Recevoir puis envoyer les changements du coffre.",
            ),
            "status" => self.pick(
                "Show the state of the store, the key, the remote and the sync, and what expires soon.",
                "Voir l'état du coffre, de la clé, du dépôt et de la synchro, et ce qui expire bientôt.",
            ),
            "init" => self.pick(
                "Start: use the store that is there, or create one.",
                "Démarrer : utiliser le coffre qui existe, ou en créer un.",
            ),
            "doctor" => self.pick(
                "Check what Chjave depends on, and say how to repair it.",
                "Vérifier ce dont Chjave dépend, et dire comment le réparer.",
            ),
            "mcp" => self.pick(
                "Serve the store to an assistant (MCP, on stdin and stdout). Secrets never leave this Mac.",
                "Servir le coffre à un assistant (MCP, sur stdin et stdout). Les secrets ne quittent jamais ce Mac.",
            ),
            "browser" => self.pick(
                "Let the browsers of this Mac ask Chjave for a password: status, install, uninstall.",
                "Permettre aux navigateurs de ce Mac de demander un mot de passe à Chjave : status, install, uninstall.",
            ),
            "completion" => self.pick(
                "Print the completion of chjave for a shell: commands, options, entries and folders.",
                "Écrire la complétion de chjave pour un shell : commandes, options, entrées et dossiers.",
            ),
            "help" => self.pick(
                "Show the help, the exit codes (codes), or the help of a command.",
                "Afficher l'aide, les codes de sortie (codes), ou l'aide d'une commande.",
            ),
            _ => "",
        }
    }

    /// Examples shown first in `chjave <command> --help`.
    pub fn command_examples(&self, command: &str) -> Vec<(&'static str, &'static str)> {
        match command {
            "show" => vec![
                (
                    "chjave show mindlet/github",
                    self.pick("the card, password masked", "la fiche, mot de passe masqué"),
                ),
                (
                    "chjave show mindlet/github -c",
                    self.pick("copy the password", "copier le mot de passe"),
                ),
                (
                    "chjave show mindlet/github --field username",
                    self.pick("one field, alone", "un champ, seul"),
                ),
                (
                    "chjave show mindlet/github | …",
                    self.pick(
                        "in a pipe: the password, alone",
                        "dans un pipe : le mot de passe, seul",
                    ),
                ),
            ],
            "otp" => vec![
                (
                    "chjave otp mindlet/github",
                    self.pick(
                        "the code and its countdown",
                        "le code et son compte à rebours",
                    ),
                ),
                (
                    "chjave otp mindlet/github -c",
                    self.pick("copy the code", "copier le code"),
                ),
            ],
            "ls" => vec![
                ("chjave ls", self.pick("the whole store", "tout le coffre")),
                ("chjave ls mindlet", self.pick("one folder", "un dossier")),
                (
                    "chjave ls | grep git",
                    self.pick(
                        "in a pipe: one path per line",
                        "dans un pipe : un chemin par ligne",
                    ),
                ),
            ],
            "add" => vec![
                ("chjave add", self.pick("five questions", "cinq questions")),
                (
                    "chjave add mindlet/sentry --user ops@example.com --gen",
                    self.pick("no question", "sans question"),
                ),
                (
                    "… | chjave add mindlet/sentry --password-stdin",
                    self.pick(
                        "a password you already have",
                        "un mot de passe que tu as déjà",
                    ),
                ),
            ],
            "edit" => self.edit_examples(),
            "mv" => self.mv_examples(),
            "rm" => self.rm_examples(),
            "log" => self.log_examples(),
            "restore" => self.restore_examples(),
            "share" => self.share_examples(),
            "file" => self.file_examples(),
            "space" => self.space_examples(""),
            action if action.starts_with("space ") => self.space_examples(&action[6..]),
            "gen" => vec![
                ("chjave gen", self.pick("20 characters", "20 caractères")),
                (
                    "chjave gen --length 32 --no-symbols -c",
                    self.pick("copied, not printed", "copié, pas affiché"),
                ),
                ("chjave gen --pin 6", self.pick("a code", "un code")),
            ],
            "run" => vec![
                (
                    "chjave run -- npm run dev",
                    self.pick(
                        "the secrets of .env.chjave, here",
                        "les secrets du .env.chjave d'ici",
                    ),
                ),
                (
                    "chjave run --with mindlet/dev -- make deploy",
                    self.pick(
                        "every entry of a folder, by its env: line",
                        "chaque entrée d'un dossier, par sa ligne env:",
                    ),
                ),
                (
                    "chjave run --env-file .env.prod.chjave -- ./deploy.sh",
                    self.pick("another file", "un autre fichier"),
                ),
            ],
            "env" => vec![
                (
                    "chjave env",
                    self.pick(
                        "the variables, values masked",
                        "les variables, valeurs masquées",
                    ),
                ),
                (
                    "eval \"$(chjave env)\"",
                    self.pick("load them in this shell", "les charger dans ce shell"),
                ),
            ],
            "hook" => vec![
                (
                    "eval \"$(chjave hook direnv)\"",
                    self.pick(
                        "in ~/.config/direnv/direnvrc, once",
                        "dans ~/.config/direnv/direnvrc, une fois",
                    ),
                ),
                (
                    "echo 'use chjave' > .envrc && direnv allow",
                    self.pick("in a project", "dans un projet"),
                ),
            ],
            "init" => vec![
                (
                    "chjave init",
                    self.pick("on this machine", "sur cette machine"),
                ),
                (
                    "chjave init --clone git@example.com:me/store.git",
                    self.pick(
                        "bring a store from elsewhere",
                        "rapporter un coffre d'ailleurs",
                    ),
                ),
            ],
            "mcp" => vec![(
                "claude mcp add chjave -- chjave mcp",
                self.pick("give it to Claude Code", "le donner à Claude Code"),
            )],
            "browser" => vec![
                (
                    "chjave browser install",
                    self.pick(
                        "for every browser of this Mac",
                        "pour chaque navigateur de ce Mac",
                    ),
                ),
                (
                    "chjave browser install brave",
                    self.pick("for one browser", "pour un seul navigateur"),
                ),
                (
                    "chjave browser uninstall",
                    self.pick("take it all away", "tout retirer"),
                ),
            ],
            "completion" => vec![
                (
                    "eval \"$(chjave completion zsh)\"",
                    self.pick(
                        "zsh: in ~/.zshrc, after compinit",
                        "zsh : dans ~/.zshrc, après compinit",
                    ),
                ),
                (
                    "chjave completion zsh > ~/.zfunc/_chjave",
                    self.pick(
                        "or as a file, in a folder of $fpath",
                        "ou en fichier, dans un dossier de $fpath",
                    ),
                ),
                (
                    "eval \"$(chjave completion bash)\"",
                    self.pick(
                        "bash: in ~/.bashrc, or ~/.bash_profile on a Mac",
                        "bash : dans ~/.bashrc, ou ~/.bash_profile sur Mac",
                    ),
                ),
                (
                    "chjave completion fish | source",
                    self.pick(
                        "fish: in ~/.config/fish/config.fish",
                        "fish : dans ~/.config/fish/config.fish",
                    ),
                ),
            ],
            "help" => vec![(
                "chjave help codes",
                self.pick("the exit codes", "les codes de sortie"),
            )],
            _ => Vec::new(),
        }
    }

    /// What an option or an argument does. `command` is empty for the
    /// options every command accepts.
    pub fn option_help(&self, command: &str, argument: &str) -> &'static str {
        match (command, argument) {
            (_, "json") => self.pick("JSON output, for scripts", "sortie JSON, pour les scripts"),
            (_, "no_input") => self.pick("never ask a question", "ne jamais poser de question"),
            (_, "no_color") => self.pick(
                "no colour (NO_COLOR is respected too)",
                "sans couleur (NO_COLOR est aussi respecté)",
            ),
            (_, "help") => self.pick("this help", "cette aide"),
            ("", "version") => self.pick("the version of Chjave", "la version de Chjave"),
            ("", "query") => self.pick(
                "a few letters: the selector opens already filtered",
                "quelques lettres : le sélecteur s'ouvre déjà filtré",
            ),
            ("", "clip") | ("show" | "otp" | "gen", "clip") => {
                self.pick("copy instead of printing", "copier au lieu d'afficher")
            }
            ("add", "clip") => self.pick(
                "copy the password once the entry is added",
                "copier le mot de passe une fois l'entrée ajoutée",
            ),
            ("show" | "otp", "path") => self.pick(
                "the entry, such as mindlet/github",
                "l'entrée, par exemple mindlet/github",
            ),
            ("show", "reveal") => self.pick(
                "show the password and the notes in clear",
                "afficher le mot de passe et les notes en clair",
            ),
            ("show", "field") => self.pick(
                "print one field alone: password, username, url, otp, notes, env or expires",
                "afficher un champ seul : password, username, url, otp, notes, env ou expires",
            ),
            ("ls", "folder") => self.pick("list this folder only", "ne lister que ce dossier"),
            (_, "length") => self.pick(
                "number of characters (20 by default)",
                "nombre de caractères (20 par défaut)",
            ),
            (_, "no_symbols") => {
                self.pick("letters and digits only", "lettres et chiffres seulement")
            }
            (_, "no_digits") => self.pick("no digits", "sans chiffres"),
            (_, "no_lookalikes") => self.pick(
                "leave out characters that look alike (0 O o 1 l I |)",
                "sans les caractères qui se ressemblent (0 O o 1 l I |)",
            ),
            (_, "pin") => self.pick(
                "digits only: a code of N digits (6 by default)",
                "des chiffres seulement : un code de N chiffres (6 par défaut)",
            ),
            ("add", "path") => self.pick(
                "where to put the entry, such as mindlet/sentry",
                "où ranger l'entrée, par exemple mindlet/sentry",
            ),
            ("add", "user") => self.pick("the username on the site", "l'identifiant sur le site"),
            ("add", "url") => self.pick("the address of the site", "l'adresse du site"),
            ("add", "gen") => self.pick(
                "generate the password, and ask nothing",
                "générer le mot de passe, sans poser de question",
            ),
            ("add", "password_stdin") => self.pick(
                "read the password from the first line of the standard input",
                "lire le mot de passe sur la première ligne de l'entrée standard",
            ),
            ("add", "otp_stdin") => self.pick(
                "read the otpauth:// address from the next line of the standard input",
                "lire l'adresse otpauth:// sur la ligne suivante de l'entrée standard",
            ),
            ("add", "env") => self.pick(
                "a secret for developers: the variable programs read it from",
                "un secret de dev : la variable où les programmes le lisent",
            ),
            ("add", "from_file") => self.pick(
                "the whole entry from a file, kept as is: a key file",
                "toute l'entrée depuis un fichier, gardé tel quel : un fichier de clé",
            ),
            ("add", "expires") => self.pick(
                "the day it stops working, such as 2027-03-01",
                "le jour où il cesse de marcher, par exemple 2027-03-01",
            ),
            ("edit", argument) => self.edit_option(argument),
            ("mv", argument) => self.mv_option(argument),
            ("rm", argument) => self.rm_option(argument),
            ("log", argument) => self.log_option(argument),
            ("restore", argument) => self.restore_option(argument),
            ("share", argument) => self.share_option(argument),
            ("file", argument) => self.file_option(argument),
            (action, argument) if action.starts_with("space ") => {
                self.space_option(&action[6..], argument)
            }
            ("run" | "env", "env_file") => self.pick(
                "the file of references (.env.chjave by default)",
                "le fichier de références (.env.chjave par défaut)",
            ),
            ("run" | "env", "with") => self.pick(
                "an entry or a folder, under the name of its env: line; repeatable",
                "une entrée ou un dossier, sous le nom de sa ligne env: ; répétable",
            ),
            ("run", "command") => self.pick(
                "the program and its arguments, after --",
                "le programme et ses arguments, après --",
            ),
            ("env", "reveal") => self.pick(
                "print the values even on a terminal",
                "écrire les valeurs même dans un terminal",
            ),
            ("init", "key") => self.pick(
                "the GnuPG key to encrypt a new store for",
                "la clé GnuPG pour laquelle chiffrer un nouveau coffre",
            ),
            ("init", "no_git") => self.pick(
                "do not keep a history with Git",
                "ne pas garder d'historique avec Git",
            ),
            ("init", "clone") => self.pick(
                "bring the store from this Git address",
                "rapporter le coffre depuis cette adresse Git",
            ),
            ("init", "import_key") => self.pick(
                "import your key from this backup file first",
                "importer d'abord ta clé depuis ce fichier de sauvegarde",
            ),
            ("help", "topic") => self.pick(
                "a command, or codes for the exit codes",
                "une commande, ou codes pour les codes de sortie",
            ),
            ("completion", "shell") => self.pick(
                "the shell: zsh, bash or fish",
                "le shell : zsh, bash ou fish",
            ),
            ("hook", "tool") => self.pick("the tool: direnv", "l'outil : direnv"),
            ("browser", "action") => self.pick(
                "status (the default), install or uninstall",
                "status (par défaut), install ou uninstall",
            ),
            ("browser", "browsers") => self.pick(
                "chrome, brave, edge, arc, chromium; all those found when none is named",
                "chrome, brave, edge, arc, chromium ; tous ceux trouvés si rien n'est dit",
            ),
            _ => "",
        }
    }

    // ------------------------------------------------------------ browser

    pub fn browser_on(&self) -> &'static str {
        self.pick("can ask Chjave", "peut demander à Chjave")
    }

    pub fn browser_off(&self) -> &'static str {
        self.pick("not set up", "pas installé")
    }

    pub fn browser_absent(&self) -> &'static str {
        self.pick("not on this Mac", "pas sur ce Mac")
    }

    pub fn browser_broken(&self) -> &'static str {
        self.pick(
            "its file no longer leads to Chjave",
            "son fichier ne mène plus à Chjave",
        )
    }

    pub fn browser_none(&self) -> &'static str {
        self.pick(
            "No browser that Chjave knows was opened on this Mac: chrome, brave, edge, arc, chromium.",
            "Aucun navigateur que Chjave connaît n'a été ouvert sur ce Mac : chrome, brave, edge, arc, chromium.",
        )
    }

    pub fn browser_mac_only(&self) -> &'static str {
        self.pick(
            "Filling in the browser only works on a Mac for now.",
            "Remplir dans le navigateur ne marche que sur un Mac pour l'instant.",
        )
    }

    pub fn browser_build_folder(&self) -> &'static str {
        self.pick(
            "This chjave is in a build folder: once it is gone, the browser finds nothing.",
            "Ce chjave est dans un dossier de compilation : une fois effacé, le navigateur ne trouve plus rien.",
        )
    }

    pub fn browser_passing_place(&self) -> &'static str {
        self.pick(
            "This chjave will not stay here. Put it in its place first (Applications for the app), then try again.",
            "Ce chjave ne va pas rester là. Range-le d'abord à sa place (Applications pour l'app), puis recommence.",
        )
    }

    pub fn browser_not_written(&self, browser: &str) -> String {
        match self.lang {
            Lang::En => format!("I could not change the file of {browser}."),
            Lang::Fr => format!("Je n'ai pas pu changer le fichier de {browser}."),
        }
    }

    pub fn browser_no_extension(&self, folder: &str) -> String {
        match self.lang {
            Lang::En => format!("I could not put the extension in {folder}."),
            Lang::Fr => format!("Je n'ai pas pu mettre l'extension dans {folder}."),
        }
    }

    pub fn browser_next(&self) -> &'static str {
        self.pick(
            "What is left, in the browser, once:",
            "Ce qu'il reste à faire, dans le navigateur, une fois :",
        )
    }

    /// Adding the extension by hand: no program can do it. `folder` is the
    /// copy the app brought; without one, it is in the project.
    pub fn browser_steps(&self, page: &str, folder: Option<&str>) -> [String; 3] {
        let folder = folder.unwrap_or(self.pick(
            "browser/extension of the project",
            "browser/extension du projet",
        ));
        match self.lang {
            Lang::En => [
                format!("1. open {page} and turn on Developer mode"),
                format!("2. Load unpacked, then the folder {folder}"),
                "3. on a sign-in page, press ⌥⇧Space".to_string(),
            ],
            Lang::Fr => [
                format!("1. ouvre {page} et active le mode développeur"),
                format!("2. Charger l'extension non empaquetée, puis le dossier {folder}"),
                "3. sur une page de connexion, appuie sur ⌥⇧Espace".to_string(),
            ],
        }
    }

    pub fn browser_to_install(&self) -> &'static str {
        self.pick("to set it up  ", "pour l'installer  ")
    }

    // ------------------------------------------------------------ completion

    /// The heading of a group of candidates, for shells that show one.
    pub fn completion_group(&self, kind: &str) -> &'static str {
        match kind {
            "otp" => self.pick("entries with a 2fa code", "entrées avec un code 2fa"),
            "folders" | "places" => self.pick("folders", "dossiers"),
            "spaces" => self.pick("spaces", "espaces"),
            "with" => self.pick("dev secrets and folders", "secrets de dev et dossiers"),
            "all" => self.pick("entries and folders", "entrées et dossiers"),
            "versions" => self.pick("versions", "versions"),
            "people" => self.pick("people", "personnes"),
            "files" => self.pick("files", "fichiers"),
            "commands" => self.pick("commands", "commandes"),
            "fields" => self.pick("fields", "champs"),
            "topics" => self.pick("topics", "sujets"),
            _ => self.pick("entries", "entrées"),
        }
    }

    /// Said beside an entry that was never opened on this Mac: whether it
    /// has a 2FA code is not known yet.
    pub fn completion_unknown(&self) -> &'static str {
        self.pick("2fa not known yet", "2fa pas encore connu")
    }

    pub fn completion_used(&self, ago: &str) -> String {
        match self.lang {
            Lang::En => format!("used {ago}"),
            Lang::Fr => format!("utilisée {ago}"),
        }
    }

    pub fn completion_expires(&self, day: &str) -> String {
        match self.lang {
            Lang::En => format!("expires {day}"),
            Lang::Fr => format!("expire le {day}"),
        }
    }

    pub fn completion_shared(&self, keys: usize) -> String {
        match self.lang {
            Lang::En => format!("shared, {keys} keys"),
            Lang::Fr => format!("partagé, {keys} clés"),
        }
    }

    pub fn completion_exit_codes(&self) -> &'static str {
        self.pick("the exit codes", "les codes de sortie")
    }

    pub fn completion_message(&self, what: &str) -> &'static str {
        match what {
            "new" => self.pick("name of the new entry", "nom de la nouvelle entrée"),
            "number" => self.pick("a number", "un nombre"),
            "date" => self.pick("a day, 2027-03-01", "un jour, 2027-03-01"),
            "login" => self.pick("a GitHub account", "un compte GitHub"),
            "fingerprint" => self.pick(
                "the fingerprint they read to you",
                "l'empreinte qu'on te lit",
            ),
            "text" => self.pick("text", "texte"),
            _ => self.pick("value", "valeur"),
        }
    }

    // ------------------------------------------------------------ run, env

    pub fn run_no_command(&self) -> String {
        self.pick(
            "Which program? Write it after --: chjave run -- npm run dev",
            "Quel programme ? Écris-le après -- : chjave run -- npm run dev",
        )
        .to_string()
    }

    pub fn run_nothing(&self) -> String {
        self.pick(
            "There is no .env.chjave here, and no --with.",
            "Il n'y a pas de .env.chjave ici, ni de --with.",
        )
        .to_string()
    }

    pub fn run_nothing_hint(&self) -> String {
        self.pick(
            "Write one line per variable in .env.chjave, such as STRIPE_SECRET_KEY=chjave://mindlet/dev/stripe-test",
            "Écris une ligne par variable dans .env.chjave, par exemple STRIPE_SECRET_KEY=chjave://mindlet/dev/stripe-test",
        )
        .to_string()
    }

    pub fn env_file_unreadable(&self, file: &str) -> String {
        match self.lang {
            Lang::En => format!("I cannot read {file}."),
            Lang::Fr => format!("Je n'arrive pas à lire {file}."),
        }
    }

    /// "in .env.chjave, line 4".
    pub fn at_line(&self, file: &str, line: usize) -> String {
        match self.lang {
            Lang::En => format!("{file}, line {line}"),
            Lang::Fr => format!("{file}, ligne {line}"),
        }
    }

    pub fn env_line_no_equals(&self) -> String {
        self.pick(
            "This line is not NAME=value.",
            "Cette ligne n'est pas de la forme NOM=valeur.",
        )
        .to_string()
    }

    pub fn env_line_unclosed(&self, name: &str) -> String {
        match self.lang {
            Lang::En => format!("The quote of {name} is not closed."),
            Lang::Fr => format!("Le guillemet de {name} n'est pas fermé."),
        }
    }

    pub fn variable_twice(&self, name: &str) -> String {
        match self.lang {
            Lang::En => format!("{name} is given twice."),
            Lang::Fr => format!("{name} est donnée deux fois."),
        }
    }

    pub fn reference_bad_path(&self, name: &str) -> String {
        match self.lang {
            Lang::En => format!("{name}: chjave:// must be followed by an entry name."),
            Lang::Fr => format!("{name} : chjave:// doit être suivi d'un nom d'entrée."),
        }
    }

    pub fn reference_unknown_part(&self, name: &str, part: &str) -> String {
        match self.lang {
            Lang::En => format!(
                "{name}: “#{part}” is not a part. Use #password, #username, #url, #notes, #otp or #all."
            ),
            Lang::Fr => format!(
                "{name} : « #{part} » n'est pas une partie. Utilise #password, #username, #url, #notes, #otp ou #all."
            ),
        }
    }

    pub fn reference_unknown_option(&self, name: &str, option: &str) -> String {
        match self.lang {
            Lang::En => format!("{name}: “?{option}” is not an option. Only ?file exists."),
            Lang::Fr => format!("{name} : « ?{option} » n'est pas une option. Seul ?file existe."),
        }
    }

    pub fn reference_bad_file(&self, name: &str, file: &str) -> String {
        match self.lang {
            Lang::En => format!("{name}: “{file}” must be a file name, without a folder."),
            Lang::Fr => format!("{name} : « {file} » doit être un nom de fichier, sans dossier."),
        }
    }

    pub fn reference_no_entry(&self, name: &str, path: &str) -> String {
        match self.lang {
            Lang::En => format!("{name}: no entry is named {path}."),
            Lang::Fr => format!("{name} : aucune entrée ne s'appelle {path}."),
        }
    }

    pub fn reference_empty(&self, name: &str, path: &str, part: &str) -> String {
        match self.lang {
            Lang::En => format!("{name}: {path} has nothing in “{part}”."),
            Lang::Fr => format!("{name} : {path} n'a rien dans « {part} »."),
        }
    }

    /// What is wrong with a `${variable}` in the value of `name`.
    pub fn variable_problem(&self, name: &str, variable: &str, problem: TemplateProblem) -> String {
        match (self.lang, problem) {
            (Lang::En, TemplateProblem::Unclosed) => {
                format!("{name}: “${{{variable}” is not closed: a }} is missing.")
            }
            (Lang::Fr, TemplateProblem::Unclosed) => {
                format!("{name} : « ${{{variable} » n'est pas fermé : il manque un }}.")
            }
            (Lang::En, TemplateProblem::Unsupported) => format!(
                "{name}: only ${{{variable}}} and ${{{variable}:-default}} exist. For the text itself, use single quotes."
            ),
            (Lang::Fr, TemplateProblem::Unsupported) => format!(
                "{name} : seuls ${{{variable}}} et ${{{variable}:-défaut}} existent. Pour le texte lui-même, mets des guillemets simples."
            ),
            (Lang::En, TemplateProblem::TooDeep) => {
                format!("{name}: too many defaults inside each other, at {variable}.")
            }
            (Lang::Fr, TemplateProblem::TooDeep) => {
                format!("{name} : trop de valeurs par défaut imbriquées, à {variable}.")
            }
            (Lang::En, TemplateProblem::AfterEntryName) => format!(
                "{name}: ${{{variable}}} can only be in the name of the entry, before ? and #."
            ),
            (Lang::Fr, TemplateProblem::AfterEntryName) => format!(
                "{name} : ${{{variable}}} ne peut être que dans le nom de l'entrée, avant ? et #."
            ),
        }
    }

    pub fn variable_missing(&self, name: &str, missing: &str) -> String {
        match self.lang {
            Lang::En => format!(
                "{name} needs {missing}, which is set neither above it nor in the environment."
            ),
            Lang::Fr => format!(
                "{name} a besoin de {missing}, qui n'est donnée ni plus haut ni dans l'environnement."
            ),
        }
    }

    pub fn variable_below(&self, name: &str, missing: &str, line: usize) -> String {
        match self.lang {
            Lang::En => format!(
                "{name} needs {missing}, set below it on line {line}. A line only sees the ones above it."
            ),
            Lang::Fr => format!(
                "{name} a besoin de {missing}, donnée plus bas, ligne {line}. Une ligne ne voit que celles du dessus."
            ),
        }
    }

    pub fn variable_key_file(&self, name: &str, file: &str) -> String {
        match self.lang {
            Lang::En => format!("{name}: {file} is a key file, it cannot be put in another value."),
            Lang::Fr => format!(
                "{name} : {file} est un fichier de clé, il ne peut pas entrer dans une autre valeur."
            ),
        }
    }

    pub fn variable_secret_in_name(&self, name: &str, secret: &str) -> String {
        match self.lang {
            Lang::En => format!("{name}: {secret} is a secret, it cannot name an entry."),
            Lang::Fr => {
                format!("{name} : {secret} est un secret, il ne peut pas nommer une entrée.")
            }
        }
    }

    pub fn variable_too_long(&self, name: &str) -> String {
        match self.lang {
            Lang::En => format!("{name} is too long once its variables are replaced."),
            Lang::Fr => format!("{name} est trop longue une fois ses variables remplacées."),
        }
    }

    pub fn no_env_line(&self, path: &str) -> String {
        match self.lang {
            Lang::En => format!("{path} has no env: line: I do not know its variable."),
            Lang::Fr => format!("{path} n'a pas de ligne env: : je ne connais pas sa variable."),
        }
    }

    pub fn no_env_line_hint(&self, suggested: &str) -> String {
        match self.lang {
            Lang::En => format!(
                "Add a line such as “env: {suggested}” to the entry, or name it in .env.chjave."
            ),
            Lang::Fr => format!(
                "Ajoute une ligne comme « env: {suggested} » à l'entrée, ou nomme-la dans .env.chjave."
            ),
        }
    }

    pub fn bad_variable_in(&self, path: &str, name: &str) -> String {
        match self.lang {
            Lang::En => format!("The env: line of {path} is not a variable name: “{name}”."),
            Lang::Fr => {
                format!("La ligne env: de {path} n'est pas un nom de variable : « {name} ».")
            }
        }
    }

    pub fn skipped_without_env(&self, path: &str) -> String {
        match self.lang {
            Lang::En => format!("{path} skipped: no env: line"),
            Lang::Fr => format!("{path} ignorée : pas de ligne env:"),
        }
    }

    /// "3 variables for npm".
    pub fn run_giving(&self, n: usize, program: &str) -> String {
        let count = self.count(n, ("variable", "variables"), ("variable", "variables"));
        match self.lang {
            Lang::En => format!("{count} for {program}"),
            Lang::Fr => format!("{count} pour {program}"),
        }
    }

    pub fn run_files_failed(&self) -> String {
        self.pick(
            "I could not write the key files.",
            "Je n'ai pas pu écrire les fichiers de clés.",
        )
        .to_string()
    }

    pub fn run_not_found(&self, program: &str) -> String {
        match self.lang {
            Lang::En => format!("There is no program named {program}."),
            Lang::Fr => format!("Aucun programme ne s'appelle {program}."),
        }
    }

    pub fn run_not_started(&self, program: &str) -> String {
        match self.lang {
            Lang::En => format!("I could not start {program}."),
            Lang::Fr => format!("Je n'ai pas pu lancer {program}."),
        }
    }

    pub fn env_no_files(&self, name: &str) -> String {
        match self.lang {
            Lang::En => format!("{name} is a key file: a shell cannot get it."),
            Lang::Fr => format!("{name} est un fichier de clé : un shell ne peut pas le recevoir."),
        }
    }

    pub fn env_no_files_hint(&self) -> String {
        self.pick(
            "Nobody would remove the file afterwards. Use chjave run -- <program>.",
            "Personne ne supprimerait le fichier ensuite. Utilise chjave run -- <programme>.",
        )
        .to_string()
    }

    pub fn env_run_by_shell(&self, name: &str) -> String {
        match self.lang {
            Lang::En => format!("{name} is refused: a shell runs what this variable holds."),
            Lang::Fr => {
                format!("{name} est refusée : un shell exécute ce que contient cette variable.")
            }
        }
    }

    pub fn env_run_by_shell_hint(&self) -> String {
        self.pick(
            "A project file never runs a command here. chjave run gives it to one program.",
            "Un fichier de projet ne lance jamais de commande ici. chjave run la donne à un seul programme.",
        )
        .to_string()
    }

    pub fn variable_with_nul(&self, name: &str) -> String {
        match self.lang {
            Lang::En => format!("{name} holds a NUL character: no program can receive it."),
            Lang::Fr => {
                format!("{name} contient un caractère nul : aucun programme ne peut le recevoir.")
            }
        }
    }

    pub fn file_kept_as_is(&self) -> &'static str {
        self.pick("kept as is", "gardé tel quel")
    }

    pub fn file_reference_hint(&self) -> &'static str {
        self.pick("In .env.chjave: ", "Dans .env.chjave : ")
    }

    pub fn env_hint(&self) -> &'static str {
        self.pick(
            "eval \"$(chjave env)\" loads them · --reveal shows them",
            "eval \"$(chjave env)\" les charge · --reveal les affiche",
        )
    }

    // ------------------------------------------------------------ doctor

    pub fn doctor_all_fine(&self) -> &'static str {
        self.pick("Everything is in order.", "Tout est en ordre.")
    }

    pub fn doctor_to_repair(&self, n: usize) -> String {
        match self.lang {
            Lang::En => format!("{n} to repair"),
            Lang::Fr => format!("{n} à réparer"),
        }
    }

    pub fn doctor_to_look_at(&self, n: usize) -> String {
        match self.lang {
            Lang::En => format!("{n} to look at"),
            Lang::Fr => format!("{n} à regarder"),
        }
    }

    pub fn doctor_fine(&self, n: usize) -> String {
        match self.lang {
            Lang::En => format!("{n} in order"),
            Lang::Fr => format!("{n} en ordre"),
        }
    }

    pub fn doctor_start_with(&self) -> &'static str {
        self.pick("Start with: ", "Commence par : ")
    }

    pub fn doctor_then_again(&self) -> &'static str {
        self.pick(", then rerun ", ", puis relance ")
    }

    pub fn doctor_repair(&self) -> &'static str {
        self.pick("Fix: ", "Répare : ")
    }

    pub fn doctor_gpg_needed(&self) -> &'static str {
        self.pick(
            "Without it nothing can be encrypted or decrypted.",
            "Sans lui, rien ne peut être chiffré ni déchiffré.",
        )
    }

    pub fn doctor_encrypted_for(&self, recipients: &str) -> String {
        match self.lang {
            Lang::En => format!("The store is encrypted for: {recipients}"),
            Lang::Fr => format!("Le coffre est chiffré pour : {recipients}"),
        }
    }

    pub fn key_never_expires(&self) -> &'static str {
        self.pick("valid, never expires", "valide, n'expire pas")
    }

    pub fn key_valid_until(&self, date: &str) -> String {
        match self.lang {
            Lang::En => format!("valid until {date}"),
            Lang::Fr => format!("valide jusqu'au {date}"),
        }
    }

    pub fn key_expired(&self, date: &str) -> String {
        match self.lang {
            Lang::En => format!("Your key expired on {date}."),
            Lang::Fr => format!("Ta clé a expiré le {date}."),
        }
    }

    pub fn key_expires_soon(&self, date: &str) -> String {
        match self.lang {
            Lang::En => format!("Your key expires on {date}."),
            Lang::Fr => format!("Ta clé expire le {date}."),
        }
    }

    pub fn doctor_git_needed(&self) -> &'static str {
        self.pick(
            "Without Git there is no history and no sync.",
            "Sans Git, pas d'historique ni de synchro.",
        )
    }

    pub fn doctor_no_history(&self) -> &'static str {
        self.pick(
            "It has no history and no copy elsewhere.",
            "Il n'a ni historique, ni copie ailleurs.",
        )
    }

    pub fn doctor_only_here(&self) -> String {
        match self.lang {
            Lang::En => format!("Your passwords only exist on {}.", self.here()),
            Lang::Fr => format!("Tes mots de passe n'existent que sur {}.", self.here()),
        }
    }

    pub fn doctor_never_sent(&self) -> &'static str {
        self.pick(
            "The store was never sent to its remote.",
            "Le coffre n'a jamais été envoyé vers son dépôt distant.",
        )
    }

    pub fn doctor_clipboard_fine(&self, seconds: u64) -> String {
        match self.lang {
            Lang::En => format!("copies marked as secret, cleared after {seconds} s"),
            Lang::Fr => format!("copies marquées secrètes, effacées après {seconds} s"),
        }
    }

    pub fn doctor_clipboard_missing(&self) -> &'static str {
        self.pick(
            "The clipboard of this system is not supported yet.",
            "Le presse-papiers de ce système n'est pas encore pris en charge.",
        )
    }

    pub fn doctor_clipboard_without(&self) -> &'static str {
        self.pick(
            "show and otp still print; -c does not work.",
            "show et otp affichent toujours ; -c ne marche pas.",
        )
    }

    // ------------------------------------------------------------ init

    pub fn init_welcome(&self) -> &'static str {
        self.pick("Welcome to Chjave.", "Bienvenue dans Chjave.")
    }

    pub fn init_step_store(&self) -> &'static str {
        self.pick("1 · The store", "1 · Le coffre")
    }

    pub fn init_step_key(&self) -> &'static str {
        self.pick("2 · The key", "2 · La clé")
    }

    pub fn init_step_sync(&self) -> &'static str {
        self.pick("3 · The sync", "3 · La synchro")
    }

    pub fn init_found(&self, place: &str) -> String {
        match self.lang {
            Lang::En => format!("Found: {place}"),
            Lang::Fr => format!("Trouvé : {place}"),
        }
    }

    pub fn init_used_as_is(&self) -> &'static str {
        self.pick(
            "I use it as it is. Nothing is converted, pass still works.",
            "Je l'utilise tel quel. Rien n'est converti, pass marche toujours.",
        )
    }

    pub fn init_no_store(&self, place: &str) -> String {
        match self.lang {
            Lang::En => format!("No store yet at {place}."),
            Lang::Fr => format!("Pas encore de coffre à {place}."),
        }
    }

    pub fn init_will_create(&self) -> &'static str {
        self.pick(
            "I create it in the format of pass.",
            "Je le crée au format de pass.",
        )
    }

    pub fn init_have_one_elsewhere(&self) -> &'static str {
        self.pick(
            "Already have one elsewhere? ",
            "Tu en as déjà un ailleurs ? ",
        )
    }

    pub fn init_cloned(&self, remote: &str) -> String {
        match self.lang {
            Lang::En => format!("Store copied from {remote}"),
            Lang::Fr => format!("Coffre copié depuis {remote}"),
        }
    }

    pub fn init_clone_exists(&self, place: &str) -> String {
        match self.lang {
            Lang::En => format!("There is already a store at {place}: nothing was copied."),
            Lang::Fr => format!("Il y a déjà un coffre à {place} : rien n'a été copié."),
        }
    }

    pub fn init_clone_nothing(&self) -> &'static str {
        self.pick(
            "Nothing was copied. Check the address and the network, then try again.",
            "Rien n'a été copié. Vérifie l'adresse et le réseau, puis réessaie.",
        )
    }

    pub fn init_encrypt_for(&self) -> &'static str {
        self.pick("I encrypt the store for ", "Je chiffre le coffre pour ")
    }

    pub fn init_encrypted_for(&self) -> &'static str {
        self.pick("The store is encrypted for ", "Le coffre est chiffré pour ")
    }

    pub fn init_key_is_here(&self) -> String {
        match self.lang {
            Lang::En => format!("Your private key is on {}", self.here()),
            Lang::Fr => format!("Ta clé privée est sur {}", self.here()),
        }
    }

    pub fn init_key_imported(&self) -> &'static str {
        self.pick("Key imported: ", "Clé importée : ")
    }

    pub fn init_key_created(&self) -> &'static str {
        self.pick("Key created: ", "Clé créée : ")
    }

    pub fn init_no_key(&self) -> String {
        match self.lang {
            Lang::En => format!("No GPG key on {}.", self.here()),
            Lang::Fr => format!("Aucune clé GPG sur {}.", self.here()),
        }
    }

    pub fn init_make_a_key(&self) -> &'static str {
        self.pick(
            "Create one, or import your backup, then run chjave init again:",
            "Crée-en une, ou importe ta sauvegarde, puis relance chjave init :",
        )
    }

    pub fn word_file(&self) -> &'static str {
        self.pick("file", "fichier")
    }

    pub fn init_ask_create_key(&self) -> &'static str {
        self.pick("Create a key now?", "Créer une clé maintenant ?")
    }

    pub fn init_ask_name(&self) -> &'static str {
        self.pick("Your name?", "Ton nom ?")
    }

    pub fn init_ask_email(&self) -> &'static str {
        self.pick("Your email?", "Ton e-mail ?")
    }

    pub fn init_passphrase_notice(&self) -> &'static str {
        self.pick(
            "GnuPG will ask you for a passphrase to protect the key. Chjave never sees it.",
            "GnuPG va te demander une phrase secrète pour protéger la clé. Chjave ne la voit jamais.",
        )
    }

    pub fn init_which_key(&self) -> String {
        match self.lang {
            Lang::En => format!(
                "Several keys are on {}: choose one with --key.",
                self.here()
            ),
            Lang::Fr => format!(
                "Plusieurs clés sont sur {} : choisis-en une avec --key.",
                self.here()
            ),
        }
    }

    pub fn init_ask_which_key(&self) -> &'static str {
        self.pick(
            "Which key should the store be encrypted for?",
            "Pour quelle clé chiffrer le coffre ?",
        )
    }

    pub fn init_ask_git(&self) -> &'static str {
        self.pick(
            "Keep the history of the store with Git?",
            "Garder l'historique du coffre avec Git ?",
        )
    }

    pub fn init_created(&self, place: &str) -> String {
        match self.lang {
            Lang::En => format!("Store created: {place}"),
            Lang::Fr => format!("Coffre créé : {place}"),
        }
    }

    pub fn init_git_started(&self) -> &'static str {
        self.pick("Git history started", "Historique Git démarré")
    }

    pub fn init_no_git(&self) -> &'static str {
        self.pick(
            "No Git repository: no history, no sync.",
            "Pas de dépôt Git : ni historique, ni synchro.",
        )
    }

    pub fn init_remote_found(&self, remote: &str) -> String {
        match self.lang {
            Lang::En => format!("Git repository found: {remote}"),
            Lang::Fr => format!("Dépôt Git trouvé : {remote}"),
        }
    }

    /// The mockup asks whether to sync after each change. There is no
    /// place to keep the answer yet, so this states what Chjave does.
    pub fn init_sync_is_automatic(&self) -> &'static str {
        self.pick(
            "After each change, Chjave sends and receives by itself.",
            "Après chaque changement, Chjave envoie et reçoit tout seul.",
        )
    }

    pub fn init_remote_not_linked(&self, remote: &str) -> String {
        match self.lang {
            Lang::En => format!("The remote {remote} is known, but nothing was sent to it yet."),
            Lang::Fr => {
                format!("Le dépôt {remote} est connu, mais rien n'y a encore été envoyé.")
            }
        }
    }

    pub fn init_to_link(&self) -> &'static str {
        self.pick("To send it: ", "Pour l'envoyer : ")
    }

    pub fn init_no_remote(&self) -> String {
        match self.lang {
            Lang::En => format!("No remote yet: the store only exists on {}.", self.here()),
            Lang::Fr => format!(
                "Pas encore de dépôt distant : le coffre n'existe que sur {}.",
                self.here()
            ),
        }
    }

    pub fn init_to_add_remote(&self) -> &'static str {
        self.pick("To add one:", "Pour en ajouter un :")
    }

    pub fn init_good_to_know(&self) -> &'static str {
        self.pick("Good to know", "À savoir")
    }

    /// The mockup says the key "only exists on this Mac". Chjave cannot
    /// know whether a backup exists, so it says what is always true.
    pub fn init_key_matters(&self, entries: usize) -> String {
        match (self.lang, entries) {
            (Lang::En, 0) => "Without your private key, the store cannot be opened.".to_string(),
            (Lang::En, 1) => "Without your private key, the entry is lost.".to_string(),
            (Lang::En, n) => format!("Without your private key, the {n} entries are lost."),
            (Lang::Fr, 0) => "Sans ta clé privée, le coffre ne s'ouvre plus.".to_string(),
            (Lang::Fr, 1) => "Sans ta clé privée, l'entrée est perdue.".to_string(),
            (Lang::Fr, n) => format!("Sans ta clé privée, les {n} entrées sont perdues."),
        }
    }

    pub fn init_backup(&self) -> String {
        match self.lang {
            Lang::En => format!("Keep a copy away from {}: ", self.here()),
            Lang::Fr => format!("Gardes-en une copie hors de {} : ", self.here()),
        }
    }

    pub fn init_names_are_visible(&self) -> &'static str {
        self.pick(
            "The names of the entries can be read in the repository. Their content cannot.",
            "Les noms des entrées sont lisibles dans le dépôt. Leur contenu, non.",
        )
    }

    pub fn init_ready(&self) -> &'static str {
        self.pick("Chjave is ready.", "Chjave est prêt.")
    }

    pub fn init_try(&self) -> &'static str {
        self.pick(" Try: ", " Essaie : ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn counts_with_the_right_plural() {
        let (en, fr) = (Messages::new(Lang::En), Messages::new(Lang::Fr));
        assert_eq!(en.entries(0), "0 entries");
        assert_eq!(en.entries(1), "1 entry");
        assert_eq!(fr.entries(0), "0 entrée");
        assert_eq!(fr.entries(1), "1 entrée");
        assert_eq!(fr.entries(23), "23 entrées");
    }

    #[test]
    fn says_what_is_to_renew() {
        let (en, fr) = (Messages::new(Lang::En), Messages::new(Lang::Fr));
        assert_eq!(en.keys_due(0, 1), "1 key expires soon");
        assert_eq!(en.keys_due(2, 2), "2 keys expired");
        assert_eq!(en.keys_due(1, 3), "3 keys to renew");
        assert_eq!(fr.keys_due(0, 2), "2 clés expirent bientôt");
        assert_eq!(fr.keys_due(1, 1), "1 clé a expiré");
        assert_eq!(fr.keys_due(1, 3), "3 clés à renouveler");
    }

    #[test]
    fn lists_people() {
        let (en, fr) = (Messages::new(Lang::En), Messages::new(Lang::Fr));
        assert_eq!(
            fr.encrypted_for(&names(&["Camille", "Ada"])),
            "chiffré pour Camille et Ada"
        );
        assert_eq!(
            en.encrypted_for(&names(&["Ada", "Bob", "Cy"])),
            "encrypted for Ada, Bob and Cy"
        );
        assert_eq!(fr.shared_with(&names(&["Ada"])), "partagé avec Ada");
    }

    #[test]
    fn french_elides_before_a_vowel() {
        let fr = Messages::new(Lang::Fr);
        assert_eq!(fr.changes_from(2, &["Ada"]), "2 changements d'Ada");
        assert_eq!(fr.changes_from(1, &["Nour"]), "1 changement de Nour");
        let en = Messages::new(Lang::En);
        assert_eq!(en.changes_from(2, &["Ada"]), "2 changes from Ada");
    }

    #[test]
    fn says_the_lines_of_the_mockups() {
        let fr = Messages::new(Lang::Fr);
        assert_eq!(fr.copied("mindlet/github"), "mindlet/github copié");
        assert_eq!(fr.cleared_in(45), "effacé du presse-papiers dans 45 s");
        assert_eq!(
            fr.otp_copied("mindlet/github"),
            "code 2FA de mindlet/github copié"
        );
        assert_eq!(fr.it_changes_in(16), "il change dans 16 s");
        assert_eq!(
            fr.no_otp("perso/impots"),
            "perso/impots n'a pas de code 2FA."
        );
        assert_eq!(fr.not_found("mindlet/githb"), "mindlet/githb n'existe pas.");
        assert_eq!(
            fr.offline("github.com"),
            "Je n'arrive pas à joindre github.com."
        );
        assert_eq!(fr.took(1.44), "1,4 s");
        assert_eq!(Messages::new(Lang::En).took(1.44), "1.4 s");
    }

    #[test]
    fn understands_yes_and_no_in_both_languages() {
        let m = Messages::new(Lang::En);
        assert_eq!(m.read_yes_no("o"), Some(true));
        assert_eq!(m.read_yes_no("yes"), Some(true));
        assert_eq!(m.read_yes_no("non"), Some(false));
        assert_eq!(m.read_yes_no("maybe"), None);
        assert_eq!(Messages::new(Lang::Fr).yes_no_choices(true), "[O/n]");
    }
}
