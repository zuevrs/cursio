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

/// How a program is given a password by a flag.
#[derive(Clone, Copy)]
enum Way {
    /// Glued to the flag: `mysql -phunter2`.
    Glued,
    /// The next word: `sshpass -p hunter2`.
    Next,
    /// The next word, or what is glued to the flag, is a user and a password with a colon or a comma between: `curl -u me:hunter2`.
    Pair,
}

/// One row of `PASSWORD_FLAGS`: the programs, the flags that carry the password, how it is given, and a word that the line must also have.
type PasswordFlags = (&'static [&'static str], &'static [&'static str], Way, Option<&'static str>);

/// The programs that are given a password on their command line, the flags that carry it, how, and a word the line also needs (`docker -p` is
/// a port unless the line says `login`). None has a word that names a secret, and what follows the flag is as short as a name: left out here,
/// a password goes into the file and comes back in grey at a prompt. A flag that is only there to prompt (`mysql -p`, `curl -u me`) is no secret.
const PASSWORD_FLAGS: &[PasswordFlags] = &[
    (&["mysql", "mysqldump", "mysqladmin", "mysqlimport", "mysqlshow", "mariadb", "mariadb-dump"], &["-p"], Way::Glued, None),
    (&["7z", "7za", "7zr"], &["-p"], Way::Glued, None),
    (&["sshpass", "mongo", "mongosh", "mongodump", "mongorestore", "mongoexport", "mongoimport"], &["-p"], Way::Next, None),
    (&["docker", "podman", "nerdctl", "skopeo", "helm", "oras"], &["-p"], Way::Next, Some("login")),
    (&["redis-cli"], &["-a", "--pass"], Way::Next, None),
    (&["unzip", "zip"], &["-P"], Way::Next, None),
    (&["ssh-keygen"], &["-N", "-P"], Way::Next, None),
    (&["curl", "wget", "http", "https", "xh", "ftp", "lftp"], &["-u", "--user", "--proxy-user", "-U"], Way::Pair, None),
    (&["curl", "wget"], &["-b", "--cookie"], Way::Next, None),
];

/// The longest line that is read for a secret, word by word. Every caller drops a line of more than 600 characters before it asks
/// (`history::worth_looking_for`, the Log's `LONGEST`, a prompt's `MOST_CHARS`) and nobody types one, but the rules below cost a few
/// microseconds a word at the tests' optimisation, and with the password flags and the shared key shapes in them ten megabytes of words took
/// 15 s of CPU time (the gate of r113 caught it). A longer line is a paste or a program's noise: the question is asked in the direction of
/// "yes", so it is a secret that is left out, which costs one suggestion, and nothing that is kept changes.
pub(crate) const MOST_BYTES: usize = 8 * 1024;

/// Whether a line of a shell looks as if it holds a secret: a password, a key or a token.
pub fn looks_secret(line: &str) -> bool {
    if line.len() > MOST_BYTES {
        return true;
    }
    let lower = line.to_ascii_lowercase();
    if STEMS.iter().any(|stem| lower.contains(stem)) || lower.contains("-----begin") {
        return true;
    }
    // A header that carries a login, whatever the scheme (`Basic`, `Bearer`, a token) and whatever the value looks like, and a cookie.
    if lower.contains("authorization:") || lower.contains("authorization=") || lower.contains("cookie:") {
        return true;
    }
    if has_url_credentials(line) || takes_a_password_flag(line) {
        return true;
    }
    line.split_whitespace().any(|word| {
        let word = word.trim_matches(|ch| matches!(ch, '"' | '\'' | ',' | ';' | '(' | ')'));
        // What stands after an `=` is looked at as a word of its own: `slack=xoxb-...`, `--auth=Zm9v...`.
        let value = word.split_once('=').map_or("", |(_, value)| value.trim_matches(|ch| matches!(ch, '"' | '\'')));
        assigns_a_secret(word)
            || word.strip_prefix("pass:").is_some_and(|given| !given.is_empty())
            || [word, value].into_iter().any(|piece| has_token_shape(piece) || is_random_blob(piece))
    })
}

/// A password that is given by the flag of a program that takes one there (`PASSWORD_FLAGS`).
fn takes_a_password_flag(line: &str) -> bool {
    let words: Vec<&str> = line.split_whitespace().map(|word| word.trim_matches(|ch| matches!(ch, '"' | '\'' | ',' | ';' | '(' | ')'))).collect();
    let is_pair = |value: &str| value.split_once([':', ',']).is_some_and(|(user, password)| !user.is_empty() && !password.is_empty());
    PASSWORD_FLAGS.iter().any(|(programs, flags, way, also)| {
        let Some(at) = words.iter().position(|word| programs.contains(&word.rsplit('/').next().unwrap_or(word))) else {
            return false;
        };
        if also.is_some_and(|needed| !words.contains(&needed)) {
            return false;
        }
        let rest = &words[at + 1..];
        rest.iter().enumerate().any(|(ix, word)| {
            flags.iter().any(|flag| {
                let next = rest.get(ix + 1).copied().filter(|value| !value.is_empty() && !value.starts_with('-'));
                // A long flag may be given its value after an `=`.
                let joined = word.strip_prefix(flag).and_then(|value| value.strip_prefix('=')).filter(|_| flag.starts_with("--"));
                match way {
                    Way::Glued => word.len() > flag.len() && word.starts_with(flag) && !word.starts_with("--"),
                    Way::Next => (word == flag && next.is_some()) || joined.is_some_and(|value| !value.is_empty()),
                    Way::Pair => {
                        let glued = (flag.len() == 2 && word.len() > 2 && word.starts_with(flag)).then(|| &word[2..]);
                        let given = if word == flag { next } else { joined.or(glued) };
                        given.is_some_and(is_pair)
                    }
                }
            })
        })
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
    TOKEN_SHAPES.iter().any(|(start, longest)| word.starts_with(start) && word.len() >= *longest) || crate::report::is_key_shape(word)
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
