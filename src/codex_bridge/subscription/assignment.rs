//! A spoken request can go only to the Thread holding the current window.
//! Only a fixed status comes back. Never upload an agent's text or tool output.
use super::*;

pub(crate) fn tracing() -> bool {
    std::env::var_os("CURSIO_VOICE_PROBE_WORDS").is_some()
}

pub(crate) fn trace_delivery(accepted: bool) {
    if tracing() {
        println!("{}", if accepted { "voice_thread_task_accepted" } else { "voice_thread_tools_pending" });
    }
}

pub(crate) struct Request {
    expires: Instant,
    pub(crate) cancelled: Arc<AtomicBool>,
    pub words: String,
    pub muted: Arc<AtomicBool>,
    pub answer: mpsc::SyncSender<Status>,
}

impl Request {
    pub(crate) fn current(&self, now: Instant) -> bool {
        now < self.expires && !self.cancelled.load(Ordering::Acquire)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Status { Local, Spoken, Replied, Refused, Check, Approval }

impl Status {
    fn speech(self, ru: bool) -> &'static str {
        match (self, ru) {
            (Self::Local | Self::Spoken, _) => unreachable!(),
            (Self::Replied, true) => "Агент ответил в треде.",
            (Self::Replied, false) => "The agent replied in the Thread.",
            (Self::Refused, true) => "Не удалось передать поручение агенту.",
            (Self::Refused, false) => "Could not send the request to the agent.",
            (Self::Check, true) => "Проверь результат в треде.",
            (Self::Check, false) => "Check the result in the Thread.",
            (Self::Approval, true) => "Агент ждёт подтверждения на экране.",
            (Self::Approval, false) => "The agent needs your approval on screen.",
        }
    }
}

pub(super) fn explicit(line: &str) -> bool { addressed(line).is_some() }

fn addressed(line: &str) -> Option<(&str, bool)> {
    let (name, rest) = line.trim().split_once(char::is_whitespace)?;
    let ru = match name.trim_end_matches([',', ':']).to_lowercase().as_str() {
        "агент" => true,
        "agent" => false,
        _ => return None,
    };
    let task = rest.trim();
    if task.is_empty() || task.len() > 512 || task.contains(char::is_control)
        || task.starts_with(['/', '!', '@']) { return None }
    Some((task, ru))
}

// The current Thread is already the addressee. Keep the actual request,
// including its original spelling and constraints. Never strip a named agent.
fn to_current_thread(line: &str) -> &str {
    for lead in ["попроси агента в треде ", "передай агенту в треде ", "ask the agent in this thread to ", "ask the agent in the thread to "] {
        if line.get(..lead.len()).is_some_and(|s| s.to_lowercase() == lead) {
            return line[lead.len()..].trim_start();
        }
    }
    line
}

#[derive(Default)]
pub(super) struct Dispatch {
    used: Vec<String>,
    pub(super) thread: Option<mpsc::SyncSender<Request>>,
    pub(super) muted: Arc<AtomicBool>,
    pub(super) reading: bool,
    pending: Option<(Receiver<Status>, bool, Arc<AtomicBool>)>,
}

impl Dispatch {
    pub(super) fn new_turn(&mut self) {
        self.interrupt();
        // A fresh user stream can legitimately repeat an earlier request.
        self.used.clear();
    }

    pub(super) fn busy(&self) -> bool { self.pending.is_some() }

    #[cfg(test)]
    fn submit(&mut self, line: &str, window: Option<&WindowPress>) -> bool {
        self.route(line, window, false)
    }

    pub(super) fn route(&mut self, line: &str, window: Option<&WindowPress>, handoff: bool) -> bool {
        let line = line.trim();
        let (task, ru) = match addressed(line) {
            Some(explicit) => explicit,
            None if handoff && !line.is_empty() && line.len() <= 512 && !line.contains(char::is_control)
                && !line.starts_with(['/', '!', '@']) && !line.ends_with('?')
                && !matches!(line.split_whitespace().next().unwrap_or("").trim_end_matches([',',':']).to_lowercase().as_str(), "agent" | "агент")
                => (line, line.contains(['а','е','и','о','у','я'])),
            _ => return false,
        };
        let task = to_current_thread(task);
        if line.contains(char::is_control) || task.is_empty() || task.ends_with('?')
            || task.trim_start_matches(['"', '«', '\'', '`', ' ']).starts_with(['/', '!', '@', '#', '$']) { return false }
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
        let _ = send.try_send(Request {
            muted: self.muted.clone(),
            words: task.to_string(), answer, cancelled: cancelled.clone(), expires: Instant::now() + SECOND * 4,
        });
        self.pending = Some((result, ru, cancelled));
        true
    }

    pub(super) fn interrupt(&mut self) {
        // Drop queued speech too. The UI may already have accepted the task.
        if let Some((_, _, cancelled)) = self.pending.take() {
            cancelled.store(true, Ordering::Release);
            self.reading = false;
            self.muted.store(false, Ordering::Release);
        }
    }

    pub(super) fn result(&mut self) -> Option<&'static str> {
        let (reply, ru, _) = self.pending.as_ref()?;
        let status = match reply.try_recv() {
            Ok(value) => value,
            Err(mpsc::TryRecvError::Disconnected) => Status::Refused,
            Err(mpsc::TryRecvError::Empty) => return None,
        };
        if status == Status::Local {
            self.reading = true;
            return None;
        }
        self.reading = false;
        if status == Status::Spoken {
            self.pending = None;
            return None;
        }
        let say = status.speech(*ru);
        if status != Status::Approval { self.pending = None; }
        Some(say)
    }
}

impl Drop for Dispatch {
    fn drop(&mut self) { self.interrupt(); }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn only_a_direct_request_with_a_window_goes_to_the_thread_once() {
        let (send, receive) = mpsc::sync_channel(1);
        let w = WindowPress { used: vec![], parse: |_| None, apply: Box::new(|_,_| panic!()), task: Some(send) };
        let mut d = Dispatch::default();
        for line in ["Did the agent finish?", "Агент, /exit", "Agent: ", "Agent, !cmd", "agent: a\nb"] {
            assert!(!d.submit(line, Some(&w)));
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
        assert_eq!(req.words, "посчитать 42 плюс 9 без инструментов");
        req.answer.send(Status::Replied).unwrap();
        assert!(d.result().is_some());
        assert!(!d.route("Ask the agent in this Thread to /exit", Some(&w), true));
        let ask = "Агент, выбери второй и затем первый.";
        d.submit(ask, None);
        assert!(receive.try_recv().is_err());
        assert!(d.submit(ask, Some(&w)));
        let request = receive.try_recv().unwrap();
        assert_eq!(request.words, "выбери второй и затем первый.");
        assert!(d.result().is_none());
        request.answer.send(Status::Replied).unwrap();
        assert!(d.result().is_some());
        assert!(d.result().is_none());
        d.submit(ask, Some(&w));
        assert!(receive.try_recv().is_err());
        d.submit("Agent, open details", Some(&w));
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
