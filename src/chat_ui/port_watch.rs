//! Whether the server that a Thread names is still there (b2653). The chip `127.0.0.1:3000 Open` over the field is made of an address that the Thread's words name
//! (`cursor::session_localhost_url`): a scan of what was said, which knows nothing of what has happened since, so a server that the session started and that has stopped kept
//! its chip for good. The chip is offered while something listens on the port: a connection to the loopback addresses that a task makes and lets go of at once, made again when
//! the answer is a few seconds old, and never waited for by a frame (a port that nothing listens on is never drawn, and one that does has its chip from the frame after the
//! answer). A Thread of another computer is not asked: its port is not one of this computer's, and it keeps the chip that it had.
//!
//! What is known is plain data that is told the time (`PortWatch`), so that a test needs no window; `ChatView::server_listens` is the one place that asks and starts the task.

use super::*;
use std::net::{Ipv6Addr, SocketAddr, TcpStream};

/// How long an answer holds before the port is asked again: a server that stops loses its chip within this, and one that listens is asked no oftener.
pub(super) const STALE: Duration = Duration::from_secs(5);

/// How long a question that has had no answer is waited for before it is asked again (the task was lost with its window).
const LOST: Duration = Duration::from_secs(15);

/// How long a connection is waited for, at each of the two loopback addresses: a port of this computer answers at once, and one that nothing listens on says so at once on a Unix and
/// after the time that the system takes for it on Windows.
const WAIT: Duration = Duration::from_millis(300);

/// What is known of the port that the chip names now.
#[derive(Clone, Copy, Debug)]
enum Known {
    /// The question is out since `since`; `before` is what the last answer said, which holds meanwhile (a chip that stands does not go and come back at each question).
    Asking { since: Instant, before: bool },
    /// The answer, and when it came.
    Answered { listens: bool, at: Instant },
}

/// Whether the port that a Thread's chip names listens, as far as is known: one port at a time, the one that the Thread names last.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct PortWatch {
    state: Option<(u16, Known)>,
    /// The view was woken for an answer that is old, and no frame has asked since (`wake`).
    woken: bool,
}

impl PortWatch {
    /// What the chip of `port` does at `now`: whether it is offered, and whether the port is to be asked now (the caller starts the question and tells the answer with `answered`).
    /// A port that was never asked is not offered; one whose answer is old is asked again, and the old answer stands until the new one comes; one whose question is out is not asked a second
    /// time, unless the question is lost (`LOST`).
    pub(super) fn ask(&mut self, port: u16, now: Instant) -> (bool, bool) {
        // A frame asks: the next old answer wakes the view again.
        self.woken = false;
        #[cfg(test)]
        if pretended(port) {
            return (true, false);
        }
        match self.state {
            Some((held, Known::Answered { listens, at })) if held == port => {
                if now.saturating_duration_since(at) < STALE {
                    return (listens, false);
                }
                self.state = Some((port, Known::Asking { since: now, before: listens }));
                (listens, true)
            }
            Some((held, Known::Asking { since, before })) if held == port => {
                if now.saturating_duration_since(since) < LOST {
                    return (before, false);
                }
                self.state = Some((port, Known::Asking { since: now, before }));
                (before, true)
            }
            _ => {
                self.state = Some((port, Known::Asking { since: now, before: false }));
                (false, true)
            }
        }
    }

    /// Whether the beat of a second has anything to do here: an answer that is not old yet, or is old and has not woken the view. A port that is not watched, one whose question is out (its answer
    /// draws the view itself) and one that has woken the view and has not been asked since are none: the beat is not kept for them.
    pub(super) fn counts_time(&self) -> bool {
        matches!(self.state, Some((_, Known::Answered { .. }))) && !self.woken
    }

    /// The answer to a question about `port`. An answer that comes late, when the Thread names another port, says nothing of that one and is dropped.
    pub(super) fn answered(&mut self, port: u16, listens: bool, now: Instant) {
        if self.state.is_some_and(|(held, _)| held == port) {
            self.state = Some((port, Known::Answered { listens, at: now }));
        }
    }

    /// Whether the view is to be drawn now, for the answer is old and the next frame asks again: the beat of a second that the view has wakes it for that, for a Thread at rest draws no frame of its own.
    /// It is said once, and again only after a frame has asked (`ask`): a view whose frames never ask (the Thread names no server any more, or its foot is not drawn) is not drawn at every beat for it.
    pub(super) fn wake(&mut self, now: Instant) -> bool {
        let old = matches!(self.state, Some((_, Known::Answered { at, .. })) if now.saturating_duration_since(at) >= STALE);
        let wake = old && !self.woken;
        self.woken |= old;
        wake
    }
}

/// Whether something of this computer listens on `port`: a connection to the loopback addresses (the IPv4 one first, then the IPv6 one, for a server that `localhost` names may be on either), let
/// go of at once. It waits, so it is asked of a task and never of a frame.
pub(super) fn listens_on(port: u16) -> bool {
    [SocketAddr::from(([127, 0, 0, 1], port)), SocketAddr::from((Ipv6Addr::LOCALHOST, port))].iter().any(|address| TcpStream::connect_timeout(address, WAIT).is_ok())
}

#[cfg(test)]
thread_local! {
    /// The ports that a test's window takes for ones that listen, for the rest of the test (`pretend_listening`).
    static PRETENDED: std::cell::RefCell<Vec<u16>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// For a test whose window draws the chip of a server that nothing runs (the height of the foot with every piece in it): `port` is taken for one that listens, at once, with no question asked, until the
/// answer is dropped (a test that is run on a thread that another test used leaves nothing behind for it).
#[cfg(test)]
#[must_use = "the port is taken for one that listens until this is dropped"]
pub(super) fn pretend_listening(port: u16) -> Pretending {
    PRETENDED.with(|ports| ports.borrow_mut().push(port));
    Pretending(port)
}

/// What `pretend_listening` answers with.
#[cfg(test)]
pub(super) struct Pretending(u16);

#[cfg(test)]
impl Drop for Pretending {
    fn drop(&mut self) {
        PRETENDED.with(|ports| {
            let mut ports = ports.borrow_mut();
            if let Some(at) = ports.iter().position(|port| *port == self.0) {
                ports.remove(at);
            }
        });
    }
}

#[cfg(test)]
fn pretended(port: u16) -> bool {
    PRETENDED.with(|ports| ports.borrow().contains(&port))
}

impl ChatView {
    /// Whether the chip of the server at `host_port` (`127.0.0.1:3000`, as `session_localhost_url` says it) is offered now: where the Thread is of this computer, whether something
    /// listens on that port. It is asked of a task (`listens_on`) when the answer is none or old, and the frame that asks is not held up: until the answer comes the chip is not
    /// offered, and when it comes the window is told to draw. A Thread of another computer keeps its chip, for what listens there is not asked from here; an address with no port in it
    /// is no server.
    pub(super) fn server_listens(&mut self, host_port: &str, cx: &mut Context<Self>) -> bool {
        if !self.local {
            return true;
        }
        let Some(port) = host_port.rsplit(':').next().and_then(|digits| digits.parse::<u16>().ok()) else {
            return false;
        };
        let (listens, ask) = self.ports.ask(port, widgets::now());
        if ask {
            cx.spawn(async move |this, cx| {
                let found = cx.background_executor().spawn(async move { listens_on(port) }).await;
                this.update(cx, |view, cx| {
                    view.ports.answered(port, found, widgets::now());
                    view.keep_time(cx);
                    cx.notify();
                })
                .ok();
            })
            .detach();
        }
        self.keep_time(cx);
        listens
    }
}
