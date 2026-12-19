//! A move that is cut off after some of its bytes have gone, or that the person ends part way, and the second try that follows it (`send`, `fetch`). The stand-in for ssh runs what it is told in the far home
//! of a test world and, when the world says so, carries only a part of what is sent or read and then ends as ssh ends a connection that is lost. What each case did is read from the disk: what the far end was
//! given and what this side received, the file that was at the place (that very file, by where it is kept and when it was written), what lay beside it while the move went on, and what the second try was held to.

use super::tests::World;
use super::*;
use std::os::unix::fs::MetadataExt as _;
use std::sync::{Arc, Mutex};

static NOT: AtomicBool = AtomicBool::new(false);

const HOST: &str = "me@devbox";
/// The file that is moved, in bytes: more than the connection carries before it is cut, and more than it can hold ahead of the far end, so that what is cut is never the end of it.
const SIZE: usize = 1_000_000;
/// How many bytes get through before the connection is cut: the sum that goes before a file and enough of the file for two reports of how far it has come.
const CUT: usize = 400_000;
const OLD: &[u8] = b"what was there";
const SOMEBODY: &[u8] = b"what somebody wrote there since";

/// A file of `len` bytes that no short piece of it can stand for, and another file by `seed`.
fn bytes(seed: u8, len: usize) -> Vec<u8> {
    (0..len).map(|at| ((at % 251) as u8) ^ seed ^ ((at / 4099) as u8)).collect()
}

fn sum_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Whether words have a sum in them, the 64 hex digits that the far end prints for a file, wherever in the words they stand.
fn says_a_sum(said: &str) -> bool {
    said.split_whitespace().any(|word| word.len() == 64 && word.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

/// What a send gives the far end for `file`: the sum on a line, and then the file.
fn what_is_sent(file: &[u8]) -> Vec<u8> {
    let mut sent = format!("{}\n", sum_hex(file)).into_bytes();
    sent.extend_from_slice(file);
    sent
}

/// An ssh that runs what it is told in the far home of `world`, and cuts a move off when the world says so: with a file `cut-receive` it carries that many bytes of what a receive is sent, and with `cut-read`
/// that many of what a read prints, and then it ends as ssh ends a connection that is lost (or, where a file `ends` says `far-fails`, as the far program ends with words of its own, and where it says `silent`, as
/// ssh ends with no word). What a receive was given is kept in `came`, and what a read let go in `went`.
fn lossy(world: &World) -> crate::remote::Over {
    let script = r##"for last; do :; done
case "$last" in
  *'cat > "$tmp"'*)
    if [ -f 'ROOT/cut-receive' ]; then
      head -c "$(cat 'ROOT/cut-receive')" | tee 'ROOT/came' | HOME='ROOT/home' sh -c "$last"
      echo 'client_loop: send disconnect: Broken pipe' >&2; exit 255
    fi;;
  *'exec cat --'*)
    if [ -f 'ROOT/cut-read' ]; then
      HOME='ROOT/home' sh -c "$last" | head -c "$(cat 'ROOT/cut-read')" | tee 'ROOT/went'
      case "$(cat 'ROOT/ends' 2>/dev/null)" in
        far-fails) echo 'cat: a.bin: Input/output error' >&2; exit 5;;
        silent) exit 255;;
      esac
      echo 'client_loop: send disconnect: Broken pipe' >&2; exit 255
    fi;;
esac
HOME='ROOT/home' exec sh -c "$last"
"##
    .replace("ROOT", &world.root.display().to_string());
    let program = crate::testkit::stage::executable(&world.root.join("ssh-cut"), format!("#!/bin/sh\n{script}"));
    let machine = crate::config::MachineConfig { name: "devbox".into(), host: HOST.into(), command: None, ssh_args: Vec::new(), watch: false };
    crate::remote::Over::standing_in(program.to_str().unwrap(), &machine)
}

/// What tells a file from another at the same place: where it is kept, when it was last written, and how long it is. A file that was written over and one that was made anew differ in it.
fn mark(path: &Path) -> (u64, i64, i64, u64) {
    let meta = std::fs::metadata(path).unwrap();
    (meta.ino(), meta.mtime(), meta.mtime_nsec(), meta.len())
}

