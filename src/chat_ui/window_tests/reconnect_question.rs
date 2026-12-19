//! A question that waits while the link to its Computer breaks and is mended: the card is there to answer when the program has told the Thread again, as it was and with what the person had
//! written beside it, a row of the line under the last row that says what the turn waits on goes on taking the person to its command and Back, and nothing is answered, said twice or carried
//! into another turn on the way. No agent runs: the window is told by hand what the program says to a window that asks again (`window_resend`: the Thread from its beginning), in one go and
//! in parts as the pane's pump applies it, and what the pane writes is read from what it was asked to send.

use super::edit_and_revert::{Boxes, drawn_at};
use super::menus_and_slash::names_with;
use super::mentions_and_drafts::click_on;
use super::*;
use crate::acp::plan::{AgentStatus, Subagent};
use crate::chat::{AskKind, Event, Item};
use crate::session::Incoming;
use std::time::Duration;

const CALL: &str = "c1";
const HALF: &str = "half a message";
const WORDS: &str = "fast enough for us";

/// Says what was not as it should be, and goes on, so that one run tells all of it.
macro_rules! expect {
    ($problems:expr, $holds:expr, $($why:tt)+) => {
        if !$holds {
            $problems.push(format!($($why)+));
        }
    };
}

fn user(text: &str, queued: bool) -> Event {
    Event::User { text: text.into(), queued, files: Vec::new() }
}

fn tool(id: &str, title: &str, kind: &str) -> Event {
    Event::ToolBegan { id: id.into(), title: title.into(), kind: kind.into(), parent: None, agent: None, args: None }
}

fn helper() -> Event {
    Event::Subagents {
        items: vec![Subagent { id: "h1".into(), description: "Read the loaders".into(), status: AgentStatus::Running, parent_call: Some("t1".into()), ..Subagent::default() }],
    }
}

fn permission(id: u64) -> Event {
    Event::Ask {
        id,
        what: AskKind::Permission,
        title: "Allow rm -rf build?".into(),
        details: Vec::new(),
        offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
        shape: chat::Shape { call: Some(CALL.to_string()), ..chat::Shape::default() },
    }
}

/// A question with a row for words of the person's own.
fn question(id: u64) -> Event {
    Event::Ask {
        id,
        what: AskKind::Question,
        title: "Which screenshot?".into(),
        details: Vec::new(),
        offers: vec!["Left".into(), "Right".into()],
        shape: chat::Shape { free: Some("Other".into()), kept: true, ..chat::Shape::default() },
    }
}

/// The turn as the program holds it: the command that is asked about, a long way of words after it, a helper at work, what waits, and a message of the person that waits its turn.
fn held(ask: Event) -> Vec<Event> {
    let mut said = vec![user("run it all", false), tool(CALL, "rm -rf build", "execute")];
    for n in 0..60 {
        said.push(Event::Said { text: format!("Paragraph {n}. {}", "It goes on and on about the build. ".repeat(6)), fresh: true });
    }
    said.extend([tool("t1", "task", "other"), helper(), Event::Working { doing: Some("Reading".into()), secs: 4 }, ask, user("then run the linter", true)]);
    said
}

/// What the program says to a window that asks for the Thread again (`window_resend`): from its beginning, the helpers first, then the conversation as it stands, then that it is at work.
fn told_again(held: &[Event]) -> Vec<Event> {
    let part = |keep: fn(&Event) -> bool| held.iter().filter(|event| keep(event)).cloned().collect::<Vec<_>>();
    let mut again = vec![Event::Reset, Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) }];
    again.extend(part(|event| matches!(event, Event::Subagents { .. })));
    again.extend(part(|event| !matches!(event, Event::Subagents { .. } | Event::Working { .. })));
    again.extend(part(|event| matches!(event, Event::Working { .. })));
    again
}

/// Where the question is among what the program tells again.
fn at_the_question(again: &[Event]) -> usize {
    again.iter().position(|event| matches!(event, Event::Ask { .. })).expect("the question is told")
}

