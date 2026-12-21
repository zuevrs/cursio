//! The list of what happened while the window was away, over stand-in Threads: who is in it and in which order, that a Thread is one row whatever its pane, what a press on a row does and
//! what it does not do (it never answers a question, never types a word, and a row whose Thread moved on after it was drawn is not acted on), and what leaves the list (what was looked at,
//! what was answered elsewhere, a Thread that was begun again, what is muted). The shell is GPUI's test platform over a session that is closed and the window is said to be away; the panes
//! are stand-ins whose program tells what an agent tells and whose server says how the agent is. Nothing is started and no real agent is asked.
//!
//! What a native window shows of the card (its look, the keyboard on it) is not in reach of these: it is the script of the minis (`while_away.txt`).

use super::*;
use crate::chat::{AskKind, Detail, Event, How, Input as Sent, Shape};
use crate::config::{Config, State};
use crate::session::Session;
use crate::terminal::TerminalEvent;
use crate::theme::Appearance;
use crate::while_away::{self, AWAY};
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::{AnyWindowHandle, TestAppContext};

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

/// The window's shell over a workspace that starts nothing, and the window away: no pane is looked at, so every end of a turn and every ask is news that waits for a look.
fn opened(cx: &mut TestAppContext) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    crate::notify::pretend_active(Some(false));
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, Config::default(), session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// What the program of a Thread tells when it is up and at work. What a Thread has written is kept under its session, its pane and its folder (and by the whole test process), so each pane has
/// a folder of its own, and a session of its own unless the test says that two panes are one Thread.
fn told(pane: u32) -> Vec<Event> {
    told_in(pane, &format!("while-away-test-{pane}"))
}

fn told_in(pane: u32, session: &str) -> Vec<Event> {
    vec![
        Event::Reset,
        Event::Hello { who: "Claude".into(), cwd: format!("/w/while-away/{pane}"), ready: true, session: Some(session.to_string()) },
        Event::User { text: "do it".into(), queued: false, files: Vec::new() },
        Event::Working { doing: Some("thinking".into()), secs: 0 },
    ]
}

fn said(text: &str) -> Event {
    Event::Said { text: text.into(), fresh: true }
}

fn ended(how: How, words: &str) -> Event {
    Event::Done { how, words: words.into(), secs: 5 }
}

/// The agent asks leave to run a command, and offers three answers.
fn asks_leave(id: u64) -> Vec<Event> {
    vec![Event::Ask {
        id,
        what: AskKind::Permission,
        title: "cargo".into(),
        details: vec![Detail::Output("$ cargo test".into())],
        offers: vec!["Allow once".into(), "Allow always".into(), "Reject".into()],
        shape: Shape::default(),
    }]
}

/// The agent asks something that wants words: no choice is offered.
fn asks_name(id: u64) -> Vec<Event> {
    vec![Event::Ask { id, what: AskKind::Question, title: "Which name?".into(), details: Vec::new(), offers: Vec::new(), shape: Shape::default() }]
}

/// The agent asks for as many of three as the person ticks, and gives a row for words of their own.
fn asks_several(id: u64) -> Vec<Event> {
    vec![Event::Ask {
        id,
        what: AskKind::Question,
        title: "Which of these do you want?".into(),
        details: Vec::new(),
        offers: vec!["ALPHA".into(), "BRAVO".into(), "CHARLIE".into()],
        shape: Shape { multi: true, free: Some("Other (type your own)".into()), ..Shape::default() },
    }]
}

/// The pane is made in a tab of its own, and its program tells these.
fn begin(cx: &mut TestAppContext, o: &Opened, pane: u32, events: Vec<Event>) {
    o.handle
        .update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.thread_for_test(pane, &events, window, cx))))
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

/// The server says how the agent of the pane is, as it does when the agent's hook or its engine reports: the word is set and the window is told, which marks a pane that nobody looks at.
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