/// The names in a folder, hidden ones too.
fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

/// What a test sees of the folder that holds the place each time a move says how far it has come.
struct Glimpse {
    done: u64,
    /// The names beside the file at the place, hidden ones too.
    beside: Vec<String>,
    /// Whether the file at the place was what it was, whole.
    whole: bool,
}

fn glimpse(folder: &Path, name: &str, was: &[u8], done: u64) -> Glimpse {
    let beside = names_in(folder).into_iter().filter(|other| other != name).collect();
    Glimpse { done, beside, whole: std::fs::read(folder.join(name)).is_ok_and(|now| now == was) }
}

/// How far a move said it had come, each time. While it went the name of the file held the file that was there, whole, and the new bytes were in one part beside it under a hidden name, or in none yet.
fn progress_of(looks: &[Glimpse], name: &str) -> Vec<u64> {
    for look in looks {
        assert!(look.whole, "the file at the place was not whole while {} bytes had come", look.done);
        let part = format!(".{name}.cursio-part-");
        assert!(look.beside.len() <= 1 && look.beside.iter().all(|other| other.starts_with(&part)), "beside the file while {} bytes had come: {:?}", look.done, look.beside);
    }
    let told: Vec<u64> = looks.iter().map(|look| look.done).collect();
    assert!(told.windows(2).all(|pair| pair[0] < pair[1]) && told.iter().all(|done| *done <= SIZE as u64), "the reports only grow, and none is more than the file: {told:?}");
    told
}

/// A disk that keeps a copy of all it was given, so that what came can be read.
struct Records {
    file: File,
    kept: Arc<Mutex<Vec<u8>>>,
}

impl Write for Records {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        let written = self.file.write(buffer)?;
        self.kept.lock().unwrap().extend_from_slice(&buffer[..written]);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.flush()
    }
}

#[test]
fn a_send_cut_off_after_some_bytes_leaves_the_file_there_and_a_second_try_is_held_to_what_is_there_then() {
    let world = World::new("cut-send");
    let over = lossy(&world);
    let new = bytes(1, SIZE);
    std::fs::write(world.here("a.bin"), &new).unwrap();
    let dest = world.there("inbox/a.bin");
    std::fs::write(&dest, OLD).unwrap();
    let before = mark(&dest);
    let folder = world.there("inbox");
    let plan = prepare_send(&over, HOST, &world.here("a.bin"), "~/inbox/a.bin").unwrap();
    assert!(matches!(plan.confirm.as_slice(), [Confirm::Overwrite(path)] if path.ends_with("inbox/a.bin")), "a file that is there is asked about: {:?}", plan.confirm);

    // The connection carries the sum and a part of the file, and is cut.
    std::fs::write(world.root.join("cut-receive"), CUT.to_string()).unwrap();
    let mut looks = Vec::new();
    let outcome = send(&over, HOST, &plan, &NOT, &mut |done| looks.push(glimpse(&folder, "a.bin", OLD, done)));
    let Err(Failure::Said(said)) = &outcome else { panic!("a connection that was cut off is a failure that is said: {outcome:?}") };
    assert!(said.contains("Broken pipe") && !said.contains("was looked at"), "what the connection said, and no look at a place that the whole file could not have reached: {said}");
    let sent = what_is_sent(&new);
    let came = std::fs::read(world.root.join("came")).unwrap();
    assert!(came.len() == CUT && came[..] == sent[..CUT], "the far end was given the sum and the first bytes of the file, no more than the connection carried: {} bytes", came.len());
    let cut_at = progress_of(&looks, "a.bin");
    assert!(cut_at.len() >= 2 && cut_at.last().is_some_and(|last| *last < SIZE as u64), "it said how far it had come, and not that it was done: {cut_at:?}");
    assert_eq!(std::fs::read(&dest).unwrap(), OLD, "the file that was there is as it was");
    assert_eq!(mark(&dest), before, "and it is that very file, not one like it");
    assert_eq!(world.left(), ["here:a.bin", "there:inbox/a.bin"], "nothing of the new file is left beside it, there or here");

    // The connection is back, and somebody wrote the file there in the meantime: the yes of the first plan was for the file that was looked at, and that is not what is there.
    std::fs::remove_file(world.root.join("cut-receive")).unwrap();
    std::fs::write(&dest, SOMEBODY).unwrap();
    let outcome = send(&over, HOST, &plan, &NOT, &mut |_| {});
    assert!(matches!(&outcome, Err(Failure::Said(said)) if said.contains("changed while you looked") && said.contains("is as it was")), "{outcome:?}");
    assert_eq!(std::fs::read(&dest).unwrap(), SOMEBODY, "what was written there since is kept");
    assert_eq!(world.left(), ["here:a.bin", "there:inbox/a.bin"], "and the file that came whole is not left beside it");

    // Asked again, the file that is there is asked about, and the yes is for it.
    let again = prepare_send(&over, HOST, &world.here("a.bin"), "~/inbox/a.bin").unwrap();
    assert!(matches!(again.confirm.as_slice(), [Confirm::Overwrite(_)]), "what is there is asked about again: {:?}", again.confirm);
    assert_ne!(again.guard.place, plan.guard.place, "the yes is for the file that is there now");
    let mut looks = Vec::new();
    let outcome = send(&over, HOST, &again, &NOT, &mut |done| looks.push(glimpse(&folder, "a.bin", SOMEBODY, done)));
    assert_eq!(outcome, Ok(()), "{outcome:?}");
    let second = progress_of(&looks, "a.bin");
    assert!(second[0] < *cut_at.last().unwrap(), "counted from the start again, and not from where the first try stopped: {second:?} after {cut_at:?}");
    assert!(std::fs::read(&dest).unwrap() == new, "the file that is sent now is whole");
    assert_eq!(world.left(), ["here:a.bin", "there:inbox/a.bin"]);
}

