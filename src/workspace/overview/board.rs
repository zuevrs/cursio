//! The cards of the Board: what a tab says of itself at a glance (its branch, what has changed in it, where its pull request
//! stands, what its agent asks or last said) and the few buttons that act on it without a trip through the tabs: answer, look
//! at the diff, ship, send what failed in CI to the agent, archive, resume.
//!
//! The Board costs nothing while it is closed. Open, it reads, away from the window, what each tab's folder has changed (git,
//! every few seconds) and the pull request of each branch (`gh`, by the poll policy of `gitops::watcher`, so that it is asked
//! neither at every frame nor at every opening). What was read is kept for as long as the program runs, so that the Board comes
//! up with it. A window that is of another computer has no folder here to count, so it reads only the pull requests, of the
//! Cursio there (`cursio git pr`, through ssh), and its Fix CI and Fix review read the reports there in the same way
//! (`ship::ci_told`, `ship::review_told`); what it kept is apart from what this Mac's folders kept (`reads`).
//!
//! What can be decided without a window is plain functions with tests: which buttons a card has, what its pill says, what it says
//! under its facts, what is read next. The elements only lay those out.

use super::*;
use crate::gitops::watcher::Watcher;
use crate::gitops::{self, CheckState, PrState, Review, Summary};
use crate::workspace::card::branch_view::failing_words;
use crate::{diff, facts, worktree};
use std::cell::RefCell;

// ---- how much of what is said is kept ----------------------------------------------------------

/// How many letters of what is said are kept: the card shows one line of it, cut by an ellipsis where the line ends.
const SAID_CHARS: usize = 110;
/// How many letters of a branch are kept before it is cut in the middle.
const BRANCH_CHARS: usize = 28;

// ---- the buttons -------------------------------------------------------------------------------

/// What a button of a card does. New ones go on the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Act {
    /// Go to the question that waits.
    Answer,
    /// Open the changes of the tab.
    Diff,
    /// Commit what is left, make the pull request, or go to the one that is made.
    Ship,
    /// Put what failed in CI on the line of the tab's agent.
    FixCi,
    /// Take the task away.
    Archive,
    /// Go to the tab.
    Resume,
    /// Put what reviewers wrote on the line of the tab's agent.
    FixReview,
    /// Tell the agents of the tab that work to stop (`stop.rs`).
    Stop,
    /// Ask to merge the pull request of the task on GitHub: the sheet that comes first is the one place it is done (`merge.rs`).
    Merge,
    /// Start a worker that is over again, in the session it was in (`trays_closed.rs`): the button of a row under a Manager's card. No card
    /// of the Board offers it; the palette's `Bring back` does what a press of the newest row's button does (`acts_by_name.rs`).
    BringBack,
}

impl Act {
    pub(in crate::workspace) fn label(self) -> &'static str {
        match self {
            Act::Answer => tr!("Answer"),
            Act::Diff => tr!("Review"),
            Act::Ship => tr!("Ship"),
            Act::FixCi => tr!("Fix CI"),
            Act::Archive => tr!(crate::row_verbs::ARCHIVE),
            Act::Resume => tr!("Open"),
            Act::FixReview => tr!("Fix review"),
            Act::Stop => tr!("Stop"),
            Act::Merge => tr!("Merge"),
            Act::BringBack => tr!("Bring back"),
        }
    }

    /// What the button says while what it needs is being read or waited for: the two that read a pull request take a moment, and Stop
    /// waits for its agent.
    pub(super) fn reading(self) -> &'static str {
        match self {
            Act::FixCi | Act::FixReview => tr!("Reading\u{2026}"),
            Act::Stop => tr!(stop::STOPPING),
            Act::BringBack => tr!("Bringing back\u{2026}"),
            other => other.label(),
        }
    }

    /// What the button says: while it waits, the words of `reading`, else its own label. A word of a button is never cut in the middle.
    pub(super) fn said(self, busy: bool) -> &'static str {
        if busy { self.reading() } else { self.label() }
    }

    /// What a script calls the button, with the card's number after it (`board-answer-3`).
    pub(super) fn slug(self) -> &'static str {
        match self {
            Act::Answer => "board-answer",
            Act::Diff => "board-diff",
            Act::Ship => "board-ship",
            Act::FixCi => "board-fix-ci",
            Act::Archive => "board-archive",
            Act::Resume => "board-open",
            Act::FixReview => "board-fix-review",
            Act::Stop => "board-stop",
            Act::Merge => "board-merge",
            Act::BringBack => "board-bring-back",
        }
    }
}

/// An offer of an ask as a card drew it, pressed: its place in the agent's list, what it costs to say yes, the words it was drawn with
/// (what the shell checks the dialog against before it types), whether the ask is a Thread's or a Terminal agent's (`board_choose`), and,
/// for a Thread's, the number of the ask that the card was drawn for (a press is for that ask and no other).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct Pressed {
    pub(in crate::workspace) option: usize,
    pub(in crate::workspace) risk: crate::waiting::Risk,
    pub(in crate::workspace) label: String,
    pub(in crate::workspace) thread: bool,
    pub(in crate::workspace) ask: Option<u64>,
}

/// What decides which buttons a card has besides its column.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Standing {
    /// The pull request is open and its checks fail.
    pub(super) ci_failed: bool,
    /// The pull request is open and a reviewer asked for changes.
    pub(super) sent_back: bool,
    /// The tab is in a task that Cursio made, which is what Archive takes away.
    pub(super) task: bool,
    /// The folder of the tab is in no git repository (a folder that was opened, or one with nothing known of it): there is nothing to
    /// look over and nothing to ship, and no pull request to fix. What is false is the usual card, which is what `Default` is.
    pub(super) no_repo: bool,
    /// The card really asks a question (`input.look == Some(rail::Look::Waiting)`), as opposed to a failed or finished-unseen card.
    pub(super) asking: bool,
    /// The tab has a pane of its own at work that Stop can reach (`stop::targets`): a card of a Manager whose only panes at work are the
    /// helpers beside it has none, and offers no Stop.
    pub(super) can_stop: bool,
    /// How the pull request of the tab's task stands for a Merge (`merge.rs`): nothing is known of it, which is also what a tab with no
    /// pull request is, and is what `Default` is.
    pub(super) merge: merge::Merge,
    /// Files in the folder differ from the last commit: what a card in Review has to commit before its pull request can be merged, so that
    /// Ship comes before Merge (`placing.rs` puts a card with an open pull request in Review whether or not files are left).
    pub(super) uncommitted: bool,
}

/// What a card that is pointed at offers: one quiet button and one that is the thing to do, and nothing else. Only the next step is
/// shown: a failed check or a review that asks for changes takes the place of Ship, and Archive is for what is done and was made as
/// a task, with Merge in front of it while its pull request is ready to be merged.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Offer {
    pub(super) quiet: Option<Act>,
    pub(super) main: Option<Act>,
}

impl Offer {
    /// Keep the primary target still as the pointer arrives. Stop and Archive
    /// should never replace Open under a click.
    pub(super) fn card_actions(self, pointed: bool) -> (Option<Act>, Option<Act>) {
        let (other, primary) = match (self.quiet, self.main) {
            (Some(open), Some(other @ (Act::Stop | Act::Archive))) => (Some(other), Some(open)),
            (other, Some(next)) => (other, Some(next)),
            (only, None) => (None, only),
        };
        (other.filter(|_| pointed), primary)
    }

    /// The buttons in the order they stand, the quiet one first.
    pub(super) fn acts(self) -> impl Iterator<Item = Act> {
        [self.quiet, self.main].into_iter().flatten()
    }
}

/// What a card of `column` offers where its tab stands as `standing` says.
pub(super) fn offer(column: Column, standing: Standing) -> Offer {
    let fix = if standing.ci_failed {
        Some(Act::FixCi)
    } else if standing.sent_back {
        Some(Act::FixReview)
    } else {
        None
    };
    // Merge before Ship is for a task whose pull request is ready and whose folder has nothing left to commit: with files left, they go
    // first. It is the button that a task in Done had while it waited to be merged (see the arm of `IdleDone` below), now that a card with
    // an open pull request lies in Review (`placing.rs`).
    let merge_ready = standing.task && !standing.uncommitted && standing.merge == merge::Merge::Ready;
    match column {
        Column::NeedsInput if standing.asking => Offer { quiet: Some(Act::Resume), main: Some(Act::Answer) },
        // A card that is here because its pull request fails or a review asks for changes (it asks nothing itself) has the fix that every
        // other card of such a pull request has; one that failed or ended unseen has it too, for the pull request is as red under it.
        Column::NeedsInput => Offer { quiet: Some(Act::Resume), main: fix },
        // Stop is the one thing to do for an agent at work, and the only one a card offers while it works.
        Column::Working => Offer { quiet: Some(Act::Resume), main: standing.can_stop.then_some(Act::Stop) },
        // Review opens the changes and Ship commits them: a folder with no repository has neither, and the buttons would lead nowhere.
        Column::ReviewReady if standing.no_repo => Offer { quiet: Some(Act::Resume), main: None },
        Column::ReviewReady => Offer { quiet: Some(Act::Diff), main: fix.or(merge_ready.then_some(Act::Merge)).or(Some(Act::Ship)) },
        // Ship ends with the pull request. Once its checks have passed and it merges cleanly, the one thing to do for a task that is done is
        // Merge; before that the card has Open and its line says what is waited for; after the merge the card is Archive's again. A pull
        // request whose checks fail or whose review asks for changes keeps Fix CI and Fix review (`merge::merge_of` leaves those to them).
        Column::IdleDone if standing.task => {
            let main = match standing.merge {
                merge::Merge::Ready => Some(Act::Merge),
                merge::Merge::Waiting | merge::Merge::Blocked => None,
                merge::Merge::Unknown | merge::Merge::Merged => fix.or(Some(Act::Archive)),
            };
            Offer { quiet: Some(Act::Resume), main }
        }
        // Archive takes a task away: there is nothing of the kind to take away from a tab that is in none.
        Column::IdleDone => Offer { quiet: Some(Act::Resume), main: fix },
    }
}

/// What "Ship" comes to for a card, from what is known of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Ship {
    /// Files are left to commit: the Changes, with the keyboard in the message.
    Commit,
    /// The pull request is made and open: its page.
    Page(String),
    /// Nothing is left to commit and there is no open pull request: the Changes, and the sheet that makes one.
    Sheet,
}

pub(super) fn ship_step(pr: Option<&PrView>, dirty: usize) -> Ship {
    if dirty > 0 {
        return Ship::Commit;
    }
    match pr {
        Some(pr) if pr.open => Ship::Page(pr.url.clone()),
        _ => Ship::Sheet,
    }
}

// ---- the pull request on a card ----------------------------------------------------------------

/// How a pill is coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tone {
    Good,
    Bad,
    Wait,
    Quiet,
}

/// The pill of a card: the number of the pull request and where its checks stand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PrPill {
    pub(super) number: u64,
    pub(super) word: &'static str,
    pub(super) tone: Tone,
    /// Passed and total reported checks, excluding jobs that were skipped.
    pub(super) checks: Option<(usize, usize)>,
}

impl PrPill {
    pub(super) fn text(&self) -> String {
        format!("#{} {}", self.number, self.word)
    }
}

/// What a card keeps of a pull request: not the whole of it, which has a line for each check.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PrView {
    pub(super) pill: PrPill,
    /// It is open and its checks fail.
    pub(super) ci_failed: bool,
    /// It is open and a reviewer asked for changes.
    pub(super) sent_back: bool,
    /// What is wrong with it, in a few words, for the line under the facts.
    pub(super) trouble: Option<String>,
    pub(super) url: String,
    pub(super) open: bool,
    /// It is a draft: not yet for anyone to review, so it places its card nowhere (`placing.rs`).
    pub(super) draft: bool,
    /// How it stands for a Merge, and what a task that is done says of it while it waits and once it is merged (`merge.rs`).
    pub(super) merge: merge::Merge,
    pub(super) merge_line: Option<String>,
}

