//! The window's own reads of the agents' models (`model_reads.rs`; WHEN a read starts is `models_probe::schedule`, tested there with a clock that is made up). Here: the loop is started only
//! in a window of this Mac where reads are allowed, and a look starts what the timetable says on a thread of its own, once, and leaves what the timetable holds back. The agent is a program of
//! the test's own that answers the handshake and the session with two models: no real agent runs.

use super::door_tests::quiet_workspace;
use super::popover_kit::window;
use super::*;
use crate::testkit::scratch::Scratch;
use gpui_kit::TestAppContext;
use std::time::{Duration, Instant};

const SESSION: &str = r#"{"sessionId":"s1","configOptions":[{"id":"model","name":"Model","category":"model","type":"select","currentValue":"gpt-6.1-sol","options":[{"value":"gpt-6.1-sol","name":"6.1 Sol"},{"value":"gpt-6.1-mini","name":"6.1 Mini"}]}]}"#;

/// The line that starts a program that stands in for Codex, and the file where it writes each start.
fn stand_in(dir: &Path) -> (String, PathBuf) {
    let starts = dir.join("starts");
    let body = format!(
        r#"
echo started >> '{starts}'
read -r init
printf '%s\n' '{{"jsonrpc":"2.0","id":1,"result":{{"protocolVersion":1,"agentCapabilities":{{"sessionCapabilities":{{"close":{{}},"delete":{{}}}}}}}}}}'
read -r new
printf '%s\n' '{{"jsonrpc":"2.0","id":2,"result":{SESSION}}}'
read -r first
printf '%s\n' '{{"jsonrpc":"2.0","id":3,"result":{{}}}}'
read -r second
printf '%s\n' '{{"jsonrpc":"2.0","id":4,"result":{{}}}}'
read -r rest
"#,
        starts = starts.display()
    );
    (crate::catalogue::shown_line(&crate::testkit::agent_program::staged(dir, "codex.sh", &body)), starts)
}

fn started(starts: &Path) -> usize {
    std::fs::read_to_string(starts).map_or(0, |text| text.lines().count())
}

fn codex_key() -> &'static str {
    crate::vendors::by_name("Codex").expect("Codex is a card").spec().key
}

#[gpui_kit::test]
fn the_loop_starts_only_in_a_window_of_this_mac_where_reads_are_allowed(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let start = |cx: &mut TestAppContext, machine: Option<&str>| {
        handle
            .update(cx, |_, _, cx| {
                workspace.update(cx, |ws, cx| {
                    ws.model_reads = Default::default();
                    ws.machine = machine.map(str::to_string);
                    ws.start_reading_models(cx);
                    ws.model_reads.is_looking()
                })
            })
            .expect("the window is open")
    };
    assert!(!start(cx, None), "a test and a scripted run read nothing unless they say so");
    let _allowed = crate::testkit::models_probe::allow_in_test();
    assert!(!start(cx, Some("elsewhere")), "the agents of another computer are not this window's to read");
    assert!(start(cx, None), "a window of this Mac that may read starts the loop");
}

#[gpui_kit::test]
fn a_look_starts_the_read_the_timetable_names_once_and_waits_for_the_head_start(cx: &mut TestAppContext) {
    let scratch = Scratch::new("model-reads-turn");
    let dir = scratch.create();
    let (line, starts) = stand_in(dir);
    let data = dir.join("data");
    std::fs::create_dir_all(&data).unwrap();
    let _disk = crate::testkit::small_jobs::keep_in(&data);
    crate::testkit::small_jobs::forget(codex_key());
    let _allowed = crate::testkit::models_probe::allow_in_test();
    let (_guard, handle, workspace) = window(cx, quiet_workspace);
    let ready = vec![(codex_key(), "Codex".to_string(), line)];
    let look = |cx: &mut TestAppContext, since_paint: Duration| {
        let began = Instant::now() - since_paint;
        handle.update(cx, |_, _, cx| workspace.update(cx, |ws, cx| ws.read_models_with(&ready, began, cx))).expect("the window is open")
    };

    // Soon after the first paint is not at once: the first moments of the window have enough to do.
    let wait = look(cx, Duration::from_secs(1));
    cx.run_until_parked();
    assert_eq!(started(&starts), 0, "nothing is started before the head start");
    assert!(wait > Duration::from_secs(2) && wait <= crate::models_probe::schedule::HEAD_START, "the window looks again when the head start is over: {wait:?}");

    // Then the agent that was never asked is read, on a thread of its own, and the models are kept.
    let wait = look(cx, Duration::from_secs(10));
    assert!(crate::testkit::models_probe::reading(codex_key()), "marked as being read at once");
    assert_eq!(wait, crate::models_probe::schedule::RECHECK, "and the window looks again soon: one read at a time");
    cx.run_until_parked();
    assert_eq!(started(&starts), 1, "the agent was started once");
    assert_eq!(crate::small_jobs::listed(codex_key()), vec![("gpt-6.1-sol".to_string(), "6.1 Sol".to_string()), ("gpt-6.1-mini".to_string(), "6.1 Mini".to_string())]);

    // A list that is known is nothing to ask: the next look finds nothing to do.
    let wait = look(cx, Duration::from_secs(20));
    cx.run_until_parked();
    assert_eq!(started(&starts), 1, "never twice");
    assert_eq!(wait, crate::models_probe::schedule::IDLE_RECHECK);
}
