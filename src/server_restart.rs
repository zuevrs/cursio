//! Restart shell on the server (`build81`, f6, `Request::Restart`): the shell of a pane is ended the way closing a pane ends it (`close_one`: the
//! program gets a hang-up and, a moment later, a kill) and a fresh login shell starts in the folder the pane was in, as a pane of its own that takes
//! the old one's place. One path for the window's menu, for `cursio restart` and for a Computer over ssh, because the pane's number changes and
//! everything that is keyed by it (the tab group, the parent link, the helpers, the feed, the lineage) is moved here, in one place, by the same
//! code that moves it when a pane is replaced (`replace_pane_on_server`).
//!
//! What the person sees: the screen and the history of the old shell stay where they were, with a quiet line under them that says `Shell restarted`,
//! and the new prompt under that. Cursio keeps them (it does not clear them, as a shell's own `exec $SHELL` would not): they are what the person was
//! reading, and `Clear screen` is one line away in the same menu when they want a clean one. Nothing else carries over, on purpose: a restart is
//! the way out of a shell that is stuck or that has the wrong environment, so its variables, its jobs and its history of commands are NOT kept.
//!
//! What is refused, in words: a pane that shows a Thread (it has no shell), and a pane where an agent runs or that was started with a command
//! (`Pane::is_agent`: it is not a shell, and ending it would end the agent's work; the person has Close for that).

use super::*;

/// What is written, dim, under the lines that the old shell left and over the new one's prompt.
pub(super) const RESTARTED_WORDS: &str = "Shell restarted";

/// What the screen of the new pane is given before its shell can say a word: the lines of the old one as `snapshot::scrollback` drew them (none
/// when it had nothing to keep, or was on the screen of a program that has its own), a line end, and the mark in the dim italic that
/// `scrollsave::replay` uses for its own word. It ends in a line end, so the shell's first prompt stands on a line of its own.
pub(super) fn carried_on(kept: Option<&[u8]>) -> Vec<u8> {
    let mut out = b"\x1b[0m".to_vec();
    if let Some(text) = kept {
        out.extend_from_slice(text);
        out.extend_from_slice(b"\x1b[0m\r\n");
    }
    out.extend_from_slice(b"\x1b[2;3m");
    out.extend_from_slice(RESTARTED_WORDS.as_bytes());
    out.extend_from_slice(b"\x1b[0m\r\n");
    out
}

/// How many rows of the old screen and history are kept above the mark: all the pane holds, and never more than a pane keeps on disk.
pub(super) fn kept_rows(scrollback: usize, rows: u16) -> usize {
    scrollback.min(scrollsave::MOST_LINES) + usize::from(rows)
}

/// The panes whose shell is being restarted now. A restart takes the tens of milliseconds that a new shell needs to start, with no lock held; a second ask for the same pane in that time began a
/// second shell, of which one stood in no tab (b4585).
#[derive(Default)]
pub(super) struct Restarting(Mutex<std::collections::HashSet<u32>>);

/// A pane's place in `Restarting`, given back when this is dropped, however the restart ended.
pub(super) struct Restart<'a> {
    set: &'a Restarting,
    pane: u32,
}

impl Restarting {
    /// The place of `pane`, or none when its shell is being restarted already.
    pub(super) fn take(&self, pane: u32) -> Option<Restart<'_>> {
        // The lock is let go of before the place is made: a place that was made and not kept would give back, in its drop, the place of the restart that has it.
        let free = lock(&self.0).insert(pane);
        if free { Some(Restart { set: self, pane }) } else { None }
    }
}

impl Drop for Restart<'_> {
    fn drop(&mut self) {
        lock(&self.set.0).remove(&self.pane);
    }
}

impl Server {
    /// Ends the shell of the pane `id` and starts a fresh one in its place, in the folder the old one was in (what the shell last said, else what the
    /// server found in front of the pane; a folder that is gone is left for the home folder). Returns the number of the new pane. Nothing is changed
    /// when it is refused or when the new shell cannot start: the old pane goes on.
    pub(super) fn restart_shell(self: &Arc<Self>, id: u32) -> Result<u32, String> {
        self.restart_shell_by(id, |spec, name, carried| self.start_carrying(None, spec, name, false, Some(carried)))
    }

    /// `restart_shell` with the way that the new shell is started given: a test starts none that is real, and holds the start where a second ask, or a close of the pane, can come in the moments that
    /// it takes.
    pub(super) fn restart_shell_by(self: &Arc<Self>, id: u32, start: impl FnOnce(&Spawn, Option<String>, Vec<u8>) -> Result<(), String>) -> Result<u32, String> {
        let old = self.pane(id).ok_or("no such pane")?;
        // Kept until this restart is over, however it ends: a second ask for the pane in the moments that the new shell takes to start is told so, and makes no second shell.
        let _restarting = self.restarting.take(id).ok_or("that shell is already being restarted")?;
        let config = config::Config::load().0;
        let (size, scrollback, folder, name, kept) = {
            let mut guard = lock(&old.inner);
            let inner = &mut *guard;
            if old.chat.is_some() {
                return Err("that pane shows a Thread, not a shell".into());
            }
            if old.is_agent(inner, &config) {
                return Err("that pane runs an agent or a program that was started for it, not a shell".into());
            }
            // A pane that let go of its old rows has them back before they are read.
            inner.wake();
            let kept = snapshot::scrollback(&inner.term, kept_rows(inner.scrollback, inner.size.rows)).map(|(text, _)| text);
            let folder = inner.taps.cwd.clone().or_else(|| inner.cwd.clone());
            (inner.size, inner.scrollback, folder, inner.name.clone(), kept)
        };
        let folder = folder.filter(|dir| std::path::Path::new(dir).is_dir());
        let new = self.launched.fetch_add(1, Ordering::Relaxed);
        let spec = Spawn {
            pane: new,
            cols: size.cols,
            rows: size.rows,
            cell_w: size.cell_w,
            cell_h: size.cell_h,
            cwd: folder,
            input: None,
            scrollback,
            history_at_once: true,
            shell_integration: config.terminal.shell_integration,
            tsp: false,
            revive: None,
            parent_pane: None,
            program: None,
        };
        // The new pane stands under the old one's parent and is a Manager if the old one was, and is no new start of a helper: not a line of the
        // Manager's feed, not a place of its caps (`start_carrying` reads this as it reads a replacement that a window asked for).
        lock(&self.pending_replacements).insert(new, PendingReplacement { parent_pane: old.parent(), started_by: old.started_by(), manager: old.is_manager(), wake_mode: old.wake_mode() });
        start(&spec, name, carried_on(kept.as_deref()))?;
        let fresh = self.pane(new).ok_or("the new shell ended at once")?;
        fresh.parked.store(old.parked.load(Ordering::Acquire), Ordering::Release);
        fresh.floating.store(old.floating.load(Ordering::Acquire), Ordering::Release);
        let mut info = fresh.info();
        info.restarted_from = Some(id);
        // The windows hear of the new pane first, so that one that holds the old pane puts it where the old one stood; then the old pane is ended,
        // its helpers, tab group and feed are moved, and the windows are told `Gone`.
        self.tell_everyone(&Reply::Appeared(info));
        if !self.replace_pane_on_server(id, Some(new)) {
            // The old pane was closed in the moments that the new shell took to start, so there is no place for it to take and it would stand in no tab: it is shut, and the windows that heard of it
            // hear that it is gone.
            if self.close_pane(new, false) {
                self.tell_everyone(&Reply::Gone { pane: new });
            }
            return Err("that pane was closed while its shell was restarted".into());
        }
        Ok(new)
    }
}
