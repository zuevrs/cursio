//! A send and a fetch that are broken before the file is whole, the connection to the computer that is lost and made again, and the second try that follows (`prepare_send`, `send`, `prepare_fetch`, `fetch`).
//! The far end is in memory: one disk that every connection reaches, with a file at each of two places, a connection of its own for each move (see `Ssh`), and one that is never cut, which looks at the far
//! places as a person who has reconnected does. This runs on every system, where the stand-ins of `transfer_cut_tests` run a shell and run on a Unix only. What a case did is read back from the disk (what is at
//! the places, how many files a receiving script put in place, which parts one holds, how many bytes each move carried), from the folder here, and from the connection that was never cut. A move is not resumed:
//! its second try is a new look, a new yes and the whole file again, and the plan of a move that went through or went stale is no yes for another, so nothing is put in place twice or written over.

use super::*;
use crate::testkit::scratch::{Scratch, names_in};
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

static NOT: AtomicBool = AtomicBool::new(false);

const HOST: &str = "me@devbox";
/// The folder on the far end, and the two places in it: the one that the person's file goes to, and the one that a file is fetched from.
const FOLDER: &str = "/srv/in";
const PUT_AT: &str = "/srv/in/up.txt";
const FETCH_FROM: &str = "/srv/in/down.txt";
/// What the person sends.
const SENT: &[u8] = b"the file that the person sends";
/// What is at the place that the person's file goes to, before it is sent.
const OLD_THERE: &[u8] = b"the file that was there";
/// What is at the place that a file is fetched to, before it is fetched.
const OLD_HERE: &[u8] = b"the file that was here";
/// What the far end has to be fetched.
const FETCHED: &[u8] = b"the file that the far end has for the person";
/// What another program writes at a place on the far end while the computer cannot be reached.
const SOMEBODY: &[u8] = b"what another program wrote there meanwhile";
/// What the person saves at the place here while the computer cannot be reached.
const THEIRS: &[u8] = b"what the person saved over it meanwhile";
/// What ssh says when a connection that was up is lost, and when the computer cannot be reached at all.
const LOST: &str = "client_loop: send disconnect: Broken pipe";
const NO_ROUTE: &str = "ssh: connect to host devbox port 22: Network is unreachable";
/// What a send gives the far end before the file: its sum on a line of its own, 64 hex digits and a newline.
const SUM_LINE: usize = 65;
/// How many bytes of the file a move that is broken part way has carried: some, and not all.
const SOME: usize = 10;

/// The sum of `bytes` as the far end prints it for a file: 64 hex digits.
fn sum_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// How a move is broken: the connection is lost, or the person ends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Cut {
    Lost,
    Cancelled,
}

/// A file at a place on the far end: its bytes, where the disk keeps it and when it was last written, which is what `stat_script` tells one file from another by (`Stat::ident`).
#[derive(Clone, Debug, PartialEq, Eq)]
struct Held {
    bytes: Vec<u8>,
    inode: u64,
    written: u64,
}

impl Held {
    /// What the far end prints as `ident` of the file: the disk and the place on it, the size and the time of change.
    fn ident(&self) -> String {
        format!("2049:{}:{}:{}", self.inode, self.bytes.len(), self.written)
    }
}

/// The disk of the far end, which every connection to it reaches: a file at each place or nothing, and what the receiving scripts did to it.
struct Disk {
    files: RefCell<BTreeMap<String, Held>>,
    /// How many files a receiving script put in place, by a link or a rename: what another program writes there is not counted.
    puts: Cell<usize>,
    /// The parts of files that the receiving scripts hold beside their places at this moment.
    parts: Cell<usize>,
    /// How many bytes each move carried, in the order of the moves: all that a receive was given, and what a read printed of the file.
    carried: RefCell<Vec<usize>>,
    inodes: Cell<u64>,
    clock: Cell<u64>,
}

impl Disk {
    fn new() -> Disk {
        Disk { files: RefCell::new(BTreeMap::new()), puts: Cell::new(0), parts: Cell::new(0), carried: RefCell::new(Vec::new()), inodes: Cell::new(100), clock: Cell::new(1_700_000_000) }
    }

