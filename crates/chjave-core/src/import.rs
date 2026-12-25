//! Coming from elsewhere: the CSV file another password manager exports.
//!
//! Apple Passwords, Bitwarden, 1Password, Chrome and Firefox all write one
//! line per account with a header naming the columns. The header is read
//! by name, not by position, so a file with columns in another order, or
//! extra ones, is still understood. Nothing is written here: `read` says
//! what the file holds, the person chooses, then `Store::import` writes.

use zeroize::Zeroizing;

use crate::secret::Secret;

/// Who wrote the file, as far as the header tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Apple,
    Bitwarden,
    OnePassword,
    Chrome,
    Firefox,
    /// A header Chjave understands without knowing who wrote it.
    Other,
    /// No column holds a password: not an export of passwords.
    Unknown,
}

/// What a column of the file becomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Field {
    Title,
    Url,
    Username,
    Password,
    Notes,
    Otp,
    Folder,
    Kind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportFile {
    pub format: Format,
    /// The columns understood, in the order of the file: header, field.
    pub columns: Vec<(String, Field)>,
    pub rows: Vec<Row>,
}

/// One account of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// The line of the file it starts on, counting the header as 1.
    pub line: usize,
    pub title: String,
    pub secret: Secret,
    /// The folder the other manager filed it in, if it says.
    pub folder: Option<String>,
    /// Why it cannot be imported as it is.
    pub problem: Option<Problem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// A card, a note, an identity: not an account.
    NotALogin,
    /// No password and nothing else to keep.
    Empty,
}

/// Reads an export. Never fails: a file it does not understand comes back
/// as `Format::Unknown`, with no rows.
pub fn read(text: &str) -> ImportFile {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let records = parse_csv(text);
    let Some((_, header)) = records.first() else {
        return ImportFile {
            format: Format::Unknown,
            columns: Vec::new(),
            rows: Vec::new(),
        };
    };
    let fields: Vec<Option<Field>> = header.iter().map(|name| field(name)).collect();
    let columns = header
        .iter()
        .zip(&fields)
        .filter_map(|(name, field)| field.map(|field| (name.to_string(), field)))
        .collect::<Vec<_>>();
    if !fields.contains(&Some(Field::Password)) {
        return ImportFile {
            format: Format::Unknown,
            columns,
            rows: Vec::new(),
        };
    }
    let format = format(header);

    let rows = records[1..]
        .iter()
        .filter(|(_, values)| values.iter().any(|value| !value.trim().is_empty()))
        .map(|(line, values)| {
            let get = |wanted: Field| {
                fields
                    .iter()
                    .zip(values)
                    .filter(|(field, _)| **field == Some(wanted))
                    .map(|(_, value)| value.trim())
                    .find(|value| !value.is_empty())
                    .unwrap_or_default()
            };
            let optional = |value: &str| (!value.is_empty()).then(|| value.to_string());
            let title = get(Field::Title);
            let otp = Some(get(Field::Otp)).filter(|otp| !otp.is_empty());
            let kind = get(Field::Kind);
            let secret = Secret {
                password: get(Field::Password).to_string(),
                username: optional(get(Field::Username)),
                url: optional(get(Field::Url)),
                otp_uri: otp.map(|otp| otp_uri(otp, title)),
                env: None,
                expires: None,
                notes: get(Field::Notes).to_string(),
            };
            let problem = if !kind.is_empty() && !kind.eq_ignore_ascii_case("login") {
                Some(Problem::NotALogin)
            } else if secret.password.is_empty()
                && secret.username.is_none()
                && secret.otp_uri.is_none()
            {
                Some(Problem::Empty)
            } else {
                None
            };
            Row {
                line: *line,
                title: title.to_string(),
                secret,
                folder: optional(get(Field::Folder)),
                problem,
            }
        })
        .collect();
    ImportFile {
        format,
        columns,
        rows,
    }
}

/// A name for the entry, from the title, else from the address: "Amazon"
/// and "www.amazon.fr (ada@example.com)" both give "amazon".
pub fn propose_name(row: &Row) -> String {
    let title = row.title.split(" (").next().unwrap_or_default().trim();
    let source = if title.is_empty() {
        row.secret.url.as_deref().unwrap_or_default()
    } else {
        title
    };
    let source = source
        .trim_start_matches("https://")
        .trim_start_matches("http://");
    let source = source.split(['/', '?', '#']).next().unwrap_or_default();
    // A host name: the label before the domain ending.
    let looks_like_host = source.contains('.') && !source.contains(' ');
    let base = if looks_like_host {
        let labels: Vec<&str> = source
            .split('.')
            .filter(|label| !label.is_empty() && *label != "www")
            .collect();
        match labels.len() {
            0 => String::new(),
            1 => labels[0].to_string(),
            count => labels[count - 2].to_string(),
        }
    } else {
        source.to_string()
    };
    let slug = slug(&base);
    if slug.is_empty() {
        "untitled".to_string()
    } else {
        slug
    }
}

