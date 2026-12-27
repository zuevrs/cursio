//! Run just the ignored responder in a second copy of the test binary.
//! Its stdin is the engine's actual JSON-RPC output, one request per line.

use super::*;
use crate::acp::tests::{Talk, chatty, prompts_sent};
use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

#[test]
#[ignore = "pipe peer only"]
fn retry_pipe_peer() {
    if !std::env::args().any(|arg| arg == "retry::pipe::retry_pipe_peer") {
        return;
    }
    let mut refused = false;
    for line in std::io::stdin().lock().lines() {
        let request: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let id = &request["id"];
        let params = &request["params"];
        let result = match request["method"].as_str().unwrap() {
            "initialize" => json!({"protocolVersion":1,"agentCapabilities":{"loadSession":true},"authMethods":[]}),
            "session/new" => json!({"sessionId":"pipe-session"}),
            "session/load" => {
                assert_eq!(params["sessionId"], "pipe-session");
                json!({})
            }
            "session/prompt" => {
                assert_eq!(params["sessionId"], "pipe-session");
                match params["prompt"][0]["text"].as_str().unwrap() {
                    "permission-eof" | "question-eof" => {
                        use crate::acp::tests::{ALLOW_OR_NOT, cursor_asks, permission_request, two_questions};
                        let mut card = if params["prompt"][0]["text"] == "permission-eof" {
                            permission_request(431, "inspect", &ALLOW_OR_NOT)
                        } else {
                            cursor_asks(431, two_questions())
                        };
                        card["params"]["sessionId"] = params["sessionId"].clone();
                        println!("{card}");
                        print!(r#"{{"jsonrpc":"2.0","id":{id},"result":{{"stopReason":"end"#);
                        std::io::stdout().flush().unwrap();
                        return;
                    }
                    "torn" | "occupied" => {
                        if params["prompt"][0]["text"] == "torn" {
                            println!(r#"{{"jsonrpc":"2.0","method":"session/update","params":{{"#);
                        }
                        println!("{}", json!({"jsonrpc":"2.0","id":id,"error":{
                            "code":-32003,"message":"Session busy","data":{"reason":"session_busy"}
                        }}));
                        continue;
                    }
                    "wrapped" => {
                        println!("{}", json!({"jsonrpc":"2.0","id":id,"error":{
                            "code":-32003,"message":"Session busy",
                            "data":{"reason":"session_busy","additionalDetails":"Connection reset\r\n  after write"}
                        }}));
                        continue;
                    }
                    "uncertain" => return,
                    "accepted" => {
                        println!("{}", json!({"jsonrpc":"2.0","id":id,"result":{"stopReason":"end_turn"}}));
                        return;
                    }
                    "partial" => {
                        for update in [
                            json!({"sessionUpdate":"tool_call","toolCallId":"scan","title":"Inspect","status":"in_progress"}),
                            json!({"sessionUpdate":"tool_call_update","toolCallId":"scan","status":"completed"}),
                            json!({"sessionUpdate":"usage_update","used":12,"size":1000}),
                            json!({"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"62"}}),
                        ] {
                            println!("{}", json!({"jsonrpc":"2.0","method":"session/update",
                                "params":{"sessionId":"pipe-session","update":update}}));
                        }
                        return;
                    }
                    "refused" if !refused => {
                        refused = true;
                        println!("{}", json!({"jsonrpc":"2.0","id":id,"error":{
                            "code":-32003,"message":"Session busy","data":{"reason":"session_busy"}
                        }}));
                        continue;
                    }
                    "ambiguous" => {
                        println!("{}", json!({"jsonrpc":"2.0","id":id,"error":{
                            "code":-32003,"message":"Session busy",
                            "data":{"reason":"session_busy","details":"busy","message":"response lost"}
                        }}));
                        continue;
                    }
                    _ => json!({"stopReason":"end_turn"}),
                }
            }
            other => panic!("unexpected method {other}"),
        };
        println!("{}", json!({"jsonrpc":"2.0","id":id,"result":result}));
    }
}

struct Peer {
    child: std::process::Child,
    input: std::process::ChildStdin,
    lines: std::io::Lines<BufReader<std::process::ChildStdout>>,
}

impl Peer {
    fn start() -> Self {
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["retry::pipe::retry_pipe_peer", "--ignored", "--nocapture", "--test-threads=1"])
            .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let input = child.stdin.take().unwrap();
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        Self { child, input, lines }
    }

    fn exchange(&mut self, talk: &mut Talk) {
        let frame = talk.sent.last().unwrap().clone();
        writeln!(self.input, "{frame}").unwrap();
        for line in self.lines.by_ref() {
            // libtest can prefix the first reply with its test name.
            let line = line.unwrap();
            if let Some(start) = line.find('{') {
                let Ok(reply) = serde_json::from_str::<Value>(&line[start..]) else {
                    talk.ev(crate::acp::cli::event_of(line[start..].to_string(), false));
                    continue;
                };
                if reply.get("method").is_some() && reply.get("id").is_some() {
                    talk.hears(reply);
                    continue;
                }
                if reply["method"] == "session/update" {
                    talk.hears(reply);
                    continue;
                }
                assert_eq!(frame["id"], reply["id"]);
                talk.hears(reply);
                return;
            }
        }
        talk.ev(Ev::Gone(Some(0)));
    }

    fn finish(mut self) {
        drop(self.input);
        assert!(self.child.wait().unwrap().success());
    }
}

fn say(talk: &mut Talk, text: &str) {
    talk.says(chat::Input::Say { text: text.into(), files: Vec::new() });
    talk.settle();
}

#[test]
fn retry_pipe_disconnect_resume_and_refusal() {
    disconnect_resume_and_refusal("uncertain", receipt::Loss::Unknown);
    disconnect_resume_and_refusal("partial", receipt::Loss::Partial);
}

fn disconnect_resume_and_refusal(prompt: &str, expected: receipt::Loss) {
    let mut talk = Talk::new(Options { command: vec!["/opt/fake/claude".into(), "--acp".into()], ..chatty() });
    talk.engine.tries_again_by(|| true, None);
    let queues = crate::testkit::scratch::Scratch::new("retry-pipe");
    talk.engine.queue_folder = Some(queues.path().to_path_buf());
    let mut other = Talk::new(chatty());
    other.up();
    for resume in [false, true] {
        let mut peer = Peer::start();
        talk.ev(Ev::Start);
        peer.exchange(&mut talk);
        assert_eq!(talk.sent.last().unwrap()["method"], if resume { "session/load" } else { "session/new" });
        peer.exchange(&mut talk);
        assert!(talk.engine.is_at_rest());
        if !resume {
            say(&mut talk, prompt);
            queues.create();
            for (text, name) in [("pending", "alpha.md"), ("second", "beta.txt")] {
                let file = queues.path().join(name);
                std::fs::write(&file, text).unwrap();
                talk.says(chat::Input::Say { text: text.into(), files: vec![file.to_string_lossy().into_owned()] });
                talk.settle();
            }
            say(&mut other, "independent");
            peer.exchange(&mut talk);
            assert!(talk.exit.is_some());
            let events = talk.heard();
            assert_eq!(events.iter().any(|event| matches!(event, chat::Event::Said { text, .. } if text == "62")),
                expected == receipt::Loss::Partial);
            assert_eq!(unknown(&events), expected == receipt::Loss::Unknown);
            let warning = expected.warning();
            assert_eq!(events.iter().filter(|event| matches!(event, chat::Event::Note { text, bad: true } if text == &warning)).count(), 1);
            assert_eq!(talk.engine.queued_words(), ["pending", "second"]);
            assert_eq!(prompts_sent(&talk), [prompt]);
            assert_eq!(prompts_sent(&other), ["independent"]);
        } else {
            assert_eq!(talk.engine.queued_words(), ["pending", "second"]);
            assert!(prompts_sent(&talk).is_empty());
            let restored: Vec<_> = talk.engine.queue.iter().map(|draft| draft.files.clone()).collect();
            let files = ["alpha.md", "beta.txt"].map(|name| vec![queues.path().join(name).to_string_lossy().into_owned()]);
            assert_eq!(restored, files);
            // A stale click after restoration cannot release the queue.
            talk.says(chat::Input::SendNow { at: 0, text: "obsolete".into() });
            assert!(prompts_sent(&talk).is_empty());
            say(&mut talk, "ambiguous");
            assert_eq!(prompts_sent(&talk), ["pending"]);
            let first = talk.sent.last().unwrap().clone();
            assert!(first["params"]["prompt"].to_string().contains("alpha.md"));
            assert!(!first["params"]["prompt"].to_string().contains("beta.txt"));
            peer.exchange(&mut talk);
            // An old terminal result must not settle the following request.
            talk.hears(json!({"jsonrpc":"2.0","id":first["id"],"result":{"stopReason":"end_turn"}}));
            let second = talk.sent.last().unwrap();
            assert!(second["params"]["prompt"].to_string().contains("beta.txt"));
            assert!(!second["params"]["prompt"].to_string().contains("alpha.md"));
            assert_eq!(prompts_sent(&talk), ["pending", "second"]);
            peer.exchange(&mut talk);
            assert_eq!(prompts_sent(&talk), ["pending", "second", "ambiguous"]);
            talk.heard();
            peer.exchange(&mut talk);
            assert!(!talk.engine.waits_to_retry());
            assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })));
            // The person elects to send the same message once more.
            say(&mut talk, "ambiguous");
            peer.exchange(&mut talk);
            assert!(!talk.engine.waits_to_retry());
            say(&mut talk, "refused");
            let refused_id = talk.sent.last().unwrap()["id"].clone();
            peer.exchange(&mut talk);
            assert!(talk.engine.waits_to_retry());
            // A repeated refusal does not consume another attempt.
            talk.hears(json!({"jsonrpc":"2.0","id":refused_id,"error":{
                "code":-32003,"message":"Session busy","data":{"reason":"session_busy"}
            }}));
            assert!(talk.engine.waits_to_retry());
            talk.later(Duration::from_secs(2));
            talk.ev(Ev::Tick);
            talk.ev(Ev::Tick);
            assert!(!talk.engine.waits_to_retry());
            peer.exchange(&mut talk);
            assert!(talk.engine.is_at_rest());
            assert!(talk.engine.queued_words().is_empty());
            assert_eq!(prompts_sent(&talk), ["pending", "second", "ambiguous", "ambiguous", "refused", "refused"]);
        }
        peer.finish();
        if !resume {
            let mut missing = Talk::new(Options {
                command: talk.engine.opts.command.clone(),
                resume: Some("pipe-session".into()),
                ..chatty()
            });
            missing.engine.queue_folder = talk.engine.queue_folder.clone();
            crate::acp::tests::up_with(&mut missing, json!({"loadSession":true}));
            assert_eq!(missing.sent.last().unwrap()["method"], "session/load");
            let id = missing.sent.last().unwrap()["id"].clone();
            missing.hears(json!({"jsonrpc":"2.0","id":id,"error":{"code":-32602,"message":"Session not found"}}));
            assert!(missing.exit.is_some());
            assert!(prompts_sent(&missing).is_empty());

            // The same server id is not a queue key across agents.
            let mut foreign = Talk::new(Options {
                command: vec!["/opt/fake/other".into()],
                resume: Some("pipe-session".into()),
                ..chatty()
            });
            foreign.engine.queue_folder = talk.engine.queue_folder.clone();
            crate::acp::tests::up_with(&mut foreign, json!({"loadSession":true}));
            let id = foreign.sent.last().unwrap()["id"].clone();
            foreign.hears(json!({"jsonrpc":"2.0","id":id,"result":{"sessionId":"pipe-session"}}));
            assert!(foreign.engine.is_at_rest());
            assert!(foreign.engine.queued_words().is_empty());
            assert!(prompts_sent(&foreign).is_empty());

            let mut opts = chatty();
            opts.command = vec!["/opt/fake/claude".into(), "--acp".into()];
            opts.resume = Some("pipe-session".into());
            let mut next = Talk::new(opts);
            next.engine.queue_folder = talk.engine.queue_folder.clone();
            talk = next;
            talk.engine.tries_again_by(|| true, None);
        }
    }
}

