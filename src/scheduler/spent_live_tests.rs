//! What the agent of a finished run used is read from the file of the session that the pane of its seat said it was in, and the pane may be gone by the time the run is seen to be over. The host is the real one,
//! over a stand-in server of the test's own that lists the pane; the home of the agents is a folder that the test made, with one Claude Code file in it. No real agent, no real server and no file of the person's.

use super::server_life_tests::{FIRST, running, server_of};
use super::*;
use crate::runs::Spent;
use crate::sessions::{Homes, homes_for_test};
use serde_json::json;

const SESSION: &str = "5f2c0a10-1111-4222-8333-444455556666";
const SEAT: &str = "tests-3/run";

/// A home of Claude Code with one session in it, one that was asked something and answered once with `120` tokens given and `30` written (no cost: Claude Code records none), in a folder that is not
/// the pane's: the file is found by the session's id.
fn homes(name: &str) -> Homes {
    let dir = crate::testkit::scratch::fresh(name);
    let home = dir.join("claude");
    let folder = home.join("projects").join("elsewhere");
    std::fs::create_dir_all(&folder).unwrap();
    let work = crate::testkit::whole("/work/app");
    let lines = [
        json!({ "type": "user", "cwd": work, "message": { "role": "user", "content": "look at the diff" } }),
        json!({
            "type": "assistant", "cwd": work,
            "message": {
                "id": "msg_1", "role": "assistant", "model": "claude-sonnet-4-5",
                "usage": { "input_tokens": 120, "output_tokens": 30, "cache_creation_input_tokens": 0, "cache_read_input_tokens": 0 },
                "content": [{ "type": "text", "text": "looked" }]
            }
        }),
    ];
    let text: Vec<String> = lines.iter().map(|line| line.to_string()).collect();
    std::fs::write(folder.join(format!("{SESSION}.jsonl")), text.join("\n") + "\n").unwrap();
    Homes::of(&dir, Some(home), Some(dir.join("codex")), Some(dir.join("omp")), Some(dir.join("pi")))
}

/// The pane of the seat, as its server lists it: an agent that said the session it is in, in a folder.
fn pane(session: Option<&str>) -> PaneInfo {
    let status = json!({ "state": "done", "serial": 1, "session": session });
    PaneInfo { cwd: Some(crate::testkit::whole("/work/app")), status: Some(serde_json::from_value(status).unwrap()), ..running(FIRST, SEAT, "claude") }
}

/// A host whose server is the one of this computer, with a line to a stand-in that lists `panes`.
fn host(panes: Vec<PaneInfo>) -> Live {
    let mut live = Live::new(Config::default(), PathBuf::from("/nonexistent/cursio.sock"));
    live.lines.open.insert(String::new(), server_of(11, panes).0);
    live
}

fn job() -> Job {
    Job { run: 3, name: SEAT.into(), cwd: None, command: "claude".into(), prompt: None, machine: None }
}

#[test]
fn what_the_agent_used_is_read_from_its_session_file_after_its_pane_is_gone_and_is_told_once() {
    let _homes = homes_for_test(homes("spent-live"));
    let mut live = host(vec![pane(Some(SESSION))]);
    let seats = live.start(&job()).expect("the stand-in starts it");
    live.refresh(&[None]);
    assert_eq!(live.look(3, &seats, 600), [Look::Done]);
    // The agent ends and its pane is closed: the server lists nothing, and what the pane said of its session was noted at the look before.
    live.lines.open.insert(String::new(), server_of(11, Vec::new()).0);
    live.refresh(&[None]);
    assert_eq!(live.look(3, &seats, 600), [Look::Done]);
    assert_eq!(live.spent("claude", &seats), Some(Spent { tokens: Some(150), cost_nanos: None }));
    assert_eq!(live.spent("claude", &seats), None, "it is asked once, as the run ends, and the note is let go of");
}

#[test]
fn no_number_is_made_where_the_pane_said_no_session_or_the_seat_is_on_another_computer_or_the_agent_keeps_no_file() {
    let _homes = homes_for_test(homes("spent-live-none"));
    let mut quiet = host(vec![pane(None)]);
    let seats = quiet.start(&job()).expect("the stand-in starts it");
    quiet.refresh(&[None]);
    assert_eq!(quiet.spent("claude", &seats), None, "the agent said no session");

    let mut live = host(vec![pane(Some(SESSION))]);
    let seats = live.start(&job()).expect("the stand-in starts it");
    live.refresh(&[None]);
    let far: Vec<Seat> = seats.iter().map(|seat| Seat { machine: Some("box".into()), ..seat.clone() }).collect();
    assert_eq!(live.spent("claude", &far), None, "the files of another Computer are there and not here");
    assert_eq!(live.spent("no such agent", &seats), None);
    assert_eq!(live.spent("claude", &seats), Some(Spent { tokens: Some(150), cost_nanos: None }), "and the seat on this Computer is told after all that");
}
