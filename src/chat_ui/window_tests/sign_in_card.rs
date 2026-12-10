//! The card that asks to sign in (`build240`, his A712: «и вот такие смущают сообщения как у pi», and his A710 that took `Not now` away): it says the fact
//! (`pi is not signed in`), one line of what to do and one button `Sign in` for the one way there is, and no button that lets it be: leaving is Escape. A name that
//! is a command (`Launch pi in the terminal`) is no label, a letter badge on a card with nothing to choose from is a question that is not asked, and what the agent
//! said of why is behind `Details`, in plain words, never in a block. While the card waits nothing runs, so the field's button is the arrow, not the square that
//! stops. No agent runs: the window is told by hand what the engine puts up.

use super::edit_and_revert::Boxes;
use super::*;
use crate::chat_ui::Detail;
use crate::chat::AskKind;
use crate::chat_states::continue_with::{Next, NextSource, Ready};
use crate::chat_ui::ask_card::{SIGN_IN, WayOn, send_label};
use crate::vendors::VendorId;

/// What the agent said of why it wants signing in, as the engine keeps it for the card.
const WHY: [&str; 2] = ["No API key found for the default provider.", "Use /login to log into a provider."];

/// The card the engine puts up for an agent that is not signed in: the ways it offers (the names that a person reads, and what the agent says of each way under
/// it) and what the agent said of why.
fn asks_to_sign_in(id: u64, who: &str, ways: &[(&str, &str)]) -> Event {
    Event::Ask {
        id,
        what: AskKind::Question,
        title: format!("{who} is not signed in"),
        details: WHY.iter().map(|line| Detail::Output((*line).to_string())).collect(),
        offers: ways.iter().map(|(name, _)| (*name).to_string()).collect(),
        shape: chat::Shape { notes: ways.iter().map(|(_, about)| (*about).to_string()).collect(), sign_in: true, ..chat::Shape::default() },
    }
}

/// The names of the boxes of one card that are drawn.
fn names_of(boxes: &Boxes, id: u64) -> Vec<String> {
    let prefix = format!("chat-ask-{id}-");
    let mut names: Vec<String> = boxes.keys().filter(|name| name.starts_with(&prefix)).map(|name| name.to_string()).collect();
    names.sort();
    names
}

fn drawn(names: &[String], wanted: &str) -> bool {
    names.iter().any(|name| name == wanted)
}

const ONE_WAY: [(&str, &str); 1] = [("Sign in in a terminal", "runs pi's own login")];

#[gpui_kit::test]
fn a_sign_in_with_one_way_is_a_line_and_one_button_with_no_letter_no_block_no_not_now_and_its_details_shut(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![asks_to_sign_in(41, "pi", &ONE_WAY)]);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let (ask, ix) = view.read(cx).ask_now(cx).expect("the card that asks");
            let spec = view.read(cx).ask_spec(&ask, ix, cx);
            assert!(spec.sign_in, "{spec:?}");
            assert_eq!(spec.question, "pi is not signed in", "the fact, with no question mark");
            assert!(spec.notes.is_empty(), "the title and the button say it, and no line says it again: {:?}", spec.notes);
            assert!(spec.rows.is_empty(), "one way is a button and not a row to pick: {spec:?}");
            assert_eq!(send_label(&spec), SIGN_IN);
            assert_eq!(spec.sign_tip.as_deref(), Some("runs pi's own login"), "what the agent says of the way is the tip of its button");
            for width in [410.0, 700.0] {
                let boxes = drawn_at(window, cx, width);
                let names = names_of(&boxes, 41);
                for wanted in ["chat-ask-41-0", "chat-ask-41-details"] {
                    assert!(drawn(&names, wanted), "at {width}: {wanted} is drawn: {names:?}");
                }
                // `chat-ask-41-1` was the button `Not now` (his A710 took it away: leaving is Escape).
                for unwanted in ["chat-ask-41-1", "chat-ask-41-0-badge", "chat-ask-41-skip", "chat-ask-41-code", "chat-ask-41-details-lines", "chat-ask-41-other", "chat-ask-41-field"] {
                    assert!(!drawn(&names, unwanted), "at {width}: {unwanted} is not drawn: {names:?}");
                }
            }
            // `Details` opens what the agent said, as plain lines; it is never the sunken block that a command is.
            click_named(window, cx, "chat-ask-41-details");
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let names = names_of(&drawn_at(window, cx, 700.0), 41);
            assert!(drawn(&names, "chat-ask-41-details-lines"), "Details opens the agent's words: {names:?}");
            assert!(!drawn(&names, "chat-ask-41-code"), "and they are no block: {names:?}");
        })
        .unwrap();
}

