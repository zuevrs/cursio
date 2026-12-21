//! A link of a Thread that is gone to while the Thread that it names is still being read from the agent's file, for a person who has words in the field of the Thread that they were reading and a question that
//! waits in it. Back is the pane that was written in, with its words, its question and the place it was read at, whichever comes first of the late answer, a hand on the list of the Thread that was gone to,
//! and Back; what comes late takes neither the list of a reader who has gone on with his hand nor the keyboard of the pane that they are in. The Threads are stand-ins: no agent runs, no file of an agent is
//! read, and what an agent tells is told by the test as the program of the pane tells it. The hand is the events of the wheel of the window's own input path.

use super::super::door_tests::{quiet_workspace, tab_of};
use super::super::float_window_tests::run;
use super::super::popover_kit::{spots, window};
use super::*;
use crate::chat::{AskKind, Event, How, Item, PreviewRow};
use crate::deeplink::Link;
use crate::testkit::steps::settle;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// Unusual numbers: a pane's number is the key of stores that every test of the binary shares.
const READING: PaneId = 8121;
const LINKED: PaneId = 8122;
const READING_IN: &str = "link-return-reading";
const LINKED_IN: &str = "link-return-linked";

/// The turns of the Thread that is read (each is a message of the person, an answer and the end of the turn), and the item that its list stands at as the person reads it: well away from its end.
const TURNS: usize = 20;
const READ_AT: usize = 45;
/// The exchanges of the Thread that the link names, and how many of the last of them the first sight of its file holds (the rows of a preview).
const EXCHANGES: usize = 60;
const PREVIEWED: usize = 30;
/// The person's message of the Thread that the link names (from 1): among the first exchanges, which only the whole replay has.
const MESSAGE: usize = 7;
/// What the person has written in the field of the Thread that they read.
const WORDS: &str = "check the tide tables before the evening run";
/// The questions that wait in the Thread that is read, and in the Thread that the link names.
const ASKED_HERE: u64 = 41;
const ASKED_THERE: u64 = 42;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// Where the Thread that the link names is: beside the one that is read, or in a tab of its own.
#[derive(Clone, Copy)]
enum Linked {
    Beside,
    OtherTab,
}

/// The project folder of every Thread of these tests: a folder that is there.
fn folder() -> String {
    crate::testkit::scratch::dir("link-return-project").to_string_lossy().into_owned()
}

fn asked(n: usize) -> String {
    format!("message {n}")
}

fn answered(n: usize) -> String {
    format!("Answer {n}: what was found in the files, in a few words, so that the row is a line or two tall.")
}

/// Which exchange a row of these Threads is of: the number in "message 12" and in "Answer 12: ...".
fn exchange_of(text: &str) -> Option<usize> {
    let rest = text.strip_prefix("message ").or_else(|| text.strip_prefix("Answer "))?;
    rest.split(|letter: char| !letter.is_ascii_digit()).next()?.parse().ok()
}

fn hello(session: &str, ready: bool) -> Event {
    Event::Hello { who: "Claude Code".into(), cwd: folder(), ready, session: Some(session.to_string()) }
}

/// What an agent tells when a Thread of `session` begins and the Thread is up at once: `turns` turns.
fn whole(session: &str, turns: usize) -> Vec<Event> {
    let mut told = vec![Event::Reset, hello(session, true)];
    for turn in 0..turns {
        told.push(Event::User { text: asked(turn), queued: false, files: Vec::new() });
        told.push(Event::Said { text: answered(turn), fresh: true });
        told.push(Event::Done { how: How::Fine, words: "done".into(), secs: 1 });
    }
    told
}

/// What a Thread that goes back to a session shows at first: the last exchanges, read from the agent's own file, as the rows of a preview, while the agent is not up.
fn loading(session: &str) -> Vec<Event> {
    let rows = (EXCHANGES - PREVIEWED..EXCHANGES)
        .flat_map(|n| [PreviewRow { user: true, text: asked(n), at: None }, PreviewRow { user: false, text: answered(n), at: None }])
        .collect();
    vec![Event::Reset, hello(session, false), Event::Preview { rows }]
}

/// The whole conversation as the agent replays it.
fn replay() -> Vec<Event> {
    (0..EXCHANGES)
        .flat_map(|n| [Event::User { text: asked(n), queued: false, files: Vec::new() }, Event::Said { text: answered(n), fresh: true }])
        .collect()
}

