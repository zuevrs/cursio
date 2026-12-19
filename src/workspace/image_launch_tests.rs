//! The card of a Cursio that runs from a disk image (`image_launch.rs`), the whole way through the window: it says where this Cursio runs and what is installed, `Later` puts it away and changes nothing, the move
//! into Applications goes on with one press where nothing stands under the name and asks by itself before it replaces an older Cursio, a move that stops says why and leaves the folders as they were, and a Cursio
//! that is installed is opened only when it speaks the language of the panes that run. The windows are GPUI's test platform on folders of the test's own: the app that runs and the installed ones are folders with a
//! plist and a program that answers as a build does, `ditto` is a stand-in that copies (or fails as a full disk does), and the helper that opens the app once this window has ended is a stand-in for `sh`
//! that only writes what it was given. Nothing here looks in `/Applications`, opens an image, or starts an app.

#![cfg(unix)]

use super::door_tests::{quiet_workspace, tab_of};
use super::image_launch::{ImageLaunch, Step};
use super::popover_kit::{click, spots, window};
use super::*;
use crate::mac_install::kit::{Ditto, ditto, put_app, sq};
use crate::mac_install::standing::read;
use crate::mac_install::{self, Programs, offer, standing};
use crate::testkit::scratch::fresh;
use crate::testkit::small::asks;
use crate::testkit::stage::executable;
use crate::testkit::steps::settle;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::Cell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

/// The version of the app that runs from the image.
const RUNNING: &str = "0.1.0-alpha.5";
const OLDER: &str = "0.1.0-alpha.4";

/// What is in the way of the card from the first frame.
#[derive(Clone, Copy, Default)]
struct Way {
    /// A sheet of the shell is over the window.
    covered: bool,
    /// The pane of the tab has stopped at a question.
    asking: bool,
}

/// The places of a test: a folder for the person's home, the two folders that apps are looked for in, the image that this Cursio runs from, Cursio's own folder, and what the stand-ins write.
struct World {
    dir: PathBuf,
    home: PathBuf,
    system: PathBuf,
    mine: PathBuf,
    image: PathBuf,
    root: PathBuf,
    log: PathBuf,
    arguments: PathBuf,
    /// Whether the card is told that the installed Cursio runs (`ImageLaunch::runs`): what runs on the Mac of the test is no business of a window test.
    running: bool,
}

fn world(name: &str) -> World {
    let dir = fresh(name);
    let home = dir.join("home");
    let (system, mine) = (dir.join("Applications"), home.join("Applications"));
    std::fs::create_dir_all(&system).unwrap();
    std::fs::create_dir_all(&mine).unwrap();
    let volume = dir.join("Volumes").join("Cursio");
    put_app(&volume, "Cursio.app", RUNNING, crate::wire::VERSION);
    World { image: volume.join("Cursio.app"), root: dir.join("data"), log: dir.join("log.txt"), arguments: dir.join("helper-arguments.bin"), running: false, home, system, mine, dir }
}

impl World {
    fn folders(&self) -> Vec<PathBuf> {
        vec![self.system.clone(), self.mine.clone()]
    }

    /// The programs of the window: `ditto` as the test says, and a stand-in for `sh` that writes the words of the helper that it was given, every word ended by a NUL.
    fn programs(&self, how: Ditto) -> Programs {
        Programs {
            hdiutil: self.dir.join("no-hdiutil"),
            ditto: ditto(&self.dir.join("ditto"), &self.log, how),
            open: self.dir.join("no-open"),
            sh: executable(&self.dir.join("sh"), format!("#!/bin/sh\nprintf '%s\\0' \"$@\" > {}\n", sq(&self.arguments))),
            detach_pause: Duration::from_millis(1),
        }
    }

    /// The card as a start makes it: what is looked at in the folders of this test, and what is offered from it.
    fn card(&self) -> ImageLaunch {
        let found = standing::look(&self.image, &self.folders());
        let offered = offer::offer(&found, &self.home, &offer::System { root: &self.root });
        let mut card = ImageLaunch::new(found, offered, self.home.clone(), self.root.clone());
        card.runs = if self.running { runs } else { runs_not };
        card
    }

