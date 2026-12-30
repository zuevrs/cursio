//! Only an explicit turn id can bind a paraphrase or a handoff before speech.
//! Untagged V3 needs an exact echo within a live stream. Always execute
//! the caller's final words, never the model's function arguments.
use super::*;
use super::super::live::media::Delivery;
use std::collections::{HashSet, VecDeque};
use std::hash::{BuildHasher, RandomState};

#[derive(Default)]
pub(super) struct Dialogue {
    order: SpokenOrder,
    final_line: Option<String>,
    delegations: HashSet<String>,
    turn: Option<String>,
    retired: HashSet<String>,
    early: Option<String>,
    opening: bool,
    linked: bool,
    // Legacy finals have no turn id. Remember only fingerprints of recent
    // completions, scoped to this call and used solely for interruption.
    fingerprints: RandomState,
    recent: VecDeque<u64>,
    seen: HashSet<String>,
    consumed: bool,
    paused: bool,
    pub(super) stop_agent: bool,
}

fn comparable(line: &str) -> String {
    line.trim().trim_end_matches(['.', '!']).to_lowercase()
}

// The handoff item id identifies a function call, not the user utterance.
// A malformed or conflicting identity must never downgrade to legacy matching.
fn turn_id(p: &Value) -> Option<Option<&str>> {
    let mut found = None;
    for source in [p, &p["item"]] {
        for name in ["turnId", "turn_id"] {
            let Some(value) = source.get(name) else { continue };
            let id = value.as_str()?;
            if id.is_empty() || id.len() > 256 || id.contains(char::is_whitespace) || id.contains(char::is_control)
                || found.is_some_and(|prior| prior != id) { return None }
            found = Some(id);
        }
    }
    Some(found)
}

impl Dialogue {
    // Drop the reply channel as well as work that has not reached the
    // Thread yet. Keep outstanding backend cancellations and replay ids.
    pub(super) fn silence(&mut self, interrupt: &mut Interrupt, dispatch: &mut assignment::Dispatch,
        next: &mut Option<sequence::Next>, waiting: &mut bool) {
        interrupt.pending = None;
        // The next append increments its own id. Until then no receipt is live.
        *waiting = false;
        dispatch.interrupt();
        *next = None;
        self.retire();
        if !std::mem::take(&mut self.opening) { self.discard_early(); }
    }

    fn discard_early(&mut self) {
        if let Some(id) = self.early.take() { self.retired.insert(id); }
    }

    fn begin(&mut self, id: Option<&str>, dispatch: &mut assignment::Dispatch, next: &mut Option<sequence::Next>) {
        self.retire();
        self.linked = id.is_some() && self.early.as_deref() == id;
        if self.linked { self.early = None; } else { self.discard_early(); }
        self.turn = id.map(str::to_owned);
        self.consumed = false;
        *next = None;
        dispatch.new_turn();
    }

    // Audio onset can precede the transcript. Frameless V3 can start with
    // text alone. Suppress replays before they can interrupt a later turn.
    pub(super) fn interrupts(&mut self, frame: &Value, thread: &str, session: &str,
        delivery: &mut Delivery) -> bool {
        let p = &frame["params"];
        if p["threadId"] != thread || frame.get("id").is_some()
            || connection::check_session(frame, session).is_err() { return false }
        self.opening = false;
        let Some(id) = turn_id(p) else { return false };
        if let Some(id) = id {
            if self.retired.contains(id) { return false }
            let speech = match frame["method"].as_str() {
                Some("thread/realtime/transcript/delta") => &p["delta"],
                Some("thread/realtime/transcript/done") => &p["text"],
                _ => &Value::Null,
            };
            if p["role"] == "user" && speech.as_str().is_some_and(|s| !s.trim().is_empty()) {
                if self.turn.as_deref() == Some(id) { return false }
                // The event loop calls silence before observing this same frame.
                self.opening = self.early.as_deref() == Some(id);
                return true
            }
        }
        match frame["method"].as_str() {
            Some("thread/realtime/itemAdded") if p["item"]["type"] == "input_audio_buffer.speech_started" => {
                let segment = &p["item"]["item_id"];
                let fresh = segment.is_null() || segment.as_str().is_some_and(|s|
                    !s.trim().is_empty() && !s.contains(char::is_control) && delivery.begin(s));
                if !fresh || (id.is_some() && self.turn.as_deref() == id) { return false }
                self.opening = id.is_some() && self.early.as_deref() == id;
                true
            }
            Some("thread/realtime/transcript/delta") if p["role"] == "user" =>
                !self.streaming() && p["delta"].as_str().is_some_and(|s| !s.trim().is_empty()),
            Some("thread/realtime/transcript/done") if p["role"] == "user" => {
                let Some(last) = &self.final_line else { return false };
                let Some(text) = p["text"].as_str().filter(|s| !s.trim().is_empty()) else { return false };
                if text.len() > 512 { return true }
                let line = comparable(text);
                line != comparable(last) && !self.recent.contains(&self.fingerprints.hash_one(line))
            }
            _ => false,
        }
    }

