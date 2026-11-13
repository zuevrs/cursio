//! The chip that says where the work of a new Thread runs (`isolation`, `design27_new_task_as_a_chip`) as rules and words: when the row over the field has
//! it, what it says and what the menu behind it tells. The chip and its menu drawn are `window_tests/isolation_chip.rs`.

use crate::chat_ui::isolation::{folder_note, stands, worktree_note};
use crate::chat_ui::{Isolation, IsolationMaking};

fn project(worktree: bool, base: usize) -> Isolation {
    Isolation {
        project: "alpha".into(),
        worktree,
        bases: vec!["main".into(), "dev".into()],
        base,
        making: None,
        kept_in: Some("~/code/alpha-worktrees".into()),
        fixed: false,
        says_copy: false,
    }
}

#[test]
fn a_pane_with_room_has_the_chip_for_both_ways_and_a_small_one_only_for_what_is_not_the_usual() {
    assert!(stands(&project(false, 0), false) && stands(&project(true, 0), false), "a pane with room draws it whatever is chosen");
    assert!(!stands(&project(false, 0), true), "a Small pane has one line for the folder, the place and the agent: a Thread in the folder itself is what every Thread is");
    assert!(stands(&project(true, 0), true), "a worktree that is chosen is said even there");
    let mut making = project(false, 0);
    making.making = Some(IsolationMaking { words: "Making the worktree".into(), stopping: false });
    assert!(stands(&making, true), "and so is a worktree that is being made");
}

#[test]
fn the_chip_says_this_folder_or_new_worktree_and_names_the_branch_that_is_chosen() {
    assert_eq!(project(false, 0).words(), "This folder");
    assert_eq!(project(true, 0).words(), "New worktree");
    assert_eq!(project(true, 1).base_name(), Some("dev"));
    assert_eq!(project(true, 9).base_name(), None, "a place that is not in the list names no branch");
}

#[test]
fn the_notes_of_the_menu_say_where_the_work_ends_up_and_what_the_worktree_is_made_from() {
    assert_eq!(folder_note("alpha"), "Works in alpha itself: what it changes lands in your folder");
    assert_eq!(worktree_note(Some("main")), "A branch and a folder of its own, made from main");
    assert_eq!(worktree_note(None), "A branch and a folder of its own");
}