#[test]
fn retry_pipe_closed_before_first_write() {
    // Close the peer before handing it the first frame. The engine has
    // already emitted the prompt, so EOF alone cannot authorize a replay.
    let mut child = Command::new(std::env::current_exe().unwrap())
        .args(["retry::pipe::retry_pipe_peer", "--ignored", "--nocapture", "--test-threads=1"])
        .stdin(Stdio::piped()).stdout(Stdio::null()).spawn().unwrap();
    // Reap our own stub before writing so the outcome is independent of scheduling.
    let mut input = child.stdin.take().unwrap();
    child.kill().unwrap();
    child.wait().unwrap();

    let mut talk = Talk::new(chatty());
    talk.engine.tries_again_by(|| true, None);
    talk.up();
    say(&mut talk, "before");
    say(&mut talk, "later");
    let frame = talk.sent.last().unwrap().clone();
    assert_eq!(frame["method"], "session/prompt");
    assert!(writeln!(input, "{frame}").is_err());
    talk.ev(Ev::Gone(None));
    talk.later(Duration::from_secs(60));
    talk.ev(Ev::Tick);
    assert_eq!(prompts_sent(&talk), ["before"]);
    assert_eq!(talk.engine.queued_words(), ["later"]);
    assert!(!talk.engine.waits_to_retry());
}