    /// What the app at `app` says its version is, none where it is not there.
    fn version_of(&self, app: &Path) -> Option<String> {
        read(app).version
    }

    /// The starts of the stand-in `ditto`, from the log.
    fn copies(&self) -> usize {
        std::fs::read_to_string(&self.log).unwrap_or_default().lines().filter(|line| line.starts_with("ditto ")).count()
    }

    /// What the helper was given, as the stand-in for `sh` wrote it. The helper is a process of its own that runs after the window has asked to quit, so what it wrote is waited for where `expected` says that it
    /// must be there.
    fn helper_words(&self, expected: bool) -> Vec<String> {
        let until = std::time::Instant::now() + Duration::from_secs(60);
        loop {
            let bytes = std::fs::read(&self.arguments).unwrap_or_default();
            if !expected || bytes.last() == Some(&0) || std::time::Instant::now() >= until {
                let mut words: Vec<String> = bytes.split(|byte| *byte == 0).map(|word| String::from_utf8_lossy(word).into_owned()).collect();
                words.pop();
                return words;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// The names that stand in a folder, sorted.
    fn names(&self, folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
        names.sort();
        names
    }

    /// How a path is said on the card.
    fn shown(&self, path: &Path) -> String {
        crate::command_link::shown(path, Some(&self.home))
    }
}

/// What the card is told of an installed Cursio, for a test: it runs, or it does not.
fn runs(_: &Path) -> bool {
    true
}

fn runs_not(_: &Path) -> bool {
    false
}

/// A window of a person who started Cursio from the image: the card is the one a start makes from the folders of `world`.
fn open(cx: &mut TestAppContext, world: &World, programs: Programs, way: Way) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let card = world.card();
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "agent", window, cx);
        if way.asking {
            ws.panes[&1].terminal.update(cx, |term, _| term.status = Some(asks()));
        }
        ws.update.programs = programs;
        ws.update.covered = way.covered;
        ws.update.image = Some(card);
        ws
    });
    settle(cx, handle);
    (guard, handle, view)
}

fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    settle(cx, handle);
    spots(cx, handle, "image-launch")
}

fn inside(part: [f32; 4], whole: [f32; 4]) -> bool {
    part[0] >= whole[0] - 0.5 && part[1] >= whole[1] - 0.5 && part[0] + part[2] <= whole[0] + whole[2] + 0.5 && part[1] + part[3] <= whole[1] + whole[3] + 0.5
}

fn told(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| view.read(cx).describe_image_launch(cx))
}

fn step(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<Step> {
    cx.update(|cx| view.read(cx).update.image.as_ref().map(|image| image.step.clone()))
}

/// How many times the window has asked to quit.
fn count_quits(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Rc<Cell<usize>> {
    let quits = Rc::new(Cell::new(0));
    let counted = quits.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &WorkspaceEvent, _| {
            if matches!(event, WorkspaceEvent::Quit) {
                counted.set(counted.get() + 1);
            }
        })
        .detach();
    });
    quits
}

fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) {
    click(cx, handle, "image-launch", name);
    settle(cx, handle);
}

#[gpui_kit::test]
fn the_card_says_where_this_cursio_runs_and_what_is_installed_and_offers_both_ways(cx: &mut TestAppContext) {
    let world = world("image-card-says");
    let installed = world.system.join("Cursio.app");
    put_app(&world.system, "Cursio.app", OLDER, crate::wire::VERSION);
    let (_guard, handle, view) = open(cx, &world, world.programs(Ditto::Copies), Way::default());
    let all = boxes(cx, handle);
    let card = all["image-launch-card"];
    for name in ["image-launch-later", "image-launch-open", "image-launch-move"] {
        assert!(all.contains_key(name), "{name}: {:?}", all.keys().collect::<Vec<_>>());
        assert!(inside(all[name], card), "{name} is inside the card: {:?} {card:?}", all[name]);
    }
    assert!(!all.contains_key("image-launch-replace") && !all.contains_key("image-launch-again"), "the other cards' buttons are not here");
    let lines = told(cx, &view);
    assert_eq!(
        lines,
        format!(
            "image launch: asks (card up)\nimage launch running: {run}  {RUNNING}\nimage launch installed 1: {inst}  {OLDER}, older\nimage launch offers: open {inst}; put {inst} (replaces)\n",
            run = world.shown(&world.image),
            inst = world.shown(&installed),
        ),
        "a script reads these lines"
    );
    assert_eq!(world.copies(), 0, "looking at the folders copies nothing");
}

