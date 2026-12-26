//! The first step of the update of a Mac (`image::stage`): the dmg is opened, its one app is copied out and the image is let go. The programs are stand-ins that the test writes (`hdiutil` puts the
//! files of a folder at the mount point and takes them away at the detach, `ditto` copies), so what is asked of them is read from a log, and what they refuse or leave half done is the test's own. Nothing
//! here opens a real image or touches `/Volumes`, and no program of the system is started.

#![cfg(unix)]

use super::image::{Programs, stage};
use super::kit::{Ditto, Hdiutil, ditto, hdiutil, image_with};
use super::{install_dir, staged};
use crate::testkit::scratch::fresh;
use std::path::{Path, PathBuf};
use std::time::Duration;

const VERSION: &str = "0.1.0-alpha.5";

/// A world for a test: a folder `base`, the data folder, the app that runs, the log, and the programs that are the stand-ins.
struct World {
    base: PathBuf,
    root: PathBuf,
    app: PathBuf,
    log: PathBuf,
    dmg: PathBuf,
}

fn world(name: &str, apps_in_image: &[&str]) -> World {
    let base = fresh(name);
    let (root, app, log) = (base.join("Library's Support").join("Cursio data"), base.join("Applications").join("Cursio.app"), base.join("log.txt"));
    let dmg = base.join("it's Cursio 5.dmg");
    image_with(&dmg, apps_in_image);
    World { base, root, app, log, dmg }
}

impl World {
    fn programs(&self, hdiutil_how: Hdiutil, ditto_how: Ditto) -> Programs {
        Programs {
            hdiutil: hdiutil(&self.base.join("hdiutil"), &self.log, hdiutil_how),
            ditto: ditto(&self.base.join("ditto"), &self.log, ditto_how),
            open: self.base.join("no-open"),
            sh: PathBuf::from("/bin/sh"),
            detach_pause: Duration::from_millis(1),
        }
    }

    fn stage(&self, programs: &Programs) -> Result<PathBuf, String> {
        stage(programs, &self.root, &self.app, VERSION, &self.dmg)
    }

    fn log(&self) -> Vec<String> {
        std::fs::read_to_string(&self.log).unwrap_or_default().lines().map(str::to_string).collect()
    }

    fn calls(&self, program: &str) -> Vec<String> {
        self.log().into_iter().filter(|line| line.starts_with(&format!("{program} "))).collect()
    }

    /// The names in the folder of the stage and in the install folder, which a try leaves nothing else in than what is meant.
    fn names_in(&self, folder: &Path) -> Vec<String> {
        crate::testkit::scratch::names_in(folder)
    }
}

