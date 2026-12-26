//! A message said while the agent is still on its way up waits in the window and is told to the agent once, in order, in the frame in which
//! the agent is up (build81_thread_ready_start, `b2`; the owner's answer A471: a new Thread opens ready). The field takes words from the first
//! frame; what is said before `Hello { ready: true }` stands in the strip over the field, in the look of any message that waits, and goes the
//! moment the agent is ready. Each test is told the way the program of the pane tells it (`chat::Event`s by hand: no agent runs), and what the
//! window tells the agent is read from `told` (`said_so`).

use super::*;
use crate::chat::{Event, Input};
use crate::chat_states::NOT_SENT_NOT_OPEN;
use crate::scrollsave;

const WHO: &str = "Claude Code";

/// What the program tells first in a new Thread: it has begun, and the agent is not up.
pub(super) fn on_its_way() -> Vec<Event> {
    vec![Event::Reset, Event::Hello { who: WHO.into(), cwd: "/w".into(), ready: false, session: None }]
}

/// The agent says that it is up.
pub(super) fn up() -> Event {
    Event::Hello { who: WHO.into(), cwd: "/w".into(), ready: true, session: Some("s-1".into()) }
}

/// The start did not come to anything: the program says why and ends.
pub(super) fn failed() -> Vec<Event> {
    vec![Event::Note { text: "no session: the adapter ended before it answered".into(), bad: true }, Event::Over]
}

/// A person says `text`: it is typed into the field and Return is pressed.
pub(super) fn say(view: &Entity<ChatView>, text: &str, window: &mut Window, cx: &mut App) {
    view.update(cx, |view, cx| {
        view.composer.update(cx, |input, cx| input.set_value(text, window, cx));
        view.empty = false;
        view.send(window, cx);
    });
}

/// What the window told the agent, as the words of each message.
pub(super) fn told_words() -> Vec<String> {
    said_so()
        .into_iter()
        .filter_map(|input| match input {
            Input::Say { text, .. } => Some(text),
            _ => None,
        })
        .collect()
}

/// The notes of the window's own, said quietly, that the conversation holds.
fn quiet_notes(terminal: &Entity<Terminal>, cx: &App) -> Vec<String> {
    terminal
        .read(cx)
        .chat()
        .map(|log| {
            log.items
                .iter()
                .filter_map(|item| match item {
                    Item::Note { text, bad: false } => Some(text.clone()),
                    _ => None,
                })
                .collect()
        })
        .unwrap_or_default()
}

/// The agent says something, and the window looks once at what it was told. The pane tells its observers after what the program printed
/// (`Terminal::hears` does not: the Thread's view reads the log in `sync` when it is told that the pane changed).
pub(super) fn hear(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, events: Vec<Event>) {
    cx.update_window(handle, |_, window, cx| {
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&events, cx);
            cx.notify();
        });
        window.render_frame(cx);
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_message_said_while_the_agent_starts_waits_and_goes_once_and_in_order_when_it_is_up(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, on_its_way());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        say(&view, "first words", window, cx);
        say(&view, "second words", window, cx);
        assert_eq!(view.read(cx).held_words(), ["first words", "second words"], "both are held, in the order they were said");
        assert!(view.read(cx).draft(cx).is_empty(), "the field is empty again: the words are in the Thread and in the strip");
        assert!(told_words().is_empty(), "nothing was told to an agent that is not up: the program does not read it yet");
        // The first of a Thread that begins is a row of the conversation (`first_words_window`); what is said after it is the card of the chip `Queue`
        // over the field (build125), which is opened to see it.
        let drawn = frames_with_card(window, cx, &view, "chat-foot-chip-queue");
        assert!(drawn.contains_key("chat-queued-strip"), "the second stands in the card over the field: {:?}", drawn.keys().collect::<Vec<_>>());
        assert!(drawn.contains_key("queue-more-0") && !drawn.contains_key("queue-more-1"), "one row, for the second, with the menu of any queued row");
    })
    .unwrap();
    hear(cx, handle, &terminal, vec![up()]);
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(told_words(), ["first words", "second words"], "told at the look after the hello, each once, in order");
        assert!(view.read(cx).held_words().is_empty(), "and nothing waits any more");
        // Another change of the Thread and another look: nothing is told a second time.
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Note { text: "a note".into(), bad: false }], cx));
        window.render_frame(cx);
        window.render_frame(cx);
        assert_eq!(told_words().len(), 2, "never twice");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_field_of_a_thread_that_starts_takes_words_and_never_says_it_is_connecting(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, on_its_way());
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        let says = view.read(cx).says.clone();
        assert!(!says.contains("Connecting to"), "the grey words are the ordinary ones: {says:?}");
        assert_eq!(says, "Ask anything, @ for files");
        assert!(view.read(cx).takes_words(cx), "the field takes words while the agent is on its way");
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_waiting_message_can_be_taken_back_or_changed_or_moved_and_is_never_told_in_the_meantime(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, on_its_way());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        // The first message of a Thread that begins is a row of the conversation and has no line in the strip (`first_words_window`): the places
        // below are those of the lines of the strip, and the row never moves, is not taken back and is not changed.
        for words in ["row", "one", "two", "three"] {
            say(&view, words, window, cx);
        }
        // Moved: "three" goes before "one".
        view.update(cx, |view, cx| view.queue_move(2, 0, cx));
        assert_eq!(view.read(cx).held_words(), ["row", "three", "one", "two"]);
        // Taken back: "one" is gone and is not told.
        assert!(view.update(cx, |view, cx| view.unqueue(1, "one".into(), cx)));
        assert_eq!(view.read(cx).held_words(), ["row", "three", "two"]);
        // Changed: "two" comes back into the field to be written again, and leaves the strip.
        view.update(cx, |view, cx| view.queue_edit(1, "two".into(), Vec::new(), window, cx));
        assert_eq!(view.read(cx).held_words(), ["row", "three"]);
        assert_eq!(view.read(cx).draft(cx), "two");
    })
    .unwrap();
    hear(cx, handle, &terminal, vec![up()]);
    assert_eq!(told_words(), ["row", "three"], "only what is still waiting goes");
}

