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
