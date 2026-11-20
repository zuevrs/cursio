//! An account that the agent has in other letters: the same folder on a Mac and on Windows, whatever the case, so it is not made again or taken (the page of Settings and a
//! rename say so already). Every file is in a folder of the test's own.

use super::*;
use crate::atomic_file::kit;

/// The names of the accounts of Claude Code, in the order that the list has them.
fn names(base: &Path) -> Vec<String> {
    list_in(base, Some(Product::Claude), 101).into_iter().map(|info| info.profile).collect()
}

/// Two accounts that shared a login were rotated into each other when one of them was out of its limit.
#[test]
fn an_account_is_not_made_or_taken_again_in_other_letters_of_a_name_that_is_there() {
    let base = kit::folder("accounts-twins");
    add_in(&base, Product::Claude, "work", 100).unwrap();
    add_in(&base, Product::Claude, "home", 100).unwrap();
    let before = names(&base);
    for (said, why) in [
        (add_in(&base, Product::Claude, "HOME", 101), "There is already an account called home"),
        (add_in_a_click(&base, Product::Claude, "Work", 101), "There is already an account called work"),
        (use_profile_in(&base, Product::Claude, "WORK", 101), "There is already an account called work"),
    ] {
        let said = said.unwrap_err();
        assert!(said.contains(why), "{said}");
    }
    assert_eq!(names(&base), before, "no account was added");
    let mut folders: Vec<String> = std::fs::read_dir(base.join("claude")).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    folders.sort();
    assert_eq!(folders, ["home", "work"], "and no folder was made");
    assert_eq!(active_profile_in(&base, Product::Claude, 101).map(|info| info.profile), Some("work".to_string()), "the account in use is the one that was");
    // The name as it is written is no twin of itself: adding it again, and using it, are what they were.
    add_in(&base, Product::Claude, "home", 102).unwrap();
    assert_eq!(use_profile_in(&base, Product::Claude, "home", 103).unwrap().profile, "home");
    let _ = std::fs::remove_dir_all(&base);
}
