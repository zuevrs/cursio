//! The lines that the scheduler holds open to session servers (`Lines`), one for each machine. A line is dropped when a send over it fails, and the send is made once more over a new one, with
//! the key of its run so that a start whose answer was lost is the same start when it comes again; a line that no run is on is let go (a server with nothing to wait for must not be kept up by a
//! connection that only looks); a line that a run is on is kept. No socket is made here: a line is a number, and the world that opens it counts the lines it opened.

use super::*;
use std::cell::{Cell, RefCell};

/// A line, told apart by the number of the connect that opened it, which is alive or dead as the world was then or as a test makes it.
struct Fake {
    number: usize,
    alive: bool,
}

/// The network of a test: it opens lines and counts them, and keeps the number of the line that each send went over.
struct Net {
    opened: Cell<usize>,
    /// Whether the line that is opened next is alive.
    up: Cell<bool>,
    /// Whether no line can be opened.
    unreachable: Cell<bool>,
    sent: RefCell<Vec<usize>>,
}

impl Net {
    fn new() -> Net {
        Net { opened: Cell::new(0), up: Cell::new(true), unreachable: Cell::new(false), sent: RefCell::new(Vec::new()) }
    }

    fn connect(&self) -> Result<Fake, String> {
        if self.unreachable.get() {
            return Err("no route to the computer".to_string());
        }
        self.opened.set(self.opened.get() + 1);
        Ok(Fake { number: self.opened.get(), alive: self.up.get() })
    }

    /// A send over a line: the number of the line when it is alive, and an error when it is dead.
    fn send(&self, line: &mut Fake) -> Result<usize, String> {
        self.sent.borrow_mut().push(line.number);
        if line.alive { Ok(line.number) } else { Err("broken pipe".to_string()) }
    }
}

fn job(run: u64) -> Job {
    Job {
        run,
        name: format!("nightly-{run}/run"),
        cwd: Some("/tmp".to_string()),
        command: "./deploy.sh; exit".to_string(),
        prompt: None,
        machine: Some("pc".to_string()),
    }
}

#[test]
fn a_send_over_a_line_that_died_is_made_once_more_over_a_new_one_and_the_next_send_goes_over_that_one() {
    let (net, mut lines) = (Net::new(), Lines::new());
    assert_eq!(lines.send("pc", || net.connect(), |line| net.send(line)), Ok(1));
    // The connection drops while the line is held: nothing says so until it is used.
    lines.open.get_mut("pc").unwrap().alive = false;
    assert_eq!(lines.send("pc", || net.connect(), |line| net.send(line)), Ok(2), "once more, over a new line");
    assert_eq!(*net.sent.borrow(), [1, 1, 2]);
    assert_eq!(lines.send("pc", || net.connect(), |line| net.send(line)), Ok(2), "the new line is kept");
    assert_eq!(net.opened.get(), 2);
}

#[test]
fn a_send_that_fails_over_the_new_line_too_is_not_made_a_third_time_and_leaves_no_line_behind() {
    let (net, mut lines) = (Net::new(), Lines::new());
    net.up.set(false);
    assert_eq!(lines.send("pc", || net.connect(), |line| net.send(line)), Err("broken pipe".to_string()));
    assert_eq!(*net.sent.borrow(), [1, 2], "the line that was opened, and one more");
    assert!(lines.open.is_empty(), "a line that failed is not kept for the next start");
    net.up.set(true);
    assert_eq!(lines.send("pc", || net.connect(), |line| net.send(line)), Ok(3), "the next start opens a line again");
}

#[test]
fn a_call_that_fails_over_a_line_lets_the_line_go_so_that_the_next_call_opens_a_new_one() {
    let (net, mut lines) = (Net::new(), Lines::new());
    assert_eq!(lines.call("pc", || net.connect(), |line| net.send(line)), Some(1));
    // The connection drops while the line is held: nothing says so until it is used.
    lines.open.get_mut("pc").unwrap().alive = false;
    assert_eq!(lines.call("pc", || net.connect(), |line| net.send(line)), None, "a call over a dead line is lost, and is not made again over another");
    assert!(lines.open.is_empty(), "the dead line is not kept for the calls that come before the next look at the panes");
    assert_eq!(lines.call("pc", || net.connect(), |line| net.send(line)), Some(2), "the next call opens a new line");
    assert_eq!(*net.sent.borrow(), [1, 1, 2]);
    assert_eq!(net.opened.get(), 2);
}

