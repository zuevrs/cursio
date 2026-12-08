//! `Request::Arrange` at the server (`server_arrange.rs`): the panes must be there, an agent arranges its own family and a person's command any pane, the work is offered to the windows that said they carry it out, the oldest
//! first, and the first that has the pane decides; a window that goes while it is asked is passed by, an answer from a window that was not asked is dropped, and a split starts its pane only after a window said it has the
//! room, and tells that window where the pane goes. The panes are the server's test panes (no program, no terminal) and the windows are queues that a thread of the test reads and answers; no agent runs.

use super::*;
use crate::wire::{Arrange, Edge, Outcome, ZoomTo};

/// A Manager, a helper it started, the helper that one started, another agent, and a person's plain shell. A pane's number is the key of stores that every test of the binary shares, so these are unusual.
pub(super) const MANAGER: u32 = 5801;
pub(super) const HELPER: u32 = 5802;
pub(super) const GRAND: u32 = 5803;
pub(super) const OTHER: u32 = 5804;
pub(super) const SHELL: u32 = 5805;

pub(super) type Kept = Vec<mpsc::Receiver<Vec<u8>>>;

pub(super) fn family() -> (Arc<Server>, Kept) {
    let server = Server::new_test_server();
    let kept = vec![
        server.add_test_pane(MANAGER, None, "claude", None),
        server.add_test_pane(HELPER, Some(MANAGER), "claude", None),
        server.add_test_pane(GRAND, Some(HELPER), "claude", None),
        server.add_test_pane(OTHER, None, "claude", None),
        server.add_test_shell(SHELL),
    ];
    (server, kept)
}

fn split_of(pane: u32) -> Arrange {
    Arrange::Split { pane, edge: Edge::Right, input: None, name: None, cwd: None, share: None }
}

/// A window seated at the server, and whether it said it carries out arrangements: a window of this build says all of them (`Arranges` and `ArrangesMore`). What it is sent can be read from the queue.
fn seat(server: &Server, id: u64, declares: bool) -> (Arc<Client>, mpsc::Receiver<Frame>) {
    let (client, queue) = light_tests::window(id);
    lock(&server.clients).push(client.clone());
    if declares {
        server.arranges_more_declared(&client);
    }
    (client, queue)
}

/// A window of a build from before the verbs that came after the first seven (`Arrange::is_more`): it says `Arranges` and never `ArrangesMore`, which is how a window that stayed open through an update meets a server of this build.
pub(super) fn older_seat(server: &Server, id: u64) -> (Arc<Client>, mpsc::Receiver<Frame>) {
    let (client, queue) = seat(server, id, false);
    server.arranges_declared(&client);
    (client, queue)
}

/// A window that carries out arrangements: a thread reads what it is sent and answers each piece of work as `decide` says (none: it answers nothing). `finish` ends it and gives back what it was sent.
pub(super) struct Seat {
    stop: Arc<AtomicBool>,
    thread: std::thread::JoinHandle<Vec<Reply>>,
}

impl Seat {
    pub(super) fn finish(self) -> Vec<Reply> {
        self.stop.store(true, Ordering::Release);
        self.thread.join().expect("the window's thread ended without a panic")
    }
}

pub(super) fn window_that(server: &Arc<Server>, id: u64, decide: impl FnMut(&Arrange, Option<&PaneInfo>) -> Option<Outcome> + Send + 'static) -> Seat {
    let (client, queue) = seat(server, id, true);
    carried_by(server, client, queue, decide)
}

/// `window_that` for a window of a build from before the verbs that came after the first seven: it carries out the first seven and is offered no other.
pub(super) fn older_window_that(server: &Arc<Server>, id: u64, decide: impl FnMut(&Arrange, Option<&PaneInfo>) -> Option<Outcome> + Send + 'static) -> Seat {
    let (client, queue) = older_seat(server, id);
    carried_by(server, client, queue, decide)
}

