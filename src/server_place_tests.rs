//! A start that every place for helpers refuses is held by the server when its connection said `queued` (`Request::Queues`, `server_place`): it is told where it stands, it goes in the order that the
//! starts of its Manager asked, it is answered with the server's refusal and how long it waited when the patience is over, and it leaves the line when its connection ends. The loop is driven with
//! a script of answers and a pause that only counts, so no clock is needed; the places are the server's test panes (no program, no terminal), so a start that goes is made by a starter of the
//! test, which seats a pane that is at work as a real one would be.

use super::placing::{PlaceBook, Standing, wait_held};
use super::*;
use crate::testkit::slack_for;
use std::sync::atomic::AtomicUsize;

/// A Manager and the first of its helpers (a pane's number is the key of stores that every test of the binary shares, so these are unusual).
const MANAGER: u32 = 6430;
const FIRST_HELPER: u32 = 6431;

/// What the helpers at work say to a start under `MANAGER`: the real refusal.
fn full(at_work: u32) -> String {
    at_work_refusal(MANAGER, at_work)
}

/// What a start is told when agents may not start agents at all: a refusal that no wait mends.
fn no_wait_mends() -> String {
    orchestration_off_refusal()
}

fn a_book() -> Mutex<PlaceBook> {
    Mutex::new(PlaceBook::default())
}

/// One run of `wait_held` for a start of `MANAGER` that is given `script` as its answers, one for each time it is made, and `gone_after` looks before its connection ends.
struct Run {
    result: Result<u32, String>,
    attempts: usize,
    said: Vec<Standing>,
    pauses: usize,
}

fn run(book: &Mutex<PlaceBook>, client: u64, patience: Duration, gone_after: usize, script: Vec<Result<u32, String>>) -> Run {
    let mut answers = script.into_iter();
    let (mut attempts, mut said, mut pauses, mut looks) = (0, Vec::new(), 0, 0);
    let result = wait_held(
        book,
        client,
        MANAGER,
        patience,
        || {
            attempts += 1;
            answers.next().expect("a start is made no more often than the script says")
        },
        || {
            looks += 1;
            looks > gone_after
        },
        |_| pauses += 1,
        |standing| said.push(standing),
    );
    Run { result, attempts, said, pauses }
}

/// A patience that a test does not come to the end of, however slow the machine: a look of a test takes a few milliseconds and counts as a second.
const A_FEW: Duration = Duration::from_secs(3600);
const NEVER: usize = usize::MAX;

#[test]
fn a_start_that_finds_a_place_goes_at_once_and_is_never_in_the_line() {
    let book = a_book();
    let run = run(&book, 1, A_FEW, NEVER, vec![Ok(7)]);
    assert_eq!(run.result, Ok(7));
    assert_eq!((run.attempts, run.pauses), (1, 0));
    assert!(run.said.is_empty(), "a start that goes is told nothing: {:?}", run.said);
    assert_eq!(lock(&book).waiting(), 0);
}

#[test]
fn a_start_that_every_place_refuses_says_where_it_stands_once_and_goes_when_a_place_is_free() {
    let book = a_book();
    let run = run(&book, 1, A_FEW, NEVER, vec![Err(full(2)), Err(full(2)), Ok(9)]);
    assert_eq!(run.result, Ok(9));
    assert_eq!((run.attempts, run.pauses), (3, 2));
    assert_eq!(run.said, [Standing { ahead: 0, working: 2 }], "it says so once, and not at each look");
    assert_eq!(lock(&book).waiting(), 0, "the start that went has left the line");
}

#[test]
fn a_refusal_that_no_wait_mends_is_given_back_at_once_and_leaves_no_row() {
    let book = a_book();
    let refusal = no_wait_mends();
    let run = run(&book, 1, A_FEW, NEVER, vec![Err(refusal.clone())]);
    assert_eq!(run.result, Err(refusal));
    assert_eq!((run.attempts, run.pauses), (1, 0));
    assert!(run.said.is_empty(), "{:?}", run.said);
    assert_eq!(lock(&book).waiting(), 0);
}

#[test]
fn when_the_patience_is_over_the_servers_refusal_comes_back_with_how_long_the_start_waited() {
    let book = a_book();
    let run = run(&book, 1, Duration::from_secs(3), NEVER, vec![Err(full(2)); 10]);
    let said = run.result.expect_err("no place came free");
    assert_eq!(said, format!("{}; it waited 3 seconds for a place and none came free", full(2)));
    assert!(said.starts_with(wire::REFUSED), "it ends the command with the code of a refusal: {said}");
    assert!(waits_for_a_place(&said), "and it is still the refusal of the helpers at work, which the server's other readers know");
    assert_eq!(lock(&book).waiting(), 0, "a start that was refused leaves the line");
}

