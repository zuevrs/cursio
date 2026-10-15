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
use crate::{diff, facts, worktree};
use std::cell::RefCell;

// ---- how tall a card is ------------------------------------------------------------------------

/// The rows of a card under its title row: the branch and what changed, what is said, the buttons. Fixed, so that the cards of a
/// column are all as high as one another and the rows that are out of view can be left undrawn (`visible_rows`).
const FACTS_ROW: f32 = 22.0;
const SAID_ROW: f32 = 32.0;
const BUTTON_ROW: f32 = 36.0;
/// The room under the last row of a card.
const CARD_BOTTOM: f32 = 4.0;
/// How many letters of what is said are kept: the card shows two lines of it, cut by an ellipsis where they end.
const SAID_CHARS: usize = 110;
/// How many letters of a branch are kept before it is cut in the middle (the card cuts it again to the room it has).
const BRANCH_CHARS: usize = 28;

/// Whether the cards of a column have buttons: what is at work is not waited for, and a click on it takes the tab.
fn has_buttons(column: Column) -> bool {
    column != Column::Working
}

/// How high a card of `column` is.
pub(super) fn card_height(column: Column) -> f32 {
    TITLE_HEIGHT + FACTS_ROW + SAID_ROW + CARD_BOTTOM + if has_buttons(column) { BUTTON_ROW } else { 0.0 }
}

// ---- the buttons -------------------------------------------------------------------------------

/// What a button of a card does. New ones go on the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Act {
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
}

impl Act {
    pub(super) fn label(self) -> &'static str {
        match self {
            Act::Answer => "Answer",
            Act::Diff => "Diff",
            Act::Ship => "Ship / PR",
            Act::FixCi => "Fix CI",
            Act::Archive => "Archive",
            Act::Resume => "Resume",
            Act::FixReview => "Fix review",
        }
    }

    /// What the button says while what it needs is being read: only the two that read a pull request take a moment.
    fn reading(self) -> &'static str {
        match self {
            Act::FixCi | Act::FixReview => "Reading\u{2026}",
            other => other.label(),
        }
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
        }
    }

    /// The line a tooltip says under the label.
    fn hint(self) -> &'static str {
        match self {
            Act::Answer => "Go to the question the agent waits on",
            Act::Diff => "Open the changes of this tab",
            Act::Ship => "Commit what is left, make the pull request, or open the one that is made",
            Act::FixCi => "Put the checks that failed, and the end of their logs, on the agent's line",
            Act::Archive => "Take the task away: its worktree, and its branch when it was merged",
            Act::Resume => "Go to this tab",
            Act::FixReview => "Put what reviewers wrote on the agent's line",
        }
    }

    /// The one button of a card that is the thing to do: one at most on a card.
    #[cfg(test)]
    fn is_main(self) -> bool {
        matches!(self, Act::Answer | Act::Ship | Act::Resume)
    }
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
}

/// The buttons of a card, in the order they stand. Not more than three, which is what the width of a card has room for: a failed
/// check comes before a review that asks for changes, and neither is offered to what asks for the person or is at work.
pub(super) fn actions(column: Column, standing: Standing) -> Vec<Act> {
    let fix = if standing.ci_failed {
        Some(Act::FixCi)
    } else if standing.sent_back {
        Some(Act::FixReview)
    } else {
        None
    };
    match column {
        Column::NeedsInput => vec![Act::Answer],
        Column::Working => Vec::new(),
        Column::ReviewReady => [Some(Act::Diff), Some(Act::Ship), fix].into_iter().flatten().collect(),
        // Archive takes a task away: there is nothing of the kind to take away from a tab that is in none.
        Column::IdleDone => [standing.task.then_some(Act::Archive), Some(Act::Resume), fix].into_iter().flatten().collect(),
    }
}

/// What "Ship / PR" comes to for a card, from what is known of it.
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
}

