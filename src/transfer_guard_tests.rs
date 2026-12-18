//! What a move is held to before it puts anything in place (`Guard`): the computer is the one that was asked, the folder and the place are what the person looked at, and what came is what was
//! sent. A move that is cut off, that finds the place changed or that does not add up leaves what was there as it was, and nothing of its own: no part, no half of the file.

use super::tests::World;
use super::*;
use crate::testkit::scratch::Scratch;
use std::io::SeekFrom;

static NOT: AtomicBool = AtomicBool::new(false);

/// The sum that the far end is given before the bytes.
fn sum_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A far end that answers what is at a place as it was told to, and is asked for nothing more.
struct Says(String);

impl Ssh for Says {
    fn run(&self, _: &str) -> Result<Executed, String> {
        Ok(Executed { code: 0, stdout: self.0.clone(), stderr: String::new() })
    }

    fn put(&self, _: &str, _: &mut dyn Read) -> Result<Executed, String> {
        Err("a far end that cannot be moved to was asked to take a file".to_string())
    }

    fn get(&self, _: &str, _: &mut dyn Write) -> Result<Executed, String> {
        Err("a far end that cannot be moved from was asked for a file".to_string())
    }
}

#[test]
fn a_far_end_with_no_program_that_sums_a_file_is_not_moved_to_or_from() {
    let scratch = Scratch::new("transfer-no-sum");
    let folder = scratch.create().to_path_buf();
    let local = folder.join("a.txt");
    std::fs::write(&local, b"x").unwrap();
    let who = "who devbox|501|/home/me\n";
    let sends = Says(format!("nothing\nparent folder\npath /home/me/a.txt\n{who}tool none\n"));
    let error = prepare_send(&sends, "me@devbox", &local, "~/a.txt").unwrap_err();
    assert!(error.contains("no program that sums a file") && error.contains("Nothing was moved"), "{error}");
    let fetches = Says(format!("file 1\nparent folder\npath /home/me/a.txt\n{who}tool none\n"));
    let error = prepare_fetch(&fetches, "me@devbox", "~/a.txt", &folder).unwrap_err();
    assert!(error.contains("no program that sums a file"), "{error}");
    // One that has it is moved to and from.
    let sends = Says(format!("nothing\nparent folder\npath /home/me/a.txt\n{who}tool sha256sum\n"));
    assert_eq!(prepare_send(&sends, "me@devbox", &local, "~/a.txt").unwrap().guard.sum, Sum::Sha256sum);
}

#[test]
fn a_far_end_that_says_nothing_of_itself_is_not_taken_for_one_that_can_be_held_to_what_was_looked_at() {
    let scratch = Scratch::new("transfer-older-far-end");
    let folder = scratch.create().to_path_buf();
    let local = folder.join("a.txt");
    std::fs::write(&local, b"x").unwrap();
    // What an older answer was: a kind, a folder and a path, and no word of who answers or what it has.
    let older = Says("nothing\nparent folder\npath /home/me/a.txt\n".to_string());
    let error = prepare_send(&older, "me@devbox", &local, "~/a.txt").unwrap_err();
    assert!(error.contains("did not answer as it should"), "{error}");
    let older = Says("file 1\nparent folder\npath /home/me/a.txt\ntool sha256sum\n".to_string());
    assert!(prepare_fetch(&older, "me@devbox", "~/a.txt", &folder).unwrap_err().contains("did not answer as it should"));
    // A program that is not one of the four that are known is no program: nothing of what it says is put in a script.
    let odd = Says("file 1\nparent folder\npath /home/me/a.txt\nwho devbox|501|/home/me\ntool rm -rf\n".to_string());
    assert!(prepare_fetch(&odd, "me@devbox", "~/a.txt", &folder).unwrap_err().contains("no program that sums a file"));
}

