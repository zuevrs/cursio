//! The update of a Mac with the system's own tools: `hdiutil` opens an image that is a real disk image, `ditto` copies a bundle that has what a bundle has (a link inside a framework, a file with a blank and
//! Russian letters in its name, a program that only its owner may write), and the swap is the system's own exchange of two folders. Everything is in a folder of the test's own: the image is made without
//! mounting anything (`hdiutil makehybrid`), it is opened at a folder inside Cursio's own folder of the test and never in `/Volumes`, and no app of the person's, no `/Applications` and no file of the
//! person's is read or written. A place that does not let a program make an image says `SKIPPED` and the tests end. What these tests cannot say is what the system asks of an app that came by the network: the
//! quarantine that a browser sets, the notarisation that Gatekeeper reads and the leave that the system asks before one app takes the place of another are the system's own and are not tried here.

use super::kit::put_app;
use super::*;
use crate::testkit::scratch::fresh;
use std::collections::BTreeMap;
use std::process::{Command, Stdio};
use std::time::Duration;

const OLD: &str = "0.1.0-alpha.1";
const NEW: &str = "0.1.0-alpha.2";

/// The places of a test: a folder of its own, with the app that runs, Cursio's folder of data (`root`) and the image of the new build.
struct Scene {
    dir: PathBuf,
    app: PathBuf,
    root: PathBuf,
    dmg: PathBuf,
}

/// The programs of this Mac, with the wait between two tries to let an image go as short as a test can bear.
fn programs() -> Programs {
    Programs { detach_pause: Duration::from_millis(300), ..Programs::system() }
}

impl Scene {
    /// A scene with a real image of the new build and the old app in its place; none where this place does not let a program make an image (said once, as `SKIPPED`).
    fn new(name: &str) -> Option<Scene> {
        let dir = fresh(name);
        let source = dir.join("image-source");
        put_app(&source, "Cursio.app", NEW, 1);
        let bundle = source.join("Cursio.app");
        // What a real bundle has that a stand-in of one has not.
        let versions = bundle.join("Contents/Frameworks/Core.framework/Versions");
        std::fs::create_dir_all(versions.join("A")).unwrap();
        std::fs::write(versions.join("A/Core"), b"core").unwrap();
        std::os::unix::fs::symlink("A", versions.join("Current")).unwrap();
        std::fs::create_dir_all(bundle.join("Contents/Resources")).unwrap();
        std::fs::write(bundle.join("Contents/Resources/Тёмный файл 1.txt"), "text of a file with a blank and Russian letters").unwrap();
        let dmg = dir.join("Cursio.dmg");
        let made = Command::new("/usr/bin/hdiutil")
            .args(["makehybrid", "-hfs", "-hfs-volume-name", "Cursio", "-o"])
            .arg(&dmg)
            .arg(&source)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if !made.is_ok_and(|status| status.success()) || !dmg.is_file() {
            println!("SKIPPED: this place does not let a program make a disk image");
            let _ = std::fs::remove_dir_all(&dir);
            return None;
        }
        let (applications, root) = (dir.join("Applications"), dir.join("Cursio data"));
        put_app(&applications, "Cursio.app", OLD, 1);
        std::fs::create_dir_all(&root).unwrap();
        Some(Scene { app: applications.join("Cursio.app"), dir, root, dmg })
    }
}