#[test]
fn a_download_cut_off_after_some_bytes_leaves_the_file_here_and_a_second_try_is_held_to_what_is_here_then() {
    let world = World::new("cut-fetch");
    let over = lossy(&world);
    let new = bytes(2, SIZE);
    std::fs::write(world.there("inbox/a.bin"), &new).unwrap();
    let dest = world.here("a.bin");
    std::fs::write(&dest, OLD).unwrap();
    let before = mark(&dest);
    let folder = world.root.join("here");
    let plan = prepare_fetch(&over, HOST, "~/inbox/a.bin", &folder).unwrap();
    assert!(matches!(plan.confirm.as_slice(), [Confirm::Overwrite(path)] if path.ends_with("a.bin")), "a file that is here is asked about: {:?}", plan.confirm);

    // The far end lets go of a part of the file, and the connection is cut.
    std::fs::write(world.root.join("cut-read"), CUT.to_string()).unwrap();
    let received = Arc::new(Mutex::new(Vec::new()));
    let mut looks = Vec::new();
    let outcome = fetch_onto(&over, HOST, &plan, &NOT, &mut |done| looks.push(glimpse(&folder, "a.bin", OLD, done)), &|file| -> Box<dyn Write> {
        Box::new(Records { file, kept: Arc::clone(&received) })
    });
    let Err(Failure::Said(said)) = &outcome else { panic!("a connection that was cut off is a failure that is said: {outcome:?}") };
    assert!(said.contains("Broken pipe"), "what the connection said: {said}");
    assert!(!says_a_sum(said), "the far end's line of the sum is not for the person: {said}");
    let went = std::fs::read(world.root.join("went")).unwrap();
    let got = received.lock().unwrap().clone();
    assert!(got.len() == CUT && got == went && got[..] == new[..CUT], "what came here is what the far end let go, the first bytes of the file: {} bytes of {CUT}", got.len());
    let cut_at = progress_of(&looks, "a.bin");
    assert!(cut_at.len() >= 2 && cut_at.last().is_some_and(|last| *last <= CUT as u64), "it said how far it had come, and no further than what came: {cut_at:?}");
    assert_eq!(std::fs::read(&dest).unwrap(), OLD, "the file that was here is as it was");
    assert_eq!(mark(&dest), before, "and it is that very file, not one like it");
    assert_eq!(world.left(), ["here:a.bin", "there:inbox/a.bin"], "no part of the new file is left beside it, here or there");

    // The connection is back, and the file here was saved over in the meantime: the yes of the first plan was for the file that was looked at.
    std::fs::remove_file(world.root.join("cut-read")).unwrap();
    std::fs::write(&dest, SOMEBODY).unwrap();
    let outcome = fetch(&over, HOST, &plan, &NOT, &mut |_| {});
    assert!(matches!(&outcome, Err(Failure::Said(said)) if said.contains("changed while you looked") && said.contains("was not put in place")), "{outcome:?}");
    assert_eq!(std::fs::read(&dest).unwrap(), SOMEBODY, "what was saved here since is kept");
    assert_eq!(world.left(), ["here:a.bin", "there:inbox/a.bin"], "and the file that came whole is not left beside it");

    // Asked again, the file that is here is asked about, and the yes is for it.
    let again = prepare_fetch(&over, HOST, "~/inbox/a.bin", &folder).unwrap();
    assert!(matches!(again.confirm.as_slice(), [Confirm::Overwrite(_)]), "what is here is asked about again: {:?}", again.confirm);
    assert_ne!(again.seen, plan.seen, "the yes is for the file that is here now");
    let mut looks = Vec::new();
    let outcome = fetch(&over, HOST, &again, &NOT, &mut |done| looks.push(glimpse(&folder, "a.bin", SOMEBODY, done)));
    assert_eq!(outcome, Ok(()), "{outcome:?}");
    let second = progress_of(&looks, "a.bin");
    assert!(second[0] < *cut_at.last().unwrap(), "counted from the start again, and not from where the first try stopped: {second:?} after {cut_at:?}");
    assert!(std::fs::read(&dest).unwrap() == new, "the file that comes now is whole");
    assert_eq!(world.left(), ["here:a.bin", "there:inbox/a.bin"]);
}

