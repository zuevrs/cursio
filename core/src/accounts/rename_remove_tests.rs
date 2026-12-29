//! Renaming and removing an account (the row of Settings, Agents): the folder of the account moves with its name or goes, the store follows (which account is in
//! use, what was last read of its limits), and nothing outside `<base>/<agent>/<name>` is touched, whatever a name is or a folder holds. Every file is in a folder of the
//! test's own, and no real agent's store is read.

use super::*;
use crate::atomic_file::kit;

/// Two accounts of Claude Code (`work`, the one in use, and `home`) with a file that the agent kept in the first, one of Codex of the same name, and a file beside
/// the store that is no account's.
fn stand(name: &str) -> PathBuf {
    let base = kit::folder(name);
    add_in(&base, Product::Claude, "work", 100).unwrap();
    add_in(&base, Product::Claude, "home", 100).unwrap();
    add_in(&base, Product::Codex, "work", 100).unwrap();
    std::fs::write(profile_dir_in(&base, Product::Claude, "work").join("history.txt"), "kept").unwrap();
    std::fs::write(base.join("beside.txt"), "not an account's").unwrap();
    base
}

/// The names of the accounts of Claude Code, in the order that the list has them.
fn names(base: &Path) -> Vec<String> {
    list_in(base, Some(Product::Claude), 101).into_iter().map(|info| info.profile).collect()
}

