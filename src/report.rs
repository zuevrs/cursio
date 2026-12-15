//! "Report a problem": a file of what is needed to look into one, with the secrets taken out, for the person to read and to
//! send themselves if they want to. Nothing here is sent anywhere, and nothing is read from an agent's own folders or
//! transcripts: only what Cursio keeps (its config, its log), what `cursio doctor` says, and the names and states of panes.
//!
//! `redact` is what takes the secrets out of every text that goes in. It knows the shapes of the keys that the big services
//! hand out, `Bearer` tokens, passwords in URLs, and fields whose names say that what they hold is a secret.

use crate::{config, doctor, server, wire};
use std::path::{Path, PathBuf};
use std::process::Stdio;

/// What stands in the place of what was taken out.
pub(crate) const GONE: &str = "<removed>";

// ---- taking secrets out ---------------------------------------------------------------------

/// Whether a word has the shape of a key that a service hands out (`sk-ant-...`, `ghp_...`, `AKIA...`). The one list of them: the report takes
/// such a word out, and the typeahead (`typeahead::secret`) does not keep or offer a line that holds one.
pub(crate) fn is_key_shape(word: &str) -> bool {
    let alnum = |text: &str| text.chars().all(|ch| ch.is_ascii_alphanumeric());
    let urlsafe = |text: &str| text.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-');
    let urlsafe_dot = |text: &str| text.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.'));
    let after = |prefix: &str, least: usize, fits: &dyn Fn(&str) -> bool| {
        word.strip_prefix(prefix).is_some_and(|rest| rest.len() >= least && fits(rest))
    };
    after("sk-", 20, &urlsafe)
        || ["ghp_", "gho_", "ghu_", "ghs_", "ghr_"].iter().any(|prefix| after(prefix, 20, &alnum))
        || after("github_pat_", 20, &urlsafe)
        || after("glpat-", 16, &urlsafe)
        || ["xoxb-", "xoxp-", "xoxa-", "xoxr-", "xoxs-"].iter().any(|prefix| after(prefix, 10, &urlsafe))
        || (word.len() == 20
            && (word.starts_with("AKIA") || word.starts_with("ASIA"))
            && word.chars().all(|ch| ch.is_ascii_uppercase() || ch.is_ascii_digit()))
        || after("AIza", 35, &urlsafe)
        || after("ya29.", 16, &urlsafe_dot)
        || after("crsr_", 16, &urlsafe)
        || ["oat_", "oar_", "oauth_"].iter().any(|prefix| after(prefix, 16, &urlsafe))
        || after("npm_", 30, &alnum)
        || after("hf_", 30, &alnum)
        || after("xai-", 20, &urlsafe)
        || after("pplx-", 20, &urlsafe)
        || after("gsk_", 20, &alnum)
        || ["sk_live_", "sk_test_", "rk_live_", "pk_live_"].iter().any(|prefix| after(prefix, 16, &alnum))
        || after("hvs.", 20, &urlsafe_dot)
        || after("dop_v1_", 30, &alnum)
        || after("shpat_", 30, &alnum)
        || after("whsec_", 20, &urlsafe)
}

/// A JSON web token: three parts of base64, the first of which begins `eyJ`.
fn is_jwt(word: &str) -> bool {
    let parts: Vec<&str> = word.split('.').collect();
    parts.len() == 3
        && parts[0].starts_with("eyJ")
        && parts.iter().all(|part| part.len() >= 4 && part.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' || ch == '='))
}

/// Whether a value is hex, long enough that it can only be a key or a hash of one.
fn is_long_hex(value: &str) -> bool {
    value.len() >= 20 && value.chars().all(|ch| ch.is_ascii_hexdigit())
}

/// A value that is no word of any language: long, and of the letters and digits (and few others) that keys are made of.
fn is_opaque(value: &str) -> bool {
    is_long_hex(value)
        || (value.len() >= 32
            && value.chars().all(|ch| ch.is_ascii_alphanumeric() || "+/=_-".contains(ch))
            && value.chars().any(|ch| ch.is_ascii_digit())
            && value.chars().any(|ch| ch.is_ascii_alphabetic()))
}

fn is_number_or_flag(value: &str) -> bool {
    matches!(value, "true" | "false") || (!value.is_empty() && value.chars().all(|ch| ch.is_ascii_digit() || ch == '.'))
}

/// What a name says of the value that goes with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Name {
    /// Whatever it holds is a secret (`password`, `api_key`, `client_token`).
    Secret,
    /// A key, which may be a secret or a shortcut (`key = "ctrl-alt-c"` is Cursio's own): only what looks like one is taken.
    Key,
    Plain,
}

/// What the name of a pair says of its value; `sign` is the mark that stands after the name (`=`, `:`, or a blank for a flag's value). `pass` is a word of paths and of English (`--pass 2`,
/// `pass_count`, `pass: ok`) and a password only where a flag spells it (`--pass x`, `--db-pass x`) or a variable of the environment does (`PASS=x`, `DB_PASS=x`: capitals, and an `=`).
fn name_kind(name: &str, sign: char) -> Name {
    let lower = name.to_ascii_lowercase().replace(['-', '.'], "_");
    let parts: Vec<&str> = lower.split('_').filter(|part| !part.is_empty()).collect();
    // Whole parts of a name: the plural of one that is a word of a secret stands among them (`tokens`, `secrets`), as does each other word for a password (`passcode`, `sshpass`). The endings
    // below are of the singular only: `maxTokens` is a count, and its last part is read as the word that it ends in.
    const SECRET: &[&str] = &[
        "token", "secret", "password", "passwd", "pwd", "passphrase", "credential", "credentials", "apikey", "auth",
        "authorization", "bearer", "cookie", "cookies", "pat", "oauth", "jwt", "sessionkey", "authkey", "clientsecret",
        "refreshtoken", "accesstoken", "tokens", "secrets", "passwords", "passwds", "pwds", "passphrases", "apikeys", "jwts",
        "sessionkeys", "authkeys", "clientsecrets", "refreshtokens", "accesstokens", "passcode", "passcodes", "sshpass",
    ];
    // The key of a chat pane (see `chat::Token`) is a secret by the name that it has in a pane's environment, though "chat" is no
    // word of a secret: a line that shows the environment of a pane's program is not to show it.
    if lower == "cursio_chat"
        || (name.starts_with("CURSOR_") && name.len() > "CURSOR_".len())
        || parts.iter().any(|part| SECRET.contains(part))
    {
        return Name::Secret;
    }
    if parts.first() == Some(&"cursor")
        && parts.len() >= 2
        && !matches!(parts.as_slice(), ["cursor", "style" | "shape" | "blink" | "color" | "colour"])
    {
        return Name::Secret;
    }
    // The words of a name in camel case have no mark between them (`botToken` reads `bottoken` here), so the last part is also looked at for
    // the end of a name of a secret.
    let last = parts.last().copied().unwrap_or("");
    let ends_in = |word: &str| last.ends_with(word);
    if ["token", "secret", "password", "passwd", "passphrase"].into_iter().any(ends_in) || KINDS_OF_KEY.iter().any(|kind| ends_in(&format!("{kind}key"))) {
        return Name::Secret;
    }
    if last == "pass" && (name.starts_with("--") || (sign == '=' && !name.chars().any(|ch| ch.is_ascii_lowercase()))) {
        return Name::Secret;
    }
    match parts.as_slice() {
        [.., kind, "key"] if KINDS_OF_KEY.contains(kind) => Name::Secret,
        [.., "key"] => Name::Key,
        // The signature of a signed address (`X-Amz-Signature=`) lets in whoever has the address; a word of a signature that is no more than a word is no secret, so only a long opaque value is taken.
        [.., "signature"] => Name::Key,
        _ => Name::Plain,
    }
}

/// The words that make a `key` one of a secret (`api_key`, `signing_key`).
const KINDS_OF_KEY: [&str; 10] = ["api", "access", "private", "license", "encryption", "signing", "master", "session", "client", "secret"];

fn is_name_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.')
}

/// How many letters at the start of `word` are the end of an escape that `before` (the mark in front of the word) began, and so no part of the word: the `n` of a `\n` that a JSON text has, the
/// `20` of a `%20` in an address, the `0m` that ends a colour. They stick to the word after them, and a word that is a key or the name of a secret is not known by them. 0 where there is none.
fn escape_prefix(before: Option<char>, word: &str) -> usize {
    let bytes = word.as_bytes();
    match before {
        Some('\\') if matches!(bytes.first(), Some(b'n' | b't' | b'r' | b'b' | b'f')) => 1,
        Some('%') if bytes.len() >= 2 && bytes[..2].iter().all(u8::is_ascii_hexdigit) => 2,
        Some('[' | ';') => {
            let digits = bytes.iter().take_while(|byte| byte.is_ascii_digit()).count();
            if bytes.get(digits) == Some(&b'm') { digits + 1 } else { 0 }
        }
        _ => 0,
    }
}