    /// A tick of the far end's clock.
    fn now(&self) -> u64 {
        self.clock.set(self.clock.get() + 1);
        self.clock.get()
    }

    /// A file made anew at `path`, on a place of the disk that no file had: what a rename leaves there, and what another program that writes a new file there makes.
    fn made(&self, path: &str, bytes: &[u8]) {
        self.inodes.set(self.inodes.get() + 1);
        let held = Held { bytes: bytes.to_vec(), inode: self.inodes.get(), written: self.now() };
        self.files.borrow_mut().insert(path.to_string(), held);
    }

    /// What a receiving script does as its last step: the file is put in place.
    fn put_in_place(&self, path: &str, bytes: &[u8]) {
        self.puts.set(self.puts.get() + 1);
        self.made(path, bytes);
    }

    /// The file at `path`, if there is one.
    fn at(&self, path: &str) -> Option<Held> {
        self.files.borrow().get(path).cloned()
    }

    /// What is at `path`, as bytes.
    fn bytes_at(&self, path: &str) -> Option<Vec<u8>> {
        self.at(path).map(|held| held.bytes)
    }

    /// What `stat_script` prints of `path`: the folder, or a place with the file that is there or nothing.
    fn stat_words(&self, path: &str) -> String {
        if path.trim_end_matches('/') == FOLDER {
            return format!("folder\nparent folder\npath {path}\n{FAR_FACTS}");
        }
        let (kind, ident) = match self.at(path) {
            Some(held) => (format!("file {}", held.bytes.len()), format!("ident {}\n", held.ident())),
            None => ("nothing".to_string(), String::new()),
        };
        format!("{kind}\nparent folder\npath {path}\n{FAR_FACTS}{ident}real {FOLDER}\n")
    }
}

/// The path that a script of the far end is about: what its first `p='...'` names.
fn path_in(script: &str) -> &str {
    script.split_once("p='").and_then(|(_, rest)| rest.split_once('\'')).map_or("", |(path, _)| path)
}

/// One connection to the far end. Each move has one of its own, and so has a look that is never cut: they all reach the same disk.
struct Link<'a> {
    disk: &'a Disk,
    /// Whether the computer can be reached: a connection that is made while it cannot fails with what ssh says.
    up: Cell<bool>,
    /// How the next move on this connection is broken, and after how many bytes of what it carries (the input of a receive begins with the sum line).
    breaking: Cell<Option<(Cut, usize)>>,
    /// The flag that the person's cancel sets: the move on this connection is given the same.
    cancel: &'a AtomicBool,
    /// What it was asked, in order: what is at a place (`ask`), a file is given to it (`receive`), and a file is read from it (`read`).
    log: RefCell<Vec<&'static str>>,
}