/// What a press on a button of a sign-in card tells the agent.
fn pressed(cx: &mut TestAppContext, ways: &[(&str, &str)], name: &'static str) -> Vec<chat::Input> {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![asks_to_sign_in(43, "pi", ways)]);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let _ = drawn_at(window, cx, 700.0);
            forget_told();
            click_named(window, cx, name);
            let told = said_so();
            forget_told();
            told
        })
        .unwrap()
}

#[gpui_kit::test]
fn sign_in_chooses_the_one_way(cx: &mut TestAppContext) {
    assert_eq!(pressed(cx, &ONE_WAY, "chat-ask-43-0"), [chat::Input::Answer { ask: 43, choice: Some(0) }], "Sign in is the way");
}

/// What a press of Escape on the card of a sign-in tells the agent.
fn escaped(cx: &mut TestAppContext, ways: &[(&str, &str)], id: u64) -> Vec<chat::Input> {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![asks_to_sign_in(id, "pi", ways)]);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let _ = drawn_at(window, cx, 700.0);
            forget_told();
            let key = gpui_kit::KeyDownEvent { keystroke: gpui_kit::Keystroke::parse("escape").expect("a key"), is_held: false, prefer_character_input: false };
            assert!(view.update(cx, |view, cx| view.ask_key(&key, window, cx)), "the card takes Escape");
            let told = said_so();
            forget_told();
            told
        })
        .unwrap()
}

#[gpui_kit::test]
fn escape_leaves_a_sign_in_and_chooses_no_way(cx: &mut TestAppContext) {
    assert_eq!(escaped(cx, &ONE_WAY, 43), [chat::Input::Answer { ask: 43, choice: None }], "Escape is no way: the engine ends the sign-in on none");
}

#[gpui_kit::test]
fn a_sign_in_with_several_ways_keeps_its_rows_and_has_no_button_to_give_it_up(cx: &mut TestAppContext) {
    let ways = [("Sign in with a browser", "opens a page to sign in"), ("Sign in in a terminal", "runs pi's own login")];
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![asks_to_sign_in(42, "pi", &ways)]);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let (ask, ix) = view.read(cx).ask_now(cx).expect("the card that asks");
            let spec = view.read(cx).ask_spec(&ask, ix, cx);
            assert_eq!(spec.rows.len(), 2, "{spec:?}");
            assert_eq!(spec.rows[1].label, "Sign in in a terminal", "the way that is a command is worded as what a person does");
            assert_eq!(spec.rows[1].note.as_deref(), Some("runs pi's own login"), "and what the agent says of it is under it");
            assert!(spec.sign_tip.is_none(), "only the one way of a card has a button to tip");
            let names = names_of(&drawn_at(window, cx, 700.0), 42);
            for wanted in ["chat-ask-42-0", "chat-ask-42-1"] {
                assert!(drawn(&names, wanted), "{wanted} is drawn: {names:?}");
            }
            assert!(!drawn(&names, "chat-ask-42-skip"), "the list has no Skip or Not now: leaving is Escape: {names:?}");
            forget_told();
            let key = gpui_kit::KeyDownEvent { keystroke: gpui_kit::Keystroke::parse("escape").expect("a key"), is_held: false, prefer_character_input: false };
            assert!(view.update(cx, |view, cx| view.ask_key(&key, window, cx)), "the card takes Escape");
            assert_eq!(said_so(), [chat::Input::Answer { ask: 42, choice: None }], "Escape on the list is no way too");
            forget_told();
        })
        .unwrap();
}

/// An agent that the window says the Thread could go on with.
fn ready(vendor: VendorId, id: &str, name: &str) -> Ready {
    Ready { vendor, id: id.to_string(), name: name.to_string() }
}

/// What a press on an agent's button or row tells the window: the ids that it was asked to go on with, and whether ⌥ was held.
type Told = std::rc::Rc<std::cell::RefCell<Vec<(String, bool)>>>;

/// Where the presses of the agent buttons of a window are heard (`ChatEvent::PickAgent`).
fn listen(cx: &mut TestAppContext, view: &gpui_kit::Entity<ChatView>) -> Told {
    let told = Told::default();
    let listening = told.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::PickAgent { id, alt } = event {
                listening.borrow_mut().push((id.clone(), *alt));
            }
        })
        .detach()
    });
    told
}

