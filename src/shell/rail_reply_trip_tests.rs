//! A reply in the rail from the project and its question to the Thread and back, in one window with the card of the rail as it is drawn and the Threads as they are: the person begins a reply on
//! one card, goes to the card of another that asks and picks a choice, an error comes late on the first, and what was written is still there when its card is open again and goes with
//! `Open in Thread` into the field of its own Thread, unsent. A press on the row of a pane in the group of the agent that began it opens that pane's own card, for the question it asks now, and a
//! choice pressed on a card that was drawn before its Thread asked again in the same words goes nowhere. The choice goes once, to the agent whose card it was picked on and to no other of the same name, and what became of it
//! (sent, declined, taken back) leaves nothing behind that is taken for the next answer. Words that did not get to their Thread (the link is down) are back in the field of the card of that
//! Thread through a refresh, the list of what was missed and a question that is asked again or answered elsewhere, and go once to the question that is asked when they are sent again. The shell is
//! GPUI's test platform over a session that is closed (the link is pretended up where a send is the point, and left down where a send that does not get there is); the panes are stand-ins whose
//! program tells what an agent tells, nothing is started and no real agent is asked, and the computer that is far away is a name that the settings do not have, so that no ssh is run.
//!
//! What a native window draws of the card (its look, the pointer on it) is not in reach of these: it is the script of the minis.

use super::*;
use crate::chat::{AskKind, Choose, Event, How, Input, Setting, Shape};
use crate::config::{Config, State};
use crate::rail_ui::{offered, replies};
use crate::session::Session;
use crate::terminal::TerminalEvent;
use crate::theme::Appearance;
use crate::while_away::AWAY;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, MouseButton, TestAppContext, px};
use std::time::Duration;

/// Three Threads of one program, which are called alike on the rail: the project (the tab) is what tells them apart.
pub(super) const FIRST: u32 = 95;
const SECOND: u32 = 96;
const THIRD: u32 = 97;

pub(super) struct Opened {
    _guard: crate::probe::WindowGuard,
    pub(super) handle: AnyWindowHandle,
    pub(super) shell: Entity<Shell>,
}

impl Drop for Opened {
    /// The window was said to be away for this test only.
    fn drop(&mut self) {
        crate::notify::pretend_active(None);
    }
}

/// What a test on this thread left in the stores of the card: not this test's.
pub(super) fn fresh() {
    rail::clear_slot_controls();
    replies::forget_all();
    offered::forget_all();
}

/// The window's shell with an answer held for `undo` seconds before it is sent (0 sends it at once), and the window away: the rail is on the screen, and what ends or fails in a pane
/// is news that waits for a look.
pub(super) fn opened(cx: &mut TestAppContext, undo: f32) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    crate::notify::pretend_active(Some(false));
    let mut config = Config::default();
    config.rail.undo = undo;
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, config, session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// What the program of a Thread tells when it is up and at work, with the model it runs on (a Thread that tells none is taken for a Terminal, which has nothing to hand a reply to). What a Thread has
/// written is kept under its session, its pane and its folder, so each pane has a folder and a session of its own.
pub(super) fn told(pane: u32) -> Vec<Event> {
    let choose = |value: &str, name: &str| Choose { value: value.into(), name: name.into(), note: String::new(), group: String::new() };
    let model = Setting {
        id: "model".into(),
        name: "Model".into(),
        category: "model".into(),
        current: "auto".into(),
        choices: vec![choose("auto", "Auto")],
        note: String::new(),
    };
    vec![
        Event::Reset,
        Event::Settings { items: vec![model] },
        Event::Hello { who: "Claude".into(), cwd: format!("/w/rail-trip/{pane}"), ready: true, session: Some(format!("rail-trip-test-{pane}")) },
        Event::User { text: "do it".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ]
}

/// The agent asks which of two databases, and takes words of the person's own for the answer as well when `free`.
fn asks_which(id: u64, free: bool) -> Vec<Event> {
    vec![Event::Ask {
        id,
        what: AskKind::Question,
        title: "Which database?".into(),
        details: Vec::new(),
        offers: vec!["Postgres".into(), "SQLite".into()],
        shape: Shape { free: free.then(|| "Other".to_string()), ..Shape::default() },
    }]
}

/// The agent asks something that wants words: no choice is offered, so the card has nothing to tell this question from the next but the queue's name for it.
fn asks_name(id: u64) -> Vec<Event> {
    vec![Event::Ask { id, what: AskKind::Question, title: "Which name?".into(), details: Vec::new(), offers: Vec::new(), shape: Shape::default() }]
}

/// The Thread in `pane` asks which name, as its question `id`, and the server says that it waits.
fn asks_for_a_name(cx: &mut TestAppContext, o: &Opened, pane: u32, id: u64) {
    hear(cx, o, pane, asks_name(id));
    says(cx, o, pane, AgentState::Waiting, "Which name?");
    sync(cx, o);
}

/// The Thread in `pane` has its question `answered` answered in its own field and asks again, in the same words, as its question `id`.
fn asks_again(cx: &mut TestAppContext, o: &Opened, pane: u32, answered: u64, id: u64) {
    let mut events = vec![Event::Answered { id: answered, label: None, ok: true }];
    events.extend(asks_name(id));
    hear(cx, o, pane, events);
    sync(cx, o);
    refresh(cx, o);
}

/// The Thread in `pane` has its question `answered` answered in its own field and asks which database again, in the same words with the same choices, as its question `id`.
fn asks_which_again(cx: &mut TestAppContext, o: &Opened, pane: u32, answered: u64, id: u64) {
    let mut events = vec![Event::Answered { id: answered, label: None, ok: true }];
    events.extend(asks_which(id, false));
    hear(cx, o, pane, events);
    sync(cx, o);
    refresh(cx, o);
}

/// The pane is made in a tab called `tab` (what the rail says the project is), and its program tells these.
pub(super) fn begin(cx: &mut TestAppContext, o: &Opened, pane: u32, tab: &str, events: Vec<Event>) {
    o.handle
        .update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.thread_in_tab_for_test(pane, tab, &events, window, cx))))
        .expect("the window is open");
    cx.run_until_parked();
}

