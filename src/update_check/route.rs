//! Which way a request of the updater goes out: straight to the host, or through the proxy that this computer says to use (pure; what reads the computer is `transport`).
//!
//! A window that was opened from the Dock has no shell around it, and `curl` does not read the proxy of the system's network settings, so a computer that reaches GitHub only through a
//! proxy (a company's, or the one an app for a VPN sets) had no way to be asked. The proxy is looked for in this order, and the first that names one is the route:
//! the variables `https_proxy` and `HTTPS_PROXY`, then `all_proxy` and `ALL_PROXY`, as the login shell of the person says them (the environment of the window itself says them first,
//! where it has any); then the system's own settings (`scutil --proxy`), the HTTPS proxy first and the SOCKS one after it, said to curl as `socks5h://` so that the host's name is
//! resolved at the proxy. A host that `no_proxy` (or the system's list of exceptions) names goes straight. Nothing found is the direct route, which is what every request was.
//!
//! The address of a proxy may hold a user name and a password. They are kept in the one place that hands them to curl (`Proxy::url`, put in curl's config on its standard input and
//! never in the words of its command line, which every program of this computer can read) and are never shown, never logged and never part of what `Debug` prints:
//! what a person or a log sees of a proxy is `host:port` (`Proxy::shown`).

/// The proxy of one route: the address as curl is told it, and the part of it that may be seen.
#[derive(Clone, PartialEq, Eq)]
pub struct Proxy {
    url: String,
    shown: String,
}

impl std::fmt::Debug for Proxy {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(out, "Proxy({})", self.shown)
    }
}

/// The port that curl takes for a proxy whose address names none.
const DEFAULT_PORT: u32 = 1080;

/// The schemes of a proxy that curl speaks.
const SCHEMES: [&str; 6] = ["http", "https", "socks4", "socks4a", "socks5", "socks5h"];

impl Proxy {
    /// The proxy that an address names, in the form `[scheme://][user[:password]@]host[:port][/]`: a missing scheme is `http`, as curl reads it. None for what is no address that is safe to hand to curl:
    /// an unknown scheme, no host, a host with a letter that no host has, a port that is no number of a port, or any space, control letter, quote or backslash anywhere in it.
    pub fn parse(text: &str) -> Option<Proxy> {
        let text = text.trim();
        if text.is_empty() || text.chars().any(|letter| letter.is_whitespace() || letter.is_control() || letter == '"' || letter == '\\') {
            return None;
        }
        let (scheme, rest) = match text.split_once("://") {
            Some((scheme, rest)) => (scheme.to_ascii_lowercase(), rest),
            None => ("http".to_string(), text),
        };
        if !SCHEMES.contains(&scheme.as_str()) {
            return None;
        }
        let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
        let (login, place) = match authority.rsplit_once('@') {
            Some((login, place)) => (Some(login), place),
            None => (None, authority),
        };
        if login.is_some_and(|login| login.is_empty()) {
            return None;
        }
        let (host, port) = split_place(place)?;
        let shown = format!("{host}:{}", port.unwrap_or(DEFAULT_PORT));
        let url = match port {
            Some(port) => format!("{scheme}://{}{host}:{port}", login.map(|login| format!("{login}@")).unwrap_or_default()),
            None => format!("{scheme}://{}{host}", login.map(|login| format!("{login}@")).unwrap_or_default()),
        };
        Some(Proxy { url, shown })
    }

    /// The address as curl is told it. Only the code that writes curl's config reads it.
    pub(super) fn url(&self) -> &str {
        &self.url
    }

    /// `host:port`: all of the proxy that is ever shown or logged.
    pub fn shown(&self) -> &str {
        &self.shown
    }
}

