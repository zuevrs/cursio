//! The server's side of `workflows.json` (`workflow_run`, b2778): what it keeps when an agent says where its run stands, how the helpers that the agent starts are found
//! for the run, and how the windows that said `Watch` are told the runs again whenever they change.
//!
//! Only the standalone server keeps the file (`workflows_in`, which `run_daemon` calls): one inside a window keeps the same runs in memory and writes none, and nothing of
//! them outlives that window. The file is written by the one-second tick of the saving thread (`workflow_tick`, which also lets the helpers of a run be found and a run whose
//! agent is gone be interrupted) and as the server ends, never under a pane: the disk is waited for.
//!
//! Lock order: no pane's lock is held while `Workflows::book` is. What a pane says of itself (`lead_of`) and the copy of the lineage are read first, and the book's lock is taken
//! after them, so no order between the two is ever asked for. Frames go to the windows with no lock held but `Workflows::telling`, which is taken only after the book's lock is let go
//! (the book is never waited for behind a window's line): news is numbered under the book's lock, and `telling` holds the number of the newest that was told, so that news made first is
//! never told after news made later (b4585).

use super::*;
use crate::lineage::{Lead, Lineage};
use crate::wire::{WorkflowRun, WorkflowVerb};
use crate::workflow_run::{self, Run, Runs};
use std::collections::HashSet;

/// The most runs a window is told at once: the card shows the newest, and a long list is no news.
const TOLD_MOST: usize = 12;

/// The most runs a `list` answers.
const LIST_MOST: usize = 20;

/// How long a run that is over stays in what the windows are told: a day (it stays in the file for longer, for `list` and `status`).
const TOLD_FOR: u64 = 24 * 60 * 60;

/// What the server keeps of the runs: the memory with the windows that watch it, and the lock that holds the file's writes one at a time.
#[derive(Default)]
pub(super) struct Workflows {
    book: Mutex<Book>,
    /// Held while the windows are told, and what it holds is the number of the newest news that was told: news is numbered as it is made (`Book::news`, under the book's lock), and
    /// told one at a time in that order, so that a window is never sent older news after newer (b4585).
    telling: Mutex<u64>,
    /// Held while the file is written, so that two writes are never in flight and the one that ends last is the newest.
    writing: Mutex<()>,
}

#[derive(Default)]
struct Book {
    runs: Runs,
    /// Where it is written: none for a server that keeps no file (inside a window, a test with no folder of its own).
    path: Option<PathBuf>,
    /// Changed since the last write.
    dirty: bool,
    /// The file was there and could not be read when the memory began: nothing is written over it until a read finds it free, and what this server learned is put after what it has.
    unread: bool,
    /// The windows (by `Client::id`) that said `Watch` on the connection that they have now.
    readers: HashSet<u64>,
    /// What the windows were last told, so that a second with no news says nothing.
    told: Vec<WorkflowRun>,
    /// The number of the news that was made last: each is one more than the one before, in the order that the book's lock was taken for them.
    serial: u64,
}

/// What the windows are to be told: the runs, the windows (by `Client::id`) that watch, and the number that says which news is newer.
type News = (Vec<WorkflowRun>, Vec<u64>, u64);

impl Book {
    /// What the windows are to be told, and who they are, when it is not what they were told last.
    fn news(&mut self, lineage: &Lineage, live: &[Lead], now: u64) -> Option<News> {
        let views = told_runs(&self.runs, lineage, live, now);
        if views == self.told {
            return None;
        }
        self.told = views.clone();
        self.serial += 1;
        Some((views, self.readers.iter().copied().collect(), self.serial))
    }
}

/// Where the agent of a run is among the panes now: by its session where both have one, else the pane that it was started in while the run is of this server. Where two panes
/// say the same session (an agent that was resumed in a second one), the pane that the run was told by is preferred.
fn agent_of(run: &Run, live: &[Lead]) -> Option<Lead> {
    let mut found: Vec<&Lead> = live
        .iter()
        .filter(|lead| match (&run.lead.session, &lead.session) {
            (Some(mine), Some(theirs)) => mine == theirs,
            _ => run.here && lead.pane == run.lead.pane,
        })
        .collect();
    let at = found.iter().position(|lead| run.here && lead.pane == run.lead.pane).unwrap_or(0);
    (!found.is_empty()).then(|| found.swap_remove(at).clone())
}

/// A run as it is told: with the pane of its agent, and the pane of each helper of it that still works.
fn view_of(run: &Run, lineage: &Lineage, live: &[Lead]) -> WorkflowRun {
    let current = lineage.run();
    run.told(agent_of(run, live).map(|lead| lead.pane), |call| {
        lineage.kin().iter().find(|kin| kin.id == call.kin && kin.run == current && kin.ended.is_none()).map(|kin| kin.pane)
    })
}

