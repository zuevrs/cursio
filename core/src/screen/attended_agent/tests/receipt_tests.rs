//! What reaches an agent of a picture. A real picture is made here from synthetic pixels and goes through all that a call of the tool goes through: what the agent says, what the
//! agent takes as its recorded start says it, the bounds, the core, and the serialization of the result. What each of the three agents makes of the result is the rule that it was
//! read to follow (`given_to`): nothing here runs an agent, a client, a window or a capture.

use super::super::capabilities::OFFERED_TO;
use super::super::images;
use super::super::mcp::{self, Host};
use super::super::{Attended, Core, Origin};
use super::kit::{Desk, GENERATION, LEASE, Rig, THREAD, WINDOW, held, initialize, real_picture};
use super::wires::recorded;
use crate::vendors::VendorId;
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Weak};

fn code(answer: &Value) -> &str {
    answer["evidence"]["code"].as_str().unwrap_or("")
}

fn picture(frame: &str, ask: Value) -> Value {
    json!({ "op": "preview", "frame": frame, "image": ask })
}

/// A Thread of `id`, with what that agent said at its recorded start of what it takes, a person at it, and a desk that says yes.
pub(super) fn rig_of(id: VendorId) -> Rig {
    let desk = Desk::new();
    let attended = Attended::new();
    attended.connect(desk.core());
    let bound = attended.bind(THREAD, id.spec().key, &recorded(id), Origin::Person);
    assert!(bound.is_ok(), "{bound:?}");
    Rig { attended, desk, host: Host { thread: THREAD.into(), lease: LEASE.into(), window: Some(WINDOW.into()), generation: GENERATION.into() } }
}

/// A result as a client reads it: written out, and read again.
pub(super) fn on_the_wire(result: &Value) -> (String, Value) {
    let wire = serde_json::to_string(result).expect("a result is JSON");
    let read = serde_json::from_str(&wire).expect("what was written is read");
    (wire, read)
}

/// The text of a result, as the answer of boundary v1 that it holds.
pub(super) fn answer_of(result: &Value) -> Value {
    serde_json::from_str(result["content"][0]["text"].as_str().unwrap_or("null")).unwrap_or(Value::Null)
}

/// The agents whose way of taking a result is read here.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Client {
    Codex,
    ClaudeCode,
    Omp,
}

/// What the model of an agent is given of one part of a result.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Given {
    Text(String),
    Image { kind: String, data: String },
    /// A file that the client wrote and told the model of by its path.
    Path,
}

/// What a client makes of a result before the model reads it, by the rule that each was read to follow. Nothing is run, and a rule that was not read is not here:
/// - Codex (openai/codex at 8aedba0c4f; `codex-rs/protocol/src/models.rs`, `as_function_call_output_payload`, and `models/mcp_content.rs`): a result that has a `structuredContent`
///   is read by that alone, as text; otherwise each part in its order, an image that has `data` becoming an `input_image` and one that has none becoming the text of the part.
/// - omp (can1357/oh-my-pi at 0877f111fe; `packages/coding-agent/src/mcp/tool-bridge.ts`, `formatMCPContent`): the texts are joined, an image stays inline where it is, and the data
///   of audio or of an embedded resource is written to a file that the model is told the path of.
/// - Claude Code: only the form of the result can be read, from its adapter for ACP (agentclientprotocol/claude-agent-acp at 37be4f3713, `src/tool-calls/content.ts`,
///   `toAcpContentBlock`), which takes an image in base64 for an image. What Claude Code itself does with a result of an MCP server is in no source that was read.
pub(super) fn given_to(client: Client, result: &Value) -> Vec<Given> {
    let structured = result.get("structuredContent").filter(|value| !value.is_null());
    if let (Client::Codex, Some(structured)) = (client, structured) {
        return vec![Given::Text(structured.to_string())];
    }
    let mut given = Vec::new();
    for part in result["content"].as_array().into_iter().flatten() {
        let kind = part["mimeType"].as_str().unwrap_or("application/octet-stream").to_string();
        given.push(match (part["type"].as_str(), part["data"].as_str(), client) {
            (Some("text"), _, _) => Given::Text(part["text"].as_str().unwrap_or("").to_string()),
            (Some("image"), Some(data), _) => Given::Image { kind, data: data.to_string() },
            (_, _, Client::Codex) => Given::Text(part.to_string()),
            (Some("audio" | "resource"), _, Client::Omp) => Given::Path,
            _ => continue,
        });
    }
    given
}

