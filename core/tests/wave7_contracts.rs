//! Exercise the same public boundary as a consumer of the headless core.

mod desktop {
    use cursio_core::screen::attended::{Code, MOST_WITHIN, MOST_WORD, Request};
    use cursio_core::screen::attended_host::{bridge::focus, risk::{Risk, risk_of}};
    use cursio_core::screen::attended_visual::{
        delivery::{NoopDriver, VisualExecutor},
        frame_gate::{FrameDiff, FrameGate, LumaFrame},
        plan::{ActionBatch, NormPoint, SurfaceAnchor, SurfaceError, SurfaceRect, VisualAction},
        review::VisualReview,
    };
    use serde_json::json;

    fn click() -> VisualAction {
        VisualAction::Click { at: NormPoint { u: 0.5, v: 0.5 } }
    }

    fn anchor() -> SurfaceAnchor {
        SurfaceAnchor {
            window_id: 7, generation: "lease-a".into(), frame_sha256: "a".repeat(64),
            display_id: 1, scale_factor: 2.0, bounds: SurfaceRect { x: -640.0, y: 0.0, width: 640.0, height: 480.0 },
        }
    }

    #[test]
    fn action_batches_accept_one_through_twenty_steps_and_reject_overflow() {
        let batch = |count| ActionBatch { actions: vec![click(); count], deadline_ms: ActionBatch::DEFAULT_MS };
        for count in 1..=20 {
            assert_eq!(batch(count).checked(), Ok(batch(count)));
        }
        for count in [0, 21] {
            assert_eq!(batch(count).checked(), Err(SurfaceError::InvalidBatch));
        }
        let mut nested = batch(1);
        nested.actions.push(VisualAction::Batch(batch(20)));
        assert_eq!(nested.checked(), Err(SurfaceError::InvalidBatch));
    }

    #[test]
    fn a_bad_final_step_blocks_review_of_the_entire_batch() {
        for u in [-0.01, 1.01, f64::NAN] {
            let mut actions = vec![click(); 19];
            actions.push(VisualAction::Click { at: NormPoint { u, v: 0.5 } });
            let action = VisualAction::Batch(ActionBatch { actions, deadline_ms: ActionBatch::DEFAULT_MS });
            assert!(matches!(VisualReview::prepare(anchor(), action, ""), Err(SurfaceError::InvalidPoint)));
        }
    }

    fn frame(width: usize) -> LumaFrame {
        let mut rgba = [0, 0, 0, 255].repeat(256 * 160);
        for row in 40..56 {
            let offset = 4 * (row * 256 + 24);
            rgba[offset..offset + width * 4].fill(255);
        }
        LumaFrame::new("window-a", 256, 160, &rgba).unwrap()
    }

    #[test]
    fn since_observation_id_survives_cursor_blinks_but_not_content_changes() {
        assert_eq!(FrameGate::compare(&frame(0), &frame(2)), FrameDiff::CursorFlickerOnly);
        let mut gate = FrameGate::default();
        let (first, skip) = gate.observe(frame(0), None);
        assert!(!skip);
        let id = first.to_owned();
        for width in [2, 0, 2] {
            assert_eq!(gate.observe(frame(width), Some(&id)), (id.as_str(), true));
        }
        let (next, skip) = gate.observe(frame(48), Some(&id));
        assert!(!skip);
        assert_ne!(next, id);
        let current = next.to_owned();
        assert!(!gate.observe(frame(48), Some(&id)).1);
        assert!(!gate.observe(frame(48), None).1);
        assert!(gate.observe(frame(48), Some(&current)).1);
    }

    // Exercise the common request boundary. Native AX enumeration is private to the Mac driver.
    #[test]
    fn menu_selectors_bound_the_path_and_reject_coordinates_and_control_text() {
        let preview = |name: &str, depth: usize| json!({
            "v": 1, "op": "preview",
            "selector": { "role": "AXMenuItem", "name": name, "within": vec![json!({"role": "AXMenu"}); depth] }
        });
        let mut request = preview(&"x".repeat(MOST_WORD), MOST_WITHIN);
        assert!(Request::parse(&request).is_ok());
        request["selector"]["bounds"] = json!([0, 0, 20, 20]);
        assert_eq!(Request::parse(&request).unwrap_err().code, Code::Coordinates);
        for bad in [preview("File", MOST_WITHIN + 1), preview(&"x".repeat(MOST_WORD + 1), 0), preview("File\nDelete", 0)] {
            assert!(Request::parse(&bad).is_err());
        }
    }