/// What the agent says when the replay is over and it is up.
fn up(session: &str) -> Vec<Event> {
    vec![hello(session, true), Event::Resumed { loaded: true, told: 0 }]
}

fn a_question(id: u64) -> Event {
    Event::Ask { id, what: AskKind::Question, title: "Which parser?".into(), details: vec![], offers: vec!["Hand-written".into(), "nom".into()], shape: crate::chat::Shape::default() }
}

/// A window with the Thread that the person reads and writes in, and the Thread that a link names, which is still being read from the agent's file (a preview of its last exchanges stands in its list). The first
/// tab is in front, drawn, with the keyboard in the Thread that is read.
fn scene(cx: &mut TestAppContext, linked: Linked) -> Scene {
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        match linked {
            Linked::Beside => tab_of(&mut ws, &[READING, LINKED], "reading", window, cx),
            Linked::OtherTab => {
                tab_of(&mut ws, &[READING], "reading", window, cx);
                tab_of(&mut ws, &[LINKED], "linked", window, cx);
            }
        }
        ws.active = 0;
        ws.panes[&READING].terminal.update(cx, |terminal, cx| {
            terminal.cwd = Some(PathBuf::from(folder()));
            terminal.hears(&whole(READING_IN, TURNS), cx);
        });
        ws.panes[&LINKED].terminal.update(cx, |terminal, cx| {
            terminal.cwd = Some(PathBuf::from(folder()));
            terminal.resumes(LINKED_IN.to_string());
            terminal.hears(&loading(LINKED_IN), cx);
        });
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1280.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
    })
    .expect("the window is open");
    settle(cx, handle);
    // The first place is noted as the first click of a person would note it.
    run(cx, handle, &workspace, |ws, window, cx| ws.focus_current(window, cx));
    (guard, handle, workspace)
}

/// What the agent of the pane `pane` says.
fn hear(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, told: &[Event]) {
    let terminal = cx.update(|cx| workspace.read(cx).panes[&pane].terminal.clone());
    // A replay reaches the pane as a batch. Its final notification lets the Thread replace the preview and resolve the pending link before the next frame.
    let frames = told.iter().map(|event| serde_json::to_string(event).expect("a chat event")).collect();
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears_batch(frames, cx)));
    settle(cx, handle);
}

/// The answer that comes late: the agent of the Thread that the link names replays the whole conversation, and is up.
fn the_answer_comes(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    hear(cx, handle, workspace, LINKED, &[Event::Loading { total: 2 * EXCHANGES as u64 }]);
    hear(cx, handle, workspace, LINKED, &replay());
    hear(cx, handle, workspace, LINKED, &up(LINKED_IN));
}

/// What the person has in a Thread: the words in the field, the item at the top of the list where it is read away from its end, and what that item says.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Standing {
    words: String,
    read_at: Option<usize>,
    says: Option<String>,
}

impl Standing {
    /// The list stands at the same message, give or take the one above it that a row's edge may show.
    fn read_near(&self, other: &Standing) -> bool {
        match (self.read_at, other.read_at) {
            (Some(now), Some(then)) => now.abs_diff(then) <= 1,
            (None, None) => true,
            _ => false,
        }
    }
}