impl<'a> Link<'a> {
    fn new(disk: &'a Disk, cancel: &'a AtomicBool) -> Link<'a> {
        Link { disk, up: Cell::new(true), breaking: Cell::new(None), cancel, log: RefCell::new(Vec::new()) }
    }

    /// The computer can be reached, or cannot.
    fn reachable(&self, yes: bool) {
        self.up.set(yes);
    }

    /// The next move on this connection is broken after `after` bytes of what it carries.
    fn break_next(&self, how: Cut, after: usize) {
        self.breaking.set(Some((how, after)));
    }

    /// What the far end was asked on this connection, in order.
    fn asked(&self) -> Vec<&'static str> {
        self.log.borrow().clone()
    }

    fn reach(&self) -> Result<(), String> {
        if self.up.get() { Ok(()) } else { Err(NO_ROUTE.to_string()) }
    }

    /// What the receiving script does with its input: it counts it, sums it, looks at the place once more, and puts the file in place. `came` is what it was given, so far as it was given.
    fn receive(&self, script: &str, body: &mut dyn Read, came: &mut Vec<u8>) -> Result<Executed, String> {
        let path = path_in(script);
        let broken = self.breaking.take();
        let mut one = [0_u8; 1];
        loop {
            match broken {
                // The connection is lost, or the person ends the move: the input stops here, a byte at a time so that it stops at the byte that the case says.
                Some((Cut::Lost, after)) if came.len() >= after => return Err(LOST.to_string()),
                Some((Cut::Cancelled, after)) if came.len() >= after => self.cancel.store(true, Ordering::SeqCst),
                _ => {}
            }
            if body.read(&mut one).map_err(|error| error.to_string())? == 0 {
                break;
            }
            came.extend_from_slice(&one);
        }
        // What a send gives the far end: the sum of the file on a line, and then the file. The far script puts the file in place only when it is the one that the sum says.
        let at = came.iter().position(|byte| *byte == b'\n').expect("the sum is on a line of its own");
        let (sum, file) = (String::from_utf8_lossy(&came[..at]).into_owned(), &came[at + 1..]);
        assert_eq!(sum, sum_hex(file), "the sum that goes before the file is the sum of the file");
        assert!(script.contains(&format!("\"$got\" != '{}'", file.len())), "the script was told how long the file is: {script}");
        // The last look at the place, as the script makes it: a place that was empty is put at only while it is empty, and a file that was there is replaced only while it is the one that the plan looked at.
        let there = self.disk.at(path);
        let as_planned = if script.contains("something was put there while you looked") {
            there.is_none()
        } else {
            there.as_ref().is_some_and(|held| script.contains(&quote(&held.ident())))
        };
        if !as_planned {
            return Ok(Executed { code: CHANGED, stdout: String::new(), stderr: "what is there is not what was looked at".to_string() });
        }
        self.disk.put_in_place(path, file);
        Ok(Executed { code: 0, stdout: String::new(), stderr: String::new() })
    }

    /// What the reading script prints: the sum of the file on its error output first, and then the file on its output, a byte at a time. `sent` is how many bytes of the file went out.
    fn print(&self, held: &Held, sink: &mut dyn Write, sent: &mut usize) -> Result<Executed, String> {
        let sum_line = format!("sum {}\n", sum_hex(&held.bytes));
        let broken = self.breaking.take();
        for byte in &held.bytes {
            match broken {
                Some((Cut::Lost, after)) if *sent >= after => return Err(format!("{sum_line}{LOST}")),
                Some((Cut::Cancelled, after)) if *sent >= after => self.cancel.store(true, Ordering::SeqCst),
                _ => {}
            }
            // A sink that says no ends the script: the copy broke at this end.
            sink.write_all(std::slice::from_ref(byte)).map_err(|error| error.to_string())?;
            *sent += 1;
        }
        // The person's cancel that comes once the last byte has gone out.
        if matches!(broken, Some((Cut::Cancelled, after)) if after >= held.bytes.len()) {
            self.cancel.store(true, Ordering::SeqCst);
        }
        Ok(Executed { code: 0, stdout: String::new(), stderr: sum_line })
    }
}

impl Ssh for Link<'_> {
    fn run(&self, script: &str) -> Result<Executed, String> {
        self.reach()?;
        let path = path_in(script);
        assert!(path == PUT_AT || path == FETCH_FROM || path.trim_end_matches('/') == FOLDER, "the far end is asked about a place that the test did not make: {path:?}");
        self.log.borrow_mut().push("ask");
        Ok(Executed { code: 0, stdout: self.disk.stat_words(path), stderr: String::new() })
    }

    fn put(&self, script: &str, body: &mut dyn Read) -> Result<Executed, String> {
        self.reach()?;
        self.log.borrow_mut().push("receive");
        assert!(script.contains("mktemp"), "a file is given to the receiving script: {script}");
        // The script makes the part of the file beside the place before it reads, and takes it away whatever becomes of it (its trap).
        self.disk.parts.set(self.disk.parts.get() + 1);
        let mut came = Vec::new();
        let done = self.receive(script, body, &mut came);
        self.disk.carried.borrow_mut().push(came.len());
        self.disk.parts.set(self.disk.parts.get() - 1);
        done
    }

    fn get(&self, script: &str, sink: &mut dyn Write) -> Result<Executed, String> {
        self.reach()?;
        self.log.borrow_mut().push("read");
        // The script reads the file only while it is the one that the plan looked at.
        let Some(held) = self.disk.at(path_in(script)).filter(|held| script.contains(&quote(&held.ident()))) else {
            return Ok(Executed { code: CHANGED, stdout: String::new(), stderr: "what is there is not the file that was looked at".to_string() });
        };
        let mut sent = 0;
        let done = self.print(&held, sink, &mut sent);
        self.disk.carried.borrow_mut().push(sent);
        done
    }
}