#[test]
fn a_start_that_waits_for_its_turn_does_not_try_and_says_what_it_waited_for_when_its_patience_is_over() {
    let book = a_book();
    // A start of another connection, which asked before this one and is never made.
    lock(&book).join(2, MANAGER);
    let run = run(&book, 1, Duration::from_secs(2), NEVER, vec![]);
    let said = run.result.expect_err("its turn never came");
    assert_eq!(run.attempts, 0, "a start that is not the first of the line does not ask the places");
    assert!(said.starts_with(wire::REFUSED), "{said}");
    assert!(said.contains("waited 2 seconds for its turn") && said.contains("1 start that asked before it"), "{said}");
    assert_eq!(run.said, [Standing { ahead: 1, working: 0 }]);
    assert_eq!(lock(&book).waiting(), 1, "only its own place in the line was given up");
}

#[test]
fn a_start_of_another_manager_does_not_wait_for_the_line_of_this_one() {
    let book = a_book();
    lock(&book).join(2, MANAGER);
    let mut answers = vec![Ok(5_u32)].into_iter();
    let other = wait_held(&book, 3, MANAGER + 1, A_FEW, || answers.next().unwrap(), || false, |_| {}, |_| {});
    assert_eq!(other, Ok(5), "the places are each Manager's own");
}

#[test]
fn a_start_whose_connection_is_gone_stops_waiting_and_leaves_the_line() {
    let book = a_book();
    let run = run(&book, 1, A_FEW, 2, vec![Err(full(3)); 10]);
    let said = run.result.expect_err("the connection ended");
    assert!(said.contains("connection ended"), "{said}");
    assert_eq!(run.attempts, 3, "it asked the places at each look until the connection was found gone");
    assert_eq!(lock(&book).waiting(), 0);
}

#[test]
fn it_says_again_when_where_it_stands_changes_and_each_minute_when_it_does_not() {
    let book = a_book();
    let run = run(&book, 1, Duration::from_secs(185), NEVER, vec![Err(full(2)); 400]);
    assert!(run.result.is_err());
    // At the start, then each minute that stands as it did: 0, 60, 120 and 180 seconds of waiting.
    assert_eq!(run.said, [Standing { ahead: 0, working: 2 }; 4]);

    let book = a_book();
    let counts = [2, 2, 3, 3, 3, 1];
    let mut at = 0;
    let mut answers = move || {
        at += 1;
        if at <= counts.len() { Err(full(counts[at - 1])) } else { Ok(4) }
    };
    let mut said = Vec::new();
    let made = wait_held(&book, 1, MANAGER, A_FEW, &mut answers, || false, |_| {}, |standing| said.push(standing));
    assert_eq!(made, Ok(4));
    let working: Vec<u32> = said.iter().map(|standing| standing.working).collect();
    assert_eq!(working, [2, 3, 1], "each change of the number at work is said, and a number that stays is not said again");
}

#[test]
fn the_starts_of_one_manager_go_in_the_order_they_asked() {
    let book = std::sync::Arc::new(a_book());
    let places = std::sync::Arc::new(AtomicUsize::new(0));
    let order = std::sync::Arc::new(Mutex::new(Vec::new()));
    let start = |client: u64, name: &'static str| {
        let (book, places, order) = (book.clone(), places.clone(), order.clone());
        std::thread::spawn(move || {
            wait_held(
                &book,
                client,
                MANAGER,
                A_FEW,
                || {
                    // A place that is free is taken by the start that asks for it, and the next asks again.
                    if places.load(Ordering::SeqCst) == 0 {
                        return Err(full(2));
                    }
                    places.fetch_sub(1, Ordering::SeqCst);
                    // Written while the start still has its turn, so that the order is the order of the turns and not of two threads that return.
                    lock(&order).push(name);
                    Ok(client as u32)
                },
                || false,
                |_| std::thread::sleep(Duration::from_millis(2)),
                |_| {},
            )
        })
    };
    let first = start(1, "first");
    assert!(until(|| lock(&book).waiting() == 1), "the first start waits for a place");
    // One at a time: two threads that are started together take their places in either order, and the order that is asked after is the order of asking.
    let second = start(2, "second");
    assert!(until(|| lock(&book).waiting() == 2), "the second takes its place behind the first");
    let third = start(3, "third");
    assert!(until(|| lock(&book).waiting() == 3), "three starts wait");
    for freed in 1..=3 {
        places.fetch_add(1, Ordering::SeqCst);
        assert!(until(|| lock(&order).len() == freed), "a place that is freed is taken by one start");
    }
    assert_eq!((first.join().unwrap(), second.join().unwrap(), third.join().unwrap()), (Ok(1), Ok(2), Ok(3)));
    assert_eq!(*lock(&order), ["first", "second", "third"]);
    assert_eq!(lock(&book).waiting(), 0);
}

