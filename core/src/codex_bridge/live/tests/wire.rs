//! The shapes of the public protocol that a call is made of, as one strict client of it writes and reads them (read in the open source of Codex at the commit that `fixtures/native_call.json` of the
//! vendors names), and what the shapes say about the start that the client of another app (Zeron) makes.

use serde_json::{json, Value};

pub const START: &str = "thread/realtime/start";
pub const STOP: &str = "thread/realtime/stop";
pub const LIST_VOICES: &str = "thread/realtime/listVoices";
pub const ACCOUNT_READ: &str = "account/read";
pub const CONFIG_READ: &str = "config/read";
pub const REQUIREMENTS_READ: &str = "configRequirements/read";

/// The eleven notifications of the family, in the order that the protocol lists them. A notification that is not here is not about a call.
pub const NOTIFICATIONS: [&str; 11] = [
    "thread/realtime/started",
    "thread/realtime/itemAdded",
    "thread/realtime/item/started",
    "thread/realtime/item/transcript/delta",
    "thread/realtime/item/completed",
    "thread/realtime/transcript/delta",
    "thread/realtime/transcript/done",
    "thread/realtime/outputAudio/delta",
    "thread/realtime/sdp",
    "thread/realtime/error",
    "thread/realtime/closed",
];

/// The twenty keys that the start request reads. A key that is not here is dropped by the server without a word (it does not refuse an unknown key), so a client that sends one thinks it said
/// something that nobody heard.
pub const START_KEYS: [&str; 20] = [
    "threadId",
    "clientManagedHandoffs",
    "delegationAckFiller",
    "flushTranscriptTailOnSessionEnd",
    "codexResponsesAsItems",
    "codexResponseItemPrefix",
    "codexResponseHandoffMode",
    "backendReasoningStatus",
    "codexResponseHandoffChannelPrefixes",
    "model",
    "outputModality",
    "includeStartupContext",
    "initialItems",
    "realtimeStartInstructions",
    "realtimeEndInstructions",
    "prompt",
    "realtimeSessionId",
    "voiceSessionId",
    "transport",
    "version",
];

/// The keys that put words of ours into a call or change what the Thread is: a prompt, instructions, history that is replayed, a model. A start of ours carries none of them: what the person typed and
/// has not sent is not a thing for the server to be told, and the Thread keeps the instructions and the model that it has.
pub const NEVER_SENT: [&str; 5] = ["prompt", "realtimeStartInstructions", "realtimeEndInstructions", "initialItems", "model"];

/// A key that a start of ours leaves out because the server decides it: omitted, the server tells the voice session Codex's own startup context of the Thread (the protocol says `Omitted or null
/// includes it`). Whether that context may leave for the vendor's voice service is for the person to say before a call is offered, so the start asks neither for it nor against it.
pub const LEFT_TO_THE_SERVER: [&str; 1] = ["includeStartupContext"];

/// The most that a session description may be: the media component that the vendor proposes takes no more, and a start is a line of text that the server reads whole.
pub const MOST_SDP: usize = 64 * 1024;

/// The prefix of every request number that a call makes. The adapter numbers its requests from one and a steer is matched by the bare number of its request, so a number of ours that is a plain
/// integer could be taken for theirs and its answer carried to the wrong place.
pub const ID_PREFIX: &str = "cursio-live-";

pub fn live_id(n: u64) -> Value {
    json!(format!("{ID_PREFIX}{n}"))
}

pub fn is_live_id(id: &Value) -> bool {
    id.as_str().is_some_and(|text| text.starts_with(ID_PREFIX))
}

/// The start request of a call over WebRTC, which is the one transport that asks for no API key and no credential of the client's: the server makes the call with the sign-in that the Thread
/// already has, and tells the answer (`thread/realtime/sdp`). The version is named (the server's own default for a WebRTC call is another), and nothing else is: see `NEVER_SENT`.
pub fn start_request(n: u64, thread: &str, session: &str, offer: &str) -> Result<Value, &'static str> {
    if offer.is_empty() {
        return Err("no session description");
    }
    if offer.len() > MOST_SDP {
        return Err("the session description is longer than the component takes");
    }
    Ok(json!({
        "id": live_id(n),
        "method": START,
        "params": {
            "threadId": thread,
            "outputModality": "audio",
            "realtimeSessionId": session,
            "transport": {"type": "webrtc", "sdp": offer},
            "version": "v3",
        }
    }))
}