/// What the Thread of `pane` holds, as a frame that is drawn now shows it.
fn standing(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> Standing {
    settle(cx, handle);
    cx.update(|cx| {
        let held = &workspace.read(cx).panes[&pane];
        let chat = held.chat.clone().expect("the pane shows a Thread");
        let chat = chat.read(cx);
        let read_at = chat.reading_place(cx);
        let says = read_at.and_then(|item| match held.terminal.read(cx).chat()?.items.get(item)? {
            Item::User { text, .. } | Item::Said(text) => Some(text.clone()),
            _ => None,
        });
        Standing { words: chat.draft(cx), read_at, says }
    })
}

/// The person writes in the Thread of `pane`: some words, and the Thread is read away from its end.
fn writes_in(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> Standing {
    cx.update_window(handle, |_, window, cx| {
        let chat = workspace.read(cx).panes[&pane].chat.clone().expect("the pane shows a Thread");
        chat.update(cx, |chat, cx| {
            chat.typed_apart(WORDS, window, cx);
            chat.read_at_for_test(READ_AT, cx);
        });
    })
    .expect("the window is open");
    settle(cx, handle);
    let written = standing(cx, handle, workspace, pane);
    assert_eq!(written.words, WORDS, "the words are in the field");
    assert!(written.read_at.is_some_and(|item| item > TURNS), "the Thread is read away from its end: {written:?}");
    written
}

/// The tab in front and the pane that has the keyboard in it.
fn at(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (usize, PaneId) {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        (ws.active, ws.tabs[ws.active].focused)
    })
}

/// The panes that have the keyboard in what they take it with (the field of a Thread, the card that asks in it, the screen under it).
fn keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> Vec<PaneId> {
    settle(cx, handle);
    cx.update_window(handle, |_, window, cx| {
        let ws = workspace.read(cx);
        let mut held: Vec<PaneId> =
            ws.panes.iter().filter(|(_, pane)| pane.holds_keyboard(window, cx) || pane.view.read(cx).focus.is_focused(window)).map(|(id, _)| *id).collect();
        held.sort_unstable();
        held
    })
    .expect("the window is open")
}

/// Whether the card of the question `id` is drawn in the window.
fn card_is_up(cx: &mut TestAppContext, handle: AnyWindowHandle, id: u64) -> bool {
    !spots(cx, handle, &format!("chat-ask-{id}")).is_empty()
}

/// The item of pane `pane` that is lit as the message that a link named.
fn lit_at(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Option<usize> {
    cx.update(|cx| workspace.read(cx).panes[&pane].chat.as_ref()?.read(cx).lit_item())
}

/// Whether the list of the Thread of `pane` is up from its end, as a frame that is drawn now has it.
fn is_up(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) -> bool {
    settle(cx, handle);
    cx.update(|cx| workspace.read(cx).panes[&pane].chat.as_ref().expect("the pane shows a Thread").read(cx).list_facts(cx).scrolled_up)
}

/// The person goes to the pane `pane` and has the keyboard in it, with nothing else done there.
fn goes_to(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId) {
    run(cx, handle, workspace, move |ws, window, cx| {
        ws.reveal(pane, window, cx);
    });
    settle(cx, handle);
}

/// The item that the person's `number`-th message (from 1) of the Thread of `pane` is.
fn item_of_nth_message(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId, number: usize) -> usize {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal
            .read(cx)
            .chat()
            .and_then(|log| log.items.iter().enumerate().filter(|(_, item)| matches!(item, Item::User { queued: false, .. })).nth(number - 1).map(|(ix, _)| ix))
            .expect("the Thread has the message")
    })
}

/// The link of the Thread `session` at the person's `message`-th message is opened, as a click on it, the system or the assistant's card does it.
fn follow_link(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, session: &str, message: usize) {
    let link = Link::Thread { agent: "claude".to_string(), session: session.to_string(), message: Some(message) };
    run(cx, handle, workspace, move |ws, window, cx| ws.open_link(Ok(link), window, cx));
}

fn goes_back(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    run(cx, handle, workspace, |ws, window, cx| ws.nav_go(false, window, cx));
}

/// The hand turns the wheel over the list of the Thread of `pane` by `by` points: positive takes the reader up in the Thread. It is an event of the window's own input path, over the list, and gives the keyboard to nobody.
fn wheel(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, by: f32) {
    let facts = cx.update(|cx| workspace.read(cx).panes[&pane].chat.as_ref().expect("the pane is a Thread").read(cx).list_facts(cx));
    let (left, right) = facts.sides.expect("the list is drawn");
    let event = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
        position: gpui_kit::point(gpui_kit::px((left + right) / 2.0), gpui_kit::px(facts.top + facts.height / 2.0)),
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(by))),
        modifiers: gpui_kit::Modifiers::none(),
        touch_phase: gpui_kit::TouchPhase::Moved,
        source: gpui_kit::ScrollSource::Pointer,
    });
    cx.update_window(handle, |_, window, cx| window.dispatch_event(event, cx)).expect("the window is open");
    settle(cx, handle);
}

/// What did not hold, said together at the end of a scene.
#[derive(Default)]
struct Held(Vec<String>);

impl Held {
    fn that(&mut self, held: bool, what: impl FnOnce() -> String) {
        if !held {
            self.0.push(what());
        }
    }

    fn all(self) {
        assert!(self.0.is_empty(), "\n{}", self.0.join("\n"));
    }
}

