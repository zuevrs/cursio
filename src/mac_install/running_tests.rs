//! Where the build that runs stands (`running::classify`, `bundle_of`): an app that can be replaced from where it is, and every other place with the one reason that it cannot. The bundles are
//! made by the test in folders of its own, with names that have a space and a quote in them, because that is where a person keeps an app.

use super::running::{Running, bundle_of, classify, running, stays_at};
use crate::testkit::scratch::fresh;
use std::path::{Path, PathBuf};

/// `<folder>/<name>.app/Contents/MacOS/cursio`, made: the program of an app and the app itself.
fn made_bundle(folder: &Path, name: &str) -> (PathBuf, PathBuf) {
    let app = folder.join(format!("{name}.app"));
    let exe = app.join("Contents").join("MacOS").join("cursio");
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    std::fs::write(&exe, b"the program").unwrap();
    (app, exe)
}

#[test]
fn the_app_of_a_program_is_found_from_the_shape_of_its_path_and_from_nothing_else() {
    let exe = Path::new("/Applications/Cursio.app/Contents/MacOS/cursio");
    assert_eq!(bundle_of(exe).as_deref(), Some(Path::new("/Applications/Cursio.app")));
    // A space, a quote and a name that is not Cursio's are the same shape.
    let odd = Path::new("/Users/me/My Apps/Cursio's Beta.app/Contents/MacOS/cursio-gui");
    assert_eq!(bundle_of(odd).as_deref(), Some(Path::new("/Users/me/My Apps/Cursio's Beta.app")));
    // Any other shape is no app: a build folder, a program in the wrong folder of an app, a folder that is not called `.app`, an app with no name, and a path that is too short to be one.
    for other in [
        "/Users/me/cursio/target/release/cursio",
        "/Applications/Cursio.app/Contents/Resources/cursio",
        "/Applications/Cursio.app/MacOS/cursio",
        "/Applications/Cursio/Contents/MacOS/cursio",
        "/Applications/.app/Contents/MacOS/cursio",
        "/Applications/Cursio.app/Contents/MacOS",
        "/cursio",
        "cursio",
        "",
    ] {
        assert_eq!(bundle_of(Path::new(other)), None, "{other:?}");
    }
}

#[test]
fn a_bundle_in_a_folder_that_can_be_written_on_the_disk_of_the_data_folder_can_be_replaced() {
    let world = fresh("mac-running-app");
    let (app, exe) = made_bundle(&world.join("My Apps").join("it's here"), "Cursio's Alpha");
    let root = world.join("data");
    assert_eq!(classify(&exe, &root), Running::App(app.clone()));
    assert_eq!(classify(&exe, &root).app(), Some(app.as_path()));
    assert_eq!(classify(&exe, &root).why(), None, "an app that can be replaced has nothing to say");
    // The data folder need not be there yet: the disk it will be made on is the disk of its nearest parent.
    assert_eq!(classify(&exe, &world.join("not").join("made").join("yet")), Running::App(app));
}

#[test]
fn a_place_that_macos_or_a_disk_image_runs_a_copy_from_is_named_before_anything_is_asked_of_the_disk() {
    let root = fresh("mac-running-image").join("data");
    let moved = Path::new("/private/var/folders/zz/T/AppTranslocation/4F0E8E1C-1B53-4C79-8B0D-6D8D3E2D3C11/d/Cursio.app/Contents/MacOS/cursio");
    assert_eq!(classify(moved, &root), Running::Translocated);
    let image = Path::new("/Volumes/Cursio/Cursio.app/Contents/MacOS/cursio");
    assert_eq!(classify(image, &root), Running::Image);
    // A disk that is mounted is the same: it is not the disk of the data folder, and what is put there goes when it is ejected.
    assert_eq!(classify(Path::new("/Volumes/Backup/Apps/Cursio.app/Contents/MacOS/cursio"), &root), Running::Image);
    // The folder of the volumes alone is not a place that a program runs from.
    assert_eq!(classify(Path::new("/Volumes"), &root), Running::NotABundle);
    for place in [Running::Translocated, Running::Image] {
        assert_eq!(place.app(), None);
        assert!(place.why().is_some_and(|words| words.contains("Applications")), "{place:?} tells where it can be done");
    }
}

#[test]
fn an_app_that_cursio_keeps_itself_is_not_one_to_update_from() {
    let world = fresh("mac-running-kept");
    let root = world.join("data");
    // The way back of an earlier update, and a copy that waits in the stage: both are in the folder that an update takes away from.
    let (_, way_back) = made_bundle(&super::previous_dir(&root), "Cursio");
    let (_, waiting) = made_bundle(&super::install_dir(&root).join("stage").join("9.9.9"), "Cursio");
    for exe in [&way_back, &waiting] {
        assert_eq!(classify(exe, &root), Running::Kept, "{exe:?}");
        assert!(Running::Kept.why().is_some_and(|words| words.contains("way back") && words.contains("Applications")));
    }
    // A folder that only has a name that starts like the install folder is another folder.
    let (app, near) = made_bundle(&root.join("updates").join("install-not"), "Cursio");
    assert_eq!(classify(&near, &root), Running::App(app));
}

#[test]
fn a_program_that_is_not_in_an_app_is_none_and_says_so() {
    let world = fresh("mac-running-bare");
    let exe = world.join("cursio").join("target").join("release").join("cursio");
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    std::fs::write(&exe, b"the program").unwrap();
    assert_eq!(classify(&exe, &world.join("data")), Running::NotABundle);
    assert_eq!(Running::NotABundle.app(), None);
    assert!(Running::NotABundle.why().is_some_and(|words| words.contains("not running from an app")));
}

