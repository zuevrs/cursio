//! `/copy` in a Thread (b2398): the last answer goes to the clipboard, by the window, as the button under the answer puts it there. Until then the word was a
//! screen of the agent's terminal for Claude Code, Cursor Agent, Codex, OpenCode, pi and omp: the Thread said where that screen is and copied nothing.

use super::menus_and_slash::{claude_settings, one_turn, quiet_notes, slash_window, write_and_send};
use super::*;

/// Two finished turns, the second one's answer written with Markdown marks, so that what is copied is the words of the LAST answer and as the button copies them.
fn two_turns() -> Vec<Event> {
    let mut said = one_turn();
    said.extend([
        Event::User { text: "second".into(), queued: false, files: Vec::new() },
        Event::Said { text: "The **last** answer.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]);
    said
}

fn clipboard(cx: &App) -> Option<String> {
    cx.read_from_clipboard().and_then(|item| item.text())
}

fn put_on_clipboard(cx: &mut App, words: &str) {
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(words.to_string()));
}

#[gpui_kit::test]
fn copy_puts_the_words_of_the_last_answer_on_the_clipboard_and_is_not_said_to_the_agent(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, two_turns());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        put_on_clipboard(cx, "before");
        write_and_send(&view, "/copy", window, cx);
        assert_eq!(clipboard(cx).as_deref(), Some("The last answer."), "the last answer, as the words that the button under it copies (no Markdown marks)");
        assert!(said_so().is_empty(), "the word is the window's: it does not reach the model, {:?}", said_so());
        assert_eq!(view.read(cx).draft(cx), "", "the field is emptied, as it is for a message that was sent");
        assert!(
            quiet_notes(&terminal, cx).iter().all(|note| !note.contains("screen of")),
            "the Thread does not send the person to a terminal for what it does itself: {:?}",
            quiet_notes(&terminal, cx)
        );
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_row_of_the_menu_copies_the_last_answer_and_the_word_that_was_begun_leaves_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, two_turns());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        put_on_clipboard(cx, "before");
        view.update(cx, |view, cx| view.add_text("/cop", window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        let rows = view.read(cx).offers().expect("the list is open").0;
        assert_eq!(rows.iter().filter(|row| *row == "/copy").count(), 1, "the window's row, and not that of the agent's screen beside it: {rows:?}");
        let at = rows.iter().position(|row| row == "/copy").unwrap();
        view.update(cx, |view, cx| view.offer_accept(Some(at), window, cx));
        assert_eq!(clipboard(cx).as_deref(), Some("The last answer."));
        assert_eq!(view.read(cx).draft(cx), "", "the word that was begun is not left in the field");
        assert!(view.read(cx).offers().is_none(), "and the list is shut");
        assert!(said_so().is_empty(), "{:?}", said_so());
        assert_eq!(quiet_notes(&terminal, cx), ["Copied the last answer."], "a quiet line says it, for the button under the answer may be out of sight");
        assert_eq!(view.read(cx).recall.said.last().map(|said| said.text.as_str()), Some("/cop"), "and the arrow up brings back what was typed");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_whole_word_typed_closes_the_list_and_return_runs_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = slash_window(cx, two_turns());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        put_on_clipboard(cx, "before");
        view.update(cx, |view, cx| view.add_text("/copy", window, cx));
    })
    .unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert!(view.read(cx).offers().is_none(), "what is typed is all of the one row: Return is for running it, as for the window's other commands");
        view.update(cx, |view, cx| view.send(window, cx));
        assert_eq!(clipboard(cx).as_deref(), Some("The last answer."));
        assert!(said_so().is_empty(), "{:?}", said_so());
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_thread_with_no_answer_says_so_and_leaves_the_clipboard_alone(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = slash_window(cx, vec![claude_settings("default")]);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        put_on_clipboard(cx, "before");
        write_and_send(&view, "/copy", window, cx);
        assert_eq!(clipboard(cx).as_deref(), Some("before"), "nothing to copy: what was there stays");
        assert_eq!(quiet_notes(&terminal, cx), ["There is no answer to copy yet."]);
        assert!(said_so().is_empty(), "{:?}", said_so());
        assert_eq!(view.read(cx).draft(cx), "");
    })
    .unwrap();
}

#[gpui_kit::test]
fn files_in_the_field_do_not_stop_it_and_stay_where_they_are(cx: &mut TestAppContext) {
    let note = a_file("copy-note.md");
    let (_guard, handle, _terminal, view) = slash_window(cx, two_turns());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.attach(std::slice::from_ref(&note), cx));
        put_on_clipboard(cx, "before");
        write_and_send(&view, "/copy", window, cx);
        assert_eq!(clipboard(cx).as_deref(), Some("The last answer."));
        assert!(said_so().is_empty(), "{:?}", said_so());
        assert_eq!(view.read(cx).draft(cx), "", "the words leave the field, as they do for a command that was run");
        assert_eq!(view.read(cx).attached(), [note.to_str().unwrap()], "and the file stays, which nothing was done with");
    })
    .unwrap();
}

#[gpui_kit::test]
fn an_agent_that_has_a_copy_of_its_own_is_told_it_as_it_was_typed(cx: &mut TestAppContext) {
    let commands = vec![chat::Command { name: "copy".into(), about: "Copy the last reply".into(), hint: None }];
    let mut said = vec![claude_settings("default"), Event::Commands { items: commands }];
    said.extend(two_turns());
    let (_guard, handle, _terminal, view) = slash_window(cx, said);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        put_on_clipboard(cx, "before");
        write_and_send(&view, "/copy", window, cx);
        let said: Vec<String> = said_so().into_iter().filter_map(|input| if let chat::Input::Say { text, .. } = input { Some(text) } else { None }).collect();
        assert_eq!(said, ["/copy"], "a command of the agent's own is the agent's: it is not taken from it");
        assert_eq!(clipboard(cx).as_deref(), Some("before"), "and the window puts nothing on the clipboard");
    })
    .unwrap();
}
