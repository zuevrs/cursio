use super::*;
use crate::testkit::assistants as made;
use crate::assistants::{agent::{Facts, Part}, binding::Identity, opening, permit::SideThread, reopen};

fn sample(n: usize) -> Suggestion {
    Suggestion::new("source", &n.to_string(), format!("item {n}"), "reason".into(), n.to_string(), format!("ask {n}"), 100)
}

#[test]
fn wall_clock_slots_skip_nights_and_the_weekend_for_the_default() {
    let zone = Zone::fixed("local", 10800);
    let at = |day, hour: i64| zone::days_from_civil(2026, 12, day) * 86400 + (hour - 3) * 3600;
    assert_eq!(Cadence::Off.next(at(25, 9), &zone), None);
    assert_eq!(Cadence::default().next(at(25, 20), &zone), Some(at(28, 8)));
    assert_eq!(Cadence::Weekdays.next(at(25, 8), &zone), Some(at(25, 12)));
    assert_eq!(Cadence::TwoHours.next(at(26, 10), &zone), Some(at(26, 12)));
    assert_eq!(Cadence::Twice.next(at(25, 8), &zone), Some(at(25, 13)));
    assert_eq!(Cadence::Morning.next(at(26, 8), &zone), Some(at(27, 8)));
}

#[test]
fn up_next_ranks_deduplicates_and_only_marks_visible_items() {
    let mut board = Board::default();
    let mut batch = vec![(3, sample(0)), (3, sample(0)), (0, sample(1))];
    batch.extend((2..10).map(|i| (4, sample(i))));
    board.refresh(batch.clone(), 100);
    assert_eq!(board.items.len(), 5);
    assert_eq!(board.items[0].id, sample(1).id);
    assert_eq!(board.unseen(), 5);
    board.mark_seen(3);
    board.refresh(batch, 200);
    assert_eq!(board.unseen(), 2);
    assert_eq!(board.items[0].created_at, 100);
    board.mark_seen(5);
    assert_eq!(board.unseen(), 0);
}

#[test]
fn unsent_draft_and_dismissal_survive_restart_and_late_results() {
    let path = crate::testkit::scratch::fresh("bot-board").join("store.json");
    let batch = || (0..5).map(|i| (1, sample(i))).collect();
    let first = Activity::change(&path, |s| {
        s.focus = "release".into();
        s.cadence = Cadence::Twice;
        let board = s.projects.entry("a".into()).or_default();
        board.refresh(batch(), 100);
        assert!(board.draft("gone", false).is_err());
        assert!(board.draft(&sample(0).id, true).is_err());
        assert_eq!(board.draft(&sample(0).id, false)?, sample(0).ask);
        board.hide(&sample(0).id, true)?;
        board.hide(&sample(1).id, false)?;
        assert!(board.draft(&sample(1).id, false).is_err());
        Ok(())
    }).unwrap();
    assert_eq!(Activity::read(&path).unwrap(), first);
    assert!(first.projects["a"].items[0].started);
    let again = Activity::change(&path, |s| {
        s.projects.get_mut("a").unwrap().refresh(batch(), 300);
        s.projects.entry("b".into()).or_default().refresh(batch(), 300);
        Ok(())
    }).unwrap();
    assert_eq!(again.projects["a"].unseen(), 3);
    assert_eq!(again.projects["b"].unseen(), 5);
    assert!(again.projects["a"].draft(&sample(0).id, false).is_err());
    let refused = Activity::change(&path, |s| { s.projects.clear(); Err("refused".to_owned()) });
    assert!(refused.is_err());
    assert_eq!(Activity::read(&path).unwrap(), again);
}

fn row(group: Group) -> Task {
    Task { id: "task".into(), title: "review".into(), goal: "ship".into(), changed: 100, status: group, worker: None, attempts: Vec::new() }
}

#[test]
fn all_groups_and_thresholds_respect_live_work_and_snooze_expiry() {
    use Group::*;
    let mut mark = Mark::default();
    let mut task = row(Planned);
    for group in [NeedsYou, Working, Waiting, Planned, Closed] {
        task.status = group;
        assert_eq!(mark.group(&task, super::Stale::Seven, 101, false), group);
    }
    task.status = Working;
    for (limit, days) in [(super::Stale::Three, 3), (super::Stale::Five, 5), (super::Stale::Seven, 7), (super::Stale::Fourteen, 14)] {
        let when = 100 + days * 86400;
        assert_eq!(mark.group(&task, limit, when - 1, false), Working);
        assert_eq!(mark.group(&task, limit, when, false), Stale);
        assert_eq!(mark.group(&task, limit, when, true), Working);
        assert_eq!(mark.group(&row(NeedsYou), limit, when, false), NeedsYou);
    }
    let now = 100 + 30 * 86400;
    let limit = super::Stale::Never;
    assert_eq!(mark.group(&task, limit, now, false), Working);
    mark.apply(Action::Snooze(3), now);
    assert_eq!(mark.group(&task, limit, now, false), Snoozed);
    assert_eq!(mark.group(&task, super::Stale::Three, now + 3 * 86400, false), Working);
    mark.apply(Action::Wake, now);
    assert_eq!(mark.group(&task, limit, now, false), Working);
    mark.apply(Action::Close, now);
    assert_eq!(mark.group(&task, limit, now, false), Closed);
    mark.apply(Action::Clear, now);
    assert!(mark.cleared);
    mark.apply(Action::Reopen, now);
    assert!(!mark.cleared);
    assert_eq!(mark.group(&row(Closed), limit, now, false), Planned);
}

