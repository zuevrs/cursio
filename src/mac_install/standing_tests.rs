//! Where a Cursio on a disk image stands beside the one that is installed (`standing::look`): which apps are found, whose they are by their identifier, which version each says, and that nothing is followed, run or written.
//! The apps are folders with an `Info.plist` and nothing else, made in a scratch folder; the folders that are looked in are the test's own, never `/Applications`.

use super::IDENTIFIER;
use super::standing::{Occupant, Relation, application_folders, look, occupant, program_of, read, relation};
use crate::testkit::scratch::fresh;
use std::path::{Path, PathBuf};

/// The text of an `Info.plist` as `bundle.sh` writes it, with what a test changes.
pub(super) fn info(identifier: &str, version: Option<&str>) -> String {
    let version = version.map(|version| format!("<key>CFBundleShortVersionString</key><string>{version}</string>")).unwrap_or_default();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<plist version=\"1.0\">\n<dict>\n    <key>CFBundleIdentifier</key><string>{identifier}</string>\n    \
         <key>CFBundleExecutable</key><string>cursio</string>\n    {version}\n</dict>\n</plist>\n"
    )
}

/// An app in `folder` called `name`, that says `identifier` and `version`.
pub(super) fn app(folder: &Path, name: &str, identifier: &str, version: Option<&str>) -> PathBuf {
    let app = folder.join(name);
    std::fs::create_dir_all(app.join("Contents")).unwrap();
    std::fs::write(app.join("Contents").join("Info.plist"), info(identifier, version)).unwrap();
    app
}

/// The world of a test: the image that this Cursio runs from, and the two folders that apps are looked for in.
pub(super) struct World {
    pub(super) base: PathBuf,
    pub(super) home: PathBuf,
    pub(super) image_app: PathBuf,
    pub(super) system: PathBuf,
    pub(super) mine: PathBuf,
}

pub(super) fn world(name: &str, running_version: &str) -> World {
    let base = fresh(name);
    let home = base.join("home");
    let (system, mine) = (base.join("Applications"), home.join("Applications"));
    std::fs::create_dir_all(&system).unwrap();
    std::fs::create_dir_all(&mine).unwrap();
    let image_app = app(&base.join("Volumes").join("Cursio"), "Cursio.app", IDENTIFIER, Some(running_version));
    World { base, home, image_app, system, mine }
}

impl World {
    pub(super) fn folders(&self) -> Vec<PathBuf> {
        vec![self.system.clone(), self.mine.clone()]
    }
}

#[test]
fn the_app_that_runs_is_read_by_its_own_plist() {
    let world = world("standing_running", "0.1.0-alpha.5");
    let standing = look(&world.image_app, &world.folders());
    assert_eq!(standing.running.identifier.as_deref(), Some(IDENTIFIER));
    assert_eq!(standing.running.version.as_deref(), Some("0.1.0-alpha.5"));
    assert_eq!(standing.running.app, world.image_app);
    assert!(standing.found.is_empty(), "nothing is installed: {:?}", standing.found);
    assert!(standing.newest().is_none());
}

#[test]
fn an_installed_cursio_is_told_with_its_path_and_version() {
    let world = world("standing_installed", "0.1.0-alpha.5");
    let installed = app(&world.system, "Cursio.app", IDENTIFIER, Some("0.1.0-alpha.4"));
    let standing = look(&world.image_app, &world.folders());
    let copies: Vec<_> = standing.copies().collect();
    assert_eq!(copies.len(), 1);
    assert_eq!(copies[0].app, installed);
    assert_eq!(copies[0].version.as_deref(), Some("0.1.0-alpha.4"));
    assert_eq!(relation(copies[0], &standing.running), Relation::Older);
    assert_eq!(standing.at(&world.system).map(|found| found.app.clone()), Some(installed));
    assert!(standing.at(&world.mine).is_none());
}

