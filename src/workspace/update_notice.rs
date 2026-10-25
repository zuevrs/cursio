//! The notice that a newer Cursio is out: what the window learns from the check (`update_check.rs`), and what it keeps of it.
//!
//! The check is started once, by the window of this Mac, when the app starts (`start_update_check`, called from `start_listening`). It
//! reads `update.json` out of the way of the window, gives what was found at once, and, when the last answer is a day old or older, asks
//! (out of the way of the window too) as soon as no agent of this window is at work: it looks again after a minute, ten times at the
//! most, and then leaves the asking to the next start. The answer reaches the window through the task's own `update`, the way the answers
//! of the other background work do; nothing here is looked at by `render`.
//!
//! A window of another computer (`machine`) has nothing of it: the app is on this Mac, and so is its notice.
//!
//! What the person is told is a LIST of `Newer` rows, one for each thing that has a newer version out. Today the only row is Cursio's
//! own, and its button opens the page of the latest release; a row for an agent is a new `Newer` with a new `Action`, and nothing else
//! of the list changes.

use super::*;
use crate::update_check::{self, Record, Step};
use std::ffi::OsString;

/// What the button of a row does.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Action {
    /// Opens a page in the browser: the downloads of the latest release.
    OpenPage(String),
}

impl Action {
    /// The words on the button.
    pub(super) fn label(&self) -> &'static str {
        match self {
            Action::OpenPage(_) => "Update",
        }
    }
}

/// One thing that has a newer version out: its row in the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Newer {
    /// What it is called: `Cursio`.
    pub(super) name: String,
    /// The version that runs.
    pub(super) installed: String,
    /// The newest there is.
    pub(super) newest: String,
    /// What the row's button does.
    pub(super) action: Action,
}

/// What the window knows of the notice.
pub(super) struct Notice {
    /// The rows of the list, none when nothing is newer (or the check is off): the mark is there while there is one.
    pub(super) rows: Vec<Newer>,
    /// When the answer that the rows come from was given (seconds since 1970): the list says how long ago.
    pub(super) looked: Option<u64>,
    /// What `update.json` holds, as this window last read or wrote it.
    pub(super) record: Record,
    /// The repository that is asked, once the check has started: none for a window that never asks.
    pub(super) repo: Option<String>,
    /// Where the record is kept.
    pub(super) path: PathBuf,
    /// The version that runs: the one of this build, and a test's own.
    pub(super) installed: String,
    /// The task that reads, waits and asks.
    pub(super) task: Option<Task<()>>,
}

impl Default for Notice {
    fn default() -> Self {
        Notice {
            rows: Vec::new(),
            looked: None,
            record: Record::default(),
            repo: None,
            path: Record::path(),
            installed: env!("CARGO_PKG_VERSION").to_string(),
            task: None,
        }
    }
}

impl Notice {
    /// Takes what a record says: the rows (one when its version is newer than the one that runs), and when the answer was given.
    /// What this window showed is its own: a record that comes from an ask keeps it.
    pub(super) fn learn(&mut self, mut record: Record) {
        if !self.record.shown.is_empty() {
            record.shown = std::mem::take(&mut self.record.shown);
        }
        self.looked = (record.answered != 0).then_some(record.answered);
        self.rows = match (record.newer_than(&self.installed), &self.repo) {
            (Some(newest), Some(repo)) => vec![Newer {
                name: "Cursio".to_string(),
                installed: self.installed.clone(),
                newest: newest.to_string(),
                action: Action::OpenPage(update_check::latest_url(repo)),
            }],
            _ => Vec::new(),
        };
        self.record = record;
    }

    /// The check is turned off: nothing found is kept, in memory or in the file.
    fn forget(&mut self) {
        self.rows.clear();
        self.looked = None;
        self.record = Record::default();
        if self.repo.is_some() {
            self.record.save(&self.path);
        }
    }
}

