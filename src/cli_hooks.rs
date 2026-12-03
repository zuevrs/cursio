//! What the command line of the program is, told to the engine: the list of actions asks which verbs are handed to another computer and what
//! `--help` says of a verb, and both are tables of the root (`main.rs`), which the engine does not name. `main` registers them before anything
//! else runs. A program that registered nothing has no verbs, and a test finds the root's own, as the code that named the root found them.

use std::sync::OnceLock;

type Usage = fn(&str) -> Option<String>;
type FarVerb = fn(&str) -> bool;

static USAGE: OnceLock<Usage> = OnceLock::new();
static FAR: OnceLock<FarVerb> = OnceLock::new();

/// Tells the engine what `--help` says of a verb (`usage`) and whether a verb is handed to another computer by `--machine` (`far`). The first word
/// stands, so what was read cannot change under the code that read it.
pub fn register(usage: Usage, far: FarVerb) {
    let _ = USAGE.set(usage);
    let _ = FAR.set(far);
}

/// What `cursio VERB --help` prints, or nothing for a word that is no verb.
pub fn usage_of(verb: &str) -> Option<String> {
    USAGE.get().copied().or_else(untold_usage).and_then(|usage| usage(verb))
}

/// Whether the verb is handed to another computer when `--machine` names one.
pub fn is_far_verb(verb: &str) -> bool {
    FAR.get().copied().or_else(untold_far).is_some_and(|far| far(verb))
}

#[cfg(not(test))]
fn untold_usage() -> Option<Usage> {
    None
}

#[cfg(not(test))]
fn untold_far() -> Option<FarVerb> {
    None
}

#[cfg(test)]
fn untold_usage() -> Option<Usage> {
    Some(crate::usage_of)
}

#[cfg(test)]
fn untold_far() -> Option<FarVerb> {
    Some(|verb| crate::far_verb(verb).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_test_that_was_told_nothing_finds_the_verbs_of_the_root() {
        for verb in ["actions", "sessions", "screen", "no-such-verb"] {
            assert_eq!(usage_of(verb), crate::usage_of(verb), "{verb}");
            assert_eq!(is_far_verb(verb), crate::far_verb(verb).is_some(), "{verb}");
        }
        assert_eq!(usage_of("no-such-verb"), None);
        assert!(!is_far_verb("no-such-verb"));
    }
}