#[gpui_kit::test]
fn a_command_of_the_windows_own_cannot_be_run_before_there_is_an_agent_and_is_said_so_and_not_held(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, on_its_way());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        say(&view, "/model", window, cx);
        assert!(view.read(cx).held_words().is_empty(), "a command of the window is not an agent's: it is not held");
        assert!(told_words().is_empty());
        assert!(quiet_notes(&terminal, cx).iter().any(|note| note == "The Thread is not ready yet."), "{:?}", quiet_notes(&terminal, cx));
        // The agent's own words are its own: they wait with the rest and go when it is up. Mended to the new fact in Claude's documented names: `/review` is a door to its screen now, so the
        // words that wait are the ones of a command that the Thread sends (`/init`).
        say(&view, "/init the notes", window, cx);
    })
    .unwrap();
    hear(cx, handle, &terminal, vec![up()]);
    assert!(told_words().iter().any(|words| words == "/init the notes"), "{:?}", told_words());
}

#[gpui_kit::test]
fn a_start_that_failed_keeps_what_waited_and_says_nothing_more_of_not_being_sent(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, on_its_way());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        say(&view, "keep this one", window, cx);
    })
    .unwrap();
    hear(cx, handle, &terminal, failed());
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).held_words(), ["keep this one"], "the message is not lost with the start");
        assert!(told_words().is_empty(), "and it was not told to anyone");
        // It stands in the conversation, where the person said it, and its mark says that it was not sent (`first_words_window`).
        assert_eq!(terminal.read(cx).chat().and_then(|log| log.early_mark(0)), Some(chat::Early::NotSent));
        // Return with an empty field says nothing: there is a message that waits, and no word was written.
        view.update(cx, |view, cx| view.send(window, cx));
        // Mended to the new fact (b2415): the field stays under the band of a Thread that ended, so more words are the way back, as the first were: they are held with it
        // and the Thread is asked to begin again (`resume_by_message`). Nothing says that they were not sent.
        say(&view, "and this", window, cx);
        let refused = terminal
            .read(cx)
            .chat()
            .map_or(0, |log| log.items.iter().filter(|item| matches!(item, Item::Note { text, bad: true } if text == NOT_SENT_NOT_OPEN)).count());
        assert_eq!(refused, 0, "the Thread of a failed start that holds a message says nothing more of it");
        // The restart carries them on (`Try again`): what waited is what the next Thread of the pane holds, in the order that it was said.
        let carried = view.read(cx).carry_over(cx);
        assert_eq!(carried.4.iter().map(|held| held.words.as_str()).collect::<Vec<_>>(), ["keep this one", "and this"]);
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_new_thread_of_a_try_again_sends_what_waited_when_its_agent_is_up_and_the_brief_of_the_restart_goes_with_the_first(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, on_its_way());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        say(&view, "keep this one", window, cx);
    })
    .unwrap();
    hear(cx, handle, &terminal, failed());
    // `Try again`: the pane is begun anew and the view that follows is given what the old one held (`restore_after_restart`).
    cx.update_window(handle, |_, window, cx| {
        let carry = view.read(cx).carry_over(cx);
        terminal.update(cx, |terminal, cx| terminal.hears(&on_its_way(), cx));
        view.update(cx, |view, cx| {
            view.held.clear();
            view.restore_after_restart(carry, Some("Earlier in this chat: …".to_string()), window, cx);
        });
        assert_eq!(view.read(cx).held_words(), ["keep this one"], "the new Thread holds it");
    })
    .unwrap();
    hear(cx, handle, &terminal, vec![up()]);
    let told = told_words();
    assert_eq!(told.len(), 1, "told once: {told:?}");
    assert!(told[0].ends_with("keep this one"), "{told:?}");
    assert!(told[0].starts_with("Earlier in this chat"), "the brief of the restart goes with the first message: {told:?}");
}

