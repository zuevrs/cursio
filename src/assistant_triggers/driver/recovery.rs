use super::Woke;
use super::super::fixtures::{How, Rig, T0};
use super::super::record::Quota;
use crate::assistant_tasks::record::Access;

#[test]
fn settling_before_exit_consumes_the_editors_last_write_on_restart() {
    let rig = Rig::new("edit-exit");
    // Edit access now needs a base commit to open its own Worktree.
    crate::testkit::small::git_ok(&rig.world.root, &["init", "-q"]);
    crate::testkit::small::git_ok(&rig.world.root, &["commit", "--allow-empty", "-qm", "Start example"]);
    let id = rig.trigger_with(r#"on file_changed "src/**/*.rs" debounce 5s"#, Access::Edit, Quota::default());
    rig.run(|process| {
        rig.arm(process, &id, T0);
        process.driver.step(T0 + 10);
        rig.sight.files("user-edit");
        process.driver.step(T0 + 20);
        assert_eq!(process.driver.step(T0 + 30).woke, vec![(id.clone(), Woke::Started { n: 2 })]);
        rig.sight.files("editor-output");
        rig.end(&rig.task_of(&id, 2), How::Done("updated"));
        assert_eq!(process.driver.settle(T0 + 31), 1);
    });
    rig.run(|process| {
        for offset in [40, 50, 60] {
            assert!(process.driver.step(T0 + offset).woke.is_empty());
        }
        assert_eq!(rig.book().get(&id).unwrap().cursor.baseline.as_deref(), Some("editor-output"));
    });
}

#[test]
fn an_enabled_record_without_approval_cannot_launch_after_restart() {
    let rig = Rig::new("missing-approval");
    let id = rig.trigger("every 1h");
    rig.run(|process| rig.arm(process, &id, T0));
    rig.world.triggers.change(|book| {
        let at = book.slot(&id)?;
        book.trigger_mut(at).approved = None;
        Ok(())
    }).unwrap();
    let before = rig.agents.asked();
    rig.run(|process| {
        process.driver.step(T0 + 3600);
        process.driver.step(T0 + 7200);
    });
    assert_eq!(rig.agents.asked(), before);
    assert!(!rig.book().get(&id).unwrap().is_enabled());
}

#[test]
fn an_open_question_survives_restart_and_holds_a_second_slot() {
    let rig = Rig::new("waiting-restart");
    let id = rig.trigger_with("every 1h", Access::Read, Quota { at_once: 2, ..Quota::default() });
    rig.run(|process| {
        rig.arm(process, &id, T0);
        assert_eq!(process.driver.step(T0 + 3600).woke, vec![(id.clone(), Woke::Started { n: 2 })]);
        rig.ask(&rig.task_of(&id, 2), "Which folder?");
    });
    let before = rig.agents.asked();
    rig.run(|process| {
        process.driver.step(T0 + 7200);
        process.driver.step(T0 + 3600);
        process.driver.step(T0 + 7200);
    });
    assert_eq!(rig.agents.asked(), before);
    assert_eq!(rig.book().get(&id).unwrap().cursor.seq, 3);
}

#[test]
fn an_old_conversations_report_cannot_become_the_result_of_a_new_run() {
    let rig = Rig::new("old-report");
    let id = rig.trigger("every 1h");
    rig.run(|process| {
        rig.arm(process, &id, T0);
        let old = rig.task(&rig.task_of(&id, 1)).report.unwrap();
        process.driver.step(T0 + 3600);
        let task = rig.task_of(&id, 2);
        rig.end(&task, How::Done("new result"));
        rig.edit_task(&task, |op| {
            assert_ne!(op.child.as_ref().unwrap().native, old.link.thread);
            op.report = Some(old);
        });
        process.driver.settle(T0 + 3610);
        assert!(rig.receipt(&id, 2).why.is_empty());
    });
}

#[test]
fn another_window_handles_a_change_and_revert_before_the_first_window_checks_again() {
    let rig = Rig::new("watch-reverted");
    let id = rig.trigger(r#"on file_changed "assets/*.toml" debounce 15s"#);
    rig.run(|process| {
        rig.arm(process, &id, T0);
        rig.sight.files("original");
        let first = &process.driver;
        first.step(T0 + 5);
        rig.sight.files("delta");
        assert!(first.step(T0 + 10).woke.is_empty());
        rig.run(|other| {
            for (at, content) in [(11, "delta"), (28, "original")] {
                rig.sight.files(content);
                assert!(other.driver.step(T0 + at).woke.is_empty());
                assert!(matches!(other.driver.step(T0 + at + 15).woke.as_slice(), [(_, Woke::Started { .. })]));
                rig.end(&rig.task_of(&id, rig.last(&id).n), How::Done("checked"));
            }
            other.driver.settle(T0 + 44);
        });
        let asked = rig.agents.asked();
        rig.sight.files("delta");
        assert!(first.step(T0 + 45).woke.is_empty());
        rig.sight.files("intermediate");
        assert!(first.step(T0 + 51).woke.is_empty());
        assert_eq!(rig.agents.asked(), asked);
        assert!(matches!(first.step(T0 + 66).woke.as_slice(), [(_, Woke::Started { .. })]));
    });
    rig.run(|process| assert!(process.driver.step(T0 + 91).woke.is_empty()));
}

#[test]
fn an_older_saved_cursor_cannot_start_a_run_before_the_first_enabled_interval() {
    let rig = Rig::new("activation-boundary");
    let id = rig.trigger("every 37m");
    rig.run(|process| rig.arm(process, &id, T0));
    rig.world.triggers.change(|book| {
        let slot = book.slot(&id)?;
        book.trigger_mut(slot).cursor.handled = Some(T0 - 120);
        Ok(())
    }).unwrap();
    let asked = rig.agents.asked();
    let due = T0 + 37 * 60;
    rig.run(|process| assert!(process.driver.step(due - 120).woke.is_empty()));
    assert_eq!(rig.agents.asked(), asked);
    rig.run(|process| assert_eq!(process.driver.step(due).woke, vec![(id.clone(), Woke::Started { n: 2 })]));
    rig.run(|process| {
        assert!(process.driver.step(T0).woke.is_empty());
        assert!(process.driver.step(due).woke.is_empty());
    });
    assert_eq!(rig.agents.asked(), asked + 1);
}

#[test]
fn a_returning_folder_establishes_a_baseline_and_the_next_change_dispatches_once() {
    use super::super::watch::Trouble;

    let rig = Rig::new("returning-folder");
    let id = rig.trigger(r#"on file_changed "docs/*.md" debounce 5s"#);
    rig.run(|process| {
        rig.arm(process, &id, T0);
        rig.sight.files("before");
        process.driver.step(T0 + 10);
        rig.sight.fail(Trouble::Missing("offline".into()));
        process.driver.step(T0 + 20);
    });
    let asked = rig.agents.asked();
    assert!(rig.book().get(&id).unwrap().cursor.baseline.is_none());
    rig.sight.files("while-away");
    rig.run(|process| {
        for offset in [100, 110] {
            assert!(process.driver.step(T0 + offset).woke.is_empty());
        }
        assert_eq!(rig.agents.asked(), asked);
        rig.sight.files("after-return");
        assert!(process.driver.step(T0 + 120).woke.is_empty());
        assert_eq!(process.driver.step(T0 + 130).woke, vec![(id.clone(), Woke::Started { n: 3 })]);
        rig.end(&rig.task_of(&id, 3), How::Done("checked"));
    });
    rig.run(|process| {
        for offset in [140, 150] {
            assert!(process.driver.step(T0 + offset).woke.is_empty());
        }
    });
    assert_eq!(rig.agents.asked(), asked + 1);
}

#[test]
fn a_suspended_worker_cannot_dispatch_a_claim_already_closed_by_another_window() {
    use super::Granted;

    let rig = Rig::new("closed-claim");
    let id = rig.trigger("every 2h");
    rig.run(|process| rig.arm(process, &id, T0));
    let before = rig.last(&id);
    let asked = rig.agents.asked();
    rig.run(|process| {
        let book = rig.book();
        let one = book.get(&id).unwrap();
        let stale = Granted { trigger: id.clone(), n: before.n };
        assert!(matches!(process.driver.start(one, &stale, &super::Advance::Nothing, None, None, T0 + 1,
            crate::assistants::holder::Activation::read(one.assistant.as_str()).unwrap(), None), Woke::Quiet(_)));
    });
    assert_eq!(rig.agents.asked(), asked);
    assert_eq!(rig.last(&id), before);
}

#[test]
fn a_quiet_watch_losing_approval_stops_before_reading_the_project() {
    let rig = Rig::new("quiet-approval");
    let id = rig.trigger(r#"on file_changed "reports/*.csv" debounce 10s"#);
    rig.run(|process| rig.arm(process, &id, T0));
    rig.world.triggers.change(|book| {
        let at = book.slot(&id)?;
        book.trigger_mut(at).approved = None;
        Ok(())
    }).unwrap();
    let before = (rig.sight.looks(), rig.agents.asked());
    let step = rig.run(|process| process.driver.step(T0 + 17));
    assert!(matches!(step.woke.as_slice(), [(watch, Woke::Refused { n: None, .. })] if watch == &id));
    assert!(!rig.book().get(&id).unwrap().is_enabled());
    assert_eq!((rig.sight.looks(), rig.agents.asked()), before);
    rig.run(|process| {
        process.driver.resume(&id, T0 + 30).unwrap();
        rig.sight.fail(super::super::watch::Trouble::TooBroad("scan limit".into()));
        let paused = process.driver.step(T0 + 40);
        assert!(matches!(paused.woke.as_slice(), [(watch, Woke::Quiet(_))] if watch == &id));
        assert_eq!(process.driver.step(T0 + 400).looks, 0);
    });
}

#[test]
fn reopening_a_window_cannot_accelerate_a_failed_file_launch_into_a_pause() {
    use super::super::fixtures::Reply;
    use super::super::record::{Pause, State};

    let rig = Rig::new("watch-retry-clock");
    let id = rig.trigger(r#"on file_changed "notes/*.txt" debounce 5s"#);
    rig.run(|process| rig.arm(process, &id, T0));
    rig.sight.files("original");
    rig.run(|process| process.driver.step(T0 + 5));
    rig.agents.script([Reply::Nothing("launch refused"); crate::runs::GUARD_AFTER]);
    let before = rig.agents.asked();
    for attempt in 0..crate::runs::GUARD_AFTER {
        let start = T0 + 20 + attempt as i64 * (super::TROUBLE_BACKOFF + 10);
        rig.sight.files("latest");
        rig.run(|process| {
            assert!(process.driver.step(start).woke.is_empty());
            assert!(matches!(process.driver.step(start + 5).woke.as_slice(), [(_, Woke::Refused { n: Some(_), .. })]));
        });
        rig.run(|process| {
            for offset in [6, 12, 19] {
                assert!(process.driver.step(start + offset).woke.is_empty());
            }
        });
        assert_eq!(rig.agents.asked(), before + attempt + 1);
    }
    assert!(matches!(rig.book().get(&id).unwrap().state, State::Paused { why: Pause::Failures, .. }));
    let resumed = T0 + 1800;
    rig.run(|process| {
        process.driver.resume(&id, resumed).unwrap();
        process.driver.step(resumed);
        rig.sight.files("next");
        assert!(process.driver.step(resumed + 6).woke.is_empty());
        assert!(matches!(process.driver.step(resumed + 12).woke.as_slice(), [(_, Woke::Started { .. })]));
    });
}

#[test]
fn a_late_scope_refusal_belongs_to_the_approval_that_made_the_claim() {
    use super::super::door::{Barred, Launched};
    use super::super::fixtures::time_want;
    use super::super::record::Stage;
    use super::{Caps, Decision};

    let rig = Rig::new("late-scope");
    let id = rig.trigger("every 23m");
    rig.run(|process| rig.arm(process, &id, T0));
    let mut book = rig.book();
    let due = T0 + 23 * 60;
    let want = time_want(&book, &id, due);
    let Decision::Go(grant) = book.decide(&want, &Caps::default(), due).unwrap() else { panic!() };
    let update = super::super::settle::follow(book.receipt(&id, grant.n).unwrap(), None, &Default::default(),
        due + super::super::settle::CLAIM_GRACE + 1).unwrap();
    book.apply(&update, due + 1000).unwrap();
    let refused = Launched::Refused(Barred::Scope("permission withdrawn".into()));
    let mut current = book.clone();
    current.landed(&id, grant.n, &refused, due + 1001).unwrap();
    assert!(!current.get(&id).unwrap().is_enabled());

    let approved = book.get(&id).unwrap().approved.clone().unwrap();
    book.pause(&id, super::Pause::Manual, "", due + 1001).unwrap();
    book.resume(&id, approved, due + 1002).unwrap();
    book.landed(&id, grant.n, &refused, due + 1003).unwrap();
    assert!(book.get(&id).unwrap().is_enabled());
    assert_eq!(book.receipt(&id, grant.n).unwrap().stage, Stage::Skipped);
}

#[test]
fn a_refused_launch_does_not_hide_the_next_edit_in_the_same_window() {
    use super::super::fixtures::Reply;

    let rig = Rig::new("watch-new-content");
    let id = rig.trigger(r#"on file_changed "lib/**/*.ts" debounce 10s"#);
    rig.run(|process| {
        rig.arm(process, &id, T0);
        let driver = &process.driver;
        rig.sight.files("initial");
        driver.step(T0 + 5);
        rig.agents.script([Reply::Nothing("launch declined")]);
        let before = rig.agents.asked();
        rig.sight.files("first");
        assert!(driver.step(T0 + 12).woke.is_empty());
        assert!(matches!(driver.step(T0 + 22).woke.as_slice(), [(_, Woke::Refused { n: Some(_), .. })]));
        assert!(rig.receipt(&id, 2).task.is_none());
        assert!(driver.step(T0 + 27).woke.is_empty());
        assert!(driver.step(T0 + 37).woke.is_empty());
        rig.sight.files("revised");
        assert!(driver.step(T0 + 42).woke.is_empty());
        assert_eq!(driver.step(T0 + 52).woke, vec![(id.clone(), Woke::Started { n: 3 })]);
        rig.end(&rig.task_of(&id, 3), How::Done("checked"));
        assert!(driver.step(T0 + 60).woke.is_empty());
        assert_eq!(rig.agents.asked(), before + 2);
    });
    rig.run(|process| assert!(process.driver.step(T0 + 100).woke.is_empty()));
}

#[test]
fn alternating_edits_keep_their_own_retry_delays_across_restart() {
    use super::super::fixtures::Reply;

    let rig = Rig::new("alternating-refusals");
    let id = rig.trigger(r#"on file_changed "resources/*.ini" debounce 5s"#);
    rig.run(|process| rig.arm(process, &id, T0));
    rig.sight.files("base");
    rig.run(|process| process.driver.step(T0 + 5));
    rig.agents.script([Reply::Nothing("launch refused"); 2]);
    let before = rig.agents.asked();
    for (offset, change) in [(12, "first"), (26, "second"), (39, "first")] {
        rig.sight.files(change);
        rig.run(|process| {
            assert!(process.driver.step(T0 + offset).woke.is_empty());
            process.driver.step(T0 + offset + 5);
        });
    }
    assert_eq!(rig.agents.asked(), before + 2);
    let retry = T0 + 17 + super::TROUBLE_BACKOFF;
    rig.run(|process| {
        assert!(process.driver.step(retry).woke.is_empty());
        assert!(matches!(process.driver.step(retry + 5).woke.as_slice(), [(_, Woke::Started { .. })]));
    });
    rig.run(|process| assert!(process.driver.step(retry + 17).woke.is_empty()));
    assert_eq!(rig.agents.asked(), before + 3);
}

#[test]
fn a_preset_survives_restart_but_a_typed_copy_keeps_the_normal_deadline() {
    use super::super::event::{CHECK_IN, WHEN_FOUR_HOURS};
    use super::super::fixtures::parent;
    use super::super::make::Make;

    let rig = Rig::new("preset-restart");
    let world = &rig.world;
    let request = || Make {
        assistant: world.owner.clone(),
        folder: world.root.clone(),
        name: "Local review".into(),
        when: WHEN_FOUR_HOURS.into(),
        tz: None,
        brief: CHECK_IN.into(),
        access: Access::Read,
        source: parent("parent-1"),
        quota: Quota::default(),
    };
    let store = &world.triggers;
    let id = store.make_check_in(&world.people, &world.tasks, request(), T0).unwrap();
    assert!(store.make_check_in(&world.people, &world.tasks, request(), T0).is_err());
    let copy = store.make(&world.people, &world.tasks, request(), T0).unwrap();
    let book = rig.book();
    let original = book.get(&id).unwrap();
    assert!(original.catches_up());
    assert!(!book.get(&copy).unwrap().catches_up());
    let mut forged = book.get(&copy).unwrap().clone();
    forged.other = original.other.clone();
    assert!(!forged.catches_up());
    let mut modified = original.clone();
    modified.access = Access::Edit;
    assert!(!modified.catches_up());
    modified = original.clone();
    modified.brief.push('!');
    assert!(!modified.catches_up());
    modified = original.clone();
    modified.other.clear();
    assert_ne!(modified.digest(), original.digest());

    // Anchor to local noon so the first overdue tick is still today.
    let zone = crate::zone::Zone::local();
    let noon = T0 + 12 * 3600 - zone.local_of(T0).rem_euclid(crate::zone::DAY);
    let wake = noon + 5 * 3600;
    rig.run(|process| {
        rig.arm(process, &id, noon);
        rig.arm(process, &copy, noon);
    });
    rig.run(|process| {
        assert_eq!(process.driver.step(wake).woke, vec![(id.clone(), Woke::Started { n: 2 })]);
    });
    let before = rig.agents.asked();
    rig.run(|process| {
        assert!(process.driver.step(wake + 1).woke.is_empty());
        assert!(process.driver.step(wake - 1).woke.is_empty());
    });
    assert_eq!(rig.agents.asked(), before);
}
