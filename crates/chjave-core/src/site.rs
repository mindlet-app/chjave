//! Which site a password belongs to, and whether a page is that site.
//!
//! Two texts are compared, and they are not trusted the same way:
//!
//! - the **page** ([`Page`]) is the origin the browser gives,
//!   `https://github.com`. It is read strictly: anything a browser would not
//!   write is refused, and so is a connection others can listen to;
//! - the **address** ([`Address`]) is what a person wrote in an entry, `url:
//!   github.com/login`, or the name of the entry itself, `perso/github.com`.
//!   It is read kindly, but what is not clearly a host is no address at all.
//!
//! They match on the *registrable domain*, the part someone bought:
//! `gist.github.com` is `github.com`, `github.com.evil.example` is
//! `evil.example`. Where that part starts depends on the ending: `co.uk` and
//! `vercel.app` are sold or given name by name, so two names under them are
//! two strangers. Only a list knows that, the Public Suffix List of Mozilla
//! (<https://publicsuffix.org>); the `psl` crate carries it.
//!
//! When in doubt, nothing matches: the cost is a password copied by hand.

use std::fmt;
use std::net::{Ipv4Addr, Ipv6Addr};

use crate::secret::Secret;

/// Longer than any host name DNS allows.
const MAX_HOST: usize = 253;
const MAX_LABEL: usize = 63;

/// A host, written as a browser writes it: small letters, no accents
/// (`xn--…` stands for them), no final dot.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Host {
    Name(String),
    V4(Ipv4Addr),
    V6(Ipv6Addr),
}

impl fmt::Display for Host {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Host::Name(name) => f.write_str(name),
            Host::V4(address) => write!(f, "{address}"),
            Host::V6(address) => write!(f, "[{address}]"),
        }
    }
}

impl Host {
    /// Reads a host already in the form of a browser.
    fn parse(text: &str) -> Option<Self> {
        if let Some(inside) = text.strip_prefix('[') {
            return inside.strip_suffix(']')?.parse().ok().map(Host::V6);
        }
        if text.is_empty() || text.len() > MAX_HOST {
            return None;
        }
        let labels: Vec<&str> = text.split('.').collect();
        // A host that ends with a number is an IPv4 address, or nothing:
        // the rule browsers follow (WHATWG URL, "ends in a number").
        let last = labels.last()?;
        if last.bytes().all(|byte| byte.is_ascii_digit()) || last.starts_with("0x") {
            return text.parse().ok().map(Host::V4);
        }
        labels
            .iter()
            .all(|label| is_label(label))
            .then(|| Host::Name(text.to_string()))
    }

    /// This very computer: what a developer tries a page on.
    fn is_loopback(&self) -> bool {
        match self {
            Host::Name(name) => name == "localhost" || name.ends_with(".localhost"),
            Host::V4(address) => address.is_loopback(),
            Host::V6(address) => address.is_loopback(),
        }
    }

    /// The part of the name someone bought: `github.com` for
    /// `gist.github.com`. None for an address in numbers, a name of a local
    /// network, a public suffix alone, or an ending the list does not know:
    /// those only match themselves.
    fn registrable(&self) -> Option<&str> {
        let Host::Name(name) = self else { return None };
        // The list is written with accents, browsers write `xn--…`.
        // Skipping this step would make two strangers under `公司.cn` one.
        let readable = name
            .split('.')
            .map(|label| match label.strip_prefix("xn--") {
                Some(rest) => punycode::decode(rest),
                None => Some(label.to_string()),
            })
            .collect::<Option<Vec<_>>>()?
            .join(".");
        let suffix = psl::suffix(readable.as_bytes()).filter(|suffix| suffix.is_known())?;
        let count = suffix.as_bytes().split(|byte| *byte == b'.').count() + 1;
        let start = match name.rmatch_indices('.').nth(count - 1) {
            Some((dot, _)) => dot + 1,
            None if name.split('.').count() == count => 0,
            None => return None,
        };
        name.get(start..)
    }
}

/// Letters, digits, `-` and `_`, not at the ends for `-`.
fn is_label(label: &str) -> bool {
    (1..=MAX_LABEL).contains(&label.len())
        && label.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_'
        })
        && !label.starts_with('-')
        && !label.ends_with('-')
}

