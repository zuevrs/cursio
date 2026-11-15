//! The ask of a turn that ended (`turn_asks.rs`, `b1508`) against plugins that behave badly. The host asks every plugin that checks turns at once,
//! waits two seconds for them, and fails open in every way there is: a check may hold Done and can do nothing else. No process runs here: a line
//! that a plugin would print is given to `on_stdout_line` as the supervisor gives it, and the clock is the test's own.

use super::*;
use crate::turn_check::{ASK_WAIT, HOLDS_IN_A_ROW, Outcome, Verdict};
use serde_json::json;

fn ms(n: u64) -> Duration {
    Duration::from_millis(n)
}

fn manifest_text(id: &str, extra: &str) -> String {
    format!("id = \"{id}\"\nname = \"Plugin {id}\"\nversion = \"0.1.0\"\nrun = [\"sh\", \"-c\", \"true\"]\n{extra}")
}

/// The run that the plugin `id` is in (the engine counts runs for all its plugins together).
fn run_of(engine: &Engine, id: &str) -> u64 {
    engine.slots[id].run_id.expect("the plugin runs")
}

/// An engine whose plugins run and have answered `init`. Each of `plugins` is `(id, says checks_turns)`.
fn engine_of(name: &str, plugins: &[(&str, bool)], t0: Instant) -> (Engine, PathBuf) {
    let dir = std::env::temp_dir().join(format!("cursio-plugin-turn-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut engine = Engine::new(Budgets::default(), dir.clone(), None, false);
    let mut found = Vec::new();
    let mut approvals = ApprovalStore::default();
    let mut enabled = HashSet::new();
    for (id, checks) in plugins {
        let text = manifest_text(id, if *checks { "checks_turns = true\n" } else { "" });
        let manifest = parse_manifest(&text, id).expect("the manifest of a plugin that checks turns");
        found.push(DiscoveredPlugin { id: id.to_string(), dir: dir.clone(), manifest_sha256: Some("sha1".into()), run_sha256: None, manifest: Ok(manifest) });
        approvals.approve(id, "sha1", "cli", 1);
        enabled.insert(id.to_string());
    }
    engine.sync(found, &enabled, &approvals, &BTreeMap::new(), t0);
    for (id, _) in plugins {
        assert_eq!(engine.slots[*id].status, PluginStatus::Running, "{id}");
        let run = run_of(&engine, id);
        engine.on_stdout_line(id, run, &json!({ "jsonrpc": "2.0", "id": 1, "result": { "protocol": 1 } }).to_string(), t0);
        assert!(engine.slots[*id].init_deadline.is_none(), "{id}: init is answered");
    }
    (engine, dir)
}

/// The requests that the host sent to plugins: the plugin's id and the request as it went.
fn requests(effects: &[EngineEffect]) -> Vec<(String, Value)> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            EngineEffect::SendLine { id, line, .. } => Some((id.clone(), serde_json::from_str::<Value>(line).expect("a line of JSON"))),
            _ => None,
        })
        .collect()
}

/// The rounds that the effects end: the token and the one answer.
fn checked(effects: &[EngineEffect]) -> Vec<(u64, Outcome)> {
    effects
        .iter()
        .filter_map(|effect| match effect {
            EngineEffect::TurnChecked { token, outcome } => Some((*token, outcome.clone())),
            _ => None,
        })
        .collect()
}

fn params(pane: u32) -> TurnCheckParams {
    crate::turn_check::params_of(pane, 1_000, Some("claude"), Some("/tmp/p"), Some("All done."), &["src/a.rs".to_string()])
}

/// The plugin `id` answers `request` with `result`.
fn says(engine: &mut Engine, id: &str, request: &Value, result: Value, now: Instant) -> Vec<EngineEffect> {
    let line = json!({ "jsonrpc": "2.0", "id": request["id"], "result": result }).to_string();
    let run = run_of(engine, id);
    engine.on_stdout_line(id, run, &line, now).0
}

fn hold(reason: &str) -> Value {
    json!({ "verdict": "hold", "reason": reason })
}