#[test]
fn attempts_update_in_place_and_evidence_round_trips() {
    let path = crate::testkit::scratch::fresh("bot-evidence").join("activity.json");
    let mut task = row(Group::Working);
    let mut board = Board::default();
    for number in [1, 1, 3] {
        task.attempts = vec![Attempt { number, round: 0, at: 100, outcome: "failed".into(), summary: "exit 1".into(),
            evidence: Evidence { thread: Some("session".into()), paths: vec!["src/test.rs".into()],
                checks: Some(crate::assistant_tasks::evidence::Tally { failed: 1, ..Default::default() }), partial: false, review_pending: false, receipt: None, warnings: None } }];
        board.observe(vec![task.clone()], 100);
    }
    assert_eq!(board.tasks[0].attempts.len(), 2);
    let state = Activity::change(&path, |s| { s.stale = Stale::Never; s.projects.insert("x".into(), board); Ok(()) }).unwrap();
    assert_eq!(Activity::read(&path).unwrap(), state);
    assert_eq!(state.projects["x"].tasks[0].attempts[1].number, 3);
}

#[test]
fn explicit_agent_stays_on_its_own_thread_and_cannot_borrow_a_parent() {
    let path = made::place("side-provider");
    let store = made::store_at(&path);
    let root = path.parent().unwrap().join("scope");
    std::fs::create_dir_all(&root).unwrap();
    let id = store.create(made::personal("Ada")).unwrap();
    store.allow_folder(&id, 1, &root).unwrap();
    let clear = store.clear(&id, "", &root).unwrap();
    let default = Identity { agent: "claude".into(), ..Default::default() };
    let parent = opening::remember(&store, &id, &clear, &default, "home").unwrap();
    let other = Identity { agent: "codex".into(), ..Default::default() };
    let mut seat = made::seat("codex");
    seat.model = Some("local-model".into());
    let snapshot = store.read();
    let choice = |seat: &crate::assistants::record::Seat, facts: &Facts| SideThread::authorize(&snapshot, &id, &parent, &clear, seat, facts);
    assert!(choice(&seat, &Facts { switched_off: true, ..Default::default() }).is_err());
    assert!(choice(&made::seat("unknown-provider"), &Facts::default()).is_err());
    let ticket = choice(&seat, &Facts::default()).unwrap();
    assert!(opening::save_side(&store, &ticket, &clear, &other, "home").is_err());
    assert!(opening::save_side(&store, &ticket, &clear, &default, "wrong-agent").is_err());
    assert!(opening::save_session(&store, &id, &clear, &other, "wrong", Some(&parent)).is_err());
    let key = opening::save_side(&store, &ticket, &clear, &other, "side").unwrap();
    let after = made::store_at(&path).read();
    let (owner, tie) = after.sole_holder_of("side").unwrap();
    assert_eq!(owner.id, id);
    assert_eq!(owner.talks, made::seat("claude"));
    assert_eq!(owner.thread_seat(tie), Some(seat));
    assert_eq!(after.binding_of(&id, Part::Talks, &clear.project).unwrap().id, parent);
    assert!(after.binding_for_use(&id, &key, &default, &clear.project).is_err());
    assert!(after.binding_for_use(&id, &key, &other, &clear.project).is_ok());
    assert!(reopen::eligible(&after, &id, tie));
    assert_eq!(reopen::draft_owner(&after, "side", "codex", &root), Some((&id, &clear.project)));
    assert!(reopen::draft_owner(&after, "side", "claude", &root).is_none());
    store.close_binding(&id, &parent).unwrap();
    assert!(opening::save_side(&store, &ticket, &clear, &other, "late").is_err());
}