/// A port as it is written in an address: no sign, no zero in front.
fn parse_port(text: &str) -> Option<u16> {
    let plain = text.bytes().all(|byte| byte.is_ascii_digit()) && !text.starts_with('0');
    plain.then(|| text.parse().ok()).flatten()
}

/// Cuts `host:port`. The port is None when there is none; the whole is None
/// when what follows the host is not a port.
fn split_port(text: &str) -> Option<(&str, Option<u16>)> {
    // The colons of `[::1]` belong to the host.
    let host_end = text.rfind(']').map_or(0, |end| end + 1);
    match text[host_end..].find(':') {
        Some(colon) => {
            let colon = host_end + colon;
            Some((&text[..colon], Some(parse_port(&text[colon + 1..])?)))
        }
        None => Some((text, None)),
    }
}

/// Why a page cannot be filled, whatever the entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// Not the origin of a web page.
    Malformed,
    /// `http://`: what is typed there can be read on the way.
    Insecure,
}

/// The page to fill, from the origin the browser gives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    host: Host,
    port: u16,
}

impl Page {
    /// Reads an origin exactly as a browser writes it: `https://github.com`
    /// or `https://localhost:3000`. No path, no name, no capital, nothing
    /// around.
    pub fn parse(origin: &str) -> Result<Self, Refused> {
        let (scheme, rest) = origin.split_once("://").ok_or(Refused::Malformed)?;
        let standard = match scheme {
            "https" => 443,
            "http" => 80,
            _ => return Err(Refused::Malformed),
        };
        let (host, port) = split_port(rest).ok_or(Refused::Malformed)?;
        let host = Host::parse(host).ok_or(Refused::Malformed)?;
        if scheme == "http" && !host.is_loopback() {
            return Err(Refused::Insecure);
        }
        Ok(Self {
            host,
            port: port.unwrap_or(standard),
        })
    }

    /// Reads what an iPhone says is asking for a password: the whole address
    /// of a page (`https://github.com/login?next=…`), or a domain alone
    /// (`github.com`), which iOS checked to be the one of an app. What
    /// follows the host is dropped, the host is read as strictly.
    pub fn asking(text: &str) -> Result<Self, Refused> {
        let Some((scheme, rest)) = text.split_once("://") else {
            let host = to_browser_form(text).ok_or(Refused::Malformed)?;
            return Self::parse(&format!("https://{host}"));
        };
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let origin = format!("{scheme}://{}", &rest[..end]);
        Self::parse(&origin.to_ascii_lowercase())
    }

    /// The host, to show: `gist.github.com`.
    pub fn host(&self) -> String {
        self.host.to_string()
    }
}

/// How near a page is to the address of an entry, the nearest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Nearness {
    /// The same host.
    Same,
    /// The page is under the address: `gist.github.com` for `github.com`.
    Under,
    /// Another host of the same domain: `gist.github.com` for
    /// `api.github.com`.
    Beside,
}

/// The site an entry is for: a host, and a port when one was written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Address {
    host: Host,
    port: Option<u16>,
}

impl fmt::Display for Address {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.host)?;
        match self.port {
            Some(port) => write!(f, ":{port}"),
            None => Ok(()),
        }
    }
}

