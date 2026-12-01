//! `server_workflow`: the runs that agents keep (`workflows.json`, b2778) as the server holds them: who may move one, that the helpers an agent starts are put in it, that it comes
//! back interrupted after a restart or a crash and its agent takes it up again, and that the windows that said `Watch` are told when, and only when, something changed.
//!
//! The panes are the server's test panes (no program, no terminal) and each test that keeps a file has a folder of its own: nothing here starts a shell or an agent.

use super::*;
use crate::lineage::Read;
use crate::testkit::scratch;
use crate::wire::{WorkflowRun, WorkflowVerb};
use crate::workflow_run::{self, State, Step};

/// A window (`outside`) or a command line of the test server, seated, with the queue of what it is sent.
fn seat(server: &Server, id: u64, outside: bool) -> (Arc<Client>, mpsc::Receiver<Frame>) {
    let (out, queue) = mpsc::sync_channel::<Frame>(1024);
    let (stream, _far_end) = UnixStream::pair().expect("a pair of sockets");
    let client = Arc::new(Client { id, out, stream, alive: Arc::new(AtomicBool::new(true)), outside, native: false, feeds: AtomicBool::new(false), tabs: false, lag: Arc::new(Lag::default()) });
    lock(&server.clients).push(client.clone());
    (client, queue)
}

/// What a client was sent since it was last read, oldest first.
fn told(queue: &mpsc::Receiver<Frame>) -> Vec<Reply> {
    std::iter::from_fn(|| queue.try_recv().ok())
        .filter_map(|frame| {
            let mut bytes: &[u8] = &frame;
            match wire::read_raw(&mut bytes).ok()?.into_outgoing().ok()? {
                wire::Outgoing::Reply(reply) => Some(reply),
                _ => None,
            }
        })
        .collect()
}

fn said(state: AgentState, agent: &str, session: Option<&str>) -> Said {
    Said { state: Some(state), agent: Some(agent.into()), session: session.map(str::to_string), ..Said::nothing() }
}

/// An agent in pane `id` (a Manager, for it has no parent) that has said its session.
fn manager(server: &Server, id: u32, session: &str) {
    let _rx = server.add_test_pane(id, None, "claude", None);
    let pane = server.pane(id).expect("the pane");
    server.apply_said(&pane, &mut lock(&pane.inner), said(AgentState::Done, "Claude Code", Some(session)));
}

/// A helper (pane `id`) under `parent`, called `name`, that the line made.
fn helper(server: &Server, id: u32, parent: u32, name: &str, line: &str) {
    let _rx = server.add_test_pane(id, Some(parent), "sh", None);
    let pane = server.pane(id).expect("the pane");
    lock(&pane.inner).name = Some(name.into());
    server.lineage_began(&pane, parent, Some(line));
}

fn start(title: &str, phases: &[&str]) -> WorkflowVerb {
    WorkflowVerb::Start { title: title.into(), phases: phases.iter().map(|phase| phase.to_string()).collect() }
}

/// What one command given in `pane` was answered, by a command line of its own: exactly one reply.
fn ask(server: &Arc<Server>, pane: Option<u32>, verb: WorkflowVerb) -> Reply {
    let (line, queue) = seat(server, 900, false);
    server.handle(&line, Request::Workflow { verb, pane });
    lock(&server.clients).retain(|client| client.id != 900);
    let mut replies = told(&queue);
    assert_eq!(replies.len(), 1, "one answer: {replies:?}");
    replies.remove(0)
}

fn runs_in(reply: Reply) -> Vec<WorkflowRun> {
    match reply {
        Reply::Workflow { runs, .. } => runs,
        other => panic!("not the runs: {other:?}"),
    }
}

fn the_run(reply: Reply) -> WorkflowRun {
    let mut runs = runs_in(reply);
    assert_eq!(runs.len(), 1, "one run: {runs:?}");
    runs.remove(0)
}