/// The person is back in the Thread that they were writing in, with what they left there: in front, the keyboard in it and no other pane, their words, the place they read at, and the question that waits.
fn is_back(held: &mut Held, cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, written: &Standing, question: Option<u64>) {
    let place = at(cx, workspace);
    held.that(place == (0, READING), || format!("Back came to the pane that was written in: {place:?}"));
    let kept = keyboard(cx, handle, workspace);
    held.that(kept == [READING], || format!("the keyboard is in the pane that was written in and no other: {kept:?}"));
    let now = standing(cx, handle, workspace, READING);
    held.that(now.words == written.words && now.read_near(written), || format!("the words and the place are as they were: {now:?} (were {written:?})"));
    if let Some(id) = question {
        held.that(card_is_up(cx, handle, id), || format!("the question {id} still waits in its card"));
    }
}

#[gpui_kit::test]
fn the_answer_comes_before_back_and_back_comes_to_the_words_the_question_and_the_place_of_the_thread_that_was_read(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, Linked::Beside);
    hear(cx, handle, &workspace, READING, &[a_question(ASKED_HERE)]);
    let written = writes_in(cx, handle, &workspace, READING);
    let mut held = Held::default();

    follow_link(cx, handle, &workspace, LINKED_IN, MESSAGE);
    let place = at(cx, &workspace);
    held.that(place == (0, LINKED), || format!("the pane of the Thread that the link names has the keyboard: {place:?}"));
    held.that(lit_at(cx, &workspace, LINKED).is_none(), || "nothing is lit while the Thread has only the rows of its preview".to_string());
    let can = cx.update(|cx| workspace.read(cx).nav_can_here(false, cx));
    held.that(can, || "Back is offered".to_string());

    // The answer comes: the list goes to the message and it is lit.
    the_answer_comes(cx, handle, &workspace);
    let wanted = item_of_nth_message(cx, &workspace, LINKED, MESSAGE);
    let lit = lit_at(cx, &workspace, LINKED);
    held.that(lit == Some(wanted), || format!("the message is lit when the answer has come: {lit:?} (wanted {wanted})"));
    let place = at(cx, &workspace);
    held.that(place == (0, LINKED), || format!("the answer took the keyboard nowhere: {place:?}"));
    let beside = standing(cx, handle, &workspace, READING);
    held.that(beside.words == written.words && beside.read_near(&written), || format!("the Thread that was read is as it was while the answer came: {beside:?} (was {written:?})"));
    held.that(card_is_up(cx, handle, ASKED_HERE), || "the question waits in the Thread that was read".to_string());

    goes_back(cx, handle, &workspace);
    is_back(&mut held, cx, handle, &workspace, &written, Some(ASKED_HERE));
    held.all();
}

#[gpui_kit::test]
fn a_hand_on_the_list_before_the_answer_keeps_it_and_a_question_that_comes_meanwhile_does_not_move_the_words_or_the_place(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, Linked::Beside);
    let written = writes_in(cx, handle, &workspace, READING);
    let mut held = Held::default();

    follow_link(cx, handle, &workspace, LINKED_IN, MESSAGE);
    // The person reads the rows that are there, and goes up in them with the wheel; the agent of the Thread that was read asks a question meanwhile.
    wheel(cx, handle, &workspace, LINKED, 600.0);
    hear(cx, handle, &workspace, READING, &[a_question(ASKED_HERE)]);
    let before = standing(cx, handle, &workspace, LINKED);
    held.that(before.read_at.is_some(), || format!("the hand took the list up from its end: {before:?}"));
    held.that(card_is_up(cx, handle, ASKED_HERE), || "the question that came meanwhile is drawn in the Thread that was read".to_string());
    let kept = keyboard(cx, handle, &workspace);
    held.that(kept == [LINKED], || format!("the question took the keyboard from nobody: {kept:?}"));

    // The answer comes late: the message is not taken to, and the reader is at the message where they were.
    the_answer_comes(cx, handle, &workspace);
    let lit = lit_at(cx, &workspace, LINKED);
    held.that(lit.is_none(), || format!("no message is lit: the reader has the list ({lit:?})"));
    let after = standing(cx, handle, &workspace, LINKED);
    let moved = before.says.as_deref().and_then(exchange_of).zip(after.says.as_deref().and_then(exchange_of)).is_none_or(|(was, now)| was.abs_diff(now) > 1);
    held.that(!moved, || format!("the reader stands at the message where they went with the hand: {after:?} (was {before:?})"));
    let place = at(cx, &workspace);
    held.that(place == (0, LINKED), || format!("the keyboard is where it was: {place:?}"));
    held.that(after.words.is_empty(), || format!("nothing was written in the Thread that the link names: {after:?}"));

    goes_back(cx, handle, &workspace);
    is_back(&mut held, cx, handle, &workspace, &written, Some(ASKED_HERE));
    held.all();
}