fn unknown(events: &[chat::Event]) -> bool {
    events.iter().any(|event| matches!(event, chat::Event::Note { text, .. } if text == &receipt::Loss::Unknown.warning()))
}

#[test]
fn retry_pipe_receipt_is_local_to_one_prompt() {
    let mut talk = Talk::new(chatty());
    talk.up();
    say(&mut talk, "first");
    talk.update(json!({"sessionUpdate":"agent_message_chunk","turnId":"one","content":{"type":"text","text":"62"}}));
    assert!(talk.engine.again.receipt.visible());
    let id = talk.sent.last().unwrap()["id"].clone();
    talk.hears(json!({"jsonrpc":"2.0","id":id,"result":{"stopReason":"end_turn"}}));
    say(&mut talk, "second");
    talk.update(json!({"sessionUpdate":"agent_message_chunk","turnId":"one","content":{"type":"text","text":"late"}}));
    talk.update(json!({"sessionUpdate":"usage_update","used":42,"size":1000,"turnId":"two"}));
    for (session, kind, words) in [
        ("s1", "agent_message_chunk", "  "),
        ("s1", "agent_thought_chunk", "thinking"),
        ("s1", "user_message_chunk", "second"),
        ("s1:subagent:helper", "agent_message_chunk", "child"),
        ("foreign", "agent_message_chunk", "foreign"),
    ] {
        talk.hears(json!({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":session,
            "update":{"sessionUpdate":kind,"content":{"type":"text","text":words}}}}));
    }
    talk.update(json!({"sessionUpdate":"agent_message_chunk","_meta":{"opencode/child-session":{"id":"ses_child"}},
        "content":{"type":"text","text":"helper"}}));
    talk.update(json!({"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"  "}}));
    talk.update(json!({"sessionUpdate":"agent_message_chunk","parentToolCallId":"child","content":{"type":"text","text":"helper"}}));
    talk.update(json!({"sessionUpdate":"agent_message_chunk","turnId":"one","content":{"type":"text","text":"late"}}));
    assert!(!talk.engine.again.receipt.visible());
    talk.heard();
    talk.ev(Ev::Gone(Some(0)));
    assert!(unknown(&talk.heard()));
    assert_eq!(prompts_sent(&talk), ["first", "second"]);
}

#[test]
fn retry_pipe_lost_result_after_words() {
    for provider_wait in [true, false] {
        let mut talk = Talk::new(chatty());
        talk.up();
        talk.engine.tries_again_by(|| true, None);
        say(&mut talk, "calculate");
        if provider_wait {
            talk.engine.again.provider_wait();
        }
        talk.update(json!({"sessionUpdate":"agent_message_chunk","content":{"type":"text","text":"62"}}));
        let id = talk.sent.last().unwrap()["id"].clone();
        let reason = if provider_wait { "503 Service Unavailable" } else { "response lost" };
        talk.hears(json!({"jsonrpc":"2.0","id":id,"error":{"code":-32603,"message":reason}}));
        talk.ev(Ev::Gone(Some(0)));
        let events = talk.heard();
        assert!(!unknown(&events));
        assert_eq!(events.iter().filter(|event| matches!(event, chat::Event::Note { text, .. }
            if text == &receipt::Loss::Partial.warning())).count(), 1);
        assert!(!talk.engine.waits_to_retry());
        assert_eq!(prompts_sent(&talk), ["calculate"]);
    }
}

#[test]
fn retry_pipe_terminal_ack_then_eof() {
    let mut talk = Talk::new(chatty());
    let mut peer = Peer::start();
    talk.ev(Ev::Start);
    peer.exchange(&mut talk);
    peer.exchange(&mut talk);
    say(&mut talk, "accepted");
    say(&mut talk, "next");
    say(&mut talk, "later");
    talk.heard();
    peer.exchange(&mut talk);
    peer.finish();
    assert_eq!(prompts_sent(&talk), ["accepted", "next"]);
    assert!(!unknown(&talk.heard()));
    talk.ev(Ev::Gone(Some(0)));
    assert!(unknown(&talk.heard()));
    assert_eq!(talk.engine.queued_words(), ["later"]);
    assert!(!talk.engine.waits_to_retry());
}

#[test]
fn retry_preserves_embedded_bytes_and_checks_the_destination_at_dispatch() {
    use crate::acp::tests::{last_prompt, up_with};
    let dir = crate::testkit::scratch::Scratch::new("retry-image");
    let path = dir.create().join("draft.png");
    for change in ["file", "session", "run", "project", "agent"] {
        let mut talk = Talk::new(chatty());
        up_with(&mut talk, json!({"promptCapabilities":{"image":true}}));
        talk.hears(json!({"jsonrpc":"2.0","id":2,"result":{"sessionId":"origin"}}));
        std::fs::write(&path, b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR").unwrap();
        talk.says(chat::Input::Say { text: "review".into(), files: vec![path.to_string_lossy().into_owned()] });
        talk.settle();
        let id = last_prompt(&talk);
        let original = talk.sent.iter().find(|frame| frame["id"] == id).unwrap()["params"].clone();
        assert!(original["prompt"].as_array().unwrap().iter().any(|block| block["type"] == "image"));
        say(&mut talk, "waiting");
        talk.hears(json!({"jsonrpc":"2.0","id":id,"error":{"code":-32003,"message":"busy","data":{"reason":"session_busy"}}}));
        assert!(talk.engine.waits_to_retry());
        match change {
            "session" => talk.engine.session = Some("unrelated".into()),
            "run" => talk.engine.runs += 1,
            "agent" => talk.engine.who.push_str("-other"),
            "project" => talk.engine.opts.cwd.push("different"),
            _ => std::fs::write(&path, b"replacement").unwrap(),
        }
        talk.later(Duration::from_secs(2));
        talk.ev(Ev::Tick);
        talk.ev(Ev::Tick);
        let frames: Vec<_> = talk.sent.iter().filter(|frame| frame["method"] == "session/prompt").collect();
        assert_eq!(frames.len(), if change == "file" { 2 } else { 1 }, "{change}");
        assert_eq!(frames.last().unwrap()["params"], original);
        assert_eq!(talk.engine.queued_words(), ["waiting"]);
        assert!(!talk.engine.waits_to_retry());
    }
}

#[test]
fn conflicting_terminal_frames_during_backoff_require_review() {
    for late in [
        json!({"result":{"stopReason":"end_turn"}}),
        json!({"error":{"code":-32000,"message":"Authentication required"}}),
        json!({"error":{"code":-32603,"message":"transport","data":{"codexErrorInfo":{"Response-Stream-Disconnected":{}}}}}),
    ] {
        let mut talk = Talk::new(chatty());
        talk.up();
        say(&mut talk, "submitted");
        say(&mut talk, "queued");
        let id = crate::acp::tests::last_prompt(&talk);
        talk.hears(json!({"jsonrpc":"2.0","id":id,"error":{"code":-32003,"message":"busy","data":{"reason":"session_busy"}}}));
        assert!(talk.engine.waits_to_retry());
        talk.heard();
        let mut reply = late;
        reply["jsonrpc"] = json!("2.0");
        reply["id"] = json!(id);
        talk.hears(reply.clone());
        talk.hears(reply);
        talk.later(Duration::from_secs(60));
        talk.ev(Ev::Tick);
        assert!(unknown(&talk.heard()));
        assert!(!talk.engine.waits_to_retry());
        assert_eq!(prompts_sent(&talk), ["submitted"]);
        assert_eq!(talk.engine.queued_words(), ["queued"]);
        assert!(talk.engine.is_at_rest());
    }
}

#[test]
fn retry_pipe_wrapped_transport_loss_overrides_busy() {
    let mut talk = Talk::new(chatty());
    let mut peer = Peer::start();
    talk.ev(Ev::Start);
    peer.exchange(&mut talk);
    peer.exchange(&mut talk);
    say(&mut talk, "wrapped");
    say(&mut talk, "follow-up");
    peer.exchange(&mut talk);
    talk.later(Duration::from_secs(60));
    talk.ev(Ev::Tick);
    talk.settle();
    assert!(!talk.engine.waits_to_retry());
    assert_eq!(prompts_sent(&talk), ["wrapped"]);
    assert_eq!(talk.engine.queued_words(), ["follow-up"]);
    peer.finish();
}

#[test]
fn retry_pipe_pending_card_and_torn_result_end_at_the_old_connection() {
    use crate::acp::tests::ask_of;

    for prompt in ["permission-eof", "question-eof"] {
        let mut talk = Talk::new(Options { command: vec!["/opt/fake/claude".into(), "--acp".into()], ..chatty() });
        let mut peer = Peer::start();
        talk.ev(Ev::Start);
        peer.exchange(&mut talk);
        peer.exchange(&mut talk);
        say(&mut talk, prompt);
        let before = talk.sent.len();
        peer.exchange(&mut talk);
        peer.finish();
        let events = talk.heard();
        let (card, ..) = ask_of(&events);
        assert!(events.iter().any(|event| matches!(event, chat::Event::Answered { id, ok: false, .. } if *id == card)));
        assert!(talk.asks_is_empty());
        assert_eq!(talk.sent.len(), before);
        assert!(talk.exit.is_some());

        let mut back = Talk::new(Options { command: talk.engine.opts.command.clone(), resume: Some("pipe-session".into()), ..chatty() });
        let mut peer = Peer::start();
        back.ev(Ev::Start);
        peer.exchange(&mut back);
        assert_eq!(back.sent.last().unwrap()["method"], "session/load");
        peer.exchange(&mut back);
        let start = back.sent.len();
        back.says(chat::Input::Answer { ask: card, choice: Some(0) });
        assert_eq!(back.sent.len(), start);
        assert!(prompts_sent(&back).is_empty());
        say(&mut back, "occupied");
        for attempt in 0..2 {
            peer.exchange(&mut back);
            assert_eq!(back.engine.waits_to_retry(), attempt == 0);
            back.later(Duration::from_secs(120));
            back.ev(Ev::Tick);
        }
        assert_eq!(prompts_sent(&back), ["occupied", "occupied"]);
        say(&mut back, "review");
        peer.exchange(&mut back);
        assert!(back.engine.is_at_rest());
        back.heard();
        say(&mut back, "new inspection");
        let mut next = crate::acp::tests::permission_request(431, "different-call", &crate::acp::tests::ALLOW_OR_NOT);
        next["params"]["sessionId"] = json!("pipe-session");
        back.hears(next);
        let (current, ..) = ask_of(&back.heard());
        assert_ne!(card, current);
        let sent = back.sent.len();
        back.says(chat::Input::Answer { ask: card, choice: Some(0) });
        assert_eq!(back.sent.len(), sent);
        assert!(!back.asks_is_empty());
        back.says(chat::Input::Answer { ask: current, choice: None });
        assert!(back.asks_is_empty());
        assert_eq!(back.sent.last().unwrap()["id"], 431);
        peer.finish();
    }
}

#[test]
fn retry_pipe_evidence_before_and_after_refusal_prevents_dispatch() {
    use crate::acp::tests::{ALLOW_OR_NOT, cursor_asks, permission_request, two_questions};

    for prompt in ["torn", "permission", "question", "tool"] {
        let mut talk = Talk::new(chatty());
        let mut peer = Peer::start();
        talk.ev(Ev::Start);
        peer.exchange(&mut talk);
        peer.exchange(&mut talk);
        say(&mut talk, if prompt == "torn" { prompt } else { "occupied" });
        peer.exchange(&mut talk);
        assert_eq!(talk.engine.waits_to_retry(), prompt != "torn");
        match prompt {
            "permission" => {
                let mut request = permission_request(53, "inspect", &ALLOW_OR_NOT);
                request["params"]["sessionId"] = json!("pipe-session");
                talk.hears(request);
            }
            "question" => talk.hears(cursor_asks(84, two_questions())),
            "tool" => talk.hears(json!({"jsonrpc":"2.0","method":"session/update","params":{"sessionId":"pipe-session",
                "update":{"sessionUpdate":"tool_call","toolCallId":"task","kind":"execute","status":"in_progress"}}})),
            _ => {}
        }
        talk.later(Duration::from_secs(120));
        talk.ev(Ev::Tick);
        talk.ev(Ev::Tick);
        assert_eq!(prompts_sent(&talk).len(), 1);
        assert!(!talk.engine.waits_to_retry());
        peer.finish();
    }
}
