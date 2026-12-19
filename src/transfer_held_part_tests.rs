//! A fetch on Windows against what a program that holds a file does to it (a virus scanner that looks at what was just made, a viewer that has the file open). Every case asks
//! the same of `fetch`: the answer says what happened (the failure that it was, or the person's cancel, and never a file put in place when it was not), the file at the place is
//! whole, nothing of the person's beside it is touched, and the part that the fetch made for the bytes is gone as soon as no program holds it. The programs are real handles of the
//! test on real files in folders of its own, and the far end is a stand-in that sends bytes and fails, or is ended, as the test says.

use super::*;
use crate::atomic_file::{Mode, kit, write};
use crate::testkit::process_counts::counts;
use crate::testkit::scratch::{Scratch, names_in};
use std::cell::RefCell;
use std::fs::OpenOptions;
use std::process::Command;
use std::time::Duration;

/// The sum of `bytes` as the far end prints it: 64 hex digits.
fn sum_hex(bytes: &[u8]) -> String {
    use sha2::Digest as _;
    Sha256::digest(bytes).iter().map(|byte| format!("{byte:02x}")).collect()
}

/// What was at the place before the fetch.
const OLD: &[u8] = b"the file that was there, whole";
/// What the far end has.
const NEW: &[u8] = b"the file as the far end has it, whole";
/// What the person wrote at the place while the file was on its way.
const THEIRS: &[u8] = b"what the person wrote there meanwhile";

/// How what the far end runs ends, once all its bytes have been sent.
#[derive(Clone, Copy, Debug)]
enum Ends {
    /// It ended well.
    Whole,
    /// It ended with a code of its own.
    Code(i32),
    /// The connection broke.
    Broken,
}

/// The far end of a test: it sends `body` as two writes, runs `between` after the first (the test holds the part there, or ends the fetch, or changes the place), and ends as
/// `ends` says.
struct Far<'a> {
    body: &'a [u8],
    between: &'a dyn Fn(),
    ends: Ends,
}

impl Ssh for Far<'_> {
    fn run(&self, _: &str) -> Result<Executed, String> {
        Err("a fetch that has its plan asks nothing more".into())
    }

    fn put(&self, _: &str, _: &mut dyn Read) -> Result<Executed, String> {
        Err("nothing is sent".into())
    }

    fn get(&self, _: &str, sink: &mut dyn Write) -> Result<Executed, String> {
        let (first, second) = self.body.split_at(self.body.len() / 2);
        sink.write_all(first).map_err(|error| error.to_string())?;
        (self.between)();
        // What ends the fetch in between is told here as the copy that broke: the sink says no to the next write.
        sink.write_all(second).map_err(|error| format!("the copy from me@devbox broke: {error}"))?;
        match self.ends {
            // What the far end sums the file to be, before the bytes, as the script that prints it says it.
            Ends::Whole => Ok(Executed { code: 0, stdout: String::new(), stderr: format!("sum {}\n", sum_hex(self.body)) }),
            Ends::Code(code) => Ok(Executed { code, stdout: String::new(), stderr: "it said no".into() }),
            Ends::Broken => Err("the connection broke".into()),
        }
    }
}

/// The five ways that a fetch fails after its part was made, each as the person meets it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fails {
    /// The connection broke.
    Broke,
    /// The program at the far end ended with a code.
    Said,
    /// Fewer bytes came than the plan said.
    Short,
    /// The person ended it.
    Cancelled,
    /// The person wrote a file at the place while this one was on its way, so the yes that they gave is not for what is there.
    Changed,
}

const EVERY_FAILURE: [Fails; 5] = [Fails::Broke, Fails::Said, Fails::Short, Fails::Cancelled, Fails::Changed];

/// The folders of a test, with the file that is at the place and what else is in the folder that is not the fetch's: a file of the same name with a word after it, a file that
/// only begins the way a part does, a file of another name, and the part of a fetch of that other file that this process has on its way.
struct World {
    scratch: Scratch,
    /// Another folder of the test's own, where the writes are made that ask again for a part that could not be taken away: the window writes files all the time, none of them in
    /// the folder of a fetch.
    noise: Scratch,
    target: PathBuf,
}

impl World {
    /// A folder with `data.bin` in it, holding `OLD`.
    fn new(name: &str) -> World {
        let world = World::empty(name);
        std::fs::write(&world.target, OLD).unwrap();
        world
    }

    /// A folder with nothing at the place yet.
    fn empty(name: &str) -> World {
        let (scratch, noise) = (Scratch::new(name), Scratch::new(name));
        let dir = scratch.create().to_path_buf();
        noise.create();
        for (file, held) in World::neighbours() {
            std::fs::write(dir.join(file), held).unwrap();
        }
        let target = dir.join("data.bin");
        World { scratch, noise, target }
    }

    /// The files of the folder that are not the fetch's, with what each holds.
    fn neighbours() -> Vec<(String, &'static str)> {
        vec![
            ("data.bin.txt".into(), "a note beside it"),
            (".data.bin.cursio-part-notes".into(), "theirs: it only begins the way a part does"),
            ("other.bin".into(), "another file"),
            (format!(".other.bin.cursio-part-{}-7", std::process::id()), "the part of a fetch of another file that is on its way"),
        ]
    }

    fn dir(&self) -> &Path {
        self.scratch.path()
    }