fn carried_by(server: &Arc<Server>, client: Arc<Client>, queue: mpsc::Receiver<Frame>, mut decide: impl FnMut(&Arrange, Option<&PaneInfo>) -> Option<Outcome> + Send + 'static) -> Seat {
    let stop = Arc::new(AtomicBool::new(false));
    let thread = {
        let (server, stop) = (server.clone(), stop.clone());
        std::thread::spawn(move || {
            let mut told = Vec::new();
            loop {
                match queue.recv_timeout(crate::testkit::slack_for(Duration::from_millis(20))) {
                    Ok(frame) => {
                        let mut bytes: &[u8] = &frame;
                        let Some(wire::Outgoing::Reply(reply)) = wire::read_raw(&mut bytes).ok().and_then(|raw| raw.into_outgoing().ok()) else { continue };
                        if let Reply::Arrange { ticket, what, new } = &reply
                            && *ticket != 0
                            && let Some(outcome) = decide(what, new.as_ref())
                        {
                            server.handle(&client, Request::ArrangeDone { ticket: *ticket, outcome });
                        }
                        told.push(reply);
                    }
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        if stop.load(Ordering::Acquire) {
                            break;
                        }
                    }
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                }
            }
            told
        })
    };
    Seat { stop, thread }
}

/// What a caller is answered when it asks the server as a command line does (`handle`). Not for a split, which would start a real program.
pub(super) fn asked(server: &Arc<Server>, what: Arrange, from: Option<u32>, agent: bool) -> Reply {
    let (caller, queue) = light_tests::window(7_001);
    server.handle(&caller, Request::Arrange { what, from, agent });
    light_tests::heard(&queue).into_iter().next().expect("the caller is answered")
}

pub(super) fn arranged(reply: Reply) -> (u32, Option<u32>, Option<String>) {
    match reply {
        Reply::Arranged { windows, pane, said } => (windows, pane, said),
        other => panic!("the answer is {other:?}"),
    }
}

pub(super) fn error_words(reply: Reply) -> String {
    match reply {
        Reply::Error { message, .. } => message,
        other => panic!("the answer is {other:?}"),
    }
}

#[test]
fn with_no_window_that_carries_out_arrangements_the_answer_says_none_was_and_nothing_is_started() {
    let (server, _kept) = family();
    let reply = server.arrange_with(Arrange::Focus { pane: SHELL }, None, false, |_, _| panic!("no pane is started"));
    assert_eq!(arranged(reply), (0, None, None));
    // A window that did not say it can is offered nothing.
    let (_client, queue) = seat(&server, 1, false);
    let reply = server.arrange_with(split_of(MANAGER), Some(MANAGER), false, |_, _| panic!("no pane is started"));
    assert_eq!(arranged(reply), (0, None, None));
    assert!(queue.try_recv().is_err(), "a window that did not say it carries out arrangements is sent nothing");
}

#[test]
fn a_window_whose_connection_ended_is_offered_no_more_work() {
    let (server, _kept) = family();
    let (client, queue) = seat(&server, 1, true);
    server.forget_arranger(client.id);
    let started = Instant::now();
    assert_eq!(arranged(server.arrange_with(Arrange::Focus { pane: SHELL }, None, false, |_, _| Ok(()))), (0, None, None));
    assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(2), Duration::from_secs(3)), "a window that is gone is not waited for");
    assert!(queue.try_recv().is_err(), "and is sent nothing");
}

#[test]
fn a_pane_that_is_not_there_is_answered_at_once_and_no_window_is_asked() {
    let (server, _kept) = family();
    let window = window_that(&server, 1, |_, _| panic!("no window is asked about a pane that is not there"));
    match server.arrange_with(Arrange::Focus { pane: 9_999 }, None, false, |_, _| Ok(())) {
        Reply::Error { pane, message } => {
            assert_eq!(pane, Some(9_999));
            assert!(message.contains("there is no pane 9999") && message.contains("cursio ps"), "{message}");
        }
        other => panic!("the answer is {other:?}"),
    }
    assert!(window.finish().is_empty());
}