#[test]
fn what_comes_is_put_in_place_only_when_it_is_what_the_sum_said() {
    let world = World::new("sums");
    let over = world.over();
    std::fs::write(world.here("a.txt"), b"hello").unwrap();
    let plan = prepare_send(&over, "me@devbox", &world.here("a.txt"), "~/inbox/a.txt").unwrap();
    let script = receive_script(&plan.to, 5, &plan.guard);
    let sum = sum_hex(b"hello");
    // One letter of it was damaged on the way: the count is right and the sum is not.
    let done = over.put(&script, &mut format!("{sum}\nhellO").as_bytes()).unwrap();
    assert_eq!(done.code, DIFFERS, "{done:?}");
    assert_eq!(world.left(), ["here:a.txt"], "nothing is left there, a part least");
    // What was sent with its own sum is put in place.
    let done = over.put(&script, &mut format!("{sum}\nhello").as_bytes()).unwrap();
    assert_eq!(done.code, 0, "{done:?}");
    assert_eq!(std::fs::read(world.there("inbox/a.txt")).unwrap(), b"hello");
    assert_eq!(world.left(), ["here:a.txt", "there:inbox/a.txt"]);
}

#[test]
fn a_file_that_changes_while_it_is_sent_is_not_put_in_place_and_what_was_there_is_kept() {
    let world = World::new("changing");
    let over = world.over();
    std::fs::write(world.here("big.bin"), vec![b'a'; 1 << 20]).unwrap();
    std::fs::write(world.there("inbox/big.bin"), b"old").unwrap();
    let plan = prepare_send(&over, "me@devbox", &world.here("big.bin"), "~/inbox/big.bin").unwrap();
    assert_eq!(plan.confirm.len(), 1, "what is there is asked about");
    // A byte of the part that has not gone yet is changed in place: the size is the same, and the bytes are not.
    let local = world.here("big.bin");
    let mut changed = false;
    let outcome = send(&over, "me@devbox", &plan, &NOT, &mut |_| {
        if !std::mem::replace(&mut changed, true) {
            let mut file = std::fs::OpenOptions::new().write(true).open(&local).unwrap();
            file.seek(SeekFrom::Start(1_000_000)).unwrap();
            file.write_all(b"b").unwrap();
        }
    });
    assert!(changed, "the file was changed while it went");
    assert!(matches!(&outcome, Err(Failure::Said(said)) if said.contains("the sums differ")), "{outcome:?}");
    assert_eq!(std::fs::read(world.there("inbox/big.bin")).unwrap(), b"old");
    assert_eq!(world.left(), ["here:big.bin", "there:inbox/big.bin"]);
}

#[test]
fn a_file_that_is_not_the_size_it_was_when_the_person_looked_is_not_sent() {
    let world = World::new("grew");
    let over = world.over();
    std::fs::write(world.here("a.txt"), b"short").unwrap();
    let plan = prepare_send(&over, "me@devbox", &world.here("a.txt"), "~/inbox/a.txt").unwrap();
    std::fs::write(world.here("a.txt"), b"much longer than it was").unwrap();
    let outcome = send(&over, "me@devbox", &plan, &NOT, &mut |_| {});
    assert!(matches!(&outcome, Err(Failure::Said(said)) if said.contains("changed while you looked") && said.contains("was not sent")), "{outcome:?}");
    assert_eq!(world.left(), ["here:a.txt"]);
}

/// A body that gives what it was given and then fails, as a connection does that is lost in the middle of a file.
struct Breaks {
    data: Vec<u8>,
    given: usize,
}

impl Read for Breaks {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.given >= self.data.len() {
            return Err(io::Error::from(io::ErrorKind::ConnectionReset));
        }
        let more = buffer.len().min(self.data.len() - self.given).min(4096);
        buffer[..more].copy_from_slice(&self.data[self.given..self.given + more]);
        self.given += more;
        Ok(more)
    }
}