#[gpui_kit::test]
fn nothing_installed_offers_the_move_and_no_open_and_says_so(cx: &mut TestAppContext) {
    let world = world("image-card-empty");
    let (_guard, handle, view) = open(cx, &world, world.programs(Ditto::Copies), Way::default());
    let all = boxes(cx, handle);
    assert!(all.contains_key("image-launch-move") && all.contains_key("image-launch-later"));
    assert!(!all.contains_key("image-launch-open"), "there is nothing installed to open");
    let target = world.system.join("Cursio.app");
    let lines = told(cx, &view);
    assert!(lines.ends_with(&format!("image launch offers: open none; put {} (new)\n", world.shown(&target))), "{lines}");
    assert!(!lines.contains("image launch installed"), "{lines}");
}

#[gpui_kit::test]
fn later_puts_the_card_away_and_changes_nothing(cx: &mut TestAppContext) {
    let world = world("image-card-later");
    put_app(&world.system, "Cursio.app", OLDER, crate::wire::VERSION);
    let before = (world.names(&world.system), world.names(&world.mine), world.version_of(&world.system.join("Cursio.app")));
    let (_guard, handle, view) = open(cx, &world, world.programs(Ditto::Copies), Way::default());
    let quits = count_quits(cx, &view);
    press(cx, handle, "image-launch-later");
    assert!(boxes(cx, handle).is_empty(), "the card is gone");
    assert_eq!(told(cx, &view), "", "and a script is told nothing");
    assert_eq!(step(cx, &view), None);
    assert_eq!((world.names(&world.system), world.names(&world.mine), world.version_of(&world.system.join("Cursio.app"))), before, "no file was touched");
    assert_eq!(world.copies(), 0);
    assert_eq!(quits.get(), 0);
    assert!(world.helper_words(false).is_empty());
}

#[gpui_kit::test]
fn a_move_where_the_name_is_free_goes_on_with_one_press_and_the_window_leaves_through_the_helper(cx: &mut TestAppContext) {
    let world = world("image-card-move");
    let (_guard, handle, view) = open(cx, &world, world.programs(Ditto::Copies), Way::default());
    let quits = count_quits(cx, &view);
    press(cx, handle, "image-launch-move");
    let target = world.system.join("Cursio.app");
    assert_eq!(world.version_of(&target).as_deref(), Some(RUNNING), "this Cursio stands in Applications now");
    assert_eq!(world.names(&world.system), ["Cursio.app"], "nothing else was made in the folder");
    assert!(world.names(&world.mine).is_empty(), "and no second copy in the other one");
    assert_eq!(world.version_of(&world.image).as_deref(), Some(RUNNING), "the app that ran is as it was");
    assert_eq!(world.copies(), 1);
    assert_eq!(quits.get(), 1, "the window quits once, as a press of Quit does");
    let words = world.helper_words(true);
    assert_eq!(words.first().map(String::as_str), Some("-c"));
    assert_eq!(words.last(), Some(&target.display().to_string()), "the helper opens the app that was put in place: {words:?}");
    assert!(!world.root.join("updates").join("install").join("previous").exists(), "nothing was replaced, so nothing is kept to go back to");
}