#[test]
fn an_app_of_another_maker_under_a_name_like_ours_is_never_taken_for_ours() {
    let world = world("standing_foreign", "0.1.0-alpha.5");
    app(&world.system, "Cursio.app", "com.example.other", Some("9.9.9"));
    app(&world.mine, "Cursio Helper.app", IDENTIFIER, None);
    std::fs::write(world.mine.join("Cursio notes.app"), b"a plain file").unwrap();
    let standing = look(&world.image_app, &world.folders());
    assert_eq!(standing.found.len(), 3, "{:?}", standing.found);
    assert!(standing.found.iter().all(|found| found.occupant == Occupant::Foreign), "{:?}", standing.found);
    assert_eq!(standing.copies().count(), 0);
    assert!(standing.newest().is_none(), "an app that is not ours is never the one to open");
}

#[cfg(unix)]
#[test]
fn a_link_is_told_as_a_link_and_never_followed() {
    let world = world("standing_link", "0.1.0-alpha.5");
    let real = app(&world.system.join("elsewhere"), "Cursio.app", IDENTIFIER, Some("0.1.0-alpha.9"));
    std::os::unix::fs::symlink(&real, world.mine.join("Cursio.app")).unwrap();
    let standing = look(&world.image_app, &world.folders());
    let found = standing.at(&world.mine).expect("the link is found");
    assert_eq!(found.occupant, Occupant::Link);
    assert_eq!(standing.copies().count(), 0, "the app that the link leads to is not in a folder that was looked in");
    assert_eq!(occupant(&world.mine.join("Cursio.app"), IDENTIFIER), Some(Occupant::Link));
}

#[cfg(unix)]
#[test]
fn two_folders_that_lead_to_one_app_give_one_entry() {
    let world = world("standing_same", "0.1.0-alpha.5");
    app(&world.system, "Cursio.app", IDENTIFIER, Some("0.1.0-alpha.4"));
    // `~/Applications` is a link to the system's folder, as some people make it.
    std::fs::remove_dir_all(&world.mine).unwrap();
    std::os::unix::fs::symlink(&world.system, &world.mine).unwrap();
    let standing = look(&world.image_app, &world.folders());
    assert_eq!(standing.found.len(), 1, "{:?}", standing.found);
}

#[test]
fn duplicates_are_all_told_in_the_order_of_the_folders_and_the_latest_is_the_one_to_open() {
    let world = world("standing_duplicates", "0.1.0-alpha.5");
    let first = app(&world.system, "Cursio.app", IDENTIFIER, Some("0.1.0-alpha.3"));
    let second = app(&world.system, "Cursio 2.app", IDENTIFIER, Some("0.1.0-alpha.7"));
    let third = app(&world.mine, "Cursio.app", IDENTIFIER, Some("0.1.0-alpha.7"));
    let standing = look(&world.image_app, &world.folders());
    let paths: Vec<PathBuf> = standing.copies().map(|copy| copy.app.clone()).collect();
    // Inside a folder the names are sorted (a space comes before the dot of `.app`), and folder follows folder.
    assert_eq!(paths, vec![second.clone(), first, third]);
    assert_eq!(standing.newest().map(|copy| copy.app.clone()), Some(second), "the first of two that are as late");
}

#[cfg(unix)]
#[test]
fn a_copy_that_is_the_running_app_itself_is_not_listed_as_installed() {
    let world = world("standing_itself", "0.1.0-alpha.5");
    // A folder that is looked in holds the app that runs: the look must not tell it as another copy of itself.
    let standing = look(&world.image_app, &[world.image_app.parent().unwrap().to_path_buf()]);
    assert!(standing.found.is_empty(), "{:?}", standing.found);
}

#[test]
fn a_name_in_other_letters_is_the_same_name_on_a_disk_that_does_not_tell_them_apart() {
    let world = world("standing_case", "0.1.0-alpha.5");
    app(&world.system, "cursio.app", IDENTIFIER, Some("0.1.0-alpha.4"));
    let standing = look(&world.image_app, &world.folders());
    assert_eq!(standing.copies().count(), 1);
    assert!(standing.at(&world.system).is_some(), "the slot of Cursio.app is the one that cursio.app fills");
}