/// The host and the port of `place` (`host`, `host:port`, `[::1]` or `[::1]:port`): none for a host with a letter that no host has or a port that is not one.
fn split_place(place: &str) -> Option<(String, Option<u32>)> {
    let (host, port) = if let Some(inside) = place.strip_prefix('[') {
        let (host, rest) = inside.split_once(']')?;
        if host.is_empty() || !host.chars().all(|letter| letter.is_ascii_hexdigit() || letter == ':' || letter == '.') {
            return None;
        }
        (format!("[{host}]"), rest.strip_prefix(':'))
    } else {
        let (host, port) = match place.split_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (place, None),
        };
        if host.is_empty() || !host.chars().all(|letter| letter.is_ascii_alphanumeric() || letter == '.' || letter == '-' || letter == '_') {
            return None;
        }
        (host.to_string(), port)
    };
    let port = match port {
        None => None,
        Some(digits) => {
            if digits.is_empty() || digits.len() > 5 || !digits.chars().all(|letter| letter.is_ascii_digit()) {
                return None;
            }
            let port: u32 = digits.parse().ok()?;
            if port == 0 || port > 65535 {
                return None;
            }
            Some(port)
        }
    };
    Some((host, port))
}

/// Where a request goes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Route {
    Direct,
    Via(Proxy),
}

impl Route {
    /// The proxy of the route, where it has one.
    pub fn proxy(&self) -> Option<&Proxy> {
        match self {
            Route::Direct => None,
            Route::Via(proxy) => Some(proxy),
        }
    }
}

/// What one source of routes says for a host.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    /// The source names a proxy for it.
    Proxy(Proxy),
    /// The source names the host as one that goes straight, whatever else it says.
    Bypass,
    /// The source says nothing about it.
    Nothing,
}

/// The line of what a shell prints that carries one variable (`cursio-proxy:NAME=VALUE`): a startup file may print anything, and only these lines are read.
pub const MARK: &str = "cursio-proxy:";

/// What `https_proxy`, `all_proxy` and `no_proxy` are, as the login shell says them, for `host`: the first of `https_proxy`, `HTTPS_PROXY`, `all_proxy` and `ALL_PROXY` that holds an address
/// that is safe is the proxy, unless `no_proxy` or `NO_PROXY` lists the host (then it goes straight, and nothing after this source is asked). The text is lines of `MARK`, the name, `=` and the value.
pub fn from_shell(text: &str, host: &str) -> Found {
    let said = |name: &str| -> Option<&str> {
        text.lines().filter_map(|line| line.trim().strip_prefix(MARK)).filter_map(|rest| rest.split_once('=')).filter(|(said, _)| *said == name).map(|(_, value)| value.trim()).next_back()
    };
    let proxy = ["https_proxy", "HTTPS_PROXY", "all_proxy", "ALL_PROXY"].iter().filter_map(|name| said(name)).find_map(Proxy::parse);
    let Some(proxy) = proxy else { return Found::Nothing };
    if ["no_proxy", "NO_PROXY"].iter().filter_map(|name| said(name)).any(|list| no_proxy_has(list, host)) {
        return Found::Bypass;
    }
    Found::Proxy(proxy)
}

/// Whether a list of `no_proxy` (the names that are split by commas, or by spaces) holds `host`: `*` is every host, `example.com`, `.example.com` and `*.example.com` are that domain and every
/// host in it, and any other name is that host alone. Letters are not told apart by case, and a port after a name is not read.
pub fn no_proxy_has(list: &str, host: &str) -> bool {
    let host = host.trim().trim_end_matches('.').to_ascii_lowercase();
    list.split([',', ' ', '\t', ';']).map(str::trim).filter(|entry| !entry.is_empty()).any(|entry| entry_holds(&entry.to_ascii_lowercase(), &host))
}

fn entry_holds(entry: &str, host: &str) -> bool {
    if entry == "*" {
        return true;
    }
    // A name with a port (`example.com:443`) holds the host whatever the port; an address with colons in it (IPv6) has none to cut.
    let entry = match entry.rsplit_once(':') {
        Some((name, port)) if !name.contains(':') && !port.is_empty() && port.chars().all(|letter| letter.is_ascii_digit()) => name,
        _ => entry,
    };
    let entry = entry.trim_start_matches("*.").trim_start_matches('.').trim_end_matches('.');
    if entry.is_empty() || host.is_empty() {
        return false;
    }
    host == entry || host.strip_suffix(entry).is_some_and(|front| front.ends_with('.'))
}