#[test]
fn a_synthetic_picture_reaches_each_offered_agent_once_as_a_picture_and_never_as_text_or_a_path() {
    for id in OFFERED_TO {
        let name = id.spec().display_name;
        let rig = rig_of(id);
        assert!(rig.attended.capabilities(THREAD).is_some_and(|caps| caps.images), "{name}: its recorded start says it takes pictures");
        let made = real_picture(64, 48);
        let data = made["data"].as_str().expect("the data of the picture").to_string();
        let png = crate::browser_protocol::unbase64(&data).expect("the picture is base64");
        // A careless core leaves more with a picture than the picture: where its file is, and a note.
        let mut careless = made.clone();
        careless["path"] = json!("/private/tmp/pictures/p1.png");
        careless["note"] = json!("extra");
        *held(&rig.desk.picture) = careless;

        let (frame, _) = rig.look();
        // An agent that names no bound is given the smaller one, which a picture this size is within.
        let (wire, result) = on_the_wire(&rig.whole(picture(&frame, json!({}))));

        let mut keys: Vec<&str> = result.as_object().expect("a result is an object").keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(keys, ["content", "isError"], "{name}: nothing but the parts and whether it failed, for a structuredContent is read by some clients alone");
        assert_eq!(result["isError"], false, "{name}");
        let parts: Vec<&str> = result["content"].as_array().expect("the parts").iter().filter_map(|part| part["type"].as_str()).collect();
        assert_eq!(parts, ["text", "image"], "{name}: the answer, then the picture");
        let part = &result["content"][1];
        assert_eq!(part["mimeType"], "image/png", "{name}");
        let given = crate::browser_protocol::unbase64(part["data"].as_str().unwrap_or("")).expect("the part is base64");
        assert_eq!(given, png, "{name}: the picture that was made, byte for byte");
        assert_eq!(crate::screen::png_size(&given), Some((64, 48)), "{name}");
        assert_eq!(wire.matches(&data).count(), 1, "{name}: the pixels are in the result once");
        assert!(!wire.contains("/private/tmp") && !wire.contains("\"note\""), "{name}: no path and nothing that rides along: {wire}");

        let told = answer_of(&result);
        assert_eq!(told["ok"], true, "{name}: {told}");
        assert_eq!(told["evidence"]["image"], json!({ "mime": "image/png", "width": 64, "height": 48, "bytes": png.len() }), "{name}: what it is, and none of it");
        assert_eq!(rig.attended.counts().pictures, 1, "{name}");

        for client in [Client::Codex, Client::ClaudeCode, Client::Omp] {
            let taken = given_to(client, &result);
            assert_eq!(taken.len(), 2, "{name} in {client:?}: {taken:?}");
            assert!(matches!(&taken[0], Given::Text(text) if !text.contains(&data)), "{name} in {client:?}: the answer is words and has no pixels");
            assert_eq!(taken[1], Given::Image { kind: "image/png".into(), data: data.clone() }, "{name} in {client:?}");
        }
    }
}

#[test]
fn the_form_of_the_result_is_the_one_that_each_client_takes_as_a_picture_and_the_forms_it_replaced_are_not() {
    let rig = Rig::new();
    *held(&rig.desk.picture) = real_picture(64, 48);
    let (frame, _) = rig.look();
    let result = rig.whole(picture(&frame, json!({})));
    let data = result["content"][1]["data"].as_str().expect("the picture").to_string();
    let told = answer_of(&result);

    // The picture as the text of the answer, as the tool did before: every client is given words, and none a picture.
    let mut in_text = told.clone();
    in_text["evidence"]["image"]["data"] = json!(data);
    let as_text = json!({ "content": [{ "type": "text", "text": in_text.to_string() }], "isError": false });
    // The picture and a structuredContent: Codex reads the structured part alone, and the picture is left out of what it is given.
    let mut structured = result.clone();
    structured["structuredContent"] = told.clone();
    // The picture as the blob of a resource: omp writes it to a file and gives the model the path.
    let as_resource = json!({ "content": [{ "type": "resource", "resource": { "uri": "screen://frame", "mimeType": "image/png", "blob": data } }], "isError": false });

    for client in [Client::Codex, Client::ClaudeCode, Client::Omp] {
        let has_picture = |result: &Value| given_to(client, result).iter().any(|part| matches!(part, Given::Image { .. }));
        assert!(has_picture(&result), "{client:?}: the form that the tool has");
        assert!(!has_picture(&as_text), "{client:?}: a long text is not a picture");
        assert!(!has_picture(&as_resource), "{client:?}: a resource is not an image part");
    }
    assert!(!given_to(Client::Codex, &structured).iter().any(|part| matches!(part, Given::Image { .. })), "Codex leaves the picture out of a result that has a structuredContent");
    assert!(given_to(Client::Omp, &as_resource).contains(&Given::Path), "omp tells the model of a file where there was no image part");
}