/// What a place that holds `there` is called in the words of a case.
fn there_words(there: Option<&[u8]>) -> &'static str {
    if there.is_some() { "a file" } else { "nothing" }
}

/// The words of a move that failed with words of its own.
fn words_of(outcome: &Result<(), Failure>) -> &str {
    match outcome {
        Err(Failure::Said(said)) => said,
        other => panic!("a move that failed with words of its own came to {other:?}"),
    }
}

/// What the disk has at a place that holds `held`, as a look at it tells: the kind and the size, and what tells the file from another.
fn standing(held: Option<&Held>) -> (Kind, Option<String>) {
    held.map_or((Kind::Nothing, None), |held| (Kind::File(held.bytes.len() as u64), Some(held.ident())))
}

/// What a connection says is at `path`.
fn seen_from(link: &Link<'_>, path: &str) -> (Kind, Option<String>) {
    let stat = stat_of(link, HOST, path).expect("the far end answers a connection that was never cut");
    (stat.kind, stat.ident)
}

/// The far disk of a case: the place that a file is fetched from always has `FETCHED`, and the place that the person's file goes to has `there`.
fn far_disk(there: Option<&[u8]>) -> Disk {
    let disk = Disk::new();
    disk.made(FETCH_FROM, FETCHED);
    if let Some(bytes) = there {
        disk.made(PUT_AT, bytes);
    }
    disk
}

/// The folders of a case here: the person's file, and the folder that a file is fetched into, which holds `before` at the place when it is something.
fn folders(scratch: &Scratch, before: Option<&[u8]>) -> (PathBuf, PathBuf) {
    let root = scratch.create();
    let (sending, fetched) = (root.join("send"), root.join("fetch"));
    std::fs::create_dir_all(&sending).unwrap();
    std::fs::create_dir_all(&fetched).unwrap();
    let file = sending.join("up.txt");
    std::fs::write(&file, SENT).unwrap();
    if let Some(bytes) = before {
        std::fs::write(fetched.join("down.txt"), bytes).unwrap();
    }
    (file, fetched)
}

/// The names that a folder of a case holds when the file at its place is `before`: the place, and nothing of a fetch beside it.
fn only_the_place(before: Option<&[u8]>) -> Vec<String> {
    before.map(|_| "down.txt".to_string()).into_iter().collect()
}

/// The first try of both moves, made while the computer could be reached and broken after some of the bytes of each: the plans that were made, and how each move ended.
struct First {
    sending: Plan,
    fetching: Plan,
    sent: Result<(), Failure>,
    fetched: Result<(), Failure>,
}

fn first_try(up: &Link<'_>, down: &Link<'_>, cancels: (&AtomicBool, &AtomicBool), local_up: &Path, into: &Path, how: Cut) -> First {
    let sending = prepare_send(up, HOST, local_up, PUT_AT).unwrap();
    let fetching = prepare_fetch(down, HOST, FETCH_FROM, into).unwrap();
    up.break_next(how, SUM_LINE + SOME);
    down.break_next(how, SOME);
    let sent = send(up, HOST, &sending, cancels.0, &mut |_| {});
    let fetched = fetch(down, HOST, &fetching, cancels.1, &mut |_| {});
    First { sending, fetching, sent, fetched }
}

/// Both moves of a first try ended as the way that they were broken says: a lost connection is told in the words of ssh, and the person's cancel is a cancel.
fn assert_ended_as_broken(first: &First, how: Cut, case: &str) {
    match how {
        Cut::Lost => {
            assert!(words_of(&first.sent).contains("Broken pipe"), "{case}: {:?}", first.sent);
            assert!(words_of(&first.fetched).contains("Broken pipe"), "{case}: {:?}", first.fetched);
        }
        Cut::Cancelled => {
            assert_eq!(first.sent, Err(Failure::Cancelled), "{case}");
            assert_eq!(first.fetched, Err(Failure::Cancelled), "{case}");
        }
    }
}

