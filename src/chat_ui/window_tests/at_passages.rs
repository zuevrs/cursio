//! The passages of an earlier Thread, chosen inside the `@` list (`view_passages`): the arrow to the right on the row of a Thread opens what was said in it, a row is marked and the
//! marks are added as one chip each, and the arrow to the left (or Escape) goes back. What is added is the words of the passages and nothing of what stood around them, and the
//! quick excerpt that Return on the row of the Thread makes is as it always was. The agents' folders are never read: the window is given the sessions by hand
//! (`set_threads_source`), and their files are written in a folder of this run's own.

use super::composer_and_bar::boxes_drawn;
use super::edit_and_revert::click_named;
use super::*;
use crate::chat_ui::thread_refs::{passages, quote};
use crate::sessions::{Past, Product};
use serde_json::json;
use std::sync::Arc;
use std::time::Duration;

/// What is said in the Thread that is quoted from, with words that must never go along unless they are chosen.
const BETWEEN: &str = "STAYS-OUT-BETWEEN: why it was not renewed";

fn session_file(dir: &Path, id: &str, lines: &[String]) -> PathBuf {
    let file = dir.join(format!("{id}.jsonl"));
    std::fs::write(&file, lines.join("\n")).unwrap();
    file
}

fn claude_said(role: &str, text: &str) -> String {
    let content = if role == "user" { json!(text) } else { json!([{"type": "text", "text": text}]) };
    json!({"type": role, "message": {"role": role, "content": content}}).to_string()
}

fn codex_said(role: &str, text: &str) -> String {
    let kind = if role == "user" { "input_text" } else { "output_text" };
    json!({"type": "response_item", "payload": {"type": "message", "role": role, "content": [{"type": kind, "text": text}]}}).to_string()
}

fn past(product: Product, id: &str, title: &str, cwd: &Path, hours_ago: u64, file: Option<PathBuf>) -> Past {
    let at = crate::sessions::wall_now() - Duration::from_secs(hours_ago * 3600);
    Past { product, id: id.to_string(), title: title.to_string(), cwd: cwd.to_path_buf(), at, file, archived: false, named: false }
}

/// The Threads of a project that a window is given: one with paragraphs, the same words said twice, an emoji and a code block; one of Codex; one that is only said to be there;
/// one whose file went; one of another project.
fn earlier(dir: &Path, other: &Path, homes: &Path) -> Vec<Past> {
    let login = session_file(
        homes,
        "a1",
        &[
            claude_said("user", "Fix the login bug.\n\nIt fails when the token is old."),
            claude_said("assistant", &format!("The token was never renewed.\n\n{BETWEEN}\n\nI renew it now \u{1f642}.")),
            claude_said("assistant", "Done."),
            claude_said("user", "Thanks"),
            claude_said("assistant", "Done."),
        ],
    );
    let tests = session_file(homes, "b1", &[codex_said("user", "Add tests for login"), codex_said("assistant", "Three tests are added.\n\nCODEX-ONLY second paragraph")]);
    let own = session_file(homes, "s1", &[claude_said("user", "What I am in now")]);
    let stray = session_file(homes, "x1", &[claude_said("user", "Another project's words")]);
    vec![
        past(Product::Claude, "s1", "What I am in now", dir, 0, Some(own)),
        past(Product::Claude, "a1", "Fix the login bug", dir, 2, Some(login)),
        past(Product::Cursor, "c1", "What Cursor Agent said it has", dir, 5, None),
        past(Product::Claude, "m1", "Its file went", dir, 6, Some(homes.join("m1.jsonl"))),
        past(Product::Codex, "b1", "Add tests for login", dir, 30, Some(tests)),
        past(Product::Claude, "x1", "In the other project", other, 1, Some(stray)),
    ]
}

fn at_window(cx: &mut TestAppContext, name: &str) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let made = chat_window(cx, true, Vec::new());
    let dir = a_project(name);
    let other = a_project(&format!("{name}-other"));
    let homes = crate::testkit::scratch::fresh(&format!("chat-{name}-homes"));
    made.2.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    let pasts = earlier(&dir, &other, &homes);
    made.3.update(cx, |view, _| view.set_threads_source(Arc::new(move |_| pasts.clone())));
    made
}

fn type_all(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| {
                input.set_value("", window, cx);
                input.insert(text.to_string(), window, cx);
            })
        })
    })
    .unwrap();
    cx.run_until_parked();
}

fn offered(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).offers().map(|(rows, _)| rows).unwrap_or_default())
}

