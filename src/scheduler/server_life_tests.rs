//! A server that is started again gives the numbers of its panes again, and the pane of a seat is that number on the server that gave it and on no other: a run that waited on a Computer whose server was
//! started again neither reads, nor closes, nor says a prompt to the pane that has its number now (a person's Terminal, the seat of another run). What ties a seat to its server is noted for that seat alone (the Computer,
//! the number and the name of the run's pane), and a seat that cannot be shown to be its pane, because nothing is noted of it, is not acted on. The servers here are stand-ins over a pair of sockets or one
//! socket of the test's own, each saying its own number in its welcome and what it is told to close or say; no real server, no agent, no ssh.

use super::*;
use crate::config::MachineConfig;
use crate::os_socket::Stream as UnixStream;
use crate::wire::{Incoming, Reply, VERSION, control, pane_info_for_test, read_raw};
use std::io::Write as _;

/// The Computer that the runs are on, and the number that its server gives to the first pane that it starts: a server that was started again gives it again.
const FAR: &str = "box";
pub(super) const FIRST: u32 = 1 << 20;
/// A second Computer, whose server gives the same first number.
const OTHER: &str = "lab";

/// The panes that a stand-in server was told to close, in order.
type Closed = Arc<Mutex<Vec<u32>>>;

/// What a stand-in server on a socket of its own was told to do besides greeting and listing, in the words of the request, in order.
type Told = Arc<Mutex<Vec<String>>>;

/// What a server says when a connection greets it: the number that tells it from a server that was started again, and nothing else that these tests look at.
fn welcome(id: u64) -> Reply {
    Reply::Welcome {
        version: VERSION,
        server_id: id,
        pid: 1,
        panes: Vec::new(),
        chat_tokens: true,
        parent_panes: Vec::new(),
        plugins: false,
        manager: true,
        wake: None,
        park: true,
        reads: Vec::new(),
        build: None,
    }
}

/// A line to a stand-in server that says `id` in its welcome and lists `panes`, answers a start with the pane `FIRST` and a close with `Ok`, and puts down the panes that it is told to close.
pub(super) fn server_of(id: u64, panes: Vec<PaneInfo>) -> (Line, Closed) {
    let (client, server) = UnixStream::pair().unwrap();
    let closed: Closed = Arc::default();
    let told = closed.clone();
    std::thread::spawn(move || {
        let mut writer = server.try_clone().unwrap();
        let mut reader = std::io::BufReader::new(server);
        while let Ok(raw) = read_raw(&mut reader) {
            let Ok(Incoming::Request(request)) = raw.into_incoming() else { continue };
            let reply = match request {
                Request::Hello { .. } => welcome(id),
                Request::List => Reply::Panes(panes.clone()),
                Request::Launch(_) => Reply::Launched { pane: FIRST },
                Request::Close { pane } => {
                    lock(&told).push(pane);
                    Reply::Ok
                }
                _ => continue,
            };
            if writer.write_all(&control(&reply)).is_err() {
                break;
            }
        }
    });
    (Line::over(client).expect("the stand-in greets"), closed)
}

/// A line to a server that greeted and is gone since, as the line of a Computer that was switched off is: it still says the number that its server had, and whatever is asked over it fails.
fn lost(id: u64) -> Line {
    let (client, server) = UnixStream::pair().unwrap();
    std::thread::spawn(move || {
        let mut writer = server.try_clone().unwrap();
        let mut reader = std::io::BufReader::new(server);
        if let Ok(raw) = read_raw(&mut reader)
            && let Ok(Incoming::Request(Request::Hello { .. })) = raw.into_incoming()
        {
            let _ = writer.write_all(&control(&welcome(id)));
        }
    });
    Line::over(client).expect("the stand-in greets before it is gone")
}

