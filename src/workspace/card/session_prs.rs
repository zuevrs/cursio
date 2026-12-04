//! The state of the pull request of the branch that each session ran on, as the Sessions list shows it: a word on the row (`Open`, `Draft`, `Merged`, `Closed`)
//! and, in the funnel, the lines that list the sessions that are in a state (or have no pull request).
//!
//! What `gh` says is `gitops::pulls`'s. What is kept here is what the window knows of it: for each project that a listed session ran in, its pull requests, asked
//! once in the background (one question for all its branches, never one for each session) and believed for a while. The branch of a session is the one its
//! folder is on now, read from the folder's HEAD: the agents' files do not say which branch a session began on, and the folder is the one place that does.
//! Nothing is asked where `gh` is missing or the person is not signed in to it: the rows say nothing, the funnel has no lines for it, and it is not asked
//! again for a while.

use super::session_groups::Env;
use super::session_rows::{Item, SessionDo, filter_line, funnel_caption};
use super::*;
use crate::gitops::{self, Pull, PullState};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};

/// The word that the harness puts before the state of the pull request in the line it says of a session: a word for the scripts, not one of the window.
pub(super) const DUMP_PR: &str = "pr";
/// How long what was read of a project's pull requests is believed.
const PRS_FOR: Duration = Duration::from_secs(300);
/// How long `gh` is left alone after it said it cannot be used (it is not there, or the person is not signed in to it).
const OFF_FOR: Duration = Duration::from_secs(600);
/// How long the branch that a folder is on is believed.
const BRANCH_FOR: Duration = Duration::from_secs(20);
/// How often the list is looked through for projects that were not asked yet.
const LOOK_EVERY: Duration = Duration::from_secs(2);
/// The most projects asked in one go: a person's list is of a few dozen folders at most, and each question is a trip to GitHub.
const MOST_PROJECTS: usize = 24;

/// What the funnel can ask the list to be cut to: a state of pull request, or none. The order is the order of the lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Pick {
    Open,
    Draft,
    Merged,
    Closed,
    /// The branch has no pull request (or the session's folder is on no branch).
    Without,
}

impl Pick {
    pub(super) const ALL: [Pick; 5] = [Self::Open, Self::Draft, Self::Merged, Self::Closed, Self::Without];

    /// The pick that a session in this state is under.
    pub(super) fn of(state: Option<PullState>) -> Self {
        match state {
            Some(PullState::Open) => Self::Open,
            Some(PullState::Draft) => Self::Draft,
            Some(PullState::Merged) => Self::Merged,
            Some(PullState::Closed) => Self::Closed,
            None => Self::Without,
        }
    }

    /// What the probes and the harness call it.
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Open => "open",
            Self::Draft => "draft",
            Self::Merged => "merged",
            Self::Closed => "closed",
            Self::Without => "none",
        }
    }

    /// What the funnel's line says.
    pub(super) fn word(self) -> &'static str {
        match self {
            Self::Open => tr_const!("Open"),
            Self::Draft => tr_const!("Draft"),
            Self::Merged => tr_const!("Merged"),
            Self::Closed => tr_const!("Closed"),
            Self::Without => tr_const!("No pull request"),
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|one| *one == self).unwrap_or(0)
    }
}

/// What the row says of a state: the word that stands before the time.
pub(super) fn state_word(state: PullState) -> &'static str {
    Pick::of(Some(state)).word()
}

/// How many of the sessions are in each state, in the order of `Pick::ALL`.
pub(super) fn pick_counts(items: &[Item]) -> [usize; 5] {
    let mut counts = [0; 5];
    for item in items {
        counts[Pick::of(item.pr).index()] += 1;
    }
    counts
}

/// What came of asking `gh` about one project.
enum Reading {
    /// Its pull requests.
    Pulls(Vec<Pull>),
    /// `gh` could not say (no GitHub remote, no network): there is nothing to show, and it is not asked again at once.
    Nothing,
    /// `gh` is not there or the person is not signed in: no project can be asked.
    Off,
}

/// What GitHub said of a project, and when.
struct Answer {
    at: Instant,
    /// None until a question was answered.
    pulls: Option<Vec<Pull>>,
}