impl PrView {
    pub(super) fn of(pr: &gitops::Pr) -> PrView {
        let open = pr.state == PrState::Open;
        let (word, tone) = match (pr.state, pr.checks.summary) {
            (PrState::Merged, _) => (tr!("Merged"), Tone::Quiet),
            (PrState::Closed, _) => (tr!("Closed"), Tone::Quiet),
            (PrState::Open, Summary::Failing(_)) => (tr!("Failing"), Tone::Bad),
            (PrState::Open, Summary::Pending(_)) => (tr!("Pending"), Tone::Wait),
            (PrState::Open, Summary::Passing) => (tr!("Passing"), Tone::Good),
            (PrState::Open, _) if pr.draft => (tr!("Draft"), Tone::Quiet),
            (PrState::Open, _) => (tr!("Open"), Tone::Quiet),
        };
        let total = pr.checks.items.iter().filter(|check| check.state != CheckState::Skipped).count();
        let checks = (open && total > 0).then(|| {
            let passed = pr.checks.items.iter().filter(|check| check.state == CheckState::Passed).count();
            (passed, total)
        });
        PrView {
            pill: PrPill { number: pr.number, word, tone, checks },
            ci_failed: open && matches!(pr.checks.summary, Summary::Failing(_)),
            sent_back: open && pr.review == Some(Review::ChangesRequested),
            trouble: trouble_of(pr),
            url: pr.url.clone(),
            open,
            draft: pr.draft,
            merge: merge::merge_of(pr),
            merge_line: merge::line_of(pr),
        }
    }
}

/// What is wrong with an open pull request, in a few words: the checks that fail, or that changes were asked for.
fn trouble_of(pr: &gitops::Pr) -> Option<String> {
    if pr.state != PrState::Open {
        return None;
    }
    if let Summary::Failing(count) = pr.checks.summary {
        let names: Vec<&str> =
            pr.checks.items.iter().filter(|check| check.state == CheckState::Failed).map(|check| check.name.as_str()).collect();
        return Some(match names.as_slice() {
            [] => failing_words(count),
            [only] => tr_f!("Failing: {only}", only = only),
            [first, rest @ ..] => tr_f!("Failing: {first} and {} more", rest.len(), first = first),
        });
    }
    (pr.review == Some(Review::ChangesRequested)).then(|| tr_f!("Changes requested on #{}", pr.number))
}

// ---- what changed ------------------------------------------------------------------------------

/// How many files differ from the last commit, and how many lines were put in and taken out of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Counted {
    pub(super) files: usize,
    pub(super) lines: diff::Count,
}

impl Counted {
    /// The files were counted from a list that was cut at the most that is kept (`disk::is_cut`): there are at least that many (b52).
    pub(super) fn cut(&self) -> bool {
        crate::disk::is_cut(self.files)
    }
}

/// The lines of all the files together. A binary file has no lines to count.
fn total_of(counts: &HashMap<String, diff::Count>) -> diff::Count {
    counts.values().filter(|count| !count.binary).fold(diff::Count::default(), |sum, count| diff::Count {
        added: sum.added + count.added,
        removed: sum.removed + count.removed,
        binary: false,
    })
}

/// What a folder has changed, counted: git is asked (so this is not for the window's thread). None when it cannot be said: git does not
/// answer, or there is no repository to ask. A folder with no git is not clean, it is unknown: `disk::status` gives it no changes, which
/// is the answer for a repository that has none and the wrong one here.
fn count_changes(root: &Path) -> Option<Counted> {
    if !root.join(".git").exists() {
        return None;
    }
    let changes = crate::disk::status(root).ok()?;
    let counts = crate::disk::counts(root, &changes);
    Some(Counted { files: changes.len(), lines: total_of(&counts) })
}

/// What a card says of the changes of its tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Delta {
    /// Nothing is known: the folder is not in git, or has not been read yet and the facts say nothing either.
    Unknown,
    Clean,
    /// Files differ and the lines are not known, or there are none to count (binary files).
    Files(usize),
    Lines(diff::Count),
    /// As `Files`, and there are at least that many: the list that was counted was cut at the most that is kept (b52).
    FilesCut(usize),
}

/// The changes of a tab: the count when it has been made, else the number of files the facts of the tab give, which are read
/// more often and have no lines.
pub(super) fn delta_of(known: Option<usize>, counted: Option<&Counted>) -> Delta {
    match (counted, known) {
        (Some(counted), _) if counted.files == 0 => Delta::Clean,
        (Some(counted), _) if counted.lines.added + counted.lines.removed > 0 => Delta::Lines(counted.lines),
        (Some(counted), _) if counted.cut() => Delta::FilesCut(counted.files),
        (Some(counted), _) => Delta::Files(counted.files),
        (None, Some(0)) => Delta::Clean,
        (None, Some(files)) => Delta::Files(files),
        (None, None) => Delta::Unknown,
    }
}

// ---- what a card says --------------------------------------------------------------------------

/// What the words under the facts of a card are made from.
pub(super) struct Words<'a> {
    /// What a button just found out (there is no pull request): it is said for a few seconds, in place of the rest.
    pub(super) note: Option<&'a str>,
    /// What the agent that waits asks, or what failed, as `activity` says it for a card (`View::on_a_card`): what failed as it is said, without a word of the state that the
    /// foot of the card says, and a question as it is asked where the card lies in the lane that is called `Needs you` and as `Needs you: <the question>` where it does not.
    pub(super) asked: Option<&'a str>,
    /// What the agent at work is doing, as `activity` says it: `Reading src/lib.rs`.
    pub(super) doing: Option<&'a str>,
    /// The first sentence of what an agent of the tab said last.
    pub(super) last: Option<&'a str>,
    pub(super) look: Option<rail::Look>,
    /// How many files are left to look over.
    pub(super) files: usize,
    /// That count is a lower bound: the changes were counted from a list that was cut (`Counted::cut`).
    pub(super) files_cut: bool,
    /// What is wrong with the pull request.
    pub(super) trouble: Option<&'a str>,
}

/// Plain words on one line, and not more than a card shows; a text that has none in it says nothing.
fn plain(text: Option<&str>) -> Option<String> {
    text.map(|text| widgets::tip_words(text, SAID_CHARS)).filter(|text| !text.is_empty())
}

/// The words of a card that are the agent's own or are what is the matter: what it asks or what failed, what it does, what it said
/// last, what is wrong with the pull request. None when there are none, and the card falls back to a few words of its own
/// (`said_line`). It never holds the filler, which would be the same on every card. A question comes first on a card that asks, and what failed comes first on a card of a run that
/// failed in whichever tray it lies (it was seen, and a failure that was seen has not gone well); a pull request that is in trouble
/// comes next on a card that is done, since that is what there is to do about it, and on a card that is in the first tray for no other
/// reason than that its pull request is (`placing.rs`): there is no question to put first on it.
pub(super) fn told_line(column: Column, words: &Words) -> Option<String> {
    let (asked, doing, last, trouble) = (plain(words.asked), plain(words.doing), plain(words.last), plain(words.trouble));
    match column {
        Column::NeedsInput | Column::ReviewReady | Column::IdleDone => asked.or(trouble).or(last),
        Column::Working => doing.or(last),
    }
}

/// What a card says under its facts, in one run of words that the card cuts to two lines: what a button just found out for a few
/// seconds, else what is told (`told_line`), else a few words for how the card lies (none for a card that is done: it is blank).
pub(super) fn said_line(column: Column, words: &Words) -> String {
    if let Some(note) = plain(words.note) {
        return note;
    }
    told_line(column, words).unwrap_or_else(|| {
        // A run that failed says so wherever its card lies, when it has said no more.
        if words.look == Some(rail::Look::Error) {
            return rail::Look::Error.word().to_string();
        }
        match (column, words.files) {
            // A card whose own agent works lies here for its family, or for a pane of its tab that rang: it does not say that it needs you, which its foot would then contradict.
            (Column::NeedsInput, _) if words.look == Some(rail::Look::Working) => rail::Look::Working.word().to_string(),
            (Column::NeedsInput, _) => rail::Look::Waiting.word().to_string(),
            (Column::Working, _) => rail::Look::Working.word().to_string(),
            // A card that is done and has said nothing (a shell in a tab says none) has no sentence of its own: the filler would be the same
            // under every one of them, and the lane it lies in says that it is done.
            (Column::IdleDone, _) => String::new(),
            (Column::ReviewReady, 0) => tr!("Ready to look over").to_string(),
            // A count that was cut is "at least" that many, so it takes the form of many whatever it reads.
            (Column::ReviewReady, files) => {
                let form = if words.files_cut { usize::MAX } else { files };
                tr_n!(form, "{at} file to look over", "{at} files to look over", at = diff::at_least(files, words.files_cut))
            }
        }
    })
}

/// What the facts and the words of a card are, worked out: the element code only lays this out.
pub(super) struct Glance {
    pub(super) branch: Option<String>,
    pub(super) delta: Delta,
    pub(super) pill: Option<PrPill>,
    /// What Ship will actually do with the current branch and working tree.
    ship: Ship,
    pub(super) said: String,
    /// What `said` is when it is the agent's own words or what is the matter and not the filler of a card that has none: the line
    /// of a task (`told_line`).
    pub(super) told: Option<String>,
    /// What is said is a note of a button and not the usual words.
    pub(super) noted: bool,
    pub(super) offer: Offer,
    /// The folder of the card is in a git repository: where it is not, the card has no changes, no pull request and no way to ship.
    pub(super) repo: bool,
}

/// What a card is made from, as the window knows it.
pub(super) struct Inputs<'a> {
    /// The folder of the tab is in a git repository (`Workspace::card_in_repository`).
    pub(super) repo: bool,
    pub(super) branch: Option<&'a facts::Branch>,
    pub(super) cached: &'a Cached,
    pub(super) asked: Option<&'a str>,
    pub(super) doing: Option<&'a str>,
    pub(super) last: Option<&'a str>,
    pub(super) look: Option<rail::Look>,
    pub(super) note: Option<&'a str>,
    /// The tab has a pane of its own at work that Stop can reach (`Workspace::board_stop_panes`).
    pub(super) can_stop: bool,
    /// What a Stop that was pressed on the card says in the place of its sentence (`stop::Stops::line`).
    pub(super) stop: Option<stop::Line>,
}

impl Glance {
    pub(super) fn of(column: Column, input: &Inputs) -> Glance {
        // Where there is no repository there is nothing to count and nothing to ask GitHub: what a cache holds of the folder (it may have had
        // a repository once) is not read, and the changes are unknown, never clean.
        let repo = input.repo;
        let known = input.branch.filter(|_| repo).map(|branch| branch.dirty as usize);
        let counted = input.cached.counted.as_ref().filter(|_| repo);
        let pr = input.cached.pr.as_ref().filter(|_| repo);
        let files = counted.map(|counted| counted.files).or(known).unwrap_or(0);
        let standing = Standing {
            ci_failed: pr.is_some_and(|pr| pr.ci_failed),
            sent_back: pr.is_some_and(|pr| pr.sent_back),
            task: input.cached.task,
            no_repo: !repo,
            asking: input.look == Some(rail::Look::Waiting),
            can_stop: input.can_stop,
            merge: pr.map_or(merge::Merge::Unknown, |pr| pr.merge),
            uncommitted: files > 0,
        };
        let words = Words {
            note: input.note,
            asked: input.asked,
            doing: input.doing,
            last: input.last,
            look: input.look,
            files,
            files_cut: counted.is_some_and(Counted::cut),
            trouble: merge::trouble_of(column, standing.task, !standing.uncommitted, pr),
        };
        Glance {
            branch: input.branch.map(|branch| facts::cut_middle(&branch.name, BRANCH_CHARS)),
            delta: delta_of(known, counted),
            pill: pr.map(|pr| pr.pill.clone()),
            ship: ship_step(pr, files),
            // A Stop that is waited for, or that did not take, is what the card has to say: it is in the place of the rest, as a note is.
            said: input.stop.map_or_else(|| said_line(column, &words), |line| line.words.to_string()),
            told: told_line(column, &words),
            noted: input.note.is_some() || input.stop.is_some_and(|line| line.amber),
            offer: offer(column, standing),
            repo,
        }
    }

    /// A clean, open pull request can be visited even when it cannot be merged.
    /// Keep the existing confirmation sheet and all review and fix actions.
    pub(super) fn visible_offer(&self, column: Column) -> Offer {
        if column == Column::IdleDone && self.offer.main.is_none() && matches!(self.ship, Ship::Page(_)) {
            Offer { main: Some(Act::Ship), ..self.offer }
        } else {
            self.offer
        }
    }

    pub(super) fn button_label(&self, act: Act, busy: bool) -> String {
        match (act, &self.ship, &self.pill) {
            (Act::Merge, _, Some(pill)) => tr_f!("Merge PR #{number}", number = pill.number),
            (Act::Ship, Ship::Page(_), _) => tr!("Open PR").to_string(),
            (Act::Ship, Ship::Commit, _) => tr!("Commit").to_string(),
            (Act::Ship, Ship::Sheet, _) => tr!("Create pull request").to_string(),
            _ => act.said(busy).to_string(),
        }
    }