    /// The fetch of `body` that the plan says is `size` bytes long, with `between` run at the far end after the first half, ended as `ends` says, and `cancel` as the flag that
    /// the person's cancel sets.
    fn fetch(&self, body: &[u8], size: usize, between: &dyn Fn(), ends: Ends, cancel: &AtomicBool) -> Result<(), Failure> {
        let plan = Plan {
            direction: Direction::Fetch,
            from: "/srv/data.bin".into(),
            to: self.target.to_string_lossy().into_owned(),
            size: size as u64,
            confirm: Vec::new(),
            seen: Some(Seen::at(&self.target)),
            guard: Guard { who: "devbox|501|/home/me".into(), sum: Sum::Sha256sum, place: Place::Nothing, real: None },
            target: String::new(),
        };
        fetch(&Far { body, between, ends }, "me@devbox", &plan, cancel, &mut |_| {})
    }

    /// A fetch of `NEW` that fails the way `how` says, with `between` run after the first half of the bytes.
    fn fails(&self, how: Fails, between: &dyn Fn()) -> Result<(), Failure> {
        let cancel = AtomicBool::new(false);
        let meanwhile = || {
            between();
            match how {
                Fails::Cancelled => cancel.store(true, Ordering::SeqCst),
                Fails::Changed => std::fs::write(&self.target, THEIRS).unwrap(),
                Fails::Broke | Fails::Said | Fails::Short => {}
            }
        };
        let (size, ends) = match how {
            Fails::Broke => (NEW.len(), Ends::Broken),
            Fails::Said => (NEW.len(), Ends::Code(7)),
            Fails::Short => (NEW.len() + 10, Ends::Whole),
            Fails::Cancelled | Fails::Changed => (NEW.len(), Ends::Whole),
        };
        self.fetch(NEW, size, &meanwhile, ends, &cancel)
    }

    /// What is at the place after a fetch that failed this way: the file that was there, or what the person wrote there meanwhile.
    fn left_at_the_place(how: Fails) -> &'static [u8] {
        if how == Fails::Changed { THEIRS } else { OLD }
    }

    /// The parts that this process made for `data.bin` and that are there.
    fn parts(&self) -> Vec<String> {
        names_in(self.dir()).into_iter().filter(|name| name.starts_with(".data.bin.cursio-part-") && !name.ends_with("-notes")).collect()
    }

    /// The folder holds the files that are not the fetch's, as they were, and `data.bin` with `at_the_place` if it holds anything, and nothing else.
    fn assert_alone_with(&self, at_the_place: Option<&[u8]>, what: &str) {
        assert_eq!(std::fs::read(&self.target).ok().as_deref(), at_the_place, "the file at the place ({what})");
        let mut every: Vec<String> = World::neighbours().into_iter().map(|(file, _)| file).collect();
        every.extend(at_the_place.map(|_| "data.bin".to_string()));
        every.sort();
        assert_eq!(names_in(self.dir()), every, "what is in the folder ({what})");
        for (file, held) in World::neighbours() {
            assert_eq!(std::fs::read_to_string(self.dir().join(&file)).unwrap(), held, "{file} was not touched ({what})");
        }
    }

    /// Writes files of the process, as the window does all the time, until the parts of `data.bin` are gone or a number of writes (a moment apart, for a program that is slow to
    /// let go) is over: what asks again for a part that could not be taken away is the next write of the process, of any file. Gives how many writes it took.
    fn write_until_the_parts_are_gone(&self) -> u32 {
        let other = self.noise.path().join("state.json");
        let mut writes = 0;
        for _ in 0..100 * crate::testkit::slack() {
            write(&other, b"{}", Mode::Usual).expect("an ordinary write");
            writes += 1;
            if self.parts().is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        writes
    }
}

/// A program that is looking at the part that the fetch is writing, as a virus scanner does: reading and writing are shared and taking away is not, so the part can be neither
/// renamed nor deleted until this is dropped.
fn hold_the_part(dir: &Path) -> File {
    kit::hold_a_piece(dir, |name| name.starts_with(".data.bin.cursio-part-") && !name.ends_with("-notes"))
}

/// A program that has the file open as a viewer does, for as long as it likes: the same sharing.
fn hold_the_file(path: &Path) -> File {
    use std::os::windows::fs::OpenOptionsExt as _;
    OpenOptions::new().read(true).share_mode(1 | 2).open(path).expect("the file is opened to be held")
}

/// Whether the file can be opened for reading and writing with nothing else allowed: no handle of any program is open on it.
fn is_held_by_nobody(path: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt as _;
    OpenOptions::new().read(true).write(true).share_mode(0).open(path).is_ok()
}

/// What a failure of this kind is told as: the person's cancel is a cancel, and each of the others says what happened, in words that name it.
fn assert_told_truthfully(how: Fails, done: &Result<(), Failure>) {
    let said = match (how, done) {
        (Fails::Cancelled, Err(Failure::Cancelled)) => return,
        (_, Err(Failure::Said(said))) if how != Fails::Cancelled => said,
        _ => panic!("{how:?}: a fetch that failed this way was told as {done:?}"),
    };
    let words = match how {
        Fails::Broke => "the connection broke",
        Fails::Said => "could not do it",
        Fails::Short => "were expected",
        Fails::Changed => "changed while you looked",
        Fails::Cancelled => unreachable!("a cancel is told as one"),
    };
    assert!(said.contains(words), "{how:?}: told as {said:?}, which does not say `{words}`");
}

