//! A hook describes the screen. Once a Thread speaks for itself neither a
//! delayed hook nor the original command can identify its next conversation.

use crate::chat::{Event, Hearing, Next};

/// A program that said Over has already given up its transport key. It
/// cannot answer Resend, even if a window was waiting for a replay.
pub(super) fn receive(hearing: &mut Hearing, event: &Event) -> Next {
    if matches!(event, Event::Over) {
        return Next::Take;
    }
    hearing.hear(event)
}

#[derive(Default)]
pub(super) struct Identity {
    pub(super) announced: bool,
    returned: bool,
    pub(super) interrupted: bool,
}

impl Identity {
    pub(super) fn hear(&mut self, event: &Event, current: Option<&str>) {
        match event {
            Event::Reset => {
                self.announced |= current.is_some();
                self.returned = false;
                self.interrupted = false;
            }
            Event::Hello { ready, session, .. } => {
                self.announced = true;
                if !*ready || current != session.as_deref() {
                    self.returned = false;
                    self.interrupted = false;
                }
            }
            // Both a load with zero rows and a resume without history are
            // successful returns. Neither implies permission to send a turn.
            Event::Resumed { .. } => self.returned = current.is_some(),
            _ => {}
        }
    }

    pub(super) fn session<'a>(&self, thread: bool, current: Option<&'a str>, hook: Option<&'a str>, launch: Option<&'a str>) -> Option<&'a str> {
        if thread {
            current.or_else(|| launch.filter(|_| !self.announced))
        } else {
            hook.or(launch)
        }
    }

    pub(super) fn confirmed(&self, ready: bool, current: Option<&str>, requested: &str) -> bool {
        ready && self.returned && current == Some(requested) && crate::sessions::valid_session_id(requested)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hello(who: &str, ready: bool, session: Option<&str>) -> Event {
        Event::Hello { who: who.into(), cwd: "/project".into(), ready, session: session.map(str::to_owned) }
    }

    #[test]
    fn only_the_current_conversation_can_supply_a_return() {
        let mut identity = Identity::default();
        let launch = Some("previous");
        let hook = Some("other");
        assert_eq!(identity.session(false, None, hook, launch), hook);
        assert_eq!(identity.session(true, None, hook, launch), launch);
        for id in ["fresh_7", "next-4"] {
            identity.hear(&Event::Reset, launch);
            assert_eq!(identity.session(true, None, hook, launch), None);
            identity.hear(&hello("worker", false, Some(id)), None);
            assert!(!identity.confirmed(false, Some(id), id));
            identity.hear(&hello("worker", true, Some(id)), Some(id));
            identity.hear(&Event::Resumed { loaded: true, told: 0 }, Some(id));
            identity.hear(&Event::Over, Some(id));
            assert_eq!(identity.session(true, Some(id), None, launch), Some(id));
            assert!(identity.confirmed(true, Some(id), id));
            assert!(!identity.confirmed(true, Some(id), "previous"));
            identity.hear(&hello("another", true, Some(id)), None);
            assert!(!identity.confirmed(true, Some(id), id));
            identity.hear(&hello("another", true, None), Some(id));
            assert_eq!(identity.session(true, None, hook, launch), None);
            assert!(!identity.confirmed(true, Some(id), id));
        }
    }

    #[test]
    fn history_and_a_launch_request_are_not_acknowledgements() {
        let mut identity = Identity::default();
        for id in ["valid-11", "--command", "two words", "../escape", ""] {
            identity.hear(&Event::Reset, Some("before"));
            identity.hear(&hello("isolated", true, Some(id)), None);
            assert!(!identity.confirmed(true, Some(id), id));
            identity.hear(&Event::Resumed { loaded: false, told: 0 }, Some(id));
            assert_eq!(identity.confirmed(true, Some(id), id), crate::sessions::valid_session_id(id));
        }
    }

    #[test]
    fn ending_while_waiting_for_history_never_asks_a_dead_program() {
        let mut hearing = Hearing::default();
        assert_eq!(receive(&mut hearing, &Event::Over), Next::Take);
        let mut hearing = Hearing::default();
        assert_eq!(receive(&mut hearing, &hello("worker", false, None)), Next::Take);
        assert!(hearing.reconnected());
        assert_eq!(receive(&mut hearing, &Event::Beat), Next::Skip);
        assert_eq!(receive(&mut hearing, &Event::Over), Next::Take);
    }
}
