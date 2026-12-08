//! `server_events`: what a script that said `Events` is told of the panes by the server, and when it is not: what a stand-in program does (it sets a title, rings the bell, ends), an agent's state that changes and one
//! that only repeats, a pane that is closed, what each connection asked for, a line that is full, and a connection that goes.
//!
//! The panes are the server's test panes (no program, no terminal). What a program prints is taken as the reader of a pane takes it (`prints`: the terminal parses it, and what the terminal collected is dealt with, `answer`),
//! and the end of a program is what the thread that waits for it tells the server (`pane_exited`). Nothing here starts a shell or an agent but the one test at the end, which starts a pane and is left to a Mac that can
//! open a terminal.

use super::*;
use crate::wire::{EventKind, PaneEvent};

/// The numbers of the panes of these tests: a pane's number is the key of stores that every test of the binary shares, so they are not the small ones that other tests use.
const MANAGER: u32 = 7200;
const A: u32 = 7201;
const B: u32 = 7202;

/// A connection of the test server, seated, with the queue of what it is sent; the queue holds `room` frames.
pub(super) fn seat(server: &Server, id: u64, room: usize) -> (Arc<Client>, mpsc::Receiver<Frame>) {
    let (out, queue) = mpsc::sync_channel::<Frame>(room);
    let (stream, _far_end) = UnixStream::pair().expect("a pair of sockets");
    let client = Arc::new(Client { id, out, stream, alive: Arc::new(AtomicBool::new(true)), outside: false, native: false, feeds: AtomicBool::new(false), tabs: false, lag: Arc::new(Lag::default()) });
    lock(&server.clients).push(client.clone());
    (client, queue)
}

/// What a client was sent since it was last read, oldest first.
pub(super) fn told(queue: &mpsc::Receiver<Frame>) -> Vec<Reply> {
    std::iter::from_fn(|| queue.try_recv().ok())
        .filter_map(|frame| {
            let mut bytes: &[u8] = &frame;
            match wire::read_raw(&mut bytes).ok()?.into_outgoing().ok()? {
                wire::Outgoing::Reply(reply) => Some(reply),
                _ => None,
            }
        })
        .collect()
}

/// The events that a client was sent since it was last read, oldest first.
pub(super) fn heard(queue: &mpsc::Receiver<Frame>) -> Vec<PaneEvent> {
    told(queue)
        .into_iter()
        .filter_map(|reply| match reply {
            Reply::Event(event) => Some(event),
            _ => None,
        })
        .collect()
}

/// The kinds of a list of events, in order.
pub(super) fn kinds(events: &[PaneEvent]) -> Vec<EventKind> {
    events.iter().map(|event| event.kind).collect()
}

/// A connection that said `Events` for these `panes` and `kinds` (none named is all): answered `Ok`, as the server answers it, and told nothing more yet.
pub(super) fn listener(server: &Arc<Server>, id: u64, panes: &[u32], kinds: &[EventKind]) -> (Arc<Client>, mpsc::Receiver<Frame>) {
    let (client, queue) = seat(server, id, 1024);
    server.handle(&client, Request::Events { panes: panes.to_vec(), kinds: kinds.to_vec() });
    assert_eq!(told(&queue), [Reply::Ok], "answered, and told nothing of what was before");
    (client, queue)
}

/// A pane that runs `program`, under `parent`, called `pane-ID` by the test server; the receiver is what the pane would be typed.
pub(super) fn pane_of(server: &Server, id: u32, parent: Option<u32>, program: &str) -> (Arc<Pane>, mpsc::Receiver<Vec<u8>>) {
    let typed = server.add_test_pane(id, parent, program, None);
    (server.pane(id).expect("the pane"), typed)
}

/// What the reader of a pane does with what the program printed: the terminal takes it, and what the terminal collected is dealt with.
fn prints(server: &Server, pane: &Arc<Pane>, text: &str) {
    let mut guard = lock(&pane.inner);
    let inner = &mut *guard;
    inner.parse_output(text.as_bytes());
    answer(server, pane, inner);
}

