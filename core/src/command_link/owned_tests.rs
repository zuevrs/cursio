//! Tests only: whose the links are that the Remove of Settings takes away (`owned::remove_own`, which `World::remove` is), on a disk of a few entries in memory (`world::MemoryDisk`): nothing real is behind it, so no test takes
//! away a link of anyone's. A link goes if it goes to this install (to its program, or to a Cursio app that is not there any more); a link that another install keeps its command in, one that cannot be read, and one that this
//! copy cannot tell the owner of, are left, and the words of the refusal say which and why. What stands at the name is read at each press, so a second press after a failure takes only what is still this install's.
//! The state says which of its links is another install's (`State::Stale`'s `another`), as the Remove does, and an Install or a Repair that a row offers is not made over a link that is not the one the row showed (`install_shown`).

use super::owned::{Owner, owner_of, remove_own};
use super::world::{MemoryDisk, World};
use super::{Disk, Done, Entry, Gathered, Know, LINK_FILE, State, install_shown, state};
use std::cell::RefCell;
use std::path::{Path, PathBuf};

const HOME: &str = "/Users/demo";
const LOCAL: &str = "/Users/demo/.local/bin";
const BIN: &str = "/Users/demo/bin";
/// The program of this install, of another install that is there, and of an install that is not there any more. The folder is the test's own, where no real app stands, so no answer of these tests depends on the
/// computer that runs them: whether a link goes to a program that is there is what each `Entry` says.
const THIS: &str = "/fixture/Applications/Cursio.app/Contents/MacOS/cursio";
const BETA: &str = "/fixture/Applications/Cursio Beta.app/Contents/MacOS/cursio";
const OLD: &str = "/fixture/Applications/Cursio Old.app/Contents/MacOS/cursio";

fn link_to(program: &str, works: bool) -> Entry {
    Entry::Link { to: PathBuf::from(program), works }
}

/// A disk with the folder `LOCAL` open to Cursio and `entry` at the name of the command in it.
fn disk_with(entry: Entry) -> MemoryDisk {
    MemoryDisk::default().folder(LOCAL, false).entry_in(LOCAL, entry)
}

/// The folders that the shell searches: `LOCAL`.
fn on_path() -> Vec<PathBuf> {
    vec![PathBuf::from(LOCAL)]
}

fn know<'a>(binary: Option<&'a Path>, path: &'a [PathBuf]) -> Know<'a> {
    Know { binary, path: Some(path), home: Path::new(HOME) }
}

/// A disk that refuses to take away the link in the folders that it is told to, as a folder that is not the person's to write in does, until it is told otherwise.
struct Refusing<'a> {
    under: &'a MemoryDisk,
    folders: RefCell<Vec<PathBuf>>,
}

impl Disk for Refusing<'_> {
    fn entry(&self, dir: &Path) -> Entry {
        self.under.entry(dir)
    }

    fn writable(&self, dir: &Path) -> bool {
        self.under.writable(dir)
    }

    fn link(&self, to: &Path, at: &Path) -> std::io::Result<()> {
        self.under.link(to, at)
    }

    fn unlink(&self, at: &Path) -> std::io::Result<()> {
        let held = at.parent().is_some_and(|dir| self.folders.borrow().iter().any(|folder| folder.as_path() == dir));
        if held {
            return Err(std::io::ErrorKind::PermissionDenied.into());
        }
        self.under.unlink(at)
    }

    fn make_dir(&self, dir: &Path) -> std::io::Result<()> {
        self.under.make_dir(dir)
    }

    fn mine(&self, dir: &Path) -> bool {
        self.under.mine(dir)
    }
}

#[test]
fn the_link_of_this_install_goes_and_so_does_one_that_goes_to_an_app_that_is_gone() {
    let path = on_path();
    for (to, works) in [(THIS, true), (OLD, false)] {
        let disk = disk_with(link_to(to, works));
        let gone = remove_own(&know(Some(Path::new(THIS)), &path), &disk).expect("a link of this install goes");
        assert_eq!(gone, [Path::new(LOCAL).join(LINK_FILE)], "{to}");
        assert_eq!(disk.entry(Path::new(LOCAL)), Entry::Nothing, "{to}");
    }
}