impl Address {
    /// Reads what a person wrote after `url:`: `github.com`,
    /// `https://github.com/login`, `Café.example`, `localhost:3000`.
    ///
    /// None for anything else, such as `ssh://…` or `me@github.com`: a
    /// text that can be read in two ways says nothing sure.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        if text.contains(|c: char| c.is_whitespace() || c.is_control() || c == '\\') {
            return None;
        }
        let rest = match text.split_once("://") {
            // A scheme comes first: `github.com?to=https://…` has none.
            Some((scheme, rest)) if !scheme.contains(['/', '?', '#']) => {
                let web = ["http", "https"]
                    .iter()
                    .any(|web| scheme.eq_ignore_ascii_case(web));
                web.then_some(rest)?
            }
            _ => text,
        };
        let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
        let (host, port) = split_port(&rest[..end])?;
        let host = Host::parse(&to_browser_form(host)?)?;
        Some(Self { host, port })
    }

    /// The address an entry is named after: `github.com` for
    /// `perso/github.com`. The name must end like a real domain; "next.js"
    /// and "john.doe" are not one, and neither is a folder.
    pub fn from_name(path: &str) -> Option<Self> {
        let name = path.rsplit('/').next()?;
        let address = Self::parse(name)?;
        address.host.registrable().map(|_| ())?;
        Some(address)
    }

    /// The address of a decrypted entry: its `url:` line, else its name.
    pub fn of_secret(path: &str, secret: &Secret) -> Option<Self> {
        Self::in_secret(secret).or_else(|| Self::from_name(path))
    }

    /// The address of the `url:` line alone.
    pub fn in_secret(secret: &Secret) -> Option<Self> {
        secret.url.as_deref().and_then(Self::parse)
    }

    /// Whether `page` belongs to this site, and how near it is.
    ///
    /// A port that was written must be the one of the page. An address
    /// without one accepts them all, as cookies do: whoever holds the
    /// certificate of the host holds its ports.
    pub fn nearness(&self, page: &Page) -> Option<Nearness> {
        if self.port.is_some_and(|port| port != page.port) {
            return None;
        }
        if self.host == page.host {
            return Some(Nearness::Same);
        }
        let ours = self.host.registrable()?;
        if ours != page.host.registrable()? {
            return None;
        }
        let under = page
            .host()
            .strip_suffix(&self.host.to_string())
            .is_some_and(|rest| rest.ends_with('.'));
        Some(if under {
            Nearness::Under
        } else {
            Nearness::Beside
        })
    }
}

/// A host as a person types it, in the form of a browser: `Café.example`
/// becomes `xn--caf-dma.example`. A letter the browsers would rewrite in
/// another way only makes the address match nothing.
fn to_browser_form(host: &str) -> Option<String> {
    if host.starts_with('[') {
        return Some(host.to_string());
    }
    host.split('.')
        .map(|label| {
            let label = label.to_lowercase();
            if label.is_ascii() {
                return Some(label);
            }
            let plain = label
                .chars()
                .all(|c| c.is_alphanumeric() || c == '-' || c == '_');
            plain
                .then(|| punycode::encode(&label))?
                .map(|code| format!("xn--{code}"))
        })
        .collect::<Option<Vec<_>>>()
        .map(|labels| labels.join("."))
}

/// Punycode (RFC 3492): how a name with accents is written in ASCII.
mod punycode {
    const BASE: u32 = 36;
    const T_MIN: u32 = 1;
    const T_MAX: u32 = 26;
    const SKEW: u32 = 38;
    const DAMP: u32 = 700;
    const FIRST_BIAS: u32 = 72;
    const FIRST_CODE: u32 = 128;

    fn adapt(delta: u32, count: u32, first: bool) -> u32 {
        let mut delta = if first { delta / DAMP } else { delta / 2 };
        delta += delta / count;
        let mut k = 0;
        while delta > ((BASE - T_MIN) * T_MAX) / 2 {
            delta /= BASE - T_MIN;
            k += BASE;
        }
        k + (BASE - T_MIN + 1) * delta / (delta + SKEW)
    }

    fn threshold(k: u32, bias: u32) -> u32 {
        k.saturating_sub(bias).clamp(T_MIN, T_MAX)
    }

    fn to_digit(value: u32) -> char {
        char::from_digit(if value < 26 { value + 10 } else { value - 26 }, 36).unwrap_or('0')
    }

    fn from_digit(byte: u8) -> Option<u32> {
        match byte {
            b'a'..=b'z' => Some(u32::from(byte - b'a')),
            b'0'..=b'9' => Some(u32::from(byte - b'0') + 26),
            _ => None,
        }
    }

    pub fn encode(label: &str) -> Option<String> {
        let mut out: String = label.chars().filter(char::is_ascii).collect();
        let basic = out.chars().count() as u32;
        let total = label.chars().count() as u32;
        if basic > 0 {
            out.push('-');
        }
        let (mut code, mut delta, mut bias, mut done) = (FIRST_CODE, 0u32, FIRST_BIAS, basic);
        while done < total {
            let next = label.chars().map(u32::from).filter(|c| *c >= code).min()?;
            delta = delta.checked_add((next - code).checked_mul(done + 1)?)?;
            code = next;
            for c in label.chars().map(u32::from) {
                if c < code {
                    delta = delta.checked_add(1)?;
                }
                if c == code {
                    let mut rest = delta;
                    let mut k = BASE;
                    loop {
                        let t = threshold(k, bias);
                        if rest < t {
                            break;
                        }
                        out.push(to_digit(t + (rest - t) % (BASE - t)));
                        rest = (rest - t) / (BASE - t);
                        k += BASE;
                    }
                    out.push(to_digit(rest));
                    bias = adapt(delta, done + 1, done == basic);
                    delta = 0;
                    done += 1;
                }
            }
            delta = delta.checked_add(1)?;
            code += 1;
        }
        Some(out)
    }

