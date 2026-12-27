//! The move that a person confirmed (`place::carry_out`): this Cursio is copied out of the image into Applications, whole or not at all. Every refusal is proved to leave the app on the image, the app that stood at
//! the target and the person's own folders as they were, and every fact that the offer read is proved to be read again at the moment it matters: a name that was taken after the person was asked, an app swapped for
//! another, a version that changed, an image that was ejected, a folder that cannot be written, an app that is open, a cancel, a copy that failed or said another version, a stage that another window holds.
//! The programs are stand-ins (`ditto` copies, or is slow, or fails), the apps are made by `kit::put_app`, and the places are scratch folders: nothing here touches `/Applications` or the person's home.

#![cfg(unix)]

use super::IDENTIFIER;
use super::image::Programs;
use super::kit::{Ditto, ditto, put_app};
use super::offer::{Plan, System};
use super::offer_tests::Stand;
use super::place::{Agreed, Outside, Placed, Stop, app_in_use, carry_out};
use super::standing::read;
use super::standing_tests::{World, app, world};
use super::{install_dir, previous_of, stage_dir, staged};
use crate::testkit::scratch::{fresh, names_in};
use crate::testkit::stage::executable;
use crate::win_install::says::{self, Language, Said};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

const VERSION: &str = "0.1.0-alpha.5";
const OLD: &str = "0.1.0-alpha.4";
const WIRE: u32 = 7;

/// The world of a test: the places of `standing_tests::World` (with a whole app on the image that answers as a build does), Cursio's own folder with a space and a quote in its name, and the cancel.
struct Rig {
    world: World,
    root: PathBuf,
    log: PathBuf,
    cancel: AtomicBool,
}

fn rig(name: &str) -> Rig {
    let world = world(name, VERSION);
    put_app(&world.base.join("Volumes").join("Cursio"), "Cursio.app", VERSION, WIRE);
    Rig { root: world.base.join("Library's Support").join("Cursio data"), log: world.base.join("log.txt"), cancel: AtomicBool::new(false), world }
}

impl Rig {
    fn programs(&self, how: Ditto) -> Programs {
        Programs {
            hdiutil: self.world.base.join("no-hdiutil"),
            ditto: ditto(&self.world.base.join("ditto"), &self.log, how),
            open: self.world.base.join("no-open"),
            sh: PathBuf::from("/bin/sh"),
            detach_pause: Duration::from_millis(1),
        }
    }

    /// What the offer would have read: this Cursio, the name in `folder`, and the app at that name when `replaces` is told.
    fn plan(&self, folder: &Path, replaces: bool) -> Plan {
        let target = folder.join("Cursio.app");
        Plan { source: read(&self.world.image_app), replaces: replaces.then(|| read(&target)), target }
    }

    /// A move with the stand-in programs of `programs`, the answers about places of `places`, and `in_use` and `ask` as given.
    fn go_with(&self, plan: &Plan, agreed: Agreed, programs: &Programs, places: &dyn super::offer::Places, in_use: &dyn Fn(&Path) -> bool, ask: &dyn Fn(&Path) -> Result<Said, String>) -> Result<Placed, Stop> {
        let out = Outside { programs, root: &self.root, places, in_use, ours: WIRE, ask, cancel: &self.cancel, wait: Duration::from_millis(100) };
        carry_out(&out, plan, agreed)
    }

    /// The plain move: a `ditto` that copies, places that can all be written, no app open, and the program of the copy asked for real.
    fn go(&self, plan: &Plan, agreed: Agreed) -> Result<Placed, Stop> {
        self.go_with(plan, agreed, &self.programs(Ditto::Copies), &Stand::default(), &|_| false, &|program| says::ask(program))
    }

    fn version_at(&self, app: &Path) -> Option<String> {
        read(app).version
    }

    /// Nothing was begun: Cursio's own folder was not even made.
    fn assert_nothing_begun(&self) {
        assert!(!self.root.exists(), "a refused move makes no folder: {:?}", names_in(&self.root));
    }

