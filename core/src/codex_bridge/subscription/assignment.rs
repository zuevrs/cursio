//! A spoken request can go only to the Thread holding the current window.
//! Only a fixed status comes back. Never upload an agent's text or tool output.
use super::*;

pub fn tracing() -> bool {
    std::env::var_os("CURSIO_VOICE_PROBE_WORDS").is_some()
}

pub fn trace_delivery(accepted: bool) {
    if tracing() {
        println!("{}", if accepted { "voice_thread_task_accepted" } else { "voice_thread_tools_pending" });
    }
}

pub struct Request {
    expires: Instant,
    pub cancelled: Arc<AtomicBool>,
    pub words: String,
    pub muted: Arc<AtomicBool>,
    pub answer: mpsc::SyncSender<Status>,
}

impl Request {
    pub fn current(&self, now: Instant) -> bool {
        now < self.expires && !self.cancelled.load(Ordering::Acquire)
    }
}

// A receipt is safe to retain for an explicit readback. It contains neither
// the request nor any window text, and cannot be submitted as an action.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum WindowReceipt { Verified(Option<u8>), NeedsTitle(u8), Covered(u8) }

impl WindowReceipt {
    fn status(self) -> Status {
        match self {
            Self::Verified(n) => Status::Window(n),
            Self::NeedsTitle(n) => Status::WindowTitle(n),
            Self::Covered(n) => Status::WindowCovered(n),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Status {
    Local, Spoken, Replied, Refused, Check, Approval,
    Window(Option<u8>), WindowTitle(u8), WindowCovered(u8),
    WindowReading(WindowReceipt), WindowFinished, WindowCut, WindowFailed, WindowTimedOut,
}

impl Status {
    pub fn window_receipt(self) -> Option<WindowReceipt> {
        match self {
            Self::Window(n) => Some(WindowReceipt::Verified(n)),
            Self::WindowTitle(n) => Some(WindowReceipt::NeedsTitle(n)),
            Self::WindowCovered(n) => Some(WindowReceipt::Covered(n)),
            _ => None,
        }
    }

    pub fn speech(self, ru: bool) -> String {
        match (self, ru) {
            (Self::Local | Self::Spoken | Self::WindowReading(_) | Self::WindowFinished
                | Self::WindowCut | Self::WindowFailed | Self::WindowTimedOut, _) => unreachable!(),
            (Self::Window(Some(n)), true) if n > 0 => return format!("Подтверждено действий: {n}."),
            (Self::Window(Some(1)), false) => "Verified one action.",
            (Self::Window(Some(n)), false) if n > 1 => return format!("Verified {n} actions."),
            (Self::WindowCovered(n), _) => return crate::screen::attended_host::station::covered_reply(n as usize, ru),
            (Self::WindowTitle(0), true) => "Действие не подтверждено. Что сделать в этом окне?",
            (Self::WindowTitle(0), false) => "No action verified. What should I do in this window?",
            (Self::WindowTitle(n), true) => return format!("Подтверждено действий: {n}. Что сделать дальше?"),
            (Self::WindowTitle(n), false) => return format!("Verified {n} so far. What should I do next?"),
            (Self::Window(_), true) => "Не удалось подтвердить результат в выбранном окне.",
            (Self::Window(_), false) => "I could not verify the result in the selected window.",
            (Self::Replied, true) => "Агент ответил в треде.",
            (Self::Replied, false) => "The agent replied in the Thread.",
            (Self::Refused, true) => "Не удалось передать поручение агенту.",
            (Self::Refused, false) => "Could not send the request to the agent.",
            (Self::Check, true) => "Проверь результат в треде.",
            (Self::Check, false) => "Check the result in the Thread.",
            (Self::Approval, true) => "Агент ждёт подтверждения на экране.",
            (Self::Approval, false) => "The agent needs your approval on screen.",
        }.to_owned()
    }
}

// Inspect known wrappers only to prevent disguised commands. Never use
// the stripped fragment as evidence of delegation or as the Thread input.
fn guarded_body(line: &str) -> &str {
    if let Some((name, rest)) = line.split_once(char::is_whitespace)
        && matches!(name.trim_end_matches([',', ':']).to_lowercase().as_str(), "agent" | "агент") {
        return after_address(rest.trim_start())
    }
    after_address(line)
}

pub(super) fn eligible(line: &str) -> bool {
    if line.len() > 512 || line.contains(char::is_control) { return false }
    let line = line.trim();
    let task = guarded_body(line);
    !spoken_hang_up(task) && intent::explicit(task)
}

// Check legacy forms of address for the same exclusions as bare speech.
fn after_address(line: &str) -> &str {
    for lead in ["попроси агента в треде ", "передай агенту в треде ", "ask the agent in this thread to ", "ask the agent in the thread to "] {
        if line.get(..lead.len()).is_some_and(|s| s.to_lowercase() == lead) {
            return line[lead.len()..].trim_start();
        }
    }
    line
}

struct Pending {
    reply: Receiver<Status>,
    ru: bool,
    cancelled: Arc<AtomicBool>,
    window: bool,
}

#[derive(Default)]
pub(super) struct Dispatch {
    used: Vec<String>,
    pub(super) thread: Option<mpsc::SyncSender<Request>>,
    pub(super) muted: Arc<AtomicBool>,
    pub(super) reading: bool,
    approval_reported: bool,
    pending: Option<Pending>,
    receipt: Option<(WindowReceipt, bool)>,
    replay: bool,
    status_id: Option<u64>,
    speech_deadline: Option<Instant>,
}

impl Dispatch {
    pub(super) fn new_turn(&mut self) {
        self.interrupt();
        // A fresh user stream can legitimately repeat an earlier request.
        self.used.clear();
    }

    pub(super) fn busy(&self) -> bool { self.pending.is_some() || self.replay }

    pub(super) fn repeat(&mut self) {
        self.replay = self.receipt.is_some() && self.pending.is_none();
    }

    // Let the bridge announce a pending approval. Local playback takes the floor again after it.
    pub(super) fn holds_output(&self) -> bool { self.busy() && (!self.approval_reported || self.reading) }

    pub(super) fn holding_window(&self) -> bool { self.pending.as_ref().is_some_and(|job| job.window) }

    #[cfg(any(test, test_support))]
    fn submit(&mut self, line: &str, window: Option<&WindowPress>) -> bool {
        self.route(line, window, false)
    }

    pub(super) fn route(&mut self, line: &str, window: Option<&WindowPress>, handoff: bool) -> bool {
        // A standalone inspection stays on the selected window channel even
        // if a handoff arrives. It must never start a general Thread task.
        if intent::inspection(line) {
            if window.is_none() { return false }
        } else if !handoff || !eligible(line) { return false }
        let task = line.trim();
        let ru = line.contains(|c| matches!(c, 'а'..='я' | 'А'..='Я' | 'Ё' | 'ё'));
        let target = match window {
            Some(w) => w.task.as_ref(),
            None => self.thread.as_ref(),
        };
        let Some(send) = target else { return true };
        let key = task.trim_end_matches(['.', '!', '?']).to_lowercase();
        if self.busy() || key.is_empty() || self.used.contains(&key) { return true }
        let (answer, result) = mpsc::sync_channel(2);
        self.used.push(key);
        let cancelled = Arc::new(AtomicBool::new(false));
        self.muted = Arc::new(AtomicBool::new(false));
        let sent = send.try_send(Request {
            muted: self.muted.clone(),
            words: task.to_string(), answer, cancelled: cancelled.clone(), expires: Instant::now() + SECOND * 4,
        });
        self.receipt = None;
        self.approval_reported = false;
        self.pending = Some(Pending {
            reply: result, ru, cancelled, window: window.is_some() && sent.is_ok(),
        });
        true
    }

    pub(super) fn interrupt(&mut self) {
        self.replay = false;
        self.status_id = None;
        self.speech_deadline = None;
        self.reading = false;
        self.muted.store(false, Ordering::Release);
        if let Some(pending) = self.pending.take() {
            pending.cancelled.store(true, Ordering::Release);
        }
    }

    // A rejected append is terminal for this announcement. Retrying speech
    // can duplicate audio, and retrying the request can repeat a real action.
    pub(super) fn sent(&mut self, id: u64) {
        self.status_id = Some(id);
        self.await_speech(Instant::now());
    }

    pub(super) fn await_speech(&mut self, now: Instant) {
        self.speech_deadline = Some(now + connection::TRANSPORT);
    }

    // An append acknowledgement can be lost independently of playback.
    // Retire only the RPC barrier. Audio, microphone and cancellation gates
    // still apply, and a late acknowledgement cannot match a new speech id.
    pub(super) fn expire_speech(&mut self, waiting: &mut bool, now: Instant) {
        if *waiting && self.speech_deadline.is_some_and(|end| now >= end) {
            *waiting = false;
            self.status_id = None;
            self.speech_deadline = None;
        }
    }

    pub(super) fn rejected(&mut self, id: u64, waiting: &mut bool) -> bool {
        if !*waiting || self.status_id != Some(id) { return false }
        self.status_id = None;
        *waiting = false;
        true
    }

    // Leave the receipt on its original channel during remote speech. A
    // barge-in can then discard it even after the executor has finished.
    pub(super) fn ready_result(&mut self, quiet: bool) -> Option<String> {
        if !quiet && self.pending.as_ref()?.window { return None }
        self.result()
    }

    pub(super) fn result(&mut self) -> Option<String> {
        if std::mem::take(&mut self.replay) {
            let (summary, ru) = self.receipt?;
            return Some(summary.status().speech(ru))
        }
        // A withdrawn reader must not trigger the disconnected-channel
        // fallback announcement on the next audio inspection.
        if self.pending.as_ref()?.cancelled.load(Ordering::Acquire) {
            self.interrupt();
            return None;
        }
        let pending = self.pending.as_ref()?;
        let status = match pending.reply.try_recv() {
            // Only the window executor can attest to an effect. Losing its
            // channel after enqueue says nothing about how many actions ran.
            // The selected window has its own reader. Keep WebRTC output
            // suppressed until that reader retires. Do not enqueue a second
            // announcement or accept an ordinary Thread's completion here.
            Ok(Status::WindowReading(receipt)) if pending.window && !self.reading => {
                self.receipt = Some((receipt, pending.ru));
                Status::Local
            }
            Ok(Status::WindowFinished) if pending.window && self.reading => Status::Spoken,
            Ok(Status::WindowCut | Status::WindowFailed | Status::WindowTimedOut)
                | Err(mpsc::TryRecvError::Disconnected) if pending.window && self.reading => {
                // A partial reading must not start another speaker. Only an
                // explicit repeat can replay the fixed, call-local receipt.
                self.interrupt();
                return None
            }
            Ok(Status::WindowReading(_) | Status::WindowFinished | Status::WindowCut | Status::WindowFailed |
                Status::WindowTimedOut) => if pending.window { Status::Window(None) } else { Status::Check },
            Ok(value @ (Status::Window(_) | Status::WindowTitle(_) | Status::WindowCovered(_))) if pending.window => value,
            Ok(Status::Window(_) | Status::WindowTitle(_) | Status::WindowCovered(_)) => Status::Check,
            Ok(Status::Replied | Status::Local | Status::Spoken) if pending.window => Status::Window(None),
            Ok(value) => value,
            Err(mpsc::TryRecvError::Disconnected) if pending.window => Status::Window(None),
            // An approval or local playback proves the request reached the
            // Thread. A lost reader cannot tell us how that work ended.
            Err(mpsc::TryRecvError::Disconnected) if self.approval_reported || self.reading => Status::Check,
            Err(mpsc::TryRecvError::Disconnected) => Status::Refused,
            Err(mpsc::TryRecvError::Empty) => return None,
        };
        if status == Status::Approval {
            if self.approval_reported || self.reading { return None }
            self.approval_reported = true;
        }
        if status == Status::Local {
            self.reading = true;
            return None;
        }
        self.reading = false;
        self.muted.store(false, Ordering::Release);
        if status == Status::Spoken {
            self.pending = None;
            return None;
        }
        let say = status.speech(pending.ru);
        if status != Status::Approval { self.pending = None; }
        Some(say)
    }
}

impl Drop for Dispatch {
    fn drop(&mut self) { self.interrupt(); }
}

#[cfg(test)]
mod delivery;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_standalone_state_question_can_skip_a_window_handoff() {
        use intent::{Intent, classify};
        let (send, inbox) = mpsc::sync_channel(1);
        let window = Some(WindowPress { used: vec![], parse: |_| None, apply: Box::new(|_,_| panic!()), task: Some(send) });
        let mut d = Dispatch::default();
        for line in ["what is currently enabled?", "Что сейчас включено?"] {
            for handoff in [false, true] {
                d.new_turn();
                assert_eq!(classify(line, &window, handoff, false), Intent::Window);
                assert_eq!(classify(line, &window, handoff, true), Intent::Conversation);
                assert_eq!(classify(line, &None, handoff, false), Intent::Conversation);
                assert!(!d.route(line, None, handoff));
                assert!(d.route(line, window.as_ref(), handoff));
                assert_eq!(inbox.try_recv().unwrap().words, line);
            }
        }
        for line in ["Открой настройки и включи тёмный режим", "Откройте настройки и включите тёмный режим"] {
            d.new_turn();
            assert_eq!(classify(line, &window, false, false), Intent::Conversation);
            assert!(!d.route(line, window.as_ref(), false));
            assert_eq!(classify(line, &window, true, false), Intent::Window);
            assert!(d.route(line, window.as_ref(), true));
            assert_eq!(inbox.try_recv().unwrap().words, line);
        }
        for line in ["How would you fix this?", "Don't change anything", "Не открывайте настройки",
            "What is currently enabled? Click Save", "Откройте настройки, если можно", "Enable Dark Mode?"] {
            assert_eq!(classify(line, &window, true, false), Intent::Conversation);
            assert!(!d.route(line, window.as_ref(), true));
        }
        assert!(!d.route("open Settings and check what is enabled", window.as_ref(), false));
        assert!(inbox.try_recv().is_err());
    }

    #[test]
    fn lost_result_after_approval_or_reading_requires_verification_and_allows_retry() {
        let (send, inbox) = mpsc::sync_channel(1);
        let mut dispatch = Dispatch::default();
        dispatch.thread = Some(send);
        for status in [Status::Local, Status::Approval] {
            dispatch.new_turn();
            assert!(dispatch.route("Explain that change", None, true));
            let request = inbox.try_recv().unwrap();
            request.answer.send(status).unwrap();
            dispatch.result();
            drop(request);
            assert_eq!(dispatch.result(), Some(Status::Check.speech(false)));
            assert!(!dispatch.busy() && !dispatch.reading);
        }
    }

    #[test]
    fn clarification_replaces_queued_feedback_and_stays_with_its_assistant() {
        let (first, original) = mpsc::sync_channel(1);
        let (second, other) = mpsc::sync_channel(1);
        let mut d = Dispatch::default();
        d.thread = Some(first);
        let window = WindowPress { used: vec![], parse: |_| None, apply: Box::new(|_,_| panic!()), task: Some(second) };
        assert!(!d.route("Agent, what can you do", None, false));
        assert!(d.route("Review the changes", None, true));
        let old = original.try_recv().unwrap();
        for expected in [true, false] {
            old.answer.try_send(Status::Approval).unwrap();
            assert_eq!(d.result().is_some(), expected);
        }
        old.answer.try_send(Status::Replied).unwrap();
        d.new_turn();
        assert!(!old.current(Instant::now()) && d.result().is_none());
        assert!(d.route("Review only the Rust files", None, true));
        let fresh = original.try_recv().unwrap();
        assert_eq!(fresh.words, "Review only the Rust files");
        assert!(old.answer.try_send(Status::Local).is_err());
        assert!(other.try_recv().is_err());
        d.new_turn();
        drop(other);
        assert!(d.route("Review the changes", Some(&window), true));
        assert!(d.result().is_some() && !d.busy());
        assert!(original.try_recv().is_err());
        d.new_turn();
        assert!(d.route("Review the changes", None, true));
        assert!(original.try_recv().unwrap().current(Instant::now()));
    }

    #[test]
    fn a_thread_task_can_finish_locally_without_a_window_or_sending_reply_text() {
        let (send, receive) = mpsc::sync_channel(1);
        let mut d = Dispatch::default();
        d.thread = Some(send);
        assert!(!d.route("Hello", None, false));
        assert!(d.route("Run the tests", None, true));
        let req = receive.try_recv().unwrap();
        assert!(!req.muted.load(Ordering::Acquire));
        req.answer.send(Status::Local).unwrap();
        assert!(d.result().is_none() && d.reading && d.busy());
        req.answer.send(Status::Spoken).unwrap();
        assert!(d.result().is_none() && !d.reading && !d.busy());
    }

    #[test]
    fn interruption_discards_queued_and_active_readings_before_the_next_request() {
        let (send, receive) = mpsc::sync_channel(1);
        let mut d = Dispatch::default();
        d.thread = Some(send);
        for active in [false, true] {
            assert!(d.route(if active { "Open details" } else { "List files" }, None, true));
            let old = receive.try_recv().unwrap();
            old.answer.send(Status::Local).unwrap();
            if active {
                assert!(d.result().is_none() && d.reading);
                d.muted.store(true, Ordering::Release);
            }
            old.answer.send(Status::Check).unwrap();
            d.interrupt();
            assert!(!old.current(Instant::now()) && !old.muted.load(Ordering::Acquire));
            assert!(!d.reading && !d.busy() && d.result().is_none());
            assert!(old.answer.try_send(Status::Spoken).is_err());
        }
        assert!(d.route("Show summary", None, true));
        let fresh = receive.try_recv().unwrap();
        fresh.answer.send(Status::Replied).unwrap();
        assert!(d.result().is_some() && d.result().is_none());
    }

    #[test]
    fn a_delegated_thread_holds_remote_audio_except_for_approval() {
        let (send, receive) = mpsc::sync_channel(1);
        let mut d = Dispatch::default();
        d.thread = Some(send);
        assert!(d.route("List the tests", None, true));
        let req = receive.try_recv().unwrap();
        assert!(d.holds_output());
        req.answer.send(Status::Approval).unwrap();
        assert!(d.ready_result(true).is_some());
        assert!(!d.holds_output());
        req.answer.send(Status::Local).unwrap();
        assert!(d.ready_result(true).is_none());
        assert!(d.holds_output());
        req.answer.send(Status::Spoken).unwrap();
        assert!(d.ready_result(true).is_none());
        assert!(!d.holds_output() && !d.busy());
    }

    #[test]
    fn only_a_live_window_request_waits_for_quiet_before_taking_its_receipt() {
        let (send, receive) = mpsc::sync_channel(1);
        let w = WindowPress { used: vec![], parse: |_| None, apply: Box::new(|_,_| panic!()), task: Some(send.clone()) };
        let mut d = Dispatch::default();
        d.thread = Some(send);
        assert!(d.route("Choose an icon", Some(&w), true));
        let req = receive.try_recv().unwrap();
        assert!(d.holding_window());
        req.answer.send(Status::Window(Some(1))).unwrap();
        assert!(d.ready_result(false).is_none() && d.holding_window());
        assert!(d.ready_result(true).is_some() && !d.holding_window());
        assert!(d.route("Pick a theme", Some(&w), true));
        let req = receive.try_recv().unwrap();
        assert!(d.holding_window());
        d.interrupt();
        assert!(!d.holding_window() && !req.current(Instant::now()));
        assert!(d.route("List the tests", None, true));
        assert!(d.busy() && !d.holding_window());
    }

    #[test]
    fn only_a_direct_request_with_a_window_goes_to_the_thread_once() {
        let (send, receive) = mpsc::sync_channel(1);
        let w = WindowPress { used: vec![], parse: |_| None, apply: Box::new(|_,_| panic!()), task: Some(send) };
        let mut d = Dispatch::default();
        assert!(!d.submit("Did the agent finish?", Some(&w)));
        for line in ["Агент, /exit", "Agent: ", "Agent, !cmd", "agent: a\nb"] {
            assert!(!d.submit(line, Some(&w)));
            assert!(!d.route(line, Some(&w), true));
        }
        let natural = "Открой список и выбери второй пункт.";
        assert!(!d.route(natural,Some(&w),false));
        assert!(!d.route("/exit",Some(&w),true));
        assert!(d.route(natural,Some(&w),true));
        let req = receive.try_recv().unwrap();
        assert_eq!(req.words, natural);
        req.answer.send(Status::Approval).unwrap();
        req.answer.send(Status::Replied).unwrap();
        assert!(d.result().is_some() && d.busy());
        assert!(d.result().is_some() && !d.busy());
        assert!(d.route("Попроси агента в треде посчитать 42 плюс 9 без инструментов", Some(&w), true));
        let req = receive.try_recv().unwrap();
        assert_eq!(req.words, "Попроси агента в треде посчитать 42 плюс 9 без инструментов");
        req.answer.send(Status::Replied).unwrap();
        assert!(d.result().is_some());
        assert!(!d.route("Ask the agent in this Thread to /exit", Some(&w), true));
        let ask = "Агент, выбери второй и затем первый.";
        d.route(ask, None, true);
        assert!(receive.try_recv().is_err());
        assert!(d.route(ask, Some(&w), true));
        let request = receive.try_recv().unwrap();
        assert_eq!(request.words, ask);
        assert!(d.result().is_none());
        request.answer.send(Status::Replied).unwrap();
        assert!(d.result().is_some());
        assert!(d.result().is_none());
        d.route(ask, Some(&w), true);
        assert!(receive.try_recv().is_err());
        d.route("Agent, open details", Some(&w), true);
        let waiting = receive.try_recv().unwrap();
        assert!(waiting.current(Instant::now()));
        assert!(!waiting.current(waiting.expires));
        d.interrupt();
        assert!(!waiting.current(Instant::now()));
        drop(waiting);
        drop(receive);
        assert!(d.result().is_none() && !d.busy());
    }
}
