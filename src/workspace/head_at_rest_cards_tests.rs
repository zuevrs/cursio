//! The head of a pane at rest is one rule for every card. `AtRest::of` (`pane_view.rs`) says that the head is drawn while the pointer is on it and, at rest,
//! only for what asks the person for something, and it reads the state of the pane and never the card the pane is of. This file walks every state that rule
//! has (`rows`) with a Thread of EACH card of the registry (`VendorId::ALL`: the eight that keep sessions, which are the `Product`s, and the five that do
//! not) and holds the head of each to the same table. A head that stays where another of the same state clears would be a card that the rule reads, and none
//! does: a Thread that seems to keep its head longer than the next is in a state that asks. A stop at a limit is not one any more (his A1028, the form answer
//! `chip_only`: nothing is broken at a limit, so only its chip, the word `Limit`, stays at rest and the tile and the name come with the pointer, as for a pane at work).
//!
//! The table has one column that is a decision, `at_rest`. The person's answer to "which states keep the head" is a flip of the `at_rest` of the rows that
//! the answer names (and of the rule itself, `AtRest::of`): nothing else in this file is touched. Which states there are is not a decision: the looks of a dot,
//! the chips of state and the fields of `Asks` are named in full below, so one that is added has to be given a row before this compiles.
//!
//! Nothing here starts an agent: the Thread is told what a session would tell it (`Terminal::hears`) and the pane is told what the server would say of it
//! (`PaneStatus`), as the sibling window tests do. The window is GPUI's test platform, and GPUI's own account of whether a part is drawn (`test_support`) is
//! what is read, for the place of the pointer is the only other thing that decides it.
use super::limit_continue_window_tests::{LIMIT, PANE, Scene, at_its_failure_after, settle};
use super::pane_view::{Asks, AtRest, Stand};
use super::*;
use crate::chat::{AskKind, Event, How};
use crate::mark::Status;
use crate::notices::Notice;
use crate::vendors::VendorId;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, ElementId, InputEvent as _, TestAppContext};
use std::sync::Arc;
use std::time::Duration;

/// A failure that is no limit: a refusal of the agent's provider.
const REFUSED: &str = "Error: the provider refused the request";

/// A limit whose words give a time that the window reads (`limit_resume::said_reset`), so the window tells of its reset once when it has passed.
const LIMIT_WITH_TIME: &str = LIMIT;

/// A limit whose words say when in a form that the window does not read (`try again in`, `resets in` and `retry after` are among the forms it knows, and `try again later after` is
/// not): it is a limit by its words (`accounts::is_rate_limit_error`) and the reset is not known.
const LIMIT_NO_TIME: &str = "Rate limit reached. Try again later after 6s";

/// The buttons of a head that the head of a plain pane has, which are the pointer's.
const BUTTONS: [&str; 3] = ["pane-move", "pane-close", "pane-split-right"];

/// One card of the registry, as a Thread of it is told.
#[derive(Clone, Copy)]
struct Card {
    /// What its card calls it: what a Thread of it says it is (`Event::Hello`), and what its head is headed with.
    who: &'static str,
    /// The slug its card gives it: what the server calls it in the word it says of a pane.
    key: &'static str,
}

fn cards() -> Vec<Card> {
    VendorId::ALL.iter().map(|id| Card { who: id.spec().display_name, key: id.spec().key }).collect()
}