#[test]
fn a_fetch_that_fails_with_no_program_holding_anything_leaves_the_file_and_the_folder_as_they_were() {
    for how in EVERY_FAILURE {
        let world = World::new("fetch-held-ordinary");
        let done = world.fails(how, &|| {});
        assert_told_truthfully(how, &done);
        world.assert_alone_with(Some(World::left_at_the_place(how)), &format!("{how:?}"));
    }
    // And a fetch that goes through puts the file in place and leaves no part beside it, over a file that is there and where none is.
    for old in [true, false] {
        let world = if old { World::new("fetch-held-whole") } else { World::empty("fetch-held-whole") };
        world.fetch(NEW, NEW.len(), &|| {}, Ends::Whole, &AtomicBool::new(false)).expect("a fetch that nothing holds");
        world.assert_alone_with(Some(NEW), &format!("it went through, old {old}"));
    }
}

#[test]
fn a_part_that_a_program_holds_when_the_fetch_fails_is_taken_away_once_the_program_lets_go() {
    for old in [true, false] {
        for how in EVERY_FAILURE {
            let what = format!("{how:?}, old {old}");
            let world = if old { World::new("fetch-held-part") } else { World::empty("fetch-held-part") };
            let held = RefCell::new(None);
            let done = world.fails(how, &|| *held.borrow_mut() = Some(hold_the_part(world.dir())));
            assert_told_truthfully(how, &done);
            // A Windows does not take away a file that a program holds, so the part is there for as long as the program has it. The file at the place is as it was.
            let parts = world.parts();
            assert_eq!(parts.len(), 1, "{what}: the part is held, so it is still there when the fetch has failed: {parts:?}");
            let at_the_place = if old || how == Fails::Changed { Some(World::left_at_the_place(how)) } else { None };
            assert_eq!(std::fs::read(&world.target).ok().as_deref(), at_the_place, "{what}: the file at the place");
            drop(held.borrow_mut().take());
            // The fetch has let go of its own file before it gave up: with the program gone, nothing has the part open, so it can be opened for nothing else.
            assert!(is_held_by_nobody(&world.dir().join(&parts[0])), "{what}: the fetch still has its file open");
            let writes = world.write_until_the_parts_are_gone();
            assert!(world.parts().is_empty(), "{what}: the part is still there {writes} writes after the program let go: {:?}", world.parts());
            world.assert_alone_with(at_the_place, &what);
        }
    }
}

#[test]
fn a_part_that_is_held_does_not_stop_the_same_file_from_being_fetched_again_and_is_not_taken_for_the_new_fetchs() {
    let world = World::new("fetch-held-again");
    let held = RefCell::new(None);
    let first = world.fetch(b"first try", 9, &|| *held.borrow_mut() = Some(hold_the_part(world.dir())), Ends::Broken, &AtomicBool::new(false));
    assert!(matches!(&first, Err(Failure::Said(said)) if said == "the connection broke"), "{first:?}");
    assert_eq!(world.parts().len(), 1, "the part of the first try is held");
    // The person tries again while the program still has the part: the fetch is not refused for a name that is taken.
    let second = world.fetch(NEW, NEW.len(), &|| {}, Ends::Whole, &AtomicBool::new(false));
    assert!(second.is_ok(), "the second fetch of the file was refused for the part that the first one left: {second:?}");
    assert_eq!(std::fs::read(&world.target).unwrap(), NEW);
    // The program lets go, and the part that the first try left goes; the file that the second put in place is not what goes with it.
    drop(held.borrow_mut().take());
    world.write_until_the_parts_are_gone();
    world.assert_alone_with(Some(NEW), "the second fetch went through, and the part of the first is gone");
}

#[test]
fn a_file_that_a_program_holds_is_not_replaced_and_the_fetch_says_so_and_leaves_no_part() {
    let world = World::new("fetch-held-target");
    // A viewer that has the file open and does not let it be taken away or replaced.
    let viewer = hold_the_file(&world.target);
    let began = std::time::Instant::now();
    let refused = world.fetch(NEW, NEW.len(), &|| {}, Ends::Whole, &AtomicBool::new(false));
    let waited = began.elapsed();
    match &refused {
        Err(Failure::Said(said)) => assert!(said.starts_with("cannot put ") && said.contains("in place: "), "told as what it is: {said}"),
        other => panic!("a file that a program holds was replaced, or was not told as refused: {other:?}"),
    }
    assert!(waited < crate::testkit::slack_for(Duration::from_secs(10)), "it does not wait for ever: {waited:?}");
    assert_eq!(std::fs::read(&world.target).unwrap(), OLD, "the file that the viewer has is whole, and is what it showed");
    drop(viewer);
    world.assert_alone_with(Some(OLD), "the viewer held the file at the place");
    // The viewer lets go and the person asks again: the file is put in place, and nothing of the first try is beside it.
    world.fetch(NEW, NEW.len(), &|| {}, Ends::Whole, &AtomicBool::new(false)).expect("a file that no program holds is replaced");
    world.assert_alone_with(Some(NEW), "the second try went through");
}