    /// Nothing is left in the stage: no copy, no half copy, no folder of a try.
    fn assert_stage_empty(&self) {
        assert!(names_in(&stage_dir(&self.root)).is_empty(), "the stage holds {:?}", names_in(&stage_dir(&self.root)));
    }
}

#[test]
fn a_free_name_is_taken_by_a_whole_copy_and_the_image_is_left_as_it_was() {
    let rig = rig("place_fresh");
    let target = rig.world.system.join("Cursio.app");
    let before = read(&rig.world.image_app);
    let placed = rig.go(&rig.plan(&rig.world.system, false), Agreed::Put).expect("the copy is put in place");
    assert_eq!(placed.app, target);
    assert_eq!(placed.kept, None, "nothing was replaced");
    assert_eq!((placed.checked.version.as_str(), placed.checked.language), (VERSION, Language::Same));
    let now = read(&target);
    assert_eq!((now.identifier.as_deref(), now.version.as_deref()), (Some(IDENTIFIER), Some(VERSION)));
    assert!(target.join("Contents").join("MacOS").join("cursio").is_file());
    assert_eq!(read(&rig.world.image_app), before, "the app on the image is as it was");
    assert!(!staged(&rig.root, &target, VERSION).unwrap().exists(), "the copy is not in the stage any more: it is the app");
    assert_eq!(names_in(&rig.root), ["updates"], "nothing is written in Cursio's own folder but the folder of the copies: no setting, no project, no history");
    assert_eq!(names_in(&rig.world.home), ["Applications"], "nothing is written in the person's home but the folder of apps");
}

#[test]
fn a_replacement_that_was_not_agreed_to_by_itself_is_refused_before_anything_is_read_or_written() {
    let rig = rig("place_not_agreed");
    put_app(&rig.world.system, "Cursio.app", OLD, WIRE);
    let plan = rig.plan(&rig.world.system, true);
    assert_eq!(rig.go(&plan, Agreed::Put).unwrap_err(), Stop::NotAgreed);
    assert_eq!(rig.version_at(&plan.target).as_deref(), Some(OLD));
    rig.assert_nothing_begun();
}

#[test]
fn an_agreed_replacement_keeps_the_old_app_for_a_way_back() {
    let rig = rig("place_replace");
    put_app(&rig.world.system, "Cursio.app", OLD, WIRE);
    let plan = rig.plan(&rig.world.system, true);
    let placed = rig.go(&plan, Agreed::Replace).expect("the old app is replaced");
    assert_eq!(rig.version_at(&plan.target).as_deref(), Some(VERSION));
    let kept = placed.kept.expect("the old app is kept");
    assert_eq!(Some(kept.clone()), previous_of(&rig.root, &plan.target));
    assert_eq!(rig.version_at(&kept).as_deref(), Some(OLD), "the old app is whole, in the place that an update keeps its way back in");
    assert!(!staged(&rig.root, &plan.target, VERSION).unwrap().exists());
    assert_eq!(names_in(&rig.world.system), ["Cursio.app"], "nothing else was left in Applications: no aside, no incoming folder");
}

#[test]
fn an_old_app_that_could_not_be_moved_to_where_the_way_back_is_kept_stays_in_the_stage_and_is_told() {
    // An account that can write everywhere takes away what this test makes it unable to take away, so there is nothing to show.
    // SAFETY: `geteuid` only reads the account's number.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    use std::os::unix::fs::PermissionsExt as _;
    let rig = rig("place_way_back_stuck");
    put_app(&rig.world.system, "Cursio.app", OLD, WIRE);
    let plan = rig.plan(&rig.world.system, true);
    // What the update before this one kept has a part that cannot be taken away (a folder that cannot be written, with a file in it), so the old app cannot be moved to the name that it is kept under.
    let held = previous_of(&rig.root, &plan.target).unwrap().join("Contents").join("held");
    std::fs::create_dir_all(&held).unwrap();
    std::fs::write(held.join("file"), "kept by an earlier update").unwrap();
    std::fs::set_permissions(&held, std::fs::Permissions::from_mode(0o555)).unwrap();
    let placed = rig.go(&plan, Agreed::Replace);
    std::fs::set_permissions(&held, std::fs::Permissions::from_mode(0o755)).unwrap();
    let placed = placed.expect("the new app is in place all the same");
    assert_eq!(rig.version_at(&plan.target).as_deref(), Some(VERSION));
    let kept = placed.kept.expect("the old app is told where it is");
    assert_eq!(rig.version_at(&kept).as_deref(), Some(OLD), "the old app is whole where it is told to be: it is the way back, and the folder of the copy did not take it away");
}