fn only_request(engine: &mut Engine, token: u64, pane: u32, now: Instant) -> Value {
    let mut sent = requests(&engine.check_turn(token, &params(pane), now));
    assert_eq!(sent.len(), 1, "one plugin asks");
    sent.remove(0).1
}

fn tidy(dir: PathBuf) {
    let _ = std::fs::remove_dir_all(dir);
}

// ---- the manifest and the request -------------------------------------------------------------------------

#[test]
fn the_key_checks_turns_is_read_as_a_switch_and_is_no_longer_an_unknown_key() {
    let said = |extra: &str| parse_manifest(&manifest_text("demo", extra), "demo");
    let on = said("checks_turns = true\n").unwrap();
    assert!(on.checks_turns && on.unknown.is_empty(), "{:?}", on.unknown);
    assert!(!said("").unwrap().checks_turns, "a manifest without the key checks nothing");
    assert!(!said("checks_turns = false\n").unwrap().checks_turns);
    let inside = parse_manifest("[plugin]\nid = \"demo\"\nname = \"Demo\"\nversion = \"0.1.0\"\nrun = [\"sh\", \"run.sh\"]\nchecks_turns = true\n", "demo").unwrap();
    assert!(inside.checks_turns, "in the `[plugin]` section it is hoisted as the other header keys are");
    for odd in ["checks_turns = \"yes\"\n", "checks_turns = 1\n", "checks_turns = [true]\n"] {
        assert!(said(odd).is_err(), "{odd:?}: a word that is not a switch is a refusal and not a plugin that checks");
    }
    let json = serde_json::to_value(said("").unwrap()).unwrap();
    assert!(json.get("checks_turns").is_none(), "a plugin that says nothing adds no key to its summary: {json}");
}

#[test]
fn a_plugin_that_says_it_checks_turns_is_asked_once_with_the_turn_and_one_that_says_nothing_is_not_asked() {
    let t0 = Instant::now();
    let (mut engine, dir) = engine_of("shape", &[("checker", true), ("quiet", false)], t0);
    assert_eq!(engine.checkers(), 1, "only the plugin that said so");
    assert!(engine.summaries().iter().any(|plugin| plugin.id == "checker" && plugin.checks_turns), "the list says it, for the card that turns it on");
    assert!(engine.summaries().iter().all(|plugin| plugin.id != "quiet" || !plugin.checks_turns));
    let asked = engine.check_turn(7, &params(3), t0);
    let sent = requests(&asked);
    assert_eq!(sent.len(), 1, "{asked:?}");
    let (id, request) = &sent[0];
    assert_eq!(id, "checker");
    assert_eq!(request["method"], json!("turn.check"));
    assert!(request["id"].is_u64(), "a request that wants an answer: {request}");
    assert_eq!(
        request["params"],
        json!({ "pane": 3, "ts": 1000, "agent": "claude", "cwd": "/tmp/p", "summary": "All done.", "changed": ["src/a.rs"] })
    );
    assert!(checked(&asked).is_empty(), "the turn waits for the answer");
    assert_eq!(engine.next_due(t0), Some(t0 + ASK_WAIT), "and the host knows when to stop waiting");
    tidy(dir);
}

// ---- the hostile plugins -----------------------------------------------------------------------------------

#[test]
fn a_plugin_that_sleeps_five_seconds_is_a_pass_at_two_and_the_turn_ends_at_two_and_not_at_five() {
    let t0 = Instant::now();
    let (mut engine, dir) = engine_of("sleeper", &[("checker", true)], t0);
    let request = only_request(&mut engine, 7, 3, t0);
    assert!(checked(&engine.tick(t0 + ms(1_999))).is_empty(), "a moment before the two seconds the turn still waits");
    assert_eq!(engine.next_due(t0), Some(t0 + ASK_WAIT));
    let ended = engine.tick(t0 + ASK_WAIT);
    assert_eq!(checked(&ended), vec![(7, Outcome::pass())], "at two seconds it is a pass, and nothing is shown");
    assert_eq!(engine.next_due(t0 + ASK_WAIT), None, "nothing is waited for any more");
    // The sleeper wakes at five seconds and says hold: the turn was over three seconds ago.
    let late = says(&mut engine, "checker", &request, hold("too late"), t0 + Duration::from_secs(5));
    assert!(late.is_empty(), "a late answer is read by nobody: {late:?}");
    assert_eq!(engine.slots["checker"].status, PluginStatus::Running, "and it is no fault of the plugin's");
    assert!(engine.slots["checker"].strikes.is_empty(), "nor a hold to count against it");
    tidy(dir);
}

