//! The question "is what would be offered a one-off?": an id, a hash, a number, an address or a message that was made for
//! one run and will not be wanted again.
//!
//! The screenshot that began this work is `omp` and, in grey, `--resume 01a164ee-86bf-71c6-93aa-85b4376adadf`: the id of
//! one session, which is the latest line that began with those letters, and the least likely thing to be typed next.
//! The same is true of a commit's hash after `git show`, a container's id after `docker logs`, an address after `curl`
//! and the words of a commit message after `git commit -m`.

/// A quoted text of at least this many characters (the quotes counted) is a message that was written for one run.
const MESSAGE: usize = 22;

/// A number of at least this many digits is an id, a stamp or a process; the ports people type are shorter.
const DIGITS: usize = 6;

/// Whether the part of `line` that is not typed yet holds a one-off. A word that is being typed (it begins inside what is
/// typed already) is not counted: whoever began an id by hand wants it finished.
pub fn one_off_after(typed: &str, line: &str) -> bool {
    words(line).into_iter().any(|(start, word)| start >= typed.len() && is_one_off(word))
}

/// The words of a line with where each begins, a quoted text being one word.
fn words(line: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut begun: Option<usize> = None;
    let mut quote: Option<char> = None;
    for (at, ch) in line.char_indices() {
        if let Some(open) = quote {
            if ch == open {
                quote = None;
            }
            continue;
        }
        if ch.is_whitespace() {
            if let Some(start) = begun.take() {
                out.push((start, &line[start..at]));
            }
            continue;
        }
        begun.get_or_insert(at);
        if ch == '"' || ch == '\'' {
            quote = Some(ch);
        }
    }
    if let Some(start) = begun {
        out.push((start, &line[start..]));
    }
    out
}

/// Whether a word is one of the kinds of one-off, on its own or after an `=` (`--id=...`).
fn is_one_off(word: &str) -> bool {
    if is_message(word) {
        return true;
    }
    let value = word.split_once('=').map_or(word, |(_, value)| value);
    let core = |text: &'_ str| -> bool {
        let text = text.trim_matches(|ch| matches!(ch, '"' | '\'' | ',' | ';'));
        is_address(text) || has_uuid(text) || is_hash(text) || is_number(text)
    };
    core(word) || core(value)
}

fn is_message(word: &str) -> bool {
    word.contains(['"', '\'']) && word.chars().count() >= MESSAGE
}

fn is_address(word: &str) -> bool {
    word.contains("://") || word.starts_with("www.")
}

/// A uuid, as agents number their sessions, anywhere in a word.
fn has_uuid(word: &str) -> bool {
    let bytes = word.as_bytes();
    bytes.windows(36).any(|window| {
        window.iter().enumerate().all(|(at, byte)| match at {
            8 | 13 | 18 | 23 => *byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        })
    })
}

/// A hash as git and docker print it: seven to sixty-four hexadecimal digits with both a digit and a letter in them (a
/// word of letters only is a name, and a word of digits only is a number).
fn is_hash(word: &str) -> bool {
    (7..=64).contains(&word.len())
        && word.bytes().all(|byte| byte.is_ascii_hexdigit())
        && word.bytes().any(|byte| byte.is_ascii_digit())
        && word.bytes().any(|byte| byte.is_ascii_alphabetic())
}

fn is_number(word: &str) -> bool {
    word.len() >= DIGITS && word.bytes().all(|byte| byte.is_ascii_digit())
}