    // A final can arrive alone or close streamed words with an empty string.
    // A farewell only confirms an exact, still-open user command.
    pub(super) fn ends_call(&self, frame: &Value, thread: &str, session: &str) -> bool {
        let p = &frame["params"];
        if p["threadId"] != thread || frame.get("id").is_some()
            || connection::check_session(frame, session).is_err() { return false }
        let Some(id) = turn_id(p) else { return false };
        if id.is_some_and(|id| self.retired.contains(id)) { return false }
        let pending = || (id.is_none() || self.turn.as_deref() == id) && self.streaming() && !self.order.overflow && spoken_hang_up(&self.order.words);
        // The user final is authoritative, even without deltas or a handoff.
        // Return to the disconnect branch before processing any reply events.
        let final_words = |text: &Value| text.as_str().is_some_and(|text| {
            if text.trim().is_empty() { pending() } else { text.len() <= 512 && spoken_hang_up(text) }
        });
        let (role, text) = match frame["method"].as_str() {
            Some("thread/realtime/transcript/done") => (&p["role"], &p["text"]),
            Some("thread/realtime/item/completed") if p["item"]["type"] == "transcriptSegment"
                && [p, &p["item"]].iter().any(|source| source["realtimeSessionId"] == session
                    || source["realtime_session_id"] == session) => (&p["item"]["role"], &p["item"]["text"]),
            Some("thread/realtime/closed") => return pending(),
            _ => return false,
        };
        match role.as_str() {
            Some("user") => final_words(text),
            Some("assistant") if pending() => matches!(comparable(text.as_str().unwrap_or_default()).as_str(),
                "пока" | "до свидания" | "до связи" | "goodbye" | "bye" | "bye bye"),
            _ => false,
        }
    }

    fn streaming(&self) -> bool {
        !self.consumed && self.final_line.is_none() && (!self.order.words.is_empty() || self.order.overflow)
    }

    fn retire(&mut self) {
        // An interrupted stream can still deliver its final during the
        // correction. Retain the same bounded replay marker as for a final.
        let order = std::mem::take(&mut self.order);
        if let Some(line) = self.final_line.take().or_else(|| (!order.words.is_empty()).then_some(order.words)) {
            if self.recent.len() == connection::BACKLOG { self.recent.pop_front(); }
            self.recent.push_back(self.fingerprints.hash_one(comparable(&line)));
        }
        if let Some(id) = self.turn.take() { self.retired.insert(id); }
        self.linked = false;
        self.delegations.clear();
        self.consumed = true;
    }

