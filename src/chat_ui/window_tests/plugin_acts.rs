//! The lines that plugins add to the menus of a Thread, in a real window (`plugin_acts.rs`): the words that a plugin is given are the ones that were chosen and no others, what it answers is a card that does
//! nothing until it is said yes to, a draft that was rewritten comes back whole by one Undo, and an answer that is late, is for another Thread or for words that changed is dropped. No plugin runs here: the
//! window's side is a stand-in that offers a line and hears the asking, and the answers are made by hand, which is all that the Thread ever sees of a plugin.

use super::edit_and_revert::{click_named, three_turns};
use super::format_keys::{field_with, undo, words};
use super::*;
use crate::chat_offer::Offer;
use crate::plugin_host::actions::{Kind, Offer as ActOffer, OnDraft, OnMessage, Provider, Target};
use crate::plugin_message::Role;
use serde_json::{Value, json};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Duration;

/// A line as the window tells it to the Thread.
fn line(plugin: &str, id: &str, kind: Kind, target: Target, what: ActWhat) -> ActLine {
    let offer = ActOffer { provider: Provider { plugin: plugin.into(), kind, id: id.into() }, plugin_name: format!("The {plugin}"), title: format!("{id} title"), target };
    ActLine { label: offer.title.clone(), offer, what }
}

/// The window's side as a stand-in: a plan line for the answers of the agent, a rewrite for the draft, both while `on` is true. A message of the person has no line.
fn source(on: Rc<Cell<bool>>, target: Target) -> impl Fn(&App, ActWhat) -> Vec<ActLine> + 'static {
    move |_, what| {
        if !on.get() {
            return Vec::new();
        }
        match what {
            ActWhat::Message(_, Role::Agent) => vec![line("planner", "task", Kind::Message, target, what)],
            ActWhat::Message(_, Role::User) => Vec::new(),
            ActWhat::Draft(_) => vec![line("notes", "report", Kind::Transform, Target::Draft, what)],
        }
    }
}

/// What the Thread told the window, in order: the askings and the new Threads that were asked for.
#[derive(Default)]
pub(super) struct Heard {
    pub(super) asked: Vec<ActAsk>,
    pub(super) new_threads: Vec<String>,
}

/// A window over three turns with the stand-in source set, and what the Thread says to the window gathered.
pub(super) fn window(cx: &mut TestAppContext, on: &Rc<Cell<bool>>, target: Target) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>, Rc<RefCell<Heard>>) {
    window_over(cx, on, target, three_turns(false))
}

/// `window` over a Thread that has said `said` instead.
fn window_over(cx: &mut TestAppContext, on: &Rc<Cell<bool>>, target: Target, said: Vec<Event>) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>, Rc<RefCell<Heard>>) {
    let (guard, handle, _terminal, view) = chat_window(cx, true, said);
    let heard = Rc::new(RefCell::new(Heard::default()));
    let listening = heard.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| match event {
            ChatEvent::PluginAct(ask) => listening.borrow_mut().asked.push((**ask).clone()),
            ChatEvent::ImplementPlan(words) => listening.borrow_mut().new_threads.push(words.clone()),
            _ => {}
        })
        .detach();
        view.update(cx, |view, _| view.set_action_source(Rc::new(source(on.clone(), target))));
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(860.0), px(700.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
    })
    .unwrap();
    forget_told();
    (guard, handle, view, heard)
}

pub(super) fn message_line(on: OnMessage) -> ActLine {
    line("planner", "task", Kind::Message, Target::NewThread, ActWhat::Message(on, Role::Agent))
}

pub(super) fn rewrite_line(on: OnDraft) -> ActLine {
    line("notes", "report", Kind::Transform, Target::Draft, ActWhat::Draft(on))
}

/// The quiet lines of the Thread, which is where the window says why nothing was done.
pub(super) fn quiet_notes(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| {
        let terminal = view.read(cx).terminal.clone();
        let log = terminal.read(cx);
        log.chat().expect("a conversation").items.iter().filter_map(|item| if let Item::Note { text, bad: false } = item { Some(text.clone()) } else { None }).collect()
    })
}

