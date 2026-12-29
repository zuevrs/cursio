//! The profile that a New Thread starts with (`default_profile`): a name at the top of the file, none unless the file says it, written by the row of
//! Settings, Agents under Profiles and taken out again when the row goes back to the agent that was used last, so that a file that never named one
//! stays as it was.

use super::*;
use crate::config_edit::{self, Pick};

const FILE: &str = "# mine\ntheme = \"light\"\n\n[[profile]]\nname = \"Review\"\nagent = \"claude\"\nmodel = \"opus\"\n";

#[test]
fn a_file_that_names_no_default_profile_has_none_and_one_that_names_it_has_it() {
    assert_eq!(Config::parse(FILE).unwrap().default_profile, None, "no key, no default");
    let named = format!("default_profile = \"Review\"\n{FILE}");
    assert_eq!(Config::parse(&named).unwrap().default_profile.as_deref(), Some("Review"));
    assert_eq!(Config::default().default_profile, None);
}

#[test]
fn the_row_writes_the_name_and_none_takes_the_key_out_again_with_the_rest_of_the_file_as_it_was() {
    let named = config_edit::apply(FILE, &Pick::DefaultProfile("Review".into()).changes()).unwrap();
    assert_eq!(Config::parse(&named).unwrap().default_profile.as_deref(), Some("Review"), "{named}");
    assert!(named.starts_with("# mine\n") && named.contains("[[profile]]\nname = \"Review\""), "what was written stays: {named}");
    for none in [String::new(), "  ".to_string()] {
        let back = config_edit::apply(&named, &Pick::DefaultProfile(none).changes()).unwrap();
        assert_eq!(Config::parse(&back).unwrap().default_profile, None, "{back}");
        assert!(!back.contains("default_profile"), "the key goes, there is no line that says none: {back}");
        assert!(back.contains("theme = \"light\"") && back.contains("name = \"Review\""), "and nothing else goes with it: {back}");
    }
}

#[test]
fn the_name_is_written_as_it_is_typed_but_trimmed() {
    let named = config_edit::apply(FILE, &Pick::DefaultProfile("  Review ".into()).changes()).unwrap();
    assert_eq!(Config::parse(&named).unwrap().default_profile.as_deref(), Some("Review"), "{named}");
}
