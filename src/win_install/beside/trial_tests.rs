use super::*;
use trial::Startup;
use crate::testkit::scratch::Scratch;
use std::fs;
use std::process::ExitStatus;

fn switch_window(root: &Path) -> (Install, Install) {
    for version in ["stable-9", "v10.rc2", "archive"] {
        fs::create_dir_all(root.join(version)).unwrap();
        fs::write(root.join(version).join(EXE), version).unwrap();
    }
    fs::write(root.join(STUB), b"launcher").unwrap();
    fs::write(root.join(CURRENT), b"stable-9\r\n").unwrap();
    fs::write(root.join(PREVIOUS), b"archive\r\n").unwrap();
    let old = install_around(&root.join("stable-9").join(EXE)).unwrap();
    let new = install_around(&root.join("v10.rc2").join(EXE)).unwrap();
    let (_, verified) = check_restart(&old, "v10.rc2", 4, |_| Ok(Said { version: "v10.rc2".into(), wire: 4 })).unwrap();
    let (restart, _) = begin_checked(&old, "v10.rc2", Some(&verified)).unwrap();
    restart.launch_with(|_| Ok(ExitStatus::default())).unwrap();
    (old, new)
}

fn refuse(_: &mut Command) -> std::io::Result<ExitStatus> {
    panic!("unexpected launch")
}

#[test]
fn the_first_window_can_fail_and_the_next_start_restores_only_its_install() {
    let area = Scratch::new("win-health");
    let root = area.create();
    let (old, new) = switch_window(root);
    let (_, independent) = switch_window(&root.join("separate"));
    let selected = pointers(&new);
    assert_eq!(trial::inspect(&new, "v10.rc2", |_| false, refuse).unwrap(), Startup::Normal);
    assert_eq!(trial::inspect(&new, "another", |_| true, refuse).unwrap(), Startup::Normal);
    assert_eq!(pointers(&new), selected);
    let held = new.writer().unwrap();
    assert_eq!(trial::inspect(&new, "v10.rc2", |_| false, refuse).unwrap(), Startup::Normal);
    assert!(trial::inspect(&new, "v10.rc2", |_| true, refuse).is_err());
    drop(held);
    assert_eq!(trial::inspect(&new, "v10.rc2", |_| true, |command| {
        assert_eq!(command.get_program(), old.stub());
        assert_eq!(old.current().as_deref(), Some("stable-9"));
        Ok(ExitStatus::default())
    }).unwrap(), Startup::Reopened);
    assert_eq!(old.previous().as_deref(), Some("archive"));
    assert_eq!(fs::read(root.join("stable-9").join(EXE)).unwrap(), b"stable-9");
    assert_eq!(fs::read(root.join("v10.rc2").join(EXE)).unwrap(), b"v10.rc2");
    assert_eq!(independent.current().as_deref(), Some("v10.rc2"));
    assert_eq!(trial::inspect(&old, "v10.rc2", |_| false, refuse).unwrap(), Startup::Restored);
    assert_eq!(trial::inspect(&old, "v10.rc2", |_| true, refuse).unwrap(), Startup::Normal);
    assert!(new.check_running("v10.rc2").is_err());
}

#[test]
fn a_newer_selection_and_a_replaced_source_do_not_authorize_reopening() {
    let area = Scratch::new("win-stale-trial");
    let root = area.create();
    let (_, new) = switch_window(root);
    fs::write(root.join(CURRENT), b"archive\r\n").unwrap();
    assert_eq!(trial::inspect(&new, "v10.rc2", |_| true, refuse).unwrap(), Startup::Normal);
    fs::write(root.join(CURRENT), b"v10.rc2\r\n").unwrap();
    let program = root.join("stable-9").join(EXE);
    fs::rename(&program, root.join("kept")).unwrap();
    fs::write(program, b"replacement").unwrap();
    assert!(trial::inspect(&new, "v10.rc2", |_| true, refuse).is_err());
    assert_eq!(new.current().as_deref(), Some("v10.rc2"));
    assert_eq!(fs::read(root.join("kept")).unwrap(), b"stable-9");
}

#[test]
fn a_refused_reopen_keeps_the_restored_selection_and_the_notice() {
    let area = Scratch::new("win-reopen-refused");
    let (old, new) = switch_window(area.create());
    assert!(trial::inspect(&new, "v10.rc2", |_| true, |_| Err(std::io::ErrorKind::PermissionDenied.into())).is_err());
    assert_eq!(old.current().as_deref(), Some("stable-9"));
    assert_eq!(trial::inspect(&old, "v10.rc2", |_| false, refuse).unwrap(), Startup::Restored);
}