/// What a Thread is told for a state, and what is done to its window to bring the state about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Told {
    /// Its last turn ended well, and the person has read it.
    Idle,
    /// Its last turn ended well while the person was in another tab, and nobody has looked at it yet.
    Unseen,
    /// A turn is at work.
    Working,
    /// The person stopped the turn.
    Stopped,
    /// The agent stopped to ask the person to allow something.
    Asks,
    /// The turn ended in a failure, in these words.
    Failed(&'static str),
    /// The computer that the pane is on has not answered for a few seconds.
    NoAnswer,
    /// The agent was let go of while the Thread was quiet.
    Asleep,
    /// A problem is in the pane's list of notices.
    Notice,
    /// The program of the pane ended.
    Ended,
    /// A menu of the head is open.
    Open,
    /// Not made in a window here, and why: the rule's own table is asked of it and no window is.
    NotHere(&'static str),
}

/// A state of the rule, as `AtRest::of` is asked of it and as a window is brought to it.
struct Row {
    /// What the state is, in words, for the line of a row that fails.
    state: &'static str,
    /// How a Thread's window is brought to it: one way, or more where one state is told in words that differ (a limit with a time that the window reads and one without) and is
    /// ONE state to the rule, so that one answer of the person is one row.
    told: &'static [Told],
    /// The state as the rule is given it.
    asks: Asks,
    /// THE DECISION: whether the tile and the name of the head stay drawn at rest in this state, for every card alike.
    at_rest: bool,
}

/// The rows. A note in the list of notices and an open menu stay in a window whatever is told after them, so they are the last two (`the_states_that_a_window_keeps_come_last`).
fn rows() -> Vec<Row> {
    let row = |state: &'static str, told: &'static [Told], asks: Asks, at_rest: bool| Row { state, told, asks, at_rest };
    vec![
        row("its last turn ended well and the person has read it", &[Told::Idle], Asks::default(), false),
        row("its last turn ended well while the person was elsewhere and nobody has looked", &[Told::Unseen], Asks { dot: Some(Status::Unseen), ..Default::default() }, false),
        row("a turn is at work", &[Told::Working], Asks { dot: Some(Status::Working), ..Default::default() }, false),
        row("the person stopped the turn", &[Told::Stopped], Asks { chip: Some(Stand::Stopped), ..Default::default() }, false),
        row("it asks the person to allow something", &[Told::Asks], Asks { dot: Some(Status::Needs), chip: Some(Stand::Needs), ..Default::default() }, true),
        row("its turn failed", &[Told::Failed(REFUSED)], Asks { dot: Some(Status::Failed), chip: Some(Stand::Failed), ..Default::default() }, true),
        // The one row of a limit: the words that Droid said (`Try again later after 6s`, which the window reads no time from) and the words of Claude Code (`resets in 2h`, which it does)
        // are one state to the rule, so what the person answers of a limit is this row.
        row(
            "its turn stopped at a limit",
            &[Told::Failed(LIMIT_NO_TIME), Told::Failed(LIMIT_WITH_TIME)],
            Asks { dot: Some(Status::Limit), chip: Some(Stand::Limit), ..Default::default() },
            // Mended to the new fact (his A1028, `chip_only`): the tile and the name are the pointer's at a limit, as at work, and the chip stays (`a_limit_stays_drawn_at_rest...`).
            false,
        ),
        row("the computer it is on does not answer", &[Told::NoAnswer], Asks { chip: Some(Stand::Link), ..Default::default() }, true),
        row("its agent was let go of while it was quiet", &[Told::Asleep], Asks { asleep: true, ..Default::default() }, true),
        row("its program ended", &[Told::Ended], Asks { ended: true, ..Default::default() }, true),
        row(
            "its other form is on its way",
            &[Told::NotHere("starting the other form of a pane runs a program, which no window test of this kind does; the switch has its own walk in `switch_states_tests.rs`")],
            Asks { switching: true, ..Default::default() },
            true,
        ),
        row("a problem is in its notices", &[Told::Notice], Asks { notices: 1, ..Default::default() }, true),
        row("a menu of its head is open", &[Told::Open], Asks { open: true, ..Default::default() }, true),
    ]
}

/// The events that bring a Thread of `card` to a state: what a session would tell it.
fn events(card: Card, project: &str, told: Told) -> Vec<Event> {
    let user = || Event::User { text: "Now the tests".into(), queued: false, files: Vec::new() };
    let said = || Event::Said { text: "Running them.".into(), fresh: true };
    let ended = |how: How, words: &str| Event::Done { how, words: words.into(), secs: 1 };
    let ask = Event::Ask { id: 1, what: AskKind::Permission, title: "Run the tests?".into(), details: Vec::new(), offers: vec!["Allow".into(), "Deny".into()], shape: Default::default() };
    let mut told_all = vec![Event::Reset, Event::Hello { who: card.who.into(), cwd: project.into(), ready: true, session: Some(format!("head-at-rest-{}", card.key)) }];
    match told {
        Told::Working => told_all.extend([user(), Event::Started]),
        Told::Asks => told_all.extend([user(), Event::Started, ask]),
        Told::Failed(words) => told_all.extend([user(), said(), Event::Started, ended(How::Failed, words)]),
        Told::Stopped => told_all.extend([user(), Event::Started, ended(How::Stopped, "stopped")]),
        Told::Asleep => told_all.extend([Event::Wakeable { can: true }, user(), said(), ended(How::Fine, "done"), Event::Asleep { on: true }]),
        Told::Idle | Told::Unseen | Told::NoAnswer | Told::Notice | Told::Ended | Told::Open | Told::NotHere(_) => told_all.extend([user(), said(), ended(How::Fine, "done")]),
    }
    told_all
}

/// What the server would say of the pane for a state: how the agent in it stands, and the words it ended with.
fn server_says(card: Card, told: Told) -> Option<PaneStatus> {
    let status = |state, message: Option<&str>| {
        Some(PaneStatus {
            state,
            message: message.map(str::to_string),
            serial: 1,
            task: None,
            activity: None,
            agent: Some(card.key.to_string()),
            subagents: Vec::new(),
            session: None,
            doing: None,
        })
    };
    match told {
        Told::Working => status(AgentState::Working, None),
        Told::Asks => status(AgentState::Waiting, Some("Run the tests?")),
        Told::Failed(words) => status(AgentState::Error, Some(words)),
        // A program that ended says nothing more.
        Told::Ended => None,
        Told::Idle | Told::Unseen | Told::Stopped | Told::NoAnswer | Told::Asleep | Told::Notice | Told::Open | Told::NotHere(_) => status(AgentState::Done, Some("done")),
    }
}

/// Brings the window of the Thread to a state, for a card: what a session would tell it, what the server would say of the pane, and what the window keeps itself
/// (a flag, a note, a menu). What an earlier state left that no event takes away is put back first. Then the window draws.
fn put(cx: &mut TestAppContext, scene: &Scene, card: Card, told: Told) {
    let project = scene._home.project().to_string_lossy().into_owned();
    let said = events(card, &project, told);
    let status = server_says(card, told);
    cx.update(|cx| {
        scene.ws.update(cx, |ws, cx| {
            ws.session.set_no_answer_for_test(told == Told::NoAnswer);
            if let Some(pane) = ws.panes.get_mut(&PANE) {
                pane.attention = told == Told::Unseen;
            }
            let terminal = ws.panes[&PANE].terminal.clone();
            terminal.update(cx, |terminal, cx| {
                terminal.exited = (told == Told::Ended).then_some(0);
                terminal.hears(&said, cx);
                terminal.status = status;
                cx.notify();
            });
            if told == Told::Notice {
                let _ = ws.tell_notice(Notice::problem("docs did not start. Continuing without it.").about(PANE, "thread", card.key), cx);
            }
            cx.notify();
        });
    });
    if told == Told::Open {
        cx.update_window(scene.handle, |_, window, cx| {
            scene.ws.update(cx, |ws, cx| ws.open_head_menu(PANE, gpui_kit::point(gpui_kit::px(200.0), gpui_kit::px(120.0)), window, cx))
        })
        .expect("the window is open");
    }
    settle(cx, scene.handle);
}

/// The pointer is at this point of the window, as a hand puts it, and the frames after it are drawn (what a head draws is decided by where the pointer is).
fn point_at(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let _ = window.dispatch_event(
            gpui_kit::MouseMoveEvent { position: gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y)), pressed_button: None, modifiers: Default::default() }.to_platform_input(),
            cx,
        );
        window.render_frame(cx);
    })
    .expect("the window is open");
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// A point of the body of the pane, well under its head.
fn in_the_body_of(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (f32, f32) {
    let rect = cx.update(|cx| workspace.read(cx).layout.rect_of(PANE)).expect("the pane is drawn");
    (rect.x + rect.w / 2.0, rect.y + rect.h - 60.0)
}

/// Whether GPUI draws a part of the head that is a part of its own (the tile, the name): not clear, not hidden, and with a box.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, id: (&'static str, PaneId)) -> bool {
    cx.update_window(handle, |_, window, _| window.try_find(id).map(|part| part.visible()))
        .expect("the window is open")
        .unwrap_or_else(|| panic!("{id:?} is not in the window"))
}