#[gpui_kit::test]
fn a_replacement_asks_by_itself_first_and_cancel_goes_back_with_nothing_changed(cx: &mut TestAppContext) {
    let world = world("image-card-replace");
    let installed = world.system.join("Cursio.app");
    put_app(&world.system, "Cursio.app", OLDER, crate::wire::VERSION);
    let (_guard, handle, view) = open(cx, &world, world.programs(Ditto::Copies), Way::default());
    let quits = count_quits(cx, &view);
    press(cx, handle, "image-launch-move");
    assert_eq!(step(cx, &view), Some(Step::Confirm), "the first press only asks");
    let all = boxes(cx, handle);
    assert!(all.contains_key("image-launch-replace") && all.contains_key("image-launch-cancel"), "{:?}", all.keys().collect::<Vec<_>>());
    assert!(!all.contains_key("image-launch-move"), "the first card's button is gone: it is another card that asks");
    assert!(told(cx, &view).starts_with("image launch: asks to replace (card up)\n"));
    assert_eq!(world.copies(), 0, "nothing is copied before the answer");
    assert_eq!(world.version_of(&installed).as_deref(), Some(OLDER));
    press(cx, handle, "image-launch-cancel");
    assert_eq!(step(cx, &view), Some(Step::Ask), "Cancel is the way back to the first card");
    assert!(boxes(cx, handle).contains_key("image-launch-move"));
    assert_eq!(world.version_of(&installed).as_deref(), Some(OLDER));
    assert_eq!(quits.get(), 0);
    // The second time it is answered: the older Cursio is replaced, and the one that was there is kept to go back to.
    press(cx, handle, "image-launch-move");
    press(cx, handle, "image-launch-replace");
    assert_eq!(world.version_of(&installed).as_deref(), Some(RUNNING), "the installed Cursio is this one now");
    let way_back = mac_install::previous_of(&world.root, &installed).expect("the old one is kept");
    assert_eq!(world.version_of(&way_back).as_deref(), Some(OLDER), "and it is the way back");
    assert_eq!(world.names(&world.system), ["Cursio.app"]);
    assert_eq!(quits.get(), 1);
    assert_eq!(world.helper_words(true).last(), Some(&installed.display().to_string()));
}

#[gpui_kit::test]
fn a_move_that_stops_says_why_leaves_the_folders_as_they_were_and_try_again_looks_again(cx: &mut TestAppContext) {
    let world = world("image-card-full");
    let (_guard, handle, view) = open(cx, &world, world.programs(Ditto::Full), Way::default());
    let quits = count_quits(cx, &view);
    press(cx, handle, "image-launch-move");
    let stopped = step(cx, &view);
    assert!(matches!(&stopped, Some(Step::Stopped(_, words)) if words.contains("the disk is full")), "{stopped:?}");
    assert!(world.names(&world.system).is_empty(), "nothing stands in Applications: {:?}", world.names(&world.system));
    assert!(world.names(&world.mine).is_empty());
    assert_eq!(quits.get(), 0, "the window stays");
    assert!(told(cx, &view).starts_with("image launch: stopped: "), "{}", told(cx, &view));
    let all = boxes(cx, handle);
    assert!(all.contains_key("image-launch-again") && all.contains_key("image-launch-close"), "{:?}", all.keys().collect::<Vec<_>>());
    // The person frees the disk and tries again: the look is made again and the move goes through.
    cx.update(|cx| view.update(cx, |ws, _| ws.update.programs = world.programs(Ditto::Copies)));
    press(cx, handle, "image-launch-again");
    assert_eq!(step(cx, &view), Some(Step::Ask), "looked at again, from the start");
    press(cx, handle, "image-launch-move");
    assert_eq!(world.version_of(&world.system.join("Cursio.app")).as_deref(), Some(RUNNING));
    assert_eq!(quits.get(), 1);
}

#[gpui_kit::test]
fn close_on_a_stopped_card_puts_it_away(cx: &mut TestAppContext) {
    let world = world("image-card-close");
    let (_guard, handle, view) = open(cx, &world, world.programs(Ditto::Fails), Way::default());
    press(cx, handle, "image-launch-move");
    assert!(matches!(step(cx, &view), Some(Step::Stopped(..))));
    assert!(world.names(&world.system).is_empty());
    press(cx, handle, "image-launch-close");
    assert!(boxes(cx, handle).is_empty());
    assert_eq!(step(cx, &view), None);
}

