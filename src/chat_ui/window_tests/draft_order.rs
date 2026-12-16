//! What the draft of a Thread is on the disk after quick edits, a clear, a draft put aside with Control-S, a write that the disk refuses, and a close that comes before the pause in the typing is over.
//! The pause writes what the field holds when it is over (`ChatView::draft_touch`) by the thread of the drafts, which keeps the order of what it is asked; whatever else saves (a clear, Control-S, a
//! close) goes after everything that was asked before it. So the disk follows the view: when the typing and the pauses are over it holds what the field and the slot hold, and a save that came late
//! does not bring back what a newer step took away. The order inside the thread of the drafts is in `scrollsave/later_order_tests.rs`. No agent runs, and the folder of the drafts is the test's own.

use super::draft_stash::{field, in_the_field, key, on_a_link};
use super::menus_and_slash::write_and_send;
use super::*;
use crate::scrollsave::{self, ChatDraft};
use std::time::Duration;

/// A keystroke as the field takes it: the words are in the field and the pause in the typing is running. Nothing is written until it is over.
fn keystroke(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.typed_apart(words, window, cx))).unwrap();
}

/// A long while of quiet: every pause in the typing is over, and what it asked of the thread of the drafts is on the disk.
fn quiet(cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_secs(5));
    cx.run_until_parked();
}

/// What the disk has of the Thread's draft, under every key that the Thread writes it by.
fn on_disk(cx: &mut TestAppContext, drafts: &Path, view: &Entity<ChatView>) -> Option<ChatDraft> {
    let keys = cx.update(|cx| view.read(cx).draft_keys_all(cx));
    scrollsave::read_chat_draft_in(drafts, &keys)
}

fn words_on_disk(cx: &mut TestAppContext, drafts: &Path, view: &Entity<ChatView>) -> Option<String> {
    on_disk(cx, drafts, view).map(|draft| draft.text)
}

/// How many files the folder of the drafts holds, whatever their keys.
fn files(drafts: &Path) -> usize {
    std::fs::read_dir(scrollsave::drafts_folder(drafts)).map_or(0, |files| files.count())
}

/// The pauses are let run, and then the disk is what the view holds now (the reference of the step is `expect`, in words).
fn follows(cx: &mut TestAppContext, drafts: &Path, view: &Entity<ChatView>, step: &str, expect: Option<&str>) {
    quiet(cx);
    let held = cx.update(|cx| view.read(cx).draft_now(cx));
    let held = if held.is_empty() { None } else { Some(held.text) };
    let disk = words_on_disk(cx, drafts, view);
    assert_eq!(disk, held, "{step}: the disk is not what the view holds");
    assert_eq!(disk.as_deref(), expect, "{step}: not the words that the step leaves");
}

#[gpui_kit::test]
fn a_message_sent_before_the_pause_is_over_leaves_no_draft_and_the_next_words_are_kept(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-order-sent");
    let (_guard, handle, view) = in_the_field(cx, "Claude Code");
    keystroke(cx, handle, &view, "the words that are sent");
    assert_eq!(words_on_disk(cx, drafts.path(), &view), None, "the pause is not over: nothing is written while it runs");
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "the words that are sent", window, cx)).unwrap();
    assert_eq!(said_so(), [chat::Input::Say { text: "the words that are sent".into(), files: Vec::new() }], "the message was said");
    quiet(cx);
    assert_eq!(words_on_disk(cx, drafts.path(), &view), None, "the words of a message that was sent do not come back from the pause that was running");
    assert_eq!(files(drafts.path()), 0, "and no file of them is left");
    keystroke(cx, handle, &view, "the next message");
    quiet(cx);
    assert_eq!(words_on_disk(cx, drafts.path(), &view).as_deref(), Some("the next message"), "the words that come after are kept");
}

#[gpui_kit::test]
fn a_field_that_is_cleared_between_two_edits_keeps_the_words_of_the_last_edit_only(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-order-clear");
    let (_guard, handle, view) = in_the_field(cx, "Claude Code");
    keystroke(cx, handle, &view, "first thought");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.clear_field(window, cx))).unwrap();
    assert_eq!(words_on_disk(cx, drafts.path(), &view), None, "the clear is on the disk at once");
    keystroke(cx, handle, &view, "second thought");
    quiet(cx);
    assert_eq!(words_on_disk(cx, drafts.path(), &view).as_deref(), Some("second thought"), "the words of the first edit did not come back, the words of the last are kept");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.clear_field(window, cx))).unwrap();
    quiet(cx);
    assert_eq!(words_on_disk(cx, drafts.path(), &view), None, "a clear that comes last is the last word");
    assert_eq!(files(drafts.path()), 0);
}

