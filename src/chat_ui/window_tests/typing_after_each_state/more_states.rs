//! More states of a Thread after which a person must still be able to type: while a turn streams, after a paste, with an input method composing, after Stop, after a card is
//! answered and after the pane is split. They use the same hand and the same looks as the cells of the file above (`type_into`: every letter is a key of the window's own input
//! path and the frame after it is looked at), so a cell that fails is the same kind of finding: a field that took no letters, or lost the keyboard, or was not drawn.

use super::*;
use crate::chat_ui::ask_card::Act;

fn asking(text: &str) -> Vec<Event> {
    vec![Event::User { text: text.into(), queued: false, files: Vec::new() }, Event::Working { doing: Some("writing".into()), secs: 0 }]
}

fn code_chunk(lines: usize) -> String {
    let mut text = String::from("```rust\n");
    for at in 0..lines {
        text.push_str(&format!("fn part_{at}() -> usize {{ {at} }}\n"));
    }
    text.push_str("```\n");
    text
}

#[gpui_kit::test]
fn letters_go_to_the_field_while_a_turn_streams_between_its_chunks_and_when_a_long_chunk_lands(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = open_thread(cx, asking("explain the build"));
    let mut typed = String::new();
    for round in 0..12 {
        hears(cx, &terminal, &view, vec![Event::Said { text: format!("Part {round} of the answer, with `code` and **bold** words. "), fresh: round == 0 }]);
        pass(cx, Duration::from_millis(40));
        let after = type_into(cx, handle, &view, "k", &format!("a letter after chunk {round} of a streaming turn"));
        typed.push('k');
        assert_eq!(after.draft, typed, "chunk {round}: what was typed is all there");
    }
    // A code block of three hundred lines lands in one go, and the list grows by a screen and more under the field.
    hears(cx, &terminal, &view, vec![Event::Said { text: code_chunk(300), fresh: false }]);
    let after = type_into(cx, handle, &view, "z", "a letter after a chunk of three hundred lines");
    assert_eq!(after.draft, format!("{typed}z"));
    // A thought, a call that begins and ends, and a plan in the same turn: each changes the rows over the field.
    hears(
        cx,
        &terminal,
        &view,
        vec![
            Event::Thought { text: "Looking at what the build does.".into() },
            Event::ToolBegan { id: "t1".into(), title: "Run cargo build".into(), kind: "execute".into(), parent: None, agent: None, args: None },
            Event::ToolEnded { id: "t1".into(), title: "Run cargo build".into(), ok: true, details: Vec::new(), stopped: false },
        ],
    );
    type_into(cx, handle, &view, "y", "a letter after a thought and a call");
    pass(cx, Duration::from_secs(2));
    type_into(cx, handle, &view, "x", "a letter two seconds on, the turn still running");
}

#[gpui_kit::test]
fn letters_go_to_the_field_after_words_a_long_text_and_a_picture_were_pasted(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = open_thread(cx, Vec::new());
    type_into(cx, handle, &view, "ab", "before any paste");
    cx.update(|app| app.write_to_clipboard(gpui_kit::ClipboardItem::new_string("pasted words ".into())));
    dispatch_then_read(cx, handle, Box::new(Paste), |_, _| ());
    let after = type_into(cx, handle, &view, "c", "after words were pasted");
    assert!(after.draft.starts_with("abpasted words"), "the pasted words are in the draft: {after:?}");
    // A long log: it may become a file that goes along with the message or stay words in the field, and the field must take letters either way.
    let long = "a line of a pasted log with some numbers 12345 in it\n".repeat(4000);
    cx.update(|app| app.write_to_clipboard(gpui_kit::ClipboardItem::new_string(long)));
    dispatch_then_read(cx, handle, Box::new(Paste), |_, _| ());
    type_into(cx, handle, &view, "d", "after a long text was pasted");
    // One line of a million letters with no break in it.
    cx.update(|app| app.write_to_clipboard(gpui_kit::ClipboardItem::new_string("y".repeat(1_000_000))));
    dispatch_then_read(cx, handle, Box::new(Paste), |_, _| ());
    type_into(cx, handle, &view, "e", "after a line of a million letters was pasted");
    // A picture.
    let png = gpui_kit::Image::from_bytes(gpui_kit::ImageFormat::Png, vec![0x89, b'P', b'N', b'G', 1, 2, 3, 4]);
    cx.update(|app| app.write_to_clipboard(gpui_kit::ClipboardItem::new_image(&png)));
    dispatch_then_read(cx, handle, Box::new(Paste), |_, _| ());
    type_into(cx, handle, &view, "f", "after a picture was pasted");
    // Undo takes the paste back and the letters still go in.
    cx.update_window(handle, |_, window, cx| {
        window.press("cmd-z", cx);
        window.render_frame(cx);
    })
    .unwrap();
    type_into(cx, handle, &view, "g", "after an undo");
}

