//! The pointer of a quiet switch that was not said yet goes with the person's first words even where the Thread was made again in between
//! (`fix176_thread_across_agents`, t7): the head's `>_` and back, a window that is opened again. The pane's record holds the words (`across.rs`,
//! filed with the session), and the field that is new takes them once (`view_pointer.rs`). What the window tells the agent is read from `told`.

use super::*;
use crate::chat::{Event, Input, Item};
use crate::chat_kept::Kept;

const SESSION: &str = "pointer-again-s1";

/// What the window told the agent, as the words of each message.
fn told_words() -> Vec<String> {
    said_so()
        .into_iter()
        .filter_map(|input| match input {
            Input::Say { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

fn say(view: &Entity<ChatView>, text: &str, window: &mut Window, cx: &mut App) {
    view.update(cx, |view, cx| {
        view.composer.update(cx, |input, cx| input.set_value(text, window, cx));
        view.empty = false;
        view.send(window, cx);
    });
}

#[gpui_kit::test]
fn a_field_made_again_takes_the_pointer_that_waits_and_carries_it_once_with_the_first_words(cx: &mut TestAppContext) {
    let up = vec![Event::Reset, Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some(SESSION.into()) }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, up);
    let pointer = crate::handoff::first_prompt("Claude Code", "/w", crate::handoff::Where::File(std::path::Path::new("/tmp/pointer-again-brief.md")));
    let prelude = crate::handoff::quiet_prelude(&pointer);
    // The file of the session says that the words wait, as it does after a quiet switch; the pane that is made again reads it.
    let card = Item::User { text: pointer.clone(), queued: false, files: Vec::new() };
    crate::testkit::chat_kept::save(SESSION, &Kept { title: None, pointer: Some(prelude.clone()), stale: None, carried: Vec::new(), rows: vec![(card, String::new())] }).expect("the file is written");
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.load_above(SESSION)));
    assert_eq!(cx.update(|cx| terminal.read(cx).pending_pointer().map(str::to_string)).as_deref(), Some(prelude.as_str()), "the pane knows what waits");

    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        say(&view, "and the lexer?", window, cx);
        say(&view, "and the parser?", window, cx);
    })
    .unwrap();
    let told = told_words();
    assert_eq!(told.len(), 2, "{told:?}");
    assert_eq!(told[0], format!("{prelude}\n\nand the lexer?"), "the first words carry the pointer, with the line that says where the person's words begin");
    assert_eq!(told[1], "and the parser?", "a second message sent before the echo comes does not carry it again");
}

#[gpui_kit::test]
fn a_field_that_the_switch_made_has_the_pointer_already_and_the_pane_does_not_give_it_twice(cx: &mut TestAppContext) {
    let up = vec![Event::Reset, Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("pointer-again-s2".into()) }];
    let (_guard, handle, terminal, view) = chat_window(cx, true, up);
    let pointer = crate::handoff::first_prompt("Claude Code", "/w", crate::handoff::Where::File(std::path::Path::new("/tmp/pointer-again-brief.md")));
    let prelude = crate::handoff::quiet_prelude(&pointer);
    // The switch hands the words to the field and to the pane at once (`replace_chat_in_pane`).
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| terminal.waits_with_pointer(&prelude, cx));
        let carry = view.read(cx).carry_over(cx);
        view.update(cx, |view, cx| view.restore_after_restart(carry, Some(prelude.clone()), window, cx));
    })
    .unwrap();
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        say(&view, "and the lexer?", window, cx);
    })
    .unwrap();
    let told = told_words();
    assert_eq!(told, [format!("{prelude}\n\nand the lexer?")], "the words go once, and they are the field's own");
}