#[test]
fn a_call_over_a_line_that_cannot_be_opened_is_lost_and_keeps_nothing() {
    let (net, mut lines) = (Net::new(), Lines::<Fake>::new());
    net.unreachable.set(true);
    assert_eq!(lines.call("pc", || net.connect(), |line| net.send(line)), None);
    assert!(net.sent.borrow().is_empty() && lines.open.is_empty());
}

#[test]
fn a_line_that_cannot_be_opened_is_one_try_and_nothing_is_kept() {
    let (net, mut lines) = (Net::new(), Lines::<Fake>::new());
    net.unreachable.set(true);
    assert_eq!(lines.send("pc", || net.connect(), |line| net.send(line)), Err("no route to the computer".to_string()));
    assert_eq!(net.opened.get(), 0);
    assert!(net.sent.borrow().is_empty());
    assert!(lines.open.is_empty());
}

#[test]
fn a_send_goes_over_the_line_of_its_own_machine_and_a_dead_line_of_another_machine_is_left_alone() {
    let (net, mut lines) = (Net::new(), Lines::new());
    assert_eq!(lines.send("", || net.connect(), |line| net.send(line)), Ok(1));
    assert_eq!(lines.send("pc", || net.connect(), |line| net.send(line)), Ok(2));
    lines.open.get_mut("pc").unwrap().alive = false;
    assert_eq!(lines.send("", || net.connect(), |line| net.send(line)), Ok(1), "the line of the other machine is not touched");
    assert_eq!(net.opened.get(), 2);
    assert_eq!(lines.send("pc", || net.connect(), |line| net.send(line)), Ok(3));
}

#[test]
fn only_the_lines_of_the_machines_that_are_asked_about_are_kept() {
    let (net, mut lines) = (Net::new(), Lines::new());
    for machine in ["", "pc", "mac"] {
        lines.get(machine, || net.connect()).unwrap();
    }
    assert_eq!(net.opened.get(), 3);
    // This computer and "pc" are asked about, and no run is on "mac": its line goes.
    lines.keep_only(&[None, Some("pc".to_string())]);
    let mut kept: Vec<&str> = lines.open.keys().map(String::as_str).collect();
    kept.sort_unstable();
    assert_eq!(kept, ["", "pc"]);
    // The lines that stay are the ones that were open, and are not opened again.
    assert_eq!(lines.get("pc", || net.connect()).unwrap().number, 2);
    assert_eq!(lines.get("", || net.connect()).unwrap().number, 1);
    assert_eq!(net.opened.get(), 3);
    // A machine that is asked about and has no line is not given one by it.
    lines.keep_only(&[Some("mac".to_string())]);
    assert!(lines.open.is_empty());
}

#[test]
fn no_line_is_kept_when_nothing_is_asked_about() {
    let (net, mut lines) = (Net::new(), Lines::new());
    lines.get("pc", || net.connect()).unwrap();
    lines.keep_only(&[]);
    assert!(lines.open.is_empty());
}

#[test]
fn a_start_carries_a_key_that_is_its_own_runs_so_that_a_start_that_comes_again_is_the_same_start() {
    let (first, again, next) = (launch_of(&job(7)), launch_of(&job(7)), launch_of(&job(8)));
    assert_eq!(first.idem.as_deref(), Some("schedule nightly-7/run"));
    assert_eq!(first, again, "what is asked a second time is what was asked the first");
    assert_ne!(first.idem, next.idem, "the next run is another start");
    assert_eq!(first.name.as_deref(), Some("nightly-7/run"));
    assert_eq!(first.input.as_deref(), Some("./deploy.sh; exit\r"));
}
