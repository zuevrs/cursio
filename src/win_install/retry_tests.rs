#![cfg(any(windows, target_os = "macos"))]

use super::*;
use super::beside::{give_back, pointers, put_beside, switch};
use super::zip_tests::{release, write_zip};
use crate::testkit::scratch::Scratch;

#[test]
fn competing_windows_retry_after_a_cut_in_a_renamed_install() {
    let scratch = Scratch::new("win-setup-retry");
    scratch.create();
    let world = scratch.path();
    let first = world.join("Setup (temporary)");
    let root = world.join("Программы (local)");
    let zip = write_zip(world, "release.zip", &release("v3", b"three"));
    for version in ["v1", "v2", "v4"] {
        std::fs::create_dir_all(first.join(version)).unwrap();
        std::fs::write(first.join(version).join(EXE), version).unwrap();
    }
    std::fs::write(first.join(STUB), b"stub").unwrap();
    std::fs::write(first.join(CURRENT), b"v2\r\n").unwrap();
    std::fs::write(first.join(PREVIOUS), b"v2\r\nv1\r\n").unwrap();
    std::fs::rename(first, &root).unwrap();
    let install = Install::at(&root);
    let other = Install::at(&root);
    let stage = root.join(".stage-v3");
    std::fs::create_dir(&stage).unwrap();
    std::fs::write(stage.join("partial"), b"extracting").unwrap();
    let held = install.writer().unwrap();
    assert!(put_beside(&other, "v3", &zip).is_err());
    assert!(switch(&other, "v4").is_err());
    assert_eq!(std::fs::read(stage.join("partial")).unwrap(), b"extracting");
    drop(held);

    let folder = root.join("v3");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("notes"), b"keep").unwrap();
    let built = stage.join("v3");
    std::fs::create_dir(&built).unwrap();
    std::fs::write(built.join(EXE), b"three").unwrap();
    let failure = install.place(&built, &folder, |_, target| {
        assert!(!target.exists());
        assert_eq!(std::fs::read(root.join(".recovered-v3/notes")).unwrap(), b"keep");
        Err(io::Error::from(io::ErrorKind::PermissionDenied))
    });
    assert_eq!(failure.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
    assert_eq!(std::fs::read(folder.join("notes")).unwrap(), b"keep");
    put_beside(&other, "v3", &zip).unwrap();
    assert_eq!(std::fs::read(root.join(".recovered-v3/notes")).unwrap(), b"keep");
    assert_eq!(install.previous().as_deref(), Some("v1"));
    std::fs::File::options().write(true).open(root.join("v1").join(EXE)).unwrap()
        .set_modified(SystemTime::UNIX_EPOCH + Duration::from_secs(86400)).unwrap();
    assert!(install.plan("v3").unwrap().prune.contains(&file_of("v1").unwrap()));
    assert_eq!(std::fs::read(root.join(".recovered-stage-v3/partial")).unwrap(), b"extracting");
    let was = pointers(&install);
    let stale = other.plan("v4").unwrap();
    let plan = install.plan("v3").unwrap();
    install.apply(&plan).unwrap();
    assert_eq!(other.apply(&plan).unwrap(), Applied::default());
    assert!(other.apply(&stale).is_err());
    assert_eq!(install.previous().as_deref(), Some("v2"));
    give_back(&install, &was, "v3").unwrap();
    assert_eq!(pointers(&install), was);
    let (seen, _) = super::beside::switch_for_restart(&other, "v3").unwrap();
    assert_eq!(seen, was);
    assert_eq!(install.current().as_deref(), Some("v3"));
    assert_eq!(std::fs::read(root.join("v2").join(EXE)).unwrap(), b"v2");
}

#[test]
fn a_delayed_refusal_cannot_undo_a_second_activation_of_the_same_version() {
    let scratch = Scratch::new("win-setup-newer");
    let root = scratch.create();
    let install = Install::at(root);
    for build in ["v1", "v2", "v3"] {
        std::fs::create_dir(root.join(build)).unwrap();
        std::fs::write(root.join(build).join(EXE), build).unwrap();
    }
    std::fs::write(root.join(STUB), b"launcher").unwrap();
    std::fs::write(root.join(CURRENT), b"v1\r\n").unwrap();
    let first = pointers(&install);
    switch(&install, "v2").unwrap();
    switch(&install, "v3").unwrap();
    switch(&install, "v2").unwrap();
    let latest = pointers(&install);
    give_back(&install, &first, "v2").unwrap();
    assert_eq!(pointers(&install), latest);
    let protected = root.join("v1/notes");
    std::fs::write(&protected, b"private").unwrap();
    assert!(!install.take_away("v1"));
    assert_eq!(std::fs::read(protected).unwrap(), b"private");
    let renamed = root.join(".stage-gone-v1");
    std::fs::create_dir(&renamed).unwrap();
    std::fs::write(renamed.join("notes"), b"mine").unwrap();
    assert!(sweep_old_stages(root, SystemTime::now() + 2 * STAGE_STALE_AFTER).is_empty());
    assert_eq!(std::fs::read(renamed.join("notes")).unwrap(), b"mine");
}