// ---- who is told, and of what -------------------------------------------------------------------------------------------------

#[test]
fn a_connection_that_says_events_is_answered_and_told_nothing_of_what_came_before_it() {
    let server = Server::new_test_server();
    let (_pane, _typed) = pane_of(&server, A, None, "claude");
    server.say_test_pane(A, AgentState::Working, Some("Claude Code"), Some("reading"));
    assert!(!server.listening(), "nobody listens yet");
    let (line, queue) = seat(&server, 11, 1024);
    server.handle(&line, Request::Events { panes: Vec::new(), kinds: Vec::new() });
    assert!(server.listening());
    assert_eq!(told(&queue), [Reply::Ok], "the answer is `Ok`, and nothing of what was before it");
}

#[test]
fn a_connection_that_did_not_ask_is_told_no_event() {
    let server = Server::new_test_server();
    let (_pane, _typed) = pane_of(&server, A, None, "claude");
    let (_listening, queue) = listener(&server, 11, &[], &[]);
    let (_other, other_queue) = seat(&server, 12, 1024);
    server.say_test_pane(A, AgentState::Working, Some("Claude Code"), Some("reading"));
    assert_eq!(kinds(&heard(&queue)), [EventKind::State]);
    assert!(heard(&other_queue).is_empty(), "a window, or a command that said nothing of the kind, is told news of the panes as it always was and no event");
}

#[test]
fn what_a_stand_in_prints_and_ends_with_is_told_in_the_order_it_came_with_the_pane_as_it_stood() {
    let server = Server::new_test_server();
    let (_manager, _manager_typed) = pane_of(&server, MANAGER, None, "claude");
    let (pane, _typed) = pane_of(&server, A, Some(MANAGER), "sh");
    let (_line, queue) = listener(&server, 11, &[], &[]);
    // A program that sets its title, rings the bell and ends with 3.
    prints(&server, &pane, "\x1b]0;stand-in\x07");
    prints(&server, &pane, "\x07");
    server.pane_exited(&pane, 3);
    let events = heard(&queue);
    assert_eq!(kinds(&events), [EventKind::Title, EventKind::Bell, EventKind::Exited]);
    for event in &events {
        assert_eq!((event.pane, event.name.as_deref(), event.program.as_str(), event.parent), (A, Some("pane-7201"), "sh", Some(MANAGER)), "{event:?}");
    }
    assert_eq!(events[0].title.as_deref(), Some("stand-in"), "the title is the one that was set");
    assert_eq!(events[1].title.as_deref(), Some("stand-in"), "the bell comes with the pane as it stood: its title is there already");
    assert_eq!((events[0].exited, events[1].exited, events[2].exited), (None, None, Some(3)), "only the end has a code");
    assert_eq!(events[2].state, None, "and the end takes what an agent said with it");
}

#[test]
fn a_title_is_told_when_it_changes_and_when_it_is_taken_back_and_not_when_it_is_set_again_to_the_same_words() {
    let server = Server::new_test_server();
    let (pane, _typed) = pane_of(&server, A, None, "sh");
    let (_line, queue) = listener(&server, 11, &[], &[EventKind::Title]);
    prints(&server, &pane, "\x1b]2;build\x07");
    prints(&server, &pane, "\x1b]2;build\x07");
    prints(&server, &pane, "\x1b]2;tests\x07");
    prints(&server, &pane, "\x1b]2;\x07");
    prints(&server, &pane, "\x1b]2;\x07");
    let titles: Vec<Option<String>> = heard(&queue).into_iter().map(|event| event.title).collect();
    assert_eq!(titles, [Some("build".to_string()), Some("tests".to_string()), None], "one for each change, and an empty title is no title");
}

