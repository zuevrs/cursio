//! The third way of the chip's menu, a worktree on a branch that is there already (b2988): its row stands only where the project has a branch to be on, the branches are listed
//! under it while it is chosen (in place of the branches to start a new one from), and a press on a row asks the window for it.

use super::edit_and_revert::click_named;
use super::isolation_chip::{a_project, drawn, listen, thread_with};
use super::*;

/// What the window would say of a project that has two branches a worktree can be on, one that is here and one that only the remote has.
fn with_branches(existing: bool) -> Isolation {
    Isolation {
        existing,
        branches: vec![IsolationBranch { name: "feature/room".into(), remote: false }, IsolationBranch { name: "feature/far".into(), remote: true }],
        branch: 0,
        ..a_project(true)
    }
}

/// The names that the open menu draws, after the chip was pressed.
fn menu_names(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    cx.update_window(handle, |_, window, cx| {
        let _ = drawn(window, cx, 900.0, 700.0);
        click_named(window, cx, "chat-isolation");
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let mut names: Vec<String> = drawn(window, cx, 900.0, 700.0).keys().filter(|name| name.starts_with("chat-isolation")).cloned().collect();
        names.sort();
        names
    })
    .unwrap()
}

#[gpui_kit::test]
fn a_project_with_no_other_branch_has_the_two_ways_and_no_third(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view, _said) = thread_with(cx, Some(a_project(true)));
    let names = menu_names(cx, handle);
    assert!(names.contains(&"chat-isolation-folder".to_string()) && names.contains(&"chat-isolation-worktree".to_string()), "{names:?}");
    assert!(!names.contains(&"chat-isolation-existing".to_string()), "there is no branch to be on: {names:?}");
}

#[gpui_kit::test]
fn a_project_with_branches_has_the_third_way_and_lists_them_only_once_it_is_chosen(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view, _said) = thread_with(cx, Some(with_branches(false)));
    let names = menu_names(cx, handle);
    assert!(names.contains(&"chat-isolation-existing".to_string()), "{names:?}");
    assert!(!names.contains(&"chat-isolation-on".to_string()), "its branches are listed once it is chosen: {names:?}");
}

#[gpui_kit::test]
fn the_branches_are_listed_while_the_third_way_is_chosen_in_place_of_the_ones_to_start_from_and_a_press_asks_for_one(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view, said) = thread_with(cx, Some(with_branches(false)));
    let (heard, _listening) = listen(&view, cx);
    let names = menu_names(cx, handle);
    assert!(names.contains(&"chat-isolation-from".to_string()), "a new worktree lists the branches to start from: {names:?}");
    heard.borrow_mut().retain(|choice| *choice != IsolationChoice::Look);
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-isolation-existing")).unwrap();
    cx.run_until_parked();
    assert_eq!(heard.borrow().as_slice(), [IsolationChoice::Existing], "a press on the row asks the window for it");

    *said.borrow_mut() = Some(with_branches(true));
    let names = menu_names(cx, handle);
    assert!(names.contains(&"chat-isolation-on".to_string()), "the list has its label: {names:?}");
    assert!(names.contains(&"chat-isolation-branch-feature-room".to_string()) && names.contains(&"chat-isolation-branch-feature-far".to_string()), "a row for each branch: {names:?}");
    assert!(!names.contains(&"chat-isolation-from".to_string()), "a branch that is there is not a place to start a new one from: {names:?}");
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-isolation-branch-feature-far")).unwrap();
    cx.run_until_parked();
    assert_eq!(heard.borrow().last(), Some(&IsolationChoice::Branch(1)));
}