/// The pane's program tells more, and the pane says that it changed.
fn hear(cx: &mut TestAppContext, o: &Opened, pane: u32, events: Vec<Event>) {
    o.shell.update(cx, |shell, cx| {
        let terminal = shell.local().read(cx).terminal_of(pane).expect("the pane is there");
        terminal.update(cx, |terminal, cx| {
            terminal.hears(&events, cx);
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// The server says how the agent of the pane is, as it does when the agent's hook or its engine reports: the window is told, which marks a pane that nobody looks at.
fn says(cx: &mut TestAppContext, o: &Opened, pane: u32, state: AgentState, message: &str) {
    o.shell.update(cx, |shell, cx| {
        let terminal = shell.local().read(cx).terminal_of(pane).expect("the pane is there");
        terminal.update(cx, |terminal, cx| {
            let was = terminal.status.as_ref().map(|status| status.state);
            let serial = terminal.status.as_ref().map_or(1, |status| status.serial + 1);
            terminal.status = Some(PaneStatus {
                state,
                message: Some(message.to_string()),
                serial,
                task: Some("do it".to_string()),
                activity: None,
                agent: Some("Claude Code".to_string()),
                subagents: Vec::new(),
                session: None,
                doing: None,
            });
            cx.emit(TerminalEvent::Status { was });
            cx.notify();
        });
    });
    cx.run_until_parked();
}

/// A turn that failed, and the server says so: what the Thread asked is given up with it.
fn fails(cx: &mut TestAppContext, o: &Opened, pane: u32, why: &str) {
    hear(cx, o, pane, vec![Event::Done { how: How::Failed, words: why.into(), secs: 5 }]);
    says(cx, o, pane, AgentState::Error, why);
}

/// An agent on a computer that the window watches and does not have open, in pane 7, says how it is. The computer is no entry of the settings, so that nothing is asked of it over ssh and
/// nothing can be sent to it: what the card does with words that do not get there is what is looked at.
pub(super) fn far_agent_says(cx: &mut TestAppContext, o: &Opened, state: AgentState, message: &str) -> rail::Key {
    o.shell.update(cx, |shell, _| {
        let now = Instant::now();
        let mut watch = farwatch::Watch::new("box", now);
        let row = farwatch::Row {
            pane: 7,
            name: None,
            program: "claude".into(),
            folder: Some("/srv/app".into()),
            exited: false,
            state: Some(state),
            message: Some(message.into()),
            task: None,
            activity: None,
            agent: Some("Claude Code".into()),
            subagents: Vec::new(),
            said: None,
            once: false,
        };
        let _ = watch.answered(Ok(vec![row]), now);
        shell.far.watches.push(watch);
    });
    (Some("box".to_string()), 7)
}

/// The queue of asks is put in order, which is when the shell comes to know what is asked.
fn sync(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.sync_asks(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The rail is put in order with how things are, as every look at it does.
pub(super) fn refresh(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.refresh_rail(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The card of the agent at `key` is opened, as a press on its tile does it, and the rail is put in order with what it shows.
pub(super) fn show_key(cx: &mut TestAppContext, o: &Opened, key: &rail::Key) {
    let key = key.clone();
    o.handle
        .update(cx, |_, window, cx| {
            o.shell.update(cx, |shell, cx| {
                shell.rail_card = Some(key);
                shell.refresh_rail(window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// The card of the agent in `pane` of this computer is opened.
fn show(cx: &mut TestAppContext, o: &Opened, pane: u32) {
    show_key(cx, o, &(None, pane));
}

/// What a key or a button of the rail says to the shell.
pub(super) fn press(cx: &mut TestAppContext, o: &Opened, event: RailEvent) {
    o.handle
        .update(cx, |_, window, cx| {
            o.shell.update(cx, |shell, cx| {
                let state = shell.rail.state.clone();
                shell.on_rail(&state, &event, window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// The words are sent from the card of the agent in `pane`, as its field does it once the field is emptied.
fn reply(cx: &mut TestAppContext, o: &Opened, pane: u32, words: &str) {
    press(cx, o, RailEvent::Reply((None, pane), words.to_string()));
}

/// The hold of an answer is over, and what is due after it is done.
fn hold_is_over(cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
}

/// The card that the rail shows now.
pub(super) fn card_of(cx: &mut TestAppContext, o: &Opened) -> Option<rail::Card> {
    o.shell.read_with(cx, |shell, cx| shell.rail.state.read(cx).card.clone())
}

/// The agent at `key`, as the rail has it.
pub(super) fn agent_at(cx: &mut TestAppContext, o: &Opened, key: &rail::Key) -> rail::Agent {
    o.shell
        .read_with(cx, |shell, cx| shell.rail.state.read(cx).agents.iter().find(|agent| &agent.key == key).cloned())
        .expect("the agent is on the rail")
}

/// The reply that is kept for the agent at `key`, if one was begun.
pub(super) fn kept_at(cx: &mut TestAppContext, o: &Opened, key: &rail::Key) -> Option<String> {
    let agent = agent_at(cx, o, key);
    replies::kept_for(&agent).map(|reply| reply.text().to_string())
}

/// The reply that is kept for the agent in `pane` of this computer.
fn kept(cx: &mut TestAppContext, o: &Opened, pane: u32) -> Option<String> {
    kept_at(cx, o, &(None, pane))
}

/// The card that is open, with its window: the plate that holds the pill and the card.
fn card_window(cx: &mut TestAppContext, o: &Opened) -> (AnyWindowHandle, Entity<crate::rail_ui::CardView>) {
    o.shell.read_with(cx, |shell, _| shell.rail_windows().1.zip(shell.rail_card_view())).expect("a card is open on the plate")
}

/// What the person types in the field of the card, as the input method would.
pub(super) fn type_on_card(cx: &mut TestAppContext, o: &Opened, words: &str) {
    let (handle, view) = card_window(cx, o);
    handle.update(cx, |_, window, cx| view.update(cx, |card, cx| card.type_text(words, window, cx))).expect("the card's window is open");
    cx.run_until_parked();
}

/// Whether the field of the open card holds words.
pub(super) fn field_has_words(cx: &mut TestAppContext, o: &Opened) -> bool {
    let (_, view) = card_window(cx, o);
    cx.update(|cx| view.read(cx).has_reply(cx))
}

/// A click, as the pointer makes it, on the middle of what the card drew under `name`: it comes there first and a frame is drawn for it.
pub(super) fn click(cx: &mut TestAppContext, o: &Opened, name: &str) {
    use gpui_kit::InputEvent as _;
    let (handle, _) = card_window(cx, o);
    handle
        .update(cx, |_, window, cx| {
            window.render_frame(cx);
            let (x, y) = crate::probe::centre(name).unwrap_or_else(|| panic!("{name} was not drawn"));
            let position = gpui_kit::point(px(x), px(y));
            window.dispatch_event(
                gpui_kit::PlatformInput::MouseMove(gpui_kit::MouseMoveEvent { position, pressed_button: None, modifiers: Default::default() }),
                cx,
            );
            window.render_frame(cx);
            window.dispatch_event(
                gpui_kit::MouseDownEvent { button: MouseButton::Left, position, modifiers: Default::default(), click_count: 1, first_mouse: false }.to_platform_input(),
                cx,
            );
            window.dispatch_event(gpui_kit::MouseUpEvent { button: MouseButton::Left, position, modifiers: Default::default(), click_count: 1 }.to_platform_input(), cx);
        })
        .expect("the card's window is open");
    cx.run_until_parked();
}

/// What the card in the rail has of choices now: the question over them and the words of each.
fn choices(cx: &mut TestAppContext, o: &Opened) -> Option<(Option<String>, Vec<String>)> {
    card_of(cx, o).and_then(|card| card.menu).map(|menu| (menu.question, menu.options))
}

/// Whether the queue holds a question of the pane.
fn waits(cx: &mut TestAppContext, o: &Opened, pane: u32) -> bool {
    o.shell.read_with(cx, |shell, _| shell.asks.of_pane(&(None, pane)).is_some())
}

/// What the Thread in `pane` was told since it was made, as the program reads it.
fn said_to(cx: &mut TestAppContext, o: &Opened, pane: u32) -> Vec<Input> {
    let written = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).terminal_of(pane).expect("the pane is there").read(cx).written_bytes());
    written
        .iter()
        .filter_map(|chunk| {
            let text = String::from_utf8_lossy(chunk).into_owned();
            let (_, json) = text.split_once(';')?;
            crate::chat::input_of(json.trim_end_matches('\u{7}'))
        })
        .collect()
}

/// What the rail's voice says now, if it says anything.
pub(super) fn voice(cx: &mut TestAppContext, o: &Opened) -> Option<String> {
    o.shell.read_with(cx, |shell, _| shell.voice.describe())
}

/// What was said is said: the next look at the voice is for what comes after.
fn let_the_voice_go(cx: &mut TestAppContext, o: &Opened) {
    o.shell.update(cx, |shell, _| shell.voice.cancel(Instant::now()));
}

/// Why the queue refused an answer, if it did: it says so for an answer that it took for a second one, or for an ask that was not there.
fn refused(cx: &mut TestAppContext, o: &Opened) -> Option<String> {
    o.shell.read_with(cx, |shell, _| shell.asks_refused.as_ref().map(|refused| refused.words()))
}

/// The card that the shell has open, if any.
fn open_card_of(cx: &mut TestAppContext, o: &Opened) -> Option<rail::Key> {
    o.shell.read_with(cx, |shell, _| shell.rail_card.clone())
}

/// The ask that the open card shows as its own, in the queue's name for it.
fn ask_shown(cx: &mut TestAppContext, o: &Opened) -> Option<crate::waiting::Id> {
    card_of(cx, o).and_then(|card| card.stack.ask)
}

/// The card is as it was drawn before the queue came to hold the ask that it holds now: it shows `ask` as its own. This is the moment between the queue being put in order (an answer from a
/// banner, the quick entry opening) and the open card being drawn again, which the next look at the rail ends.
fn drawn_for(cx: &mut TestAppContext, o: &Opened, ask: Option<crate::waiting::Id>) {
    o.shell.update(cx, |shell, cx| {
        shell.rail.state.update(cx, |state, _| {
            if let Some(card) = state.card.as_mut() {
                card.stack.ask = ask;
            }
        })
    });
}

/// The person asks for the list of what happened while the window was away, as the palette row does.
fn open_list(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.show_while_away(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The panes of the rows that the list has now, in its order.
fn listed(cx: &mut TestAppContext, o: &Opened) -> Vec<u32> {
    o.shell.read_with(cx, |shell, cx| shell.away_list(cx).items.iter().map(|item| item.key.1).collect())
}

/// The number that the row of the Thread in `pane` has on the list now, which is what a press on the row says.
fn row_of(cx: &mut TestAppContext, o: &Opened, pane: u32) -> u64 {
    let rows = o.shell.read_with(cx, |shell, cx| shell.away_list(cx).items.iter().map(|item| (item.key.1, item.row.run)).collect::<Vec<_>>());
    rows.iter().find(|(thread, _)| *thread == pane).map(|(_, run)| *run).unwrap_or_else(|| panic!("no row for pane {pane}; rows are of {rows:?}"))
}

#[gpui_kit::test]
fn a_reply_begun_on_one_card_survives_a_choice_on_another_and_a_late_error_and_goes_on_into_its_own_thread_unsent(cx: &mut TestAppContext) {
    fresh();
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, 2.0);
    begin(cx, &o, FIRST, "Alpha", told(FIRST));
    begin(cx, &o, SECOND, "Beta", told(SECOND));
    hear(cx, &o, FIRST, asks_which(11, false));
    says(cx, &o, FIRST, AgentState::Waiting, "Which database?");
    sync(cx, &o);

    // The project and the question come first on the card of the agent that asks, and the choices are the Thread's own, for it.
    show(cx, &o, FIRST);
    let asking = card_of(cx, &o).expect("the card of the question is open");
    assert_eq!(asking.agent.key, (None, FIRST));
    assert_eq!(asking.agent.place.as_deref(), Some("Alpha"), "the card says which project it is of");
    assert_eq!(asking.agent.look, rail::Look::Waiting);
    let (question, options) = choices(cx, &o).expect("the card has the question and its choices");
    assert_eq!(question.as_deref(), Some("Which database?"));
    assert_eq!(options, ["Postgres", "SQLite"], "the Thread's own rows in the agent's order");

    // The person begins a reply on the card of the other agent, which is at work in another project of the same name, and it is kept as it is typed.
    show(cx, &o, SECOND);
    assert_eq!(card_of(cx, &o).and_then(|card| card.agent.place), Some("Beta".to_string()));
    type_on_card(cx, &o, "keep the old schema");
    assert_eq!(kept(cx, &o, SECOND).as_deref(), Some("keep the old schema"), "what was typed is kept for the Thread it was written for");

    // The card goes to the question, which is answered: the choice is held for a moment, and the card says so.
    press(cx, &o, RailEvent::Pick((None, FIRST)));
    assert_eq!(open_card_of(cx, &o), Some((None, FIRST)), "the card changed");
    assert_eq!(kept(cx, &o, SECOND).as_deref(), Some("keep the old schema"), "and the reply stays with its own agent when the card goes to another");
    press(cx, &o, RailEvent::Answer((None, FIRST), 1));
    let held = card_of(cx, &o).and_then(|card| card.pending).expect("the choice is held, and the card says so");
    assert_eq!((held.key.clone(), held.option, held.label.as_str()), ((None, FIRST), 1, "SQLite"));
    assert!(said_to(cx, &o, FIRST).is_empty(), "it is held, and the person can still take it back");

    // The person looks at the other agent's card while it is held: the held choice is still the first agent's, and what was written on this card is where it was left.
    press(cx, &o, RailEvent::Pick((None, SECOND)));
    assert_eq!(open_card_of(cx, &o), Some((None, SECOND)));
    assert_eq!(card_of(cx, &o).and_then(|card| card.pending).map(|held| held.key), Some((None, FIRST)), "the choice that is held goes to the agent that it was picked for");
    assert_eq!(kept(cx, &o, SECOND).as_deref(), Some("keep the old schema"));

    // The other agent fails now, after the card changed to its own: the news changes nothing that was written.
    fails(cx, &o, SECOND, "rate limited");
    sync(cx, &o);
    refresh(cx, &o);
    assert_eq!(agent_at(cx, &o, &(None, SECOND)).look, rail::Look::Error, "the late error is on the rail");
    assert_eq!(kept(cx, &o, SECOND).as_deref(), Some("keep the old schema"), "the error took nothing of the reply with it");

    // The hold is over: the choice goes once, to the Thread whose card it was picked on, and to the other one of the same name nothing goes.
    hold_is_over(cx);
    assert_eq!(said_to(cx, &o, FIRST), vec![Input::Answer { ask: 11, choice: Some(1) }]);
    assert!(said_to(cx, &o, SECOND).is_empty(), "nothing was told to the Thread that failed: {:?}", said_to(cx, &o, SECOND));
    assert!(!waits(cx, &o, FIRST), "the question that was answered is answered");
    assert_eq!(refused(cx, &o), None, "the queue took the one answer and refused none");
    assert_eq!(open_card_of(cx, &o), Some((None, SECOND)), "the card that the person is on stays");
    // A stray press for the agent that was answered, made while the card is another's, is held and sent by nothing.
    press(cx, &o, RailEvent::Answer((None, FIRST), 1));
    press(cx, &o, RailEvent::Answer((None, FIRST), 0));
    hold_is_over(cx);
    assert_eq!(said_to(cx, &o, FIRST).len(), 1, "one answer, the first: {:?}", said_to(cx, &o, FIRST));

    // The card of the error is what is open: the failure is what it says, it has the way into the Thread, and the reply is in its field.
    let failed = card_of(cx, &o).expect("the card of the failure is open");
    assert_eq!((failed.agent.place.as_deref(), failed.agent.look), (Some("Beta"), rail::Look::Error));
    assert!(failed.pending.is_none(), "nothing is held now");
    let tools = rail::tools_of(&failed.agent);
    assert!(tools.contains(&rail::Tool::Open) && tools.contains(&rail::Tool::Seen), "for a failure: the Thread and the mark that it was seen: {tools:?}");
    assert!(field_has_words(cx, &o), "the field holds what was written before the card changed");
    assert_eq!(kept(cx, &o, SECOND).as_deref(), Some("keep the old schema"));

    // Open in Thread: the pane of that agent is in front, the words are a draft in its own field, nothing is sent, and the card has let go of them.
    click(cx, &o, "rail-open-thread");
    assert_eq!(o.shell.read_with(cx, |shell, cx| shell.local().read(cx).front_pane_for_test()), Some(SECOND), "its pane is in front");
    let draft = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).thread_draft_for_test(SECOND, cx));
    assert_eq!(draft.as_deref(), Some("keep the old schema"), "the reply is the draft of its Thread");
    assert!(said_to(cx, &o, SECOND).is_empty(), "the way back to the Thread sends nothing: {:?}", said_to(cx, &o, SECOND));
    assert_eq!(kept(cx, &o, SECOND), None, "the Thread has the words now: they are not kept a second time");
    assert_eq!(said_to(cx, &o, FIRST).len(), 1, "and the Thread that was answered was told nothing else");
}

#[gpui_kit::test]
fn a_choice_held_while_its_thread_failed_is_declined_and_the_line_sent_after_it_is_a_message_that_nothing_refuses(cx: &mut TestAppContext) {
    fresh();
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, 2.0);
    begin(cx, &o, FIRST, "Alpha", told(FIRST));
    hear(cx, &o, FIRST, asks_which(11, false));
    says(cx, &o, FIRST, AgentState::Waiting, "Which database?");
    sync(cx, &o);
    show(cx, &o, FIRST);
    press(cx, &o, RailEvent::Answer((None, FIRST), 1));

    // The Thread fails before the hold is over: what it asked is given up with the turn.
    fails(cx, &o, FIRST, "rate limited");
    sync(cx, &o);
    assert!(!waits(cx, &o, FIRST), "a Thread that failed asks nothing more");
    hold_is_over(cx);
    assert!(said_to(cx, &o, FIRST).is_empty(), "nothing is sent to a Thread that asks nothing: {:?}", said_to(cx, &o, FIRST));
    assert!(voice(cx, &o).is_some(), "the person is told that it was not sent");
    assert_eq!(open_card_of(cx, &o), Some((None, FIRST)), "the card stays, for what the person does about the failure");

    // They write to the Thread from its card instead: the line goes once, as the message it is, and no word says that it was refused.
    let_the_voice_go(cx, &o);
    reply(cx, &o, FIRST, "use the small model");
    let said = said_to(cx, &o, FIRST);
    assert!(matches!(said.as_slice(), [Input::Say { text, .. }] if text == "use the small model"), "one message, the line that was written: {said:?}");
    assert_eq!(refused(cx, &o), None, "the queue was asked nothing that it could refuse: the line answered no ask");
    assert_eq!(voice(cx, &o), None, "and the person is not told that what was sent was not");
}

#[gpui_kit::test]
fn a_choice_held_while_the_thread_went_on_to_ask_again_leaves_no_trace_on_the_words_that_answer_the_next_question(cx: &mut TestAppContext) {
    fresh();
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, 2.0);
    begin(cx, &o, FIRST, "Alpha", told(FIRST));
    hear(cx, &o, FIRST, asks_which(11, false));
    says(cx, &o, FIRST, AgentState::Waiting, "Which database?");
    sync(cx, &o);
    show(cx, &o, FIRST);
    press(cx, &o, RailEvent::Answer((None, FIRST), 0));

    // The question is answered elsewhere and the Thread asks the next, which takes words as well.
    hear(cx, &o, FIRST, vec![Event::Answered { id: 11, label: None, ok: true }, asks_which(12, true).remove(0)]);
    sync(cx, &o);
    hold_is_over(cx);
    assert!(said_to(cx, &o, FIRST).is_empty(), "the press was for the question before: {:?}", said_to(cx, &o, FIRST));
    assert!(voice(cx, &o).is_some(), "and the person is told that it was not sent");
    assert!(waits(cx, &o, FIRST), "the question that is asked now is open");

    // Words typed for the question that is asked now answer it, once, and the queue takes that answer: the press that was declined is not what it asks for.
    let_the_voice_go(cx, &o);
    show(cx, &o, FIRST);
    reply(cx, &o, FIRST, "MariaDB");
    assert_eq!(said_to(cx, &o, FIRST), vec![Input::Reply { ask: 12, text: "MariaDB".into() }], "their own words, as the answer to the question that is asked");
    assert_eq!(refused(cx, &o), None, "{:?}", refused(cx, &o));
    assert!(!waits(cx, &o, FIRST), "the question that was answered in words is answered in the queue too");
    assert_eq!(voice(cx, &o), None, "nothing is said of an answer that went");
}

#[gpui_kit::test]
fn a_held_answer_that_goes_when_the_person_has_moved_to_another_card_does_not_take_that_card_away(cx: &mut TestAppContext) {
    fresh();
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, 2.0);
    begin(cx, &o, FIRST, "Alpha", told(FIRST));
    begin(cx, &o, SECOND, "Beta", told(SECOND));
    begin(cx, &o, THIRD, "Gamma", told(THIRD));
    hear(cx, &o, FIRST, asks_which(11, false));
    says(cx, &o, FIRST, AgentState::Waiting, "Which database?");
    hear(cx, &o, SECOND, asks_which(12, false));
    says(cx, &o, SECOND, AgentState::Waiting, "Which database?");
    fails(cx, &o, THIRD, "rate limited");
    sync(cx, &o);

    // The inbox key brings the card of the first that asks, and the choice on it is held.
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.open_card((None, FIRST), window, cx))).expect("the window is open");
    cx.run_until_parked();
    press(cx, &o, RailEvent::Answer((None, FIRST), 1));

    // The person goes to read the failure while it is held.
    press(cx, &o, RailEvent::Pick((None, THIRD)));
    assert_eq!(open_card_of(cx, &o), Some((None, THIRD)));
    hold_is_over(cx);
    assert_eq!(said_to(cx, &o, FIRST), vec![Input::Answer { ask: 11, choice: Some(1) }], "the choice went, once, to its own Thread");
    assert!(said_to(cx, &o, SECOND).is_empty() && said_to(cx, &o, THIRD).is_empty());
    assert!(waits(cx, &o, SECOND), "the question of the other agent that asks is still asked, untouched");
    assert_eq!(open_card_of(cx, &o), Some((None, THIRD)), "the card that the person moved to is theirs: the inbox does not go on over it when what was answered is done with");
}

#[gpui_kit::test]
fn a_choice_pressed_while_another_is_held_sends_the_first_once_and_the_second_goes_nowhere(cx: &mut TestAppContext) {
    fresh();
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, 2.0);
    begin(cx, &o, FIRST, "Alpha", told(FIRST));
    begin(cx, &o, SECOND, "Beta", told(SECOND));
    hear(cx, &o, FIRST, asks_which(11, false));
    says(cx, &o, FIRST, AgentState::Waiting, "Which database?");
    sync(cx, &o);
    show(cx, &o, FIRST);

    // The key of one row and then the key of the other, while the first is held: one at a time is held, so the first goes when the second is pressed.
    press(cx, &o, RailEvent::Answer((None, FIRST), 1));
    press(cx, &o, RailEvent::Answer((None, FIRST), 0));
    assert_eq!(said_to(cx, &o, FIRST), vec![Input::Answer { ask: 11, choice: Some(1) }], "the first choice went, to the Thread it was picked on");

    // The second is held and then finds the question answered: nothing is sent, and the person is told.
    hold_is_over(cx);
    assert_eq!(said_to(cx, &o, FIRST), vec![Input::Answer { ask: 11, choice: Some(1) }], "the question was answered once: {:?}", said_to(cx, &o, FIRST));
    assert!(said_to(cx, &o, SECOND).is_empty(), "nothing went to the other Thread of the same name: {:?}", said_to(cx, &o, SECOND));
    assert!(!waits(cx, &o, FIRST), "the question is answered");
    assert_eq!(refused(cx, &o), None, "the queue was asked for one answer and gave it");
    assert!(voice(cx, &o).is_some(), "the person is told that the second press was not sent");
}

#[gpui_kit::test]
fn a_failed_card_marked_as_seen_keeps_the_reply_begun_on_it_for_when_its_card_is_open_again(cx: &mut TestAppContext) {
    fresh();
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, 0.0);
    begin(cx, &o, FIRST, "Alpha", told(FIRST));
    fails(cx, &o, FIRST, "rate limited");
    sync(cx, &o);
    show(cx, &o, FIRST);
    assert_eq!(card_of(cx, &o).map(|card| card.agent.look), Some(rail::Look::Error));
    type_on_card(cx, &o, "retry with the small model");

    // The mark that it was seen: the card goes, and the agent is quiet again, with the line it was writing to it.
    press(cx, &o, RailEvent::Clear((None, FIRST)));
    assert_eq!(open_card_of(cx, &o), None);
    assert!(said_to(cx, &o, FIRST).is_empty(), "marking a failure as seen sends nothing: {:?}", said_to(cx, &o, FIRST));
    assert_eq!(kept(cx, &o, FIRST).as_deref(), Some("retry with the small model"));
    show(cx, &o, FIRST);
    assert!(field_has_words(cx, &o), "the line is in the field when the card is open again");
}

#[gpui_kit::test]
fn words_written_to_an_agent_of_another_computer_that_could_not_be_sent_are_kept_for_it_and_are_in_its_field_when_the_note_is_seen(cx: &mut TestAppContext) {
    fresh();
    let o = opened(cx, 2.0);
    let far = far_agent_says(cx, &o, AgentState::Error, "rate limited");
    refresh(cx, &o);
    show_key(cx, &o, &far);
    assert_eq!(card_of(cx, &o).map(|card| (card.agent.look, card.pending)), Some((rail::Look::Error, None)), "the card of a failure on that computer is open, with nothing on its way");
    type_on_card(cx, &o, "try the other host");

    // The words are sent with the arrow of the field: the computer is not in the settings, so nothing can reach it, and the card says so.
    click(cx, &o, "rail-send");
    let note = card_of(cx, &o).and_then(|card| card.pending).expect("the card says that it did not go");
    assert!(matches!(note.stage, rail::Stage::Failed(_)), "{note:?}");
    assert_eq!(note.key, far);

    // What was written is not lost with it: it is kept for that agent, and the field has it when the note is put away.
    assert_eq!(kept_at(cx, &o, &far).as_deref(), Some("try the other host"), "the words that were not sent are the agent's reply again");
    press(cx, &o, RailEvent::Undo);
    assert!(card_of(cx, &o).is_some_and(|card| card.pending.is_none()), "the note is put away");
    assert!(field_has_words(cx, &o), "the field has the words again");
}

#[gpui_kit::test]
fn opening_a_question_carries_its_answer_without_sending_or_replacing_it(cx: &mut TestAppContext) {
    fresh();
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, 0.0);
    // The adapter can ask before it reports a model. Its question still belongs to this Thread.
    let mut first = told(FIRST);
    first.retain(|event| !matches!(event, Event::Settings { .. }));
    begin(cx, &o, FIRST, "alpha", first);
    begin(cx, &o, SECOND, "beta", told(SECOND));
    let mut events = asks_name(11);
    if let Event::Ask { shape, .. } = &mut events[0] {
        shape.free = Some("Your name".into());
    }
    hear(cx, &o, FIRST, events);
    says(cx, &o, FIRST, AgentState::Waiting, "Which name?");
    sync(cx, &o);
    show(cx, &o, FIRST);
    type_on_card(cx, &o, "Ada");
    click(cx, &o, "rail-open");
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| {
        assert_eq!(ws.front_pane_for_test(), Some(FIRST));
        assert_eq!(ws.thread_draft_for_test(FIRST, cx).as_deref(), Some(""));
        assert!(!ws.keep_card_answer(FIRST, 11, "Bo", window, cx), "the question already holds Ada");
    }))).expect("the window is open");
    assert!(said_to(cx, &o, FIRST).is_empty());
    assert!(said_to(cx, &o, SECOND).is_empty());
}

#[gpui_kit::test]
fn words_written_for_a_question_are_held_when_its_thread_asks_again_in_the_same_words_and_go_once_to_that_thread_when_sent_again(cx: &mut TestAppContext) {
    fresh();
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, 0.0);
    // Two Threads in tabs of one name ask for a name in the same words, with no choice on either: only the pane and the number of the question tell them apart.
    begin(cx, &o, FIRST, "main", told(FIRST));
    begin(cx, &o, SECOND, "main", told(SECOND));
    asks_for_a_name(cx, &o, FIRST, 11);
    asks_for_a_name(cx, &o, SECOND, 21);
    show(cx, &o, FIRST);
    let first_ask = ask_shown(cx, &o).expect("the card of a Thread that asks knows which ask it shows");
    type_on_card(cx, &o, "Ada");

    // The first Thread has its question answered in its own field and asks again in the same words, with the answer half written: the words are for the question before.
    asks_again(cx, &o, FIRST, 11, 12);
    assert_ne!(ask_shown(cx, &o), Some(first_ask), "the card is drawn for the question that is asked now");
    click(cx, &o, "rail-send");
    assert!(said_to(cx, &o, FIRST).is_empty() && said_to(cx, &o, SECOND).is_empty(), "the words were for the question before: {:?} {:?}", said_to(cx, &o, FIRST), said_to(cx, &o, SECOND));
    assert!(field_has_words(cx, &o), "the first press is let go of and the words are still in the field");
    assert_eq!(kept(cx, &o, FIRST).as_deref(), Some("Ada"));
    assert!(waits(cx, &o, FIRST) && waits(cx, &o, SECOND), "both questions are still open");

    // The next press is the person's, who has seen the question that is asked now: the words go once, as the answer to it, and to the Thread of the same name that did not ask it nothing goes.
    click(cx, &o, "rail-send");
    assert_eq!(said_to(cx, &o, FIRST), vec![Input::Reply { ask: 12, text: "Ada".into() }]);
    assert!(said_to(cx, &o, SECOND).is_empty(), "nothing was said to the other Thread of the same name: {:?}", said_to(cx, &o, SECOND));
    assert!(!waits(cx, &o, FIRST) && waits(cx, &o, SECOND), "the question that was answered is answered, and the other still waits for its own answer");
    assert_eq!(refused(cx, &o), None, "{:?}", refused(cx, &o));
}

#[gpui_kit::test]
fn words_sent_before_the_card_is_drawn_for_the_question_that_replaced_theirs_are_given_back_and_go_to_it_when_sent_again(cx: &mut TestAppContext) {
    fresh();
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, 0.0);
    begin(cx, &o, FIRST, "main", told(FIRST));
    begin(cx, &o, SECOND, "main", told(SECOND));
    asks_for_a_name(cx, &o, FIRST, 11);
    asks_for_a_name(cx, &o, SECOND, 21);
    show(cx, &o, FIRST);
    let before = ask_shown(cx, &o);
    type_on_card(cx, &o, "Ada");

    // The queue holds the question that is asked now and the open card has not been drawn again: it shows what the words were written beside, which is not asked any more.
    asks_again(cx, &o, FIRST, 11, 12);
    drawn_for(cx, &o, before.clone());
    click(cx, &o, "rail-send");
    assert!(said_to(cx, &o, FIRST).is_empty() && said_to(cx, &o, SECOND).is_empty(), "the words were for the question before: {:?} {:?}", said_to(cx, &o, FIRST), said_to(cx, &o, SECOND));
    assert!(voice(cx, &o).is_some(), "the person is told that they were not sent");
    assert!(waits(cx, &o, FIRST) && waits(cx, &o, SECOND), "the questions that are asked are still open");
    assert_ne!(ask_shown(cx, &o), before, "the card is drawn again with what is asked now");
    assert!(field_has_words(cx, &o), "and the words are in its field again, as they were written");
    assert_eq!(kept(cx, &o, FIRST).as_deref(), Some("Ada"));

    // The person has seen the question that is asked now: the next press sends them, once, to it.
    click(cx, &o, "rail-send");
    assert_eq!(said_to(cx, &o, FIRST), vec![Input::Reply { ask: 12, text: "Ada".into() }]);
    assert!(said_to(cx, &o, SECOND).is_empty() && waits(cx, &o, SECOND), "the other Thread of the same name has nothing said to it and still waits");
}

#[gpui_kit::test]
fn words_left_on_the_card_of_a_row_of_the_list_of_what_was_missed_stay_with_their_thread_and_its_row_goes_when_the_question_is_answered_elsewhere(cx: &mut TestAppContext) {
    fresh();
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, 0.0);
    // Two Threads in tabs of one name wait for a name while the window is away, and the two rows of the list read alike.
    begin(cx, &o, FIRST, "main", told(FIRST));
    begin(cx, &o, SECOND, "main", told(SECOND));
    asks_for_a_name(cx, &o, FIRST, 11);
    asks_for_a_name(cx, &o, SECOND, 21);
    open_list(cx, &o);
    assert_eq!(open_card_of(cx, &o), Some((None, AWAY)));
    assert_eq!(card_of(cx, &o).map(|card| card.runs.len()), Some(2), "a row for each Thread, though they are called alike");

    // The row of the second is pressed: its card is open, and the words begun on it are its own, whichever row was drawn first.
    let row = row_of(cx, &o, SECOND);
    press(cx, &o, RailEvent::OpenRun((None, AWAY), row));
    assert_eq!(open_card_of(cx, &o), Some((None, SECOND)), "the row opened the card of the Thread that it is of");
    type_on_card(cx, &o, "blue");

    // The list is asked for again before the words are sent: they wait where they were begun, and nothing has gone to either Thread.
    open_list(cx, &o);
    assert_eq!(open_card_of(cx, &o), Some((None, AWAY)));
    assert_eq!(kept(cx, &o, SECOND).as_deref(), Some("blue"), "the words are kept for the Thread that they were begun for");
    assert_eq!(kept(cx, &o, FIRST), None, "and are no part of the other's reply");
    assert!(said_to(cx, &o, FIRST).is_empty() && said_to(cx, &o, SECOND).is_empty(), "nothing is sent by going back to the list: {:?} {:?}", said_to(cx, &o, FIRST), said_to(cx, &o, SECOND));

    // The question of the second is answered in its own field while the list is open: the next list is made without it, and the card of the list is drawn again without its row.
    hear(cx, &o, SECOND, vec![Event::Answered { id: 21, label: None, ok: true }]);
    sync(cx, &o);
    refresh(cx, &o);
    assert_eq!(listed(cx, &o), vec![FIRST], "a question that was answered elsewhere is not on the list");
    assert_eq!(card_of(cx, &o).map(|card| card.runs.len()), Some(1), "and its row is not on the card that is open");
    assert_eq!(open_card_of(cx, &o), Some((None, AWAY)), "the card of the list stays, for the question that is left");

    // The card of the second, opened from its tile, has the words that were begun for it, and nothing was sent to either Thread.
    press(cx, &o, RailEvent::Pick((None, SECOND)));
    assert_eq!(open_card_of(cx, &o), Some((None, SECOND)));
    assert!(field_has_words(cx, &o), "its field has them");
    assert!(said_to(cx, &o, FIRST).is_empty() && said_to(cx, &o, SECOND).is_empty(), "{:?} {:?}", said_to(cx, &o, FIRST), said_to(cx, &o, SECOND));
    assert!(waits(cx, &o, FIRST), "the other Thread still waits for its own answer");
}

#[gpui_kit::test]
fn a_choice_pressed_on_a_card_drawn_before_its_thread_asked_again_in_the_same_words_goes_nowhere_and_the_next_press_goes_once(cx: &mut TestAppContext) {
    fresh();
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, 0.0);
    // Two Threads in tabs of one name ask which database, in the same words with the same choices.
    begin(cx, &o, FIRST, "main", told(FIRST));
    begin(cx, &o, SECOND, "main", told(SECOND));
    hear(cx, &o, FIRST, asks_which(11, false));
    says(cx, &o, FIRST, AgentState::Waiting, "Which database?");
    hear(cx, &o, SECOND, asks_which(21, false));
    says(cx, &o, SECOND, AgentState::Waiting, "Which database?");
    sync(cx, &o);
    show(cx, &o, FIRST);
    let before = ask_shown(cx, &o).expect("the card of a Thread that asks knows which ask it shows");

    // The first Thread has its question answered in its own field and asks again, in the same words with the same choices: the queue holds the ask that is asked now and the open card, which is what
    // the person looks at, has not been drawn again. The press is on a row of the question before, which is not asked any more: nothing goes to either Thread, and the person is told.
    asks_which_again(cx, &o, FIRST, 11, 12);
    drawn_for(cx, &o, Some(before.clone()));
    press(cx, &o, RailEvent::Answer((None, FIRST), 0));
    assert!(said_to(cx, &o, FIRST).is_empty() && said_to(cx, &o, SECOND).is_empty(), "the press was for the question before: {:?} {:?}", said_to(cx, &o, FIRST), said_to(cx, &o, SECOND));
    assert!(voice(cx, &o).is_some(), "the person is told that it was not sent");
    assert!(waits(cx, &o, FIRST) && waits(cx, &o, SECOND), "the questions that are asked are still open");

    // The card is drawn for the question that is asked now and the second row is pressed: it goes once, to that question, and to the Thread of the same name that did not ask it nothing goes.
    show(cx, &o, FIRST);
    assert_ne!(ask_shown(cx, &o), Some(before), "the card is drawn for the question that is asked now");
    press(cx, &o, RailEvent::Answer((None, FIRST), 1));
    assert_eq!(said_to(cx, &o, FIRST), vec![Input::Answer { ask: 12, choice: Some(1) }]);
    assert!(said_to(cx, &o, SECOND).is_empty() && waits(cx, &o, SECOND), "the other Thread of the same name has nothing said to it and still waits");
}

#[gpui_kit::test]
fn a_press_on_the_row_of_a_pane_in_the_group_of_its_agent_opens_that_pane_for_the_question_it_asks_now_and_leaves_the_words_of_the_agent(cx: &mut TestAppContext) {
    fresh();
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, 0.0);
    // One agent began two panes, in tabs of one name, and both of them ask which database in the same words with the same choices.
    begin(cx, &o, FIRST, "main", told(FIRST));
    begin(cx, &o, SECOND, "main", told(SECOND));
    begin(cx, &o, THIRD, "main", told(THIRD));
    for kid in [SECOND, THIRD] {
        o.shell.update(cx, |shell, cx| shell.local().update(cx, |workspace, _| workspace.began_by_for_test(kid, FIRST)));
    }
    hear(cx, &o, SECOND, asks_which(21, false));
    says(cx, &o, SECOND, AgentState::Waiting, "Which database?");
    hear(cx, &o, THIRD, asks_which(31, false));
    says(cx, &o, THIRD, AgentState::Waiting, "Which database?");
    sync(cx, &o);
    show(cx, &o, FIRST);
    type_on_card(cx, &o, "keep the old schema");
    let head = agent_at(cx, &o, &(None, FIRST));
    assert_eq!(rail::kin_of(&head).len(), 2, "the two panes stand under the agent that began them");
    assert!(!rail::is_expanded(&head.key), "and the group is folded");

    // The group is opened, as a press on its row does it: the card of the agent stays open, with what was written in it.
    rail::toggle_expanded(&head.key);
    press(cx, &o, RailEvent::Step(0));
    assert_eq!(open_card_of(cx, &o), Some((None, FIRST)), "opening the group takes the card nowhere");
    assert!(field_has_words(cx, &o), "and takes nothing of what was written");

    // The row of the second pane is pressed: its card opens for its own question, and not for the first pane's, which is asked in the same words.
    let (second_ask, third_ask) = o.shell.read_with(cx, |shell, _| (shell.ask_of(&(None, SECOND)), shell.ask_of(&(None, THIRD))));
    assert!(second_ask.is_some() && third_ask.is_some() && second_ask != third_ask, "two questions in the same words, and the queue has two");
    press(cx, &o, RailEvent::Pick((None, THIRD)));
    assert_eq!(open_card_of(cx, &o), Some((None, THIRD)), "the row of the second pane opens its card");
    assert_eq!(ask_shown(cx, &o), third_ask, "for its own question");
    assert_eq!(choices(cx, &o), Some((Some("Which database?".to_string()), vec!["Postgres".to_string(), "SQLite".to_string()])));

    // Back on the card of the agent: what was written is in its field, and nothing was sent to any of the three.
    press(cx, &o, RailEvent::Pick((None, FIRST)));
    assert_eq!(open_card_of(cx, &o), Some((None, FIRST)));
    assert!(field_has_words(cx, &o), "the words begun on the card of the agent are in its field again");
    assert_eq!(kept(cx, &o, FIRST).as_deref(), Some("keep the old schema"));
    assert!(said_to(cx, &o, FIRST).is_empty() && said_to(cx, &o, SECOND).is_empty() && said_to(cx, &o, THIRD).is_empty(), "nothing was sent by going from card to card");

    // The first pane has its question answered in its own field and asks again in the same words while the card of the agent is open: the card stays where it is, and so do its words.
    asks_which_again(cx, &o, SECOND, 21, 22);
    assert_eq!(open_card_of(cx, &o), Some((None, FIRST)), "a question of a pane in the group does not take the card");
    assert!(field_has_words(cx, &o), "or the words of its field");

    // The row of the first pane is pressed: its card is for the question that it asks now, a choice on it goes once to that question, and nothing goes to the other pane that asks the same.
    press(cx, &o, RailEvent::Pick((None, SECOND)));
    let now = o.shell.read_with(cx, |shell, _| shell.ask_of(&(None, SECOND)));
    assert_ne!(now, second_ask, "the pane asks again");
    assert_eq!(ask_shown(cx, &o), now, "and its card is for the question that is asked now");
    press(cx, &o, RailEvent::Answer((None, SECOND), 1));
    assert_eq!(said_to(cx, &o, SECOND), vec![Input::Answer { ask: 22, choice: Some(1) }]);
    assert!(said_to(cx, &o, THIRD).is_empty() && said_to(cx, &o, FIRST).is_empty(), "nothing was said to the others: {:?} {:?}", said_to(cx, &o, THIRD), said_to(cx, &o, FIRST));
    assert!(waits(cx, &o, THIRD), "the question of the other pane is still open");
}

/// The panes in order of their number: where Threads stand alike the list keeps the order that the rail has them in, which is not what a test is about.
fn sorted(panes: &[u32]) -> Vec<u32> {
    let mut panes = panes.to_vec();
    panes.sort_unstable();
    panes
}

#[gpui_kit::test]
fn ten_notices_are_one_row_for_each_thread_and_a_question_answered_and_asked_again_is_one_current_row_that_the_answer_goes_to_once(cx: &mut TestAppContext) {
    fresh();
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx, 0.0);
    // Ten Threads, each in a tab of its own: two ask, two fail, three finish, and three have nothing to tell (one works, one was looked at, and the last has said nothing).
    let (failed, finished, working, looked_at) = ([THIRD, 98], [99, 100, 101], 102, 103);
    for (at, pane) in [FIRST, SECOND, THIRD, 98, 99, 100, 101, 102, 103, 104].into_iter().enumerate() {
        begin(cx, &o, pane, &format!("Tab {at}"), told(pane));
    }
    hear(cx, &o, FIRST, asks_which(11, false));
    says(cx, &o, FIRST, AgentState::Waiting, "Which database?");
    sync(cx, &o);
    asks_for_a_name(cx, &o, SECOND, 21);
    for pane in failed {
        fails(cx, &o, pane, "it failed: out of money");
    }
    for pane in finished.into_iter().chain([looked_at]) {
        says(cx, &o, pane, AgentState::Working, "");
        hear(cx, &o, pane, vec![Event::Said { text: "All the tests pass.".into(), fresh: true }, Event::Done { how: How::Fine, words: "done".into(), secs: 5 }]);
        says(cx, &o, pane, AgentState::Done, "done");
    }
    says(cx, &o, working, AgentState::Working, "");
    o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.clear_status(looked_at, cx)));
    sync(cx, &o);

    let rows = listed(cx, &o);
    assert_eq!(rows.len(), 7, "a row for each Thread that has something to tell and none for the three that have not: {rows:?}");
    // How long a question has waited is told in whole seconds of the clock, so which of two questions is first is the queue's business (`waiting`) and no test of the list's.
    assert_eq!(sorted(&rows[..2]), vec![FIRST, SECOND], "the questions come first");
    assert_eq!(sorted(&rows[2..4]), vec![THIRD, 98], "then what failed");
    assert_eq!(sorted(&rows[4..]), vec![99, 100, 101], "then what finished");
    open_list(cx, &o);
    assert_eq!(open_card_of(cx, &o), Some((None, AWAY)));
    assert_eq!(card_of(cx, &o).map(|card| card.runs.len()), Some(7), "the card has a row for each");
    let first_row = row_of(cx, &o, FIRST);

    // The question of the first Thread is answered in its own field. What the server said last of it (that it waits) and the question told once more are late words of what is settled: no row comes of them.
    hear(cx, &o, FIRST, vec![Event::Answered { id: 11, label: None, ok: true }]);
    sync(cx, &o);
    hear(cx, &o, FIRST, asks_which(11, false));
    says(cx, &o, FIRST, AgentState::Waiting, "Which database?");
    sync(cx, &o);
    assert!(!waits(cx, &o, FIRST), "a question that was answered is not asked again by a late word of it");
    let rows = listed(cx, &o);
    assert!(rows.len() == 6 && rows[0] == SECOND && !rows.contains(&FIRST), "the question that was settled has no row: {rows:?}");

    // The Thread asks again, and what it asks now is a question of its own: one row for the Thread, among the questions that come first, and not the row that was drawn before.
    hear(cx, &o, FIRST, asks_which(12, false));
    says(cx, &o, FIRST, AgentState::Waiting, "Which database?");
    sync(cx, &o);
    refresh(cx, &o);
    let rows = listed(cx, &o);
    assert_eq!(rows.len(), 7);
    assert_eq!(sorted(&rows[..2]), vec![FIRST, SECOND], "the question asked now is one of the two that come first");
    assert_eq!(rows.iter().filter(|pane| **pane == FIRST).count(), 1, "one row for the Thread");
    let current = row_of(cx, &o, FIRST);
    assert_ne!(current, first_row, "it is not the row that was drawn for the question before");

    // A press on the row of the question before opens nothing, and the person is told that the row is not what it was.
    let_the_voice_go(cx, &o);
    press(cx, &o, RailEvent::OpenRun((None, AWAY), first_row));
    assert!(voice(cx, &o).is_some_and(|said| said.contains(&crate::while_away::changed_words())), "the person is told that the row changed");
    assert_eq!(open_card_of(cx, &o), Some((None, AWAY)), "the list stays where it is");
    assert!(said_to(cx, &o, FIRST).is_empty() && waits(cx, &o, FIRST), "nothing was said to the Thread or settled");

    // The row as it is now brings the card of the Thread for the question that it asks now, and a choice on it goes once, to that question.
    press(cx, &o, RailEvent::OpenRun((None, AWAY), current));
    assert_eq!(open_card_of(cx, &o), Some((None, FIRST)));
    let asked_now = o.shell.read_with(cx, |shell, _| shell.ask_of(&(None, FIRST)));
    assert!(asked_now.is_some() && ask_shown(cx, &o) == asked_now, "the card is for the question that is asked now");
    press(cx, &o, RailEvent::Answer((None, FIRST), 1));
    assert_eq!(said_to(cx, &o, FIRST), vec![Input::Answer { ask: 12, choice: Some(1) }], "it goes once, to the question that is asked now");

    // Back on the list: the Thread that was answered has no row, the other question has its own, and nothing was said to any other Thread.
    open_list(cx, &o);
    assert_eq!(open_card_of(cx, &o), Some((None, AWAY)));
    let rows = listed(cx, &o);
    assert!(rows.len() == 6 && rows[0] == SECOND && !rows.contains(&FIRST), "{rows:?}");
    assert_eq!(card_of(cx, &o).map(|card| card.runs.len()), Some(6));
    assert!(waits(cx, &o, SECOND) && !waits(cx, &o, FIRST));
    for pane in [SECOND, THIRD, 98, 99, 100, 101, 102, 103, 104] {
        assert!(said_to(cx, &o, pane).is_empty(), "nothing was said to pane {pane}: {:?}", said_to(cx, &o, pane));
    }
}