#[test]
fn a_ring_in_a_burst_is_told_once_and_a_ring_after_the_gap_is_told_again_and_each_pane_has_its_own() {
    let server = Server::new_test_server();
    let (a, _a_typed) = pane_of(&server, A, None, "sh");
    let (b, _b_typed) = pane_of(&server, B, None, "sh");
    let (_line, queue) = listener(&server, 11, &[], &[EventKind::Bell]);
    let start = Instant::now();
    let ring = |pane: &Arc<Pane>, at: Instant| server.bell_rang_at(pane, &lock(&pane.inner), at);
    ring(&a, start);
    ring(&a, start + pane_events::BELL_GAP / 2);
    ring(&b, start + pane_events::BELL_GAP / 2);
    ring(&a, start + pane_events::BELL_GAP);
    let rang: Vec<u32> = heard(&queue).iter().map(|event| event.pane).collect();
    assert_eq!(rang, [A, B, A], "the second ring of A came inside the gap, the third after it; B was not rung before");
}

#[test]
fn a_pane_that_rings_a_thousand_times_in_one_read_is_one_bell_in_the_line() {
    let server = Server::new_test_server();
    let (pane, _typed) = pane_of(&server, A, None, "sh");
    let (_line, queue) = listener(&server, 11, &[], &[EventKind::Bell]);
    prints(&server, &pane, &"\x07".repeat(1000));
    assert_eq!(heard(&queue).len(), 1, "what the terminal collected of a thousand rings is one, and the gap holds the rest");
    assert!(lock(&pane.inner).events.0.lock().unwrap().is_empty(), "and nothing is left in what the terminal collected");
}

#[test]
fn an_agents_state_is_told_when_it_changes_with_its_words_and_not_when_only_what_it_does_does() {
    let server = Server::new_test_server();
    let (pane, _typed) = pane_of(&server, A, None, "claude");
    let (_line, queue) = listener(&server, 11, &[], &[EventKind::State]);
    server.say_test_pane(A, AgentState::Working, Some("Claude Code"), Some("reading"));
    server.say_test_pane(A, AgentState::Working, Some("Claude Code"), Some("reading"));
    // A step that only changes what the agent is doing leaves its state and its words as they were.
    server.apply_said(&pane, &mut lock(&pane.inner), Said { activity: Some("editing".into()), ..Said::of(AgentState::Working, Some("reading")) });
    server.say_test_pane(A, AgentState::Waiting, Some("Claude Code"), Some("needs a file"));
    server.say_test_pane(A, AgentState::Done, Some("Claude Code"), None);
    server.say_test_pane(A, AgentState::Done, Some("Claude Code"), None);
    let told: Vec<(Option<AgentState>, Option<String>)> = heard(&queue).into_iter().map(|event| (event.state, event.message)).collect();
    assert_eq!(
        told,
        [
            (Some(AgentState::Working), Some("reading".to_string())),
            (Some(AgentState::Waiting), Some("needs a file".to_string())),
            (Some(AgentState::Done), None),
        ],
        "each change once, with its words; the same word again, a step and a second end are no news"
    );
}

#[test]
fn what_the_agent_said_going_away_is_told_as_no_state() {
    let server = Server::new_test_server();
    let (pane, _typed) = pane_of(&server, A, None, "claude");
    server.say_test_pane(A, AgentState::Working, Some("Claude Code"), Some("reading"));
    let (_line, queue) = listener(&server, 11, &[], &[EventKind::State]);
    // The agent has nothing to tell and what it said is gone (`Said::nothing`), as it is when the shell is back in front.
    server.apply_said(&pane, &mut lock(&pane.inner), Said::nothing());
    let events = heard(&queue);
    assert_eq!(kinds(&events), [EventKind::State]);
    assert_eq!((events[0].state, events[0].message.as_deref()), (None, None), "no state, and no words with it");
}