pub(super) fn describe(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<String> {
    cx.update(|cx| view.read(cx).plugin_act_describe())
}

/// The answer reaches the Thread under `ticket`, as the window gives it.
pub(super) fn hear(cx: &mut TestAppContext, view: &Entity<ChatView>, ticket: u64, answer: Result<Value, String>) -> bool {
    cx.update(|cx| view.update(cx, |view, cx| view.plugin_act_heard(ticket, answer, cx)))
}

pub(super) fn draw(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..2 {
            window.render_frame(cx);
        }
    })
    .unwrap();
}

/// The main button of the card, pressed as a hand does.
pub(super) fn say_yes(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-plugin-act-go")).unwrap();
    cx.run_until_parked();
}

pub(super) fn chips(cx: &mut TestAppContext, view: &Entity<ChatView>) -> Vec<(String, std::ops::Range<usize>, String)> {
    cx.update(|cx| view.read(cx).composer.read(cx).tokens().iter().map(|span| (span.token().id().to_string(), span.range(), span.token().label().to_string())).collect())
}

/// The draft `see @README.md  and so on`, the file one chip of it.
fn with_a_file_chip(cx: &mut TestAppContext) -> (WindowGuard, AnyWindowHandle, Entity<ChatView>) {
    let (guard, handle, view) = field_with(cx, "see @REA and so on", 0..0);
    cx.update_window(handle, |_, window, cx| {
        let written = view.update(cx, |view, cx| view.write_chip(&Offer::File("README.md".to_string()), 4..8, window, cx));
        assert!(written, "the file is written as a chip");
    })
    .unwrap();
    (guard, handle, view)
}

fn set_source(cx: &mut TestAppContext, view: &Entity<ChatView>, on: &Rc<Cell<bool>>) {
    cx.update(|cx| view.update(cx, |view, _| view.set_action_source(Rc::new(source(on.clone(), Target::Draft)))));
}

#[gpui_kit::test]
fn the_menu_of_an_answer_has_a_line_of_a_plugin_while_one_offers_it_and_no_other_row_has_one(cx: &mut TestAppContext) {
    let on = Rc::new(Cell::new(true));
    let (_guard, _handle, view, _heard) = window(cx, &on, Target::NewThread);
    let lines = |ix: usize, cx: &mut TestAppContext| cx.update(|cx| view.read(cx).message_act_lines(ix, cx).into_iter().map(|line| line.offer.provider.id).collect::<Vec<_>>());
    assert_eq!(lines(1, cx), ["task"], "the answer of the agent has the line");
    assert!(lines(0, cx).is_empty(), "his own message has none: the stand-in offers none for it");
    assert!(lines(2, cx).is_empty(), "the end of a turn is no message");
    assert!(lines(99, cx).is_empty(), "and a row that is not there is none");
    on.set(false);
    assert!(lines(1, cx).is_empty(), "a plugin that was turned off is offered nowhere, for the window is asked each time a menu is drawn");
    on.set(true);
    cx.update(|cx| view.update(cx, |view, _| view.local = false));
    assert!(lines(1, cx).is_empty(), "a Thread of another computer is offered none");
}

#[gpui_kit::test]
fn a_line_on_a_whole_message_gives_the_plugin_that_message_and_not_the_rows_around_it(cx: &mut TestAppContext) {
    let on = Rc::new(Cell::new(true));
    let (_guard, _handle, view, heard) = window(cx, &on, Target::NewThread);
    cx.update(|cx| view.update(cx, |view, cx| view.begin_message_act(&message_line(OnMessage::Message), 4, None, cx)));
    let heard = heard.borrow();
    assert_eq!(heard.asked.len(), 1, "one asking, which the window is told");
    let ask = &heard.asked[0];
    assert_eq!(ask.argument["text"], "Answer 1.", "the words of the message that was chosen");
    assert_eq!((ask.argument["on"].as_str(), ask.argument["role"].as_str(), ask.argument["action"].as_str()), (Some("message"), Some("agent"), Some("task")));
    let mut keys: Vec<&str> = ask.argument.as_object().expect("a table").keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["action", "api", "cut", "on", "role", "text"], "nothing else of the Thread is in what the plugin is given");
    let all = ask.argument.to_string();
    for other in ["Answer 0.", "Answer 2.", "first", "second", "third"] {
        assert!(!all.contains(other), "{other:?} is of a row near it, and the plugin is not given it: {all}");
    }
}

