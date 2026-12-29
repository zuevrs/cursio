//! The order a person puts the accounts of an agent in (`order`): the accounts stand in the order of their names until one is moved, and then in the order they were left in. A rename, an addition, a removal,
//! a store that is read again and a move made on a list that is not the one the store has now all leave the order what the person made it, and the rotation, `Switch account` and the page take the accounts so.
//! Every file is in a folder of the test's own: no real agent's store is read.

use super::order::{is_ordered_in, moved_in_a_click, reset_in_a_click, stepped_in_a_click};
use super::*;
use crate::atomic_file::kit;

const NOW: i64 = 1_800_000_000;

fn words(of: &[&str]) -> Vec<String> {
    of.iter().map(|word| word.to_string()).collect()
}

/// The accounts of Claude Code as the list gives them.
fn names(base: &Path) -> Vec<String> {
    list_in(base, Some(Product::Claude), NOW).into_iter().map(|info| info.profile).collect()
}

/// A store of Claude Code with the accounts made in the order given and `active` in use where it is `Some`.
fn stand(label: &str, accounts: &[&str], active: Option<&str>) -> PathBuf {
    let base = kit::folder(label);
    for name in accounts {
        add_in_a_click(&base, Product::Claude, name, NOW).unwrap();
    }
    if let Some(active) = active {
        use_profile_in(&base, Product::Claude, active, NOW).unwrap();
    }
    base
}

/// Leaves the accounts of Claude Code in `order`, as a person who moved them would have (the other tests of this folder take it from here).
pub(super) fn put(base: &Path, order: &[&str]) {
    let _lock = lock_store(base).unwrap();
    let mut store = load_store(base);
    store.products.entry("claude".to_string()).or_default().order = words(order);
    save_store_in_a_click(base, &store).unwrap();
}