#[test]
fn a_plugin_that_answers_twice_is_read_once_and_the_second_answer_changes_nothing() {
    let t0 = Instant::now();
    let (mut engine, dir) = engine_of("twice", &[("alpha", true), ("beta", true)], t0);
    let sent = requests(&engine.check_turn(7, &params(3), t0));
    let of = |id: &str| sent.iter().find(|(who, _)| who == id).unwrap().1.clone();
    let first = says(&mut engine, "alpha", &of("alpha"), hold("red"), t0 + ms(10));
    assert!(checked(&first).is_empty(), "beta has not answered");
    // alpha tries to take its hold back.
    let again = says(&mut engine, "alpha", &of("alpha"), json!({ "verdict": "pass" }), t0 + ms(20));
    assert!(checked(&again).is_empty() && engine.slots["alpha"].status == PluginStatus::Running, "{again:?}");
    let ended = says(&mut engine, "beta", &of("beta"), json!({ "verdict": "pass" }), t0 + ms(30));
    let got = checked(&ended);
    assert_eq!((got.len(), got[0].0, got[0].1.verdict), (1, 7, Verdict::Hold), "{ended:?}");
    assert_eq!((got[0].1.plugin.as_str(), got[0].1.reason.as_str()), ("Plugin alpha", "red"));
    // And after the round is over a third answer finds nothing, whichever way it points.
    for result in [hold("x"), json!({ "verdict": "pass" })] {
        assert!(says(&mut engine, "alpha", &of("alpha"), result, t0 + ms(40)).is_empty());
    }
    tidy(dir);
}

#[test]
fn a_plugin_that_passes_and_then_holds_is_read_as_the_pass() {
    let t0 = Instant::now();
    let (mut engine, dir) = engine_of("pass-then-hold", &[("checker", true)], t0);
    let request = only_request(&mut engine, 7, 3, t0);
    let first = says(&mut engine, "checker", &request, json!({ "verdict": "pass" }), t0 + ms(10));
    assert_eq!(checked(&first), vec![(7, Outcome::pass())]);
    assert!(says(&mut engine, "checker", &request, hold("changed my mind"), t0 + ms(20)).is_empty());
    tidy(dir);
}

#[test]
fn an_answer_that_names_another_pane_is_a_pass_and_two_panes_asked_at_once_are_answered_each_by_its_own_request() {
    let t0 = Instant::now();
    let (mut engine, dir) = engine_of("panes", &[("checker", true)], t0);
    let a = only_request(&mut engine, 1, 3, t0);
    let b = only_request(&mut engine, 2, 4, t0);
    assert_ne!(a["id"], b["id"], "a request of its own for each turn");
    let wrong = says(&mut engine, "checker", &a, json!({ "verdict": "hold", "pane": 4, "reason": "not for this pane" }), t0 + ms(10));
    assert_eq!(checked(&wrong), vec![(1, Outcome::pass())], "an answer about pane 4 does not hold pane 3");
    let right = says(&mut engine, "checker", &b, json!({ "verdict": "hold", "pane": 4, "reason": "red" }), t0 + ms(20));
    let got = checked(&right);
    assert_eq!(got.len(), 1, "{right:?}");
    assert_eq!((got[0].0, got[0].1.verdict, got[0].1.reason.as_str()), (2, Verdict::Hold, "red"), "the answer that names its own pane holds it");
    // A request id that was never sent.
    let run = run_of(&engine, "checker");
    let stray = engine.on_stdout_line("checker", run, &json!({ "jsonrpc": "2.0", "id": 9_999, "result": hold("x") }).to_string(), t0 + ms(30)).0;
    assert!(checked(&stray).is_empty(), "{stray:?}");
    tidy(dir);
}