#[test]
fn a_call_that_is_no_picture_is_one_text_and_says_whether_it_failed() {
    let rig = Rig::new();
    let looked = rig.whole(json!({ "op": "preview" }));
    assert_eq!((looked["content"].as_array().map(Vec::len), looked["isError"].clone()), (Some(1), json!(false)), "{looked}");
    assert!(looked.get("structuredContent").is_none());
    let declined = rig.whole(json!({ "op": "act", "frame": "frame-9", "action": { "kind": "press" }, "selector": { "id": "b1" } }));
    assert_eq!((declined["content"].as_array().map(Vec::len), declined["isError"].clone()), (Some(1), json!(true)), "{declined}");
}

/// A picture that is not given is an error of one text and has no picture in it, whatever the core had made.
fn refused(rig: &Rig, ask: Value, wanted: &str, why: &str) {
    let (wire, result) = on_the_wire(&rig.whole(ask));
    let told = answer_of(&result);
    assert_eq!((told["ok"].clone(), code(&told)), (json!(false), wanted), "{why}: {told}");
    assert_eq!((result["content"].as_array().map(Vec::len), result["isError"].clone()), (Some(1), json!(true)), "{why}");
    assert!(!wire.contains("\"type\":\"image\""), "{why}: {wire}");
    if let Some(made) = held(&rig.desk.picture).get("data").and_then(Value::as_str) {
        assert!(!wire.contains(made), "{why}: none of the pixels went on");
    }
}

#[test]
fn a_picture_that_is_not_to_be_given_leaves_nothing_of_itself_in_the_result() {
    // An agent that takes no pictures: its recorded start says so for the agent, and the ask never reaches the desk.
    let rig = Rig::of(Origin::Person, false);
    let (frame, _) = rig.look();
    refused(&rig, picture(&frame, json!({})), "no_images", "an agent that takes no pictures");
    assert_eq!(rig.desk.asked("preview").len(), 1, "only the look reached the desk");

    // A frame with something protected in it, and a desk that does not say that it hid it.
    let rig = Rig::new();
    *held(&rig.desk.picture) = real_picture(64, 48);
    let (frame, _) = rig.look();
    rig.desk.hides.store(false, Ordering::SeqCst);
    refused(&rig, picture(&frame, json!({})), "protected_in_view", "a frame that has a protected element, not said to be hidden");

    // A picture that is heavier or wider than the bound that was asked for, which a desk that does not keep to it hands over all the same.
    rig.desk.hides.store(true, Ordering::SeqCst);
    refused(&rig, picture(&frame, json!({ "max_bytes": 1_000 })), "bad_image", "heavier than the bytes asked for");
    refused(&rig, picture(&frame, json!({ "max_side": 32 })), "bad_image", "wider than the side asked for");

    // A picture that is larger than anything is given, whatever the agent asked: what it asks for is cut to the most there is.
    *held(&rig.desk.picture) = real_picture(600, 600);
    let heavy = crate::browser_protocol::unbase64(held(&rig.desk.picture)["data"].as_str().unwrap_or("")).map_or(0, |png| png.len() as u64);
    assert!(heavy > images::MOST_BYTES, "the picture is heavier than the most there is: {heavy}");
    refused(&rig, picture(&frame, json!({ "max_side": 100_000, "max_bytes": 900_000_000 })), "bad_image", "heavier than the most there is");

    assert_eq!(rig.attended.counts().pictures, 0, "nothing that was held back is counted");
    // None of it used the frame up: a picture that is within its bound is still given, twice.
    *held(&rig.desk.picture) = real_picture(64, 48);
    for _ in 0..images::MOST_PER_FRAME {
        let (_, result) = on_the_wire(&rig.whole(picture(&frame, json!({}))));
        assert_eq!(result["content"].as_array().map(Vec::len), Some(2), "{result}");
    }
}