/// The rows as they are, for what a test asks of their kind and not of the words that a row says.
fn rows_of(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<Offer> {
    cx.update(|cx| view.read(cx).offering.as_ref().map(|offering| offering.rows.clone()).unwrap_or_default())
}

/// How many passages the row that adds says it adds: none where the list has no such row (nothing is marked).
fn marked(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<usize> {
    rows_of(cx, view).iter().find_map(|row| if let Offer::QuoteAdd(count) = row { Some(*count) } else { None })
}

/// What the row of an explanation says of why, where the list has one.
fn explained(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Option<String> {
    rows_of(cx, view).iter().find_map(|row| if let Offer::PassageNote(note) = row { Some(note.why.clone()) } else { None })
}

/// The pointer rests on the row called `title`, as it does when the list is walked to it.
fn rest_on(cx: &mut TestAppContext, view: &Entity<ChatView>, title: &str) {
    let at = offered(cx, view).iter().position(|row| row == title).unwrap_or_else(|| panic!("{title} is offered: {:?}", offered(cx, view)));
    cx.update(|cx| view.update(cx, |view, cx| view.offer_point(at, cx)));
}

/// The arrow to the right where the list rests: whether it did something.
fn into(cx: &mut TestAppContext, view: &Entity<ChatView>) -> bool {
    let done = cx.update(|cx| view.update(cx, |view, cx| view.offer_into(cx)));
    cx.run_until_parked();
    done
}

/// More words typed at the caret, which is at the end of what was written: what a hand types, with the list open (`type_all` begins by emptying the field).
fn type_more(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str) {
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.insert(text.to_string(), window, cx)))).unwrap();
    cx.run_until_parked();
}

/// A key with the keyboard in the field, as a person presses it.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, keys: &str) {
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .unwrap();
    cx.simulate_keystrokes(handle, keys);
    cx.run_until_parked();
}

/// Return where the list rests on the row called `title`.
fn return_on(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, title: &str) {
    rest_on(cx, view, title);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(None, window, cx))).unwrap();
    cx.run_until_parked();
}

/// A press of the pointer on the row that adds what is marked.
fn add_marked(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) {
    let at = rows_of(cx, view).iter().position(|row| matches!(row, Offer::QuoteAdd(_))).expect("the list has the row that adds");
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(Some(at), window, cx))).unwrap();
    cx.run_until_parked();
}

/// A press of the pointer on the row called `title`.
fn accept(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, title: &str) {
    let at = offered(cx, view).iter().position(|row| row == title).unwrap_or_else(|| panic!("{title} is offered: {:?}", offered(cx, view)));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(Some(at), window, cx))).unwrap();
    cx.run_until_parked();
}

fn the_passages_of(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, thread: &str) {
    type_all(cx, handle, view, "see @thread:");
    rest_on(cx, view, thread);
    assert!(into(cx, view), "the arrow to the right on {thread} opens its passages");
}