/// A server on a socket of the test's own, as the one of this computer is: the first connection hears `ids[0]` in its welcome, the next `ids[1]`, and so on (a server that was started again between two
/// connections is a second number), and none is taken after the last. Every connection lists `panes`, starts a pane `FIRST`, shows a screen that is a Thread that is ready, and puts down the rest of
/// what it is told (a prompt that is said, a pane that is closed).
fn serving(name: &str, ids: Vec<u64>, panes: Vec<PaneInfo>) -> (PathBuf, Told) {
    let path = crate::testkit::scratch::socket_folder(&format!("held-{name}"), "w.sock").join("w.sock");
    let listener = crate::os_socket::Listener::bind(&path).expect("the stand-in listens");
    let told: Told = Arc::default();
    let put = told.clone();
    std::thread::spawn(move || {
        for id in ids {
            let Ok((stream, _)) = listener.accept() else { return };
            let (put, panes) = (put.clone(), panes.clone());
            std::thread::spawn(move || {
                let mut writer = stream.try_clone().unwrap();
                let mut reader = std::io::BufReader::new(stream);
                while let Ok(raw) = read_raw(&mut reader) {
                    let Ok(Incoming::Request(request)) = raw.into_incoming() else { continue };
                    let reply = match request {
                        Request::Hello { .. } => welcome(id),
                        Request::List => Reply::Panes(panes.clone()),
                        Request::Launch(_) => Reply::Launched { pane: FIRST },
                        Request::Read { pane, .. } => Reply::Text { pane, text: crate::control::THREAD_READY.to_string() },
                        other => {
                            lock(&put).push(format!("{other:?}"));
                            Reply::Ok
                        }
                    };
                    if writer.write_all(&control(&reply)).is_err() {
                        break;
                    }
                }
            });
        }
    });
    (path, told)
}

/// A pane of that number whose program goes on: an agent at work, or anything else that is running there.
pub(super) fn running(number: u32, name: &str, program: &str) -> PaneInfo {
    PaneInfo { process: program.into(), name: Some(name.into()), ..pane_info_for_test(number) }
}

/// A host that knows the Computers `lines` are to, with each line already open (so that nothing is connected, and no ssh is run).
fn host_on(lines: Vec<(&str, Line)>) -> Live {
    let mut config = Config::default();
    for (name, _) in &lines {
        config.machines.push(MachineConfig { name: (*name).into(), host: format!("{name}.invalid"), command: None, ssh_args: Vec::new(), watch: false });
    }
    let mut live = Live::new(config, PathBuf::from("/nonexistent/cursio.sock"));
    for (name, line) in lines {
        live.lines.open.insert(name.to_string(), line);
    }
    live
}

/// A host that knows the Computer `FAR`, with a line to its server that is already open.
fn host_with(line: Line) -> Live {
    host_on(vec![(FAR, line)])
}

/// The one run of the Computer `machine` that starts an agent and says nothing to it: its seat is named for the run, as the seat of every run is.
fn job_on(run: u64, machine: &str) -> Job {
    Job { run, name: format!("tests-{run}/run"), cwd: None, command: "claude".into(), prompt: None, machine: Some(machine.into()) }
}

fn job() -> Job {
    job_on(3, FAR)
}

/// What the server on the open line of `machine` has been told by now: a request that is answered is one that every request before it was handled for.
fn told_by_now_on(live: &mut Live, machine: &str) {
    let line = live.lines.open.get_mut(machine).expect("the line is open");
    line.call(&Request::List).expect("the stand-in answers");
}

fn told_by_now(live: &mut Live) {
    told_by_now_on(live, FAR);
}

