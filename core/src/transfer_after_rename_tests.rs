//! A send whose connection is cut just after the far end put the file in place, when the place is changed before the next connection is made to look at it (`send`, `after_lost_answer`, `upload_dropped`).
//! The far end is in memory: it holds the file that is at the place and what tells that file from another, and says what the scripts of a move say of it, so that this runs on every system (the stand-ins of
//! the other tests run a shell). What each case did is read back from it: the bytes at the place, the file that was sent (on this side), and what the far end was asked, in which order.
//! The last thing the far script does is put the file in place, so a connection that is cut after it has lost nothing but the answer: what is at the place then says what became of the file, and what is done
//! next is the person's.

use super::*;
use crate::testkit::scratch::Scratch;
use std::cell::{Cell, RefCell};

static NOT: AtomicBool = AtomicBool::new(false);

const HOST: &str = "me@devbox";
/// The folder on the far end, and the place in it that the person's file goes to.
const FOLDER: &str = "/srv/in";
const PLACE: &str = "/srv/in/a.txt";
/// What the person sends.
const SENT: &[u8] = b"the file that the person sends";
/// What is at the place when the person says yes to replacing it.
const OLD: &[u8] = b"the file that was there";
/// What another program writes into the file once the far end has put it in place: longer than the file.
const LONGER: &[u8] = b"what another program wrote there once the file was in place";
/// What ssh says when a connection that was up is lost.
const LOST: &str = "client_loop: send disconnect: Broken pipe";

/// The sum of `bytes` as the far end prints it for a file: 64 hex digits.
fn sum_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A file at the place on the far end: its bytes, where the disk keeps it and when it was last written, which is what `stat_script` tells one file from another by (`Stat::ident`).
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

/// How the receive that the far end is given ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ends {
    /// The far script ends well and its answer comes back.
    Answers,
    /// The far script runs to its end, so the file is in place, and the connection fails where its answer was to come.
    LosesTheAnswer,
    /// The same, and what comes back is the end of a script that was hung up on: a status of its own, and no word of the connection.
    HangsUp,
}

/// What happens to the place after the far end has put the file there, before the connection is made again to look at it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    /// Nothing: the file that was sent is at the place.
    Nothing,
    /// Another program writes longer words into the file where it stands.
    Longer,
    /// Another program writes other letters into the file where it stands, as many as the file has: the size does not tell the two apart, the sum does.
    SameSize,
    /// Another program takes the file away.
    Gone,
    /// Another program puts the very bytes that were sent there again, as a file of its own.
    SameBytes,
    /// The next connection reaches another computer, which has the very file that was sent at the place.
    Elsewhere,
}

/// What is at the place once `change` was made to the file that the far end put there.
fn left_by(change: Change) -> Option<Vec<u8>> {
    match change {
        Change::Nothing | Change::SameBytes | Change::Elsewhere => Some(SENT.to_vec()),
        Change::Longer => Some(LONGER.to_vec()),
        Change::SameSize => Some(SENT.to_ascii_uppercase()),
        Change::Gone => None,
    }
}

/// What a place that holds `there` is called in the words of a case.
fn there_words(there: Option<&[u8]>) -> &'static str {
    if there.is_some() { "a file" } else { "nothing" }
}

/// The far end of a test, in memory: one folder, and the place in it, which holds a file or nothing. Each call is a connection of its own (see `Ssh`), so the one that carried the file and was cut
/// takes nothing with it: whatever is asked afterwards is asked on a connection that is whole.
struct Far {
    held: RefCell<Option<Held>>,
    ends: Ends,
    /// What happens to the place after the connection that carried the file was cut, when the next one is made.
    change: Change,
    /// Set when the file has been given and its answer was lost, and cleared by the first connection that is made after that.
    lost: Cell<bool>,
    /// Whether what answers is another computer now.
    elsewhere: Cell<bool>,
    /// What the far end counts of itself: the places that its disk has given, and its clock.
    inodes: Cell<u64>,
    clock: Cell<u64>,
    /// What it was asked, in order: what is at a place (`ask`), a file is given to it (`receive`), and what became of a file that was sent to it (`look`).
    log: RefCell<Vec<&'static str>>,
}

impl Far {
    /// A far end that holds `there` at the place, ends the receive as `ends` says and, once the connection is cut, changes the place as `change` says.
    fn new(there: Option<&[u8]>, ends: Ends, change: Change) -> Far {
        let far = Far {
            held: RefCell::new(None),
            ends,
            change,
            lost: Cell::new(false),
            elsewhere: Cell::new(false),
            inodes: Cell::new(100),
            clock: Cell::new(1_700_000_000),
            log: RefCell::new(Vec::new()),
        };
        if let Some(bytes) = there {
            far.made(bytes);
        }
        far
    }

