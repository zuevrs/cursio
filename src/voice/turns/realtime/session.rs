//! The local recognizer authorizes a question first. Server VAD can segment
//! that recording, but must never trigger a second answer or take an action.
use super::{Endpoint, Link, RATE};
use serde_json::{Value, json};

pub(super) fn configure(link: &mut Link, endpoint: &Endpoint) -> Option<u64> {
    wait(link, "session.created")?;
    let format = json!({"type":"audio/pcm","rate":RATE});
    let mut output = json!({"format":format});
    if !endpoint.voice.is_empty() { output["voice"] = json!(endpoint.voice) }
    link.send(&json!({"type":"session.update","session":{
        "type":"realtime","output_modalities":["audio"],"instructions":include_str!("../machine/conversation/question.txt").trim(),
        "audio":{"input":{"format":format,"turn_detection":{"type":"server_vad",
            "create_response":false,"interrupt_response":false,"silence_duration_ms":500}},
            "output":output},"tools":[],"tool_choice":"none"
    }}))?;
    accepted(&wait(link, "session.updated")?["session"], endpoint)
}

fn wait(link: &mut Link, expected: &str) -> Option<Value> {
    for _ in 0..32 {
        let event = link.read()?;
        match event["type"].as_str()? {
            name if name == expected => return Some(event),
            "rate_limits.updated" | "conversation.created" => continue,
            _ => return None,
        }
    }
    None
}

fn accepted(session: &Value, endpoint: &Endpoint) -> Option<u64> {
    if session.get("type").is_some_and(|kind| kind != "realtime")
        || session.get("output_modalities").is_some_and(|modes| modes != &json!(["audio"]))
        || session.get("tool_choice").is_some_and(|choice| choice != "none") { return None }
    let detection = &session["audio"]["input"]["turn_detection"];
    if session["model"] != endpoint.model || !session["tools"].as_array()?.is_empty()
        || (!endpoint.voice.is_empty() && session["audio"]["output"]["voice"] != endpoint.voice)
        || detection["type"] != "server_vad" || detection["create_response"] != false
        || detection["interrupt_response"] != false { return None }
    for key in ["input", "output"] {
        let f = &session["audio"][key]["format"];
        if f["type"] != "audio/pcm" || f["rate"] != RATE { return None }
    }
    // Honor the bridge's supported silence interval. Reject an unbounded
    // duration before allocating or sending any recording.
    detection["silence_duration_ms"].as_u64().filter(|ms| (1..=2000).contains(ms))
}

// This session authorizes audio only. Reject tool traffic both before
// generation and while the last buffered samples are playing.
pub(super) fn tool_event(event: &Value) -> bool {
    match event["type"].as_str() {
        Some("conversation.item.added" | "conversation.item.created" | "conversation.item.done"
            | "response.output_item.added" | "response.output_item.done") =>
            matches!(event["item"]["type"].as_str(), Some("function_call" | "function_call_output")),
        Some(kind) => kind.starts_with("response.function_call"),
        _ => false,
    }
}

#[derive(Default)]
struct Boundary {
    item: Option<String>,
    stopped: bool,
    committed: bool,
    last_ms: u64,
    uploaded_ms: u64,
}

impl Boundary {
    fn observe(&mut self, event: &Value, speech_ms: u64) -> Option<bool> {
        if tool_event(event) { return None }
        let kind = event["type"].as_str()?;
        match kind {
            "input_audio_buffer.speech_started" | "input_audio_buffer.speech_stopped"
                | "input_audio_buffer.committed" => {
                let id = event["item_id"].as_str()?;
                if id.is_empty() || id.len() > 256 || self.item.as_deref().is_some_and(|known| known != id) {
                    return None
                }
                match kind {
                    "input_audio_buffer.speech_started" if self.item.is_none() => self.item = Some(id.into()),
                    "input_audio_buffer.speech_stopped" if !self.stopped => {
                        let ms = event["audio_end_ms"].as_u64()?;
                        if ms <= self.last_ms || ms > self.uploaded_ms { return None }
                        self.last_ms = ms;
                        self.stopped = true;
                        self.item = Some(id.into());
                    }
                    "input_audio_buffer.committed" if self.item.is_some() && !self.committed => self.committed = true,
                    _ => return None,
                }
                if self.stopped && self.committed {
                    self.stopped = false;
                    self.committed = false;
                    self.item = None;
                    return Some(self.last_ms >= speech_ms)
                }
            }
            "error" | "session.updated" | "session.created" => return None,
            kind if kind.starts_with("response.") => return None,
            _ => {}
        }
        Some(false)
    }
}