#[test]
fn a_ten_megabyte_answer_fails_the_plugin_and_the_turn_ends_as_a_pass_at_the_next_look_and_not_after_two_seconds() {
    let t0 = Instant::now();
    let (mut engine, dir) = engine_of("huge", &[("checker", true)], t0);
    let request = only_request(&mut engine, 7, 3, t0);
    let huge = json!({ "jsonrpc": "2.0", "id": request["id"], "result": { "verdict": "hold", "reason": "x".repeat(10 * 1024 * 1024) } }).to_string();
    assert!(huge.len() > 10 * 1024 * 1024);
    let run = run_of(&engine, "checker");
    let failed = engine.on_stdout_line("checker", run, &huge, t0 + ms(50)).0;
    assert!(checked(&failed).is_empty(), "the line is never parsed, so it holds nothing: {failed:?}");
    assert!(matches!(engine.slots["checker"].status, PluginStatus::Failed(_)), "{:?}", engine.slots["checker"].status);
    assert_eq!(checked(&engine.tick(t0 + ms(60))), vec![(7, Outcome::pass())], "the plugin that was asked is gone: a pass, well before two seconds");
    assert_eq!(engine.checkers(), 0, "and a plugin that failed is not asked for the next turn");
    assert_eq!(checked(&engine.check_turn(8, &params(3), t0 + ms(70))), vec![(8, Outcome::pass())]);
    tidy(dir);
}

#[test]
fn an_answer_that_is_not_a_word_of_ours_is_a_pass_and_wipes_nothing_in_the_wrong_direction() {
    let t0 = Instant::now();
    let (mut engine, dir) = engine_of("words", &[("checker", true)], t0);
    let odd = [
        json!({ "verdict": "allow" }),
        json!({ "verdict": "done" }),
        json!({ "verdict": "release" }),
        json!({ "verdict": "HOLD" }),
        json!({ "verdict": " hold" }),
        json!({ "verdict": "pass " }),
        json!({ "verdict": "" }),
        json!({ "verdict": true }),
        json!({ "verdict": 1 }),
        json!({ "verdict": ["hold"] }),
        json!({ "verdict": null }),
        json!({ "reason": "no verdict at all" }),
        json!("hold"),
        json!(["hold"]),
        json!(7),
        Value::Null,
    ];
    for (at, answer) in odd.iter().enumerate() {
        let token = 100 + at as u64;
        let request = only_request(&mut engine, token, 3, t0);
        let done = says(&mut engine, "checker", &request, answer.clone(), t0 + ms(5));
        assert_eq!(checked(&done), vec![(token, Outcome::pass())], "{answer}: a pass");
    }
    assert!(engine.slots["checker"].strikes.is_empty(), "none of them is a hold");
    // An error is no verdict either, and the plugin is not failed for it.
    let request = only_request(&mut engine, 200, 3, t0);
    let line = json!({ "jsonrpc": "2.0", "id": request["id"], "error": { "code": "boom", "message": "no" } }).to_string();
    let run = run_of(&engine, "checker");
    let done = engine.on_stdout_line("checker", run, &line, t0 + ms(6)).0;
    assert_eq!(checked(&done), vec![(200, Outcome::pass())]);
    assert_eq!(engine.slots["checker"].status, PluginStatus::Running);
    tidy(dir);
}

#[test]
fn a_reason_that_is_long_or_carries_a_terminal_sequence_is_made_fit_to_show() {
    let t0 = Instant::now();
    let (mut engine, dir) = engine_of("reason", &[("checker", true)], t0);
    let request = only_request(&mut engine, 7, 3, t0);
    let text = format!("red\u{1b}[2J\nand more {}", "x".repeat(500));
    let done = says(&mut engine, "checker", &request, json!({ "verdict": "ask", "reason": text }), t0 + ms(5));
    let outcome = checked(&done).remove(0).1;
    assert_eq!(outcome.verdict, Verdict::Ask);
    assert!(outcome.reason.chars().count() <= crate::turn_check::REASON_MOST, "{}", outcome.reason.chars().count());
    assert!(!outcome.reason.contains('\u{1b}') && !outcome.reason.contains('\n'), "{:?}", outcome.reason);
    assert!(outcome.reason.starts_with("red"), "{:?}", outcome.reason);
    tidy(dir);
}