/// The one of two readings of a name that says more of a secret.
fn stronger(first: Name, second: Name) -> Name {
    match (first, second) {
        (Name::Secret, _) | (_, Name::Secret) => Name::Secret,
        (Name::Key, _) | (_, Name::Key) => Name::Key,
        _ => Name::Plain,
    }
}

/// Where the list or object that begins at `open` (`{`, `[` or `(`) ends: after the bracket that closes it, the brackets inside it counted and a bracket in a string (to its closing
/// quote or the end of its line, a backslash taking the letter after it) not. Where none closes it the text ends it: what follows a bracket that was left open belongs to it, and
/// cannot be told from what it holds.
fn bracket_end(chars: &[char], open: usize) -> usize {
    let (mut depth, mut at) = (0usize, open);
    while at < chars.len() {
        match chars[at] {
            '{' | '[' | '(' => depth += 1,
            '}' | ']' | ')' => {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return at + 1;
                }
            }
            quote @ ('"' | '\'') => {
                at += 1;
                while at < chars.len() && chars[at] != quote && chars[at] != '\n' {
                    at += if chars[at] == '\\' { 2 } else { 1 };
                }
            }
            _ => {}
        }
        at += 1;
    }
    chars.len()
}

/// Whether the name is that of a header of a login (`Authorization`, `Proxy-Authorization`): a scheme, and then the secret.
fn is_a_login_header(name: &str) -> bool {
    name.to_ascii_lowercase().ends_with("authorization")
}

/// Whether the value of a name is the rest of its line: a header of a login, and the cookies that a request or a reply carries, which are a list of pairs that are each a secret and none
/// of which has a name that says so (`Cookie: a=1; sid=x; theme=dark`).
fn takes_the_line(name: &str, sign: char) -> bool {
    is_a_login_header(name) || (sign == ':' && ["cookie", "set-cookie"].iter().any(|header| name.eq_ignore_ascii_case(header)))
}

/// The pairs of a name and a value (`name = "value"`, `"name": "value"`, `NAME=value`, `--name value`) whose name says that the
/// value is a secret, or that are a key with a value that looks like one: the value is taken out, and its quotes stay.
fn mask_pairs(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while at < chars.len() {
        if !is_name_char(chars[at]) || (at > 0 && is_name_char(chars[at - 1])) {
            out.push(chars[at]);
            at += 1;
            continue;
        }
        let start = at;
        while at < chars.len() && is_name_char(chars[at]) {
            at += 1;
        }
        let name: String = chars[start..at].iter().collect();
        out.extend(&chars[start..at]);
        let flag = name.starts_with("--");
        // The name may be closed by a quote (JSON), and followed by spaces.
        let mut look = at;
        if look < chars.len() && (chars[look] == '"' || chars[look] == '\'') {
            look += 1;
        }
        while look < chars.len() && (chars[look] == ' ' || chars[look] == '\t') {
            look += 1;
        }
        let Some(&sign) = chars.get(look) else { continue };
        let by_space = flag && look > at && !matches!(sign, '=' | ':');
        let url_scheme = sign == ':' && chars.get(look + 1) == Some(&'/') && chars.get(look + 2) == Some(&'/');
        if !(sign == '=' || sign == ':' || by_space) || url_scheme || (sign == '=' && chars.get(look + 1) == Some(&'=')) {
            continue;
        }
        // The end of an escape right before the name sticks to it (`\nAPI_KEY`): the name is read as it is, and without those letters.
        let skip = escape_prefix(start.checked_sub(1).map(|before| chars[before]), &name);
        let kind = if skip == 0 { name_kind(&name, sign) } else { stronger(name_kind(&name, sign), name_kind(&name[skip..], sign)) };
        if kind == Name::Plain {
            continue;
        }
        // Everything up to the value is kept as it was.
        let mut value_at = if by_space { look } else { look + 1 };
        while value_at < chars.len() && (chars[value_at] == ' ' || chars[value_at] == '\t') {
            value_at += 1;
        }
        let Some(&first) = chars.get(value_at) else { continue };
        let (inner_start, inner_end, quoted) = if first == '"' || first == '\'' {
            let mut end = value_at + 1;
            while end < chars.len() && chars[end] != first && chars[end] != '\n' {
                end += if chars[end] == '\\' { 2 } else { 1 };
            }
            (value_at + 1, end.min(chars.len()), true)
        } else if kind == Name::Secret && matches!(first, '{' | '[' | '(') {
            // A list or an object is the value, up to the bracket that closes it: what is inside it is not read as fields (`"pass": "x"` says nothing by its name).
            (value_at, bracket_end(&chars, value_at), false)
        } else {
            let mut end = value_at;
            // A header of a login holds a scheme and then the secret, and a header of cookies a list of them: the line is the value (up to a quote).
            let stops: &[char] = if takes_the_line(&name, sign) { &['\n', '"', '\''] } else { &[' ', '\t', '\n', ',', '}', ']', ';', ')', '&', '"', '\''] };
            while end < chars.len() && !stops.contains(&chars[end]) {
                end += 1;
            }
            (value_at, end, false)
        };
        let value: String = chars[inner_start..inner_end].iter().collect();
        let value_trimmed = value.trim();
        let secret = !value_trimmed.is_empty()
            && value_trimmed != GONE
            && !is_number_or_flag(value_trimmed)
            && match kind {
                Name::Secret => true,
                Name::Key => is_opaque(value_trimmed),
                Name::Plain => false,
            };
        if !secret || (by_space && value_trimmed.starts_with('-')) {
            continue;
        }
        out.extend(&chars[at..inner_start]);
        if is_a_login_header(&name) && !quoted {
            // `Bearer abc`: the scheme says how it is to be read, and stays.
            match value_trimmed.split_once(' ') {
                Some((scheme, _)) => out.push_str(&format!("{scheme} {GONE}")),
                None => out.push_str(GONE),
            }
        } else {
            out.push_str(GONE);
        }
        at = inner_end;
    }
    out
}

/// Where the user, the password and the host of an address end, in the text that follows its `://`. A space, a slash and the like end them. So does a `)` or a `'`, unless an `@`
/// is still to come before the word ends: an address allows both in a password (`https://me:(x)@host`), and it is the password that is taken out.
fn authority_end(after: &str) -> usize {
    let word = after.find(|ch: char| ch.is_whitespace() || matches!(ch, '/' | '?' | '#' | '"' | '>' | ']' | '`')).unwrap_or(after.len());
    let short = after[..word].find(['\'', ')']).unwrap_or(word);
    if !after[..short].contains('@') && after[short..word].contains('@') { word } else { short }
}

/// The password (or the token) in the address of a place: `ssh://user:pass@host`, `https://ghp_...@github.com`.
fn mask_urls(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(found) = rest.find("://") {
        let (before, after) = rest.split_at(found + 3);
        out.push_str(before);
        let end = authority_end(after);
        let authority = &after[..end];
        let scheme_ok = before[..before.len() - 3].chars().next_back().is_some_and(|ch| ch.is_ascii_alphabetic());
        match authority.rfind('@').filter(|_| scheme_ok) {
            Some(at) => {
                let (user, host) = authority.split_at(at);
                match user.split_once(':') {
                    Some((name, _)) => out.push_str(&format!("{name}:{GONE}{host}")),
                    None if is_key_shape(user) || is_opaque(user) => out.push_str(&format!("{GONE}{host}")),
                    None => out.push_str(authority),
                }
            }
            None => out.push_str(authority),
        }
        rest = &after[end..];
    }
    out.push_str(rest);
    out
}

/// A `Bearer` token wherever it is written.
fn mask_bearer(text: &str) -> String {
    let lower = text.to_ascii_lowercase();
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    let mut from = 0;
    while let Some(found) = lower[from..].find("bearer ") {
        let word_start = from + found;
        let value_at = word_start + "bearer ".len();
        let before = &text[..word_start];
        // A `\n` in front of the word (a JSON text) ends a line: the word after it stands alone.
        let before_ok = before.chars().next_back().is_none_or(|ch| !ch.is_ascii_alphanumeric()) || ["\\n", "\\t", "\\r"].iter().any(|escape| before.ends_with(escape));
        let len = text[value_at..]
            .find(|ch: char| !(ch.is_ascii_alphanumeric() || "._~+/=-".contains(ch)))
            .unwrap_or(text.len() - value_at);
        from = value_at;
        if before_ok && len >= 8 && &text[value_at..value_at + len] != GONE {
            out.push_str(&text[done..value_at]);
            out.push_str(GONE);
            done = value_at + len;
            from = done;
        }
    }
    out.push_str(&text[done..]);
    out
}