#[test]
fn a_part_and_a_file_that_a_program_holds_together_are_both_told_and_both_left_whole() {
    let world = World::new("fetch-held-both");
    let viewer = hold_the_file(&world.target);
    let held = RefCell::new(None);
    // The scanner has the new file as well, so the rename is refused for that as for the viewer, and the part cannot be taken away when the fetch gives up.
    let refused = world.fetch(NEW, NEW.len(), &|| *held.borrow_mut() = Some(hold_the_part(world.dir())), Ends::Whole, &AtomicBool::new(false));
    assert!(matches!(&refused, Err(Failure::Said(said)) if said.starts_with("cannot put ")), "{refused:?}");
    assert_eq!(world.parts().len(), 1, "the part is held");
    assert_eq!(std::fs::read(&world.target).unwrap(), OLD);
    drop(held.borrow_mut().take());
    drop(viewer);
    world.write_until_the_parts_are_gone();
    world.assert_alone_with(Some(OLD), "both programs let go, and nothing was put in place");
}

#[test]
fn a_cancel_that_comes_before_the_file_is_put_in_place_puts_nothing_there_whoever_holds_the_part() {
    for held_by_a_program in [false, true] {
        let world = World::new("fetch-held-cancel");
        let held = RefCell::new(None);
        let ended = world.fails(Fails::Cancelled, &|| {
            if held_by_a_program {
                *held.borrow_mut() = Some(hold_the_part(world.dir()));
            }
        });
        assert_eq!(ended, Err(Failure::Cancelled), "held {held_by_a_program}: the person's cancel is what is told, and not a file that was put in place");
        assert_eq!(std::fs::read(&world.target).unwrap(), OLD, "held {held_by_a_program}");
        assert_eq!(world.parts().len(), usize::from(held_by_a_program), "held {held_by_a_program}: the part is there only while a program holds it");
        drop(held.borrow_mut().take());
        world.write_until_the_parts_are_gone();
        world.assert_alone_with(Some(OLD), "the cancel came before the file was put in place");
    }
}

#[test]
fn what_is_taken_away_later_is_the_part_of_the_fetch_that_failed_and_nothing_else_of_the_folder() {
    let world = World::new("fetch-held-neighbours");
    let held = RefCell::new(None);
    // Fetches of the file fail one after another while a program holds the part of each, and the writes that ask again for the parts come between them.
    for round in 0..3 {
        let done = world.fetch(b"half a file", 11, &|| *held.borrow_mut() = Some(hold_the_part(world.dir())), Ends::Broken, &AtomicBool::new(false));
        assert!(matches!(&done, Err(Failure::Said(said)) if said == "the connection broke"), "round {round}: {done:?}");
        // The program lets go of this part, and takes the part of the next fetch in the next round.
        drop(held.borrow_mut().take());
        world.write_until_the_parts_are_gone();
        world.assert_alone_with(Some(OLD), &format!("round {round}"));
    }
}

#[test]
fn the_part_that_a_fetch_left_when_its_process_was_cut_off_is_taken_away_by_the_next_fetch_of_the_file() {
    // The number of a process that does not run: the numbers of the processes of Windows are multiples of four, so no process has this one.
    let gone = 2_000_000_001_u32;
    let world = World::new("fetch-held-dead");
    let (plain, numbered, other_file) = (format!(".data.bin.cursio-part-{gone}"), format!(".data.bin.cursio-part-{gone}-3"), format!(".other.bin.cursio-part-{gone}-3"));
    for left in [&plain, &numbered, &other_file] {
        std::fs::write(world.dir().join(left), b"half").unwrap();
    }
    world.fetch(NEW, NEW.len(), &|| {}, Ends::Whole, &AtomicBool::new(false)).expect("a fetch that nothing holds");
    let mut every: Vec<String> = World::neighbours().into_iter().map(|(file, _)| file).collect();
    every.extend(["data.bin".to_string(), other_file]);
    every.sort();
    assert_eq!(names_in(world.dir()), every, "the parts of the file that a process left are taken away, in both ways that a part is named, and the part of another file is not this fetch's to take");
    assert_eq!(std::fs::read(&world.target).unwrap(), NEW);
}

#[test]
fn the_parts_that_a_process_left_under_another_case_of_the_files_name_are_taken_away_by_the_next_fetch_and_no_other_is() {
    // The disk reads `data.bin` and `DATA.BIN` as one file, so what a try left under one name is the part of the file for a try that names it under the other (a far name that is typed in another case,
    // a far disk that does not tell the two apart). Each name has a number of its own: two that differ by the case of a letter alone are one file here.
    let (gone, gone_too) = (2_000_000_001_u32, 2_000_000_005_u32);
    let world = World::new("fetch-held-case");
    let taken = [format!(".DATA.BIN.cursio-part-{gone}-4"), format!(".Data.Bin.cursio-part-{gone}"), format!(".dAtA.bIn.cursio-part-{gone_too}-5")];
    let stay = [
        // The parts of other files, in any case, and of names that only end or begin as this one does.
        format!(".OTHER.BIN.cursio-part-{gone}-4"),
        format!(".data.bin2.cursio-part-{gone}-3"),
        format!(".xdata.bin.cursio-part-{gone}-3"),
        // The part of a process that runs, and what is no part: a word where the number goes, a word after it, no dot before the name, nothing after the start.
        format!(".DATA.BIN.cursio-part-{}-900000", std::process::id()),
        format!(".DATA.BIN.cursio-part-{gone}-x"),
        format!(".DATA.BIN.cursio-part-{gone}-3.txt"),
        format!("DATA.BIN.cursio-part-{gone}-3"),
        ".DATA.BIN.cursio-part-".to_string(),
    ];
    for name in taken.iter().chain(&stay) {
        std::fs::write(world.dir().join(name), b"half").unwrap();
    }
    world.fetch(NEW, NEW.len(), &|| {}, Ends::Whole, &AtomicBool::new(false)).expect("a fetch that nothing holds");
    let mut every: Vec<String> = World::neighbours().into_iter().map(|(file, _)| file).collect();
    every.push("data.bin".to_string());
    every.extend(stay);
    every.sort();
    assert_eq!(names_in(world.dir()), every, "the parts of the file are taken away in any case of its name, and nothing else of the folder is");
    assert_eq!(std::fs::read(&world.target).unwrap(), NEW);
}