#[test]
fn a_connection_lost_in_the_middle_of_a_send_leaves_the_file_that_was_there_and_nothing_else() {
    let world = World::new("lost-send");
    let over = world.over();
    std::fs::write(world.here("a.txt"), vec![b'n'; 100_000]).unwrap();
    std::fs::write(world.there("inbox/a.txt"), b"old").unwrap();
    let plan = prepare_send(&over, "me@devbox", &world.here("a.txt"), "~/inbox/a.txt").unwrap();
    // The sum, and then forty thousand of the hundred thousand bytes, and then the connection is gone.
    let mut body = Breaks { data: format!("{}\n{}", sum_hex(&vec![b'n'; 100_000]), "n".repeat(40_000)).into_bytes(), given: 0 };
    let outcome = over.put(&receive_script(&plan.to, 100_000, &plan.guard), &mut body);
    let said = outcome.expect_err("the copy broke");
    assert!(said.contains("the connection was lost"), "{said}");
    assert_eq!(std::fs::read(world.there("inbox/a.txt")).unwrap(), b"old", "interrupted over a file that was there: it is as it was");
    assert_eq!(world.left(), ["here:a.txt", "there:inbox/a.txt"], "and no part is left beside it");
    // The same where nothing was: nothing is there after.
    let plan = prepare_send(&over, "me@devbox", &world.here("a.txt"), "~/inbox/new.txt").unwrap();
    let mut body = Breaks { data: format!("{}\n{}", sum_hex(&vec![b'n'; 100_000]), "n".repeat(10)).into_bytes(), given: 0 };
    over.put(&receive_script(&plan.to, 100_000, &plan.guard), &mut body).expect_err("the copy broke");
    assert_eq!(world.left(), ["here:a.txt", "there:inbox/a.txt"]);
}

#[test]
fn a_far_end_that_cannot_hold_the_file_leaves_what_was_there_and_nothing_of_its_own() {
    let world = World::new("far-full");
    // The far end may write files of eight thousand bytes at most (`ulimit -f` counts blocks of 512): the write of a larger one is refused, as a full disk refuses it.
    let program = crate::testkit::stage::executable(
        &world.root.join("ssh-small"),
        format!("#!/bin/sh\nfor last; do :; done; ulimit -f 16; HOME='{}' exec sh -c \"$last\"\n", world.root.join("home").display()),
    );
    let machine = crate::config::MachineConfig { name: "devbox".into(), host: "me@devbox".into(), command: None, ssh_args: Vec::new(), watch: false };
    let small = crate::remote::Over::standing_in(program.to_str().unwrap(), &machine);
    std::fs::write(world.here("big.bin"), vec![b'x'; 100_000]).unwrap();
    std::fs::write(world.there("inbox/big.bin"), b"old").unwrap();
    let plan = prepare_send(&small, "me@devbox", &world.here("big.bin"), "~/inbox/big.bin").unwrap();
    let outcome = send(&small, "me@devbox", &plan, &NOT, &mut |_| {});
    assert!(matches!(outcome, Err(Failure::Said(_))), "{outcome:?}");
    assert_eq!(std::fs::read(world.there("inbox/big.bin")).unwrap(), b"old");
    assert_eq!(world.left(), ["here:big.bin", "there:inbox/big.bin"]);
}

#[test]
fn a_place_that_got_a_file_after_the_plan_is_not_written_over_and_the_first_one_keeps_it() {
    let world = World::new("race-send");
    let over = world.over();
    std::fs::write(world.here("a.txt"), b"first").unwrap();
    // Two sends of one name, both planned while nothing was there: neither asks, and only one can be the first.
    let first = prepare_send(&over, "me@devbox", &world.here("a.txt"), "~/inbox/a.txt").unwrap();
    std::fs::write(world.here("a.txt"), b"second").unwrap();
    let second = prepare_send(&over, "me@devbox", &world.here("a.txt"), "~/inbox/a.txt").unwrap();
    assert!(first.confirm.is_empty() && second.confirm.is_empty());
    std::fs::write(world.here("a.txt"), b"first").unwrap();
    send(&over, "me@devbox", &first, &NOT, &mut |_| {}).unwrap();
    std::fs::write(world.here("a.txt"), b"second").unwrap();
    let outcome = send(&over, "me@devbox", &second, &NOT, &mut |_| {});
    assert!(matches!(&outcome, Err(Failure::Said(said)) if said.contains("changed while you looked") && said.contains("is as it was")), "{outcome:?}");
    assert_eq!(std::fs::read(world.there("inbox/a.txt")).unwrap(), b"first");
    assert_eq!(world.left(), ["here:a.txt", "there:inbox/a.txt"], "no part of the second is left");
}