fn said(event: &Event) -> Incoming {
    Incoming::Chat(serde_json::to_string(event).expect("an event is words"))
}

/// What the pane hears from the server in one go (`handle_events`), as the window's pump hears one part of a burst; the Thread follows at the end of it.
fn hear(cx: &mut TestAppContext, terminal: &Entity<Terminal>, news: Vec<Incoming>) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hear_server_in_test(news, cx)));
    cx.run_until_parked();
}

fn program_says(cx: &mut TestAppContext, terminal: &Entity<Terminal>, events: &[Event]) {
    hear(cx, terminal, events.iter().map(said).collect());
}

fn link_breaks(cx: &mut TestAppContext, terminal: &Entity<Terminal>) {
    hear(cx, terminal, vec![Incoming::Reconnecting]);
}

fn link_is_mended(cx: &mut TestAppContext, terminal: &Entity<Terminal>) {
    hear(cx, terminal, vec![Incoming::Reconnected]);
}

/// Everything the pane was asked to send since it was made, as words, one entry for each call of `write`.
fn written(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> Vec<String> {
    cx.update(|cx| terminal.read(cx).written_bytes().iter().map(|bytes| String::from_utf8_lossy(bytes).trim().to_string()).collect())
}

/// How many times the pane was asked to send this.
fn sends(cx: &mut TestAppContext, terminal: &Entity<Terminal>, input: &chat::Input) -> usize {
    let wanted = chat::input_command(input).trim().to_string();
    written(cx, terminal).iter().filter(|line| **line == wanted).count()
}

/// How many answers the pane was asked to send.
fn answers_written(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> usize {
    written(cx, terminal).iter().filter(|line| line.to_lowercase().contains("answer")).count()
}

/// What the person said to the agent through the window since it was last forgotten (`forget_told`): an answer, a message, a Stop. What the window says of itself is no part of it.
fn said_by_the_person() -> Vec<chat::Input> {
    said_so()
        .into_iter()
        .filter(|input| {
            matches!(
                input,
                chat::Input::Answer { .. }
                    | chat::Input::Pick { .. }
                    | chat::Input::Reply { .. }
                    | chat::Input::Step { .. }
                    | chat::Input::Placed { .. }
                    | chat::Input::Say { .. }
                    | chat::Input::SayAgain { .. }
                    | chat::Input::SendNow { .. }
                    | chat::Input::Cancel
            )
        })
        .collect()
}

/// A window over the turn that waits, with the line of what it waits on to be shown at once. `up` says whether what the window writes reaches the program.
fn waiting(cx: &mut TestAppContext, up: bool, ask: Event) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>, Vec<Event>) {
    let held = held(ask);
    let (guard, handle, terminal, view) = chat_window(cx, up, held.clone());
    cx.update(|cx| view.update(cx, |view, _| view.work.long = Duration::ZERO));
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.ask.motion = Some(false);
            window.focus(&view.focus, cx);
            view.ask_sync(window, cx);
        });
        drawn_at(window, cx, 700.0);
    })
    .unwrap();
    forget_told();
    (guard, handle, terminal, view, held)
}

/// The window drawn until it settles.
fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Boxes {
    cx.update_window(handle, |_, window, cx| drawn_at(window, cx, 700.0)).unwrap()
}

fn write_in_field(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            window.focus(&view.focus, cx);
            view.typed_apart(words, window, cx);
        });
        window.render_frame(cx);
    })
    .unwrap();
}

fn write_in_card(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, words: &str) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.ask.field.update(cx, |field, cx| field.type_text(words, window, cx)));
        window.render_frame(cx);
    })
    .unwrap();
}

/// Where a person leaves the keyboard before the link breaks.
#[derive(Clone, Copy, Debug)]
enum Keys {
    /// In the field of the message, with words in it.
    Field,
    /// In the card, after keys of its own.
    Card,
    /// In the line of the card for words of the person's own.
    Line,
}