/// Whether the head's chip of state is drawn while the pointer is away: `Some(drawn)`, or none where the head has no chip (a pane that ended well has none).
fn chip_drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Option<bool> {
    cx.update_window(handle, |_, window, _| window.try_find(("pane-state", PANE)).map(|part| part.visible())).expect("the window is open")
}

/// What GPUI says of the picture of a button that comes with the head: `Some(drawn)`, or none where the button has no group to wait for (it is held open).
fn picture(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &'static str) -> Option<bool> {
    let id = ElementId::NamedChild(Arc::new(ElementId::from((name, PANE))), "picture".into());
    cx.update_window(handle, |_, window, _| window.try_find(id).map(|part| part.visible())).expect("the window is open")
}

/// The tile and the name of the head, drawn or not, and the pictures of its buttons.
fn head(cx: &mut TestAppContext, handle: AnyWindowHandle) -> (bool, bool, Vec<(&'static str, Option<bool>)>) {
    let buttons = BUTTONS.iter().copied().map(|name| (name, picture(cx, handle, name))).collect();
    (drawn(cx, handle, ("pane-head-tile", PANE)), drawn(cx, handle, ("pane-drag", PANE)), buttons)
}

fn words(drawn: bool) -> &'static str {
    if drawn { "drawn" } else { "clear" }
}