#[gpui_kit::test]
fn a_line_on_selected_words_gives_those_words_alone_and_a_message_that_is_still_written_is_given_none(cx: &mut TestAppContext) {
    let on = Rc::new(Cell::new(true));
    let (_guard, _handle, view, heard) = window(cx, &on, Target::NewThread);
    cx.update(|cx| view.update(cx, |view, cx| view.begin_message_act(&message_line(OnMessage::Selection), 4, Some("swer".to_string()), cx)));
    {
        let heard = heard.borrow();
        assert_eq!(heard.asked[0].argument["text"], "swer", "the words that were selected and not the message that they are in");
        assert_eq!(heard.asked[0].argument["on"], "selection");
    }
    // A row that is no message is not asked about, whatever line is pressed.
    cx.update(|cx| view.update(cx, |view, cx| view.begin_message_act(&message_line(OnMessage::Message), 2, None, cx)));
    assert_eq!(heard.borrow().asked.len(), 1, "the end of a turn is no message: nothing is asked");
}

#[gpui_kit::test]
fn an_answer_is_a_card_that_does_nothing_until_it_is_said_yes_to_and_then_it_opens_an_unsent_new_thread(cx: &mut TestAppContext) {
    let on = Rc::new(Cell::new(true));
    let (_guard, handle, view, heard) = window(cx, &on, Target::NewThread);
    cx.update(|cx| view.update(cx, |view, cx| view.begin_message_act(&message_line(OnMessage::Message), 4, None, cx)));
    let ticket = heard.borrow().asked[0].ticket;
    assert!(describe(cx, &view).iter().any(|line| line.starts_with("plugin act waiting")), "the asking waits: {:?}", describe(cx, &view));

    assert!(hear(cx, &view, ticket, Ok(json!({ "text": "Task: fix it\n\nSteps:\n- [ ] one", "note": "1 steps" }))), "the answer is this Thread's");
    draw(cx, handle);
    let state = describe(cx, &view);
    assert!(state.iter().any(|line| line.starts_with("plugin act card") && line.contains("target=new_thread")), "the card says where the words would go: {state:?}");
    assert!(heard.borrow().new_threads.is_empty() && said_so().is_empty(), "nothing is made, copied or sent before the yes");

    say_yes(cx, handle);
    assert_eq!(heard.borrow().new_threads, ["Task: fix it\n\nSteps:\n- [ ] one"], "the words go to a new Thread's field, once, as they were shown");
    assert!(said_so().is_empty(), "and nothing is sent to any agent: the person does that");
    assert!(describe(cx, &view).is_empty(), "the card is gone");
    say_yes_again_is_nothing(cx, handle, &heard);
}

fn say_yes_again_is_nothing(cx: &mut TestAppContext, handle: AnyWindowHandle, heard: &Rc<RefCell<Heard>>) {
    cx.update_window(handle, |_, window, cx| {
        let _ = frames_of(window, cx);
        assert!(crate::probe::centre("chat-plugin-act-go").is_none(), "there is no button left to press twice");
    })
    .unwrap();
    assert_eq!(heard.borrow().new_threads.len(), 1);
}

#[gpui_kit::test]
fn escape_gives_the_card_and_an_asking_that_waits_up_and_nothing_goes_anywhere(cx: &mut TestAppContext) {
    let on = Rc::new(Cell::new(true));
    let (_guard, handle, view, heard) = window(cx, &on, Target::NewThread);
    cx.update_window(handle, |_, window, cx| {
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
    })
    .unwrap();
    cx.update(|cx| view.update(cx, |view, cx| view.begin_message_act(&message_line(OnMessage::Message), 4, None, cx)));
    let first = heard.borrow().asked[0].ticket;
    cx.update_window(handle, |_, window, cx| window.press("escape", cx)).unwrap();
    cx.run_until_parked();
    assert!(describe(cx, &view).is_empty(), "Escape gave the asking up");
    assert!(!hear(cx, &view, first, Ok(json!("late words"))), "an answer that comes after it has nobody waiting for it");
    assert!(describe(cx, &view).is_empty());

    cx.update(|cx| view.update(cx, |view, cx| view.begin_message_act(&message_line(OnMessage::Message), 4, None, cx)));
    let second = heard.borrow().asked[1].ticket;
    assert!(hear(cx, &view, second, Ok(json!("some words"))));
    draw(cx, handle);
    assert_eq!(describe(cx, &view).len(), 1, "the card stands");
    cx.update_window(handle, |_, window, cx| window.press("escape", cx)).unwrap();
    cx.run_until_parked();
    assert!(describe(cx, &view).is_empty(), "Escape gave the card up");
    assert!(heard.borrow().new_threads.is_empty() && said_so().is_empty(), "and nothing was done");
}