impl Workspace {
    /// Starts the check, when this window is the one of this Mac and a repository is told (`update_check::release_repo`): none is, for
    /// every build that is not a release, and then nothing runs and nothing is asked.
    pub(super) fn start_update_check(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        self.update_check_with(update_check::release_repo(), OsString::from("curl"), Record::path(), cx);
    }

    /// `start_update_check` with the repository, the program and the file given: a test's stand-in for `curl` and its own folder.
    pub(super) fn update_check_with(&mut self, repo: Option<String>, program: OsString, path: PathBuf, cx: &mut Context<Self>) {
        let Some(repo) = repo else { return };
        self.update.repo = Some(repo.clone());
        self.update.path = path.clone();
        if !self.config.check_updates() {
            // Off at the start: asks nothing, and what an earlier start found is let go.
            cx.background_executor()
                .spawn(async move {
                    if Record::load(&path) != Record::default() {
                        Record::default().save(&path);
                    }
                })
                .detach();
            return;
        }
        // A picture run has no time to wait for: it reads, asks and learns before the first frame.
        #[cfg(feature = "offscreen")]
        if crate::widgets::deterministic_clock() {
            let kept = Record::load(&path);
            self.update_learn(kept.clone(), false, cx);
            let asked = update_check::check(&program, &repo, kept, update_check::now());
            self.update_learn(asked, true, cx);
            return;
        }
        self.update.task = Some(cx.spawn(async move |this, cx| {
            let kept = {
                let path = path.clone();
                cx.background_executor().spawn(async move { Record::load(&path) }).await
            };
            if this.update(cx, |this, cx| this.update_learn(kept, false, cx)).is_err() {
                return;
            }
            let mut waited = 0;
            loop {
                // The look: is the switch still on, is an answer still due, is an agent at work in this window?
                let Ok((on, due, working)) = this.update(cx, |this, cx| {
                    (this.config.check_updates(), update_check::due(&this.update.record, update_check::now()), this.any_agent_working(cx))
                }) else {
                    return;
                };
                if !on || !due {
                    return;
                }
                match update_check::step(working, waited) {
                    Step::Ask => break,
                    Step::Wait => {
                        waited += 1;
                        cx.background_executor().timer(update_check::WAIT).await;
                    }
                    Step::GiveUp => return,
                }
            }
            let Ok(record) = this.update(cx, |this, _| this.update.record.clone()) else { return };
            let asked = cx
                .background_executor()
                .spawn(async move { update_check::check(&program, &repo, record, update_check::now()) })
                .await;
            let _ = this.update(cx, |this, cx| this.update_learn(asked, true, cx));
        }));
    }

    /// The window learns a record: what was kept (`asked` false) or what an ask came to (`asked` true: the file is written when it changed).
    pub(super) fn update_learn(&mut self, record: Record, asked: bool, cx: &mut Context<Self>) {
        // Turned off while the ask was out: what it found is not shown.
        if !self.config.check_updates() {
            return;
        }
        let changed = asked && record != self.update.record;
        self.update.learn(record);
        if changed {
            self.update.record.save(&self.update.path);
        }
        cx.notify();
    }

    /// The switch of Settings, About changed. Off: the mark goes at once and what was found is let go. On: nothing is asked before the
    /// next start, which is when the check is made.
    pub(super) fn update_switched(&mut self, on: bool, cx: &mut Context<Self>) {
        if !on {
            self.update.forget();
            cx.notify();
        }
    }

    /// Whether an agent is at work in a pane of this window: a Thread with a turn running, or a terminal whose agent says it works.
    fn any_agent_working(&self, cx: &gpui_kit::App) -> bool {
        self.panes.values().any(|pane| {
            let terminal = pane.terminal.read(cx);
            terminal.exited.is_none()
                && !terminal.lost
                && (terminal.chat().is_some_and(|log| log.working.is_some())
                    || terminal.status.as_ref().is_some_and(|status| status.state == AgentState::Working))
        })
    }
}
