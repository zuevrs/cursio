//! A start of a window that every place for helpers refuses, held in a thread of the server's own (`Request::QueuesApart`, `server_place`): it is told by its key where it stands and what came of it, and the window's
//! connection goes on serving the window meanwhile. The hostile cases are here: a window that closes while its start waits, a place that comes free while the window is gone, two windows that ask at the cap, a second
//! start of one window, and a command line and a window that wait in one line. The starts are made by a starter of the test (a pane that is at work, no program, no terminal), and the pause between two looks is a
//! moment, or a gate that the test opens, so no test waits for the second that a look takes; the two tests over a real connection do.

use super::placing::{PlaceBook, Standing, Taking};
use super::*;
use crate::testkit::slack_for;
use crate::wire::StartNews;
use std::cell::RefCell;
use std::sync::atomic::AtomicUsize;

/// A Manager and the first of its helpers (a pane's number is the key of stores that every test of the binary shares, so these are unusual).
const MANAGER: u32 = 6460;
const FIRST_HELPER: u32 = 6461;
/// A Manager with no helper at work, whose places are free.
const OTHER_MANAGER: u32 = 6490;

/// How many helpers a Manager may have at work: the config's, which is the default in a test's own home.
fn cap() -> u32 {
    config::Config::load().0.orchestration.max_children
}

/// A Manager with as many helpers at work as the cap allows. The receivers are the panes' keyboards, kept so that nothing the server types into a pane goes nowhere.
fn full_family() -> (Arc<Server>, Vec<mpsc::Receiver<Vec<u8>>>) {
    let server = Server::new_test_server();
    let mut keyboards = vec![server.add_test_pane(MANAGER, None, "claude", None)];
    for at in 0..cap() {
        let helper = FIRST_HELPER + at;
        keyboards.push(server.add_test_pane(helper, Some(MANAGER), "claude", None));
        server.say_test_pane(helper, AgentState::Working, Some("claude"), None);
    }
    (server, keyboards)
}

/// A connection of the server and what it is sent. The far end of its socket goes with it: a test keeps it, for a line whose other end is gone is a connection that has ended.
fn seat(server: &Server, id: u64) -> (Arc<Client>, mpsc::Receiver<Frame>, UnixStream) {
    let (out, queue) = mpsc::sync_channel::<Frame>(1024);
    let (stream, far_end) = UnixStream::pair().expect("a pair of sockets");
    let client = Arc::new(Client { id, out, stream, alive: Arc::new(AtomicBool::new(true)), outside: true, native: false, feeds: AtomicBool::new(false), tabs: false, lag: Arc::new(Lag::default()) });
    lock(&server.clients).push(client.clone());
    (client, queue, far_end)
}

