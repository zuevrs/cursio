use super::*;
use crate::testkit::scratch::Scratch;
use std::fs;
use std::io;

fn window(root: &Path) -> Install {
    for version in ["base", "live", "next", "other"] {
        fs::create_dir_all(root.join(version)).unwrap();
        fs::write(root.join(version).join(EXE), version).unwrap();
    }
    fs::write(root.join(STUB), b"stub").unwrap();
    fs::write(root.join(CURRENT), b"live\r\n").unwrap();
    fs::write(root.join(PREVIOUS), b"base\r\n").unwrap();
    install_around(&root.join("live").join(EXE)).unwrap()
}

fn retry(install: &Install) -> Restart {
    let (_, verified) = check_restart(install, "next", 8, |_| Ok(Said { version: "next".into(), wire: 8 })).unwrap();
    begin_checked(install, "next", Some(&verified)).unwrap().0
}

// Process death releases the writer without running the cancellation path.
fn interrupt(handoff: Restart) {
    *handoff.decision.lock().unwrap() = Decision::Finished;
}

#[test]
fn abandoned_consent_and_failed_spawn_restore_the_way_back_before_retry() {
    let scratch = Scratch::new("win-consent-cut");
    let install = window(scratch.create());
    let before = pointers(&install);
    let work = install.root().join("live").join("draft");
    fs::write(&work, b"unsaved").unwrap();
    drop(retry(&install));
    assert_eq!(pointers(&install), before);
    let refused = retry(&install);
    refused.give_back().unwrap();
    assert!(refused.launch_with(|_| panic!("cancelled")).is_err());
    let result = retry(&install).launch_with(|command| {
        assert_eq!(command.get_program(), install.stub());
        assert_eq!(command.get_current_dir(), Some(install.root()));
        assert!(install.writer().is_err());
        Err(io::ErrorKind::PermissionDenied.into())
    });
    assert!(result.is_err());
    assert_eq!(pointers(&install), before);
    retry(&install).launch_with(|_| Ok(std::process::ExitStatus::default())).unwrap();
    recovery::resume(&install).unwrap();
    assert_eq!(install.current().as_deref(), Some("next"));
    assert_eq!(fs::read(work).unwrap(), b"unsaved");
}

#[test]
fn a_blocked_reverse_switch_survives_the_writer_and_another_install() {
    let scratch = Scratch::new("win-held-reverse");
    let root = scratch.create();
    let install = window(root);
    let other = window(&root.join("independent"));
    let before = pointers(&install);
    let held = root.join("held");
    let current = root.join(CURRENT);
    assert!(retry(&install).launch_with(|_| {
        fs::rename(&current, &held)?;
        fs::create_dir(&current)?;
        Err(io::ErrorKind::PermissionDenied.into())
    }).is_err());
    assert!(recovery::resume(&install).is_err());
    drop(retry(&other));
    assert_eq!(other.current().as_deref(), Some("live"));
    fs::remove_dir(&current).unwrap();
    fs::rename(&held, &current).unwrap();
    let reopened = install_around(&root.join("live").join(EXE)).unwrap();
    assert!(check_restart(&reopened, "next", 8, |_| {
        assert_eq!(pointers(&reopened), before);
        Err("probe".into())
    }).is_err());
    assert_eq!(pointers(&install), before);
    assert_eq!(fs::read(root.join("base").join(EXE)).unwrap(), b"base");
}

#[test]
fn a_cut_after_selection_recovers_only_the_owned_pair() {
    let scratch = Scratch::new("win-pending-cut");
    let root = scratch.create();
    let install = window(root);
    let before = pointers(&install);
    let handoff = retry(&install);
    interrupt(handoff);
    fs::write(root.join(PREVIOUS), "other").unwrap();
    let changed = pointers(&install);
    assert!(recovery::resume(&install).is_err());
    assert_eq!(pointers(&install), changed);
    fs::write(root.join(PREVIOUS), "live\r\n").unwrap();
    recovery::resume(&install).unwrap();
    recovery::resume(&install).unwrap();
    assert_eq!(pointers(&install), before);
}

