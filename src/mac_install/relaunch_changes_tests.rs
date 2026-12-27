//! What the helper of an update (`relaunch`) finds when its new build did not come up and the disk is no longer as it left it: the stage that the new app goes back to was swept by another try, the new build wrote into
//! its own folder, the person moved the app away or put another copy in its place, or the folder of the app cannot be written to. The helper is the real `/bin/sh` running the real script. `open` is a stand-in of the
//! test's own that changes the disk once, as the first thing it does (the helper waits for the window to end and then opens the new app, so whatever changed, changed while it waited or while the new build ran) and
//! then says that the app cannot be opened. The `sh` that the helper is started with is a wrapper that runs the real one and writes how it ended, so that a test reads what the helper did when it has done it, and not
//! before. Nothing here opens an app, and every place is the test's own.

#![cfg(unix)]

use super::kit::sq;
use super::relaunch::spawn;
use super::{Programs, Replaced, note_file, pending_file, previous_of, staged};
use crate::testkit::scratch::fresh;
use crate::testkit::stage::executable;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const VERSION: &str = "0.1.0-alpha.5";
const PUT_BACK: &str = "the new build did not start, so the old one was put back";

/// What changes on the disk between the new app being put in its place and the helper putting the old one back.
#[derive(Clone, Copy, PartialEq)]
enum Change {
    /// Nothing: what every other case is set against.
    Nothing,
    /// Another try of an update swept the stage (`image::sweep` takes every stage away), the folder that the new app is to go back to with it.
    StageSwept,
    /// The new build wrote into its own folder before it stopped: the same app, changed inside.
    WroteInside,
    /// The person moved the app to another place.
    AppMoved,
    /// The person put another copy in the place of the app (a newer one, built or downloaded by hand), and the app that was there is where they put it.
    AnotherCopy,
    /// The folder that holds the app can no longer be written to.
    FolderLocked,
    ProgramReplaced,
    BackupMoved,
    AsideOccupied,
    ResourcesReplaced,
    LaterAttempt,
}

struct World {
    base: PathBuf,
    root: PathBuf,
    app: PathBuf,
    /// Where the person put the app that was moved away.
    moved: PathBuf,
    /// Where the new app goes back to.
    aside: PathBuf,
    previous: PathBuf,
    log: PathBuf,
    done: PathBuf,
}

/// Puts a hand back on a folder that a test made unwritable, so that the test's own folder can be taken away whatever the test found.
struct Unlock(PathBuf);

impl Drop for Unlock {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt as _;
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
    }
}

/// The state that `replace` leaves: the new app in the place (its file says `new`), the old one in the way back (`old`), the folder of the stage that the new app goes back to. Every place has a space and a quote in it.
fn world(name: &str) -> World {
    let base = fresh(name);
    let app = base.join("Mac's Apps").join("Cursio's.app");
    let root = base.join("Data folder's");
    let previous = previous_of(&root, &app).unwrap();
    for (place, who) in [(&app, "new"), (&previous, "old")] {
        let contents = place.join("Contents");
        std::fs::create_dir_all(contents.join("MacOS")).unwrap();
        std::fs::write(contents.join("Info.plist"), "<plist><dict/></plist>").unwrap();
        std::fs::write(contents.join("MacOS/cursio"), who).unwrap();
        std::fs::write(place.join("Contents").join("who"), who).unwrap();
    }
    let aside = staged(&root, &app, VERSION).unwrap();
    std::fs::create_dir_all(aside.parent().unwrap()).unwrap();
    World { moved: base.join("Somewhere else").join("Cursio's.app"), log: base.join("log.txt"), done: base.join("done.txt"), base, root, app, aside, previous }
}

fn who(app: &Path) -> String {
    std::fs::read_to_string(app.join("Contents").join("who")).unwrap_or_else(|_| "gone".to_string())
}

impl World {
    /// The commands that the stand-in `open` runs the first time it is asked for something.
    fn commands(&self, change: Change) -> String {
        let (app, moved, parent) = (sq(&self.app), sq(&self.moved), sq(self.app.parent().unwrap()));
        match change {
            Change::Nothing => "true".to_string(),
            Change::StageSwept => format!("rm -rf {}", sq(self.aside.parent().unwrap())),
            Change::WroteInside => format!("printf 'new, and it wrote here' > {}", sq(&self.app.join("Contents").join("who"))),
            Change::AppMoved => format!("mkdir -p {} && mv {app} {moved}", sq(self.moved.parent().unwrap())),
            Change::AnotherCopy => format!(
                "mkdir -p {} && mv {app} {moved} && mkdir -p {app}/Contents && printf newer > {app}/Contents/who",
                sq(self.moved.parent().unwrap())
            ),
            Change::AsideOccupied => format!("mkdir -p {} && printf other > {}/owner", sq(&self.aside), sq(&self.aside)),
            Change::ResourcesReplaced => {
                let seal = sq(&self.app.join("Contents/_CodeSignature/CodeResources"));
                format!("mv {seal} {seal}.original && cp {seal}.original {seal}")
            }
            Change::LaterAttempt => format!("printf later > {}", sq(&pending_file(&self.root))),
            Change::ProgramReplaced => {
                let program = sq(&self.app.join("Contents/MacOS/cursio"));
                format!("mv {program} {program}.saved && printf later > {program}")
            }
            Change::BackupMoved => format!("mkdir -p {} && mv {} {moved}", sq(self.moved.parent().unwrap()), sq(&self.previous)),
            Change::FolderLocked => format!("chmod a-w {parent}"),
        }
    }