#[gpui_kit::test]
fn a_reply_that_the_pane_cannot_take_stays_in_the_card_and_the_window_says_so_without_a_mark_of_fault(cx: &mut TestAppContext) {
    fresh();
    let o = opened(cx, 0.0);
    begin(cx, &o, FIRST, "Alpha", told(FIRST));
    refresh(cx, &o);
    let agent = agent_at(cx, &o, &(None, FIRST));
    assert!(offered::offer(&agent, crate::rail::draft::Reply::new("use the small model", 3)), "the card has words to hand over");
    let (handoff, reply) = offered::take_offer(&agent.key).expect("what was offered is there to be taken");

    // The pane is closed by the time that the window comes to bring the words to its Thread.
    let gone = 4000;
    let taken = o
        .handle
        .update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.carry_card_reply(gone, handoff, reply.text(), window, cx))))
        .expect("the window is open");
    assert!(taken == crate::chat_ui::card_reply::Taken::No, "a pane that is not there takes nothing");
    assert_eq!(kept_at(cx, &o, &agent.key).as_deref(), Some("use the small model"), "the words are in the card as they were");
    let said = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).note_in_front_for_test());
    assert!(said.is_some_and(|(words, fault)| !words.is_empty() && !fault), "the window says that they are still there, and it is no fault");
    assert!(said_to(cx, &o, FIRST).is_empty(), "nothing was sent to the Thread");
}

