use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

/// Once attached, only the window route can supply new work. A disconnected
/// window must never fall back to a phrase queued before attachment.
pub(super) fn next<T>(thread: Option<&Receiver<T>>, window: Option<&Receiver<T>>) -> Option<T> {
    window.or(thread)?.try_recv().ok()
}

#[derive(Debug, PartialEq)]
pub(super) enum Admission {
    Retire,
    Wait,
    Send,
}

pub(super) fn admit(current: bool, tools_pending: bool, working: Option<bool>) -> Admission {
    if !current {
        Admission::Retire
    } else if tools_pending || working != Some(false) {
        Admission::Wait
    } else {
        Admission::Send
    }
}

/// Bound the reply subscription even if the worker vanishes without an end
/// event. Expiry releases the reader, never retries the accepted operation.
pub(super) fn stale(sent: Instant, now: Instant) -> bool {
    now.saturating_duration_since(sent) >= Duration::from_secs(180)
}

use crate::codex_bridge::subscription::assignment::Status;
use crate::session::Outcome;
use crate::voice::turns::Seen;

#[derive(Debug, PartialEq)]
pub(super) enum Response {
    Wait,
    Signal(Status),
    Read(String),
}

/// Drain one UI beat before announcing an approval. It may have closed
/// already, or the same batch may contain the final answer.
pub(super) fn response(outcome: Option<Outcome>, events: impl Iterator<Item = Seen>, expired: bool) -> Response {
    match outcome {
        Some(Outcome::NotSent) => return Response::Signal(Status::Refused),
        Some(Outcome::Unsure) => return Response::Signal(Status::Check),
        _ => {}
    }
    let mut approval = false;
    for event in events {
        match event {
            Seen::Asks { open, .. } => approval = open,
            Seen::Replied { text, .. } => return Response::Read(text),
            Seen::Lost { .. } | Seen::Ended { .. } => return Response::Signal(Status::Check),
            _ => {}
        }
    }
    if expired {
        Response::Signal(Status::Check)
    } else if approval {
        Response::Signal(Status::Approval)
    } else {
        Response::Wait
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc::sync_channel;

    #[test]
    fn only_a_completed_turn_can_be_read_and_a_new_call_can_repeat_it() {
        use crate::chat::{Event, How};
        use crate::voice::turns::{Call, ReplyTap, TurnId};
        for (number, how, expected) in [
            (1, How::Failed, Response::Signal(Status::Check)),
            (2, How::Stopped, Response::Signal(Status::Check)),
            (3, How::Fine, Response::Read(String::from("result"))),
        ] {
            let mut tap = ReplyTap::new();
            tap.arm(TurnId::for_direct(Call(number), 1), "inspect");
            let events = [
                Event::User { text: "inspect".into(), queued: false, files: Vec::new() },
                Event::Said { text: "result".into(), fresh: true },
                Event::Done { how, words: String::new(), secs: 0 },
            ];
            assert_eq!(response(None, events.iter().flat_map(|event| tap.observe(event)), false), expected);
            assert_eq!(response(None, events.iter().flat_map(|event| tap.observe(event)), false), Response::Wait);
        }
    }

    #[test]
    fn completion_in_the_last_batch_wins_over_timeout_and_old_approval() {
        use crate::voice::turns::{Call, TurnId};
        let turn = TurnId::for_direct(Call(1), 1);
        let ask = |open| Seen::Asks { turn, open };
        let reply = Seen::Replied { turn, text: String::from("result") };
        assert_eq!(response(None, [ask(true), ask(false)].into_iter(), false), Response::Wait);
        assert_eq!(response(None, [ask(true)].into_iter(), false), Response::Signal(Status::Approval));
        assert_eq!(response(Some(Outcome::Heard), [ask(true), ask(false), reply.clone()].into_iter(), true),
            Response::Read(String::from("result")));
        for (outcome, status) in [(Outcome::NotSent, Status::Refused), (Outcome::Unsure, Status::Check)] {
            assert_eq!(response(Some(outcome), [reply.clone()].into_iter(), false), Response::Signal(status));
        }
        assert_eq!(response(None, std::iter::empty(), true), Response::Signal(Status::Check));
    }

    #[test]
    fn attachment_isolates_inboxes_even_on_disconnect() {
        let (old, thread) = sync_channel(1);
        let (new, window) = sync_channel(1);
        old.send("other assistant").unwrap();
        for _ in 0..3 {
            new.send("inspect selection").unwrap();
            assert_eq!(next(Some(&thread), Some(&window)), Some("inspect selection"));
            assert_eq!(next(Some(&thread), Some(&window)), None);
        }
        drop(new);
        assert_eq!(next(Some(&thread), Some(&window)), None);
        assert_eq!(next(Some(&thread), None), Some("other assistant"));
    }

    #[test]
    fn cancellation_during_overlap_does_not_replay_when_idle() {
        use Admission::*;
        for busy in [Some(true), None] {
            assert_eq!(admit(true, false, busy), Wait);
        }
        assert_eq!(admit(true, true, Some(false)), Wait);
        assert_eq!(admit(false, false, Some(false)), Retire);
        assert_eq!(admit(true, false, Some(false)), Send);
    }

    #[test]
    fn replacement_has_its_own_deadline() {
        let start = Instant::now();
        let later = start + Duration::from_secs(180);
        assert!(stale(start, later));
        assert!(!stale(later, later));
    }
}