#[gpui_kit::test]
fn words_that_a_person_deletes_to_nothing_leave_no_draft_when_the_pause_is_over(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-order-deleted");
    let (_guard, handle, view) = in_the_field(cx, "Claude Code");
    keystroke(cx, handle, &view, "a few words");
    quiet(cx);
    assert_eq!(words_on_disk(cx, drafts.path(), &view).as_deref(), Some("a few words"), "an ordinary pause writes the words");
    keystroke(cx, handle, &view, "");
    quiet(cx);
    assert_eq!(words_on_disk(cx, drafts.path(), &view), None, "an empty field is no draft");
    assert_eq!(files(drafts.path()), 0);
}

#[gpui_kit::test]
fn a_draft_put_aside_with_control_s_is_on_the_disk_at_each_step_and_no_pause_brings_an_older_one_back(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-order-aside");
    let (_guard, handle, view) = in_the_field(cx, "Claude Code");
    // The key comes while the pause of the typing is still running: the draft is saved at once, with the slot in it, and the pause asks nothing that undoes it.
    keystroke(cx, handle, &view, "first draft");
    key(cx, handle, "ctrl-s");
    assert_eq!(field(cx, &view), "", "the field is empty");
    assert_eq!(words_on_disk(cx, drafts.path(), &view).as_deref(), Some("first draft"), "the draft put aside is on the disk with no pause to wait for");
    quiet(cx);
    assert_eq!(words_on_disk(cx, drafts.path(), &view).as_deref(), Some("first draft"), "and the pause that was running does not take it away or write it twice");
    // A second draft joins the first, again before its pause is over.
    keystroke(cx, handle, &view, "second draft");
    key(cx, handle, "ctrl-s");
    assert_eq!(words_on_disk(cx, drafts.path(), &view).as_deref(), Some("first draft\n\nsecond draft"));
    // The key on the empty field brings both back, and the disk has them as the field's own.
    key(cx, handle, "ctrl-s");
    assert_eq!(field(cx, &view), "first draft\n\nsecond draft");
    quiet(cx);
    assert_eq!(words_on_disk(cx, drafts.path(), &view).as_deref(), Some("first draft\n\nsecond draft"));
    // The typing goes on from there, and the next pause writes the new words.
    keystroke(cx, handle, &view, "first draft\n\nsecond draft, and more");
    quiet(cx);
    assert_eq!(words_on_disk(cx, drafts.path(), &view).as_deref(), Some("first draft\n\nsecond draft, and more"));
}

#[gpui_kit::test]
fn the_disk_follows_the_view_through_a_short_script_of_edits_clears_and_drafts_put_aside(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-order-script");
    let (_guard, handle, view) = in_the_field(cx, "Claude Code");
    let clear = |cx: &mut TestAppContext| cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.clear_field(window, cx))).unwrap();
    // Every step is made with the pause of the one before it still running, then the pauses are let run: the words that the step leaves are the reference, written out.
    keystroke(cx, handle, &view, "a");
    keystroke(cx, handle, &view, "ab");
    follows(cx, drafts.path(), &view, "two keys", Some("ab"));
    clear(cx);
    follows(cx, drafts.path(), &view, "the clear", None);
    keystroke(cx, handle, &view, "c");
    key(cx, handle, "ctrl-s");
    follows(cx, drafts.path(), &view, "put aside", Some("c"));
    keystroke(cx, handle, &view, "d");
    follows(cx, drafts.path(), &view, "typed with a draft aside", Some("c\n\nd"));
    key(cx, handle, "ctrl-s");
    follows(cx, drafts.path(), &view, "a second draft aside", Some("c\n\nd"));
    key(cx, handle, "ctrl-s");
    assert_eq!(field(cx, &view), "c\n\nd", "both are back in the field");
    follows(cx, drafts.path(), &view, "brought back", Some("c\n\nd"));
    cx.update_window(handle, |_, window, cx| write_and_send(&view, "c\n\nd", window, cx)).unwrap();
    follows(cx, drafts.path(), &view, "sent", None);
    keystroke(cx, handle, &view, "e");
    keystroke(cx, handle, &view, "ef");
    follows(cx, drafts.path(), &view, "typing after the send", Some("ef"));
    assert_eq!(std::fs::read(scrollsave::draft_path(drafts.path(), "chat-pane::3")).ok().as_deref(), Some(&b"ef"[..]), "the bytes of the file are the words and nothing else");
}