/// Keys of the known shapes and web tokens, wherever they stand.
fn mask_shapes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut word = String::new();
    let flush = |word: &mut String, before: Option<char>, out: &mut String| {
        if word.is_empty() {
            return;
        }
        // A full stop that ends a sentence is not part of a key.
        let trimmed = word.trim_end_matches(['.', '-', '_']);
        let tail = &word[trimmed.len()..];
        let skip = escape_prefix(before, trimmed);
        if is_key_shape(trimmed) || is_jwt(trimmed) {
            out.push_str(GONE);
            out.push_str(tail);
        } else if skip > 0 && (is_key_shape(&trimmed[skip..]) || is_jwt(&trimmed[skip..])) {
            // The end of an escape (the `n` of a `\n`) sticks to the key after it: it stays, and the key goes.
            out.push_str(&trimmed[..skip]);
            out.push_str(GONE);
            out.push_str(tail);
        } else if trimmed.contains('.') && trimmed.split('.').any(is_key_shape) {
            // A key that has a name or a full stop stuck to it.
            let kept: Vec<&str> = trimmed.split('.').map(|part| if is_key_shape(part) { GONE } else { part }).collect();
            out.push_str(&kept.join("."));
            out.push_str(tail);
        } else {
            out.push_str(word);
        }
        word.clear();
    };
    // The mark in front of the word that is being read, and the one that came last.
    let (mut before, mut last) = (None, None);
    for ch in text.chars() {
        if ch.is_ascii_alphanumeric() || matches!(ch, '_' | '-' | '.') {
            if word.is_empty() {
                before = last;
            }
            word.push(ch);
        } else {
            flush(&mut word, before, &mut out);
            out.push(ch);
        }
        last = Some(ch);
    }
    flush(&mut word, before, &mut out);
    out
}

/// A private key in the file format of OpenSSH and TLS, whole.
fn mask_private_keys(text: &str) -> String {
    const BEGIN: &str = "-----BEGIN ";
    const END: &str = "-----END ";
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(begin) = rest.find(BEGIN) {
        let after = &rest[begin + BEGIN.len()..];
        let private = after.find("-----").is_some_and(|end| after[..end].contains("PRIVATE KEY"));
        if !private {
            out.push_str(&rest[..begin + BEGIN.len()]);
            rest = after;
            continue;
        }
        out.push_str(&rest[..begin]);
        out.push_str("<removed: private key>");
        // The key ends where its END line does; one that is cut off takes the rest.
        rest = match after.find(END) {
            Some(end) => {
                let tail = &after[end + END.len()..];
                tail.find("-----").map_or("", |close| &tail[close + 5..])
            }
            None => "",
        };
    }
    out.push_str(rest);
    out
}

/// The text with the secrets in it taken out.
pub fn redact(text: &str) -> String {
    mask_shapes(&mask_pairs(&mask_urls(&mask_bearer(&mask_private_keys(text)))))
}

/// What a person may paste into a message to somebody else from `text`: the secrets taken out (`redact`) and the folder of their home written `~` (`hide_home`), as every file of a
/// report is made. The home goes after the secrets: a key that stands in a path is a key first. Every button that copies what a failure said has this as its last step.
pub fn shareable(text: &str) -> String {
    let home = crate::procinfo::home().unwrap_or_else(crate::os_paths::home_dir);
    hide_home(&redact(text), &home.to_string_lossy())
}