#[test]
fn the_file_that_the_yes_was_for_is_the_one_that_is_replaced() {
    let world = World::new("race-over");
    let over = world.over();
    std::fs::write(world.here("a.txt"), b"mine").unwrap();
    std::fs::write(world.there("inbox/a.txt"), b"what the person said yes to replacing").unwrap();
    let plan = prepare_send(&over, "me@devbox", &world.here("a.txt"), "~/inbox/a.txt").unwrap();
    assert_eq!(plan.confirm.len(), 1);
    // Another file is put there meanwhile (a new one, in the old one's place): the yes was not for it.
    std::fs::remove_file(world.there("inbox/a.txt")).unwrap();
    std::fs::write(world.there("inbox/a.txt"), b"somebody else's, made a moment ago").unwrap();
    let outcome = send(&over, "me@devbox", &plan, &NOT, &mut |_| {});
    assert!(matches!(&outcome, Err(Failure::Said(said)) if said.contains("changed while you looked")), "{outcome:?}");
    assert_eq!(std::fs::read(world.there("inbox/a.txt")).unwrap(), b"somebody else's, made a moment ago");
    // The file that was looked at, as it was, is replaced.
    let plan = prepare_send(&over, "me@devbox", &world.here("a.txt"), "~/inbox/a.txt").unwrap();
    send(&over, "me@devbox", &plan, &NOT, &mut |_| {}).unwrap();
    assert_eq!(std::fs::read(world.there("inbox/a.txt")).unwrap(), b"mine");
    assert_eq!(world.left(), ["here:a.txt", "there:inbox/a.txt"]);
}

#[test]
fn a_link_at_the_place_is_not_written_over_or_through() {
    let world = World::new("links");
    let over = world.over();
    std::fs::write(world.here("a.txt"), b"mine").unwrap();
    std::fs::write(world.there("inbox/real.txt"), b"keep").unwrap();
    crate::os_fs::symlink(world.there("inbox/real.txt"), world.there("inbox/link.txt")).unwrap();
    // A link that is there when it is asked: the plan says so, and none is made.
    let error = prepare_send(&over, "me@devbox", &world.here("a.txt"), "~/inbox/link.txt").unwrap_err();
    assert!(error.contains("is a link there"), "{error}");
    // A folder that has the link in it, with the file under its own name: the same.
    std::fs::write(world.here("link.txt"), b"mine").unwrap();
    let error = prepare_send(&over, "me@devbox", &world.here("link.txt"), "~/inbox/").unwrap_err();
    assert!(error.contains("is a link there"), "{error}");
    // A link that is made after the plan (nothing was there): the move finds it and puts nothing, through it least.
    let plan = prepare_send(&over, "me@devbox", &world.here("a.txt"), "~/inbox/later.txt").unwrap();
    crate::os_fs::symlink(world.there("inbox/real.txt"), world.there("inbox/later.txt")).unwrap();
    let outcome = send(&over, "me@devbox", &plan, &NOT, &mut |_| {});
    assert!(matches!(&outcome, Err(Failure::Said(said)) if said.contains("changed while you looked")), "{outcome:?}");
    assert_eq!(std::fs::read(world.there("inbox/real.txt")).unwrap(), b"keep");
    assert!(std::fs::symlink_metadata(world.there("inbox/later.txt")).unwrap().file_type().is_symlink());
}

#[test]
fn a_folder_that_was_swapped_for_a_link_after_the_plan_is_not_written_into() {
    let world = World::new("folder-swap");
    let over = world.over();
    std::fs::write(world.here("a.txt"), b"mine").unwrap();
    let plan = prepare_send(&over, "me@devbox", &world.here("a.txt"), "~/inbox/a.txt").unwrap();
    // The folder that was looked at is moved away, and a link to another folder takes its name.
    std::fs::rename(world.there("inbox"), world.there("inbox.old")).unwrap();
    std::fs::create_dir(world.there("elsewhere")).unwrap();
    crate::os_fs::symlink(world.there("elsewhere"), world.there("inbox")).unwrap();
    let outcome = send(&over, "me@devbox", &plan, &NOT, &mut |_| {});
    assert!(matches!(&outcome, Err(Failure::Said(said)) if said.contains("changed while you looked")), "{outcome:?}");
    assert_eq!(std::fs::read_dir(world.there("elsewhere")).unwrap().count(), 0, "nothing was put in the folder that the link leads to");
    assert_eq!(std::fs::read_dir(world.there("inbox.old")).unwrap().count(), 0);
}

