//! A chat of Cursor runs the hooks of `~/.claude/settings.json` as well as its own, and hands the command `cursio hook claude` its own report (every one says
//! `cursor_version`; seen in Cursor's own log of its hooks). The rail named that after the command: a second row for the one chat, called Claude Code, in the folder
//! of the settings file. Here the report is told as Cursor Agent, under the key of Cursor's own hook, in the folder of the chat; a Claude Code that is one is as it was.

use super::*;
use serde_json::json;

/// What Cursor puts in every report, with the folders its window has open (none in a window with no folder).
fn cursor_report(roots: Value) -> Value {
    json!({
        "conversation_id": "9618f18e", "session_id": "9618f18e", "generation_id": "g-1", "hook_event_name": "stop", "status": "completed",
        "cursor_version": "3.31.11", "workspace_roots": roots, "user_email": null, "transcript_path": null,
    })
}

#[test]
fn the_command_of_claude_code_is_told_as_cursor_when_cursor_ran_it_and_as_itself_otherwise() {
    let cursor = cursor_report(json!(["/w/app"]));
    let claude_code = json!({"hook_event_name": "Stop", "session_id": "0b1c-22", "cwd": "/w/app"});
    assert_eq!(told_by("claude", Some(&cursor)), "cursor");
    assert_eq!(told_by("claude", Some(&claude_code)), "claude");
    assert_eq!(told_by("claude", None), "claude");
    // Cursor's own hook and every other agent stay what they are, with a report of Cursor's shape or not.
    for agent in ["cursor", "codex", "gemini", "grok", "warp"] {
        assert_eq!(told_by(agent, Some(&cursor)), agent);
    }
}

#[test]
fn the_folder_of_a_chat_of_cursor_is_the_first_folder_its_window_has_open_and_none_when_it_has_none() {
    assert_eq!(outside_cwd("cursor", &cursor_report(json!(["/w/app", "/w/lib"]))).as_deref(), Some("/w/app"));
    assert_eq!(outside_cwd("cursor", &cursor_report(json!([]))), None, "the folder a hook runs in says nothing of the chat");
    assert_eq!(outside_cwd("cursor", &cursor_report(json!([""]))), None);
    // What a report says of its own folder wins; the other agents keep the folder the hook runs in.
    assert_eq!(outside_cwd("cursor", &json!({"cwd": "/work/app", "workspace_roots": ["/w/app"]})).as_deref(), Some("/work/app"));
    let here = std::env::current_dir().ok().map(|dir| dir.to_string_lossy().into_owned());
    assert_eq!(outside_cwd("claude", &json!({"hook_event_name": "Stop"})), here);
}

/// A server that only listens: it keeps what it is told and says it is done with it.
pub(super) fn listening(name: &str) -> Option<(PathBuf, std::sync::mpsc::Receiver<Request>)> {
    use std::io::Write as _;
    let dir = crate::testkit::scratch::socket_folder(&format!("hook-{name}"), "cursio.sock");
    let path = dir.join("cursio.sock");
    let listener = match crate::os_socket::Listener::bind(&path) {
        Ok(listener) => listener,
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => {
            println!("SKIPPED: this place does not let a program listen on a socket ({error})");
            return None;
        }
        Err(error) => panic!("{error}"),
    };
    let (told, heard) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut writer = stream.try_clone().unwrap();
            let mut reader = std::io::BufReader::new(stream);
            let _ = crate::wire::read_raw(&mut reader);
            if let Ok(crate::wire::Incoming::Request(request)) = crate::wire::read_raw(&mut reader).and_then(|raw| raw.into_incoming()) {
                let _ = told.send(request);
                let _ = writer.write_all(&crate::wire::control(&crate::wire::Reply::Ok));
                let _ = crate::wire::read_raw(&mut reader);
            }
        }
    });
    Some((path, heard))
}

/// What the server hears of the outside agent that `agent`'s command makes of `report`. A call that ran out of its own short time (a machine that gave the server's
/// thread none) is made again: the word of such a call was written before it waited, so the server hears it as well, and every call's word is read, the last one kept.
pub(super) fn heard_of(agent: &str, report: &Value, path: &std::path::Path, heard: &std::sync::mpsc::Receiver<Request>) -> Request {
    let verdict = || match agent {
        "cursor" => with_session(cursor(report), report),
        _ => with_session(claude(report), report),
    };
    let mut calls = 0;
    loop {
        calls += 1;
        match tell_outside(agent, path, report, verdict()) {
            Ok(()) => break,
            Err(error) if calls < 40 && matches!(error.kind(), std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock) => {}
            Err(error) => panic!("the hook failed with something that is not its own deadline: {error}"),
        }
    }
    let mut last = None;
    for _ in 0..calls {
        last = Some(heard.recv_timeout(crate::testkit::slack_for(std::time::Duration::from_secs(5))).expect("each call put its word to the server"));
    }
    last.expect("at least one call was made")
}

#[test]
fn a_chat_of_cursor_that_the_claude_command_tells_is_the_row_of_cursor_agent_and_not_a_second_one_in_the_folder_of_the_settings() {
    let Some((path, heard)) = listening("cursor-by-claude") else { return };
    let report = cursor_report(json!(["/w/app"]));
    let Request::Outside { agent, key, session, cwd, .. } = heard_of("claude", &report, &path, &heard) else { panic!("not the word") };
    assert_eq!((agent.as_str(), key.as_str()), ("Cursor Agent", "cursor:9618f18e"));
    assert_eq!((session.as_deref(), cwd.as_deref()), (Some("9618f18e"), Some("/w/app")));
    // Cursor's own hook says the same row, so the two commands of one chat are ONE row on the rail.
    let Request::Outside { agent: own_agent, key: own_key, .. } = heard_of("cursor", &report, &path, &heard) else { panic!("not the word") };
    assert_eq!((own_agent, own_key), (agent, key));
    // A chat in a window with no folder has none to show, and not the folder of Claude's settings.
    let empty = cursor_report(json!([]));
    let Request::Outside { cwd, .. } = heard_of("claude", &empty, &path, &heard) else { panic!("not the word") };
    assert_eq!(cwd, None);
    // A Claude Code that is one is told as it was.
    let claude_code = json!({"hook_event_name": "Stop", "session_id": "0b1c-22", "cwd": "/work/app"});
    let Request::Outside { agent, key, cwd, .. } = heard_of("claude", &claude_code, &path, &heard) else { panic!("not the word") };
    assert_eq!((agent.as_str(), key.as_str(), cwd.as_deref()), ("Claude Code", "claude:0b1c-22", Some("/work/app")));
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}