pub fn stop_request(n: u64, thread: &str) -> Value {
    json!({"id": live_id(n), "method": STOP, "params": {"threadId": thread}})
}

pub fn list_voices_request(n: u64) -> Value {
    json!({"id": live_id(n), "method": LIST_VOICES, "params": {}})
}

pub fn account_read_request(n: u64) -> Value {
    json!({"id": live_id(n), "method": ACCOUNT_READ, "params": {"refreshToken": false}})
}

/// The settings of Codex as they are seen from the folder of the Thread, project layers included (`cwd` is what asks for them).
pub fn config_read_request(n: u64, cwd: &str) -> Value {
    json!({"id": live_id(n), "method": CONFIG_READ, "params": {"cwd": cwd}})
}

/// What a managed install requires of every client; the request takes no parameters.
pub fn requirements_read_request(n: u64) -> Value {
    json!({"id": live_id(n), "method": REQUIREMENTS_READ})
}

/// The keys of a start request that the server would drop in silence.
pub fn dropped_keys(params: &Value) -> Vec<String> {
    params.as_object().map(|keys| keys.keys().filter(|key| !START_KEYS.contains(&key.as_str())).cloned().collect()).unwrap_or_default()
}

/// Why a call closed, as the server says it (`reason` may be missing).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Reason {
    Requested,
    TransportClosed,
    Error,
    HistoryRecoveryRequired,
    Other(String),
    Absent,
}

/// What an item of the call says about who is speaking: the person began to (the server cancels what it was saying), or the server began a reply.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item {
    SpeechStarted,
    ResponseCancelled,
    ResponseCreated,
    Other,
}

/// One line from the server, as a call reads it.
#[derive(Clone, Debug, PartialEq)]
pub enum Heard {
    /// The answer to a request of ours: its number, and the result or the words of the refusal.
    Reply { id: Value, outcome: Result<Value, String> },
    Started { thread: String, session: Option<String> },
    Sdp { thread: String, sdp: String },
    Audio { thread: String, chunk: String },
    Closed { thread: String, reason: Reason },
    Error { thread: String, message: String },
    Item { thread: String, item: Item },
    /// Words of the transcript and the items around them: the server keeps them with the Thread, and a call does nothing with them.
    Words { thread: String },
    Other,
}

pub fn hear(line: &Value) -> Heard {
    let thread = || line.pointer("/params/threadId").and_then(Value::as_str).unwrap_or_default().to_string();
    let Some(method) = line.get("method").and_then(Value::as_str) else {
        let Some(id) = line.get("id") else { return Heard::Other };
        let outcome = match line.get("error") {
            Some(error) => Err(error.get("message").and_then(Value::as_str).unwrap_or("it refused").to_string()),
            None => Ok(line.get("result").cloned().unwrap_or(Value::Null)),
        };
        return Heard::Reply { id: id.clone(), outcome };
    };
    match method {
        "thread/realtime/started" => Heard::Started { thread: thread(), session: line.pointer("/params/realtimeSessionId").and_then(Value::as_str).map(str::to_string) },
        "thread/realtime/sdp" => Heard::Sdp { thread: thread(), sdp: line.pointer("/params/sdp").and_then(Value::as_str).unwrap_or_default().to_string() },
        "thread/realtime/outputAudio/delta" => Heard::Audio { thread: thread(), chunk: line.pointer("/params/audio/data").and_then(Value::as_str).unwrap_or_default().to_string() },
        "thread/realtime/closed" => {
            let reason = match line.pointer("/params/reason").and_then(Value::as_str) {
                None => Reason::Absent,
                Some("requested") => Reason::Requested,
                Some("transport_closed") => Reason::TransportClosed,
                Some("error") => Reason::Error,
                Some("history_recovery_required") => Reason::HistoryRecoveryRequired,
                Some(other) => Reason::Other(other.to_string()),
            };
            Heard::Closed { thread: thread(), reason }
        }
        "thread/realtime/error" => Heard::Error { thread: thread(), message: line.pointer("/params/message").and_then(Value::as_str).unwrap_or_default().to_string() },
        "thread/realtime/itemAdded" => {
            let item = match line.pointer("/params/item/type").and_then(Value::as_str) {
                Some("input_audio_buffer.speech_started") => Item::SpeechStarted,
                Some("response.cancelled") => Item::ResponseCancelled,
                Some("response.created") => Item::ResponseCreated,
                _ => Item::Other,
            };
            Heard::Item { thread: thread(), item }
        }
        "thread/realtime/item/started" | "thread/realtime/item/completed" | "thread/realtime/item/transcript/delta" | "thread/realtime/transcript/delta" | "thread/realtime/transcript/done" => {
            Heard::Words { thread: thread() }
        }
        _ => Heard::Other,
    }
}

