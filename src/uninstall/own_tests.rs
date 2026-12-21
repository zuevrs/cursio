//! Tests only: whose a link of the command is when the steps take it away (`take_the_links`), at the press and again at a second try. A link goes if it goes to this install (to its program, or to a Cursio app that is not there any
//! more, which no command runs). A link that another install of Cursio keeps its command in, one that cannot be read, and one that goes to a Cursio app when this copy has no program of its own to tell it by, are left as they are;
//! the step says which it left and why in its last line, which is the line that a window shows of a step that was left to the person. What is no link of Cursio's at all (a file, a link to another program) is left and not said to be
//! one. A plan says of each link what the press does with it, and a second try reads the disk as it is then: it takes the link that failed, and what another install has put in the place of one that went is left.
//!
//! The disk is in memory (`Names`: what stands at the name of the command in each folder, which names refuse to go, and every change that was asked of it), so each test runs on every system; the tests for the real links of a Unix
//! are in `ahead_tests`. No test takes away a real link, ends a real server or touches a project of a person: what a person has is files of the test that every run is shown to leave as they were.

use super::*;
use crate::testkit::scratch::Scratch;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io;
use std::rc::Rc;

/// What the folders of the PATH hold under the name of the command, in memory.
#[derive(Default)]
struct Names {
    /// What stands at the name of the command in each folder; a folder that is not here has nothing.
    entries: RefCell<BTreeMap<PathBuf, Entry>>,
    /// The names that refuse to go, as a name in a folder that is not the person's to write in does.
    shut: RefCell<Vec<PathBuf>>,
    /// Every change that was asked of the disk, in order, whether it was done or not. A removal asks only to take away a link.
    asked: RefCell<Vec<String>>,
}

/// The disk of the steps, over `Names`.
struct On(Rc<Names>);

impl Disk for On {
    fn entry(&self, dir: &Path) -> Entry {
        self.0.entries.borrow().get(dir).cloned().unwrap_or(Entry::Nothing)
    }

    fn writable(&self, _dir: &Path) -> bool {
        true
    }

    fn link(&self, to: &Path, at: &Path) -> io::Result<()> {
        self.0.asked.borrow_mut().push(format!("made a link at {} to {}", at.display(), to.display()));
        Err(io::ErrorKind::PermissionDenied.into())
    }

    fn unlink(&self, at: &Path) -> io::Result<()> {
        self.0.asked.borrow_mut().push(format!("take away {}", at.display()));
        if self.0.shut.borrow().iter().any(|name| name == at) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        let dir = at.parent().expect("a name is in a folder");
        self.0.entries.borrow_mut().remove(dir);
        Ok(())
    }

    fn make_dir(&self, dir: &Path) -> io::Result<()> {
        self.0.asked.borrow_mut().push(format!("made the folder {}", dir.display()));
        Err(io::ErrorKind::PermissionDenied.into())
    }

    fn mine(&self, _dir: &Path) -> bool {
        true
    }
}

/// What the steps reach beyond the disk. The step of the link reaches none of it, so this says so when it is asked.
struct Quiet;

impl Outside for Quiet {
    fn zsh_folders(&self) -> Vec<PathBuf> {
        panic!("the step of the link asked where zsh keeps its scripts")
    }

    fn verb(&self, words: &[String]) -> i32 {
        panic!("the step of the link ran a verb: {words:?}")
    }

    fn server(&self) -> Server {
        panic!("the step of the link asked the session server")
    }

    fn end_server(&self) -> Result<(), String> {
        panic!("the step of the link ended the session server")
    }

    fn in_a_pane(&self) -> bool {
        panic!("the step of the link asked whether it runs in a pane")
    }

    fn login_item(&self) -> Login {
        panic!("the step of the link asked the login item")
    }

    fn login_item_off(&self) -> Result<Login, String> {
        panic!("the step of the link turned the login item off")
    }
}