#[test]
fn the_one_app_of_an_image_is_copied_out_under_the_name_of_the_app_that_runs_and_the_image_is_let_go() {
    // The app on the image is called otherwise than the one that runs (a build's name changed): the copy takes the name of the one that runs, so that the exchange puts a bundle of that name in its place.
    let world = world("mac-stage-good", &["Cursio Alpha.app"]);
    let programs = world.programs(Hdiutil { refuses: false, busy: 0 }, Ditto::Copies);
    let copy = world.stage(&programs).expect("the app is copied out");
    assert_eq!(Some(copy.clone()), staged(&world.root, &world.app, VERSION));
    assert_eq!(copy.file_name().unwrap(), "Cursio.app");
    assert_eq!(std::fs::read_to_string(copy.join("Contents").join("MacOS").join("cursio")).unwrap(), "the program of Cursio Alpha.app");
    assert_eq!(world.names_in(copy.parent().unwrap()), ["Cursio.app"], "nothing else is in the folder of the version: no link to Applications, no folder of the volume");
    assert_eq!(world.names_in(copy.parent().unwrap().parent().unwrap()), [VERSION], "the stage holds the one copy and nothing that a try left");

    // The image is opened the way the installer opens it: not in Finder, not for writing, not checked again, in a folder of Cursio's own and not in /Volumes.
    let attaches = world.calls("hdiutil attach");
    assert_eq!(attaches.len(), 1, "{attaches:?}");
    let mount = attaches[0].split(" -mountpoint ").nth(1).unwrap().split(&format!(" {}", world.dmg.display())).next().unwrap().to_string();
    assert!(attaches[0].starts_with("hdiutil attach -nobrowse -readonly -noverify -noautoopen -mountpoint "), "{}", attaches[0]);
    assert!(attaches[0].ends_with(&world.dmg.display().to_string()), "the dmg is the last word");
    assert!(Path::new(&mount).starts_with(install_dir(&world.root)) && !mount.starts_with("/Volumes"), "{mount}");
    let detaches = world.calls("hdiutil detach");
    assert_eq!(detaches, [format!("hdiutil detach {mount} -quiet")], "the image is let go once, as soon as the app is out");
    assert!(!Path::new(&mount).exists(), "the folder that the image was opened at is taken away");
    // The copy is made by ditto from the one app of the image into a folder that is not its name yet.
    let copies = world.calls("ditto");
    assert_eq!(copies.len(), 1);
    assert!(copies[0].starts_with(&format!("ditto {mount}/Cursio Alpha.app ")) && copies[0].contains("/.incoming-"), "{}", copies[0]);

    // A copy that is whole is not made again: the same call gives it, and no program is started.
    let before = world.log().len();
    assert_eq!(world.stage(&programs).unwrap(), copy);
    assert_eq!(world.log().len(), before);
}

#[test]
fn an_image_of_no_app_two_apps_or_only_a_link_is_refused_in_words_and_let_go() {
    // Every image of these tests holds a folder named `.hidden.app` and the folders of a volume: they are not counted, so `none` is an image that has nothing else.
    let cases: [(&str, &[&str], &str); 2] = [("mac-stage-none", &[], "no app in it"), ("mac-stage-two", &["Cursio.app", "Cursio Beta.app"], "more than one app")];
    for (name, apps, words) in cases {
        let world = world(name, apps);
        let programs = world.programs(Hdiutil { refuses: false, busy: 0 }, Ditto::Copies);
        let said = world.stage(&programs).unwrap_err();
        assert!(said.contains(words), "{name}: {said}");
        assert_eq!(world.calls("hdiutil detach").len(), 1, "{name}: the image is let go whatever was in it");
        assert!(world.calls("ditto").is_empty(), "{name}: nothing is copied from an image that is not one app");
        assert!(!staged(&world.root, &world.app, VERSION).unwrap().exists(), "{name}");
        assert!(world.names_in(&install_dir(&world.root)).iter().all(|name| name.starts_with("stage")), "{name}: no folder of a mount point is left");
    }
    // A link that has the name of an app is no app, whatever it points to.
    let world = world("mac-stage-link", &[]);
    let contents = PathBuf::from(format!("{}.contents", world.dmg.display()));
    std::os::unix::fs::symlink("/Applications/Safari.app", contents.join("Safari.app")).unwrap();
    let programs = world.programs(Hdiutil { refuses: false, busy: 0 }, Ditto::Copies);
    assert!(world.stage(&programs).unwrap_err().contains("no app in it"));
    assert!(world.calls("ditto").is_empty());
}

#[test]
fn an_image_that_will_not_open_leaves_nothing_and_says_what_the_system_said() {
    let world = world("mac-stage-refused", &["Cursio.app"]);
    let programs = world.programs(Hdiutil { refuses: true, busy: 0 }, Ditto::Copies);
    let said = world.stage(&programs).unwrap_err();
    assert!(said.contains("would not open as a disk image") && said.contains("no mountable file systems"), "{said}");
    assert!(world.calls("hdiutil detach").is_empty(), "an image that was not opened is not let go");
    assert!(world.calls("ditto").is_empty());
    assert!(!staged(&world.root, &world.app, VERSION).unwrap().exists());
    assert!(world.names_in(&install_dir(&world.root)).iter().all(|name| name == "stage"), "{:?}", world.names_in(&install_dir(&world.root)));
}