#[test]
fn a_download_that_ends_part_way_says_what_ended_it_and_never_the_sum_that_was_printed_first() {
    // The far program fails with words of its own, and ssh ends with no word at all: what is said is the failure, and the line of the sum, which the far end prints before the file, is not in it.
    for (ends, name) in [("far-fails", "fail-fetch"), ("silent", "silent-fetch")] {
        let world = World::new(name);
        let over = lossy(&world);
        std::fs::write(world.there("inbox/a.bin"), bytes(6, SIZE)).unwrap();
        let dest = world.here("a.bin");
        std::fs::write(&dest, OLD).unwrap();
        let before = mark(&dest);
        let plan = prepare_fetch(&over, HOST, "~/inbox/a.bin", &world.root.join("here")).unwrap();
        std::fs::write(world.root.join("cut-read"), CUT.to_string()).unwrap();
        std::fs::write(world.root.join("ends"), ends).unwrap();
        let outcome = fetch(&over, HOST, &plan, &NOT, &mut |_| {});
        let Err(Failure::Said(said)) = &outcome else { panic!("{ends}: a move that ends part way is a failure that is said: {outcome:?}") };
        assert!(!said.trim().is_empty(), "{ends}: something is said");
        assert!(!says_a_sum(said), "{ends}: the far end's line of the sum is not for the person: {said}");
        if ends == "far-fails" {
            assert!(said.contains("Input/output error"), "what the far program said: {said}");
        }
        assert_eq!(std::fs::read(&dest).unwrap(), OLD, "{ends}: the file that was here is as it was");
        assert_eq!(mark(&dest), before, "{ends}: and it is that very file");
        assert_eq!(world.left(), ["here:a.bin", "there:inbox/a.bin"], "{ends}: no part is left");
    }
}