/// The text with the folder of the person's home taken out of every path that begins with it: `~` stands in its place. The name that a
/// person logs in with is in the name of that folder, and a report is sent to somebody else. A folder whose name only begins with the same
/// letters (`/Users/zedd` beside `/Users/zed`) is another's and stays. No home, or a home that is the root, changes nothing.
///
/// On Windows the folder is taken out as the files of a person spell it, and not only as the system does (`C:\Users\Иван`): a TOML file and a log that prints a path with
/// `{:?}` write each backslash twice, what git and node say has slashes, a path is the same path in capitals, and `canonicalize` puts `\\?\` in front of it.
pub(crate) fn hide_home(text: &str, home: &str) -> String {
    let home = home.trim_end_matches(crate::os_paths::separators());
    if home.len() < 2 || !crate::os_paths::is_rooted(home) {
        return text.to_string();
    }
    // Each spelling with the form of `\\?\` that goes with it. The home of a share (`\\server\share\Иван`) is made whole as `\\?\UNC\server\share\Иван`, where the two backslashes
    // are no part of it: what follows `UNC\` is the home.
    let verbatim = r"\\?\";
    let mut spellings = vec![(home.to_string(), verbatim.to_string())];
    if cfg!(windows) && let Some(share) = home.strip_prefix(r"\\").filter(|share| !share.starts_with(['?', '.'])) {
        spellings.push((share.to_string(), r"\\?\UNC\".to_string()));
    }
    if cfg!(windows) && home.contains('\\') {
        let plain = spellings.clone();
        for backslash in ["\\\\", "/"] {
            for (home, verbatim) in &plain {
                spellings.push((home.replace('\\', backslash), verbatim.replace('\\', backslash)));
            }
        }
    }
    spellings.iter().fold(text.to_string(), |text, (home, verbatim)| hide_spelled(&text, home, verbatim))
}

/// `hide_home` for the folder as it is spelled by `home`, and `verbatim` in front of it where the system has put it.
fn hide_spelled(text: &str, home: &str, verbatim: &str) -> String {
    let begins = |before: Option<char>| {
        before.is_none_or(|ch| !(ch.is_alphanumeric() || matches!(ch, '_' | '-' | '.') || crate::os_paths::separators().contains(&ch)))
    };
    let ends = |tail: &str| {
        let mut chars = tail.chars();
        match chars.next() {
            None => true,
            Some(ch) if crate::os_paths::separators().contains(&ch) => true,
            // The full stop that ends a sentence, and not the dot of another name.
            Some('.') => chars.next().is_none_or(char::is_whitespace),
            Some(ch) => !(ch.is_alphanumeric() || matches!(ch, '_' | '-')),
        }
    };
    let mut out = String::with_capacity(text.len());
    let mut done = 0;
    let mut from = 0;
    while let Some((at, after)) = find_home(text, from, home) {
        // The `\\?\` of a path that the system made whole is no part of any name, and goes with the folder.
        let start = if cfg!(windows) && text[done..at].ends_with(verbatim) { at - verbatim.len() } else { at };
        // A file address spells the folder after its slashes (`file:///Users/anna/x`, and `file:///C:/Users/anna/x` with one more in front of the drive).
        let before = &text[..start];
        if (begins(before.chars().next_back()) || before.ends_with("file://") || before.ends_with("file:///")) && ends(&text[after..]) {
            out.push_str(&text[done..start]);
            out.push('~');
            done = after;
        }
        from = after;
    }
    out.push_str(&text[done..]);
    out
}

/// Where the folder is in `text` from `from` on, as the byte where it begins and the byte where it ends: letter for letter, and on Windows, where a path is the same path in capitals,
/// with no regard to the case of a letter.
fn find_home(text: &str, from: usize, home: &str) -> Option<(usize, usize)> {
    if !cfg!(windows) {
        return text[from..].find(home).map(|found| (from + found, from + found + home.len()));
    }
    text[from..].char_indices().find_map(|(at, _)| {
        let rest = &text[from + at..];
        let mut seen = rest.char_indices();
        for wanted in home.chars() {
            let (_, ch) = seen.next()?;
            if ch != wanted && !ch.to_lowercase().eq(wanted.to_lowercase()) {
                return None;
            }
        }
        Some((from + at, from + at + seen.next().map_or(rest.len(), |(end, _)| end)))
    })
}

// ---- what goes in ----------------------------------------------------------------------------

/// What is gathered, before it is written: a name and the text of each file.
pub struct Parts {
    pub files: Vec<(String, String)>,
}

/// The report that was made: where it is, and what is in it.
#[derive(Debug, PartialEq, Eq)]
pub struct Report {
    pub path: PathBuf,
    /// The names of the files in it, as they are inside.
    pub files: Vec<String>,
    /// Whether it is one zip file (and not a folder, which is what there is when `zip` is not on this Mac).
    pub zipped: bool,
}

const README: &str = "This is a report from Cursio, made by `cursio report` (or Report a Problem, in the palette).
Nothing was sent anywhere: it is a file on this computer, and it goes where you send it.

In it:
  about.txt    the version and build of Cursio, and the system
  config.toml  your config, with keys, tokens, passwords and addresses with passwords taken out
  doctor.txt   what `cursio doctor` says is set up and what is not
  panes.txt    the panes of the session server: their numbers, names, programs and states
  logs/        the end of Cursio's own logs

Not in it: anything from the folders or transcripts of your agents, what the panes show,
or your environment. Taking secrets out works by shape and by name, and cannot be perfect:
read it before you send it.
";

/// A stamp for a file name, in UTC, from seconds since 1970: `20261013T014500Z`.
pub fn stamp(unix: u64) -> String {
    let (days, secs) = ((unix / 86_400) as i64, unix % 86_400);
    let (year, month, day) = crate::zone::civil_from_days(days);
    format!("{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z", secs / 3600, secs % 3600 / 60, secs % 60)
}

/// The last `most` bytes of a file, from the start of a line, as text.
fn tail_of(path: &Path, most: u64) -> Option<String> {
    let mut file = std::fs::File::open(path).ok()?;
    let len = file.metadata().ok()?.len();
    tail_from(&mut file, len, most)
}

/// `tail_of` for a file that was `len` bytes long when it was looked at: no more than `most` bytes are read, however much a log that is written to as it is read has grown since.
fn tail_from<F: std::io::Read + std::io::Seek>(file: &mut F, len: u64, most: u64) -> Option<String> {
    use std::io::{Read as _, SeekFrom};
    let skip = len.saturating_sub(most);
    file.seek(SeekFrom::Start(skip)).ok()?;
    let mut bytes = Vec::new();
    file.by_ref().take(most).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    // What is cut at the front is a part of a line: it goes.
    Some(if skip > 0 { text.split_once('\n').map_or(String::new(), |(_, rest)| rest.to_string()) } else { text })
}

/// The most of each log that is kept.
const LOG_BYTES: u64 = 64 * 1024;

/// What a command prints, trimmed; empty where it cannot be run.
fn say(program: &str, args: &[&str]) -> String {
    crate::os_exec::command(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .map(|done| String::from_utf8_lossy(&done.stdout).trim().to_string())
        .unwrap_or_default()
}

/// Redacted account profile counts and provider quota health (`ok`, `warning`, `exhausted`) across supported agents.
/// Never includes profile names, paths, emails, environment variables, tokens, or keys.
pub fn accounts_summary_in(base: &Path, now: i64) -> String {
    let mut total_profiles = 0usize;
    let mut total_ok = 0usize;
    let mut total_warning = 0usize;
    let mut total_exhausted = 0usize;
    let mut providers = Vec::with_capacity(crate::accounts::PRODUCTS.len());

    for &product in &crate::accounts::PRODUCTS {
        let slug = crate::accounts::product_slug(product);
        let profiles = crate::accounts::list_in(base, Some(product), now);
        let count = profiles.len();
        let mut ok = 0usize;
        let mut warning = 0usize;
        let mut exhausted = 0usize;
        let mut active = false;
        for info in &profiles {
            if info.active {
                active = true;
            }
            match info.status.effective(now) {
                crate::accounts::QuotaStatus::Ok => ok += 1,
                crate::accounts::QuotaStatus::Warning => warning += 1,
                crate::accounts::QuotaStatus::Exhausted { .. } => exhausted += 1,
            }
        }
        total_profiles += count;
        total_ok += ok;
        total_warning += warning;
        total_exhausted += exhausted;
        providers.push(format!(
            "{slug}:{count}(ok={ok},warning={warning},exhausted={exhausted},active={})",
            if active { "yes" } else { "no" }
        ));
    }

    format!(
        "accounts total={total_profiles} ok={total_ok} warning={total_warning} exhausted={total_exhausted} providers=[{}]\n",
        providers.join(" ")
    )
}

/// Active memory usage and configured safety limits for OMP RPC, TSP cards, terminal image store, and frame/render budgets.
pub fn runtime_budgets(
    images: Option<&crate::term_images::ImageStore>,
    cards: Option<&crate::tsp_cards::Session>,
    omp: Option<&crate::acp::omp_rpc::OmpRpcBridge>,
) -> String {
    let (img_len, img_bytes, img_placements) = images
        .map_or((0, 0, 0), |s| (s.len(), s.total_bytes(), s.placement_count()));
    let (tsp_nodes, tsp_bytes) = cards.map_or((0, 0), |c| (c.node_count(), c.memory_bytes()));
    let (omp_cmds, omp_elicit) = omp.map_or((0, 0), |b| (b.pending_command_count(), b.pending_elicit_count()));
    let moves = if !crate::flavour::has_window() {
        "headless"
    } else if crate::motion_flags::moves() {
        "on"
    } else {
        "off"
    };
    format!(
        "term_images images={img_len}/{} bytes={img_bytes}/{} placements={img_placements}/{} max_dim={}\n\
         tsp cards_nodes={tsp_nodes}/{} cards_bytes={tsp_bytes} max_node_text={} string_limit={}\n\
         omp_rpc pending_commands={omp_cmds}/{} pending_elicit={omp_elicit}/{} max_line_bytes={}\n\
         render_budget moves={moves} target_fps=60 frame_budget_us=16667 idle_wake_hz=0\n",
        crate::term_images::MAX_IMAGES,
        crate::term_images::MAX_BYTES,
        crate::term_images::MAX_PLACEMENTS,
        crate::term_images::MAX_IMAGE_DIM,
        crate::tsp_cards::MAX_SESSION_NODES,
        crate::tsp_cards::MAX_NODE_TEXT,
        crate::tsp::STRING_LIMIT,
        crate::acp::omp_rpc::MAX_PENDING_RPC,
        crate::acp::omp_rpc::MAX_PENDING_RPC,
        crate::acp::omp_rpc::MAX_RPC_LINE_BYTES,
    )
}

/// Combined redacted Round 8 subsystem diagnostics for `about.txt` and problem report bundles.
pub fn subsystems_in(
    accounts_base: &Path,
    unix: u64,
    images: Option<&crate::term_images::ImageStore>,
    cards: Option<&crate::tsp_cards::Session>,
    omp: Option<&crate::acp::omp_rpc::OmpRpcBridge>,
) -> String {
    let mut out = accounts_summary_in(accounts_base, unix as i64);
    out.push_str(&runtime_budgets(images, cards, omp));
    out
}

/// What this computer says it is, for the line `system` of the about file: the Mac's version and its kernel; on Windows the version that `ver` prints and the kind of CPU. It is the line
/// that a report is first read for, and it was left empty on Windows (neither `/usr/bin/sw_vers` nor `uname` is there).
pub(crate) fn system_line() -> String {
    #[cfg(windows)]
    {
        windows_system(&say(&crate::os_shell::cmd_program().to_string_lossy(), &["/d", "/c", "ver"]), std::env::consts::ARCH)
    }
    #[cfg(not(windows))]
    {
        let version = say("/usr/bin/sw_vers", &["-productVersion"]);
        let kernel = say(&crate::agents::on_path("uname").to_string_lossy(), &["-srm"]);
        if version.is_empty() { kernel } else { format!("macOS {version} ({kernel})") }
    }
}

/// The system line of a Windows, from what `ver` printed (`Microsoft Windows [Version 10.0.26200.6584]`) and the CPU (`x86_64`): `Windows 11 (10.0.26200.6584 x86_64)`. The word before the
/// number is in the language of the system (`[Версия 10.0.22631.4602]`), so the number is what is looked for and the word is not read; 22000 is the first build of Windows 11, which says 10.0
/// as Windows 10 does. A system that says no number is still named, with what is known of it.
#[cfg(any(windows, test))]
fn windows_system(ver: &str, arch: &str) -> String {
    let number = ver
        .split(|letter: char| !(letter.is_ascii_digit() || letter == '.'))
        .map(|word| word.trim_matches('.'))
        .find(|word| word.split('.').count() >= 3 && word.split('.').all(|part| !part.is_empty() && part.bytes().all(|digit| digit.is_ascii_digit())));
    let Some(number) = number else { return format!("Windows (the version was not told; {arch})") };
    let build = number.split('.').nth(2).and_then(|part| part.parse::<u32>().ok()).unwrap_or(0);
    format!("{} ({number} {arch})", if build >= 22000 { "Windows 11" } else { "Windows" })
}

fn about(unix: u64) -> String {
    let system = system_line();
    format!(
        "cursio {}\nbuild {}\nsystem {system}\nwindow {}\nmade {} (UTC)\n{}",
        env!("CARGO_PKG_VERSION"),
        crate::build_stamp::build(),
        if crate::flavour::has_window() { "yes" } else { "no (the session server only)" },
        stamp(unix),
        subsystems_in(&crate::accounts::accounts_dir(), unix, None, None, None),
    )
}

/// The panes of the session server: number, name, program, size, whether it ended, and the state an agent in it said it was
/// in. What an agent said (the message) and what the pane shows are not here.
fn panes() -> String {
    match server::ask(wire::Request::List) {
        Ok(Some(wire::Reply::Panes(panes))) if !panes.is_empty() => {
            let mut text = String::from("number\tname\tprogram\tsize\tended\tstate\n");
            for pane in panes {
                text.push_str(&format!(
                    "{}\t{}\t{}\t{}x{}\t{}\t{}\n",
                    pane.id,
                    pane.name.as_deref().unwrap_or("-"),
                    pane.process,
                    pane.cols,
                    pane.rows,
                    pane.exited.map_or("no".to_string(), |code| format!("exit {code}")),
                    pane.status.as_ref().map_or("-", |status| status.state.word()),
                ));
            }
            text
        }
        Ok(Some(wire::Reply::Panes(_))) => "the session server has no panes\n".to_string(),
        Ok(_) => "the session server did not say\n".to_string(),
        Err(error) => format!("{}\n", crate::control::server_words(&error)),
    }
}

/// The most log files that a report holds: the log of the server and the ones that were written last.
const LOGS_MOST: usize = 20;

/// The logs that Cursio keeps in its own folder, each as its end: a name and a text.
fn logs() -> Vec<(String, String)> {
    logs_in(&config::logs_dir(), &config::log_path())
}

/// The logs of `folder`: `main` and the others of the folder, the `LOGS_MOST` that were written last at the most (a program that leaves a log for each run fills a folder with them).
fn logs_in(folder: &Path, main: &Path) -> Vec<(String, String)> {
    let mut found: Vec<PathBuf> = vec![main.to_path_buf()];
    if let Ok(entries) = std::fs::read_dir(folder) {
        let mut others: Vec<(std::time::SystemTime, PathBuf)> = entries
            .filter_map(|entry| entry.ok())
            .filter(|entry| entry.path().extension().is_some_and(|extension| extension == "log") && entry.path() != main)
            .map(|entry| (entry.metadata().and_then(|meta| meta.modified()).unwrap_or(std::time::UNIX_EPOCH), entry.path()))
            .collect();
        // The ones written last stay, and they are in the order of their names as they were.
        others.sort_by(|one, other| other.cmp(one));
        others.truncate(LOGS_MOST - 1);
        let mut kept: Vec<PathBuf> = others.into_iter().map(|(_, path)| path).collect();
        kept.sort();
        found.extend(kept);
    }
    found
        .into_iter()
        .filter_map(|path| {
            let name = path.file_name()?.to_string_lossy().into_owned();
            Some((format!("logs/{name}"), tail_of(&path, LOG_BYTES)?))
        })
        .collect()
}

/// What is looked into, gathered from this computer. Slow: `cursio doctor` starts the person's shell to find their agents.
pub fn gather(unix: u64) -> Parts {
    let config = config::config_path();
    let config_text = match std::fs::read_to_string(&config) {
        Ok(text) => text,
        Err(_) => format!("# no settings file at {}: the defaults are used\n", config.display()),
    };
    let mut files = vec![
        ("README.txt".to_string(), README.to_string()),
        ("about.txt".to_string(), about(unix)),
        ("config.toml".to_string(), config_text),
        ("doctor.txt".to_string(), doctor::render(&doctor::lines(&doctor::gather(false))).0),
        ("panes.txt".to_string(), panes()),
    ];
    files.extend(logs());
    Parts { files }
}

/// A folder, and the ones above it that are not there, that only the person can look in. What a report holds is redacted, and
/// a redaction is a list of what is known to be a secret: the report is the person's to send, and not for the others of the
/// computer to read where it was made.
fn private_dir(dir: &Path) -> std::io::Result<()> {
    use crate::os_fs::DirBuilderExt as _;
    let mode = 0o700;
    std::fs::DirBuilder::new().recursive(true).mode(mode).create(dir)
}

/// A file that only the person can read, from the first byte, and that is whole or not at all: it is made beside the place and takes it by a rename (`atomic_file`), so a write that
/// stops half way leaves no half of a file where a report's file is to be.
fn write_private(path: &Path, text: &str) -> std::io::Result<()> {
    crate::atomic_file::write(path, text.as_bytes(), crate::atomic_file::PRIVATE)
}

/// Makes `archive`, a zip of the folder `stem` in `out`: with the `zip` that a Mac and a Linux have and, where there is none,
/// with the `tar` that comes with Windows (it writes a zip for a name that ends in `.zip`). True when the archive is there.
fn make_zip(out: &Path, stem: &str, archive: &Path) -> bool {
    // A zip of this name that a report of the same second left is taken away first: `zip` adds to the one that is there, so what that report had and this one has not stays in it,
    // and a `zip` that fails would be taken for one that worked, since an archive is there.
    let _ = std::fs::remove_file(archive);
    let run = |mut command: std::process::Command| {
        command.current_dir(out).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        command.status().is_ok_and(|status| status.success() && archive.exists())
    };
    let mut zip = crate::os_exec::command(crate::agents::on_path("zip"));
    zip.args(["-q", "-r", "-X"]).arg(archive).arg(stem);
    if run(zip) {
        return true;
    }
    #[cfg(windows)]
    if let Some(program) = windows_tar() {
        let _ = std::fs::remove_file(archive);
        let mut tar = crate::os_exec::command(program);
        tar.args(["-a", "-c", "-f"]).arg(archive).arg(stem);
        return run(tar);
    }
    false
}

/// The `tar` that Windows brings (`System32\tar.exe`), by its whole path: the first `tar` of the PATH may be the GNU one of a
/// Git for Windows, and that one writes no zip for a name that ends in `.zip`.
#[cfg(windows)]
fn windows_tar() -> Option<PathBuf> {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).filter(|root| root.is_absolute())?;
    Some(root.join("System32").join("tar.exe")).filter(|tar| tar.is_file())
}

/// Writes the parts, redacted, as a folder in `out` and makes a zip of it when it can; the folder goes when the zip is
/// there. The report is where it says.
pub fn write(out: &Path, stem: &str, parts: &Parts, use_zip: bool) -> Result<Report, String> {
    let folder = out.join(stem);
    let _ = std::fs::remove_dir_all(&folder);
    let home = crate::os_paths::home_dir().to_string_lossy().into_owned();
    let mut names = Vec::new();
    for (name, text) in &parts.files {
        let path = folder.join(name);
        if let Some(dir) = path.parent() {
            private_dir(dir).map_err(|error| format!("{}: {}", dir.display(), crate::io_words::why(&crate::atomic_file::folder_cause(dir, error))))?;
        }
        // The home folder goes after the secrets: a key that stands in a path is a key first.
        let clean = hide_home(&redact(text), &home);
        write_private(&path, &clean).map_err(|error| format!("{}: {}", path.display(), crate::io_words::why(&error)))?;
        names.push(name.clone());
    }
    let archive = out.join(format!("{stem}.zip"));
    let zipped = use_zip && make_zip(out, stem, &archive);
    if zipped {
        let _ = std::fs::remove_dir_all(&folder);
        let _ = crate::os_fs::set_private(&archive, crate::os_fs::Private::File);
        Ok(Report { path: archive, files: names, zipped: true })
    } else {
        let _ = std::fs::remove_file(&archive);
        Ok(Report { path: folder, files: names, zipped: false })
    }
}

/// The most that Cursio's own folder of reports weighs. A report is a few hundred kilobytes and a person makes a few in a week, so this holds hundreds of
/// them, more than anybody looks back at, and the folder does not grow for as long as the program is used. A person may want an old report to send again, so
/// it is the weight that sets the end and not the age: the report that was made longest ago goes first (`kept_pictures::held_to`).
const MOST_REPORT_BYTES: u64 = 200 << 20;

/// The report of this computer now, in `out` (the folder `reports` of Cursio's own, when none is said).
pub fn make(out: Option<&Path>) -> Result<Report, String> {
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |since| since.as_secs());
    let own = out.is_none();
    let out = out.map(Path::to_path_buf).unwrap_or_else(|| config::data_dir().join("reports"));
    // The folder that Cursio keeps its reports in is private; one that the person names is theirs, as it is.
    let made = if own { private_dir(&out) } else { std::fs::create_dir_all(&out) };
    made.map_err(|error| format!("{}: {}", out.display(), crate::io_words::why(&crate::atomic_file::folder_cause(&out, error))))?;
    make_in(&out, own, unix, &gather(unix))
}

/// The report of `parts` made at `unix`, written in `out`; `own` says that `out` is Cursio's own folder of reports, which is then held to
/// `MOST_REPORT_BYTES` with the report just made the one that stays. A folder that the person named is theirs, and what is in it is theirs too: it is not
/// held to anything.
fn make_in(out: &Path, own: bool, unix: u64, parts: &Parts) -> Result<Report, String> {
    let report = write(out, &format!("cursio-report-{}", stamp(unix)), parts, true)?;
    if own {
        crate::kept_pictures::held_to(&report.path, out, MOST_REPORT_BYTES);
    }
    Ok(report)
}

/// One line for the person, of what is in the report and what was done with it.
pub fn explain(report: &Report) -> String {
    format!(
        "Report saved as {}: the version, your config without its secrets, what doctor says, the end of the logs and the \
         names and states of panes. Nothing was sent: it is yours to send.",
        report.path.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned())
    )
}