#[test]
fn a_full_disk_is_said_in_the_words_of_the_disk_and_a_copy_that_stopped_half_way_leaves_nothing() {
    for (name, how, words) in [("mac-stage-full", Ditto::Full, "the disk is full"), ("mac-stage-fails", Ditto::Fails, "could not be copied out of the disk image")] {
        let world = world(name, &["Cursio.app"]);
        let programs = world.programs(Hdiutil { refuses: false, busy: 0 }, how);
        let said = world.stage(&programs).unwrap_err();
        assert!(said.contains(words), "{name}: {said}");
        if how == Ditto::Fails {
            assert!(said.contains("Cannot get the real path"), "{name}: what the program said is told, {said}");
        }
        assert_eq!(world.calls("hdiutil detach").len(), 1, "{name}: the image is let go after a copy that failed");
        let copy = staged(&world.root, &world.app, VERSION).unwrap();
        assert!(!copy.exists() && !copy.parent().unwrap().exists(), "{name}: no half of an app is left under a name that says it is whole");
        let stage_folder = install_dir(&world.root).join("stage");
        assert!(world.names_in(&stage_folder).is_empty(), "{name}: {:?}", world.names_in(&stage_folder));
        assert!(!world.names_in(&install_dir(&world.root)).iter().any(|name| name.starts_with("mount-")), "{name}");
        // The next try meets nothing of this one.
        let mut again = programs.clone();
        again.ditto = ditto(&world.base.join("ditto-again"), &world.log, Ditto::Copies);
        assert!(world.stage(&again).is_ok(), "{name}: the next try is a clean one");
    }
}

#[test]
fn an_image_that_is_busy_is_let_go_after_a_few_tries_and_then_by_force() {
    let busy = world("mac-stage-busy", &["Cursio.app"]);
    let programs = busy.programs(Hdiutil { refuses: false, busy: 2 }, Ditto::Copies);
    assert!(busy.stage(&programs).is_ok(), "an image that stays a moment is no reason to stop");
    let detaches = busy.calls("hdiutil detach");
    assert_eq!(detaches.len(), 3, "{detaches:?}");
    assert!(detaches.iter().all(|line| !line.contains("-force")), "a busy image is first asked politely: {detaches:?}");

    let stuck = world("mac-stage-stuck", &["Cursio.app"]);
    let programs = stuck.programs(Hdiutil { refuses: false, busy: 99 }, Ditto::Copies);
    assert!(stuck.stage(&programs).is_ok(), "the copy is whole whether or not the image let go");
    let detaches = stuck.calls("hdiutil detach");
    assert_eq!(detaches.len(), 4, "three polite tries and one with force: {detaches:?}");
    assert!(detaches[3].ends_with("-quiet -force") && detaches[..3].iter().all(|line| !line.contains("-force")), "{detaches:?}");
}