    /// The programs of the helper: `open` logs, changes the disk the first time, and cannot open the app; `sh` is the real one, behind a wrapper that writes its exit status when it ends.
    fn programs(&self, change: Change) -> Programs {
        let (log, once) = (sq(&self.log), sq(&self.base.join("changed")));
        let open = format!("#!/bin/sh\necho \"open $*\" >> {log}\nif [ ! -e {once} ]; then : > {once}; {}; exit 1; fi\nexit 0\n", self.commands(change));
        Programs {
            hdiutil: self.base.join("no-hdiutil"),
            ditto: self.base.join("no-ditto"),
            open: executable(&self.base.join("open"), open),
            sh: executable(&self.base.join("sh"), format!("#!/bin/sh\n/bin/sh \"$@\"\necho $? > {}\n", sq(&self.done))),
            detach_pause: Duration::from_millis(1),
        }
    }

    /// Starts the helper for a window that has ended, and waits, as long as a slow Mac needs, until it has: how it ended.
    fn run(&self, change: Change) -> String {
        let mut window = std::process::Command::new("/usr/bin/true").spawn().expect("a program that ends");
        let pid = window.id();
        window.wait().unwrap();
        let replaced = Replaced { previous: self.previous.clone() };
        spawn(&self.programs(change), pid, &self.root, &self.app, VERSION, &replaced, 30).expect("the helper starts");
        let until = Instant::now() + Duration::from_secs(60);
        while !std::fs::read_to_string(&self.done).is_ok_and(|text| text.ends_with('\n')) && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        std::fs::read_to_string(&self.done).unwrap_or_default().trim().to_string()
    }

    fn opens(&self) -> usize {
        std::fs::read_to_string(&self.log).map(|text| text.lines().count()).unwrap_or(0)
    }

    fn note(&self) -> Option<String> {
        std::fs::read_to_string(note_file(&self.root)).ok()
    }

    /// Nothing was moved and nothing was told: what the helper leaves where it must not touch the disk.
    fn left_alone(&self, app: &str, moved: &str) {
        assert_eq!((who(&self.app), who(&self.moved)), (app.to_string(), moved.to_string()), "the app, and the one that was moved");
        assert_eq!(who(&self.previous), "old", "the way back stays where it was kept");
        assert!(!self.aside.exists(), "nothing was put aside in the stage");
        assert_eq!(self.note(), None, "no note says that the old app was put back: it was not");
        assert!(!pending_file(&self.root).exists(), "the marker does not outlive the start");
        assert_eq!(self.opens(), 1, "nothing is opened after the new app that could not be: the old app was not put back");
    }

    /// The old app is back in the place, the new one is in its stage, and the note says so.
    fn put_back(&self, new: &str) {
        assert_eq!((who(&self.app), who(&self.aside)), ("old".to_string(), new.to_string()), "the old app is back, the new one is in its stage");
        assert_eq!(self.note(), Some(format!("{VERSION}\n{PUT_BACK}\n{}\n", super::relaunch::build_id(&self.app).unwrap())));
        assert!(!pending_file(&self.root).exists(), "the marker does not outlive the start");
        assert!(!self.previous.exists(), "the way back is the app again");
        assert_eq!(self.opens(), 2, "the new app, which could not be opened, and then the old one in its place");
    }
}

#[test]
fn a_new_build_that_cannot_be_opened_is_put_back_by_the_old_app_when_nothing_changed() {
    let world = world("mac-relaunch-changes-nothing");
    assert_eq!(world.run(Change::Nothing), "0");
    world.put_back("new");
}

/// A stage that another try swept while the helper waited had no folder for the failed build: the move failed, the build that did not start stayed in the place of the app, the old one stayed in the way back,
/// and no note said anything. The helper makes the folder again.
#[test]
fn a_stage_that_was_swept_while_the_helper_waited_is_made_again_for_the_build_that_did_not_start() {
    let world = world("mac-relaunch-changes-swept");
    assert_eq!(world.run(Change::StageSwept), "0", "the helper does what it is for");
    world.put_back("new");
}