fn kept(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<(String, String)> {
    cx.update(|cx| {
        view.read(cx).files.iter().map(|file| (file.pill.as_ref().map(|pill| pill.label.clone()).unwrap_or_default(), std::fs::read_to_string(&file.path).unwrap_or_default())).collect()
    })
}

#[gpui_kit::test]
fn the_arrow_to_the_right_lists_what_was_said_in_a_thread_and_the_arrow_to_the_left_goes_back(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = at_window(cx, "at-passages-list");
    type_all(cx, handle, &view, "see @thread:");
    assert_eq!(offered(cx, &view), ["Fix the login bug", "What Cursor Agent said it has", "Its file went", "Add tests for login"]);
    rest_on(cx, &view, "Fix the login bug");
    assert!(into(cx, &view));
    // The head is the Thread, then each message whole (when it has more than one paragraph) and each paragraph of it, in the order they were said; the newest passage is the one that rests.
    assert_eq!(
        offered(cx, &view),
        [
            "Fix the login bug",
            "Fix the login bug.\u{2026}",
            "Fix the login bug.",
            "It fails when the token is old.",
            "The token was never renewed.\u{2026}",
            "The token was never renewed.",
            BETWEEN,
            "I renew it now \u{1f642}.",
            "Done.",
            "Thanks",
            "Done.",
        ]
    );
    cx.update(|cx| {
        let offering = view.read(cx).offering.as_ref().unwrap();
        assert_eq!(offering.at, 10, "the newest passage rests");
        assert!(matches!(offering.rows[0], Offer::Quoting(_)) && offering.rows[1..].iter().all(|row| matches!(row, Offer::Passage(_))));
        // Nothing was added by looking, and nothing was said.
        assert!(view.read(cx).files.is_empty() && notes(&terminal, cx).is_empty());
    });
    // The arrow to the left goes back to the Threads, and the words are as they were.
    let went = cx.update(|cx| view.update(cx, |view, cx| view.offer_out(cx)));
    assert!(went);
    assert_eq!(offered(cx, &view), ["Fix the login bug", "What Cursor Agent said it has", "Its file went", "Add tests for login"]);
    assert_eq!(cx.update(|cx| view.read(cx).draft(cx)), "see @thread:");
    // Where the Threads are listed there is nothing to go back from, and the arrow is the field's own.
    assert!(!cx.update(|cx| view.update(cx, |view, cx| view.offer_out(cx))));
}

#[gpui_kit::test]
fn two_paragraphs_that_do_not_stand_together_are_two_chips_of_their_words_alone_in_the_order_they_were_said(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = at_window(cx, "at-passages-two");
    the_passages_of(cx, handle, &view, "Fix the login bug");
    // The last of them is marked first: the chips stand in the order that the Thread said them, not in the order of the marks.
    rest_on(cx, &view, "I renew it now \u{1f642}.");
    assert!(into(cx, &view));
    rest_on(cx, &view, "It fails when the token is old.");
    assert!(into(cx, &view));
    assert_eq!(marked(cx, &view), Some(2), "the row that adds says how many");
    cx.update(|cx| assert!(view.read(cx).files.is_empty(), "nothing is added until the row that adds is taken"));
    add_marked(cx, handle, &view);
    let made = kept(cx, &view);
    assert_eq!(made.len(), 2, "{made:?}");
    assert_eq!(made[0].0, "It fails when the token is old.");
    assert_eq!(made[1].0, "I renew it now \u{1f642}.");
    assert_eq!(made[0].1, format!("{}the user:\n\n> It fails when the token is old.\n", quote::HEAD));
    assert_eq!(made[1].1, format!("{}the agent:\n\n> I renew it now \u{1f642}.\n", quote::HEAD));
    for (_, words) in &made {
        assert!(!words.contains("STAYS-OUT") && !words.contains("never renewed") && !words.contains("Fix the login bug") && !words.contains("a1"), "{words}");
    }
    cx.update(|cx| {
        let view = view.read(cx);
        assert!(view.passaging.is_none() && view.offering.is_none(), "the list is closed");
        assert_eq!(view.draft(cx), "see ", "the word that opened the list is gone and what was written stays");
        assert!(view.files.iter().all(|file| file.pill.as_ref().is_some_and(|pill| pill.kind == context::Kind::Quote)));
        assert!(notes(&terminal, cx).is_empty(), "nothing went wrong: {:?}", notes(&terminal, cx));
        // The record of where each came from is kept beside its file, and the file says none of it.
        let first = quote::record_of(&view.files[0].path).expect("a record");
        assert_eq!((first.agent.as_str(), first.session.as_str(), first.name.as_str()), ("claude", "a1", "Fix the login bug"));
        assert!(std::fs::read_to_string(quote::record_path(Path::new(&view.files[0].path))).unwrap().contains("a1"));
    });
}

#[gpui_kit::test]
fn return_on_a_passage_where_nothing_is_marked_takes_that_passage_alone_and_a_mark_taken_off_is_taken_off(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = at_window(cx, "at-passages-one");
    the_passages_of(cx, handle, &view, "Fix the login bug");
    // A mark and a mark taken off leaves nothing marked: the row that adds is gone and so is the count in the head.
    rest_on(cx, &view, "Thanks");
    assert!(into(cx, &view));
    assert_eq!(marked(cx, &view), Some(1));
    rest_on(cx, &view, "Thanks");
    assert!(into(cx, &view));
    assert_eq!(marked(cx, &view), None, "a mark that was taken off leaves the list as it was");
    // A press marks and Return adds: where nothing is marked, Return adds the passage it rests on.
    return_on(cx, handle, &view, "Thanks");
    let made = kept(cx, &view);
    assert_eq!(made, [("Thanks".to_string(), format!("{}the user:\n\n> Thanks\n", quote::HEAD))]);
}

#[gpui_kit::test]
fn a_message_and_a_paragraph_of_it_are_not_both_marked_and_a_passage_is_quoted_whole_or_not_at_all(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = at_window(cx, "at-passages-whole");
    the_passages_of(cx, handle, &view, "Fix the login bug");
    rest_on(cx, &view, "The token was never renewed.\u{2026}");
    assert!(into(cx, &view));
    // A paragraph of the message that is marked takes the mark of the message away: what both say would go along twice.
    rest_on(cx, &view, "The token was never renewed.");
    assert!(into(cx, &view));
    assert_eq!(marked(cx, &view), Some(1));
    add_marked(cx, handle, &view);
    assert_eq!(kept(cx, &view), [("The token was never renewed.".to_string(), format!("{}the agent:\n\n> The token was never renewed.\n", quote::HEAD))]);
}

#[gpui_kit::test]
fn the_quick_excerpt_of_a_thread_is_what_it_was_and_the_passages_are_only_for_the_arrow(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = at_window(cx, "at-passages-excerpt");
    type_all(cx, handle, &view, "continue what was done in @fix");
    accept(cx, handle, &view, "Fix the login bug");
    cx.update(|cx| {
        let view = view.read(cx);
        assert!(view.passaging.is_none());
        let pill = view.files[0].pill.clone().expect("a chip");
        assert_eq!((pill.kind, pill.label.as_str()), (context::Kind::Thread, "Thread: Fix the login bug"));
        assert_eq!(view.draft(cx), "continue what was done in ");
        assert!(notes(&terminal, cx).is_empty());
    });
    let block = std::fs::read_to_string(cx.update(|cx| view.read(cx).files[0].path.clone())).unwrap();
    assert!(block.starts_with("A Thread from this project, for reference: Fix the login bug (Claude Code, "), "{block}");
    assert!(block.contains("The first message:\n> Fix the login bug.\n") && block.contains("Its session id: a1\n"), "{block}");
    assert!(!block.contains(BETWEEN), "{block}");
}

#[gpui_kit::test]
fn a_reading_that_comes_after_another_thread_was_chosen_does_not_take_its_place(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = at_window(cx, "at-passages-stale");
    type_all(cx, handle, &view, "see @thread:");
    // The first Thread is asked for and left again before its answer is in; the second is asked for and its answer is waited for.
    rest_on(cx, &view, "Fix the login bug");
    assert!(cx.update(|cx| view.update(cx, |view, cx| view.offer_into(cx))));
    let waiting = rows_of(cx, &view);
    assert!(matches!(waiting[0], Offer::Quoting(_)) && matches!(waiting[1], Offer::PassageNote(_)) && waiting.len() == 2, "the list says that it waits, and does not block the keys: {waiting:?}");
    cx.update(|cx| assert!(view.update(cx, |view, cx| view.offer_out(cx))));
    rest_on(cx, &view, "Add tests for login");
    assert!(cx.update(|cx| view.update(cx, |view, cx| view.offer_into(cx))));
    cx.run_until_parked();
    let rows = offered(cx, &view);
    assert_eq!(rows, ["Add tests for login", "Add tests for login", "Three tests are added.\u{2026}", "Three tests are added.", "CODEX-ONLY second paragraph"]);
    assert!(!rows.iter().any(|row| row.contains("token")), "nothing of the Thread that was left is listed: {rows:?}");
    // Leaving it by Escape, and by the words that no longer begin with it.
    cx.update(|cx| view.update(cx, |view, cx| view.offer_close(cx)));
    assert_eq!(offered(cx, &view).len(), 4, "Escape is one step back: the Threads are listed again");
    cx.update(|cx| assert!(view.read(cx).files.is_empty() && view.read(cx).passaging.is_none()));
}

#[gpui_kit::test]
fn what_is_typed_while_the_passages_are_listed_narrows_them_and_words_that_leave_them_end_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = at_window(cx, "at-passages-narrow");
    type_all(cx, handle, &view, "see @fix");
    rest_on(cx, &view, "Fix the login bug");
    assert!(into(cx, &view));
    // A word that is typed after what opened the list asks for the paragraphs that say it: a message is not listed for it (it says the same words again).
    type_more(cx, handle, &view, "now");
    assert_eq!(offered(cx, &view), ["Fix the login bug", "I renew it now \u{1f642}."]);
    type_more(cx, handle, &view, "zebra");
    let rows = rows_of(cx, &view);
    assert!(matches!(rows[0], Offer::Quoting(_)) && matches!(rows[1], Offer::PassageNote(_)) && rows.len() == 2, "no passage goes with it, and the list says so: {rows:?}");
    cx.update(|cx| assert!(view.read(cx).files.is_empty()));
    // Deleting the words that were typed after it brings the list back whole; deleting one more letter of what opened it is the end of the list.
    for _ in 0.."nowzebra".len() {
        press(cx, handle, &view, "backspace");
    }
    assert_eq!(offered(cx, &view).len(), 11, "{:?}", offered(cx, &view));
    press(cx, handle, &view, "backspace");
    cx.update(|cx| assert!(view.read(cx).passaging.is_none(), "the word is no longer the Thread's"));
    // The Threads are listed again for the word that is left, `@fi`, which more than one of them has.
    let rows = rows_of(cx, &view);
    assert!(rows.iter().all(|row| matches!(row, Offer::Thread(_))) && offered(cx, &view).contains(&"Fix the login bug".to_string()), "{:?}", offered(cx, &view));
}