/// What a connection was sent since it was last read, oldest first.
fn told(queue: &mpsc::Receiver<Frame>) -> Vec<Reply> {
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

fn until(ready: impl Fn() -> bool) -> bool {
    let end = Instant::now() + slack_for(Duration::from_secs(10));
    while Instant::now() < end {
        if ready() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    ready()
}

/// Reads what a connection is sent until `found` says that a reply is the one that is waited for, and adds everything read to `news`.
fn told_until(queue: &mpsc::Receiver<Frame>, news: &mut Vec<Reply>, found: impl Fn(&Reply) -> bool) {
    let heard = RefCell::new(std::mem::take(news));
    let came = until(|| {
        heard.borrow_mut().extend(told(queue));
        heard.borrow().iter().any(&found)
    });
    *news = heard.into_inner();
    assert!(came, "the window was not told what the test waited for: {news:?}");
}

fn is_waiting(reply: &Reply) -> bool {
    matches!(reply, Reply::Start { what: StartNews::Waits { .. }, .. })
}

fn is_made(reply: &Reply) -> bool {
    matches!(reply, Reply::Start { what: StartNews::Made { .. }, .. })
}

fn is_refused(reply: &Reply) -> bool {
    matches!(reply, Reply::Start { what: StartNews::Refused { .. }, .. })
}

/// What a window was told of the start that it holds under `key`, oldest first.
fn start_news(news: &[Reply], key: &str) -> Vec<StartNews> {
    news.iter()
        .filter_map(|reply| match reply {
            Reply::Start { key: told, what, .. } if told == key => Some(what.clone()),
            _ => None,
        })
        .collect()
}

/// Whether the server's book says that `waiting` starts are in a line and `held` of them are held for a window. One look at the book: a second lock in the same expression would wait for the first.
fn book_is(server: &Server, waiting: usize, held: usize) -> bool {
    let book = lock(&server.place_book);
    book.waiting() == waiting && book.held_apart() == held
}

/// The start of a window: under the Manager, with the key that its answers are told by.
fn a_start(key: &str) -> Launch {
    Launch { parent_pane: Some(MANAGER), idem: Some(key.to_string()), ..Launch::default() }
}

/// The start of a command line: under the Manager, with no key.
fn a_keyless_start() -> Launch {
    Launch { parent_pane: Some(MANAGER), ..Launch::default() }
}

/// The pause of a test: a moment, not the second that a look takes. A start that waits says where it stands again after a minute of looks, which is sixty of them whatever a look takes in time, so the moment is long
/// enough that a test that is slow to read what it was told on a busy machine does not meet a second word that it does not wait for.
fn a_moment(_: Duration) {
    std::thread::sleep(Duration::from_millis(25));
}

/// A pause that waits at each look until the test lets it go on, so that a test can do what it does between two looks. A gate that the test has dropped is a moment, as `a_moment` is.
#[cfg(unix)]
fn a_gate() -> (impl FnMut(Duration) + Send + 'static, mpsc::Sender<()>) {
    let (let_go, gate) = mpsc::channel::<()>();
    let pause = move |_: Duration| {
        if gate.recv().is_err() {
            a_moment(Duration::ZERO);
        }
    };
    (pause, let_go)
}

/// What a held start of a test did: how many panes its starter made, and whether the thread that held the start is over. The starter holds one end of a line, and a thread that is over drops the starter, so the
/// line is closed from the other end when the thread has said its last word.
struct Held {
    made: Arc<AtomicUsize>,
    over: mpsc::Receiver<()>,
}

impl Held {
    fn made(&self) -> usize {
        self.made.load(Ordering::SeqCst)
    }

    fn thread_is_over(&self) -> bool {
        matches!(self.over.try_recv(), Err(mpsc::TryRecvError::Disconnected))
    }
}

/// The start of a test: a pane that is at work is seated, as a program that says it works would be, and counted.
fn a_starter(server: &Arc<Server>) -> (impl Fn(&Spawn, Option<String>) -> Result<(), String> + Send + 'static, Held) {
    let server = server.clone();
    let made = Arc::new(AtomicUsize::new(0));
    let counted = made.clone();
    let (alive, over) = mpsc::channel::<()>();
    let starter = move |spawn: &Spawn, _name: Option<String>| -> Result<(), String> {
        let _alive = &alive;
        let _keyboard = server.add_test_pane(spawn.pane, spawn.parent_pane, "claude", None);
        server.say_test_pane(spawn.pane, AgentState::Working, Some("claude"), None);
        counted.fetch_add(1, Ordering::SeqCst);
        Ok(())
    };
    (starter, Held { made, over })
}

#[test]
fn a_start_of_a_window_that_every_place_refuses_waits_in_a_thread_of_its_own_and_is_told_by_its_key_until_a_helper_ends() {
    let (server, _keyboards) = full_family();
    let (window, queue, _far) = seat(&server, 1);
    server.queues_apart_declared(&window, 3600);
    let (starter, held) = a_starter(&server);
    let answer = server.launch_apart_with(&window, a_start("bring-back-1"), starter, a_moment);
    assert_eq!(answer, None, "the connection has nothing to answer: the start is the thread's now, and the connection goes back to its window");
    assert!(until(|| book_is(&server, 1, 1)), "the start waits in the line of the server and is held for its window");
    let mut news = Vec::new();
    told_until(&queue, &mut news, is_waiting);
    // Looks go by and where the start stands does not change: it is not told again.
    std::thread::sleep(Duration::from_millis(60));
    assert_eq!(held.made(), 0, "no place is free, so nothing is made");
    server.say_test_pane(FIRST_HELPER, AgentState::Done, Some("claude"), None);
    told_until(&queue, &mut news, is_made);
    let said = start_news(&news, "bring-back-1");
    let [StartNews::Waits { ahead: 0, working }, StartNews::Made { pane }] = said.as_slice() else { panic!("told once where it stood, and then that it was made: {said:?}") };
    assert_eq!(*working, cap());
    assert!(server.pane(*pane).is_some(), "the pane was seated");
    assert_eq!(held.made(), 1);
    assert!(until(|| book_is(&server, 0, 0)), "the start that was made has left the line and is held no more");
    // The start is answered by its key and by nothing else, and the windows are told of the refusal once, when the wait began, and not at each look.
    assert!(news.iter().all(|reply| !matches!(reply, Reply::Launched { .. } | Reply::Error { .. })), "{news:?}");
    assert_eq!(news.iter().filter(|reply| matches!(reply, Reply::Refused { parent, .. } if *parent == MANAGER)).count(), 1, "{news:?}");
}

#[test]
fn a_window_start_that_finds_a_place_is_made_at_once_and_is_told_only_that_it_was_made() {
    let server = Server::new_test_server();
    let _manager = server.add_test_pane(MANAGER, None, "claude", None);
    let (window, queue, _far) = seat(&server, 1);
    server.queues_apart_declared(&window, 3600);
    let (starter, held) = a_starter(&server);
    assert_eq!(server.launch_apart_with(&window, a_start("bring-back-1"), starter, a_moment), None);
    let mut news = Vec::new();
    told_until(&queue, &mut news, is_made);
    let said = start_news(&news, "bring-back-1");
    assert!(matches!(said.as_slice(), [StartNews::Made { .. }]), "a start that finds a place says nothing of waiting: {said:?}");
    assert_eq!(held.made(), 1);
    assert!(until(|| book_is(&server, 0, 0)));
    assert!(news.iter().all(|reply| !matches!(reply, Reply::Refused { .. })), "no window is told of a refusal that did not happen: {news:?}");
}

#[test]
fn a_held_start_is_dropped_when_its_window_closes_and_the_next_start_of_the_manager_does_not_wait_for_it() {
    let (server, _keyboards) = full_family();
    let (window, _queue, _far) = seat(&server, 1);
    server.queues_apart_declared(&window, 3600);
    let (starter, held) = a_starter(&server);
    assert_eq!(server.launch_apart_with(&window, a_start("bring-back-1"), starter, a_moment), None);
    assert!(until(|| book_is(&server, 1, 1)));
    // The window closes, as `serve` ends the connection of one: the line is cut, the start leaves the line, and the thread that held it goes.
    window.disconnect();
    server.forget_waiter(window.id);
    assert!(until(|| held.thread_is_over()), "the thread that held the start is over");
    assert!(book_is(&server, 0, 0), "nothing of the start is left in the line");
    assert_eq!(lock(&server.place_book).declared_apart(), 0, "and the server forgot what the window had said");
    // A helper ends: no pane is made for a window that is gone.
    server.say_test_pane(FIRST_HELPER, AgentState::Done, Some("claude"), None);
    std::thread::sleep(Duration::from_millis(60));
    assert_eq!(held.made(), 0);
    // The next start of the Manager does not wait for the one that was dropped: it finds no one in the line and a place free, and goes at once.
    let (other, other_queue, _other_far) = seat(&server, 2);
    server.queues_apart_declared(&other, 3600);
    let (starter, next) = a_starter(&server);
    assert_eq!(server.launch_apart_with(&other, a_start("bring-back-2"), starter, a_moment), None);
    let mut news = Vec::new();
    told_until(&other_queue, &mut news, is_made);
    assert_eq!(next.made(), 1);
    assert!(start_news(&news, "bring-back-2").iter().all(|what| !matches!(what, StartNews::Waits { .. })), "it was never in the line: {news:?}");
}

#[cfg(unix)]
#[test]
fn a_place_that_comes_free_while_the_window_is_gone_makes_nothing_for_it() {
    let (server, _keyboards) = full_family();
    let (window, queue, far) = seat(&server, 1);
    server.queues_apart_declared(&window, 3600);
    let (starter, held) = a_starter(&server);
    let (gate, let_go) = a_gate();
    assert_eq!(server.launch_apart_with(&window, a_start("bring-back-1"), starter, gate), None);
    let mut news = Vec::new();
    told_until(&queue, &mut news, is_waiting);
    // The window hangs up and, before the server has seen the end of its connection, a helper ends, so that a place is free when the start looks next. The thread is held at the gate until both have happened.
    // The far end is shut, and not only dropped: a program that another test starts in the same moment can inherit a copy of it (the descriptor is made close-on-exec a moment after it is made) and
    // keep the line open until it ends, so that a window that has hung up looked as if it had not, and a start was made for it. A shut line is seen as hung up whoever else holds the end.
    far.shutdown(std::net::Shutdown::Both).expect("the far end of the line is shut");
    drop(far);
    server.say_test_pane(FIRST_HELPER, AgentState::Done, Some("claude"), None);
    let_go.send(()).expect("the thread waits at the gate");
    assert!(until(|| held.thread_is_over()), "the thread of a start whose window is gone is over");
    assert_eq!(held.made(), 0, "no pane was made for a window that is not there");
    assert!(book_is(&server, 0, 0));
    news.extend(told(&queue));
    let said = start_news(&news, "bring-back-1");
    let Some(StartNews::Refused { message }) = said.last() else { panic!("the start ended with a word for its window: {said:?}") };
    assert!(message.contains("connection ended"), "{message}");
}

#[test]
fn two_windows_asking_at_the_cap_hear_only_their_own_start_and_the_places_go_in_the_order_they_asked() {
    let (server, _keyboards) = full_family();
    let (first, first_queue, _first_far) = seat(&server, 1);
    let (second, second_queue, _second_far) = seat(&server, 2);
    server.queues_apart_declared(&first, 3600);
    server.queues_apart_declared(&second, 3600);
    let (first_starter, first_held) = a_starter(&server);
    let (second_starter, second_held) = a_starter(&server);
    assert_eq!(server.launch_apart_with(&first, a_start("bring-back-1"), first_starter, a_moment), None);
    assert!(until(|| book_is(&server, 1, 1)), "the first start waits for a place");
    assert_eq!(server.launch_apart_with(&second, a_start("bring-back-2"), second_starter, a_moment), None);
    assert!(until(|| book_is(&server, 2, 2)), "the second window's start takes its place behind the first's: the places are the Manager's, whichever window asks");
    let (mut first_news, mut second_news) = (Vec::new(), Vec::new());
    told_until(&first_queue, &mut first_news, is_waiting);
    told_until(&second_queue, &mut second_news, is_waiting);
    assert_eq!(start_news(&first_news, "bring-back-1"), [StartNews::Waits { ahead: 0, working: cap() }]);
    assert_eq!(start_news(&second_news, "bring-back-2"), [StartNews::Waits { ahead: 1, working: 0 }], "it waits for its turn behind the first, and has asked for no place yet");
    assert!(first_news.iter().all(|reply| !matches!(reply, Reply::Start { key, .. } if key != "bring-back-1")), "{first_news:?}");
    assert!(second_news.iter().all(|reply| !matches!(reply, Reply::Start { key, .. } if key != "bring-back-2")), "{second_news:?}");
    // A helper ends: the start that asked first takes the place, and the helper that it makes is at work, so the place is taken again.
    server.say_test_pane(FIRST_HELPER, AgentState::Done, Some("claude"), None);
    told_until(&first_queue, &mut first_news, is_made);
    assert_eq!((first_held.made(), second_held.made()), (1, 0));
    // The second window is told that it is first in the line now and that every place is taken again, and nothing is made for it yet.
    told_until(&second_queue, &mut second_news, |reply| matches!(reply, Reply::Start { what: StartNews::Waits { ahead: 0, working }, .. } if *working == cap()));
    std::thread::sleep(Duration::from_millis(60));
    assert_eq!(second_held.made(), 0, "the helper that the first start made has taken the place that was free");
    server.say_test_pane(FIRST_HELPER + 1, AgentState::Done, Some("claude"), None);
    told_until(&second_queue, &mut second_news, is_made);
    assert_eq!((first_held.made(), second_held.made()), (1, 1));
    assert!(until(|| book_is(&server, 0, 0)));
}

#[test]
fn a_window_holds_one_start_at_a_time_a_second_is_made_or_refused_at_once_and_the_same_key_again_is_the_one_that_waits() {
    let (server, _keyboards) = full_family();
    let _other_manager = server.add_test_pane(OTHER_MANAGER, None, "claude", None);
    let (window, queue, _far) = seat(&server, 1);
    server.queues_apart_declared(&window, 3600);
    let (starter, held) = a_starter(&server);
    assert_eq!(server.launch_apart_with(&window, a_start("bring-back-1"), starter, a_moment), None);
    let mut news = Vec::new();
    told_until(&queue, &mut news, is_waiting);

    // A second start with a key of its own, under the same Manager, while the first waits: it is not held. Every place is taken, so it is refused at once, as a start was before a start could wait.
    let (second_starter, second) = a_starter(&server);
    assert_eq!(server.launch_apart_with(&window, a_start("bring-back-2"), second_starter, a_moment), None);
    news.extend(told(&queue));
    let said = start_news(&news, "bring-back-2");
    let [StartNews::Refused { message }] = said.as_slice() else { panic!("the second start is refused at once: {said:?}") };
    assert!(waits_for_a_place(message), "{message}");
    assert_eq!(second.made(), 0);
    assert!(book_is(&server, 1, 1), "only the first start is in the line");

    // A start under a Manager whose places are free is made at once, though the first still waits: that is all that the one-at-a-time rule costs.
    let (third_starter, third) = a_starter(&server);
    let free = Launch { parent_pane: Some(OTHER_MANAGER), idem: Some("bring-back-3".to_string()), ..Launch::default() };
    assert_eq!(server.launch_apart_with(&window, free, third_starter, a_moment), None);
    news.extend(told(&queue));
    let said = start_news(&news, "bring-back-3");
    assert!(matches!(said.as_slice(), [StartNews::Made { .. }]), "{said:?}");
    assert_eq!(third.made(), 1);

    // The same key asked again is the start that waits: no second thread, and the window is told again where it stands.
    let before = start_news(&news, "bring-back-1").len();
    let (again_starter, again) = a_starter(&server);
    assert_eq!(server.launch_apart_with(&window, a_start("bring-back-1"), again_starter, a_moment), None);
    news.extend(told(&queue));
    assert_eq!(start_news(&news, "bring-back-1").len(), before + 1, "{news:?}");
    assert!(book_is(&server, 1, 1), "nothing more was held");
    assert!(again.thread_is_over() && again.made() == 0, "the repeat was given no thread of its own");

    // The window closes: its start goes with it.
    window.disconnect();
    server.forget_waiter(window.id);
    assert!(until(|| held.thread_is_over()));
}

#[test]
fn when_the_patience_of_a_window_is_over_its_start_is_refused_in_the_words_a_command_line_is_given() {
    let (server, _keyboards) = full_family();
    let (window, queue, _far) = seat(&server, 1);
    server.queues_apart_declared(&window, 1);
    let (starter, held) = a_starter(&server);
    assert_eq!(server.launch_apart_with(&window, a_start("bring-back-1"), starter, a_moment), None);
    let mut news = Vec::new();
    told_until(&queue, &mut news, is_refused);
    let said = start_news(&news, "bring-back-1");
    let [StartNews::Waits { ahead: 0, .. }, StartNews::Refused { message }] = said.as_slice() else { panic!("told where it stood, once, and then refused: {said:?}") };
    assert!(message.starts_with(wire::REFUSED) && message.ends_with("; it waited 1 second for a place and none came free"), "{message}");
    assert!(waits_for_a_place(message), "it is still the refusal of the helpers at work, in the server's own words");
    assert_eq!(held.made(), 0);
    assert!(until(|| book_is(&server, 0, 0)), "a start that was refused has left the line");
}

#[test]
fn a_start_that_is_not_held_apart_is_given_back_to_be_answered_as_it_always_was() {
    let (server, _keyboards) = full_family();
    let (plain, plain_queue, _plain_far) = seat(&server, 1);
    let (line, line_queue, _line_far) = seat(&server, 2);
    let (window, window_queue, _window_far) = seat(&server, 3);
    server.queues_declared(&line, 3600);
    server.queues_apart_declared(&window, 3600);
    let blank = Launch { idem: Some("  ".to_string()), ..a_keyless_start() };
    let orphan = Launch { parent_pane: None, ..a_start("bring-back-1") };
    let cases = [
        (&plain, a_start("bring-back-1"), "a connection that never said the word"),
        (&line, a_start("bring-back-1"), "a command line, which its connection holds and no thread of its own"),
        (&window, a_keyless_start(), "a start with no key: the window could not tell which start an answer is about"),
        (&window, blank, "a key that is blank is none"),
        (&window, orphan, "a start under no Manager has no places to wait for"),
    ];
    for (client, launch, why) in cases {
        let (starter, held) = a_starter(&server);
        assert_eq!(server.launch_apart_with(client, launch.clone(), starter, a_moment), Some(launch), "{why}");
        assert!(held.thread_is_over() && held.made() == 0, "{why}: nothing was started or held");
    }
    assert!(book_is(&server, 0, 0));
    for queue in [&plain_queue, &line_queue, &window_queue] {
        assert!(told(queue).iter().all(|reply| !matches!(reply, Reply::Start { .. })), "there is no word of a start that was not held");
    }
}

#[test]
fn a_start_refused_before_it_was_tried_is_answered_by_its_key_to_a_window_that_holds_starts_apart_and_as_an_error_to_any_other() {
    let server = Server::new_test_server();
    let (window, _window_queue, _window_far) = seat(&server, 1);
    let (plain, _plain_queue, _plain_far) = seat(&server, 2);
    server.queues_apart_declared(&window, 60);
    let no = || "refused: this start asks for more than its Manager has".to_string();
    let launch = Request::Launch(a_start("bring-back-1"));
    assert_eq!(
        server.refusal_reply(&window, &launch, no()),
        Reply::Start { key: "bring-back-1".to_string(), parent: MANAGER, what: StartNews::Refused { message: no() } }
    );
    let error = Reply::Error { pane: None, message: no() };
    assert_eq!(server.refusal_reply(&plain, &launch, no()), error, "a connection that never said the word");
    assert_eq!(server.refusal_reply(&window, &Request::Launch(a_keyless_start()), no()), error, "a start with no key");
    assert_eq!(server.refusal_reply(&window, &Request::Launch(Launch { parent_pane: None, ..a_start("bring-back-1") }), no()), error, "a start under no Manager");
    assert_eq!(server.refusal_reply(&window, &Request::Close { pane: MANAGER }, no()), error, "a request that is no start");
}

#[test]
fn the_book_holds_one_start_of_a_window_at_a_time_keeps_it_when_the_window_says_the_word_again_and_forgets_it_with_the_window() {
    let mut book = PlaceBook::default();
    assert_eq!(book.take_apart(1, "a"), Taking::Busy, "a connection that did not say the word holds nothing");
    book.declare_apart(1, 30);
    assert_eq!(book.take_apart(1, "a"), Taking::Taken);
    assert_eq!(book.take_apart(1, "b"), Taking::Busy, "one at a time");
    assert_eq!(book.take_apart(1, "a"), Taking::Again(None), "the same key is the start that waits, of which nothing was said yet");
    book.said_apart(1, "a", Standing { ahead: 2, working: 6 });
    assert_eq!(book.take_apart(1, "a"), Taking::Again(Some(Standing { ahead: 2, working: 6 })));
    // A window says the word with each press: what it holds stays, and the patience is the last that it said.
    book.declare_apart(1, 90);
    assert_eq!((book.held_apart(), book.apart_patience_of(1)), (1, Some(90)));
    // Another window's starts are its own.
    book.declare_apart(2, 10);
    assert_eq!(book.take_apart(2, "a"), Taking::Taken);
    assert_eq!(book.held_apart(), 2);
    // The held start is over, made or not, and another may be held in its place.
    book.let_go_apart(1, "a");
    assert_eq!(book.take_apart(1, "b"), Taking::Taken);
    // A connection ends: all of it goes, and nothing of the other.
    book.forget(1);
    assert_eq!((book.held_apart(), book.declared_apart(), book.apart_patience_of(1), book.apart_patience_of(2)), (1, 1, None, Some(10)));
    assert_eq!(book.take_apart(1, "b"), Taking::Busy);
}

#[test]
fn the_patience_that_a_window_asks_for_is_kept_between_one_second_and_an_hour_and_is_not_a_command_lines() {
    let server = Server::new_test_server();
    let (window, _queue, _far) = seat(&server, 1);
    assert_eq!(lock(&server.place_book).apart_patience_of(window.id), None, "a window that did not say the word has none");
    server.queues_apart_declared(&window, 0);
    assert_eq!(lock(&server.place_book).apart_patience_of(window.id), Some(1));
    server.queues_apart_declared(&window, u32::MAX);
    assert_eq!(lock(&server.place_book).apart_patience_of(window.id), Some(3600));
    server.queues_apart_declared(&window, 1200);
    assert_eq!(lock(&server.place_book).apart_patience_of(window.id), Some(1200));
    assert_eq!(lock(&server.place_book).patience_of(window.id), None, "the word of a window is not the word of a command line");
}

#[test]
fn a_command_line_and_a_window_wait_in_one_line_and_each_is_told_in_its_own_words() {
    let (server, _keyboards) = full_family();
    let (line, line_queue, _line_far) = seat(&server, 1);
    let (window, window_queue, _window_far) = seat(&server, 2);
    server.queues_declared(&line, 3600);
    server.queues_apart_declared(&window, 3600);
    let (line_starter, _line_held) = a_starter(&server);
    let command = {
        let (server, line) = (server.clone(), line.clone());
        std::thread::spawn(move || server.launch_held_with(&line, a_keyless_start(), line_starter, a_moment))
    };
    assert!(until(|| book_is(&server, 1, 0)), "the command line's start waits");
    let (window_starter, window_held) = a_starter(&server);
    assert_eq!(server.launch_apart_with(&window, a_start("bring-back-1"), window_starter, a_moment), None);
    assert!(until(|| book_is(&server, 2, 1)), "the window's start takes its place behind the command line's");
    let mut news = Vec::new();
    told_until(&window_queue, &mut news, is_waiting);
    assert_eq!(start_news(&news, "bring-back-1"), [StartNews::Waits { ahead: 1, working: 0 }]);
    // A helper ends: the start that asked first is made, and the window's start still waits.
    server.say_test_pane(FIRST_HELPER, AgentState::Done, Some("claude"), None);
    let pane = command.join().unwrap().expect("the command line's start was made");
    assert!(server.pane(pane).is_some());
    assert_eq!(window_held.made(), 0);
    // Another ends: the window's start is made.
    server.say_test_pane(FIRST_HELPER + 1, AgentState::Done, Some("claude"), None);
    told_until(&window_queue, &mut news, is_made);
    assert_eq!(window_held.made(), 1);
    // The command line was told as it always was, once where it stood, and nothing by a key; the window was told by its key, and never as a command line is.
    let line_news = told(&line_queue);
    let queued: Vec<&Reply> = line_news.iter().filter(|reply| matches!(reply, Reply::Queued { .. })).collect();
    assert_eq!(queued.len(), 1, "{line_news:?}");
    assert!(matches!(queued[0], Reply::Queued { parent, ahead: 0, working } if *parent == MANAGER && *working == cap()), "{queued:?}");
    assert!(line_news.iter().all(|reply| !matches!(reply, Reply::Start { .. })), "{line_news:?}");
    assert!(news.iter().all(|reply| !matches!(reply, Reply::Queued { .. })), "{news:?}");
}

#[test]
fn a_start_that_cannot_be_given_a_thread_is_refused_with_the_reason_and_leaves_nothing_held() {
    let (server, _keyboards) = full_family();
    let (window, queue, _far) = seat(&server, 1);
    server.queues_apart_declared(&window, 3600);
    let (starter, held) = a_starter(&server);
    let refusal = threads::refuse("start waits");
    assert_eq!(server.launch_apart_with(&window, a_start("bring-back-1"), starter, a_moment), None);
    drop(refusal);
    let news = told(&queue);
    let said = start_news(&news, "bring-back-1");
    let [StartNews::Refused { message }] = said.as_slice() else { panic!("the start is refused with the reason: {news:?}") };
    assert!(message.starts_with("the start could not be held") && message.contains("the system has no thread to give"), "{message}");
    assert!(book_is(&server, 0, 0), "nothing is held for a start that has no thread");
    assert!(held.thread_is_over() && held.made() == 0);
    // The place that the start was to take is free again: the window asks once more, and the start is held then.
    let (starter, again) = a_starter(&server);
    assert_eq!(server.launch_apart_with(&window, a_start("bring-back-1"), starter, a_moment), None);
    assert!(until(|| book_is(&server, 1, 1)));
    window.disconnect();
    server.forget_waiter(window.id);
    assert!(until(|| again.thread_is_over()));
}

/// Reads what the server says over `line` until `found` says that a reply is the one that is waited for, and adds everything read to `heard`.
fn read_until(line: &mut Line, heard: &mut Vec<Reply>, found: impl Fn(&Reply) -> bool) {
    loop {
        let raw = wire::read_raw(&mut line.reader).expect("the server speaks until what is waited for has been said");
        let Ok(wire::Outgoing::Reply(reply)) = raw.into_outgoing() else { continue };
        let done = found(&reply);
        heard.push(reply);
        if done {
            return;
        }
    }
}

/// The whole of it over a connection: a window says `Request::QueuesApart`, asks for a start while every place is taken, hears where it stands, is answered when it asks for something else while the start waits, and
/// is given the refusal and how long the start waited when the patience is over. No program is started: the places stay taken.
#[test]
fn a_window_over_a_real_connection_goes_on_being_served_while_its_start_waits_and_is_told_the_refusal_when_its_patience_is_over() {
    let (server, _keyboards) = full_family();
    let (theirs, ours) = UnixStream::pair().expect("a pair of sockets");
    let serving = {
        let server = server.clone();
        std::thread::spawn(move || server.serve(theirs))
    };
    let mut line = Line::over(ours).expect("the welcome");
    assert!(line.serves(wire::READS_QUEUED_APART), "the server says that it reads `QueuesApart`");
    line.send(&Request::QueuesApart { patience_secs: 3 }).expect("the ask is said");
    line.send(&Request::Launch(a_start("bring-back-1"))).expect("the start is said");
    let mut heard = Vec::new();
    read_until(&mut line, &mut heard, is_waiting);
    // The start waits now. The window asks for the list of panes and is answered at once, which the server would not do if it waited for the start where it reads the window's requests.
    line.send(&Request::List).expect("the list is asked for");
    read_until(&mut line, &mut heard, |reply| matches!(reply, Reply::Panes(_)));
    assert!(!heard.iter().any(is_refused), "the list was answered while the start still waited: {heard:?}");
    read_until(&mut line, &mut heard, is_refused);
    let said = start_news(&heard, "bring-back-1");
    let [StartNews::Waits { ahead: 0, working }, StartNews::Refused { message }] = said.as_slice() else { panic!("told where it stood, once, and then refused: {said:?}") };
    assert_eq!(*working, cap());
    assert!(message.starts_with(wire::REFUSED) && message.ends_with("; it waited 3 seconds for a place and none came free"), "{message}");
    assert!(heard.iter().all(|reply| !matches!(reply, Reply::Launched { .. } | Reply::Error { .. })), "a start that is held is answered by its key and by nothing else: {heard:?}");
    drop(line);
    assert!(until(|| serving.is_finished()), "the server's end of the connection ends with it");
    assert!(book_is(&server, 0, 0), "the start that was refused has left the line");
    assert_eq!(lock(&server.place_book).declared_apart(), 0, "and what the window said of itself goes with it");
}

#[test]
fn a_window_that_hangs_up_while_its_start_waits_leaves_nothing_in_the_server() {
    let (server, _keyboards) = full_family();
    let (theirs, ours) = UnixStream::pair().expect("a pair of sockets");
    let serving = {
        let server = server.clone();
        std::thread::spawn(move || server.serve(theirs))
    };
    let mut line = Line::over(ours).expect("the welcome");
    line.send(&Request::QueuesApart { patience_secs: 3600 }).expect("the ask is said");
    line.send(&Request::Launch(a_start("bring-back-1"))).expect("the start is said");
    assert!(until(|| book_is(&server, 1, 1)), "the start waits in the line of the server and is held for its window");
    drop(line);
    assert!(until(|| serving.is_finished()), "the server's end of the connection ends with it");
    assert!(until(|| book_is(&server, 0, 0)), "the start left the line with its window");
    assert_eq!(lock(&server.place_book).declared_apart(), 0, "and what the window had said of itself is forgotten");
}