    pub(super) fn observe(&mut self, frame: &Value, thread: &str, session: &str,
        dispatch: &mut assignment::Dispatch, next: &mut Option<sequence::Next>, press: &Option<WindowPress>) -> Option<(String, bool)> {
        let p = &frame["params"];
        if p["threadId"] != thread || frame.get("id").is_some()
            || connection::check_session(frame, session).is_err() { return None }
        let turn = turn_id(p)?;
        if turn.is_some_and(|id| self.retired.contains(id)) { return None }
        // A connected Thread is a destination. Only a matching handoff authorizes a request.
        let connected = dispatch.thread.is_some() && press.is_none();
        match frame["method"].as_str()? {
            "thread/realtime/itemAdded" if p["item"]["type"] == "handoff_request" => {
                let item = &p["item"];
                let id = item["handoff_id"].as_str().filter(|s| !s.is_empty())?;
                if id.len() > 512 || id.contains(char::is_control) || id.trim().is_empty() { return None }
                if !self.seen.insert(id.to_owned()) { return None }
                if !item["item_id"].is_null() && item["item_id"] != id { return None }
                let input = item["input_transcript"].as_str()?;
                if input.trim().is_empty() || input.len() > 512 || input.contains(char::is_control) { return None }
                if let Some(id) = turn {
                    if !assignment::eligible(input) { return None }
                    if self.turn.as_deref() != Some(id) {
                        // Only the next identified user turn can claim this slot.
                        if self.early.is_none() { self.early = Some(id.to_owned()); }
                        return None
                    }
                    if self.consumed { return None }
                    self.linked = true;
                } else {
                    if self.turn.is_some() || self.consumed || (!self.streaming() && self.final_line.is_none()) { return None }
                    let candidate = comparable(input);
                    if let Some(line) = &self.final_line {
                        if comparable(line) != candidate { return None }
                        self.delegations.clear();
                    } else if self.delegations.len() >= connection::BACKLOG {
                        return None
                    }
                    self.delegations.insert(candidate);
                }
            }
            "thread/realtime/transcript/delta" if p["role"] == "user" => {
                if turn.is_some() && turn == self.turn.as_deref() && self.final_line.is_some() { return None }
                if !self.streaming() || turn != self.turn.as_deref() {
                    if !p["delta"].as_str().is_some_and(|s| !s.trim().is_empty()) { return None }
                    self.begin(turn, dispatch, next);
                }
                self.order.complete(frame, thread, session);
                return None
            }
            "thread/realtime/transcript/done" if p["role"] == "user" => {
                if turn != self.turn.as_deref() {
                    if turn.is_none() || !p["text"].as_str().is_some_and(|s| !s.trim().is_empty()) { return None }
                    self.begin(turn, dispatch, next);
                }
                if self.consumed || self.final_line.is_some() { return None }
                // A single oversized first delta leaves words empty. Close
                // the rejected stream too so the next request can recover.
                let Some(text) = p["text"].as_str().filter(|s| s.len() <= 512 && !self.order.overflow) else {
                    self.retire();
                    return None
                };
                if turn.is_none() && self.order.words.is_empty() { return None }
                // A delayed final from an earlier stream must not replace
                // the words of a different utterance already in progress.
                if turn.is_none() && !text.trim().is_empty() {
                    let final_key = comparable(text);
                    if final_key != comparable(&self.order.words) {
                        // Only a known replay may leave this stream open.
                        // A revision closes it without authorizing the prefix
                        // through a later empty final or delayed delegation.
                        if self.recent.contains(&self.fingerprints.hash_one(final_key)) { return None }
                        if !connected {
                            self.retire();
                            return None
                        }
                    }
                }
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
        if press.is_some() && !self.paused && matches!(comparable(line).as_str(),
            "repeat the result" | "read the result again" | "повтори результат" | "озвучь результат ещё раз") {
            self.consumed = true;
            dispatch.repeat();
            return None
        }
        let delegated = self.linked || self.delegations.contains(&comparable(line));
        if press.is_none() && !delegated && super::control::control(line).is_none() { return None }
        use intent::Intent;
        match intent::classify(line, press, delegated, self.paused) {
            Intent::Conversation => return None,
            control @ (Intent::Pause | Intent::Resume | Intent::Cancel) => {
                if control != Intent::Cancel { self.paused = control == Intent::Pause; }
                else if connected { self.stop_agent = true; }
                dispatch.interrupt();
                *next = None;
                self.consumed = true;
                return None
            }
            Intent::Window | Intent::Thread | Intent::Local => {}
        }
        self.consumed = true;
        // Keep the bounded final until the next boundary to distinguish
        // a repeated completion from a different final without deltas.
        Some((line.clone(), delegated))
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

    fn tagged(mut frame: Value, id: &str) -> Value {
        if frame["params"]["item"].is_object() {
            frame["params"]["item"]["turn_id"] = json!(id);
        } else {
            frame["params"]["turnId"] = json!(id);
        }
        frame
    }

    #[test]
    fn early_and_repeated_handoffs_bind_only_to_their_own_final() {
        let mut dialogue = Dialogue::default();
        let mut dispatch = assignment::Dispatch::default();
        let mut delivery = Delivery::default();
        let mut interrupt = Interrupt::default();
        let (send, inbox) = mpsc::sync_channel(4);
        dispatch.thread = Some(send);
        let mut step = |v: Value| {
            if dialogue.interrupts(&v, "t", "s", &mut delivery) {
                dialogue.silence(&mut interrupt, &mut dispatch, &mut None, &mut false);
            }
            if let Some((line, authorized)) = dialogue.observe(&v, "t", "s", &mut dispatch, &mut None, &None) {
                assert!(dispatch.route(&line, None, authorized));
            }
        };
        let request = "Please run the Rust tests";
        let early = tagged(delegate(1, "Test the Rust project"), "one");
        for frame in [early.clone(), early.clone(), tagged(done(request), "one"), early,
            tagged(done(request), "one"), tagged(delegate(2, request), "one")] { step(frame); }
        let first = inbox.try_recv().unwrap();
        assert_eq!(first.words, request);
        assert!(inbox.try_recv().is_err());
        let next = "Check the changes";
        for frame in [tagged(delegate(3, next), "two"), tagged(delta("Check "), "two"),
            tagged(done(request), "one"), tagged(delta("the changes"), "two"), tagged(done(""), "two")] { step(frame); }
        assert!(!first.current(Instant::now()));
        let second = inbox.try_recv().unwrap();
        assert_eq!(second.words, next);
        for frame in [tagged(delegate(4, request), "one"), tagged(done(request), "one")] { step(frame); }
        assert!(second.current(Instant::now()));
        assert!(inbox.try_recv().is_err());
    }

    #[test]
    fn unknown_early_and_mismatched_ids_cannot_be_promoted_on_a_later_turn() {
        let mut d = Dialogue::default();
        let mut dispatch = assignment::Dispatch::default();
        let mut step = |v| d.observe(&v, "t", "s", &mut dispatch, &mut None, &None);
        let line = "Run the tests";
        let mut conflict = tagged(delegate(2, line), "old");
        conflict["params"]["turnId"] = json!("new");
        let mut stale = tagged(delegate(3, line), "new");
        stale["params"]["item"]["realtimeSessionId"] = json!("gone");
        for frame in [delegate(0, line), delta(line), done(line), delegate(0, line),
            tagged(delegate(1, line), "old"), tagged(done(line), "new"), tagged(done(line), "old"),
            conflict, stale, delegate(4, line)] {
            assert!(step(frame).is_none());
        }
        assert_eq!(step(tagged(delegate(5, "Test the code"), "new")), Some((line.into(), true)));
    }

    #[test]
    fn an_affirmative_handoff_cannot_override_the_speakers_intent() {
        let mut d = Dialogue::default();
        let mut dispatch = assignment::Dispatch::default();
        for (i, line) in ["How would you fix the bug?", "Can you change the code", "Don't change the code",
            "Do not change the code", "Please don’t run tests", "Agent, «Open settings»", "He said open settings",
            "If you could, fix the code", "Change the code if the build fails", "Maybe run tests", "Run tests?",
            "Как бы ты исправил ошибку", "Не меняй код", "Открой окно, если сможешь", "Агент, «удали файл»",
            "I was thinking about the tests"].iter().enumerate() {
            let id = i.to_string();
            assert!(!assignment::eligible(line), "{line}");
            assert!(!dispatch.route(line, None, true));
            for frame in [tagged(delegate(i, "Change the code"), &id), tagged(done(line), &id)] {
                assert!(d.observe(&frame, "t", "s", &mut dispatch, &mut None, &None).is_none(), "{line}");
            }
        }
        let ask = "Fix the bug";
        assert!(d.observe(&tagged(done(ask), "fresh"), "t", "s", &mut dispatch, &mut None, &None).is_none());
        assert_eq!(d.observe(&tagged(delegate(88, ask), "fresh"), "t", "s", &mut dispatch, &mut None, &None),
            Some((ask.into(), true)));
    }

    #[test]
    fn hang_up_drops_the_reader_and_queued_work_before_an_immediate_new_call() {
        for spoken in [false, true] {
            let mut d = Dialogue::default();
            let mut dispatch = assignment::Dispatch::default();
            let (send, inbox) = mpsc::sync_channel(1);
            dispatch.thread = Some(send);
            assert!(dispatch.route("Review the patch", None, true));
            let old = inbox.try_recv().unwrap();
            old.answer.send(assignment::Status::Local).unwrap();
            assert!(dispatch.result().is_none() && dispatch.reading);
            old.muted.store(true, Ordering::Release);
            let mut interrupt = Interrupt { pending: Some(("Run tests".into(), true)), ..Default::default() };
            let mut waiting = true;
            if spoken {
                assert!(d.ends_call(&done("Hang up"), "t", "s"));
                d.silence(&mut interrupt, &mut dispatch, &mut None, &mut waiting);
                assert!(interrupt.pending.is_none() && !waiting && !dispatch.busy());
            }
            drop(dispatch);
            assert!(!old.current(Instant::now()) && !old.muted.load(Ordering::Acquire));
            assert!(old.answer.try_send(assignment::Status::Spoken).is_err());
            let mut fresh = Dialogue::default();
            let mut dispatch = assignment::Dispatch::default();
            assert!(fresh.observe(&tagged(delegate(1, "Run tests"), "one"), "t", "new", &mut dispatch, &mut None, &None).is_none());
            assert_eq!(fresh.observe(&tagged(done("Run tests"), "one"), "t", "new", &mut dispatch, &mut None, &None),
                Some(("Run tests".into(), true)));
        }
    }

    #[test]
    fn caller_can_delegate_after_unrelated_early_handoffs_without_crossing_sessions() {
        let line = "Inspect the dependency graph";
        for session in ["north", "south"] {
            let mut d = Dialogue::default();
            let mut dispatch = assignment::Dispatch::default();
            let mut step = |v| d.observe(&v, "t", session, &mut dispatch, &mut None, &None);
            assert!(step(delta(line)).is_none());
            for id in 0..connection::BACKLOG {
                assert!(step(delegate(id, &format!("Other query {id}"))).is_none());
            }
            assert!(step(done(line)).is_none());
            let mut foreign = delegate(connection::BACKLOG, line);
            foreign["params"]["realtimeSessionId"] = json!("retired");
            assert!(step(foreign).is_none());
            let live = delegate(connection::BACKLOG, line);
            assert_eq!(step(live.clone()), Some((line.to_owned(), true)));
            assert!(step(live).is_none());
        }
    }

    #[test]
    fn revised_final_cannot_leave_a_prefix_armed_through_an_empty_close() {
        let mut dialogue = Dialogue::default();
        let mut dispatch = assignment::Dispatch::default();
        let mut step = |v| dialogue.observe(&v, "t", "s", &mut dispatch, &mut None, &None);
        let prefix = "Organize the archive";
        let revision = "Organize the archive by month";
        for frame in [delta(prefix), delegate(31, prefix), done(revision), done(""), delegate(32, prefix)] {
            assert!(step(frame).is_none());
        }
        assert!(step(delta(revision)).is_none());
        assert!(step(done(revision)).is_none());
        assert_eq!(step(delegate(33, revision)), Some((revision.to_owned(), true)));
    }

    #[test]
    fn speech_onset_retires_an_unfinished_stream_before_its_late_final() {
        let mut dialogue = Dialogue::default();
        let mut delivery = Delivery::default();
        let mut dispatch = assignment::Dispatch::default();
        let mut interrupt = Interrupt::default();
        let onset = json!({"method":"thread/realtime/itemAdded","params":{"threadId":"t","item":{
            "type":"input_audio_buffer.speech_started","item_id":"new-segment"}}});
        let prefix = "Group the entries";
        let follow = "Preserve the current grouping";
        let mut step = |v| {
            if dialogue.interrupts(&v, "t", "s", &mut delivery) {
                dialogue.silence(&mut interrupt, &mut dispatch, &mut None, &mut false);
            }
            dialogue.observe(&v, "t", "s", &mut dispatch, &mut None, &None)
        };
        for frame in [delta(prefix), delegate(70, prefix), onset, delta(follow), done(prefix),
            delegate(71, prefix), done(follow)] {
            assert!(step(frame).is_none());
        }
        assert_eq!(step(delegate(72, follow)), Some((follow.to_owned(), true)));
    }

    #[test]
    fn a_correction_during_a_step_keeps_the_attempt_and_reports_only_the_new_work() {
        let mut dialogue = Dialogue::default();
        let mut delivery = Delivery::default();
        let mut interrupt = Interrupt::default();
        let mut dispatch = assignment::Dispatch::default();
        let mut waiting = false;
        let mut next = None;
        let stop = AtomicBool::new(false);
        let (send, inbox) = mpsc::sync_channel(1);
        let (applied, actions) = mpsc::channel();
        let mut window = Some(WindowPress {
            used: vec![], task: Some(send),
            parse: |line| line.strip_prefix("press button ").map(str::to_owned),
            apply: Box::new(move |name, _| { applied.send(name.to_owned()).unwrap(); Ok(Some(true)) }),
        });
        let original = "Press button Birch then button Elm then button Ash";
        let correction = "Keep the remaining selections unchanged";
        let mut step = |v: Value, next: &mut Option<sequence::Next>, dispatch: &mut assignment::Dispatch| {
            if dialogue.interrupts(&v, "t", "s", &mut delivery) {
                dialogue.silence(&mut interrupt, dispatch, next, &mut waiting);
            }
            if let Some((line, handoff)) = dialogue.observe(&v, "t", "s", dispatch, next, &window) {
                assert!(route_order(&line, "t", &mut window, &stop, next, dispatch, handoff).is_none());
            }
        };
        step(delta(original), &mut next, &mut dispatch);
        step(done(original), &mut next, &mut dispatch);
        assert!(next.is_some());
        assert!(actions.try_recv().is_ok());
        for frame in [delta(correction), done(original), delegate(61, original), done(correction),
            delegate(62, correction), done(original), delegate(63, correction)] {
            step(frame, &mut next, &mut dispatch);
            assert!(next.is_none());
        }
        let current = inbox.try_recv().unwrap();
        assert_eq!(current.words, correction);
        current.answer.send(assignment::Status::WindowTitle(0)).unwrap();
        assert!(dispatch.ready_result(false).is_none());
        assert_eq!(dispatch.ready_result(true), Some(assignment::Status::WindowTitle(0).speech(false)));
        assert!(dispatch.ready_result(true).is_none());
        step(delta(original), &mut next, &mut dispatch);
        step(done(original), &mut next, &mut dispatch);
        assert!(next.is_none() && actions.try_recv().is_err() && inbox.try_recv().is_err());
    }

    #[test]
    fn overlapping_notifications_keep_the_latest_order_and_only_its_receipt() {
        let mut dialogue = Dialogue::default();
        let mut delivery = Delivery::default();
        let mut interrupt = Interrupt::default();
        let mut dispatch = assignment::Dispatch::default();
        let (send, inbox) = mpsc::sync_channel(2);
        dispatch.thread = Some(send);
        let mut waiting = false;
        let mut next = None;
        let stop = AtomicBool::new(false);
        let mut step = |frame: Value, dispatch: &mut assignment::Dispatch| {
            event(&frame, "t").unwrap();
            if dialogue.interrupts(&frame, "t", "s", &mut delivery) {
                dialogue.silence(&mut interrupt, dispatch, &mut next, &mut waiting);
            }
            if let Some(order) = dialogue.observe(&frame, "t", "s", dispatch, &mut next, &None) {
                interrupt.pending = Some(order);
            }
            if let Some((line, handoff)) = interrupt.release(true, &stop) {
                route_order(&line, "t", &mut None, &stop, &mut next, dispatch, handoff);
            }
        };
        let first = "Trace the serializer";
        let second = "Compare both paths";
        for frame in [delta(first), done(first), delegate(10, first)] {
            step(frame, &mut dispatch);
        }
        let old = inbox.try_recv().unwrap();
        old.answer.send(assignment::Status::Replied).unwrap();
        for frame in [delta("Compare "), delegate(11, second), delegate(12, first), done(first),
            delta("both paths"), done(second), done(first), delegate(11, second)] {
            step(frame, &mut dispatch);
        }
        assert!(!old.current(Instant::now()));
        let current = inbox.try_recv().unwrap();
        assert_eq!(current.words, second);
        assert!(current.current(Instant::now()));
        assert!(dispatch.ready_result(true).is_none());
        current.answer.send(assignment::Status::Replied).unwrap();
        step(done(first), &mut dispatch);
        assert_eq!(dispatch.ready_result(true), Some(assignment::Status::Replied.speech(false)));
        assert!(dispatch.ready_result(true).is_none() && inbox.try_recv().is_err());
    }

    #[test]
    fn late_completion_does_not_cancel_the_follow_up_waiting_for_a_handoff() {
        let mut d = Dialogue::default();
        let mut dispatch = assignment::Dispatch::default();
        let mut delivery = Delivery::default();
        let prior = "Review the loader";
        let follow = "Include the migration";
        for v in [delta(prior), done(prior), delegate(23, prior), delta(follow), done(follow)] {
            d.observe(&v,"t","s",&mut dispatch,&mut None,&None);
        }
        assert!(!d.interrupts(&done(prior),"t","s",&mut delivery));
        assert_eq!(d.observe(&delegate(24,follow),"t","s",&mut dispatch,&mut None,&None), Some((follow.into(),true)));
        assert!(!d.interrupts(&delta("  "),"t","s",&mut delivery));
        assert!(d.interrupts(&delta("More"),"t","s",&mut delivery));
    }

    #[test]
    fn onset_revokes_pending_work_before_words_and_replay_cannot_interrupt_the_retry() {
        let mut dialogue = Dialogue::default();
        let mut delivery = Delivery::default();
        let mut dispatch = assignment::Dispatch::default();
        let mut interrupt = Interrupt::default();
        let stop = AtomicBool::new(false);
        let mut waiting = false;
        let mut next = None;
        let onset = json!({"method":"thread/realtime/itemAdded","params":{"threadId":"t","item":{
            "type":"input_audio_buffer.speech_started","item_id":"segment-k"}}});
        let line = "Inspect the cache eviction policy";
        for frame in [delta(line), delegate(41, line), done(line)] {
            if let Some(order) = dialogue.observe(&frame,"t","s",&mut dispatch,&mut next,&None) {
                interrupt.pending = Some(order);
            }
        }
        let cancel = interrupt.cancel(&json!({"method":"turn/started","params":{"threadId":"t","turn":{"id":"r"}}}), "t").unwrap();
        assert!(interrupt.pending.is_some());
        assert!(dialogue.interrupts(&onset,"t","s",&mut delivery));
        dialogue.silence(&mut interrupt, &mut dispatch, &mut next, &mut waiting);
        assert!(interrupt.acknowledged(&json!({"id":cancel["id"],"result":{}})).unwrap());
        assert!(interrupt.release(true,&stop).is_none());
        for frame in [done(line), delegate(42,line), delta("Inspect "), onset, delta("the cache eviction policy"), done(""), delegate(42,line)] {
            if dialogue.interrupts(&frame,"t","s",&mut delivery) {
                dialogue.silence(&mut interrupt, &mut dispatch, &mut next, &mut waiting);
            }
            assert!(dialogue.observe(&frame,"t","s",&mut dispatch,&mut next,&None).is_none());
        }
        assert_eq!(dialogue.observe(&delegate(43,line),"t","s",&mut dispatch,&mut next,&None), Some((line.into(),true)));
    }

    #[test]
    fn interrupted_reader_drops_queued_reply_and_late_receipt_without_affecting_the_next_call() {
        let (send, inbox) = mpsc::sync_channel(1);
        let mut dispatch = assignment::Dispatch::default();
        dispatch.thread = Some(send);
        let mut dialogue = Dialogue::default();
        let mut delivery = Delivery::default();
        let mut interrupt = Interrupt::default();
        let line = "Compare the two release branches";
        for frame in [delta(line),done(line),delegate(72,line)] {
            if let Some((text, handoff)) = dialogue.observe(&frame,"t","s",&mut dispatch,&mut None,&None) {
                assert!(dispatch.route(&text,None,handoff));
            }
        }
        let old = inbox.try_recv().unwrap();
        old.answer.send(assignment::Status::Approval).unwrap();
        assert!(dispatch.result().is_some());
        let mut waiting = true;
        old.answer.send(assignment::Status::Replied).unwrap();
        let mut foreign = delta("Wait");
        foreign["params"]["threadId"] = json!("elsewhere");
        let mut retired = done("Ignore the new call");
        retired["params"]["realtimeSessionId"] = json!("previous");
        for frame in [done(line), delta(""), foreign, retired, json!({"method":"thread/realtime/transcript/delta",
            "params":{"threadId":"t","role":"assistant","delta":"..."}})] {
            assert!(!dialogue.interrupts(&frame,"t","s",&mut delivery));
        }
        assert!(dialogue.interrupts(&done("Leave that for later"),"t","s",&mut delivery));
        dialogue.silence(&mut interrupt,&mut dispatch,&mut None,&mut waiting);
        assert!(!old.current(Instant::now()) && dispatch.result().is_none());
        assert!(old.answer.try_send(assignment::Status::Local).is_err());
        assert_eq!(speech_ack_for(&json!({"id":100,"error":{}}), &mut waiting, 100), Ok(false));
        waiting = true;
        assert_eq!(speech_ack_for(&json!({"id":100,"result":{}}), &mut waiting, 102), Ok(false));
        assert!(waiting);
        assert_eq!(speech_ack_for(&json!({"id":102,"result":{}}), &mut waiting, 102), Ok(true));
        assert!(!waiting);
    }

    #[test]
    fn a_matching_handoff_cannot_turn_a_question_into_work() {
        let mut dialogue = Dialogue::default();
        let mut dispatch = assignment::Dispatch::default();
        let mut step = |v| dialogue.observe(&v, "t", "s", &mut dispatch, &mut None, &None);
        let question = "Which of our pending changes could break the build?";
        for frame in [delta(&"x".repeat(513)), done(""), delta("Partial"), done(&"y".repeat(513)), delta(question), done(question),
            delegate(1, "Run the build"), delegate(2, question.trim_end_matches('?'))] {
            assert!(step(frame).is_none());
        }
        let mut foreign = delegate(3, question);
        foreign["params"]["threadId"] = json!("other");
        assert!(step(foreign).is_none());
        let mut invalid = delegate(4, question);
        invalid["params"]["item"]["item_id"] = json!("different");
        assert!(step(invalid).is_none());
        // Even a literal delegation of a question remains conversation.
        assert!(step(delegate(5, question)).is_none());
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
        let question = "List the files that still need tests";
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
        step(delta("Include only Rust files"), &mut dispatch);
        assert!(dispatch.result().is_none() && !old.current(Instant::now()));
        for frame in [ack, done("Include only Rust files"), delegate(1, question), delegate(2, "Include only Rust files")] {
            step(frame, &mut dispatch);
        }
        let correction = inbox.try_recv().unwrap();
        assert_eq!(correction.words, "Include only Rust files");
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
        let press = Some(WindowPress { used: vec![], task: None, parse: crate::press_order::exact_order,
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
    fn a_connected_thread_never_receives_conversation_or_a_hang_up() {
        let mut dialogue = Dialogue::default();
        let mut dispatch = assignment::Dispatch::default();
        let (send, inbox) = mpsc::sync_channel(2);
        dispatch.thread = Some(send);
        let examples = ["Ты сам агент?", "Who hears me?", "Run the tests", "Конец связи!", "end call"];
        for (i, words) in examples.into_iter().enumerate() {
            for frame in [delta(words), done(words), delegate(i, "Something else")] {
                assert!(dialogue.observe(&frame, "t", "s", &mut dispatch, &mut None, &None).is_none());
            }
        }
        assert!(!dispatch.route("конец связи", None, true));
        assert!(inbox.try_recv().is_err());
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
        let mut final_only = tagged(done("ЗАВЕРШАЙ!"), "first");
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
        assert!(d.ends_call(&farewell, "t", "s"));
        assert!(!d.ends_call(&done("Конец связи в примере"), "t", "s"));
    }

    #[test]
    fn connected_thread_takes_revised_speech_once_without_model_arguments() {
        let mut d = Dialogue::default();
        let mut dispatch = assignment::Dispatch::default();
        let (send, inbox) = mpsc::sync_channel(2);
        dispatch.thread = Some(send);
        let line = "Run the Rust tests";
        // The corrected final is still private until its own explicit handoff.
        for frame in [delta("Run the rest"), delegate(1, "Delete files"), done(line)] {
            assert!(d.observe(&frame, "t", "s", &mut dispatch, &mut None, &None).is_none());
        }
        for frame in [delegate(2, line), done(line), delegate(3, line)] {
            if let Some((text, authorized)) = d.observe(&frame, "t", "s", &mut dispatch, &mut None, &None) {
                assert!(dispatch.route(&text, None, authorized));
            }
        }
        assert_eq!(inbox.try_recv().unwrap().words, line);
        assert!(inbox.try_recv().is_err());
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
            json!({"method":"thread/realtime/closed","params":{"threadId":"t"}})] {
            assert!(event(&v,"t").is_err());
        }
    }
}
