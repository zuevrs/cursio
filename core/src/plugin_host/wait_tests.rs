//! The wait of the plugin host's supervisor (`run_supervisor`). It used to wake forty times a second whatever there was to do, and an idle server with no
//! plugin installed paid for it (the speed study `research8_speed`, cost 2). It now waits for the first thing it owes (`wait_for`): a message, which
//! wakes it by itself; the first deadline of the engine (`Engine::next_due`, which reads the deadlines `Engine::tick` keeps); the resync of the plugin
//! folders every two seconds; and, only while a plugin process is alive or a plugin's source is watched, a look every 25 ms at what nothing announces.
//! Three kinds of test: the arithmetic of the wait, that `next_due` and `tick` agree on every deadline, and a supervisor on a thread of its own.

use super::*;
use serde_json::json;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use crate::testkit::small::ms;

// ---- the arithmetic of the wait --------------------------------------------------------------------------

#[test]
fn a_host_with_nothing_to_do_waits_for_its_resync_and_not_a_moment_less() {
    let now = Instant::now();
    let owed = Owed { resync_at: now + RESYNC_EVERY, engine_at: None, watching: false };
    assert_eq!(wait_for(now, &owed), RESYNC_EVERY);
    assert_eq!(wait_for(now + ms(1500), &owed), ms(500), "what is left of the two seconds");
    assert_eq!(wait_for(now + RESYNC_EVERY, &owed), Duration::ZERO, "a resync that is due is made in this round, and it puts the next one two seconds on");
    assert_eq!(wait_for(now + RESYNC_EVERY + ms(40), &owed), Duration::ZERO);
}

#[test]
fn a_deadline_of_the_engine_that_is_ahead_is_waited_for_exactly_and_the_resync_wins_when_it_is_sooner() {
    let now = Instant::now();
    let owed = |engine_ms: u64| Owed { resync_at: now + RESYNC_EVERY, engine_at: Some(now + ms(engine_ms)), watching: false };
    assert_eq!(wait_for(now, &owed(1)), ms(1));
    assert_eq!(wait_for(now, &owed(300)), ms(300));
    assert_eq!(wait_for(now, &owed(1999)), ms(1999));
    assert_eq!(wait_for(now, &owed(2500)), RESYNC_EVERY, "a deadline after the resync is waited for after it");
}

#[test]
fn a_deadline_that_is_already_behind_is_looked_at_again_in_a_look_and_never_spins() {
    let now = Instant::now() + Duration::from_secs(10);
    let owed = |engine_at: Instant| Owed { resync_at: now + RESYNC_EVERY, engine_at: Some(engine_at), watching: false };
    assert_eq!(wait_for(now, &owed(now - ms(5))), LOOK_EVERY);
    assert_eq!(wait_for(now, &owed(now)), LOOK_EVERY, "a deadline that is exactly now was not met either");
}

#[test]
fn while_a_plugin_runs_or_a_source_is_watched_the_host_looks_every_25_ms_and_a_nearer_deadline_still_wins() {
    let now = Instant::now();
    let owed = |engine_at: Option<u64>| Owed { resync_at: now + RESYNC_EVERY, engine_at: engine_at.map(|at| now + ms(at)), watching: true };
    assert_eq!(wait_for(now, &owed(None)), LOOK_EVERY);
    assert_eq!(wait_for(now, &owed(Some(1000))), LOOK_EVERY);
    assert_eq!(wait_for(now, &owed(Some(10))), ms(10));
}

#[test]
fn the_host_never_sleeps_past_what_it_owes_and_never_spins_while_nothing_is_due() {
    let now = Instant::now();
    for resync in [0u64, 1, 24, 25, 26, 500, 2000] {
        for engine in [None, Some(0u64), Some(1), Some(24), Some(25), Some(26), Some(500), Some(5000)] {
            for watching in [false, true] {
                let owed = Owed { resync_at: now + ms(resync), engine_at: engine.map(|at| now + ms(at)), watching };
                let wait = wait_for(now, &owed);
                let what = format!("resync in {resync} ms, engine {engine:?}, watching {watching}: {wait:?}");
                assert!(wait <= ms(resync) && wait <= RESYNC_EVERY, "past the resync: {what}");
                if let Some(at) = engine.filter(|at| *at > 0) {
                    assert!(wait <= ms(at), "past a deadline of the engine: {what}");
                }
                if watching {
                    assert!(wait <= LOOK_EVERY, "past a look: {what}");
                }
                if resync > 0 {
                    assert!(!wait.is_zero(), "spinning: {what}");
                }
            }
        }
    }
}