impl PrView {
    pub(super) fn of(pr: &gitops::Pr) -> PrView {
        let open = pr.state == PrState::Open;
        let (word, tone) = match (pr.state, pr.checks.summary) {
            (PrState::Merged, _) => ("Merged", Tone::Quiet),
            (PrState::Closed, _) => ("Closed", Tone::Quiet),
            (PrState::Open, Summary::Failing(_)) => ("Failing", Tone::Bad),
            (PrState::Open, Summary::Pending(_)) => ("Pending", Tone::Wait),
            (PrState::Open, Summary::Passing) => ("Passing", Tone::Good),
            (PrState::Open, _) if pr.draft => ("Draft", Tone::Quiet),
            (PrState::Open, _) => ("Open", Tone::Quiet),
        };
        PrView {
            pill: PrPill { number: pr.number, word, tone },
            ci_failed: open && matches!(pr.checks.summary, Summary::Failing(_)),
            sent_back: open && pr.review == Some(Review::ChangesRequested),
            trouble: trouble_of(pr),
            url: pr.url.clone(),
            open,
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
            [] => format!("{count} {} failing", if count == 1 { "check" } else { "checks" }),
            [only] => format!("Failing: {only}"),
            [first, rest @ ..] => format!("Failing: {first} and {} more", rest.len()),
        });
    }
    (pr.review == Some(Review::ChangesRequested)).then(|| format!("Changes requested on #{}", pr.number))
}

// ---- what changed ------------------------------------------------------------------------------

/// How many files differ from the last commit, and how many lines were put in and taken out of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Counted {
    pub(super) files: usize,
    pub(super) lines: diff::Count,
}

/// The lines of all the files together. A binary file has no lines to count.
fn total_of(counts: &HashMap<String, diff::Count>) -> diff::Count {
    counts.values().filter(|count| !count.binary).fold(diff::Count::default(), |sum, count| diff::Count {
        added: sum.added + count.added,
        removed: sum.removed + count.removed,
        binary: false,
    })
}

/// What a folder has changed, counted: git is asked (so this is not for the window's thread). None when it cannot be said.
fn count_changes(root: &Path) -> Option<Counted> {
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
}

/// The changes of a tab: the count when it has been made, else the number of files the facts of the tab give, which are read
/// more often and have no lines.
pub(super) fn delta_of(known: Option<usize>, counted: Option<&Counted>) -> Delta {
    match (counted, known) {
        (Some(counted), _) if counted.files == 0 => Delta::Clean,
        (Some(counted), _) if counted.lines.added + counted.lines.removed > 0 => Delta::Lines(counted.lines),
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
    /// What the agent that waits asks, or what failed.
    pub(super) asked: Option<&'a str>,
    /// What the agent at work did last.
    pub(super) doing: Option<&'a str>,
    /// The first sentence of what an agent of the tab said last.
    pub(super) last: Option<&'a str>,
    pub(super) look: Option<rail::Look>,
    /// How many files are left to look over.
    pub(super) files: usize,
    /// What is wrong with the pull request.
    pub(super) trouble: Option<&'a str>,
}

/// What a card says under its facts, in one run of words that the card cuts to two lines. A question comes first on a card that
/// asks; a pull request that is in trouble comes first on a card that is done, since that is what there is to do about it.
pub(super) fn said_line(column: Column, words: &Words) -> String {
    // Plain words on one line, and not more than a card shows; a text that has none in it says nothing.
    let plain = |text: Option<&str>| text.map(|text| widgets::tip_words(text, SAID_CHARS)).filter(|text| !text.is_empty());
    if let Some(note) = plain(words.note) {
        return note;
    }
    let (asked, doing, last, trouble) = (plain(words.asked), plain(words.doing), plain(words.last), plain(words.trouble));
    match column {
        Column::NeedsInput => asked.or(last).unwrap_or_else(|| {
            if words.look == Some(rail::Look::Error) { "Stopped with an error" } else { "Waiting for you" }.to_string()
        }),
        Column::Working => doing.or(last).unwrap_or_else(|| "Working".to_string()),
        Column::ReviewReady | Column::IdleDone => trouble.or(last).unwrap_or_else(|| match (column, words.files) {
            (Column::IdleDone, _) => "Nothing waits for you".to_string(),
            (_, 0) => "Ready to look over".to_string(),
            (_, 1) => "1 file to look over".to_string(),
            (_, files) => format!("{files} files to look over"),
        }),
    }
}

/// What the facts and the words of a card are, worked out: the element code only lays this out.
pub(super) struct Glance {
    pub(super) branch: Option<String>,
    pub(super) delta: Delta,
    pub(super) pill: Option<PrPill>,
    pub(super) said: String,
    /// What is said is a note of a button and not the usual words.
    pub(super) noted: bool,
    pub(super) acts: Vec<Act>,
}

/// What a card is made from, as the window knows it.
pub(super) struct Inputs<'a> {
    pub(super) branch: Option<&'a facts::Branch>,
    pub(super) cached: &'a Cached,
    pub(super) asked: Option<&'a str>,
    pub(super) doing: Option<&'a str>,
    pub(super) last: Option<&'a str>,
    pub(super) look: Option<rail::Look>,
    pub(super) note: Option<&'a str>,
}