#[gpui_kit::test]
fn an_answer_that_comes_after_the_plugin_was_turned_off_or_the_words_changed_is_dropped_and_nothing_is_done(cx: &mut TestAppContext) {
    let on = Rc::new(Cell::new(true));
    let (_guard, handle, view, heard) = window(cx, &on, Target::NewThread);
    cx.update(|cx| view.update(cx, |view, cx| view.begin_message_act(&message_line(OnMessage::Message), 4, None, cx)));
    let ticket = heard.borrow().asked[0].ticket;
    assert!(hear(cx, &view, ticket, Ok(json!("words"))));
    draw(cx, handle);
    on.set(false);
    say_yes(cx, handle);
    assert!(heard.borrow().new_threads.is_empty(), "the plugin was turned off while the card stood: the yes does nothing");
    assert!(quiet_notes(cx, &view).iter().any(|note| note.contains("not on any more")), "{:?}", quiet_notes(cx, &view));

    // A Thread that went on to another start of its agent while the plugin was asked: the answer is of a Thread that is gone.
    on.set(true);
    cx.update(|cx| view.update(cx, |view, cx| view.begin_message_act(&message_line(OnMessage::Message), 4, None, cx)));
    let ticket = heard.borrow().asked[1].ticket;
    cx.update(|cx| {
        let terminal = view.read(cx).terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(&[Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("another".into()) }], cx));
    });
    assert!(hear(cx, &view, ticket, Ok(json!("words"))), "the asking was this Thread's");
    assert!(describe(cx, &view).is_empty(), "but the Thread is not the one that was asked: no card");
    assert!(quiet_notes(cx, &view).iter().any(|note| note.contains("Thread changed")), "{:?}", quiet_notes(cx, &view));
    assert!(heard.borrow().new_threads.is_empty());
}

#[gpui_kit::test]
fn an_answer_that_nobody_waits_for_a_second_asking_in_the_first_ones_place_and_a_slow_plugin_are_none_of_them_taken(cx: &mut TestAppContext) {
    let on = Rc::new(Cell::new(true));
    let (_guard, _handle, view, heard) = window(cx, &on, Target::NewThread);
    assert!(!hear(cx, &view, 12345, Ok(json!("words"))), "no asking is out: the answer is not this Thread's");
    for _ in 0..2 {
        cx.update(|cx| view.update(cx, |view, cx| view.begin_message_act(&message_line(OnMessage::Message), 4, None, cx)));
    }
    let (first, second) = (heard.borrow().asked[0].ticket, heard.borrow().asked[1].ticket);
    assert_ne!(first, second, "each asking has a ticket of its own");
    assert!(!hear(cx, &view, first, Ok(json!("words"))), "the first asking was put away by the second: its answer is not taken");
    assert!(describe(cx, &view).iter().all(|line| !line.starts_with("plugin act card")), "and makes no card");

    // The plugin that does not answer: the Thread gives the asking up after its time and a late answer finds nobody.
    cx.executor().advance_clock(super::super::plugin_acts::ANSWER_WITHIN + Duration::from_secs(1));
    cx.run_until_parked();
    assert!(describe(cx, &view).is_empty(), "the asking was given up");
    assert!(quiet_notes(cx, &view).iter().any(|note| note.contains("took too long")), "{:?}", quiet_notes(cx, &view));
    assert!(!hear(cx, &view, second, Ok(json!("words"))), "an answer that comes after is not taken");
}

