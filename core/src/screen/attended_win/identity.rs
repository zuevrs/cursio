//! Which window it is, and whether it still is.
//!
//! A window handle alone names nothing for long: Windows hands the same number to a later window once the first is gone, and the same program number to a later
//! program once the first has ended. A target is therefore four facts together: the handle, the program that owns the window, WHEN that program started, and the
//! thread that made the window. The token that the host keeps in a lease is those four facts in one string, in one spelling only, so that two strings are the same
//! window exactly when they are the same text.
//!
//! The token is not a secret and not a proof: anybody who knows the four numbers can write it. It only says what the host believes it was shown, and
//! [`verify`] asks Windows whether that is still so, every time something is about to be done.

use super::backend::{Backend, Hwnd, Process, ProcessFacts, WindowFacts};
use super::wire::Refusal;

/// The spelling of a token begins with this, so that a later spelling is told from this one.
const PREFIX: &str = "w1";

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Identity {
    pub hwnd: Hwnd,
    pub pid: u32,
    /// When the program started, in the ticks that Windows counts its creation time in.
    pub started: u64,
    pub thread: u32,
}

impl Identity {
    pub(super) fn of(window: &WindowFacts, process: &ProcessFacts) -> Identity {
        Identity { hwnd: window.hwnd, pid: process.pid, started: process.started, thread: window.thread }
    }

    pub(super) fn token(&self) -> String {
        format!("{PREFIX}:{:x}:{:x}:{:x}:{:x}", self.hwnd, self.pid, self.started, self.thread)
    }

    /// Reads a token. Only the spelling that [`Identity::token`] writes is taken: lower case, no leading zeros, nothing before or after.
    pub(super) fn parse(token: &str) -> Result<Identity, Refusal> {
        let bad = || Refusal::new("bad_token", "that is not the name of a window that this adapter made");
        let mut parts = token.split(':');
        if parts.next() != Some(PREFIX) {
            return Err(bad());
        }
        let mut number = || -> Result<u64, Refusal> {
            let text = parts.next().ok_or_else(bad)?;
            if text.is_empty() || text.len() > 16 || !text.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b)) {
                return Err(bad());
            }
            u64::from_str_radix(text, 16).map_err(|_| bad())
        };
        let (hwnd, pid, started, thread) = (number()?, number()?, number()?, number()?);
        if parts.next().is_some() || hwnd == 0 || pid == 0 {
            return Err(bad());
        }
        let identity = Identity { hwnd, pid: u32::try_from(pid).map_err(|_| bad())?, started, thread: u32::try_from(thread).map_err(|_| bad())? };
        // One window, one spelling: `w1:0100:...` and `w1:100:...` must not be two leases for the same window.
        if identity.token() != token {
            return Err(bad());
        }
        Ok(identity)
    }
}

/// What a verified target looks like right now.
#[derive(Clone, Debug)]
pub(super) struct Live {
    pub window: WindowFacts,
    pub process: ProcessFacts,
}

/// Asks Windows whether `identity` still names the window it was made for: the window is there and is a top-level one, the program that owns it is the same program
/// (the same number AND the same start), and, when the class of the window was kept, it is the same class. Any other answer ends the target for good.
pub(super) fn verify(backend: &impl Backend, identity: &Identity, class: Option<&str>) -> Result<Live, Refusal> {
    let Some(window) = backend.window(identity.hwnd) else {
        return Err(Refusal::new("window_gone", "that window is gone"));
    };
    if window.root != identity.hwnd {
        return Err(Refusal::new("not_top_level", "that is a part of a window, not a window"));
    }
    if window.pid != identity.pid || window.thread != identity.thread || class.is_some_and(|class| class != window.class) {
        return Err(Refusal::new("window_reused", "the number of that window now belongs to another window"));
    }
    match backend.process(identity.pid) {
        Process::Gone => Err(Refusal::new("process_gone", "the program of that window has ended")),
        Process::Denied => Err(Refusal::new("inaccessible", "Windows does not let Cursio look at that program")),
        Process::Alive(process) if process.started != identity.started => {
            Err(Refusal::new("process_replaced", "a different program now has the number of the one that was approved"))
        }
        Process::Alive(process) => Ok(Live { window, process }),
    }
}
