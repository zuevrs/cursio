//! What an agent's hook tells the pane it runs in (`cursio hook claude`: the command that the line in the settings of Claude Code runs for every event, with the
//! report of the event on its standard input), against a server that Windows runs. The pane is one of a private home whose program is a command file of the test's own
//! with a program of its own under the shell (`Fixture::agent`), as an agent is: a pane whose shell is in front again is told to have no agent, and the state that a hook
//! gave it is taken off, so a stand-in that is only the shell's own batch file would have no state to keep. The command line is run as the other test files of the verbs
//! run it, with `CURSIO_PANE` and `CURSIO_SOCK` in its environment as the server gives them to a pane, and the state is read back through the command line too:
//! `ps --json`, and `wait --for STATE`, which is what a script reads it with.

use super::family_tests::Fixture;
use super::verbs_tests::{Cli, Said, status};
use super::*;
use serde_json::{Value, json};
use std::path::Path;

/// The mark that a Windows program puts in front of a file of UTF-8, and that is no part of what is in it.
const MARK: [u8; 3] = [0xEF, 0xBB, 0xBF];

/// `cursio hook claude` as the line in the settings runs it in the pane `pane`: the report is what it is given on its standard input.
fn hook(fixture: &Fixture, pane: u32, report: &[u8]) -> Said {
    let (number, key_file) = (pane.to_string(), fixture.key_file.to_string_lossy().into_owned());
    Cli::start(fixture.home(), &["hook", "claude"], Some(report), &[("CURSIO_PANE", number.as_str()), ("CURSIO_SOCK", key_file.as_str())]).finish(Duration::from_secs(60))
}

/// The row of `cursio ps --json` that is the pane's.
fn row(fixture: &Fixture, pane: u32) -> Value {
    let said = fixture.cursio(&["ps", "--json"]);
    let listed: Value = serde_json::from_str(&said.out).unwrap_or_else(|error| panic!("ps --json is JSON ({error}): {said:?}"));
    listed.as_array().expect("a list").iter().find(|row| row["pane"].as_u64() == Some(u64::from(pane))).cloned().unwrap_or_else(|| panic!("pane {pane} is listed: {listed}"))
}

/// Waits until the row of the pane says `state`, with `words` in its field `field`, and says what it did say when that does not come.
fn becomes(fixture: &Fixture, pane: u32, (state, field, words): (&str, &str, &str), what: &str) -> Value {
    let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
    loop {
        let now = row(fixture, pane);
        if now["state"].as_str() == Some(state) && now[field].as_str() == Some(words) {
            return now;
        }
        assert!(Instant::now() < until, "{what}: waited for {state} with {words:?} in {field}, and the pane says {now}");
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The four things that an agent says it is, as Claude Code tells each one: the report, the state that comes of it, and the field of the row where its words are read.
fn states(label: &str) -> [(Value, &'static str, &'static str, String); 4] {
    [
        (json!({"hook_event_name": "UserPromptSubmit", "session_id": "s1", "prompt": format!("{label}: fix the build")}), "working", "task", format!("{label}: fix the build")),
        (
            json!({"hook_event_name": "Notification", "session_id": "s1", "notification_type": "permission_prompt", "message": format!("{label}: needs your permission")}),
            "waiting",
            "message",
            format!("{label}: needs your permission"),
        ),
        (json!({"hook_event_name": "Stop", "session_id": "s1", "last_assistant_message": format!("{label}: all done")}), "done", "message", format!("{label}: all done")),
        (
            json!({"hook_event_name": "StopFailure", "session_id": "s1", "error": "rate_limit", "last_assistant_message": format!("{label}: rate limit reached")}),
            "error",
            "message",
            format!("{label}: rate limit reached"),
        ),
    ]
}

#[test]
fn the_four_states_that_a_hook_reports_are_the_state_of_the_pane_as_plain_text_and_with_the_mark_of_a_utf_8_file() {
    let fixture = Fixture::new("hooks-states");
    let pane = fixture.agent("agent");
    let number = pane.to_string();
    assert_eq!(row(&fixture, pane)["state"], Value::Null, "an agent that has said nothing has no state");

    for (label, with_mark) in [("plain", false), ("mark", true)] {
        for (at, (report, state, field, words)) in states(label).into_iter().enumerate() {
            let mut bytes = if with_mark { MARK.to_vec() } else { Vec::new() };
            bytes.extend(serde_json::to_vec(&report).unwrap());
            let said = hook(&fixture, pane, &bytes);
            assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "", ""), "{label} {state}: {said:?}");
            let now = becomes(&fixture, pane, (state, field, words.as_str()), &format!("{label} {state}"));
            // The same is read by what a script asks: the wait for the state ends at once, with the state.
            let waited = fixture.cursio(&["wait", &number, "--for", state, "--timeout", "20"]);
            assert_eq!(waited.code, 0, "{label} {state}: {waited:?}");
            assert_eq!(waited.err, "", "{label} {state}: {waited:?}");
            assert!(waited.out.contains(state), "{label} {state}: {waited:?}");
            // And the table says it in the column of the state.
            let table = fixture.cursio(&["ps"]);
            let columns: Vec<&str> = table.out.lines().nth(1).unwrap_or_default().split_whitespace().collect();
            assert!(columns.contains(&state), "{label} {state}: {table:?} {now}");

            if label == "plain" && at == 0 {
                // The pane writes nothing while the agent works: the state is what the hook said and not how quiet the screen is.
                std::thread::sleep(Duration::from_secs(7));
                assert_eq!(row(&fixture, pane)["state"].as_str(), Some("working"), "the quiet of the screen is no word of the agent's");
            }
        }
    }
    // The last of the eight is the one that stands, and the pane has gone on under it all the time.
    assert_eq!(row(&fixture, pane)["program"].as_str(), Some("ping"));
}

