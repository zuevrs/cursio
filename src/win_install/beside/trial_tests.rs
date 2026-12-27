use super::*;
use crate::win_install::pointer_text;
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

#[test]
fn a_new_way_back_after_reopening_owns_the_selection() {
    let area = Scratch::new("win-return-owner");
    let root = area.create();
    let (old, new) = switch_window(root);
    assert!(trial::inspect(&new, "v10.rc2", |_| true, |_| Err(std::io::ErrorKind::NotConnected.into())).is_err());
    let restored = pointers(&old);
    fs::write(root.join(PREVIOUS), pointer_text("v10.rc2").unwrap()).unwrap();
    let changed = pointers(&old);
    assert!(trial::inspect(&old, "v10.rc2", |_| false, refuse).is_err());
    assert_eq!(pointers(&old), changed);
    fs::write(root.join(PREVIOUS), restored.previous.unwrap()).unwrap();
    assert_eq!(trial::inspect(&old, "v10.rc2", |_| false, refuse).unwrap(), Startup::Restored);
}

#[test]
fn a_different_pending_switch_cannot_borrow_a_failed_launch() {
    let area = Scratch::new("win-mixed-switch");
    let root = area.create();
    let (old, new) = switch_window(root);
    fs::write(root.join(CURRENT), pointer_text("stable-9").unwrap()).unwrap();
    fs::remove_file(root.join(PREVIOUS)).unwrap();
    let (_, verified) = check_restart(&old, "v10.rc2", 6, |_| Ok(Said { version: "v10.rc2".into(), wire: 6 })).unwrap();
    let (restart, _) = begin_checked(&old, "v10.rc2", Some(&verified)).unwrap();
    *restart.decision.lock().unwrap() = Decision::Finished;
    drop(restart);
    let selected = pointers(&new);
    assert!(trial::inspect(&new, "v10.rc2", |_| true, refuse).is_err());
    assert_eq!(pointers(&new), selected);
}

#[test]
fn an_incomplete_source_waits_for_repair_and_a_fresh_downgrade_can_succeed() {
    let area = Scratch::new("win-repair-source");
    let root = area.create();
    let (old, new) = switch_window(root);
    let source = old.exe("stable-9").unwrap();
    let original = fs::metadata(&source).unwrap();
    let selected = pointers(&new);
    fs::write(&source, b"").unwrap();
    assert!(trial::inspect(&new, "v10.rc2", |_| true, refuse).is_err());
    assert_eq!(pointers(&new), selected);
    fs::write(&source, b"stable-9").unwrap();
    fs::File::options().write(true).open(&source).unwrap().set_modified(original.modified().unwrap()).unwrap();
    assert_eq!(trial::inspect(&new, "v10.rc2", |_| true, |_| Ok(ExitStatus::default())).unwrap(), Startup::Reopened);
    assert_eq!(trial::inspect(&old, "v10.rc2", |_| false, refuse).unwrap(), Startup::Restored);

    let (_, verified) = check_restart(&old, "archive", 7, |_| Ok(Said { version: "archive".into(), wire: 7 })).unwrap();
    let (restart, _) = begin_checked(&old, "archive", Some(&verified)).unwrap();
    restart.launch_with(|_| Ok(ExitStatus::default())).unwrap();
    let selected = install_around(&root.join("archive").join(EXE)).unwrap();
    assert_eq!(trial::inspect(&selected, "v10.rc2", |_| true, refuse).unwrap(), Startup::Normal);
    trial::retire(&selected, "archive").unwrap();
    assert_eq!(selected.current().as_deref(), Some("archive"));
    assert_eq!(selected.previous().as_deref(), Some("stable-9"));
    assert!(!root.join(trial::TRIAL).exists());
}

#[test]
fn changing_the_trial_during_the_failure_check_invalidates_the_result_even_with_the_same_time() {
    let area = Scratch::new("win-trial-changed");
    let root = area.create();
    let (_, new) = switch_window(root);
    let path = root.join(trial::TRIAL);
    let before = pointers(&new);
    let result = trial::inspect(&new, "v10.rc2", |time| {
        let bytes = fs::read(&path).unwrap();
        let text = String::from_utf8(bytes).unwrap();
        fs::write(&path, text.replace("\narchive\n", "\n\n")).unwrap();
        fs::File::options().write(true).open(&path).unwrap().set_modified(time).unwrap();
        true
    }, refuse).unwrap();
    assert_eq!(result, Startup::Normal);
    assert_eq!(pointers(&new), before);
}