#[gpui_kit::test]
fn a_plugin_that_fails_is_said_in_the_windows_words_and_the_plugins_own_words_are_not_in_them(cx: &mut TestAppContext) {
    let on = Rc::new(Cell::new(true));
    let (_guard, _handle, view, heard) = window(cx, &on, Target::NewThread);
    let outcomes = [
        ("timeout: SECRET-TEXT-OF-THE-PLUGIN ran out of time", "took too long"),
        ("unknown_method: SECRET-TEXT-OF-THE-PLUGIN", "has no code for that line"),
        ("refused: plugin planner is not running in this window", "is not running"),
        ("bad_params: SECRET-TEXT-OF-THE-PLUGIN", "could not do that"),
    ];
    for (why, said) in outcomes {
        cx.update(|cx| view.update(cx, |view, cx| view.begin_message_act(&message_line(OnMessage::Message), 4, None, cx)));
        let ticket = heard.borrow().asked.last().expect("asked").ticket;
        assert!(hear(cx, &view, ticket, Err(why.to_string())));
        assert!(quiet_notes(cx, &view).iter().any(|note| note.contains(said)), "{why}: {:?}", quiet_notes(cx, &view));
    }
    assert!(quiet_notes(cx, &view).iter().all(|note| !note.contains("SECRET-TEXT")), "the plugin's own words are never in the window's: {:?}", quiet_notes(cx, &view));
    assert!(describe(cx, &view).is_empty(), "and a failure makes no card");
    assert!(heard.borrow().new_threads.is_empty() && said_so().is_empty());
}

#[gpui_kit::test]
fn an_answer_that_is_not_words_or_says_more_than_words_makes_no_card(cx: &mut TestAppContext) {
    let on = Rc::new(Cell::new(true));
    let (_guard, _handle, view, heard) = window(cx, &on, Target::NewThread);
    for answer in [json!(7), json!([1, 2]), json!({ "text": "x", "send": true }), json!({ "text": "x", "to": "clipboard" }), json!({ "text": "x", "file": "/tmp/a" })] {
        cx.update(|cx| view.update(cx, |view, cx| view.begin_message_act(&message_line(OnMessage::Message), 4, None, cx)));
        let ticket = heard.borrow().asked.last().expect("asked").ticket;
        assert!(hear(cx, &view, ticket, Ok(answer.clone())));
        assert!(describe(cx, &view).is_empty(), "{answer} is not taken as words");
    }
    // Nothing to make is a line and not a card.
    cx.update(|cx| view.update(cx, |view, cx| view.begin_message_act(&message_line(OnMessage::Message), 4, None, cx)));
    let ticket = heard.borrow().asked.last().expect("asked").ticket;
    assert!(hear(cx, &view, ticket, Ok(Value::Null)));
    assert!(describe(cx, &view).is_empty());
    assert!(quiet_notes(cx, &view).iter().any(|note| note.contains("had nothing to make")), "{:?}", quiet_notes(cx, &view));
}

#[gpui_kit::test]
fn a_rewrite_of_the_whole_draft_keeps_its_chip_where_the_mark_stands_and_one_undo_puts_the_draft_back(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-acts-rewrite");
    let on = Rc::new(Cell::new(true));
    let (_guard, handle, view) = with_a_file_chip(cx);
    set_source(cx, &view, &on);
    let (before_words, before_chips) = (words(&view, cx), chips(cx, &view));
    assert_eq!(before_chips.len(), 1, "the draft holds one chip");

    let heard = Rc::new(RefCell::new(Heard::default()));
    let listening = heard.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::PluginAct(ask) = event {
                listening.borrow_mut().asked.push((**ask).clone());
            }
        })
        .detach()
    });
    cx.update(|cx| view.update(cx, |view, cx| view.begin_draft_act(&rewrite_line(OnDraft::Draft), cx)));
    let ask = heard.borrow().asked[0].clone();
    let text = ask.argument["text"].as_str().expect("the words").to_string();
    assert!(!text.contains("README"), "the plugin is given a mark where the chip stood and no path or name in the words: {text:?}");
    let anchors = ask.argument["anchors"].as_array().expect("the marks");
    assert_eq!(anchors.len(), 1);
    assert!(anchors[0].get("path").is_none() && anchors[0].get("words").is_none(), "a mark is told with its kind and its name only: {anchors:?}");
    let mark = anchors[0]["mark"].as_str().expect("a mark").to_string();
    assert_eq!(text.matches(mark.as_str()).count(), 1);

    assert!(hear(cx, &view, ask.ticket, Ok(json!({ "text": format!("Report: {mark} done"), "note": "made" }))));
    draw(cx, handle);
    assert_eq!(words(&view, cx), before_words, "the draft is as it was until the yes");
    say_yes(cx, handle);
    assert_eq!(words(&view, cx), "Report: @README.md  done", "the words took the place of the draft and the chip's own words stand where the mark was");
    let after = chips(cx, &view);
    assert_eq!(after.len(), 1, "the chip is still one chip");
    assert_eq!((after[0].0.as_str(), after[0].2.as_str()), (before_chips[0].0.as_str(), before_chips[0].2.as_str()), "the same chip, with the same name");
    assert_eq!(after[0].1, 8..19, "at the place of the mark");
    assert!(describe(cx, &view).iter().any(|line| line.starts_with("plugin act changed")), "a card says that the draft was changed and can be taken back");

    undo(cx, handle);
    assert_eq!(words(&view, cx), before_words, "one Undo puts the draft back");
    assert_eq!(chips(cx, &view), before_chips, "with its chip where it was");
    assert!(describe(cx, &view).is_empty(), "and the card of the change is gone");
    undo(cx, handle);
    assert_eq!(words(&view, cx), before_words, "the next Undo is the field's own, and the rewrite is not brought back by it");
}