/// A home of the test's own with two folders on its PATH, the apps of Cursio in its Applications folder (this install's `Cursio.app`, and the `Cursio Beta.app` of another), and the folders of settings and state.
struct World {
    scratch: Scratch,
    host: Host,
    names: Rc<Names>,
}

/// The app that is this install, and the one that is another's.
const THIS: &str = "Cursio.app";
const BETA: &str = "Cursio Beta.app";
/// A Cursio app that is not there: the install that was moved away or deleted, and left its link.
const OLD: &str = "Cursio Old.app";

/// The program of the app `app` in the Applications folder of the test.
fn program(root: &Path, app: &str) -> PathBuf {
    root.join("Applications").join(app).join("Contents").join("MacOS").join(command_link::COMMAND)
}

/// A world in which this copy is the app `own` (none: a copy that has no program of its own to tell its links by, as a copy that does not stand in Applications has not).
fn home_with(name: &str, own: Option<&str>) -> World {
    let scratch = Scratch::new(name);
    let root = scratch.create().to_path_buf();
    let home = root.join("home");
    let dirs = [home.join(".local").join("bin"), home.join("bin")];
    for dir in [&dirs[0], &dirs[1], &root.join("data"), &root.join("settings")] {
        std::fs::create_dir_all(dir).unwrap();
    }
    for app in [THIS, BETA] {
        let program = program(&root, app);
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(&program, "program").unwrap();
    }
    let names = Rc::new(Names::default());
    let host = Host {
        gathered: Gathered { binary: own.map(|app| program(&root, app)), path: Some(dirs.to_vec()), home },
        disk: Box::new(On(names.clone())),
        data: root.join("data"),
        settings: root.join("settings"),
        pane_bin: None,
        pictures: None,
        app: None,
    };
    World { scratch, host, names }
}

impl World {
    /// The folder of the PATH `at` (0 or 1).
    fn dir(&self, at: usize) -> PathBuf {
        self.host.gathered.path.as_ref().expect("the world has a PATH")[at].clone()
    }

    /// The name of the command in the folder `at`.
    fn name(&self, at: usize) -> PathBuf {
        self.dir(at).join(command_link::LINK_FILE)
    }

    /// What the name in the folder `at` shows a person.
    fn shown(&self, at: usize) -> String {
        command_link::shown(&self.name(at), Some(self.host.home()))
    }

    /// A link to the program of the app `app`, with whether that is there.
    fn link_to(&self, app: &str, works: bool) -> Entry {
        Entry::Link { to: program(&self.scratch, app), works }
    }

    /// Puts `entry` at the name in the folder `at`: what a person or another install does to the disk.
    fn put(&self, at: usize, entry: Entry) {
        self.names.entries.borrow_mut().insert(self.dir(at), entry);
    }

    /// What stands at the name in the folder `at` now.
    fn now(&self, at: usize) -> Entry {
        self.names.entries.borrow().get(&self.dir(at)).cloned().unwrap_or(Entry::Nothing)
    }

    /// The name in the folder `at` refuses to go (or is mended: `false`).
    fn shut(&self, at: usize, shut: bool) {
        let mut names = self.names.shut.borrow_mut();
        names.retain(|name| *name != self.name(at));
        if shut {
            names.push(self.name(at));
        }
    }

    /// What was asked of the disk, in order.
    fn asked(&self) -> Vec<String> {
        self.names.asked.borrow().clone()
    }

    /// The change that taking away the name in the folder `at` is, as it is asked of the disk.
    fn take_away(&self, at: usize) -> String {
        format!("take away {}", self.name(at).display())
    }

    /// The mark that a removal leaves where the person said Remove.
    fn mark(&self) -> Option<Marker> {
        first_run::read(&self.host.data)
    }
}

/// One look of the plan (`dry`) or one press of the step: how it ended and what it said, line by line.
fn step(world: &World, dry: bool) -> (Result<Told, String>, Vec<String>) {
    let mut out = Vec::new();
    let told = take_the_links(&Ctx { host: &world.host, outside: &Quiet, fpath: &[] }, dry, &mut out);
    (told, String::from_utf8(out).unwrap().lines().map(str::to_string).collect())
}