#[test]
fn an_upload_and_a_download_that_are_broken_part_way_leave_both_places_as_they_were_and_nothing_beside_them() {
    for (there, here_before) in [(None, None), (Some(OLD_THERE), Some(OLD_HERE))] {
        for how in [Cut::Lost, Cut::Cancelled] {
            let case = format!("{} there, {} here, {how:?}", there_words(there), there_words(here_before));
            let scratch = Scratch::new("reconnect-broken");
            let (local_up, into) = folders(&scratch, here_before);
            let disk = far_disk(there);
            let (cancel_up, cancel_down) = (AtomicBool::new(false), AtomicBool::new(false));
            let (up, down, watch) = (Link::new(&disk, &cancel_up), Link::new(&disk, &cancel_down), Link::new(&disk, &NOT));
            let (placed, offered) = (disk.at(PUT_AT), disk.at(FETCH_FROM));
            let first = first_try(&up, &down, (&cancel_up, &cancel_down), &local_up, &into, how);
            assert_ended_as_broken(&first, how, &case);
            // Each move asked what is at its place and was given some of the bytes; neither looked at a place that the whole file could not have reached.
            assert_eq!(up.asked(), ["ask", "receive"], "{case}");
            assert_eq!(down.asked(), ["ask", "read"], "{case}");
            assert_eq!(*disk.carried.borrow(), [SUM_LINE + SOME, SOME], "{case}: some of each file went and not all of it");
            // Nothing was put in place, the receiving script took its part away, and the files there are the very files that were there.
            assert_eq!((disk.puts.get(), disk.parts.get()), (0, 0), "{case}");
            assert_eq!((disk.at(PUT_AT), disk.at(FETCH_FROM)), (placed.clone(), offered.clone()), "{case}");
            // A connection that was never cut says the same of them.
            assert_eq!(seen_from(&watch, PUT_AT), standing(placed.as_ref()), "{case}");
            assert_eq!(seen_from(&watch, FETCH_FROM), standing(offered.as_ref()), "{case}");
            // Here the file that was sent and the file that is fetched over are as they were, and no part of the fetch is beside it.
            assert_eq!(std::fs::read(&local_up).unwrap(), SENT, "{case}");
            assert_eq!(std::fs::read(into.join("down.txt")).ok().as_deref(), here_before, "{case}");
            assert_eq!(names_in(&into), only_the_place(here_before), "{case}: nothing of the fetch is beside the place");
        }
    }
}

#[test]
fn while_the_computer_cannot_be_reached_a_second_try_fails_in_the_words_of_ssh_and_changes_nothing_anywhere() {
    for (there, here_before) in [(None, None), (Some(OLD_THERE), Some(OLD_HERE))] {
        let case = format!("{} there, {} here", there_words(there), there_words(here_before));
        let scratch = Scratch::new("reconnect-outage");
        let (local_up, into) = folders(&scratch, here_before);
        let disk = far_disk(there);
        let (cancel_up, cancel_down) = (AtomicBool::new(false), AtomicBool::new(false));
        let (up, down, watch) = (Link::new(&disk, &cancel_up), Link::new(&disk, &cancel_down), Link::new(&disk, &NOT));
        let (placed, offered) = (disk.at(PUT_AT), disk.at(FETCH_FROM));
        let first = first_try(&up, &down, (&cancel_up, &cancel_down), &local_up, &into, Cut::Lost);
        let carried = disk.carried.borrow().clone();
        // The computer cannot be reached now. A new look fails before it asks anything, and so do the plans of the first try when the person presses them again.
        up.reachable(false);
        down.reachable(false);
        assert_eq!(prepare_send(&up, HOST, &local_up, PUT_AT).unwrap_err(), NO_ROUTE, "{case}");
        assert_eq!(prepare_fetch(&down, HOST, FETCH_FROM, &into).unwrap_err(), NO_ROUTE, "{case}");
        assert_eq!(send(&up, HOST, &first.sending, &cancel_up, &mut |_| {}), Err(Failure::Said(NO_ROUTE.to_string())), "{case}");
        assert_eq!(fetch(&down, HOST, &first.fetching, &cancel_down, &mut |_| {}), Err(Failure::Said(NO_ROUTE.to_string())), "{case}");
        // The far end was asked nothing more and carried nothing; nothing was put in place, and nothing there or here is other than it was.
        assert_eq!(up.asked(), ["ask", "receive"], "{case}");
        assert_eq!(down.asked(), ["ask", "read"], "{case}");
        assert_eq!(*disk.carried.borrow(), carried, "{case}");
        assert_eq!((disk.puts.get(), disk.parts.get()), (0, 0), "{case}");
        assert_eq!((disk.at(PUT_AT), disk.at(FETCH_FROM)), (placed.clone(), offered.clone()), "{case}");
        // A connection of its own that is not cut says the same of the places while the other two cannot get there.
        assert_eq!(seen_from(&watch, PUT_AT), standing(placed.as_ref()), "{case}");
        assert_eq!(seen_from(&watch, FETCH_FROM), standing(offered.as_ref()), "{case}");
        assert_eq!(std::fs::read(&local_up).unwrap(), SENT, "{case}");
        assert_eq!(std::fs::read(into.join("down.txt")).ok().as_deref(), here_before, "{case}");
        assert_eq!(names_in(&into), only_the_place(here_before), "{case}");
    }
}