#[test]
fn a_folder_that_is_not_there_is_passed() {
    let world = world("standing_missing", "0.1.0-alpha.5");
    app(&world.mine, "Cursio.app", IDENTIFIER, Some("0.1.0-alpha.4"));
    let standing = look(&world.image_app, &[world.system.join("not there"), world.mine.clone()]);
    assert_eq!(standing.copies().count(), 1);
}

#[test]
fn the_plist_is_read_for_what_it_says_and_nothing_is_run() {
    let world = world("standing_read", "0.1.0-alpha.5");
    let bundle = read(&world.image_app);
    assert_eq!(bundle.name(), "Cursio.app");
    assert_eq!(bundle.version_shown(), "0.1.0-alpha.5");
    // An app with no plist says nothing, and is nobody's.
    let bare = world.system.join("Cursio.app");
    std::fs::create_dir_all(&bare).unwrap();
    let said = read(&bare);
    assert_eq!((said.identifier, said.version), (None, None));
    assert_eq!(occupant(&bare, IDENTIFIER), Some(Occupant::Foreign));
    assert_eq!(occupant(&world.system.join("nothing.app"), IDENTIFIER), None);
}

#[test]
fn versions_are_put_in_order_and_what_cannot_be_is_not_guessed_at() {
    let world = world("standing_relation", "0.1.0-alpha.5");
    let running = read(&world.image_app);
    let at = |version: Option<&str>| read(&app(&world.system, "Other.app", IDENTIFIER, version));
    assert_eq!(relation(&at(Some("0.1.0-alpha.4")), &running), Relation::Older);
    assert_eq!(relation(&at(Some("0.1.0-alpha.5")), &running), Relation::Same);
    assert_eq!(relation(&at(Some("0.1.0-alpha.6")), &running), Relation::Newer);
    assert_eq!(relation(&at(Some("0.2.0")), &running), Relation::Newer);
    assert_eq!(relation(&at(Some("nightly")), &running), Relation::Unknown);
    assert_eq!(relation(&at(None), &running), Relation::Unknown);
}

#[test]
fn the_folders_of_apps_are_the_systems_and_the_persons_own() {
    let folders = application_folders(Path::new("/Users/someone"));
    assert_eq!(folders, vec![PathBuf::from("/Applications"), PathBuf::from("/Users/someone/Applications")]);
}

#[test]
fn the_program_of_an_app_is_the_file_its_plist_names_and_never_one_outside_its_folder() {
    let world = world("standing_program", "0.1.0-alpha.5");
    let app = app(&world.system, "Cursio.app", IDENTIFIER, Some("0.1.0-alpha.5"));
    let macos = app.join("Contents").join("MacOS");
    // The plist names a program that is not there yet: no program.
    assert_eq!(program_of(&app), None);
    std::fs::create_dir_all(&macos).unwrap();
    std::fs::write(macos.join("cursio"), "#!/bin/sh\n").unwrap();
    assert_eq!(program_of(&app), Some(macos.join("cursio")));
    // A name that could lead out of `Contents/MacOS`, or a hidden one, is no program.
    for name in ["../../../bin/sh", "a/b", ".cursio"] {
        let plist = info(IDENTIFIER, None).replace("<string>cursio</string>", &format!("<string>{name}</string>"));
        std::fs::write(app.join("Contents").join("Info.plist"), plist).unwrap();
        assert_eq!(program_of(&app), None, "{name:?}");
    }
    // An app with no plist says nothing of its program.
    let bare = world.system.join("Bare.app");
    std::fs::create_dir_all(bare.join("Contents").join("MacOS")).unwrap();
    std::fs::write(bare.join("Contents").join("MacOS").join("cursio"), "#!/bin/sh\n").unwrap();
    assert_eq!(program_of(&bare), None);
}