/// One press as a window ticks it.
fn press(world: &World) -> Ran {
    ran_of(take_the_links, &Ctx { host: &world.host, outside: &Quiet, fpath: &[] })
}

/// The ticks of a window when only the step of the link has been run, as `omitted` reads them.
fn ticks_of(ran: Ran) -> Vec<Ran> {
    let mut ticks = vec![Ran { came: Came::Done, trouble: Vec::new(), lines: Vec::new() }; STEPS.len()];
    ticks[LINK_AT] = ran;
    ticks
}

/// What a link that is left is said to be, said by the line of the step, whichever way the reason goes.
fn says_left(line: &str, world: &World, at: usize) -> bool {
    line.contains(&world.shown(at)) && line.contains("left as it is")
}

fn write_bytes(path: &Path, count: usize) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, vec![b'x'; count]).unwrap();
}

/// Every file under `folder` with what it holds (a link is not followed: it is what it is).
fn snapshot(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut found = BTreeMap::new();
    let mut todo = vec![folder.to_path_buf()];
    while let Some(dir) = todo.pop() {
        for entry in std::fs::read_dir(&dir).unwrap().flatten() {
            let path = entry.path();
            if entry.file_type().unwrap().is_dir() {
                todo.push(path);
            } else {
                found.insert(path.strip_prefix(folder).unwrap().to_path_buf(), std::fs::read(&path).unwrap_or_default());
            }
        }
    }
    found
}

// ---- what is this install's -----------------------------------------------------------------------------------------------------

#[test]
fn a_link_that_goes_to_this_install_goes_and_so_does_one_that_goes_to_a_cursio_app_that_is_gone() {
    let w = home_with("own-this", Some(THIS));
    w.put(0, w.link_to(THIS, true));
    w.put(1, w.link_to(OLD, false));
    let (told, lines) = step(&w, false);
    assert_eq!(told, Ok(Told::Done), "{lines:?}");
    assert_eq!(w.asked(), [w.take_away(0), w.take_away(1)], "both were asked to go, and nothing else was asked of the disk");
    assert_eq!((w.now(0), w.now(1)), (Entry::Nothing, Entry::Nothing));
    assert_eq!(lines, [format!("Took away the link {}", w.shown(0)), format!("Took away the link {}", w.shown(1))]);
    assert_eq!(w.mark(), Some(Marker::Removed), "the person said Remove, and links went: Cursio does not make one again by itself");
}

#[test]
fn a_link_that_another_install_keeps_its_command_in_is_left_where_it_is_and_the_step_says_why() {
    let w = home_with("own-another", Some(THIS));
    w.put(0, w.link_to(BETA, true));
    let (told, lines) = step(&w, false);
    assert_eq!(told, Ok(Told::Skipped), "a step that left something is left to the person, and is not done: {lines:?}");
    assert!(w.asked().is_empty(), "nothing was asked of the disk: {:?}", w.asked());
    assert_eq!(w.now(0), w.link_to(BETA, true), "the link is as the other install made it");
    let last = lines.last().expect("the step says what it left");
    assert!(says_left(last, &w, 0) && last.contains("another install of Cursio") && last.contains(BETA), "{lines:?}");
    assert!(last.ends_with("If you want it gone, delete it yourself."), "the last line, which is the one that a window shows, says what the person may do: {last}");
    assert_eq!(w.mark(), None, "nothing was taken away, so no mark of a removal");
}

#[test]
fn a_link_that_goes_to_another_install_is_left_and_the_link_of_this_one_beside_it_still_goes() {
    let w = home_with("own-both", Some(THIS));
    w.put(0, w.link_to(BETA, true));
    w.put(1, w.link_to(THIS, true));
    let (told, lines) = step(&w, false);
    assert_eq!(told, Ok(Told::Skipped), "{lines:?}");
    assert_eq!(w.asked(), [w.take_away(1)], "only the link of this install was asked to go");
    assert_eq!((w.now(0), w.now(1)), (w.link_to(BETA, true), Entry::Nothing));
    assert_eq!(lines[0], format!("Took away the link {}", w.shown(1)));
    assert!(says_left(lines.last().unwrap(), &w, 0), "what was left is the last line: {lines:?}");
    assert_eq!(w.mark(), Some(Marker::Removed), "a link did go");
}