/// The folder where the entry would go: the one the other manager used,
/// else "perso" for a personal address, else the name of the company in
/// the email ("ada@mindlet.app" → an existing "mindlet" folder, if there
/// is one), else "perso".
pub fn propose_folder(row: &Row, folders: &[String]) -> String {
    if let Some(folder) = &row.folder {
        let folder = folder
            .split('/')
            .map(slug)
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join("/");
        if !folder.is_empty() {
            return folder;
        }
    }
    let domain = row
        .secret
        .username
        .as_deref()
        .and_then(|username| username.rsplit_once('@'))
        .map(|(_, domain)| domain.to_lowercase());
    let Some(domain) = domain else {
        return "perso".to_string();
    };
    if PERSONAL.iter().any(|personal| domain == *personal) {
        return "perso".to_string();
    }
    // "ada@mindlet.example" goes to the folder named "mindlet", even when
    // it only holds other folders: "mindlet/dev" proposes "mindlet".
    let label = domain.split('.').next().unwrap_or_default();
    folders
        .iter()
        .find_map(|folder| {
            let parts: Vec<&str> = folder.split('/').collect();
            let at = parts.iter().position(|part| *part == label)?;
            Some(parts[..=at].join("/"))
        })
        .unwrap_or_else(|| "perso".to_string())
}

/// Mail services people use for themselves.
const PERSONAL: &[&str] = &[
    "gmail.com",
    "googlemail.com",
    "icloud.com",
    "me.com",
    "mac.com",
    "outlook.com",
    "outlook.fr",
    "hotmail.com",
    "hotmail.fr",
    "live.com",
    "live.fr",
    "msn.com",
    "yahoo.com",
    "yahoo.fr",
    "proton.me",
    "protonmail.com",
    "pm.me",
    "orange.fr",
    "wanadoo.fr",
    "free.fr",
    "sfr.fr",
    "laposte.net",
    "bbox.fr",
    "gmx.com",
    "gmx.fr",
    "aol.com",
    "fastmail.com",
    "tutanota.com",
];

/// "Welcome to the Jungle" → "welcome-to-the-jungle".
fn slug(text: &str) -> String {
    let mut slug = String::new();
    for c in text.trim().to_lowercase().chars() {
        let c = match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        };
        if c.is_ascii_alphanumeric() || c == '_' || c == '.' {
            slug.push(c);
        } else if !slug.ends_with('-') && !slug.is_empty() {
            slug.push('-');
        }
    }
    slug.trim_matches(['-', '.']).to_string()
}

fn field(name: &str) -> Option<Field> {
    let name = name.trim().to_lowercase();
    Some(match name.as_str() {
        "title" | "name" => Field::Title,
        "url" | "login_uri" | "website" | "uri" | "web site" => Field::Url,
        "username" | "login_username" | "login" | "user" | "email" | "user name" => Field::Username,
        "password" | "login_password" => Field::Password,
        "notes" | "note" | "comments" | "extra" => Field::Notes,
        "otpauth" | "login_totp" | "totp" | "otp" | "one-time password" => Field::Otp,
        "folder" | "grouping" | "group" => Field::Folder,
        "type" => Field::Kind,
        _ => return None,
    })
}

fn format(header: &[Zeroizing<String>]) -> Format {
    let has = |name: &str| {
        header
            .iter()
            .any(|column| column.trim().eq_ignore_ascii_case(name))
    };
    if has("login_password") {
        Format::Bitwarden
    } else if has("OTPAuth") && has("Archived") {
        Format::OnePassword
    } else if has("OTPAuth") || (has("Title") && has("URL")) {
        Format::Apple
    } else if has("httpRealm") {
        Format::Firefox
    } else if has("name") && has("url") && has("username") {
        Format::Chrome
    } else {
        Format::Other
    }
}

/// An `otpauth://` address. Bitwarden may give the bare secret instead.
fn otp_uri(value: &str, title: &str) -> String {
    if value.starts_with("otpauth://") {
        return value.to_string();
    }
    let label = slug(title);
    let label = if label.is_empty() { "account" } else { &label };
    let start = format!("otpauth://totp/{label}?secret=");
    // All its room at once, so that no copy of the secret stays behind.
    let mut uri = String::with_capacity(start.len() + value.len());
    uri.push_str(&start);
    let letters = value.chars().filter(|c| !c.is_whitespace());
    uri.extend(letters.map(|c| c.to_ascii_uppercase()));
    uri
}