#[test]
fn the_healthy_timer_only_accepts_the_selected_program() {
    let area = Scratch::new("win-healthy-trial");
    let (old, new) = switch_window(area.create());
    trial::retire(&old, "stable-9").unwrap();
    trial::retire(&new, "another").unwrap();
    assert_eq!(trial::inspect(&new, "v10.rc2", |_| false, refuse).unwrap(), Startup::Normal);
    trial::retire(&new, "v10.rc2").unwrap();
    assert_eq!(trial::inspect(&new, "v10.rc2", |_| true, refuse).unwrap(), Startup::Normal);
    assert_eq!(new.current().as_deref(), Some("v10.rc2"));
    assert_eq!(new.previous().as_deref(), Some("stable-9"));
}

#[test]
fn the_launcher_and_the_record_cannot_be_substituted_after_consent() {
    let area = Scratch::new("win-trial-launcher");
    let root = area.create();
    let (_, new) = switch_window(root);
    let active = pointers(&new);
    fs::rename(new.stub(), root.join("original")).unwrap();
    fs::write(new.stub(), b"replacement").unwrap();
    assert!(trial::inspect(&new, "v10.rc2", |_| true, refuse).is_err());
    assert_eq!(pointers(&new), active);
    fs::remove_file(new.stub()).unwrap();
    fs::rename(root.join("original"), new.stub()).unwrap();
    let record = root.join(trial::TRIAL);
    let mut bytes = fs::read(&record).unwrap();
    bytes.extend_from_slice(b"../foreign\n");
    fs::write(&record, bytes).unwrap();
    assert!(trial::inspect(&new, "v10.rc2", |_| true, refuse).is_err());
    assert_eq!(pointers(&new), active);
    assert!(!root.join(recovery::RECEIPT).exists());
}

#[test]
fn retry_after_a_cut_in_the_reverse_switch_finishes_the_same_pair() {
    let area = Scratch::new("win-trial-cut");
    let root = area.create();
    let (old, new) = switch_window(root);
    let held = root.join("held");
    fs::rename(root.join(PREVIOUS), &held).unwrap();
    fs::create_dir(root.join(PREVIOUS)).unwrap();
    assert!(trial::inspect(&new, "v10.rc2", |_| true, refuse).is_err());
    assert_eq!(new.current().as_deref(), Some("v10.rc2"));
    fs::remove_dir(root.join(PREVIOUS)).unwrap();
    fs::rename(held, root.join(PREVIOUS)).unwrap();
    fs::write(root.join(PREVIOUS), way_back_text("stable-9", Some("archive")).unwrap()).unwrap();
    assert_eq!(trial::inspect(&new, "v10.rc2", |_| true, |_| Ok(ExitStatus::default())).unwrap(), Startup::Reopened);
    assert_eq!(trial::inspect(&old, "v10.rc2", |_| false, refuse).unwrap(), Startup::Restored);
    assert_eq!(old.previous().as_deref(), Some("archive"));

    // Only a new checked update from the restored window can try again.
    let (_, verified) = check_restart(&old, "v10.rc2", 7, |_| Ok(Said { version: "v10.rc2".into(), wire: 7 })).unwrap();
    let (retry, _) = begin_checked(&old, "v10.rc2", Some(&verified)).unwrap();
    retry.launch_with(|_| Ok(ExitStatus::default())).unwrap();
    assert_eq!(trial::inspect(&new, "v10.rc2", |_| false, refuse).unwrap(), Startup::Normal);
    trial::retire(&new, "v10.rc2").unwrap();
    assert_eq!(new.current().as_deref(), Some("v10.rc2"));
    assert_eq!(new.previous().as_deref(), Some("stable-9"));
}

#[cfg(windows)]
#[test]
fn the_failed_window_survives_a_sharing_violation_between_the_reverse_writes() {
    use std::os::windows::fs::OpenOptionsExt as _;
    let area = Scratch::new("win-trial-current-held");
    let root = area.create();
    let (old, new) = switch_window(root);
    let held = fs::File::options().read(true).share_mode(1).open(root.join(CURRENT)).unwrap();
    assert!(trial::inspect(&new, "v10.rc2", |_| true, refuse).is_err());
    assert_eq!(new.current().as_deref(), Some("v10.rc2"));
    assert_eq!(new.previous().as_deref(), Some("stable-9"));
    assert!(root.join(recovery::RECEIPT).is_file());
    drop(held);
    assert_eq!(trial::inspect(&new, "v10.rc2", |_| true, |_| Ok(ExitStatus::default())).unwrap(), Startup::Reopened);
    assert_eq!(trial::inspect(&old, "v10.rc2", |_| false, refuse).unwrap(), Startup::Restored);
    assert_eq!(old.previous().as_deref(), Some("archive"));
}