#[test]
fn the_parts_of_a_name_in_another_alphabet_are_taken_away_in_any_case_of_its_letters_and_those_of_another_letter_are_not() {
    let gone = 2_000_000_001_u32;
    // A name in Cyrillic letters ("Otchyot" with a yo, then `.bin`) as it is written with a capital and small letters, in capitals, and in small letters; the one with a ye where the first has a yo is another file.
    let (title, capitals, small, other) = ("\u{41e}\u{442}\u{447}\u{451}\u{442}.bin", "\u{41e}\u{422}\u{427}\u{401}\u{422}.BIN", "\u{43e}\u{442}\u{447}\u{451}\u{442}.bin", "\u{41e}\u{442}\u{447}\u{435}\u{442}.bin");
    let mut world = World::empty("fetch-held-case-alphabet");
    world.target = world.dir().join(title);
    let (title_part, capitals_part, small_part, other_part) =
        (format!(".{title}.cursio-part-{gone}-3"), format!(".{capitals}.cursio-part-{gone}-4"), format!(".{small}.cursio-part-{gone}-5"), format!(".{other}.cursio-part-{gone}-3"));
    for name in [&title_part, &capitals_part, &small_part, &other_part] {
        std::fs::write(world.dir().join(name), b"half").unwrap();
    }
    world.fetch(NEW, NEW.len(), &|| {}, Ends::Whole, &AtomicBool::new(false)).expect("a fetch that nothing holds");
    let mut every: Vec<String> = World::neighbours().into_iter().map(|(file, _)| file).collect();
    every.extend([title.to_string(), other_part]);
    every.sort();
    assert_eq!(names_in(world.dir()), every, "the parts of the file are taken away in each of its cases, and the part of the file that has another letter is not this fetch's to take");
    assert_eq!(std::fs::read(&world.target).unwrap(), NEW);
}

#[test]
fn a_retry_that_names_the_far_file_in_another_case_asks_about_the_file_that_is_there_and_takes_away_what_the_try_before_left() {
    let gone = 2_000_000_001_u32;
    let world = World::new("fetch-held-far-case");
    // The first try named the far file `data.bin` and left its part when its process was cut off; the retry names the same far file as `DATA.BIN`.
    let left = world.dir().join(format!(".data.bin.cursio-part-{gone}-3"));
    std::fs::write(&left, b"half").unwrap();
    let typed = "/home/me/DATA.BIN";
    let mut plan = prepare_fetch(&Has(typed), "me@devbox", typed, world.dir()).expect("a plan for the retry");
    // The file that is there, under whatever case, is the one that was looked at, and the yes is asked for it.
    assert_eq!(plan.confirm, [Confirm::Overwrite(plan.to.clone())]);
    assert_eq!(plan.seen, Some(Seen::at(&world.target)));
    plan.size = NEW.len() as u64;
    fetch(&Far { body: NEW, between: &|| {}, ends: Ends::Whole }, "me@devbox", &plan, &AtomicBool::new(false), &mut |_| {}).expect("a retry that nothing holds");
    assert_eq!(std::fs::read(&world.target).unwrap(), NEW);
    assert!(!left.exists(), "the part that the first try left is taken away");
    // One file is in the folder under the name, in the case that the fetch gave it, and nothing of the fetch beside it.
    let mut every: Vec<String> = World::neighbours().into_iter().map(|(file, _)| file.to_lowercase()).collect();
    every.push("data.bin".to_string());
    every.sort();
    let mut now: Vec<String> = names_in(world.dir()).into_iter().map(|name| name.to_lowercase()).collect();
    now.sort();
    assert_eq!(now, every, "what is in the folder: {:?}", names_in(world.dir()));
}

#[test]
fn a_far_name_that_windows_keeps_for_a_device_is_refused_on_every_try_before_anything_is_written_and_the_same_file_under_a_name_is_fetched_next() {
    let (gone, gone_too) = (2_000_000_001_u32, 2_000_000_005_u32);
    let world = World::empty("fetch-held-device");
    // The long spelling of the folder, in which no name is read as a device: this test reaches none, whatever a try comes to.
    let into = std::fs::canonicalize(world.dir()).unwrap();
    // What earlier tries left, each of a process that does not run: the part of the file that is refused, and the part of the file that is fetched next.
    let (refused_part, wanted_part) = (format!(".nul.txt.cursio-part-{gone}-3"), format!(".report.txt.cursio-part-{gone_too}-4"));
    for left in [&refused_part, &wanted_part] {
        std::fs::write(world.dir().join(left), b"half").unwrap();
    }
    let before = names_in(world.dir());
    // Each try is turned away at the plan, the same way, and the folder is as it was: nothing is made, and no part of an earlier try is taken away either.
    for _ in 0..3 {
        let planned = prepare_fetch(&Has("/home/me/nul.txt"), "me@devbox", "/home/me/nul.txt", &into);
        assert!(planned.is_err(), "a plan was made for a name that Windows keeps for a device: {planned:?}");
        assert_eq!(names_in(world.dir()), before, "the folder is as it was");
    }
    // The same bytes under a name that is one: planned, fetched, and the part that an earlier try of it left is taken away. The part of the refused name is nobody's to take.
    let typed = "/home/me/report.txt";
    let mut plan = prepare_fetch(&Has(typed), "me@devbox", typed, &into).expect("a plan for a name that is one");
    plan.size = NEW.len() as u64;
    fetch(&Far { body: NEW, between: &|| {}, ends: Ends::Whole }, "me@devbox", &plan, &AtomicBool::new(false), &mut |_| {}).expect("a fetch that nothing holds");
    assert_eq!(std::fs::read(world.dir().join("report.txt")).unwrap(), NEW);
    let mut every: Vec<String> = World::neighbours().into_iter().map(|(file, _)| file).collect();
    every.extend(["report.txt".to_string(), refused_part]);
    every.sort();
    assert_eq!(names_in(world.dir()), every, "the file is under its name, the part of its earlier try is gone, and the part of the refused name stays where it was");
}