#[test]
fn what_an_earlier_try_left_is_swept_and_what_the_install_keeps_is_not() {
    let world = world("mac-stage-sweep", &["Cursio.app"]);
    let install = install_dir(&world.root);
    // A try that was killed: a copy that was being made, a copy of another version, an image that is still opened at its folder (the stand-in detach takes the file away).
    std::fs::create_dir_all(install.join("stage").join(".incoming-1-1").join("Cursio.app")).unwrap();
    std::fs::create_dir_all(install.join("stage").join("0.1.0-alpha.3").join("Cursio.app")).unwrap();
    std::fs::create_dir_all(install.join("mount-9-9")).unwrap();
    std::fs::create_dir_all(install.join("mount-8-8")).unwrap();
    std::fs::write(install.join("mount-8-8").join("file"), b"still on the image").unwrap();
    // What the install keeps for the other steps: the way back, the marker of a start under way, the note of a start that did not come up.
    std::fs::create_dir_all(install.join("previous").join("Cursio.app")).unwrap();
    std::fs::write(install.join("previous").join("Cursio.app").join("keep"), b"the old build").unwrap();
    std::fs::write(install.join("pending"), b"0.1.0-alpha.5").unwrap();
    std::fs::write(install.join("stopped"), b"0.1.0-alpha.4\nwhy\n").unwrap();

    let programs = world.programs(Hdiutil { refuses: false, busy: 0 }, Ditto::Copies);
    world.stage(&programs).expect("staged");
    let mut names = world.names_in(&install);
    names.sort();
    assert_eq!(names, ["pending", "previous", "stage", "stopped"], "the sweep takes the stage and the mount points and nothing else");
    assert_eq!(world.names_in(&install.join("stage")), [VERSION], "the copy of another version and the half copy are gone");
    assert_eq!(std::fs::read(install.join("previous").join("Cursio.app").join("keep")).unwrap(), b"the old build");
    assert_eq!(std::fs::read(install.join("pending")).unwrap(), b"0.1.0-alpha.5");
    assert!(install.join("stopped").is_file());
    assert!(world.calls("hdiutil detach").len() >= 3, "the image that was still opened is let go before its folder is taken away");
}

#[test]
fn a_version_that_is_not_a_folder_a_data_folder_that_cannot_be_made_and_a_program_that_is_not_there_are_said_and_start_nothing() {
    let world = world("mac-stage-refusals", &["Cursio.app"]);
    let programs = world.programs(Hdiutil { refuses: false, busy: 0 }, Ditto::Copies);
    for version in ["../x", "", "a/b", ".."] {
        let said = stage(&programs, &world.root, &world.app, version, &world.dmg).unwrap_err();
        assert!(said.contains("not one that can be put in a folder"), "{version:?}: {said}");
    }
    assert!(world.log().is_empty(), "no program was started for a version that is no folder");
    assert!(!world.root.exists(), "nothing was made for it either");
    // A data folder that cannot be made: a file stands where its parent should be.
    let blocker = world.base.join("a-file");
    std::fs::write(&blocker, b"not a folder").unwrap();
    let said = stage(&programs, &blocker.join("data"), &world.app, VERSION, &world.dmg).unwrap_err();
    assert!(!said.is_empty() && !said.contains("os error"), "{said}");
    assert!(world.log().is_empty());
    // A program that is not there is named in the words.
    let mut missing = programs.clone();
    missing.hdiutil = world.base.join("not-installed");
    let said = world.stage(&missing).unwrap_err();
    assert!(said.contains("hdiutil") && !said.contains("os error"), "{said}");
    assert!(!staged(&world.root, &world.app, VERSION).unwrap().exists());
}

#[test]
fn a_window_that_finds_the_stage_held_by_another_says_so_when_it_has_waited_and_takes_nothing_away_from_it() {
    let world = world("mac-stage-held", &["Cursio.app"]);
    let programs = world.programs(Hdiutil { refuses: false, busy: 0 }, Ditto::Copies);
    std::fs::create_dir_all(install_dir(&world.root)).unwrap();
    // Another window is copying: its lock is held, and the folder it copies into stands in the stage.
    let theirs = crate::update_check::download::take(&install_dir(&world.root)).unwrap().expect("the lock is free");
    let their_folder = super::stage_dir(&world.root).join(".incoming-1-1");
    std::fs::create_dir_all(&their_folder).unwrap();
    let said = super::image::stage_waiting(&programs, &world.root, &world.app, VERSION, &world.dmg, Duration::ZERO).unwrap_err();
    assert!(said.contains("another window"), "{said}");
    assert!(their_folder.is_dir(), "the sweep of this window took away what the other one copies into");
    assert!(world.log().is_empty(), "no program was started while another window had the stage: {:?}", world.log());
    // Once the other window is done the same call makes the copy, and the lock is let go behind it.
    drop(theirs);
    let copy = world.stage(&programs).expect("the stage is free");
    assert!(copy.is_dir());
    assert!(!install_dir(&world.root).join(".lock").exists(), "the lock stays no longer than the call");
}