/// The same app, changed inside by the build that ran, is still the app that the helper put in place: it is put back as it is, with what the build wrote in it.
#[test]
fn an_app_that_the_new_build_wrote_into_is_still_the_new_app_and_is_put_back_with_what_it_wrote() {
    let world = world("mac-relaunch-changes-inside");
    assert_eq!(world.run(Change::WroteInside), "0");
    world.put_back("new, and it wrote here");
}

/// Another copy in the place of the new app was moved into the stage as if it were the build that did not start, a note said that the old app was put back, and the person's copy was swept at the next try.
/// It is theirs: nothing is moved, nothing is told, and the way back stays where it was.
#[test]
fn another_copy_that_was_put_in_the_place_of_the_new_app_is_left_where_it_is_and_nothing_is_claimed() {
    let world = world("mac-relaunch-changes-another");
    assert_eq!(world.run(Change::AnotherCopy), "0");
    world.left_alone("newer", "new");
}

/// An app that was moved away leaves the place empty: the helper puts nothing there and says nothing false; both apps are where they are, and the old one is still the way back.
#[test]
fn an_app_that_was_moved_away_is_left_where_the_person_put_it_and_the_old_one_stays_the_way_back() {
    let world = world("mac-relaunch-changes-moved");
    assert_eq!(world.run(Change::AppMoved), "0");
    world.left_alone("gone", "new");
}

/// A folder that cannot be written to cannot have the app taken out of it: the move fails, and the helper leaves both apps as they are and claims nothing (the card of the old build that is started again by a
/// person finds the way back, and `recovery` offers the old app where starts fail).
#[test]
fn a_folder_that_cannot_be_written_to_leaves_both_apps_where_they_are_and_claims_nothing() {
    // SAFETY: `geteuid` only reads the number of the user of this process.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let world = world("mac-relaunch-changes-locked");
    let _unlock = Unlock(world.app.parent().unwrap().to_path_buf());
    assert_eq!(world.run(Change::FolderLocked), "1", "the move that could not be made ends the helper");
    assert_eq!((who(&world.app), who(&world.previous)), ("new".to_string(), "old".to_string()));
    assert!(!world.aside.exists());
    assert_eq!(world.note(), None);
    assert!(!pending_file(&world.root).exists());
    assert_eq!(world.opens(), 1);
}

#[test]
fn a_missing_backup_never_leaves_the_install_path_empty() {
    let world = world("mac-backup-moved");
    assert_eq!(world.run(Change::BackupMoved), "0");
    assert_eq!(who(&world.app), "new");
    assert_eq!(who(&world.moved), "old");
    assert!(!world.aside.exists());
    assert_eq!(world.note(), None);
    assert_eq!(world.opens(), 1);
}

#[test]
fn the_helper_of_an_earlier_try_leaves_the_later_marker_and_both_apps_alone() {
    let world = world("mac-relaunch-later-marker");
    assert_eq!(world.run(Change::LaterAttempt), "0");
    assert_eq!(std::fs::read_to_string(pending_file(&world.root)).unwrap(), "later");
    assert_eq!(who(&world.app), "new");
    assert_eq!(who(&world.previous), "old");
    assert_eq!(world.note(), None);
    assert_eq!(world.opens(), 1);
}

#[test]
fn replacing_the_executable_inside_the_same_bundle_cancels_rollback() {
    let world = world("mac-relaunch-changes-program");
    assert_eq!(world.run(Change::ProgramReplaced), "0");
    world.left_alone("new", "gone");
    assert_eq!(std::fs::read(world.app.join("Contents/MacOS/cursio")).unwrap(), b"later");
}

#[test]
fn an_occupied_stage_does_not_block_recovery_or_take_the_other_copy() {
    let world = world("mac-relaunch-busy-slot");
    let held = super::held_of(&world.root, VERSION).unwrap().join(world.app.file_name().unwrap());
    std::fs::create_dir_all(&held).unwrap();
    assert_eq!(world.run(Change::AsideOccupied), "0");
    assert_eq!(who(&world.app), "old");
    assert_eq!(std::fs::read(world.aside.join("owner")).unwrap(), b"other");
    assert!(super::relaunch::note_for(&world.root, || Some(world.app.clone())).is_some());
    assert!(world.previous.is_dir());
    assert!(!held.exists());
    assert!(super::prepare_sweep(&world.root).is_ok());
    assert_eq!(world.opens(), 2);
    assert!(!pending_file(&world.root).exists());
}

#[test]
fn replacing_the_manifest_during_launch_revokes_the_helpers_authority_to_move_the_copy() {
    let world = world("mac-relaunch-resource-change");
    let seal = world.app.join("Contents/_CodeSignature/CodeResources");
    std::fs::create_dir_all(seal.parent().unwrap()).unwrap();
    std::fs::write(&seal, b"sealed resources").unwrap();
    assert_eq!(world.run(Change::ResourcesReplaced), "0");
    world.left_alone("new", "gone");
    assert_eq!(std::fs::read(seal).unwrap(), b"sealed resources");
}