/// The window that comes after: a Thread made over the terminal of the one that was closed, which looks for its words under the keys of the session.
fn reopened(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>) -> Entity<ChatView> {
    let theme = Theme::new(Appearance::Dark);
    cx.update_window(handle, |_, window, cx| cx.new(|cx| ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx))).unwrap()
}

#[gpui_kit::test]
fn a_window_that_closes_with_one_write_on_its_way_and_one_pause_running_leaves_the_last_words_for_the_next(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-order-window");
    let (_guard, handle, terminal, view) = on_a_link(cx, "Claude Code", true);
    // A pause is over and its write is on its way to the thread of the drafts; the typing goes on, and the pause of that is running when the window closes.
    keystroke(cx, handle, &view, "the words of the first pause");
    quiet(cx);
    keystroke(cx, handle, &view, "the words of the first pause, and the last key");
    cx.update(|cx| view.update(cx, |view, cx| view.keep_draft(cx)));
    let next = reopened(cx, handle, &terminal);
    cx.update(|cx| assert_eq!(next.read(cx).draft(cx), "the words of the first pause, and the last key", "the next window has what was typed last"));
}

#[gpui_kit::test]
fn a_tab_that_closes_with_one_write_on_its_way_and_one_pause_running_leaves_the_last_words_for_the_thread_that_comes_back(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-order-tab");
    let (_guard, handle, terminal, view) = on_a_link(cx, "Claude Code", true);
    keystroke(cx, handle, &view, "the words of the first pause");
    quiet(cx);
    keystroke(cx, handle, &view, "the words of the first pause, and the last key");
    // As the tab is closed (`Workspace::drop_pane_as`): the draft is saved whole, the number of the pane is let go of, and the pause goes with the view that is dropped.
    cx.update(|cx| {
        view.read(cx).draft_save_now(cx);
        view.read(cx).draft_forget_pane_number(cx);
    });
    view.update(cx, |view, _| view.draft_task = None);
    quiet(cx);
    assert_eq!(scrollsave::read_chat_draft_in(drafts.path(), &["chat-pane::3".to_string()]), None, "nothing stands under the number of the pane that is gone");
    let next = reopened(cx, handle, &terminal);
    cx.update(|cx| assert_eq!(next.read(cx).draft(cx), "the words of the first pause, and the last key", "the Thread of the session has what was typed last"));
}

#[gpui_kit::test]
fn the_flush_at_a_window_close_writes_the_words_of_a_pause_that_is_running_and_nothing_else(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-order-flush");
    let (_guard, handle, _terminal, view) = on_a_link(cx, "Claude Code", true);
    let flush = |cx: &mut TestAppContext| cx.update(|cx| view.update(cx, |view, cx| view.keep_draft(cx)));
    keystroke(cx, handle, &view, "typed a moment ago");
    assert_eq!(words_on_disk(cx, drafts.path(), &view), None, "the pause is running");
    flush(cx);
    assert_eq!(words_on_disk(cx, drafts.path(), &view).as_deref(), Some("typed a moment ago"), "the flush wrote the words at once");
    // Nothing waits now: what stands on the disk is not for a flush to write over, and the pause that ran went with the first flush.
    let keys = cx.update(|cx| view.read(cx).draft_keys_all(cx));
    scrollsave::write_chat_draft_in(drafts.path(), &keys, &ChatDraft { text: "words that came after".into(), ..Default::default() }).unwrap();
    flush(cx);
    quiet(cx);
    assert_eq!(words_on_disk(cx, drafts.path(), &view).as_deref(), Some("words that came after"), "a flush with no pause waiting asks nothing");
}