fn put_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, keys: Keys) {
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| match keys {
            Keys::Field => window.focus(&view.focus, cx),
            Keys::Card => window.focus(&view.ask.focus, cx),
            Keys::Line => {
                let line = view.ask.field.read(cx).focus.clone();
                window.focus(&line, cx);
            }
        });
        window.render_frame(cx);
    })
    .unwrap();
}

/// Where the keyboard is, in a word.
fn keyboard(view: &ChatView, window: &Window, cx: &App) -> &'static str {
    if view.ask.field.read(cx).focus.is_focused(window) {
        "the card's line"
    } else if view.ask.focus.is_focused(window) {
        "the card"
    } else if view.focus.is_focused(window) {
        "the field"
    } else {
        "elsewhere"
    }
}

/// What the window holds of the card, and what stands beside it.
#[derive(Debug, PartialEq)]
struct Card {
    of: Option<(u64, usize, u64)>,
    keys: bool,
    cursor: Option<usize>,
    picks: Vec<usize>,
    other: bool,
    shut: bool,
    failed: Option<&'static str>,
    in_the_card: String,
    in_the_field: String,
    kept_beside: bool,
    keyboard: &'static str,
}

fn card(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>) -> Card {
    cx.update_window(handle, |_, window, cx| {
        let view = view.read(cx);
        Card {
            of: view.ask.of,
            keys: view.ask.draft.keys,
            cursor: view.ask.draft.cursor,
            picks: view.ask.draft.picks.clone(),
            other: view.ask.draft.other,
            shut: view.ask.draft.shut,
            failed: view.ask.draft.failed,
            in_the_card: view.ask.field.read(cx).text().to_string(),
            in_the_field: view.draft(cx),
            kept_beside: view.ask.lost.is_some(),
            keyboard: keyboard(view, window, cx),
        }
    })
    .unwrap()
}

/// Whether the window keeps the card of a question that is not in the Thread for the moment.
fn keeps_the_card(cx: &mut TestAppContext, view: &Entity<ChatView>) -> bool {
    cx.update(|cx| view.read(cx).ask.held.is_some())
}

/// What the conversation holds, counted: the number of each ask, the messages that wait, the first message of the turn, and whether a question waits.
fn counts(cx: &mut TestAppContext, terminal: &Entity<Terminal>) -> (Vec<u64>, usize, usize, bool) {
    cx.update(|cx| {
        let log = terminal.read(cx).chat().expect("a conversation");
        let asks = log.items.iter().filter_map(|item| if let Item::Ask(ask) = item { Some(ask.id) } else { None }).collect();
        let first = log.items.iter().filter(|item| matches!(item, Item::User { text, .. } if text == "run it all")).count();
        (asks, log.items.queued_users(), first, log.asked().is_some())
    })
}

/// How the program's words that tell the Thread again reach the window.
#[derive(Clone, Copy, Debug)]
enum Told {
    /// All at once, as a short Thread comes.
    InOneGo,
    /// Up to the question, then drawn, then the rest.
    BeforeTheQuestion,
    /// In parts of this many events with a frame between each, as the pane's pump applies a long Thread (`flush_incoming_within`).
    InSlices(usize),
}

/// The program tells the Thread again: `told` says in how many parts the pane hears it, and the window is drawn between the parts as it is between the slices of the pump.
fn tell_the_thread(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, again: &[Event], told: Told) {
    match told {
        Told::InOneGo => program_says(cx, terminal, again),
        Told::BeforeTheQuestion => {
            let at = at_the_question(again);
            program_says(cx, terminal, &again[..at]);
            let boxes = frames(cx, handle);
            println!("{told:?} part told: kept {} card {:?} {:?}", keeps_the_card(cx, view), names_with(&boxes, "chat-ask"), card(cx, handle, view));
            program_says(cx, terminal, &again[at..]);
        }
        Told::InSlices(size) => {
            for part in again.chunks(size) {
                program_says(cx, terminal, part);
                let boxes = frames(cx, handle);
                println!("{told:?} slice: kept {} card {:?}", keeps_the_card(cx, view), names_with(&boxes, "chat-ask"));
            }
        }
    }
}

