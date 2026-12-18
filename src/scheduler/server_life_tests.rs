//! A server that is started again gives the numbers of its panes again, and the pane of a seat is that number on the server that gave it and on no other: a run that waited on a Computer whose server was
//! started again neither reads, nor closes, the pane that has its number now (a person's Terminal, the seat of another run). The servers here are stand-ins over a pair of sockets, each saying its own
//! number in its welcome and what it is told to close; no real server, no agent, no ssh.

use super::*;
use crate::config::MachineConfig;
use crate::os_socket::Stream as UnixStream;
use crate::wire::{Incoming, Reply, VERSION, control, pane_info_for_test, read_raw};
use std::io::Write as _;

/// The Computer that the runs are on, and the number that its server gives to the first pane that it starts: a server that was started again gives it again.
const FAR: &str = "box";
const FIRST: u32 = 1 << 20;

/// The panes that a stand-in server was told to close, in order.
type Closed = Arc<Mutex<Vec<u32>>>;

/// A line to a stand-in server that says `id` in its welcome and lists `panes`, answers a start with the pane `FIRST` and a close with `Ok`, and puts down the panes that it is told to close.
fn server_of(id: u64, panes: Vec<PaneInfo>) -> (Line, Closed) {
    let (client, server) = UnixStream::pair().unwrap();
    let closed: Closed = Arc::default();
    let told = closed.clone();
    std::thread::spawn(move || {
        let mut writer = server.try_clone().unwrap();
        let mut reader = std::io::BufReader::new(server);
        while let Ok(raw) = read_raw(&mut reader) {
            let Ok(Incoming::Request(request)) = raw.into_incoming() else { continue };
            let reply = match request {
                Request::Hello { .. } => Reply::Welcome {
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
                },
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

/// A pane of that number whose program goes on: an agent at work, or anything else that is running there.
fn running(number: u32, name: &str, program: &str) -> PaneInfo {
    PaneInfo { process: program.into(), name: Some(name.into()), ..pane_info_for_test(number) }
}

/// A host that knows the Computer `FAR`, with a line to its server that is already open (so that nothing is connected, and no ssh is run).
fn host_with(line: Line) -> Live {
    let mut config = Config::default();
    config.machines.push(MachineConfig { name: FAR.into(), host: "box.invalid".into(), command: None, ssh_args: Vec::new(), watch: false });
    let mut live = Live::new(config, PathBuf::from("/nonexistent/cursio.sock"));
    live.lines.open.insert(FAR.to_string(), line);
    live
}

fn job() -> Job {
    Job { run: 3, name: "tests-3/run".into(), cwd: None, command: "claude".into(), prompt: None, machine: Some(FAR.into()) }
}

/// What the server on the open line of `FAR` has been told by now: a request that is answered is one that every request before it was handled for.
fn told_by_now(live: &mut Live) {
    let line = live.lines.open.get_mut(FAR).expect("the line is open");
    line.call(&Request::List).expect("the stand-in answers");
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