/// A Thread in pane `id` of the session `session` on `computer` (`None`: this Mac), made as the window makes it: the Thread is made first, and the window says where it is after.
fn thread_on(cx: &mut TestAppContext, handle: AnyWindowHandle, computer: Option<&str>, id: u32, session: &str) -> Entity<ChatView> {
    let link = Session::connect(false).expect("a server inside the test");
    link.close();
    if let Some(computer) = computer {
        link.set_machine_for_test(computer);
    }
    let theme = Theme::new(Appearance::Dark);
    cx.update_window(handle, |_, window, cx| {
        let terminal = cx.new(|cx| {
            let mut t = Terminal::spawn(&link, id, Some(PathBuf::from("/w-draft-order")), None, 100, theme.term, cx);
            t.set_size(80, 24, 8.0, 16.0);
            t.hears(&[Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w-draft-order".into(), ready: true, session: Some(session.into()) }], cx);
            t
        });
        let view = cx.new(|cx| ChatView::new(terminal, theme, "Menlo".into(), computer.is_none(), window, cx));
        view.update(cx, |view, cx| view.set_machine(computer.map(str::to_string), cx));
        view
    })
    .unwrap()
}

#[gpui_kit::test]
fn threads_whose_sessions_panes_or_computers_are_alike_keep_their_words_apart_and_a_clear_of_one_leaves_the_rest(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-order-alike");
    let (_guard, handle, _terminal, _first) = chat_window(cx, true, Vec::new());
    // The same session and pane on two Computers, a session whose name begins with the other's, and a Computer whose name begins with the other's.
    let here = thread_on(cx, handle, None, 41, "fix-login");
    let longer = thread_on(cx, handle, None, 42, "fix-login-2");
    let dev = thread_on(cx, handle, Some("devbox"), 41, "fix-login");
    let dev_longer = thread_on(cx, handle, Some("devbox2"), 41, "fix-login");
    let all = [("here", &here), ("longer", &longer), ("dev", &dev), ("dev_longer", &dev_longer)];
    for (name, view) in all {
        keystroke(cx, handle, view, &format!("words of {name}"));
    }
    quiet(cx);
    for (name, view) in all {
        assert_eq!(words_on_disk(cx, drafts.path(), view), Some(format!("words of {name}")), "the Thread {name} has its own words and no other's");
    }
    // One of them sends its message: its words are gone from every key it wrote under, and the others have theirs.
    cx.update_window(handle, |_, window, cx| here.update(cx, |view, cx| view.clear_field(window, cx))).unwrap();
    quiet(cx);
    assert_eq!(words_on_disk(cx, drafts.path(), &here), None, "the Thread that was cleared has no draft");
    for (name, view) in [("longer", &longer), ("dev", &dev), ("dev_longer", &dev_longer)] {
        assert_eq!(words_on_disk(cx, drafts.path(), view), Some(format!("words of {name}")), "the Thread {name} still has its words");
    }
}

/// A folder that takes no new file until this is dropped.
#[cfg(unix)]
struct Refusing(PathBuf);

#[cfg(unix)]
impl Refusing {
    fn the_folder(folder: PathBuf) -> Self {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
        Refusing(folder)
    }
}

#[cfg(unix)]
impl Drop for Refusing {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o700));
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_disk_that_refuses_the_draft_loses_no_words_and_takes_the_next_pause_when_it_takes_files_again(cx: &mut TestAppContext) {
    if crate::testkit::atomic_file::kit::is_root() {
        println!("SKIPPED: a refused write needs a user that is not root");
        return;
    }
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("draft-order-refused");
    let (_guard, handle, view) = in_the_field(cx, "Claude Code");
    keystroke(cx, handle, &view, "first words");
    quiet(cx);
    assert_eq!(words_on_disk(cx, drafts.path(), &view).as_deref(), Some("first words"), "an ordinary pause writes the words");
    let refusing = Refusing::the_folder(scrollsave::drafts_folder(drafts.path()));
    keystroke(cx, handle, &view, "first words and a few more");
    quiet(cx);
    assert_eq!(words_on_disk(cx, drafts.path(), &view).as_deref(), Some("first words"), "the disk refused the new words: the draft that was there is as it was");
    assert_eq!(field(cx, &view), "first words and a few more", "and the field has what was typed");
    // A save that the window makes at once is refused too, and nothing breaks or is lost by it.
    cx.update(|cx| view.read(cx).draft_save_now(cx));
    assert_eq!(words_on_disk(cx, drafts.path(), &view).as_deref(), Some("first words"));
    assert_eq!(field(cx, &view), "first words and a few more");
    drop(refusing);
    keystroke(cx, handle, &view, "first words and a few more, again");
    quiet(cx);
    assert_eq!(words_on_disk(cx, drafts.path(), &view).as_deref(), Some("first words and a few more, again"), "the next pause writes, as nothing was left wedged by the refusal");
}