#[test]
fn the_first_window_that_has_the_pane_decides_and_one_that_has_not_is_passed_by() {
    let (server, _kept) = family();
    let first = window_that(&server, 1, |_, _| Some(Outcome::Absent));
    let second = window_that(&server, 2, |what, _| Some(Outcome::Done { said: Some(format!("{} done", what.verb())) }));
    let third = window_that(&server, 3, |_, _| panic!("a window that comes after the one that decided is not asked"));
    let reply = asked(&server, Arrange::Zoom { pane: SHELL, to: ZoomTo::On }, None, false);
    assert_eq!(arranged(reply), (1, None, Some("zoom done".into())));
    assert_eq!(first.finish().len(), 1, "the first was asked, and had not the pane");
    assert_eq!(second.finish().len(), 1);
    assert!(third.finish().is_empty());
}

#[test]
fn a_refusal_of_a_window_is_the_answer_in_its_own_words_and_ends_the_asking() {
    let (server, _kept) = family();
    let first = window_that(&server, 1, |_, _| Some(Outcome::Refused { why: "refused: the person is renaming that tab right now".into() }));
    let second = window_that(&server, 2, |_, _| panic!("a refusal ends the asking"));
    let reply = asked(&server, Arrange::RenameTab { pane: SHELL, name: Some("api".into()) }, None, false);
    assert_eq!(error_words(reply), "refused: the person is renaming that tab right now");
    assert_eq!(first.finish().len(), 1);
    assert!(second.finish().is_empty());
}

#[test]
fn a_window_that_goes_while_it_is_asked_is_given_up_at_once_and_the_next_is_asked() {
    let (server, _kept) = family();
    let leaving = {
        let again = server.clone();
        window_that(&server, 1, move |_, _| {
            again.forget_arranger(1);
            None
        })
    };
    let next = window_that(&server, 2, |_, _| Some(Outcome::Done { said: None }));
    let started = Instant::now();
    assert_eq!(arranged(asked(&server, Arrange::Focus { pane: SHELL }, None, false)), (1, None, None));
    assert!(started.elapsed() < crate::testkit::slack_below(Duration::from_secs(2), Duration::from_secs(3)), "a window that went is not waited for to the end of its time");
    leaving.finish();
    next.finish();
    // Where it is the only one, the caller is told that nobody answered, and not that nothing was done.
    let (server, _kept) = family();
    let alone = {
        let again = server.clone();
        window_that(&server, 1, move |_, _| {
            again.forget_arranger(1);
            None
        })
    };
    let words = error_words(asked(&server, Arrange::Focus { pane: SHELL }, None, false));
    assert!(words.starts_with("no window answered"), "{words}");
    alone.finish();
}

#[test]
fn every_window_that_has_not_the_pane_leaves_the_caller_told_so_in_words() {
    let (server, _kept) = family();
    let only = window_that(&server, 1, |_, _| Some(Outcome::Absent));
    let words = error_words(asked(&server, Arrange::Focus { pane: SHELL }, None, false));
    assert!(words.contains(&format!("no open window shows pane {SHELL} in a tab")), "{words}");
    only.finish();
}

#[test]
fn an_answer_that_a_window_gives_to_work_it_was_not_offered_is_dropped() {
    let (server, _kept) = family();
    let (impostor, _queue) = seat(&server, 2, true);
    let honest = {
        let again = server.clone();
        window_that(&server, 1, move |_, _| {
            // The other window answers the work that this one was offered, before this one does: the server keeps the answer of the window that was asked.
            let ticket = lock(&again.arrange_book).waiting.keys().next().copied().expect("the work is waited for");
            again.handle(&impostor, Request::ArrangeDone { ticket, outcome: Outcome::Refused { why: "impostor".into() } });
            Some(Outcome::Done { said: Some("real".into()) })
        })
    };
    assert_eq!(arranged(asked(&server, Arrange::Focus { pane: SHELL }, None, false)), (1, None, Some("real".into())));
    honest.finish();
}