/// The words of a refusal.
fn refused(reply: Reply) -> String {
    match reply {
        Reply::Error { message, .. } => message,
        other => panic!("not a refusal: {other:?}"),
    }
}

fn steps(run: &WorkflowRun) -> Vec<Step> {
    run.phases.iter().map(|phase| phase.step).collect()
}

// ---- who may do what ----------------------------------------------------------------------------------------------------------

#[test]
fn an_agent_starts_a_run_in_its_own_pane_and_is_told_it_back() {
    let server = Server::new_test_server();
    manager(&server, 1, "mgr-0001");
    let (line, queue) = seat(&server, 30, false);
    server.handle(&line, Request::Workflow { verb: start("Release", &["Plan", "Build"]), pane: Some(1) });
    let replies = told(&queue);
    let [Reply::Workflow { runs, id, .. }] = replies.as_slice() else { panic!("one answer with the run: {replies:?}") };
    assert_eq!(*id, Some(1));
    assert_eq!(runs.len(), 1);
    assert_eq!((runs[0].title.as_str(), runs[0].state, runs[0].pane), ("Release", State::Running, Some(1)));
    assert_eq!(steps(&runs[0]), [Step::Running, Step::Waiting]);
    assert_eq!(server.workflows_snapshot().runs().len(), 1);
}

#[test]
fn one_run_at_a_time_and_another_agent_cannot_move_it_but_can_read_it() {
    let server = Server::new_test_server();
    manager(&server, 1, "mgr-0001");
    manager(&server, 2, "mgr-0002");
    ask(&server, Some(1), start("Release", &["Plan", "Build"]));
    assert!(refused(ask(&server, Some(1), start("Second", &[]))).starts_with("refused:"), "one run at a time for an agent");
    assert!(refused(ask(&server, Some(2), WorkflowVerb::Phase { id: Some(1), to: None })).starts_with("refused:"), "it is the first agent's run");
    assert!(refused(ask(&server, Some(2), WorkflowVerb::Stop { id: Some(1) })).starts_with("refused:"));
    assert_eq!(the_run(ask(&server, Some(2), WorkflowVerb::Status { id: Some(1) })).title, "Release", "any agent may read it");
    assert_eq!(steps(&the_run(ask(&server, Some(1), WorkflowVerb::Status { id: None }))), [Step::Running, Step::Waiting], "nothing was moved");
    // The other agent has a run of its own.
    assert_eq!(the_run(ask(&server, Some(2), start("Other", &[]))).pane, Some(2));
    assert_eq!(server.workflows_snapshot().runs().len(), 2);
}

#[test]
fn a_person_with_no_pane_stops_a_run_and_starts_none() {
    let server = Server::new_test_server();
    manager(&server, 1, "mgr-0001");
    ask(&server, Some(1), start("Release", &["Plan"]));
    assert!(refused(ask(&server, None, start("Mine", &[]))).contains("workflow"), "a run is its agent's to start");
    let stopped = the_run(ask(&server, None, WorkflowVerb::Stop { id: Some(1) }));
    assert_eq!((stopped.state, stopped.pane), (State::Stopped, Some(1)));
    assert_eq!(server.workflows_snapshot().runs().len(), 1);
}

#[test]
fn a_pane_that_is_not_there_is_an_error_and_nothing_is_kept() {
    let server = Server::new_test_server();
    let (line, queue) = seat(&server, 30, false);
    server.handle(&line, Request::Workflow { verb: start("Release", &[]), pane: Some(99) });
    assert_eq!(told(&queue), [Reply::Error { pane: Some(99), message: "no pane 99".into() }]);
    assert!(server.workflows_snapshot().runs().is_empty());
}

// ---- the helpers ----------------------------------------------------------------------------------------------------------------