#[gpui_kit::test]
fn a_rewrite_of_the_selected_words_changes_those_and_the_words_around_them_stay(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-acts-selection");
    let on = Rc::new(Cell::new(true));
    let (_guard, handle, view) = field_with(cx, "alpha beta gamma", 6..10);
    set_source(cx, &view, &on);
    let heard = Rc::new(RefCell::new(Heard::default()));
    let listening = heard.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::PluginAct(ask) = event {
                listening.borrow_mut().asked.push((**ask).clone());
            }
        })
        .detach()
    });
    cx.update(|cx| view.update(cx, |view, cx| view.begin_draft_act(&rewrite_line(OnDraft::Selection), cx)));
    let ask = heard.borrow().asked[0].clone();
    assert_eq!((ask.argument["text"].as_str(), ask.argument["on"].as_str()), (Some("beta"), Some("selection")), "only the selected words are given");
    assert!(hear(cx, &view, ask.ticket, Ok(json!("BETA!"))));
    draw(cx, handle);
    say_yes(cx, handle);
    assert_eq!(words(&view, cx), "alpha BETA! gamma");
    undo(cx, handle);
    assert_eq!(words(&view, cx), "alpha beta gamma");
}

#[gpui_kit::test]
fn what_the_person_wrote_while_the_plugin_was_asked_is_not_written_over(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-acts-manual");
    let on = Rc::new(Cell::new(true));
    // The edit appends to the draft while the plugin works. A collapsed selection at zero inserts before it.
    let draft = "my notes";
    let (_guard, handle, view) = field_with(cx, draft, draft.len()..draft.len());
    set_source(cx, &view, &on);
    let heard = Rc::new(RefCell::new(Heard::default()));
    let listening = heard.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::PluginAct(ask) = event {
                listening.borrow_mut().asked.push((**ask).clone());
            }
        })
        .detach()
    });
    cx.update(|cx| view.update(cx, |view, cx| view.begin_draft_act(&rewrite_line(OnDraft::Draft), cx)));
    let ticket = heard.borrow().asked[0].ticket;
    // A letter is typed, as a hand types it, before the answer comes.
    cx.update_window(handle, |_, window, cx| window.input(" and more", cx)).unwrap();
    cx.run_until_parked();
    assert_eq!(words(&view, cx), "my notes and more");
    assert!(hear(cx, &view, ticket, Ok(json!("REWRITTEN"))));
    draw(cx, handle);
    assert!(describe(cx, &view).is_empty(), "the words that were given are not the words of the draft any more: no card");
    assert_eq!(words(&view, cx), "my notes and more", "and the draft is what the person wrote");

    // The same after the card stands: a letter typed first, then the yes.
    cx.update(|cx| view.update(cx, |view, cx| view.begin_draft_act(&rewrite_line(OnDraft::Draft), cx)));
    let ticket = heard.borrow().asked[1].ticket;
    assert!(hear(cx, &view, ticket, Ok(json!("REWRITTEN"))));
    draw(cx, handle);
    assert_eq!(describe(cx, &view).len(), 1, "a card stands");
    cx.update_window(handle, |_, window, cx| window.input("!", cx)).unwrap();
    cx.run_until_parked();
    say_yes(cx, handle);
    assert_eq!(words(&view, cx), "my notes and more!", "the yes finds that the draft changed and writes nothing");
}

