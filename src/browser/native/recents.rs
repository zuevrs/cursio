//! The pages that the person opened in the Browser of this window, kept for the start page of an empty Browser: which ones, for which Project, on which Computer, in which browser.
//! It lives in the window's memory and nowhere else: nothing here is written to a disk, handed to an agent or kept after the window closes, and `Clear browsing data` takes it away
//! with the rest.
//!
//! It is NOT the history of the pages (`history`). That is one list for the whole profile and has no word of the Project a page was opened in, so it cannot say which pages belong to
//! a Project and is never offered as that. Here a page is kept only where the window knows who opened it and where: the person, by an address action, in a tab of a Project of a Computer.
//!
//! What is kept is the least that lets a row say what a page is and take the person back to it: the address as it stands in the bar, with no way of signing in, no code, no secret and
//! nothing after the path, and a title that reads as a title. A page that cannot be said that way is not kept at all (`safe_page`).

use super::history::one_line;
use super::model::allowed_page;

/// The most pages that one scope keeps, and the most scopes kept at once (the one used longest ago goes first).
pub const PAGES: usize = 24;
pub const SCOPES: usize = 16;
/// The longest label of a row, and the longest address kept.
const LABEL: usize = 80;
const ADDRESS: usize = 300;
/// A run of this many digits in a title may be a code that the page said.
const CODE_DIGITS: usize = 6;

/// What a scope is: the Computer the Browser belongs to (`None` for the one the window runs on), the folder of the Project the tab was in when the address was opened, and the browser the
/// page was opened in (the person's own pages and the pictures of the agent's browser have a store each, and what one saw is not the other's). Two pages are in the same list only where all
/// three are the same.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Scope {
    pub computer: Option<String>,
    pub project: Option<String>,
    pub profile: String,
}

/// A page that was seen, as a row of the start page says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    /// The address, as it is opened again: scheme, host, port and path, and nothing else.
    pub url: String,
    /// What the row calls it: the page's own title where that reads as a title, else its host and path.
    pub label: String,
    /// The host with its port, as the row says it after the label.
    pub host: String,
}

/// A page of the web that may be kept, taken apart.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Page {
    pub url: String,
    pub host: String,
    /// The path as it is said after the host: nothing for the root.
    pub path: String,
}

impl Page {
    /// What a page is called that has no title that may be said: where it is.
    fn fallback(&self) -> String {
        format!("{}{}", self.host, self.path)
    }

    /// Whether `url` is this page: a trailing slash does not make another one.
    fn is(&self, url: &str) -> bool {
        self.url.trim_end_matches('/') == url.trim_end_matches('/')
    }
}

/// Words of a path, of a host or of a title that say a page is about signing in, a code, a secret, a payment or a link that is made for one person. A page that has one is not kept.
const SENSITIVE: &[&str] = &[
    "login", "logout", "logon", "signin", "signon", "signup", "signout", "register", "registration", "auth", "oauth", "oauth2", "oidc", "openid", "sso", "saml", "cas", "callback", "redirect",
    "authorize", "authorise", "authorization", "consent", "token", "tokens", "password", "passwords", "passwd", "reset", "recover", "recovery", "verify", "verification", "confirm",
    "confirmation", "invite", "invitation", "session", "sessions", "secret", "secrets", "credential", "credentials", "apikey", "apikeys", "key", "keys", "2fa", "mfa", "otp", "magic",
    "activate", "activation", "unsubscribe", "checkout", "payment", "payments", "billing", "pay",
];

/// Labels of a host that make it a place for signing in (`accounts.example.com`, `auth.localhost`).
const SENSITIVE_HOSTS: &[&str] = &["auth", "login", "signin", "sso", "oauth", "accounts", "idp", "identity"];