#[test]
fn a_plugin_that_holds_ten_turn_ends_in_a_row_is_asked_for_three_and_ignored_for_that_pane_from_the_fourth() {
    let t0 = Instant::now();
    let (mut engine, dir) = engine_of("ten", &[("checker", true)], t0);
    let mut asked_turns = 0;
    for turn in 1..=10u64 {
        let asked = engine.check_turn(turn, &params(3), t0);
        let sent = requests(&asked);
        if turn <= u64::from(HOLDS_IN_A_ROW) {
            assert_eq!(sent.len(), 1, "turn {turn}: asked");
            let done = says(&mut engine, "checker", &sent[0].1, hold("still red"), t0 + ms(5));
            assert_eq!(checked(&done).len(), 1, "turn {turn}");
            assert_eq!(checked(&done)[0].1.verdict, Verdict::Hold, "turn {turn}: held");
            asked_turns += 1;
        } else {
            assert!(sent.is_empty(), "turn {turn}: from the fourth the plugin is not asked: {sent:?}");
            assert_eq!(checked(&asked), vec![(turn, Outcome::pass())], "turn {turn}: the turn ends at once, nothing is shown");
            assert_eq!(engine.next_due(t0), None, "turn {turn}: nothing is waited for");
        }
    }
    assert_eq!(asked_turns, HOLDS_IN_A_ROW);
    // Another pane is a pane of its own; the guard is for the pane that the plugin cannot be satisfied about.
    assert_eq!(requests(&engine.check_turn(11, &params(4), t0)).len(), 1);
    tidy(dir);
}

#[test]
fn a_pass_in_between_wipes_the_count_so_a_plugin_that_is_sometimes_satisfied_is_always_asked() {
    let t0 = Instant::now();
    let (mut engine, dir) = engine_of("wipe", &[("checker", true)], t0);
    for turn in 1..=12u64 {
        let request = only_request(&mut engine, turn, 3, t0);
        let answer = if turn % 3 == 0 { json!({ "verdict": "pass" }) } else { hold("red") };
        says(&mut engine, "checker", &request, answer, t0 + ms(5));
    }
    assert!(engine.slots["checker"].strikes.asks(3), "two holds and a pass, again and again: still asked");
    tidy(dir);
}

#[test]
fn a_plugin_that_is_turned_off_or_reloaded_is_asked_about_every_pane_again() {
    let t0 = Instant::now();
    let (mut engine, dir) = engine_of("forget", &[("checker", true)], t0);
    for turn in 1..=3u64 {
        let request = only_request(&mut engine, turn, 3, t0);
        says(&mut engine, "checker", &request, hold("red"), t0 + ms(5));
    }
    assert!(!engine.slots["checker"].strikes.asks(3), "three holds: ignored for the pane");
    let text = manifest_text("checker", "checks_turns = true\n");
    let found = || vec![DiscoveredPlugin { id: "checker".into(), dir: dir.clone(), manifest_sha256: Some("sha1".into()), run_sha256: None, manifest: Ok(parse_manifest(&text, "checker").unwrap()) }];
    let mut approvals = ApprovalStore::default();
    approvals.approve("checker", "sha1", "cli", 1);
    engine.sync(found(), &HashSet::new(), &approvals, &BTreeMap::new(), t0 + ms(10));
    assert!(engine.slots["checker"].strikes.asks(3), "turned off: the count starts afresh");
    // Turned on again and held three times more, a reload forgets it too.
    let enabled = HashSet::from(["checker".to_string()]);
    engine.sync(found(), &enabled, &approvals, &BTreeMap::new(), t0 + ms(20));
    let run = engine.slots["checker"].run_id.expect("it runs");
    engine.on_stdout_line("checker", run, &json!({ "jsonrpc": "2.0", "id": 1, "result": { "protocol": 1 } }).to_string(), t0 + ms(25));
    for turn in 10..13u64 {
        let sent = requests(&engine.check_turn(turn, &params(3), t0 + ms(30)));
        assert_eq!(sent.len(), 1, "turn {turn}");
        let line = json!({ "jsonrpc": "2.0", "id": sent[0].1["id"], "result": hold("red") }).to_string();
        engine.on_stdout_line("checker", run, &line, t0 + ms(35));
    }
    assert!(!engine.slots["checker"].strikes.asks(3));
    engine.reload("checker", found().remove(0), &approvals, t0 + ms(40)).expect("reloaded");
    assert!(engine.slots["checker"].strikes.asks(3), "a reload starts it afresh");
    tidy(dir);
}