/// An input method marks `text` in the field (`selected` is what the method keeps selected inside it); what the field made of it is read in the same update.
fn mark(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, text: &str, selected: std::ops::Range<usize>) -> (Look, bool) {
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| input.replace_and_mark_text_in_range(None, text, Some(selected), window, cx));
        let seen = look(view, window, cx);
        let still_marked = composer.update(cx, |input, cx| input.marked_text_range(window, cx)).is_some();
        (seen, still_marked)
    })
    .unwrap()
}

fn is_marked(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> bool {
    cx.update_window(handle, |_, window, cx| {
        let composer = view.read(cx).composer.clone();
        composer.update(cx, |input, cx| input.marked_text_range(window, cx)).is_some()
    })
    .unwrap()
}

#[gpui_kit::test]
fn a_composition_of_an_input_method_stays_marked_through_the_chunks_of_a_streaming_turn_and_through_a_stop(cx: &mut TestAppContext) {
    let _clock = widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = open_thread(cx, asking("write the notes"));
    type_into(cx, handle, &view, "ab", "letters before the composition, in a turn");
    let (first, marked) = mark(cx, handle, &view, "п", 0..1);
    assert!(marked, "the letter is marked");
    assert_eq!(first.draft, "abп");
    // The agent goes on talking while the word is being composed: the rows over the field change and the mark stays.
    for round in 0..4 {
        hears(cx, &terminal, &view, vec![Event::Said { text: format!("More of the answer, part {round}. "), fresh: round == 0 }]);
        pass(cx, Duration::from_millis(60));
        assert!(is_marked(cx, handle, &view), "chunk {round}: the composition is still marked");
    }
    let (second, marked) = mark(cx, handle, &view, "пр", 0..2);
    assert!(marked && second.draft == "abпр", "the longer composition: {second:?}");
    assert!(second.caret != first.caret, "the longer mark moves the caret");
    // Stop is pressed on the button while the word is composed, and the turn ends.
    view.update(cx, |view, cx| view.stop(cx));
    hears(cx, &terminal, &view, vec![Event::Done { how: How::Stopped, words: "stopped".into(), secs: 2 }]);
    pass(cx, Duration::from_millis(300));
    assert!(is_marked(cx, handle, &view), "the end of the turn does not take the composition away");
    let committed = cx
        .update_window(handle, |_, window, cx| {
            let composer = view.read(cx).composer.clone();
            composer.update(cx, |input, cx| input.replace_text_in_range(None, "привет", window, cx));
            look(&view, window, cx)
        })
        .unwrap();
    assert_eq!(committed.draft, "abпривет");
    assert!(!is_marked(cx, handle, &view), "the word that was picked is not marked");
    type_into(cx, handle, &view, "!", "a letter after the word of the input method");
}

#[derive(Debug, Clone, Copy)]
enum StopBy {
    Button,
    Escape,
}

#[gpui_kit::test]
fn letters_go_to_the_field_after_stop_by_the_button_and_by_escape_and_after_the_stopped_turn_ends(cx: &mut TestAppContext) {
    for by in [StopBy::Button, StopBy::Escape] {
        forget_told();
        let _clock = widgets::step_clock_in_test();
        let (_guard, handle, terminal, view) = open_thread(cx, asking("run everything"));
        // The button stops with words in the field. Escape stops only an empty field: with words in it Escape is not the stop, so that a person never loses a draft to it.
        let before = match by {
            StopBy::Button => "next ",
            StopBy::Escape => "",
        };
        if !before.is_empty() {
            type_into(cx, handle, &view, before, &format!("{by:?}: typed while the turn runs"));
        }
        match by {
            StopBy::Button => view.update(cx, |view, cx| view.stop(cx)),
            StopBy::Escape => cx
                .update_window(handle, |_, window, cx| {
                    window.press("escape", cx);
                    window.render_frame(cx);
                })
                .unwrap(),
        }
        assert!(said_so().iter().any(|said| matches!(said, chat::Input::Cancel)), "{by:?}: the agent was told to stop: {:?}", said_so());
        let after = type_into(cx, handle, &view, "a", &format!("{by:?}: after Stop, before the agent has answered it"));
        assert_eq!(after.draft, format!("{before}a"), "{by:?}: Stop did not take the words from the field");
        pass(cx, Duration::from_millis(400));
        hears(cx, &terminal, &view, vec![Event::Done { how: How::Stopped, words: "stopped".into(), secs: 2 }]);
        pass(cx, Duration::from_millis(400));
        let after = type_into(cx, handle, &view, "b", &format!("{by:?}: after the stopped turn ended"));
        assert_eq!(after.draft, format!("{before}ab"));
        // A second turn goes and is stopped too: the field is the same field.
        hears(cx, &terminal, &view, asking("again"));
        view.update(cx, |view, cx| view.stop(cx));
        hears(cx, &terminal, &view, vec![Event::Done { how: How::Stopped, words: "stopped".into(), secs: 1 }]);
        type_into(cx, handle, &view, "c", &format!("{by:?}: after a second stop"));
    }
}

#[gpui_kit::test]
fn letters_go_to_the_field_after_a_permission_card_is_allowed_and_after_it_is_refused(cx: &mut TestAppContext) {
    for allow in [true, false] {
        let (_guard, handle, terminal, view) = super::super::permit_card::asked(cx);
        let note = |what: &str| format!("allow {allow}: {what}");
        // The keys of the card: Tab brings the ring to the first button (Allow once) and Space presses it; a second Tab goes to Always allow and a third to Reject.
        cx.update_window(handle, |_, window, cx| {
            window.press("tab", cx);
            window.render_frame(cx);
            if !allow {
                window.press("tab", cx);
                window.render_frame(cx);
                window.press("tab", cx);
                window.render_frame(cx);
            }
            window.press("space", cx);
            window.render_frame(cx);
        })
        .unwrap();
        assert!(said_so().iter().any(|said| matches!(said, chat::Input::Answer { ask: 1, .. })), "{}: the answer went to the agent: {:?}", note("the card"), said_so());
        // The agent hears it and says so: the card goes and the turn goes on.
        hears(cx, &terminal, &view, vec![Event::Answered { id: 1, label: Some(if allow { "Allow once" } else { "Reject" }.into()), ok: allow }]);
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.ask_sync(window, cx))).unwrap();
        let after = type_into(cx, handle, &view, "ok", &note("right after the card was answered"));
        assert_eq!(after.draft, "ok");
        hears(cx, &terminal, &view, vec![Event::Said { text: "Done.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 3 }]);
        pass(cx, Duration::from_millis(300));
        type_into(cx, handle, &view, "!", &note("after the turn ended"));
    }
}

#[gpui_kit::test]
fn letters_go_to_the_field_after_a_question_card_is_answered_by_a_pick(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = super::super::ask_attach::asked(cx, super::super::ask_attach::question(false, false, None));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.ask_act(Act::Row(1), window, cx);
            view.ask_act(Act::Send, window, cx);
        });
    })
    .unwrap();
    hears(cx, &terminal, &view, vec![Event::Answered { id: 31, label: Some("Right".into()), ok: true }]);
    cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.ask_sync(window, cx))).unwrap();
    let after = type_into(cx, handle, &view, "thanks", "right after the question was answered");
    assert_eq!(after.draft, "thanks");
    hears(cx, &terminal, &view, vec![Event::Said { text: "Going right.".into(), fresh: true }]);
    pass(cx, Duration::from_millis(200));
    type_into(cx, handle, &view, "!", "a chunk after the question was answered");
}