/// What the window knows of the pull requests of the projects that its list is of.
#[derive(Default)]
pub(super) struct Prs {
    /// Each project that was asked, by its root.
    asked: HashMap<PathBuf, Answer>,
    /// `gh` cannot be used: nothing is asked before this moment.
    off_until: Option<Instant>,
    /// The branch that each folder was on when it was looked at last, and when.
    branches: RefCell<HashMap<PathBuf, (Instant, Option<String>)>>,
    /// The list was looked through for projects to ask at this moment.
    looked: Option<Instant>,
    /// The questions that are on their way.
    pub(super) reading: Option<Task<()>>,
    /// Moves when what is known changes: the list of sessions is made again.
    pub(super) version: u64,
}

impl Prs {
    /// Whether GitHub has told the pull requests of some project: until it has, there is nothing to say and nothing to choose between.
    pub(super) fn known(&self) -> bool {
        self.asked.values().any(|answer| answer.pulls.is_some())
    }

    /// Whether what is known of the project is still believed.
    fn fresh(&self, project: &Path) -> bool {
        self.asked.get(project).is_some_and(|answer| answer.at.elapsed() < PRS_FOR)
    }

    /// The newest pull request of `branch` in the project, when the project was asked and the branch has one.
    fn pull_of(&self, project: &Path, branch: &str) -> Option<&Pull> {
        let pulls = self.asked.get(project)?.pulls.as_ref()?;
        gitops::pull_of(pulls, branch)
    }

    /// The branch that the folder is on, from its HEAD file, believed for a little while: a row is drawn at every frame.
    fn branch_of(&self, folder: &Path) -> Option<String> {
        let mut memo = self.branches.borrow_mut();
        if let Some((at, branch)) = memo.get(folder)
            && at.elapsed() < BRANCH_FOR
        {
            return branch.clone();
        }
        let branch = crate::handoff::branch_of(folder);
        // A person's folders are a few dozen; a memo that grew past this has seen more folders than a list shows.
        if memo.len() >= 512 {
            memo.clear();
        }
        memo.insert(folder.to_path_buf(), (Instant::now(), branch.clone()));
        branch
    }
}

impl Workspace {
    /// The pull request of the branch that a session's folder is on: none where the project was not asked, `gh` said nothing, the folder is on no branch or the
    /// branch has no pull request.
    pub(super) fn session_pull(&self, cwd: &Path) -> Option<&Pull> {
        let card = &self.files.card;
        if !card.prs.known() {
            return None;
        }
        let place = card.place_of(cwd, crate::procinfo::home().as_deref());
        if place.env == Env::Plain {
            return None;
        }
        let branch = card.prs.branch_of(cwd)?;
        card.prs.pull_of(Path::new(&place.project), &branch)
    }

    /// The state of the pull request of the branch that a session's folder is on (`session_pull`).
    pub(super) fn session_pr(&self, cwd: &Path) -> Option<PullState> {
        self.session_pull(cwd).map(|pull| pull.state)
    }

    /// The branch that a session's folder is on now, read from the folder's HEAD (the file of the session does not say which branch it began on): none for a session of
    /// another computer, whose folder is not here to be read, and for a folder that is on no branch.
    pub(super) fn session_branch(&self, cwd: &Path) -> Option<String> {
        if self.machine.is_some() {
            return None;
        }
        self.files.card.prs.branch_of(cwd)
    }

    /// Asks, in the background, for the pull requests of the projects of the listed sessions: one question for each project that was not asked lately. It does
    /// not look at every frame (`LOOK_EVERY`), nor while a question is on its way, and not at all on another computer or while `gh` cannot be used (`OFF_FOR`).
    /// Called where the sessions are kept up to date.
    pub(super) fn card_read_prs(&mut self, root: &Path, cx: &mut Context<Self>) {
        let card = &self.files.card;
        let prs = &card.prs;
        if prs.reading.is_some() || self.machine.is_some() || prs.off_until.is_some_and(|until| Instant::now() < until) {
            return;
        }
        if prs.looked.is_some_and(|at| at.elapsed() < LOOK_EVERY) {
            return;
        }
        let Some(cached) = self.cached_sessions(root, cx) else { return };
        let home = crate::procinfo::home();
        let mut projects: Vec<PathBuf> = Vec::new();
        for &at in cached.arranged.pinned.iter().chain(&cached.arranged.rest) {
            let place = card.place_of(&cached.items[at].cwd, home.as_deref());
            if place.env == Env::Plain {
                continue;
            }
            let project = PathBuf::from(&place.project);
            if prs.fresh(&project) || projects.contains(&project) {
                continue;
            }
            projects.push(project);
            if projects.len() == MOST_PROJECTS {
                break;
            }
        }
        self.files.card.prs.looked = Some(Instant::now());
        if projects.is_empty() {
            return;
        }
        self.files.card.prs.reading = Some(cx.spawn(async move |this, cx| {
            let answers = cx
                .background_executor()
                .spawn(async move {
                    let mut answers = Vec::new();
                    for project in projects {
                        let reading = match gitops::project_pulls(&project) {
                            Ok(pulls) => Reading::Pulls(pulls),
                            Err(gitops::Error::GhMissing | gitops::Error::GhNotSignedIn) => Reading::Off,
                            Err(_) => Reading::Nothing,
                        };
                        let off = matches!(reading, Reading::Off);
                        answers.push((project, reading));
                        if off {
                            break;
                        }
                    }
                    answers
                })
                .await;
            let _ = this.update(cx, |this, cx| this.card_prs_read(answers, cx));
        }));
    }