#[test]
fn a_plan_says_of_each_link_what_the_press_then_does_with_it() {
    let w = home_with("own-plan", Some(THIS));
    w.put(0, w.link_to(THIS, true));
    w.put(1, w.link_to(BETA, true));
    let (told, plan) = step(&w, true);
    assert_eq!(told, Ok(Told::Skipped), "{plan:?}");
    assert!(w.asked().is_empty(), "a plan changes nothing: {:?}", w.asked());
    assert_eq!(plan[0], format!("Would take away the link {}", w.shown(0)));
    let (told, run) = step(&w, false);
    assert_eq!(told, Ok(Told::Skipped), "{run:?}");
    assert_eq!(run[0], format!("Took away the link {}", w.shown(0)));
    assert_eq!(plan[1..], run[1..], "what is left is said in the same words by the plan and by the run");
    assert!(says_left(&run[1], &w, 1), "{run:?}");
}

#[test]
fn a_link_that_was_this_installs_when_the_plan_was_read_and_is_another_installs_at_the_press_is_left() {
    let w = home_with("own-changed", Some(THIS));
    w.put(0, w.link_to(THIS, true));
    let (_, plan) = step(&w, true);
    assert_eq!(plan, [format!("Would take away the link {}", w.shown(0))], "the person was told that the link would go");
    // While the person reads the plan, another install is set up and makes its own link over the name.
    w.put(0, w.link_to(BETA, true));
    let (told, lines) = step(&w, false);
    assert_eq!(told, Ok(Told::Skipped), "{lines:?}");
    assert!(w.asked().is_empty(), "the press looked at the name again and found another install's: {:?}", w.asked());
    assert_eq!(w.now(0), w.link_to(BETA, true));
    assert!(says_left(lines.last().unwrap(), &w, 0), "{lines:?}");
    assert_eq!(w.mark(), None);
}

#[test]
fn a_link_that_is_written_relative_is_read_from_its_own_folder_and_is_this_installs_where_it_climbs_to_this_install() {
    let w = home_with("own-relative", Some(THIS));
    // The two folders are `home/.local/bin` and `home/bin`, and the apps are in `Applications` beside `home`: three steps up from the first, two from the second.
    let climbing = |ups: usize, app: &str| {
        let up: PathBuf = std::iter::repeat_n("..", ups).collect();
        Entry::Link { to: up.join("Applications").join(app).join("Contents").join("MacOS").join(command_link::COMMAND), works: true }
    };
    w.put(0, climbing(3, THIS));
    w.put(1, climbing(2, BETA));
    let (told, lines) = step(&w, false);
    assert_eq!(told, Ok(Told::Skipped), "{lines:?}");
    assert_eq!(w.asked(), [w.take_away(0)], "the link that climbs to this install went; the one that climbs to the other did not");
    assert_eq!(w.now(1), climbing(2, BETA));
    assert!(says_left(lines.last().unwrap(), &w, 1) && lines.last().unwrap().contains(BETA), "{lines:?}");
}

#[test]
fn a_link_that_cannot_be_read_is_left_and_the_step_says_it_could_not_be_read() {
    let w = home_with("own-unreadable", Some(THIS));
    let unreadable = Entry::Link { to: PathBuf::new(), works: false };
    w.put(0, unreadable.clone());
    let (told, lines) = step(&w, false);
    assert_eq!(told, Ok(Told::Skipped), "{lines:?}");
    assert!(w.asked().is_empty(), "{:?}", w.asked());
    assert_eq!(w.now(0), unreadable);
    assert!(says_left(lines.last().unwrap(), &w, 0) && lines.last().unwrap().contains("cannot be read"), "{lines:?}");
    assert_eq!(w.mark(), None);
}

