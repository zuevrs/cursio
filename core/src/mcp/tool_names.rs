//! The names that plugin tools are listed under (fix139, b421).
//!
//! A plugin's tool is `plugin_<id>_<name>`. The id and the name may each be forty letters, so the whole may be eighty-eight. An agent that lists
//! this server's tools puts the server's name before each of them (Claude Code: `mcp__cursio__`, thirteen letters), and the interface that the
//! agent talks to is said to take sixty-four letters for a name in all: a name of more than `FITS` letters would be refused, and a list with
//! one such name in it with it (what the interface answers is for the owner to look at, `Listed for the owner` of the report of fix139).
//!
//! So a name of more than `FITS` letters is listed in a short form, by a rule that depends on the name alone: its first `KEPT` letters, an
//! underscore, and eight letters of the name's digest (`SHA-256` in hex), which is `FITS` letters in all. A name that fits is NEVER changed.
//! Two long names never meet: if the short form of one is a name that fits (a plugin may write that name on purpose) or the short form of a
//! name that was given its own before it, the next eight letters of the digest are tried, and so on to the eighth. A call by the listed name is
//! mapped back to the full name, which is what the plugin host knows; a call by a full long name goes through as it did.

use crate::graphemes;

/// The longest name that is listed as it is: sixty-four letters that the interface takes, less the thirteen of `mcp__cursio__`.
pub(super) const FITS: usize = 51;

/// How much of a long name is kept at the start of its short form: `FITS` less the underscore and the eight letters of the digest.
const KEPT: usize = FITS - 1 - DIGEST_LETTERS;

/// How many letters of the digest end a short form.
const DIGEST_LETTERS: usize = 8;

/// How many forms of one name there are: the digest is 64 letters of hex, and each form takes eight of them.
const FORMS: usize = 64 / DIGEST_LETTERS;

/// The short form of `full`, with the `form`th run of eight letters of its digest (0 is the usual one).
fn short(full: &str, form: usize) -> String {
    let digest = crate::sha256::hex(full.as_bytes());
    let at = form.min(FORMS - 1) * DIGEST_LETTERS;
    format!("{}_{}", graphemes::head(full, KEPT), &digest[at..at + DIGEST_LETTERS])
}

/// Whether `name` is listed as it is.
fn fits(name: &str) -> bool {
    name.chars().count() <= FITS
}

/// The names that the plugin tools `fulls` are listed under, in the same order. `taken` are names that are not theirs and stay (the server's own
/// tools): a long name never takes one of them.
pub(super) fn listed(fulls: &[&str], taken: &[&str]) -> Vec<String> {
    let mut used: std::collections::HashSet<String> = taken.iter().map(|name| name.to_string()).collect();
    used.extend(fulls.iter().filter(|full| fits(full)).map(|full| full.to_string()));
    // Each long name takes the first form that nobody has: in the order of the full names, so that the answer does not depend on the order of
    // the list that the plugin host gave.
    let mut longs: Vec<&str> = fulls.iter().copied().filter(|full| !fits(full)).collect();
    longs.sort_unstable();
    longs.dedup();
    let mut given: std::collections::HashMap<&str, String> = std::collections::HashMap::new();
    for full in longs {
        let name = (0..FORMS)
            .map(|form| short(full, form))
            .find(|name| !used.contains(name))
            // Eight forms that are all taken is not a thing that a digest does; the digest alone, which fits, is the last one.
            .unwrap_or_else(|| crate::sha256::hex(full.as_bytes()).chars().take(FITS).collect());
        used.insert(name.clone());
        given.insert(full, name);
    }
    fulls.iter().map(|full| if fits(full) { full.to_string() } else { given[full].clone() }).collect()
}

/// The full name of the plugin tool that the agent called `asked`, among `fulls`: the one that was listed under that name. None when none was.
pub(super) fn full_name<'a>(asked: &str, fulls: &[&'a str], taken: &[&str]) -> Option<&'a str> {
    let names = listed(fulls, taken);
    names.iter().position(|name| name == asked).map(|at| fulls[at])
}

/// Whether `name` has the shape of a short form: an underscore and eight letters of hex at its end, and no more than `FITS` letters. A call by
/// a name of another shape is the full name of a tool, or none, and needs no look at the list.
pub(super) fn looks_short(name: &str) -> bool {
    let letters: Vec<char> = name.chars().collect();
    letters.len() <= FITS
        && letters.len() > DIGEST_LETTERS + 1
        && letters[letters.len() - DIGEST_LETTERS - 1] == '_'
        && letters[letters.len() - DIGEST_LETTERS..].iter().all(|letter| matches!(letter, '0'..='9' | 'a'..='f'))
}