// ---- several plugins -----------------------------------------------------------------------------------------

#[test]
fn several_plugins_are_asked_together_and_the_strictest_answer_wins_in_whatever_order_they_answer() {
    let t0 = Instant::now();
    let (mut engine, dir) = engine_of("strictest", &[("alpha", true), ("beta", true), ("gamma", true), ("mute", false)], t0);
    assert_eq!(engine.checkers(), 3);
    let orders: [[&str; 3]; 4] = [["alpha", "beta", "gamma"], ["gamma", "beta", "alpha"], ["beta", "gamma", "alpha"], ["beta", "alpha", "gamma"]];
    for (at, order) in orders.iter().enumerate() {
        let token = 10 + at as u64;
        let asked = engine.check_turn(token, &params(at as u32 + 1), t0);
        let sent = requests(&asked);
        let who: Vec<&str> = sent.iter().map(|(id, _)| id.as_str()).collect();
        assert_eq!(who, ["alpha", "beta", "gamma"], "all of them at once, and not the plugin that does not check");
        let answer_of = |id: &str| match id {
            "alpha" => json!({ "verdict": "pass" }),
            "beta" => json!({ "verdict": "ask", "reason": "look at it" }),
            _ => hold("red"),
        };
        for (step, id) in order.iter().enumerate() {
            let request = &sent.iter().find(|(who, _)| who == id).unwrap().1;
            let done = says(&mut engine, id, request, answer_of(id), t0 + ms(10 + step as u64));
            if step < 2 {
                assert!(checked(&done).is_empty(), "{order:?}: the turn waits until the last has spoken: {done:?}");
            } else {
                let got = checked(&done);
                assert_eq!(got.len(), 1, "{order:?}: {done:?}");
                assert_eq!((got[0].0, got[0].1.verdict), (token, Verdict::Hold), "{order:?}: a hold beats an ask beats a pass");
                assert_eq!((got[0].1.plugin.as_str(), got[0].1.reason.as_str()), ("Plugin gamma", "red"), "{order:?}");
            }
        }
    }
    // Without the hold, the ask is what is left; with passes only, a pass.
    let sent = requests(&engine.check_turn(30, &params(9), t0));
    for (id, request) in &sent {
        let answer = if id == "beta" { json!({ "verdict": "ask", "reason": "look at it" }) } else { json!({ "verdict": "pass" }) };
        let done = says(&mut engine, id, request, answer, t0 + ms(20));
        if id == "gamma" {
            let got = checked(&done);
            assert_eq!((got[0].1.verdict, got[0].1.plugin.as_str()), (Verdict::Ask, "Plugin beta"));
        }
    }
    let sent = requests(&engine.check_turn(31, &params(10), t0));
    let mut last = Vec::new();
    for (id, request) in &sent {
        last = says(&mut engine, id, request, json!({ "verdict": "pass" }), t0 + ms(20));
    }
    assert_eq!(checked(&last), vec![(31, Outcome::pass())]);
    tidy(dir);
}

#[test]
fn a_plugin_that_is_silent_costs_the_others_nothing_and_the_turn_ends_at_two_seconds_with_what_the_rest_said() {
    let t0 = Instant::now();
    let (mut engine, dir) = engine_of("silent", &[("alpha", true), ("beta", true)], t0);
    let sent = requests(&engine.check_turn(7, &params(3), t0));
    let alpha = &sent.iter().find(|(id, _)| id == "alpha").unwrap().1;
    assert!(checked(&says(&mut engine, "alpha", alpha, json!({ "verdict": "ask", "reason": "look" }), t0 + ms(100))).is_empty(), "beta is still out");
    assert!(checked(&engine.tick(t0 + ms(1_500))).is_empty());
    let ended = checked(&engine.tick(t0 + ASK_WAIT));
    assert_eq!(ended.len(), 1);
    assert_eq!((ended[0].1.verdict, ended[0].1.plugin.as_str()), (Verdict::Ask, "Plugin alpha"), "beta counts as a pass");
    tidy(dir);
}

