//! A rotation whose store could not be written says so (b114): the note of a rate limit reads `Rate limit reached on profile work; could
//! not save the change: <why>` and `cursio account rotate` reads `could not save the change: <why>`, where both used to say that there was
//! no other profile, which was not true: there was one, and the change could not be saved. Where the store can be written and there is
//! no other profile the old words stay. Every file is in a folder of the test's own, and no line may carry the system's `(os error N)`.

use super::*;
use crate::atomic_file::kit;

/// `cursio account rotate claude work` as a person types it.
fn rotate(base: &Path, profile: &str) -> Result<String, String> {
    let args: Vec<String> = ["rotate", "claude", profile].iter().map(|word| word.to_string()).collect();
    run_in(&args, base, 101)
}

/// Two profiles of Claude and a folder where the file of the accounts should be: the store reads as empty, the profiles are found by
/// their folders, and nothing can be written over the store (a file is renamed over a folder). It needs no user who may not write, so
/// it also runs as the super-user.
fn unwritable(name: &str) -> PathBuf {
    let base = kit::folder(name);
    add_in(&base, Product::Claude, "work", 100).unwrap();
    add_in(&base, Product::Claude, "team", 100).unwrap();
    std::fs::remove_file(state_file(&base)).unwrap();
    std::fs::create_dir(state_file(&base)).unwrap();
    base
}

#[test]
fn cursio_account_rotate_says_that_the_change_could_not_be_saved_and_why_and_not_that_no_profile_is_ready() {
    let base = unwritable("accounts-not-saved-cli");
    let said = rotate(&base, "work").unwrap_err();
    assert_eq!(said, "could not save the change: it is a folder, not a file");
    assert!(!said.contains("no ready"), "a profile that is there was said not to be: {said}");
    // The same where `--json` is asked for: an error has no JSON of its own.
    let args: Vec<String> = ["rotate", "claude", "work", "--json"].iter().map(|word| word.to_string()).collect();
    assert_eq!(run_in(&args, &base, 102).unwrap_err(), "could not save the change: it is a folder, not a file");
    assert!(state_file(&base).is_dir(), "nothing was made in the place of the store");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_store_that_cannot_be_written_is_told_in_the_same_words_when_there_is_no_other_profile_too() {
    // The change could not be saved and there is nothing to switch to: what stops a person first is the store, not the count.
    let base = unwritable("accounts-not-saved-alone");
    std::fs::remove_dir_all(base.join("claude").join("team")).unwrap();
    assert_eq!(rotate(&base, "work").unwrap_err(), "could not save the change: it is a folder, not a file");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn the_rotation_gives_back_why_where_the_store_cannot_be_written_and_no_failure_where_nothing_was_to_be_saved() {
    let base = unwritable("accounts-not-saved-typed");
    let why = Err("it is a folder, not a file".to_string());
    assert_eq!(rotate_on_limit_in(&base, Product::Claude, "work", 101), why);
    assert_eq!(rotate_on_limit_with_error_in(&base, Product::Claude, "work", Some("rate_limit_error"), 102), why);
    // A name that is no profile's is turned away before anything is written: there was no change to save.
    assert_eq!(rotate_on_limit_in(&base, Product::Claude, "../outside", 103), Ok(None));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn an_outcome_carries_why_only_when_the_change_could_not_be_saved() {
    let base = kit::folder("accounts-not-saved-outcome");
    add_in(&base, Product::Claude, "work", 100).unwrap();
    let outcome = on_rate_limit_in(&base, Product::Claude, "HTTP 429: rate_limit_error", 101).unwrap();
    assert_eq!(outcome.not_saved, None);
    assert!(!serde_json::to_string(&outcome).unwrap().contains("not_saved"), "what is empty is not written");
    let kept = RateLimitOutcome { not_saved: Some("permission was denied".to_string()), ..outcome };
    assert_eq!(kept.note(), "Rate limit reached on profile work; could not save the change: permission was denied");
    assert!(serde_json::to_string(&kept).unwrap().contains(r#""not_saved":"permission was denied""#));
    // An outcome that was written before there was such a field has none.
    let old = r#"{"product":"claude","exhausted_profile":"work","next_profile":null,"auto_rotated":false}"#;
    assert_eq!(serde_json::from_str::<RateLimitOutcome>(old).unwrap().not_saved, None);
    let _ = std::fs::remove_dir_all(&base);
}

#[cfg(unix)]
#[test]
fn a_store_that_cannot_be_locked_could_not_be_saved_either_and_the_line_names_the_lock() {
    let base = kit::folder("accounts-not-locked");
    add_in(&base, Product::Claude, "work", 100).unwrap();
    add_in(&base, Product::Claude, "team", 100).unwrap();
    // A folder where the lock should be: it cannot be opened, so nothing was changed.
    let lock = base.join("accounts.lock");
    let _ = std::fs::remove_file(&lock);
    std::fs::create_dir(&lock).unwrap();
    let said = rotate(&base, "work").unwrap_err();
    assert_eq!(said, format!("could not save the change: {}: it is a folder, not a file", lock.display()));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn where_the_store_can_be_written_and_there_is_no_other_profile_the_old_words_stay() {
    let base = kit::folder("accounts-not-saved-none");
    add_in(&base, Product::Claude, "work", 100).unwrap();
    set_auto_rotate_in(&base, Some(Product::Claude), true).unwrap();
    let outcome = on_rate_limit_in(&base, Product::Claude, "HTTP 429: rate_limit_error", 101).unwrap();
    assert_eq!(outcome.exhausted_profile, "work");
    assert_eq!(outcome.note(), "Rate limit reached on profile work; no other ready profile available");
    // The change was saved: the profile is marked as at its limit, and the command says what it said.
    let work = list_in(&base, Some(Product::Claude), 102).into_iter().find(|info| info.profile == "work").unwrap();
    assert!(work.status.is_exhausted(102), "the store took the change");
    assert_eq!(rotate(&base, "work").unwrap_err(), "no ready non-exhausted profile available for Claude Code");
    let _ = std::fs::remove_dir_all(&base);
}
