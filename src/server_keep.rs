//! The programs of a tab that a person closed stay alive for a while, and `Reopen Closed Tab` brings back the same ones.
//!
//! Closing a tab used to end its programs at once (`Request::Close`), so a tab that was reopened was a new shell in the same folder and whatever ran in the old one (a
//! build, a server, a counter) began again from nothing. A window that has the keeping on (`closed_tab_keep_secs`, ten minutes unless the file says otherwise) says
//! `Request::Keep` for each pane of the closed tab instead, and the server keeps the pane exactly as it is: its program, its screen, the pane that started it and the
//! panes that it started. The one thing that changes is what it says of itself: `PaneInfo::kept_secs` is the seconds that are left, and every window is told the pane
//! `Appeared` once more. A window that has the pane in a tab takes it out (the tab is closed there too, and its person may reopen it from that window), a window that does
//! not hold it leaves it alone, and a window that comes up while it is kept finds it in its welcome with the seconds and gives it no tab (`workspace::closed_kept`).
//!
//! A kept pane ends in one of four ways, and only the first three are the server's own:
//! - its seconds are over: it is ended as a close ends it (`close_subtree`, the panes that it started with it, and every window is told `Gone`);
//! - its program ends by itself: there is nothing left to keep, and it is ended the same way at the next look of `watch_panes`, less than a second later;
//! - the server ends (a restart, `shutdown`): every pane goes with it, kept or not, and a window that offers Reopen finds the pane gone and starts a new program;
//! - a window takes it back (`Request::Keep` with 0 seconds, or an `Attach`, which says that a window shows it): it is an ordinary pane again, and every window is
//!   told. A close that comes while the pane is kept (`Request::Close`) ends it at once, as it ends any pane.
//!
//! The time is a moment of the server's own clock (`Instant`), taken when the request is heard, and every function that reads it is given `now`, so that a test does not wait.

use super::*;

impl Pane {
    /// How many whole seconds this pane is kept for yet, as of `now`: none for a pane that is not kept. Counted up, so that a pane that is kept at all never says 0.
    pub(super) fn kept_secs(&self, now: Instant) -> Option<u32> {
        let until = (*lock(&self.kept))?;
        let left = until.saturating_duration_since(now);
        let whole = left.as_secs() + u64::from(left.subsec_nanos() > 0);
        Some(u32::try_from(whole).unwrap_or(u32::MAX).max(1))
    }

    /// Whether this pane is kept, whatever is left of the time.
    fn is_kept(&self) -> bool {
        lock(&self.kept).is_some()
    }

    /// Whether this pane is kept and its time is over at `now`.
    fn kept_over(&self, now: Instant) -> bool {
        (*lock(&self.kept)).is_some_and(|until| until <= now)
    }
}

impl Server {
    /// Keeps the pane `id` alive for `secs` seconds from `now`, in no window (`Request::Keep`), or, with 0, takes it back from the keeping. Every window is told what changed
    /// as the pane having `Appeared`, with the seconds that are left (`PaneInfo::kept_secs`), or with 0 when it was taken back (a window that was never told it was kept would
    /// take a pane that `Appeared` for a new one). A pane that is not kept and is asked to be taken back says nothing: there is no change to tell. The panes that this pane
    /// started are not touched: they go on, and they end with it when its time is over.
    pub(super) fn keep_pane(&self, id: u32, secs: u32, now: Instant) -> Result<(), String> {
        let pane = self.pane(id).ok_or("no such pane")?;
        let until = (secs > 0).then(|| now + Duration::from_secs(u64::from(secs)));
        let before = std::mem::replace(&mut *lock(&pane.kept), until);
        if until.is_some() {
            self.tell_everyone(&Reply::Appeared(pane.info()));
        } else if before.is_some() {
            self.tell_everyone(&Reply::Appeared(Self::taken_back(&pane)));
        }
        Ok(())
    }

    /// Takes the pane back from the keeping because a window attaches to it: a window shows it, so it is not to be let go of when the seconds are over. Every window is told.
    pub(super) fn unkeep(&self, pane: &Arc<Pane>) {
        let was = lock(&pane.kept).take();
        if was.is_some() {
            self.tell_everyone(&Reply::Appeared(Self::taken_back(pane)));
        }
    }

    /// What every window is told of a pane that is not kept any more: it as it stands, with the word 0 where the seconds were.
    fn taken_back(pane: &Pane) -> PaneInfo {
        PaneInfo { kept_secs: Some(0), ..pane.info() }
    }

    /// Ends the kept panes whose time is over at `now`, and those whose program has ended by itself, as a close ends them: with the panes they started, and every window told
    /// `Gone`. Looked at on every tick of `watch_panes`: with no kept pane it takes one lock of the list and a lock of each pane's own word.
    pub(super) fn end_kept(&self, now: Instant) {
        let kept: Vec<Arc<Pane>> = lock(&self.panes).values().filter(|pane| pane.is_kept()).cloned().collect();
        for pane in kept {
            let over = pane.kept_over(now) || lock(&pane.inner).exited.is_some();
            if !over {
                continue;
            }
            for gone in self.close_subtree(pane.id) {
                self.tell_everyone(&Reply::Gone { pane: gone });
            }
        }
    }
}