#[test]
fn accounts_stand_in_the_order_of_their_names_until_one_is_moved_and_the_store_says_nothing_of_an_order_before() {
    let base = stand("accounts-order-default", &["work", "home", "team"], Some("work"));
    assert_eq!(names(&base), ["home", "team", "work"]);
    assert!(!is_ordered_in(&base, Product::Claude));
    use_profile_in(&base, Product::Claude, "home", NOW).unwrap();
    set_status_in(&base, Product::Claude, "team", QuotaStatus::Warning, NOW).unwrap();
    rename_in_a_click(&base, Product::Claude, "team", "crew", NOW).unwrap();
    assert_eq!(names(&base), ["crew", "home", "work"], "the names are the order, so a rename is a move of the account to the place of its new name");
    let file = std::fs::read_to_string(state_file(&base)).unwrap();
    assert!(!file.contains("\"order\""), "a store that was never put in an order says nothing of one: {file}");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn the_first_move_is_made_on_the_list_as_the_page_showed_it_and_what_is_kept_is_the_whole_of_it() {
    // `c` is in use, so the page lists it first and the others as the rotation tries them: `d`, `a`, `b`.
    let base = stand("accounts-order-first", &["a", "b", "c", "d"], Some("c"));
    let shown = words(&["c", "d", "a", "b"]);
    let moved = moved_in_a_click(&base, Product::Claude, "b", "d", &shown).unwrap();
    assert_eq!(moved, Some(words(&["c", "b", "d", "a"])), "`b` takes the place of `d`: from below it goes over it");
    assert_eq!(names(&base), ["c", "b", "d", "a"], "the list is now the page's order and not the names'");
    assert!(is_ordered_in(&base, Product::Claude));
    let in_use = active_profile_in(&base, Product::Claude, NOW).map(|info| info.profile);
    assert_eq!(in_use.as_deref(), Some("c"), "an order is not a switch: the account in use is the account in use");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_list_that_names_accounts_that_are_not_there_or_names_one_twice_is_read_for_the_ones_that_are() {
    let base = stand("accounts-order-shown", &["a", "b", "c", "d"], None);
    let shown = words(&["ghost", "c", "c", "d"]);
    // The page had `c`, `d` and then `a` and `b`, which it did not name, in the order they have; `a` goes over `c`.
    let moved = moved_in_a_click(&base, Product::Claude, "a", "c", &shown).unwrap();
    assert_eq!(moved, Some(words(&["a", "c", "d", "b"])));
    assert_eq!(names(&base), ["a", "c", "d", "b"]);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_move_that_changes_nothing_writes_nothing_and_an_agent_with_no_accounts_folder_has_nothing_to_order() {
    let base = stand("accounts-order-nothing", &["a", "b", "c"], None);
    let shown = words(&["a", "b", "c"]);
    for (taken, onto) in [("a", "a"), ("a", "nobody"), ("nobody", "a")] {
        assert_eq!(moved_in_a_click(&base, Product::Claude, taken, onto, &shown).unwrap(), None, "{taken} on {onto}");
    }
    assert_eq!(stepped_in_a_click(&base, Product::Claude, "a", true, &shown).unwrap(), None, "the first goes no higher");
    assert_eq!(stepped_in_a_click(&base, Product::Claude, "c", false, &shown).unwrap(), None, "the last goes no lower");
    assert_eq!(stepped_in_a_click(&base, Product::Claude, "nobody", true, &shown).unwrap(), None);
    assert!(!is_ordered_in(&base, Product::Claude), "no move, no order");
    assert!(moved_in_a_click(&base, Product::Droid, "a", "b", &shown).is_err(), "an agent that has no variable for its folder has no accounts to order");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_key_moves_an_account_one_place_and_a_drop_on_the_neighbour_is_the_same_step() {
    let base = stand("accounts-order-step", &["a", "b", "c", "d"], None);
    let shown = words(&["a", "b", "c", "d"]);
    assert_eq!(stepped_in_a_click(&base, Product::Claude, "c", true, &shown).unwrap(), Some(words(&["a", "c", "b", "d"])));
    // Once an order is kept it is the store's, whatever list the page still shows.
    assert_eq!(stepped_in_a_click(&base, Product::Claude, "c", true, &shown).unwrap(), Some(words(&["c", "a", "b", "d"])));
    assert_eq!(stepped_in_a_click(&base, Product::Claude, "a", false, &shown).unwrap(), Some(words(&["c", "b", "a", "d"])));
    let dropped = moved_in_a_click(&base, Product::Claude, "d", "a", &shown).unwrap();
    assert_eq!(dropped, Some(words(&["c", "b", "d", "a"])), "`d` on its upper neighbour `a` is a step up");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn the_rotation_takes_the_accounts_in_the_order_that_was_put_and_so_does_switch_account() {
    let base = stand("accounts-order-rotation", &["a", "b", "c", "d"], Some("a"));
    let next = |base: &Path| another_ready_profile_in(base, Product::Claude, NOW).map(|info| info.profile);
    assert_eq!(next(&base).as_deref(), Some("b"), "by the names: the one after `a`");
    put(&base, &["a", "c", "b", "d"]);
    assert_eq!(next(&base).as_deref(), Some("c"), "in the order put: `c` is after `a`");
    // At a limit the rotation goes `c`, then `b`, then `d`; each is written off as it is left, and the last has no one left to go to.
    let hop = |from: &str| rotate_on_limit_in(&base, Product::Claude, from, NOW).unwrap().map(|info| info.profile);
    assert_eq!(hop("a").as_deref(), Some("c"));
    assert_eq!(hop("c").as_deref(), Some("b"));
    assert_eq!(hop("b").as_deref(), Some("d"));
    assert_eq!(hop("d"), None, "`a`, `c` and `b` are out");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn an_account_made_after_the_order_was_put_and_a_folder_found_on_disk_stand_after_the_ones_the_order_has() {
    let base = stand("accounts-order-late", &["a", "b", "c"], None);
    put(&base, &["c", "a", "b"]);
    add_in_a_click(&base, Product::Claude, "aa", NOW).unwrap();
    for found in ["zz", "mm"] {
        std::fs::create_dir_all(profile_dir_in(&base, Product::Claude, found)).unwrap();
    }
    assert_eq!(names(&base), ["c", "a", "b", "aa", "mm", "zz"], "the ones the order does not have come last, in the order of their names");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_rename_keeps_the_place_of_the_account_a_removal_leaves_it_and_an_account_made_again_comes_last() {
    let base = stand("accounts-order-upkeep", &["a", "b", "c", "d"], Some("b"));
    put(&base, &["d", "b", "a", "c", "ghost"]);
    assert_eq!(names(&base), ["d", "b", "a", "c"], "a name that is no account is passed over");
    rename_in_a_click(&base, Product::Claude, "b", "ghost", NOW).unwrap();
    assert_eq!(names(&base), ["d", "ghost", "a", "c"], "`b` keeps its place under its new name, and the name the order had of an account that is no more is let go of");
    rename_in_a_click(&base, Product::Claude, "a", "A", NOW).unwrap();
    assert_eq!(names(&base), ["d", "ghost", "A", "c"], "the letters of a name alone are a rename too");
    remove_in_a_click(&base, Product::Claude, "d").unwrap();
    assert_eq!(names(&base), ["ghost", "A", "c"]);
    add_in_a_click(&base, Product::Claude, "d", NOW).unwrap();
    assert_eq!(names(&base), ["ghost", "A", "c", "d"], "an account made with the name of one that was removed does not take its place back");
    assert!(is_ordered_in(&base, Product::Claude));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn the_order_is_what_the_store_holds_so_a_new_start_reads_it_as_it_was_left() {
    let base = stand("accounts-order-restart", &["a", "b", "c"], Some("b"));
    moved_in_a_click(&base, Product::Claude, "c", "a", &words(&["a", "b", "c"])).unwrap();
    let kept: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(state_file(&base)).unwrap()).unwrap();
    assert_eq!(kept["products"]["claude"]["order"], serde_json::json!(["c", "a", "b"]));
    assert_eq!(kept["products"]["claude"]["active"], "b", "the account in use and the order are two things, and the store keeps both");
    // A new process has nothing in memory: what it reads is the file.
    assert_eq!(names(&base), ["c", "a", "b"]);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn an_order_in_the_file_that_names_accounts_that_are_not_there_or_not_names_or_twice_is_read_for_the_names_that_are_there_once() {
    let base = stand("accounts-order-hostile", &["a", "b", "c"], None);
    let file = state_file(&base);
    let mut store: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    store["products"]["claude"]["order"] = serde_json::json!(["ghost", "c", "../x", " b ", "c", "a", "", "b"]);
    std::fs::write(&file, serde_json::to_string(&store).unwrap()).unwrap();
    assert_eq!(names(&base), ["c", "a", "b"]);
    // The next move writes a clean one.
    stepped_in_a_click(&base, Product::Claude, "b", true, &[]).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains("ghost") && !text.contains("../x"), "{text}");
    assert_eq!(names(&base), ["c", "b", "a"]);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_move_is_made_by_name_on_the_order_the_store_has_now_so_a_list_that_is_stale_never_moves_the_wrong_account() {
    let base = stand("accounts-order-stale", &["a", "b", "c", "d"], None);
    put(&base, &["a", "b", "c", "d"]);
    let seen = words(&["a", "b", "c", "d"]);
    // Another window put `d` at the top while this page still shows `a`, `b`, `c`, `d`.
    moved_in_a_click(&base, Product::Claude, "d", "a", &seen).unwrap();
    assert_eq!(names(&base), ["d", "a", "b", "c"]);
    // By the places the stale page shows, `a` on `c` would be `b`, `c`, `a`, `d`; by the names and the order the store has, it is this.
    assert_eq!(moved_in_a_click(&base, Product::Claude, "a", "c", &seen).unwrap(), Some(words(&["d", "b", "c", "a"])));
    // An account that was renamed or taken away in the meantime is no account by the name the page has: nothing moves, and nothing is written.
    rename_in_a_click(&base, Product::Claude, "b", "bee", NOW).unwrap();
    remove_in_a_click(&base, Product::Claude, "c").unwrap();
    let before = std::fs::read_to_string(state_file(&base)).unwrap();
    assert_eq!(moved_in_a_click(&base, Product::Claude, "b", "d", &seen).unwrap(), None);
    assert_eq!(moved_in_a_click(&base, Product::Claude, "d", "c", &seen).unwrap(), None);
    assert_eq!(std::fs::read_to_string(state_file(&base)).unwrap(), before);
    assert_eq!(names(&base), ["d", "bee", "a"]);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_move_whose_store_cannot_be_written_is_told_and_leaves_the_order_as_it_was() {
    let base = stand("accounts-order-unwritable", &["a", "b", "c"], None);
    moved_in_a_click(&base, Product::Claude, "c", "a", &words(&["a", "b", "c"])).unwrap();
    let file = state_file(&base);
    let kept = std::fs::read_to_string(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    std::fs::create_dir(&file).unwrap();
    let why = moved_in_a_click(&base, Product::Claude, "b", "c", &words(&["c", "a", "b"])).unwrap_err();
    assert!(why.contains("accounts.json"), "{why}");
    std::fs::remove_dir(&file).unwrap();
    std::fs::write(&file, &kept).unwrap();
    assert_eq!(names(&base), ["c", "a", "b"]);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn the_accounts_go_back_to_the_order_of_their_names_when_the_order_is_let_go_of() {
    let base = stand("accounts-order-reset", &["a", "b", "c"], None);
    assert_eq!(reset_in_a_click(&base, Product::Claude), Ok(false), "nothing was put, nothing to let go of");
    put(&base, &["c", "b", "a"]);
    assert_eq!(names(&base), ["c", "b", "a"]);
    assert_eq!(reset_in_a_click(&base, Product::Claude), Ok(true));
    assert_eq!(names(&base), ["a", "b", "c"]);
    assert!(!std::fs::read_to_string(state_file(&base)).unwrap().contains("\"order\""));
    assert_eq!(reset_in_a_click(&base, Product::Claude), Ok(false));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn the_accounts_of_each_agent_are_put_in_an_order_of_their_own() {
    let base = stand("accounts-order-agents", &["a", "b", "c"], None);
    for name in ["a", "b", "c"] {
        add_in_a_click(&base, Product::Codex, name, NOW).unwrap();
    }
    moved_in_a_click(&base, Product::Claude, "c", "a", &words(&["a", "b", "c"])).unwrap();
    assert_eq!(names(&base), ["c", "a", "b"]);
    let codex: Vec<String> = list_in(&base, Some(Product::Codex), NOW).into_iter().map(|info| info.profile).collect();
    assert_eq!(codex, ["a", "b", "c"], "the other agent's accounts have the order of their names");
    assert!(is_ordered_in(&base, Product::Claude) && !is_ordered_in(&base, Product::Codex));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn an_order_moves_no_project_and_no_account_in_use_and_a_project_stays_on_its_account_at_a_limit() {
    let base = stand("accounts-order-project", &["a", "b", "c"], Some("b"));
    let acme = kit::folder("accounts-order-project-acme");
    use_for_project_in(&base, Product::Claude, &acme, Some("c")).unwrap();
    moved_in_a_click(&base, Product::Claude, "c", "a", &words(&["a", "b", "c"])).unwrap();
    assert_eq!(names(&base), ["c", "a", "b"]);
    let dir = |name: &str| profile_dir_in(&base, Product::Claude, name);
    assert_eq!(active_env_in(&base, Product::Claude, NOW).map(|(_, dir)| dir), Some(dir("b")), "the account in use is the account in use");
    assert_eq!(active_env_for_in(&base, Product::Claude, Some(&acme), NOW).map(|(_, dir)| dir), Some(dir("c")), "the project is on the account it was given, first");
    assert_eq!(projects_in(&base, Product::Claude), vec![(acme.clone(), "c".to_string())]);
    // A limit met in the project is its account's: noted there, and nothing is moved or offered for it.
    let noted = note_limit_of_project_in(&base, Product::Claude, Some(&acme), Some("c"), "HTTP 429: rate_limit_error", NOW);
    assert_eq!(noted, Some(("c".to_string(), None)));
    assert!(another_ready_profile_for_in(&base, Product::Claude, Some(&acme), NOW).is_none(), "`Switch account` does not move a project");
    // A folder in no project is on the account in use, `b`, and its next is the first ready one after it in the order: `c` is out now, so `a`.
    let elsewhere = kit::folder("accounts-order-project-elsewhere");
    let other = another_ready_profile_for_in(&base, Product::Claude, Some(&elsewhere), NOW).map(|info| info.profile);
    assert_eq!(other.as_deref(), Some("a"));
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_dir_all(&acme);
    let _ = std::fs::remove_dir_all(&elsewhere);
}

#[test]
fn moves_made_at_the_same_time_are_made_one_after_the_other_and_no_account_is_lost() {
    let base = stand("accounts-order-threads", &["a", "b", "c", "d", "e"], None);
    let handles: Vec<_> = (0..6)
        .map(|n| {
            let base = base.clone();
            std::thread::spawn(move || {
                for step in 0..4 {
                    let name = ["a", "b", "c", "d", "e"][(n + step) % 5];
                    stepped_in_a_click(&base, Product::Claude, name, n % 2 == 0, &[]).unwrap();
                }
            })
        })
        .collect();
    for handle in handles {
        handle.join().unwrap();
    }
    let mut left = names(&base);
    left.sort();
    assert_eq!(left, ["a", "b", "c", "d", "e"], "every account is still there, once");
    let _ = std::fs::remove_dir_all(&base);
}