#[test]
fn a_download_tried_again_after_the_far_file_was_changed_is_refused_and_asked_about_afresh() {
    let world = World::new("cut-fetch-source");
    let over = lossy(&world);
    std::fs::write(world.there("inbox/a.bin"), bytes(3, SIZE)).unwrap();
    let dest = world.here("a.bin");
    std::fs::write(&dest, OLD).unwrap();
    let before = mark(&dest);
    let folder = world.root.join("here");
    let plan = prepare_fetch(&over, HOST, "~/inbox/a.bin", &folder).unwrap();
    std::fs::write(world.root.join("cut-read"), CUT.to_string()).unwrap();
    assert!(matches!(fetch(&over, HOST, &plan, &NOT, &mut |_| {}), Err(Failure::Said(_))), "the connection was cut off");
    assert_eq!(mark(&dest), before);

    // The file there is another one by the time of the second try: the plan is for the file that was looked at, and what it said of its size and its sum is not true of this one.
    std::fs::remove_file(world.root.join("cut-read")).unwrap();
    std::fs::remove_file(world.there("inbox/a.bin")).unwrap();
    let newer = bytes(4, SIZE - 1000);
    std::fs::write(world.there("inbox/a.bin"), &newer).unwrap();
    let outcome = fetch(&over, HOST, &plan, &NOT, &mut |_| {});
    assert!(matches!(&outcome, Err(Failure::Said(said)) if said.contains("changed on") && said.contains("it was not fetched")), "{outcome:?}");
    assert_eq!(std::fs::read(&dest).unwrap(), OLD, "the file here is as it was");
    assert_eq!(mark(&dest), before);
    assert_eq!(world.left(), ["here:a.bin", "there:inbox/a.bin"], "and nothing of the file that was refused is left beside it");

    // Asked again, it is the file that is there now that comes, and what is here is asked about once more.
    let again = prepare_fetch(&over, HOST, "~/inbox/a.bin", &folder).unwrap();
    assert!(matches!(again.confirm.as_slice(), [Confirm::Overwrite(_)]), "{:?}", again.confirm);
    assert_eq!(again.size, newer.len() as u64, "the size that is said is the size of what is there now");
    assert_eq!(fetch(&over, HOST, &again, &NOT, &mut |_| {}), Ok(()));
    assert!(std::fs::read(&dest).unwrap() == newer);
    assert_eq!(world.left(), ["here:a.bin", "there:inbox/a.bin"]);
}

#[test]
fn a_send_that_the_person_ends_part_way_leaves_the_file_there_and_the_same_yes_holds_while_nothing_changed() {
    let world = World::new("cancel-send");
    let over = world.over();
    let new = bytes(5, SIZE);
    std::fs::write(world.here("a.bin"), &new).unwrap();
    let dest = world.there("inbox/a.bin");
    std::fs::write(&dest, OLD).unwrap();
    let before = mark(&dest);
    let folder = world.there("inbox");
    let plan = prepare_send(&over, HOST, &world.here("a.bin"), "~/inbox/a.bin").unwrap();

    // The person presses cancel when the second report of how far it has come is made.
    let cancel = AtomicBool::new(false);
    let mut looks = Vec::new();
    let outcome = send(&over, HOST, &plan, &cancel, &mut |done| {
        looks.push(glimpse(&folder, "a.bin", OLD, done));
        if looks.len() == 2 {
            cancel.store(true, Ordering::SeqCst);
        }
    });
    assert_eq!(outcome, Err(Failure::Cancelled), "{outcome:?}");
    let ended_at = progress_of(&looks, "a.bin");
    assert_eq!(ended_at.len(), 2, "nothing is counted once it is ended: {ended_at:?}");
    assert_eq!(std::fs::read(&dest).unwrap(), OLD, "the file that was there is as it was");
    assert_eq!(mark(&dest), before, "and it is that very file, not one like it");
    assert_eq!(world.left(), ["here:a.bin", "there:inbox/a.bin"], "nothing of the new file is left beside it, there or here");

    // Sent again with the file there as it was: the yes that was given is for that file, and nothing was done to it, so it still holds. It is counted from the start.
    let cancel = AtomicBool::new(false);
    let mut looks = Vec::new();
    let outcome = send(&over, HOST, &plan, &cancel, &mut |done| looks.push(glimpse(&folder, "a.bin", OLD, done)));
    assert_eq!(outcome, Ok(()), "{outcome:?}");
    let second = progress_of(&looks, "a.bin");
    assert!(second[0] < ended_at[1], "counted from the start again: {second:?} after {ended_at:?}");
    assert!(std::fs::read(&dest).unwrap() == new);
    assert_eq!(world.left(), ["here:a.bin", "there:inbox/a.bin"]);

    // Ended again, and the file there is changed before the next try: the yes is not for what is there then.
    std::fs::write(world.here("b.bin"), &new).unwrap();
    std::fs::write(world.there("inbox/b.bin"), OLD).unwrap();
    let plan = prepare_send(&over, HOST, &world.here("b.bin"), "~/inbox/b.bin").unwrap();
    let cancel = AtomicBool::new(false);
    assert_eq!(send(&over, HOST, &plan, &cancel, &mut |_| cancel.store(true, Ordering::SeqCst)), Err(Failure::Cancelled));
    std::fs::write(world.there("inbox/b.bin"), SOMEBODY).unwrap();
    let outcome = send(&over, HOST, &plan, &NOT, &mut |_| {});
    assert!(matches!(&outcome, Err(Failure::Said(said)) if said.contains("changed while you looked")), "{outcome:?}");
    assert_eq!(std::fs::read(world.there("inbox/b.bin")).unwrap(), SOMEBODY);
}