#[test]
fn a_name_that_was_taken_after_the_offer_is_left_as_it_is() {
    let rig = rig("place_taken_later");
    let plan = rig.plan(&rig.world.system, false);
    // After the person was asked, an app of another maker was put at the name.
    app(&rig.world.system, "Cursio.app", "com.example.other", Some("1.0"));
    assert_eq!(rig.go(&plan, Agreed::Put).unwrap_err(), Stop::TargetChanged(plan.target.clone()));
    assert_eq!(read(&plan.target).identifier.as_deref(), Some("com.example.other"), "what is there is not touched");
    rig.assert_nothing_begun();
}

#[test]
fn an_installed_app_that_was_swapped_for_another_after_the_offer_is_not_replaced() {
    let rig = rig("place_swapped");
    put_app(&rig.world.system, "Cursio.app", OLD, WIRE);
    let plan = rig.plan(&rig.world.system, true);
    // The installed app is moved aside, and another with the same name and the same version is put in its place: the name and the version are as they were, the folder is another.
    let aside = rig.world.system.join("aside.app");
    std::fs::rename(&plan.target, &aside).unwrap();
    put_app(&rig.world.system, "Cursio.app", OLD, WIRE);
    assert_eq!(rig.go(&plan, Agreed::Replace).unwrap_err(), Stop::TargetChanged(plan.target.clone()));
    assert_eq!(rig.version_at(&plan.target).as_deref(), Some(OLD));
    assert_eq!(rig.version_at(&aside).as_deref(), Some(OLD));
    rig.assert_nothing_begun();
}

#[test]
fn an_installed_app_whose_version_changed_after_the_offer_is_not_replaced() {
    let rig = rig("place_version_changed");
    put_app(&rig.world.system, "Cursio.app", OLD, WIRE);
    let plan = rig.plan(&rig.world.system, true);
    put_app(&rig.world.system, "Cursio.app", "0.1.0-alpha.9", WIRE);
    assert_eq!(rig.go(&plan, Agreed::Replace).unwrap_err(), Stop::TargetChanged(plan.target.clone()));
    assert_eq!(rig.version_at(&plan.target).as_deref(), Some("0.1.0-alpha.9"), "the newer app that the person has now is not touched");
    rig.assert_nothing_begun();
}

#[test]
fn an_installed_app_that_went_away_after_the_offer_is_not_made_again_under_a_replacement() {
    let rig = rig("place_went_away");
    put_app(&rig.world.system, "Cursio.app", OLD, WIRE);
    let plan = rig.plan(&rig.world.system, true);
    std::fs::remove_dir_all(&plan.target).unwrap();
    assert_eq!(rig.go(&plan, Agreed::Replace).unwrap_err(), Stop::TargetChanged(plan.target.clone()));
    assert!(!plan.target.exists());
    rig.assert_nothing_begun();
}

#[test]
fn an_image_that_was_ejected_after_the_offer_leaves_nothing_to_copy() {
    let rig = rig("place_ejected");
    let plan = rig.plan(&rig.world.system, false);
    std::fs::remove_dir_all(&rig.world.image_app).unwrap();
    assert_eq!(rig.go(&plan, Agreed::Put).unwrap_err(), Stop::SourceChanged);
    assert!(!rig.world.system.join("Cursio.app").exists());
    rig.assert_nothing_begun();
}