#[test]
fn a_window_that_waits_for_the_stage_takes_the_copy_that_the_other_window_made_and_starts_no_program() {
    let world = world("mac-stage-waits", &["Cursio.app"]);
    let programs = world.programs(Hdiutil { refuses: false, busy: 0 }, Ditto::Copies);
    std::fs::create_dir_all(install_dir(&world.root)).unwrap();
    let theirs = crate::update_check::download::take(&install_dir(&world.root)).unwrap().expect("the lock is free");
    let expected = staged(&world.root, &world.app, VERSION).unwrap();
    let whole = expected.clone();
    let other = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(150));
        // The other window ends well: its copy stands whole under its name, and then its lock goes.
        std::fs::create_dir_all(&whole).unwrap();
        drop(theirs);
    });
    let got = super::image::stage_waiting(&programs, &world.root, &world.app, VERSION, &world.dmg, Duration::from_secs(30)).expect("the copy of the other window");
    other.join().unwrap();
    assert_eq!(got, expected);
    assert!(world.log().is_empty(), "the copy that stood whole was taken, and no program was started: {:?}", world.log());
}

#[test]
fn failed_copy_then_check_exchange_rollback_and_retry_in_a_private_folder() {
    use super::kit::put_app;
    use super::swap::{replace_keeping, undo};
    use crate::win_install::says::Said;
    let mut world = world("mac-stage-restart-retry", &[]);
    let own = world.base.join("My Apps");
    world.app = own.join("Cursio.app");
    let other = world.base.join("Other Apps");
    let image = PathBuf::from(format!("{}.contents", world.dmg.display()));
    put_app(&own, "Cursio.app", "1.0", 1);
    put_app(&other, "Cursio.app", "1.0", 1);
    put_app(&image, "Cursio.app", VERSION, 1);
    let seal = |app: &Path| app.join("Contents/_CodeSignature/CodeResources");
    std::fs::create_dir_all(seal(&world.app).parent().unwrap()).unwrap();
    std::fs::write(seal(&world.app), b"original").unwrap();
    std::fs::create_dir_all(&world.root).unwrap();
    let data = world.root.join("threads");
    std::fs::write(&data, b"keep").unwrap();
    let programs = |how| world.programs(Hdiutil { refuses: false, busy: 0 }, how);
    assert!(world.stage(&programs(Ditto::Fails)).is_err());
    assert!(!staged(&world.root, &world.app, VERSION).unwrap().exists());
    let copy = world.stage(&programs(Ditto::Copies)).unwrap();
    assert!(super::check(&world.root, &world.app, VERSION, 1, |_| Err("interrupted".into())).is_err());
    assert!(!copy.exists());
    assert_eq!(std::fs::read(seal(&world.app)).unwrap(), b"original");
    assert!(!super::previous_dir(&world.root).exists());
    world.stage(&programs(Ditto::Copies)).unwrap();
    let checked = super::check(&world.root, &world.app, VERSION, 1, |_| Ok(Said { version: VERSION.into(), wire: 1 })).unwrap();
    let replaced = replace_keeping(&world.root, &world.app, &checked.version).unwrap();
    assert_eq!(std::fs::read(seal(&replaced.previous)).unwrap(), b"original");
    undo(&world.root, &world.app, VERSION, &replaced).unwrap();
    assert_eq!(std::fs::read(seal(&world.app)).unwrap(), b"original");
    assert_eq!(world.stage(&programs(Ditto::Fails)).unwrap(), copy);
    let again = replace_keeping(&world.root, &world.app, VERSION).unwrap();
    assert_eq!(std::fs::read(seal(&again.previous)).unwrap(), b"original");
    assert_eq!(std::fs::read(data).unwrap(), b"keep");
    assert!(other.join("Cursio.app/Contents/MacOS/cursio").is_file());
    assert!(!seal(&other.join("Cursio.app")).exists());
}
