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
//!
//! A pane that is kept is read at a pace (`Reads`): nobody looks at it, so a program that floods (`yes`, a runaway log) is let write a burst and then a quarter of a megabyte a
//! second, and waits at its full terminal for the rest, where it cost the server a core for the whole ten minutes. A program that only prints now and then is never held back.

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
    pub(super) fn is_kept(&self) -> bool {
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

/// How fast the reader of a kept pane may take what its program prints: what it may take at once, and what it may take in a second after that.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pace {
    /// Bytes that are read at full speed before the pace begins.
    pub(super) burst: usize,
    /// Bytes a second after the burst.
    pub(super) per_sec: usize,
}

/// The pace of a pane that is kept. Four megabytes at once is more than a build or an install prints, and a quarter of a megabyte a second is far above what a server's log or a
/// Thread's redraws come to, so a program like that is never held back. A program that floods is: it fills its terminal (a pty holds a couple of kilobytes) and waits there, and
/// the server parses a small part of what it did. Not reading at all would stop the same program after those two kilobytes, and a kept build or server that prints one line more
/// would stand still until the tab is reopened, which is not what keeping a program running means.
pub(super) const KEPT_PACE: Pace = Pace { burst: 4 << 20, per_sec: 256 << 10 };

/// The least that the reader of a pane waits in one piece: a thread that wakes for a few microseconds of debt costs more than the read it saves.
const LEAST_REST: Duration = Duration::from_millis(10);
/// The most that it waits in one piece. A pane that was taken back (`Request::Keep` with 0, an `Attach`) is read at full speed again within this, and a hand-over of the server
/// (`swap`) waits for the reader no longer.
const MOST_REST: Duration = Duration::from_millis(100);

/// What the reader of one pane may still take, kept by the reader itself (no lock, no other thread): a pane that is not kept has all of it, and a pane that is kept earns it back at
/// `Pace::per_sec` up to `Pace::burst`.
pub(super) struct Reads {
    pace: Pace,
    /// Bytes that may still be taken; below 0 the reader owes time.
    left: i64,
    /// The moment `left` was brought up to date.
    at: Instant,
}

impl Reads {
    pub(super) fn new(pace: Pace, now: Instant) -> Reads {
        Reads { pace, left: i64::try_from(pace.burst).unwrap_or(i64::MAX), at: now }
    }

    /// How long the reader waits before it reads again, as of `now`: `None` to read at once. A pane that is not kept is never held back, and has the whole burst when it is kept next.
    pub(super) fn rest(&mut self, kept: bool, now: Instant) -> Option<Duration> {
        let burst = i64::try_from(self.pace.burst).unwrap_or(i64::MAX);
        let earned = now.saturating_duration_since(self.at).as_secs_f64() * self.pace.per_sec as f64;
        self.at = now;
        if !kept {
            self.left = burst;
            return None;
        }
        self.left = self.left.saturating_add(earned as i64).min(burst);
        if self.left > 0 {
            return None;
        }
        let owed = Duration::from_secs_f64(self.left.unsigned_abs() as f64 / self.pace.per_sec.max(1) as f64);
        Some(owed.clamp(LEAST_REST, MOST_REST))
    }

    /// `bytes` were read.
    pub(super) fn took(&mut self, bytes: usize) {
        self.left = self.left.saturating_sub(i64::try_from(bytes).unwrap_or(i64::MAX));
    }
}