#[test]
fn a_start_carries_only_keys_that_the_protocol_reads_and_none_that_puts_words_in_the_call() {
    let request = start_request(1, "thread-1", "session-1", "v=0 an offer").unwrap();
    let params = &request["params"];
    assert!(dropped_keys(params).is_empty(), "keys the server would drop in silence: {:?}", dropped_keys(params));
    for key in NEVER_SENT {
        assert!(params.get(key).is_none(), "a start of ours names `{key}`, which puts words in the call or changes the Thread");
    }
    for key in LEFT_TO_THE_SERVER {
        assert!(params.get(key).is_none(), "a start of ours names `{key}`, which is left to the server: change what is told about it, and not only the start");
    }
    // The three that say where the call is and how it is carried.
    assert_eq!(params["threadId"], "thread-1");
    assert_eq!(params["outputModality"], "audio");
    assert_eq!(params["transport"], json!({"type": "webrtc", "sdp": "v=0 an offer"}));
    assert_eq!(params["version"], "v3");
    assert_eq!(params["realtimeSessionId"], "session-1");
}

#[test]
fn a_start_is_never_made_over_the_transport_that_signs_in_with_an_api_key() {
    // The one builder makes a WebRTC start and nothing else: there is no way in it to ask for a WebSocket or to leave the transport out, which the server takes for a WebSocket.
    for (n, offer) in [(1, "v=0 a"), (2, "v=0 b with more"), (3, "x")] {
        let request = start_request(n, "t", "s", offer).unwrap();
        assert_eq!(request["params"]["transport"]["type"], "webrtc");
    }
    assert_eq!(start_request(4, "t", "s", ""), Err("no session description"));
    assert!(start_request(5, "t", "s", &"a".repeat(MOST_SDP + 1)).is_err());
    assert!(start_request(6, "t", "s", &"a".repeat(MOST_SDP)).is_ok());
}

#[test]
fn the_start_that_zeron_makes_has_a_voice_that_the_current_protocol_drops_without_a_word() {
    // Zeron (83e151355f, crates/harness/src/codex/realtime.rs) names a `voice` in its start. At the commit this was read at, the request has no such key, and the server does not refuse an unknown one:
    // the voice is never chosen and nothing says so. A client of ours finds that out here, and not from the sound of a call.
    let zeron = json!({"threadId": "t", "outputModality": "audio", "transport": {"type": "webrtc", "sdp": "v=0"}, "version": "v3", "voice": "marin"});
    assert_eq!(dropped_keys(&zeron), ["voice"]);
}

#[test]
fn the_ids_of_a_call_are_words_that_no_adapter_and_no_steer_uses() {
    for n in [0, 1, 7, u64::MAX] {
        assert!(is_live_id(&live_id(n)));
    }
    // The adapter's own numbers, and a steer's, are plain integers or words of other kinds.
    for other in [json!(1), json!(0), json!("1"), json!("acp-1"), json!(null), json!({"id": 1})] {
        assert!(!is_live_id(&other), "{other}");
    }
}