#[test]
fn a_computer_that_is_not_the_one_that_was_asked_is_neither_written_to_nor_read_from() {
    let world = World::new("who");
    let over = world.over();
    std::fs::write(world.here("a.txt"), b"hello").unwrap();
    std::fs::write(world.there("inbox/old.txt"), b"secret").unwrap();
    let plan = prepare_send(&over, "me@devbox", &world.here("a.txt"), "~/inbox/a.txt").unwrap();
    let mut elsewhere = plan.guard.clone();
    elsewhere.who = "another|501|/home/another".to_string();
    let done = over.put(&receive_script(&plan.to, 5, &elsewhere), &mut format!("{}\nhello", sum_hex(b"hello")).as_bytes()).unwrap();
    assert_eq!(done.code, ELSEWHERE, "{done:?}");
    assert!(!world.there("inbox/a.txt").exists());
    // And what is read from it: nothing is printed.
    let found = prepare_fetch(&over, "me@devbox", "~/inbox/old.txt", &world.root.join("here")).unwrap();
    let mut elsewhere = found.guard.clone();
    elsewhere.who = "another|501|/home/another".to_string();
    let mut printed = Vec::new();
    let done = over.get(&read_script(&found.from, &elsewhere), &mut printed).unwrap();
    assert_eq!((done.code, printed.len()), (ELSEWHERE, 0), "{done:?}");
    // The file as it was looked at is printed after its sum.
    let mut printed = Vec::new();
    let done = over.get(&read_script(&found.from, &found.guard), &mut printed).unwrap();
    assert_eq!((done.code, printed.as_slice()), (0, b"secret".as_slice()));
    assert_eq!(sum_said(&done.stderr), Some(sum_hex(b"secret")));
}

#[test]
fn names_with_letters_of_every_language_and_blanks_go_both_ways_and_come_back_whole() {
    let world = World::new("unicode");
    let over = world.over();
    let names = ["\u{43e}\u{442}\u{447}\u{451}\u{442} \u{2116}1.txt", "na\u{ef}ve caf\u{e9}.txt", "\u{65e5}\u{672c}\u{8a9e} \u{30d5}\u{30a1}\u{30a4}\u{30eb}.md", "party \u{1f389}.bin", "two  blanks.txt", "dash-\u{2014}-name.txt"];
    std::fs::create_dir_all(world.here("back")).unwrap();
    for name in names {
        std::fs::write(world.here(name), name.as_bytes()).unwrap();
        let plan = prepare_send(&over, "me@devbox", &world.here(name), "~/inbox/").unwrap();
        assert_eq!(plan.to, world.there(&format!("inbox/{name}")).to_string_lossy(), "{name}");
        send(&over, "me@devbox", &plan, &NOT, &mut |_| {}).unwrap_or_else(|failure| panic!("{name}: {}", failure.words()));
        assert_eq!(std::fs::read(world.there(&format!("inbox/{name}"))).unwrap(), name.as_bytes(), "{name}");
        let plan = prepare_fetch(&over, "me@devbox", &format!("~/inbox/{name}"), &world.root.join("here/back")).unwrap();
        fetch(&over, "me@devbox", &plan, &NOT, &mut |_| {}).unwrap_or_else(|failure| panic!("{name}: {}", failure.words()));
        assert_eq!(std::fs::read(world.here(&format!("back/{name}"))).unwrap(), name.as_bytes(), "{name}");
        // And the route says the name as it is.
        assert_eq!(plan.route("devbox", "This Mac").name, name);
    }
    assert_eq!(world.left().len(), names.len() * 3, "{:?}", world.left());
}