#[test]
fn after_the_reconnect_each_file_is_moved_again_from_the_start_and_put_in_place_once_and_a_plan_that_was_used_is_no_yes_for_another_move() {
    for (there, here_before) in [(None, None), (Some(OLD_THERE), Some(OLD_HERE))] {
        for how in [Cut::Lost, Cut::Cancelled] {
            let case = format!("{} there, {} here, {how:?}", there_words(there), there_words(here_before));
            let scratch = Scratch::new("reconnect-retry");
            let (local_up, into) = folders(&scratch, here_before);
            let disk = far_disk(there);
            let (cancel_up, cancel_down) = (AtomicBool::new(false), AtomicBool::new(false));
            let (up, down, watch) = (Link::new(&disk, &cancel_up), Link::new(&disk, &cancel_down), Link::new(&disk, &NOT));
            let placed = disk.at(PUT_AT);
            let first = first_try(&up, &down, (&cancel_up, &cancel_down), &local_up, &into, how);
            assert_ended_as_broken(&first, how, &case);
            // The connections are made again: each is a new one, and the cancel of the first try is not held against the second.
            let (again_up, again_down) = (Link::new(&disk, &cancel_up), Link::new(&disk, &cancel_down));
            cancel_up.store(false, Ordering::SeqCst);
            cancel_down.store(false, Ordering::SeqCst);
            // A new look, and the same questions as the first time: what is there is asked about before it is written over.
            let sending = prepare_send(&again_up, HOST, &local_up, PUT_AT).unwrap();
            let fetching = prepare_fetch(&again_down, HOST, FETCH_FROM, &into).unwrap();
            let there_asks: Vec<Confirm> = there.map(|_| Confirm::Overwrite(PUT_AT.to_string())).into_iter().collect();
            let here_asks: Vec<Confirm> = here_before.map(|_| Confirm::Overwrite(into.join("down.txt").to_string_lossy().into_owned())).into_iter().collect();
            assert_eq!(sending.confirm, there_asks, "{case}");
            assert_eq!(fetching.confirm, here_asks, "{case}");
            // Nothing is resumed: each file is carried whole, from its first byte, as if the first try had not been.
            assert_eq!(send(&again_up, HOST, &sending, &cancel_up, &mut |_| {}), Ok(()), "{case}");
            assert_eq!(fetch(&again_down, HOST, &fetching, &cancel_down, &mut |_| {}), Ok(()), "{case}");
            assert_eq!(*disk.carried.borrow(), [SUM_LINE + SOME, SOME, SUM_LINE + SENT.len(), FETCHED.len()], "{case}");
            // Each file was put in place once, by the try that went through, and nothing of the other is beside it.
            assert_eq!((disk.puts.get(), disk.parts.get()), (1, 0), "{case}");
            assert_eq!(disk.bytes_at(PUT_AT).as_deref(), Some(SENT), "{case}");
            assert_eq!(std::fs::read(into.join("down.txt")).unwrap(), FETCHED, "{case}");
            assert_eq!(names_in(&into), ["down.txt"], "{case}");
            assert_eq!(std::fs::read(&local_up).unwrap(), SENT, "{case}: the file that was sent is as it was");
            // A connection that was never cut sees the file that was put there, whole, and not the one that was there.
            let now = disk.at(PUT_AT).unwrap();
            assert_ne!(Some(&now), placed.as_ref(), "{case}: the file at the place is a new one");
            assert_eq!(seen_from(&watch, PUT_AT), standing(Some(&now)), "{case}");
            // The yes of a plan is for one move. The plans of both tries are pressed again once the files went through, and neither puts anything in place or writes anything over.
            for (plan_up, plan_down) in [(&first.sending, &first.fetching), (&sending, &fetching)] {
                let sent_again = send(&again_up, HOST, plan_up, &cancel_up, &mut |_| {});
                assert!(words_of(&sent_again).contains("changed while you looked"), "{case}: {sent_again:?}");
                let fetched_again = fetch(&again_down, HOST, plan_down, &cancel_down, &mut |_| {});
                assert!(words_of(&fetched_again).contains("changed while you looked"), "{case}: {fetched_again:?}");
            }
            assert_eq!((disk.puts.get(), disk.parts.get()), (1, 0), "{case}: nothing was put in place twice");
            assert_eq!(disk.at(PUT_AT), Some(now), "{case}: the file there is the very file that went through");
            assert_eq!(std::fs::read(into.join("down.txt")).unwrap(), FETCHED, "{case}");
            assert_eq!(names_in(&into), ["down.txt"], "{case}: no part of a refused fetch is beside the place");
        }
    }
}