#[test]
fn a_start_goes_first_when_the_one_before_it_ends_with_its_connection() {
    let book = std::sync::Arc::new(a_book());
    lock(&book).join(2, MANAGER);
    let behind = {
        let book = book.clone();
        std::thread::spawn(move || wait_held(&book, 1, MANAGER, A_FEW, || Ok(8_u32), || false, |_| std::thread::sleep(Duration::from_millis(2)), |_| {}))
    };
    assert!(until(|| lock(&book).waiting() == 2), "it takes its place behind the other one");
    std::thread::sleep(Duration::from_millis(30));
    assert!(!behind.is_finished(), "it does not go while the start before it waits");
    lock(&book).forget(2);
    assert_eq!(behind.join().unwrap(), Ok(8), "the connection of the start before it ended, and this one goes");
}

#[test]
fn a_hung_up_connection_is_seen_and_a_quiet_one_or_one_with_something_to_read_is_not() {
    use super::placing::peer_has_left;
    let (ours, theirs) = UnixStream::pair().expect("a pair of sockets");
    assert!(!peer_has_left(&ours), "a quiet line is not hung up");
    {
        let mut theirs = &theirs;
        std::io::Write::write_all(&mut theirs, b"x").expect("a byte to the other end");
    }
    assert!(!peer_has_left(&ours), "a line with something to read is not hung up");
    assert!(!peer_has_left(&ours), "and looking took nothing off it");
    let mut ours_reader = &ours;
    let mut byte = [0_u8; 1];
    std::io::Read::read_exact(&mut ours_reader, &mut byte).expect("the byte is still there");
    drop(theirs);
    // Where a connection runs over the loopback (Windows) the end of the line takes a moment to arrive; a pair of Unix sockets has it at once.
    assert!(until(|| peer_has_left(&ours)), "a line whose other end is gone is hung up");
}

// ---- the server ----------------------------------------------------------------------------------------------------------------------------------------------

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

fn a_start() -> Launch {
    Launch { parent_pane: Some(MANAGER), ..Launch::default() }
}

/// The pause of a test: a moment, not the second that a look takes.
fn a_moment(_: Duration) {
    std::thread::sleep(Duration::from_millis(5));
}

/// The start of a test: a pane that is at work is seated, as a program that says it works would be.
fn seats_a_helper(server: &Arc<Server>) -> impl Fn(&Spawn, Option<String>) -> Result<(), String> + '_ {
    move |spawn, _name| {
        let _keyboard = server.add_test_pane(spawn.pane, spawn.parent_pane, "claude", None);
        server.say_test_pane(spawn.pane, AgentState::Working, Some("claude"), None);
        Ok(())
    }
}

#[test]
fn a_connection_that_did_not_say_queued_is_refused_at_once_as_it_was() {
    let (server, _keyboards) = full_family();
    let (client, queue, _far) = seat(&server, 1);
    let started = AtomicBool::new(false);
    let refused = server.launch_held_with(
        &client,
        a_start(),
        |_, _| {
            started.store(true, Ordering::SeqCst);
            Ok(())
        },
        a_moment,
    );
    let said = refused.expect_err("every place is taken");
    assert!(waits_for_a_place(&said), "{said}");
    assert!(!started.load(Ordering::SeqCst));
    let news = told(&queue);
    assert!(!news.iter().any(|reply| matches!(reply, Reply::Queued { .. })), "a connection that did not say it reads the news is not sent it: {news:?}");
    assert_eq!(lock(&server.place_book).waiting(), 0);
}

#[test]
fn a_held_start_is_told_where_it_stands_and_is_made_when_a_helper_ends() {
    let (server, _keyboards) = full_family();
    let (client, queue, _far) = seat(&server, 1);
    server.queues_declared(&client, 3600);
    let held = {
        let (server, client) = (server.clone(), client.clone());
        std::thread::spawn(move || server.launch_held_with(&client, a_start(), seats_a_helper(&server), a_moment))
    };
    assert!(until(|| lock(&server.place_book).waiting() == 1), "the start waits in the line of the server");
    server.say_test_pane(FIRST_HELPER, AgentState::Done, Some("claude"), None);
    let pane = held.join().unwrap().expect("a place was freed, and the start was made");
    assert!(server.pane(pane).is_some(), "the pane was seated");
    let news = told(&queue);
    let queued: Vec<&Reply> = news.iter().filter(|reply| matches!(reply, Reply::Queued { .. })).collect();
    assert_eq!(queued.len(), 1, "it was told once where it stood: {news:?}");
    assert!(matches!(queued[0], Reply::Queued { parent, ahead: 0, working } if *parent == MANAGER && *working == cap()), "{queued:?}");
    assert_eq!(lock(&server.place_book).waiting(), 0, "the start that was made has left the line");
}