#[test]
fn a_rename_moves_the_folder_with_what_is_in_it_and_the_account_in_use_follows_its_name() {
    let base = stand("accounts-rename-moves");
    let info = rename_in_a_click(&base, Product::Claude, "work", "job", 101).unwrap();
    assert_eq!((info.profile.as_str(), info.active), ("job", true), "it was the one in use and still is");
    assert_eq!(info.dir, profile_dir_in(&base, Product::Claude, "job"));
    assert_eq!(std::fs::read_to_string(info.dir.join("history.txt")).unwrap(), "kept", "what the agent kept goes with it");
    assert!(!profile_dir_in(&base, Product::Claude, "work").exists(), "and nothing is left under the old name");
    assert_eq!(names(&base), ["home", "job"]);
    assert_eq!(active_env_in(&base, Product::Claude, 101).map(|(_, dir)| dir), Some(profile_dir_in(&base, Product::Claude, "job")), "the agent is pointed at the new folder");
    assert!(profile_dir_in(&base, Product::Codex, "work").is_dir(), "the account of another agent that had the name is its own");
    assert_eq!(std::fs::read_to_string(base.join("beside.txt")).unwrap(), "not an account's");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn an_account_that_is_not_in_use_is_renamed_and_the_one_in_use_stays_it() {
    let base = stand("accounts-rename-other");
    rename_in_a_click(&base, Product::Claude, "home", "house", 101).unwrap();
    assert_eq!(names(&base), ["house", "work"]);
    assert_eq!(active_profile_in(&base, Product::Claude, 101).map(|info| info.profile), Some("work".to_string()));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_name_that_is_taken_in_any_case_or_is_not_a_name_or_an_account_that_is_not_there_changes_nothing() {
    let base = stand("accounts-rename-refused");
    let before = names(&base);
    for (from, to, says) in [
        ("work", "home", "There is already an account called home"),
        ("work", "HOME", "There is already an account called home"),
        ("work", "../outside", "is not a valid profile name"),
        ("work", "two words", "is not a valid profile name"),
        ("work", "", "cannot be empty"),
        ("nobody", "fresh", "There is no account called nobody"),
        ("../work", "fresh", "is not a valid profile name"),
    ] {
        let why = rename_in_a_click(&base, Product::Claude, from, to, 101).unwrap_err();
        assert!(why.contains(says), "{from} to {to:?}: {why}");
    }
    assert_eq!(names(&base), before);
    assert!(profile_dir_in(&base, Product::Claude, "work").join("history.txt").is_file());
    assert!(!base.join("outside").exists() && !base.join("claude").join("fresh").exists(), "nothing was made");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn the_same_name_is_no_change_and_a_name_that_differs_in_case_only_is_a_rename() {
    let base = stand("accounts-rename-case");
    let same = rename_in_a_click(&base, Product::Claude, "work", "work", 101).unwrap();
    assert_eq!(same.profile, "work");
    assert!(same.dir.join("history.txt").is_file(), "nothing moved");
    let cased = rename_in_a_click(&base, Product::Claude, "work", "Work", 101).unwrap();
    assert_eq!(cased.profile, "Work");
    assert_eq!(names(&base), ["Work", "home"], "the letters of the name are the new ones, in the list and on the disk");
    assert_eq!(std::fs::read_to_string(profile_dir_in(&base, Product::Claude, "Work").join("history.txt")).unwrap(), "kept");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_rename_whose_store_cannot_be_written_gives_the_folder_back_and_says_why() {
    let base = stand("accounts-rename-unwritable");
    std::fs::remove_file(state_file(&base)).unwrap();
    std::fs::create_dir(state_file(&base)).unwrap();
    let why = rename_in_a_click(&base, Product::Claude, "work", "job", 101).unwrap_err();
    assert!(why.contains("accounts.json"), "it names the file that could not be written: {why}");
    assert!(!why.contains("os error"), "{why}");
    assert!(profile_dir_in(&base, Product::Claude, "work").join("history.txt").is_file(), "the folder is where it was");
    assert!(!profile_dir_in(&base, Product::Claude, "job").exists(), "and has no second name");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_remove_deletes_the_folder_of_that_account_and_only_it_and_the_one_in_use_goes_back_to_the_agents_own_login() {
    let base = stand("accounts-remove-only");
    remove_in_a_click(&base, Product::Claude, "work").unwrap();
    assert!(!profile_dir_in(&base, Product::Claude, "work").exists(), "its folder is gone with what the agent kept in it");
    assert_eq!(names(&base), ["home"]);
    assert_eq!(active_env_in(&base, Product::Claude, 101), None, "no account is in use: the agent signs in as it does by itself");
    assert!(profile_dir_in(&base, Product::Claude, "home").is_dir(), "the other account is as it was");
    assert!(profile_dir_in(&base, Product::Codex, "work").is_dir(), "an account of another agent with that name is its own");
    assert_eq!(std::fs::read_to_string(base.join("beside.txt")).unwrap(), "not an account's", "and a file beside the store is not touched");
    // An account that is not in use goes alone, and the one in use is still it.
    let base = stand("accounts-remove-other");
    remove_in_a_click(&base, Product::Claude, "home").unwrap();
    assert_eq!(names(&base), ["work"]);
    assert_eq!(active_profile_in(&base, Product::Claude, 101).map(|info| info.profile), Some("work".to_string()));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_name_that_is_no_account_or_is_no_name_is_turned_away_before_anything_is_touched() {
    let base = stand("accounts-remove-refused");
    for (profile, says) in [("nobody", "There is no account called nobody"), ("..", "is not a valid profile name"), ("../codex", "is not a valid profile name"), ("", "cannot be empty")] {
        let why = remove_in_a_click(&base, Product::Claude, profile).unwrap_err();
        assert!(why.contains(says), "{profile:?}: {why}");
    }
    assert_eq!(names(&base), ["home", "work"]);
    assert!(profile_dir_in(&base, Product::Codex, "work").is_dir() && base.join("beside.txt").is_file());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_remove_never_follows_a_link_out_of_the_accounts_folder_and_never_deletes_through_one() {
    // Where a Windows account may not make a symbolic link, the link is a junction, which is a link that a remove must not follow either.
    let symlink = |original: &Path, link: PathBuf| crate::os_fs::link_folder(original, &link);
    let base = stand("accounts-remove-links");
    let outside = kit::folder("accounts-remove-links-outside");
    std::fs::write(outside.join("precious.txt"), "not Cursio's").unwrap();
    // A link inside the folder of the account: it is taken away as a link, and what it points at stays.
    symlink(&outside, profile_dir_in(&base, Product::Claude, "work").join("shortcut")).unwrap();
    remove_in_a_click(&base, Product::Claude, "work").unwrap();
    assert!(!profile_dir_in(&base, Product::Claude, "work").exists());
    assert_eq!(std::fs::read_to_string(outside.join("precious.txt")).unwrap(), "not Cursio's", "a link inside the folder was not followed");
    // The folder of an account that is itself a link: it is refused, and neither the link nor what it points at is touched.
    std::fs::remove_dir_all(profile_dir_in(&base, Product::Claude, "home")).unwrap();
    symlink(&outside, profile_dir_in(&base, Product::Claude, "home")).unwrap();
    let why = remove_in_a_click(&base, Product::Claude, "home").unwrap_err();
    assert!(why.contains("link"), "{why}");
    assert!(std::fs::symlink_metadata(profile_dir_in(&base, Product::Claude, "home")).unwrap().file_type().is_symlink(), "the link is where it was");
    assert!(outside.join("precious.txt").is_file());
    let why = rename_in_a_click(&base, Product::Claude, "home", "house", 101).unwrap_err();
    assert!(why.contains("link"), "a rename of such a folder is refused too: {why}");
    assert!(outside.join("precious.txt").is_file());
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_dir_all(&outside);
}
