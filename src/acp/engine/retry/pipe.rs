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
                    "uncertain" => return,
                    "partial" => {
                        for update in [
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
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args(["retry::pipe::retry_pipe_peer", "--ignored", "--nocapture", "--test-threads=1"])
            .stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
        let mut input = child.stdin.take().unwrap();
        let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
        let mut exchange = |talk: &mut Talk| {
            let frame = talk.sent.last().unwrap().clone();
            writeln!(input, "{frame}").unwrap();
            for line in lines.by_ref() {
                // libtest can prefix the first reply with its test name.
                let line = line.unwrap();
                if let Some(start) = line.find('{') {
                    let reply: Value = serde_json::from_str(&line[start..]).unwrap();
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
        };
        talk.ev(Ev::Start);
        exchange(&mut talk);
        assert_eq!(talk.sent.last().unwrap()["method"], if resume { "session/load" } else { "session/new" });
        exchange(&mut talk);
        assert!(talk.engine.is_at_rest());
        if !resume {
            say(&mut talk, prompt);
            say(&mut talk, "pending");
            say(&mut talk, "second");
            say(&mut other, "independent");
            exchange(&mut talk);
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
            // A stale click after restoration cannot release the queue.
            talk.says(chat::Input::SendNow { at: 0, text: "obsolete".into() });
            assert!(prompts_sent(&talk).is_empty());
            say(&mut talk, "ambiguous");
            assert_eq!(prompts_sent(&talk), ["pending"]);
            exchange(&mut talk);
            assert_eq!(prompts_sent(&talk), ["pending", "second"]);
            exchange(&mut talk);
            assert_eq!(prompts_sent(&talk), ["pending", "second", "ambiguous"]);
            talk.heard();
            exchange(&mut talk);
            assert!(!talk.engine.waits_to_retry());
            assert!(talk.heard().iter().any(|event| matches!(event, chat::Event::Note { bad: true, .. })));
            // The person elects to send the same message once more.
            say(&mut talk, "ambiguous");
            exchange(&mut talk);
            assert!(!talk.engine.waits_to_retry());
            say(&mut talk, "refused");
            let refused_id = talk.sent.last().unwrap()["id"].clone();
            exchange(&mut talk);
            assert!(talk.engine.waits_to_retry());
            talk.hears(json!({"jsonrpc":"2.0","id":refused_id,"result":{"stopReason":"end_turn"}}));
            assert!(talk.engine.waits_to_retry());
            talk.hears(json!({"jsonrpc":"2.0","id":refused_id,"error":{"code":-32000,"message":"Authentication required"}}));
            assert!(talk.engine.waits_to_retry());
            talk.later(Duration::from_secs(2));
            talk.ev(Ev::Tick);
            talk.ev(Ev::Tick);
            assert!(!talk.engine.waits_to_retry());
            exchange(&mut talk);
            assert!(talk.engine.is_at_rest());
            assert!(talk.engine.queued_words().is_empty());
            assert_eq!(prompts_sent(&talk), ["pending", "second", "ambiguous", "ambiguous", "refused", "refused"]);
        }
        drop(input);
        assert!(child.wait().unwrap().success());
        if !resume {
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