#[test]
fn a_replaced_candidate_cannot_be_started_by_the_delayed_handoff() {
    let scratch = Scratch::new("win-delayed-launch");
    let install = window(scratch.create());
    let before = pointers(&install);
    let handoff = retry(&install);
    let candidate = install.exe("next").unwrap();
    fs::rename(&candidate, candidate.with_extension("saved")).unwrap();
    fs::write(&candidate, b"replacement").unwrap();
    assert!(handoff.launch_with(|_| panic!("unverified")).is_err());
    assert_eq!(pointers(&install), before);
}

#[test]
fn the_two_line_record_survives_a_second_cut_and_the_reopen_helper_waits_for_repair() {
    let area = Scratch::new("win-reopen-pending");
    let root = area.create();
    let install = window(root);
    fs::write(root.join(PREVIOUS), way_back_text("live", Some("base")).unwrap()).unwrap();
    let initial = pointers(&install);
    let programs = crate::win_install::reopen::Programs::of(&install);
    let handoff = retry(&install);
    let helper = |command: &mut Command| {
        assert_eq!(command.get_current_dir(), Some(root));
        Ok(())
    };
    assert!(crate::win_install::reopen::reopen(&programs, 31, 90, &helper).is_err());
    let kept = way_back_text("live", Some("base")).unwrap();
    fs::write(root.join(PREVIOUS), kept).unwrap();
    interrupt(handoff);
    // Recovery itself stopped after current was replaced.
    fs::write(root.join(CURRENT), initial.current.as_ref().unwrap()).unwrap();
    recovery::before_open(&install).unwrap();
    assert_eq!(pointers(&install), initial);
    crate::win_install::reopen::reopen(&programs, 31, 90, &helper).unwrap();
}

#[test]
fn a_copied_receipt_cannot_move_the_other_install_or_grant_a_launch() {
    let area = Scratch::new("win-receipt-copy");
    let first = window(area.create());
    let second = window(&first.root().join("another"));
    let pending = retry(&first);
    let receipt = recovery::RECEIPT;
    fs::copy(first.root().join(receipt), second.root().join(receipt)).unwrap();
    for name in [CURRENT, PREVIOUS] {
        fs::copy(first.root().join(name), second.root().join(name)).unwrap();
    }
    let selected = pointers(&second);
    assert!(check_restart(&second, "next", 8, |_| panic!("foreign transaction")).is_err());
    assert_eq!(pointers(&second), selected);
    let bytes = fs::read(first.root().join(receipt)).unwrap();
    fs::write(second.root().join(receipt), [bytes, b"../escape".to_vec()].concat()).unwrap();
    assert!(recovery::resume(&second).is_err());
    assert_eq!(pointers(&second), selected);
    drop(pending);
    assert_eq!(first.current().as_deref(), Some("live"));
}

#[cfg(windows)]
#[test]
fn windows_sharing_violation_on_current_is_retried_after_the_handle_closes() {
    use std::os::windows::fs::OpenOptionsExt as _;
    let area = Scratch::new("win-current-no-delete");
    let install = window(area.create());
    let initial = pointers(&install);
    let handoff = retry(&install);
    // Allow readers, deny FILE_SHARE_DELETE so atomic replacement fails.
    let held = fs::File::options().read(true).share_mode(1).open(install.root().join(CURRENT)).unwrap();
    assert!(handoff.give_back().is_err());
    assert!(handoff.launch_with(|_| panic!("refused under lock")).is_err());
    assert!(recovery::resume(&install).is_err());
    drop(held);
    recovery::resume(&install).unwrap();
    assert_eq!(pointers(&install), initial);
}

#[test]
fn refusal_during_the_first_upgrade_and_an_unavailable_previous_are_repeatable() {
    let area = Scratch::new("win-first-restart");
    let root = area.create();
    let install = window(root);
    let previous = root.join(PREVIOUS);
    fs::remove_file(&previous).unwrap();
    let initial = pointers(&install);
    let handoff = retry(&install);
    let parked = root.join("held");
    fs::rename(&previous, &parked).unwrap();
    fs::create_dir(&previous).unwrap();
    assert!(handoff.give_back().is_err());
    assert!(handoff.launch_with(|_| panic!("refused under lock")).is_err());
    assert!(recovery::resume(&install).is_err());
    fs::remove_dir(&previous).unwrap();
    fs::rename(&parked, &previous).unwrap();
    recovery::resume(&install).unwrap();
    assert_eq!(pointers(&install), initial);
    let handoff = retry(&install);
    handoff.give_back().unwrap();
    handoff.give_back().unwrap();
    assert_eq!(pointers(&install), initial);
}