#[gpui_kit::test]
fn words_that_did_not_get_to_their_thread_are_back_in_its_field_through_a_refresh_and_the_list_and_go_once_when_sent_again(cx: &mut TestAppContext) {
    fresh();
    // The link is not pretended up: no server is there, and what is said to a Thread does not get to it.
    let o = opened(cx, 0.0);
    // Two Threads in tabs of one name wait for a name while the window is away, and the two rows of the list read alike.
    begin(cx, &o, FIRST, "main", told(FIRST));
    begin(cx, &o, SECOND, "main", told(SECOND));
    asks_for_a_name(cx, &o, FIRST, 11);
    asks_for_a_name(cx, &o, SECOND, 21);
    open_list(cx, &o);
    let row = row_of(cx, &o, SECOND);
    press(cx, &o, RailEvent::OpenRun((None, AWAY), row));
    assert_eq!(open_card_of(cx, &o), Some((None, SECOND)), "the row opened the card of the Thread that it is of");
    type_on_card(cx, &o, "Ada");

    // The words are sent and do not get there: one try was made, at the question of this card, and nothing is settled. The person is told, and the words are in the field again and kept for the
    // Thread that they were written for, and for no other.
    click(cx, &o, "rail-send");
    assert_eq!(said_to(cx, &o, SECOND), vec![Input::Reply { ask: 21, text: "Ada".into() }], "one try, at the question of this card");
    assert!(said_to(cx, &o, FIRST).is_empty(), "nothing was said to the other Thread: {:?}", said_to(cx, &o, FIRST));
    assert!(waits(cx, &o, SECOND) && waits(cx, &o, FIRST), "nothing was settled: both questions are still open");
    assert!(voice(cx, &o).is_some(), "the person is told that they did not go");
    assert_eq!(open_card_of(cx, &o), Some((None, SECOND)), "the card stays, for another try");
    assert!(field_has_words(cx, &o), "the words are in its field again");
    assert_eq!(kept(cx, &o, SECOND).as_deref(), Some("Ada"));
    assert_eq!(kept(cx, &o, FIRST), None, "and are no part of the reply of the Thread that reads alike");

    // The rail is put in order again, as every look at it does, and the list is asked for and left again: the words stay where they were, and the row of the Thread has them back in its field.
    let_the_voice_go(cx, &o);
    refresh(cx, &o);
    refresh(cx, &o);
    assert!(field_has_words(cx, &o), "a refresh takes nothing out of the field");
    open_list(cx, &o);
    assert_eq!(open_card_of(cx, &o), Some((None, AWAY)));
    assert_eq!(kept(cx, &o, SECOND).as_deref(), Some("Ada"), "the list is no place where words are lost");
    let row = row_of(cx, &o, SECOND);
    press(cx, &o, RailEvent::OpenRun((None, AWAY), row));
    assert_eq!(open_card_of(cx, &o), Some((None, SECOND)));
    assert!(field_has_words(cx, &o), "the row of the Thread brings its words back");

    // The card of the Thread that reads alike has nothing in its field: the words were written for the other.
    press(cx, &o, RailEvent::Pick((None, FIRST)));
    assert_eq!(open_card_of(cx, &o), Some((None, FIRST)));
    assert!(!field_has_words(cx, &o), "the words were written for the other Thread");
    press(cx, &o, RailEvent::Pick((None, SECOND)));
    assert!(field_has_words(cx, &o), "and are in the field of their own card when it is open again");
    assert!(
        said_to(cx, &o, FIRST).is_empty() && said_to(cx, &o, SECOND).len() == 1,
        "going from card to card and to the list sends nothing: {:?} {:?}",
        said_to(cx, &o, FIRST),
        said_to(cx, &o, SECOND)
    );

    // The link is back and the person sends them again: they go, once, as the answer to the question of this Thread, and nothing goes to the other.
    let _link = crate::terminal::pretend_link_up();
    click(cx, &o, "rail-send");
    let tries = said_to(cx, &o, SECOND);
    assert!(tries.len() == 2 && tries.iter().all(|said| *said == Input::Reply { ask: 21, text: "Ada".into() }), "the try that did not get there and the one that did: {tries:?}");
    assert!(!waits(cx, &o, SECOND), "the question that was answered is answered");
    assert!(waits(cx, &o, FIRST) && said_to(cx, &o, FIRST).is_empty(), "the other Thread still waits for its own answer and was told nothing: {:?}", said_to(cx, &o, FIRST));
    assert_eq!(kept(cx, &o, SECOND), None, "what went is not kept to go again");
    assert_eq!(refused(cx, &o), None, "the queue took the one answer and refused none: {:?}", refused(cx, &o));
}