#[test]
fn a_picture_of_exactly_the_weight_and_the_side_allowed_is_given_and_one_more_is_not() {
    let rig = Rig::new();
    *held(&rig.desk.picture) = real_picture(64, 48);
    let weight = crate::browser_protocol::unbase64(held(&rig.desk.picture)["data"].as_str().unwrap_or("")).map_or(0, |png| png.len() as u64);
    let (frame, _) = rig.look();
    let given = |ask: Value| rig.whole(picture(&frame, ask))["content"].as_array().map_or(0, Vec::len);
    assert_eq!(given(json!({ "max_bytes": weight, "max_side": 64 })), 2, "as heavy and as wide as allowed");
    assert_eq!(given(json!({ "max_bytes": weight - 1, "max_side": 64 })), 1, "a byte heavier");
    assert_eq!(given(json!({ "max_bytes": weight, "max_side": 63 })), 1, "a pixel wider");
}

#[test]
fn what_a_picture_leaves_of_itself_in_the_text_is_what_it_is_and_none_of_its_pixels() {
    let said = |ok: bool, evidence: Value| json!({ "ok": ok, "reason": "x", "evidence": evidence });
    let image = json!({ "mime": "image/webp", "width": 2, "height": 1, "bytes": 3, "data": "AAAA" });
    let (told, part) = images::parted(said(true, json!({ "image": image, "kept": "yes" })));
    assert_eq!(part, Some(json!({ "type": "image", "data": "AAAA", "mimeType": "image/webp" })));
    assert_eq!(told["evidence"], json!({ "image": { "mime": "image/webp", "width": 2, "height": 1, "bytes": 3 }, "kept": "yes" }));

    // Where no picture goes on, none of it is left in the text either: not one that failed, not one of a kind that does not go, not one that has no data, and not a word that is no picture.
    for (ok, image) in [
        (false, image.clone()),
        (true, json!({ "mime": "image/svg+xml", "width": 2, "height": 1, "bytes": 3, "data": "AAAA" })),
        (true, json!({ "mime": "image/png", "width": 2, "height": 1, "bytes": 3 })),
        (true, json!({ "mime": "image/png", "width": 2, "height": 1, "bytes": 0, "data": "" })),
        (true, json!("a picture")),
    ] {
        let (told, part) = images::parted(said(ok, json!({ "image": image, "kept": "yes" })));
        assert_eq!(part, None, "{image}");
        assert_eq!(told["evidence"], json!({ "kept": "yes" }), "{image}");
    }
    let (told, part) = images::parted(said(true, json!({})));
    assert_eq!((told["evidence"].clone(), part), (json!({}), None));
}

/// A Thread bound as Codex, with a desk that, the first time it is asked for a picture, does `then` to the adapter as it answers: the Thread that asked changing while a picture is made is
/// what a core that takes its time lets happen. Where it does it is the adapter's own doing and the desk's answer is as it was.
fn meanwhile(then: impl Fn(&Attended, &Host) + Send + Sync + 'static) -> (Arc<Attended>, Arc<Desk>, Host) {
    let desk = Desk::new();
    *held(&desk.picture) = real_picture(64, 48);
    let host = Host { thread: THREAD.into(), lease: LEASE.into(), window: Some(WINDOW.into()), generation: GENERATION.into() };
    let attended = Arc::new(Attended::new());
    let inner = desk.core();
    let weak: Weak<Attended> = Arc::downgrade(&attended);
    let own = host.clone();
    let once = AtomicBool::new(false);
    attended.connect(move |request: &Value| {
        let answer = inner.ask(request);
        if request.get("image").is_some_and(Value::is_object)
            && !once.swap(true, Ordering::SeqCst)
            && let Some(attended) = weak.upgrade()
        {
            then(&*attended, &own);
        }
        answer
    });
    assert!(attended.bind(THREAD, "codex", &initialize(true), Origin::Person).is_ok());
    (attended, desk, host)
}

/// What the Thread looked at: the frame it was given.
fn looked(attended: &Attended, host: &Host) -> String {
    let answer = answer_of(&mcp::call_with(attended, host, &json!({ "op": "preview" })));
    assert_eq!(answer["ok"], true, "{answer}");
    answer["tree"]["frame"].as_str().unwrap_or("").to_string()
}

/// The first ask for a picture of a Thread that `then` changes as it is made: it is refused and nothing of it goes out, and it is not counted.
fn changed_while_made(then: impl Fn(&Attended, &Host) + Send + Sync + 'static) -> (Arc<Attended>, Arc<Desk>, Host) {
    let (attended, desk, host) = meanwhile(then);
    let frame = looked(&attended, &host);
    let (wire, result) = on_the_wire(&mcp::call_with(&attended, &host, &picture(&frame, json!({}))));
    let told = answer_of(&result);
    assert_eq!((told["ok"].clone(), code(&told)), (json!(false), "stale_recipient"), "{told}");
    assert_eq!((result["content"].as_array().map(Vec::len), result["isError"].clone()), (Some(1), json!(true)));
    let made = held(&desk.picture)["data"].as_str().unwrap_or("").to_string();
    assert!(!made.is_empty() && !wire.contains(&made), "no pixel of the picture went to a Thread that was not the one that asked");
    assert_eq!(attended.counts().pictures, 0, "what was not given is not counted");
    assert_eq!(desk.asked("preview").len(), 2, "the look, and the picture that was made while the Thread changed");
    (attended, desk, host)
}

