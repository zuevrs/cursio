//! A Thread that goes on with another agent, in the first frame after the press (build81_thread_ready_start, `b6`; `build77_thread_first`). The window
//! gives the pane that takes the old one's place the rows that the old agent said and the note that marks the switch (`Continued with Codex ...`)
//! before the new program has told a word (`Workspace::replace_chat_in_pane`), so the first frame has them, the field takes words at once, what is
//! said then waits in the strip and goes to the new agent the moment that one is up, AFTER the pointer to the brief that the window says to it as
//! its first message (`Terminal::pointer_waits`), and the quiet line says that the new agent starts. How the brief of the switch is made is not
//! here: it is made from the Thread's own rows, or from the old agent's session file, with no model call (`src/handoff.rs`).
//!
//! These tests found that the rows of a switch were NOT drawn before the new agent was up: the list was not built for a Thread whose agent is on its
//! way (`ChatView::sync`), whatever the window had put in it. The rows that a switch carries over (`ChatLog::voices`) are built at once now.

use super::edit_and_revert::Boxes;
use super::*;
use crate::chat::{Event, How, Item};

/// The window drawn ONCE at `width` by `height`: the first look at it. The list is made in that look (its rows are `view.rows`), and the frame
/// names the controls that it drew (a list lays its rows out in the frames that follow, so their boxes are not asked for here).
fn first_frame(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, width: f32, height: f32) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
        crate::probe::forget();
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

/// The window drawn a few frames at `width` by `height`, at the time that it is, and the boxes that are named in the last of them.
fn settled(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, width: f32, height: f32) -> Boxes {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(width), px(height)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            view.update(cx, |_, cx| cx.notify());
            window.render_frame(cx);
        }
        crate::probe::forget();
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        boxes_drawn()
    })
    .expect("the window is open")
}

/// What `replace_chat_in_pane` puts in the new pane, in its order: who the Thread is with, the rows of the old agent (each by the agent that said
/// it), and the note of the switch. The new program has said nothing yet but that it began.
fn switched(cx: &mut TestAppContext) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let begun = vec![Event::Reset, Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: false, session: None }];
    let (guard, handle, terminal, view) = chat_window(cx, true, begun);
    cx.update(|cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.chat_put_by(Item::User { text: "Refactor the parser".into(), queued: false, files: Vec::new() }, "Claude Code", cx);
            terminal.chat_put_by(Item::Said("Done: the parser keeps going after an error.".into()), "Claude Code", cx);
            terminal.chat_put_by(Item::Footer { how: How::Fine, words: "done".into(), secs: 3 }, "Claude Code", cx);
            terminal.chat_put(Item::Note { text: "Continued with Codex \u{b7} Summary".into(), bad: false }, cx);
        });
        // The window makes the view of the new pane after these rows are put (`chat_changed`), so its first `sync` has them; here the view
        // stands first, and is told so.
        view.update(cx, |view, cx| view.sync(cx));
    });
    (guard, handle, terminal, view)
}

#[gpui_kit::test]
fn the_rows_and_the_note_of_a_switch_are_drawn_in_the_first_frame_and_the_field_takes_words_before_the_new_agent_is_up(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, _terminal, view) = switched(cx);
    forget_told();
    let first = first_frame(cx, handle, &view, 860.0, 700.0);
    let rows = cx.update(|cx| view.read(cx).rows.len());
    assert!(rows >= 4, "the first look has the rows of the old agent and the note as the rows of the list: {rows}");
    assert!(first.contains_key("chat-transcript"), "and the list is drawn: {:?}", first.keys().collect::<Vec<_>>());
    assert!(first.contains_key("chat-field") && first.contains_key("chat-input"), "with the field under it: {:?}", first.keys().collect::<Vec<_>>());
    let later = settled(cx, handle, &view, 860.0, 700.0);
    assert!(later.contains_key("msg-box-0"), "the rows are laid out in the frames that follow: {:?}", later.keys().collect::<Vec<_>>());
    assert!(cx.update(|cx| view.read(cx).takes_words(cx)), "the field takes words while the new agent is on its way");
    assert!(!first.contains_key("chat-live-line"), "the quiet line has not come yet: it comes 300 ms after the first frame");
}

#[gpui_kit::test]
fn a_message_said_in_the_first_frames_of_a_switch_waits_for_the_new_agent_and_goes_to_it_once_with_the_old_rows_standing_above(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = switched(cx);
    forget_told();
    settled(cx, handle, &view, 860.0, 700.0);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("and now the tests", window, cx));
            view.empty = false;
            view.send(window, cx);
        });
        assert_eq!(view.read(cx).held_words(), ["and now the tests"], "it waits in the strip");
        assert!(said_so().is_empty(), "and the new agent is told nothing before it is up");
    })
    .unwrap();
    // Mended by build240 (his A709): the line of a start comes `START_AFTER` (six seconds since fix478, his A998d) after the start began, in a switch as in a new Thread; the chip of the queue
    // is there from the first frame.
    crate::widgets::advance_clock(crate::chat_ui::live_line::START_AFTER);
    let later = settled(cx, handle, &view, 860.0, 700.0);
    assert!(later.contains_key("chat-foot-chip-queue"), "the chip of the queue over the field has it: {:?}", later.keys().collect::<Vec<_>>());
    assert!(later.contains_key("chat-live-line"), "and the quiet line says that the agent starts, under the last row: {:?}", later.keys().collect::<Vec<_>>());
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s-2".into()) }], cx);
            cx.notify();
        });
        window.render_frame(cx);
    })
    .unwrap();
    let told: Vec<String> = said_so()
        .into_iter()
        .filter_map(|input| match input {
            crate::chat::Input::Say { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(told, ["and now the tests"], "told to the new agent once, in the frame in which it is up");
    assert!(cx.update(|cx| view.read(cx).held_words().is_empty()), "and nothing waits any more");
}

#[gpui_kit::test]
fn what_is_said_while_the_new_agent_starts_goes_after_the_pointer_to_the_brief_and_never_before_it(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let (_guard, handle, terminal, view) = switched(cx);
    // The window waits to say its own first message to the new agent, the pointer to the brief (`Workspace::replace_chat_in_pane`).
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.pointer_waits = true));
    forget_told();
    settled(cx, handle, &view, 860.0, 700.0);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("and now the tests", window, cx));
            view.empty = false;
            view.send(window, cx);
        });
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&[Event::Hello { who: "Codex".into(), cwd: "/w".into(), ready: true, session: Some("s-2".into()) }], cx);
            cx.notify();
        });
        window.render_frame(cx);
        assert!(said_so().is_empty(), "the agent is up and the pointer has not gone: the words wait, the agent reads where the work came from first");
        assert_eq!(view.read(cx).held_words(), ["and now the tests"], "and they stand in the strip");
        // The pointer went (`say_files_when_up` clears the flag) and the agent has taken it as its first message: the words follow it.
        terminal.update(cx, |terminal, cx| {
            terminal.pointer_waits = false;
            terminal.hears(&[Event::User { text: "Carried over from Claude Code".into(), queued: false, files: Vec::new() }], cx);
            cx.notify();
        });
        window.render_frame(cx);
    })
    .unwrap();
    let told: Vec<String> = said_so()
        .into_iter()
        .filter_map(|input| match input {
            crate::chat::Input::Say { text, .. } => Some(text),
            _ => None,
        })
        .collect();
    assert_eq!(told, ["and now the tests"], "told once, after the pointer");
    assert!(cx.update(|cx| view.read(cx).held_words().is_empty()), "and nothing waits any more");
}