#[gpui_kit::test]
fn a_thread_that_cannot_be_read_says_why_in_the_list_and_nothing_can_be_added_from_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = at_window(cx, "at-passages-refused");
    // One that only its name is known of.
    type_all(cx, handle, &view, "see @thread:");
    rest_on(cx, &view, "What Cursor Agent said it has");
    assert!(into(cx, &view));
    let rows = rows_of(cx, &view);
    assert!(matches!(rows[0], Offer::Quoting(_)) && matches!(rows[1], Offer::PassageNote(_)) && rows.len() == 2, "{rows:?}");
    let why = explained(cx, &view).expect("it says why");
    assert!(why.contains("Cursor Agent"), "the agent that keeps it out of reach is named: {why}");
    // Return on the explanation does nothing and the list stays.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(Some(1), window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(rows_of(cx, &view).len(), 2);
    cx.update(|cx| assert!(view.read(cx).files.is_empty()));
    // A Thread whose file went since it was listed.
    cx.update(|cx| view.update(cx, |view, cx| view.offer_out(cx)));
    rest_on(cx, &view, "Its file went");
    assert!(into(cx, &view));
    let rows = rows_of(cx, &view);
    assert!(matches!(rows[0], Offer::Quoting(_)) && matches!(rows[1], Offer::PassageNote(_)) && rows.len() == 2, "{rows:?}");
    let why = explained(cx, &view).expect("it says why");
    assert!(why.contains("Its file went"), "the Thread is named: {why}");
}