#[gpui_kit::test]
fn what_the_old_view_gives_up_goes_to_the_view_of_the_pane_that_takes_its_place_and_is_told_once_when_that_agent_is_up(cx: &mut TestAppContext) {
    // `Try again`, `Resume Thread` and `Continue in a copy` make a NEW pane with a new view (`Workspace::begin_again_keeping_held`): the old view gives
    // up what waited in its strip (so that the draft it saves as it is let go of is the field's only), the new pane is given the words
    // (`Terminal::pending_words`) and its view holds them after its first look. Here one pane stands for both.
    let (_guard, handle, terminal, view) = chat_window(cx, true, on_its_way());
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        say(&view, "keep me", window, cx);
        say(&view, "and me", window, cx);
    })
    .unwrap();
    let given = cx.update(|cx| view.update(cx, |view, _| view.give_up_held()));
    assert_eq!(given.iter().map(|row| (row.words.as_str(), &row.files)).collect::<Vec<_>>(), [("keep me", &Vec::<String>::new()), ("and me", &Vec::new())], "the words and the files of each, in order");
    assert!(cx.update(|cx| view.read(cx).held_words().is_empty()), "the old view holds nothing: its draft is the field's words only");
    // A start that gave no new pane puts them back, before what was said since.
    cx.update(|cx| view.update(cx, |view, cx| view.take_back_held(given.clone(), cx)));
    assert_eq!(cx.update(|cx| view.read(cx).held_words()), ["keep me", "and me"], "put back whole and in order");
    let given = cx.update(|cx| view.update(cx, |view, _| view.give_up_held()));
    cx.update(|cx| terminal.update(cx, |terminal, _| terminal.pending_words = given));
    cx.update(|cx| view.update(cx, |view, cx| view.sync(cx)));
    assert_eq!(cx.update(|cx| view.read(cx).held_words()), ["keep me", "and me"], "the new view holds what the pane was given");
    assert!(cx.update(|cx| terminal.read(cx).pending_words.is_empty()), "and takes it once");
    cx.update(|cx| view.update(cx, |view, cx| view.sync(cx)));
    assert_eq!(cx.update(|cx| view.read(cx).held_words()), ["keep me", "and me"], "a second look takes nothing more");
    assert!(told_words().is_empty(), "nothing is told before the agent is up");
    hear(cx, handle, &terminal, vec![up()]);
    assert_eq!(told_words(), ["keep me", "and me"], "told once each, in the order that they were said");
}

#[gpui_kit::test]
fn a_message_said_while_a_thread_wakes_waits_for_the_agent_that_comes_back(cx: &mut TestAppContext) {
    // A Thread let go while quiet (`asleep.rs`) is told that its agent is on the way again: `Asleep { on: false }` and a hello that is not ready. What is
    // said in that time waits like any other, and goes when the agent is up.
    let said = vec![
        Event::Asleep { on: true },
        Event::Asleep { on: false },
        Event::Hello { who: WHO.into(), cwd: "/w".into(), ready: false, session: Some("s-1".into()) },
    ];
    let (_guard, handle, terminal, view) = chat_window(cx, true, said);
    forget_told();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        say(&view, "are you back", window, cx);
        assert_eq!(view.read(cx).held_words(), ["are you back"]);
        assert!(told_words().is_empty());
    })
    .unwrap();
    hear(cx, handle, &terminal, vec![up()]);
    assert_eq!(told_words(), ["are you back"]);
}

#[gpui_kit::test]
fn what_waits_is_saved_with_the_draft_and_a_window_that_is_gone_before_the_agent_is_up_finds_it_in_the_field_again(cx: &mut TestAppContext) {
    let drafts = crate::testkit::scrollsave::use_test_draft_dir("held-draft");
    let state = drafts.path().to_path_buf();
    let (_guard, handle, terminal, view) = chat_window(cx, true, on_its_way());
    let keys = cx.update(|cx| view.read(cx).current_draft_keys(cx));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        say(&view, "first words", window, cx);
        say(&view, "second words", window, cx);
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| input.set_value("still typing", window, cx));
            view.empty = false;
            view.draft_save_now(cx);
        });
    })
    .unwrap();
    let saved = scrollsave::read_chat_draft_in(&state, &keys).expect("the draft file has it");
    assert_eq!(saved.text, "first words\n\nsecond words\n\nstill typing", "what waits comes first, in its order, then what is in the field");
    // The view and the program are gone between the press and the hello: a Thread of the same pane that is opened next has the words in its field.
    drop(view);
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&failed(), cx)));
    let (handle2, view2) = cx.update(|cx| {
        gpui_kit::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| ChatView::new(terminal.clone(), Theme::new(Appearance::Dark), "Menlo".into(), true, window, cx))
        })
        .expect("a window")
    });
    cx.update_window(handle2, |_, window, cx| {
        window.render_frame(cx);
        let field = view2.read(cx).draft(cx);
        assert_eq!(field, "first words\n\nsecond words\n\nstill typing", "nothing that was said is lost");
    })
    .unwrap();
}
