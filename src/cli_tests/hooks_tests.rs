//! What the engine is told of the command line: the application registers its own tables (`cli_hooks`), and these two agree with them.

use crate::cli_hooks::{is_far_verb, usage_of};

#[test]
fn the_registered_verbs_agree_with_the_root() {
    super::register_verbs();
    for verb in ["actions", "sessions", "screen", "no-such-verb"] {
        assert_eq!(usage_of(verb), crate::usage_of(verb), "{verb}");
        assert_eq!(is_far_verb(verb), crate::far_verb(verb).is_some(), "{verb}");
    }
    assert_eq!(usage_of("no-such-verb"), None);
    assert!(!is_far_verb("no-such-verb"));
}