#[gpui_kit::test]
fn the_arrows_of_the_keyboard_open_mark_and_go_back_and_the_field_keeps_its_caret_where_they_are_not_for_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = at_window(cx, "at-passages-keys");
    type_all(cx, handle, &view, "see @thread:");
    press(cx, handle, &view, "right");
    assert_eq!(offered(cx, &view)[0], "Fix the login bug");
    assert!(offered(cx, &view).len() > 4, "the arrow to the right opened the passages of the Thread that rests: {:?}", offered(cx, &view));
    // One passage up from the newest, and the arrow to the right marks it; Return adds what is marked.
    cx.update(|cx| view.update(cx, |view, cx| view.offer_step(-1, cx)));
    press(cx, handle, &view, "right");
    assert_eq!(marked(cx, &view), Some(1));
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(None, window, cx))).unwrap();
    cx.run_until_parked();
    let made = kept(cx, &view);
    assert_eq!(made.len(), 1, "{made:?}");
    assert_eq!(made[0].0, "Thanks");
    // With the list shut the arrow is the field's own: the caret moves, and nothing is opened.
    type_all(cx, handle, &view, "plain words");
    cx.update(|cx| view.update(cx, |view, cx| assert!(view.offering.is_none() && !view.offer_into(cx) && !view.offer_out(cx))));
    press(cx, handle, &view, "left");
    cx.update(|cx| assert!(view.read(cx).offering.is_none() && view.read(cx).passaging.is_none()));
    assert_eq!(cx.update(|cx| view.read(cx).composer.read(cx).cursor()), "plain words".len() - 1, "the caret moved as it always does");
    // The arrow to the left goes back to the Threads from the passages.
    type_all(cx, handle, &view, "see @thread:");
    press(cx, handle, &view, "right");
    cx.update(|cx| assert!(view.read(cx).passaging.is_some()));
    press(cx, handle, &view, "left");
    assert_eq!(offered(cx, &view).len(), 4);
    cx.update(|cx| assert!(view.read(cx).passaging.is_none()));
}

#[gpui_kit::test]
fn the_chips_of_quotes_come_back_with_their_words_in_a_draft_that_was_saved_and_leave_with_the_message_that_is_sent(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("at-passages-draft");
    let (_guard, handle, _terminal, view) = at_window(cx, "at-passages-draft");
    the_passages_of(cx, handle, &view, "Fix the login bug");
    rest_on(cx, &view, "It fails when the token is old.");
    assert!(into(cx, &view));
    add_marked(cx, handle, &view);
    type_all(cx, handle, &view, "why is this so? @");
    let held = kept(cx, &view);
    assert_eq!(held.len(), 1);
    let path = cx.update(|cx| view.read(cx).files[0].path.clone());
    // The draft as it is saved while the words are written, and as it is read when the Thread comes back with a field that has nothing in it yet.
    cx.update(|cx| view.read(cx).draft_save_now(cx));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("", window, cx));
            view.files.clear();
            view.draft_keys.clear();
            view.draft_edited = false;
            view.empty = true;
            view.draft_restore(window, cx);
        })
    })
    .unwrap();
    cx.update(|cx| {
        let view = view.read(cx);
        assert_eq!(view.files.iter().map(|file| file.path.as_str()).collect::<Vec<_>>(), [path.as_str()], "the same file, and so the same words");
        // The chip is rebuilt from the file and the record beside it: it says what it was, and where it goes when it is pressed.
        let words = quote::sent_words(&path).expect("the record is still beside it");
        assert_eq!(words.label, "It fails when the token is old.");
        assert_eq!(words.under, "Fix the login bug");
        assert_eq!(context::kind_of_file(&path, &context_dir()), Some(context::Kind::Quote));
    });
    // What is sent leaves the field with the chip.
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.send(window, cx))).unwrap();
    cx.update(|cx| assert!(view.read(cx).files.is_empty()));
}

/// The Thread in pane `id`, made as a window that comes up makes it: it reads what was kept for its pane as it begins.
fn thread_in(cx: &mut TestAppContext, handle: AnyWindowHandle, id: u32) -> Entity<ChatView> {
    let link = crate::session::Session::connect(false).expect("a server inside the test");
    link.close();
    let theme = Theme::new(Appearance::Dark);
    cx.update_window(handle, |_, window, cx| {
        let terminal = cx.new(|cx| {
            let mut t = Terminal::spawn(&link, id, Some(PathBuf::from("/w")), None, 100, theme.term, cx);
            t.set_size(80, 24, 8.0, 16.0);
            t.hears(&[Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some(format!("s-{id}")) }], cx);
            t
        });
        cx.new(|cx| ChatView::new(terminal, theme, "Menlo".into(), true, window, cx))
    })
    .unwrap()
}

