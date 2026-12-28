use super::*;
use installation::{Installation, Profile, live_status};
use crate::firstrun::{Check, Ran};

#[test]
fn expired_status_rechecks_once_and_a_duplicate_completion_cannot_resume_work() {
    let area = crate::testkit::scratch::Scratch::new("expired-status");
    let program = area.create().join("adapter");
    std::fs::write(&program, b"stand-in").unwrap();
    let check = Check { command: Some(&["status"]), files: &["leftover"], ..Check::NOTHING };
    let read = |code| live_status(&program, &check, |_, args| {
        assert_eq!(args, &["status"]);
        (Ran::Ended { code: Some(code), first_line: String::new() }, String::new())
    });
    assert_eq!(read(1), Some(false));
    let mut batch = StatusRead::Running;
    assert!(!batch.request(true));
    assert!(!batch.complete());
    assert!(batch.request(true));
    batch = StatusRead::Running;
    assert_eq!(read(0), Some(true));
    assert!(batch.complete());
    assert!(!batch.complete());
    for stale in ["", " ", "old\n", "old\0"] {
        assert!(!accepts_session(Some(stale), None));
        assert!(!accepts_session(None, Some(Some(stale))));
    }
    assert!(accepts_session(Some("project/old"), None));
    assert!(!accepts_session(Some("project/old"), Some(Some("other/old"))));
}

#[test]
fn a_late_login_requires_both_the_original_profile_and_adapter() {
    let area = crate::testkit::scratch::Scratch::new("expired-profile");
    let root = area.create();
    let folder = root.join("profile");
    std::fs::create_dir(&folder).unwrap();
    let selected = Profile::at(Some(&folder));
    let resolve = |word: &str| root.join(word);
    for name in ["login", "adapter"] {
        std::fs::write(resolve(name), b"stand-in").unwrap();
    }
    let install = Installation::capture(["login", "adapter"], resolve);
    assert!(install.verified("login", resolve).is_some());
    std::fs::rename(&folder, root.join("old")).unwrap();
    std::fs::create_dir(&folder).unwrap();
    assert!(!selected.confirmed(selected, &folder));
    std::fs::rename(resolve("adapter"), resolve("prior")).unwrap();
    std::fs::write(resolve("adapter"), b"stand-in").unwrap();
    assert!(install.verified("login", resolve).is_none());
}

#[test]
fn external_sign_in_reloads_once_without_replaying_the_pending_turn() {
    use crate::acp::{Engine, Ev, parse, parse_args};
    use serde_json::json;
    use std::time::Duration;

    let area = crate::testkit::scratch::Scratch::new("expired-turn");
    let mut options = parse_args(&["--".into(), "test-adapter".into()], true, false, 80).unwrap();
    options.chat = true;
    options.cwd = area.create().to_owned();
    options.resume = Some("original".into());
    options.prompt = Some("review before sending".into());
    let mut engine = Engine::new(options);
    let agent = |value: serde_json::Value| Ev::Agent(parse(&value.to_string()).unwrap());
    let hello = |id: u64| agent(json!({"jsonrpc":"2.0","id":id,"result":{
        "protocolVersion":1,"agentCapabilities":{"loadSession":true},
        "authMethods":[{"id":"terminal","name":"Sign in","type":"terminal","args":["login"]}]
    }}));
    let restart = || Ev::Key(crate::ttyio::Key::Chat(serde_json::to_string(&crate::chat::Input::RestartAgent).unwrap()));
    let mut send = |event| format!("{:?}", engine.on(event, Duration::ZERO));
    send(Ev::Start);
    assert!(send(hello(1)).contains("session/load"));
    let expired = send(agent(json!({"jsonrpc":"2.0","id":2,"error":{"code":-32000,"message":"Authentication required"}})));
    assert_eq!(expired.matches("QueueDropped").count(), 1);
    assert!(expired.contains("review before sending"));
    let mut after = send(restart());
    after += &send(restart());
    after += &send(Ev::LoginDone(Ok(())));
    after += &send(hello(3));
    for id in [2, 4, 4] {
        after += &send(agent(json!({"jsonrpc":"2.0","id":id,"result":{"sessionId":"original"}})));
    }
    assert_eq!(after.matches("session/load").count(), 1);
    assert!(!after.contains("session/prompt"));
    assert!(!after.contains("QueueDropped"));
    assert!(engine.is_at_rest());
    assert!(engine.queued_words().is_empty());
}

#[test]
fn nested_setup_cannot_consume_or_drop_another_recovery() {
    use crate::agents::recovery::{begin, recorded};
    let area = crate::testkit::scratch::Scratch::new("nested-setup");
    let first = area.create().join("first");
    let second = area.path().join("second");
    let outer = begin();
    std::fs::write(&first, "one").unwrap();
    recorded(&first, None, "one");
    let inner = begin();
    std::fs::write(&second, "two").unwrap();
    recorded(&second, None, "two");
    let undo = |run: &crate::agents::recovery::Run| {
        assert!(run.undo(|_| (), |_, _| unreachable!(), |_, _, _| unreachable!()).is_empty());
    };
    undo(&outer);
    drop(outer);
    assert!(!first.exists());
    assert!(second.is_file());
    undo(&inner);
    undo(&inner);
    assert!(!second.exists());
}