/// What the windows are told: every run that is open and the ones that ended in the last day, newest first and at most `TOLD_MOST`.
fn told_runs(runs: &Runs, lineage: &Lineage, live: &[Lead], now: u64) -> Vec<WorkflowRun> {
    let floor = now.saturating_sub(TOLD_FOR);
    let mut shown: Vec<&Run> = runs.runs().iter().filter(|run| run.state.is_open() || run.ended.unwrap_or(0) >= floor).collect();
    shown.sort_by_key(|run| std::cmp::Reverse(run.id));
    shown.truncate(TOLD_MOST);
    shown.into_iter().map(|run| view_of(run, lineage, live)).collect()
}

impl Server {
    /// Starts keeping the runs in `dir`: reads the file there (one that is damaged or newer is read as empty and kept beside as `workflows.json.bad`), turns every run that
    /// worked into an interrupted one (the server that held it is gone), and writes at once. A file that another program holds open is read when it lets go; one that is held
    /// for good is not read and not written over, and what this server learns is kept until the file can be read. What the reading found.
    pub(super) fn workflows_in(&self, dir: &std::path::Path) -> crate::lineage::Read {
        self.workflows_from(dir, |path| Runs::load(path, scrollsave::now()))
    }

    /// `workflows_in` for a server that takes the place of another build of itself with the panes still running: a run that worked goes on (`Runs::load_carrying`).
    #[cfg(unix)]
    pub(super) fn workflows_carrying(&self, dir: &std::path::Path) -> crate::lineage::Read {
        self.workflows_from(dir, Runs::load_carrying)
    }

    fn workflows_from(&self, dir: &std::path::Path, load: impl FnOnce(&std::path::Path) -> (Runs, crate::lineage::Read)) -> crate::lineage::Read {
        let path = dir.join(workflow_run::FILE);
        let (runs, read) = load(&path);
        let unread = read == crate::lineage::Read::Unreadable;
        if unread {
            eprintln!("cursio: {} cannot be read now (another program has it open), so it is left as it is and what is learned is kept in memory until it can be read", path.display());
        }
        {
            let mut book = lock(&self.workflows.book);
            book.runs = runs;
            book.path = Some(path);
            book.dirty = true;
            book.unread = unread;
        }
        let _ = self.workflows_flush();
        read
    }

    /// Writes the file when something changed since the last write, whole or not at all. Called with no pane's lock held. A file that could not be read when the memory began
    /// is read again first: while it cannot be, nothing is written and the memory stays here for the next try; once it can, what it has and what this server learned are one
    /// memory (`Runs::adopt`), and that is what is written.
    pub(super) fn workflows_flush(&self) -> std::io::Result<()> {
        let _one_write = lock(&self.workflows.writing);
        let (path, unread) = {
            let book = lock(&self.workflows.book);
            let Some(path) = book.path.clone().filter(|_| book.dirty) else { return Ok(()) };
            (path, book.unread)
        };
        // The file is read outside the lock: the disk is waited for, and no request waits for the disk. It is asked once, for the next tick asks again.
        let earlier = if unread {
            let now = scrollsave::now();
            match Runs::load_within(&path, now, std::time::Duration::ZERO) {
                (_, crate::lineage::Read::Unreadable) => return Ok(()),
                (earlier, _) => Some((earlier, now)),
            }
        } else {
            None
        };
        let runs = {
            let mut book = lock(&self.workflows.book);
            if let Some((mut earlier, now)) = earlier {
                earlier.adopt(&book.runs, now);
                book.runs = earlier;
                book.unread = false;
            }
            book.dirty = false;
            book.runs.clone()
        };
        let written = runs.save(&path);
        if written.is_err() {
            lock(&self.workflows.book).dirty = true;
        }
        written
    }

    /// The panes of this server that have a program in them and what each says of itself now: where a run's agent is.
    fn workflow_live(&self) -> Vec<Lead> {
        let panes: Vec<Arc<Pane>> = lock(&self.panes).values().cloned().collect();
        panes.iter().filter(|pane| lock(&pane.inner).exited.is_none()).map(|pane| self.lead_of(pane.id)).collect()
    }