#[gpui_kit::test]
fn back_before_the_answer_leaves_the_keyboard_and_the_words_where_they_are_when_the_answer_and_its_question_come(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, Linked::Beside);
    let written = writes_in(cx, handle, &workspace, READING);
    let mut held = Held::default();

    follow_link(cx, handle, &workspace, LINKED_IN, MESSAGE);
    goes_back(cx, handle, &workspace);
    is_back(&mut held, cx, handle, &workspace, &written, None);

    // The answer comes late, and the agent asks a question in it: the message is shown in the Thread beside, which nobody is in, and nothing takes the keyboard.
    the_answer_comes(cx, handle, &workspace);
    hear(cx, handle, &workspace, LINKED, &[a_question(ASKED_THERE)]);
    let wanted = item_of_nth_message(cx, &workspace, LINKED, MESSAGE);
    let lit = lit_at(cx, &workspace, LINKED);
    held.that(lit == Some(wanted), || format!("the message is lit in the Thread beside: {lit:?} (wanted {wanted})"));
    held.that(card_is_up(cx, handle, ASKED_THERE), || "the question of the Thread beside is drawn".to_string());
    is_back(&mut held, cx, handle, &workspace, &written, None);
    held.all();
}

#[gpui_kit::test]
fn a_hand_on_the_list_after_back_keeps_it_when_the_answer_comes_and_the_person_who_went_back_keeps_the_keyboard(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, Linked::Beside);
    let written = writes_in(cx, handle, &workspace, READING);
    let mut held = Held::default();

    follow_link(cx, handle, &workspace, LINKED_IN, MESSAGE);
    goes_back(cx, handle, &workspace);
    // The Thread beside is read in the rows that are there, with the hand, while the keyboard is in the Thread that was written in.
    wheel(cx, handle, &workspace, LINKED, 600.0);
    let before = standing(cx, handle, &workspace, LINKED);
    held.that(before.read_at.is_some(), || format!("the hand took the list of the Thread beside up from its end: {before:?}"));
    is_back(&mut held, cx, handle, &workspace, &written, None);

    the_answer_comes(cx, handle, &workspace);
    let lit = lit_at(cx, &workspace, LINKED);
    held.that(lit.is_none(), || format!("no message is lit: the reader of the Thread beside has the list ({lit:?})"));
    let after = standing(cx, handle, &workspace, LINKED);
    let moved = before.says.as_deref().and_then(exchange_of).zip(after.says.as_deref().and_then(exchange_of)).is_none_or(|(was, now)| was.abs_diff(now) > 1);
    held.that(!moved, || format!("the reader of the Thread beside stands where the hand put them: {after:?} (was {before:?})"));
    is_back(&mut held, cx, handle, &workspace, &written, None);
    held.all();
}

#[gpui_kit::test]
fn a_link_to_a_message_of_the_thread_that_is_read_takes_its_list_there_and_back_puts_it_where_it_was_while_the_question_waits(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, Linked::Beside);
    hear(cx, handle, &workspace, READING, &[a_question(ASKED_HERE)]);
    let written = writes_in(cx, handle, &workspace, READING);
    let mut held = Held::default();

    follow_link(cx, handle, &workspace, READING_IN, MESSAGE);
    let wanted = item_of_nth_message(cx, &workspace, READING, MESSAGE);
    let lit = lit_at(cx, &workspace, READING);
    held.that(lit == Some(wanted), || format!("the message is lit: {lit:?} (wanted {wanted})"));
    let gone_to = standing(cx, handle, &workspace, READING);
    held.that(gone_to.words == written.words, || format!("the words stay when the list goes to the message: {gone_to:?}"));
    held.that(gone_to.read_at != written.read_at, || format!("the list went to the message: {gone_to:?} (was {written:?})"));
    held.that(card_is_up(cx, handle, ASKED_HERE), || "the question waits while the list is at the message".to_string());
    let can = cx.update(|cx| workspace.read(cx).nav_can_here(false, cx));
    held.that(can, || "Back is offered, though the window has no other place to go to".to_string());

    goes_back(cx, handle, &workspace);
    is_back(&mut held, cx, handle, &workspace, &written, Some(ASKED_HERE));

    // A message that the Thread has not got moves nothing, and leaves Back to the window.
    follow_link(cx, handle, &workspace, READING_IN, 999);
    let lit = lit_at(cx, &workspace, READING);
    held.that(lit.is_none(), || format!("no message is lit for a message that is not there: {lit:?}"));
    let can = cx.update(|cx| workspace.read(cx).nav_can_here(false, cx));
    held.that(!can, || "Back is not offered for a link that moved nothing".to_string());
    is_back(&mut held, cx, handle, &workspace, &written, Some(ASKED_HERE));
    held.all();
}

