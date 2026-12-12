//! The one line that says what a kind of thing is, where it lives and who made it: which kinds have one, and that a list with rows says it under its rows while an empty list says
//! it in its own block, once. What the line says is asked of `kind_line`, so that a change of the words changes no test.

use super::*;
use crate::settings_ui::window_tests::{click, drawn, said, settings_window};
use gpui_kit::TestAppContext;

#[test]
fn five_kinds_say_what_they_are_and_rules_and_plugins_do_not() {
    let with: Vec<Sort> = Sort::ALL.into_iter().filter(|sort| kind_line(*sort).is_some()).collect();
    assert_eq!(with, [Sort::Skills, Sort::Servers, Sort::Commands, Sort::Hooks, Sort::Subagents]);
    for sort in with {
        let line = kind_line(sort).unwrap();
        assert!(!line.trim().is_empty() && !line.contains('\n'), "{sort:?}: it is one line: {line:?}");
    }
}

#[gpui_kit::test]
fn the_line_is_under_a_list_that_has_rows_and_not_in_a_list_that_has_none(cx: &mut TestAppContext) {
    let stand = Stand::new("kind-line");
    stand.skill(".claude", "review", "Reads a change");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-kind-line"), "the list of skills has a row, and says what a skill is");
    let seen = said(cx, &view);
    assert!(seen.contains(&format!("customize kind: {}\n", kind_line(Sort::Skills).unwrap())), "{seen}");
    // A list with no rows says what the kind is in its own block, and not twice.
    click(cx, handle, "customize-pill-servers");
    let boxes = drawn(cx, handle);
    assert!(!boxes.has("customize-kind-line"), "the empty list of servers has its own words");
    drop(stand);
}