/// A window of a Thread of this card: its pane is the one that the walk puts in each state.
fn window_of(cx: &mut TestAppContext, card: Card) -> Scene {
    at_its_failure_after(cx, &format!("head-at-rest-{}", card.key), card.who, &[(card.who, crate::testkit::PROGRAM_HERE)], false, None, REFUSED)
}

#[test]
fn the_rule_gives_each_state_of_the_table_the_answer_the_table_gives() {
    for row in rows() {
        assert_eq!(AtRest::of(row.asks).who, row.at_rest, "{}: the tile and the name of the head at rest", row.state);
    }
}

/// What each look of a dot is called. A look that is added to `Status` is not named here, and this does not compile until it is: then a row is owed for it.
fn dot_name(dot: Status) -> &'static str {
    match dot {
        Status::Needs => "a dot that waits",
        Status::Failed => "a dot that failed",
        Status::Limit => "a dot that stopped at a limit",
        Status::Unseen => "an answer that nobody has looked at",
        Status::Working => "a pane at work",
    }
}

/// The same for the chip of state in the head.
fn chip_name(chip: Stand) -> &'static str {
    match chip {
        Stand::Needs => "the chip of a pane that waits",
        Stand::Failed => "the chip of a pane that failed",
        Stand::Limit => "the chip of a limit",
        Stand::Link => "the chip of a computer that does not answer",
        Stand::Stopped => "the chip of a chat that was stopped",
    }
}

#[test]
fn every_look_and_every_field_of_what_the_rule_is_given_has_a_row() {
    let rows = rows();
    for dot in [Status::Needs, Status::Failed, Status::Limit, Status::Unseen, Status::Working] {
        assert!(rows.iter().any(|row| row.asks.dot == Some(dot)), "{}: no row is about it", dot_name(dot));
    }
    for chip in [Stand::Needs, Stand::Failed, Stand::Limit, Stand::Link, Stand::Stopped] {
        assert!(rows.iter().any(|row| row.asks.chip == Some(chip)), "{}: no row is about it", chip_name(chip));
    }
    // Every field of `Asks` is named: one that is added makes this not compile, and a row is owed for it.
    let Asks { dot: _, chip: _, asleep: _, notices: _, ended: _, switching: _, open: _ } = Asks::default();
    assert!(rows.iter().any(|row| row.asks.asleep), "no row is about a Thread that sleeps");
    assert!(rows.iter().any(|row| row.asks.notices > 0), "no row is about a problem in the notices");
    assert!(rows.iter().any(|row| row.asks.ended), "no row is about a pane that ended");
    assert!(rows.iter().any(|row| row.asks.switching), "no row is about a pane that is being switched");
    assert!(rows.iter().any(|row| row.asks.open), "no row is about a head that is held open");
}

#[test]
fn a_state_that_no_window_makes_here_says_why_in_words_and_the_list_of_them_only_shrinks() {
    let not_here: Vec<&str> = rows().iter().flat_map(|row| row.told.iter()).filter_map(|told| if let Told::NotHere(why) = told { Some(*why) } else { None }).collect();
    assert!(not_here.len() <= 1, "the states that the walk cannot bring a window to are one, and only shrink: {not_here:?}");
    for why in not_here {
        assert!(why.split_whitespace().count() >= 8, "a state that is not made says why in words: {why:?}");
    }
}

#[test]
fn the_states_that_a_window_keeps_come_last() {
    // A note in the list of notices and an open menu stay in a window whatever is told next, so the walk puts them after every state that does not.
    let rows = rows();
    let kept = |row: &Row| row.told.iter().any(|told| matches!(told, Told::Notice | Told::Open));
    let first = rows.iter().position(kept).expect("a row for each");
    assert!(rows[first..].iter().all(kept), "the rows that stay in a window come after every row that does not");
}