#[test]
fn a_link_that_another_install_keeps_its_command_in_is_left_and_the_words_of_the_refusal_say_so() {
    let path = on_path();
    let disk = disk_with(link_to(BETA, true));
    let refused = remove_own(&know(Some(Path::new(THIS)), &path), &disk).expect_err("the link is another install's");
    assert_eq!(refused.taken, 0, "nothing was taken away, so no mark of a removal is kept");
    assert!(refused.words.contains("another install of Cursio") && refused.words.contains("Cursio Beta.app"), "{}", refused.words);
    assert!(refused.words.ends_with("If you want it gone, delete it yourself."), "{}", refused.words);
    assert_eq!(disk.entry(Path::new(LOCAL)), link_to(BETA, true), "what another install made is as it was");
}

#[test]
fn the_press_looks_at_the_name_again_so_a_link_that_another_install_put_there_since_the_preview_is_left() {
    let path = on_path();
    let own = Path::new(THIS);
    let disk = disk_with(link_to(THIS, true));
    // What a window showed before the press: the link is this install's, and would go.
    assert_eq!(owner_of(Path::new(LOCAL), Path::new(THIS), true, Some(own)), Owner::This);
    // Another install is set up while the window is up, and makes its own link over the name.
    disk.link(Path::new(BETA), &Path::new(LOCAL).join(LINK_FILE)).unwrap();
    let refused = remove_own(&know(Some(own), &path), &disk).expect_err("what stands there now is another install's");
    assert_eq!(refused.taken, 0);
    assert_eq!(disk.entry(Path::new(LOCAL)), link_to(BETA, true));
}

#[test]
fn a_copy_that_cannot_tell_its_own_program_leaves_a_link_to_an_app_that_is_there_and_takes_one_that_goes_nowhere() {
    let path = on_path();
    let live = disk_with(link_to(BETA, true));
    let refused = remove_own(&know(None, &path), &live).expect_err("a link that may be another install's is left");
    assert_eq!(refused.taken, 0);
    assert!(refused.words.contains("cannot tell whether the link is its own"), "{}", refused.words);
    assert_eq!(live.entry(Path::new(LOCAL)), link_to(BETA, true));
    let dead = disk_with(link_to(OLD, false));
    let gone = remove_own(&know(None, &path), &dead).expect("a link that goes nowhere is taken");
    assert_eq!(gone, [Path::new(LOCAL).join(LINK_FILE)]);
    assert_eq!(dead.entry(Path::new(LOCAL)), Entry::Nothing);
}

#[test]
fn a_link_that_cannot_be_read_is_left_and_the_words_say_it_could_not_be_read() {
    let path = on_path();
    let unreadable = Entry::Link { to: PathBuf::new(), works: false };
    let disk = disk_with(unreadable.clone());
    let refused = remove_own(&know(Some(Path::new(THIS)), &path), &disk).expect_err("a link that cannot be read is left");
    assert_eq!(refused.taken, 0);
    assert!(refused.words.contains("cannot be read"), "{}", refused.words);
    assert_eq!(disk.entry(Path::new(LOCAL)), unreadable);
}

#[test]
fn what_is_no_link_of_cursios_is_left_with_no_word_of_a_link_that_was_left() {
    let path = on_path();
    for entry in [Entry::Other, link_to("/opt/homebrew/Cellar/cursio/1.0/bin/cursio", true), Entry::Nothing] {
        let disk = disk_with(entry.clone());
        assert_eq!(remove_own(&know(Some(Path::new(THIS)), &path), &disk), Ok(Vec::new()), "{entry:?}");
        assert_eq!(disk.entry(Path::new(LOCAL)), entry);
    }
}