    #[test]
    fn destructive_menu_items_keep_their_risk_and_yield_focus_to_the_user() {
        assert_eq!(risk_of("AXMenuItem", "File › Delete"), Some(Risk::Delete));
        assert_eq!(focus::delivery("AXMenuItem", false), focus::Delivery::Borrow);
        assert!(focus::restore(10, 20, Some(20), true));
        assert!(!focus::restore(10, 20, Some(30), true));
        assert!(!focus::restore(10, 20, Some(20), false));
    }

    #[test]
    fn an_expired_review_cannot_be_revived() {
        let mut review = VisualReview::prepare(anchor(), click(), "").unwrap();
        let token = review.token();
        let deadline = review.deadline_ms();
        assert!(review.pending(deadline - 1));
        assert!(!review.pending(deadline));
        assert_eq!(review.approve(token, deadline), Err(SurfaceError::ReviewExpired));
        assert_eq!(review.approve(token, deadline - 1), Err(SurfaceError::ReviewClosed));
    }

    #[test]
    fn approval_is_specific_to_one_review_and_consumed_even_on_failed_delivery() {
        let mut review = VisualReview::prepare(anchor(), click(), "").unwrap();
        let other = VisualReview::prepare(anchor(), click(), "").unwrap();
        let token = review.token();
        let now = review.deadline_ms() - 1;
        assert_eq!(review.approve(other.token(), now), Err(SurfaceError::ReviewMismatch));
        let mut executor = VisualExecutor::new(NoopDriver);
        assert_eq!(executor.execute(&mut review, token, &anchor(), click()), Err(SurfaceError::ApprovalRequired));
        review.approve(token, now).unwrap();
        assert_eq!(executor.execute(&mut review, token, &anchor(), click()), Err(SurfaceError::DriverUnavailable));
        assert_eq!(executor.execute(&mut review, token, &anchor(), click()), Err(SurfaceError::ReviewClosed));
    }
}

mod bots {
    use cursio_core::assistant_cmd::extra::{Action, Envelope};
    use cursio_core::assistant_hand::{Scope, Target};
    use cursio_core::assistant_memory::{
        capture::{CaptureCursor, CaptureWindow, UserTurn}, file, readd_guard::ReaddGuard, scope::Anchor, store::Memory,
    };
    use cursio_core::assistant_tasks::{
        dispatch::Dispatcher, ports::{Failed, Finder, Found, Lookup, StartRequest, Started, Starter},
        propose::Proposal, record::{Access, Caller, Origin}, store::Tasks,
    };
    use cursio_core::assistant_triggers::gate::{GateDecision, GateState};
    use cursio_core::assistants::{
        agent::{Facts, Part}, binding::Identity, boundary, record::{Allowed, Draft, Scope as AssistantScope, Seat}, store::Store,
    };
    use std::path::PathBuf;

    struct Scratch(PathBuf);