    /// The card in one line, for a script: its column, branch, changes, pull request and buttons.
    pub(super) fn describe(&self, column: Column) -> String {
        let delta = match self.delta {
            Delta::Unknown => "-".to_string(),
            Delta::Clean => "clean".to_string(),
            Delta::Files(files) => format!("{files} files"),
            Delta::Lines(lines) => format!("+{} -{}", lines.added, lines.removed),
            Delta::FilesCut(files) => format!("{} files", diff::at_least(files, true)),
        };
        let buttons: Vec<&str> = self.offer.acts().map(|act| act.label()).collect();
        format!(
            "{} | {} | {} | {} | {}",
            column.label(),
            self.branch.as_deref().unwrap_or("-"),
            delta,
            // A folder with no repository has no pull request to say none of.
            if self.repo { self.pill.as_ref().map_or_else(|| "no PR".to_string(), PrPill::text) } else { "-".to_string() },
            if buttons.is_empty() { "no buttons".to_string() } else { buttons.join(", ") },
        )
    }
}

// ---- what is read, and when --------------------------------------------------------------------

/// How long what was counted of a folder's changes is believed before it is counted again.
const COUNT_FOR: Duration = Duration::from_secs(4);
/// How many folders one pass counts, and how many it asks GitHub about: `gh` is a call over the network for each.
const COUNT_AT_ONCE: usize = 4;
const ASK_AT_ONCE: usize = 2;
/// How many folders are remembered: more than a person has tabs open, and not more than a long day of opening and closing them.
const KEPT_MOST: usize = 200;

/// What the Board has read of one folder.
#[derive(Default)]
pub(super) struct Reading {
    counted: Option<Counted>,
    /// When it was counted, or tried: a folder that git cannot be asked about is not asked again at once.
    checked: Option<Instant>,
    /// Cursio made the task the folder is in.
    task: bool,
    pr: Option<Asked>,
    /// When GitHub is asked again for the pull request: what `gitops::watcher` decides, as the panel of the files does.
    watcher: Watcher,
    /// A job is counting it, or asking about it, and no second one is to go out meanwhile.
    counting: bool,
    asking: bool,
}

/// What GitHub said of the pull request of a branch.
struct Asked {
    branch: String,
    /// None for a branch that has no pull request, and when it could not be said and nothing was said before.
    view: Option<PrView>,
}

/// What the Board has of a folder, as a card is drawn from it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Cached {
    pub(super) counted: Option<Counted>,
    pub(super) task: bool,
    pub(super) pr: Option<PrView>,
}

/// Which of the two kinds of job can start: one of each at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Slots {
    pub(super) count: bool,
    pub(super) ask: bool,
}

/// What is to be read now: the folders to count, and the folders to ask GitHub about with the branch each is on.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Plan {
    pub(super) count: Vec<PathBuf>,
    pub(super) ask: Vec<(PathBuf, String)>,
}

/// What of `want` (each folder with the branch it is on, when that is one that can have a pull request) is due: what was counted
/// longer ago than `COUNT_FOR`, and what the watcher says is to be asked again. The folders it returns are marked as being read,
/// until `store_counted` or `store_asked` or `release` says they are not; a folder that is being read is not returned again.
pub(super) fn plan(cache: &mut HashMap<PathBuf, Reading>, want: &[(PathBuf, Option<String>)], now: Instant, free: Slots) -> Plan {
    if cache.len() > KEPT_MOST {
        cache.retain(|root, _| want.iter().any(|(wanted, _)| wanted == root));
    }
    let mut plan = Plan::default();
    for (root, branch) in want {
        let reading = cache.entry(root.clone()).or_default();
        // What was said of the pull request of another branch is not said of this one, which has not been asked.
        if reading.pr.as_ref().is_some_and(|asked| Some(&asked.branch) != branch.as_ref()) {
            reading.pr = None;
            reading.watcher = Watcher::new();
        }
        let stale = reading.checked.is_none_or(|at| now.saturating_duration_since(at) >= COUNT_FOR);
        if free.count && plan.count.len() < COUNT_AT_ONCE && !reading.counting && stale {
            reading.counting = true;
            plan.count.push(root.clone());
        }
        if let Some(branch) = branch
            && free.ask
            && plan.ask.len() < ASK_AT_ONCE
            && !reading.asking
            && reading.watcher.due(now)
        {
            reading.asking = true;
            plan.ask.push((root.clone(), branch.clone()));
        }
    }
    plan
}

/// A folder was counted (or could not be: `counted` is none and what was counted before stays).
pub(super) fn store_counted(cache: &mut HashMap<PathBuf, Reading>, root: PathBuf, counted: Option<Counted>, task: bool, now: Instant) {
    let reading = cache.entry(root).or_default();
    reading.counting = false;
    reading.checked = Some(now);
    if counted.is_some() {
        reading.counted = counted;
    }
    reading.task = task;
}

/// GitHub answered for the branch of a folder. A pull request that could not be asked for (no network, no sign-in) leaves what was
/// known of the branch where it was, and the watcher waits longer before it is asked again.
pub(super) fn store_asked(
    cache: &mut HashMap<PathBuf, Reading>,
    root: PathBuf,
    branch: String,
    found: Result<Option<gitops::Pr>, gitops::Error>,
    now: Instant,
) {
    let reading = cache.entry(root).or_default();
    reading.asking = false;
    reading.watcher.record(now, &found);
    let known = reading.pr.as_ref().filter(|asked| asked.branch == branch).and_then(|asked| asked.view.as_ref());
    let view = match found {
        // A read that was out while a merge was made must not open the pull request again (`merge::newest`).
        Ok(pr) => pr.map(|pr| merge::newest(known, PrView::of(&pr))),
        Err(_) => known.cloned(),
    };
    // A pull request that was open when it was last read and is merged now: the Task is done, and a show of fireworks goes off over the Threads by itself (`/fireworks auto off` ends that). One that was
    // merged before this window read it for the first time is no news.
    let just_merged = known.is_some_and(|before| {
        before.merge != merge::Merge::Merged && view.as_ref().is_some_and(|now| now.merge == merge::Merge::Merged && now.pill.number == before.pill.number)
    });
    reading.pr = Some(Asked { branch, view });
    if just_merged {
        crate::chat_ui::backdrops::fireworks_for_merge();
    }
}

/// The folder at `root` is asked about again at the next chance: what the watcher keeps back is let go.
pub(super) fn ask_again(cache: &mut HashMap<PathBuf, Reading>, root: &Path) {
    if let Some(reading) = cache.get_mut(root) {
        reading.watcher = Watcher::new();
    }
}

/// The number of the pull request that was read for `branch` of the folder at `root` when it is merged.
pub(super) fn merged_in(cache: &HashMap<PathBuf, Reading>, root: &Path, branch: Option<&str>) -> Option<u64> {
    cached(cache, root, branch).pr.filter(|pr| pr.merge == merge::Merge::Merged).map(|pr| pr.pill.number)
}

/// Whether the window can be seen is told to the watcher of every folder: none asks GitHub while it cannot (`Watcher::set_visible`), and the
/// ask that waited is due again when it can. Told before each plan, so that it is a fact of the moment and not of the last time a frame ran.
pub(super) fn show_to(cache: &mut HashMap<PathBuf, Reading>, visible: bool) {
    for reading in cache.values_mut() {
        reading.watcher.set_visible(visible);
    }
}

/// The jobs that were out are gone (the Board was put away before they came back): the folders they were reading are due again.
pub(super) fn release(cache: &mut HashMap<PathBuf, Reading>) {
    for reading in cache.values_mut() {
        reading.counting = false;
        reading.asking = false;
    }
}

pub(super) fn cached(cache: &HashMap<PathBuf, Reading>, root: &Path, branch: Option<&str>) -> Cached {
    let Some(reading) = cache.get(root) else { return Cached::default() };
    Cached {
        counted: reading.counted,
        task: reading.task,
        pr: reading
            .pr
            .as_ref()
            .filter(|asked| Some(asked.branch.as_str()) == branch)
            .and_then(|asked| asked.view.clone()),
    }
}

thread_local! {
    /// What the Board has read, of every folder of this Mac, for as long as the program runs. The window's thread is the one that
    /// draws and the one that stores what a job found, so no lock is needed; every window of the program shares it.
    static READ: RefCell<HashMap<PathBuf, Reading>> = RefCell::new(HashMap::new());
    /// The same for the folders of another computer, by the name of the computer: a path means one thing here and another there, and
    /// the same folder name on two computers is two folders.
    static READ_THERE: RefCell<HashMap<String, HashMap<PathBuf, Reading>>> = RefCell::new(HashMap::new());
}

/// What the Board has read of the folders of `machine` (none: of this Mac), to be looked at or stored into.
pub(super) fn reads<R>(machine: Option<&str>, with: impl FnOnce(&mut HashMap<PathBuf, Reading>) -> R) -> R {
    match machine {
        None => READ.with(|cache| with(&mut cache.borrow_mut())),
        Some(name) => READ_THERE.with(|all| with(all.borrow_mut().entry(name.to_string()).or_default())),
    }
}

// ---- the Board's own state, in the overview ----------------------------------------------------

/// How long what a button found out stays on its card.
const NOTE_FOR: Duration = Duration::from_secs(8);

/// A line a button put on its card, for the person to read.
struct Note {
    tab: u64,
    words: String,
    at: Instant,
}

/// What a button is doing while it reads a pull request.
struct Sending {
    tab: u64,
    act: Act,
    _work: Task<()>,
}

/// What belongs to the Board while it is open: the jobs that read for it and what its buttons are doing. All of it goes with the
/// overview, and the jobs with it: a read that was not finished is left, and is asked again at the next opening.
#[derive(Default)]
pub(super) struct Board {
    count: Option<Task<()>>,
    ask: Option<Task<()>>,
    sending: Option<Sending>,
    notes: Vec<Note>,
    /// The cards that were sent Stop and wait for their agents, or say that one did not stop.
    pub(super) stops: stop::Stops,
    /// The presses of Bring back that wait for the server, and the words it refused them with (`trays_closed.rs`).
    pub(super) backs: trays::Backs,
}

impl Board {
    /// What the last button of the card of tab `tab` found out, while it is new.
    fn note(&self, tab: u64, now: Instant) -> Option<&str> {
        self.notes
            .iter()
            .rev()
            .find(|note| note.tab == tab && now.saturating_duration_since(note.at) < NOTE_FOR)
            .map(|note| note.words.as_str())
    }

    fn say(&mut self, tab: u64, words: String, now: Instant) {
        self.notes.retain(|note| note.tab != tab && now.saturating_duration_since(note.at) < NOTE_FOR);
        self.notes.push(Note { tab, words, at: now });
    }

    /// Takes the note of the card of tab `tab` away: what it said is over (an answer that was held is sent).
    fn unsay(&mut self, tab: u64) {
        self.notes.retain(|note| note.tab != tab);
    }

    /// The button of tab `tab` that is reading, if one is (or Stop, which waits for its agent).
    pub(super) fn reading(&self, tab: u64) -> Option<Act> {
        self.sending.as_ref().filter(|sending| sending.tab == tab).map(|sending| sending.act).or_else(|| self.stops.reading(tab))
    }
}

impl Drop for Board {
    fn drop(&mut self) {
        // Not while the thread is going: its memory may be gone already.
        let _ = READ.try_with(|cache| {
            if let Ok(mut cache) = cache.try_borrow_mut() {
                release(&mut cache);
            }
        });
        let _ = READ_THERE.try_with(|all| {
            if let Ok(mut all) = all.try_borrow_mut() {
                all.values_mut().for_each(release);
            }
        });
    }
}

/// The pull request of the branch of the folder at `root`, where the folder is: asked of GitHub from here, or of the Cursio on the
/// computer that has the folder (`cursio git pr`, through ssh), which asks GitHub from there.
fn pull_request_of(place: &ship::Place, root: &Path) -> Result<Option<gitops::Pr>, gitops::Error> {
    match place {
        ship::Place::Here => gitops::pr_for_branch(root),
        ship::Place::There(_) => ship::ask(place, root, &ship::Do::Pr).map(|value| ship::field::<Option<gitops::Pr>>(&value, "pr").flatten()),
    }
}

/// How the sheet that makes a pull request is waited for: the panel of the files takes the tab that is in front a frame after it
/// is in front, and a sheet opened before that is for the tab that was there.
const SHOWN_EVERY: Duration = Duration::from_millis(100);
const SHOWN_TRIES: usize = 20;