/// The window says `next` of what the Thread could go on with (it says nothing where it has not been told: a Thread it cannot switch).
fn say(cx: &mut TestAppContext, view: &gpui_kit::Entity<ChatView>, next: Next) {
    let source: NextSource = std::rc::Rc::new(move |_: &gpui_kit::App| Some(next.clone()));
    cx.update(|cx| view.update(cx, |view, _| view.set_next_agent_source(source)));
}

/// The words of the button for an agent, as the card of the agent has them.
fn continue_label(vendor: VendorId) -> String {
    format!("Continue with {}", vendor.spec().display_name)
}

/// What a sign-in card of `ways` draws of its way on to another agent when the window says `next` (none: nothing), and what a press on its button told the window.
struct Seen {
    /// What the card says of it (`ChatView::sign_in_way_on`, which the dock fills `Spec::way_on` from).
    way: WayOn,
    /// The names of the boxes that are drawn for it: `chat-continue-with` (the button), `chat-continue-with-more` (the chevron) and `chat-continue-with-none` (the line).
    names: Vec<String>,
    told: Vec<(String, bool)>,
}

fn way_on(cx: &mut TestAppContext, ways: &[(&str, &str)], next: Option<Next>, id: u64) -> Seen {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![asks_to_sign_in(id, "pi", ways)]);
    let told = listen(cx, &view);
    if let Some(next) = next {
        say(cx, &view, next);
    }
    let (way, names) = handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let way = view.read(cx).sign_in_way_on(cx);
            let boxes = drawn_at(window, cx, 700.0);
            let names: Vec<String> = boxes.keys().filter(|name| name.starts_with("chat-continue-with")).cloned().collect();
            if boxes.contains_key("chat-continue-with") {
                click_named(window, cx, "chat-continue-with");
            }
            (way, names)
        })
        .unwrap();
    let told = told.borrow().clone();
    Seen { way, names, told }
}

// A789b: the card `pi is not signed in` had `Details` and `Sign in` and nothing else, and Escape: no way on to an agent that is signed in. The limit line has `Continue with NAME`
// for the same trouble; the card takes the same button, for the same agent, as a quiet word beside `Sign in`. With ONE agent ready that is all there is: no chevron.
#[gpui_kit::test]
fn one_ready_agent_gives_the_button_and_no_chevron_and_a_press_goes_on_with_it(cx: &mut TestAppContext) {
    let several = [("Sign in with a browser", "opens a page to sign in"), ("Sign in in a terminal", "runs pi's own login")];
    for (ways, id, lifted) in [(&ONE_WAY[..], 46_u64, false), (&several[..], 47, false), (&ONE_WAY[..], 51, true)] {
        let next = Next { ready: vec![ready(VendorId::Claude, "claude-code", "Claude Code")], lifted };
        let seen = way_on(cx, ways, Some(next), id);
        assert_eq!(seen.names, ["chat-continue-with"], "{} way(s): the button is drawn and no chevron stands after it", ways.len());
        assert_eq!(seen.told, [("claude-code".to_string(), false)], "{} way(s): its press asks the window to go on with Claude Code, in this pane", ways.len());
        // A limit that lifted is the limit line's: a card that asks to sign in has none, and still has its way on.
        match seen.way {
            WayOn::Agents { label, list } => {
                assert_eq!(label, continue_label(VendorId::Claude), "the words of the button");
                assert_eq!(list.rows.len(), 1, "one agent is ready: {list:?}");
            }
            other => panic!("{} way(s), lifted {lifted}: one agent is ready: {other:?}", ways.len()),
        }
    }
}

