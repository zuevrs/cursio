//! When the Customize view reads again (`build172_customize_one_place`, C3): the policy, as arithmetic of a clock and a few facts, with no window
//! code, so that a test can drive it frame by frame.
//!
//! The reading itself (`customize::read`) is heads of files and may meet a 4 MiB `~/.claude.json`, so it never runs on the window's thread and
//! never once for each frame:
//! - the first time there is nothing to show and the view draws `Loading`; a later open keeps the list that was read before and draws it while a
//!   new one is read (`Shelf::kept`);
//! - the list is looked at again when the window comes to the front and, while the view is drawn, every `LOOK_EVERY`; a look compares the stamp
//!   of what was read with what is there now (`customize::stamp_of`: sizes and times, no file opened) and reads only when it differs, or when a row
//!   could not be read for a reason that can pass (a file that another program held for a moment: `Customize::is_stale`);
//! - after a Give, a Take or an Add the view has changed the files itself and asks for a read at once (`Shelf::changed_by_us`), stamp or no stamp;
//! - the folders are not watched (`watch.rs` listens to a project's files and is not used here: this view is drawn rarely).

use std::sync::Arc;
use std::time::{Duration, Instant};

use super::Customize;

/// How often a view that is drawn looks at the stamp again.
pub const LOOK_EVERY: Duration = Duration::from_secs(60);

/// What the thread that is started does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Job {
    /// Read everything: there is nothing yet, or the view just changed the files itself.
    Read,
    /// Compare the stamp of the list that is held with the one that is there now, and read only if they differ, or if a row of the list could not be read
    /// for a reason that can pass (`Customize::is_stale`).
    Look,
}

/// What the view keeps between frames.
#[derive(Debug, Default)]
pub struct Shelf {
    list: Option<Arc<Customize>>,
    /// A thread is at work.
    busy: bool,
    /// The files were changed by the view itself (or the person asked for a fresh look): the next job reads for sure.
    forced: bool,
    /// When the last job started.
    looked: Option<Instant>,
    /// Whether the window was in front at the last frame.
    front: bool,
}

impl Shelf {
    pub fn new() -> Shelf {
        Shelf::default()
    }

    /// A shelf that starts with the list of the last time: a later open has something to draw at once.
    #[cfg(test)]
    pub fn kept(list: Arc<Customize>) -> Shelf {
        Shelf { list: Some(list), ..Shelf::default() }
    }

    /// What was read last, if anything was.
    pub fn list(&self) -> Option<&Arc<Customize>> {
        self.list.as_ref()
    }

    /// Nothing to draw yet and a read is on its way: the view says so, in the words of `state_block(Loading)`.
    #[cfg(test)]
    pub fn is_loading(&self) -> bool {
        self.list.is_none()
    }

    #[cfg(test)]
    pub fn is_busy(&self) -> bool {
        self.busy
    }

    /// Asked once for every frame that is drawn: says whether a thread is to be started now, and of which kind. It is arithmetic; it opens nothing.
    pub fn due(&mut self, now: Instant, front: bool) -> Option<Job> {
        let came_to_front = front && !self.front;
        self.front = front;
        if self.busy {
            return None;
        }
        let job = if self.list.is_none() || self.forced {
            Job::Read
        } else if came_to_front || self.looked.is_none_or(|at| now.saturating_duration_since(at) >= LOOK_EVERY) {
            Job::Look
        } else {
            return None;
        };
        self.busy = true;
        self.forced = false;
        self.looked = Some(now);
        Some(job)
    }

    /// The thread ended: `Some` is a list that was read, `None` is a look that found everything as it was. Whether the list changed.
    pub fn done(&mut self, read: Option<Customize>) -> bool {
        self.busy = false;
        match read {
            Some(list) => {
                self.list = Some(Arc::new(list));
                true
            }
            None => false,
        }
    }

    /// The view changed the files itself (a Give, a Take, an Add): read again at the next frame, also if a thread is at work now (the one that is
    /// would have read before the change).
    pub fn changed_by_us(&mut self) {
        self.forced = true;
    }

    /// The thread that is at work is let go of (it has stood still for too long, and what it finds will land on nothing): the next frame reads again, though the one that was started never ended.
    pub fn let_go(&mut self) {
        self.busy = false;
        self.forced = true;
    }

    /// Whether a read is waiting for the next frame.
    #[cfg(test)]
    pub fn is_forced(&self) -> bool {
        self.forced
    }