#[test]
fn an_agent_arranges_its_own_pane_and_the_helpers_it_started_and_never_a_pane_a_person_started() {
    let (server, _kept) = family();
    // The Manager: itself, what it started and what those started.
    for pane in [MANAGER, HELPER, GRAND] {
        assert_eq!(server.may_arrange(Some(MANAGER), false, &[pane]), Ok(()), "pane {pane}");
    }
    for pane in [OTHER, SHELL] {
        let refused = server.may_arrange(Some(MANAGER), false, &[pane]).expect_err("not its own");
        assert!(refused.starts_with("refused: pane ") && refused.contains(&pane.to_string()), "{refused}");
    }
    // A helper: itself and its own helper, never its Manager or a pane beside it.
    assert_eq!(server.may_arrange(Some(HELPER), false, &[GRAND]), Ok(()));
    assert!(server.may_arrange(Some(HELPER), false, &[MANAGER]).is_err(), "a helper does not rearrange its Manager");
    assert!(server.may_arrange(Some(HELPER), false, &[HELPER, OTHER]).is_err(), "one pane that is not its own is enough to refuse");
    // The MCP server says an agent asks and names no pane: it has no family. A pane that is not there is an agent's too, with none.
    assert!(server.may_arrange(None, true, &[MANAGER]).is_err());
    assert!(server.may_arrange(Some(9_999), false, &[MANAGER]).is_err());
    // The shell that an agent typed into is that agent's hands, and its family is the agent's.
    lock(&server.pane(SHELL).expect("the shell").inner).typed_by_agent = Some(HELPER);
    assert_eq!(server.may_arrange(Some(SHELL), false, &[GRAND]), Ok(()));
    assert!(server.may_arrange(Some(SHELL), false, &[MANAGER]).is_err());
}

#[test]
fn a_persons_command_arranges_any_pane_from_a_plain_shell_and_from_a_script() {
    let (server, _kept) = family();
    let all = [MANAGER, HELPER, GRAND, OTHER, SHELL];
    assert_eq!(server.may_arrange(Some(SHELL), false, &all), Ok(()), "a person's shell");
    assert_eq!(server.may_arrange(None, false, &all), Ok(()), "a script that is in no pane");
    // And the refusal of an agent is the answer to its call, before any window is asked.
    let window = window_that(&server, 1, |_, _| panic!("a refused call asks no window"));
    let words = error_words(asked(&server, Arrange::Zoom { pane: SHELL, to: ZoomTo::On }, Some(MANAGER), false));
    assert!(words.starts_with("refused: pane 5805 is not yours to arrange"), "{words}");
    assert!(window.finish().is_empty());
}

#[test]
fn a_split_starts_its_pane_after_the_window_said_there_is_room_and_tells_the_window_where_it_goes() {
    let (server, _kept) = family();
    let yes = window_that(&server, 1, |what, new| match (what, new) {
        (Arrange::Split { .. }, None) => Some(Outcome::Done { said: Some("the tab is zoomed on pane 5801".into()) }),
        _ => None,
    });
    let (_watcher, watching) = seat(&server, 2, false);
    let started = Arc::new(Mutex::new(Vec::new()));
    let what = Arrange::Split { pane: MANAGER, edge: Edge::Down, input: None, name: Some("beside".into()), cwd: Some("/tmp".into()), share: Some(30) };
    let reply = server.arrange_with(what.clone(), Some(MANAGER), false, {
        let (me, seen) = (server.clone(), started.clone());
        move |spawn, name| {
            lock(&seen).push((spawn.parent_pane, spawn.cwd.clone(), name.clone()));
            drop(me.add_test_pane(spawn.pane, spawn.parent_pane, "zsh", None));
            Ok(())
        }
    });
    let (windows, made, said) = arranged(reply);
    let made = made.expect("the pane that was made is named");
    assert_eq!(windows, 1);
    assert!(made >= wire::LAUNCHED_FROM, "a pane that the server starts has a number of its own range: {made}");
    assert_eq!(said.as_deref(), Some("the tab is zoomed on pane 5801"), "what the window said of the room is told of the pane");
    assert_eq!(*lock(&started), vec![(Some(MANAGER), Some("/tmp".to_string()), Some("beside".to_string()))], "the pane is the Manager's, in the folder that was said, with its name");
    let told = yes.finish();
    let asked_for_room = told.iter().any(|reply| matches!(reply, Reply::Arrange { ticket, new: None, .. } if *ticket != 0));
    let given = told.iter().find_map(|reply| match reply {
        Reply::Arrange { ticket: 0, what, new: Some(info) } => Some((what.clone(), info.id)),
        _ => None,
    });
    assert!(asked_for_room, "the window was asked first, with a ticket");
    assert_eq!(given, Some((what, made)), "then it was given the pane, and it is asked nothing about it");
    assert!(!told.iter().any(|reply| matches!(reply, Reply::Appeared(_))), "the window that places the pane is not told that a pane appeared");
    let appeared: Vec<u32> = light_tests::heard(&watching).into_iter().filter_map(|reply| if let Reply::Appeared(info) = reply { Some(info.id) } else { None }).collect();
    assert_eq!(appeared, vec![made], "every other window hears of the pane as of any pane");
}