/// Which report of a pull request a button sends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Report {
    Ci,
    Review,
}

impl Workspace {
    /// The folder a card tells the git of: the project the tab's panes are in, which is not always the one the tab stands under in
    /// the strip (a tab that was kept with another project stands there).
    pub(super) fn card_root(&self, ix: usize) -> Option<&Path> {
        let tab = self.tabs.get(ix)?;
        self.tab_project(tab).map(|found| found.worktree())
    }

    /// The agent of a pane, as the rail lists it.
    pub(super) fn card_agent<'a>(&self, pane: PaneId, agents: &'a [rail::Agent]) -> Option<&'a rail::Agent> {
        agents.iter().find(|agent| agent.key == (self.machine.clone(), pane))
    }

    /// What the agent of a pane says with its look: what it asks, or what failed. The queue of asks has the last word on whether it
    /// asks, as it has for the badges of the tab. A card of the lane that is called `Needs you` says what is asked and not the word again
    /// (`activity::View::question`): the lane says it, and so does the word at the end of the title of a card in a family.
    fn card_asked(&self, pane: PaneId, column: Column, agents: &[rail::Agent]) -> Option<String> {
        let agent = self.card_agent(pane, agents)?;
        let standing = self.queue_view.get(&pane);
        let queued = rail::look_by_queue(agent.look, standing);
        let asked = match standing {
            Some(crate::waiting::Standing::Asks(title)) => Some(title.as_str()),
            _ => None,
        };
        let told = if queued == rail::Look::Waiting && agent.look != rail::Look::Waiting { asked } else { agent.message.as_deref() };
        // In the words every place says it with (`activity`): `Needs you: <the question>`, `Failed: <what failed>`; none when it
        // has said no more than that it waits. A card says each fact once: in the lane `Needs you` a question comes without its first two
        // words, and what failed without its first word, since the foot of the card (`stopped`) or the end of its title (`Failed`) says that.
        agent.say_with(queued, told, |view| view.on_a_card(column == Column::NeedsInput))
    }

    /// What a card is, worked out from what the window knows of the tab and what the Board has read.
    pub(super) fn board_glance(
        &self,
        ix: usize,
        column: Column,
        stand: &Stand,
        agents: &[rail::Agent],
        overview: &Overview,
        cx: &gpui_kit::App,
    ) -> Glance {
        let found = self.tab_facts(ix, cx);
        let cached = match self.card_root(ix) {
            Some(root) => reads(self.machine.as_deref(), |cache| cached(cache, root, found.branch.as_ref().map(|branch| branch.name.as_str()))),
            None => Cached::default(),
        };
        let asked = stand.pane.filter(|_| matches!(stand.look, Some(rail::Look::Waiting | rail::Look::Error))).and_then(|pane| self.card_asked(pane, column, agents));
        let doing = stand
            .pane
            .filter(|_| stand.look == Some(rail::Look::Working))
            .and_then(|pane| self.card_agent(pane, agents))
            .and_then(|agent| agent.say(|view| view.telling()));
        let last = found.last.as_ref().map(|last| last.text.as_str());
        let note = self.tabs.get(ix).and_then(|tab| overview.board.note(tab.id, Instant::now()));
        // Only a card at work has a Stop to offer, and a card that was sent one says how it went (`stop.rs`).
        let can_stop = column == Column::Working && !self.board_stop_panes(ix, agents).is_empty();
        let stop = self.tabs.get(ix).and_then(|tab| overview.board.stops.line(tab.id, widgets::now()));
        Glance::of(
            column,
            &Inputs {
                // A branch that the facts of the tab give is a repository, whether or not the project of its pane has been found yet.
                repo: found.branch.is_some() || self.card_in_repository(ix),
                branch: found.branch.as_ref(),
                cached: &cached,
                asked: asked.as_deref(),
                doing: doing.as_deref(),
                last,
                look: stand.look,
                note,
                can_stop,
                stop,
            },
        )
    }

    /// Whether the Board's reading is in use: it is open, which is when `board_keep` reads and the facts it keeps are kept up by the pace of
    /// `gitops::watcher`. Closed, nothing reads for it, and what it kept is a thing of the past that nothing refreshes.
    pub(super) fn board_reads(&self) -> bool {
        self.overview.is_some()
    }

    /// The pull request that the Board has read for the tab at `ix`, whose facts are `found`, for where its card lies (`placing::place`): the one
    /// that its card's pill is made of, and none for a folder with no git repository (`board_glance` leaves it out of the card as well).
    /// None too whatever was read while the Board is not open (`board_reads`): the bar counts by what the agents do alone then, and no
    /// timer is set to read a pull request for a number.
    pub(super) fn board_pr_of(&self, ix: usize, found: &facts::Facts) -> Option<PrView> {
        if !self.board_reads() {
            return None;
        }
        let repo = found.branch.is_some() || self.card_in_repository(ix);
        let root = self.card_root(ix).filter(|_| repo)?;
        let branch = found.branch.as_ref().map(|branch| branch.name.as_str());
        reads(self.machine.as_deref(), |cache| cached(cache, root, branch)).pr
    }

    /// Whether the folder of the card of the tab at `ix` is in a git repository. A folder that was opened and has no git, and a tab that
    /// is in no project, have no changes to look over, nothing to ship and no pull request: their card says none of those and has
    /// none of those buttons (Open, Answer and Archive Task are about the tab, and stay).
    pub(super) fn card_in_repository(&self, ix: usize) -> bool {
        self.tabs.get(ix).and_then(|tab| self.tab_project(tab)).is_some_and(|found| found.kind == crate::projects::Kind::Git)
    }

    /// Starts the reading that the Board is due for, away from the window: the changes of each tab's folder and, for a branch that
    /// can have one, its pull request. Looked at before each frame while the Board is open, and starts nothing most times. A window
    /// that is of another computer has no folder here to count, so it asks only for the pull requests, of the Cursio there.
    ///
    /// `visible` is whether the window can be seen (`branch::seen`): the pull requests are asked of GitHub by the pace of `gitops::watcher`:
    /// none while the window is hidden, at least 15 seconds apart while checks run, two minutes apart otherwise, and longer after a failure.
    /// The one ask that is not held to it is the look that follows a merge a person made here (`merge.rs`), which goes at once.
    pub(super) fn board_keep(&mut self, visible: bool, cx: &mut Context<Self>) {
        let Some(overview) = self.overview.as_ref() else {
            return;
        };
        let local = self.machine.is_none();
        let free = Slots { count: local && overview.board.count.is_none(), ask: overview.board.ask.is_none() };
        if !free.count && !free.ask {
            return;
        }
        // Where the pull requests are asked: here, or by the Cursio of the computer that the window is of. A computer that the config
        // does not name any more is not asked.
        let Ok(place) = ship::place_of(&self.config, self.machine.as_deref()) else { return };
        let machine = self.machine.clone();
        let mut want: Vec<(PathBuf, Option<String>)> = Vec::new();
        for ix in 0..self.tabs.len() {
            let Some(root) = self.card_root(ix) else { continue };
            if want.iter().any(|(known, _)| known == root) {
                continue;
            }
            // The default branch and a commit that is no branch have no pull request of their own to ask for.
            let branch = self.tab_facts(ix, cx).branch.filter(|branch| !branch.detached && !branch.is_default).map(|branch| branch.name);
            want.push((root.to_path_buf(), branch));
        }
        let now = Instant::now();
        let due = reads(machine.as_deref(), |cache| {
            show_to(cache, visible);
            plan(cache, &want, now, free)
        });
        if !due.count.is_empty() {
            let roots = due.count;
            let work = cx.spawn(async move |this, cx| {
                let found = cx
                    .background_executor()
                    .spawn(async move {
                        roots
                            .into_iter()
                            .map(|root| {
                                let counted = count_changes(&root);
                                let task = worktree::made_in(&root).is_some();
                                (root, counted, task)
                            })
                            .collect::<Vec<_>>()
                    })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    let now = Instant::now();
                    reads(None, |cache| {
                        for (root, counted, task) in found {
                            store_counted(cache, root, counted, task, now);
                        }
                    });
                    if let Some(overview) = this.overview.as_mut() {
                        overview.board.count = None;
                    }
                    cx.notify();
                });
            });
            if let Some(overview) = self.overview.as_mut() {
                overview.board.count = Some(work);
            }
        }
        if !due.ask.is_empty() {
            let asks = due.ask;
            let work = cx.spawn(async move |this, cx| {
                let found = cx
                    .background_executor()
                    .spawn(async move {
                        asks.into_iter()
                            .map(|(root, branch)| {
                                let found = pull_request_of(&place, &root);
                                (root, branch, found)
                            })
                            .collect::<Vec<_>>()
                    })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    let now = Instant::now();
                    reads(machine.as_deref(), |cache| {
                        for (root, branch, found) in found {
                            store_asked(cache, root, branch, found, now);
                        }
                    });
                    if let Some(overview) = this.overview.as_mut() {
                        overview.board.ask = None;
                    }
                    cx.notify();
                });
            });
            if let Some(overview) = self.overview.as_mut() {
                overview.board.ask = Some(work);
            }
        }
    }

    // ---- the buttons ------------------------------------------------------------------------

    /// What a card says for a few seconds in place of its words.
    pub(super) fn board_say(&mut self, tab: u64, words: String, cx: &mut Context<Self>) {
        if let Some(overview) = self.overview.as_mut() {
            overview.board.say(tab, words, Instant::now());
        }
        cx.notify();
    }

    /// The tab of a card comes to the front and the Board goes: how every button that works on a tab begins.
    pub(super) fn board_go(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.end_overview();
        self.select_tab_at(ix, window, cx);
    }

    /// The pane to go to for the question of a card: the one that asks, else the one that failed, else the one in front of the card's stack, which is the pane that names the tab
    /// (`naming_pane`, b1471) and not the one that has the keyboard, a page beside a Thread while the person is choosing in it.
    fn board_asking_pane(&self, ix: usize, agents: &[rail::Agent]) -> Option<PaneId> {
        let tab = self.tabs.get(ix)?;
        let badges = self.badges(&self.float.panes(tab), agents);
        [rail::Look::Waiting, rail::Look::Error]
            .into_iter()
            .find_map(|look| badges.iter().find(|badge| badge.look == look).map(|badge| badge.pane))
            .or(Some(self.naming_pane(tab)))
    }

    /// A button of the card of the tab at `ix` was pressed.
    pub(in crate::workspace) fn board_do(&mut self, act: Act, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix >= self.tabs.len() {
            return;
        }
        match act {
            Act::Resume => {
                self.pick_card(ix, window, cx);
                // The Open of a card that asks: its thread comes up with the keyboard on the card, as the Answer's does.
                if let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) {
                    self.hand_keyboard_to_card(pane, window, cx);
                }
            }
            Act::Answer => {
                let agents = self.agents(cx);
                match self.board_asking_pane(ix, &agents) {
                    Some(pane) => {
                        self.end_overview();
                        self.reveal_to_answer(pane, window, cx);
                    }
                    None => self.pick_card(ix, window, cx),
                }
            }
            Act::Diff => {
                self.board_go(ix, window, cx);
                self.card_open(card::View::Changes, window, cx);
            }
            Act::Ship => self.board_ship(ix, window, cx),
            Act::FixCi => self.board_send(ix, Report::Ci, window, cx),
            Act::FixReview => self.board_send(ix, Report::Review, window, cx),
            Act::Archive => {
                self.board_go(ix, window, cx);
                self.open_archive_task(window, cx);
            }
            Act::Stop => self.board_stop(ix, cx),
            // The tab comes to the front under the sheet, as Archive's does: Merge opens the one sheet and merges nothing itself.
            Act::Merge => {
                self.board_go(ix, window, cx);
                self.open_merge_task(window, cx);
            }
            // Pressed in the rows of the block under a Manager's card, which name the helper (`board_bring_back`): no card offers it.
            Act::BringBack => {}
        }
    }

    /// An offer of the ask on the card of the tab at `ix` was pressed. This is the one place that says what a press does for the card.
    /// A Thread answers in its own words, as for a press of its own button (`ChatView::answer_from_board`), and only the ask that the card
    /// was drawn for: a press on a card that the agent has since moved past tells it nothing, and the card says why and stays, with the
    /// Board where it was (the person is not taken from it, and nothing they began in the Thread is answered over).
    /// A Terminal agent's dialog is on its screen: the press goes to the shell (`WorkspaceEvent::BoardAnswer`), which answers it as it
    /// answers a press on the rail's card, and tells the card by `board_told` when nothing was typed. The arm at the end, which opens the
    /// tab, is what an offer that cannot be pressed from here does (a question that a press cannot answer alone, an agent that is not in the window).
    pub(in crate::workspace) fn board_choose(&mut self, ix: usize, pane: Option<PaneId>, pressed: &Pressed, window: &mut Window, cx: &mut Context<Self>) {
        if pressed.thread {
            let chat = pane.and_then(|pane| self.panes.get(&pane)).and_then(|pane| pane.chat.clone());
            if let Some((chat, number)) = chat.zip(pressed.ask) {
                match chat.update(cx, |view, cx| view.answer_from_board(number, pressed.option, pressed.risk, &pressed.label, window, cx)) {
                    crate::chat_ui::BoardAnswer::Told => {
                        cx.notify();
                        return;
                    }
                    crate::chat_ui::BoardAnswer::Declined(why) => {
                        if let Some(tab) = self.tabs.get(ix).map(|tab| tab.id) {
                            self.board_say(tab, why.words().to_string(), cx);
                        }
                        return;
                    }
                    crate::chat_ui::BoardAnswer::NotHere => {}
                }
            }
        } else if let Some(pane) = pane.filter(|pane| self.panes.contains_key(pane)) {
            cx.emit(WorkspaceEvent::BoardAnswer { pane, option: pressed.option, label: pressed.label.clone() });
            return;
        }
        self.board_do(Act::Resume, ix, window, cx);
    }

    /// What the shell tells the card of the pane's tab about the answer that its button pressed: what it does for the person to read
    /// (`Some`: the answer is held for a moment, or it was not typed and why), or that the note is done with (`None`: it was sent, and the
    /// card goes where the agent's state puts it).
    pub fn board_told(&mut self, pane: PaneId, words: Option<String>, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.iter().find(|tab| self.float.holds(tab, pane)).map(|tab| tab.id) else {
            return;
        };
        match words {
            Some(words) => self.board_say(tab, words, cx),
            None => {
                if let Some(overview) = self.overview.as_mut() {
                    overview.board.unsay(tab);
                }
                cx.notify();
            }
        }
    }

    /// "Ship / PR": commit what is left, or make the pull request, or go to the one that is made.
    fn board_ship(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(ix) else { return };
        let id = tab.id;
        let found = self.tab_facts(ix, cx);
        let branch = found.branch.as_ref();
        let cached = match self.card_root(ix) {
            Some(root) => reads(self.machine.as_deref(), |cache| cached(cache, root, branch.map(|branch| branch.name.as_str()))),
            None => Cached::default(),
        };
        let dirty = cached.counted.map(|counted| counted.files).or(branch.map(|branch| branch.dirty as usize)).unwrap_or(0);
        match ship_step(cached.pr.as_ref(), dirty) {
            // The page of a pull request that is made is not in the window: the Board stays, as the person is not taken from it.
            Ship::Page(url) => self.ship_open_url(&url, cx),
            Ship::Commit => {
                self.board_go(ix, window, cx);
                self.ship_goto_message(window, cx);
            }
            Ship::Sheet => {
                self.board_go(ix, window, cx);
                self.card_open(card::View::Changes, window, cx);
                self.board_sheet_when_shown(id, window, cx);
            }
        }
    }

    /// Opens the sheet that makes a pull request once the panel of the files is on the tab: it follows the tab that came to the
    /// front a frame later, and a sheet opened before that would be the one of the tab that was there. It gives up when the person
    /// has gone to another tab, or after two seconds.
    fn board_sheet_when_shown(&mut self, tab: u64, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            for _ in 0..SHOWN_TRIES {
                cx.background_executor().timer(SHOWN_EVERY).await;
                let done = this.update_in(cx, |this, window, cx| {
                    if this.tabs.get(this.active).map(|front| front.id) != Some(tab) {
                        return true;
                    }
                    if this.files.tree.is_none() || this.files.following != this.current_directory(cx) {
                        return false;
                    }
                    this.ship_open_sheet(window, cx);
                    true
                });
                if done.unwrap_or(true) {
                    return;
                }
            }
        })
        .detach();
    }

    /// "Fix CI" and "Fix review": reads the failed checks, or what reviewers wrote, of the tab's pull request away from the window
    /// and, when there is something, puts it on the line of the tab's agent for the person to look over and send. Nothing is sent.
    fn board_send(&mut self, ix: usize, report: Report, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get(ix) else { return };
        let id = tab.id;
        // Where the folder is: here, or on the computer the window is of, whose Cursio reads the pull request and says what it found.
        let place = match ship::place_of(&self.config, self.machine.as_deref()) {
            Ok(place) => place,
            Err(why) => {
                self.board_say(id, why, cx);
                return;
            }
        };
        let Some(root) = self.card_root(ix).map(Path::to_path_buf) else {
            self.board_say(id, tr!("This tab is not in a project folder").to_string(), cx);
            return;
        };
        let act = match report {
            Report::Ci => Act::FixCi,
            Report::Review => Act::FixReview,
        };
        if self.overview.as_ref().is_none_or(|overview| overview.board.sending.is_some()) {
            return;
        }
        let work = cx.spawn_in(window, async move |this, cx| {
            let told = cx
                .background_executor()
                .spawn(async move {
                    match report {
                        Report::Ci => ship::ci_told(&place, &root),
                        Report::Review => ship::review_told(&place, &root),
                    }
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| this.board_sent(id, told, window, cx));
        });
        if let Some(overview) = self.overview.as_mut() {
            overview.board.sending = Some(Sending { tab: id, act, _work: work });
        }
        cx.notify();
    }

    /// The report was read. What there is to send goes on the line of the agent of the tab (which comes to the front, with the Board
    /// put away); with no agent it is copied, as a prompt from the Changes is; what there is not, or could not be read, is said on the
    /// card.
    fn board_sent(&mut self, tab: u64, told: Result<gitops::Told, gitops::Error>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(overview) = self.overview.as_mut() {
            overview.board.sending = None;
        }
        let Some(ix) = self.tabs.iter().position(|found| found.id == tab) else { return };
        match told {
            Ok(gitops::Told::Prompt { number, text }) => {
                self.board_go(ix, window, cx);
                if self.who(cx).0 == Who::Nobody {
                    Self::copy_prompt_to_clipboard(&text, cx);
                    cx.emit(WorkspaceEvent::Tell(tr_f!("No agent is here: what pull request #{number} says is copied", number = number)));
                } else {
                    self.send_to_agent(Send::Ask(text), window, cx);
                }
            }
            Ok(gitops::Told::Nothing(why)) => self.board_say(tab, why, cx),
            Err(error) => self.board_say(tab, tr_f!("The pull request could not be read: {error}", error = error), cx),
        }
    }

    /// The word on the blue button of the Board's header: what the New Tab key opens, `New Thread`, or `New Terminal` where the settings say that a new tab
    /// is one. A window that a script drives has no such setting and a new tab there is a shell, but the word stays `New Thread`: it is the word of a
    /// person's window, and the one the pictures show. Where the work of the new Thread runs, in the folder or in a worktree of its own, is the chip of its
    /// field (`isolation`): the Board has no button of its own for a Task.
    pub(super) fn board_new_word(&self) -> &'static str {
        if self.config.new_tab == Some(crate::config::NewTabOpens::Terminal) {
            tr!("New Terminal")
        } else {
            tr!("New Thread")
        }
    }

    /// What the blue button does: what the New Tab key does (`open_new_tab`). The tab that opens is in front, so the Board goes by itself, as it goes
    /// for the key.
    pub(super) fn board_new_tab(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_new_tab(window, cx);
    }
}