    /// The view was opened again: the next frame looks at the stamp, whatever the minute says. The list that is held stays to be drawn.
    pub fn look_again(&mut self) {
        self.looked = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(seconds: u64, start: Instant) -> Instant {
        start + Duration::from_secs(seconds)
    }

    fn list() -> Customize {
        Customize::default()
    }

    #[test]
    fn the_first_open_reads_and_says_loading_until_the_list_is_there() {
        let (mut shelf, start) = (Shelf::new(), Instant::now());
        assert!(shelf.is_loading());
        assert_eq!(shelf.due(start, true), Some(Job::Read));
        assert!(shelf.is_loading() && shelf.is_busy());
        for second in 1..5 {
            assert_eq!(shelf.due(at(second, start), true), None, "one thread at a time, whatever the frames");
        }
        assert!(shelf.done(Some(list())));
        assert!(!shelf.is_loading() && !shelf.is_busy());
    }

    #[test]
    fn a_later_open_keeps_the_old_list_to_draw_while_it_looks_again() {
        let (mut shelf, start) = (Shelf::kept(Arc::new(list())), Instant::now());
        assert!(!shelf.is_loading(), "there is a list to draw from the first frame");
        // A shelf that was kept has not looked for this open: the first frame looks (it does not read: the stamp tells), and the list stays.
        assert_eq!(shelf.due(start, true), Some(Job::Look));
        assert!(shelf.list().is_some());
        assert!(!shelf.done(None), "everything was as it was: the list is the same and nothing is redrawn for it");
        assert!(shelf.list().is_some());
    }

    #[test]
    fn a_view_that_is_drawn_asks_for_nothing_between_looks_however_many_frames_there_are() {
        let (mut shelf, start) = (Shelf::new(), Instant::now());
        assert_eq!(shelf.due(start, true), Some(Job::Read));
        shelf.done(Some(list()));
        let mut asked = 0;
        // Sixty frames a second for 59 seconds.
        for frame in 0..59 * 60 {
            asked += usize::from(shelf.due(start + Duration::from_millis(frame * 1000 / 60), true).is_some());
        }
        assert_eq!(asked, 0, "the stamp is looked at once a minute, never once a frame");
        assert_eq!(shelf.due(at(60, start), true), Some(Job::Look));
        shelf.done(None);
        assert_eq!(shelf.due(at(61, start), true), None);
        assert_eq!(shelf.due(at(120, start), true), Some(Job::Look), "and again a minute after that look began");
    }

    #[test]
    fn coming_to_the_front_looks_at_once_and_staying_there_does_not() {
        let (mut shelf, start) = (Shelf::new(), Instant::now());
        shelf.due(start, true);
        shelf.done(Some(list()));
        assert_eq!(shelf.due(at(5, start), false), None, "a window behind others does not look");
        assert_eq!(shelf.due(at(6, start), true), Some(Job::Look), "it came to the front");
        shelf.done(None);
        assert_eq!(shelf.due(at(7, start), true), None, "it stays there");
        assert_eq!(shelf.due(at(8, start), false), None);
        assert_eq!(shelf.due(at(9, start), true), Some(Job::Look), "and came again");
    }

    #[test]
    fn a_change_that_the_view_made_itself_is_read_for_sure_and_at_once() {
        let (mut shelf, start) = (Shelf::new(), Instant::now());
        shelf.due(start, true);
        shelf.done(Some(list()));
        shelf.changed_by_us();
        assert!(shelf.is_forced());
        assert_eq!(shelf.due(at(1, start), true), Some(Job::Read), "no waiting for the minute, and no stamp to compare");
        assert!(!shelf.is_forced());
        // A change that comes while a thread is at work is read by the next one: the one at work began before it.
        shelf.changed_by_us();
        assert_eq!(shelf.due(at(2, start), true), None);
        shelf.done(Some(list()));
        assert_eq!(shelf.due(at(3, start), true), Some(Job::Read));
    }

    #[test]
    fn a_read_that_never_ends_is_let_go_of_and_the_next_frame_reads_again() {
        let (mut shelf, start) = (Shelf::new(), Instant::now());
        assert_eq!(shelf.due(start, true), Some(Job::Read));
        // The thread stands still: every frame says that one is at work, for as long as it is held.
        assert_eq!(shelf.due(at(600, start), true), None, "a thread that is at work is waited for");
        shelf.let_go();
        assert!(shelf.is_loading(), "nothing was read, and nothing is drawn but the wait");
        assert_eq!(shelf.due(at(601, start), true), Some(Job::Read), "it reads once more, whatever the stamp or the minute says");
        // The new read ends as any read does.
        assert!(shelf.done(Some(list())));
        assert!(!shelf.is_loading() && !shelf.is_busy());
    }

    #[test]
    fn opening_the_view_again_looks_at_once_and_keeps_the_list() {
        let (mut shelf, start) = (Shelf::new(), Instant::now());
        shelf.due(start, true);
        shelf.done(Some(list()));
        assert_eq!(shelf.due(at(2, start), true), None, "a view that is drawn waits for its minute");
        shelf.look_again();
        assert!(shelf.list().is_some(), "the list is still there to draw");
        assert_eq!(shelf.due(at(3, start), true), Some(Job::Look), "an open does not wait for the minute, and does not read for it either");
    }

    #[test]
    fn a_look_that_found_nothing_leaves_the_list_as_it_was() {
        let (mut shelf, start) = (Shelf::new(), Instant::now());
        shelf.due(start, true);
        shelf.done(Some(list()));
        let before = Arc::as_ptr(shelf.list().unwrap());
        assert_eq!(shelf.due(at(60, start), true), Some(Job::Look));
        assert!(!shelf.done(None));
        assert_eq!(Arc::as_ptr(shelf.list().unwrap()), before);
    }
}