/// A far end that gives a file of `len` letters, and says its sum as `sum` says it.
struct Gives<'a> {
    len: usize,
    sum: Option<String>,
    /// Set when the bytes have all been given: the person pressed cancel as the last of them came.
    cancel_at_the_end: Option<&'a AtomicBool>,
}

impl Ssh for Gives<'_> {
    fn run(&self, _: &str) -> Result<Executed, String> {
        Ok(Executed { code: 0, stdout: format!("file {}\nparent folder\npath /home/me/a.bin\n{FAR_FACTS}", self.len), stderr: String::new() })
    }

    fn put(&self, _: &str, _: &mut dyn Read) -> Result<Executed, String> {
        Err("nothing is sent here".to_string())
    }

    fn get(&self, _: &str, sink: &mut dyn Write) -> Result<Executed, String> {
        sink.write_all(&vec![b'z'; self.len]).map_err(|error| format!("the copy from devbox broke: {}", crate::io_words::why(&error)))?;
        if let Some(cancel) = self.cancel_at_the_end {
            cancel.store(true, Ordering::SeqCst);
        }
        let stderr = self.sum.as_ref().map(|sum| format!("Warning: Permanently added 'devbox' to the list of known hosts.\nsum {sum}\n")).unwrap_or_default();
        Ok(Executed { code: 0, stdout: String::new(), stderr })
    }
}

/// The names in a folder.
fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn a_file_that_comes_is_put_in_place_only_when_it_is_what_the_far_end_summed() {
    let scratch = Scratch::new("transfer-fetch-sum");
    let folder = scratch.create().to_path_buf();
    let right = sum_hex(&vec![b'z'; 5000]);
    let name = folder.join("a.bin");
    // Another sum: what came is not what it has.
    let far = Gives { len: 5000, sum: Some(sum_hex(b"another")), cancel_at_the_end: None };
    let plan = prepare_fetch(&far, "me@devbox", "~/a.bin", &folder).unwrap();
    let outcome = fetch(&far, "me@devbox", &plan, &NOT, &mut |_| {});
    assert!(matches!(&outcome, Err(Failure::Said(said)) if said.contains("the sums differ")), "{outcome:?}");
    assert!(names_in(&folder).is_empty(), "{:?}", names_in(&folder));
    // No sum said at all: nothing is vouched for.
    let far = Gives { len: 5000, sum: None, cancel_at_the_end: None };
    let outcome = fetch(&far, "me@devbox", &plan, &NOT, &mut |_| {});
    assert!(matches!(&outcome, Err(Failure::Said(said)) if said.contains("the sums differ")), "{outcome:?}");
    assert!(names_in(&folder).is_empty());
    // A sum that is not a sum is none.
    let far = Gives { len: 5000, sum: Some("not a sum".into()), cancel_at_the_end: None };
    assert!(fetch(&far, "me@devbox", &plan, &NOT, &mut |_| {}).is_err());
    // The right one, said among what ssh says.
    let far = Gives { len: 5000, sum: Some(right.to_uppercase()), cancel_at_the_end: None };
    fetch(&far, "me@devbox", &plan, &NOT, &mut |_| {}).unwrap();
    assert_eq!(std::fs::read(&name).unwrap(), vec![b'z'; 5000]);
    assert_eq!(names_in(&folder), ["a.bin"]);
}

#[test]
fn a_cancel_that_comes_with_the_last_bytes_puts_nothing_in_place() {
    let scratch = Scratch::new("transfer-late-cancel");
    let folder = scratch.create().to_path_buf();
    std::fs::write(folder.join("a.bin"), b"what was there").unwrap();
    let cancel = AtomicBool::new(false);
    let far = Gives { len: 5000, sum: Some(sum_hex(&vec![b'z'; 5000])), cancel_at_the_end: Some(&cancel) };
    let plan = prepare_fetch(&far, "me@devbox", "~/a.bin", &folder).unwrap();
    assert_eq!(plan.confirm.len(), 1);
    let outcome = fetch(&far, "me@devbox", &plan, &cancel, &mut |_| {});
    assert_eq!(outcome, Err(Failure::Cancelled));
    assert_eq!(std::fs::read(folder.join("a.bin")).unwrap(), b"what was there");
    assert_eq!(names_in(&folder), ["a.bin"], "no part is left");
}

