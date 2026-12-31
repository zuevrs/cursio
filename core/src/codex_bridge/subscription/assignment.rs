//! A spoken request can go only to the Thread holding the current window.
//! Only a fixed status comes back. Never upload an agent's text or tool output.
use super::*;

pub fn tracing() -> bool {
    std::env::var_os("CURSIO_VOICE_PROBE_WORDS").is_some()
}

pub struct Request {
    expires: Instant,
    pub cancelled: Arc<AtomicBool>,
    pub words: String,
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
    Window(Option<u8>), WindowTitle(u8), WindowCovered(u8),
}

impl Status {
    pub fn window_receipt(self) -> Option<WindowReceipt> {
        match self {
            Self::Window(n) => Some(WindowReceipt::Verified(n)),
            Self::WindowTitle(n) => Some(WindowReceipt::NeedsTitle(n)),
            Self::WindowCovered(n) => Some(WindowReceipt::Covered(n)),
        }
    }

    pub fn speech(self, ru: bool) -> String {
        match (self, ru) {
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
        }.to_owned()
    }
}

// A flag belongs to exactly one attempt. Reopening the microphone or
// granting a new window can never clear the flag seen by an old station.
#[derive(Default)]
pub(super) struct Fence {
    generation: std::sync::atomic::AtomicU64,
    active: std::sync::Mutex<Option<Arc<AtomicBool>>>,
}

impl Fence {
    pub(super) fn generation(&self) -> u64 { self.generation.load(Ordering::Acquire) }

    pub(super) fn invalidate(&self) {
        let mut active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        self.generation.fetch_add(1, Ordering::AcqRel);
        if let Some(flag) = active.take() { flag.store(true, Ordering::Release); }
    }

    pub(super) fn register(&self, generation: u64) -> Option<Arc<AtomicBool>> {
        let mut active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        if self.generation() != generation { return None }
        let flag = Arc::new(AtomicBool::new(false));
        *active = Some(flag.clone());
        Some(flag)
    }
}

struct Pending {
    reply: Receiver<Status>,
    ru: bool,
    cancelled: Arc<AtomicBool>,
}

#[derive(Default)]
pub(super) struct Dispatch {
    pending: Option<Pending>,
    pub(super) armed: Option<Arc<AtomicBool>>,
    receipt: Option<(WindowReceipt, bool)>,
    replay: bool,
    status_id: Option<u64>,
    speech_deadline: Option<Instant>,
}

impl Dispatch {
    pub(super) fn busy(&self) -> bool { self.pending.is_some() || self.replay }

    pub(super) fn repeat(&mut self) {
        self.replay = self.receipt.is_some() && self.pending.is_none();
    }

    pub(super) fn route(&mut self, line: &str, window: Option<&WindowPress>, delegated: bool) -> bool {
        if !delegated || !intent::eligible(line) || self.busy() { return false }
        let Some(send) = window.and_then(|w| w.task.as_ref()) else { return false };
        let ru = line.contains(|c| matches!(c, 'а'..='я' | 'А'..='Я' | 'Ё' | 'ё'));
        let (answer, reply) = mpsc::sync_channel(2);
        let cancelled = self.armed.take().unwrap_or_default();
        if cancelled.load(Ordering::Acquire) { return false }
        let accepted = send.try_send(Request {
            words: line.to_owned(), answer, cancelled: cancelled.clone(), expires: Instant::now() + SECOND * 4,
        }).is_ok();
        // A full or closed recipient drops the sender. The ordinary result
        // path reports an unverified outcome without resubmitting the work.
        self.receipt = None;
        self.pending = Some(Pending { reply, ru, cancelled });
        accepted
    }

    pub(super) fn interrupt(&mut self) {
        self.replay = false;
        self.status_id = None;
        self.speech_deadline = None;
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

    pub(super) fn result(&mut self) -> Option<String> {
        if std::mem::take(&mut self.replay) {
            let (summary, ru) = self.receipt?;
            return Some(summary.status().speech(ru))
        }
        let pending = self.pending.as_ref()?;
        if pending.cancelled.load(Ordering::Acquire) {
            self.interrupt();
            return None
        }
        let status = match pending.reply.try_recv() {
            Ok(status) => status,
            Err(mpsc::TryRecvError::Disconnected) => Status::Window(None),
            Err(mpsc::TryRecvError::Empty) => return None,
        };
        let ru = pending.ru;
        self.receipt = status.window_receipt().map(|receipt| (receipt, ru));
        self.pending = None;
        Some(status.speech(ru))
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
    fn only_a_delegation_reaches_the_recipient_and_a_closed_inbox_never_retries() {
        let (send, inbox) = mpsc::sync_channel(1);
        let window = WindowPress { task: Some(send), used: vec![], parse: |_| None, apply: Box::new(|_, _| unreachable!()) };
        let mut dispatch = Dispatch::default();
        let line = "Создай файл \"notes.txt\". Проверь, почему падает тест?\n".repeat(100);
        assert!(!dispatch.route(&line, Some(&window), false));
        assert!(inbox.try_recv().is_err());
        assert!(dispatch.route(&line, Some(&window), true));
        let request = inbox.try_recv().unwrap();
        assert_eq!(request.words, line);
        assert!(!dispatch.route(&line, Some(&window), true));
        dispatch.interrupt();
        assert!(!request.current(Instant::now()));
        assert!(inbox.try_recv().is_err());
        drop(inbox);
        assert!(!dispatch.route(&line, Some(&window), true));
        assert_eq!(dispatch.result(), Some(Status::Window(None).speech(true)));
        assert!(dispatch.result().is_none() && !dispatch.busy());
    }
}