#[test]
fn a_copy_with_no_program_of_its_own_to_tell_its_links_by_takes_a_link_that_goes_nowhere_and_leaves_one_that_goes_to_a_cursio_app() {
    let w = home_with("own-unknown", None);
    w.put(0, w.link_to(THIS, true));
    w.put(1, w.link_to(OLD, false));
    let (told, lines) = step(&w, false);
    assert_eq!(told, Ok(Told::Skipped), "{lines:?}");
    assert_eq!(w.asked(), [w.take_away(1)], "the link that goes nowhere is nobody's command; the other might be this copy's, and it cannot tell");
    assert_eq!(w.now(0), w.link_to(THIS, true));
    let last = lines.last().unwrap();
    // The unknown owner is distinguished by the link and app it names. The other-install message uses different words.
    let app = w.scratch.join("Applications").join(THIS);
    assert!(last.contains(&w.shown(0)) && last.contains(app.to_string_lossy().as_ref()) && last.contains("cannot tell"), "{lines:?}");
    assert!(!last.contains(&w.shown(1)), "the broken link was removed, not left: {lines:?}");
}

#[test]
fn what_is_no_link_of_cursios_is_left_with_no_word_of_a_link_that_was_left() {
    let w = home_with("own-foreign", Some(THIS));
    w.put(0, Entry::Other);
    w.put(1, Entry::Link { to: w.scratch.join("tools").join("cursio-notes"), works: true });
    let (told, lines) = step(&w, false);
    assert_eq!(told, Ok(Told::Nothing), "{lines:?}");
    assert_eq!(lines, ["There is no link of Cursio's to take away."]);
    assert!(w.asked().is_empty(), "a file of the person's own, and a link to a program of theirs, were not asked to go: {:?}", w.asked());
    assert_eq!((w.now(0), w.now(1)), (Entry::Other, Entry::Link { to: w.scratch.join("tools").join("cursio-notes"), works: true }));
    assert_eq!(w.mark(), None);
}

// ---- a step that fails, and a second try ------------------------------------------------------------------------------------

#[test]
fn a_second_try_takes_the_link_that_failed_and_not_the_one_that_went_nor_what_another_install_put_where_it_went() {
    let w = home_with("own-retry", Some(THIS));
    w.put(0, w.link_to(THIS, true));
    w.put(1, w.link_to(THIS, true));
    w.shut(1, true);
    let first = press(&w);
    assert!(matches!(&first.came, Came::Failed(why) if why.contains("could not remove the link")), "{first:?}");
    assert_eq!(w.asked(), [w.take_away(0), w.take_away(1)]);
    assert_eq!((w.now(0), w.now(1)), (Entry::Nothing, w.link_to(THIS, true)), "the one that went is gone and the one that was refused is where it was");
    assert_eq!(w.mark(), Some(Marker::Removed), "one link went, and the person said Remove");
    // While the sheet waits: the person mends what was shut, and another install makes its own link where the first one went.
    w.shut(1, false);
    w.put(0, w.link_to(BETA, true));
    let ticks = ticks_of(first);
    assert_eq!(omitted(&ticks, &[]), [(LINK_AT, Vec::<Has>::new())], "the step that failed, and only that one, is tried again");
    let second = press(&w);
    assert_eq!(second.came, Came::Skipped, "the link that failed went, and the other install's link is left to it: {second:?}");
    assert_eq!(w.asked()[2..], [w.take_away(1)], "the second try asked for the link that failed, and for nothing else");
    assert_eq!((w.now(0), w.now(1)), (w.link_to(BETA, true), Entry::Nothing));
    assert!(says_left(second.lines.last().unwrap(), &w, 0), "{second:?}");
    // The sheet then has nothing that failed: a step that was left to the person is not tried again.
    assert!(omitted(&ticks_of(second), &[]).is_empty());
}