    /// A command about a run (`cursio workflow ...`, or a window that says `Watch`). `pane` is the pane the command was given in: its agent is the one that works the run.
    pub(super) fn workflow_request(&self, client: &Arc<Client>, verb: WorkflowVerb, pane: Option<u32>) {
        if let Some(pane) = pane
            && self.pane(pane).is_none()
        {
            client.reply(&Reply::Error { pane: Some(pane), message: format!("no pane {pane}") });
            return;
        }
        let now = scrollsave::now();
        let by = pane.map(|pane| self.lead_of(pane));
        let (lineage, live) = (self.lineage_copy(), self.workflow_live());
        let (answer, news) = {
            let mut book = lock(&self.workflows.book);
            if verb == WorkflowVerb::Watch {
                book.readers.insert(client.id);
            }
            match book.runs.apply(&verb, by.as_ref(), now) {
                Ok(applied) => {
                    let runs = match (&verb, applied.id) {
                        (WorkflowVerb::List, _) => book.runs.listed(by.as_ref(), LIST_MOST).into_iter().map(|run| view_of(run, &lineage, &live)).collect(),
                        (_, Some(id)) => book.runs.get(id).map(|run| vec![view_of(run, &lineage, &live)]).unwrap_or_default(),
                        (_, None) => told_runs(&book.runs, &lineage, &live, now),
                    };
                    book.dirty |= applied.changed;
                    let news = if applied.changed { book.news(&lineage, &live, now) } else { None };
                    (Reply::Workflow { runs, id: applied.id, now }, news)
                }
                Err(refusal) => (Reply::Error { pane, message: refusal.words() }, None),
            }
        };
        client.reply(&answer);
        if let Some((runs, readers, serial)) = news {
            self.workflow_tell(&runs, &readers, now, serial);
        }
    }

    /// Tells the windows that watch the runs as they stand now.
    fn workflow_tell(&self, runs: &[WorkflowRun], readers: &[u64], now: u64, serial: u64) {
        #[cfg(any(test, test_support))]
        pause_before_telling();
        // One at a time, and never older news after newer: the news was numbered as it was made, under the book's lock, and when news with a higher number was told in the moment since, this says less than
        // what the windows were told, and a window that kept it would keep the older state.
        let mut newest = lock(&self.workflows.telling);
        if serial <= *newest {
            return;
        }
        *newest = serial;
        let frame = Arc::new(wire::control(&Reply::Workflow { runs: runs.to_vec(), id: None, now }));
        let windows: Vec<Arc<Client>> = lock(&self.clients).iter().filter(|client| readers.contains(&client.id)).cloned().collect();
        for client in windows {
            client.send(frame.clone());
        }
    }

    /// What the saving thread does every second: the helpers that the agents of the runs started are put in their runs, a run whose agent is gone is interrupted, the windows are
    /// told what changed, and the file is written. A server with no run does none of it, and does not even look at the panes: it only reads a file again that it could not read when it
    /// began, and that is no run of its own to wait for (b4584).
    pub(super) fn workflow_tick(&self) {
        self.workflow_tick_at(scrollsave::now());
    }

    /// `workflow_tick` at the time `now`, which a test chooses (a run whose agent is gone is interrupted a few seconds after, and a test does not wait for them).
    pub(super) fn workflow_tick_at(&self, now: u64) {
        let (none, unread) = {
            let book = lock(&self.workflows.book);
            (book.runs.runs().is_empty(), book.unread)
        };
        if none {
            if unread {
                let _ = self.workflows_flush();
            }
            return;
        }
        let (lineage, live) = (self.lineage_copy(), self.workflow_live());
        let news = {
            let mut book = lock(&self.workflows.book);
            let book = &mut *book;
            let lives = |run: &Run| agent_of(run, &live);
            book.dirty |= book.runs.sync(&lineage, &lives, now);
            book.news(&lineage, &live, now)
        };
        if let Some((runs, readers, serial)) = news {
            self.workflow_tell(&runs, &readers, now, serial);
        }
        let _ = self.workflows_flush();
    }

    /// A window is gone: it is no longer told the runs.
    pub(super) fn forget_workflows_of(&self, client: u64) {
        lock(&self.workflows.book).readers.remove(&client);
    }

    /// The server ends: a run that worked is interrupted with it (and its open helpers lost), and the file is written before the programs are hung up.
    pub(super) fn workflows_shutdown(&self) {
        {
            let mut book = lock(&self.workflows.book);
            let ended = book.runs.end_open(scrollsave::now());
            book.dirty |= ended > 0;
        }
        let _ = self.workflows_flush();
    }

    /// What the memory holds, for a test to read.
    #[cfg(any(test, test_support))]
    pub(super) fn workflows_snapshot(&self) -> Runs {
        lock(&self.workflows.book).runs.clone()
    }
}

#[cfg(any(test, test_support))]
std::thread_local! {
    /// What a test makes THIS thread do once, just before it tells the windows what it made (`workflow_tell`): stop at a gate, so that another thread can make and tell newer news in the moment between.
    pub(super) static BEFORE_TELLING: std::cell::RefCell<Option<Box<dyn FnOnce()>>> = const { std::cell::RefCell::new(None) };
}

/// Runs what `BEFORE_TELLING` holds for this thread, if it holds anything.
#[cfg(any(test, test_support))]
fn pause_before_telling() {
    if let Some(pause) = BEFORE_TELLING.with(|slot| slot.borrow_mut().take()) {
        pause();
    }
}