#[gpui_kit::test]
fn the_quotes_of_a_field_come_back_after_a_restart_and_go_on_when_the_agent_is_switched_and_nothing_is_said_to_an_agent(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("at-passages-restart");
    let (_guard, handle, _terminal, view) = at_window(cx, "at-passages-restart");
    the_passages_of(cx, handle, &view, "Fix the login bug");
    rest_on(cx, &view, "It fails when the token is old.");
    assert!(into(cx, &view));
    add_marked(cx, handle, &view);
    type_all(cx, handle, &view, "why is this so? ");
    let path = cx.update(|cx| view.read(cx).files[0].path.clone());
    cx.update(|cx| view.read(cx).draft_save_now(cx));
    // A restart gives the pane another number before any Thread is up, and a switch of the agent gives the pane that takes its place another: what the pane kept goes to each.
    ChatView::carry_drafts_of_a_restart("", &[(3, 71)]);
    let restarted = thread_in(cx, handle, 71);
    cx.update(|cx| {
        assert_eq!(restarted.read(cx).draft(cx), "why is this so? ");
        assert_eq!(restarted.read(cx).attached(), vec![path.clone()], "the same file, and so the same words");
        restarted.read(cx).draft_save_now(cx);
    });
    ChatView::carry_draft("", 71, 72);
    let switched = thread_in(cx, handle, 72);
    cx.update(|cx| {
        assert_eq!(switched.read(cx).draft(cx), "why is this so? ");
        assert_eq!(switched.read(cx).attached(), vec![path.clone()]);
        // The chip says what it is and where it is from, as it did, and no Thread was told anything by a quote that was only carried.
        let words = quote::sent_words(&path).expect("the record is still beside it");
        assert_eq!((words.label.as_str(), words.under.as_str()), ("It fails when the token is old.", "Fix the login bug"));
        for view in [&restarted, &switched] {
            let told = view.read(cx).terminal.read(cx).chat().expect("a conversation").items.iter().any(|item| matches!(item, Item::User { .. }));
            assert!(!told, "nothing was said to the agent");
        }
    });
}

/// A press of the pointer on the control that a script knows by `name`.
fn press_on(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    cx.update_window(handle, |_, window, cx| click_named(window, cx, name)).unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_pointer_does_what_the_keys_do_the_arrow_of_a_row_opens_a_press_marks_and_the_row_that_adds_adds(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = at_window(cx, "at-passages-pointer");
    type_all(cx, handle, &view, "see @thread:");
    rest_on(cx, &view, "Fix the login bug");
    let resting = cx.update(|cx| view.read(cx).offering.as_ref().unwrap().at);
    press_on(cx, handle, &format!("offer-{resting}-passages"));
    cx.update(|cx| assert!(view.read(cx).passaging.is_some(), "a press on the arrow of the row opens the passages"));
    // A press on a passage marks it and adds nothing; a second press takes the mark off. The newest passage is where the row that adds comes in above it and the number of its row changes.
    let newest = |cx: &mut TestAppContext| rows_of(cx, &view).iter().rposition(|row| matches!(row, Offer::Passage(_))).unwrap();
    let at = newest(cx);
    press_on(cx, handle, &format!("offer-{at}"));
    assert_eq!(marked(cx, &view), Some(1));
    cx.update(|cx| assert!(view.read(cx).files.is_empty(), "a mark is not an addition"));
    let at = newest(cx);
    press_on(cx, handle, &format!("offer-{at}"));
    assert_eq!(marked(cx, &view), None);
    let at = newest(cx);
    press_on(cx, handle, &format!("offer-{at}"));
    add_marked(cx, handle, &view);
    assert_eq!(kept(cx, &view).iter().map(|(label, _)| label.as_str()).collect::<Vec<_>>(), ["Done."]);
}

/// The steps of a plan that an agent proposed in an earlier Thread.
pub(super) const STEPS: [&str; 10] = [
    "Read the loader.",
    "Split the parser out of the loader.",
    "Name the error that the parser gives.",
    "Move the tests of the parser beside it.",
    "Give the loader a path to read.",
    "Cache what the loader read.",
    "Drop the old settings file.",
    "Move the callers to the new loader.",
    "Write the migration note.",
    "Run the whole suite.",
];

/// The step `number` (from 1) of the plan as the agent wrote it: its words, and the note that stands under it.
pub(super) fn plan_step(number: usize) -> String {
    format!("{number}. {}\n   Note under step {number}: what it touches.", STEPS[number - 1])
}

/// What the agent said: a plan of ten steps, each with a note under it and a blank line between the steps, as a plan is written, and a line after it.
pub(super) fn plan_said() -> String {
    let steps: Vec<String> = (1..=STEPS.len()).map(plan_step).collect();
    format!("This is the plan.\n\n{}\n\nTell me which steps to change.", steps.join("\n\n"))
}

/// A window whose project has one earlier Thread: the person asked for a plan and the agent proposed the one above.
fn plan_window(cx: &mut TestAppContext, name: &str) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let made = chat_window(cx, true, Vec::new());
    let dir = a_project(name);
    let homes = crate::testkit::scratch::fresh(&format!("chat-{name}-homes"));
    made.2.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    let file = session_file(&homes, "p1", &[claude_said("user", "Plan the move of the loader."), claude_said("assistant", &plan_said())]);
    let pasts = vec![past(Product::Claude, "p1", "The plan of the move", &dir, 2, Some(file))];
    made.3.update(cx, |view, _| view.set_threads_source(Arc::new(move |_| pasts.clone())));
    made
}