#[gpui_kit::test]
fn a_rewrite_that_loses_a_chip_or_says_one_twice_is_refused_and_the_draft_is_not_touched(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-acts-chip");
    let on = Rc::new(Cell::new(true));
    let (_guard, handle, view) = with_a_file_chip(cx);
    set_source(cx, &view, &on);
    let before = (words(&view, cx), chips(cx, &view));
    let heard = Rc::new(RefCell::new(Heard::default()));
    let listening = heard.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::PluginAct(ask) = event {
                listening.borrow_mut().asked.push((**ask).clone());
            }
        })
        .detach()
    });
    for answer in ["no chip at all", "{M}{M}", "{M} and \u{e03f}"] {
        cx.update(|cx| view.update(cx, |view, cx| view.begin_draft_act(&rewrite_line(OnDraft::Draft), cx)));
        let ask = heard.borrow().asked.last().expect("asked").clone();
        let mark = ask.argument["anchors"][0]["mark"].as_str().expect("a mark").to_string();
        assert!(hear(cx, &view, ask.ticket, Ok(json!(answer.replace("{M}", &mark)))));
        draw(cx, handle);
        assert!(describe(cx, &view).is_empty(), "{answer:?}: an answer that does not hold each mark once makes no card");
    }
    assert_eq!((words(&view, cx), chips(cx, &view)), before, "the draft was not touched by any of them");
}

#[gpui_kit::test]
fn cyrillic_code_and_lines_go_to_the_plugin_as_they_stand_and_come_back_into_the_draft_whole(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-acts-text");
    let on = Rc::new(Cell::new(true));
    let draft = "\u{41f}\u{440}\u{438}\u{432}\u{435}\u{442}, \u{43c}\u{438}\u{440}\n```rust\nlet x = \"\u{44f}\";\n\n    indented();\n```\n\u{43f}\u{43e}\u{43a}\u{430} \u{1f600}";
    let (_guard, handle, view) = field_with(cx, draft, 0..0);
    set_source(cx, &view, &on);
    let heard = Rc::new(RefCell::new(Heard::default()));
    let listening = heard.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::PluginAct(ask) = event {
                listening.borrow_mut().asked.push((**ask).clone());
            }
        })
        .detach()
    });
    cx.update(|cx| view.update(cx, |view, cx| view.begin_draft_act(&rewrite_line(OnDraft::Draft), cx)));
    let ask = heard.borrow().asked[0].clone();
    assert_eq!(ask.argument["text"], draft, "the plugin is given the draft exactly: Cyrillic, a block of code with a blank line and indent, an emoji");
    let answer = format!("{draft}\n\n\u{412}\u{43e}\u{442}");
    assert!(hear(cx, &view, ask.ticket, Ok(json!({ "text": answer }))));
    draw(cx, handle);
    say_yes(cx, handle);
    assert_eq!(words(&view, cx), answer, "and what comes back is written as it is");
    assert!(said_so().is_empty(), "and nothing is sent");
}

#[gpui_kit::test]
fn a_rewrite_does_not_take_the_keyboard_of_a_thread_that_is_not_in_front(cx: &mut TestAppContext) {
    let _drafts = crate::testkit::scrollsave::use_test_draft_dir("plugin-acts-focus");
    let on = Rc::new(Cell::new(true));
    let (_guard, handle, view) = field_with(cx, "one two", 0..0);
    set_source(cx, &view, &on);
    let heard = Rc::new(RefCell::new(Heard::default()));
    let listening = heard.clone();
    cx.update(|cx| {
        cx.subscribe(&view, move |_, event: &ChatEvent, _| {
            if let ChatEvent::PluginAct(ask) = event {
                listening.borrow_mut().asked.push((**ask).clone());
            }
        })
        .detach()
    });
    cx.update(|cx| view.update(cx, |view, cx| view.begin_draft_act(&rewrite_line(OnDraft::Draft), cx)));
    let ticket = heard.borrow().asked[0].ticket;
    assert!(hear(cx, &view, ticket, Ok(json!("ONE TWO"))));
    draw(cx, handle);
    // The person went to another tab: the keyboard is not in this Thread's field when the yes is pressed.
    cx.update_window(handle, |_, window, cx| window.blur(cx)).unwrap();
    say_yes(cx, handle);
    assert_eq!(words(&view, cx), "ONE TWO", "the rewrite was written");
    let focused = cx.update_window(handle, |_, window, cx| view.read(cx).focus.is_focused(window)).unwrap();
    assert!(!focused, "and the field was not given the keyboard: it is not the Thread that is in front");
}