#[test]
fn an_app_on_the_image_that_was_swapped_for_another_is_not_the_one_that_was_offered() {
    let rig = rig("place_source_swapped");
    let plan = rig.plan(&rig.world.system, false);
    let volume = rig.world.base.join("Volumes").join("Cursio");
    std::fs::rename(&rig.world.image_app, volume.join("aside.app")).unwrap();
    put_app(&volume, "Cursio.app", VERSION, WIRE);
    assert_eq!(rig.go(&plan, Agreed::Put).unwrap_err(), Stop::SourceChanged);
    rig.assert_nothing_begun();
}

#[test]
fn a_folder_that_cannot_be_written_is_refused_before_a_byte_is_copied() {
    let rig = rig("place_read_only");
    let plan = rig.plan(&rig.world.system, false);
    let stand = Stand { read_only: vec![rig.world.system.clone()], ..Stand::default() };
    let programs = rig.programs(Ditto::Copies);
    let said = rig.go_with(&plan, Agreed::Put, &programs, &stand, &|_| false, &|program| says::ask(program)).unwrap_err();
    assert_eq!(said, Stop::ReadOnly(rig.world.system.clone()));
    assert!(!rig.log.exists(), "ditto was not started");
    assert!(names_in(&rig.world.system).is_empty());
    rig.assert_nothing_begun();
}