impl Drop for Scene {
    /// An image that a failed test left opened is let go, and the folder goes: nothing of a test stays mounted.
    fn drop(&mut self) {
        for mount in mounts_under(&self.root) {
            let _ = Command::new("/usr/bin/hdiutil").arg("detach").arg(&mount).arg("-force").stdout(Stdio::null()).stderr(Stdio::null()).status();
        }
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// The folders under `root` that the system lists as places where an image is opened.
fn mounts_under(root: &Path) -> Vec<PathBuf> {
    let real = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let listed = Command::new("/sbin/mount").output().map(|out| String::from_utf8_lossy(&out.stdout).into_owned()).unwrap_or_default();
    listed
        .lines()
        .filter_map(|line| line.split(" on ").nth(1))
        .filter_map(|rest| rest.rsplit_once(" (").map(|(place, _)| PathBuf::from(place)))
        .filter(|place| place.starts_with(&real))
        .collect()
}

/// What an update keeps in `install`, by name: the stage's folders and the folders that images were opened at, and the lock.
fn left_in_install(root: &Path) -> Vec<String> {
    let mut names = Vec::new();
    for folder in [install_dir(root), stage_dir(root)] {
        for entry in std::fs::read_dir(&folder).into_iter().flatten().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with("mount-") || name.starts_with(".incoming-") || name == ".lock" {
                names.push(name);
            }
        }
    }
    names.sort();
    names
}

/// The files under `root`, but the folder of the updates, by their places and what is in them: what the person keeps there.
fn kept_by_the_person(root: &Path) -> BTreeMap<String, Vec<u8>> {
    fn walk(folder: &Path, base: &Path, into: &mut BTreeMap<String, Vec<u8>>) {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.strip_prefix(base).is_ok_and(|rest| rest.starts_with("updates")) {
                continue;
            }
            if path.is_dir() {
                walk(&path, base, into);
            } else {
                into.insert(path.strip_prefix(base).unwrap().to_string_lossy().into_owned(), std::fs::read(&path).unwrap());
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(root, root, &mut files);
    files
}

/// The version that the app at `app` says it is, as its plist has it.
fn version_of(app: &Path) -> String {
    let info = std::fs::read_to_string(app.join("Contents/Info.plist")).unwrap();
    plist::string_of(&info, "CFBundleShortVersionString").unwrap_or_default()
}

/// The number of a process that has ended.
fn a_process_that_has_ended() -> u32 {
    let mut child = Command::new("/usr/bin/true").spawn().expect("a program of the system");
    let pid = child.id();
    child.wait().unwrap();
    pid
}

#[test]
fn the_system_tools_take_the_app_out_of_a_real_image_whole_and_let_the_image_go() {
    let Some(scene) = Scene::new("real-stage") else { return };
    let copy = stage(&programs(), &scene.root, &scene.app, NEW, &scene.dmg).expect("the image is opened and the app is copied out");
    assert_eq!(Some(copy.clone()), staged(&scene.root, &scene.app, NEW));
    // What a bundle is made of is as it was: the link in the framework, the file with the Russian name, the program that can be run.
    let link = copy.join("Contents/Frameworks/Core.framework/Versions/Current");
    assert_eq!(std::fs::read_link(&link).ok(), Some(PathBuf::from("A")), "a link stays a link");
    assert_eq!(std::fs::read_to_string(copy.join("Contents/Resources/Тёмный файл 1.txt")).unwrap(), "text of a file with a blank and Russian letters");
    let mode = std::fs::metadata(copy.join("Contents/MacOS/cursio")).unwrap();
    assert!(std::os::unix::fs::PermissionsExt::mode(&mode.permissions()) & 0o111 != 0, "the program can be run");
    assert_eq!(version_of(&copy), NEW);
    // The image is let go, and nothing of the try is left but the copy.
    assert!(mounts_under(&scene.root).is_empty(), "the system lists no image opened in the folder of the test: {:?}", mounts_under(&scene.root));
    assert!(left_in_install(&scene.root).is_empty(), "{:?}", left_in_install(&scene.root));
    // The copy is asked who it is, as the window asks it, and is the build that was meant.
    let checked = check(&scene.root, &scene.app, NEW, 1, says::ask).expect("the copy says it is the new build");
    assert_eq!(checked.version, NEW);
    // The app that runs was not touched by any of it.
    assert_eq!(version_of(&scene.app), OLD);
}

#[test]
fn a_try_that_was_killed_leaves_an_opened_image_and_half_a_copy_that_the_next_try_takes_away() {
    let Some(scene) = Scene::new("real-killed") else { return };
    // What a stage that was killed after it opened the image and began to copy leaves: the image still opened at its folder, half a copy in the stage, and the lock of a process that has ended.
    let stale = install_dir(&scene.root).join("mount-1");
    std::fs::create_dir_all(&stale).unwrap();
    let attached = Command::new("/usr/bin/hdiutil")
        .args(["attach", "-nobrowse", "-readonly", "-noverify", "-noautoopen", "-mountpoint"])
        .arg(&stale)
        .arg(&scene.dmg)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    if !attached.is_ok_and(|status| status.success()) {
        println!("SKIPPED: this place does not let a program open a disk image");
        return;
    }
    let half = stage_dir(&scene.root).join(".incoming-1").join("Cursio.app").join("Contents");
    std::fs::create_dir_all(&half).unwrap();
    std::fs::write(half.join("half"), b"half of a program").unwrap();
    std::fs::write(install_dir(&scene.root).join(".lock"), format!("{}\n", a_process_that_has_ended())).unwrap();
    assert_eq!(mounts_under(&scene.root).len(), 1, "the image is still opened");
    // The next try takes the lock that nothing holds, lets the old image go, takes the half copy away and makes the copy whole.
    let copy = stage(&programs(), &scene.root, &scene.app, NEW, &scene.dmg).expect("the next try goes through");
    assert_eq!(version_of(&copy), NEW);
    assert!(mounts_under(&scene.root).is_empty(), "{:?}", mounts_under(&scene.root));
    assert!(left_in_install(&scene.root).is_empty(), "{:?}", left_in_install(&scene.root));
    let stage_names: Vec<String> = std::fs::read_dir(stage_dir(&scene.root)).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(stage_names, [NEW], "the stage holds the one copy and nothing else");
}

#[test]
fn a_file_that_is_no_image_is_refused_in_words_and_leaves_the_stage_clean_for_the_good_one() {
    let Some(scene) = Scene::new("real-broken") else { return };
    let (empty, junk) = (scene.dir.join("empty.dmg"), scene.dir.join("junk.dmg"));
    std::fs::write(&empty, b"").unwrap();
    std::fs::write(&junk, "not a disk image at all, only words ".repeat(300)).unwrap();
    for (what, broken) in [("an empty file", &empty), ("a file of words", &junk)] {
        let said = stage(&programs(), &scene.root, &scene.app, NEW, broken).expect_err(what);
        assert!(!said.is_empty() && !said.contains('\n'), "{what}: {said:?}");
        assert!(staged(&scene.root, &scene.app, NEW).is_some_and(|copy| !copy.exists()), "{what}: no copy was made");
        assert!(mounts_under(&scene.root).is_empty() && left_in_install(&scene.root).is_empty(), "{what}: {:?}", left_in_install(&scene.root));
    }
    // The same folder takes the good image next: the lock was let go and nothing of the others is in the way.
    let copy = stage(&programs(), &scene.root, &scene.app, NEW, &scene.dmg).expect("the good image goes through");
    assert_eq!(version_of(&copy), NEW);
    assert!(left_in_install(&scene.root).is_empty());
}

#[test]
fn an_update_with_the_system_tools_puts_the_new_app_in_place_leaves_what_the_person_keeps_as_it_was_and_gives_the_old_app_back_on_undo() {
    let Some(scene) = Scene::new("real-upgrade") else { return };
    // What the person has in Cursio's folder from the build before: the settings and the layout of an earlier layout of the files, the words of an unsent message with a file beside them, and the mark of the first run.
    std::fs::write(scene.root.join("config.toml"), include_str!("../../core/src/config/fixtures/config_04b70b32.toml")).unwrap();
    std::fs::write(scene.root.join("state.json"), include_str!("../../core/src/config/fixtures/state_6ef31307.json")).unwrap();
    std::fs::write(scene.root.join("welcomed"), "1\n").unwrap();
    let keys = vec!["thread:Мои проекты/Тёмный проект".to_string()];
    let draft = crate::scrollsave::ChatDraft {
        text: "Черновик письма с пробелами, который еще не отправлен".to_string(),
        files: vec![scene.dir.join("Папка с пробелами").join("снимок 1.png").to_string_lossy().into_owned()],
        ..Default::default()
    };
    crate::scrollsave::write_chat_draft_in(&scene.root, &keys, &draft).unwrap();
    let kept = kept_by_the_person(&scene.root);
    assert!(kept.len() >= 4, "{:?}", kept.keys().collect::<Vec<_>>());
    // Stage, check, replace: the whole way of the window's press, with the system's own tools and exchange.
    stage(&programs(), &scene.root, &scene.app, NEW, &scene.dmg).expect("staged");
    let checked = check(&scene.root, &scene.app, NEW, 1, says::ask).expect("checked");
    assert_eq!(checked.version, NEW);
    let replaced = replace(&scene.root, &scene.app, NEW).expect("the new app takes the place of the old one");
    assert_eq!(version_of(&scene.app), NEW, "the app in the place of the app that ran is the new build");
    assert_eq!(version_of(&replaced.previous), OLD, "the old build is kept for a way back");
    assert_eq!(kept_by_the_person(&scene.root), kept, "what the person keeps is as it was");
    assert_eq!(crate::scrollsave::read_chat_draft_in(&scene.root, &keys), Some(draft.clone()), "the unsent message and its file are as they were");
    // The step after the replacement fails, and the old app is put back, with the new one in its stage for another try.
    undo(&scene.root, &scene.app, NEW, &replaced).expect("the old app is put back");
    assert_eq!(version_of(&scene.app), OLD);
    assert!(staged(&scene.root, &scene.app, NEW).is_some_and(|copy| copy.is_dir() && version_of(&copy) == NEW));
    assert_eq!(kept_by_the_person(&scene.root), kept, "and the person's files are still as they were");
    assert_eq!(crate::scrollsave::read_chat_draft_in(&scene.root, &keys), Some(draft));
}