#[gpui_kit::test]
fn the_menu_of_the_field_lists_the_rewrites_for_the_whole_draft_and_for_the_selected_words_and_says_which(cx: &mut TestAppContext) {
    let on = Rc::new(Cell::new(true));
    let (_guard, _handle, view, _heard) = window(cx, &on, Target::NewThread);
    let source: super::super::plugin_acts::ActSource = Rc::new(source(on.clone(), Target::Draft));
    let labels = |selection: bool, cx: &mut TestAppContext| cx.update(|cx| super::super::plugin_acts::draft_lines(&source, selection, cx).into_iter().map(|line| line.label).collect::<Vec<_>>());
    assert_eq!(labels(false, cx), ["report title"], "no words selected: the rewrite of the draft, said as it is");
    assert_eq!(labels(true, cx), ["report title", "report title (whole draft)"], "words selected: the line for them, and the line for all of the draft, which says so");
    on.set(false);
    assert!(labels(true, cx).is_empty(), "a plugin that is off has no line in it");
    let _ = view;
}

#[test]
fn the_guide_says_how_long_a_thread_waits_for_an_answer() {
    let page = std::fs::read_to_string(crate::testkit::tree::root().join("docs/plugins.md")).expect("the guide page").replace("\r\n", "\n");
    assert_eq!(super::super::plugin_acts::ANSWER_WITHIN, Duration::from_secs(6));
    assert!(page.contains("A Thread waits six seconds for an answer in all"), "the guide says the wait that the Thread holds");
}

#[test]
fn the_words_on_a_card_that_hangs_over_the_field_are_given_what_the_room_leaves_after_the_rest_of_the_card() {
    use super::super::plugin_acts::{CARD_CHROME, CARD_CLEAR, SAID_LEAST, SAID_MOST, said_most};
    assert_eq!(said_most(None), SAID_MOST, "a card in the flow takes its room from the list, and its words keep to the most");
    assert_eq!(said_most(Some(5000.0)), SAID_MOST, "where the room is plenty the words have all of theirs");
    for room in [0.0, 100.0, 200.0, 221.0, 260.0, 300.0, 400.0, 600.0] {
        let words = said_most(Some(room));
        assert!((SAID_LEAST..=SAID_MOST).contains(&words), "the words always have a few lines and never more than the most: {room} gives {words}");
        if room >= CARD_CHROME + CARD_CLEAR + SAID_LEAST {
            assert!(words + CARD_CHROME + CARD_CLEAR <= room, "the words and the rest of the card are in the room over the field: {room} gives {words}");
        }
    }
    assert!(said_most(Some(300.0)) > said_most(Some(260.0)), "more room gives the words more");
}

#[gpui_kit::test]
fn selected_words_are_given_only_while_they_lie_in_the_one_message_that_the_drag_was_in(cx: &mut TestAppContext) {
    let on = Rc::new(Cell::new(true));
    let (_guard, _handle, view, _heard) = window(cx, &on, Target::NewThread);
    let lies = |ix: usize, selected: &str, cx: &mut TestAppContext| cx.update(|cx| view.read(cx).selection_lies_in(ix, selected, cx));
    assert!(lies(1, "Answer 0.", cx), "all the words of the message");
    assert!(lies(1, "  Answer\n0.  ", cx), "blanks of any kind are one");
    assert!(lies(1, "swer", cx), "a stretch inside of a word");
    assert!(lies(0, "first", cx), "and a message that a person typed");
    assert!(!lies(4, "Answer 0.", cx), "the words of another message are not of this one");
    assert!(!lies(1, "Answer 0.\n\nsecond\n\nAnswer 1.", cx), "words that reach into the rows beside it (a shift-click, select-all) are not of one message");
    assert!(!lies(1, "", cx) && !lies(1, "  \n", cx), "no words are no selection");
    assert!(!lies(2, "done", cx), "the end of a turn is no message");
    assert!(!lies(99, "Answer 0.", cx), "and a row that is not there is none");
}

mod tied;