pub const USAGE: &str = "usage: cursio report [--out DIR]
       writes a file of what is needed to look into a problem: the version and build,
       your config with keys, tokens and passwords taken out, what `cursio doctor` says,
       the end of the logs, and the names and states of the panes (nothing from your
       agents' folders, and not what a pane shows). It is a zip in Cursio's `reports`
       folder (or in DIR), or a folder when `zip` is missing. Nothing is sent anywhere
";

/// The files of a folder, as names inside it, in order.
fn names_in(folder: &Path) -> Vec<String> {
    fn walk(base: &Path, dir: &Path, into: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path = entry.path();
            // A link is a name in the folder and what it leads to is not in it (and may lead round to the folder it stands in): only a folder of its own is gone into.
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                walk(base, &path, into);
            } else if let Ok(name) = path.strip_prefix(base) {
                into.push(name.display().to_string());
            }
        }
    }
    let mut names = Vec::new();
    walk(folder, folder, &mut names);
    names.sort();
    names
}

/// `cursio report`.
pub fn command(args: &[String]) -> i32 {
    let mut out: Option<PathBuf> = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                return 0;
            }
            "--out" => match rest.next() {
                Some(dir) => out = Some(PathBuf::from(dir)),
                None => {
                    eprintln!("cursio: report: --out needs a folder\n{USAGE}");
                    return 2;
                }
            },
            other => {
                eprintln!("cursio: report: {other}?\n{USAGE}");
                return 2;
            }
        }
    }
    match make(out.as_deref()) {
        Ok(report) => {
            println!("cursio: report written to {}", report.path.display());
            println!("in it:");
            let shown = if report.zipped { report.files.clone() } else { names_in(&report.path) };
            for name in shown {
                println!("  {name}");
            }
            println!("Secrets were taken out as far as they can be recognised: read it before you send it. Nothing was sent.");
            0
        }
        Err(error) => {
            eprintln!("cursio: report: {error}");
            1
        }
    }
}