#[gpui_kit::test]
fn the_answer_that_comes_while_the_person_is_back_in_their_tab_shows_the_message_in_the_other_tab_and_takes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, Linked::OtherTab);
    hear(cx, handle, &workspace, READING, &[a_question(ASKED_HERE)]);
    let written = writes_in(cx, handle, &workspace, READING);
    let mut held = Held::default();

    follow_link(cx, handle, &workspace, LINKED_IN, MESSAGE);
    let place = at(cx, &workspace);
    held.that(place == (1, LINKED), || format!("the tab of the Thread that the link names is in front: {place:?}"));
    goes_back(cx, handle, &workspace);
    is_back(&mut held, cx, handle, &workspace, &written, Some(ASKED_HERE));

    the_answer_comes(cx, handle, &workspace);
    hear(cx, handle, &workspace, LINKED, &[a_question(ASKED_THERE)]);
    let wanted = item_of_nth_message(cx, &workspace, LINKED, MESSAGE);
    let lit = lit_at(cx, &workspace, LINKED);
    held.that(lit == Some(wanted), || format!("the message is lit in the other tab: {lit:?} (wanted {wanted})"));
    is_back(&mut held, cx, handle, &workspace, &written, Some(ASKED_HERE));
    held.all();
}

#[gpui_kit::test]
fn a_link_pressed_in_the_thread_that_is_still_being_read_is_gone_back_from_to_the_end_of_its_list_by_a_reader_who_was_there(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, Linked::Beside);
    let mut held = Held::default();
    goes_to(cx, handle, &workspace, LINKED);
    held.that(!is_up(cx, handle, &workspace, LINKED), || "the rows of the preview are read at their end".to_string());

    follow_link(cx, handle, &workspace, LINKED_IN, MESSAGE);
    let can = cx.update(|cx| workspace.read(cx).nav_can_here(false, cx));
    held.that(can, || "Back is offered to the reader who was at the end of the rows".to_string());
    the_answer_comes(cx, handle, &workspace);
    let wanted = item_of_nth_message(cx, &workspace, LINKED, MESSAGE);
    let lit = lit_at(cx, &workspace, LINKED);
    held.that(lit == Some(wanted), || format!("the message is lit when the answer has come: {lit:?} (wanted {wanted})"));
    held.that(is_up(cx, handle, &workspace, LINKED), || "the list went to the message".to_string());

    goes_back(cx, handle, &workspace);
    held.that(!is_up(cx, handle, &workspace, LINKED), || "Back put the list at its end again".to_string());
    let place = at(cx, &workspace);
    held.that(place == (0, LINKED), || format!("the keyboard stays in the Thread: {place:?}"));
    let kept = keyboard(cx, handle, &workspace);
    held.that(kept == [LINKED], || format!("the keyboard is in the Thread and no other pane: {kept:?}"));
    held.all();
}

#[gpui_kit::test]
fn a_link_pressed_by_a_reader_who_is_up_in_the_rows_of_a_preview_keeps_no_place_for_the_whole_thread_to_number_otherwise(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, Linked::Beside);
    let mut held = Held::default();
    goes_to(cx, handle, &workspace, LINKED);
    wheel(cx, handle, &workspace, LINKED, 600.0);
    held.that(is_up(cx, handle, &workspace, LINKED), || "the hand took the list up from its end".to_string());

    follow_link(cx, handle, &workspace, LINKED_IN, MESSAGE);
    let can = cx.update(|cx| workspace.read(cx).nav_can_here(false, cx));
    held.that(!can, || "no place is kept: the item at the top of the rows of a preview is another one in the whole Thread".to_string());

    // The reader had the list before the link was pressed, so the message that the link names is what comes.
    the_answer_comes(cx, handle, &workspace);
    let wanted = item_of_nth_message(cx, &workspace, LINKED, MESSAGE);
    let lit = lit_at(cx, &workspace, LINKED);
    held.that(lit == Some(wanted), || format!("the message is lit when the answer has come: {lit:?} (wanted {wanted})"));
    held.all();
}