#[test]
fn a_pane_that_is_closed_is_told_as_gone_once_and_its_program_ending_after_that_is_not_told() {
    let server = Server::new_test_server();
    let (pane, _typed) = pane_of(&server, A, None, "sh");
    let (_line, queue) = listener(&server, 11, &[], &[]);
    prints(&server, &pane, "\x07");
    assert_eq!(server.held_for_listeners(), (1, 1), "the bell of the pane is counted while it is there");
    // The test pane has no process to hang up.
    lock(&pane.inner).exited = Some(0);
    assert!(server.close_one(A));
    // The program ends because it was hung up: the thread that waits for it tells the server, which no longer holds the pane.
    server.pane_exited(&pane, 1);
    let events = heard(&queue);
    assert_eq!(kinds(&events), [EventKind::Bell, EventKind::Gone]);
    assert_eq!((events[1].pane, events[1].name.as_deref()), (A, Some("pane-7201")), "the pane as it was when it went");
    assert_eq!(server.held_for_listeners(), (1, 0), "and what was counted of its bells goes with it");
}

#[test]
fn an_end_leaves_the_pane_in_the_server_until_it_is_closed_and_the_close_is_told_after_it() {
    let server = Server::new_test_server();
    let (pane, _typed) = pane_of(&server, A, None, "claude");
    server.say_test_pane(A, AgentState::Working, Some("Claude Code"), Some("reading"));
    let (_line, queue) = listener(&server, 11, &[], &[]);
    server.pane_exited(&pane, 0);
    assert!(server.close_one(A));
    let events = heard(&queue);
    assert_eq!(kinds(&events), [EventKind::Exited, EventKind::Gone]);
    assert_eq!((events[0].exited, events[0].state), (Some(0), None), "a program that ended says no more of what it was doing");
}

#[test]
fn a_pane_that_appears_is_told_with_its_number_name_program_folder_and_parent() {
    let server = Server::new_test_server();
    let (_manager, _manager_typed) = pane_of(&server, MANAGER, None, "claude");
    let (pane, _typed) = pane_of(&server, A, Some(MANAGER), "zsh");
    let (_line, queue) = listener(&server, 11, &[], &[]);
    server.pane_appeared(&pane);
    let events = heard(&queue);
    assert_eq!(kinds(&events), [EventKind::Appeared]);
    let event = &events[0];
    assert_eq!((event.pane, event.name.as_deref(), event.program.as_str(), event.parent), (A, Some("pane-7201"), "zsh", Some(MANAGER)));
    assert_eq!(event.folder.as_deref(), Some("/tmp/project"), "the folder it was started in");
    assert_eq!((event.state, event.exited), (None, None));
}

#[test]
fn a_server_that_nobody_listens_to_tells_nothing_and_keeps_nothing() {
    let server = Server::new_test_server();
    let (pane, _typed) = pane_of(&server, A, None, "claude");
    prints(&server, &pane, "\x1b]2;title\x07\x07");
    server.say_test_pane(A, AgentState::Working, Some("Claude Code"), Some("reading"));
    server.pane_appeared(&pane);
    assert!(!server.listening());
    assert_eq!(server.held_for_listeners(), (0, 0), "no connection and no bell is held");
    server.pane_exited(&pane, 0);
    assert!(server.close_one(A));
    assert_eq!(server.held_for_listeners(), (0, 0));
}

// ---- what each connection asked for -------------------------------------------------------------------------------------------