    /// A tick of the far end's clock.
    fn now(&self) -> u64 {
        self.clock.set(self.clock.get() + 1);
        self.clock.get()
    }

    /// A file made anew at the place, on a place of the disk that no file had: what a rename leaves there.
    fn made(&self, bytes: &[u8]) {
        self.inodes.set(self.inodes.get() + 1);
        let held = Held { bytes: bytes.to_vec(), inode: self.inodes.get(), written: self.now() };
        *self.held.borrow_mut() = Some(held);
    }

    /// Writes `bytes` into the file at the place, where it stands: it keeps its place on the disk and takes the time of the write.
    fn written_in_place(&self, bytes: &[u8]) {
        let written = self.now();
        if let Some(held) = self.held.borrow_mut().as_mut() {
            held.bytes = bytes.to_vec();
            held.written = written;
        }
    }

    /// What happens to the place once the connection that carried the file is cut.
    fn change_the_place(&self) {
        match self.change {
            Change::Nothing => {}
            Change::Longer => self.written_in_place(LONGER),
            Change::SameSize => self.written_in_place(&SENT.to_ascii_uppercase()),
            Change::Gone => {
                *self.held.borrow_mut() = None;
            }
            Change::SameBytes => self.made(SENT),
            Change::Elsewhere => self.elsewhere.set(true),
        }
    }

    /// What is at the place, as bytes.
    fn at_the_place(&self) -> Option<Vec<u8>> {
        self.held.borrow().as_ref().map(|held| held.bytes.clone())
    }

    /// What the far end was asked, in order.
    fn asked(&self) -> Vec<&'static str> {
        self.log.borrow().clone()
    }

    /// How many files the far end was given.
    fn given(&self) -> usize {
        self.log.borrow().iter().filter(|what| **what == "receive").count()
    }

    /// What `stat_script` would print of `path`: the folder, or the place.
    fn stat_words(&self, path: &str) -> String {
        let facts = if self.elsewhere.get() { FAR_FACTS.replace("who devbox", "who another") } else { FAR_FACTS.to_string() };
        if path.trim_end_matches('/') == FOLDER {
            return format!("folder\nparent folder\npath {path}\n{facts}");
        }
        let held = self.held.borrow();
        let (kind, ident) = match held.as_ref() {
            Some(held) => (format!("file {}", held.bytes.len()), format!("ident {}\n", held.ident())),
            None => ("nothing".to_string(), String::new()),
        };
        format!("{kind}\nparent folder\npath {PLACE}\n{facts}{ident}real {FOLDER}\n")
    }
}

impl Ssh for Far {
    fn run(&self, script: &str) -> Result<Executed, String> {
        let path = script.strip_prefix("p='").and_then(|rest| rest.split_once("'; ")).map_or("", |(path, _)| path);
        assert!(path == PLACE || path.trim_end_matches('/') == FOLDER, "the far end is asked about a place that the test did not make: {path:?}");
        // The look at the place of a file that was sent is the one script that names the part of a file that is received.
        let looking = script.contains("echo busy");
        self.log.borrow_mut().push(if looking { "look" } else { "ask" });
        // The first look after the connection was cut is on the first connection that is made after it: the place has changed by then.
        if looking && self.lost.replace(false) {
            self.change_the_place();
        }
        let mut said = self.stat_words(path);
        if looking {
            // The sum of what is at the place, said only when the file there is as long as the one that was sent.
            let held = self.held.borrow();
            if let Some(held) = held.as_ref().filter(|held| held.bytes.len() == SENT.len()) {
                said = format!("{said}sum {}\n", sum_hex(&held.bytes));
            }
        }
        Ok(Executed { code: 0, stdout: said, stderr: String::new() })
    }

