//! The folder that keeps a browser profile (b3130). A name is made safe for a folder by changing the letters that a folder name cannot be trusted with, and two names that differ in those letters only
//! (`a b` and `a_b`, or two words in an alphabet that is not Latin, which were an underscore for each letter) are two profiles, with two sets of logins: they must not share one folder. A name that
//! is safe already keeps the folder it has always had, so that nobody's logins move.

use super::*;

/// The name of the folder below `browser` that the profile has.
fn folder(profile: &str) -> String {
    data_for(profile).file_name().expect("a folder has a name").to_string_lossy().into_owned()
}

#[test]
fn a_name_made_of_safe_letters_keeps_the_folder_it_has_always_had() {
    for name in [DEFAULT_PROFILE, "work", "a_b", "Work-2", "x", "A1_b-C", "09"] {
        assert_eq!(folder(name), name);
    }
}

#[test]
fn names_that_differ_only_in_the_letters_that_are_changed_get_folders_of_their_own() {
    let names = ["a b", "a_b", "a.b", "a/b", "a\\b", "a:b", "\u{440}\u{430}\u{431}\u{43e}\u{442}\u{430}", "\u{448}\u{43a}\u{43e}\u{43b}\u{430}", "\u{4ed5}\u{4e8b}", "\u{5b66}\u{6821}", "a b ", " a b"];
    for (at, one) in names.iter().enumerate() {
        for other in &names[at + 1..] {
            assert_ne!(folder(one), folder(other), "{one:?} and {other:?} are two profiles");
        }
    }
}

#[test]
fn a_changed_name_stays_in_its_place_and_is_the_same_folder_each_time() {
    let browser = config::data_dir().join("browser");
    for name in ["../../etc", "a b", "\u{440}\u{430}\u{431}\u{43e}\u{442}\u{430}", "/", "..", ".", "a\\b", "con?", "", "a\nb"] {
        let path = data_for(name);
        assert_eq!(path.parent(), Some(browser.as_path()), "{name:?} is one folder below `browser`");
        let leaf = folder(name);
        assert!(!leaf.is_empty() && !leaf.contains(['/', '\\']) && leaf != "." && leaf != "..", "{name:?} is the folder {leaf:?}");
        assert!(leaf.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '-' || ch == '_'), "{leaf:?} is made of letters that a folder name can be trusted with");
        assert_eq!(data_for(name), path, "the same name is the same folder each time");
        assert_eq!(socket_for(name), path.join("host.sock"));
    }
}
