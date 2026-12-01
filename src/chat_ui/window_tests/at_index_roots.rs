//! The files of the folder where the agent works are looked for once, away from the keys, when the first `@` is typed (`want_index`), and the symbols of its source when the first
//! `@symbol:` is (`want_symbols`): what comes back from a look at a folder that was left while it went on is not what the folder that is wanted now has. No agent runs.

use super::*;
use std::sync::Arc;

#[gpui_kit::test]
fn the_files_looked_for_in_a_folder_that_was_left_meanwhile_are_not_taken_for_the_files_of_the_next_one(cx: &mut TestAppContext) {
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let (first, second) = (crate::testkit::scratch::fresh("index-first"), crate::testkit::scratch::fresh("index-second"));
    std::fs::write(first.join("only_in_first.rs"), "pub fn one() {}\n").unwrap();
    std::fs::write(second.join("only_in_second.rs"), "pub fn two() {}\n").unwrap();
    // The look at the first folder is going on when the Thread's folder turns out to be the second.
    view.update(cx, |view, cx| {
        view.want_index(&first, cx);
        view.want_index(&second, cx);
    });
    cx.run_until_parked();
    let (indexed_for, index) = cx.update(|cx| {
        let view = view.read(cx);
        (view.indexed_for.clone(), view.index.as_ref().map(|files| files.to_vec()))
    });
    assert_eq!(indexed_for.as_deref(), Some(second.as_path()), "the files that stand are the ones of the folder that is wanted: {index:?}");
    assert_eq!(index, Some(vec!["only_in_second.rs".to_string()]), "and they are its own, not the ones of the folder that was left");
}

#[gpui_kit::test]
fn the_symbols_read_in_a_folder_that_was_left_meanwhile_are_not_taken_for_the_symbols_of_the_next_one(cx: &mut TestAppContext) {
    let (_guard, _handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let (first, second) = (crate::testkit::scratch::fresh("symbols-first"), crate::testkit::scratch::fresh("symbols-second"));
    std::fs::write(first.join("one.rs"), "pub fn only_in_first() {}\n").unwrap();
    std::fs::write(second.join("two.rs"), "pub fn only_in_second() {}\n").unwrap();
    // The symbols of the first folder are being read when the Thread's folder turns out to be the second, whose files are known by then.
    view.update(cx, |view, cx| {
        view.index = Some(Arc::new(vec!["one.rs".to_string()]));
        view.indexed_for = Some(first.clone());
        view.want_symbols(&first, cx);
        view.index = Some(Arc::new(vec!["two.rs".to_string()]));
        view.indexed_for = Some(second.clone());
        view.want_symbols(&second, cx);
    });
    cx.run_until_parked();
    let (symbols_for, names) = cx.update(|cx| {
        let view = view.read(cx);
        (view.mentions.symbols_for.clone(), view.mentions.symbols.as_ref().map(|found| found.iter().map(|symbol| symbol.name.clone()).collect::<Vec<_>>()))
    });
    assert_eq!(symbols_for.as_deref(), Some(second.as_path()), "the symbols that stand are the ones of the folder that is wanted: {names:?}");
    assert_eq!(names, Some(vec!["only_in_second".to_string()]), "and they are its own, not the ones of the folder that was left");
}