impl Glance {
    pub(super) fn of(column: Column, input: &Inputs) -> Glance {
        let known = input.branch.map(|branch| branch.dirty as usize);
        let counted = input.cached.counted.as_ref();
        let pr = input.cached.pr.as_ref();
        let standing = Standing {
            ci_failed: pr.is_some_and(|pr| pr.ci_failed),
            sent_back: pr.is_some_and(|pr| pr.sent_back),
            task: input.cached.task,
        };
        let words = Words {
            note: input.note,
            asked: input.asked,
            doing: input.doing,
            last: input.last,
            look: input.look,
            files: counted.map(|counted| counted.files).or(known).unwrap_or(0),
            trouble: pr.and_then(|pr| pr.trouble.as_deref()),
        };
        Glance {
            branch: input.branch.map(|branch| facts::cut_middle(&branch.name, BRANCH_CHARS)),
            delta: delta_of(known, counted),
            pill: pr.map(|pr| pr.pill.clone()),
            said: said_line(column, &words),
            noted: input.note.is_some(),
            acts: actions(column, standing),
        }
    }

    /// The card in one line, for a script: its column, branch, changes, pull request and buttons.
    pub(super) fn describe(&self, column: Column) -> String {
        let delta = match self.delta {
            Delta::Unknown => "-".to_string(),
            Delta::Clean => "clean".to_string(),
            Delta::Files(files) => format!("{files} files"),
            Delta::Lines(lines) => format!("+{} -{}", lines.added, lines.removed),
        };
        let buttons: Vec<&str> = self.acts.iter().map(|act| act.label()).collect();
        format!(
            "{} | {} | {} | {} | {}",
            column.label(),
            self.branch.as_deref().unwrap_or("-"),
            delta,
            self.pill.as_ref().map_or_else(|| "no PR".to_string(), PrPill::text),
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
    let view = match found {
        Ok(pr) => pr.map(|pr| PrView::of(&pr)),
        Err(_) => reading.pr.as_ref().filter(|asked| asked.branch == branch).and_then(|asked| asked.view.clone()),
    };
    reading.pr = Some(Asked { branch, view });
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
fn reads<R>(machine: Option<&str>, with: impl FnOnce(&mut HashMap<PathBuf, Reading>) -> R) -> R {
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

    /// The button of tab `tab` that is reading, if one is.
    fn reading(&self, tab: u64) -> Option<Act> {
        self.sending.as_ref().filter(|sending| sending.tab == tab).map(|sending| sending.act)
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
    fn card_root(&self, ix: usize) -> Option<&Path> {
        let tab = self.tabs.get(ix)?;
        self.tab_project(tab).map(|found| found.root.as_path())
    }

    /// The agent of a pane, as the rail lists it.
    fn card_agent<'a>(&self, pane: PaneId, agents: &'a [rail::Agent]) -> Option<&'a rail::Agent> {
        agents.iter().find(|agent| agent.key == (self.machine.clone(), pane))
    }

    /// What the agent of a pane says with its look: what it asks, or what failed. The queue of asks has the last word on whether it
    /// asks, as it has for the badges of the tab.
    fn card_asked(&self, pane: PaneId, agents: &[rail::Agent]) -> Option<String> {
        let agent = self.card_agent(pane, agents)?;
        let standing = self.queue_view.get(&pane);
        let queued = rail::look_by_queue(agent.look, standing);
        let asked = match standing {
            Some(crate::waiting::Standing::Asks(title)) => Some(title.as_str()),
            _ => None,
        };
        let told = if queued == rail::Look::Waiting && agent.look != rail::Look::Waiting { asked } else { agent.message.as_deref() };
        told.map(str::trim).filter(|text| !text.is_empty()).map(str::to_string)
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
        let asked = stand.pane.filter(|_| matches!(stand.look, Some(rail::Look::Waiting | rail::Look::Error))).and_then(|pane| self.card_asked(pane, agents));
        let doing = stand
            .pane
            .filter(|_| stand.look == Some(rail::Look::Working))
            .and_then(|pane| self.card_agent(pane, agents))
            .and_then(|agent| agent.activity.as_deref().or(agent.message.as_deref()));
        let last = found.last.as_ref().map(|last| last.text.as_str());
        let note = self.tabs.get(ix).and_then(|tab| overview.board.note(tab.id, Instant::now()));
        Glance::of(
            column,
            &Inputs { branch: found.branch.as_ref(), cached: &cached, asked: asked.as_deref(), doing, last, look: stand.look, note },
        )
    }

    /// Starts the reading that the Board is due for, away from the window: the changes of each tab's folder and, for a branch that
    /// can have one, its pull request. Looked at before each frame while the Board is open, and starts nothing most times. A window
    /// that is of another computer has no folder here to count, so it asks only for the pull requests, of the Cursio there.
    pub(super) fn board_keep(&mut self, cx: &mut Context<Self>) {
        let Some(overview) = self.overview.as_ref().filter(|overview| overview.mode == ViewMode::Board && overview.closing.is_none()) else {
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
        let due = reads(machine.as_deref(), |cache| plan(cache, &want, now, free));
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
    fn board_say(&mut self, tab: u64, words: String, cx: &mut Context<Self>) {
        if let Some(overview) = self.overview.as_mut() {
            overview.board.say(tab, words, Instant::now());
        }
        cx.notify();
    }

    /// The tab of a card comes to the front and the Board goes: how every button that works on a tab begins.
    fn board_go(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.end_overview(cx);
        self.select_tab_at(ix, window, cx);
    }

    /// The pane to go to for the question of a card: the one that asks, else the one that failed, else the one in front.
    fn board_asking_pane(&self, ix: usize, agents: &[rail::Agent]) -> Option<PaneId> {
        let tab = self.tabs.get(ix)?;
        let badges = self.badges(&tab.root.leaves(), agents);
        [rail::Look::Waiting, rail::Look::Error]
            .into_iter()
            .find_map(|look| badges.iter().find(|badge| badge.look == look).map(|badge| badge.pane))
            .or(Some(tab.focused))
    }

    /// A button of the card of the tab at `ix` was pressed.
    fn board_do(&mut self, act: Act, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix >= self.tabs.len() {
            return;
        }
        match act {
            Act::Resume => self.pick_card(ix, window, cx),
            Act::Answer => {
                let agents = self.agents(cx);
                match self.board_asking_pane(ix, &agents) {
                    Some(pane) => {
                        self.end_overview(cx);
                        self.reveal(pane, window, cx);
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
            self.board_say(id, "This tab is not in a project folder".to_string(), cx);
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
                    cx.emit(WorkspaceEvent::Tell(format!("No agent is here: what pull request #{number} says is copied")));
                } else {
                    self.send_to_agent(Send::Ask(text), window, cx);
                }
            }
            Ok(gitops::Told::Nothing(why)) => self.board_say(tab, why, cx),
            Err(error) => self.board_say(tab, format!("The pull request could not be read: {error}"), cx),
        }
    }

    /// "+ New Task" of the Board: the form of a new task, from the tab in front. The Board goes when the form is there, and stays
    /// when it is not (a tab on another computer says why).
    pub(super) fn board_new_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_new_task(window, cx);
        if self.task.is_some() {
            self.end_overview(cx);
        }
    }

    // ---- the cards --------------------------------------------------------------------------

    /// A button of a card.
    fn board_button(&self, ix: usize, act: Act, reading: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        // Urgent / active column actions (Answer, Ship / PR) take primary emphasis; Idle / Done's Resume stays sleek secondary
        // so a column of idle tabs is not a wall of bright primary buttons.
        let kind = if matches!(act, Act::Answer | Act::Ship) {
            widgets::Kind::Primary
        } else {
            widgets::Kind::Secondary
        };
        let mut button = widgets::button((act.slug(), ix), if reading { act.reading() } else { act.label() }, kind, theme)
            .flex_1()
            .min_w_0()
            .h(px(26.0))
            .px(px(6.0))
            .text_size(px(11.5))
            .when(reading, |button| button.opacity(0.5))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.board_do(act, ix, window, cx);
            }));
        button.interactivity().tooltip(widgets::tip(act.label(), Some(act.hint()), None, theme));
        probe::named(button, move || format!("{}-{ix}", act.slug())).into_any_element()
    }

    /// The row under the title: the branch, what changed in it, and where its pull request stands.
    fn board_facts(&self, glance: &Glance) -> Div {
        let theme = self.theme;
        let changes = match glance.delta {
            Delta::Unknown => None,
            Delta::Clean => Some(div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child("clean")),
            Delta::Files(files) => Some(
                div()
                    .flex_none()
                    .text_size(px(11.0))
                    .text_color(theme.text_dim)
                    .child(SharedString::from(format!("{files} {}", if files == 1 { "file" } else { "files" }))),
            ),
            Delta::Lines(lines) => card::counts_text(Some(&lines), theme),
        };
        div()
            .h(px(FACTS_ROW))
            .flex_none()
            .px(px(9.0))
            .flex()
            .items_center()
            .gap(px(8.0))
            .overflow_hidden()
            .whitespace_nowrap()
            .when_some(glance.branch.clone(), |this, name| {
                this.child(
                    div()
                        .min_w_0()
                        .flex_shrink(1.0)
                        .flex()
                        .items_center()
                        .gap(px(3.0))
                        .overflow_hidden()
                        .child(glyph(assets::GIT_BRANCH, controls::ICON_SMALL, theme.text_faint))
                        .child(
                            div()
                                .min_w_0()
                                .overflow_hidden()
                                .text_ellipsis()
                                .text_size(px(11.0))
                                .text_color(theme.text_dim)
                                .child(SharedString::from(name)),
                        ),
                )
            })
            .children(changes)
            .child(div().flex_1())
            .when_some(glance.pill.clone(), |this, pill| {
                let colour = match pill.tone {
                    Tone::Good => theme.ok,
                    Tone::Bad => theme.danger,
                    Tone::Wait => theme.warn,
                    Tone::Quiet => theme.text_dim,
                };
                this.child(
                    div()
                        .flex_none()
                        .px(px(6.0))
                        .py(px(1.0))
                        .rounded_full()
                        .bg(colour.opacity(0.16))
                        .text_size(px(10.5))
                        .font_weight(gpui_kit::FontWeight::MEDIUM)
                        .text_color(colour)
                        .child(SharedString::from(pill.text())),
                )
            })
    }

    /// The card of the tab at `ix` on the Board, in `column`: the mark, the title and how it stands as on every card; under them
    /// the branch, what changed and the pull request; what the agent asks or last said; and the buttons that fit where it is.
    pub(super) fn board_card(
        &self,
        ix: usize,
        card_w: f32,
        column: Column,
        overview: &Overview,
        agents: &[rail::Agent],
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let picked = overview.cursor == ix;
        let tab = &self.tabs[ix];
        let label = self.tab_label(ix, cx);
        let stand = self.card_stand(ix, agents);
        let glance = self.board_glance(ix, column, &stand, agents, overview, cx);
        let asks = stand.asks;
        let reading = overview.board.reading(tab.id);
        let group = SharedString::from(format!("overview-{ix}"));
        let said_colour = if glance.noted {
            theme.warn
        } else if column == Column::NeedsInput {
            theme.text
        } else {
            theme.text_dim
        };
        let buttons = (!glance.acts.is_empty()).then(|| {
            div()
                .h(px(BUTTON_ROW))
                .flex_none()
                .px(px(8.0))
                .flex()
                .items_center()
                .gap(px(4.0))
                .children(glance.acts.iter().map(|&act| self.board_button(ix, act, reading == Some(act), cx)))
        });
        let card = div()
            .id(("overview-card", ix))
            .group(group.clone())
            .relative()
            .w(px(card_w))
            .h(px(card_height(column)))
            .flex_none()
            .flex()
            .flex_col()
            .rounded(px(CARD_CORNER))
            .overflow_hidden()
            .bg(mix(theme.overlay, theme.text, if picked { 0.04 } else { 0.02 }))
            .shadow(soft_shadow(gpui_kit::black().opacity(0.28), 14.0))
            .cursor_pointer()
            .hover(|style| style.bg(mix(theme.overlay, theme.text, 0.06)))
            // What is on a card is not "anywhere else".
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.pick_card(ix, window, cx)))
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.close_card(ix, event.click_count > 1, window, cx);
                }),
            )
            .child(self.card_title(ix, picked, group, label, stand, cx))
            .child(self.board_facts(&glance))
            .child(
                div()
                    .h(px(SAID_ROW))
                    .flex_none()
                    .px(px(9.0))
                    .text_size(px(11.0))
                    .line_height(px(15.0))
                    .text_color(said_colour)
                    .line_clamp(2)
                    .text_ellipsis()
                    .child(SharedString::from(glance.said.clone())),
            )
            .children(buttons)
            .child(self.card_outline(picked, asks && !picked));
        let card = probe::named(card, move || format!("overview-card-{ix}"));
        probe::named(card, move || format!("overview-tab-{ix}")).into_any_element()
    }

    /// The "+ New Task" button of the Board's header.
    pub(super) fn board_new_task_button(&self, veil: f32, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        probe::named(
            div()
                .id("overview-new-task")
                .absolute()
                .top(px(4.0))
                .left(px(PANEL_PAD))
                .h(px(24.0))
                .px(px(9.0))
                .flex()
                .items_center()
                .gap(px(5.0))
                .rounded(px(7.0))
                .bg(theme.overlay)
                .border_1()
                .border_color(theme.overlay_border)
                .opacity(veil)
                .cursor_pointer()
                .hover(|style| style.bg(mix(theme.overlay, theme.text, 0.06)))
                .text_size(px(11.0))
                .font_weight(gpui_kit::FontWeight::MEDIUM)
                .text_color(theme.text)
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.board_new_task(window, cx);
                }))
                .tooltip(widgets::tip("New Task", Some("A git worktree of its own and an agent in it"), None, theme))
                .child(glyph(assets::PLUS, controls::ICON_SMALL, theme.text_dim))
                .child("New Task"),
            || "overview-new-task".to_string(),
        )
        .into_any_element()
    }
}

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
        }
    }

    fn branch(name: &str, dirty: u32) -> facts::Branch {
        facts::Branch { name: name.to_string(), dirty, ahead: 0, behind: 0, detached: false, is_default: false }
    }

    #[test]
    fn a_card_has_the_buttons_that_fit_where_its_tab_is() {
        let plain = Standing::default();
        assert_eq!(actions(Column::NeedsInput, plain), [Act::Answer]);
        assert!(actions(Column::Working, plain).is_empty(), "an agent at work is not waited for");
        assert_eq!(actions(Column::ReviewReady, plain), [Act::Diff, Act::Ship]);
        assert_eq!(actions(Column::IdleDone, plain), [Act::Resume], "a tab that is in no task has none to archive");
        let task = Standing { task: true, ..plain };
        assert_eq!(actions(Column::IdleDone, task), [Act::Archive, Act::Resume]);
        // What failed in CI is offered where there is a person to look: not to what asks for one, nor to what is at work.
        let failing = Standing { ci_failed: true, ..plain };
        assert_eq!(actions(Column::ReviewReady, failing), [Act::Diff, Act::Ship, Act::FixCi]);
        assert_eq!(actions(Column::IdleDone, Standing { task: true, ..failing }), [Act::Archive, Act::Resume, Act::FixCi]);
        assert_eq!(actions(Column::NeedsInput, failing), [Act::Answer]);
        assert!(actions(Column::Working, failing).is_empty());
        // A review that asks for changes has its own button, and a failed check comes before it.
        let sent_back = Standing { sent_back: true, ..plain };
        assert_eq!(actions(Column::ReviewReady, sent_back), [Act::Diff, Act::Ship, Act::FixReview]);
        assert_eq!(actions(Column::ReviewReady, Standing { ci_failed: true, sent_back: true, ..plain }), [Act::Diff, Act::Ship, Act::FixCi]);
        // Never more than the three that a card is wide enough for, and exactly one of them is the thing to do, or none.
        for column in Column::ALL {
            for bits in 0..8u8 {
                let standing = Standing { ci_failed: bits & 1 != 0, sent_back: bits & 2 != 0, task: bits & 4 != 0 };
                let acts = actions(column, standing);
                assert!(acts.len() <= 3, "{column:?} {standing:?}: {acts:?}");
                assert!(acts.iter().filter(|act| act.is_main()).count() <= 1, "{column:?} {standing:?}: {acts:?}");
                assert_eq!(has_buttons(column), !acts.is_empty(), "a column has buttons for all its cards or for none: {column:?} {standing:?}");
            }
        }
    }

    #[test]
    fn the_buttons_are_named_for_a_script_by_what_they_do_and_the_card_they_are_on() {
        let names: Vec<(&str, &str)> = [Act::Answer, Act::Diff, Act::Ship, Act::FixCi, Act::Archive, Act::Resume, Act::FixReview]
            .into_iter()
            .map(|act| (act.slug(), act.label()))
            .collect();
        assert_eq!(
            names,
            [
                ("board-answer", "Answer"),
                ("board-diff", "Diff"),
                ("board-ship", "Ship / PR"),
                ("board-fix-ci", "Fix CI"),
                ("board-archive", "Archive"),
                ("board-open", "Resume"),
                ("board-fix-review", "Fix review"),
            ]
        );
        assert_eq!(Act::FixCi.reading(), "Reading\u{2026}");
        assert_eq!(Act::Answer.reading(), "Answer", "only the buttons that read a pull request take a moment");
    }

    #[test]
    fn the_cards_of_a_column_are_as_high_as_one_another_and_those_that_have_no_buttons_are_lower() {
        let (working, others) = (card_height(Column::Working), [Column::NeedsInput, Column::ReviewReady, Column::IdleDone].map(card_height));
        assert!(others.iter().all(|height| *height == others[0]));
        assert_eq!(others[0] - working, BUTTON_ROW);
        // What is in a card fits in it, and leaves the room at the bottom.
        assert_eq!(card_height(Column::ReviewReady), TITLE_HEIGHT + FACTS_ROW + SAID_ROW + BUTTON_ROW + CARD_BOTTOM);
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
        let words = Words { note: None, asked: None, doing: None, last: None, look: None, files: 0, trouble: None };
        // A question is what a card that asks says; without one, the agent's last words; without those, that it waits.
        let asking = Words { asked: Some("Allow Bash(git push)?"), last: Some("Done."), look: Some(rail::Look::Waiting), ..words };
        assert_eq!(said_line(Column::NeedsInput, &asking), "Allow Bash(git push)?");
        let no_question = Words { asked: None, ..asking };
        assert_eq!(said_line(Column::NeedsInput, &no_question), "Done.");
        let nothing = Words { last: None, ..no_question };
        assert_eq!(said_line(Column::NeedsInput, &nothing), "Waiting for you");
        let failed = Words { look: Some(rail::Look::Error), ..nothing };
        assert_eq!(said_line(Column::NeedsInput, &failed), "Stopped with an error");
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
        assert_eq!(said_line(Column::IdleDone, &words), "Nothing waits for you");
        // What a button found out says over all of it, while it is new.
        let noted = Words { note: Some("This branch has no pull request"), ..asking };
        assert_eq!(said_line(Column::NeedsInput, &noted), "This branch has no pull request");
    }

    #[test]
    fn what_is_said_is_one_line_of_plain_words_and_not_longer_than_a_card_shows() {
        let long = "word ".repeat(80);
        let words = Words { note: None, asked: Some(&long), doing: None, last: None, look: None, files: 0, trouble: None };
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
        assert_eq!(said_line(Column::NeedsInput, &blank), "Waiting for you");
        assert_eq!(said_line(Column::ReviewReady, &Words { trouble: Some(" \n "), last: Some("Done."), ..words }), "Done.");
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
        let input = Inputs { branch: Some(&on), cached: &cached, asked: None, doing: None, last: Some("Added the board."), look: None, note: None };
        let glance = Glance::of(Column::ReviewReady, &input);
        assert_eq!(glance.delta, Delta::Lines(diff::Count { added: 12, removed: 3, binary: false }));
        assert_eq!(glance.pill.as_ref().map(PrPill::text).as_deref(), Some("#12 Failing"));
        assert_eq!(glance.said, "Failing: ci / clippy");
        assert!(!glance.noted);
        assert_eq!(glance.acts, [Act::Diff, Act::Ship, Act::FixCi]);
        assert!(glance.branch.as_deref().is_some_and(|name| name.chars().count() <= BRANCH_CHARS && name.contains('\u{2026}')), "{:?}", glance.branch);
        assert_eq!(glance.describe(Column::ReviewReady), "Review Ready | par/r10_kanban\u{2026}ery_long_name | +12 -3 | #12 Failing | Diff, Ship / PR, Fix CI");
        // Before anything is read, a card says what the facts of the tab say, and has no pill.
        let none = Cached::default();
        let input = Inputs { branch: Some(&on), cached: &none, asked: None, doing: None, last: None, look: None, note: Some("Nothing yet") };
        let glance = Glance::of(Column::IdleDone, &input);
        assert_eq!((glance.delta, glance.pill.is_none(), glance.noted), (Delta::Files(2), true, true));
        assert_eq!(glance.acts, [Act::Resume]);
        let input = Inputs { branch: None, cached: &none, asked: None, doing: None, last: None, look: None, note: None };
        assert_eq!(Glance::of(Column::Working, &input).describe(Column::Working), "Working | - | - | no PR | no buttons");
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
}