#[gpui_kit::test]
fn letters_go_to_the_field_after_the_pane_is_split_and_in_the_new_pane_beside_it(cx: &mut TestAppContext) {
    for stacked in [false, true] {
        let (_guard, handle, tab, _terminals) = tab_window(cx, 2, false, stacked, false);
        cx.update(crate::app::bind_keys);
        let (old, new) = (thread_of(cx, &tab, 0), thread_of(cx, &tab, 1));
        let note = |what: &str| format!("stacked {stacked}: {what}");
        // One pane, in which a few words are typed.
        tab.update(cx, |tab, cx| {
            tab.shown[1] = false;
            cx.notify();
        });
        give_the_keyboard(cx, handle, &old);
        type_into(cx, handle, &old, "ab", &note("the only pane"));
        // The pane is split: the second Thread comes up beside (or under) it and the first one is narrower (or lower) from the next frame on.
        tab.update(cx, |tab, cx| {
            tab.shown[1] = true;
            cx.notify();
        });
        cx.run_until_parked();
        let after = type_into(cx, handle, &old, "cd", &note("the old pane, right after the split"));
        assert_eq!(after.draft, "abcd", "{}", note("the words of the old pane are all there"));
        assert_eq!(draft_of(cx, &new), "", "{}", note("the new pane has a field of its own and it is empty"));
        // The person goes to the new pane and writes there, and the old pane keeps its words.
        give_the_keyboard(cx, handle, &new);
        type_into(cx, handle, &new, "xy", &note("the new pane"));
        assert_eq!(draft_of(cx, &old), "abcd", "{}", note("the old pane kept its words"));
        give_the_keyboard(cx, handle, &old);
        let back = type_into(cx, handle, &old, "!", &note("back in the old pane"));
        assert_eq!(back.draft, "abcd!");
        // And the pane that was split off is closed again: the old pane is the whole tab, and takes letters.
        tab.update(cx, |tab, cx| {
            tab.shown[1] = false;
            cx.notify();
        });
        cx.run_until_parked();
        give_the_keyboard(cx, handle, &old);
        type_into(cx, handle, &old, "?", &note("the old pane, alone again"));
    }
}