    /// The questions came back: what was said is kept, and the list is made again where it changed what a row says.
    fn card_prs_read(&mut self, answers: Vec<(PathBuf, Reading)>, cx: &mut Context<Self>) {
        let prs = &mut self.files.card.prs;
        prs.reading = None;
        let now = Instant::now();
        let mut changed = false;
        for (project, reading) in answers {
            match reading {
                Reading::Pulls(list) => {
                    changed |= prs.asked.get(&project).and_then(|answer| answer.pulls.as_ref()) != Some(&list);
                    prs.asked.insert(project, Answer { at: now, pulls: Some(list) });
                }
                // What was known stays, and is not asked again at once.
                Reading::Nothing => match prs.asked.get_mut(&project) {
                    Some(answer) => answer.at = now,
                    None => {
                        prs.asked.insert(project, Answer { at: now, pulls: None });
                    }
                },
                Reading::Off => prs.off_until = Some(now + OFF_FOR),
            }
        }
        if changed {
            prs.version = prs.version.wrapping_add(1);
            cx.notify();
        }
    }

    /// A line of the funnel was pressed: the list is cut to the sessions in this state too, or no longer.
    pub(super) fn toggle_pr_pick(&mut self, pick: Pick, cx: &mut Context<Self>) {
        let card = &mut self.files.card;
        if !card.pr_picks.remove(&pick) {
            card.pr_picks.insert(pick);
        }
        card.session_pick = 0;
        cx.notify();
    }
}

/// The lines that the funnel's menu has for the state of the pull request: the small word `Pull request` and a line for each state that some session is in (or
/// that is chosen still, so that it can be let go of), with how many sessions are in it. They stand apart under the lines above them (`apart` says there are
/// some). A press on a line chooses the state, or lets go of it, and closes the menu.
pub(super) fn pr_funnel(mut menu: PopupMenu, this: gpui_kit::WeakEntity<Workspace>, theme: Theme, counts: [usize; 5], on: BTreeSet<Pick>, apart: bool) -> PopupMenu {
    if apart {
        menu = menu.separator();
    }
    menu = menu.item(crate::controls::menu_item(move |_, _| probe::named(funnel_caption(tr!("Pull request"), theme), || "sessions-funnel-pr".to_string())).disabled(true));
    for pick in Pick::ALL {
        let (count, chosen) = (counts[pick.index()], on.contains(&pick));
        if count == 0 && !chosen {
            continue;
        }
        let this = this.clone();
        menu = menu.item(
            crate::controls::menu_item(move |_, _| probe::named(filter_line(tr!(pick.word()), count, chosen, theme), move || format!("session-pr-{}", pick.key()))).on_click(
                move |_, window, cx| {
                    this.update(cx, |this, cx| {
                        this.files.card.menu = None;
                        this.focus_current(window, cx);
                        this.toggle_pr_pick(pick, cx);
                    })
                    .ok();
                },
            ),
        );
    }
    menu
}

/// The lines of the menu of a session that copy where its work stands (b3718; Cursor's Copy list has both after the ids): the branch its folder is on and the link of that
/// branch's pull request, each only where there is one to copy. What each is named in the harness is `copy-branch` and `copy-pull`.
pub(super) fn copy_where_lines(branch: bool, pull: bool) -> Vec<(String, String, SessionDo)> {
    let mut lines = Vec::new();
    if branch {
        lines.push((tr!("Copy branch").to_string(), "copy-branch".to_string(), SessionDo::CopyBranch));
    }
    if pull {
        lines.push((tr!("Copy pull request link").to_string(), "copy-pull".to_string(), SessionDo::CopyPull));
    }
    lines
}