/// The arrows walk the list to the row at `want`, as a hand does: each step keeps the chosen row in sight, which a pointer set on a row (`rest_on`) does not, so a row that the list has
/// scrolled out of sight is never "reached" by it.
fn walk_to_row(cx: &mut TestAppContext, view: &Entity<ChatView>, want: usize) {
    for _ in 0..=offered(cx, view).len() {
        let at = cx.update(|cx| view.read(cx).offering.as_ref().expect("a list is open").at);
        if at == want {
            return;
        }
        cx.update(|cx| view.update(cx, |view, cx| view.offer_step(-1, cx)));
    }
    panic!("the arrows did not come to row {want} of {:?}", offered(cx, view));
}

/// The arrows walk to the row that begins with `begins`.
fn walk_to(cx: &mut TestAppContext, view: &Entity<ChatView>, begins: &str) {
    let rows = offered(cx, view);
    let want = rows.iter().position(|row| row.starts_with(begins)).unwrap_or_else(|| panic!("{begins} is offered: {rows:?}"));
    walk_to_row(cx, view, want);
}

/// The second and the eighth step of the plan are marked by the keys, which is how the person who agrees with the rest of it picks them.
fn mark_two_steps(cx: &mut TestAppContext, view: &Entity<ChatView>) {
    for step in ["2. Split the parser", "8. Move the callers"] {
        walk_to(cx, view, step);
        assert!(into(cx, view), "the arrow to the right marks {step}");
    }
    assert_eq!(marked(cx, view), Some(2));
}

#[gpui_kit::test]
fn the_row_that_adds_and_the_head_are_drawn_and_pressed_in_the_passages_of_a_plan_of_ten_steps(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = plan_window(cx, "at-passages-plan");
    the_passages_of(cx, handle, &view, "The plan of the move");
    assert!(offered(cx, &view).len() > OFFERS_SHOWN + 4, "more passages than the list has room for: {:?}", offered(cx, &view));
    mark_two_steps(cx, &view);
    // Eight rows are in sight and the newest of the passages is not the one that rests any more, but the head and the row that adds are drawn, and the pointer can take them.
    let add = rows_of(cx, &view).iter().position(|row| matches!(row, Offer::QuoteAdd(_))).expect("the list has the row that adds");
    let boxes = cx
        .update_window(handle, |_, window, cx| {
            for _ in 0..4 {
                window.render_frame(cx);
            }
            boxes_drawn()
        })
        .unwrap();
    let drawn: Vec<&String> = boxes.keys().filter(|name| name.starts_with("offer-")).collect();
    assert!(boxes.contains_key("offer-0") && boxes.contains_key(&format!("offer-{add}")), "the head and the row that adds ({add}) are drawn: {drawn:?}");
    assert_eq!(cx.update(|cx| view.read(cx).open_list_height()), Some(newroom::list_height(OFFERS_SHOWN, 0)), "the list is as tall as the rows that are drawn");
    press_on(cx, handle, &format!("offer-{add}"));
    let made = kept(cx, &view);
    assert_eq!(made.len(), 2, "{made:?}");
    assert!(made[0].0.starts_with("2. Split the parser") && made[1].0.starts_with("8. Move the callers"), "one chip for each step, in the order the plan has them: {made:?}");
    assert!(made.iter().all(|(_, words)| words.contains("Note under step")), "with the note that stands under the step: {made:?}");
    cx.update(|cx| assert!(view.read(cx).offers().is_none() && view.read(cx).passaging.is_none(), "the list is let go once what was marked is added"));
}