    fn put(&self, script: &str, body: &mut dyn Read) -> Result<Executed, String> {
        self.log.borrow_mut().push("receive");
        assert!(script.contains("mktemp"), "a file is given to the receiving script: {script}");
        let mut came = Vec::new();
        body.read_to_end(&mut came).map_err(|error| error.to_string())?;
        // What a send gives the far end: the sum of the file on a line, and then the file. The far script puts the file in place only when it is the one that the sum says.
        let at = came.iter().position(|byte| *byte == b'\n').expect("the sum is on a line of its own");
        let (sum, file) = (String::from_utf8_lossy(&came[..at]).into_owned(), &came[at + 1..]);
        assert_eq!(sum, sum_hex(file), "the sum that goes before the file is the sum of the file");
        // The script holds the place to the file that the person said yes to: a plan that was made for another file is refused there.
        if let Some(held) = self.held.borrow().as_ref() {
            assert!(script.contains(&quote(&held.ident())), "the plan was made for the file that is there: {script}");
        }
        // The last step of the far script: the file is put in place, and the script ends.
        self.made(file);
        match self.ends {
            Ends::Answers => Ok(Executed { code: 0, stdout: String::new(), stderr: String::new() }),
            Ends::LosesTheAnswer => {
                self.lost.set(true);
                Err(LOST.to_string())
            }
            Ends::HangsUp => {
                self.lost.set(true);
                Ok(Executed { code: 129, stdout: String::new(), stderr: "Hangup".to_string() })
            }
        }
    }

    fn get(&self, _: &str, _: &mut dyn Write) -> Result<Executed, String> {
        Err("a file is sent here and none is fetched".to_string())
    }
}

/// The person's file, in a folder of the test's own.
fn the_persons_file(scratch: &Scratch) -> PathBuf {
    let file = scratch.create().join("a.txt");
    std::fs::write(&file, SENT).unwrap();
    file
}

#[test]
fn an_answer_lost_just_after_the_rename_is_a_success_by_what_is_there_and_the_file_is_not_sent_again() {
    for there in [None, Some(OLD)] {
        for (ends, change) in [
            (Ends::Answers, Change::Nothing),
            (Ends::LosesTheAnswer, Change::Nothing),
            (Ends::LosesTheAnswer, Change::SameBytes),
            (Ends::HangsUp, Change::Nothing),
            (Ends::HangsUp, Change::SameBytes),
        ] {
            let case = format!("{} at the place, {ends:?}, {change:?}", there_words(there));
            let scratch = Scratch::new("after-rename-done");
            let local = the_persons_file(&scratch);
            let far = Far::new(there, ends, change);
            let plan = prepare_send(&far, HOST, &local, PLACE).unwrap();
            assert_eq!(plan.confirm.len(), usize::from(there.is_some()), "{case}: a file that is there is asked about");
            let outcome = send(&far, HOST, &plan, &NOT, &mut |_| {});
            assert_eq!(outcome, Ok(()), "{case}: the file is at the place with the sum that was sent");
            assert_eq!(far.at_the_place().as_deref(), Some(SENT), "{case}");
            assert_eq!(std::fs::read(&local).unwrap(), SENT, "{case}: the file that was sent is as it was");
            // A send that was answered looks at nothing; one that was not looks once, and is not made again.
            let asked: &[&str] = if ends == Ends::Answers { &["ask", "receive"] } else { &["ask", "receive", "look"] };
            assert_eq!(far.asked(), asked, "{case}");
        }
    }
}

#[test]
fn a_place_that_changed_after_the_rename_keeps_what_it_holds_and_the_file_is_neither_called_sent_nor_sent_again() {
    for there in [None, Some(OLD)] {
        for ends in [Ends::LosesTheAnswer, Ends::HangsUp] {
            for change in [Change::Longer, Change::SameSize, Change::Gone] {
                let case = format!("{} at the place, {ends:?}, then {change:?}", there_words(there));
                let scratch = Scratch::new("after-rename-changed");
                let local = the_persons_file(&scratch);
                let far = Far::new(there, ends, change);
                let plan = prepare_send(&far, HOST, &local, PLACE).unwrap();
                let outcome = send(&far, HOST, &plan, &NOT, &mut |_| {});
                // Neither a success nor a cancel: the person did not end it, and what is at the place is not what was sent.
                assert!(matches!(&outcome, Err(Failure::Said(_))), "{case}: {outcome:?}");
                // Both are kept: the file that was sent, on this side, and what the place holds now, there.
                assert_eq!(std::fs::read(&local).unwrap(), SENT, "{case}: the file that was sent is as it was");
                assert_eq!(far.at_the_place(), left_by(change), "{case}: what the place holds is not written over");
                // The far end was given the file once, and the place was looked at once, on a connection of its own.
                assert_eq!(far.asked(), ["ask", "receive", "look"], "{case}");
                // What is done next is the person's: the place is asked about anew, what is there is asked about before it is written over, the yes that was for the file that was there is no yes for
                // this one, and nothing is sent by itself.
                let again = prepare_send(&far, HOST, &local, PLACE).unwrap();
                if change == Change::Gone {
                    assert!(again.confirm.is_empty(), "{case}: nothing is there to ask about");
                } else {
                    assert_eq!(again.confirm, [Confirm::Overwrite(PLACE.to_string())], "{case}");
                    assert_ne!(again.guard.place, plan.guard.place, "{case}: the first plan is not a yes for the file that is there now");
                }
                assert_eq!(far.given(), 1, "{case}: nothing was sent by itself");
                // What the look found, which is what the words of the failure are made from: another file, or none.
                let found = landed(&far, HOST, &plan, &sum_hex(SENT));
                assert_eq!(found, if change == Change::Gone { Landed::Nothing } else { Landed::Other }, "{case}");
            }
        }
    }
}

