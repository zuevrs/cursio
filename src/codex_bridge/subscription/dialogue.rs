//! V3 transcript notifications have no turn id. Match delegation against the
//! latest live utterance only. Never execute the model's function arguments.
use super::*;
use std::collections::HashSet;

#[derive(Default)]
pub(super) struct Dialogue {
    order: SpokenOrder,
    final_line: Option<String>,
    delegation: Option<String>,
    seen: HashSet<String>,
    consumed: bool,
}

fn comparable(line: &str) -> String {
    line.trim().trim_end_matches(['.', '!']).to_lowercase()
}

impl Dialogue {
    pub(super) fn retire(&mut self) {
        self.order = SpokenOrder::default();
        self.final_line = None;
        self.delegation = None;
        self.consumed = true;
    }

    pub(super) fn observe(&mut self, frame: &Value, thread: &str, session: &str,
        dispatch: &mut assignment::Dispatch, next: &mut Option<sequence::Next>, press: &Option<WindowPress>) -> Option<(String, bool)> {
        let p = &frame["params"];
        if p["threadId"] != thread || !frame["id"].is_null()
            || (!p["realtimeSessionId"].is_null() && p["realtimeSessionId"] != session) { return None }
        match frame["method"].as_str()? {
            "thread/realtime/itemAdded" if p["item"]["type"] == "handoff_request" => {
                let item = &p["item"];
                let id = item["handoff_id"].as_str().filter(|s| !s.is_empty())?;
                if id.len() > 512 || id.contains(char::is_control) || id.trim().is_empty() { return None }
                if !self.seen.insert(id.to_owned()) || self.consumed { return None }
                if !item["item_id"].is_null() && item["item_id"] != id { return None }
                let input = item["input_transcript"].as_str()?;
                if input.trim().is_empty() || input.len() > 512 || input.contains(char::is_control) || (self.order.words.is_empty() && self.final_line.is_none()) {
                    return None
                }
                self.delegation = Some(comparable(input));
            }
            "thread/realtime/transcript/delta" if p["role"] == "user" => {
                if self.final_line.is_some() || self.consumed || (self.order.words.is_empty() && !self.order.overflow) {
                    if !p["delta"].as_str().is_some_and(|s| !s.trim().is_empty()) { return None }
                    self.retire();
                    self.consumed = false;
                    *next = None;
                    dispatch.new_turn();
                }
                self.order.complete(frame, thread, session);
                return None
            }
            "thread/realtime/transcript/done" if p["role"] == "user" => {
                if self.consumed || self.final_line.is_some() { return None }
                // A single oversized first delta leaves words empty. Close
                // the rejected stream too so the next request can recover.
                if self.order.overflow || !p["text"].is_string() {
                    self.retire();
                    return None
                }
                if self.order.words.is_empty() { return None }
                // A delayed final from an earlier stream must not replace
                // the words of a different utterance already in progress.
                if let Some(text) = p["text"].as_str().filter(|s| !s.trim().is_empty())
                    && comparable(text) != comparable(&self.order.words) { return None }
                let line = self.order.complete(frame, thread, session)?;
                if line.trim().is_empty() || line.len() > 512 {
                    self.retire();
                    return None
                }
                self.final_line = Some(line);
            }
            _ => return None,
        }
        let line = self.final_line.as_ref()?;
        let delegated = self.delegation.as_ref().is_some_and(|text| !text.is_empty() && *text == comparable(line));
        let local = press.as_ref().is_some_and(|window| spoken_title(line.trim(), press).is_some()
            || sequence::pair(line, window.parse).is_some());
        if !local && (!delegated || !assignment::eligible(line)) { return None }
        self.consumed = true;
        Some((self.final_line.take()?, delegated))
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

    fn delegate(id: usize, text: &str) -> Value {
        json!({"method":"thread/realtime/itemAdded","params":{"threadId":"t","item":{
            "type":"handoff_request","handoff_id":id.to_string(),"input_transcript":text}}})
    }

    #[test]
    fn spoken_questions_require_live_matching_delegation_and_recover_after_rejection() {
        let mut dialogue = Dialogue::default();
        let mut dispatch = assignment::Dispatch::default();
        let mut step = |v| dialogue.observe(&v, "t", "s", &mut dispatch, &mut None, &None);
        let question = "Which of our pending changes could break the build?";
        for frame in [delta(&"x".repeat(513)), done(""), delta(question), done(question),
            delegate(1, "Run the build"), delegate(2, question.trim_end_matches('?'))] {
            assert!(step(frame).is_none());
        }
        let mut foreign = delegate(3, question);
        foreign["params"]["threadId"] = json!("other");
        assert!(step(foreign).is_none());
        let mut invalid = delegate(4, question);
        invalid["params"]["item"]["item_id"] = json!("different");
        assert!(step(invalid).is_none());
        assert_eq!(step(delegate(5, question)), Some((question.into(), true)));
        assert!(step(delegate(6, question)).is_none());
    }

    #[test]
    fn cancellation_barrier_then_barge_in_retires_only_the_old_answer() {
        let (send, inbox) = mpsc::sync_channel(1);
        let mut dispatch = assignment::Dispatch::default();
        dispatch.thread = Some(send);
        let mut dialogue = Dialogue::default();
        let mut interrupt = Interrupt::default();
        let stop = AtomicBool::new(false);
        let mut next = None;
        let mut press = None;
        let question = "Which of those files still needs tests?";
        let started = json!({"method":"turn/started","params":{"threadId":"t","turn":{"id":"a"}}});
        let mut step = |v: Value, dispatch: &mut assignment::Dispatch| {
            if interrupt.cancel(&v, "t").is_none() && !interrupt.acknowledged(&v).unwrap() {
                event(&v, "t").unwrap();
                if v["method"] == "thread/realtime/transcript/delta" { interrupt.pending = None; }
                if let Some(order) = dialogue.observe(&v, "t", "s", dispatch, &mut next, &press) {
                    interrupt.pending = Some(order);
                }
            }
            if let Some((line, handoff)) = interrupt.release(true, &stop) {
                assert!(route_order(&line, "t", &mut press, &stop, &mut next, dispatch, handoff).is_none());
            }
        };
        for frame in [delta(question), started, delegate(1, question), done("")] {
            step(frame, &mut dispatch);
            assert!(inbox.try_recv().is_err());
        }
        let ack = json!({"id":103,"result":{}});
        step(ack.clone(), &mut dispatch);
        let old = inbox.try_recv().unwrap();
        assert_eq!(old.words, question);
        old.answer.send(assignment::Status::Approval).unwrap();
        assert!(dispatch.result().is_some() && dispatch.busy());
        old.answer.send(assignment::Status::Replied).unwrap();
        step(delta("Only Rust"), &mut dispatch);
        assert!(dispatch.result().is_none() && !old.current(Instant::now()));
        for frame in [ack, done("Only Rust"), delegate(1, question), delegate(2, "Only Rust")] {
            step(frame, &mut dispatch);
        }
        let correction = inbox.try_recv().unwrap();
        assert_eq!(correction.words, "Only Rust");
        assert!(old.answer.try_send(assignment::Status::Replied).is_err());
        drop(correction);
        assert_eq!(dispatch.result(), Some(assignment::Status::Refused.speech(false)));
        assert!(!dispatch.busy() && inbox.try_recv().is_err());
    }

    #[cfg(feature = "gui")]
    #[test]
    fn short_window_sequence_does_not_wait_for_or_repeat_a_thread_handoff() {
        let line = "Сначала нажми кнопку «Обзор», потом кнопку «Помощь» и скажи, когда закончишь.";
        let mut dialogue = Dialogue::default();
        let mut dispatch = assignment::Dispatch::default();
        let mut next = None;
        let press = Some(WindowPress { used: vec![], task: None, parse: crate::voice::turns::exact_order,
            apply: Box::new(|_, _| unreachable!()) });
        let mut accept = |frame| dialogue.observe(&frame, "t", "s", &mut dispatch, &mut next, &press);
        assert!(accept(delta(line)).is_none());
        assert_eq!(accept(done("")), Some((line.to_owned(), false)));
        assert!(accept(delegate(1, line)).is_none());
        assert!(accept(done(line)).is_none());
    }

    #[test]
    fn long_call_with_early_and_late_delegation_and_interrupted_readings() {
        let (send, receive) = mpsc::sync_channel(1);
        let mut dispatch = assignment::Dispatch::default();
        dispatch.thread = Some(send);
        let mut dialogue = Dialogue::default();
        let mut prior: Option<assignment::Request> = None;
        for n in 0..400 {
            let text = if n % 2 == 0 { "Open the summary" } else { "Now expand it" };
            let mut step = |frame: Value| {
                event(&frame, "t").unwrap();
                if let Some((line, handoff)) = dialogue.observe(&frame, "t", "s", &mut dispatch, &mut None, &None) {
                    route_order(&line, "t", &mut None, &AtomicBool::new(false), &mut None, &mut dispatch, handoff);
                }
            };
            step(delta(&text[..4]));
            if let Some(old) = prior.take() {
                assert!(old.cancelled.load(Ordering::Acquire));
                assert!(old.answer.try_send(assignment::Status::Spoken).is_err());
            }
            if n % 2 == 0 { step(delegate(n, text)); }
            step(delta(&text[4..]));
            step(done(""));
            if n % 2 == 1 { step(delegate(n, text)); }
            step(done(text));
            step(delegate(n, text));
            let request = receive.try_recv().unwrap();
            assert_eq!(request.words, text);
            assert!(receive.try_recv().is_err());
            request.answer.try_send(assignment::Status::Local).unwrap();
            assert!(dispatch.result().is_none() && dispatch.reading);
            prior = Some(request);
        }
        drop(dispatch);
        assert!(prior.unwrap().cancelled.load(Ordering::Acquire));
    }

    #[test]
    fn conversation_and_retired_turns_cannot_authorize_a_follow_up() {
        let mut d = Dialogue::default();
        let mut dispatch = assignment::Dispatch::default();
        let mut step = |v| d.observe(&v, "t", "s", &mut dispatch, &mut None, &None);
        for (id, line) in ["Agent, are you there", "Агент, ты здесь?", "Cancel.", "«Open settings»"].iter().enumerate() {
            assert!(step(delta(line)).is_none());
            assert!(step(done(line)).is_none());
            if id != 0 { assert!(step(delegate(id, line)).is_none()); }
        }
        let line = "Only include the last two changes";
        assert!(step(delta(line)).is_none());
        assert!(step(delegate(7, line)).is_none());
        assert_eq!(step(done("")), Some((line.to_owned(), true)));
        assert!(step(done(line)).is_none());
        assert!(step(delegate(8, line)).is_none());
        assert!(step(delta(line)).is_none());
        assert!(step(done(line)).is_none());
        assert!(step(delegate(8, line)).is_none());
        assert_eq!(step(delegate(9, line)), Some((line.to_owned(), true)));
    }

    #[test]
    fn stale_handoffs_and_untrusted_arguments_cannot_promote_conversation() {
        let mut d = Dialogue::default();
        let mut dispatch = assignment::Dispatch::default();
        for v in [delta("Open settings"), done("Open settings"), delta("Hello"), done("Agent, open settings"), delegate(1,"Open settings"),
            done("Hello"), delegate(1,"Hello"), delegate(2,"/run"), done("Agent, run")] {
            assert!(d.observe(&v,"t","s",&mut dispatch,&mut None,&None).is_none());
        }
        for v in [json!({"method":"thread/realtime/started","params":{"threadId":"t"}}),
            json!({"method":"thread/realtime/itemAdded","params":{"threadId":"t","item":{"type":"function_call"}}}),
            json!({"method":"item/started","params":{"threadId":"t","item":{"type":"commandExecution"}}}),
            json!({"method":"thread/realtime/closed","params":{"threadId":"t"}})] {
            assert!(event(&v,"t").is_err());
        }
    }
}
