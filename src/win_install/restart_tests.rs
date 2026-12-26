use super::beside::{begin_restart, check, pointers};
use super::{CURRENT, EXE, Install, PREVIOUS, STUB};
use crate::testkit::scratch::Scratch;
use std::fs;

fn layout(area: &Scratch) -> Install {
    let root = area.create().join("更新 & tools [δοκιμή] (x86)!");
    for build in ["r7", "r9", "r12"] {
        fs::create_dir_all(root.join(build)).unwrap();
        fs::write(root.join(build).join(EXE), build).unwrap();
    }
    fs::write(root.join(STUB), b"launcher").unwrap();
    fs::write(root.join(CURRENT), b"r9\r\n").unwrap();
    fs::write(root.join(PREVIOUS), b"r9\r\nr7\r\n").unwrap();
    Install::at(root)
}

#[test]
fn retry_requires_the_same_running_install_and_the_checked_target() {
    let area = Scratch::new("win-update-source");
    let layout = layout(&area);
    let root = layout.root();
    let exe = root.join("r9").join(EXE);
    let install = super::beside::install_around(&exe).unwrap();
    let target = root.join("r12").join(EXE);
    let (_, verified) = super::beside::check_restart(&install, "r12", 3, |_| {
        Ok(super::says::Said { version: "r12".into(), wire: 3 })
    }).unwrap();
    let retry = || super::beside::begin_checked(&install, "r12", Some(&verified));
    let before = pointers(&install);
    for file in [&target, &exe] {
        let saved = file.with_extension("held");
        fs::rename(file, &saved).unwrap();
        fs::copy(&saved, file).unwrap();
        assert!(retry().is_err());
        assert_eq!(pointers(&install), before);
        fs::remove_file(file).unwrap();
        fs::rename(saved, file).unwrap();
    }
    fs::write(root.join(CURRENT), "r7").unwrap();
    assert!(retry().is_err());
    assert_eq!(layout.current().as_deref(), Some("r7"));
    fs::write(root.join(CURRENT), "r12").unwrap();
    fs::write(root.join(PREVIOUS), "r7").unwrap();
    assert!(retry().is_err());
    fs::write(root.join(PREVIOUS), "r9").unwrap();
    assert!(install.check_running("r12").is_ok());
    fs::write(root.join(CURRENT), "r9").unwrap();
    let (restart, _) = retry().unwrap();
    restart.give_back().unwrap();
    assert_eq!(layout.current().as_deref(), Some("r9"));
}

#[test]
fn the_window_can_refuse_a_restart_while_another_writer_is_waiting() {
    let area = Scratch::new("win-restart-writer");
    let install = layout(&area);
    let other = Install::at(install.root());
    let before = pointers(&install);
    let (restart, _) = begin_restart(&install, "r12").unwrap();
    assert_eq!(other.current().as_deref(), Some("r12"));
    for target in ["r12", "r7"] {
        assert!(begin_restart(&other, target).is_err());
    }
    assert!(check(&other, "r7", 1, |_| panic!("another writer owns the handoff")).is_err());
    fs::remove_file(install.stub()).unwrap();
    let failure = super::beside::start(&install).unwrap_err();
    assert_eq!(restart.failed_restart(failure.clone()), failure);
    assert_eq!(pointers(&other), before);
    drop(restart);
    fs::write(install.stub(), b"launcher").unwrap();
    let (retry, _) = begin_restart(&other, "r12").unwrap();
    drop(retry);
    let active = pointers(&install);
    let (duplicate, _) = begin_restart(&install, "r12").unwrap();
    duplicate.give_back().unwrap();
    assert_eq!(pointers(&install), active);
    assert_eq!(install.previous().as_deref(), Some("r9"));
}

#[test]
fn a_failed_probe_protects_the_way_back_even_when_a_record_cannot_be_read() {
    let area = Scratch::new("win-restart-read");
    let install = layout(&area);
    let record = install.root().join(PREVIOUS);
    let held = install.root().join("held");
    fs::rename(&record, &held).unwrap();
    fs::create_dir(&record).unwrap();
    assert!(check(&install, "r7", 1, |_| Err("probe failed".into())).is_err());
    assert!(begin_restart(&install, "r12").is_err());
    fs::remove_dir(&record).unwrap();
    fs::rename(held, record).unwrap();
    assert_eq!(install.previous().as_deref(), Some("r7"));
    assert!(check(&install, "r12", 1, |_| {
        assert!(install.writer().is_err());
        Err("probe failed".into())
    }).is_err());
    assert!(!install.root().join("r12").exists());
    assert!(install.writer().is_ok());
}