#[cfg(unix)]
#[test]
fn a_redirected_build_is_neither_run_nor_removed() {
    let area = Scratch::new("win-setup-link");
    let other = Scratch::new("win-setup-neighbour");
    let install = Install::at(area.create());
    let path = other.create().join(EXE);
    std::fs::write(&path, b"another install").unwrap();
    crate::os_fs::symlink(other.path(), install.root().join("v2")).unwrap();
    let zip = write_zip(area.path(), "other.zip", &release("v2", b"new"));
    assert!(put_beside(&install, "v2", &zip).is_err());
    assert!(super::beside::check(&install, "v2", 1, |_| panic!("outside the install")).is_err());
    assert_eq!(std::fs::read(path).unwrap(), b"another install");
}

#[test]
fn an_interrupted_unpack_preserves_late_files_and_refuses_a_substituted_stage() {
    let scratch = Scratch::new("win-unpack-owner");
    scratch.create();
    let root = scratch.path();
    let install = Install::at(root);
    let version = "2.7-beta";
    let stage = root.join(format!("{STAGE}{version}"));
    let target = root.join(version);
    let names = vec![format!("{version}/{EXE}")];
    let unpack = |dir: &Path| {
        std::fs::create_dir(dir.join(version)).unwrap();
        std::fs::write(dir.join(&names[0]), b"candidate").unwrap();
        Ok(())
    };
    let failed = install.unpack(version, &stage, &target, names.clone(), |dir| {
        std::fs::write(dir.join("notes"), b"keep").unwrap();
        Err("interrupted".into())
    });
    assert!(failed.is_err());
    let saved = root.join(format!(".recovered-stage-{version}"));
    assert_eq!(std::fs::read(saved.join("notes")).unwrap(), b"keep");
    let changed = install.unpack(version, &stage, &target, names.clone(), |dir| {
        std::fs::rename(dir, root.join("interrupted")).unwrap();
        std::fs::create_dir(dir).unwrap();
        unpack(dir)
    });
    assert!(changed.is_err());
    assert!(!target.exists());
    let other = root.join(format!(".recovered-stage-{version}.1"));
    let zip = write_zip(root, "retry.zip", &release(version, b"verified"));
    let exe = install.stage_zip(version, &zip).unwrap();
    assert_eq!(std::fs::read(&exe).unwrap(), b"verified");
    assert_eq!(std::fs::read(other.join(&names[0])).unwrap(), b"candidate");
    assert_eq!(std::fs::read(saved.join("notes")).unwrap(), b"keep");
    assert!(!stage.exists());
}

#[test]
fn a_locked_publication_cannot_restore_another_folder_or_overwrite_a_late_arrival() {
    let area = Scratch::new("win-publish-owner");
    let root = area.create();
    let install = Install::at(root);
    let built = root.join("incoming");
    let folder = root.join("v8");
    let parked = root.join(".recovered-v8");
    std::fs::create_dir(&built).unwrap();
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("draft"), b"mine").unwrap();
    let original = beside::recovery::identity(&folder).unwrap();
    let failed = install.place(&built, &folder, |_, slot| {
        std::fs::rename(&parked, root.join("elsewhere")).unwrap();
        std::fs::create_dir(&parked).unwrap();
        std::fs::create_dir(slot).unwrap();
        Err(io::ErrorKind::PermissionDenied.into())
    });
    assert!(failed.is_err());
    assert!(folder.is_dir() && parked.is_dir());
    assert_eq!(beside::recovery::identity(&root.join("elsewhere")).unwrap(), original);
    assert_eq!(std::fs::read(root.join("elsewhere/draft")).unwrap(), b"mine");
    install.place(&built, &folder, |from, to| crate::os_fs::rename_over(from, to)).unwrap();
    assert!(parked.is_dir());
}