#[gpui_kit::test]
fn a_folder_that_cannot_be_written_is_said_in_words_and_the_move_is_not_offered(cx: &mut TestAppContext) {
    use std::os::unix::fs::PermissionsExt as _;
    let world = world("image-card-read-only");
    let lock = |mode: u32| {
        for folder in [&world.system, &world.mine] {
            std::fs::set_permissions(folder, std::fs::Permissions::from_mode(mode)).unwrap();
        }
    };
    lock(0o555);
    // An account that may write anyway (root) cannot be refused by a mode: the test has nothing to say there.
    if crate::os_fs::can_write_into(&world.system, true) {
        lock(0o755);
        return;
    }
    let (_guard, handle, view) = open(cx, &world, world.programs(Ditto::Copies), Way::default());
    let all = boxes(cx, handle);
    assert!(all.contains_key("image-launch-card") && all.contains_key("image-launch-later"));
    assert!(!all.contains_key("image-launch-move"), "no move is offered into a folder that cannot be written");
    let lines = told(cx, &view);
    assert!(lines.contains("put none: You cannot write in "), "{lines}");
    assert_eq!(world.copies(), 0);
    lock(0o755);
}

#[gpui_kit::test]
fn two_installed_copies_are_both_listed_in_the_order_they_were_found(cx: &mut TestAppContext) {
    let world = world("image-card-two");
    let (first, second) = (world.system.join("Cursio.app"), world.mine.join("Cursio.app"));
    put_app(&world.system, "Cursio.app", OLDER, crate::wire::VERSION);
    put_app(&world.mine, "Cursio.app", "0.1.0-alpha.9", crate::wire::VERSION);
    let (_guard, _handle, view) = open(cx, &world, world.programs(Ditto::Copies), Way::default());
    let lines = told(cx, &view);
    assert!(lines.contains(&format!("image launch installed 1: {}  {OLDER}, older\n", world.shown(&first))), "{lines}");
    assert!(lines.contains(&format!("image launch installed 2: {}  0.1.0-alpha.9, newer\n", world.shown(&second))), "{lines}");
    assert!(lines.contains(&format!("put none: {}", crate::mac_install::offer::Refusal::NothingToPut.words(Some(&world.home)))), "{lines}");
    assert!(lines.contains(&format!("open {};", world.shown(&second))), "the later one is the one to open: {lines}");
}

#[gpui_kit::test]
fn open_installed_opens_a_cursio_of_this_language_and_quits_through_the_helper(cx: &mut TestAppContext) {
    let world = world("image-card-open");
    let installed = world.system.join("Cursio.app");
    put_app(&world.system, "Cursio.app", "0.1.0-alpha.9", crate::wire::VERSION);
    let (_guard, handle, view) = open(cx, &world, world.programs(Ditto::Copies), Way::default());
    let quits = count_quits(cx, &view);
    assert!(!boxes(cx, handle).contains_key("image-launch-move"), "a later Cursio is installed: there is nothing to put");
    press(cx, handle, "image-launch-open");
    assert_eq!(quits.get(), 1, "the window quits once");
    assert_eq!(world.helper_words(true).last(), Some(&installed.display().to_string()));
    assert_eq!(world.copies(), 0, "opening copies nothing");
    assert_eq!(world.version_of(&installed).as_deref(), Some("0.1.0-alpha.9"));
}

#[gpui_kit::test]
fn an_installed_cursio_that_runs_already_is_brought_forward_and_not_started_a_second_time(cx: &mut TestAppContext) {
    let mut world = world("image-card-open-running");
    let installed = world.system.join("Cursio.app");
    put_app(&world.system, "Cursio.app", "0.1.0-alpha.9", crate::wire::VERSION);
    world.running = true;
    let (_guard, handle, view) = open(cx, &world, world.programs(Ditto::Copies), Way::default());
    let quits = count_quits(cx, &view);
    press(cx, handle, "image-launch-open");
    assert_eq!(quits.get(), 1, "this window quits once, as it does for an installed Cursio that does not run");
    let words = world.helper_words(true);
    assert_eq!(words[words.len() - 2..], [installed.display().to_string(), "forward".to_string()], "the helper brings the one that runs to the front, and says so: {words:?}");
    assert_eq!(world.copies(), 0, "opening copies nothing");
    assert_eq!(world.version_of(&installed).as_deref(), Some("0.1.0-alpha.9"));
}