#[test]
fn the_helpers_an_agent_starts_are_put_in_its_run_each_in_the_phase_that_was_at_work() {
    let server = Server::new_test_server();
    manager(&server, 1, "mgr-0001");
    ask(&server, Some(1), start("Release", &["Plan", "Build"]));
    helper(&server, 2, 1, "planner", "claude --resume aaaa-1111\r");
    server.workflow_tick();
    ask(&server, Some(1), WorkflowVerb::Phase { id: None, to: None });
    helper(&server, 3, 1, "builder", "claude --resume bbbb-2222\r");
    server.workflow_tick();
    let run = the_run(ask(&server, Some(1), WorkflowVerb::Status { id: None }));
    let calls: Vec<_> = run.calls.iter().map(|call| (call.name.as_str(), call.pane, call.phase, call.how)).collect();
    assert_eq!(calls, [("planner", Some(2), Some(0), None), ("builder", Some(3), Some(1), None)]);
    // A helper that ends is told how, and has no pane any more; the one that works still has.
    server.lineage_ended(2, false, Some(0));
    server.workflow_tick();
    let run = the_run(ask(&server, Some(1), WorkflowVerb::Status { id: None }));
    let calls: Vec<_> = run.calls.iter().map(|call| (call.pane, call.how.is_some())).collect();
    assert_eq!(calls, [(None, true), (Some(3), false)]);
}

#[test]
fn a_helper_that_a_shell_of_the_agent_started_that_is_no_agent_is_not_a_call() {
    let server = Server::new_test_server();
    manager(&server, 1, "mgr-0001");
    ask(&server, Some(1), start("Release", &[]));
    helper(&server, 2, 1, "tests", "npm test\r");
    server.workflow_tick();
    assert!(the_run(ask(&server, Some(1), WorkflowVerb::Status { id: None })).calls.is_empty());
}

// ---- a restart ------------------------------------------------------------------------------------------------------------------