/// A turn that waits on `ask` while the link breaks and is mended, and the program tells the Thread again `told`: the card as it was, what was written, what the pane wrote.
fn comes_back(cx: &mut TestAppContext, ask: Event, in_card: Option<&str>, keys: Keys, told: Told) -> Vec<String> {
    let mut problems = Vec::new();
    let (_guard, handle, terminal, view, held) = waiting(cx, true, ask);
    write_in_field(cx, handle, &view, HALF);
    if let Some(words) = in_card {
        write_in_card(cx, handle, &view, words);
    }
    // The keys of the card's own were used in it: the ring stands where a person left it.
    cx.update(|cx| {
        view.update(cx, |view, _| {
            view.ask.draft.keys = true;
            view.ask.draft.cursor = Some(1);
        })
    });
    put_keyboard(cx, handle, &view, keys);
    frames(cx, handle);
    let before = card(cx, handle, &view);
    let before_counts = counts(cx, &terminal);
    println!("{told:?} {keys:?} before: {before:?} {before_counts:?}");
    link_breaks(cx, &terminal);
    frames(cx, handle);
    link_is_mended(cx, &terminal);
    frames(cx, handle);
    tell_the_thread(cx, handle, &terminal, &view, &told_again(&held), told);
    frames(cx, handle);
    let after = card(cx, handle, &view);
    let after_counts = counts(cx, &terminal);
    println!("{told:?} {keys:?} after: {after:?} {after_counts:?}");
    expect!(problems, after == before, "{told:?} {keys:?}: the card is not as it was: before {before:?}, after {after:?}");
    expect!(problems, after_counts == before_counts, "{told:?} {keys:?}: the conversation holds other things: before {before_counts:?}, after {after_counts:?}");
    expect!(problems, !keeps_the_card(cx, &view), "{told:?} {keys:?}: the card is still waited for");
    expect!(problems, said_by_the_person().is_empty(), "{told:?} {keys:?}: something was said: {:?}", said_by_the_person());
    let asked = sends(cx, &terminal, &chat::Input::Resend);
    expect!(problems, asked == 1, "{told:?} {keys:?}: the Thread was asked for {asked} times: {:?}", written(cx, &terminal));
    problems
}