// His A916a, the first case: with two agents ready the button names the one used last and a chevron at its right edge opens both, that one first; a press on a row goes on with it.
#[gpui_kit::test]
fn two_ready_agents_give_the_button_a_chevron_that_opens_both_with_the_one_used_last_first(cx: &mut TestAppContext) {
    // The window says them in the order it has them: the one used last first (`continue_with::ready_list`).
    let next = Next { ready: vec![ready(VendorId::Gemini, "gemini-cli", "Gemini CLI"), ready(VendorId::Codex, "codex", "Codex")], lifted: false };
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![asks_to_sign_in(48, "pi", &ONE_WAY)]);
    let told = listen(cx, &view);
    say(cx, &view, next);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            match view.read(cx).sign_in_way_on(cx) {
                WayOn::Agents { label, list } => {
                    assert_eq!(label, continue_label(VendorId::Gemini), "the button names the agent used last");
                    let ids: Vec<&str> = list.rows.iter().map(|row| row.id.as_str()).collect();
                    assert_eq!(ids, ["gemini-cli", "codex"], "the chevron opens both, the one used last first");
                }
                other => panic!("two agents are ready: {other:?}"),
            }
            let boxes = drawn_at(window, cx, 700.0);
            assert!(boxes.contains_key("chat-continue-with") && boxes.contains_key("chat-continue-with-more"), "the button and the chevron: {:?}", boxes.keys().collect::<Vec<_>>());
            assert!(!boxes.contains_key("chat-continue-with-none"), "an agent is ready, so the line that says none is not drawn");
            let (button, chevron) = (boxes["chat-continue-with"], boxes["chat-continue-with-more"]);
            assert!(chevron.0 + 1.0 >= button.0 + button.2, "the chevron stands at the right edge of the button, not over it: {button:?} {chevron:?}");
            // The chevron opens the list: a row for each, the one used last on top.
            click_named(window, cx, "chat-continue-with-more");
            let rows = ["agent-list-gemini-cli", "agent-list-codex"];
            let mut open = super::menus_and_slash::drawn_again(window, cx);
            for _ in 0..6 {
                if rows.iter().all(|row| open.contains_key(*row)) {
                    break;
                }
                open = super::menus_and_slash::drawn_again(window, cx);
            }
            assert!(rows.iter().all(|row| open.contains_key(*row)), "the list shows both agents: {:?}", open.keys().collect::<Vec<_>>());
            assert!(open[rows[0]].1 < open[rows[1]].1, "the one used last is the first row: {open:?}");
            // A press on the second row goes on with that agent, in this pane.
            click_named(window, cx, rows[1]);
        })
        .unwrap();
    assert_eq!(told.borrow().clone(), [("codex".to_string(), false)], "a row goes on with its agent");
}

// His A916a, the last case: where no agent is ready the card says so in one quiet line under its own and has no button for it.
#[gpui_kit::test]
fn no_ready_agent_gives_the_line_and_no_button(cx: &mut TestAppContext) {
    let several = [("Sign in with a browser", "opens a page to sign in"), ("Sign in in a terminal", "runs pi's own login")];
    for (ways, id) in [(&ONE_WAY[..], 49_u64), (&several[..], 50)] {
        let seen = way_on(cx, ways, Some(Next::default()), id);
        assert_eq!(seen.way, WayOn::Nobody, "{} way(s): the window can switch the Thread and no agent is ready", ways.len());
        assert_eq!(seen.names, ["chat-continue-with-none"], "{} way(s): the line is drawn, and no button and no chevron", ways.len());
        assert!(seen.told.is_empty(), "{} way(s): nothing was pressed", ways.len());
    }
}

#[gpui_kit::test]
fn where_the_window_cannot_switch_the_thread_the_card_says_nothing_of_going_on(cx: &mut TestAppContext) {
    let seen = way_on(cx, &ONE_WAY, None, 52);
    assert_eq!(seen.way, WayOn::Unsaid, "no word of the window is no way on and no line");
    assert!(seen.names.is_empty(), "the card is as it was: {:?}", seen.names);
}

#[gpui_kit::test]
fn the_button_of_the_field_is_the_arrow_while_a_sign_in_waits(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![asks_to_sign_in(44, "pi", &ONE_WAY)]);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let boxes = drawn_at(window, cx, 700.0);
            // Mended to the new fact (the owner's A959, P2): nothing is written, so the round button in Send's place is the microphone, and it is not the square.
            assert!(boxes.contains_key("chat-voice") && !boxes.contains_key("chat-send") && !boxes.contains_key("chat-stop"), "nothing runs while a sign-in waits, so there is nothing to stop");
        })
        .unwrap();
}

#[gpui_kit::test]
fn the_button_of_the_field_is_still_the_square_while_a_question_of_the_agent_waits(cx: &mut TestAppContext) {
    let question = Event::Ask { id: 45, what: AskKind::Question, title: "Which file?".into(), details: vec![], offers: vec!["a.rs".into(), "b.rs".into()], shape: chat::Shape::default() };
    let (_guard, handle, _terminal, view) = chat_window(cx, true, vec![question]);
    handle
        .update(cx, |_, window, cx| {
            view.update(cx, |view, cx| view.ask_sync(window, cx));
            let boxes = drawn_at(window, cx, 700.0);
            assert!(boxes.contains_key("chat-stop"), "a question of the agent's own stops where it was: its turn waits for the answer");
        })
        .unwrap();
}