#[test]
fn a_fetch_whose_place_has_a_name_that_windows_keeps_for_a_device_is_turned_away_before_the_folder_is_touched() {
    let gone = 2_000_000_001_u32;
    for name in ["nul", "Con.txt", "COM3.log", "aux.tar.gz"] {
        let mut world = World::empty("fetch-held-device-place");
        // The long spelling of the folder, in which no name is read as a device.
        world.target = std::fs::canonicalize(world.dir()).unwrap().join(name);
        // The part that an earlier try of this file left: a fetch that is turned away takes nothing away, and one that goes on takes this away.
        std::fs::write(world.dir().join(format!(".{name}.cursio-part-{gone}-3")), b"half").unwrap();
        let before = names_in(world.dir());
        let done = world.fetch(NEW, NEW.len(), &|| {}, Ends::Whole, &AtomicBool::new(false));
        assert!(matches!(done, Err(Failure::Said(_))), "{name}: a place that no file can be put at is turned away in words, and it came to {done:?}");
        assert_eq!(names_in(world.dir()), before, "{name}: nothing was made, and the part of the earlier try was not taken away");
    }
}

/// The variable that says that a process of the test below is the one that does the work.
const CHILD: &str = "CURSIO_TRANSFER_HELD_PART_CHILD";

/// How many rounds the work makes: a handle left for each of them is far more than the few that a process keeps for itself.
const ROUNDS: usize = 60;

/// How many more than before the counts may be once the work is over, which is what the system and the allocator keep for themselves. A fetch that kept its file open, or a part
/// that was kept for a hold and never let go of, is `ROUNDS` handles more, far over this.
const ROOM: usize = 12;