#[cfg(test)]
mod language_tests;
#[cfg(test)]
mod tests {
    use super::*;
    use crate::gitops::{Check, Checks, Mergeable};

    fn check(name: &str, state: CheckState) -> Check {
        Check { name: name.to_string(), state, workflow: None, url: None }
    }

    fn pr(state: PrState, checks: Vec<Check>) -> gitops::Pr {
        gitops::Pr {
            number: 12,
            state,
            url: "https://github.com/o/r/pull/12".to_string(),
            title: "Add a thing".to_string(),
            draft: false,
            mergeable: Mergeable::Yes,
            review: None,
            head: "feature/x".to_string(),
            base: "main".to_string(),
            checks: Checks::of(checks),
            head_sha: String::new(),
        }
    }

    fn branch(name: &str, dirty: u32) -> facts::Branch {
        facts::Branch { name: name.to_string(), dirty, ahead: 0, behind: 0, detached: false, is_default: false }
    }

    #[test]
    fn a_card_offers_one_quiet_button_and_one_to_do_and_only_the_next_step() {
        let plain = Standing::default();
        let asking = Standing { asking: true, ..plain };
        let offered = |column, standing| {
            let offer = offer(column, standing);
            (offer.quiet, offer.main)
        };
        assert_eq!(offered(Column::NeedsInput, asking), (Some(Act::Resume), Some(Act::Answer)));
        assert_eq!(offered(Column::NeedsInput, plain), (Some(Act::Resume), None));
        assert_eq!(offered(Column::Working, plain), (Some(Act::Resume), None), "an agent at work is not waited for");
        // An agent at work that Stop can reach is offered Stop, and nowhere else is: a card that asks, or is done, has nothing to stop.
        let at_work = Standing { can_stop: true, ..plain };
        assert_eq!(offered(Column::Working, at_work), (Some(Act::Resume), Some(Act::Stop)));
        assert_eq!(offered(Column::Working, Standing { ci_failed: true, ..at_work }), (Some(Act::Resume), Some(Act::Stop)));
        assert_eq!(offered(Column::NeedsInput, at_work), (Some(Act::Resume), None));
        assert_eq!(offered(Column::ReviewReady, at_work), (Some(Act::Diff), Some(Act::Ship)));
        assert_eq!(offered(Column::IdleDone, at_work), (Some(Act::Resume), None));
        assert_eq!(offered(Column::ReviewReady, plain), (Some(Act::Diff), Some(Act::Ship)));
        assert_eq!(offered(Column::IdleDone, plain), (Some(Act::Resume), None), "a tab that is in no task has none to archive");
        let task = Standing { task: true, ..plain };
        assert_eq!(offered(Column::IdleDone, task), (Some(Act::Resume), Some(Act::Archive)));
        // What failed in CI is offered where there is a person to look, and takes the place of Ship and of Archive.
        let failing = Standing { ci_failed: true, ..plain };
        assert_eq!(offered(Column::ReviewReady, failing), (Some(Act::Diff), Some(Act::FixCi)));
        assert_eq!(offered(Column::IdleDone, Standing { task: true, ..failing }), (Some(Act::Resume), Some(Act::FixCi)));
        assert_eq!(offered(Column::NeedsInput, Standing { asking: true, ..failing }), (Some(Act::Resume), Some(Act::Answer)), "what asks is answered first");
        // build144_board_follows_pr: a card that is in Needs you for its pull request (it asks nothing itself), or that failed or ended unseen under a
        // red one, has the fix that the same pull request has in every other tray. It had only Open before, with a red pill over it.
        assert_eq!(offered(Column::NeedsInput, failing), (Some(Act::Resume), Some(Act::FixCi)));
        assert_eq!(offered(Column::NeedsInput, Standing { sent_back: true, ..plain }), (Some(Act::Resume), Some(Act::FixReview)));
        assert_eq!(offered(Column::Working, failing), (Some(Act::Resume), None));
        // A review that asks for changes has its own button, and a failed check comes before it.
        let sent_back = Standing { sent_back: true, ..plain };
        assert_eq!(offered(Column::ReviewReady, sent_back), (Some(Act::Diff), Some(Act::FixReview)));
        assert_eq!(offered(Column::ReviewReady, Standing { ci_failed: true, sent_back: true, ..plain }), (Some(Act::Diff), Some(Act::FixCi)));
        // A task in Review, where an open pull request puts a card (`placing.rs`): Merge when it is ready and nothing is left to commit, and the
        // fix and then the files before it. Ship is the one thing to do for every other card there.
        let ready = Standing { task: true, merge: merge::Merge::Ready, ..plain };
        assert_eq!(offered(Column::ReviewReady, ready), (Some(Act::Diff), Some(Act::Merge)));
        assert_eq!(offered(Column::ReviewReady, Standing { uncommitted: true, ..ready }), (Some(Act::Diff), Some(Act::Ship)), "files are committed first");
        assert_eq!(offered(Column::ReviewReady, Standing { ci_failed: true, ..ready }), (Some(Act::Diff), Some(Act::FixCi)));
        assert_eq!(offered(Column::ReviewReady, Standing { task: false, ..ready }), (Some(Act::Diff), Some(Act::Ship)), "a tab in no task has no Merge");
        assert_eq!(offered(Column::ReviewReady, Standing { merge: merge::Merge::Waiting, ..ready }), (Some(Act::Diff), Some(Act::Ship)));
        // Never more than two, and a card that is not at work always has its tab one click away.
        for column in Column::ALL {
            for bits in 0..128u8 {
                for merge in [merge::Merge::Unknown, merge::Merge::Ready, merge::Merge::Waiting, merge::Merge::Blocked, merge::Merge::Merged] {
                    let standing = Standing {
                        ci_failed: bits & 1 != 0,
                        sent_back: bits & 2 != 0,
                        task: bits & 4 != 0,
                        no_repo: bits & 8 != 0,
                        asking: bits & 16 != 0,
                        can_stop: bits & 32 != 0,
                        merge,
                        uncommitted: bits & 64 != 0,
                    };
                    let given = offer(column, standing);
                    assert!(given.acts().count() <= 2, "{column:?} {standing:?}");
                    assert!(given.quiet.is_some(), "{column:?} {standing:?}");
                    assert!(given.main != Some(Act::Resume), "the quiet one is never offered twice: {column:?} {standing:?}");
                    assert_eq!(given.acts().any(|act| act == Act::Stop), column == Column::Working && standing.can_stop, "{column:?} {standing:?}");
                    // Merge is for a task that is done, whose pull request is ready, and for a task in Review whose pull request is ready and whose
                    // folder has nothing left to commit, with no fix to make and a repository to ship from; and for nothing else.
                    let in_done = column == Column::IdleDone && standing.task && merge == merge::Merge::Ready;
                    let in_review = column == Column::ReviewReady
                        && standing.task
                        && merge == merge::Merge::Ready
                        && !standing.uncommitted
                        && !standing.no_repo
                        && !standing.ci_failed
                        && !standing.sent_back;
                    assert_eq!(given.acts().any(|act| act == Act::Merge), in_done || in_review, "{column:?} {standing:?}");
                }
            }
        }
    }