#[test]
fn a_second_try_after_a_failure_leaves_the_name_alone_when_the_person_made_it_their_own_meanwhile() {
    let w = home_with("own-retry-own", Some(THIS));
    w.put(0, w.link_to(THIS, true));
    w.shut(0, true);
    let first = press(&w);
    assert!(matches!(first.came, Came::Failed(_)), "{first:?}");
    assert_eq!(w.mark(), None, "nothing went, so there is no mark");
    // The person takes the refused link away themselves and puts a file of their own at the name.
    w.shut(0, false);
    w.put(0, Entry::Other);
    let second = press(&w);
    assert_eq!(second.came, Came::Nothing, "{second:?}");
    assert_eq!(w.asked(), [w.take_away(0)], "the second try asked for nothing");
    assert_eq!(w.now(0), Entry::Other);
    assert_eq!(w.mark(), None);
}

#[test]
fn a_link_that_failed_and_became_another_installs_is_left_by_the_second_try_and_the_step_is_no_longer_failed() {
    let w = home_with("own-retry-other", Some(THIS));
    w.put(0, w.link_to(THIS, true));
    w.shut(0, true);
    let first = press(&w);
    assert!(matches!(first.came, Came::Failed(_)), "{first:?}");
    w.put(0, w.link_to(BETA, true));
    let second = press(&w);
    assert_eq!(second.came, Came::Skipped, "{second:?}");
    assert_eq!(w.asked(), [w.take_away(0)], "only the first try asked: the link that is there now is not this install's");
    assert_eq!(w.now(0), w.link_to(BETA, true));
    assert!(omitted(&ticks_of(second), &[]).is_empty(), "nothing failed, so there is no Try again");
}

#[test]
fn a_failure_of_one_link_says_what_was_left_too_and_keeps_the_mark_of_the_link_that_went() {
    let w = home_with("own-failed-and-left", Some(THIS));
    w.put(0, w.link_to(BETA, true));
    w.put(1, w.link_to(THIS, true));
    w.shut(1, true);
    let (told, lines) = step(&w, false);
    let why = told.expect_err("a link that is refused is a step that failed");
    assert!(why.contains("could not remove the link"), "{why}");
    assert!(lines.iter().any(|line| says_left(line, &w, 0)), "what was left is said though the step failed: {lines:?}");
    assert_eq!(w.asked(), [w.take_away(1)]);
    assert_eq!(w.mark(), None, "nothing went");
}

// ---- what a person has -----------------------------------------------------------------------------------------------------