#[test]
fn another_computer_that_has_the_very_file_is_not_taken_for_the_one_that_was_given_it() {
    for there in [None, Some(OLD)] {
        for ends in [Ends::LosesTheAnswer, Ends::HangsUp] {
            let case = format!("{} at the place, {ends:?}", there_words(there));
            let scratch = Scratch::new("after-rename-elsewhere");
            let local = the_persons_file(&scratch);
            let far = Far::new(there, ends, Change::Elsewhere);
            let plan = prepare_send(&far, HOST, &local, PLACE).unwrap();
            let outcome = send(&far, HOST, &plan, &NOT, &mut |_| {});
            // What the other computer has at the place is the very file, with the sum that was sent: only that it is not the computer that was given the file tells it from the one that was.
            assert!(matches!(&outcome, Err(Failure::Said(_))), "{case}: {outcome:?}");
            assert_eq!(std::fs::read(&local).unwrap(), SENT, "{case}: the file that was sent is as it was");
            assert_eq!(far.at_the_place().as_deref(), Some(SENT), "{case}: what is there is not written over");
            assert_eq!(far.asked(), ["ask", "receive", "look"], "{case}");
            assert!(matches!(landed(&far, HOST, &plan, &sum_hex(SENT)), Landed::Unknown(_)), "{case}: a place on another computer cannot be looked at as this one");
            assert_eq!(far.given(), 1, "{case}: nothing was sent to find out");
        }
    }
}

/// One file dropped on a tab of the far end, which sends it to the folder that the tab is in (`upload_dropped`): what is told of it, and how many files the far end was given.
fn dropped(ends: Ends, change: Change) -> (String, usize) {
    let scratch = Scratch::new("after-rename-dropped");
    let local = the_persons_file(&scratch);
    let far = Far::new(None, ends, change);
    let said = upload_dropped(&far, HOST, std::slice::from_ref(&local), FOLDER, &NOT);
    assert_eq!(std::fs::read(&local).unwrap(), SENT, "{ends:?}, {change:?}: the dropped file is as it was");
    (said, far.given())
}

/// What `send` says of the same file to the same far end, which is a failure: its words.
fn failed_words(ends: Ends, change: Change) -> String {
    let scratch = Scratch::new("after-rename-sent");
    let local = the_persons_file(&scratch);
    let far = Far::new(None, ends, change);
    let plan = prepare_send(&far, HOST, &local, PLACE).unwrap();
    match send(&far, HOST, &plan, &NOT, &mut |_| {}) {
        Err(failure) => failure.words(),
        Ok(()) => panic!("{ends:?}, {change:?}: a place that is not what was sent is no success"),
    }
}

#[test]
fn a_dropped_file_whose_place_changed_after_the_rename_is_told_as_one_failure_and_is_given_to_the_far_end_once() {
    // A lost answer that the look settles as the file that was sent is told as the one completion that an answer would have told.
    let (answered, given) = dropped(Ends::Answers, Change::Nothing);
    assert_eq!(given, 1);
    for ends in [Ends::LosesTheAnswer, Ends::HangsUp] {
        for change in [Change::Nothing, Change::SameBytes] {
            assert_eq!(dropped(ends, change), (answered.clone(), 1), "{ends:?}, {change:?}");
        }
        // A place that is not what was sent is told as the failure of that send and as nothing else: no file is told as sent for it.
        for change in [Change::Longer, Change::SameSize, Change::Gone, Change::Elsewhere] {
            let (said, given) = dropped(ends, change);
            assert_eq!(said, format!("a.txt: {}", failed_words(ends, change)), "{ends:?}, {change:?}");
            assert_eq!(given, 1, "{ends:?}, {change:?}: the far end was given the file once");
        }
    }
}