#[gpui_kit::test]
fn words_that_did_not_get_through_are_let_go_of_once_their_thread_asks_again_and_go_once_to_the_new_question_when_sent_again(cx: &mut TestAppContext) {
    fresh();
    let o = opened(cx, 0.0);
    // Two Threads in tabs of one name ask for a name in the same words.
    begin(cx, &o, FIRST, "main", told(FIRST));
    begin(cx, &o, SECOND, "main", told(SECOND));
    asks_for_a_name(cx, &o, FIRST, 11);
    asks_for_a_name(cx, &o, SECOND, 21);
    show(cx, &o, FIRST);
    let before = ask_shown(cx, &o);
    type_on_card(cx, &o, "Ada");

    // The words are sent and the link is down: they are in the field again, and the question that they were for is still open.
    click(cx, &o, "rail-send");
    assert_eq!(said_to(cx, &o, FIRST), vec![Input::Reply { ask: 11, text: "Ada".into() }], "one try, at the question of this card");
    assert!(field_has_words(cx, &o) && waits(cx, &o, FIRST), "the words are in the field and the question is open");

    // While they wait, the Thread has its question answered in its own field and asks again in the same words.
    asks_again(cx, &o, FIRST, 11, 12);
    assert_ne!(ask_shown(cx, &o), before, "the card is drawn for the question that is asked now");
    assert!(field_has_words(cx, &o) && waits(cx, &o, FIRST), "the words wait, and the question that is asked now is open");

    // The link is back. The first press is for the question before and goes nowhere: the words are still in the field, and nothing is settled.
    let _link = crate::terminal::pretend_link_up();
    click(cx, &o, "rail-send");
    assert_eq!(said_to(cx, &o, FIRST).len(), 1, "the words were for the question before: {:?}", said_to(cx, &o, FIRST));
    assert!(field_has_words(cx, &o) && waits(cx, &o, FIRST), "they are still in the field, and the question is still open");
    assert_eq!(kept(cx, &o, FIRST).as_deref(), Some("Ada"));

    // The next press is the person's, who has seen the question that is asked now: the words go once, as the answer to it, and nothing goes to the Thread of the same name.
    click(cx, &o, "rail-send");
    assert_eq!(
        said_to(cx, &o, FIRST),
        vec![Input::Reply { ask: 11, text: "Ada".into() }, Input::Reply { ask: 12, text: "Ada".into() }],
        "the try that did not get there, and the one that did, to the question that is asked now"
    );
    assert!(!waits(cx, &o, FIRST), "the question that was answered is answered");
    assert!(waits(cx, &o, SECOND) && said_to(cx, &o, SECOND).is_empty(), "the other Thread still waits for its own answer and was told nothing: {:?}", said_to(cx, &o, SECOND));
    assert_eq!(refused(cx, &o), None, "{:?}", refused(cx, &o));
}