pub(super) fn upload(link: &mut Link, samples: &[i16], last_sound: usize, silence_ms: u64, active: &std::sync::Mutex<super::Active>) -> Option<()> {
    // Preserve pauses inside the question. A final recognizer callback can
    // arrive before the full VAD silence interval, so finish with zeros.
    let mut bytes = Vec::new();
    for block in samples.chunks(RATE / 10) {
        if active.lock().ok()?.canceled { return None }
        bytes.clear();
        bytes.extend(block.iter().flat_map(|x| x.to_le_bytes()));
        link.send(&json!({"type":"input_audio_buffer.append","audio":crate::mcp::base64(&bytes)}))?;
    }
    let silence = crate::mcp::base64(&vec![0; RATE / 5]);
    let padding = silence_ms.div_ceil(100) + 2;
    for _ in 0..padding {
        if active.lock().ok()?.canceled { return None }
        link.send(&json!({"type":"input_audio_buffer.append","audio":silence}))?;
    }
    let uploaded_ms = (samples.len() * 1000).div_ceil(RATE) as u64 + padding * 100;
    let mut boundary = Boundary { uploaded_ms, ..Boundary::default() };
    for _ in 0..512 {
        if boundary.observe(&link.read()?, (last_sound * 1000 / RATE) as u64)? {
            // VAD already committed the item. A manual commit would commit an empty buffer.
            if active.lock().ok()?.canceled { return None }
            return link.send(&json!({"type":"response.create"}))
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_model_or_automatic_generation_rejected_before_upload() {
        let endpoint = Endpoint::new(6101, "local-13", "alto-8").unwrap();
        let data = r#"{"model":"local-13","tools":[],"audio":{
            "input":{"turn_detection":{"type":"server_vad","create_response":false,"interrupt_response":false,
                "silence_duration_ms":500},"format":{"rate":24000,"type":"audio/pcm"}},
            "output":{"voice":"alto-8","format":{"type":"audio/pcm","rate":24000}}}}"#;
        let session: Value = serde_json::from_str(data).unwrap();
        for (key, wrong) in [
            ("type", json!("transcription")), ("output_modalities", json!(["text"])), ("tool_choice", json!("required"))
        ] {
            let mut changed = session.clone();
            changed[key] = wrong;
            assert!(accepted(&changed, &endpoint).is_none());
        }
        assert!(accepted(&session, &endpoint).is_some());
        for (path, replacement) in [
            ("/audio/input/turn_detection/silence_duration_ms", json!(u64::MAX)),
            ("/model", json!("another")), ("/audio/output/voice", json!("default")),
            ("/audio/input/turn_detection/create_response", json!(true)),
            ("/audio/input/turn_detection/interrupt_response", json!(true)),
            ("/audio/input/format/rate", json!(16000)), ("/tools", json!([{"type":"function"}])),
        ] {
            let mut changed = session.clone();
            *changed.pointer_mut(path).unwrap() = replacement;
            assert!(accepted(&changed, &endpoint).is_none());
        }
    }

    #[test]
    fn only_a_matching_final_vad_commit_allows_generation() {
        let mut vad = Boundary { uploaded_ms: 3000, ..Boundary::default() };
        for (wire, expected) in [
            (r#"{"type":"input_audio_buffer.speech_started","item_id":"a"}"#, false),
            (r#"{"type":"input_audio_buffer.speech_stopped","audio_end_ms":740,"item_id":"a"}"#, false),
            (r#"{"type":"input_audio_buffer.committed","item_id":"a"}"#, false),
            (r#"{"type":"conversation.item.added","item":{"id":"a"}}"#, false),
            (r#"{"type":"input_audio_buffer.speech_started","item_id":"b"}"#, false),
            (r#"{"type":"input_audio_buffer.speech_stopped","audio_end_ms":2560,"item_id":"b"}"#, false),
            (r#"{"type":"rate_limits.updated"}"#, false),
            (r#"{"type":"input_audio_buffer.committed","item_id":"b"}"#, true),
        ] {
            assert_eq!(vad.observe(&serde_json::from_str(wire).unwrap(), 2100), Some(expected));
        }
        let commit = json!({"type":"input_audio_buffer.committed","item_id":"b"});
        assert_eq!(vad.observe(&commit, 2100), None);
        let mut fresh = Boundary { uploaded_ms: 3000, ..Boundary::default() };
        assert_eq!(fresh.observe(&commit, 2100), None);
        let mut reordered = Boundary { uploaded_ms: 3000, ..Boundary::default() };
        assert_eq!(reordered.observe(&json!({"type":"input_audio_buffer.speech_started","item_id":"b"}), 2100), Some(false));
        assert_eq!(reordered.observe(&commit, 2100), Some(false));
        assert_eq!(reordered.observe(&json!({"type":"input_audio_buffer.speech_stopped","item_id":"b","audio_end_ms":2360}), 2100), Some(true));
        assert_eq!(fresh.observe(&json!({"type":"response.created"}), 2100), None);
        assert_eq!(fresh.observe(&json!({"type":"conversation.item.done","item":{"type":"function_call_output"}}), 2100), None);
        assert_eq!(fresh.observe(&json!({"type":"input_audio_buffer.speech_stopped","item_id":"x","audio_end_ms":2600}), 2100), Some(false));
        assert_eq!(fresh.observe(&commit, 2100), None);
    }
}
