//! V3 delegates by item identity. Transcripts are a separate stream for
//! interruptions and call controls. They never supply task arguments.
use super::*;
use super::super::live::media::Delivery;
use std::collections::HashSet;

#[derive(Default)]
pub(super) struct Dialogue {
    order: SpokenOrder,
    seen: HashSet<String>,
    paused: bool,
    pub(super) cut: bool,
    speaking: bool,
    before_final: bool,
}

impl Dialogue {
    pub(super) fn silence(&mut self, interrupt: &mut Interrupt, dispatch: &mut assignment::Dispatch,
        next: &mut Option<sequence::Next>, waiting: &mut bool) {
        interrupt.pending.clear();
        *waiting = false;
        dispatch.interrupt();
        *next = None;
        self.order = SpokenOrder::default();
        self.speaking = false;
        self.before_final = false;
    }

    fn item(frame: &Value) -> Option<(&str, &str)> {
        let item = &frame["params"]["item"];
        if frame["method"] != "thread/realtime/itemAdded" || item["type"] != "handoff_request" { return None }
        let id = item["handoff_id"].as_str()?;
        if id.is_empty() || id.contains(char::is_whitespace) || id.contains(char::is_control)
            || item["item_id"] != id { return None }
        Some((id, item["input_transcript"].as_str()?))
    }

    pub(super) fn discard(&mut self, frame: &Value) {
        if let Some((id, _)) = Self::item(frame) { self.seen.insert(id.into()); }
    }

    pub(super) fn interrupts(&mut self, frame: &Value, thread: &str, session: &str, delivery: &mut Delivery) -> bool {
        let p = &frame["params"];
        if p["threadId"] != thread || frame.get("id").is_some() || connection::check_session(frame,session).is_err() { return false }
        match frame["method"].as_str() {
            Some("thread/realtime/itemAdded") if p["item"]["type"] == "input_audio_buffer.speech_started" => {
                let segment = &p["item"]["item_id"];
                segment.is_null() || segment.as_str().is_some_and(|s| delivery.begin(s))
            }
            Some("thread/realtime/transcript/delta") if p["role"] == "user" =>
                !self.speaking && !self.before_final && p["delta"].as_str().is_some_and(|s| !s.trim().is_empty()),
            Some("thread/realtime/transcript/done") if p["role"] == "user" =>
                !self.speaking && !self.before_final && p["text"].as_str().is_some_and(|s| !s.trim().is_empty()),
            _ => false,
        }
    }

    pub(super) fn ends_call(&self, frame: &Value, thread: &str, session: &str) -> bool {
        let p = &frame["params"];
        if p["threadId"] != thread || frame.get("id").is_some() || connection::check_session(frame,session).is_err() { return false }
        let text = match frame["method"].as_str() {
            Some("thread/realtime/transcript/done") if p["role"] == "user" => p["text"].as_str(),
            Some("thread/realtime/item/completed") if p["item"]["type"] == "transcriptSegment"
                && p["item"]["role"] == "user" && [p, &p["item"]].iter().any(|v|
                    v["realtimeSessionId"] == session || v["realtime_session_id"] == session) => p["item"]["text"].as_str(),
            Some("thread/realtime/itemAdded") => return Self::item(frame).is_some_and(|(_, line)| spoken_hang_up(line)),
            _ => None,
        };
        text.is_some_and(|text| if text.trim().is_empty() {
            !self.order.overflow && spoken_hang_up(&self.order.words)
        } else { spoken_hang_up(text) })
    }

    // One Dialogue and one owner per connection. A new window grant cannot
    // reuse an id seen before consent or while muted.
    pub(super) fn observe(&mut self, frame: &Value, thread: &str, session: &str,
        dispatch: &mut assignment::Dispatch, next: &mut Option<sequence::Next>, press: &Option<WindowPress>) -> Option<(String, bool)> {
        let p = &frame["params"];
        if p["threadId"] != thread || frame.get("id").is_some() || connection::check_session(frame,session).is_err() { return None }
        let (line, delegated) = if let Some((id, text)) = Self::item(frame) {
            if !self.seen.insert(id.into()) { return None }
            self.before_final = true;
            (text.to_owned(), true)
        } else {
            if frame["method"] == "thread/realtime/transcript/delta" && p["role"] == "user" { self.speaking = true; }
            let line = self.order.complete(frame, thread, session)?;
            self.speaking = false;
            self.before_final = false;
            (line, false)
        };
        if let Some(command) = control::control(&line) {
            match command {
                control::Control::Pause => self.paused = true,
                control::Control::Resume => self.paused = false,
                control::Control::Cancel => {}
            }
            self.cut = true;
            dispatch.interrupt();
            *next = None;
            return None
        }
        if self.paused || spoken_hang_up(&line) { return None }
        if !delegated && press.is_some() && matches!(line.trim().trim_end_matches(['.', '!']).to_lowercase().as_str(),
            "repeat the result" | "read the result again" | "повтори результат" | "озвучь результат ещё раз") {
            dispatch.repeat();
            return None
        }
        // The server already owns a Thread delegation. Only a separate window
        // grant has a client-side recipient. Audio-only has neither.
        (delegated && press.is_some() && intent::eligible(&line)).then_some((line, true))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn delta(text: &str) -> Value {
        json!({"method":"thread/realtime/transcript/delta","params":{"threadId":"t","role":"user","delta":text}})
    }
    fn done(text: &str) -> Value {
        json!({"method":"thread/realtime/transcript/done","params":{"threadId":"t","role":"user","text":text}})
    }

    #[test]
    fn hang_up_is_a_session_control_even_on_an_audio_only_call() {
        let mut d = Dialogue::default();
        let mut dispatch = assignment::Dispatch::default();
        let mut farewell = done("Пока!");
        farewell["params"]["role"] = json!("assistant");
        assert!(!d.ends_call(&farewell, "t", "s"));
        assert!(!d.ends_call(&done("Please explain how to end the call"), "t", "s"));
        assert!(!d.ends_call(&done("End call"), "other", "s"));
        let mut stale = done("End call");
        stale["params"]["realtimeSessionId"] = json!("yesterday");
        assert!(!d.ends_call(&stale, "t", "s"));
        assert!(d.ends_call(&done("Конец связи!"), "t", "s"));
        let mut final_only = done("ЗАВЕРШАЙ!");
        final_only["params"]["language"] = json!("en");
        assert!(d.ends_call(&final_only, "t", "s"));
        final_only["params"]["role"] = json!("assistant");
        assert!(!d.ends_call(&final_only, "t", "s"));
        let segment = json!({"method":"thread/realtime/item/completed","params":{"threadId":"t","realtimeSessionId":"s",
            "item":{"type":"transcriptSegment","role":"user","text":"Close call."}}});
        assert!(d.ends_call(&segment, "t", "s"));
        assert!(!d.ends_call(&segment, "t", "other"));
        let item = json!({"method":"thread/realtime/item/completed","params":{"threadId":"t","item":{
            "type":"transcriptSegment","role":"user","text":"Hang up","realtimeSessionId":"s"}}});
        assert!(d.ends_call(&item, "t", "s"));
        assert!(!d.ends_call(&item, "t", "retired"));
        for frame in [delta("Конец "), delta("связи")] {
            assert!(!d.ends_call(&frame, "t", "s"));
            assert!(d.observe(&frame, "t", "s", &mut dispatch, &mut None, &None).is_none());
        }
        assert!(d.ends_call(&done(""), "t", "s"));
        assert!(!d.ends_call(&farewell, "t", "s"));
        assert!(!d.ends_call(&done("Конец связи в примере"), "t", "s"));
    }
}