/// The letters and digits of `text`, lowercase and run together: `Sign-in` and `sign in` are `signin`.
fn squashed(text: &str) -> String {
    text.chars().filter(|ch| ch.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// Whether `text` says one of the sensitive words: as a word of its own, as two words side by side that make it (`sign in`, `log out`), or as the whole of it run together.
fn says_sensitive(text: &str) -> bool {
    let words: Vec<String> = text.split(|ch: char| !ch.is_alphanumeric()).filter(|word| !word.is_empty()).map(str::to_lowercase).collect();
    let is = |word: &str| SENSITIVE.contains(&word);
    is(&squashed(text)) || words.iter().any(|word| is(word)) || words.windows(2).any(|pair| is(&format!("{}{}", pair[0], pair[1])))
}

/// A long run of letters and digits with both in it is a token, an id or a hash and not a word of a path: it is how a link made for one person looks.
fn looks_opaque(segment: &str) -> bool {
    let plain = segment.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.' | '~' | '='));
    let digits = segment.chars().any(|ch| ch.is_ascii_digit());
    let letters = segment.chars().any(|ch| ch.is_ascii_alphabetic());
    (segment.len() >= 20 && plain && digits && letters) || (segment.len() >= 16 && segment.starts_with("eyJ"))
}

/// A path segment with its `%XX` read, or nothing for a segment that cannot be read (a `%` that is no escape, bytes that are no text) or hides a separator or a control character behind its escapes.
fn decoded(segment: &str) -> Option<String> {
    let bytes = segment.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        if bytes[at] == b'%' {
            let pair = segment.get(at + 1..at + 3)?;
            out.push(u8::from_str_radix(pair, 16).ok()?);
            at += 3;
        } else {
            out.push(bytes[at]);
            at += 1;
        }
    }
    let text = String::from_utf8(out).ok()?;
    (!text.chars().any(|ch| ch.is_control() || matches!(ch, '/' | '\\'))).then_some(text)
}

/// The host and the port of an authority that has nothing else in it, or nothing where it is not a plain host: letters, digits, `-`, `_` and `.`, or an address in brackets.
fn host_and_port(authority: &str) -> Option<(String, Option<u16>)> {
    let (host, port) = match authority.strip_prefix('[') {
        Some(inner) => {
            let (inside, after) = inner.split_once(']')?;
            if inside.is_empty() || !inside.chars().all(|ch| ch.is_ascii_hexdigit() || matches!(ch, ':' | '.')) {
                return None;
            }
            let port = match after.strip_prefix(':') {
                Some(port) => port,
                None if after.is_empty() => "",
                None => return None,
            };
            (format!("[{inside}]"), port)
        }
        None => {
            let (host, port) = authority.rsplit_once(':').unwrap_or((authority, ""));
            if host.is_empty() || !host.chars().all(|ch| ch.is_alphanumeric() || matches!(ch, '-' | '_' | '.')) {
                return None;
            }
            (host.to_string(), port)
        }
    };
    let port = if port.is_empty() { None } else { Some(port.parse::<u16>().ok()?) };
    Some((host.to_lowercase(), port))
}

/// The page at `raw`, if it is one that may be kept: a page of the web with a host, and with none of what makes an address more than a place: a user name or a password, a query, a
/// fragment, a way of signing in, a code or a token in the path, a dotted folder (`/.git`), a host that is made for signing in. Nothing is cut out of an address to make it fit: one that has a
/// payload is not kept, so that a row never opens a page other than the one it says.
pub fn safe_page(raw: &str) -> Option<Page> {
    let raw = raw.trim();
    if raw.len() > 2 * ADDRESS || !allowed_page(raw) {
        return None;
    }
    let (scheme, rest) = ["https", "http"].into_iter().find_map(|scheme| {
        let head = raw.get(..scheme.len() + 3)?;
        (head[..scheme.len()].eq_ignore_ascii_case(scheme) && head.ends_with("://")).then(|| (scheme, &raw[scheme.len() + 3..]))
    })?;
    let end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let (authority, tail) = rest.split_at(end);
    if tail.contains(['?', '#', '\\']) {
        return None;
    }
    let (host, port) = host_and_port(authority)?;
    if host.split('.').any(|label| SENSITIVE_HOSTS.contains(&label)) {
        return None;
    }
    for segment in tail.split('/').filter(|segment| !segment.is_empty()) {
        let text = decoded(segment)?;
        if text.starts_with('.') || says_sensitive(&text) || looks_opaque(&text) {
            return None;
        }
    }
    let port = port.filter(|port| !matches!((scheme, port), ("http", 80) | ("https", 443)));
    let shown = match port {
        Some(port) => format!("{host}:{port}"),
        None => host,
    };
    let path = if tail == "/" { String::new() } else { tail.to_string() };
    let url = format!("{scheme}://{shown}{}", if path.is_empty() { "/" } else { path.as_str() });
    (url.len() <= ADDRESS).then_some(Page { url, host: shown, path })
}

fn has_code(text: &str) -> bool {
    let mut run = 0;
    for ch in text.chars() {
        run = if ch.is_ascii_digit() { run + 1 } else { 0 };
        if run >= CODE_DIGITS {
            return true;
        }
    }
    false
}

/// A title that reads as a title: one line, no address, no mail address, no code, nothing that says it is about signing in. What a page calls itself is somebody's text; this is what of it
/// may be put on a row.
fn real_title(title: &str) -> Option<String> {
    let title = one_line(title, LABEL);
    let lower = title.to_lowercase();
    let plain = !title.is_empty() && !title.contains('@') && !lower.contains("://") && !lower.starts_with("www.") && !has_code(&title) && !says_sensitive(&title);
    plain.then_some(title)
}

/// What a row calls `page`: its title where that reads as a title, else its host and path.
pub fn label_of(title: &str, page: &Page) -> String {
    real_title(title).unwrap_or_else(|| page.fallback())
}

/// The pages seen, by scope, the scope used last first and the page seen last first in each.
#[derive(Clone, Debug, Default)]
pub struct Recents {
    lists: Vec<(Scope, Vec<Seen>)>,
}

impl Recents {
    /// `url` was seen in `scope`, with `title` (nothing, where the page has not said one yet). A page that may not be kept (`safe_page`) changes nothing. A page that is kept goes to the top of
    /// the scope's list; one seen again with no title that reads keeps the label it had. True when the list of the scope changed.
    pub fn note(&mut self, scope: &Scope, url: &str, title: &str) -> bool {
        let Some(page) = safe_page(url) else { return false };
        let real = real_title(title);
        match self.lists.iter().position(|(held, _)| held == scope) {
            Some(0) => {}
            Some(at) => {
                let held = self.lists.remove(at);
                self.lists.insert(0, held);
            }
            None => {
                self.lists.insert(0, (scope.clone(), Vec::new()));
                self.lists.truncate(SCOPES);
            }
        }
        let list = &mut self.lists[0].1;
        match list.iter().position(|seen| page.is(&seen.url)) {
            Some(place) => {
                let mut seen = list.remove(place);
                let mut changed = place != 0;
                if let Some(real) = real.filter(|real| *real != seen.label) {
                    seen.label = real;
                    changed = true;
                }
                if seen.url != page.url {
                    seen.url = page.url;
                    changed = true;
                }
                list.insert(0, seen);
                changed
            }
            None => {
                let label = label_of(title, &page);
                list.insert(0, Seen { url: page.url, label, host: page.host });
                list.truncate(PAGES);
                true
            }
        }
    }

    /// The pages seen in `scope`, newest first. Nothing for a scope that has none: another scope's pages are never offered in its place.
    pub fn list(&self, scope: &Scope) -> &[Seen] {
        self.lists.iter().find(|(held, _)| held == scope).map(|(_, list)| list.as_slice()).unwrap_or(&[])
    }

    /// Everything is forgotten (`Clear browsing data`).
    pub fn clear(&mut self) {
        self.lists.clear();
    }

    /// The lists of the scopes that `keep` does not name are forgotten: what a Project or a Computer that is gone leaves behind.
    pub fn retain(&mut self, keep: impl Fn(&Scope) -> bool) {
        self.lists.retain(|(scope, _)| keep(scope));
    }

    /// How many pages are held, all scopes together.
    pub fn len(&self) -> usize {
        self.lists.iter().map(|(_, list)| list.len()).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