    pub fn decode(code: &str) -> Option<String> {
        let (basic, rest) = code.rsplit_once('-').unwrap_or(("", code));
        let mut out: Vec<char> = basic.chars().collect();
        let (mut value, mut index, mut bias) = (FIRST_CODE, 0u32, FIRST_BIAS);
        let mut digits = rest.bytes();
        while digits.len() > 0 {
            let start = index;
            let (mut weight, mut k) = (1u32, BASE);
            loop {
                let digit = from_digit(digits.next()?)?;
                index = index.checked_add(digit.checked_mul(weight)?)?;
                let t = threshold(k, bias);
                if digit < t {
                    break;
                }
                weight = weight.checked_mul(BASE - t)?;
                k += BASE;
            }
            let count = out.len() as u32 + 1;
            bias = adapt(index - start, count, start == 0);
            value = value.checked_add(index / count)?;
            index %= count;
            out.insert(index as usize, char::from_u32(value)?);
            index += 1;
        }
        let label: String = out.into_iter().collect();
        // One name, one writing: a code that would come back different is a
        // forgery, not a name.
        (!label.is_ascii() && encode(&label).as_deref() == Some(code)).then_some(label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(origin: &str) -> Page {
        Page::parse(origin).unwrap_or_else(|why| panic!("{origin}: {why:?}"))
    }

    /// Whether the entry whose `url:` is `address` is offered on `origin`.
    fn opens(address: &str, origin: &str) -> bool {
        Address::parse(address)
            .unwrap_or_else(|| panic!("{address} is no address"))
            .nearness(&page(origin))
            .is_some()
    }

    #[test]
    fn an_iphone_names_a_whole_address_or_a_domain() {
        let asking = |text: &str| Page::asking(text).map(|page| page.host());
        for (text, host) in [
            ("github.com", "github.com"),
            ("GitHub.com", "github.com"),
            ("caf\u{e9}.example", "xn--caf-dma.example"),
            ("https://github.com", "github.com"),
            (
                "https://github.com/login?next=https://evil.example",
                "github.com",
            ),
            ("HTTPS://GitHub.com:8443#top", "github.com"),
            ("http://localhost:8080/login", "localhost"),
        ] {
            assert_eq!(asking(text).as_deref(), Ok(host), "{text}");
        }
        for text in [
            "",
            "https://",
            "https:///login",
            "https://github.com@evil.example/",
            "https://evil.example\\@github.com",
            "github.com/login",
            "me@github.com",
            "app.mindlet.chjave://open",
            "file:///etc/hosts",
        ] {
            assert_eq!(asking(text), Err(Refused::Malformed), "{text}");
        }
        assert_eq!(asking("http://github.com/login"), Err(Refused::Insecure));
    }

    #[test]
    fn a_page_is_an_origin_as_a_browser_writes_it() {
        assert_eq!(page("https://github.com").host(), "github.com");
        assert_eq!(page("https://github.com:8443").port, 8443);
        assert_eq!(page("https://[::1]:3000").host(), "[::1]");
        for origin in [
            "",
            "null",
            "github.com",
            "https://",
            "https:///",
            "https://github.com/",
            "https://github.com/login",
            "https://GitHub.com",
            "https://github.com.",
            "https://.github.com",
            "https://github..com",
            "https://github.com:",
            "https://github.com:0",
            "https://github.com:0443",
            "https://github.com:99999",
            "https://github.com:+443",
            "https://github.com:443:443",
            "https://me@github.com",
            "https://github.com@evil.example",
            "https://github.com\\.evil.example",
            "https://github.com#evil",
            "https://github.com?evil",
            "https://github.com evil",
            " https://github.com",
            "https://github.com\n",
            "https://github.com\0.evil.example",
            "https://gíthub.com",
            "https://-github.com",
            "https://1.2.3",
            "https://1.2.3.4.5",
            "https://0x7f.0.0.1",
            "https://01.2.3.4",
            "https://[::1",
            "https://[::1]x",
            "chrome-extension://abcdefghijklmnop",
            "file://",
            "data:text/html,hi",
            "blob:https://github.com/1",
            "javascript:alert(1)",
            "ftp://github.com",
            "HTTPS://github.com",
        ] {
            assert_eq!(Page::parse(origin), Err(Refused::Malformed), "{origin:?}");
        }
        let long = format!("https://{}com", "a.".repeat(200));
        assert_eq!(Page::parse(&long), Err(Refused::Malformed));
        let long = format!("https://{}.com", "a".repeat(64));
        assert_eq!(Page::parse(&long), Err(Refused::Malformed));
    }

    #[test]
    fn a_page_others_can_listen_to_is_refused_except_on_this_computer() {
        for origin in [
            "http://github.com",
            "http://192.168.1.10",
            "http://nas.local",
            "http://localhost.evil.example",
            "http://notlocalhost",
            "http://128.0.0.1",
        ] {
            assert_eq!(Page::parse(origin), Err(Refused::Insecure), "{origin}");
        }
        for origin in [
            "http://localhost",
            "http://localhost:3000",
            "http://shop.localhost:3000",
            "http://127.0.0.1:8080",
            "http://[::1]:8080",
        ] {
            page(origin);
        }
    }

    #[test]
    fn an_address_is_read_as_people_write_it() {
        let read = |text: &str| Address::parse(text).map(|address| address.to_string());
        for (text, host) in [
            ("github.com", "github.com"),
            (" GitHub.com ", "github.com"),
            ("https://github.com/login?next=/", "github.com"),
            ("HTTP://github.com", "github.com"),
            ("github.com:8443/x", "github.com:8443"),
            ("github.com?x=http://evil.example", "github.com"),
            ("localhost:3000", "localhost:3000"),
            ("192.168.1.10:8006", "192.168.1.10:8006"),
            ("[::1]:80", "[::1]:80"),
            ("Café.example", "xn--caf-dma.example"),
            ("https://münchen.de/", "xn--mnchen-3ya.de"),
            ("公司.cn", "xn--55qx5d.cn"),
        ] {
            assert_eq!(read(text).as_deref(), Some(host), "{text}");
        }
        for text in [
            "",
            "the intranet",
            "me@github.com",
            "https://github.com@evil.example",
            "https://evil.example\\@github.com",
            "ssh://github.com",
            "android://key@com.example.app",
            "git@github.com:me/store.git",
            "https://",
            "https://github.com:port",
            "a..b",
            "💥.example",
        ] {
            assert_eq!(read(text), None, "{text:?}");
        }
    }

    #[test]
    fn the_hosts_of_one_domain_are_one_site() {
        assert!(opens("github.com", "https://github.com"));
        assert!(opens("github.com", "https://gist.github.com"));
        assert!(opens("https://gist.github.com/x", "https://github.com"));
        assert!(opens("accounts.google.com", "https://mail.google.com"));
        assert!(opens("shop.example.co.uk", "https://www.example.co.uk"));
    }

    #[test]
    fn a_name_that_looks_alike_is_another_site() {
        for origin in [
            "https://github.com.evil.example",
            "https://github.co",
            "https://github.community",
            "https://evilgithub.com",
            "https://evil-github.com",
            "https://github-com.example",
            "https://com",
            // "gíthub.com", as a browser writes it.
            "https://xn--gthub-zsa.com",
        ] {
            assert!(!opens("github.com", origin), "{origin}");
        }
        assert!(!opens("example.co.uk", "https://other.co.uk"));
    }

    #[test]
    fn two_customers_of_one_host_are_two_sites() {
        for suffix in ["vercel.app", "github.io", "pages.dev", "herokuapp.com"] {
            let shop = format!("shop.{suffix}");
            assert!(opens(&shop, &format!("https://{shop}")));
            assert!(opens(&shop, &format!("https://www.{shop}")));
            assert!(!opens(&shop, &format!("https://evil.{suffix}")));
            assert!(!opens(&shop, &format!("https://{suffix}")));
            assert!(!opens(suffix, &format!("https://{shop}")));
        }
        // The same, for an ending with accents: the browser writes `xn--…`,
        // the list does not.
        assert!(opens("甲.公司.cn", "https://www.xn--tny.xn--55qx5d.cn"));
        assert!(!opens("甲.公司.cn", "https://evil.xn--55qx5d.cn"));
        assert!(!opens("甲.公司.cn", "https://xn--55qx5d.cn"));
    }

    #[test]
    fn what_has_no_known_ending_only_matches_itself() {
        assert!(opens("nas.corp-lan", "https://nas.corp-lan"));
        assert!(!opens("nas.corp-lan", "https://other.corp-lan"));
        assert!(!opens("corp-lan", "https://nas.corp-lan"));
        assert!(opens("10.0.0.1", "https://10.0.0.1"));
        assert!(!opens("10.0.0.1", "https://11.0.0.1"));
        assert!(opens("localhost", "http://localhost:3000"));
        assert!(!opens("a.localhost", "http://b.localhost"));
        assert!(!opens("localhost", "http://127.0.0.1"));
    }

    #[test]
    fn a_port_that_was_written_counts() {
        assert!(opens("example.com", "https://example.com:8443"));
        assert!(opens("example.com:8443", "https://example.com:8443"));
        assert!(opens("https://example.com:443", "https://example.com"));
        assert!(!opens("example.com:8443", "https://example.com"));
        assert!(!opens("example.com:8443", "https://example.com:9443"));
        assert!(!opens("localhost:3000", "http://localhost:4000"));
        assert!(opens("localhost:80", "http://localhost"));
    }

    #[test]
    fn the_nearest_comes_first() {
        let near = |address: &str| {
            Address::parse(address)
                .unwrap()
                .nearness(&page("https://gist.github.com"))
        };
        assert_eq!(near("gist.github.com"), Some(Nearness::Same));
        assert_eq!(near("github.com"), Some(Nearness::Under));
        assert_eq!(near("api.github.com"), Some(Nearness::Beside));
        // "t.github.com" ends like "gist.github.com" and is not above it.
        assert_eq!(near("t.github.com"), Some(Nearness::Beside));
        assert!(Nearness::Same < Nearness::Under && Nearness::Under < Nearness::Beside);
    }

    #[test]
    fn an_entry_can_be_named_after_its_site() {
        let named = |path: &str| Address::from_name(path).map(|address| address.to_string());
        assert_eq!(named("perso/github.com").as_deref(), Some("github.com"));
        assert_eq!(
            named("nas.example.com:5001").as_deref(),
            Some("nas.example.com:5001")
        );
        for path in [
            "perso/github",
            "indigo/next.js",
            "john.doe",
            "ada@example.com",
            // The folder of a customer, not the site of the account.
            "nordlys.example.com/hosting",
            "perso/co.uk",
            "perso/vercel.app",
            "10.0.0.1",
            "localhost",
        ] {
            assert_eq!(named(path), None, "{path}");
        }
    }

    #[test]
    fn the_address_line_wins_over_the_name() {
        let secret = Secret::parse("pw\nurl: https://gitlab.com/login");
        let address = Address::of_secret("perso/github.com", &secret).unwrap();
        assert_eq!(address.to_string(), "gitlab.com");
        let secret = Secret::parse("pw\nurl: see the wiki");
        let address = Address::of_secret("perso/github.com", &secret).unwrap();
        assert_eq!(address.to_string(), "github.com");
        assert_eq!(Address::of_secret("perso/forum", &secret), None);
    }

    #[test]
    fn punycode_goes_both_ways_and_only_one_way_each() {
        for (label, code) in [
            ("bücher", "bcher-kva"),
            ("公司", "55qx5d"),
            ("пример", "e1afmkfd"),
            ("ü", "tda"),
            ("他们为什么不说中文", "ihqwcrb4cv8a8dqg056pqjye"),
            ("pročprostěnemluvíčesky", "proprostnemluvesky-uyb24dma41a"),
        ] {
            assert_eq!(punycode::encode(label).as_deref(), Some(code));
            assert_eq!(punycode::decode(code).as_deref(), Some(label));
        }
        for code in ["", "abc-", "99999999", "bcher-kv", "55QX5D", "é"] {
            assert_eq!(punycode::decode(code), None, "{code:?}");
        }
    }
}