#[test]
fn a_second_press_takes_only_the_link_that_failed() {
    let own = Path::new(THIS);
    let path = [PathBuf::from(LOCAL), PathBuf::from(BIN)];
    let under = MemoryDisk::default().folder(LOCAL, false).folder(BIN, false).entry_in(LOCAL, link_to(THIS, true)).entry_in(BIN, link_to(THIS, true));
    let disk = Refusing { under: &under, folders: RefCell::new(vec![PathBuf::from(BIN)]) };
    // The first press: the link in `~/bin` is not the person's to take away, and the one before it went.
    let refused = remove_own(&know(Some(own), &path), &disk).expect_err("one link could not be taken away");
    assert_eq!(refused.taken, 1, "{}", refused.words);
    assert_eq!(under.entry(Path::new(LOCAL)), Entry::Nothing, "the link that could go went");
    assert_eq!(under.entry(Path::new(BIN)), link_to(THIS, true), "the link that failed is where it was");
    // The folder is mended: the second press takes the link that failed, and has nothing else to take.
    disk.folders.borrow_mut().clear();
    let done = remove_own(&know(Some(own), &path), &disk).expect("the link that failed goes now");
    assert_eq!(done, [Path::new(BIN).join(LINK_FILE)]);
    assert_eq!(under.entry(Path::new(BIN)), Entry::Nothing);
}

#[test]
fn a_second_press_leaves_what_another_install_put_where_the_link_that_failed_stood() {
    let own = Path::new(THIS);
    let path = [PathBuf::from(LOCAL), PathBuf::from(BIN)];
    let under = MemoryDisk::default().folder(LOCAL, false).folder(BIN, false).entry_in(LOCAL, link_to(THIS, true)).entry_in(BIN, link_to(THIS, true));
    let disk = Refusing { under: &under, folders: RefCell::new(vec![PathBuf::from(BIN)]) };
    let refused = remove_own(&know(Some(own), &path), &disk).expect_err("one link could not be taken away");
    assert_eq!(refused.taken, 1, "{}", refused.words);
    // Before the second press another install is set up and makes its own link where the one that failed stood.
    under.link(Path::new(BETA), &Path::new(BIN).join(LINK_FILE)).unwrap();
    disk.folders.borrow_mut().clear();
    let again = remove_own(&know(Some(own), &path), &disk).expect_err("what stands there now is another install's");
    assert_eq!(again.taken, 0, "{}", again.words);
    assert!(again.words.contains("another install of Cursio"), "{}", again.words);
    assert_eq!(under.entry(Path::new(BIN)), link_to(BETA, true), "what the other install made is as it was");
}

#[test]
fn a_removal_that_took_one_link_and_left_another_says_both_and_counts_the_one_it_took() {
    let own = Path::new(THIS);
    let path = [PathBuf::from(LOCAL), PathBuf::from(BIN)];
    let under = MemoryDisk::default().folder(LOCAL, false).folder(BIN, false).entry_in(LOCAL, link_to(THIS, true)).entry_in(BIN, link_to(BETA, true));
    let refused = remove_own(&know(Some(own), &path), &under).expect_err("one link was left");
    assert_eq!(refused.taken, 1, "a removal that took one is a removal that was asked for: {}", refused.words);
    assert!(refused.words.contains("another install of Cursio") && refused.words.contains("was taken away"), "{}", refused.words);
    assert_eq!(under.entry(Path::new(LOCAL)), Entry::Nothing);
    assert_eq!(under.entry(Path::new(BIN)), link_to(BETA, true));
}

#[test]
fn the_remove_of_settings_leaves_the_link_of_another_install_and_says_why_and_a_second_press_says_the_same() {
    let gathered = Gathered { binary: Some(PathBuf::from(THIS)), path: Some(vec![PathBuf::from(LOCAL)]), home: PathBuf::from(HOME) };
    let world = World::of(gathered, disk_with(link_to(BETA, true)));
    let refused = world.remove().expect_err("the link is another install's");
    assert_eq!(refused.taken, 0, "nothing was taken away, so no mark of a removal is kept");
    assert!(refused.words.contains("another install of Cursio") && refused.words.contains("Cursio Beta.app"), "{}", refused.words);
    assert!(matches!(world.state(), State::Stale { another: true, .. }), "the link is still there for the row to show, as another install's: {:?}", world.state());
    assert_eq!(world.remove().expect_err("still another install's"), refused);
}