/// What the system's own network settings (`scutil --proxy`) say for `host`: the HTTPS proxy where one is switched on, else the SOCKS proxy (as `socks5h://`), unless the list of exceptions holds the host.
/// A proxy that the settings name by a script (PAC) is not read.
pub fn from_system(text: &str, host: &str) -> Found {
    let mut fields: Vec<(&str, &str)> = Vec::new();
    let mut exceptions: Vec<&str> = Vec::new();
    let mut in_exceptions = false;
    for line in text.lines() {
        let line = line.trim();
        if in_exceptions {
            if line.starts_with('}') {
                in_exceptions = false;
            } else if let Some((_, entry)) = line.split_once(" : ") {
                exceptions.push(entry.trim());
            }
            continue;
        }
        let Some((key, value)) = line.split_once(" : ") else { continue };
        if key.trim() == "ExceptionsList" {
            in_exceptions = value.trim().starts_with("<array>");
            continue;
        }
        fields.push((key.trim(), value.trim()));
    }
    let field = |name: &str| fields.iter().find(|(key, _)| *key == name).map(|(_, value)| *value);
    let on = |name: &str| field(name) == Some("1");
    let proxy = |scheme: &str, host_key: &str, port_key: &str| -> Option<Proxy> {
        let (host, port) = (field(host_key)?, field(port_key)?);
        Proxy::parse(&format!("{scheme}://{host}:{port}"))
    };
    let found = if on("HTTPSEnable") { proxy("http", "HTTPSProxy", "HTTPSPort") } else { None }
        .or_else(|| if on("SOCKSEnable") { proxy("socks5h", "SOCKSProxy", "SOCKSPort") } else { None });
    let Some(found) = found else { return Found::Nothing };
    if exceptions.iter().any(|entry| entry_holds(&entry.to_ascii_lowercase(), &host.trim().trim_end_matches('.').to_ascii_lowercase())) {
        return Found::Bypass;
    }
    Found::Proxy(found)
}

/// What the three sources say, as text: the environment of the window, the login shell's answer, and `scutil --proxy`'s. A source that was not asked, or did not answer, is none.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    pub environment: String,
    pub shell: Option<String>,
    pub system: Option<String>,
}

impl Said {
    /// Reads the sources in their order and stops at the first that names a proxy (or says that no proxy is used): the shell is asked only when the environment of the window names none, and the
    /// system's settings only when neither does. `shell` and `system` are the readers of the two, so that a test gives its own words.
    pub fn read(environment: String, shell: impl FnOnce() -> Option<String>, system: impl FnOnce() -> Option<String>) -> Said {
        let mut said = Said { environment, shell: None, system: None };
        if from_shell(&said.environment, "") != Found::Nothing {
            return said;
        }
        said.shell = shell();
        if said.shell.as_deref().is_some_and(|text| from_shell(text, "") != Found::Nothing) {
            return said;
        }
        said.system = system();
        said
    }

    /// The route for `host`: the first source that says something decides it.
    pub fn route(&self, host: &str) -> Route {
        let sources = [Some(from_shell(&self.environment, host)), self.shell.as_deref().map(|text| from_shell(text, host)), self.system.as_deref().map(|text| from_system(text, host))];
        for found in sources.into_iter().flatten() {
            match found {
                Found::Proxy(proxy) => return Route::Via(proxy),
                Found::Bypass => return Route::Direct,
                Found::Nothing => {}
            }
        }
        Route::Direct
    }
}

/// The six variables of a proxy that are read, in the order that they are looked at (`no_proxy` and `NO_PROXY` after the four that name a proxy).
pub const NAMES: [&str; 6] = ["https_proxy", "HTTPS_PROXY", "all_proxy", "ALL_PROXY", "no_proxy", "NO_PROXY"];

/// The host of an address: what stands between `://` and the next `/`, `?` or `#`, after any user name, and before any port.
pub fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let place = authority.rsplit_once('@').map_or(authority, |(_, place)| place);
    place.split(':').next().unwrap_or(place)
}
