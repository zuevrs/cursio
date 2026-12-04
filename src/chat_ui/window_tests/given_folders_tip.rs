//! The tip of the Thread's path (the chain in the foot) names the folders that the Thread was started with besides its own (`Add folder…`, `given_folders.rs`), after the rest of the tip, and says nothing of them
//! where there are none. What the words are is the window's and nothing here pins them: the tip with folders is the tip without them and one part more that carries each folder's name. No agent runs.

use super::*;
use crate::chat_ui::branch_chip::WhereNow;
use std::rc::Rc;

fn hello() -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: "/w".into(), ready: true, session: Some("s-tip".into()) }
}

/// The tip of the chain as the Thread has it after a frame drawn with its folder as it is now.
fn tip(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> String {
    cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
    view.read_with(cx, |view, cx| view.where_tip(cx)).expect("a Thread whose window says where its folder stands has a chain")
}

#[gpui_kit::test]
fn the_tip_names_the_folders_the_thread_was_started_with_after_the_rest_and_says_nothing_where_there_are_none(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![hello()]);
    view.update(cx, |view, _| view.set_where_source(Rc::new(|_: &gpui_kit::App| Some(WhereNow::default()))));
    let plain = tip(cx, handle, &view);
    assert!(!plain.contains("docs") && !plain.contains("tools"), "{plain}");
    terminal.update(cx, |terminal, _| terminal.given_folders = vec![PathBuf::from("/w/docs"), PathBuf::from("/w/tools")]);
    let with = tip(cx, handle, &view);
    assert!(with.starts_with(&plain), "what the tip said stays where it was: {with} after {plain}");
    assert!(with.len() > plain.len() && with.contains("docs") && with.contains("tools"), "{with}");
    // Two folders that end in the same word are told apart by their paths.
    terminal.update(cx, |terminal, _| terminal.given_folders = vec![PathBuf::from("/a/docs"), PathBuf::from("/b/docs")]);
    let alike = tip(cx, handle, &view);
    assert!(alike.contains("/a/docs") && alike.contains("/b/docs"), "{alike}");
    // They go when the Thread's own list does: a pane that was given none says none.
    terminal.update(cx, |terminal, _| terminal.given_folders.clear());
    assert_eq!(tip(cx, handle, &view), plain);
}
