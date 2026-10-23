//! What looks like a secret, so that it is never written to Cursio's own file and never drawn in grey.
//!
//! A line of a shell is read by whoever looks at the screen and, when it is kept, by whoever reads the file. A password
//! or a key that was typed once must not come back as a suggestion, and must not be copied into a second file that the
//! shell's own history did not ask for. So the question is asked in the direction of "yes": a line that is left out
//! costs one suggestion, a line that is kept costs a secret.

/// The words that name a secret wherever they stand in a line (`--password`, `GITHUB_TOKEN=`, `Authorization: Bearer`,
/// `cat secrets.env`). A command that only talks about one is left out with it.
const STEMS: &[&str] =
    &["password", "passwd", "passphrase", "secret", "token", "apikey", "api_key", "api-key", "credential", "bearer"];

/// A name that is assigned (`NAME=value`) holds a secret when it has one of these in it: `STRIPE_KEY=`, `SSH_AUTH_SOCK=`,
/// `PRIVATE_URL=`. (A name with a stem of `STEMS` in it is already caught by those.)
const NAME_PARTS: &[&str] = &["KEY", "AUTH", "COOKIE", "PRIVATE", "SIGNATURE"];

/// The starts of the tokens that services hand out, with the fewest characters each has in all. A word that begins with
/// one and is that long is a key.
const TOKEN_SHAPES: &[(&str, usize)] = &[
    ("sk-", 20),
    ("ghp_", 30),
    ("gho_", 30),
    ("ghu_", 30),
    ("ghs_", 30),
    ("ghr_", 30),
    ("github_pat_", 30),
    ("glpat-", 20),
    ("xoxb-", 20),
    ("xoxa-", 20),
    ("xoxp-", 20),
    ("xoxr-", 20),
    ("xoxs-", 20),
    ("npm_", 30),
    ("pypi-", 30),
    ("AKIA", 20),
    ("AIza", 35),
    ("eyJ", 30),
];

/// How long a word of letters and digits that holds no space has to be before it is read as a random key and not as a name.
const BLOB: usize = 32;

/// Whether a line of a shell looks as if it holds a secret: a password, a key or a token.
pub fn looks_secret(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    if STEMS.iter().any(|stem| lower.contains(stem)) || lower.contains("-----begin") {
        return true;
    }
    if has_url_credentials(line) {
        return true;
    }
    line.split_whitespace().any(|word| {
        let word = word.trim_matches(|ch| matches!(ch, '"' | '\'' | ',' | ';' | '(' | ')'));
        // What stands after an `=` is looked at as a word of its own: `slack=xoxb-...`, `--auth=Zm9v...`.
        let value = word.split_once('=').map_or("", |(_, value)| value.trim_matches(|ch| matches!(ch, '"' | '\'')));
        assigns_a_secret(word) || [word, value].into_iter().any(|piece| has_token_shape(piece) || is_random_blob(piece))
    })
}

/// `NAME=value` where the name says it is one and something is given.
fn assigns_a_secret(word: &str) -> bool {
    let Some((name, value)) = word.split_once('=') else {
        return false;
    };
    let name = name.trim_start_matches('-');
    !value.is_empty()
        && !name.is_empty()
        && name.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_')
        && NAME_PARTS.iter().any(|part| name.to_ascii_uppercase().contains(part))
}

/// A word that begins as the tokens of the services do (`ghp_...`, `sk-...`) and is as long as those are.
fn has_token_shape(word: &str) -> bool {
    TOKEN_SHAPES.iter().any(|(start, longest)| word.starts_with(start) && word.len() >= *longest)
}

/// A long word of letters, digits and the few signs of base64, with capitals, small letters and digits all in it: nobody
/// types that, it is pasted, and it is a key far more often than it is a name. A path is a name, however long.
fn is_random_blob(word: &str) -> bool {
    word.len() >= BLOB
        && !word.starts_with(['/', '~', '.'])
        && word.chars().all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '+' | '/' | '=' | '_' | '-'))
        && word.chars().any(|ch| ch.is_ascii_uppercase())
        && word.chars().any(|ch| ch.is_ascii_lowercase())
        && word.chars().any(|ch| ch.is_ascii_digit())
}

/// An address with a user and a password in it: `https://me:hunter2@host/`.
fn has_url_credentials(line: &str) -> bool {
    let mut rest = line;
    while let Some(at) = rest.find("://") {
        rest = &rest[at + 3..];
        let authority = rest.split(|ch: char| ch == '/' || ch.is_whitespace()).next().unwrap_or("");
        if let Some((user, _host)) = authority.rsplit_once('@')
            && user.contains(':')
        {
            return true;
        }
    }
    false
}