#[test]
fn a_connection_lost_in_the_middle_of_a_fetch_leaves_the_file_that_was_there_and_no_part() {
    /// Gives forty thousand bytes of a file of a hundred thousand, and the connection is lost.
    struct Lost;

    impl Ssh for Lost {
        fn run(&self, _: &str) -> Result<Executed, String> {
            Ok(Executed { code: 0, stdout: format!("file 100000\nparent folder\npath /home/me/a.bin\n{FAR_FACTS}"), stderr: String::new() })
        }

        fn put(&self, _: &str, _: &mut dyn Read) -> Result<Executed, String> {
            Err("nothing is sent here".to_string())
        }

        fn get(&self, _: &str, sink: &mut dyn Write) -> Result<Executed, String> {
            let _ = sink.write_all(&vec![b'z'; 40_000]);
            Err(format!("the copy from devbox broke: {}", crate::io_words::why(&io::Error::from(io::ErrorKind::ConnectionReset))))
        }
    }

    let scratch = Scratch::new("transfer-lost-fetch");
    let folder = scratch.create().to_path_buf();
    std::fs::write(folder.join("a.bin"), b"what was there").unwrap();
    let plan = prepare_fetch(&Lost, "me@devbox", "~/a.bin", &folder).unwrap();
    let outcome = fetch(&Lost, "me@devbox", &plan, &NOT, &mut |_| {});
    assert!(matches!(&outcome, Err(Failure::Said(said)) if said.contains("the connection was lost")), "{outcome:?}");
    assert_eq!(std::fs::read(folder.join("a.bin")).unwrap(), b"what was there");
    assert_eq!(names_in(&folder), ["a.bin"], "no part is left");
}

#[test]
fn a_full_disk_here_is_told_as_the_disk_and_leaves_the_file_that_was_there() {
    /// A disk that has room for `left` bytes more.
    struct Room {
        file: File,
        left: usize,
    }

    impl Write for Room {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            if self.left == 0 {
                return Err(io::Error::from(io::ErrorKind::StorageFull));
            }
            let more = buffer.len().min(self.left);
            self.file.write_all(&buffer[..more])?;
            self.left -= more;
            Ok(more)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.file.flush()
        }
    }

    let scratch = Scratch::new("transfer-full-disk");
    let folder = scratch.create().to_path_buf();
    std::fs::write(folder.join("a.bin"), b"what was there").unwrap();
    let far = Gives { len: 300_000, sum: Some(sum_hex(&vec![b'z'; 300_000])), cancel_at_the_end: None };
    let plan = prepare_fetch(&far, "me@devbox", "~/a.bin", &folder).unwrap();
    let outcome = fetch_onto(&far, "me@devbox", &plan, &NOT, &mut |_| {}, &|file| -> Box<dyn Write> { Box::new(Room { file, left: 100_000 }) });
    assert!(matches!(&outcome, Err(Failure::Said(said)) if said.starts_with("cannot write ") && said.contains("the disk is full")), "{outcome:?}");
    assert_eq!(std::fs::read(folder.join("a.bin")).unwrap(), b"what was there");
    assert_eq!(names_in(&folder), ["a.bin"], "no part is left");
    // With room it goes through.
    fetch(&far, "me@devbox", &plan, &NOT, &mut |_| {}).unwrap();
    assert_eq!(std::fs::metadata(folder.join("a.bin")).unwrap().len(), 300_000);
}