    impl Scratch {
        fn new() -> Self {
            let base = std::env::temp_dir().canonicalize().unwrap();
            Self(cursio_core::atomic_file::fresh_private_folder(&base, "core-contract").unwrap())
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn member(people: &Store, project: &Allowed, name: &str) -> (Target, Caller) {
        let who = Identity { host: String::new(), agent: "claude".into(), account: String::new() };
        let draft = Draft {
            name: name.into(), role: String::new(), scope: AssistantScope::Personal, host: String::new(),
            talks: Seat { agent: who.agent.clone(), model: None }, works: None, allowed: vec![project.clone()],
        };
        let assistant = people.change(|all, now| all.create(draft, now)).unwrap();
        let binding = people.bind(&assistant, Part::Talks, &project.project, &who).unwrap();
        let thread = format!("thread-{name}");
        people.attach_conversation(&assistant, &binding, &thread).unwrap();
        let caller = Caller { host: who.host, agent: who.agent, thread, binding: Some(binding.clone()) };
        (Target { assistant, binding }, caller)
    }

    struct Offline;

    impl Starter for Offline {
        fn computer(&self) -> &str { "" }
        fn start(&self, _: &StartRequest<'_>) -> Result<Started, Failed> { panic!("unexpected agent start") }
    }

    impl Finder for Offline {
        fn find(&self, _: &Lookup<'_>) -> Found { panic!("unexpected agent lookup") }
    }

    #[test]
    fn peer_requests_reject_ancestor_cycles_and_a_fourth_hop() {
        let home = Scratch::new();
        let project = boundary::grant("", &home.0, 1).unwrap();
        let people = Store::at(home.0.join("people.json"));
        let tasks = Tasks::at(home.0.join("tasks.json"));
        let members = ["Ada", "Bo", "Cam", "Dan", "Eve"].map(|name| member(&people, &project, name));
        let dispatcher = Dispatcher::new(&tasks, &people, &Offline, &Offline, "stand-in");
        let ask = |from: usize, to: usize| {
            let (target, caller) = &members[from];
            let live = Scope {
                assistant: target.assistant.clone(), binding: Some(target.binding.clone()),
                project: project.project.clone(), offered: vec!["assistant_ask_peer".into()],
            };
            let action = Action::AskPeer {
                peer: Some(members[to].0.assistant.to_string()), path: None, brief: "Check the change".into(), press: "review".into(),
            };
            Envelope { pane: 1, target: target.clone(), action }.ask_peer(&live, caller, &dispatcher)
        };
        for from in 0..3 {
            let request = ask(from, from + 1).unwrap();
            let (target, caller) = &members[from + 1];
            assert_eq!(&request.target, target);
            // The recipient's own Thread records the incoming task. Its durable key carries ancestry.
            let proposal = Proposal {
                owner: &target.assistant, caller, origin: &Origin::OnDemand, press: Some(&request.key),
                host: "", account: "", folder: &request.root, access: Access::Read, title: "Review", packet: &request.brief,
            };
            assert!(tasks.propose(&people.inspect(), &Facts::default(), &dispatcher.limits, &proposal).unwrap().fresh);
            if from == 1 {
                assert!(ask(2, 0).is_err());
                assert!(ask(2, 1).is_err());
            }
        }
        assert!(ask(3, 4).is_err());
        assert!(ask(0, 4).is_ok(), "the destination itself is eligible");
    }

    #[test]
    fn the_watch_gate_spends_one_wake_per_delta_across_restarts() {
        let home = Scratch::new();
        let path = home.0.join("gate");
        let mut state = GateState::load(&path).unwrap();
        let budget = state.remaining(1);
        assert_eq!(state.observe(&path, 1, Some("pending".into())).unwrap(), GateDecision::BaselineStored);
        assert_eq!(state.observe(&path, 1, None).unwrap(), GateDecision::ProbeErrorSilent);
        assert_eq!(state.observe(&path, 1, Some("pending".into())).unwrap(), GateDecision::Unchanged);
        assert_eq!(state.remaining(1), budget);
        assert_eq!(state.observe(&path, 1, Some("passed".into())).unwrap(),
            GateDecision::WakeDelta { old: "pending".into(), new: "passed".into() });
        let mut reopened = GateState::load(&path).unwrap();
        assert_eq!(reopened.observe(&path, 1, Some("passed".into())).unwrap(), GateDecision::Unchanged);
        assert_eq!(reopened.remaining(1), budget - 1);
    }

    #[test]
    fn deleting_a_captured_preference_suppresses_later_variants_until_manual_restore() {
        let home = Scratch::new();
        let project = boundary::grant("", &home.0, 1).unwrap();
        let people = Store::at(home.0.join("people.json"));
        let (target, caller) = member(&people, &project, "Ada");
        let at = Anchor::check(&people.inspect(), &target.assistant, &project.project).unwrap();
        let memory = Memory::at(file::place_in(&home.0));
        let scan = |message, text: &str| {
            let turns = [UserTurn { message, text, declined: false }];
            let window = CaptureWindow { turns: &turns, last_activity_ms: 0, now_ms: 1, running: false };
            CaptureCursor::new(&home.0.join("capture"), &target.binding, &caller.thread)
                .scan(window, || true, |_| None).unwrap()
        };
        let original = "I prefer short replies.";
        let notes = scan(0, original);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].quote(), original);
        assert!(scan(0, original).is_empty());
        let id = memory.change(|book, now| book.save(&at, notes[0].text(), None, now)).unwrap();
        memory.change(|book, _| book.remove(&id, book.get(&id).unwrap().revision)).unwrap();
        let repeated = scan(1, "I PREFER  short replies!");
        assert_eq!(repeated.len(), 1);
        let book = memory.read();
        let guard = ReaddGuard::new(&book, &at);
        assert!(guard.check(repeated[0].text()).is_err());
        assert!(guard.check("I prefer detailed replies.").is_ok());
        memory.change(|book, now| book.save(&at, original, None, now)).unwrap();
        assert!(ReaddGuard::new(&memory.read(), &at).check(repeated[0].text()).is_ok());
    }
}

mod merge {
    use cursio_core::assistant_tasks::{
        evidence::{Change, Changes, Form, Held, Patch},
        id::OperationId,
        merge_proof::{BaseState, Evidence, MergeProof},
        ship::{Action, Checkout, ShipPlan, ShipRefusal, TaskHead},
    };
    use cursio_core::gitops::{Check, CheckState, Checks, Kind, Mergeable, Pr, PrState};