/// Waits for the thread that says a run's prompt to be done with it, whether it said it or told why not.
fn prompt_settled(live: &Live) {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(20));
    while !lock(&live.pending).is_empty() {
        assert!(Instant::now() < until, "the thread that says the prompt did not come to an end");
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_seat_is_its_pane_on_the_server_that_gave_it_and_is_closed_there() {
    let (line, closed) = server_of(11, vec![running(FIRST, "tests-3/run", "claude")]);
    let mut live = host_with(line);
    let seats = live.start(&job()).expect("the stand-in starts it");
    assert_eq!(seats.iter().map(|seat| seat.pane).collect::<Vec<_>>(), [FIRST]);
    live.refresh(&[Some(FAR.to_string())]);
    assert_eq!(live.look(3, &seats, 600), [Look::Working], "the pane of the seat is read as the seat, on the server that gave it");
    live.close(&seats);
    told_by_now(&mut live);
    assert_eq!(*lock(&closed), [FIRST], "and a close of the seat is asked of that server");
}

#[test]
fn a_seat_whose_server_was_started_again_is_gone_with_it_and_the_pane_that_has_its_number_now_is_neither_read_nor_closed() {
    let (before, _) = server_of(11, vec![running(FIRST, "tests-3/run", "claude")]);
    let mut live = host_with(before);
    let seats = live.start(&job()).expect("the stand-in starts it");
    live.refresh(&[Some(FAR.to_string())]);
    assert_eq!(live.look(3, &seats, 600), [Look::Working]);
    // The server of the Computer is started again: the line is let go of when it fails, and the next look opens one to the new server, which has given the number to a person's Terminal.
    let (after, closed) = server_of(12, vec![running(FIRST, "my-terminal", "node")]);
    live.lines.open.insert(FAR.to_string(), after);
    live.refresh(&[Some(FAR.to_string())]);
    assert_eq!(live.look(3, &seats, 600), [Look::Done], "the seat went with the server that held it: the Terminal that has its number is not the seat, whatever it says");
    assert_eq!(live.held.len(), 1, "what is known of the seat stays while it is looked at");
    live.close(&seats);
    told_by_now(&mut live);
    let asked = lock(&closed).clone();
    assert!(asked.is_empty(), "the pane that has the number now is no seat of this run, and nothing is asked to close it: {asked:?}");
}

#[test]
fn a_pane_that_its_own_server_no_longer_lists_is_over_and_nothing_is_kept_of_it() {
    let (line, _) = server_of(11, vec![running(FIRST, "tests-3/run", "claude")]);
    let mut live = host_with(line);
    let seats = live.start(&job()).expect("the stand-in starts it");
    assert_eq!(live.held.len(), 1);
    // The pane ends on its own server: it is not listed, and nothing is kept of it.
    let (ended, _) = server_of(11, Vec::new());
    live.lines.open.insert(FAR.to_string(), ended);
    live.refresh(&[Some(FAR.to_string())]);
    assert!(live.held.is_empty(), "the number of a pane is not given again by the server that gave it");
    assert_eq!(live.look(3, &seats, 600), [Look::Done], "a pane that is not there was closed by the person");
}

// ---- the number that a later start is given ------------------------------------------------------------------

#[test]
fn a_later_run_that_is_given_the_number_of_an_older_seat_by_a_server_started_again_does_not_make_that_seat_its_own() {
    let (before, _) = server_of(11, vec![running(FIRST, "tests-3/run", "claude")]);
    let mut live = host_with(before);
    let older = live.start(&job_on(3, FAR)).expect("the stand-in starts it");
    live.refresh(&[Some(FAR.to_string())]);
    assert_eq!(live.look(3, &older, 600), [Look::Working]);
    // The server is started again, and the next run is given the number that the older seat has.
    let (after, closed) = server_of(12, vec![running(FIRST, "tests-4/run", "claude")]);
    live.lines.open.insert(FAR.to_string(), after);
    let newer = live.start(&job_on(4, FAR)).expect("the stand-in starts it");
    assert_eq!(newer[0].pane, older[0].pane, "the new server gave the number again");
    live.refresh(&[Some(FAR.to_string())]);
    assert_eq!(live.held.len(), 2, "each seat is known for itself: the later one does not take the place of the older");
    assert_eq!(live.look(4, &newer, 600), [Look::Working], "the later seat is its pane on the server that gave it");
    assert_eq!(live.look(3, &older, 600), [Look::Done], "the older seat went with its server: the pane that has its number now is the later run's");
    // The older run's time limit comes first: it must not close the pane of the run that came after it.
    live.close(&older);
    told_by_now(&mut live);
    let asked = lock(&closed).clone();
    assert!(asked.is_empty(), "the time limit of the older run closed what is the later run's pane: {asked:?}");
    live.close(&newer);
    told_by_now(&mut live);
    assert_eq!(*lock(&closed), [FIRST], "and the later run's own time limit closes its pane");
}

#[test]
fn a_seat_whose_pane_ended_is_not_closed_by_a_number_that_a_server_started_again_gave_to_another_pane() {
    let (line, _) = server_of(11, vec![running(FIRST, "tests-3/run", "claude")]);
    let mut live = host_with(line);
    let seats = live.start(&job()).expect("the stand-in starts it");
    // The program of the run ends, and its pane with it: nothing is kept of the seat, and its time limit is hours away.
    let (ended, _) = server_of(11, Vec::new());
    live.lines.open.insert(FAR.to_string(), ended);
    live.refresh(&[Some(FAR.to_string())]);
    assert!(live.held.is_empty());
    // The Computer is started again meanwhile, and its server gives the number to a Terminal that a person opened.
    let (after, closed) = server_of(12, vec![running(FIRST, "my-terminal", "node")]);
    live.lines.open.insert(FAR.to_string(), after);
    live.refresh(&[Some(FAR.to_string())]);
    assert_eq!(live.look(3, &seats, 600), [Look::Done], "the Terminal that has the number is not a seat of the run that ended");
    live.close(&seats);
    told_by_now(&mut live);
    let asked = lock(&closed).clone();
    assert!(asked.is_empty(), "a seat that nothing is kept of must not close the pane that has its number: {asked:?}");
}

#[test]
fn a_seat_that_this_host_has_no_note_of_is_neither_read_nor_closed_by_its_number() {
    let (line, closed) = server_of(11, vec![running(FIRST, "tests-3/run", "claude")]);
    let mut live = host_with(line);
    // The history of a run names a seat that this host did not start (it was started in another life of the server, or the note went with the seat's pane): there is nothing to say that the pane of that
    // number is the seat, so it is not taken for it.
    let seat = Seat { pane: FIRST, name: "tests-3/run".into(), machine: Some(FAR.into()), watch: true };
    live.refresh(&[Some(FAR.to_string())]);
    assert_eq!(live.look(3, std::slice::from_ref(&seat), 600), [Look::Done], "a pane that cannot be shown to be the seat is not read as it");
    live.close(std::slice::from_ref(&seat));
    told_by_now(&mut live);
    let asked = lock(&closed).clone();
    assert!(asked.is_empty(), "a pane that cannot be shown to be the seat is not closed: {asked:?}");
}

// ---- two Computers, and one that is lost ---------------------------------------------------------------------

#[test]
fn two_computers_that_give_the_same_number_are_two_seats_each_read_and_closed_on_its_own_server() {
    // The same number on both, and on each a project, an owner (the run that the pane is named for) and a server of its own.
    let (on_box, box_closed) = server_of(11, vec![PaneInfo { cwd: Some("/work/api".into()), ..running(FIRST, "tests-3/run", "claude") }]);
    let (on_lab, lab_closed) = server_of(21, vec![PaneInfo { cwd: Some("/work/site".into()), ..running(FIRST, "tests-4/run", "claude") }]);
    let mut live = host_on(vec![(FAR, on_box), (OTHER, on_lab)]);
    let api = live.start(&job_on(3, FAR)).expect("the stand-in starts it");
    let site = live.start(&job_on(4, OTHER)).expect("the stand-in starts it");
    assert_eq!((api[0].pane, site[0].pane), (FIRST, FIRST), "both servers give the number that a server gives first");
    let both = [Some(FAR.to_string()), Some(OTHER.to_string())];
    live.refresh(&both);
    assert_eq!(live.look(3, &api, 600), [Look::Working]);
    assert_eq!(live.look(4, &site, 600), [Look::Working]);
    // The server of the second Computer is started again and gives the number to a Terminal of another project; the first goes on.
    let (lab_again, lab_closed_again) = server_of(22, vec![PaneInfo { cwd: Some("/work/other".into()), ..running(FIRST, "my-terminal", "node") }]);
    live.lines.open.insert(OTHER.to_string(), lab_again);
    live.refresh(&both);
    assert_eq!(live.look(3, &api, 600), [Look::Working], "the seat on the first Computer is not lost with the server of the second");
    assert_eq!(live.look(4, &site, 600), [Look::Done], "the seat on the second went with its server: the pane that has its number is another project's");
    live.close(&api);
    live.close(&site);
    told_by_now_on(&mut live, FAR);
    told_by_now_on(&mut live, OTHER);
    assert_eq!(*lock(&box_closed), [FIRST], "the first Computer is asked to close its own seat");
    assert!(lock(&lab_closed).is_empty() && lock(&lab_closed_again).is_empty(), "and the second is asked to close nothing: the number is not its seat's any more");
}

#[test]
fn a_computer_that_cannot_be_reached_is_not_a_seat_that_is_done_and_the_seat_is_its_pane_again_when_the_same_server_answers() {
    let (line, _) = server_of(11, vec![running(FIRST, "tests-3/run", "claude")]);
    let mut live = host_with(line);
    let seats = live.start(&job()).expect("the stand-in starts it");
    live.refresh(&[Some(FAR.to_string())]);
    assert_eq!(live.look(3, &seats, 600), [Look::Working]);
    // The Computer is lost: what is asked over its line fails, so it is not listed, and the next look has no line to it (nothing here may connect: that would be an ssh).
    live.lines.open.insert(FAR.to_string(), lost(11));
    live.refresh(&[Some(FAR.to_string())]);
    assert_eq!(live.look(3, &seats, 600), [Look::Working], "a Computer that cannot be reached is not a seat that is done");
    assert_eq!(live.held.len(), 1, "and what is known of the seat is kept for when it answers again");
    // It answers again, the same server: the connection dropped and the server did not.
    let (back, closed) = server_of(11, vec![running(FIRST, "tests-3/run", "claude")]);
    live.lines.open.insert(FAR.to_string(), back);
    live.refresh(&[Some(FAR.to_string())]);
    assert_eq!(live.look(3, &seats, 600), [Look::Working], "the same server gives the seat back");
    live.close(&seats);
    told_by_now(&mut live);
    assert_eq!(*lock(&closed), [FIRST], "and its time limit closes it there");
    assert!(live.held.is_empty(), "nothing is asked of a seat that is closed, so nothing is kept of it");
}

#[test]
fn a_computer_that_comes_back_with_a_server_started_again_gives_none_of_its_seats_back() {
    let (line, _) = server_of(11, vec![running(FIRST, "tests-3/run", "claude")]);
    let mut live = host_with(line);
    let seats = live.start(&job()).expect("the stand-in starts it");
    live.lines.open.insert(FAR.to_string(), lost(11));
    live.refresh(&[Some(FAR.to_string())]);
    assert_eq!(live.look(3, &seats, 600), [Look::Working], "while it cannot be reached the seat is not given up");
    // It comes back as another server, which has given the number to a Terminal that a person opened.
    let (back, closed) = server_of(12, vec![running(FIRST, "my-terminal", "node")]);
    live.lines.open.insert(FAR.to_string(), back);
    live.refresh(&[Some(FAR.to_string())]);
    assert_eq!(live.look(3, &seats, 600), [Look::Done], "the seat went with the server that held it, and the Terminal is not the seat");
    live.close(&seats);
    told_by_now(&mut live);
    let asked = lock(&closed).clone();
    assert!(asked.is_empty(), "nothing is asked to close the pane that has the number now: {asked:?}");
    assert!(live.held.is_empty(), "and the seat is let go of when it is closed");
}

#[test]
fn a_computer_that_is_taken_out_of_the_config_is_no_place_to_start_a_run_and_nothing_is_kept_of_the_try() {
    let (line, _) = server_of(11, Vec::new());
    let mut live = host_with(line);
    // The Computer is taken out of the settings after the start was asked for, and before it is made (a start that waited for the run before it).
    live.configure(Config::default());
    let error = live.start(&job()).expect_err("a Computer that is no longer named is not started on");
    assert!(error.contains(FAR), "the reason names the Computer: {error}");
    assert!(live.held.is_empty(), "no pane was started, so no seat is known");
    assert!(lock(&live.pending).is_empty(), "and no prompt is held back for it");
}

// ---- the prompt that is said late ----------------------------------------------------------------------------

/// A run on this computer that is to be said `go on` once its agent is up: the stand-in server has the number `ids[0]` when the pane is started and `ids[1]` when the thread of the prompt connects, and it
/// lists a Terminal that a person opened under the number of the seat's pane. What the server was told to do, and what the run was told of its prompt, after the thread is done.
fn with_a_prompt(name: &str, ids: Vec<u64>) -> (Vec<String>, Vec<(u64, String)>) {
    let (socket, told) = serving(name, ids, vec![running(FIRST, "my-terminal", "node")]);
    let mut live = Live::new(Config::default(), socket);
    let job = Job { run: 5, name: "tests-5/run".into(), cwd: None, command: "claude".into(), prompt: Some("go on".into()), machine: None };
    live.start(&job).expect("the stand-in starts it");
    prompt_settled(&live);
    let notes = live.notes();
    let said = lock(&told).clone();
    (said, notes)
}

#[test]
fn a_prompt_is_said_to_the_pane_on_the_server_that_gave_it() {
    let (said, notes) = with_a_prompt("said", vec![11, 11]);
    assert!(said.iter().any(|told| told.starts_with("Say") && told.contains("go on")), "the prompt is said on the server that started the pane: {said:?}");
    assert!(notes.is_empty(), "and there is nothing to tell of it: {notes:?}");
}

#[test]
fn a_prompt_that_is_late_and_finds_the_server_started_again_is_not_said_to_the_pane_that_has_its_number_now() {
    let (said, notes) = with_a_prompt("late", vec![11, 12]);
    assert!(said.is_empty(), "nothing is said to the Terminal that has the number on the new server, nor is anything else asked of it: {said:?}");
    let [(5, why)] = notes.as_slice() else { panic!("the run is told why its prompt was not said: {notes:?}") };
    assert!(why.contains("the prompt was not said") && why.contains("started again"), "{why}");
}