#[test]
fn a_download_that_the_person_ends_part_way_leaves_the_file_here_and_the_same_yes_holds_while_nothing_changed() {
    let world = World::new("cancel-fetch");
    let over = world.over();
    let new = bytes(6, SIZE);
    std::fs::write(world.there("inbox/a.bin"), &new).unwrap();
    let dest = world.here("a.bin");
    std::fs::write(&dest, OLD).unwrap();
    let before = mark(&dest);
    let folder = world.root.join("here");
    let plan = prepare_fetch(&over, HOST, "~/inbox/a.bin", &folder).unwrap();

    // The person presses cancel when the second report of how far it has come is made.
    let cancel = AtomicBool::new(false);
    let mut looks = Vec::new();
    let outcome = fetch(&over, HOST, &plan, &cancel, &mut |done| {
        looks.push(glimpse(&folder, "a.bin", OLD, done));
        if looks.len() == 2 {
            cancel.store(true, Ordering::SeqCst);
        }
    });
    assert_eq!(outcome, Err(Failure::Cancelled), "{outcome:?}");
    let ended_at = progress_of(&looks, "a.bin");
    assert_eq!(ended_at.len(), 2, "nothing is counted once it is ended: {ended_at:?}");
    assert_eq!(std::fs::read(&dest).unwrap(), OLD, "the file that was here is as it was");
    assert_eq!(mark(&dest), before, "and it is that very file, not one like it");
    assert_eq!(world.left(), ["here:a.bin", "there:inbox/a.bin"], "no part of the new file is left beside it");

    // Fetched again with the file here as it was: the yes still holds, and it is counted from the start.
    let cancel = AtomicBool::new(false);
    let mut looks = Vec::new();
    let outcome = fetch(&over, HOST, &plan, &cancel, &mut |done| looks.push(glimpse(&folder, "a.bin", OLD, done)));
    assert_eq!(outcome, Ok(()), "{outcome:?}");
    let second = progress_of(&looks, "a.bin");
    assert!(second[0] < ended_at[1], "counted from the start again: {second:?} after {ended_at:?}");
    assert!(std::fs::read(&dest).unwrap() == new);
    assert_eq!(world.left(), ["here:a.bin", "there:inbox/a.bin"]);

    // Ended again, and the file here is saved over before the next try: the yes is not for what is here then.
    let plan = prepare_fetch(&over, HOST, "~/inbox/a.bin", &folder).unwrap();
    let cancel = AtomicBool::new(false);
    assert_eq!(fetch(&over, HOST, &plan, &cancel, &mut |_| cancel.store(true, Ordering::SeqCst)), Err(Failure::Cancelled));
    std::fs::write(&dest, SOMEBODY).unwrap();
    let outcome = fetch(&over, HOST, &plan, &NOT, &mut |_| {});
    assert!(matches!(&outcome, Err(Failure::Said(said)) if said.contains("changed while you looked")), "{outcome:?}");
    assert_eq!(std::fs::read(&dest).unwrap(), SOMEBODY);
    assert_eq!(world.left(), ["here:a.bin", "there:inbox/a.bin"]);
}

