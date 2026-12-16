//! The prompt bar of a pane writes its words at a pause in the typing, and the pause goes with the bar. A pane that closes the bar (Escape, or the command that turns it off) before the pause is
//! over writes what was typed in the last moments as the bar goes; a bar that wrote its words already, or that nothing was typed in, is closed as it was and writes nothing.

use super::*;
use crate::probe::WindowGuard;
use crate::scrollsave;
use crate::session::Session;
use crate::testkit::wire::pane_info_for_test;
use crate::theme::Appearance;
use crate::workspace::prompt_bar::PromptBar;
use crate::wire::PaneInfo;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// The pane `id` in `folder` that nothing runs in, and the window that holds its view.
fn pane(cx: &mut TestAppContext, id: u32, folder: &str) -> (WindowGuard, AnyWindowHandle, Entity<TerminalView>) {
    let guard = crate::probe::lock_window();
    let session = Session::connect(false).expect("a server inside the test");
    session.close();
    let info = PaneInfo { cwd: Some(folder.into()), ..pane_info_for_test(id) };
    let theme = Theme::new(Appearance::Dark);
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::attach(&session, &info, theme.term, cx)));
    session.unregister(id);
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| cx.new(|cx| TerminalView::new(terminal.clone(), theme, px(13.0), window, cx))).expect("a window")
    });
    (guard, handle, view)
}

/// The bar of the pane, opened as the command opens it.
fn open_bar(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<TerminalView>) -> Entity<PromptBar> {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.toggle_prompt_bar(window, cx))).expect("the window is open");
    cx.update(|cx| view.read(cx).prompt_bar.clone().expect("the bar is open"))
}

/// The words are typed into the bar as a keystroke leaves them: the pause in the typing is running, and nothing is written until it is over.
fn type_into(cx: &mut TestAppContext, handle: AnyWindowHandle, bar: &Entity<PromptBar>, words: &str) {
    cx.update_window(handle, |_, window, cx| bar.update(cx, |bar, cx| bar.typed_apart(words, window, cx))).expect("the window is open");
}

/// The bar is closed as Escape closes it and as the command that turns it off does.
fn close_bar(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<TerminalView>) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.close_prompt_bar(window, cx))).expect("the window is open");
}

/// A long while of quiet: every pause in the typing is over, and what it asked of the thread of the drafts is on the disk.
fn quiet(cx: &mut TestAppContext) {
    cx.executor().advance_clock(std::time::Duration::from_secs(5));
    cx.run_until_parked();
}

fn under(drafts: &std::path::Path, key: &str) -> Option<String> {
    scrollsave::read_draft_in(drafts, &[key.to_string()])
}

#[gpui_kit::test]
fn closing_the_bar_before_its_pause_is_over_writes_the_words_that_were_typed_last(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("view-prompt-close");
    let (_guard, handle, view) = pane(cx, 88, "/w-view-prompt-close");
    let bar = open_bar(cx, handle, &view);
    type_into(cx, handle, &bar, "git log --onelin");
    assert_eq!(under(drafts.path(), "prompt-pane:88"), None, "the pause is not over: nothing is written while it runs");
    close_bar(cx, handle, &view);
    assert!(cx.update(|cx| view.read(cx).prompt_bar.is_none()), "the bar is closed");
    assert_eq!(under(drafts.path(), "prompt-pane:88").as_deref(), Some("git log --onelin"), "the words did not go with the bar");
    assert_eq!(under(drafts.path(), "prompt-cwd:/w-view-prompt-close").as_deref(), Some("git log --onelin"), "they are kept for the folder as well");
    // The pause of the bar that is gone asks nothing after it.
    quiet(cx);
    assert_eq!(under(drafts.path(), "prompt-pane:88").as_deref(), Some("git log --onelin"));
}

#[gpui_kit::test]
fn closing_a_bar_whose_words_are_written_leaves_the_draft_as_it_is(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("view-prompt-close-written");
    let (_guard, handle, view) = pane(cx, 87, "/w-view-prompt-close-written");
    let bar = open_bar(cx, handle, &view);
    type_into(cx, handle, &bar, "make check");
    quiet(cx);
    assert_eq!(under(drafts.path(), "prompt-pane:87").as_deref(), Some("make check"), "the pause wrote the words");
    // What stands on the disk now is not for a bar with no pause to write over.
    scrollsave::write_draft_in(drafts.path(), &["prompt-pane:87".to_string()], "words that came after").unwrap();
    close_bar(cx, handle, &view);
    assert_eq!(under(drafts.path(), "prompt-pane:87").as_deref(), Some("words that came after"), "a bar with no pause waiting writes nothing as it closes");
}

#[gpui_kit::test]
fn a_bar_that_nothing_was_typed_in_leaves_no_draft_when_it_is_closed(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("view-prompt-close-empty");
    let (_guard, handle, view) = pane(cx, 86, "/w-view-prompt-close-empty");
    open_bar(cx, handle, &view);
    close_bar(cx, handle, &view);
    quiet(cx);
    assert_eq!(under(drafts.path(), "prompt-pane:86"), None);
    assert_eq!(under(drafts.path(), "prompt-cwd:/w-view-prompt-close-empty"), None);
    assert!(!scrollsave::drafts_folder(drafts.path()).exists(), "no folder of drafts was made for it");
}