/// The work of the test below, in a process of its own: it says `COUNTS handles before after parts N` for the rounds that it made.
fn the_work() {
    let world = World::new("fetch-held-handles");
    // A round is a fetch that fails under a program that holds its part, the program letting go, and a fetch that fails with nothing held. It says whether the folder is clean after it.
    let round = || {
        let held = RefCell::new(None);
        let _ = world.fetch(b"half a file", 11, &|| *held.borrow_mut() = Some(hold_the_part(world.dir())), Ends::Broken, &AtomicBool::new(false));
        drop(held.borrow_mut().take());
        world.write_until_the_parts_are_gone();
        let _ = world.fetch(b"a file that is on its way", 25, &|| {}, Ends::Code(1), &AtomicBool::new(false));
        world.parts().is_empty()
    };
    // One round first, so that what a process keeps for good (the first of everything) is counted before and not after. The rounds stop at the first that leaves a part: the counts say it.
    round();
    let (before, _) = counts();
    for _ in 0..ROUNDS {
        if !round() {
            break;
        }
    }
    let mut after = counts().0;
    for _ in 0..50 * crate::testkit::slack() {
        if after <= before + ROOM {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
        after = counts().0;
    }
    println!("COUNTS handles {before} {after} parts {}", world.parts().len());
}

#[test]
fn fetches_that_fail_over_and_over_under_a_holding_program_leave_no_handle_and_no_part() {
    if std::env::var_os(CHILD).is_some() {
        return the_work();
    }
    let module = module_path!().split_once("::").map_or(module_path!(), |(_, rest)| rest);
    let program = std::env::current_exe().expect("the test program's own path");
    let output = Command::new(program)
        .env(CHILD, "1")
        .args(["--exact", &format!("{module}::fetches_that_fail_over_and_over_under_a_holding_program_leave_no_handle_and_no_part"), "--nocapture", "--test-threads=1"])
        .output()
        .expect("the test program runs itself");
    let said = String::from_utf8_lossy(&output.stdout).to_string();
    assert!(output.status.success(), "the child failed:\n{said}\n{}", String::from_utf8_lossy(&output.stderr));
    let line = said.lines().find_map(|line| line.find("COUNTS ").map(|at| &line[at..])).unwrap_or_else(|| panic!("no counts in:\n{said}"));
    println!("{line}");
    let numbers: Vec<usize> = line.split_whitespace().filter_map(|word| word.parse().ok()).collect();
    let [before, after, parts] = numbers[..] else { panic!("{line}") };
    assert!(after <= before + ROOM, "{line}: handles were left by {ROUNDS} rounds of fetches that failed");
    assert_eq!(parts, 0, "{line}: parts were left beside the file by {ROUNDS} rounds of fetches that failed");
}

/// The variable that says that a process of the test below is the one that has a number which an earlier process left parts under.
const NUMBER: &str = "CURSIO_TRANSFER_HELD_PART_NUMBER";

/// The work of the test below, in a process of its own, so that the first part it makes is the first of its number: it leaves in the folder of a fetch the parts that an earlier process with its
/// number would have left (under the first numbers that a part has), fetches the file once, and says how that went.
fn the_work_under_a_number_that_an_earlier_process_had() {
    let world = World::new("fetch-held-number");
    let number = std::process::id();
    for part in 0..2 {
        std::fs::write(world.dir().join(format!(".data.bin.cursio-part-{number}-{part}")), b"half of a file").unwrap();
    }
    let done = world.fetch(NEW, NEW.len(), &|| {}, Ends::Whole, &AtomicBool::new(false));
    let put = std::fs::read(&world.target).ok().as_deref() == Some(NEW);
    println!("FETCH {done:?} put {put}");
}

#[test]
fn a_part_that_an_earlier_process_left_under_the_number_of_this_one_does_not_refuse_its_first_fetch() {
    // Windows gives the number of a process that has ended to the next one that starts, so a process can have the number of one that was cut off in the middle of a fetch: what that one left is
    // not taken away (the parts of a process that runs are its own), and its names are the first that this one makes.
    if std::env::var_os(NUMBER).is_some() {
        return the_work_under_a_number_that_an_earlier_process_had();
    }
    let module = module_path!().split_once("::").map_or(module_path!(), |(_, rest)| rest);
    let program = std::env::current_exe().expect("the test program's own path");
    let output = Command::new(program)
        .env(NUMBER, "1")
        .args([
            "--exact",
            &format!("{module}::a_part_that_an_earlier_process_left_under_the_number_of_this_one_does_not_refuse_its_first_fetch"),
            "--nocapture",
            "--test-threads=1",
        ])
        .output()
        .expect("the test program runs itself");
    let said = String::from_utf8_lossy(&output.stdout).to_string();
    assert!(output.status.success(), "the child failed:\n{said}\n{}", String::from_utf8_lossy(&output.stderr));
    let line = said.lines().find_map(|line| line.find("FETCH ").map(|at| &line[at..])).unwrap_or_else(|| panic!("no word of the fetch in:\n{said}"));
    assert_eq!(line, "FETCH Ok(()) put true", "the first fetch of a process whose number an earlier one left parts under");
}

#[test]
fn a_name_that_a_disk_takes_is_fetched_though_the_part_that_goes_with_it_has_a_longer_one() {
    // The longest name is 255 bytes, and the part of a fetch carries the file's name with some more after it: a file of more than 233 letters was refused for `the name is not allowed`.
    let gone = 2_000_000_001_u32;
    let names = [
        format!("{}.bin", "a".repeat(203)),
        format!("{}.bin", "a".repeat(204)),
        format!("{}.bin", "a".repeat(236)),
        format!("{}.bin", "a".repeat(251)),
        "\u{6570}".repeat(85),
    ];
    for name in names {
        let mut world = World::empty("fetch-held-long");
        world.target = world.dir().join(&name);
        // What a process that was cut off left of a fetch of this file: the part that has the head of the name that a part has room for. The next fetch takes it away like any other.
        let left = world.dir().join(format!(".{}.cursio-part-{gone}-3", crate::atomic_file::piece_stem(&name, PART_ROOM)));
        std::fs::write(&left, b"half").unwrap();
        let done = world.fetch(NEW, NEW.len(), &|| {}, Ends::Whole, &AtomicBool::new(false));
        assert_eq!(done, Ok(()), "a name of {} bytes", name.len());
        assert_eq!(std::fs::read(&world.target).unwrap(), NEW, "a name of {} bytes", name.len());
        let mut every: Vec<String> = World::neighbours().into_iter().map(|(file, _)| file).collect();
        every.push(name.clone());
        every.sort();
        assert_eq!(names_in(world.dir()), every, "a name of {} bytes: the file under its name, and of the fetch nothing beside it", name.len());
    }
}

/// A far end that says there is a file at the place it is asked about, and does nothing else.
struct Has(&'static str);

impl Ssh for Has {
    fn run(&self, _: &str) -> Result<Executed, String> {
        Ok(Executed { code: 0, stdout: format!("file 12\nparent folder\npath {}\n{FAR_FACTS}", self.0), stderr: String::new() })
    }

    fn put(&self, _: &str, _: &mut dyn Read) -> Result<Executed, String> {
        Err("nothing is sent".into())
    }

    fn get(&self, _: &str, _: &mut dyn Write) -> Result<Executed, String> {
        Err("nothing is fetched".into())
    }
}

#[test]
fn a_far_name_that_windows_reads_as_another_name_is_refused_before_anything_is_fetched() {
    // Windows takes the dots and the spaces off the end of a name: a file called `report.` there was put in place as `report` here, and said to be where `report.` is.
    let world = World::empty("fetch-held-names");
    for (path, can_be_planned) in [("/home/me/report.", false), ("/home/me/x.y.", false), ("/home/me/.env", true), ("/home/me/report.txt", true)] {
        let planned = prepare_fetch(&Has(path), "me@devbox", path, world.dir());
        match (can_be_planned, planned) {
            (true, Ok(plan)) => assert_eq!(Path::new(&plan.to), world.dir().join(path.rsplit('/').next().unwrap()), "{path}"),
            (false, Err(said)) => assert!(said.contains("has a name that cannot be a file here"), "{path}: {said}"),
            (_, planned) => panic!("{path}: a plan that {} be made, and what was made: {planned:?}", if can_be_planned { "can" } else { "cannot" }),
        }
    }
    let mut every: Vec<String> = World::neighbours().into_iter().map(|(file, _)| file).collect();
    every.sort();
    assert_eq!(names_in(world.dir()), every, "nothing was made in the folder");
}

/// A far end that counts what it is asked: it says that a file is at the place it is asked about, and nothing can be sent to it or fetched from it.
struct Counting {
    path: &'static str,
    runs: std::sync::atomic::AtomicUsize,
    moves: std::sync::atomic::AtomicUsize,
}

impl Counting {
    fn new(path: &'static str) -> Counting {
        Counting { path, runs: 0.into(), moves: 0.into() }
    }

    /// How many times it was asked what is at a place, and how many times to send a file or to take one.
    fn asked(&self) -> (usize, usize) {
        (self.runs.load(Ordering::SeqCst), self.moves.load(Ordering::SeqCst))
    }
}

impl Ssh for Counting {
    fn run(&self, _: &str) -> Result<Executed, String> {
        self.runs.fetch_add(1, Ordering::SeqCst);
        Ok(Executed { code: 0, stdout: format!("file 12\nparent folder\npath {}\n{FAR_FACTS}", self.path), stderr: String::new() })
    }

    fn put(&self, _: &str, _: &mut dyn Read) -> Result<Executed, String> {
        self.moves.fetch_add(1, Ordering::SeqCst);
        Err("nothing is sent".into())
    }

    fn get(&self, _: &str, _: &mut dyn Write) -> Result<Executed, String> {
        self.moves.fetch_add(1, Ordering::SeqCst);
        Err("nothing is fetched".into())
    }
}

#[test]
fn a_far_name_of_the_console_or_a_superscript_port_is_turned_away_at_the_plan_and_at_the_place_with_its_reason_on_every_try_and_the_far_end_is_never_asked_to_send_it() {
    let gone = 2_000_000_001_u32;
    let world = World::empty("fetch-held-console");
    // The long spelling of the folder, in which no name is read as a device: this test reaches none, whatever a try comes to.
    let into = std::fs::canonicalize(world.dir()).unwrap();
    for (path, device) in [("/home/me/CONOUT$", "CONOUT$"), ("/home/me/conin$.txt", "CONIN$"), ("/home/me/COM\u{b9}", "COM\u{b9}"), ("/home/me/lpt\u{b3}.log", "LPT\u{b3}"), ("/home/me/nul .txt", "NUL")] {
        let name = path.rsplit('/').next().unwrap();
        // What an earlier try of this file left, from a process that does not run: it is nobody's to take away, and is there after every try.
        let left = world.dir().join(format!(".{name}.cursio-part-{gone}-3"));
        std::fs::write(&left, b"half").unwrap();
        let before = names_in(world.dir());
        let far = Counting::new(path);
        let reason = format!("{device} is a name that Windows keeps for a device");
        for attempt in 1..=3 {
            // The plan is turned away, in the words that say why.
            let said = prepare_fetch(&far, "me@devbox", path, &into).expect_err(&format!("{path}, try {attempt}: a plan was made for a name that Windows keeps for a device"));
            assert!(said.starts_with(&format!("{path} has a name that cannot be a file here.")) && said.contains(&reason), "{path}, try {attempt}: {said}");
            // And so is a plan that was made some other way, at the place: before a part is made, or one that an earlier try left is taken away.
            let plan = Plan {
                direction: Direction::Fetch,
                from: path.to_string(),
                to: into.join(name).to_string_lossy().into_owned(),
                size: 12,
                confirm: Vec::new(),
                seen: Some(Seen::Nothing),
                guard: Guard { who: "devbox|501|/home/me".into(), sum: Sum::Sha256sum, place: Place::Nothing, real: None },
                target: String::new(),
            };
            match fetch(&far, "me@devbox", &plan, &AtomicBool::new(false), &mut |_| {}) {
                Err(Failure::Said(said)) => assert!(said.contains(&reason), "{path}, try {attempt}: {said}"),
                other => panic!("{path}, try {attempt}: a place that no file can be put at was not turned away in words: {other:?}"),
            }
            assert_eq!(names_in(world.dir()), before, "{path}, try {attempt}: nothing was made or renamed, and the part of the earlier try was not taken away");
        }
        assert_eq!(far.asked(), (3, 0), "{path}: the far end was asked what is at the place once for each plan, and never to send the file");
        std::fs::remove_file(left).unwrap();
    }
    // The same far end with a name that only looks like the console's: planned, fetched under that name, and no other name of the file is in the folder.
    let typed = "/home/me/CONIN";
    let mut plan = prepare_fetch(&Has(typed), "me@devbox", typed, &into).expect("a plan for a name that is one");
    plan.size = NEW.len() as u64;
    fetch(&Far { body: NEW, between: &|| {}, ends: Ends::Whole }, "me@devbox", &plan, &AtomicBool::new(false), &mut |_| {}).expect("a fetch that nothing holds");
    assert_eq!(std::fs::read(into.join("CONIN")).unwrap(), NEW);
    let mut every: Vec<String> = World::neighbours().into_iter().map(|(file, _)| file).collect();
    every.push("CONIN".to_string());
    every.sort();
    assert_eq!(names_in(world.dir()), every, "the file is under its own name and nothing of the turned away names is beside it");
}