#[test]
fn a_part_is_put_where_nothing_is_and_never_over_what_has_been_made_there() {
    let scratch = Scratch::new("transfer-publish-new");
    let folder = scratch.create().to_path_buf();
    let (part, target) = (folder.join(".a.part"), folder.join("a"));
    std::fs::write(&part, b"new").unwrap();
    assert!(put_where_nothing_was(&part, &target).unwrap());
    assert_eq!(std::fs::read(&target).unwrap(), b"new");
    // Something is there now: the part is not put, and what is there is as it was. The part is the caller's to take away.
    std::fs::write(&part, b"newer").unwrap();
    assert!(!put_where_nothing_was(&part, &target).unwrap());
    assert_eq!(std::fs::read(&target).unwrap(), b"new");
    assert!(part.exists());
    // A link counts as something, and is not written through.
    std::fs::write(folder.join("outside"), b"keep").unwrap();
    crate::os_fs::symlink(folder.join("outside"), folder.join("link")).unwrap();
    assert!(!put_where_nothing_was(&part, &folder.join("link")).unwrap());
    assert_eq!(std::fs::read(folder.join("outside")).unwrap(), b"keep");
}

#[test]
fn the_route_names_both_computers_the_whole_folders_the_file_and_its_size() {
    let guard = Guard { who: "devbox|501|/home/me".into(), sum: Sum::Sha256sum, place: Place::Nothing, real: None };
    let send = Plan {
        direction: Direction::Send,
        from: "/Users/me/Documents/\u{43e}\u{442}\u{447}\u{451}\u{442}.pdf".into(),
        to: "/srv/in/\u{43e}\u{442}\u{447}\u{451}\u{442}.pdf".into(),
        size: 1234,
        confirm: Vec::new(),
        seen: None,
        guard: guard.clone(),
        target: String::new(),
    };
    assert_eq!(
        send.route("devbox", "This Mac"),
        Route {
            name: "\u{43e}\u{442}\u{447}\u{451}\u{442}.pdf".into(),
            size: 1234,
            from_computer: "This Mac".into(),
            from_folder: "/Users/me/Documents".into(),
            to_computer: "devbox".into(),
            to_folder: "/srv/in".into(),
        }
    );
    let fetch = Plan { direction: Direction::Fetch, from: "/srv/in/a.txt".into(), to: "/Users/me/Downloads/a.txt".into(), size: 5, confirm: Vec::new(), seen: Some(Seen::Nothing), guard, target: String::new() };
    let route = fetch.route("devbox", "This Mac");
    assert_eq!((route.name.as_str(), route.from_computer.as_str(), route.from_folder.as_str()), ("a.txt", "devbox", "/srv/in"));
    assert_eq!((route.to_computer.as_str(), route.to_folder.as_str()), ("This Mac", "/Users/me/Downloads"));
    // A file at the top of a disk is in `/`, and not in no folder.
    assert_eq!(folder_there("/a.txt"), "/");
    assert_eq!(folder_there("/srv/in/"), "/srv");
}

#[test]
fn a_computer_that_was_edited_is_not_the_one_that_was_asked_and_a_rename_is() {
    let machine = crate::config::MachineConfig { name: "devbox".into(), host: "me@devbox".into(), command: None, ssh_args: Vec::new(), watch: false };
    assert_eq!(target_of(&machine), target_of(&machine.clone()));
    let mut elsewhere = machine.clone();
    elsewhere.host = "me@elsewhere".into();
    let mut other_port = machine.clone();
    other_port.ssh_args = vec!["-p".into(), "2222".into()];
    let mut other_program = machine.clone();
    other_program.command = Some("/opt/cursio".into());
    for other in [&elsewhere, &other_port, &other_program] {
        assert_ne!(target_of(&machine), target_of(other), "{other:?}");
    }
    // The name is how it is listed, and not how it is reached.
    let mut renamed = machine.clone();
    renamed.name = "box".into();
    assert_eq!(target_of(&machine), target_of(&renamed));
    // A plan is for the computer that it was made for.
    let plan = Plan {
        direction: Direction::Fetch,
        from: "/a".into(),
        to: "/b".into(),
        size: 1,
        confirm: Vec::new(),
        seen: None,
        guard: Guard { who: "x".into(), sum: Sum::Shasum, place: Place::Nothing, real: None },
        target: String::new(),
    };
    assert_eq!(plan.for_target(target_of(&machine)).target, target_of(&machine));
}