#[test]
fn a_cancel_that_comes_with_the_last_bytes_of_a_send_puts_nothing_in_place() {
    for (name, there) in [("late-cancel-over", Some(OLD)), ("late-cancel-new", None)] {
        let world = World::new(name);
        let over = world.over();
        // Two reports of how far it has come, the second with the last byte of the file.
        let new = bytes(7, 2 * (128 << 10));
        std::fs::write(world.here("a.bin"), &new).unwrap();
        let dest = world.there("inbox/a.bin");
        if let Some(old) = there {
            std::fs::write(&dest, old).unwrap();
        }
        let before = there.map(|_| mark(&dest));
        let plan = prepare_send(&over, HOST, &world.here("a.bin"), "~/inbox/a.bin").unwrap();
        let size = new.len() as u64;
        let cancel = AtomicBool::new(false);
        let mut told = Vec::new();
        let outcome = send(&over, HOST, &plan, &cancel, &mut |done| {
            told.push(done);
            if done >= size {
                cancel.store(true, Ordering::SeqCst);
            }
        });
        assert_eq!(told.last(), Some(&size), "the last of the file was reported, and the cancel came with it: {told:?}");
        assert_eq!(outcome, Err(Failure::Cancelled), "the person is told that it was ended, and that is the truth of it: {outcome:?}");
        match there {
            Some(old) => {
                assert_eq!(std::fs::read(&dest).unwrap(), old, "the file that was there is as it was");
                assert_eq!(Some(mark(&dest)), before, "and it is that very file, not one like it");
                assert_eq!(world.left(), ["here:a.bin", "there:inbox/a.bin"]);
            }
            None => assert_eq!(world.left(), ["here:a.bin"], "nothing was put where nothing was"),
        }
    }
}

#[test]
fn a_reader_that_is_ended_after_all_of_the_file_was_read_gives_one_byte_that_is_not_the_file_s_and_then_fails() {
    let cancel = AtomicBool::new(false);
    let mut tell = |_: u64| {};
    let mut buffer = [9_u8; 4];

    // Ended before all of it was read: it fails at once, and gives nothing that is not the file's.
    let mut early = Watching::new(io::Cursor::new(vec![7_u8; 10]), &cancel, &mut tell).with_size(10);
    assert_eq!(early.read(&mut buffer).unwrap(), 4);
    cancel.store(true, Ordering::SeqCst);
    assert!(early.read(&mut buffer).is_err());
    assert_eq!(early.done, 4);

    // Ended when all of it was read: the file is not over for the far end yet, so one byte more than the file has is given, once, and then it fails. The byte is not counted as the file's.
    cancel.store(false, Ordering::SeqCst);
    let mut tell = |_: u64| {};
    let mut late = Watching::new(io::Cursor::new(vec![7_u8; 10]), &cancel, &mut tell).with_size(10);
    let read: Vec<usize> = (0..3).map(|_| late.read(&mut buffer).unwrap()).collect();
    assert_eq!(read, [4, 4, 2]);
    cancel.store(true, Ordering::SeqCst);
    buffer = [9; 4];
    assert_eq!(late.read(&mut buffer).unwrap(), 1, "one byte more than the file has");
    assert_eq!(buffer[0], 0);
    assert!(late.read(&mut buffer).is_err(), "and no more after it");
    assert_eq!(late.done, 10, "it is not the file's");

    // A file with nothing in it is all read before it is begun: ended there, it is not an empty file that is sent.
    let mut tell = |_: u64| {};
    let mut empty = Watching::new(io::Cursor::new(Vec::<u8>::new()), &cancel, &mut tell).with_size(0);
    assert_eq!(empty.read(&mut buffer).unwrap(), 1);
    assert!(empty.read(&mut buffer).is_err());

    // Not ended, it reads to its end as a reader does. One that was not told how long the file is (what is written to a disk is counted by the same type) never gives a byte of its own.
    cancel.store(false, Ordering::SeqCst);
    let mut tell = |_: u64| {};
    let mut plain = Watching::new(io::Cursor::new(vec![7_u8; 3]), &cancel, &mut tell).with_size(3);
    assert_eq!((plain.read(&mut buffer).unwrap(), plain.read(&mut buffer).unwrap()), (3, 0));
    let mut tell = |_: u64| {};
    let mut without_size = Watching::new(io::Cursor::new(vec![7_u8; 3]), &cancel, &mut tell);
    cancel.store(true, Ordering::SeqCst);
    assert!(without_size.read(&mut buffer).is_err());
}