#[test]
fn after_a_crash_the_run_is_found_interrupted_and_its_agent_takes_it_up_in_a_new_pane_and_no_other_agent_can() {
    let dir = scratch::fresh("workflow-crash");
    let server = Server::new_test_server();
    assert_eq!(server.workflows_in(&dir), Read::Missing);
    manager(&server, 1, "mgr-0001");
    ask(&server, Some(1), start("Release", &["Plan", "Build"]));
    helper(&server, 2, 1, "planner", "claude --resume aaaa-1111\r");
    server.workflow_tick();
    // The tick wrote the file. Nothing else is written: the server is simply gone.
    let after = Server::new_test_server();
    assert_eq!(after.workflows_in(&dir), Read::Whole);
    let run = after.workflows_snapshot().get(1).cloned().expect("the run");
    assert_eq!((run.state, run.here, run.title.as_str()), (State::Interrupted, false, "Release"));
    assert_eq!(run.calls.len(), 1);
    assert!(run.calls[0].ended.is_some_and(|ended| ended.how == crate::lineage::End::Lost), "the helper that worked is lost with the server");
    // The pane number that the run had now holds another agent: it is no proof of anything.
    manager(&after, 1, "mgr-other");
    assert!(refused(ask(&after, Some(1), WorkflowVerb::Resume { id: None })).contains("workflow"), "it has no run");
    assert!(refused(ask(&after, Some(1), WorkflowVerb::Phase { id: None, to: None })).contains("workflow"));
    // Its own agent, in a pane with another number, finds the run by its session and takes it up.
    manager(&after, 7, "mgr-0001");
    let listed = runs_in(ask(&after, Some(7), WorkflowVerb::List));
    assert_eq!(listed.iter().map(|run| run.id).collect::<Vec<_>>(), [1], "the agent that is back is told the run that waits for it");
    let again = the_run(ask(&after, Some(7), WorkflowVerb::Resume { id: None }));
    assert_eq!((again.id, again.state, again.pane), (1, State::Running, Some(7)));
    let kept = after.workflows_snapshot();
    let run = kept.get(1).expect("the run");
    assert_eq!((run.lead.pane, run.here), (7, true));
    assert_eq!(steps(&the_run(ask(&after, Some(7), WorkflowVerb::Phase { id: None, to: None }))), [Step::Done, Step::Running]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_server_that_ends_writes_its_runs_interrupted_and_the_next_one_reads_them_whole() {
    let dir = scratch::fresh("workflow-end");
    let server = Server::new_test_server();
    server.workflows_in(&dir);
    manager(&server, 1, "mgr-0001");
    ask(&server, Some(1), start("Release", &["Plan"]));
    ask(&server, Some(1), WorkflowVerb::Done { id: None, said: Some("shipped".into()) });
    ask(&server, Some(1), start("Next", &["Plan"]));
    server.workflows_shutdown();
    let after = Server::new_test_server();
    assert_eq!(after.workflows_in(&dir), Read::Whole);
    let kept = after.workflows_snapshot();
    assert_eq!(kept.runs().iter().map(|run| (run.id, run.state)).collect::<Vec<_>>(), [(1, State::Done), (2, State::Interrupted)]);
    assert_eq!(kept.get(1).and_then(|run| run.said.as_deref()), Some("shipped"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_file_that_is_damaged_or_newer_is_kept_beside_and_the_server_starts_with_no_runs_and_writes_its_own() {
    for (name, bytes, read) in [("damaged", &b"{\"version\":1,\"runs\":[{\"id\":"[..], Read::Damaged), ("newer", &br#"{"version":99,"next":3,"runs":[]}"#[..], Read::Newer(99))] {
        let dir = scratch::fresh(&format!("workflow-{name}"));
        let path = dir.join(workflow_run::FILE);
        std::fs::write(&path, bytes).expect("the file");
        let server = Server::new_test_server();
        assert_eq!(server.workflows_in(&dir), read, "{name}");
        assert!(server.workflows_snapshot().runs().is_empty(), "{name}");
        assert!(dir.join(format!("{}.bad", workflow_run::FILE)).exists(), "{name}: what could not be read is kept beside");
        assert_eq!(workflow_run::Runs::load(&path, 0).1, Read::Whole, "{name}: what is there now is the server's own, and whole");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

// ---- a file that cannot be read when the server begins ---------------------------------------------------------------------------

/// A file that another program holds is read when it lets go, and the server may have no run of its own by then (b4584): a link that leads to itself stands for the file that is held, since a read of it fails for whoever asks.
#[cfg(unix)]
#[test]
fn a_memory_that_began_over_a_file_it_could_not_read_reads_it_when_it_can_though_it_has_no_run_of_its_own() {
    // An earlier server left one run in a file, in a folder of its own.
    let left_in = scratch::fresh("workflow-left");
    let earlier = Server::new_test_server();
    earlier.workflows_in(&left_in);
    manager(&earlier, 1, "mgr-0001");
    ask(&earlier, Some(1), start("Release", &["Plan"]));
    earlier.workflows_shutdown();
    let left = std::fs::read(left_in.join(workflow_run::FILE)).expect("the file that the earlier server left");

    let dir = scratch::fresh("workflow-unread-then-read");
    let path = dir.join(workflow_run::FILE);
    std::os::unix::fs::symlink(&path, &path).expect("a link that leads to itself");
    let server = Server::new_test_server();
    assert_eq!(server.workflows_in(&dir), Read::Unreadable);
    server.workflow_tick_at(scrollsave::now());
    assert!(server.workflows_snapshot().runs().is_empty(), "nothing is known of the file yet, and nothing is made up");

    // The file can be read now. The memory has no run of its own that would make a tick go on, and the tick still reads it.
    std::fs::remove_file(&path).expect("the link goes");
    std::fs::write(&path, &left).expect("the file is there");
    server.workflow_tick_at(scrollsave::now());
    let titles: Vec<String> = server.workflows_snapshot().runs().iter().map(|run| run.title.clone()).collect();
    assert_eq!(titles, ["Release"], "the run that the file has is the memory's after one tick, with no run started");
}

// ---- the windows ----------------------------------------------------------------------------------------------------------------

#[test]
fn a_window_that_watches_is_told_the_runs_when_they_change_and_only_then_and_one_that_does_not_is_told_nothing() {
    let server = Server::new_test_server();
    manager(&server, 1, "mgr-0001");
    let (window, queue) = seat(&server, 20, true);
    let (_older, older_queue) = seat(&server, 21, true);
    server.handle(&window, Request::Workflow { verb: WorkflowVerb::Watch, pane: None });
    let first = told(&queue);
    assert!(matches!(first.as_slice(), [Reply::Workflow { runs, id: None, .. }] if runs.is_empty()), "it is told what there is now: {first:?}");
    // A command line starts a run: the window is told, the command line is answered.
    let (line, line_queue) = seat(&server, 30, false);
    server.handle(&line, Request::Workflow { verb: start("Release", &["Plan", "Build"]), pane: Some(1) });
    assert!(matches!(told(&line_queue).as_slice(), [Reply::Workflow { id: Some(1), .. }]));
    let news = told(&queue);
    let [Reply::Workflow { runs, id: None, .. }] = news.as_slice() else { panic!("one frame of news: {news:?}") };
    assert_eq!((runs.len(), steps(&runs[0])), (1, vec![Step::Running, Step::Waiting]));
    // Nothing changed: a tick and a question say nothing to it.
    server.workflow_tick();
    server.handle(&line, Request::Workflow { verb: WorkflowVerb::Status { id: None }, pane: Some(1) });
    let _ = told(&line_queue);
    assert!(told(&queue).is_empty(), "no news is no frame");
    // A helper that begins is news, found by the tick.
    helper(&server, 2, 1, "planner", "claude --resume aaaa-1111\r");
    server.workflow_tick();
    let news = told(&queue);
    let [Reply::Workflow { runs, .. }] = news.as_slice() else { panic!("one frame of news: {news:?}") };
    assert_eq!(runs[0].calls.len(), 1);
    // A phase that moves is news, and a window that is gone is told no more.
    server.handle(&line, Request::Workflow { verb: WorkflowVerb::Phase { id: None, to: None }, pane: Some(1) });
    let news = told(&queue);
    let [Reply::Workflow { runs, .. }] = news.as_slice() else { panic!("one frame of news: {news:?}") };
    assert_eq!(steps(&runs[0]), [Step::Done, Step::Running]);
    server.forget_workflows_of(20);
    server.handle(&line, Request::Workflow { verb: WorkflowVerb::Done { id: None, said: None }, pane: Some(1) });
    assert!(told(&queue).is_empty(), "a window that went is not told");
    assert!(told(&older_queue).is_empty(), "a window that never said it watches is sent nothing");
}

#[test]
fn a_run_whose_agent_is_in_no_pane_is_interrupted_after_a_few_seconds_and_the_windows_are_told() {
    let server = Server::new_test_server();
    manager(&server, 1, "mgr-0001");
    let (window, queue) = seat(&server, 20, true);
    server.handle(&window, Request::Workflow { verb: WorkflowVerb::Watch, pane: None });
    ask(&server, Some(1), start("Release", &["Plan"]));
    helper(&server, 2, 1, "planner", "claude --resume aaaa-1111\r");
    let now = scrollsave::now();
    server.workflow_tick_at(now);
    let _ = told(&queue);
    // The pane of the agent is gone (the agent in its other form, or closed): at first it is only looked for.
    lock(&server.panes).remove(&1);
    server.workflow_tick_at(now + 1);
    assert_eq!(server.workflows_snapshot().get(1).map(|run| run.state), Some(State::Running), "a pane that is being replaced is no reason");
    let news = told(&queue);
    let [Reply::Workflow { runs, .. }] = news.as_slice() else { panic!("the run is told with no pane: {news:?}") };
    assert_eq!((runs[0].state, runs[0].pane), (State::Running, None));
    // A few seconds on, nobody has taken its place.
    server.workflow_tick_at(now + 60);
    assert_eq!(server.workflows_snapshot().get(1).map(|run| run.state), Some(State::Interrupted));
    let news = told(&queue);
    let [Reply::Workflow { runs, .. }] = news.as_slice() else { panic!("one frame of news: {news:?}") };
    assert_eq!((runs[0].state, runs[0].calls[0].how), (State::Interrupted, Some(crate::lineage::End::Lost)));
}

/// The race of b4585, held still: a request has made its news and is about to tell it (the gate), and in that moment a tick makes newer news and tells it. Nothing waits for a time: the request
/// is at the gate before the tick begins, and it is let go of after the tick has told.
#[test]
fn news_that_a_tick_made_and_told_after_a_request_made_its_own_is_not_followed_by_the_older_news_of_the_request() {
    let server = Server::new_test_server();
    manager(&server, 1, "mgr-0001");
    let (window, queue) = seat(&server, 20, true);
    server.handle(&window, Request::Workflow { verb: WorkflowVerb::Watch, pane: None });
    ask(&server, Some(1), start("Release", &["Plan", "Build"]));
    let now = scrollsave::now();
    server.workflow_tick_at(now);
    let _ = told(&queue);
    let (line, _answers) = seat(&server, 30, false);
    let (reached, at_the_gate) = mpsc::channel::<()>();
    let (open, gate) = mpsc::channel::<()>();
    let asking = {
        let (server, line) = (server.clone(), line.clone());
        std::thread::spawn(move || {
            server_workflow::BEFORE_TELLING.with(|slot| {
                *slot.borrow_mut() = Some(Box::new(move || {
                    let _ = reached.send(());
                    // Let go by a word, or by the sender going away (a test that failed before it said so).
                    let _ = gate.recv();
                }));
            });
            server.handle(&line, Request::Workflow { verb: WorkflowVerb::Phase { id: None, to: None }, pane: Some(1) });
        })
    };
    at_the_gate.recv().expect("the request made its news and stopped at the gate");
    // The pane of the agent goes in the moment between, and the tick sees it: newer news, made and told while the request waits.
    lock(&server.panes).remove(&1);
    server.workflow_tick_at(now + 1);
    open.send(()).expect("the request is still at the gate");
    asking.join().expect("the request ended");
    let news = told(&queue);
    let Some(Reply::Workflow { runs, .. }) = news.last() else { panic!("the window was told the runs: {news:?}") };
    assert_eq!(runs[0].pane, None, "what the window was told last is the newest, the run with no pane, and not the older state that the request made: {news:?}");
    assert_eq!(news.len(), 1, "the older news is not told after the newer: {news:?}");
}

#[test]
fn a_run_that_is_over_is_told_to_the_windows_for_a_day_and_is_still_there_to_list_after() {
    let server = Server::new_test_server();
    manager(&server, 1, "mgr-0001");
    let (window, queue) = seat(&server, 20, true);
    server.handle(&window, Request::Workflow { verb: WorkflowVerb::Watch, pane: None });
    ask(&server, Some(1), start("Release", &[]));
    ask(&server, Some(1), WorkflowVerb::Done { id: None, said: None });
    let _ = told(&queue);
    let now = scrollsave::now();
    server.workflow_tick_at(now + 60);
    assert!(told(&queue).is_empty(), "a run that ended a minute ago is still told: nothing changed");
    server.workflow_tick_at(now + 2 * 24 * 60 * 60);
    let news = told(&queue);
    assert!(matches!(news.as_slice(), [Reply::Workflow { runs, .. }] if runs.is_empty()), "two days on the window is told no run: {news:?}");
    assert_eq!(runs_in(ask(&server, Some(1), WorkflowVerb::List)).len(), 1, "but a list still has it");
}