#[test]
fn a_partial_failure_and_a_second_try_leave_what_stays_as_it_was_but_for_the_one_mark_and_what_stays_is_read_from_the_disk_each_time() {
    let w = home_with("own-stays", Some(THIS));
    // What a person has: settings, the state of Cursio, and a project that lives elsewhere and is listed in the settings by the place it had.
    write_bytes(&w.host.settings.join("config.toml"), 1500);
    write_bytes(&w.host.data.join("logs").join("server.log"), 2_000_000);
    let project = w.scratch.join("work").join("my-project");
    write_bytes(&project.join("src").join("main.rs"), 300);
    std::fs::write(w.host.settings.join("projects.txt"), format!("{}\n", project.display())).unwrap();
    let (settings, state, work) = (snapshot(&w.host.settings), snapshot(&w.host.data), snapshot(&project));
    let first_look = stays(&w.host);
    // The press: one link goes, the other is refused.
    w.put(0, w.link_to(THIS, true));
    w.put(1, w.link_to(THIS, true));
    w.shut(1, true);
    let first = press(&w);
    assert!(matches!(first.came, Came::Failed(_)), "{first:?}");
    // The project is moved by its owner while the sheet waits; the second try never looks for it.
    let moved = w.scratch.join("work").join("renamed");
    std::fs::rename(&project, &moved).unwrap();
    w.shut(1, false);
    assert_eq!(press(&w).came, Came::Done);
    // Nothing of a person's was touched: the settings are the same files, the project is whole where it was moved to and is not made again where it was, and the state has one file more, the mark.
    assert_eq!(snapshot(&w.host.settings), settings);
    assert_eq!(snapshot(&moved), work);
    assert!(!project.exists(), "the project was made again where it had been");
    let mut after = snapshot(&w.host.data);
    let mark = after.remove(Path::new("command-link")).expect("the mark of the removal");
    assert_eq!(mark, b"removed\n");
    assert_eq!(after, state, "what the state held is as it was");
    // What stays is read from the disk each time: the same rows, and the state is the bytes that it holds now, the mark included.
    let last_look = stays(&w.host);
    assert_eq!(last_look.iter().map(|place| place.what).collect::<Vec<_>>(), first_look.iter().map(|place| place.what).collect::<Vec<_>>(), "the same rows");
    let held = |folder: &Path| snapshot(folder).values().map(|bytes| bytes.len() as u64).sum::<u64>();
    assert_eq!(measure(&w.host.data, MOST_ENTRIES), (held(&w.host.data), true));
    assert_eq!(held(&w.host.data), 2_000_000 + mark.len() as u64);
    assert_eq!(measure(&w.host.settings, MOST_ENTRIES), (1500 + held_of_list(&w), true));
    let state_at = command_link::shown(&w.host.data, Some(w.host.home()));
    let state_row = last_look.iter().find(|place| place.shown.as_deref() == Some(state_at.as_str())).expect("the state stays");
    let state_size = crate::figures::size_words(2_000_000_u64 + mark.len() as u64);
    assert_eq!(state_row.size.as_deref(), Some(state_size.as_str()), "the size that the sheet says is the size of the folder as it is");
}

/// The bytes of the list of projects that the test wrote in the settings.
fn held_of_list(world: &World) -> u64 {
    std::fs::metadata(world.host.settings.join("projects.txt")).unwrap().len()
}

// ---- what a sheet says before the press ---------------------------------------------------------------------------------------------

/// What a window reads besides the disk, with nothing running: no server, no login item, no pane. Only `ahead` asks it, to say it.
struct Still;

impl Outside for Still {
    fn zsh_folders(&self) -> Vec<PathBuf> {
        panic!("a sheet asked where zsh keeps its scripts")
    }

    fn verb(&self, words: &[String]) -> i32 {
        panic!("a sheet ran a verb: {words:?}")
    }

    fn server(&self) -> Server {
        Server::NotRunning
    }

    fn end_server(&self) -> Result<(), String> {
        panic!("a sheet ended the session server")
    }

    fn in_a_pane(&self) -> bool {
        false
    }

    fn login_item(&self) -> Login {
        Login::Off
    }

    fn login_item_off(&self) -> Result<Login, String> {
        panic!("a sheet turned the login item off")
    }
}

#[test]
fn a_sheet_says_under_the_step_which_link_would_go_and_which_would_stay_and_the_press_ends_with_the_same_words() {
    let w = home_with("own-sheet", Some(THIS));
    w.put(0, w.link_to(THIS, true));
    w.put(1, w.link_to(BETA, true));
    let told = ahead(&w.host, &Still);
    if cfg!(windows) {
        assert!(told.links.is_empty(), "a Windows has no link of Cursio's to say: {:?}", told.links);
        return;
    }
    assert_eq!(told.links.len(), 2, "{:?}", told.links);
    assert_eq!(told.links[0], w.shown(0), "the link of this install is said to go, as a path");
    assert!(says_left(&told.links[1], &w, 1) && told.links[1].contains("another install of Cursio"), "the link of the other install is said to stay, and why: {:?}", told.links);
    assert!(w.asked().is_empty(), "a sheet changes nothing: {:?}", w.asked());
    let ran = press(&w);
    assert_eq!(ran.came, Came::Skipped, "{ran:?}");
    assert_eq!(ran.lines.last(), told.links.last(), "the press ends the step with the line that the sheet showed: {ran:?}");
}