#[test]
fn a_move_cut_off_where_nothing_was_leaves_nothing_and_what_was_made_there_since_is_not_written_over() {
    // A send to a name that nothing has.
    let world = World::new("cut-new-send");
    let over = lossy(&world);
    let new = bytes(8, SIZE);
    std::fs::write(world.here("a.bin"), &new).unwrap();
    let plan = prepare_send(&over, HOST, &world.here("a.bin"), "~/inbox/a.bin").unwrap();
    assert!(plan.confirm.is_empty(), "nothing is there to ask about: {:?}", plan.confirm);
    std::fs::write(world.root.join("cut-receive"), CUT.to_string()).unwrap();
    assert!(matches!(send(&over, HOST, &plan, &NOT, &mut |_| {}), Err(Failure::Said(_))), "the connection was cut off");
    assert_eq!(world.left(), ["here:a.bin"], "nothing is at the place, not even a part of the file");
    // Somebody makes a file there before the second try: the plan was made for a place that had nothing, so the file is not written over.
    std::fs::remove_file(world.root.join("cut-receive")).unwrap();
    std::fs::write(world.there("inbox/a.bin"), SOMEBODY).unwrap();
    let outcome = send(&over, HOST, &plan, &NOT, &mut |_| {});
    assert!(matches!(&outcome, Err(Failure::Said(said)) if said.contains("changed while you looked")), "{outcome:?}");
    assert_eq!(std::fs::read(world.there("inbox/a.bin")).unwrap(), SOMEBODY);
    assert_eq!(world.left(), ["here:a.bin", "there:inbox/a.bin"]);
    // Asked again, the file that is there is asked about.
    let again = prepare_send(&over, HOST, &world.here("a.bin"), "~/inbox/a.bin").unwrap();
    assert!(matches!(again.confirm.as_slice(), [Confirm::Overwrite(_)]), "{:?}", again.confirm);
    assert_eq!(send(&over, HOST, &again, &NOT, &mut |_| {}), Ok(()));
    assert!(std::fs::read(world.there("inbox/a.bin")).unwrap() == new);

    // A download into a folder that has no file of that name.
    let world = World::new("cut-new-fetch");
    let over = lossy(&world);
    let new = bytes(9, SIZE);
    std::fs::write(world.there("inbox/a.bin"), &new).unwrap();
    let folder = world.root.join("here");
    let plan = prepare_fetch(&over, HOST, "~/inbox/a.bin", &folder).unwrap();
    assert!(plan.confirm.is_empty(), "nothing is here to ask about: {:?}", plan.confirm);
    std::fs::write(world.root.join("cut-read"), CUT.to_string()).unwrap();
    assert!(matches!(fetch(&over, HOST, &plan, &NOT, &mut |_| {}), Err(Failure::Said(_))), "the connection was cut off");
    assert_eq!(world.left(), ["there:inbox/a.bin"], "nothing is here, not even a part of the file");
    std::fs::remove_file(world.root.join("cut-read")).unwrap();
    std::fs::write(world.here("a.bin"), SOMEBODY).unwrap();
    let outcome = fetch(&over, HOST, &plan, &NOT, &mut |_| {});
    assert!(matches!(&outcome, Err(Failure::Said(said)) if said.contains("changed while you looked")), "{outcome:?}");
    assert_eq!(std::fs::read(world.here("a.bin")).unwrap(), SOMEBODY, "what was made here since is kept");
    assert_eq!(world.left(), ["here:a.bin", "there:inbox/a.bin"]);
    let again = prepare_fetch(&over, HOST, "~/inbox/a.bin", &folder).unwrap();
    assert!(matches!(again.confirm.as_slice(), [Confirm::Overwrite(_)]), "{:?}", again.confirm);
    assert_eq!(fetch(&over, HOST, &again, &NOT, &mut |_| {}), Ok(()));
    assert!(std::fs::read(world.here("a.bin")).unwrap() == new);
}