    #[test]
    fn the_buttons_are_named_for_a_script_by_what_they_do_and_the_card_they_are_on() {
        let names: Vec<(&str, &str)> =
            [Act::Answer, Act::Diff, Act::Ship, Act::FixCi, Act::Archive, Act::Resume, Act::FixReview, Act::Stop, Act::Merge, Act::BringBack]
                .into_iter()
                .map(|act| (act.slug(), act.label()))
                .collect();
        assert_eq!(
            names,
            [
                ("board-answer", "Answer"),
                ("board-diff", "Review"),
                ("board-ship", "Ship"),
                ("board-fix-ci", "Fix CI"),
                ("board-archive", "Archive"),
                ("board-open", "Open"),
                ("board-fix-review", "Fix review"),
                ("board-stop", "Stop"),
                ("board-merge", "Merge"),
                ("board-bring-back", "Bring back"),
            ]
        );
        assert_eq!(Act::BringBack.reading(), "Bringing back\u{2026}", "a Bring back that waits for the server says so");
        assert_eq!(Act::FixCi.reading(), "Reading\u{2026}");
        assert_eq!(Act::Stop.reading(), "Stopping\u{2026}", "a Stop that waits for its agent says so");
        assert_eq!(Act::Answer.reading(), "Answer", "only the buttons that wait for something say another word");
    }

    #[test]
    fn check_counts_keep_pending_and_failed_jobs_out_of_the_pass_count() {
        let checks = [CheckState::Passed, CheckState::Skipped, CheckState::Failed, CheckState::Pending, CheckState::Cancelled, CheckState::Unknown];
        let jobs = checks.into_iter().map(|state| check("job", state)).collect();
        assert_eq!(PrView::of(&pr(PrState::Open, jobs)).pill.checks, Some((1, 5)));
        assert_eq!(PrView::of(&pr(PrState::Open, vec![])).pill.checks, None);
        assert_eq!(PrView::of(&pr(PrState::Merged, vec![check("job", CheckState::Passed)])).pill.checks, None);
    }

    #[test]
    fn pointing_reveals_other_actions_without_replacing_the_primary_target() {
        for other in [Act::Stop, Act::Archive] {
            let offer = Offer { quiet: Some(Act::Resume), main: Some(other) };
            assert_eq!(offer.card_actions(false), (None, Some(Act::Resume)));
            assert_eq!(offer.card_actions(true), (Some(other), Some(Act::Resume)));
        }
        let offer = Offer { quiet: Some(Act::Resume), main: Some(Act::Answer) };
        assert_eq!(offer.card_actions(false), (None, Some(Act::Answer)));
        assert_eq!(offer.card_actions(true), (Some(Act::Resume), Some(Act::Answer)));
    }

    #[test]
    fn the_pill_says_where_the_pull_request_stands() {
        let words = |pr: &gitops::Pr| PrView::of(pr).pill.text();
        let passing = pr(PrState::Open, vec![check("build", CheckState::Passed), check("lint", CheckState::Skipped)]);
        assert_eq!(words(&passing), "#12 Passing");
        assert_eq!(PrView::of(&passing).pill.tone, Tone::Good);
        let failing = pr(PrState::Open, vec![check("build", CheckState::Passed), check("lint", CheckState::Failed)]);
        assert_eq!((words(&failing), PrView::of(&failing).pill.tone), ("#12 Failing".to_string(), Tone::Bad));
        let pending = pr(PrState::Open, vec![check("build", CheckState::Pending)]);
        assert_eq!((words(&pending), PrView::of(&pending).pill.tone), ("#12 Pending".to_string(), Tone::Wait));
        // A failure comes before what is not done.
        let both = pr(PrState::Open, vec![check("a", CheckState::Pending), check("b", CheckState::Failed)]);
        assert_eq!(words(&both), "#12 Failing");
        // No checks: the state of the pull request itself.
        assert_eq!(words(&pr(PrState::Open, vec![])), "#12 Open");
        assert_eq!(words(&gitops::Pr { draft: true, ..pr(PrState::Open, vec![]) }), "#12 Draft");
        // One that is over says so, whatever its checks said.
        assert_eq!(words(&pr(PrState::Merged, vec![check("x", CheckState::Failed)])), "#12 Merged");
        assert_eq!(words(&pr(PrState::Closed, vec![])), "#12 Closed");
    }

    #[test]
    fn only_an_open_pull_request_is_one_to_fix() {
        let failing = pr(PrState::Open, vec![check("lint", CheckState::Failed)]);
        let view = PrView::of(&failing);
        assert!((view.ci_failed, view.sent_back, view.open) == (true, false, true));
        let asked = gitops::Pr { review: Some(Review::ChangesRequested), ..pr(PrState::Open, vec![]) };
        let view = PrView::of(&asked);
        assert!((view.ci_failed, view.sent_back) == (false, true));
        assert_eq!(view.trouble.as_deref(), Some("Changes requested on #12"));
        for state in [PrState::Merged, PrState::Closed] {
            let over = gitops::Pr { review: Some(Review::ChangesRequested), ..pr(state, vec![check("lint", CheckState::Failed)]) };
            let view = PrView::of(&over);
            assert!(!view.ci_failed && !view.sent_back && !view.open && view.trouble.is_none(), "{state:?}");
        }
    }

    #[test]
    fn what_is_wrong_with_a_pull_request_names_the_checks_that_fail() {
        let one = pr(PrState::Open, vec![check("ci / clippy", CheckState::Failed), check("ci / test", CheckState::Passed)]);
        assert_eq!(trouble_of(&one).as_deref(), Some("Failing: ci / clippy"));
        let two = pr(PrState::Open, vec![check("ci / clippy", CheckState::Failed), check("ci / test", CheckState::Failed), check("e2e", CheckState::Failed)]);
        assert_eq!(trouble_of(&two).as_deref(), Some("Failing: ci / clippy and 2 more"));
        // Cancelled makes it failing, and a name cannot be put to it.
        let cancelled = pr(PrState::Open, vec![check("ci", CheckState::Cancelled)]);
        assert_eq!(trouble_of(&cancelled).as_deref(), Some("1 check failing"));
        assert_eq!(trouble_of(&pr(PrState::Open, vec![check("ci", CheckState::Passed)])), None);
    }

    #[test]
    fn ship_goes_where_the_work_is_left() {
        let open = PrView::of(&pr(PrState::Open, vec![]));
        let merged = PrView::of(&pr(PrState::Merged, vec![]));
        // Files that are not committed come first, whatever the pull request is.
        assert_eq!(ship_step(Some(&open), 3), Ship::Commit);
        assert_eq!(ship_step(None, 1), Ship::Commit);
        // Nothing left: the page of the pull request that is open, else the sheet that makes one.
        assert_eq!(ship_step(Some(&open), 0), Ship::Page("https://github.com/o/r/pull/12".to_string()));
        assert_eq!(ship_step(Some(&merged), 0), Ship::Sheet);
        assert_eq!(ship_step(None, 0), Ship::Sheet);
    }

    #[test]
    fn changes_are_told_by_the_lines_when_they_are_counted_and_by_the_files_before() {
        let counted = |files, added, removed| Counted { files, lines: diff::Count { added, removed, binary: false } };
        assert_eq!(delta_of(None, None), Delta::Unknown);
        assert_eq!(delta_of(Some(0), None), Delta::Clean);
        assert_eq!(delta_of(Some(4), None), Delta::Files(4));
        let lines = diff::Count { added: 12, removed: 3, binary: false };
        assert_eq!(delta_of(Some(4), Some(&counted(2, 12, 3))), Delta::Lines(lines), "what was counted is what is said");
        assert_eq!(delta_of(Some(4), Some(&counted(0, 0, 0))), Delta::Clean);
        assert_eq!(delta_of(Some(0), Some(&counted(2, 0, 0))), Delta::Files(2), "files with no lines to count are binary ones");
        let mut counts = HashMap::new();
        counts.insert("a.rs".to_string(), diff::Count { added: 5, removed: 1, binary: false });
        counts.insert("b.rs".to_string(), diff::Count { added: 7, removed: 2, binary: false });
        counts.insert("logo.png".to_string(), diff::Count { added: 0, removed: 0, binary: true });
        assert_eq!(total_of(&counts), lines);
    }

    #[test]
    fn a_card_says_what_its_agent_asks_before_anything_else_and_what_is_done_about_a_pull_request_in_trouble() {
        let words = Words { note: None, asked: None, doing: None, last: None, look: None, files: 0, files_cut: false, trouble: None };
        // A question is what a card that asks says; without one, the agent's last words; without those, that it waits.
        let asking = Words { asked: Some("Needs you: Allow Bash(git push)?"), last: Some("Done."), look: Some(rail::Look::Waiting), ..words };
        assert_eq!(said_line(Column::NeedsInput, &asking), "Needs you: Allow Bash(git push)?");
        let no_question = Words { asked: None, ..asking };
        assert_eq!(said_line(Column::NeedsInput, &no_question), "Done.");
        let nothing = Words { last: None, ..no_question };
        assert_eq!(said_line(Column::NeedsInput, &nothing), "Needs you");
        // The head of a family lies in this lane for the helpers that ask, while its own agent works: its foot says `Working for 2s`, so its words do not say `Needs you` over it.
        assert_eq!(said_line(Column::NeedsInput, &Words { look: Some(rail::Look::Working), ..nothing }), "Working");
        let failed = Words { look: Some(rail::Look::Error), ..nothing };
        assert_eq!(said_line(Column::NeedsInput, &failed), "Failed");
        // Work in hand: what the agent did last, else what it said, else that it works.
        let doing = Words { doing: Some("Editing src/lib.rs"), last: Some("Starting."), ..words };
        assert_eq!(said_line(Column::Working, &doing), "Editing src/lib.rs");
        assert_eq!(said_line(Column::Working, &Words { doing: None, ..doing }), "Starting.");
        assert_eq!(said_line(Column::Working, &words), "Working");
        // Done: a pull request in trouble is what there is to do, and then the last words, and then how much there is to look at.
        let trouble = Words { trouble: Some("Failing: ci / clippy"), last: Some("Added the board."), files: 3, ..words };
        assert_eq!(said_line(Column::ReviewReady, &trouble), "Failing: ci / clippy");
        assert_eq!(said_line(Column::ReviewReady, &Words { trouble: None, ..trouble }), "Added the board.");
        assert_eq!(said_line(Column::ReviewReady, &Words { last: None, trouble: None, ..trouble }), "3 files to look over");
        assert_eq!(said_line(Column::ReviewReady, &Words { files: 1, ..words }), "1 file to look over");
        assert_eq!(said_line(Column::ReviewReady, &words), "Ready to look over");
        assert_eq!(said_line(Column::IdleDone, &words), "", "a card that is done and has said nothing has no sentence of its own");
        assert_eq!(said_line(Column::IdleDone, &Words { last: Some("Added the board."), ..words }), "Added the board.", "what it did say is still said");
        // What a button found out says over all of it, while it is new.
        let noted = Words { note: Some("This branch has no pull request"), ..asking };
        assert_eq!(said_line(Column::NeedsInput, &noted), "This branch has no pull request");
    }