#[gpui_kit::test]
fn the_head_of_a_thread_is_drawn_at_rest_for_the_same_states_whichever_card_it_is_of(cx: &mut TestAppContext) {
    let rows = rows();
    let mut broken: Vec<String> = Vec::new();
    for card in cards() {
        let scene = window_of(cx, card);
        let away = in_the_body_of(cx, &scene.ws);
        for row in &rows {
            for &told in row.told.iter().filter(|told| !matches!(told, Told::NotHere(_))) {
                put(cx, &scene, card, told);
                point_at(cx, scene.handle, away);
                let (tile, name, buttons) = head(cx, scene.handle);
                // Where a state is told in more than one way, the line says which.
                let state = if row.told.len() > 1 { format!("{} (told as {told:?})", row.state) } else { row.state.to_string() };
                if tile != row.at_rest || name != row.at_rest {
                    broken.push(format!("{}, {state}: at rest the tile is {} and the name is {}, and the table says {}", card.who, words(tile), words(name), words(row.at_rest)));
                }
                if buttons.iter().any(|(_, picture)| *picture == Some(true)) {
                    broken.push(format!("{}, {state}: a button of the head is drawn at rest, and the buttons are the pointer's: {buttons:?}", card.who));
                }
            }
        }
        cx.update_window(scene.handle, |_, window, _| window.remove_window()).ok();
        cx.run_until_parked();
    }
    assert!(broken.is_empty(), "the head at rest is the table's for every card, and these are not:\n{}", broken.join("\n"));
}

/// How long goes by in the test after the words of Droid, `Try again later after 6s`: twenty times the six seconds. Not hours: the executor's clock is stepped from one due
/// timer to the next, so a span costs the test's own time in proportion to its length (three hours were three minutes for the thirteen windows).
const A_WHILE: Duration = Duration::from_secs(120);

/// A limit does not end by itself: `Status::of_stop` and `rail::stopped_at_limit` read no clock, so the chip of a Thread that stopped at one is still drawn at rest
/// after the time that its words name has gone by, and stays so until the agent says something new or the person types in the pane (`Terminal::acknowledge`). The tile and the name
/// are the pointer's at a limit (his A1028, `chip_only`), before the time and after it.
/// The words of Droid, `Try again later after 6s`, are none of the forms that the window reads a reset from (`limit_resume::said_reset`), so for them it waits for
/// nothing and tells the person nothing when the time is up, whatever the person has set (`limit_go_on`). Where the window does read a reset it tells of it once, and
/// goes on by itself for a person who turned `limit_go_on` on: that depends on the wall clock, which a window test does not move, and it is not walked here.
/// A Thread that ended well is the control: the same time leaves its head as clear as it found it, with no chip at all.
/// This pins what is. Whether a limit should end when its time has come is not a thing that a test can say.
#[gpui_kit::test]
fn a_limit_stays_drawn_at_rest_after_the_time_it_names_has_passed(cx: &mut TestAppContext) {
    let mut broken: Vec<String> = Vec::new();
    for card in cards() {
        let scene = window_of(cx, card);
        let away = in_the_body_of(cx, &scene.ws);
        // The limit, and a turn that ended well beside it: the time changes nothing for the one, and the other is the control that it does not draw a head by itself.
        for (told, chip_at_rest) in [(Told::Failed(LIMIT_NO_TIME), Some(true)), (Told::Idle, None)] {
            put(cx, &scene, card, told);
            point_at(cx, scene.handle, away);
            let (tile, name, _) = head(cx, scene.handle);
            let chip = chip_drawn(cx, scene.handle);
            time_passes(cx, scene.handle);
            point_at(cx, scene.handle, away);
            let (later_tile, later_name, _) = head(cx, scene.handle);
            let later_chip = chip_drawn(cx, scene.handle);
            if [tile, name, later_tile, later_name] != [false; 4] || chip != chip_at_rest || later_chip != chip_at_rest {
                broken.push(format!(
                    "{}, {told:?}: the tile and the name are {} / {} at once and {} / {} after {A_WHILE:?} and should be clear both times; the chip is {chip:?} and then {later_chip:?}, and should be {chip_at_rest:?} both times",
                    card.who,
                    words(tile),
                    words(name),
                    words(later_tile),
                    words(later_name),
                ));
            }
        }
        cx.update_window(scene.handle, |_, window, _| window.remove_window()).ok();
        cx.run_until_parked();
    }
    assert!(broken.is_empty(), "the chip of a limit is drawn at rest and goes on being drawn after its time, the tile and the name are the pointer's:\n{}", broken.join("\n"));
}

/// `A_WHILE` goes by as the window's clocks tell it: the executor's, which every timer of the window waits on, and the motion clock.
fn time_passes(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.executor().advance_clock(A_WHILE);
    crate::widgets::advance_clock(A_WHILE);
    settle(cx, handle);
}
