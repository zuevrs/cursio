//! One authorized question per socket. No audio from another item can join this stream.
use super::{Packet, RATE};
use serde_json::{Value, json};
use std::sync::mpsc::SyncSender;

#[derive(Default)]
pub(super) struct Stream {
    response: Option<String>,
    seen: std::collections::HashSet<String>,
    declared: Option<String>,
    item: Option<String>,
    content: u64,
    frames: super::pcm::Frames,
    bytes: usize,
    audio_done: bool,
    transcript: Option<String>,
    complete: bool,
    interrupted: bool,
}

fn identifier(value: &Value) -> Option<&str> {
    value.as_str().filter(|s| !s.is_empty() && s.len() <= 256 && !s.chars().any(char::is_control))
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Terminal {
    Cut,
    Failed,
}

fn terminal(event: &Value) -> Option<Terminal> {
    let status = match event["type"].as_str()? {
        "response.cancelled" | "response.canceled" => return Some(Terminal::Cut),
        "response.failed" | "response.incomplete" => return Some(Terminal::Failed),
        "response.done" => &event["response"]["status"],
        "response.output_item.done" => event["item"].get("status")?,
        _ => return None,
    };
    match status.as_str() {
        Some("completed") => None,
        Some("cancelled" | "canceled") => Some(Terminal::Cut),
        _ => Some(Terminal::Failed),
    }
}

impl Stream {
    pub(super) fn audio_bytes(&self) -> usize {
        self.bytes
    }

    fn match_part(&mut self, event: &Value) -> Option<()> {
        if identifier(&event["response_id"])? != self.response.as_deref()? { return None }
        let item = identifier(&event["item_id"])?;
        if self.declared.as_deref().is_some_and(|id| id != item) { return None }
        let content = event["content_index"].as_u64()?;
        if self.item.is_none() {
            self.item = Some(item.to_owned());
            self.content = content;
        }
        (self.item.as_deref() == Some(item) && content == self.content).then_some(())
    }

    // Ignore only an unambiguous terminal event of another response. A
    // contradictory pair of IDs cannot override a stop on this socket.
    fn foreign_response(&self, event: &Value) -> bool {
        let Some(current) = self.response.as_deref() else { return false };
        let nested = event["response"].get("id");
        let flat = event.get("response_id");
        let Some(old) = nested.or(flat).and_then(identifier) else { return false };
        old != current && [nested, flat].into_iter().flatten().all(|id| identifier(id) == Some(old))
    }

    // Failure can race local playback even after both producers finished.
    // It is a provider error, not a user interruption.
    pub(super) fn failed(&self, event: &Value) -> bool {
        event["type"] == "error"
            || (terminal(event) == Some(Terminal::Failed) && !self.foreign_response(event))
    }

    // Check terminal events before replay suppression. A reused event ID must
    // never turn a stop into permission to continue playing buffered sound.
    pub(super) fn cuts_output(&self, event: &Value) -> bool {
        match event["type"].as_str() {
            Some("input_audio_buffer.speech_started" | "output_audio_buffer.cleared") => true,
            Some("conversation.item.truncated" | "conversation.item.deleted") => {
                self.item.as_deref().or(self.declared.as_deref()).is_some_and(|current| {
                    identifier(&event["item_id"]).is_none_or(|id| id == current)
                })
            }
            // One local authorization bought one response. A replacement
            // retires the old audio but cannot authorize a second player.
            Some("response.created") => self.response.is_some()
                && identifier(&event["response"]["id"]).is_some_and(|id| Some(id) != self.response.as_deref()),
            _ if terminal(event) == Some(Terminal::Cut) => !self.foreign_response(event),
            _ => super::session::tool_event(event),
        }
    }

    pub(super) fn stop_playback(&mut self, event: &Value) -> bool {
        if !self.cuts_output(event) { return false }
        // The bridge already edited this item. A second truncate could
        // target a deleted item or move the cut beyond the server boundary.
        if matches!(event["type"].as_str(), Some("conversation.item.truncated" | "conversation.item.deleted"))
            && identifier(&event["item_id"]).is_some()
        {
            self.item = None;
        }
        true
    }

    // Only PCM and the matching final transcript can cross the worker boundary.
    pub(super) fn receive(&mut self, event: &Value, send: &SyncSender<Packet>) -> Option<bool> {
        if self.interrupted || self.complete && self.audio_done || self.cuts_output(event) || self.failed(event) { return None }
        let kind = event["type"].as_str()?;
        // A stale terminal must not consume this generation's replay ID.
        if terminal(event).is_some() { return Some(false) }
        // An event may be replayed by a local relay. Equal PCM from two
        // different events is legitimate and must not be deduplicated.
        if kind.starts_with("response.") && let Some(id) = event.get("event_id")
            && !self.seen.insert(identifier(id)?.into()) { return Some(false) }
        match kind {
            "response.created" if self.response.is_none() => {
                if event["response"].get("status").is_some_and(|s| s != "in_progress") { return None }
                self.response = Some(identifier(&event["response"]["id"])?.into());
            }
            "response.output_audio.delta" | "response.audio.delta" => {
                self.match_part(event)?;
                if self.audio_done { return None }
                let encoded = event["delta"].as_str()?;
                if encoded.len() > (RATE * 30 - self.bytes).div_ceil(3) * 4 { return None }
                let data = super::pcm::decode(encoded)?;
                self.bytes += data.len();
                if self.bytes > RATE * 30 { return None }
                if let Some(frames) = self.frames.accept(data) {
                    send.send(Packet::Audio(frames)).ok()?;
                }
            }
            "response.output_audio.done" | "response.audio.done" => {
                self.match_part(event)?;
                if self.bytes == 0 || self.bytes % 2 != 0 { return None }
                self.audio_done = true;
                return Some(self.complete)
            }
            "response.output_audio_transcript.delta" | "response.audio_transcript.delta" => {
                self.match_part(event)?;
                // A partial transcript is not evidence that these words were heard.
                if event["delta"].as_str()?.len() > 16384 { return None }
            }
            "response.output_audio_transcript.done" | "response.audio_transcript.done" => {
                self.match_part(event)?;
                let words = event["transcript"].as_str()?;
                if words.len() > 16384 || self.transcript.as_deref().is_some_and(|s| s != words) { return None }
                self.transcript = Some(words.into());
            }
            "response.done" => {
                let r = &event["response"];
                if self.complete || self.bytes == 0 || identifier(&r["id"])? != self.response.as_deref()?
                    || r["status"] != "completed" { return None }
                // Some bridges send the complete transcript only with the final item.
                if let Some(output) = r.get("output") {
                    let items = output.as_array()?;
                    if items.len() != 1 || items[0]["id"].as_str()? != self.item.as_deref()?
                        || items[0]["type"] != "message" || items[0]["role"] != "assistant" { return None }
                    let part = items[0]["content"].as_array()?.get(usize::try_from(self.content).ok()?)?;
                    if !matches!(part["type"].as_str()?, "audio" | "output_audio") { return None }
                    if let Some(words) = part["transcript"].as_str() {
                        if words.len() > 16384 || self.transcript.as_deref().is_some_and(|s| s != words) { return None }
                        self.transcript = Some(words.into());
                    }
                }
                // Metadata and the PCM producer may drain on different queues.
                // Neither terminal alone proves the other queue has ended.
                self.complete = true;
                return Some(self.audio_done)
            }
            "response.output_item.added" | "response.output_item.done" => {
                if identifier(&event["response_id"])? != self.response.as_deref()?
                    || event["item"]["type"] != "message" || event["item"]["role"] != "assistant" { return None }
                let id = identifier(&event["item"]["id"])?;
                if self.item.as_deref().is_some_and(|known| known != id)
                    || self.declared.as_deref().is_some_and(|known| known != id) { return None }
                self.declared = Some(id.into());
            }
            "session.updated" | "session.created" | "response.created" => return None,
            _ => {}
        }
        Some(false)
    }

    pub(super) fn answer(&self) -> String {
        super::super::clean::speakable(self.transcript.as_deref().unwrap_or_default(), 360).text
    }

    pub(super) fn interrupt(&mut self, played_ms: usize, mut send: impl FnMut(Value)) {
        if self.interrupted { return }
        self.interrupted = true;
        if !self.complete {
            // A cancellation can beat response.created. This socket owns
            // exactly one generation, so the unqualified cancel is local.
            let mut cancel = json!({"type":"response.cancel"});
            if let Some(id) = &self.response { cancel["response_id"] = json!(id); }
            send(cancel);
        }
        if let Some(item) = &self.item && self.bytes > 0 {
            send(json!({"type":"conversation.item.truncate","item_id":item,"content_index":self.content,
                "audio_end_ms":played_ms.min(self.bytes * 500 / RATE)}));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn parse(raw: &str) -> Value {
        serde_json::from_str(raw).unwrap()
    }

    #[test]
    fn cancellation_beats_replay_and_is_scoped_to_the_open_generation() {
        let (tx, rx) = mpsc::sync_channel(3);
        let mut old = Stream::default();
        let mut fresh = Stream::default();
        let created = |id| json!({"type":"response.created","response":{"id":id},"event_id":"open"});
        old.receive(&created("old"), &tx).unwrap();
        fresh.receive(&created("fresh"), &tx).unwrap();
        assert!(old.cuts_output(&created("replacement")));
        assert!(!fresh.cuts_output(&created("fresh")));
        for stop in [
            json!({"type":"response.cancelled","event_id":"open","response_id":"old"}),
            json!({"type":"response.canceled","response":{"id":"old"}}),
            json!({"type":"response.done","response":{"id":"old","status":"cancelled"}}),
        ] {
            assert!(old.cuts_output(&stop));
            assert!(!fresh.cuts_output(&stop));
            assert_eq!(old.receive(&stop, &tx), None);
            assert_eq!(fresh.receive(&stop, &tx), Some(false));
        }
        for ambiguous in [
            json!({"type":"response.cancelled","response_id":"old","response":{"id":"fresh"}}),
            json!({"type":"response.cancelled","response_id":null}),
            json!({"type":"response.cancelled"}),
        ] {
            assert!(fresh.cuts_output(&ambiguous));
        }
        old.interrupt(0, |_| {});
        let mut delta = json!({"type":"response.audio.delta","response_id":"old","item_id":"part","content_index":0,"delta":"CAk="});
        assert_eq!(old.receive(&delta, &tx), None);
        assert!(rx.try_recv().is_err());
        delta["response_id"] = json!("fresh");
        assert_eq!(fresh.receive(&delta, &tx), Some(false));
        assert!(matches!(rx.try_recv(), Ok(Packet::Audio(bytes)) if bytes == [8, 9]));
        assert!(fresh.cuts_output(&json!({"type":"input_audio_buffer.speech_started"})));
    }

    #[test]
    fn failure_precedes_replay_filtering_and_invalidates_buffered_output() {
        let (tx, rx) = mpsc::sync_channel(1);
        let mut stream = Stream::default();
        let open = json!({"type":"response.created","response":{"id":"current"},"event_id":"shared"});
        stream.receive(&open, &tx).unwrap();
        let mut fault = json!({"type":"response.failed","response_id":"previous","event_id":"chunk"});
        assert_eq!(stream.receive(&fault, &tx), Some(false));
        let chunk = json!({"type":"response.audio.delta","response_id":"current","item_id":"part",
            "content_index":0,"delta":"BAU=","event_id":"chunk"});
        assert_eq!(stream.receive(&chunk, &tx), Some(false));
        assert!(matches!(rx.try_recv(), Ok(Packet::Audio(_))));
        fault["response_id"] = json!("current");
        assert_eq!(stream.receive(&fault, &tx), None);
        fault["response_id"] = json!("previous");
        fault["response"] = json!({"id":"current"});
        assert_eq!(stream.receive(&fault, &tx), None);
        for status in ["failed", "incomplete"] {
            let done = json!({"type":"response.done","response":{"id":"current","status":status},"event_id":"shared"});
            assert!(stream.failed(&done));
            assert!(!stream.cuts_output(&done));
            assert_eq!(stream.receive(&done, &tx), None);
        }
    }

    #[test]
    fn interrupted_tool_items_cut_queued_playback_even_after_both_terminals() {
        let (tx, rx) = mpsc::sync_channel(1);
        let mut state = Stream::default();
        for event in [
            json!({"type":"response.created","response":{"id":"r"}}),
            json!({"type":"response.output_audio.delta","response_id":"r","item_id":"i","content_index":0,"delta":"AQI="}),
            json!({"type":"response.output_audio.done","response_id":"r","item_id":"i","content_index":0}),
            json!({"type":"response.done","response":{"id":"r","status":"completed"}}),
        ] {
            state.receive(&event, &tx).unwrap();
        }
        assert!(matches!(rx.try_recv(), Ok(Packet::Audio(_))));
        for fault in [
            json!({"type":"response.failed","response_id":"r"}),
            json!({"type":"response.output_item.done","response_id":"r","item":{"status":"incomplete"}}),
            json!({"type":"response.done","response":{"id":"r","status":"failed"}}),
        ] {
            assert!(state.failed(&fault));
        }
        assert!(!state.cuts_output(&json!({"type":"conversation.item.done","item":{"type":"message"}})));
        for kind in ["function_call", "function_call_output"] {
            assert!(state.cuts_output(&json!({"type":"conversation.item.done","item":{"type":kind,"status":"incomplete"}})));
        }
    }

    #[test]
    fn remote_edits_retire_only_the_buffered_item_even_after_generation() {
        let (tx, rx) = mpsc::sync_channel(2);
        let mut stream = Stream::default();
        for event in [
            json!({"type":"response.created","response":{"id":"gen"}}),
            json!({"type":"response.audio.delta","response_id":"gen","item_id":"spoken","content_index":0,"delta":"AQI="}),
            json!({"type":"response.audio.done","response_id":"gen","item_id":"spoken","content_index":0}),
        ] {
            assert_eq!(stream.receive(&event, &tx), Some(false));
        }
        assert_eq!(stream.receive(&json!({"type":"response.done","response":{"id":"gen","status":"completed"}}), &tx), Some(true));
        assert!(matches!(rx.try_recv(), Ok(Packet::Audio(_))));
        for kind in ["conversation.item.truncated", "conversation.item.deleted"] {
            assert!(!stream.cuts_output(&json!({"type":kind,"item_id":"previous"})));
            assert!(stream.cuts_output(&json!({"type":kind,"item_id":"spoken"})));
            assert!(stream.cuts_output(&json!({"type":kind,"item_id":null})));
        }
        assert!(stream.cuts_output(&json!({"type":"output_audio_buffer.cleared"})));
        assert!(stream.stop_playback(&json!({"type":"conversation.item.truncated","item_id":"spoken"})));
        let mut sent = Vec::new();
        stream.interrupt(0, |event| sent.push(event));
        assert!(sent.is_empty());
    }

    #[test]
    fn completion_metadata_can_arrive_before_the_last_pcm_packet() {
        let (tx, rx) = mpsc::sync_channel(2);
        let mut state = Stream::default();
        for raw in [
            r#"{"type":"response.created","response":{"id":"a1"}}"#,
            r#"{"type":"response.audio.delta","response_id":"a1","item_id":"part","content_index":0,"delta":"Ag=="}"#,
            r#"{"type":"response.done","response":{"id":"a1","status":"completed"}}"#,
            r#"{"type":"rate_limits.updated"}"#,
            r#"{"type":"response.audio.delta","response_id":"a1","item_id":"part","content_index":0,"delta":"QA=="}"#,
        ] {
            assert_eq!(state.receive(&parse(raw), &tx), Some(false));
        }
        let end = parse(r#"{"type":"response.audio.done","response_id":"a1","item_id":"part","content_index":0}"#);
        assert_eq!(state.receive(&end, &tx), Some(true));
        // Two single bytes produce one playable sample, even across response.done.
        let Ok(Packet::Audio(data)) = rx.try_recv() else { panic!("missing sample") };
        assert_eq!(data, [2, 64]);
        assert!(rx.try_recv().is_err());
    }

    #[test]
    fn replay_is_distinct_from_repeated_sound_and_only_a_final_transcript_is_remembered() {
        let (tx, rx) = mpsc::sync_channel(3);
        let mut s = Stream::default();
        for raw in [
            r#"{"type":"response.created","response":{"id":"a"}}"#,
            r#"{"type":"response.output_item.added","response_id":"a","item":{"role":"assistant","type":"message","id":"j"}}"#,
            r#"{"type":"response.output_audio.delta","event_id":"e1","response_id":"a","item_id":"j","content_index":0,"delta":"AwQ="}"#,
            r#"{"type":"response.output_audio_transcript.delta","response_id":"a","item_id":"j","content_index":0,"delta":"partial"}"#,
            r#"{"type":"response.output_audio.delta","event_id":"e1","response_id":"a","item_id":"j","content_index":0,"delta":"AwQ="}"#,
            r#"{"type":"response.output_audio.delta","event_id":"e2","response_id":"a","item_id":"j","content_index":0,"delta":"AwQ="}"#,
            r#"{"type":"response.output_audio.done","response_id":"a","item_id":"j","content_index":0}"#,
        ] {
            assert_eq!(s.receive(&parse(raw), &tx), Some(false));
        }
        assert!(s.answer().is_empty());
        assert_eq!(rx.try_iter().count(), 2);
        let final_event = parse(r#"{"type":"response.done","response":{"id":"a","status":"completed","output":[
            {"id":"j","type":"message","role":"assistant","content":[{"type":"audio","transcript":"Late final."}]}]}}"#);
        assert_eq!(s.receive(&final_event, &tx), Some(true));
        assert_eq!(s.answer(), final_event["response"]["output"][0]["content"][0]["transcript"]);
    }

    #[test]
    fn cancel_while_waiting_for_created_is_scoped_to_the_current_socket() {
        let mut sent = Vec::new();
        Stream::default().interrupt(0, |event| sent.push(event));
        assert_eq!(sent, [json!({"type":"response.cancel"})]);
    }

    #[test]
    fn intermediate_messages_and_delayed_delivery_are_not_completion() {
        let (tx, rx) = mpsc::sync_channel(4);
        let mut state = Stream::default();
        for raw in [
            r#"{"type":"response.created","response":{"id":"a7"}}"#,
            r#"{"type":"rate_limits.updated","rate_limits":[]}"#,
            r#"{"type":"response.output_audio_transcript.delta","response_id":"a7","item_id":"i3","content_index":0,"delta":"Morning"}"#,
            r#"{"type":"response.output_audio.delta","item_id":"i3","content_index":0,"response_id":"a7","delta":"Dw=="}"#,
            r#"{"type":"conversation.item.done","item":{"id":"other"}}"#,
            r#"{"type":"response.output_audio.delta","item_id":"i3","content_index":0,"response_id":"a7","delta":"BAMH"}"#,
            r#"{"type":"response.output_audio.done","response_id":"a7","item_id":"i3","content_index":0}"#,
            r#"{"type":"response.output_audio_transcript.done","response_id":"a7","item_id":"i3","content_index":0,"transcript":"Morning mist."}"#,
        ] {
            assert_eq!(state.receive(&parse(raw), &tx), Some(false));
        }
        let done = parse(r#"{"type":"response.done","response":{"status":"completed","id":"a7"}}"#);
        assert_eq!(state.receive(&done, &tx), Some(true));
        assert_eq!(state.answer(), "Morning mist.");
        assert_eq!(state.receive(&done, &tx), None);
        let mut heard = Vec::new();
        for packet in rx.try_iter() {
            if let Packet::Audio(bytes) = packet { heard.extend(bytes) }
        }
        assert_eq!(heard, [15, 4, 3, 7]);
    }

    #[test]
    fn events_from_a_different_answer_or_after_a_terminal_boundary_cannot_be_played() {
        let created = parse(r#"{"type":"response.created","response":{"id":"g"}}"#);
        let pcm = parse(r#"{"type":"response.output_audio.delta","item_id":"p","content_index":1,"response_id":"g","delta":"AQI="}"#);
        let (tx, rx) = mpsc::sync_channel(2);
        assert!(Stream::default().receive(&pcm, &tx).is_none());
        for raw in [
            r#"{"type":"response.output_audio.delta","response_id":"other","item_id":"p","content_index":1,"delta":"AQI="}"#,
            r#"{"type":"response.output_audio.delta","response_id":"g","item_id":"z","content_index":1,"delta":"AQI="}"#,
            r#"{"type":"response.output_audio.delta","response_id":"g","item_id":"p","content_index":0,"delta":"AQI="}"#,
            r#"{"type":"response.output_audio.delta","response_id":"g","item_id":"p","content_index":1,"delta":"A=QI"}"#,
            r#"{"type":"response.done","response":{"id":"g","status":"incomplete"}}"#,
            r#"{"type":"response.done","response":{"id":"other","status":"completed"}}"#,
            r#"{"type":"response.cancelled","response_id":"g"}"#,
            r#"{"type":"response.output_item.added","response_id":"g","item":{"type":"function_call"}}"#,
            r#"{"type":"error","error":{"code":"server_error"}}"#,
        ] {
            let mut s = Stream::default();
            assert_eq!(s.receive(&created, &tx), Some(false));
            assert_eq!(s.receive(&pcm, &tx), Some(false));
            assert!(matches!(rx.try_recv(), Ok(Packet::Audio(_))));
            assert_eq!(s.receive(&parse(raw), &tx), None);
            assert!(rx.try_recv().is_err());
        }
    }

    #[test]
    fn generation_and_local_playback_have_independent_endpoints() {
        let (tx, rx) = mpsc::sync_channel(1);
        let mut s = Stream::default();
        s.receive(&parse(r#"{"type":"response.created","response":{"id":"r8"}}"#), &tx).unwrap();
        let delta = crate::mcp::base64(&vec![128; RATE]);
        s.receive(&json!({"type":"response.audio.delta","response_id":"r8","item_id":"it","content_index":2,"delta":delta}), &tx).unwrap();
        assert!(rx.try_recv().is_ok());
        let mut sent = Vec::new();
        s.interrupt(137, |event| sent.push(event));
        assert_eq!(sent[0], json!({"type":"response.cancel","response_id":"r8"}));
        assert_eq!(sent[1], json!({"type":"conversation.item.truncate","item_id":"it","content_index":2,"audio_end_ms":137}));
        let end = parse(r#"{"type":"response.audio.done","response_id":"r8","item_id":"it","content_index":2}"#);
        assert_eq!(s.receive(&end, &tx), None);
        s.interrupt(400, |event| sent.push(event));
        assert_eq!(sent.len(), 2);
        assert!(s.receive(&json!({"type":"response.audio.delta","response_id":"r8","item_id":"it","content_index":2,"delta":"AQI="}), &tx).is_none());
        let mut drained = Stream::default();
        drained.receive(&parse(r#"{"type":"response.created","response":{"id":"r9"}}"#), &tx).unwrap();
        drained.receive(&parse(r#"{"type":"response.audio.delta","response_id":"r9","item_id":"other","content_index":0,"delta":"AAE="}"#), &tx).unwrap();
        drained.receive(&parse(r#"{"type":"response.audio.done","response_id":"r9","item_id":"other","content_index":0}"#), &tx).unwrap();
        assert_eq!(drained.receive(&parse(r#"{"type":"response.done","response":{"id":"r9","status":"completed"}}"#), &tx), Some(true));
        sent.clear();
        drained.interrupt(900, |event| sent.push(event));
        assert_eq!(sent, [json!({"type":"conversation.item.truncate","item_id":"other","content_index":0,"audio_end_ms":0})]);
    }
}