#[test]
fn a_place_that_was_written_while_the_computer_could_not_be_reached_is_kept_and_asked_about_again_before_it_is_written_over() {
    for (there, here_before) in [(None, None), (Some(OLD_THERE), Some(OLD_HERE))] {
        let case = format!("{} there, {} here", there_words(there), there_words(here_before));
        let scratch = Scratch::new("reconnect-written");
        let (local_up, into) = folders(&scratch, here_before);
        let disk = far_disk(there);
        let (cancel_up, cancel_down) = (AtomicBool::new(false), AtomicBool::new(false));
        let (up, down) = (Link::new(&disk, &cancel_up), Link::new(&disk, &cancel_down));
        let first = first_try(&up, &down, (&cancel_up, &cancel_down), &local_up, &into, Cut::Lost);
        // The computer cannot be reached for a while. Meanwhile another program makes the place there anew, and the person saves a file of their own over the place here.
        up.reachable(false);
        down.reachable(false);
        disk.made(PUT_AT, SOMEBODY);
        std::fs::write(into.join("down.txt"), THEIRS).unwrap();
        up.reachable(true);
        down.reachable(true);
        let written = disk.at(PUT_AT);
        // The plans of the first try were for what was there before: the far script and the check here refuse them, and both places keep what was written.
        let sent = send(&up, HOST, &first.sending, &cancel_up, &mut |_| {});
        assert!(words_of(&sent).contains("changed while you looked") && words_of(&sent).contains("what was there is as it was"), "{case}: {sent:?}");
        let fetched = fetch(&down, HOST, &first.fetching, &cancel_down, &mut |_| {});
        assert!(words_of(&fetched).contains("changed while you looked") && words_of(&fetched).contains("was not put in place"), "{case}: {fetched:?}");
        assert_eq!(disk.at(PUT_AT), written, "{case}: what was written there is the very file that is there");
        assert_eq!((disk.puts.get(), disk.parts.get()), (0, 0), "{case}");
        assert_eq!(std::fs::read(into.join("down.txt")).unwrap(), THEIRS, "{case}");
        assert_eq!(names_in(&into), ["down.txt"], "{case}");
        assert_eq!(std::fs::read(&local_up).unwrap(), SENT, "{case}");
        // Asked again, what is there is asked about, and the yes is for it and not for what the first plans looked at.
        let sending = prepare_send(&up, HOST, &local_up, PUT_AT).unwrap();
        let fetching = prepare_fetch(&down, HOST, FETCH_FROM, &into).unwrap();
        assert_eq!(sending.confirm, [Confirm::Overwrite(PUT_AT.to_string())], "{case}");
        assert_eq!(fetching.confirm, [Confirm::Overwrite(into.join("down.txt").to_string_lossy().into_owned())], "{case}");
        assert_ne!(sending.guard.place, first.sending.guard.place, "{case}");
        assert_ne!(fetching.seen, first.fetching.seen, "{case}");
        // The yes is given: each file is put in place once, over what was written.
        assert_eq!(send(&up, HOST, &sending, &cancel_up, &mut |_| {}), Ok(()), "{case}");
        assert_eq!(fetch(&down, HOST, &fetching, &cancel_down, &mut |_| {}), Ok(()), "{case}");
        assert_eq!((disk.puts.get(), disk.parts.get()), (1, 0), "{case}");
        assert_eq!(disk.bytes_at(PUT_AT).as_deref(), Some(SENT), "{case}");
        assert_eq!(std::fs::read(into.join("down.txt")).unwrap(), FETCHED, "{case}");
        assert_eq!(names_in(&into), ["down.txt"], "{case}");
    }
}