#[cfg(unix)]
#[test]
fn an_app_in_a_folder_that_cannot_be_written_is_none_and_says_so() {
    use std::os::unix::fs::PermissionsExt as _;
    // The superuser can write anywhere, so what is asked here has no answer for it.
    // SAFETY: `geteuid` only reads the number of the user of this process.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let world = fresh("mac-running-locked");
    let folder = world.join("Locked");
    let (_app, exe) = made_bundle(&folder, "Cursio");
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555)).unwrap();
    let answer = classify(&exe, &world.join("data"));
    // Put the mode back before anything is asserted: the scratch folder cannot be taken away while it is locked.
    std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(answer, Running::NotWritable);
    assert!(Running::NotWritable.why().is_some_and(|words| words.contains("cannot write")), "{:?}", Running::NotWritable.why());
}

#[cfg(unix)]
#[test]
fn an_app_that_the_person_cannot_change_in_a_folder_that_they_can_is_none_and_says_so() {
    use std::os::unix::fs::PermissionsExt as _;
    // The superuser can change anything, so what is asked here has no answer for it.
    // SAFETY: `geteuid` only reads the number of the user of this process.
    if unsafe { libc::geteuid() } == 0 {
        return;
    }
    let world = fresh("mac-running-not-yours");
    let (app, exe) = made_bundle(&world.join("Apps"), "Cursio");
    // The folder is the person's, the app in it is not: the rename of the app into another place is refused for it (what an update ends in at its last step).
    std::fs::set_permissions(&app, std::fs::Permissions::from_mode(0o555)).unwrap();
    let answer = classify(&exe, &world.join("data"));
    // Put the mode back before anything is asserted: the scratch folder cannot be taken away while it is locked.
    std::fs::set_permissions(&app, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(answer, Running::NotYours);
    assert_eq!(answer.app(), None);
    assert!(answer.why().is_some(), "the card says why in one line");
    assert_ne!(answer.why(), Running::NotWritable.why(), "it is not the folder that is the trouble, and the line must not say that it is");
}

#[cfg(unix)]
#[test]
fn an_app_on_another_disk_than_the_data_folder_is_none_and_says_so() {
    // The folder of the devices is a disk of its own on every Unix, and the temporary folder is not on it: a data folder there stands for a disk that the app is not on.
    let world = fresh("mac-running-disk");
    let (_app, exe) = made_bundle(&world.join("Apps"), "Cursio");
    assert_eq!(classify(&exe, Path::new("/dev/cursio-data-folder")), Running::OtherDisk);
    assert_eq!(Running::OtherDisk.app(), None);
    assert!(Running::OtherDisk.why().is_some_and(|words| words.contains("another disk")));
}

#[test]
fn only_a_mac_has_an_app_to_replace_and_a_program_that_is_not_there_is_none() {
    let world = fresh("mac-running-here");
    let (app, exe) = made_bundle(&world.join("Apps"), "Cursio");
    let answer = running(&exe, &world.join("data"));
    if cfg!(target_os = "macos") {
        // The place is the real one: the temporary folder of a Mac is reached through a link (`/var` is `/private/var`), and the answer names the app where it really is.
        assert_eq!(answer.app().map(|found| found.file_name().map(|name| name.to_os_string())), Some(app.file_name().map(|name| name.to_os_string())));
    } else {
        assert_eq!(answer, Running::NotABundle, "no other system has an app to replace");
    }
    assert_eq!(running(&world.join("gone").join("Cursio.app").join("Contents").join("MacOS").join("cursio"), &world), Running::NotABundle);
}

#[cfg(target_os = "macos")]
#[test]
fn a_link_to_the_program_is_the_app_that_it_leads_to() {
    let world = fresh("mac-running-link");
    let (app, exe) = made_bundle(&world.join("Apps"), "Cursio");
    let link = world.join("bin").join("cursio");
    std::fs::create_dir_all(link.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&exe, &link).unwrap();
    let answer = running(&link, &world.join("data"));
    assert_eq!(answer.app().map(|found| found.file_name().map(|name| name.to_os_string())), Some(app.file_name().map(|name| name.to_os_string())), "{answer:?}");
}

#[test]
fn a_program_that_is_to_outlive_its_window_is_not_made_from_an_app_on_an_image_or_in_the_temporary_place() {
    // The places that go: a disk image, another disk, and the place macOS runs a downloaded app from.
    for goes in [
        "/Volumes/Cursio/Cursio.app/Contents/MacOS/cursio",
        "/Volumes/Backup/Apps/Cursio's.app/Contents/MacOS/cursio",
        "/private/var/folders/zz/T/AppTranslocation/4F0E8E1C-1B53-4C79-8B0D-6D8D3E2D3C11/d/Cursio.app/Contents/MacOS/cursio",
    ] {
        assert!(!stays_at(Path::new(goes)), "{goes}");
    }
    // The places that stay, whatever else is the matter with them for an update.
    for stays in [
        "/Applications/Cursio.app/Contents/MacOS/cursio",
        "/Users/me/Applications/Cursio.app/Contents/MacOS/cursio",
        "/Users/me/Downloads/Cursio.app/Contents/MacOS/cursio",
    ] {
        assert!(stays_at(Path::new(stays)), "{stays}");
    }
    // A program that is not in an app is not asked about its place: a build that a developer runs from a disk of their own is no disk image.
    for build in ["/Volumes/Work/cursio/target/release/cursio", "/Users/me/cursio/target/release/cursio"] {
        assert!(stays_at(Path::new(build)), "{build}");
    }
}