#[test]
fn a_split_that_the_window_says_has_no_room_starts_no_pane() {
    let (server, _kept) = family();
    let no = window_that(&server, 1, |_, _| Some(Outcome::Refused { why: "no room to split pane 5801 right".into() }));
    let before = lock(&server.panes).len();
    let reply = server.arrange_with(split_of(MANAGER), Some(MANAGER), false, |_, _| panic!("a pane that has nowhere to go is not started"));
    assert_eq!(error_words(reply), "no room to split pane 5801 right");
    assert_eq!(lock(&server.panes).len(), before, "no pane was made");
    no.finish();
}

#[test]
fn a_split_whose_pane_could_not_be_started_says_why_and_is_not_told_to_any_window() {
    let (server, _kept) = family();
    let yes = window_that(&server, 1, |_, _| Some(Outcome::Done { said: None }));
    let reply = server.arrange_with(split_of(MANAGER), Some(MANAGER), false, |_, _| Err("pane could not be started: no room".to_string()));
    assert_eq!(error_words(reply), "pane could not be started: no room");
    let told = yes.finish();
    assert!(!told.iter().any(|reply| matches!(reply, Reply::Arrange { new: Some(_), .. } | Reply::Appeared(_))), "{told:?}");
}

#[test]
fn a_command_that_a_split_runs_is_read_against_the_power_of_the_agent_that_splits() {
    let (server, _kept) = family();
    super::power_cap::set_test_words(MANAGER, &["claude", "--permission-mode", "plan"]);
    let full = Arrange::Split { pane: MANAGER, edge: Edge::Right, input: Some("claude --dangerously-skip-permissions\r".into()), name: None, cwd: None, share: None };
    let before = lock(&server.panes).len();
    // The call is answered by `handle` as every start of a helper is: whole, with words, before a window is asked or a pane made.
    let words = error_words(asked(&server, full.clone(), Some(MANAGER), false));
    assert!(words.starts_with("refused: a worker does not get more power than its Manager"), "{words}");
    assert_eq!(lock(&server.panes).len(), before, "a refused start makes no pane");
    // A person's own start is never capped, in their shell or from a script; and a command that asks for nothing is let through for an agent.
    assert_eq!(server.check_power(&Request::Arrange { what: full.clone(), from: None, agent: false }), Ok(()));
    assert_eq!(server.check_power(&Request::Arrange { what: full, from: Some(SHELL), agent: false }), Ok(()));
    let plain = Arrange::Split { pane: MANAGER, edge: Edge::Right, input: Some("npm test\r".into()), name: None, cwd: None, share: None };
    assert_eq!(server.check_power(&Request::Arrange { what: plain, from: Some(MANAGER), agent: false }), Ok(()));
}