#[cfg(unix)]
#[test]
fn redirected_records_cannot_change_a_neighbouring_install() {
    let area = Scratch::new("win-restart-neighbour");
    let install = layout(&area);
    let neighbour = area.path().join("other");
    fs::write(&neighbour, b"r9\r\n").unwrap();
    let record = install.root().join(CURRENT);
    fs::remove_file(&record).unwrap();
    crate::os_fs::symlink(&neighbour, record).unwrap();
    assert!(begin_restart(&install, "r12").is_err());
    assert_eq!(fs::read(neighbour).unwrap(), b"r9\r\n");
    assert_eq!(fs::read(install.root().join(PREVIOUS)).unwrap(), b"r9\r\nr7\r\n");
}

#[cfg(any(windows, target_os = "macos"))]
#[test]
fn repeated_incomplete_extractions_do_not_block_the_same_download() {
    use super::beside::{install_around, put_beside};
    use super::zip_tests::{release, write_zip};

    let area = Scratch::new("win-repeated-extraction");
    let install = layout(&area);
    let root = install.root();
    let version = "r13";
    let zip = write_zip(area.path(), "next [β] & (x).zip", &release(version, b"ready"));
    let stage = root.join(format!("{}{version}", super::STAGE));
    let saved = root.join(format!(".recovered-stage-{version}"));
    for (folder, bytes) in [(&stage, "latest"), (&saved, "earlier")] {
        fs::create_dir(folder).unwrap();
        fs::write(folder.join("unfinished"), bytes).unwrap();
    }
    let before = pointers(&install);
    put_beside(&install, version, &zip).unwrap();
    put_beside(&install, version, &zip).unwrap();
    assert_eq!(pointers(&install), before);
    assert_eq!(fs::read(saved.join("unfinished")).unwrap(), b"earlier");
    assert!(fs::read_dir(root).unwrap().flatten().any(|entry| fs::read(entry.path().join("unfinished")).is_ok_and(|bytes| bytes == b"latest")));
    let verified = check(&install, version, 9, |path| {
        assert_eq!(fs::read(path).unwrap(), b"ready");
        Ok(super::says::Said { version: version.into(), wire: 9 })
    }).unwrap();
    let (restart, _) = begin_restart(&install, &verified.version).unwrap();
    let selected = install.exe(&install.current().unwrap()).unwrap();
    assert_eq!(install_around(&selected).unwrap().root(), root);
    restart.give_back().unwrap();
    assert_eq!(pointers(&install), before);
}

#[test]
fn launcher_exit_decides_whether_the_running_window_can_quit() {
    #[cfg(unix)]
    use std::os::unix::process::ExitStatusExt as _;
    #[cfg(windows)]
    use std::os::windows::process::ExitStatusExt as _;
    use std::process::ExitStatus;

    let area = Scratch::new("win-restart-launcher");
    let install = layout(&area);
    let before = pointers(&install);
    let (restart, _) = begin_restart(&install, "r12").unwrap();
    let result = restart.launch_with(|command| {
        assert_eq!(command.get_program(), install.stub());
        assert_eq!(command.get_current_dir(), Some(install.root()));
        assert!(install.writer().is_err());
        assert_eq!(install.current().as_deref(), Some("r12"));
        Ok(ExitStatus::from_raw(1 << 8))
    });
    assert!(result.is_err());
    assert_eq!(pointers(&install), before);
    let (interrupted, _) = begin_restart(&install, "r12").unwrap();
    let target = install.exe("r12").unwrap();
    fs::remove_file(&target).unwrap();
    assert!(interrupted.launch_with(|_| panic!("missing build")).is_err());
    assert_eq!(pointers(&install), before);
    fs::write(target, b"restaged").unwrap();
    let (retry, _) = begin_restart(&install, "r12").unwrap();
    retry.launch_with(|_| Ok(ExitStatus::default())).unwrap();
    assert_eq!(install.current().as_deref(), Some("r12"));
    assert_eq!(install.previous().as_deref(), Some("r9"));
    assert!(install.writer().is_ok());
}

#[cfg(unix)]
#[test]
fn a_redirected_launcher_is_refused_before_waiting_for_the_window_to_end() {
    let area = Scratch::new("win-reopen-link");
    let install = layout(&area);
    let programs = super::reopen::Programs::of(&install);
    let before = pointers(&install);
    fs::remove_file(install.stub()).unwrap();
    crate::os_fs::symlink(install.root().join("r9").join(EXE), install.stub()).unwrap();
    assert!(super::reopen::reopen(&programs, 73, 15, &|_| panic!("redirected launcher")).is_err());
    assert!(begin_restart(&install, "r12").is_err());
    assert_eq!(pointers(&install), before);
}