#[test]
fn the_state_says_a_link_to_an_app_that_is_there_is_another_installs_and_one_to_an_app_that_is_gone_is_nobodys() {
    let path = on_path();
    let own = Path::new(THIS);
    let at = Path::new(LOCAL).join(LINK_FILE);
    let live = disk_with(link_to(BETA, true));
    assert_eq!(state(&know(Some(own), &path), &live), State::Stale { at: at.clone(), to: PathBuf::from(BETA), another: true });
    assert_eq!(owner_of(Path::new(LOCAL), Path::new(BETA), true, Some(own)), Owner::Another(PathBuf::from(BETA)), "the Remove says the same of it");
    let dead = disk_with(link_to(OLD, false));
    assert_eq!(state(&know(Some(own), &path), &dead), State::Stale { at, to: PathBuf::from(OLD), another: false });
    assert_eq!(owner_of(Path::new(LOCAL), Path::new(OLD), false, Some(own)), Owner::This, "the Remove takes it");
}

#[test]
fn a_repair_is_made_over_the_link_the_row_showed_and_not_over_one_that_another_install_made_since() {
    let path = on_path();
    let own = Path::new(THIS);
    let at = Path::new(LOCAL).join(LINK_FILE);
    // The row showed a link to an app that is gone, and it is still what stands there: Repair mends it.
    let disk = disk_with(link_to(OLD, false));
    let shown = state(&know(Some(own), &path), &disk);
    assert_eq!(install_shown(&know(Some(own), &path), &disk, &shown), Ok(Done::Repaired(at.clone())));
    assert_eq!(disk.entry(Path::new(LOCAL)), link_to(THIS, true));
    // The row showed that link, and another install made its own over the name before the press: it is left as it is, and the words say where it goes now.
    let disk = disk_with(link_to(OLD, false));
    let shown = state(&know(Some(own), &path), &disk);
    disk.link(Path::new(BETA), &at).unwrap();
    let words = install_shown(&know(Some(own), &path), &disk, &shown).expect_err("the link is not the one that was shown");
    assert!(words.contains("changed since the row showed it") && words.contains("Cursio Beta.app") && words.contains("left as it is"), "{words}");
    assert_eq!(disk.entry(Path::new(LOCAL)), link_to(BETA, true), "what the other install made is as it was");
    // The row reads the disk again, and a Repair over what it shows then is the person's own word.
    let shown = state(&know(Some(own), &path), &disk);
    assert_eq!(install_shown(&know(Some(own), &path), &disk, &shown), Ok(Done::Repaired(at)));
    assert_eq!(disk.entry(Path::new(LOCAL)), link_to(THIS, true));
}

#[test]
fn an_install_that_the_row_offered_over_no_link_does_not_replace_one_that_another_install_made_since() {
    let path = on_path();
    let own = Path::new(THIS);
    let at = Path::new(LOCAL).join(LINK_FILE);
    let disk = MemoryDisk::default().folder(LOCAL, false);
    let shown = state(&know(Some(own), &path), &disk);
    assert!(matches!(shown, State::Missing { place: Some(_) }), "{shown:?}");
    // Over what the row showed, nothing, it links.
    let empty = MemoryDisk::default().folder(LOCAL, false);
    assert_eq!(install_shown(&know(Some(own), &path), &empty, &shown), Ok(Done::Linked(at.clone())));
    assert_eq!(empty.entry(Path::new(LOCAL)), link_to(THIS, true));
    // Another install is set up while the window is up, and makes its own link at the name: the Install is not made over it.
    disk.link(Path::new(BETA), &at).unwrap();
    let words = install_shown(&know(Some(own), &path), &disk, &shown).expect_err("a link stands there now that the row did not show");
    assert!(words.contains("changed since the row showed it") && words.contains("Cursio Beta.app"), "{words}");
    assert_eq!(disk.entry(Path::new(LOCAL)), link_to(BETA, true), "what the other install made is as it was");
}