#[test]
fn a_real_folder_with_no_right_to_write_is_told_the_same_and_stays_as_it_was() {
    // The answers of this computer, on a folder whose mode is taken away. Not meaningful for an account that can write everywhere.
    // SAFETY: `geteuid` only reads the account's number.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    use std::os::unix::fs::PermissionsExt as _;
    let rig = rig("place_real_read_only");
    let plan = rig.plan(&rig.world.system, false);
    std::fs::set_permissions(&rig.world.system, std::fs::Permissions::from_mode(0o555)).unwrap();
    let places = System { root: &rig.root };
    let said = rig.go_with(&plan, Agreed::Put, &rig.programs(Ditto::Copies), &places, &|_| false, &|program| says::ask(program));
    std::fs::set_permissions(&rig.world.system, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(said.unwrap_err(), Stop::ReadOnly(rig.world.system.clone()));
    assert!(names_in(&rig.world.system).is_empty());
}

#[test]
fn an_app_that_is_open_is_not_replaced_under_its_window() {
    let rig = rig("place_in_use");
    put_app(&rig.world.system, "Cursio.app", OLD, WIRE);
    let plan = rig.plan(&rig.world.system, true);
    let target = plan.target.clone();
    let open = move |app: &Path| app == target;
    let said = rig.go_with(&plan, Agreed::Replace, &rig.programs(Ditto::Copies), &Stand::default(), &open, &|program| says::ask(program)).unwrap_err();
    assert_eq!(said, Stop::InUse(plan.target.clone()));
    assert_eq!(rig.version_at(&plan.target).as_deref(), Some(OLD));
    rig.assert_nothing_begun();
}

#[test]
fn an_app_of_another_account_is_not_replaced() {
    let rig = rig("place_not_yours");
    put_app(&rig.world.system, "Cursio.app", OLD, WIRE);
    let plan = rig.plan(&rig.world.system, true);
    let stand = Stand { not_mine: vec![plan.target.clone()], ..Stand::default() };
    let said = rig.go_with(&plan, Agreed::Replace, &rig.programs(Ditto::Copies), &stand, &|_| false, &|program| says::ask(program)).unwrap_err();
    assert_eq!(said, Stop::NotYours(plan.target.clone()));
    assert_eq!(rig.version_at(&plan.target).as_deref(), Some(OLD));
    rig.assert_nothing_begun();
}

#[test]
fn a_folder_on_another_disk_is_refused() {
    let rig = rig("place_other_disk");
    let plan = rig.plan(&rig.world.system, false);
    let stand = Stand { other_disk: vec![rig.world.system.clone()], ..Stand::default() };
    let said = rig.go_with(&plan, Agreed::Put, &rig.programs(Ditto::Copies), &stand, &|_| false, &|program| says::ask(program)).unwrap_err();
    assert_eq!(said, Stop::OtherDisk(rig.world.system.clone()));
    rig.assert_nothing_begun();
}

#[test]
fn a_cancel_before_the_copy_changes_nothing() {
    let rig = rig("place_cancel_before");
    rig.cancel.store(true, Ordering::SeqCst);
    assert_eq!(rig.go(&rig.plan(&rig.world.system, false), Agreed::Put).unwrap_err(), Stop::Cancelled);
    assert!(names_in(&rig.world.system).is_empty());
    rig.assert_nothing_begun();
}

#[test]
fn a_cancel_during_the_copy_stops_it_and_takes_the_half_copy_away() {
    let rig = rig("place_cancel_during");
    let plan = rig.plan(&rig.world.system, false);
    // A `ditto` that writes some of the copy and then takes its time; `exec` so that the program that the cancel stops is the one that sleeps.
    let slow = executable(&rig.world.base.join("slow-ditto"), "#!/bin/sh\nmkdir -p \"$2\"\necho half > \"$2/half\"\nexec sleep 30\n");
    let programs = Programs { ditto: slow, ..rig.programs(Ditto::Copies) };
    let begun = Instant::now();
    let said = std::thread::scope(|scope| {
        scope.spawn(|| {
            std::thread::sleep(Duration::from_millis(400));
            rig.cancel.store(true, Ordering::SeqCst);
        });
        rig.go_with(&plan, Agreed::Put, &programs, &Stand::default(), &|_| false, &|program| says::ask(program))
    });
    assert_eq!(said.unwrap_err(), Stop::Cancelled);
    assert!(begun.elapsed() < crate::testkit::slack_for(Duration::from_secs(20)), "the cancel stopped the program, which would have taken thirty seconds");
    assert!(!plan.target.exists(), "nothing was put in the place");
    assert!(names_in(&rig.world.system).is_empty());
    rig.assert_stage_empty();
}

#[test]
fn a_copy_that_runs_out_of_disk_is_told_in_plain_words_and_leaves_no_half_copy() {
    let rig = rig("place_full");
    let plan = rig.plan(&rig.world.system, false);
    let programs = rig.programs(Ditto::Full);
    let said = rig.go_with(&plan, Agreed::Put, &programs, &Stand::default(), &|_| false, &|program| says::ask(program)).unwrap_err();
    assert_eq!(said, Stop::Failed("the disk is full".to_string()));
    assert!(!plan.target.exists());
    rig.assert_stage_empty();
}

#[test]
fn a_copy_that_fails_for_another_reason_says_what_the_program_said() {
    let rig = rig("place_fails");
    let plan = rig.plan(&rig.world.system, false);
    let programs = rig.programs(Ditto::Fails);
    let Err(Stop::Failed(words)) = rig.go_with(&plan, Agreed::Put, &programs, &Stand::default(), &|_| false, &|program| says::ask(program)) else {
        panic!("the copy was to fail");
    };
    assert!(words.contains("could not be copied") && words.contains("Cannot get the real path"), "{words}");
    assert!(!plan.target.exists());
    rig.assert_stage_empty();
}

#[test]
fn a_stage_that_another_window_holds_is_told_as_busy_and_is_left_alone() {
    let rig = rig("place_busy");
    let plan = rig.plan(&rig.world.system, false);
    let _held = crate::update_check::download::take(&install_dir(&rig.root)).unwrap().expect("this test takes the stage first");
    assert_eq!(rig.go(&plan, Agreed::Put).unwrap_err(), Stop::Busy);
    assert!(install_dir(&rig.root).join(".lock").exists(), "the lock of the other window is not taken away");
    assert!(!plan.target.exists());
}

#[test]
fn a_copy_that_says_it_is_another_version_is_taken_away_before_it_is_put_anywhere() {
    let rig = rig("place_other_version");
    let plan = rig.plan(&rig.world.system, false);
    let said = rig.go_with(&plan, Agreed::Put, &rig.programs(Ditto::Copies), &Stand::default(), &|_| false, &|_| Ok(Said { version: "0.9.9".to_string(), wire: WIRE })).unwrap_err();
    let Stop::Failed(words) = said else { panic!("the copy was refused") };
    assert!(words.contains("0.9.9"), "{words}");
    assert!(!plan.target.exists());
    assert!(!staged(&rig.root, &plan.target, VERSION).unwrap().exists());
}

#[test]
fn a_language_that_is_not_ours_is_told_and_the_move_still_stands() {
    let rig = rig("place_other_language");
    let plan = rig.plan(&rig.world.system, false);
    let placed = rig.go_with(&plan, Agreed::Put, &rig.programs(Ditto::Copies), &Stand::default(), &|_| false, &|_| Ok(Said { version: VERSION.to_string(), wire: WIRE + 1 })).expect("the copy is put in place");
    assert_eq!(placed.checked.language, Language::Another { theirs: WIRE + 1 }, "the window decides what to do with panes that run: the move itself ends none");
}

#[test]
fn the_last_running_check_cannot_authorise_a_different_target_of_the_same_version() {
    let rig = rig("place_changed_at_commit");
    put_app(&rig.world.system, "Cursio.app", OLD, WIRE);
    let plan = rig.plan(&rig.world.system, true);
    let answered = AtomicBool::new(false);
    let ask = |_: &Path| {
        answered.store(true, Ordering::SeqCst);
        Ok(Said { version: VERSION.into(), wire: WIRE })
    };
    let moved = rig.world.base.join("saved.app");
    let in_use = |target: &Path| {
        if answered.swap(false, Ordering::SeqCst) {
            std::fs::rename(target, &moved).unwrap();
            put_app(&rig.world.system, "Cursio.app", OLD, WIRE);
        }
        false
    };
    let result = rig.go_with(&plan, Agreed::Replace, &rig.programs(Ditto::Copies), &Stand::default(), &in_use, &ask);
    assert_eq!(result.unwrap_err(), Stop::TargetChanged(plan.target.clone()));
    assert_eq!(read(&moved).file, plan.replaces.unwrap().file);
    assert_eq!(rig.version_at(&plan.target).as_deref(), Some(OLD));
    assert_ne!(read(&moved).file, read(&plan.target).file);
}

#[test]
fn replacing_the_checked_program_inside_the_same_bundle_stops_the_move_and_allows_retry() {
    let rig = rig("place_changed_program");
    put_app(&rig.world.system, "Cursio.app", OLD, WIRE);
    let plan = rig.plan(&rig.world.system, true);
    let original = read(&plan.target);
    let swap = |program: &Path| {
        let answer = Ok(Said { version: VERSION.into(), wire: WIRE });
        std::fs::rename(program, rig.world.base.join("answered")).unwrap();
        std::fs::write(program, b"another program").unwrap();
        answer
    };
    let result = rig.go_with(&plan, Agreed::Replace, &rig.programs(Ditto::Copies), &Stand::default(), &|_| false, &swap);
    assert!(matches!(result, Err(Stop::Failed(_))));
    assert_eq!(read(&plan.target), original);
    assert!(!previous_of(&rig.root, &plan.target).unwrap().exists());
    let placed = rig.go(&plan, Agreed::Replace).unwrap();
    assert_eq!(read(&placed.kept.unwrap()).file, original.file);
    assert_eq!(rig.version_at(&plan.target).as_deref(), Some(VERSION));
}

#[test]
fn a_name_that_is_taken_while_the_copy_is_checked_is_caught_by_the_last_look() {
    let rig = rig("place_taken_during");
    let plan = rig.plan(&rig.world.system, false);
    let folder = rig.world.system.clone();
    // The program of the copy is asked who it is; while it answers, someone puts an app at the name.
    let meanwhile = |program: &Path| {
        app(&folder, "Cursio.app", "com.example.other", Some("1.0"));
        says::ask(program)
    };
    let said = rig.go_with(&plan, Agreed::Put, &rig.programs(Ditto::Copies), &Stand::default(), &|_| false, &meanwhile).unwrap_err();
    assert_eq!(said, Stop::TargetChanged(plan.target.clone()));
    assert_eq!(read(&plan.target).identifier.as_deref(), Some("com.example.other"), "what arrived is not written over");
    assert!(!staged(&rig.root, &plan.target, VERSION).unwrap().exists(), "the copy is taken away");
}

#[test]
fn an_installed_app_that_is_swapped_while_the_copy_is_checked_is_caught_by_the_last_look() {
    let rig = rig("place_swapped_during");
    put_app(&rig.world.system, "Cursio.app", OLD, WIRE);
    let plan = rig.plan(&rig.world.system, true);
    let (folder, target) = (rig.world.system.clone(), plan.target.clone());
    let meanwhile = |program: &Path| {
        std::fs::rename(&target, folder.join("aside.app")).unwrap();
        put_app(&folder, "Cursio.app", OLD, WIRE);
        says::ask(program)
    };
    let said = rig.go_with(&plan, Agreed::Replace, &rig.programs(Ditto::Copies), &Stand::default(), &|_| false, &meanwhile).unwrap_err();
    assert_eq!(said, Stop::TargetChanged(plan.target.clone()));
    assert_eq!(rig.version_at(&plan.target).as_deref(), Some(OLD));
    assert!(!staged(&rig.root, &plan.target, VERSION).unwrap().exists());
}

#[test]
fn a_folder_of_apps_that_is_not_made_yet_is_made_one_level_deep() {
    let rig = rig("place_make_folder");
    std::fs::remove_dir_all(&rig.world.mine).unwrap();
    let plan = rig.plan(&rig.world.mine, false);
    let placed = rig.go(&plan, Agreed::Put).expect("the folder is made and the copy put in it");
    assert_eq!(placed.app, rig.world.mine.join("Cursio.app"));
    assert_eq!(names_in(&rig.world.home), ["Applications"]);
    assert_eq!(names_in(&rig.world.mine), ["Cursio.app"]);
}

#[test]
fn a_move_that_is_run_twice_puts_one_copy_and_the_second_is_told_as_nothing_to_replace() {
    let rig = rig("place_twice");
    let plan = rig.plan(&rig.world.system, false);
    rig.go(&plan, Agreed::Put).expect("the first move puts the copy");
    // The same plan again: a Cursio stands at the name now, which the plan did not know, so it is refused and left as it is.
    assert_eq!(rig.go(&plan, Agreed::Put).unwrap_err(), Stop::TargetChanged(plan.target.clone()));
    assert_eq!(names_in(&rig.world.system), ["Cursio.app"]);
    assert_eq!(rig.version_at(&plan.target).as_deref(), Some(VERSION));
}

#[test]
fn the_words_of_a_stop_say_what_to_do() {
    let target = PathBuf::from("/Applications/Cursio.app");
    assert!(Stop::InUse(target.clone()).words(None).contains("Quit it first"));
    assert!(Stop::ReadOnly(PathBuf::from("/Applications")).words(None).contains("You cannot write in /Applications"));
    assert!(Stop::Cancelled.words(None).contains("Nothing was changed"));
    assert!(Stop::Failed("the disk is full".to_string()).words(None).ends_with("the disk is full"));
}

#[cfg(target_os = "macos")]
#[test]
fn a_folder_that_a_running_program_stands_in_is_in_use_and_another_is_not() {
    let exe = std::env::current_exe().unwrap();
    assert!(app_in_use(exe.parent().unwrap()), "this test's own program runs from its folder");
    assert!(!app_in_use(&fresh("place_not_in_use")));
}

#[cfg(not(target_os = "macos"))]
#[test]
fn only_a_mac_has_an_app_to_be_in_use() {
    assert!(!app_in_use(&fresh("place_not_in_use")));
}