#[test]
fn a_newer_selection_and_a_replaced_record_belong_to_their_own_writer() {
    let area = Scratch::new("win-selection-new-owner");
    let root = area.create();
    let install = window(root);
    let handoff = retry(&install);
    fs::write(root.join(CURRENT), "other").unwrap();
    let setup = pointers(&install);
    assert!(handoff.launch_with(|_| panic!("selection changed")).is_err());
    assert_eq!(pointers(&install), setup);

    fs::write(root.join(CURRENT), "live").unwrap();
    let handoff = retry(&install);
    let record = root.join(recovery::RECEIPT);
    fs::write(&record, b"foreign").unwrap();
    let selected = pointers(&install);
    assert!(handoff.launch_with(|_| panic!("receipt replaced")).is_err());
    assert_eq!(pointers(&install), selected);
    assert_eq!(fs::read(record).unwrap(), b"foreign");
}

#[test]
fn starting_from_the_selected_folder_after_a_cut_is_not_consent() {
    let area = Scratch::new("win-active-cut");
    let root = area.create();
    let install = window(root);
    let initial = pointers(&install);
    let handoff = retry(&install);
    interrupt(handoff);
    let selected = install_around(&root.join("next").join(EXE)).unwrap();
    recovery::resume(&selected).unwrap();
    assert_eq!(pointers(&install), initial);
    assert!(begin_checked(&install, "next", None).is_err());
    let refused = retry(&install);
    refused.give_back().unwrap();
    assert_eq!(pointers(&install), initial);
}

#[cfg(unix)]
#[test]
fn a_redirected_pending_record_cannot_consume_the_file_it_points_at() {
    let area = Scratch::new("win-receipt-link");
    let root = area.create();
    let install = window(root);
    let handoff = retry(&install);
    let record = root.join(recovery::RECEIPT);
    let draft = root.join("draft");
    fs::rename(&record, &draft).unwrap();
    let initial = fs::read(&draft).unwrap();
    crate::os_fs::symlink(&draft, &record).unwrap();
    let selected = pointers(&install);
    assert!(handoff.launch_with(|_| panic!("redirected record")).is_err());
    assert!(recovery::resume(&install).is_err());
    assert_eq!(pointers(&install), selected);
    assert_eq!(fs::read(&draft).unwrap(), initial);
    assert!(record.symlink_metadata().unwrap().is_symlink());
}

#[test]
fn a_successful_stub_wins_even_if_the_receipt_cannot_be_removed_at_exit() {
    let area = Scratch::new("win-accepted-pending");
    let root = area.create();
    let install = window(root);
    let held = root.join("held");
    let record = root.join(recovery::RECEIPT);
    retry(&install).launch_with(|_| {
        fs::rename(&record, &held)?;
        fs::create_dir(&record)?;
        Ok(std::process::ExitStatus::default())
    }).unwrap();
    let selected = pointers(&install);
    fs::remove_dir(&record).unwrap();
    fs::rename(held, record).unwrap();
    let started = install_around(&root.join("next").join(EXE)).unwrap();
    recovery::resume(&started).unwrap();
    assert_eq!(pointers(&install), selected);
    assert_eq!(install.current().as_deref(), Some("next"));
}

#[test]
fn an_interrupted_switch_cannot_reverse_a_reinstalled_target_or_launcher() {
    let area = Scratch::new("win-switch-owner");
    for name in [EXE, STUB, "base"] {
        let root = area.create().join(name);
        let install = window(&root);
        interrupt(retry(&install));
        let path = match name {
            STUB => install.stub(),
            EXE => install.exe("next").unwrap(),
            other => install.exe(other).unwrap(),
        };
        let saved = root.join("original");
        fs::rename(&path, &saved).unwrap();
        fs::write(&path, b"later setup").unwrap();
        let selected = pointers(&install);
        let replacement = install_around(&root.join("next").join(EXE)).unwrap();
        assert!(recovery::resume(&replacement).is_err());
        assert_eq!(pointers(&install), selected);
        assert!(root.join(recovery::RECEIPT).is_file());

        fs::remove_file(&path).unwrap();
        fs::rename(saved, path).unwrap();
        recovery::resume(&install).unwrap();
        assert_eq!(install.current().as_deref(), Some("live"));
        assert_eq!(install.previous().as_deref(), Some("base"));
    }
}