#[gpui_kit::test]
fn a_card_that_asks_leave_is_as_it_was_when_the_program_tells_the_thread_again_in_one_go(cx: &mut TestAppContext) {
    let problems = comes_back(cx, permission(7), None, Keys::Field, Told::InOneGo);
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn a_card_that_asks_leave_is_as_it_was_when_what_comes_before_it_is_told_and_drawn_first(cx: &mut TestAppContext) {
    let problems = comes_back(cx, permission(7), None, Keys::Field, Told::BeforeTheQuestion);
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn a_card_that_asks_leave_has_the_keyboard_it_had_when_the_thread_is_told_again_in_parts(cx: &mut TestAppContext) {
    let problems = comes_back(cx, permission(7), None, Keys::Card, Told::InSlices(9));
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn a_question_with_words_in_its_card_has_them_and_the_keyboard_when_the_thread_is_told_again_in_parts(cx: &mut TestAppContext) {
    let problems = comes_back(cx, question(31), Some(WORDS), Keys::Line, Told::InSlices(9));
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn a_question_with_words_in_its_card_is_as_it_was_when_the_program_tells_the_thread_again_in_one_go(cx: &mut TestAppContext) {
    let problems = comes_back(cx, question(31), Some(WORDS), Keys::Card, Told::InOneGo);
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn an_answer_that_did_not_go_while_the_link_was_down_is_not_said_late_and_the_card_can_be_pressed_again(cx: &mut TestAppContext) {
    let mut problems: Vec<String> = Vec::new();
    // What the window writes goes nowhere until the test says the link takes it.
    let (_guard, handle, terminal, view, held) = waiting(cx, false, permission(7));
    link_breaks(cx, &terminal);
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 700.0);
        click_on(window, cx, "chat-ask-7-0");
    })
    .unwrap();
    let tried = said_by_the_person().len();
    let failed = card(cx, handle, &view).failed;
    println!("while the link is down: tried {tried}, failed {failed:?}, written {:?}", written(cx, &terminal));
    expect!(problems, tried == 1, "the press was not an answer that was tried once: {:?}", said_by_the_person());
    expect!(problems, failed.is_some(), "the card does not say that the answer did not go");
    link_is_mended(cx, &terminal);
    tell_the_thread(cx, handle, &terminal, &view, &told_again(&held), Told::InSlices(9));
    frames(cx, handle);
    let (asks, _, _, waits) = counts(cx, &terminal);
    expect!(problems, waits && asks == [7], "the question is not there to answer: {asks:?}");
    expect!(problems, said_by_the_person().len() == tried, "the answer that did not go was said again when the link was back: {:?}", said_by_the_person());
    expect!(problems, answers_written(cx, &terminal) == 1, "the pane was asked to send the answer more than the once it was tried: {:?}", written(cx, &terminal));
    println!("after: failed {:?}", card(cx, handle, &view).failed);
    // A person who presses now is heard, once.
    let _link = crate::terminal::pretend_link_up();
    cx.update_window(handle, |_, window, cx| {
        drawn_at(window, cx, 700.0);
        click_on(window, cx, "chat-ask-7-0");
    })
    .unwrap();
    expect!(problems, said_by_the_person().len() == tried + 1, "a press after the link was back did not say the answer once: {:?}", said_by_the_person());
    assert!(problems.is_empty(), "{problems:#?}");
}

/// The question was answered somewhere else while the link was down: the program tells the Thread again with the answer in it, `told`.
fn answered_elsewhere(cx: &mut TestAppContext, told: Told) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();
    let (_guard, handle, terminal, view, held) = waiting(cx, true, question(31));
    write_in_field(cx, handle, &view, HALF);
    write_in_card(cx, handle, &view, WORDS);
    link_breaks(cx, &terminal);
    link_is_mended(cx, &terminal);
    let mut again = told_again(&held);
    let at = at_the_question(&again);
    again.insert(at + 1, Event::Answered { id: 31, label: Some("Left".into()), ok: true });
    tell_the_thread(cx, handle, &terminal, &view, &again, told);
    let boxes = frames(cx, handle);
    let after = card(cx, handle, &view);
    println!("{told:?} answered elsewhere: {after:?} {:?} {:?}", counts(cx, &terminal), names_with(&boxes, "chat-ask"));
    expect!(problems, !counts(cx, &terminal).3, "{told:?}: a question waits");
    expect!(problems, !boxes.contains_key("chat-ask-31-0"), "{told:?}: a card is drawn: {:?}", names_with(&boxes, "chat-ask"));
    expect!(problems, boxes.contains_key("chat-ask-lost"), "{told:?}: the words are not given back in a line: {:?}", names_with(&boxes, "chat-ask"));
    expect!(problems, after.in_the_field == HALF, "{told:?}: the field has {:?}", after.in_the_field);
    expect!(problems, after.in_the_card.is_empty(), "{told:?}: the card's line has {:?}", after.in_the_card);
    expect!(problems, !keeps_the_card(cx, &view), "{told:?}: the card is still waited for");
    problems
}

#[gpui_kit::test]
fn a_question_that_was_answered_while_the_link_was_down_leaves_no_card_and_gives_back_what_was_written_in_it_when_told_in_one_go(cx: &mut TestAppContext) {
    let problems = answered_elsewhere(cx, Told::InOneGo);
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn a_question_that_was_answered_while_the_link_was_down_leaves_no_card_and_gives_back_what_was_written_in_it_when_told_in_parts(cx: &mut TestAppContext) {
    let problems = answered_elsewhere(cx, Told::BeforeTheQuestion);
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn another_question_that_the_program_tells_after_the_link_is_mended_is_a_card_of_its_own(cx: &mut TestAppContext) {
    let mut problems: Vec<String> = Vec::new();
    let (_guard, handle, terminal, view, held) = waiting(cx, true, question(31));
    write_in_field(cx, handle, &view, HALF);
    write_in_card(cx, handle, &view, WORDS);
    cx.update(|cx| view.update(cx, |view, _| view.ask.draft.keys = true));
    link_breaks(cx, &terminal);
    link_is_mended(cx, &terminal);
    // The question was answered, and the agent asks another.
    let mut again = told_again(&held);
    let at = at_the_question(&again);
    again[at] = question(32);
    tell_the_thread(cx, handle, &terminal, &view, &again, Told::BeforeTheQuestion);
    frames(cx, handle);
    let after = card(cx, handle, &view);
    println!("another: {after:?} {:?}", counts(cx, &terminal));
    expect!(problems, after.of.is_some_and(|(id, ..)| id == 32), "the card is not of the new question: {after:?}");
    expect!(problems, !after.keys && after.picks.is_empty() && after.in_the_card.is_empty(), "the new card is not a card of its own: {after:?}");
    expect!(problems, after.in_the_field == HALF, "the field has {:?}", after.in_the_field);
    expect!(problems, !keeps_the_card(cx, &view), "the card of the old question is still waited for");
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn a_card_whose_question_is_not_told_again_goes_when_the_wait_for_it_is_over_and_gives_back_what_was_written_in_it(cx: &mut TestAppContext) {
    let mut problems: Vec<String> = Vec::new();
    let (_guard, handle, terminal, view, held) = waiting(cx, true, question(31));
    write_in_field(cx, handle, &view, HALF);
    write_in_card(cx, handle, &view, WORDS);
    link_breaks(cx, &terminal);
    link_is_mended(cx, &terminal);
    // The Thread comes back without the question: the program was started again, and nothing asks.
    let again: Vec<Event> = told_again(&held).into_iter().filter(|event| !matches!(event, Event::Ask { .. })).collect();
    program_says(cx, &terminal, &again);
    let boxes = frames(cx, handle);
    println!("waiting: kept {} {:?} {:?}", keeps_the_card(cx, &view), card(cx, handle, &view), names_with(&boxes, "chat-ask"));
    expect!(problems, keeps_the_card(cx, &view), "the card is not waited for when the Thread is told again without its question");
    expect!(problems, !boxes.contains_key("chat-ask-lost"), "the words are given back before the wait is over: {:?}", names_with(&boxes, "chat-ask"));
    // A little less than the wait, nothing has changed; when it is over the question is gone as any question is.
    cx.executor().advance_clock(super::super::ask_dock::RETELL_WAIT - Duration::from_secs(1));
    cx.run_until_parked();
    expect!(problems, keeps_the_card(cx, &view), "the card is let go of before the wait is over");
    cx.executor().advance_clock(Duration::from_secs(2));
    cx.run_until_parked();
    let boxes = frames(cx, handle);
    let after = card(cx, handle, &view);
    println!("over: kept {} {after:?} {:?}", keeps_the_card(cx, &view), names_with(&boxes, "chat-ask"));
    expect!(problems, !keeps_the_card(cx, &view), "the card is still waited for when the wait is over");
    expect!(problems, after.of.is_none() && !after.keys && after.picks.is_empty(), "a card is left: {after:?}");
    expect!(problems, boxes.contains_key("chat-ask-lost"), "the words are not given back in a line: {:?}", names_with(&boxes, "chat-ask"));
    expect!(problems, after.in_the_field == HALF && after.in_the_card.is_empty(), "the field has {:?}, the card's line {:?}", after.in_the_field, after.in_the_card);
    assert!(problems.is_empty(), "{problems:#?}");
}

#[gpui_kit::test]
fn a_card_goes_at_once_when_the_thread_is_told_again_with_no_break_of_the_link_before_it(cx: &mut TestAppContext) {
    let mut problems: Vec<String> = Vec::new();
    let (_guard, handle, terminal, view, held) = waiting(cx, true, question(31));
    write_in_field(cx, handle, &view, HALF);
    write_in_card(cx, handle, &view, WORDS);
    // The Thread is told again for another reason than a link that was mended, and its question is not in it.
    let again: Vec<Event> = told_again(&held).into_iter().filter(|event| !matches!(event, Event::Ask { .. })).collect();
    program_says(cx, &terminal, &again);
    let boxes = frames(cx, handle);
    let after = card(cx, handle, &view);
    println!("no break: kept {} {after:?} {:?}", keeps_the_card(cx, &view), names_with(&boxes, "chat-ask"));
    expect!(problems, !keeps_the_card(cx, &view), "a card is waited for though the link was never broken");
    expect!(problems, after.of.is_none(), "a card is left: {after:?}");
    expect!(problems, boxes.contains_key("chat-ask-lost"), "the words are not given back in a line: {:?}", names_with(&boxes, "chat-ask"));
    assert!(problems.is_empty(), "{problems:#?}");
}

/// The Thread told again after a jump to a command that is a long way up: the list, and Back.
fn far_turn() -> Vec<Event> {
    let mut said = vec![user("run it all", false), tool(CALL, "npm test", "execute")];
    for n in 0..100 {
        said.push(Event::Said { text: format!("Paragraph {n}. {}", "It goes on and on about the tests. ".repeat(6)), fresh: true });
    }
    said.push(Event::Working { doing: Some("Reading".into()), secs: 4 });
    said
}

#[gpui_kit::test]
fn a_press_on_a_command_far_up_goes_there_and_back_goes_back_before_and_after_the_thread_is_told_again(cx: &mut TestAppContext) {
    use super::super::work_join::Key;
    let mut problems: Vec<String> = Vec::new();
    let held = far_turn();
    let (_guard, handle, terminal, view) = chat_window(cx, true, held.clone());
    cx.update(|cx| view.update(cx, |view, _| view.work.long = Duration::ZERO));
    for round in ["before the link broke", "after the link was mended"] {
        let (before, there, returns, again) = cx
            .update_window(handle, |_, window, cx| {
                drawn_at(window, cx, 700.0);
                view.update(cx, |view, cx| view.list.update(cx, |list, cx| list.scroll_to_end(cx)));
                drawn_at(window, cx, 700.0);
                let before = view.read(cx).spans.borrow().first_in_sight();
                if !view.read(cx).work_open() {
                    view.update(cx, |view, cx| view.work_toggle(cx));
                }
                drawn_at(window, cx, 700.0);
                view.update(cx, |view, cx| view.work_go(Key::Call(CALL.into()), "chat-work-item-0".into(), window, cx));
                window.render_frame(cx);
                let there = view.read(cx).spans.borrow().first_in_sight();
                let returns = view.read(cx).cite_returns();
                view.update(cx, |view, cx| view.cite_back(window, cx));
                window.render_frame(cx);
                let back = view.read(cx).spans.borrow().first_in_sight();
                (before, there, returns, back)
            })
            .unwrap();
        println!("{round}: at the end {before:?}, there {there:?}, back at {again:?}, returns {returns}");
        expect!(problems, before.is_some_and(|first| first > 50), "{round}: the list is not at its end: {before:?}");
        expect!(problems, there.is_some_and(|first| first <= 3), "{round}: the list is not at the command's row: {there:?}");
        expect!(problems, returns, "{round}: Back has nowhere to put the list");
        expect!(problems, again.is_some_and(|first| first > 50), "{round}: Back did not put the list at its end: {again:?}");
        if round == "before the link broke" {
            link_breaks(cx, &terminal);
            link_is_mended(cx, &terminal);
            tell_the_thread(cx, handle, &terminal, &view, &told_again(&held), Told::InSlices(20));
            frames(cx, handle);
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}