    #[test]
    fn a_card_of_a_run_that_failed_keeps_its_failed_words_in_review_and_in_done_as_it_had_them_in_the_first_tray() {
        let words = Words { note: None, asked: None, doing: None, last: None, look: None, files: 0, files_cut: false, trouble: None };
        // The person has looked: the card lies in Review (or Done), and what it said stays what it said and does not fall back on the
        // agent's last words alone, which read as if it had gone well.
        let failed = Words {
            asked: Some("Failed: cargo test: 2 failed"),
            last: Some("cargo test: 2 failed"),
            look: Some(rail::Look::Error),
            files: 3,
            ..words
        };
        for column in [Column::NeedsInput, Column::ReviewReady, Column::IdleDone] {
            assert_eq!(said_line(column, &failed), "Failed: cargo test: 2 failed", "{}", column.label());
        }
        // What failed comes before what is wrong with the pull request: a failure is the one thing that is not to be hidden.
        let and_a_pull_request = Words { trouble: Some("Failing: ci / clippy"), ..failed };
        assert_eq!(said_line(Column::ReviewReady, &and_a_pull_request), "Failed: cargo test: 2 failed");
        // An agent that said nothing of it still says that it failed, wherever its card lies, and not that files wait to be looked over.
        let mute = Words { asked: None, last: None, ..failed };
        for column in [Column::NeedsInput, Column::ReviewReady, Column::IdleDone] {
            assert_eq!(said_line(column, &mute), "Failed", "{}", column.label());
        }
        // A run that went well is as it was.
        let well = Words { look: None, asked: None, ..failed };
        assert_eq!(said_line(Column::ReviewReady, &well), "cargo test: 2 failed");
    }

    #[test]
    fn what_a_row_and_a_lane_tell_of_a_task_is_the_agents_own_words_and_never_the_filler_of_a_card() {
        let words = Words { note: None, asked: None, doing: None, last: None, look: None, files: 3, files_cut: false, trouble: None };
        // The filler of every column: nothing is told, so the row and the lane say nothing (and the card says its filler).
        for column in [Column::NeedsInput, Column::Working, Column::ReviewReady, Column::IdleDone] {
            assert_eq!(told_line(column, &words), None, "{}", column.label());
            assert_eq!(told_line(column, &Words { look: Some(rail::Look::Error), ..words }), None, "{}: `Failed` alone is no task", column.label());
        }
        assert_eq!(said_line(Column::ReviewReady, &words), "3 files to look over");
        // What the agent asks, does and said last is told, in the order the card says them.
        let asking = Words { asked: Some("Needs you: Drop the legacy table?"), last: Some("Done."), ..words };
        assert_eq!(told_line(Column::NeedsInput, &asking).as_deref(), Some("Needs you: Drop the legacy table?"));
        assert_eq!(told_line(Column::NeedsInput, &Words { asked: None, ..asking }).as_deref(), Some("Done."));
        let doing = Words { doing: Some("Refactoring the parser"), last: Some("Starting."), ..words };
        assert_eq!(told_line(Column::Working, &doing).as_deref(), Some("Refactoring the parser"));
        assert_eq!(told_line(Column::IdleDone, &Words { last: Some("Updated the docs"), ..words }).as_deref(), Some("Updated the docs"));
        // What a button found out for a few seconds is not what the agent is at.
        let noted = Words { note: Some("This branch has no pull request"), ..asking };
        assert_eq!(told_line(Column::NeedsInput, &noted).as_deref(), Some("Needs you: Drop the legacy table?"));
        // The same plain words as the card: one line, cut where a card cuts.
        let long = "word ".repeat(80);
        let told = told_line(Column::Working, &Words { doing: Some(&long), ..words }).unwrap();
        assert!(told.chars().count() <= SAID_CHARS && !told.contains('\n'), "{told}");
    }

    #[test]
    fn what_is_said_is_one_line_of_plain_words_and_not_longer_than_a_card_shows() {
        let long = "word ".repeat(80);
        let words = Words { note: None, asked: Some(&long), doing: None, last: None, look: None, files: 0, files_cut: false, trouble: None };
        let said = said_line(Column::NeedsInput, &words);
        assert!(said.chars().count() <= SAID_CHARS, "{}", said.chars().count());
        assert!(said.ends_with('\u{2026}'), "{said}");
        // Lines, tabs and what a terminal would act on are not carried into a card.
        let messy = Words { asked: Some("Run this?\n\n\tgit push\u{1b}[31m --force\r"), ..words };
        let said = said_line(Column::NeedsInput, &messy);
        assert!(!said.contains(['\n', '\t', '\r', '\u{1b}']), "{said:?}");
        assert!(said.starts_with("Run this? git push"), "{said:?}");
        // Only blanks said: as good as nothing, and the next thing there is to say is said.
        let blank = Words { asked: Some("   "), last: Some(""), ..words };
        assert_eq!(said_line(Column::NeedsInput, &blank), "Needs you");
        assert_eq!(said_line(Column::ReviewReady, &Words { asked: None, trouble: Some(" \n "), last: Some("Done."), ..words }), "Done.");
    }

    #[test]
    fn a_glance_puts_the_facts_a_card_shows_together() {
        let pr = pr(PrState::Open, vec![check("ci / clippy", CheckState::Failed)]);
        let cached = Cached {
            counted: Some(Counted { files: 2, lines: diff::Count { added: 12, removed: 3, binary: false } }),
            task: true,
            pr: Some(PrView::of(&pr)),
        };
        let on = branch("par/r10_kanban_worktree_ci_with_a_very_long_name", 2);
        let input = Inputs {
            repo: true,
            branch: Some(&on),
            cached: &cached,
            asked: None,
            doing: None,
            last: Some("Added the board."),
            look: None,
            note: None,
            can_stop: false,
            stop: None,
        };
        let glance = Glance::of(Column::ReviewReady, &input);
        assert_eq!(glance.delta, Delta::Lines(diff::Count { added: 12, removed: 3, binary: false }));
        assert_eq!(glance.pill.as_ref().map(PrPill::text).as_deref(), Some("#12 Failing"));
        assert_eq!(glance.said, "Failing: ci / clippy");
        assert!(!glance.noted);
        assert_eq!((glance.offer.quiet, glance.offer.main), (Some(Act::Diff), Some(Act::FixCi)));
        assert!(glance.branch.as_deref().is_some_and(|name| name.chars().count() <= BRANCH_CHARS && name.contains('\u{2026}')), "{:?}", glance.branch);
        assert_eq!(glance.describe(Column::ReviewReady), "Review | par/r10_kanban\u{2026}ery_long_name | +12 -3 | #12 Failing | Review, Fix CI");
        // Before anything is read, a card says what the facts of the tab say, and has no pill.
        let none = Cached::default();
        let input = Inputs {
            repo: true,
            branch: Some(&on),
            cached: &none,
            asked: None,
            doing: None,
            last: None,
            look: None,
            note: Some("Nothing yet"),
            can_stop: false,
            stop: None,
        };
        let glance = Glance::of(Column::IdleDone, &input);
        assert_eq!((glance.delta, glance.pill.is_none(), glance.noted), (Delta::Files(2), true, true));
        // A tab in no task has nothing to archive: its done card offers Open and no more. A task's offers the Archive.
        assert_eq!((glance.offer.quiet, glance.offer.main), (Some(Act::Resume), None));
        let in_task = Cached { task: true, ..Cached::default() };
        let input = Inputs {
            repo: true,
            branch: Some(&on),
            cached: &in_task,
            asked: None,
            doing: None,
            last: None,
            look: None,
            note: None,
            can_stop: false,
            stop: None,
        };
        assert_eq!(Glance::of(Column::IdleDone, &input).offer.main, Some(Act::Archive));
        let input = Inputs {
            repo: true,
            branch: None,
            cached: &none,
            asked: None,
            doing: None,
            last: None,
            look: None,
            note: None,
            can_stop: false,
            stop: None,
        };
        // MENDED to the new fact (build157, item 8): the lane of an agent that works is Working, here and in the two pins below.
        assert_eq!(Glance::of(Column::Working, &input).describe(Column::Working), "Working | - | - | no PR | Open");
        // An agent at work that Stop can reach says so in its buttons, and a Stop that was pressed is what the card says in the place of the
        // rest, plain while it is waited for and in the colour of a warning when the agent did not stop.
        let at_work = Inputs { can_stop: true, ..input };
        assert_eq!(Glance::of(Column::Working, &at_work).describe(Column::Working), "Working | - | - | no PR | Open, Stop");
        let waiting = Inputs { stop: Some(stop::Line { words: stop::STOPPING, amber: false }), ..at_work };
        let glance = Glance::of(Column::Working, &waiting);
        assert_eq!((glance.said.as_str(), glance.noted), ("Stopping\u{2026}", false));
        let did_not = Inputs { stop: Some(stop::Line { words: stop::NOT_STOPPED, amber: true }), ..waiting };
        let glance = Glance::of(Column::Working, &did_not);
        assert_eq!((glance.said.as_str(), glance.noted), ("It did not stop. Open it.", true));
        assert_eq!(glance.describe(Column::Working), "Working | - | - | no PR | Open, Stop", "the buttons are live again");
    }

    #[test]
    fn the_board_never_says_clean_for_a_folder_with_no_git_and_offers_it_no_review_and_no_ship() {
        let plain = Standing::default();
        let folder = Standing { no_repo: true, ..plain };
        let offered = |column, standing| {
            let offer = offer(column, standing);
            (offer.quiet, offer.main)
        };
        // Review opens changes that cannot be shown and Ship commits what cannot be committed: a card that is ready to look over in a folder
        // with no repository keeps Open and has no more.
        assert_eq!(offered(Column::ReviewReady, plain), (Some(Act::Diff), Some(Act::Ship)));
        assert_eq!(offered(Column::ReviewReady, folder), (Some(Act::Resume), None));
        // What is about the tab and not about git stays: Answer, Open, Archive Task.
        assert_eq!(offered(Column::NeedsInput, Standing { asking: true, ..folder }), (Some(Act::Resume), Some(Act::Answer)));
        assert_eq!(offered(Column::NeedsInput, folder), (Some(Act::Resume), None));
        assert_eq!(offered(Column::Working, folder), (Some(Act::Resume), None));
        assert_eq!(offered(Column::IdleDone, Standing { task: true, ..folder }), (Some(Act::Resume), Some(Act::Archive)));

        // The card of the same tab and the same cache, in a repository and in a folder with no git: the count that the cache holds (the
        // folder had a repository once) and the pull request of the branch it had are not believed where there is none.
        let pr = pr(PrState::Open, vec![check("ci / clippy", CheckState::Failed)]);
        let cached = Cached { counted: Some(Counted::default()), task: false, pr: Some(PrView::of(&pr)) };
        let input = |repo| Inputs {
            repo,
            branch: None,
            cached: &cached,
            asked: None,
            doing: None,
            last: None,
            look: None,
            note: None,
            can_stop: false,
            stop: None,
        };
        let git = Glance::of(Column::ReviewReady, &input(true));
        assert_eq!(git.describe(Column::ReviewReady), "Review | - | clean | #12 Failing | Review, Fix CI");
        let none = Glance::of(Column::ReviewReady, &input(false));
        assert_eq!((none.delta, none.pill.is_none()), (Delta::Unknown, true));
        assert_eq!(none.describe(Column::ReviewReady), "Review | - | - | - | Open");
        assert_eq!((none.offer.quiet, none.offer.main), (Some(Act::Resume), None));
        // What a tab of a done agent offers there does not depend on the count either: nothing was counted, nothing is clean.
        let nothing = Cached::default();
        let unread = Inputs {
            repo: false,
            branch: None,
            cached: &nothing,
            asked: None,
            doing: None,
            last: None,
            look: None,
            note: None,
            can_stop: false,
            stop: None,
        };
        assert_eq!(Glance::of(Column::IdleDone, &unread).delta, Delta::Unknown);
    }