#[gpui_kit::test]
fn words_that_did_not_get_through_are_not_sent_to_a_question_that_was_answered_meanwhile_and_the_next_press_sends_them_as_a_message(cx: &mut TestAppContext) {
    fresh();
    let o = opened(cx, 0.0);
    begin(cx, &o, FIRST, "main", told(FIRST));
    asks_for_a_name(cx, &o, FIRST, 11);
    show(cx, &o, FIRST);
    type_on_card(cx, &o, "Ada");
    click(cx, &o, "rail-send");
    assert_eq!(said_to(cx, &o, FIRST), vec![Input::Reply { ask: 11, text: "Ada".into() }], "one try, at the question of this card");
    assert!(field_has_words(cx, &o) && waits(cx, &o, FIRST), "the words are in the field and the question is open");

    // While they wait, the question is answered in the Thread's own field, and nothing is asked now: it is not offered on the list any more.
    hear(cx, &o, FIRST, vec![Event::Answered { id: 11, label: None, ok: true }]);
    sync(cx, &o);
    refresh(cx, &o);
    assert!(!waits(cx, &o, FIRST), "the question is settled");
    assert!(!listed(cx, &o).contains(&FIRST), "and the list does not offer it: {:?}", listed(cx, &o));
    assert!(field_has_words(cx, &o), "the words are still in the field");
    assert_eq!(kept(cx, &o, FIRST).as_deref(), Some("Ada"));

    // The link is back. The first press is for the question that was settled: no second answer goes to it, and the words stay.
    let _link = crate::terminal::pretend_link_up();
    click(cx, &o, "rail-send");
    assert_eq!(said_to(cx, &o, FIRST).len(), 1, "no second answer to a question that was answered: {:?}", said_to(cx, &o, FIRST));
    assert!(field_has_words(cx, &o), "the words are still in the field");

    // The next press is the person's, who has seen that nothing is asked: the words go once, as the message they are, and nothing refuses it.
    click(cx, &o, "rail-send");
    let said = said_to(cx, &o, FIRST);
    assert!(matches!(said.as_slice(), [Input::Reply { ask: 11, .. }, Input::Say { text, .. }] if text == "Ada"), "the try that did not get there and then one message: {said:?}");
    assert_eq!(refused(cx, &o), None, "the queue was asked for no answer: {:?}", refused(cx, &o));
    assert_eq!(kept(cx, &o, FIRST), None, "what went is not kept to go again");
}