#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod home_tests;
#[cfg(all(test, windows))]
mod share_home_tests;
#[cfg(test)]
mod masked_values_tests;
#[cfg(test)]
mod files_tests;
#[cfg(test)]
mod system_tests;
#[cfg(test)]
mod address_tests;
#[cfg(test)]
mod camel_tests;
#[cfg(test)]
mod escape_tests;
#[cfg(test)]
mod plural_names_tests;
#[cfg(test)]
mod hostile_lines_tests;
#[cfg(test)]
mod file_address_tests;
#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-report-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    // None of these is a real key: each is the shape of one, with letters that mean nothing.
    const ANTHROPIC: &str = "sk-ant-api03-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA_bbbbbbbbbbbbbbbbbbbb";
    const OPENAI: &str = "sk-proj-1234567890abcdefghijklmnopqrstuvwx";
    const GITHUB: &str = "ghp_0123456789abcdefghijklmnopqrstuvwxyz";
    const AWS: &str = "AKIAABCDEFGHIJKLMNOP";
    const GOOGLE: &str = "AIzaSyA-123456789abcdefghijklmnopqrstuvw";
    const HEX: &str = "9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08";

    #[test]
    fn the_keys_of_the_known_shapes_are_taken_out_wherever_they_stand() {
        for key in [ANTHROPIC, OPENAI, GITHUB, AWS, GOOGLE, "github_pat_11ABCDEFG0abcdefghijklmnop_qrstuvwxyz", "glpat-abcdefghij0123456789",
            "xoxb-1234567890-abcdefghij", "npm_0123456789abcdefghijklmnopqrstuvwxyz", "hf_abcdefghijklmnopqrstuvwxyzABCDEFGH", "xai-abcdefghijklmnopqrstuvwx",
            "eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiIxMjM0NTY3ODkwIn0.dBjftJeZ4CVPmB92K27uhbUJU1p1r_wW1gFWFOEjXk"] {
            let said = format!("the key is {key} and that is that");
            let clean = redact(&said);
            assert_eq!(clean, format!("the key is {GONE} and that is that"), "{key}");
            // Said at the end of a sentence, in quotes, after an equals sign, or in a path.
            assert!(!redact(&format!("it was {key}.")).contains(key));
            assert!(!redact(&format!("\"{key}\"")).contains(key));
            assert!(!redact(&format!("x/{key}/y")).contains(key));
        }
    }

    #[test]
    fn what_only_looks_a_little_like_a_key_stays() {
        for text in ["sk-learn is a package", "the task-runner and the risk-assessment", "ghp_short", "AKIA is a prefix", "see hf_ and npm_ for more",
            "a-very-long-hyphenated-word-that-is-just-prose-and-nothing-else", "version 1.2.3 of 2026-10-13", "/Users/me/projects/cursio/src/report.rs",
            "AKIAabcdefghijklmnop", "eyJ.not.a.token"] {
            assert_eq!(redact(text), text, "{text}");
        }
    }

    #[test]
    fn a_bearer_token_and_an_authorization_header_are_taken_out_and_their_scheme_stays() {
        assert_eq!(redact("curl -H 'Authorization: Bearer abcdef0123456789'"), "curl -H 'Authorization: Bearer <removed>'");
        assert_eq!(redact("Authorization: Basic dXNlcjpwYXNz"), "Authorization: Basic <removed>");
        assert_eq!(redact("got bearer abcdef0123456789xyz back"), "got bearer <removed> back");
        assert_eq!(redact("authorization: token abc123"), "authorization: token <removed>");
        // A word that follows "bearer" and is short is a word.
        assert_eq!(redact("the bearer of bad news"), "the bearer of bad news");
    }

    #[test]
    fn a_password_in_an_address_is_taken_out_and_the_user_stays() {
        assert_eq!(redact("ssh://me:hunter2@devbox/work"), "ssh://me:<removed>@devbox/work");
        assert_eq!(redact("remote https://me:p%40ss@git.example.com/a/b.git ok"), "remote https://me:<removed>@git.example.com/a/b.git ok");
        assert_eq!(redact(&format!("https://{GITHUB}@github.com/a/b.git")), "https://<removed>@github.com/a/b.git");
        assert_eq!(redact("origin  ssh://git@github.com/a/b (fetch)"), "origin  ssh://git@github.com/a/b (fetch)");
        assert_eq!(redact("http://localhost:8080/path?x=1"), "http://localhost:8080/path?x=1");
        assert_eq!(redact("host = \"ssh://me:secret@devbox\""), "host = \"ssh://me:<removed>@devbox\"");
    }

    #[test]
    fn a_field_whose_name_says_it_is_a_secret_loses_its_value_and_keeps_its_quotes() {
        assert_eq!(redact("api_key = \"abc123\""), "api_key = \"<removed>\"");
        assert_eq!(redact("token = 'x y z'"), "token = '<removed>'");
        assert_eq!(redact("password: hunter2"), "password: <removed>");
        assert_eq!(redact("{\"client_secret\": \"s3cr3t\", \"name\": \"ok\"}"), "{\"client_secret\": \"<removed>\", \"name\": \"ok\"}");
        assert_eq!(redact("OPENAI_API_KEY=sk"), "OPENAI_API_KEY=<removed>");
        assert_eq!(redact("env = { ANTHROPIC_API_KEY = \"x\", MODEL = \"opus\" }"), "env = { ANTHROPIC_API_KEY = \"<removed>\", MODEL = \"opus\" }");
        assert_eq!(redact("run --api-key abc123 --model opus"), "run --api-key <removed> --model opus");
        assert_eq!(redact("run --token=abc123 --model opus"), "run --token=<removed> --model opus");
        assert_eq!(redact("GET /x?user=me&token=abc&page=2"), "GET /x?user=me&token=<removed>&page=2");
        // The key of a chat pane, by its name in the environment of the pane; the other settings of chats are not secrets.
        assert_eq!(redact("CURSIO_CHAT=00112233445566778899aabbccddeeff"), "CURSIO_CHAT=<removed>");
        assert_eq!(redact("env CURSIO_PANE=3 CURSIO_CHAT=00112233445566778899aabbccddeeff cursio acp"), "env CURSIO_PANE=3 CURSIO_CHAT=<removed> cursio acp");
        assert_eq!(redact("chat_tools = \"none\""), "chat_tools = \"none\"");
        // What is not a secret stays: counts, flags, empty fields, shortcuts, other words that hold "auth".
        for text in ["max_tokens = 4096", "token_budget = 12.5", "password = \"\"", "use_token = true", "author = \"Someone\"", "key = \"ctrl-alt-c\"",
            "hotkey = \"cmd-shift-space\"", "tokenizer = \"bpe\"", "checksum = \"9f86d081884c7d659a2feaa0c55ad015a3bf4f1b2b0b822cd15d6c15b0f00a08\""] {
            assert_eq!(redact(text), text, "{text}");
        }
    }

    #[test]
    fn a_key_with_a_long_opaque_value_is_taken_out_and_a_shortcut_is_not() {
        assert_eq!(redact(&format!("key = \"{HEX}\"")), "key = \"<removed>\"");
        assert_eq!(redact(&format!("access_key: {HEX}")), "access_key: <removed>");
        assert_eq!(redact("signing_key = \"short\""), "signing_key = \"<removed>\"");
        assert_eq!(redact("[rail]\nkey = \"ctrl-alt-i\"\n"), "[rail]\nkey = \"ctrl-alt-i\"\n");
        assert_eq!(redact("some_key = \"a normal sentence about the thing\""), "some_key = \"a normal sentence about the thing\"");
    }

    #[test]
    fn a_private_key_is_taken_out_whole() {
        let text = "before\n-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjEAAAAA\nAAAA\n-----END OPENSSH PRIVATE KEY-----\nafter\n";
        assert_eq!(redact(text), "before\n<removed: private key>\nafter\n");
        let public = "-----BEGIN PUBLIC KEY-----\nMFkw\n-----END PUBLIC KEY-----\n";
        assert_eq!(redact(public), public);
    }

    #[test]
    fn taking_them_out_twice_is_taking_them_out_once() {
        let text = format!("api_key = \"{ANTHROPIC}\"\nssh://me:pw@h\nAuthorization: Bearer abcdef0123456789\nkey {GITHUB} {HEX}\n[a]\nmax_tokens = 3\n");
        let once = redact(&text);
        assert_eq!(redact(&once), once);
        for secret in [ANTHROPIC, GITHUB, "abcdef0123456789", ":pw@"] {
            assert!(!once.contains(secret), "{secret} in {once}");
        }
        assert!(once.contains("max_tokens = 3"));
    }

    #[test]
    fn a_stamp_is_the_time_in_utc_as_a_file_name_can_have_it() {
        assert_eq!(stamp(0), "19700101T000000Z");
        assert_eq!(stamp(1_791_856_000), "20261013T014640Z");
        assert_eq!(stamp(951_782_400 + 86_399), "20000229T235959Z");
    }

    #[test]
    fn the_end_of_a_log_is_kept_from_the_start_of_a_line() {
        let dir = temp("tail");
        let log = dir.join("x.log");
        let lines: Vec<String> = (0..2000).map(|n| format!("line {n}")).collect();
        std::fs::write(&log, lines.join("\n")).unwrap();
        let tail = tail_of(&log, 100).unwrap();
        assert!(tail.len() <= 100 && tail.ends_with("line 1999") && tail.starts_with("line 1"), "{tail}");
        assert!(tail.lines().all(|line| line.starts_with("line ")), "no half line: {tail}");
        // A file that fits is whole; one that is not there is nothing.
        std::fs::write(&log, "a\nb").unwrap();
        assert_eq!(tail_of(&log, 100).unwrap(), "a\nb");
        assert_eq!(tail_of(&dir.join("none.log"), 100), None);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_logs_of_a_report_are_read_from_the_folder_of_the_logs_which_on_windows_is_logs_below_the_data_folder() {
        // The data folder of a test process is its own, and the file is named so that no other test reads or writes it.
        let folder = config::logs_dir();
        std::fs::create_dir_all(&folder).unwrap();
        let mine = folder.join("report-logs-test.log");
        std::fs::write(&mine, "a line of a log\n").unwrap();
        let found = logs();
        let _ = std::fs::remove_file(&mine);
        assert!(found.iter().any(|(name, text)| name == "logs/report-logs-test.log" && text == "a line of a log\n"), "{found:?}");
    }

    fn parts() -> Parts {
        Parts {
            files: vec![
                ("README.txt".to_string(), README.to_string()),
                ("config.toml".to_string(), format!("theme = \"dark\"\n[[machine]]\nhost = \"ssh://me:hunter2@devbox\"\napi_key = \"{ANTHROPIC}\"\n")),
                ("logs/server.log".to_string(), format!("started\nusing {GITHUB}\n")),
            ],
        }
    }

    #[test]
    fn every_file_of_a_report_is_written_with_the_secrets_out() {
        let out = temp("write");
        let report = write(&out, "cursio-report-test", &parts(), false).unwrap();
        assert!(!report.zipped && report.path == out.join("cursio-report-test"));
        assert_eq!(report.files, ["README.txt", "config.toml", "logs/server.log"]);
        // What is on the disk is said with `/` between the folders, as the parts are named (a Windows path has `\`).
        let on_disk: Vec<String> = names_in(&report.path).iter().map(|name| crate::testkit::spelled_as_unix(name)).collect();
        assert_eq!(on_disk, ["README.txt", "config.toml", "logs/server.log"]);
        let all: String = report.files.iter().map(|name| std::fs::read_to_string(report.path.join(name)).unwrap()).collect();
        for secret in [ANTHROPIC, GITHUB, "hunter2"] {
            assert!(!all.contains(secret), "{secret}");
        }
        assert!(all.contains("theme = \"dark\"") && all.contains("started") && all.contains("ssh://me:<removed>@devbox"), "{all}");
        let _ = std::fs::remove_dir_all(out);
    }

    #[cfg(unix)]
    #[test]
    fn a_report_is_private_to_the_person_who_made_it() {
        #[cfg(unix)]
        use std::os::unix::fs::PermissionsExt as _;
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        let out = temp("private");
        let report = write(&out, "cursio-report-test", &parts(), false).unwrap();
        assert_eq!(mode(&report.path), 0o700, "the others of the computer can look into the folder of a report");
        assert_eq!(mode(&report.path.join("logs")), 0o700);
        for name in &report.files {
            assert_eq!(mode(&report.path.join(name)), 0o600, "{name}");
        }
        // The zip is the person's too.
        let zipped = write(&out, "cursio-report-zip", &parts(), true).unwrap();
        if zipped.zipped {
            assert_eq!(mode(&zipped.path), 0o600);
        } else {
            eprintln!("SKIPPED: no zip here, so the mode of a zip is not looked at");
        }
        let _ = std::fs::remove_dir_all(out);
    }

    #[test]
    fn a_report_is_a_zip_where_there_is_zip_and_says_what_is_in_it() {
        let out = temp("zip");
        let report = write(&out, "cursio-report-test", &parts(), true).unwrap();
        if !report.zipped {
            eprintln!("SKIPPED: no zip here, so a folder it is");
            assert!(report.path.is_dir());
            let _ = std::fs::remove_dir_all(out);
            return;
        }
        assert_eq!(report.path, out.join("cursio-report-test.zip"));
        assert!(!out.join("cursio-report-test").exists(), "the folder goes when the zip is there");
        let listing = say("unzip", &["-Z1", &report.path.display().to_string()]);
        if !listing.is_empty() {
            assert!(listing.contains("cursio-report-test/config.toml") && listing.contains("cursio-report-test/logs/server.log"), "{listing}");
            let config = say("unzip", &["-p", &report.path.display().to_string(), "cursio-report-test/config.toml"]);
            assert!(!config.contains(ANTHROPIC) && config.contains("theme = \"dark\""), "{config}");
        }
        assert!(explain(&report).contains("cursio-report-test.zip") && explain(&report).contains("Nothing was sent"));
        let _ = std::fs::remove_dir_all(out);
    }

    /// 25 reports of 10 MiB that were made before, 250 MiB in all, the first made longest ago. Each is a length and no bytes (the system leaves a hole in a
    /// file that is only made longer), so the disk is not asked for them.
    fn old_reports(dir: &Path) -> Vec<PathBuf> {
        let then = std::time::SystemTime::now() - std::time::Duration::from_secs(24 * 60 * 60);
        (0..25u64)
            .map(|at| {
                let path = dir.join(format!("cursio-report-{}.zip", stamp(1_790_000_000 + 60 * at)));
                let file = std::fs::File::create(&path).unwrap();
                file.set_len(10 << 20).unwrap();
                file.set_modified(then + std::time::Duration::from_secs(60 * at)).unwrap();
                path
            })
            .collect()
    }

    /// The bytes of the files of a folder.
    fn weight(dir: &Path) -> u64 {
        std::fs::read_dir(dir).unwrap().flatten().filter_map(|entry| entry.metadata().ok()).filter(|meta| meta.is_file()).map(|meta| meta.len()).sum()
    }

    #[test]
    fn the_folder_that_keeps_the_reports_is_held_to_its_cap_and_the_report_just_made_is_not_taken() {
        let out = temp("held");
        let old = old_reports(&out);
        assert!(weight(&out) > MOST_REPORT_BYTES, "250 MiB are in a folder that holds 200");
        let report = make_in(&out, true, 1_791_856_000, &parts()).unwrap();
        assert!(weight(&out) <= MOST_REPORT_BYTES, "{} bytes are in a folder that may hold {MOST_REPORT_BYTES}", weight(&out));
        assert!(report.path.exists(), "the report that was just made is the one that stays");
        assert!(!old[0].exists() && old[24].exists(), "the report made longest ago goes first, and the newest of the old ones stays");
        let left = old.iter().filter(|path| path.exists()).count();
        assert!((19..=20).contains(&left), "no more go than the cap needs, which is six of the old ones (five when the new report weighs nothing): {left} are left");
        let _ = std::fs::remove_dir_all(out);
    }

    #[test]
    fn a_folder_that_the_person_named_is_theirs_and_nothing_in_it_is_taken_for_its_weight() {
        let out = temp("named");
        let old = old_reports(&out);
        let report = make_in(&out, false, 1_791_856_000, &parts()).unwrap();
        assert!(report.path.exists() && old.iter().all(|path| path.exists()), "no file of a folder that the person named is taken away");
        let _ = std::fs::remove_dir_all(out);
    }

    /// Windows has no `zip`, but the `tar` that comes with it writes one: a report is one file there as well, and not a folder
    /// that a person has to pack to send.
    #[cfg(windows)]
    #[test]
    fn on_windows_a_report_is_a_zip_that_the_tar_of_windows_wrote() {
        let out = temp("zip-windows");
        let report = write(&out, "cursio-report-test", &parts(), true).unwrap();
        assert!(report.zipped, "a zip, and not {:?}", report.path);
        assert_eq!(report.path, out.join("cursio-report-test.zip"));
        assert!(!out.join("cursio-report-test").exists(), "the folder goes when the zip is there");
        let bytes = std::fs::read(&report.path).unwrap();
        assert!(bytes.starts_with(b"PK\x03\x04"), "a zip begins with its own mark");
        let holds = |name: &[u8]| bytes.windows(name.len()).any(|part| part == name);
        assert!(holds(b"cursio-report-test/config.toml") && holds(b"cursio-report-test/logs/server.log"), "the files of the report, under the name of its folder");
        let _ = std::fs::remove_dir_all(out);
    }

    #[test]
    fn cursor_env_vars_oauth_tokens_and_chat_tokens_are_scrubbed_everywhere() {
        let env_block = "\
CURSIO_CHAT=00112233445566778899aabbccddeeff
ANTHROPIC_API_KEY=sk-ant-api03-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA_bbbbbbbbbbbbbbbbbbbb
OPENAI_API_KEY=sk-proj-1234567890abcdefghijklmnopqrstuvwx
CURSOR_API_KEY=crsr_0123456789abcdefghij
CURSOR_AUTH_TOKEN=eyJhbGciOiJIUzI1NiJ9.eyJzdWIiOiJjdXJzb3IifQ.sig12345
CURSOR_ACCESS_TOKEN=ya29.a0AfH6SMB_secret_google_oauth_token_12345
CURSOR_REFRESH_TOKEN=oat_refresh_secret_value_0123456789
CURSOR_KEY=my_custom_cursor_secret
CURSOR_SESSION=sess_998877665544332211
oauth_token = \"gho_0123456789abcdefghijklmnopqrstuvwxyz\"
access_token = \"ya29.a0AfH6SMB_another_oauth_token_67890\"
refresh_token = \"oar_0123456789abcdefghijklmnop\"
cursor_style = \"block\"
";
        let scrubbed = redact(env_block);
        for leaked in [
            "00112233445566778899aabbccddeeff",
            ANTHROPIC,
            OPENAI,
            "crsr_0123456789abcdefghij",
            "eyJhbGciOiJIUzI1NiJ9",
            "ya29.a0AfH6SMB_secret_google_oauth_token_12345",
            "oat_refresh_secret_value_0123456789",
            "my_custom_cursor_secret",
            "sess_998877665544332211",
            "gho_0123456789abcdefghijklmnopqrstuvwxyz",
            "ya29.a0AfH6SMB_another_oauth_token_67890",
            "oar_0123456789abcdefghijklmnop",
        ] {
            assert!(!scrubbed.contains(leaked), "leaked secret {leaked:?} in:\n{scrubbed}");
        }
        assert!(scrubbed.contains("CURSIO_CHAT=<removed>"));
        assert!(scrubbed.contains("ANTHROPIC_API_KEY=<removed>"));
        assert!(scrubbed.contains("OPENAI_API_KEY=<removed>"));
        assert!(scrubbed.contains("CURSOR_API_KEY=<removed>"));
        assert!(scrubbed.contains("CURSOR_KEY=<removed>"));
        assert!(scrubbed.contains("CURSOR_SESSION=<removed>"));
        assert!(scrubbed.contains("oauth_token = \"<removed>\""));
        assert!(scrubbed.contains("access_token = \"<removed>\""));
        assert!(scrubbed.contains("refresh_token = \"<removed>\""));
        assert!(scrubbed.contains("cursor_style = \"block\""));
    }

    #[test]
    fn round8_subsystem_diagnostics_report_counts_and_budgets_without_leaking_secrets() {
        use crate::accounts::{self, QuotaStatus};
        use crate::sessions::Product;

        let base = temp("accounts-diag");
        let now = 1_791_856_000i64;
        accounts::add_in(&base, Product::Claude, "work-secret-name", now).unwrap();
        accounts::add_in(&base, Product::Claude, "backup-profile", now).unwrap();
        accounts::set_status_in(&base, Product::Claude, "backup-profile", QuotaStatus::Warning, now).unwrap();
        accounts::add_in(&base, Product::Cursor, "cursor-pro", now).unwrap();
        accounts::set_status_in(
            &base,
            Product::Cursor,
            "cursor-pro",
            QuotaStatus::Exhausted { reset_at: Some(now + 3600) },
            now,
        )
        .unwrap();
        // Even if a profile directory holds a credential file or error log with tokens, diagnostics never read or emit it.
        let cursor_dir = accounts::profile_dir_in(&base, Product::Cursor, "cursor-pro");
        std::fs::write(cursor_dir.join("credentials.json"), format!("{{\"access_token\":\"{ANTHROPIC}\"}}")).unwrap();

        let mut images = crate::term_images::ImageStore::new();
        let _ = images.handle_kitty(b"a=T,f=24,s=1,v=1,i=1;/wAA", 0, 0, 0);

        let mut cards = crate::tsp_cards::Session::default();
        cards.apply_at(crate::tsp_cards::parse_osc(r#"7770;{"type":"subtask_start","id":"s1","agent":"explorer","title":"check budget"}"#).unwrap(), 0);

        let mut omp = crate::acp::omp_rpc::OmpRpcBridge::new();
        let _ = omp.from_engine(r#"{"jsonrpc":"2.0","id":1,"method":"session/new","params":{}}"#);
        let _ = omp.from_rpc(r#"{"type":"extension_ui_request","id":"u1","method":"confirm","title":"T"}"#);

        let diag = subsystems_in(&base, now as u64, Some(&images), Some(&cards), Some(&omp));
        assert!(diag.contains("accounts total=3 ok=1 warning=1 exhausted=1"), "{diag}");
        assert!(diag.contains("claude:2(ok=1,warning=1,exhausted=0,active=yes)"), "{diag}");
        assert!(diag.contains("cursor:1(ok=0,warning=0,exhausted=1,active=yes)"), "{diag}");
        // MENDED to the new fact (b2687, 6de991fc8): the store is charged for both copies of a picture, the one pixel as it came (3 bytes) and the PNG that is drawn from, so the figure is that of the two.
        // MENDED again to the new fact (b2812, e25f7c461): it is charged for the RGBA that the painter decodes as well, 4 bytes to the one pixel: 75 and 4 are 79.
        assert!(diag.contains("term_images images=1/32 bytes=79/33554432 placements=1/256 max_dim=16384"), "{diag}");
        assert!(diag.contains("tsp cards_nodes=1/512"), "{diag}");
        assert!(diag.contains("omp_rpc pending_commands=1/512 pending_elicit=1/512 max_line_bytes=2097152"), "{diag}");
        assert!(diag.contains("render_budget moves="), "{diag}");
        assert!(diag.contains("target_fps=60 frame_budget_us=16667"), "{diag}");

        for forbidden in ["work-secret-name", "backup-profile", "cursor-pro", ANTHROPIC, &base.display().to_string()] {
            assert!(!diag.contains(forbidden), "diagnostic leaked {forbidden:?} in:\n{diag}");
        }

        let about_text = about(now as u64);
        assert!(about_text.contains("accounts total="), "{about_text}");
        assert!(about_text.contains("term_images images="), "{about_text}");
        assert!(about_text.contains("tsp cards_nodes="), "{about_text}");
        assert!(about_text.contains("omp_rpc pending_commands="), "{about_text}");
        assert!(about_text.contains("render_budget moves="), "{about_text}");

        let _ = std::fs::remove_dir_all(base);
    }
}