#[test]
fn two_held_starts_of_one_manager_take_the_places_in_the_order_they_asked_one_for_each_helper_that_ends() {
    let (server, _keyboards) = full_family();
    let (first, _first_news, _first_far) = seat(&server, 1);
    let (second, _second_news, _second_far) = seat(&server, 2);
    server.queues_declared(&first, 3600);
    server.queues_declared(&second, 3600);
    let made = Arc::new(Mutex::new(Vec::new()));
    let hold = |client: &Arc<Client>, name: &'static str| {
        let (server, client, made) = (server.clone(), client.clone(), made.clone());
        std::thread::spawn(move || {
            let seat = seats_a_helper(&server);
            server.launch_held_with(
                &client,
                a_start(),
                |spawn, name_of| {
                    lock(&made).push(name);
                    seat(spawn, name_of)
                },
                a_moment,
            )
        })
    };
    let one = hold(&first, "first");
    assert!(until(|| lock(&server.place_book).waiting() == 1));
    let two = hold(&second, "second");
    assert!(until(|| lock(&server.place_book).waiting() == 2));

    // One helper ends: the start that asked first takes its place, and the helper it made is at work, so the second start still waits.
    server.say_test_pane(FIRST_HELPER, AgentState::Done, Some("claude"), None);
    one.join().unwrap().expect("the first start was made");
    std::thread::sleep(Duration::from_millis(60));
    assert_eq!(*lock(&made), ["first"], "one place was freed, and one start was made");
    assert_eq!(lock(&server.place_book).waiting(), 1, "the second start still waits");

    server.say_test_pane(FIRST_HELPER + 1, AgentState::Done, Some("claude"), None);
    two.join().unwrap().expect("the second start was made");
    assert_eq!(*lock(&made), ["first", "second"]);
}

#[test]
fn a_connection_that_ends_leaves_no_row_and_no_word_in_the_server() {
    let (server, _keyboards) = full_family();
    let (client, _queue, _far) = seat(&server, 1);
    server.queues_declared(&client, 600);
    lock(&server.place_book).join(client.id, MANAGER);
    assert_eq!(lock(&server.place_book).patience_of(client.id), Some(600));
    server.forget_waiter(client.id);
    assert_eq!(lock(&server.place_book).waiting(), 0, "its start left the line with it");
    assert_eq!(lock(&server.place_book).patience_of(client.id), None, "and the server forgot what it had said");
}

#[test]
fn the_patience_that_a_command_line_asks_for_is_kept_between_one_second_and_an_hour() {
    let server = Server::new_test_server();
    let (client, _queue, _far) = seat(&server, 1);
    server.queues_declared(&client, 0);
    assert_eq!(lock(&server.place_book).patience_of(client.id), Some(1));
    server.queues_declared(&client, u32::MAX);
    assert_eq!(lock(&server.place_book).patience_of(client.id), Some(3600));
    server.queues_declared(&client, 1200);
    assert_eq!(lock(&server.place_book).patience_of(client.id), Some(1200));
}

/// The whole of it over a connection: a command line says `Request::Queues`, asks for a start while every place is taken, hears where it stands, and is given the refusal and how long it waited
/// when the patience is over; the server's end of the connection leaves nothing behind. No program is started: the places stay taken.
#[test]
fn a_command_line_is_held_over_a_real_connection_and_answered_with_the_refusal_when_its_patience_is_over() {
    let (server, _keyboards) = full_family();
    let (theirs, ours) = UnixStream::pair().expect("a pair of sockets");
    let serving = {
        let server = server.clone();
        std::thread::spawn(move || server.serve(theirs))
    };
    let mut line = Line::over(ours).expect("the welcome");
    assert!(line.serves(wire::READS_QUEUED), "the server says that it reads `Queues`");
    line.send(&Request::Queues { patience_secs: 1 }).expect("the ask is said");
    let mut news = Vec::new();
    let answer = line
        .call_hearing(&Request::Launch(a_start()), Duration::from_secs(60), |reply| news.push(reply.clone()))
        .expect("an answer comes");
    let Reply::Error { message, .. } = answer else { panic!("the start was not refused: {answer:?}") };
    assert!(message.starts_with(wire::REFUSED) && message.ends_with("it waited 1 second for a place and none came free"), "{message}");
    assert!(matches!(news.as_slice(), [Reply::Queued { parent, ahead: 0, working }] if *parent == MANAGER && *working == cap()), "{news:?}");
    assert_eq!(lock(&server.place_book).waiting(), 0, "the start that was refused has left the line");
    drop(line);
    assert!(until(|| serving.is_finished()), "the server's end of the connection ends with it");
    assert_eq!(lock(&server.place_book).declared(), 0, "and what it said of itself goes with it");
}
