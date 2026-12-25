//! A spoken request can go only to the Thread holding the current window.
//! Only a fixed status comes back. Never upload an agent's text or tool output.
use super::*;

pub(crate) fn trace_delivery(accepted: bool) {
    if std::env::var_os("CURSIO_VOICE_PROBE_WORDS").is_some() {
        println!("{}", if accepted { "voice_thread_task_accepted" } else { "voice_thread_tools_pending" });
    }
}

pub(crate) struct Request {
    pub words: String,
    pub answer: mpsc::SyncSender<Status>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Status { Replied, Refused, Check, Approval }

impl Status {
    fn speech(self, ru: bool) -> &'static str {
        match (self, ru) {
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

#[derive(Default)]
pub(super) struct Dispatch {
    used: Vec<String>,
    pending: Option<(Receiver<Status>, bool)>,
}

impl Dispatch {
    pub(super) fn busy(&self) -> bool { self.pending.is_some() }

    pub(super) fn submit(&mut self, line: &str, window: Option<&WindowPress>) -> bool {
        let Some((task, ru)) = addressed(line) else { return false };
        let Some(send) = window.and_then(|w| w.task.as_ref()) else { return true };
        let key = task.trim_end_matches(['.', '!', '?']).to_lowercase();
        if self.busy() || key.is_empty() || self.used.contains(&key) { return true }
        let (answer, result) = mpsc::sync_channel(1);
        self.used.push(key);
        let _ = send.try_send(Request { words: task.to_string(), answer });
        self.pending = Some((result, ru));
        true
    }

    pub(super) fn result(&mut self) -> Option<&'static str> {
        let (reply, ru) = self.pending.as_ref()?;
        let status = match reply.try_recv() {
            Ok(value) => value,
            Err(mpsc::TryRecvError::Disconnected) => Status::Refused,
            Err(mpsc::TryRecvError::Empty) => return None,
        };
        let say = status.speech(*ru);
        self.pending = None;
        Some(say)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_direct_request_with_a_window_goes_to_the_thread_once() {
        let (send, receive) = mpsc::sync_channel(1);
        let w = WindowPress { used: vec![], parse: |_| None, apply: Box::new(|_,_| panic!()), task: Some(send) };
        let mut d = Dispatch::default();
        for line in ["Did the agent finish?", "Агент, /exit", "Agent: ", "Agent, !cmd", "agent: a\nb"] {
            assert!(!d.submit(line, Some(&w)));
        }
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
        drop(receive);
        assert_eq!(d.result(), Some(Status::Refused.speech(false)));
    }
}
