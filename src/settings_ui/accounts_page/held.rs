//! A read of the accounts that a test holds on its way back to the window. The read has read the files when it waits, so what it says is what the store said when it began, and the window hears of it when the
//! test lets it come (`Held::come`) or lets go of the hold: a late reply, at the moment the test chooses and not the moment the machine happens to be slow.

use futures::FutureExt as _;
use futures::channel::oneshot;
use futures::future::Shared;

/// What a held read waits for: it is ready when the test lets the reads come or lets go of `Held`, and it stays ready, so that every read that begins after that passes at once.
pub(super) type Wait = Shared<oneshot::Receiver<()>>;

/// The hold on the reads of one window (`SettingsView::accounts_hold_reads`).
pub(in crate::settings_ui) struct Held(Option<oneshot::Sender<()>>);

impl Held {
    /// A hold, and what the reads that it holds wait for.
    pub(super) fn new() -> (Held, Wait) {
        let (open, wait) = oneshot::channel();
        (Held(Some(open)), wait.shared())
    }

    /// Lets the reads that wait come back to the window, and every read after them.
    pub(in crate::settings_ui) fn come(&mut self) {
        if let Some(open) = self.0.take() {
            let _ = open.send(());
        }
    }
}