#[gpui_kit::test]
fn a_cursio_that_was_just_put_in_place_is_opened_as_a_new_copy_whatever_else_runs(cx: &mut TestAppContext) {
    let mut world = world("image-card-move-running");
    world.running = true;
    let (_guard, handle, view) = open(cx, &world, world.programs(Ditto::Copies), Way::default());
    let quits = count_quits(cx, &view);
    press(cx, handle, "image-launch-move");
    let target = world.system.join("Cursio.app");
    assert_eq!(quits.get(), 1);
    assert_eq!(world.helper_words(true).last(), Some(&target.display().to_string()), "nothing of the app that was put there runs, so it is started and not brought forward");
}

#[gpui_kit::test]
fn an_installed_cursio_of_another_language_is_never_opened_from_here(cx: &mut TestAppContext) {
    let world = world("image-card-language");
    put_app(&world.system, "Cursio.app", "0.1.0-alpha.9", crate::wire::VERSION + 1);
    let (_guard, handle, view) = open(cx, &world, world.programs(Ditto::Copies), Way::default());
    let quits = count_quits(cx, &view);
    press(cx, handle, "image-launch-open");
    let stopped = step(cx, &view);
    assert!(matches!(&stopped, Some(Step::Stopped(_, words)) if words.contains("another version of the session language")), "{stopped:?}");
    assert_eq!(quits.get(), 0, "the panes that run are not ended by a press that could not say so");
    assert!(world.helper_words(false).is_empty());
    assert!(boxes(cx, handle).contains_key("image-launch-again"));
}

#[gpui_kit::test]
fn a_helper_that_cannot_be_started_keeps_the_window_and_says_why(cx: &mut TestAppContext) {
    let world = world("image-card-nohelper");
    put_app(&world.system, "Cursio.app", "0.1.0-alpha.9", crate::wire::VERSION);
    let mut programs = world.programs(Ditto::Copies);
    programs.sh = world.dir.join("no-sh-here");
    let (_guard, handle, view) = open(cx, &world, programs, Way::default());
    let quits = count_quits(cx, &view);
    press(cx, handle, "image-launch-open");
    let stopped = step(cx, &view);
    assert!(matches!(&stopped, Some(Step::Stopped(_, words)) if words.contains("could not be opened")), "{stopped:?}");
    assert_eq!(quits.get(), 0, "the window stays");
}

#[gpui_kit::test]
fn a_sheet_of_the_shell_keeps_the_card_back_and_it_comes_when_the_sheet_is_gone(cx: &mut TestAppContext) {
    let world = world("image-card-sheet");
    let (_guard, handle, view) = open(cx, &world, world.programs(Ditto::Copies), Way { covered: true, ..Way::default() });
    assert!(boxes(cx, handle).is_empty(), "under a sheet it is not drawn");
    assert!(told(cx, &view).starts_with("image launch: asks (card waits)\n"), "a script is told that it waits");
    view.update(cx, |ws, cx| ws.set_update_covered(false, cx));
    assert!(boxes(cx, handle).contains_key("image-launch-card"), "the sheet is gone: the card comes");
}

#[gpui_kit::test]
fn a_pane_that_asks_the_person_something_keeps_the_card_back(cx: &mut TestAppContext) {
    let world = world("image-card-question");
    let (_guard, handle, view) = open(cx, &world, world.programs(Ditto::Copies), Way { asking: true, ..Way::default() });
    assert!(boxes(cx, handle).is_empty(), "the question comes first");
    view.update(cx, |ws, cx| {
        ws.panes[&1].terminal.update(cx, |term, _| term.status = None);
        cx.notify();
    });
    assert!(boxes(cx, handle).contains_key("image-launch-card"), "answered: the card is drawn");
}