#[test]
fn an_older_receipt_needs_the_matching_trial_to_finish_a_reverse_switch() {
    let area = Scratch::new("win-legacy-restart");
    let root = area.create();
    let (old, new) = switch_window(root);
    let path = root.join(trial::TRIAL);
    let bytes = fs::read_to_string(&path).unwrap();
    let (header, rest) = bytes.split_once('\n').unwrap();
    let (_, layout) = rest.split_once('\n').unwrap();
    let legacy = format!("{}\n{layout}", recovery::binding(&new, "stable-9").unwrap());
    fs::write(root.join(recovery::RECEIPT), &legacy).unwrap();
    fs::remove_file(&path).unwrap();
    let selected = pointers(&new);
    assert!(recovery::resume(&new).is_err());
    assert_eq!(pointers(&new), selected);
    fs::write(&path, format!("{header}\n{legacy}")).unwrap();
    assert_eq!(trial::inspect(&new, "v10.rc2", |_| true, |_| Ok(ExitStatus::default())).unwrap(), Startup::Reopened);
    assert_eq!(trial::inspect(&old, "v10.rc2", |_| false, refuse).unwrap(), Startup::Restored);
    assert_eq!(old.previous().as_deref(), Some("archive"));
}

#[test]
fn losing_the_install_during_the_failure_check_leaves_a_retry_after_it_returns() {
    let area = Scratch::new("win-missing-root");
    let root = area.create().join("mounted");
    let parked = area.path().join("unavailable");
    let (old, new) = switch_window(&root);
    let selected = pointers(&new);
    assert!(trial::inspect(&new, "v10.rc2", |_| {
        fs::rename(&root, &parked).unwrap();
        true
    }, refuse).is_err());
    assert!(!root.exists());
    fs::rename(parked, &root).unwrap();
    assert_eq!(pointers(&new), selected);
    assert_eq!(trial::inspect(&new, "v10.rc2", |_| true, |_| Ok(ExitStatus::default())).unwrap(), Startup::Reopened);
    assert_eq!(trial::inspect(&old, "v10.rc2", |_| false, refuse).unwrap(), Startup::Restored);
}

#[test]
fn an_explicit_selection_can_start_after_the_abandoned_build_is_removed() {
    let area = Scratch::new("win-user-selection");
    let root = area.create();
    let (old, _) = switch_window(root);
    fs::write(root.join(CURRENT), pointer_text("archive").unwrap()).unwrap();
    fs::write(root.join(PREVIOUS), pointer_text("stable-9").unwrap()).unwrap();
    fs::remove_file(root.join("v10.rc2").join(EXE)).unwrap();
    let selected = install_around(&root.join("archive").join(EXE)).unwrap();
    let before = pointers(&selected);
    assert_eq!(trial::inspect(&selected, "v10.rc2", |_| true, refuse).unwrap(), Startup::Normal);
    assert_eq!(pointers(&old), before);
}

#[test]
fn restored_child_can_arrive_before_the_launcher_returns() {
    let area = Scratch::new("win-return-overlap");
    let root = area.create();
    let (old, new) = switch_window(root);
    let version = new.current().unwrap();
    std::thread::scope(|scope| {
        let mut child = None;
        let result = trial::inspect(&new, &version, |_| true, |_| {
            child = Some(scope.spawn(|| trial::inspect(&old, &version, |_| false, refuse)));
            // The stub has created the child but has yet to exit.
            std::thread::sleep(std::time::Duration::from_millis(50));
            Ok(ExitStatus::default())
        });
        assert_eq!(result.unwrap(), Startup::Reopened);
        assert_eq!(child.unwrap().join().unwrap().unwrap(), Startup::Restored);
    });
    assert_eq!(old.previous().as_deref(), Some("archive"));
    assert_eq!(trial::inspect(&old, &version, |_| false, refuse).unwrap(), Startup::Normal);
}
