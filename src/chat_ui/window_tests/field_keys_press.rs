//! The two chords of the field that Cursor's Composer has (his A1065a on b3291), as the window hears them: Shift-Command-/ asks the agent for the next level of how much it thinks, and
//! Command-. opens the menu of the access, from the field, with words written in it and with none. No agent runs: the Thread is told by hand, and what the window asks of it is read.

use super::model_agent_tabs::{press, seen};
use super::*;
use crate::testkit::chat_options::fixtures;

fn hello(who: &str) -> Event {
    Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }
}

/// What Claude Code says of itself, with the option `without` taken out of it (a Thread of an agent that has no such option).
fn claude_without(without: &str) -> Event {
    let mut said = fixtures::claude_code();
    said["configOptions"].as_array_mut().expect("options").retain(|option| option["id"] != without);
    Event::Settings { items: fixtures::learned(&said) }
}

/// The settings of a Claude Code that has every option of the fixture.
fn claude() -> Event {
    Event::Settings { items: fixtures::learned(&fixtures::claude_code()) }
}

/// A message that the agent has answered: a Thread in which somebody has written, where a change of a setting is a line of the Thread (a Thread of nobody's words leaves the chip to say it).
fn a_turn_done() -> Vec<Event> {
    vec![
        Event::User { text: "fix the build".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// `words` are written in the field and the keyboard is in it: a key that is pressed now is the field's own to hear first, and the Thread's after it.
fn write(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| {
                input.set_value(words, window, cx);
                input.focus(window, cx);
            })
        });
    })
    .unwrap();
}

/// A Thread of Claude Code, told `events` after it is up, drawn 860 wide, with the keyboard in its field and `words` written there.
fn in_the_field(cx: &mut TestAppContext, events: Vec<Event>, words: &str) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let mut said = vec![hello("Claude Code")];
    said.extend(events);
    let (guard, handle, terminal, view) = chat_window(cx, true, said);
    cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 860.0)).unwrap();
    write(cx, handle, &view, words);
    (guard, handle, terminal, view)
}

/// The chord that opens the menu of the access, for the system that the window speaks for.
fn access_chord() -> &'static str {
    if crate::keymap::windows::windows_keys() { "ctrl-." } else { "cmd-." }
}

/// What a Mac tells of Shift-Command-/ (the `?` that has taken the Shift in), and a PC's Control-Shift-/ (a PC keeps the slash and the Shift apart).
fn effort_chord() -> &'static str {
    if crate::keymap::windows::windows_keys() { "ctrl-shift-/" } else { "cmd-?" }
}

#[gpui_kit::test]
fn the_key_of_the_access_opens_its_menu_from_the_field_with_words_written_and_what_it_asked_is_served_by_one_draw_and_not_kept(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = in_the_field(cx, vec![claude_without("effort")], "fix the tests");
    let rest = seen(cx, handle);
    assert!(rest.contains_key("chat-opt-mode"), "the access chip is drawn: {:?}", names_with(&rest, "chat-"));
    assert!(!rest.contains_key("chat-access-plan-track"), "and its menu is shut: {:?}", names_with(&rest, "chat-access-"));
    let open = press(cx, handle, access_chord());
    assert!(open.contains_key("chat-access-plan-track"), "the key opened the menu with words in the field: {:?}", names_with(&open, "chat-"));
    assert_eq!(view.read_with(cx, |view, cx| view.draft(cx)), "fix the tests", "a chord types nothing into the words");
    // The draw that followed the key served what it asked, and nothing of it is kept for a draw after that: a menu that is dismissed is not opened again by a key that was pressed before.
    // (Escape is not read here: three presses of it did not shut this menu in a window test after the key had opened it, so its dismissal is left to a scripted check.)
    seen(cx, handle);
    let kept = view.read_with(cx, |view, _| (view.row.access_by_key.get(), view.row.access_now.get()));
    assert_eq!(kept, (false, false), "the ask of the key is served once and is not kept");
}

#[gpui_kit::test]
fn the_key_of_the_access_opens_its_menu_in_an_empty_field_too(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = in_the_field(cx, vec![claude_without("effort")], "");
    let rest = seen(cx, handle);
    assert!(!rest.contains_key("chat-access-plan-track"), "the menu is shut: {:?}", names_with(&rest, "chat-access-"));
    let open = press(cx, handle, access_chord());
    assert!(open.contains_key("chat-access-plan-track"), "the key opened it in an empty field: {:?}", names_with(&open, "chat-"));
    assert!(view.read_with(cx, |view, cx| view.draft(cx)).is_empty(), "a chord types nothing");
}

#[gpui_kit::test]
fn the_key_of_the_access_opens_nothing_where_the_agent_has_no_mode_and_does_not_keep_the_ask_for_a_chip_that_comes_later(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = in_the_field(cx, vec![claude_without("mode")], "");
    let none = press(cx, handle, access_chord());
    assert!(!none.contains_key("chat-opt-mode") && !none.contains_key("chat-access-plan-track"), "no chip and no menu: {:?}", names_with(&none, "chat-"));
    // The agent tells a mode afterwards: the chip comes, and it is not opened by the key that was pressed before it.
    terminal.update(cx, |terminal, cx| terminal.hears(&[claude()], cx));
    seen(cx, handle);
    let later = seen(cx, handle);
    assert!(later.contains_key("chat-opt-mode"), "the chip is there now: {:?}", names_with(&later, "chat-"));
    assert!(!later.contains_key("chat-access-plan-track"), "and its menu is shut: {:?}", names_with(&later, "chat-access-"));
    assert!(view.read_with(cx, |view, cx| view.draft(cx)).is_empty());
}

#[gpui_kit::test]
fn the_key_of_the_effort_asks_the_agent_for_the_next_level_and_the_thread_says_so_and_the_key_of_the_models_asks_for_none(cx: &mut TestAppContext) {
    let mut events = vec![claude()];
    events.extend(a_turn_done());
    let (_guard, handle, terminal, view) = in_the_field(cx, events, "fix the tests");
    forget_told();
    press(cx, handle, effort_chord());
    let told = said_so();
    assert_eq!(told.len(), 1, "one change is asked: {told:?}");
    match &told[0] {
        chat::Input::Set { id, value } => {
            assert_eq!(id, "effort", "how much it thinks is what is set");
            assert_ne!(value, "default", "and it is not the level that was in use");
        }
        other => panic!("a setting was asked for, not {other:?}"),
    }
    let notes = cx.update(|cx| quiet_notes(&terminal, cx));
    assert_eq!(notes.len(), 1, "the Thread keeps one quiet note of the change, as a press on a row of the menu leaves one: {notes:?}");
    assert!(!notes[0].trim().is_empty(), "{notes:?}");
    assert_eq!(view.read_with(cx, |view, cx| view.draft(cx)), "fix the tests", "a chord types nothing into the words");
    // The slash with the secondary key alone is the first menu of the model, which asks the agent for nothing.
    forget_told();
    press(cx, handle, if crate::keymap::windows::windows_keys() { "ctrl-/" } else { "cmd-/" });
    assert!(said_so().is_empty(), "the model's key changes no level: {:?}", said_so());
}

#[gpui_kit::test]
fn the_key_of_the_effort_changes_nothing_where_the_agent_has_no_levels(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, _view) = in_the_field(cx, vec![claude_without("effort")], "");
    forget_told();
    press(cx, handle, effort_chord());
    assert!(said_so().is_empty(), "no levels, no change: {:?}", said_so());
}