#[test]
fn a_picture_is_not_given_when_its_thread_ended_while_it_was_made() {
    let (attended, _, host) = changed_while_made(|attended, _| attended.unbind(THREAD));
    assert!(attended.capabilities(THREAD).is_none());
    let again = answer_of(&mcp::call_with(&attended, &host, &picture("frame-1", json!({}))));
    assert_eq!(code(&again), "unbound", "a Thread that ended is asked of by nobody: {again}");
}

#[test]
fn a_picture_is_not_given_when_the_agent_of_its_thread_was_switched_while_it_was_made() {
    let (attended, desk, host) = changed_while_made(|attended, _| {
        let bound = attended.bind(THREAD, "claude", &recorded(VendorId::Claude), Origin::Person);
        assert!(bound.is_ok(), "{bound:?}");
    });
    // The Thread that was bound again starts as new: what the other agent looked at is not its own, and it looks before it is pictured for.
    assert_eq!(attended.frames_of(THREAD), 0);
    let old = answer_of(&mcp::call_with(&attended, &host, &picture("frame-1", json!({}))));
    assert_eq!(code(&old), "look_first", "{old}");
    // Safe retry: it looks, and then it is given the picture once.
    let frame = looked(&attended, &host);
    let (_, result) = on_the_wire(&mcp::call_with(&attended, &host, &picture(&frame, json!({}))));
    assert_eq!((result["content"].as_array().map(Vec::len), result["isError"].clone()), (Some(2), json!(false)), "{result}");
    assert_eq!(attended.counts().pictures, 1);
    assert_eq!(desk.asked("preview").len(), 4, "the look, the picture that was held back, the look again and the picture that was given");
}

#[test]
fn a_picture_is_not_given_when_the_window_was_paused_while_it_was_made_and_is_given_once_the_agent_looks_again() {
    let (attended, _, host) = changed_while_made(|attended, host| {
        let paused = answer_of(&mcp::call_with(attended, host, &json!({ "op": "pause" })));
        assert_eq!(paused["ok"], true, "{paused}");
    });
    // What was looked at is not trusted after a pause: the frame of the picture is forgotten, and the agent looks again.
    assert_eq!(attended.frames_of(THREAD), 0);
    let forgotten = answer_of(&mcp::call_with(&attended, &host, &picture("frame-1", json!({}))));
    assert_eq!(code(&forgotten), "look_first", "{forgotten}");
    let frame = looked(&attended, &host);
    let (_, result) = on_the_wire(&mcp::call_with(&attended, &host, &picture(&frame, json!({}))));
    assert_eq!((result["content"].as_array().map(Vec::len), result["isError"].clone()), (Some(2), json!(false)), "{result}");
    assert_eq!(attended.counts().pictures, 1, "the one that was given, and not the one that was held back");
}

#[test]
fn a_picture_that_is_given_to_a_thread_that_did_not_change_is_given_and_counted_for_its_frame() {
    // Another Thread that is bound and let go of while the picture is made is no change of this one: the picture is given.
    let (attended, _, host) = meanwhile(|attended, _| {
        let other = attended.bind("thread-2", "omp", &recorded(VendorId::Omp), Origin::Person);
        assert!(other.is_ok(), "{other:?}");
        attended.unbind("thread-2");
    });
    let frame = looked(&attended, &host);
    let (_, result) = on_the_wire(&mcp::call_with(&attended, &host, &picture(&frame, json!({}))));
    assert_eq!((result["content"].as_array().map(Vec::len), result["isError"].clone()), (Some(2), json!(false)), "{result}");
    assert_eq!(attended.counts().pictures, 1);
    // It was one of the few that the frame is given: so many more, and then no more.
    for _ in 1..images::MOST_PER_FRAME {
        assert_eq!(mcp::call_with(&attended, &host, &picture(&frame, json!({})))["isError"], false);
    }
    assert_eq!(code(&answer_of(&mcp::call_with(&attended, &host, &picture(&frame, json!({}))))), "enough_pictures");
}
