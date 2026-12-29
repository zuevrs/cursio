//! The log that `CURSIO_MCP_LOG` asks for is the person's alone (t3 of the outbound audit).

use super::*;
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use std::os::unix::fs::PermissionsExt as _;

#[cfg(unix)]
#[test]
fn a_log_that_is_made_for_the_mcp_server_is_readable_by_its_person_alone() {
    let root = Scratch::new("ob-mcp-log");
    root.create();
    let path = root.join("mcp.log");
    let log = Log::open(&path).expect("a log in a folder that is there");
    log.line(">", "{\"method\":\"tools/call\"}");
    let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o600, "the lines of the log are what the panes show: a token, a path, a name");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "> {\"method\":\"tools/call\"}\n", "and the line is in it");
}

#[cfg(unix)]
#[test]
fn a_log_that_was_there_keeps_its_mode_and_its_lines_and_one_that_cannot_be_made_is_no_log() {
    let root = Scratch::new("ob-mcp-log-old");
    root.create();
    let old = root.join("old.log");
    std::fs::write(&old, "first\n").unwrap();
    std::fs::set_permissions(&old, std::fs::Permissions::from_mode(0o640)).unwrap();
    let log = Log::open(&old).expect("a log that is there");
    log.line("<", "second");
    assert_eq!(std::fs::read_to_string(&old).unwrap(), "first\n< second\n", "lines are added, nothing is cut");
    assert_eq!(std::fs::metadata(&old).unwrap().permissions().mode() & 0o777, 0o640, "the person's own choice of mode stays");
    assert!(Log::open(&root.join("no-such-folder").join("x.log")).is_none(), "a place that cannot be written is no log and no failure");
}

#[test]
fn a_log_of_the_mcp_server_holds_no_key_that_a_pane_showed() {
    let root = Scratch::new("ob-mcp-log-keys");
    root.create();
    let path = root.join("mcp.log");
    let log = Log::open(&path).expect("a log");
    // None of these is a real key: each is the shape of one.
    log.line("<", r#"{"result":{"content":[{"type":"text","text":"export OPENAI_API_KEY=sk-proj-1234567890abcdefghijklmnopqrstuvwx"}]}}"#);
    log.line(">", r#"{"params":{"arguments":{"text":"curl -H 'Authorization: Bearer abcdef0123456789xyz' https://api.example.com"}}}"#);
    let kept = std::fs::read_to_string(&path).unwrap();
    assert!(!kept.contains("sk-proj-1234567890") && !kept.contains("abcdef0123456789xyz"), "a key is in the log: {kept}");
    assert!(kept.contains("<removed>"), "and says where it was taken out");
    assert!(kept.contains("tools/call") || kept.contains("\"result\""), "the rest of the line is in it");
}
