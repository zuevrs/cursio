//! What the engine is told of the command line: a test that was told nothing finds the root's own tables (`cli_hooks`), and these two agree with them.

use crate::cli_hooks::{is_far_verb, usage_of};

#[test]
fn a_test_that_was_told_nothing_finds_the_verbs_of_the_root() {
    for verb in ["actions", "sessions", "screen", "no-such-verb"] {
        assert_eq!(usage_of(verb), crate::usage_of(verb), "{verb}");
        assert_eq!(is_far_verb(verb), crate::far_verb(verb).is_some(), "{verb}");
    }
    assert_eq!(usage_of("no-such-verb"), None);
    assert!(!is_far_verb("no-such-verb"));
}