#[test]
fn the_lines_of_the_family_are_read_for_what_they_say_and_the_rest_is_other() {
    let thread = "t1";
    let note = |method: &str, params: Value| json!({"method": method, "params": params});
    assert_eq!(hear(&note("thread/realtime/started", json!({"threadId": thread, "realtimeSessionId": "s1", "version": "v3"}))), Heard::Started { thread: thread.into(), session: Some("s1".into()) });
    assert_eq!(hear(&note("thread/realtime/started", json!({"threadId": thread, "realtimeSessionId": null, "version": "v3"}))), Heard::Started { thread: thread.into(), session: None });
    assert_eq!(hear(&note("thread/realtime/sdp", json!({"threadId": thread, "sdp": "v=0"}))), Heard::Sdp { thread: thread.into(), sdp: "v=0".into() });
    assert_eq!(
        hear(&note("thread/realtime/outputAudio/delta", json!({"threadId": thread, "audio": {"data": "AAAA", "sampleRate": 24000, "numChannels": 1, "samplesPerChannel": 480}}))),
        Heard::Audio { thread: thread.into(), chunk: "AAAA".into() }
    );
    for (reason, want) in [
        (json!("requested"), Reason::Requested),
        (json!("transport_closed"), Reason::TransportClosed),
        (json!("error"), Reason::Error),
        (json!("history_recovery_required"), Reason::HistoryRecoveryRequired),
        (json!("a-reason-of-a-later-version"), Reason::Other("a-reason-of-a-later-version".into())),
        (json!(null), Reason::Absent),
    ] {
        assert_eq!(hear(&note("thread/realtime/closed", json!({"threadId": thread, "reason": reason}))), Heard::Closed { thread: thread.into(), reason: want });
    }
    assert_eq!(hear(&note("thread/realtime/error", json!({"threadId": thread, "message": "no"}))), Heard::Error { thread: thread.into(), message: "no".into() });
    for (kind, want) in [("input_audio_buffer.speech_started", Item::SpeechStarted), ("response.cancelled", Item::ResponseCancelled), ("response.created", Item::ResponseCreated), ("something.else", Item::Other)] {
        assert_eq!(hear(&note("thread/realtime/itemAdded", json!({"threadId": thread, "item": {"type": kind}}))), Heard::Item { thread: thread.into(), item: want });
    }
    for method in ["thread/realtime/item/started", "thread/realtime/item/completed", "thread/realtime/item/transcript/delta", "thread/realtime/transcript/delta", "thread/realtime/transcript/done"] {
        assert_eq!(hear(&note(method, json!({"threadId": thread}))), Heard::Words { thread: thread.into() }, "{method}");
    }
    // An answer is read by its number, and a refusal by its words.
    assert_eq!(hear(&json!({"id": "cursio-live-1", "result": {}})), Heard::Reply { id: json!("cursio-live-1"), outcome: Ok(json!({})) });
    assert_eq!(hear(&json!({"id": 4, "error": {"code": -32601, "message": "no such method"}})), Heard::Reply { id: json!(4), outcome: Err("no such method".into()) });
    // What is not about a call, and what is not a message, is other.
    assert_eq!(hear(&note("turn/started", json!({"threadId": thread}))), Heard::Other);
    assert_eq!(hear(&json!({"jsonrpc": "2.0"})), Heard::Other);
}

#[test]
fn every_notification_of_the_family_is_read_by_name_and_none_is_left_for_a_guess() {
    // A notification that the family gains is a name added to `NOTIFICATIONS` here, on purpose, together with what a call does about it (nothing, for a caption).
    let words = ["item/started", "item/completed", "item/transcript/delta", "transcript/delta", "transcript/done"];
    for name in NOTIFICATIONS {
        let suffix = name.strip_prefix("thread/realtime/").expect("a name of the family");
        let heard = hear(&json!({"method": name, "params": {"threadId": "t"}}));
        assert_ne!(heard, Heard::Other, "{name} is in the list and is read as nothing");
        if words.contains(&suffix) {
            assert_eq!(heard, Heard::Words { thread: "t".into() }, "{name}");
        }
    }
    assert_eq!(NOTIFICATIONS.len(), 11);
}