// ---- `next_due` and `tick` agree -------------------------------------------------------------------------

const MANIFEST: &str = "id = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nrun = [\"sh\", \"-c\", \"true\"]\n\
[[commands]]\nid = \"sync\"\ntitle = \"Sync\"\n\
[[tools]]\nname = \"ping\"\ndescription = \"Answers.\"\n\
[[cli]]\nname = \"poke\"\nsummary = \"Pokes.\"\nusage = \"cursio plugin run demo poke\"\n\
[[panels]]\nid = \"main\"\ntitle = \"Main\"\n\
[[fences]]\nlang = \"kanban\"\n\
[[openers]]\nid = \"db\"\ntitle = \"Open with demo\"\nglob = [\"*.db\"]\n";

/// An engine with one plugin, `demo`, that is running (its first run is 1) and declares a command, a tool, a CLI command, a panel, a fence and an opener.
fn demo_engine(name: &str, t0: Instant) -> (Engine, PathBuf) {
    let dir = std::env::temp_dir().join(format!("cursio-plugin-wait-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut engine = Engine::new(Budgets::default(), dir.clone(), None, false);
    let manifest = parse_manifest(MANIFEST, "demo").expect("the manifest of the demo plugin");
    let found = DiscoveredPlugin { id: "demo".into(), dir: dir.clone(), manifest_sha256: Some("sha1".into()), run_sha256: None, manifest: Ok(manifest) };
    let mut approvals = ApprovalStore::default();
    approvals.approve("demo", "sha1", "cli", 1);
    engine.sync(vec![found], &HashSet::from(["demo".to_string()]), &approvals, &BTreeMap::new(), t0);
    assert_eq!(engine.slots["demo"].status, PluginStatus::Running);
    (engine, dir)
}

/// The same, with `init` answered (the plugin subscribes to `agent_state`), so that nothing is owed.
fn answered_demo(name: &str, t0: Instant) -> (Engine, PathBuf) {
    let (mut engine, dir) = demo_engine(name, t0);
    let reply = RpcFrame::Response(RpcResponse::ok(json!(1), json!({ "protocol": 1, "events": ["agent_state"] }))).to_line();
    engine.on_stdout_line("demo", 1, &reply, t0);
    assert!(engine.slots["demo"].init_deadline.is_none(), "init is answered");
    (engine, dir)
}

/// One request from the plugin `demo` (its first run), as the host reads a line of its stdout.
fn said(engine: &mut Engine, method: &str, params: Value, now: Instant) {
    let line = json!({ "jsonrpc": "2.0", "id": 5, "method": method, "params": params }).to_string();
    engine.on_stdout_line("demo", 1, &line, now);
}

fn text_doc(text: &str) -> Value {
    json!({ "k": "col", "c": [{ "id": "t", "k": "text", "p": { "text": text } }] })
}

/// What the supervisor relies on for one deadline: `next_due` names it, `tick` does nothing a moment before it and something at it, and `next_due` no
/// longer names it once `tick` has met it.
fn met_exactly_at(engine: &mut Engine, now: Instant, due: Instant, what: &str) {
    assert_eq!(engine.next_due(now), Some(due), "{what}: owed at its deadline");
    let early = engine.tick(due - ms(1));
    assert!(early.is_empty(), "{what}: tick does nothing a moment before it: {early:?}");
    assert_eq!(engine.next_due(now), Some(due), "{what}: still owed a moment before it");
    let done = engine.tick(due);
    assert!(!done.is_empty(), "{what}: tick does something at it");
    assert!(engine.next_due(due).is_none_or(|next| next > due), "{what}: no longer owed once tick has met it");
}

#[test]
fn an_engine_owes_nothing_when_no_plugin_waits_for_anything() {
    let t0 = Instant::now();
    let empty = Engine::new(Budgets::default(), std::env::temp_dir(), None, false);
    assert_eq!(empty.next_due(t0), None, "no plugin, nothing owed");
    let (mut engine, dir) = answered_demo("quiet", t0);
    assert_eq!(engine.next_due(t0), None, "a plugin that runs, has answered init and was asked nothing owes nothing");
    assert!(engine.tick(t0 + Duration::from_secs(3600)).is_empty(), "and tick finds nothing to do however long the host waits");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_answer_to_init_is_owed_until_it_comes() {
    let t0 = Instant::now();
    let (mut engine, dir) = demo_engine("init", t0);
    let due = t0 + engine.budgets.call_timeout;
    met_exactly_at(&mut engine, t0, due, "init");
    assert!(matches!(engine.slots["demo"].status, PluginStatus::Failed(_)), "a plugin that did not answer is failed");
    assert_eq!(engine.next_due(due), Some(due + engine.budgets.backoff_first), "and what is owed next is its restart");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_answer_to_a_command_a_tool_and_a_cli_call_is_owed_until_it_comes() {
    let t0 = Instant::now();
    let t1 = t0 + ms(100);
    let (mut engine, dir) = answered_demo("command", t0);
    engine.run_command("demo", "sync", None, 11, t1).expect("a command");
    let due = t1 + engine.budgets.call_timeout;
    met_exactly_at(&mut engine, t1, due, "a command");

    let (mut engine, dir_tool) = answered_demo("tool", t0);
    engine.call_tool("demo", "ping", json!({}), 12, t1).expect("a tool");
    met_exactly_at(&mut engine, t1, t1 + ms(5000), "a tool");
    assert_eq!(engine.next_due(t1 + ms(5000)), None, "one timeout of a tool is not a failure of the plugin, and nothing is owed after it");

    let (mut engine, dir_cli) = answered_demo("cli", t0);
    engine.run_cli("demo", "poke", Vec::new(), 13, t1).expect("a cli call");
    let due = t1 + engine.budgets.call_timeout;
    met_exactly_at(&mut engine, t1, due, "a cli call");
    for dir in [dir, dir_tool, dir_cli] {
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_restart_is_owed_only_for_a_plugin_that_is_on() {
    let t0 = Instant::now();
    let t1 = t0 + ms(100);
    let (mut engine, dir) = answered_demo("restart", t0);
    engine.on_process_exit("demo", 1, 1, t1);
    let due = t1 + engine.budgets.backoff_first;
    assert_eq!(engine.slots["demo"].restart_at, Some(due));

    // A deadline left behind by a plugin that does not run is not owed: `tick` lets it pass.
    engine.slots.get_mut("demo").unwrap().pending_commands.insert(9, (1, "sync".into(), t1 + ms(1)));
    assert_eq!(engine.next_due(t1), Some(due));
    assert!(engine.tick(t1 + ms(500)).is_empty(), "tick lets the leftover deadline of a plugin that does not run pass");
    engine.slots.get_mut("demo").unwrap().pending_commands.clear();

    // Turned off, not approved, or in safe mode: not restarted, so nothing is owed for it.
    let late = due + Duration::from_secs(60);
    engine.slots.get_mut("demo").unwrap().enabled = false;
    assert_eq!(engine.next_due(t1), None, "off");
    assert!(engine.tick(late).is_empty());
    engine.slots.get_mut("demo").unwrap().enabled = true;
    engine.slots.get_mut("demo").unwrap().approved = false;
    assert_eq!(engine.next_due(t1), None, "not approved");
    assert!(engine.tick(late).is_empty());
    engine.slots.get_mut("demo").unwrap().approved = true;
    engine.safe_mode = true;
    assert_eq!(engine.next_due(t1), None, "safe mode");
    assert!(engine.tick(late).is_empty());
    engine.safe_mode = false;

    met_exactly_at(&mut engine, t1, due, "the restart of a plugin that is on");
    assert!(engine.slots["demo"].run_id.is_some(), "it runs again");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_burst_of_agent_state_events_is_owed_at_the_end_of_its_window() {
    let t0 = Instant::now();
    let (mut engine, dir) = answered_demo("events", t0);
    for at in 0..5u64 {
        let event = PluginEvent::AgentState {
            pane: 7,
            ts: at,
            state: format!("step-{at}"),
            agent: Some("claude".into()),
            message: None,
            task: None,
            activity: None,
        };
        engine.notify_event(&event, t0 + ms(at * 10));
    }
    // The first went out at once; the other four wait for the window that began with it.
    let due = t0 + engine.budgets.coalesce_window;
    met_exactly_at(&mut engine, t0 + ms(40), due, "coalesced events");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_panel_document_that_waits_for_its_turn_is_owed_at_the_end_of_the_hold() {
    let t0 = Instant::now();
    let (mut engine, dir) = answered_demo("panel", t0);
    said(&mut engine, "ui.panel.set", json!({ "panel": "main", "doc": text_doc("one") }), t0);
    assert_eq!(engine.next_due(t0), None, "the first document of a panel is told at once and nothing waits");
    said(&mut engine, "ui.panel.set", json!({ "panel": "main", "doc": text_doc("two") }), t0 + ms(10));
    assert!(engine.slots["demo"].panels["main"].held.is_some(), "the second waits for its turn");
    met_exactly_at(&mut engine, t0 + ms(10), t0 + tsp::panel::PANEL_HOLD, "the turn of a panel");
    assert!(engine.slots["demo"].panels["main"].held.is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_answer_to_a_fence_and_to_an_open_is_owed_until_it_comes() {
    let t0 = Instant::now();
    let (mut engine, dir) = answered_demo("fence", t0);
    engine.fence("demo", "kanban", "todo: x", 21, t0).expect("a fence");
    met_exactly_at(&mut engine, t0, t0 + FENCE_WAIT, "a fence");
    engine.open("demo", "db", "/tmp/a.db", None, 22, t0 + ms(10)).expect("an open");
    met_exactly_at(&mut engine, t0 + ms(10), t0 + ms(10) + OPEN_WAIT, "an open");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_twenty_seconds_after_an_update_are_owed_until_they_are_over() {
    let t0 = Instant::now();
    let (mut engine, dir) = answered_demo("update", t0);
    let deadline = t0 + Duration::from_secs(20);
    let watch = UpdateWatch { target_rev: "abc".into(), started_at: t0, deadline, init_answered: true };
    engine.slots.get_mut("demo").unwrap().update_watch = Some(watch);
    assert_eq!(engine.next_due(t0), Some(deadline));
    assert!(engine.tick(deadline - ms(1)).is_empty() && engine.slots["demo"].update_watch.is_some(), "the watch goes on until its deadline");
    engine.tick(deadline);
    assert!(engine.slots["demo"].update_watch.is_none(), "a plugin that runs and answered init passes the watch");
    assert_eq!(engine.next_due(deadline), None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_first_of_several_deadlines_is_the_one_owed() {
    let t0 = Instant::now();
    let (mut engine, dir) = answered_demo("several", t0);
    said(&mut engine, "ui.panel.set", json!({ "panel": "main", "doc": text_doc("one") }), t0);
    said(&mut engine, "ui.panel.set", json!({ "panel": "main", "doc": text_doc("two") }), t0 + ms(10));
    for at in 0..3u64 {
        let event = PluginEvent::AgentState { pane: 7, ts: at, state: "working".into(), agent: None, message: None, task: None, activity: None };
        engine.notify_event(&event, t0 + ms(at * 10));
    }
    engine.run_command("demo", "sync", None, 31, t0 + ms(50)).expect("a command");
    let command = t0 + ms(50) + engine.budgets.call_timeout;
    let panel = t0 + tsp::panel::PANEL_HOLD;
    let events = t0 + engine.budgets.coalesce_window;
    assert!(panel < events && events < command, "the three are told apart by the clock");

    assert_eq!(engine.next_due(t0 + ms(50)), Some(panel));
    engine.tick(panel);
    assert_eq!(engine.next_due(panel), Some(events), "the panel is told, and the events are next");
    engine.tick(events);
    assert_eq!(engine.next_due(events), Some(command), "the events are flushed, and the command is last");
    let _ = std::fs::remove_dir_all(&dir);
}

// ---- a supervisor on a thread of its own -----------------------------------------------------------------

/// A backend for a host that runs on its own thread: it keeps which plugins are on, and every list that the host broadcast, with the time.
#[derive(Default)]
pub(super) struct Probe {
    enabled: Mutex<HashSet<String>>,
    broadcasts: Mutex<Vec<(Instant, Vec<PluginSummary>)>>,
    /// While it is set the config file is one that was saved in the middle of a line: `read_config` says it was not read whole (b4838).
    half_typed: AtomicBool,
}

impl Probe {
    /// A person saves the config half typed (`true`), and finishes the line (`false`).
    pub(super) fn half_typed(&self, on: bool) {
        self.half_typed.store(on, Ordering::Relaxed);
    }

    /// What the host said of one plugin's status, one entry for each broadcast that had it, in order.
    pub(super) fn statuses(&self, id: &str) -> Vec<(Instant, PluginStatus)> {
        let broadcasts = self.broadcasts.lock().unwrap();
        broadcasts
            .iter()
            .filter_map(|(at, list)| list.iter().find(|plugin| plugin.id == id).map(|plugin| (*at, plugin.status.clone())))
            .collect()
    }

    /// When the host first said that `id` had failed.
    fn failed_at(&self, id: &str) -> Option<Instant> {
        self.statuses(id).into_iter().find(|(_, status)| matches!(status, PluginStatus::Failed(_))).map(|(at, _)| at)
    }
}

impl HostBackend for Arc<Probe> {
    fn handle_call(&self, _plugin_id: &str, _call: HostCall) -> Result<Value, (String, String)> {
        Ok(json!({ "ok": true }))
    }
    fn broadcast_plugins(&self, plugins: Vec<PluginSummary>) {
        self.broadcasts.lock().unwrap().push((Instant::now(), plugins));
    }
    fn broadcast_toast(&self, _plugin: String, _level: String, _title: String, _sub: Option<String>) {}
    fn load_config(&self) -> (HashSet<String>, BTreeMap<String, PluginUserConfig>) {
        (self.enabled.lock().unwrap().clone(), BTreeMap::new())
    }
    fn read_config(&self) -> Option<(HashSet<String>, BTreeMap<String, PluginUserConfig>)> {
        if self.half_typed.load(Ordering::Relaxed) { None } else { Some(self.load_config()) }
    }
    fn set_enabled_in_config(&self, id: &str, on: bool) -> Result<(), String> {
        let mut enabled = self.enabled.lock().unwrap();
        if on {
            enabled.insert(id.to_string());
        } else {
            enabled.remove(id);
        }
        Ok(())
    }
    fn set_setting_in_config(&self, _id: &str, _key: &str, _value: &Value) -> Result<(), String> {
        Ok(())
    }
    fn forget_in_config(&self, id: &str) -> Result<(), String> {
        self.enabled.lock().unwrap().remove(id);
        Ok(())
    }
}

/// A supervisor running on a thread of its own that counts its rounds, over a folder with one plugin for each `(id, shell script)`.
pub(super) struct Running {
    pub(super) host: Handle,
    rounds: Arc<AtomicUsize>,
    pub(super) probe: Arc<Probe>,
    pub(super) dir: PathBuf,
    thread: std::thread::JoinHandle<()>,
}

pub(super) fn run_host(name: &str, plugins: &[(&str, &str)], budgets: Budgets) -> Running {
    run_host_resyncing(name, plugins, budgets, None)
}

/// The same, and `resync` is how often the host looks at the plugin folders in place of its two seconds, for a test that tells a host that woke at
/// a deadline from one that slept to its resync by a resync that no loaded machine can be taken for.
fn run_host_resyncing(name: &str, plugins: &[(&str, &str)], budgets: Budgets, resync: Option<Duration>) -> Running {
    let dir = std::env::temp_dir().join(format!("cursio-plugin-wait-host-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (plugins_dir, data_dir) = (dir.join("plugins"), dir.join("data"));
    std::fs::create_dir_all(&plugins_dir).unwrap();
    std::fs::create_dir_all(&data_dir).unwrap();
    for (id, script) in plugins {
        std::fs::create_dir_all(plugins_dir.join(id)).unwrap();
        // The script is one line for the shell of the system, `sh -c` on a Unix and `cmd /c` on Windows: `exit 1` is the same word in both.
        let (shell, flag) = if cfg!(windows) { ("cmd", "/c") } else { ("sh", "-c") };
        let manifest = format!("id = \"{id}\"\nname = \"{id}\"\nversion = \"0.1.0\"\nrun = [\"{shell}\", \"{flag}\", \"{script}\"]\n");
        std::fs::write(plugins_dir.join(id).join("plugin.toml"), manifest).unwrap();
    }
    let probe = Arc::new(Probe::default());
    let setup = Setup {
        plugins_dir,
        data_dir,
        sock_path: dir.join("cursio.sock"),
        machine: None,
        safe_mode: false,
        budgets,
        backend: Box::new(Arc::clone(&probe)),
    };
    let (tx, rx) = mpsc::channel();
    let (rounds, tx_loop) = (Arc::new(AtomicUsize::new(0)), tx.clone());
    let counted = Arc::clone(&rounds);
    let checkers = Arc::new(AtomicUsize::new(0));
    let counting = Arc::clone(&checkers);
    let thread = std::thread::spawn(move || {
        ROUNDS.with(|slot| *slot.borrow_mut() = Some(counted));
        RESYNC.with(|slot| slot.set(resync));
        run_supervisor(setup, rx, tx_loop, counting);
    });
    Running { host: Handle { tx, checkers }, rounds, probe, dir, thread }
}

impl Running {
    fn rounds(&self) -> usize {
        self.rounds.load(Ordering::Relaxed)
    }

    /// Stops the host, waits for it to end, and clears its folder.
    pub(super) fn stop(self) {
        self.host.shutdown();
        let _ = self.thread.join();
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Budgets that a loaded machine can meet: nothing in them times out within the test, and a plugin that fails is restarted as often as it fails.
pub(super) fn budgets(backoff: Duration) -> Budgets {
    Budgets {
        call_timeout: Duration::from_secs(30),
        backoff_first: backoff,
        backoff_second: backoff,
        failure_window: Duration::from_secs(60),
        max_failures: 1000,
        kill_grace: ms(20),
        ..Budgets::default()
    }
}

/// Waits for `done` to be true, for as long as `limit` stretched by the slack (a deadline for a state, no pace).
pub(super) fn wait_until(limit: Duration, mut done: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + crate::testkit::slack_for(limit);
    while Instant::now() < end {
        if done() {
            return true;
        }
        std::thread::sleep(ms(10));
    }
    done()
}

#[test]
fn a_host_with_no_plugin_goes_round_its_loop_a_few_times_in_a_second_and_not_forty() {
    let running = run_host("none", &[], budgets(ms(300)));
    std::thread::sleep(ms(1200));
    let rounds = running.rounds();
    running.stop();
    assert!(rounds <= 3, "{rounds} rounds in 1.2 s: it waits for its resync, two seconds, and not 25 ms (it went round 48 times)");
}

#[test]
fn a_message_wakes_a_host_that_is_asleep_in_its_long_wait_at_once() {
    let running = run_host("wake", &[], budgets(ms(300)));
    std::thread::sleep(ms(300));
    let asked = Instant::now();
    let list = running.host.list();
    let took = asked.elapsed();
    running.stop();
    assert!(list.is_empty(), "no plugin is installed");
    assert!(took < ms(1000), "the list was answered in {took:?}: the host slept through the request");
}

#[test]
fn a_plugin_that_ended_with_its_output_held_open_is_noticed_in_a_look_and_not_at_the_next_resync() {
    // The shell ends at once, and the program that it left behind (a `sleep`, and a `ping` on a Windows, whose shell has no `sleep`) holds the end of
    // its output open for two minutes: no end of output is told to the host in that time, so only its look at the process can see that the plugin is
    // gone. The resync is two minutes off as well, so that a host that waited for either is told from one that was a little slow, and what is waited
    // for is the state, for half a minute: not a time that the host takes. On a Windows with a program that looks at every file and every process
    // it starts the shell, writes the line about the failure and ends what the plugin left in more than a second, and that is no part of what is held here.
    let script = if cfg!(windows) { "start /b ping -n 120 127.0.0.1 >nul & exit 0" } else { "(sleep 120 &); exit 0" };
    let running = run_host_resyncing("held", &[("held", script)], budgets(Duration::from_secs(30)), Some(Duration::from_secs(120)));
    running.host.set_enabled("held", true, false, "cli").expect("a person turns it on");
    let failed = wait_until(Duration::from_secs(30), || running.probe.failed_at("held").is_some());
    running.stop();
    assert!(failed, "the host did not see in 30 s that the plugin had ended (it looks at a running plugin every 25 ms, and its resync was two minutes off)");
}

#[test]
fn a_restart_that_is_due_is_made_when_it_is_due_and_not_at_the_next_resync() {
    // The plugin ends at once each time it is started and nothing is alive between two starts: only the deadline of its restart wakes the host.
    // Its resync is put two minutes off, so that a host that slept through the deadline to it is not one that was a little slow: the restart is
    // waited for for half a minute, and a host that woke when it was due makes it in three seconds and a little, whatever the load. The backoff
    // is three seconds and not one because the restart is due from the moment the end was seen, and the host says that the plugin failed only
    // after the line about it is in the log and the programs it left are ended: most of a second on a Windows with a program that looks at
    // every file and every process, which with a backoff of one second would leave less than the half second that is asked below between
    // that word and a restart that is on time.
    let running = run_host_resyncing("restart", &[("flaky", "exit 1")], budgets(ms(3000)), Some(Duration::from_secs(120)));
    running.host.set_enabled("flaky", true, false, "cli").expect("a person turns it on");
    let failed_then_on = |statuses: &[(Instant, PluginStatus)]| {
        let failed = statuses.iter().position(|(_, status)| matches!(status, PluginStatus::Failed(_)))?;
        let on = statuses[failed..].iter().find(|(_, status)| !matches!(status, PluginStatus::Failed(_)))?;
        Some(on.0.saturating_duration_since(statuses[failed].0))
    };
    let restarted = wait_until(Duration::from_secs(30), || failed_then_on(&running.probe.statuses("flaky")).is_some());
    let statuses = running.probe.statuses("flaky");
    running.stop();
    let gap = failed_then_on(&statuses)
        .unwrap_or_else(|| panic!("the plugin was not started again within 30 s: the host slept through the deadline, to its next resync (restarted: {restarted}): {statuses:?}"));
    assert!(gap >= ms(500), "restarted {gap:?} after it failed, long before its second was over");
}

#[test]
fn a_host_that_waits_for_a_restart_goes_round_its_loop_no_more_than_once_while_it_waits() {
    // The plugin ends at once and its restart is five seconds off: nothing is alive and nothing is due, and the wait is the resync.
    let running = run_host("waiting", &[("flaky", "exit 1")], budgets(Duration::from_secs(5)));
    running.host.set_enabled("flaky", true, false, "cli").expect("a person turns it on");
    assert!(wait_until(Duration::from_secs(5), || running.probe.failed_at("flaky").is_some()), "the plugin failed");
    std::thread::sleep(ms(100));
    let before = running.rounds();
    std::thread::sleep(ms(800));
    let after = running.rounds();
    running.stop();
    assert!(after - before <= 1, "{} rounds in 0.8 s of waiting for a restart (it went round 32 times)", after - before);
}