#[test]
fn fixed_git_reads_exclude_parent_repositories_and_redirected_markers() {
    use crate::assistant_triggers::patrol::look_in;
    let path = made::place("local-signals");
    let store = made::store_at(&path);
    let root = path.parent().unwrap().join("repo");
    std::fs::create_dir_all(root.join("child")).unwrap();
    let git = |args: &[&str]| {
        assert!(crate::os_exec::command("git").current_dir(&root)
            .args(["-c", "user.name=Stand In", "-c", "user.email=local@example.invalid", "-c", "core.hooksPath=/dev/null"])
            .args(args).output().unwrap().status.success());
    };
    git(&["init", "-q", "-b", "local"]);
    git(&["commit", "--allow-empty", "-qm", "test calendar"]);
    crate::atomic_file::write(&root.join("change.txt"), b"local", crate::atomic_file::PRIVATE).unwrap();
    let id = store.create(made::personal("Ada")).unwrap();
    store.allow_folder(&id, 1, &root).unwrap();
    let clear = store.clear(&id, "", &root).unwrap();
    let signals = look_in(&clear, "calendar").unwrap();
    assert!(signals.dirty.contains(&"change.txt".to_owned()));
    assert_eq!(signals.commits.len(), 1);
    assert!(signals.ahead.is_none());
    git(&["remote", "add", "origin", "."]);
    git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(&["branch", "--set-upstream-to=origin/main", "local"]);
    assert!(look_in(&clear, "").unwrap().ahead.is_none());
    git(&["commit", "--allow-empty", "-qm", "first"]);
    git(&["commit", "--allow-empty", "-qm", "second"]);
    let ahead = look_in(&clear, "").unwrap().ahead.unwrap();
    assert_eq!((ahead.branch.as_str(), ahead.count), ("local", 2));
    git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    assert!(look_in(&clear, "").unwrap().ahead.is_none());
    assert!(look_in(&clear, "other").unwrap().commits.is_empty());
    let sub = store.clear(&id, "", &root.join("child")).unwrap();
    assert!(look_in(&sub, "").is_none());
    let mut nested = sub.clone();
    nested.root = nested.folder.clone();
    assert!(look_in(&nested, "").unwrap().dirty.is_empty());
    #[cfg(unix)] {
        std::os::unix::fs::symlink(root.join(".git"), nested.root.join(".git")).unwrap();
        assert!(look_in(&nested, "").is_none());
    }
    git(&["config", "filter.custom.clean", "false"]);
    assert!(look_in(&clear, "").is_none());
}

#[test]
fn losing_a_task_does_not_remove_a_similarly_named_local_file() {
    let mut board = Board::default();
    let mut task = row(Group::Waiting);
    task.id = "task-example".into();
    let item = |kind, key: &str| Suggestion::new(kind, key, task.title.clone(), String::new(),
        task.id.clone(), String::new(), 100);
    board.observe(vec![task.clone()], 100);
    board.refresh(vec![(1, item("task", "task-example:100")), (2, item("dirty", &task.id))], 100);
    board.observe(vec![task.clone()], 101);
    assert_eq!(board.unseen(), 2);
    board.observe(vec![], 102);
    assert_eq!(board.items, vec![item("dirty", &task.id)]);
}

#[test]
fn snooze_dismiss_and_clear_survive_reopening_and_rescans() {
    let path = crate::testkit::scratch::fresh("bot-snooze").join("store.json");
    let batch = || vec![(1, sample(0)), (1, sample(1))];
    Activity::change(&path, |s| {
        let board = s.projects.entry("a".into()).or_default();
        board.refresh(batch(), 10);
        board.snooze(&sample(0).id, 10)?;
        board.hide(&sample(1).id, false)?;
        board.marks.entry("closed".into()).or_default().apply(Action::Clear, 10);
        Ok(())
    }).unwrap();
    let mut board = Activity::read(&path).unwrap().projects.remove("a").unwrap();
    board.refresh(batch(), 86409);
    assert_eq!(board.unseen(), 0);
    assert!(board.marks["closed"].cleared);
    board.refresh(batch(), 86410);
    assert_eq!(board.items, [sample(0)]);
}

#[test]
fn a_quiet_worker_can_return_without_a_new_task() {
    let mut task = row(Group::Working);
    task.worker = Some(Health::Working);
    assert_eq!(task.health(699, false), Some(Health::Working));
    assert_eq!(task.health(700, false), Some(Health::Quiet));
    assert_eq!(task.health(701, true), Some(Health::Working));
    for status in [Health::Waiting, Health::NotStarted, Health::Failed] {
        task.worker = Some(status);
        assert_eq!(task.health(701, false), Some(status));
    }
}

#[test]
fn only_a_matching_report_inherits_the_reviewed_flags() {
    let mut board = Board::default();
    let mut task = row(Group::Closed);
    task.attempts.push(Attempt { number: 1, round: 0, at: 100, outcome: String::new(), summary: String::new(),
        evidence: Evidence { thread: Some("worker".into()), paths: vec![], checks: None, partial: false,
            review_pending: true, receipt: Some("first".into()), warnings: None } });
    board.observe(vec![task.clone()], 100);
    let warnings = Some(vec![(Warning::RemovedAssertion, "src/test.rs".into())]);
    board.tasks[0].attempts[0].evidence.warnings = warnings.clone();
    board.observe(vec![task.clone()], 101);
    assert_eq!(board.tasks[0].attempts[0].evidence.warnings, warnings);
    task.attempts[0].evidence.receipt = Some("second".into());
    board.observe(vec![task], 102);
    assert_eq!(board.tasks[0].attempts[0].evidence.warnings, None);
}

#[test]
fn older_activity_files_never_opt_in_to_model_calls() {
    let mut activity: Activity = serde_json::from_str(r#"{"focus":"build","projects":{}}"#).unwrap();
    assert!(!activity.llm_assist && !Activity::default().llm_assist);
    activity.llm_assist = true;
    let saved = serde_json::to_vec(&activity).unwrap();
    assert!(serde_json::from_slice::<Activity>(&saved).unwrap().llm_assist);
}