#[test]
fn a_cancel_that_comes_with_the_last_bytes_puts_nothing_in_place_in_either_direction_and_the_second_try_puts_each_file_once() {
    for (there, here_before) in [(None, None), (Some(OLD_THERE), Some(OLD_HERE))] {
        let case = format!("{} there, {} here", there_words(there), there_words(here_before));
        let scratch = Scratch::new("reconnect-last-bytes");
        let (local_up, into) = folders(&scratch, here_before);
        let disk = far_disk(there);
        let (cancel_up, cancel_down) = (AtomicBool::new(false), AtomicBool::new(false));
        let (up, down) = (Link::new(&disk, &cancel_up), Link::new(&disk, &cancel_down));
        let placed = disk.at(PUT_AT);
        let sending = prepare_send(&up, HOST, &local_up, PUT_AT).unwrap();
        let fetching = prepare_fetch(&down, HOST, FETCH_FROM, &into).unwrap();
        // The person ends each move when all of its bytes are on their way.
        up.break_next(Cut::Cancelled, SUM_LINE + SENT.len());
        down.break_next(Cut::Cancelled, FETCHED.len());
        assert_eq!(send(&up, HOST, &sending, &cancel_up, &mut |_| {}), Err(Failure::Cancelled), "{case}");
        assert_eq!(fetch(&down, HOST, &fetching, &cancel_down, &mut |_| {}), Err(Failure::Cancelled), "{case}");
        // Nothing was put in place: the far script was given a byte more than the file and refuses it, and a fetch does not rename once it is cancelled.
        assert_eq!((disk.puts.get(), disk.parts.get()), (0, 0), "{case}");
        assert_eq!(disk.at(PUT_AT), placed, "{case}");
        assert_eq!(std::fs::read(into.join("down.txt")).ok().as_deref(), here_before, "{case}");
        assert_eq!(names_in(&into), only_the_place(here_before), "{case}");
        // The second try with the same plans, which are for what is still there: each file goes whole and is put in place once.
        cancel_up.store(false, Ordering::SeqCst);
        cancel_down.store(false, Ordering::SeqCst);
        assert_eq!(send(&up, HOST, &sending, &cancel_up, &mut |_| {}), Ok(()), "{case}");
        assert_eq!(fetch(&down, HOST, &fetching, &cancel_down, &mut |_| {}), Ok(()), "{case}");
        assert_eq!((disk.puts.get(), disk.parts.get()), (1, 0), "{case}");
        assert_eq!(disk.bytes_at(PUT_AT).as_deref(), Some(SENT), "{case}");
        assert_eq!(std::fs::read(into.join("down.txt")).unwrap(), FETCHED, "{case}");
        assert_eq!(names_in(&into), ["down.txt"], "{case}");
    }
}
