//! A change of the login item that the system has not answered yet.
//!
//! Registering and unregistering are calls to a service of the system (`SMAppService`, the person's `Run` key) that may be slow to answer, and the thread that draws the window must not wait for
//! them. The press of the switch asks on a thread of its own and returns, the row shows the switch where the press put it until the answer comes (`shown`), and a press while one is out is not
//! heard. The model is kept apart from the view so that a test can hold the system's answer with a latch and see that the press does not wait for it.

use super::{LoginItemRow, LoginItemStatus};
use futures::channel::oneshot;

/// What the system answered to a change: how the login item stands now, or the words of its refusal.
pub(super) type Answer = Result<LoginItemStatus, String>;

/// The change that is out with the system, if one is.
#[derive(Default)]
pub(in crate::settings_ui) struct Change {
    /// What the press asked for, until the system has answered.
    wanted: Option<bool>,
}

impl Change {
    /// What the press asked for while the system has not answered it; none when nothing is out.
    pub(in crate::settings_ui) fn pending(&self) -> Option<bool> {
        self.wanted
    }

    /// The press of the switch: `set` is asked of the system on a thread of its own, and the answer to wait for is given back at once. None when a change is out already: the second press is not
    /// heard, as the first one is the person's. A thread that could not be made is an answer too (the system was not asked, and `io_words::why_not_started` says why).
    pub(super) fn ask(&mut self, wanted: bool, set: impl FnOnce(bool) -> Answer + Send + 'static) -> Option<oneshot::Receiver<Answer>> {
        if self.wanted.is_some() {
            return None;
        }
        self.wanted = Some(wanted);
        let (tell, answer) = oneshot::channel();
        let began = std::thread::Builder::new().name("login-item".into()).spawn(move || {
            let _ = tell.send(set(wanted));
        });
        if let Err(error) = began {
            let (tell, answer) = oneshot::channel();
            let _ = tell.send(Err(crate::io_words::why_not_started(&error)));
            return Some(answer);
        }
        Some(answer)
    }

    /// The answer came in: nothing is out any more, and the next press is heard.
    pub(super) fn answered(&mut self) {
        self.wanted = None;
    }
}

/// How the login item stands and what is to be said of it once the system has answered: the status it gave, or `Failed` with the words of its refusal. A change whose thread ended without an
/// answer (the call panicked) is a failure with no words of its own: the row has its own for `Failed`.
pub(super) fn settled(answer: Result<Answer, oneshot::Canceled>) -> (LoginItemStatus, Option<String>) {
    match answer {
        Ok(Ok(status)) => (status, None),
        Ok(Err(why)) => (LoginItemStatus::Failed, Some(why)),
        Err(_) => (LoginItemStatus::Failed, None),
    }
}

/// The row as it is drawn while a change is out: the switch stands where the press put it, and a script that reads the row is told that the system has not answered yet.
pub(super) fn shown(pending: Option<bool>, row: LoginItemRow) -> LoginItemRow {
    match pending {
        Some(wanted) => LoginItemRow { checked: wanted, describe: "pending", ..row },
        None => row,
    }
}