    fn task() -> TaskHead {
        TaskHead {
            operation_id: OperationId::parse(&format!("task-{}", "1".repeat(32))).unwrap(),
            revision: 4, branch: "topic".into(), head_sha: "a".repeat(40),
            base: "main".into(), repository: "example.org/team/project".into(),
        }
    }

    fn proof(task: &TaskHead, checks_sha: &str, diff_sha: &str, required: &[&str]) -> MergeProof {
        let pr = Pr {
            number: 42, state: PrState::Open, draft: false, mergeable: Mergeable::Yes, review: None,
            head: task.branch.clone(), base: task.base.clone(), head_sha: task.head_sha.clone(),
            url: String::new(), title: String::new(),
            checks: Checks::of(vec![Check { name: "unit".into(), state: CheckState::Passed, workflow: None, url: None }]),
        };
        let mut changes = Changes::default();
        changes.totals.files = 1;
        changes.files.push(Change {
            path: "src/lib.rs".into(), was: None, kind: Kind::Modified,
            form: Form::Text, held: Held::Committed, added: Some(1), removed: Some(1),
        });
        let patch = Patch {
            whole: true,
            text: "diff --git a/src/lib.rs b/src/lib.rs\n--- a/src/lib.rs\n+++ b/src/lib.rs\n@@ -1 +1 @@\n-fn old() {}\n+fn new() {}\n".into(),
        };
        MergeProof::evaluate(task, &Evidence {
            pr: &pr, head_repository: &task.repository, base: BaseState::Current,
            checks_sha, required, diff_sha, changes: &changes, patch: &patch,
        })
    }

    fn checkout(task: &TaskHead) -> Checkout<'_> {
        Checkout {
            task, branch: Some(&task.branch), default_branch: "main", dirty: false,
            remote: "origin", push_repository: &task.repository, upstream: Some("origin/topic"),
            authenticated: true, ahead_of_base: 1,
        }
    }

    #[test]
    fn passing_checks_cannot_cover_stale_or_incomplete_evidence() {
        let task = task();
        let head = &task.head_sha;
        let old = "b".repeat(40);
        let fresh = proof(&task, head, head, &["unit"]);
        assert_eq!(fresh.action_for(&task), Some(Action::MergePr(42)));
        for invalid in [
            proof(&task, &old, head, &["unit"]), proof(&task, head, &old, &["unit"]),
            proof(&task, head, head, &[]), proof(&task, head, head, &["unit", "integration"]),
        ] {
            assert_eq!(invalid.action_for(&task), None);
            assert_eq!(ShipPlan::prepare(&checkout(&task), Some(&invalid)), Err(ShipRefusal::InvalidProof));
        }
    }

    #[test]
    fn merge_requires_both_current_proof_and_a_matching_button_press() {
        let task = task();
        let current = proof(&task, &task.head_sha, &task.head_sha, &["unit"]);
        let plan = || ShipPlan::prepare(&checkout(&task), Some(&current)).unwrap();
        let offer = plan().offer().clone();
        assert_eq!(offer.action, Action::MergePr(42));
        assert_eq!(plan().authorize(None).unwrap_err(), ShipRefusal::MissingPress);
        let mut stale = offer.clone();
        stale.task.revision -= 1;
        assert_eq!(current.action_for(&stale.task), None);
        assert_eq!(plan().authorize(Some(stale.press_from_button())).unwrap_err(), ShipRefusal::StaleRevision);
        let open = ShipPlan::prepare(&checkout(&task), None).unwrap();
        assert_eq!(open.authorize(Some(offer.press_from_button())).unwrap_err(), ShipRefusal::WrongAction);
        let approved = plan().authorize(Some(offer.press_from_button())).unwrap();
        assert_eq!(approved.into_request().0, offer);
    }
}

#[test]
fn voice_commands_require_a_whole_utterance_before_dictation_cleanup() {
    use cursio_core::voice_control::{Control, control};

    for (command, intent) in [("Pause!", Control::Pause), ("resume", Control::Resume), ("never mind", Control::Cancel)] {
        assert_eq!(control(command), Some(intent));
        assert_eq!(control(&format!("um, {command}")), None);
        assert_eq!(control(&format!("type {command}")), None);
    }
    for text in ["uh", "pause?", "git reset --keep", "stop the server", "rename um_id to uh_count"] {
        assert_eq!(control(text), None);
    }
}