// ---- no plugin to ask: every way is a pass at once ---------------------------------------------------------

#[test]
fn nobody_to_ask_is_a_pass_at_once_whether_no_plugin_is_there_none_says_the_key_one_is_off_unapproved_failed_or_in_safe_mode() {
    let t0 = Instant::now();
    let passes_at_once = |engine: &mut Engine, what: &str| {
        assert_eq!(engine.checkers(), 0, "{what}");
        let effects = engine.check_turn(1, &params(3), t0);
        assert_eq!(checked(&effects), vec![(1, Outcome::pass())], "{what}");
        assert!(requests(&effects).is_empty(), "{what}: nothing is sent");
        assert_eq!(engine.next_due(t0), None, "{what}: nothing is waited for");
    };
    let mut none = Engine::new(Budgets::default(), std::env::temp_dir(), None, false);
    passes_at_once(&mut none, "no plugin");

    let (mut quiet, dir) = engine_of("nokey", &[("quiet", false)], t0);
    passes_at_once(&mut quiet, "a plugin that does not say the key");
    tidy(dir);

    // Off: the person turned it off.
    let (mut off, dir) = engine_of("off", &[("checker", true)], t0);
    let text = manifest_text("checker", "checks_turns = true\n");
    let found = |sha: &str| vec![DiscoveredPlugin { id: "checker".into(), dir: dir.clone(), manifest_sha256: Some(sha.into()), run_sha256: None, manifest: Ok(parse_manifest(&text, "checker").unwrap()) }];
    let mut approvals = ApprovalStore::default();
    approvals.approve("checker", "sha1", "cli", 1);
    off.sync(found("sha1"), &HashSet::new(), &approvals, &BTreeMap::new(), t0 + ms(1));
    passes_at_once(&mut off, "a plugin that is off");
    tidy(dir);

    // A plugin that added the key to a manifest the person had turned on: the approval is of the manifest's bytes, so it waits to be turned on again.
    let (mut changed, dir) = engine_of("unapproved", &[("checker", true)], t0);
    let text = manifest_text("checker", "checks_turns = true\n");
    let found = vec![DiscoveredPlugin { id: "checker".into(), dir: dir.clone(), manifest_sha256: Some("sha2".into()), run_sha256: None, manifest: Ok(parse_manifest(&text, "checker").unwrap()) }];
    let mut approvals = ApprovalStore::default();
    approvals.approve("checker", "sha1", "cli", 1);
    changed.sync(found, &HashSet::from(["checker".to_string()]), &approvals, &BTreeMap::new(), t0 + ms(1));
    assert_eq!(changed.slots["checker"].status, PluginStatus::NeedsApproval);
    passes_at_once(&mut changed, "a plugin whose manifest changed after it was turned on");
    tidy(dir);

    // The program is gone: its start failed for good.
    let (mut gone, dir) = engine_of("gone", &[("checker", true)], t0);
    let run = run_of(&gone, "checker");
    gone.fail_plugin("checker", run, "No such file or directory", true, t0 + ms(1));
    passes_at_once(&mut gone, "a plugin whose program is gone");
    tidy(dir);

    // Safe mode starts no plugin.
    let dir = std::env::temp_dir().join(format!("cursio-plugin-turn-safe-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut safe = Engine::new(Budgets::default(), dir.clone(), None, true);
    let text = manifest_text("checker", "checks_turns = true\n");
    let found = vec![DiscoveredPlugin { id: "checker".into(), dir: dir.clone(), manifest_sha256: Some("sha1".into()), run_sha256: None, manifest: Ok(parse_manifest(&text, "checker").unwrap()) }];
    let mut approvals = ApprovalStore::default();
    approvals.approve("checker", "sha1", "cli", 1);
    safe.sync(found, &HashSet::from(["checker".to_string()]), &approvals, &BTreeMap::new(), t0);
    passes_at_once(&mut safe, "safe mode");
    tidy(dir);
}

#[test]
fn a_plugin_that_dies_or_is_turned_off_while_it_is_asked_is_a_pass_at_the_next_look_and_not_after_two_seconds() {
    let t0 = Instant::now();
    let (mut engine, dir) = engine_of("dies", &[("checker", true)], t0);
    only_request(&mut engine, 7, 3, t0);
    let run = run_of(&engine, "checker");
    engine.on_process_exit("checker", run, 137, t0 + ms(30));
    assert_eq!(checked(&engine.tick(t0 + ms(31))), vec![(7, Outcome::pass())], "a crash is a pass");
    assert_eq!(engine.turn_due(), None, "and no ask is open any more (the engine's next deadline is the restart of the plugin, which is not an ask)");
    tidy(dir);

    let (mut engine, dir) = engine_of("stopped", &[("checker", true)], t0);
    only_request(&mut engine, 8, 3, t0);
    let text = manifest_text("checker", "checks_turns = true\n");
    let found = vec![DiscoveredPlugin { id: "checker".into(), dir: dir.clone(), manifest_sha256: Some("sha1".into()), run_sha256: None, manifest: Ok(parse_manifest(&text, "checker").unwrap()) }];
    let mut approvals = ApprovalStore::default();
    approvals.approve("checker", "sha1", "cli", 1);
    engine.sync(found, &HashSet::new(), &approvals, &BTreeMap::new(), t0 + ms(40));
    assert_eq!(checked(&engine.tick(t0 + ms(41))), vec![(8, Outcome::pass())], "turned off: a pass");
    tidy(dir);
}

// ---- what no answer can do ----------------------------------------------------------------------------------

#[test]
fn nothing_an_answer_carries_allows_an_agents_ask_starts_a_helper_or_turns_a_plugin_on_and_nothing_a_plugin_calls_lets_a_hold_go() {
    let t0 = Instant::now();
    let (mut engine, dir) = engine_of("power", &[("checker", true), ("other", false)], t0);
    let request = only_request(&mut engine, 7, 3, t0);
    let before: Vec<(String, PluginStatus)> = engine.slots.iter().map(|(id, slot)| (id.clone(), slot.status.clone())).collect();
    let answer = json!({
        "verdict": "hold", "reason": "red", "pane": 3,
        "allow": true, "answer": "yes", "approve": true, "release": true, "done": true,
        "enable": ["other"], "start": { "agent": "claude" }, "run": ["sh", "-c", "id"], "send": "y", "close": true,
    });
    let done = says(&mut engine, "checker", &request, answer, t0 + ms(5));
    assert_eq!(done.len(), 1, "the answer's end and nothing else: {done:?}");
    let got = checked(&done);
    assert_eq!((got[0].1.verdict, got[0].1.reason.as_str()), (Verdict::Hold, "red"), "a hold is still a hold");
    let after: Vec<(String, PluginStatus)> = engine.slots.iter().map(|(id, slot)| (id.clone(), slot.status.clone())).collect();
    assert_eq!(before, after, "no plugin was turned on, off or started by an answer");

    // Nothing that a plugin may call is a way to let a held turn go, to allow an agent's ask or to turn a plugin on. (`agents.answer` is a call that a plugin
    // has always had, and `Server::guard_plugin_answer` refuses it at a permission ask in its own tests: the check of a turn adds no call beside it.)
    for method in [
        "turn.release", "turn.done", "turn.allow", "turn.answer", "turn.hold", "turn.check", "ask.answer", "ask.allow", "permission.allow", "permission.answer",
        "agent.allow", "agent.answer", "agents.allow", "plugin.enable", "plugins.enable", "plugin.approve", "plugins.approve",
    ] {
        assert!(HostCall::from_rpc(method, &json!({ "pane": 3 })).is_err(), "{method}: a plugin has no such call");
    }
    tidy(dir);
}