#[test]
fn each_connection_is_told_what_it_asked_for_and_asking_again_changes_it() {
    let server = Server::new_test_server();
    let (a, _a_typed) = pane_of(&server, A, None, "sh");
    let (b, _b_typed) = pane_of(&server, B, None, "sh");
    let (_everything, everything) = listener(&server, 11, &[], &[]);
    let (only_a_line, only_a) = listener(&server, 12, &[A], &[]);
    let (_only_bells, only_bells) = listener(&server, 13, &[], &[EventKind::Bell]);
    let (_b_titles_and_bells, b_titles_and_bells) = listener(&server, 14, &[B], &[EventKind::Title, EventKind::Bell]);
    prints(&server, &a, "\x1b]2;one\x07");
    prints(&server, &a, "\x07");
    prints(&server, &b, "\x07");
    let of = |queue: &mpsc::Receiver<Frame>| -> Vec<(u32, EventKind)> { heard(queue).into_iter().map(|event| (event.pane, event.kind)).collect() };
    assert_eq!(of(&everything), [(A, EventKind::Title), (A, EventKind::Bell), (B, EventKind::Bell)]);
    assert_eq!(of(&only_a), [(A, EventKind::Title), (A, EventKind::Bell)], "the panes asked for");
    assert_eq!(of(&only_bells), [(A, EventKind::Bell), (B, EventKind::Bell)], "the kinds asked for");
    assert_eq!(of(&b_titles_and_bells), [(B, EventKind::Bell)], "a pane and a kind asked for are both held to");

    // The second connection says it again, for the other pane: it is the same listener, told what it asks now.
    server.handle(&only_a_line, Request::Events { panes: vec![B], kinds: Vec::new() });
    assert_eq!(server.held_for_listeners().0, 4, "one listener for each connection, however often it said it");
    prints(&server, &a, "\x1b]2;two\x07");
    prints(&server, &b, "\x1b]2;two\x07");
    let now = told(&only_a);
    assert_eq!(now.first(), Some(&Reply::Ok), "it is answered again");
    let titles: Vec<(u32, EventKind)> = now.into_iter().filter_map(|reply| match reply { Reply::Event(event) => Some((event.pane, event.kind)), _ => None }).collect();
    assert_eq!(titles, [(B, EventKind::Title)], "and from then on the title of B is told and not that of A");
}

// ---- a listener never holds up a pane ---------------------------------------------------------------------------------------

#[test]
fn a_line_that_is_full_is_cut_and_the_pane_that_told_it_is_not_held_up() {
    let server = Server::new_test_server();
    let (pane, _typed) = pane_of(&server, A, None, "sh");
    let (slow, slow_queue) = seat(&server, 11, 2);
    server.handle(&slow, Request::Events { panes: Vec::new(), kinds: Vec::new() });
    let (_fast, fast_queue) = listener(&server, 12, &[], &[]);
    let began = Instant::now();
    for _ in 0..4 {
        server.tell_event(EventKind::Bell, &pane, &lock(&pane.inner));
    }
    assert!(began.elapsed() < crate::testkit::slack_below(Duration::from_secs(5), Duration::from_secs(10)), "a window's line is waited for up to ten seconds; a listener's never is");
    assert!(!slow.alive.load(Ordering::Acquire), "the connection that could not keep up is closed");
    assert_eq!(server.held_for_listeners().0, 1, "and is no listener any more; the one that keeps up is");
    assert_eq!(heard(&fast_queue).len(), 4, "the one that keeps up is told all four");
    drop(slow_queue);
}

#[test]
fn a_connection_that_is_gone_is_forgotten_and_the_bells_that_were_counted_go_with_the_last_of_them() {
    let server = Server::new_test_server();
    let (pane, _typed) = pane_of(&server, A, None, "sh");
    let (_one, _one_queue) = listener(&server, 11, &[], &[]);
    let (_two, _two_queue) = listener(&server, 12, &[], &[]);
    prints(&server, &pane, "\x07");
    assert_eq!(server.held_for_listeners(), (2, 1));
    server.forget_events_of(11);
    assert_eq!(server.held_for_listeners(), (1, 1));
    server.forget_events_of(12);
    assert_eq!(server.held_for_listeners(), (0, 0));
    assert!(!server.listening(), "and a server that nobody listens to goes back to doing nothing for it");
}

#[test]
fn a_line_that_was_closed_by_its_own_end_is_let_go_of_at_the_next_event() {
    let server = Server::new_test_server();
    let (pane, _typed) = pane_of(&server, A, None, "sh");
    let (_gone, gone_queue) = listener(&server, 11, &[], &[]);
    drop(gone_queue);
    let (_here, here_queue) = listener(&server, 12, &[], &[]);
    server.tell_event(EventKind::Bell, &pane, &lock(&pane.inner));
    assert_eq!(server.held_for_listeners().0, 1, "the line with nobody at the end of its queue is dropped");
    assert_eq!(heard(&here_queue).len(), 1);
}