/// Records of a CSV file (RFC 4180): quoted fields may hold commas, quotes
/// written twice and line breaks. Each record keeps the line it starts on.
/// Any of them may be a password: all are wiped.
fn parse_csv(text: &str) -> Vec<(usize, Vec<Zeroizing<String>>)> {
    let mut records = Vec::new();
    let mut record = Vec::new();
    // With room for the longest value there can be: it never grows, which
    // would leave copies behind.
    let mut value = Zeroizing::new(String::with_capacity(text.len()));
    let taken = |value: &mut String| {
        let copy = Zeroizing::new(value.clone());
        value.clear();
        copy
    };
    let mut quoted = false;
    let mut line = 1;
    let mut start = 1;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if quoted {
            match c {
                '"' if chars.peek() == Some(&'"') => {
                    chars.next();
                    value.push('"');
                }
                '"' => quoted = false,
                '\n' => {
                    line += 1;
                    value.push('\n');
                }
                c => value.push(c),
            }
            continue;
        }
        match c {
            '"' if value.is_empty() => quoted = true,
            ',' => record.push(taken(&mut value)),
            '\r' => {}
            '\n' => {
                record.push(taken(&mut value));
                records.push((start, std::mem::take(&mut record)));
                line += 1;
                start = line;
            }
            c => value.push(c),
        }
    }
    if !value.is_empty() || !record.is_empty() {
        record.push(taken(&mut value));
        records.push((start, record));
    }
    records
}

#[cfg(test)]
mod tests {
    use super::*;

    const APPLE: &str = "Title,URL,Username,Password,Notes,OTPAuth\r\n\
        amazon.fr (ada@example.com),https://www.amazon.fr/,ada@example.com,\"pa,ss\"\"word\",\"line one\nline two\",\r\n\
        GitHub,https://github.com,ada@mindlet.app,gh-secret,,otpauth://totp/GitHub:ada?secret=JBSWY3DPEHPK3PXP\r\n\
        ,,,,,\r\n";

    #[test]
    fn reads_an_apple_export() {
        let file = read(APPLE);
        assert_eq!(file.format, Format::Apple);
        assert_eq!(file.columns.len(), 6);
        assert_eq!(file.rows.len(), 2);
        let amazon = &file.rows[0];
        assert_eq!(amazon.line, 2);
        assert_eq!(amazon.secret.password, "pa,ss\"word");
        assert_eq!(amazon.secret.notes, "line one\nline two");
        assert_eq!(amazon.problem, None);
        assert_eq!(propose_name(amazon), "amazon");
        assert_eq!(file.rows[1].line, 4);
        assert!(file.rows[1].secret.has_otp());
        assert_eq!(propose_name(&file.rows[1]), "github");
    }

    #[test]
    fn reads_a_bitwarden_export() {
        let text = "folder,favorite,type,name,notes,fields,reprompt,login_uri,login_username,login_password,login_totp\n\
            Travail,,login,Welcome to the Jungle,,,0,https://www.welcometothejungle.com,ada@mindlet.app,wttj,JBSW Y3DP\n\
            ,,card,Visa,,,0,,,,\n";
        let file = read(text);
        assert_eq!(file.format, Format::Bitwarden);
        let wttj = &file.rows[0];
        assert_eq!(propose_name(wttj), "welcome-to-the-jungle");
        assert_eq!(propose_folder(wttj, &[]), "travail");
        assert_eq!(
            wttj.secret.otp_uri.as_deref(),
            Some("otpauth://totp/welcome-to-the-jungle?secret=JBSWY3DP")
        );
        assert_eq!(file.rows[1].problem, Some(Problem::NotALogin));
    }

    #[test]
    fn proposes_a_folder_from_the_address() {
        let file = read(APPLE);
        let folders = vec!["perso".to_string(), "clients/mindlet".to_string()];
        assert_eq!(propose_folder(&file.rows[0], &folders), "perso");
        assert_eq!(propose_folder(&file.rows[1], &folders), "clients/mindlet");
        // A folder that only holds folders still counts.
        let nested = vec!["mindlet/dev".to_string()];
        assert_eq!(propose_folder(&file.rows[1], &nested), "mindlet");
    }

    #[test]
    fn a_file_without_passwords_is_not_an_export() {
        assert_eq!(read("a,b\n1,2\n").format, Format::Unknown);
        assert_eq!(read("").format, Format::Unknown);
    }
}