    #[test]
    fn a_folder_with_no_git_is_not_counted_and_so_is_unknown_and_a_repository_with_nothing_changed_is_clean() {
        let dir = std::env::temp_dir().join(format!("cursio-board-count-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (notes, app) = (dir.join("Notes"), dir.join("app"));
        std::fs::create_dir_all(&notes).expect("a folder");
        std::fs::create_dir_all(&app).expect("a folder");
        let init = std::process::Command::new("git").args(["init", "-q"]).current_dir(&app).output().expect("git runs");
        assert!(init.status.success(), "{}", String::from_utf8_lossy(&init.stderr));
        // `disk::status` says no changes for a folder with no git (the answer for a repository that has none), and counting that is how a
        // card came to say clean: no repository is no count.
        assert_eq!(count_changes(&notes), None);
        assert_eq!(delta_of(None, count_changes(&notes).as_ref()), Delta::Unknown);
        assert_eq!(count_changes(&app).map(|counted| counted.files), Some(0));
        assert_eq!(delta_of(None, count_changes(&app).as_ref()), Delta::Clean);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---- what is read ---------------------------------------------------------------------------

    fn root(name: &str) -> PathBuf {
        PathBuf::from("/work").join(name)
    }

    fn want(names: &[(&str, Option<&str>)]) -> Vec<(PathBuf, Option<String>)> {
        names.iter().map(|(name, branch)| (root(name), branch.map(str::to_string))).collect()
    }

    const FREE: Slots = Slots { count: true, ask: true };

    #[test]
    fn a_folder_is_read_once_and_then_when_it_is_due() {
        let mut cache = HashMap::new();
        let (t0, folders) = (Instant::now(), want(&[("a", Some("feature"))]));
        let first = plan(&mut cache, &folders, t0, FREE);
        assert_eq!((first.count, first.ask), (vec![root("a")], vec![(root("a"), "feature".to_string())]));
        // While the job is out nothing more is asked for the folder.
        assert_eq!(plan(&mut cache, &folders, t0 + Duration::from_secs(1), FREE), Plan::default());
        // It came back: counted again after a few seconds, and GitHub not for a good while (nothing is running there).
        store_counted(&mut cache, root("a"), Some(Counted::default()), false, t0);
        store_asked(&mut cache, root("a"), "feature".to_string(), Ok(None), t0);
        assert_eq!(plan(&mut cache, &folders, t0 + COUNT_FOR - Duration::from_millis(1), FREE), Plan::default());
        let later = plan(&mut cache, &folders, t0 + COUNT_FOR, FREE);
        assert_eq!((later.count, later.ask), (vec![root("a")], vec![]));
        store_counted(&mut cache, root("a"), None, false, t0 + COUNT_FOR);
        let much_later = plan(&mut cache, &folders, t0 + gitops::watcher::QUIET, FREE);
        assert_eq!(much_later.ask, [(root("a"), "feature".to_string())]);
    }

    #[test]
    fn no_pull_request_is_asked_for_a_branch_that_cannot_have_one_nor_for_a_job_that_is_out() {
        let mut cache = HashMap::new();
        let now = Instant::now();
        // The default branch, a commit and a folder that is not in git have none to ask for: they are counted only.
        let folders = want(&[("a", None), ("b", None)]);
        let due = plan(&mut cache, &folders, now, FREE);
        assert_eq!((due.count.len(), due.ask.len()), (2, 0));
        // A kind of job that is out does not start another.
        let mut cache = HashMap::new();
        let folders = want(&[("a", Some("one")), ("b", Some("two"))]);
        let due = plan(&mut cache, &folders, now, Slots { count: false, ask: true });
        assert_eq!((due.count.len(), due.ask.len()), (0, 2));
        let due = plan(&mut HashMap::new(), &folders, now, Slots { count: true, ask: false });
        assert_eq!((due.count.len(), due.ask.len()), (2, 0));
    }

    #[test]
    fn a_pass_reads_a_few_folders_and_the_rest_wait_their_turn() {
        let mut cache = HashMap::new();
        let names: Vec<String> = (0..10).map(|n| format!("f{n}")).collect();
        let folders: Vec<(PathBuf, Option<String>)> = names.iter().map(|name| (root(name), Some(format!("b-{name}")))).collect();
        let now = Instant::now();
        let first = plan(&mut cache, &folders, now, FREE);
        assert_eq!((first.count.len(), first.ask.len()), (COUNT_AT_ONCE, ASK_AT_ONCE));
        // The folders that were taken are marked; the next pass takes the next ones, so none is left for ever.
        let second = plan(&mut cache, &folders, now, FREE);
        assert!(second.count.iter().all(|folder| !first.count.contains(folder)) && second.count.len() == COUNT_AT_ONCE);
        assert!(second.ask.iter().all(|(folder, _)| !first.ask.iter().any(|(taken, _)| taken == folder)));
        let third = plan(&mut cache, &folders, now, FREE);
        assert_eq!(third.count.len(), 10 - 2 * COUNT_AT_ONCE);
    }

    #[test]
    fn what_was_said_of_another_branch_is_not_said_of_this_one_and_it_is_asked_at_once() {
        let mut cache = HashMap::new();
        let now = Instant::now();
        store_counted(&mut cache, root("a"), None, false, now);
        let found = Ok(Some(pr(PrState::Open, vec![check("ci", CheckState::Failed)])));
        store_asked(&mut cache, root("a"), "feature".to_string(), found, now);
        let there = cached(&cache, &root("a"), Some("feature"));
        assert_eq!(there.pr.as_ref().map(|view| view.pill.word), Some("Failing"));
        assert!(cached(&cache, &root("a"), Some("other")).pr.is_none(), "the pull request is of the branch it was asked for");
        assert!(cached(&cache, &root("a"), None).pr.is_none());
        assert_eq!(cached(&cache, &root("elsewhere"), Some("feature")), Cached::default());
        // The folder is on another branch now: the old answer is dropped and the new branch is asked for without the wait.
        let due = plan(&mut cache, &want(&[("a", Some("other"))]), now + Duration::from_secs(1), FREE);
        assert_eq!(due.ask, [(root("a"), "other".to_string())]);
        assert!(cached(&cache, &root("a"), Some("feature")).pr.is_none());
    }

    #[test]
    fn a_pull_request_that_could_not_be_asked_for_keeps_what_was_known_and_is_not_asked_again_soon() {
        let mut cache = HashMap::new();
        let now = Instant::now();
        let found = Ok(Some(pr(PrState::Open, vec![check("ci", CheckState::Passed)])));
        store_asked(&mut cache, root("a"), "feature".to_string(), found, now);
        store_asked(&mut cache, root("a"), "feature".to_string(), Err(gitops::Error::GhNotSignedIn), now);
        assert_eq!(cached(&cache, &root("a"), Some("feature")).pr.map(|view| view.pill.word), Some("Passing"));
        // Not signed in is a failure that waiting does not mend: GitHub is left alone for as long as the watcher says.
        let folders = want(&[("a", Some("feature"))]);
        let soon = plan(&mut cache, &folders, now + gitops::watcher::QUIET * 4, FREE);
        assert!(soon.ask.is_empty(), "{soon:?}");
        let ages = plan(&mut cache, &folders, now + gitops::watcher::LONGEST, FREE);
        assert_eq!(ages.ask.len(), 1);
        // With nothing known before, the failure leaves no pill.
        store_asked(&mut cache, root("b"), "other".to_string(), Err(gitops::Error::GhMissing), now);
        assert!(cached(&cache, &root("b"), Some("other")).pr.is_none());
    }

    #[test]
    fn jobs_that_were_put_away_before_they_came_back_leave_their_folders_due_again() {
        let mut cache = HashMap::new();
        let (now, folders) = (Instant::now(), want(&[("a", Some("feature"))]));
        assert!(!plan(&mut cache, &folders, now, FREE).count.is_empty());
        assert_eq!(plan(&mut cache, &folders, now, FREE), Plan::default());
        release(&mut cache);
        let again = plan(&mut cache, &folders, now, FREE);
        assert_eq!((again.count.len(), again.ask.len()), (1, 1));
    }

    #[test]
    fn what_was_read_of_another_computers_folders_is_kept_apart_from_this_macs_and_from_the_other_computers() {
        let now = Instant::now();
        // One path on three computers is three folders: what is known of one says nothing of the others.
        reads(None, |cache| store_counted(cache, root("a"), None, true, now));
        let failing = Ok(Some(pr(PrState::Open, vec![check("ci", CheckState::Failed)])));
        reads(Some("devbox"), |cache| store_asked(cache, root("a"), "feature".to_string(), failing, now));
        let here = reads(None, |cache| cached(cache, &root("a"), Some("feature")));
        let there = reads(Some("devbox"), |cache| cached(cache, &root("a"), Some("feature")));
        assert!(here.task && here.pr.is_none(), "the folder of this Mac is not told what a pull request over there is");
        assert!(!there.task && there.pr.map(|view| view.pill.word) == Some("Failing"));
        assert_eq!(reads(Some("elsewhere"), |cache| cached(cache, &root("a"), Some("feature"))), Cached::default());
    }

    #[test]
    fn closing_the_board_puts_away_the_jobs_that_were_out_for_the_folders_of_every_computer() {
        let (now, folders) = (Instant::now(), want(&[("a", Some("feature"))]));
        for machine in [None, Some("devbox")] {
            assert!(!reads(machine, |cache| plan(cache, &folders, now, FREE)).ask.is_empty());
            assert_eq!(reads(machine, |cache| plan(cache, &folders, now, FREE)), Plan::default(), "the job is out");
        }
        drop(Board::default());
        for machine in [None, Some("devbox")] {
            assert_eq!(reads(machine, |cache| plan(cache, &folders, now, FREE)).ask.len(), 1, "asked again at the next opening");
        }
    }

    #[test]
    fn what_is_kept_of_folders_is_bounded_and_keeps_those_that_are_on_the_board() {
        let mut cache = HashMap::new();
        let now = Instant::now();
        for n in 0..KEPT_MOST + 20 {
            store_counted(&mut cache, root(&format!("old{n}")), None, false, now);
        }
        let folders = want(&[("old3", None)]);
        plan(&mut cache, &folders, now, FREE);
        assert_eq!(cache.len(), 1);
        assert!(cache.contains_key(&root("old3")));
    }

    #[test]
    fn the_last_note_of_a_card_is_said_for_a_few_seconds_and_only_on_its_own_card() {
        let mut board = Board::default();
        let t0 = Instant::now();
        assert_eq!(board.note(7, t0), None);
        board.say(7, "This branch has no pull request".to_string(), t0);
        board.say(8, "No check of #3 has failed".to_string(), t0);
        assert_eq!(board.note(7, t0 + Duration::from_secs(1)), Some("This branch has no pull request"));
        assert_eq!(board.note(8, t0), Some("No check of #3 has failed"));
        assert_eq!(board.note(9, t0), None);
        assert_eq!(board.note(7, t0 + NOTE_FOR), None, "it goes after a while");
        // A newer one takes the place of an older one of the same card.
        board.say(7, "Again".to_string(), t0 + Duration::from_secs(2));
        assert_eq!(board.note(7, t0 + Duration::from_secs(3)), Some("Again"));
        assert_eq!(board.notes.iter().filter(|note| note.tab == 7).count(), 1);
        assert_eq!(board.reading(7), None);
    }

    #[test]
    fn needs_input_offers_answer_only_when_the_card_really_asks_and_open_for_failed_or_finished_unseen() {
        let cached = Cached::default();
        let glance_for = |look| {
            let input = Inputs {
                repo: true,
                branch: None,
                cached: &cached,
                asked: None,
                doing: None,
                last: None,
                look,
                note: None,
                can_stop: false,
                stop: None,
            };
            Glance::of(Column::NeedsInput, &input)
        };
        assert_eq!(
            glance_for(Some(rail::Look::Waiting)).offer,
            Offer { quiet: Some(Act::Resume), main: Some(Act::Answer) },
            "a card that asks in Needs you offers Open and Answer"
        );
        assert_eq!(
            glance_for(Some(rail::Look::Error)).offer,
            Offer { quiet: Some(Act::Resume), main: None },
            "a failed card in Needs you offers only Open"
        );
        assert_eq!(
            glance_for(Some(rail::Look::Done)).offer,
            Offer { quiet: Some(Act::Resume), main: None },
            "a finished-unseen card in Needs you offers only Open"
        );
        assert_eq!(
            glance_for(None).offer,
            Offer { quiet: Some(Act::Resume), main: None },
            "an unseen card with no waiting look in Needs you offers only Open"
        );
    }
}