/// Bytes of a control frame whose payload is `payload`: the kind of frame, the length in four bytes, and the payload.
fn frame(payload: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0u8];
    bytes.extend(u32::try_from(payload.len()).unwrap().to_le_bytes());
    bytes.extend(payload);
    bytes
}

/// Says `bytes` to the server on a connection of its own, and what comes back until the server ends the connection or says no more for a while.
fn said_on_a_connection(key_file: &Path, bytes: &[u8]) -> Vec<u8> {
    let mut stream = UnixStream::connect(key_file).expect("the server to be reached");
    // "No more for a while" is a time that a loaded machine stretches (the server is one more process that waits its turn), as every other bound of a test does.
    stream.set_read_timeout(Some(crate::testkit::slack_for(Duration::from_secs(3)))).unwrap();
    let _ = stream.write_all(bytes);
    let mut heard = Vec::new();
    let _ = std::io::Read::read_to_end(&mut stream, &mut heard);
    heard
}

#[test]
fn a_report_that_is_cut_off_or_is_no_json_is_answered_quietly_and_the_server_stays_up() {
    let fixture = Fixture::new("hooks-cut");
    let pane = fixture.agent("agent");
    let said = hook(&fixture, pane, &serde_json::to_vec(&json!({"hook_event_name": "UserPromptSubmit", "prompt": "the work that stands"})).unwrap());
    assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "", ""), "{said:?}");
    let kept = becomes(&fixture, pane, ("working", "task", "the work that stands"), "the report that is told whole");

    // What the command line is given: each is nothing to tell, said in no word, and the command ends well, as the agent that runs it is not to be held up by it.
    let whole = serde_json::to_vec(&json!({"hook_event_name": "Stop", "last_assistant_message": "Привет, это не будет сказано"})).unwrap();
    let cut_in_a_letter = whole.iter().position(|&byte| byte == 0xD0).expect("a letter of two bytes") + 1;
    let cases: [(&str, Vec<u8>); 11] = [
        ("cut in the middle", whole[..whole.len() / 2].to_vec()),
        ("cut in the middle, with the mark", [MARK.as_slice(), &whole[..whole.len() / 2]].concat()),
        ("cut in the middle of a letter", whole[..cut_in_a_letter].to_vec()),
        ("cut before its last brace", whole[..whole.len() - 1].to_vec()),
        ("not JSON", b"this is not a report\r\n".to_vec()),
        ("nothing", Vec::new()),
        ("the mark alone", MARK.to_vec()),
        ("not text", vec![0xFF, 0xFE, 0x00, 0x01, 0x80, 0x81, 0xC3]),
        ("a list", b"[1, 2, 3]".to_vec()),
        ("an object with no event", br#"{"no": "event"}"#.to_vec()),
        ("an event that no agent says", br#"{"hook_event_name": "NoSuchEvent", "message": "nothing"}"#.to_vec()),
    ];
    for (what, bytes) in cases {
        let said = hook(&fixture, pane, &bytes);
        assert_eq!((said.code, said.out.as_str(), said.err.as_str()), (0, "", ""), "{what}: {said:?}");
        assert_eq!(row(&fixture, pane), kept, "{what}: the pane is as it was");
    }

    // What the server is given on a connection, with no command line in front of it: a request that stops in the middle, a frame that is not a request, a frame that
    // says it is longer than it is, a request in a word that it does not know, and what is no frame at all. It says nothing of any of them, and goes on.
    let told = crate::hooks::Told { state: Some(crate::wire::AgentState::Done), message: Some("never told".to_string()), ..Default::default() };
    let request = wire::control(&crate::hooks::status_request(pane, told));
    let hello = wire::control(&Request::Hello { version: wire::VERSION, outside: false, native: false, tabs: false });
    let unknown_state = String::from_utf8(request[5..].to_vec()).unwrap().replace("\"done\"", "\"asleep\"");
    let mut long_claim = vec![0u8];
    long_claim.extend((300u32 << 20).to_le_bytes());
    long_claim.extend(b"far less than it says");
    let raw: [(&str, Vec<u8>); 7] = [
        ("a request that stops in the middle", [hello.as_slice(), &request[..request.len() - 9]].concat()),
        ("a frame that is no request", [hello.as_slice(), &frame(b"this is not a request")].concat()),
        ("a frame with a payload that is a cut JSON", [hello.as_slice(), &frame(&request[5..request.len() - 9])].concat()),
        ("a request with a state that nobody knows", [hello.as_slice(), &frame(unknown_state.as_bytes())].concat()),
        ("a frame that says it is longer than it is", long_claim),
        ("a frame longer than a frame may be", vec![0u8, 0xFF, 0xFF, 0xFF, 0x7F, b'x']),
        ("what is no frame", b"GET / HTTP/1.1\r\nHost: localhost\r\n\r\n".to_vec()),
    ];
    for (what, bytes) in raw {
        let heard = said_on_a_connection(&fixture.key_file, &bytes);
        assert!(status(&fixture.key_file).is_some(), "{what}: the server answers after it ({} bytes heard)", heard.len());
        assert_eq!(row(&fixture, pane), kept, "{what}: the pane is as it was");
    }
    let log = std::fs::read_to_string(fixture.home().join("first.log")).unwrap_or_default();
    assert!(!log.contains("panicked"), "the server did not panic: {log}");
}
