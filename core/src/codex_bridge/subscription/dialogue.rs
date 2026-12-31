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
    pub(super) stop_share: bool,
    pub(super) attached: bool,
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

    fn segment<'a>(p: &'a Value, session: &str) -> Option<&'a str> {
        let item = &p["item"];
        if item["type"] != "transcriptSegment" || item["role"] != "user"
            || ![p, item].iter().any(|v| v["realtimeSessionId"] == session || v["realtime_session_id"] == session) {
            return None;
        }
        item["text"].as_str()
    }

    // A grant can arrive mid-phrase. Only cancellation may cross that
    // boundary, never a request to resume, repeat or start work.
    pub(super) fn stops(&self, frame: &Value, session: &str) -> bool {
        let p = &frame["params"];
        let line = match frame["method"].as_str() {
            Some("thread/realtime/transcript/done") if p["role"] == "user" => p["text"].as_str(),
            Some("thread/realtime/item/completed") => Self::segment(p, session),
            Some("thread/realtime/itemAdded") => Self::item(frame).map(|(_, line)| line),
            _ => None,
        };
        line.is_some_and(|s| hang_up::enough(s) || control::control(s) == Some(control::Control::Cancel))
    }

    fn goodbye(&self, line: &str) -> bool {
        if self.attached { hang_up::ends(line, true) } else { spoken_hang_up(line) }
    }

    pub(super) fn ends_call(&self, frame: &Value, thread: &str, session: &str) -> bool {
        let p = &frame["params"];
        if p["threadId"] != thread || frame.get("id").is_some() || connection::check_session(frame,session).is_err() { return false }
        let text = match frame["method"].as_str() {
            Some("thread/realtime/transcript/done") if p["role"] == "user" => p["text"].as_str(),
            Some("thread/realtime/item/completed") => Self::segment(p, session),
            Some("thread/realtime/itemAdded") => return Self::item(frame).is_some_and(|(_, line)| self.goodbye(line)),
            _ => None,
        };
        text.is_some_and(|text| if text.trim().is_empty() {
            !self.order.overflow && self.goodbye(&self.order.words)
        } else { self.goodbye(text) })
    }

    // One Dialogue and one owner per connection. A new window grant cannot
    // reuse an id seen before consent or while muted.
    pub(super) fn observe(&mut self, frame: &Value, thread: &str, session: &str,
        dispatch: &mut assignment::Dispatch, next: &mut Option<sequence::Next>, press: &Option<WindowPress>) -> Option<(String, bool)> {
        let p = &frame["params"];
        if p["threadId"] != thread || frame.get("id").is_some() || connection::check_session(frame,session).is_err() { return None }
        let (line, delegated) = if let Some((id, text)) = Self::item(frame) {
            // Cancellation is safe even if a repeated item arrives with a
            // corrected transcript. A duplicate can never resume or run work.
            if !self.seen.insert(id.into()) && control::control(text) != Some(control::Control::Cancel) { return None }
            self.before_final = true;
            (text.to_owned(), true)
        } else {
            if frame["method"] == "thread/realtime/transcript/delta" && p["role"] == "user" { self.speaking = true; }
            let line = if frame["method"] == "thread/realtime/item/completed" {
                let text = Self::segment(p, session)?;
                let pending = std::mem::take(&mut self.order);
                if text.trim().is_empty() { (!pending.overflow).then_some(pending.words)? } else { text.to_owned() }
            } else {
                self.order.complete(frame, thread, session)?
            };
            self.speaking = false;
            self.before_final = false;
            (line, false)
        };
        if hang_up::enough(&line) {
            self.stop_share = true;
            self.cut = true;
            dispatch.interrupt();
            *next = None;
            return None
        }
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
        let attached = self.attached || press.is_some();
        if !delegated && attached && matches!(line.trim().trim_end_matches(['.', '!']).to_lowercase().as_str(),
            "repeat the result" | "read the result again" | "повтори результат" | "озвучь результат ещё раз") {
            dispatch.repeat();
            return None
        }
        // The server already owns a Thread delegation. Only a separate window
        // grant has a client-side recipient. Audio-only has neither.
        (delegated && attached && intent::eligible(&line)).then_some((line, true))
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

    fn handoff(id: &str, text: &str) -> Value {
        json!({"method":"thread/realtime/itemAdded","params":{"threadId":"t","realtimeSessionId":"s",
            "item":{"type":"handoff_request","item_id":id,"handoff_id":id,"input_transcript":text}}})
    }

    #[test]
    fn final_and_handoff_in_either_order_execute_once_by_id_only() {
        let window = Some(WindowPress { task: None, used: vec![], parse: |_| None, apply: Box::new(|_, _| unreachable!()) });
        let mut d = Dialogue::default();
        let mut dispatch = assignment::Dispatch::default();
        let mut observe = |frame: Value| d.observe(&frame, "t", "s", &mut dispatch, &mut None, &window);
        let line = "Создай файл \"notes.txt\". Проверь, почему падает тест?";
        assert!(observe(done(line)).is_none());
        let mut stale = handoff("first", line);
        stale["params"]["realtimeSessionId"] = json!("old");
        assert!(observe(stale).is_none());
        assert_eq!(observe(handoff("first", line)), Some((line.into(), true)));
        assert!(observe(handoff("first", "Different task")).is_none());
        assert_eq!(observe(handoff("second", line)), Some((line.into(), true)));
        assert!(observe(done("Создай файл notes.txt!")).is_none());
        assert!(observe(handoff("second", line)).is_none());
        let mut conflict = handoff("third", line);
        conflict["params"]["item"]["item_id"] = json!("other");
        assert!(observe(conflict).is_none());
    }

    #[test]
    fn stop_without_deltas_cancels_pending_work_on_either_completion_envelope() {
        let segment = json!({"method":"thread/realtime/item/completed","params":{"threadId":"t","realtimeSessionId":"s",
            "item":{"type":"transcriptSegment","role":"user","text":"stop"}}});
        for frame in [done("Stop!"), segment, handoff("h", "stop")] {
            let (send, inbox) = mpsc::sync_channel(1);
            let window = Some(WindowPress { task: Some(send), used: vec![], parse: |_| None, apply: Box::new(|_, _| unreachable!()) });
            let mut d = Dialogue::default();
            let mut dispatch = assignment::Dispatch::default();
            d.discard(&handoff("h", "Already handled"));
            assert!(dispatch.route("Open", window.as_ref(), true));
            let request = inbox.try_recv().unwrap();
            assert!(d.observe(&frame, "t", "s", &mut dispatch, &mut None, &window).is_none());
            assert!(d.cut && !dispatch.busy() && !request.current(Instant::now()));
            for command in ["положи трубку", "hang up"] {
                assert!(d.ends_call(&done(command), "t", "s"));
                assert!(d.ends_call(&handoff("h", command), "t", "s"));
            }
        }
    }

    #[test]
    fn an_attached_window_gets_the_short_stop_and_an_explicit_goodbye_ends_audio() {
        let mut d = Dialogue { attached: true, ..Default::default() };
        let mut dispatch = assignment::Dispatch::default();
        for frame in [done("Хватит!"), handoff("h", "хватит")] {
            assert!(d.stops(&frame, "s"));
            assert!(!d.ends_call(&frame, "t", "s"));
            assert!(d.observe(&frame, "t", "s", &mut dispatch, &mut None, &None).is_none());
            assert!(std::mem::take(&mut d.stop_share) && std::mem::take(&mut d.cut));
        }
        assert!(!d.stops(&done("don't stop"), "s"));
        assert!(d.ends_call(&done("отбой"), "t", "s"));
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