#[gpui_kit::test]
fn the_keys_come_back_to_the_row_that_adds_and_to_the_head_from_the_newest_step_of_a_plan(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = plan_window(cx, "at-passages-plan-keys");
    the_passages_of(cx, handle, &view, "The plan of the move");
    mark_two_steps(cx, &view);
    let rows = rows_of(cx, &view);
    let (head, add) = (0, rows.iter().position(|row| matches!(row, Offer::QuoteAdd(_))).unwrap());
    // The arrow up from the newest passage comes to the row that adds, and the list shows it when it does; Return on it adds, and nothing else was added by walking.
    walk_to_row(cx, &view, add);
    cx.update(|cx| {
        let offering = view.read(cx).offering.as_ref().unwrap();
        assert!(offering.in_sight().any(|at| at == add) && offering.in_sight().any(|at| at == head), "the row that adds is chosen and in sight: {:?}", offering.in_sight().collect::<Vec<_>>());
        assert!(view.read(cx).files.is_empty(), "nothing is added by looking");
    });
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(None, window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(kept(cx, &view).len(), 2, "Return on the row that adds adds the two steps");
    // The same list again: the head is reached by the keys, and Return on it goes back to the Threads with the marks left behind.
    the_passages_of(cx, handle, &view, "The plan of the move");
    mark_two_steps(cx, &view);
    walk_to_row(cx, &view, head);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(None, window, cx))).unwrap();
    cx.run_until_parked();
    cx.update(|cx| assert!(view.read(cx).passaging.is_none(), "Return on the head goes back to the Threads"));
    assert_eq!(kept(cx, &view).len(), 2, "and adds nothing");
}

#[gpui_kit::test]
fn a_sent_quote_shows_where_it_was_said_when_it_is_pressed_by_the_pointer_and_when_it_is_taken_by_tab_and_pressed_by_return(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = at_window(cx, "at-passages-press");
    the_passages_of(cx, handle, &view, "Fix the login bug");
    rest_on(cx, &view, "It fails when the token is old.");
    assert!(into(cx, &view));
    add_marked(cx, handle, &view);
    let path = cx.update(|cx| view.read(cx).files[0].path.clone());
    // The message is sent, and the agent tells it again with the file that went along.
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::User { text: "why is this so?".into(), queued: false, files: vec![path.clone()] }], cx));
        view.update(cx, |view, cx| view.sync(cx));
    });
    let told = std::rc::Rc::new(std::cell::RefCell::new(0usize));
    let hear = told.clone();
    let _subscription = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if matches!(event, ChatEvent::QuoteSource { .. }) {
                *hear.borrow_mut() += 1;
            }
        })
    });
    press_on(cx, handle, "user-file-0");
    assert_eq!(*told.borrow(), 1, "a press on the chip of the sent quote asks the window to show it");
    // The same by the keyboard: the chip is a stop of the Tab key, and Return presses it.
    cx.update_window(handle, |_, window, cx| {
        let stop = view.read(cx).stop_handle("user-quote-0", cx);
        window.focus(&stop, cx);
        window.render_frame(cx);
        window.press("enter", cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(*told.borrow(), 2, "Return on the chip does what a press does");
}

#[gpui_kit::test]
fn a_press_on_the_chip_of_a_quote_that_was_sent_asks_the_window_to_show_where_it_was_said(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = at_window(cx, "at-passages-source");
    the_passages_of(cx, handle, &view, "Fix the login bug");
    // The second of two paragraphs that say the same: its place is its own.
    cx.update(|cx| {
        let rows = view.read(cx).offering.as_ref().unwrap().rows.clone();
        let last = rows.iter().rposition(|row| matches!(row, Offer::Passage(_))).unwrap();
        view.update(cx, |view, cx| view.offer_point(last, cx));
    });
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.offer_accept(None, window, cx))).unwrap();
    cx.run_until_parked();
    let path = cx.update(|cx| view.read(cx).files[0].path.clone());
    let told = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let hear = told.clone();
    let _subscription = cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::QuoteSource { agent, session, name, anchor } = event {
                hear.borrow_mut().push((agent.clone(), session.clone(), name.clone(), anchor.clone()));
            }
        })
    });
    cx.update(|cx| view.update(cx, |view, cx| view.open_quote_source(&path, cx)));
    let heard = told.borrow().clone();
    assert_eq!(heard.len(), 1);
    let (agent, session, name, anchor) = &heard[0];
    assert_eq!((agent.as_str(), session.as_str(), name.as_str()), ("claude", "a1", "Fix the login bug"));
    // The anchor is of the SECOND "Done.": the Thread as it is shown finds it at its own place and not at the first that says the same.
    let items = vec![
        Item::User { text: "Fix the login bug.\n\nIt fails when the token is old.".into(), queued: false, files: Vec::new() },
        Item::Said(format!("The token was never renewed.\n\n{BETWEEN}\n\nI renew it now \u{1f642}.")),
        Item::Said("Done.".into()),
        Item::User { text: "Thanks".into(), queued: false, files: Vec::new() },
        Item::Said("Done.".into()),
    ];
    assert_eq!(passages::place_in(&items, anchor), passages::Place::At { item: 4, part: 0, parts: 1 });
    // A chip with no record has nowhere to go and says so, and the window is not asked.
    told.borrow_mut().clear();
    std::fs::remove_file(quote::record_path(Path::new(&path))).unwrap();
    cx.update(|cx| view.update(cx, |view, cx| view.open_quote_source("/no/such/quote-00000000-000000000000.md", cx)));
    assert!(told.borrow().is_empty());
}
