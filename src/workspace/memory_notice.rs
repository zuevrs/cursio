//! What a window does about the memory it holds: it gives the allocator's free pages back a moment after a pane has gone, and it lets go of what it can build again when the system says
//! it is short (`memory::pressure`, which `Shell::memory_told` carries to each window).
//!
//! A pane that is closed, or replaced by another (a new Thread in its place, the other form of an agent, a restart), frees its rows a piece at a time, and the allocator keeps the pieces
//! for the lines to come: the program looks no smaller until it is asked (`memory::give_back`). The window looks at its panes every second (`tune_history`), sees which are gone, and asks
//! ten seconds after the last of a burst (`GiveBackSoon`), whichever way a pane went and with a call in none of those ways. The field of a Thread that held a very long message and was
//! emptied (the message was sent) is told to it the same way (`chat_ui::field_freed`).
//!
//! When the system says it is short, what comes back by itself the next time it is wanted is let go of at once, as far as the level goes (`Pressure::answer`): the history of the terminals
//! that are out of view (the server has it, and it is asked for when their tab is shown), the system's web view of a Browser that is not in front (its pages open again at their addresses
//! when the Browser is shown, `native_pane/sleep.rs`), the agent of a Thread that has been quiet a while (`asleep_watch.rs`: the Thread wakes at the person's next key), and the decoded
//! pictures that no Thread is drawing (`picture_cache`: the files stay as they are, and a picture that is wanted again is read again). Nothing that is in front is touched. The web view of a Browser also goes on the window's own clock, with the system's word or without: after ten minutes with no pane of the Browser in front
//! (`native_pane/rest.rs`).

use super::*;
use crate::memory::{self, GiveBackSoon, pressure::Pressure};

/// The pages that the system's web view held when it was let go of for want of memory: the addresses of the tabs that had a page, in the order of the tabs, the place among them of the
/// one that was in front, and how each tab was looked at (its zoom and its width). The Browser opens them again where it next makes its web view (`native_wake_pages`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(in crate::workspace) struct SleepingPages {
    pub(in crate::workspace) urls: Vec<String>,
    pub(in crate::workspace) front: usize,
    /// The look of each page, one for each address and in the same order; none at all where no tab was zoomed or narrowed.
    pub(in crate::workspace) looks: Vec<crate::config::PageLook>,
}

impl SleepingPages {
    /// A page at `url` after the others, with the look that a new page has.
    pub(in crate::workspace) fn push(&mut self, url: String) {
        self.urls.push(url);
        if !self.looks.is_empty() {
            self.looks.push(crate::config::PageLook::default());
        }
    }
}

/// What the window keeps for giving memory back.
#[derive(Default)]
pub(in crate::workspace) struct Giving {
    /// The panes the window had at its last look: one that is missing at the next has gone.
    known: HashSet<PaneId>,
    /// The ask for the allocator's free pages that a pane that has gone is owed.
    soon: GiveBackSoon,
    /// Since when the system's web view has been held with no pane of the Browser in front: none while one is, and while there is no web view.
    pub(in crate::workspace) pages_unseen_since: Option<Instant>,
    /// The pages that were let go of with the web view, for `native_begin` to open again.
    pub(in crate::workspace) pages_asleep: Option<SleepingPages>,
    /// The pages that the web view held when it ended (`native_pages_went_down`): the window makes no other web view in its life, so nothing opens them here, and only the layout keeps them for the next start.
    /// They are not `pages_asleep`, which the tab says with its mark of rest: a web view that ended is not asleep.
    pub(in crate::workspace) pages_down: Option<SleepingPages>,
}

impl Giving {
    /// The panes that there are at `now`. True when the allocator is owed a call: panes have gone since the last look and nothing has gone for the quiet wait (or for as long as the longest wait
    /// allows, where panes keep going), and the call is asked for once.
    pub(super) fn look(&mut self, now: Instant, present: HashSet<PaneId>) -> bool {
        // A field of a Thread that held a very long message and was emptied has freed as much as a pane does, and is told the same way (`chat_ui::field_freed`).
        let emptied = crate::chat_ui::field_freed::take();
        if self.known.iter().any(|id| !present.contains(id)) || emptied {
            self.soon.something_went(now);
        }
        self.known = present;
        self.soon.is_due(now)
    }
}

impl Workspace {
    /// The look at the panes that the window makes every second (`tune_history` calls it): whether a pane has gone since the last look, so that the allocator's free pages go back to the
    /// system a little after it, and how long the system's web view has been out of view. `now` is the time of the look.
    pub(super) fn memory_tick(&mut self, now: Instant) {
        let present: HashSet<PaneId> = self.panes.keys().copied().collect();
        if self.giving.look(now, present) {
            memory::give_back();
        }
        if self.native_pages_unseen() {
            self.giving.pages_unseen_since.get_or_insert(now);
        } else {
            self.giving.pages_unseen_since = None;
        }
    }

    /// The system says it is short of memory, as far as `level` says: what the level lets go of is let go of in this window now. What is in front is left alone, and what is let go of is not
    /// lost: each comes back by itself when it is next wanted.
    pub(crate) fn let_go_of_memory(&mut self, level: Pressure, window: &mut Window, cx: &mut Context<Self>) {
        let answer = level.answer();
        if answer.lighten_hidden {
            self.tune_history_after(Duration::ZERO, cx);
        }
        if let Some(hidden_for) = answer.pages_hidden_for {
            self.native_sleep_for_memory(hidden_for, Instant::now(), cx);
        }
        if let Some(quiet_for) = answer.agents_quiet_for {
            self.let_quiet_threads_sleep(quiet_for, window, cx);
        }
        // The pictures are held by the app and not by a window, so the first window that is told lets go of them for all (a second finds none left). The files that they were read from are
        // not touched: a picture that is wanted again is read again.
        if answer.far_pictures {
            crate::picture_cache::let_go_of_far(None, Some(&mut *window), cx);
        }
        if answer.idle_pictures {
            crate::picture_cache::let_go_of_idle(window, cx);
        }
    }
}
