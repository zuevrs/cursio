//! A rule is READ in the window (`build195_customize_heard_and_read`, h1): the row of a rule opens under itself and its `Open file` asks the window for the
//! rule's file, which the window shows in its own read-only viewer (`SettingsEvent::OpenPath`, taken by `shell.rs`: the one door of every row of Customize).
//! Nothing is written and there is no editor: the opened row has no control that changes a rule. The home that the view looks at is a folder that the test made.

use super::tests::Stand;
use super::*;
use crate::settings_ui::window_tests::{click, drawn, said, settings_window};
use gpui_kit::TestAppContext;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

#[gpui_kit::test]
fn a_rule_is_read_in_the_window_by_the_open_file_of_its_row_which_asks_for_the_file_and_writes_nothing(cx: &mut TestAppContext) {
    let stand = Stand::new("rule-read");
    stand.file(".claude/CLAUDE.md", "Be brief.\n");
    let (_guard, handle, view) = settings_window(cx, Page::Customize, &Config::default());
    cx.background_executor.run_until_parked();
    drawn(cx, handle);
    click(cx, handle, "customize-pill-rules");
    let boxes = drawn(cx, handle);
    assert!(said(cx, &view).contains("customize rules: 1 ("), "{}", said(cx, &view));
    let asked: Rc<RefCell<Vec<PathBuf>>> = Rc::default();
    let heard = asked.clone();
    let _listening = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &SettingsEvent, _| {
            if let SettingsEvent::OpenPath(path) = event {
                heard.borrow_mut().push(path.clone());
            }
        })
    });
    let row: &'static str = Box::leak(boxes.0.keys().find(|name| name.starts_with("customize-row-rules-")).expect("the rule has a row").clone().into_boxed_str());
    click(cx, handle, row);
    let boxes = drawn(cx, handle);
    assert!(boxes.has("customize-open-file"), "the opened row has Open file: {:?}", boxes.0.keys().collect::<Vec<_>>());
    assert!(!boxes.0.keys().any(|name| name.ends_with("-do")), "nothing in the row changes a rule: {:?}", boxes.0.keys().collect::<Vec<_>>());
    click(cx, handle, "customize-open-file");
    let asked = asked.borrow();
    assert_eq!(asked.len(), 1, "one ask for one press: {asked:?}");
    assert!(asked[0].ends_with(".claude/CLAUDE.md"), "the rule's own file: {:?}", asked[0]);
    assert_eq!(std::fs::read_to_string(&asked[0]).expect("the rule is still there"), "Be brief.\n", "asking for it wrote nothing");
}
