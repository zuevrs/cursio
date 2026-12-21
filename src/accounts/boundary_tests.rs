//! The boundary of an account: what an agent keeps for an account (its conversations, its settings, the files it wrote) is in the folder of that account, and nothing the rotation, `Switch account`, the
//! order or the note of a limit does reads, copies or moves any of it to another account. What passes from one account to the next at a limit is a name and the folder to start the agent in: no folder
//! is merged, linked or made as a stand-in for another. Every file is in a folder of the test's own.

use super::order::{moved_in_a_click, stepped_in_a_click};
use super::*;
use crate::atomic_file::kit;
use std::collections::BTreeMap;

const NOW: i64 = 1_800_000_000;

/// Everything under `dir` by its path under `dir`: a file with its bytes, a folder with none.
fn held(dir: &Path) -> BTreeMap<PathBuf, Option<Vec<u8>>> {
    fn walk(root: &Path, at: &Path, into: &mut BTreeMap<PathBuf, Option<Vec<u8>>>) {
        for entry in std::fs::read_dir(at).unwrap().flatten() {
            let path = entry.path();
            let name = path.strip_prefix(root).unwrap().to_path_buf();
            if entry.file_type().unwrap().is_dir() {
                into.insert(name, None);
                walk(root, &path, into);
            } else {
                into.insert(name, Some(std::fs::read(&path).unwrap()));
            }
        }
    }
    let mut all = BTreeMap::new();
    walk(dir, dir, &mut all);
    all
}

/// Three accounts of Claude Code, each with a conversation and a setting the agent kept for it, `a` in use.
fn stand(label: &str) -> PathBuf {
    let base = kit::folder(label);
    for name in ["a", "b", "c"] {
        add_in_a_click(&base, Product::Claude, name, NOW).unwrap();
        let dir = profile_dir_in(&base, Product::Claude, name);
        std::fs::create_dir_all(dir.join("projects/demo")).unwrap();
        std::fs::write(dir.join("projects/demo/thread.jsonl"), format!("a conversation of {name}\n")).unwrap();
        std::fs::write(dir.join("settings.json"), format!("{{\"of\": \"{name}\"}}")).unwrap();
    }
    use_profile_in(&base, Product::Claude, "a", NOW).unwrap();
    base
}

#[test]
fn nothing_an_agent_keeps_for_an_account_moves_to_another_when_the_order_the_note_of_a_limit_and_the_rotation_run() {
    let base = stand("boundary-folders");
    let folders = || ["a", "b", "c"].map(|name| held(&profile_dir_in(&base, Product::Claude, name)));
    let before = folders();
    assert!(before.iter().all(|files| files.len() == 4), "{before:?}");
    let shown: Vec<String> = ["a", "b", "c"].iter().map(|name| name.to_string()).collect();
    moved_in_a_click(&base, Product::Claude, "c", "a", &shown).unwrap();
    stepped_in_a_click(&base, Product::Claude, "b", true, &shown).unwrap();
    // The note of a limit with the rotation off and then on, the rotation itself, and the switch that a person makes.
    on_rate_limit_in(&base, Product::Claude, "HTTP 429: rate_limit_error", NOW).unwrap();
    set_auto_rotate_in(&base, Some(Product::Claude), true).unwrap();
    on_rate_limit_in(&base, Product::Claude, "HTTP 429: rate_limit_error", NOW + 1).unwrap();
    rotate_on_limit_in(&base, Product::Claude, "b", NOW + 2).unwrap();
    use_profile_in(&base, Product::Claude, "a", NOW + 3).unwrap();
    assert_eq!(folders(), before, "every folder holds what it held, and no folder holds more");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn what_a_limit_hands_to_the_next_account_is_its_own_folder_and_no_stand_in_for_it() {
    let base = stand("boundary-handoff");
    set_auto_rotate_in(&base, Some(Product::Claude), true).unwrap();
    let outcome = on_rate_limit_in(&base, Product::Claude, "HTTP 429: rate_limit_error", NOW).expect("it is told");
    let (variable, dir) = outcome.handoff_env.clone().expect("the next account is handed over");
    assert_eq!((variable.as_str(), dir.clone()), ("CLAUDE_CONFIG_DIR", profile_dir_in(&base, Product::Claude, "b")));
    let kind = std::fs::symlink_metadata(&dir).unwrap().file_type();
    assert!(kind.is_dir() && !kind.is_symlink(), "a folder of its own, and no link to another's");
    let mut folders: Vec<String> = std::fs::read_dir(base.join("claude")).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    folders.sort();
    assert_eq!(folders, ["a", "b", "c"], "no merged or temporary folder was made beside the accounts");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_project_with_an_account_of_its_own_and_a_window_that_resets_move_no_conversation_either() {
    let base = stand("boundary-project");
    set_auto_rotate_in(&base, Some(Product::Claude), true).unwrap();
    // What the agent told of `b` is a reading in its folder, like the rest of what it keeps there: `b` is close to its limit until `NOW + 90`.
    let reading = serde_json::json!({ "rate_limits": { "five_hour": { "used_percentage": 85.0, "resets_at": NOW + 90 } }, "seen_at": NOW });
    std::fs::write(profile_dir_in(&base, Product::Claude, "b").join("claude-limits.json"), reading.to_string()).unwrap();
    let folders = || ["a", "b", "c"].map(|name| held(&profile_dir_in(&base, Product::Claude, name)));
    let before = folders();
    // The project `acme` is given `c`. The account in use meets its limit before the window of `b` resets, the project's own account meets one after it, the accounts are read at the second of the reset
    // and the next limit is met after it: each of them moves who works, and none of them moves what was said under an account.
    let acme = kit::folder("boundary-project-acme");
    use_for_project_in(&base, Product::Claude, &acme, Some("c")).unwrap();
    rotate_on_limit_in(&base, Product::Claude, "a", NOW + 10).unwrap();
    let _ = list_in(&base, Some(Product::Claude), NOW + 91);
    note_limit_of_project_in(&base, Product::Claude, Some(&acme), Some("c"), "You've hit your limit, resets in 2h", NOW + 92).expect("the project has an account of its own");
    on_rate_limit_in(&base, Product::Claude, "HTTP 429: rate_limit_error", NOW + 93).unwrap();
    assert_eq!(folders(), before, "every folder holds what it held, and no folder holds more");
    // The sessions of the project are looked for in its own account, where the agent wrote them, and not in the account that the rotation moved to.
    let user = kit::folder("boundary-project-user");
    let home = crate::sessions::Homes::here_for_in(&user, &base, |_| None, NOW + 94, Some(&acme)).claude;
    assert_eq!(home, profile_dir_in(&base, Product::Claude, "c"));
    let _ = std::fs::remove_dir_all(&base);
}