/// A turn that ended well: the agent said `text` and the server says that it is done.
fn finishes(cx: &mut TestAppContext, o: &Opened, pane: u32, text: &str) {
    says(cx, o, pane, AgentState::Working, "");
    hear(cx, o, pane, vec![said(text), ended(How::Fine, "done")]);
    says(cx, o, pane, AgentState::Done, "done");
}

/// A turn that failed, and the server says so.
fn fails(cx: &mut TestAppContext, o: &Opened, pane: u32, why: &str) {
    hear(cx, o, pane, vec![ended(How::Failed, why)]);
    says(cx, o, pane, AgentState::Error, why);
}

/// The agent asks leave, and the server says that it waits.
fn asks(cx: &mut TestAppContext, o: &Opened, pane: u32, id: u64) {
    hear(cx, o, pane, asks_leave(id));
    says(cx, o, pane, AgentState::Waiting, "Permission: cargo");
    sync(cx, o);
}

/// The queue of asks is put in order, which is when the shell comes to know what is asked.
fn sync(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.sync_asks(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// What a key or a button of the rail says to the shell.
fn press(cx: &mut TestAppContext, o: &Opened, event: RailEvent) {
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

/// The rail looks at its agents again, as it does every few hundred milliseconds while a card is open.
fn refresh(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.refresh_rail(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The person asks for the list, as the palette row does.
fn open_list(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.show_while_away(window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// The list as the window makes it now.
fn list(cx: &mut TestAppContext, o: &Opened) -> while_away::Away {
    o.shell.read_with(cx, |shell, cx| shell.away_list(cx))
}

fn panes(away: &while_away::Away) -> Vec<u32> {
    away.items.iter().map(|item| item.key.1).collect()
}

/// The panes of the rows, as a set: where Threads stand alike the list keeps the order that the rail has them in, which is not what a test is about.
fn pane_set(away: &while_away::Away) -> Vec<u32> {
    let mut panes = panes(away);
    panes.sort_unstable();
    panes
}

fn row(away: &while_away::Away, pane: u32) -> &while_away::Item {
    away.items.iter().find(|item| item.key.1 == pane).unwrap_or_else(|| panic!("no row for pane {pane}; rows are of {:?}", panes(away)))
}

/// The card that the rail shows, and whether it is the list's.
fn card_of(cx: &mut TestAppContext, o: &Opened) -> Option<rail::Card> {
    o.shell.read_with(cx, |shell, cx| shell.rail.state.read(cx).card.clone())
}

fn card_key(cx: &mut TestAppContext, o: &Opened) -> Option<rail::Key> {
    o.shell.read_with(cx, |shell, _| shell.rail_card.clone())
}

/// The agents that the rail draws a tile for.
fn tiles(cx: &mut TestAppContext, o: &Opened) -> Vec<rail::Key> {
    o.shell.read_with(cx, |shell, cx| shell.rail.state.read(cx).agents.iter().map(|agent| agent.key.clone()).collect())
}

/// What the rail's voice says now, if it says anything.
fn voice(cx: &mut TestAppContext, o: &Opened) -> Option<String> {
    o.shell.read_with(cx, |shell, _| shell.voice.describe())
}

/// Whether the queue holds a question of the pane.
fn waits(cx: &mut TestAppContext, o: &Opened, pane: u32) -> bool {
    o.shell.read_with(cx, |shell, _| shell.asks.of_pane(&(None, pane)).is_some())
}

/// Whether the pane still carries the ring of news that nobody has looked at.
fn rings(cx: &mut TestAppContext, o: &Opened, pane: u32) -> bool {
    o.shell.read_with(cx, |shell, cx| shell.local().read(cx).rings_for_test(pane))
}

/// What the Thread in `pane` was told since it was made, as the program reads it.
fn said_to(cx: &mut TestAppContext, o: &Opened, pane: u32) -> Vec<Sent> {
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

#[gpui_kit::test]
fn what_was_missed_is_one_row_for_each_thread_with_what_asks_first_and_what_was_looked_at_left_out(cx: &mut TestAppContext) {
    let o = opened(cx);
    let (asking, failed, finished, working, looked_at) = (710, 711, 712, 713, 714);
    // They are made in an order that is not the order of the list, and the one that works says nothing the person has missed.
    for pane in [finished, looked_at, failed, working, asking] {
        begin(cx, &o, pane, told(pane));
    }
    says(cx, &o, working, AgentState::Working, "");
    finishes(cx, &o, finished, "All the tests pass.");
    finishes(cx, &o, looked_at, "Renamed the module.");
    fails(cx, &o, failed, "it failed: out of money");
    asks(cx, &o, asking, 1);
    // One of them was looked at before the list was asked for: what was said there is not missed.
    o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.clear_status(looked_at, cx)));
    assert!(!rings(cx, &o, looked_at) && rings(cx, &o, finished), "a look let go of one ring and left the other");

    let away = list(cx, &o);
    assert_eq!(panes(&away), vec![asking, failed, finished], "what asks, then what failed, then what finished; what works and what was looked at are not in it");
    assert_eq!(away.items.iter().map(|item| item.state).collect::<Vec<_>>(), vec![while_away::State::Asks, while_away::State::Failed, while_away::State::Finished]);
    let ids: std::collections::HashSet<u64> = away.items.iter().map(|item| item.row.run).collect();
    assert_eq!(ids.len(), 3, "each row is called by its own number");
    let (first, second, third) = (row(&away, asking), row(&away, failed), row(&away, finished));
    assert_eq!(first.ask.as_deref().map(|id| id.is_empty()), Some(false), "the row of the question knows which question it was drawn with");
    assert!(first.row.reason.starts_with("Permission") && first.row.reason.contains("cargo"), "{:?}", first.row.reason);
    assert!(!second.row.reason.trim().is_empty() && second.row.reason != third.row.reason, "a Thread that failed says why, in words that are not the other's: {:?}", second.row.reason);
    assert_eq!(third.row.reason, "All the tests pass.", "what a Thread that finished says is what it said last");
    assert!(first.row.when.contains("asked") && second.row.when.contains("failed") && third.row.when.contains("finished"), "{:?}", [&first.row.when, &second.row.when, &third.row.when]);

    // The card is not on the rail until it is asked for, and it is the list's, with a tile of no agent's, while it is open.
    assert!(card_key(cx, &o).is_none() && !tiles(cx, &o).iter().any(|key| key.1 == AWAY), "the list is no permanent thing of the rail");
    open_list(cx, &o);
    assert_eq!(card_key(cx, &o), Some((None, AWAY)));
    let card = card_of(cx, &o).expect("the rail shows a card");
    assert_eq!(card.agent.key, (None, AWAY));
    assert_eq!(card.runs.len(), 3, "a row for each Thread");
    assert_eq!(card.agent.look, rail::Look::Idle, "the list asks for no count of the rail: its Threads do that");
    let (with, without) = o.shell.read_with(cx, |shell, cx| (rail::Tally::of(&shell.rail_entries(cx)), rail::Tally::of(&shell.rail_agents(cx))));
    assert_eq!(with, without, "the entry of the list is counted as none of what the rail counts: its Threads are counted, once");
}

#[gpui_kit::test]
fn nothing_missed_says_so_and_brings_no_card_and_a_list_that_was_read_away_takes_its_card_with_it(cx: &mut TestAppContext) {
    let o = opened(cx);
    let (working, finished) = (720, 721);
    begin(cx, &o, working, told(working));
    begin(cx, &o, finished, told(finished));
    says(cx, &o, working, AgentState::Working, "");
    assert!(list(cx, &o).is_empty(), "a Thread at work has told the person nothing yet");
    open_list(cx, &o);
    assert!(voice(cx, &o).is_some_and(|said| said.contains(&while_away::nothing_words())), "the rail says that there is nothing");
    assert!(card_key(cx, &o).is_none() && card_of(cx, &o).is_none(), "and brings no card with nothing in it");

    finishes(cx, &o, finished, "Done with the parser.");
    open_list(cx, &o);
    assert_eq!(card_key(cx, &o), Some((None, AWAY)));
    assert_eq!(card_of(cx, &o).map(|card| card.runs.len()), Some(1));
    // "Mark all read": what was said is looked at from here, the list is empty, and the card goes with the last thing that was done about it.
    press(cx, &o, RailEvent::ReadAllRuns((None, AWAY)));
    assert!(!rings(cx, &o, finished), "the ring of the Thread that finished is let go of");
    assert!(list(cx, &o).is_empty());
    assert!(card_key(cx, &o).is_none() && card_of(cx, &o).is_none(), "the card is gone");
    assert!(!tiles(cx, &o).iter().any(|key| key.1 == AWAY), "and so is its entry on the rail");
}

#[gpui_kit::test]
fn two_threads_in_projects_of_one_name_are_told_apart_and_each_row_opens_its_own_thread(cx: &mut TestAppContext) {
    let o = opened(cx);
    let (work, home) = (730, 731);
    begin(cx, &o, work, told(work));
    begin(cx, &o, home, told(home));
    o.shell.update(cx, |shell, cx| {
        shell.local().update(cx, |ws, _| {
            ws.set_project_for_test(work, "/w/work/app");
            ws.set_project_for_test(home, "/w/home/app");
        })
    });
    finishes(cx, &o, work, "Fixed the parser.");
    finishes(cx, &o, home, "Fixed the printer.");

    let away = list(cx, &o);
    assert_eq!(away.items.len(), 2);
    let (a, b) = (row(&away, work), row(&away, home));
    assert!(a.row.title.contains("app") && b.row.title.contains("app"), "both are of a project called app: {:?} {:?}", a.row.title, b.row.title);
    assert_ne!(a.row.title, b.row.title, "the two are not called alike");
    assert!(a.row.title.contains("work") && !a.row.title.contains("home"), "{:?}", a.row.title);
    assert!(b.row.title.contains("home") && !b.row.title.contains("work"), "{:?}", b.row.title);

    // `Open` shows the Thread of the row that was pressed, and no other: the one in front now is the second.
    let front = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).front_pane_for_test());
    assert_ne!(front, Some(work), "the pane of the first project is behind");
    open_list(cx, &o);
    let id = a.row.run;
    press(cx, &o, RailEvent::OpenRun((None, AWAY), id));
    let front = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).front_pane_for_test());
    assert_eq!(front, Some(work), "the row of the project in work opened its own Thread");
    assert!(card_key(cx, &o).is_none(), "the list is put away once it has done what it was asked");
    assert!(said_to(cx, &o, work).is_empty() && said_to(cx, &o, home).is_empty(), "opening a Thread says nothing to it");
}

#[gpui_kit::test]
fn a_thread_that_did_many_things_is_one_row_that_says_the_newest_and_the_same_thread_in_two_panes_is_one(cx: &mut TestAppContext) {
    let o = opened(cx);
    let (old, new) = (740, 741);
    // The same Thread was carried to a pane that the server numbered later: its agent knows it by one session.
    begin(cx, &o, old, told_in(old, "while-away-test-shared"));
    begin(cx, &o, new, told_in(new, "while-away-test-shared"));

    finishes(cx, &o, old, "Built the parser.");
    let away = list(cx, &o);
    assert_eq!((panes(&away), away.items[0].state), (vec![old], while_away::State::Finished));
    assert_eq!(away.items[0].row.reason, "Built the parser.");
    let first_id = away.items[0].row.run;

    // It asks in the other pane: what asks outranks what finished, and the two are one row.
    asks(cx, &o, new, 1);
    let away = list(cx, &o);
    assert_eq!(panes(&away), vec![new], "one row for the Thread, of the pane that asks");
    assert_eq!(away.items[0].state, while_away::State::Asks);

    // The question is answered in the Thread's own field, and the agent works on: the row is what it was before, and the question is not on it.
    hear(cx, &o, new, vec![Event::Answered { id: 1, label: Some("Allow once".into()), ok: true }]);
    says(cx, &o, new, AgentState::Working, "");
    sync(cx, &o);
    let away = list(cx, &o);
    assert_eq!((panes(&away), away.items[0].state), (vec![old], while_away::State::Finished));
    assert_eq!(away.items[0].row.run, first_id, "nothing changed in the pane that finished, so its row is the one that was drawn");

    // It finishes again, with something new to say: the row says that, and is another row than the one that was drawn.
    finishes(cx, &o, old, "Added the tests.");
    let away = list(cx, &o);
    assert_eq!(away.items.len(), 1);
    assert_eq!(away.items[0].row.reason, "Added the tests.", "the newest thing is the one that is said");
    assert_ne!(away.items[0].row.run, first_id);
}

#[gpui_kit::test]
fn a_question_that_comes_late_is_put_first_when_the_list_is_made_again_and_the_card_stays_the_same_card(cx: &mut TestAppContext) {
    let o = opened(cx);
    let (finished, working) = (750, 751);
    begin(cx, &o, finished, told(finished));
    begin(cx, &o, working, told(working));
    says(cx, &o, working, AgentState::Working, "");
    finishes(cx, &o, finished, "Wrote the report.");
    open_list(cx, &o);
    let statuses = |card: Option<rail::Card>| card.map(|card| card.runs.iter().map(|row| row.status).collect::<Vec<_>>());
    assert_eq!(statuses(card_of(cx, &o)), Some(vec![crate::runs::Status::Done]));

    asks(cx, &o, working, 1);
    refresh(cx, &o);
    assert_eq!(card_key(cx, &o), Some((None, AWAY)), "the card is the list's still");
    assert_eq!(statuses(card_of(cx, &o)), Some(vec![crate::runs::Status::NeedsYou, crate::runs::Status::Done]), "the question came late and is the first row");
    let away = list(cx, &o);
    assert_eq!(panes(&away), vec![working, finished]);
}

#[gpui_kit::test]
fn a_press_on_a_row_whose_thread_moved_on_after_it_was_drawn_does_nothing_and_says_so(cx: &mut TestAppContext) {
    let o = opened(cx);
    let pane = 760;
    begin(cx, &o, pane, told(pane));
    finishes(cx, &o, pane, "Wrote the report.");
    open_list(cx, &o);
    let drawn = card_of(cx, &o).expect("the card is open").runs[0].run;

    // The Thread asks something before the card was drawn again: the row that the person presses is not the row of the Thread any more. It is not sent back to work first: a Thread at work
    // is nothing to tell, so the list is empty for that moment, and a list with nothing in it puts its card away (`refresh_rail`): the press would be for a card that is not there.
    asks(cx, &o, pane, 1);
    assert!(waits(cx, &o, pane));
    press(cx, &o, RailEvent::ReadRun((None, AWAY), drawn));
    assert!(rings(cx, &o, pane), "the Thread was not marked as read: what the person pressed is not what it says now");
    assert!(voice(cx, &o).is_some_and(|said| said.contains(&while_away::changed_words())), "the person is told that the row is not what it was");
    press(cx, &o, RailEvent::OpenRun((None, AWAY), drawn));
    assert_eq!(card_key(cx, &o), Some((None, AWAY)), "no card of the agent was brought for a press that was meant for a row that is not there any more");
    assert!(said_to(cx, &o, pane).is_empty() && waits(cx, &o, pane), "and nothing was said to the Thread or settled");

    // The row as it is now brings the card of the agent, which is where the question is answered.
    let now = card_of(cx, &o).expect("the card is drawn again").runs[0].run;
    assert_ne!(now, drawn);
    press(cx, &o, RailEvent::OpenRun((None, AWAY), now));
    assert_eq!(card_key(cx, &o), Some((None, pane)));
    assert!(said_to(cx, &o, pane).is_empty() && waits(cx, &o, pane), "opening the card answered nothing");
}

#[gpui_kit::test]
fn a_question_answered_elsewhere_and_a_thread_begun_again_leave_the_list(cx: &mut TestAppContext) {
    let o = opened(cx);
    let (answered, begun_again) = (770, 771);
    begin(cx, &o, answered, told(answered));
    begin(cx, &o, begun_again, told(begun_again));
    asks(cx, &o, answered, 1);
    asks(cx, &o, begun_again, 2);
    assert_eq!(pane_set(&list(cx, &o)), vec![answered, begun_again]);

    // The first is answered in the Thread's own field. The word that the server last said (it waits) is old now, and the queue does not hold the question: the list believes the queue.
    hear(cx, &o, answered, vec![Event::Answered { id: 1, label: Some("Allow once".into()), ok: true }]);
    sync(cx, &o);
    assert_eq!(panes(&list(cx, &o)), vec![begun_again], "a Thread that was answered somewhere else is not listed for an answer");

    // The second begins again (another account, a restart): what it asked is withdrawn with the Thread that asked it.
    hear(cx, &o, begun_again, told_in(begun_again, "while-away-test-another-account"));
    sync(cx, &o);
    assert!(!waits(cx, &o, begun_again));
    assert!(list(cx, &o).is_empty(), "nothing is left to tell: {:?}", list(cx, &o).items.iter().map(|item| item.row.reason.clone()).collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_muted_thread_is_not_listed_and_what_is_private_is_hidden_where_the_screen_is_shared(cx: &mut TestAppContext) {
    let o = opened(cx);
    let (bell, tab, plain, secret) = (780, 781, 782, 783);
    for pane in [bell, tab, plain, secret] {
        begin(cx, &o, pane, told(pane));
    }
    finishes(cx, &o, bell, "Nobody should hear of this.");
    finishes(cx, &o, tab, "Nor of this.");
    finishes(cx, &o, plain, "Fine.");
    finishes(cx, &o, secret, "Sent the report to ann@example.com.");
    rail::set_muted(&(None, bell), true);
    o.shell.update(cx, |shell, cx| shell.local().update(cx, |ws, cx| ws.mute_tab_of_pane_for_test(tab, true, cx)));

    let away = list(cx, &o);
    assert_eq!(pane_set(&away), vec![plain, secret], "the rail's mute and the tab's mute are both kept to");
    assert!(row(&away, secret).row.reason.contains("ann@example.com"), "a person's own screen shows what was said");

    cx.update(|cx| cx.set_global(crate::privacy::Hidden(true)));
    let away = list(cx, &o);
    let shown: Vec<String> = away.items.iter().flat_map(|item| [item.row.title.clone(), item.row.reason.clone(), item.row.when.clone()]).collect();
    assert!(shown.iter().all(|words| !words.contains("ann@example.com")), "a shared screen shows no address: {shown:?}");

    rail::set_muted(&(None, bell), false);
    assert_eq!(pane_set(&list(cx, &o)), vec![bell, plain, secret], "a Thread that is let speak is listed again");
}

#[gpui_kit::test]
fn mark_all_read_lets_go_of_what_finished_and_failed_and_leaves_what_asks(cx: &mut TestAppContext) {
    let o = opened(cx);
    let (asking, failed, finished) = (790, 791, 792);
    for pane in [asking, failed, finished] {
        begin(cx, &o, pane, told(pane));
    }
    asks(cx, &o, asking, 1);
    fails(cx, &o, failed, "it failed: out of money");
    finishes(cx, &o, finished, "Wrote the report.");
    open_list(cx, &o);
    let drawn = card_of(cx, &o).expect("the card is open").runs;
    assert_eq!(drawn.len(), 3);

    // A question is not read away: its row has no button for that, and a press that comes for it anyway is refused.
    press(cx, &o, RailEvent::ReadRun((None, AWAY), drawn[0].run));
    assert_eq!(panes(&list(cx, &o)), vec![asking, failed, finished], "the question was not read away");
    assert!(waits(cx, &o, asking));

    // One row is read: that Thread's ring is let go of, and the others keep theirs.
    press(cx, &o, RailEvent::ReadRun((None, AWAY), drawn[2].run));
    assert_eq!((rings(cx, &o, finished), rings(cx, &o, failed)), (false, true));
    // The key of the card is `Mark all read` (`e`): the rest of what can be read goes, and the list is of what asks.
    press(cx, &o, RailEvent::Clear((None, AWAY)));
    assert!(!rings(cx, &o, failed));
    assert_eq!(panes(&list(cx, &o)), vec![asking]);
    assert_eq!(card_key(cx, &o), Some((None, AWAY)), "a card that still has a question to show stays");
    assert!(said_to(cx, &o, asking).is_empty() && waits(cx, &o, asking), "and nothing was said to the Thread that asks");
}

#[gpui_kit::test]
fn nothing_typed_or_chosen_on_the_list_reaches_a_thread_and_a_press_for_a_pane_is_still_what_it_was(cx: &mut TestAppContext) {
    // The link is up where a send is the point: what is not sent here is not sent for another reason.
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx);
    let (leave, name) = (800, 801);
    begin(cx, &o, leave, told(leave));
    begin(cx, &o, name, told(name));
    asks(cx, &o, leave, 1);
    hear(cx, &o, name, asks_name(2));
    says(cx, &o, name, AgentState::Waiting, "Which name?");
    sync(cx, &o);
    open_list(cx, &o);
    assert_eq!(card_key(cx, &o), Some((None, AWAY)));

    // The list has no field and no answers of its own. What would be sent to it, whatever the way that it came, goes to no Thread and settles no question.
    let list_key = (None, AWAY);
    for event in [
        RailEvent::Reply(list_key.clone(), "yes".into()),
        RailEvent::Reply(list_key.clone(), "Ada".into()),
        RailEvent::Choose(list_key.clone(), 0),
        RailEvent::Answer(list_key.clone(), 0),
        RailEvent::Interrupt(list_key.clone()),
    ] {
        press(cx, &o, event.clone());
        assert!(said_to(cx, &o, leave).is_empty() && said_to(cx, &o, name).is_empty(), "{event:?} reached a Thread: {:?} {:?}", said_to(cx, &o, leave), said_to(cx, &o, name));
        assert!(waits(cx, &o, leave) && waits(cx, &o, name), "{event:?} settled a question");
    }

    // The same words, on the card of the Thread that wants words, are the answer to its own question and to no other's: this is what the list leaves to that card.
    press(cx, &o, RailEvent::Reply((None, name), "Ada".into()));
    assert_eq!(said_to(cx, &o, name), vec![Sent::Reply { ask: 2, text: "Ada".into() }]);
    assert!(said_to(cx, &o, leave).is_empty() && waits(cx, &o, leave), "the other Thread still waits for its own answer");
}

#[gpui_kit::test]
fn a_choice_of_several_is_listed_as_what_asks_and_nothing_the_rail_can_say_answers_it_or_ticks_for_it(cx: &mut TestAppContext) {
    let _link = crate::terminal::pretend_link_up();
    let o = opened(cx);
    let pane = 820;
    begin(cx, &o, pane, told(pane));
    hear(cx, &o, pane, asks_several(3));
    says(cx, &o, pane, AgentState::Waiting, "Which of these do you want?");
    sync(cx, &o);
    assert!(waits(cx, &o, pane));

    let away = list(cx, &o);
    assert_eq!((panes(&away), away.items[0].state), (vec![pane], while_away::State::Asks), "a question with several to tick is a question like any other");
    open_list(cx, &o);
    let drawn = card_of(cx, &o).expect("the card is open").runs[0].run;
    press(cx, &o, RailEvent::OpenRun((None, AWAY), drawn));
    assert_eq!(card_key(cx, &o), Some((None, pane)), "the row brings the card of the agent, as it does for any question");

    // The ticks are made, and sent, in the Thread. Whatever the rail can say to a Thread is told to this one in turn, and none of it is an answer: no row, no digit, and no words, which would
    // tell the agent the empty list over what the person ticked there.
    let key = (None, pane);
    for event in [
        RailEvent::Choose(key.clone(), 0),
        RailEvent::Choose(key.clone(), 2),
        RailEvent::Answer(key.clone(), 1),
        RailEvent::Reply(key.clone(), "ALPHA".into()),
        RailEvent::Reply(key.clone(), "1, 3".into()),
        RailEvent::Reply(key.clone(), "my own line".into()),
    ] {
        press(cx, &o, event.clone());
        assert!(said_to(cx, &o, pane).is_empty(), "{event:?} told the agent: {:?}", said_to(cx, &o, pane));
        assert!(waits(cx, &o, pane), "{event:?} settled the question");
    }
}

/// The card of the list is shown as it was drawn before: the moment between the list being put in order again and the open card being drawn again, which the next look at the rail ends.
fn show_card_as_drawn(cx: &mut TestAppContext, o: &Opened, card: rail::Card) {
    o.shell.update(cx, |shell, cx| shell.rail.state.update(cx, |state, _| state.card = Some(card)));
}

#[gpui_kit::test]
fn the_key_that_opens_the_first_row_opens_the_row_that_was_drawn_first_and_not_a_question_that_came_after_it(cx: &mut TestAppContext) {
    let o = opened(cx);
    let (finished, working) = (830, 831);
    begin(cx, &o, finished, told(finished));
    begin(cx, &o, working, told(working));
    says(cx, &o, working, AgentState::Working, "");
    finishes(cx, &o, finished, "Wrote the report.");
    open_list(cx, &o);
    let drawn = card_of(cx, &o).expect("the card is open");
    assert_eq!(drawn.runs.len(), 1, "one row is drawn: the Thread that finished");

    // Another Thread asks, and the list is in order again with its question first; the card that the person sees is still the one that was drawn.
    asks(cx, &o, working, 1);
    assert_eq!(panes(&list(cx, &o)), vec![working, finished], "the question stands first now");
    show_card_as_drawn(cx, &o, drawn);
    let front = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).front_pane_for_test());
    assert_ne!(front, Some(finished), "the Thread that finished is behind");

    press(cx, &o, RailEvent::Reveal((None, AWAY)));
    let front = o.shell.read_with(cx, |shell, cx| shell.local().read(cx).front_pane_for_test());
    assert_eq!(front, Some(finished), "the key opened the row that the person saw first");
    assert!(card_key(cx, &o).is_none(), "the list is put away, and no card of the Thread that asks was brought in its place");
    assert!(waits(cx, &o, working) && said_to(cx, &o, working).is_empty(), "the question is still asked, and nothing was said to it");
}

#[gpui_kit::test]
fn the_key_that_opens_the_first_row_does_nothing_but_say_so_when_that_row_is_not_what_it_was_and_works_on_the_row_as_it_is_now(cx: &mut TestAppContext) {
    let o = opened(cx);
    let pane = 832;
    begin(cx, &o, pane, told(pane));
    finishes(cx, &o, pane, "Wrote the report.");
    open_list(cx, &o);
    let drawn = card_of(cx, &o).expect("the card is open");
    assert_eq!(drawn.runs.len(), 1);

    // The Thread asks something before the card is drawn again: the row that the person has in front of them is not the row of the Thread any more.
    asks(cx, &o, pane, 1);
    assert!(waits(cx, &o, pane));
    show_card_as_drawn(cx, &o, drawn);
    press(cx, &o, RailEvent::Reveal((None, AWAY)));
    assert!(voice(cx, &o).is_some_and(|said| said.contains(&while_away::changed_words())), "the person is told that the row is not what it was");
    assert_eq!(card_key(cx, &o), Some((None, AWAY)), "no card of the agent was brought for a row that is not there any more");
    assert!(said_to(cx, &o, pane).is_empty() && waits(cx, &o, pane), "and nothing was said to the Thread or settled");

    // The card is drawn again, and the key opens the row that stands first on it: the question, on the card of the agent that asks it.
    assert_eq!(card_of(cx, &o).map(|card| card.runs.iter().map(|row| row.status).collect::<Vec<_>>()), Some(vec![crate::runs::Status::NeedsYou]));
    press(cx, &o, RailEvent::Reveal((None, AWAY)));
    assert_eq!(card_key(cx, &o), Some((None, pane)));
    assert!(said_to(cx, &o, pane).is_empty() && waits(cx, &o, pane), "opening the card answered nothing");
}
