//! A hook describes the screen. Once a Thread speaks for itself neither a
//! delayed hook nor the original command can identify its next conversation.

use crate::chat::{Event, Hearing, Next};

/// A program that said Over has already given up its transport key. It
/// cannot answer Resend, even if a window was waiting for a replay.
pub(super) fn receive(hearing: &mut Hearing, event: &Event, awake: bool) -> Next {
    if matches!(event, Event::Over) {
        return Next::Take;
    }
    let next = hearing.hear(event);
    // window_resend sends the latest Hello before the last sleep flag.
    // A live wake always follows Asleep(true), including an explicit restart.
    if next == Next::Take && awake && matches!(event, Event::Asleep { on: false }) {
        return Next::Skip;
    }
    next
}

#[derive(Default, PartialEq)]
enum Wake {
    #[default]
    None,
    Sleeping,
    Requested,
    Replay,
    Opening,
    Loading,
}

#[derive(Default)]
pub(super) struct Identity {
    pub(super) announced: bool,
    returned: bool,
    wake: Wake,
    pub(super) interrupted: bool,
}

impl Identity {
    pub(super) fn hear(&mut self, event: &Event, current: Option<&str>) {
        match event {
            Event::Reset => {
                self.announced |= current.is_some();
                self.wake = Wake::Replay;
                self.returned = false;
                self.interrupted = false;
            }
            // A replay during a load reverses the order of the wake flag
            // and the opening Hello. Both must precede the ready Hello.
            Event::Over => self.wake = Wake::None,
            Event::Asleep { on: true } => self.wake = Wake::Sleeping,
            Event::Asleep { on: false } => {
                self.wake = match self.wake {
                    Wake::Sleeping => Wake::Requested,
                    Wake::Opening => Wake::Loading,
                    _ => Wake::None,
                };
            }
            Event::Hello { ready, session, .. } => {
                self.announced = true;
                let same = current.is_some() && current == session.as_deref();
                // Engine::woke reports a successful load without Resumed.
                // Terminal also checks the agent and folder in current.
                if *ready && same && self.wake == Wake::Loading {
                    self.returned = true;
                }
                self.wake = match self.wake {
                    Wake::Requested if !*ready && same => Wake::Loading,
                    Wake::Replay if !*ready && session.is_some() => Wake::Opening,
                    _ => Wake::None,
                };
                if !*ready || !same {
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
    fn a_wake_load_is_bound_to_both_hellos_and_one_transport() {
        let mut identity = Identity::default();
        let session = "branch_8";
        let id = Some(session);
        let opening = hello("worker", false, id);
        let ready = hello("worker", true, id);
        for _ in 0..2 {
            identity.hear(&Event::Reset, None);
            identity.hear(&ready, None);
            identity.hear(&Event::Said { text: "message".into(), fresh: true }, id);
            assert!(!identity.confirmed(true, id, session));
            identity.hear(&Event::Asleep { on: true }, id);
            identity.hear(&Event::Asleep { on: false }, id);
            identity.hear(&opening, id);
            assert!(!identity.confirmed(false, id, session));
            identity.hear(&ready, id);
            assert!(identity.confirmed(true, id, session));
            assert!(!identity.confirmed(true, id, "unrelated"));
        }
        for boundary in [Event::Reset, Event::Over, Event::Asleep { on: true }, hello("other", true, id)] {
            identity.hear(&Event::Asleep { on: true }, id);
            identity.hear(&Event::Asleep { on: false }, id);
            identity.hear(&opening, id);
            identity.hear(&boundary, None);
            identity.hear(&ready, id);
            assert!(!identity.confirmed(true, id, session));
        }
        identity.hear(&Event::Reset, id);
        identity.hear(&opening, None);
        identity.hear(&Event::Asleep { on: false }, id);
        identity.hear(&ready, None);
        assert!(!identity.confirmed(true, id, session));
        identity.hear(&Event::Reset, id);
        identity.hear(&opening, None);
        identity.hear(&Event::Asleep { on: false }, id);
        identity.hear(&ready, id);
        assert!(identity.confirmed(true, id, session));
    }

    #[test]
    fn a_replayed_wake_flag_cannot_reopen_a_ready_thread() {
        let mut hearing = Hearing::default();
        let wake = Event::Asleep { on: false };
        assert_eq!(receive(&mut hearing, &wake, true), Next::Ask);
        assert_eq!(receive(&mut hearing, &Event::Reset, false), Next::Take);
        assert_eq!(receive(&mut hearing, &hello("worker", true, Some("return_3")), false), Next::Take);
        assert_eq!(receive(&mut hearing, &wake, true), Next::Skip);
        assert_eq!(receive(&mut hearing, &Event::Asleep { on: true }, true), Next::Take);
        assert_eq!(receive(&mut hearing, &wake, false), Next::Take);
    }

    #[test]
    fn ending_while_waiting_for_history_never_asks_a_dead_program() {
        let mut hearing = Hearing::default();
        assert_eq!(receive(&mut hearing, &Event::Over, false), Next::Take);
        let mut hearing = Hearing::default();
        assert_eq!(receive(&mut hearing, &hello("worker", false, None), false), Next::Take);
        assert!(hearing.reconnected());
        assert_eq!(receive(&mut hearing, &Event::Beat, false), Next::Skip);
        assert_eq!(receive(&mut hearing, &Event::Over, false), Next::Take);
    }
}
