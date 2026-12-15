//! What the Branch view says of a branch, as data: the chip over the field in a few words, and the block that the panel shows in its Branch
//! scope (and a popover shows over the field where the panel has no room): the head, one verdict, at most six commits of the graph, one line
//! about the checks when something is not green, one quiet line that says whether the pull request is a draft (`DraftRow`, with its one button),
//! and ONE line with ONE button at the foot. It is made from what GitHub said of the pull
//! request (`Pr::holds` is the one list of what keeps it back), the graph beside the base and the probe of the merge, and it asks nothing
//! and knows no window: `branch_block` draws it, `ship::branch` keeps what it is made from.
//!
//! The words are few on purpose: the chip says the FIRST thing that holds the pull request back, the verdict says it once more in a word,
//! the checks line is only there when it has something to tell, and the foot has a button only where there is one thing to do. While the
//! checks run there is none: nothing is to be done but to wait.

use crate::chat_ui::{BranchChip, BranchTone};
use crate::gitops::{self, Graph, Hold, Lane, Pr, PrState, Probe, Summary};
use crate::workspace::pr_loop::{self, LoopView, Which};

pub(in crate::workspace) type Tone = BranchTone;

/// What the Branch view has to go on.
pub(in crate::workspace) struct Facts<'a> {
    /// What GitHub last said of the pull request of the branch (or why it could not): none before it has said anything.
    pub pr: Option<&'a Result<Option<Pr>, gitops::Error>>,
    /// The commits of the branch beside its base, and what the probe of the merge found: none before they were read.
    pub graph: Option<&'a Result<Graph, gitops::Error>>,
    pub probe: Option<&'a Result<Probe, gitops::Error>>,
    /// Whether the Board's merge sheet can be opened from here. It is the one place a merge is made, and only the folder of a Task has it.
    pub merge_door: bool,
    /// The moment the plan is made for, in seconds since 1970: the age of each commit is told against it, so the plan asks no clock.
    pub now: i64,
}

/// The one thing that can be done at the foot of the view.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Button {
    /// Opens the sheet in which a pull request is made.
    CreatePullRequest,
    /// Fills the line of the agent with the ask to settle the conflicts. Nothing is sent.
    ResolveConflicts,
    /// Opens the sheet that asks once more, and merges by squash and in no other way.
    Merge,
    /// Takes the pull request out of draft (`gh pr ready`): it is up for review. The one button that is of the quiet line `DraftRow`, not of the foot.
    MarkReady,
    /// Puts the pull request back in draft (`gh pr ready --undo`).
    BackToDraft,
}

impl Button {
    pub(in crate::workspace) fn label(self) -> &'static str {
        match self {
            Button::CreatePullRequest => tr!("Create pull request"),
            Button::ResolveConflicts => tr!("Resolve conflicts"),
            Button::Merge => tr!("Merge"),
            Button::MarkReady => tr!("Mark ready"),
            Button::BackToDraft => tr!("Back to draft"),
        }
    }

    /// What a script calls it.
    pub(in crate::workspace) fn probe(self) -> &'static str {
        match self {
            Button::CreatePullRequest => "branch-create",
            Button::ResolveConflicts => "branch-resolve",
            Button::Merge => "branch-merge",
            Button::MarkReady => "branch-ready",
            Button::BackToDraft => "branch-draft",
        }
    }
}

/// The one quiet line that says whether the pull request is a draft, with the button that turns it the other way: `Draft` and `Mark ready`, or
/// `Ready for review` and `Back to draft`. It stands while the pull request is open (GitHub changes neither a merged nor a closed one), above the
/// foot and apart from it, because the foot has the one thing to do with what the pull request holds and a pull request can be sent back to draft
/// whatever that is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct DraftRow {
    pub words: &'static str,
    pub button: Button,
    /// The change is under way, and the button says so and answers nothing. The window puts it in (`branch_plan_of`): the plan is made from what GitHub said.
    pub busy: bool,
}

/// The head: what the branch is and its state in a word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct Head {
    /// `Rename parse to read`, or the name of the branch where there is no pull request.
    pub title: String,
    /// `#15`, after the title and in a fainter ink (as the owner's picture has it): none where there is no pull request.
    pub number: Option<String>,
    /// `Open`, `Draft`, `Merged`, `Closed`, or `No pull request`.
    pub state: &'static str,
}

/// The verdict: the state of the whole in a few words, with the number of conflicts when that is what it says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct Verdict {
    pub words: String,
    pub tone: Tone,
    /// How many places clash, when the probe said so: what the hover on the count tells the two sides of.
    pub conflicts: Option<usize>,
}

/// What stands before `Into main` in the verdict row: a round mark that says, without a word, how the whole stands. The words beside it
/// say the same and stay (`Verdict::words`); a verdict has exactly one of these five (`mark`), and its colour is the token of the verdict's
/// tone, the one the dot there had (`branch_dot`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Mark {
    /// A disc with a check: nothing holds it back, or it is merged, or it would merge cleanly.
    Ready,
    /// A disc with `!`, in the amber: it clashes with its base.
    Conflicts,
    /// A disc with `!`, in the red: checks fail.
    Failing,
    /// A ring in the amber: the checks run, or something else is waited for.
    Waiting,
    /// A ring in the faint ink: the pull request is closed, or nothing was looked at yet.
    Quiet,
}

/// The one mark of a verdict, by what it says. The tone gives all but the amber's two: a conflict is a verdict that counted the places
/// (`Verdict::conflicts`) or says `conflicts with {base}` (`base` is the plan's), and any other amber verdict is a wait. The words are read
/// whole, so that `checking for conflicts`, which is a wait for GitHub, is not taken for a conflict.
pub(in crate::workspace) fn mark(verdict: &Verdict, base: &str) -> Mark {
    match verdict.tone {
        Tone::Done => Mark::Ready,
        Tone::Danger => Mark::Failing,
        Tone::Quiet => Mark::Quiet,
        Tone::Waiting if verdict.conflicts.is_some() || verdict.words == conflicts_with_base(base) => Mark::Conflicts,
        Tone::Waiting => Mark::Waiting,
    }
}

/// One commit of the graph.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct Line {
    pub lane: Lane,
    /// The whole hash: what a press on the row opens the page of (`commit_view`).
    pub oid: String,
    pub short: String,
    pub subject: String,
    /// It is where the branch left the base.
    pub fork: bool,
    /// How many places this commit of the base clashes in with the branch (the base's new commits are tinted when they do).
    pub clashes: Option<usize>,
    /// The names that point at it, the base's first.
    pub names: Vec<String>,
    /// How long ago it was written, in the one form the window has for a length of time (`22m`, `1h`, `elapsed::span`); none where the server
    /// did not say when. The popover's card draws it at the right of the row; the panel's rows are as they were, without it.
    pub age: Option<String>,
    /// The base's name, on the row where the branch left it: the small grey tag that the popover's card draws before the age.
    pub tag: Option<String>,
}

/// The one line at the foot and its button, if there is something to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct Foot {
    pub words: String,
    pub tone: Tone,
    pub button: Option<Button>,
}

/// The whole block.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct Plan {
    pub head: Head,
    /// What the branch would be merged into (`main`): the verdict row says `Into main` at its left.
    pub base: String,
    pub verdict: Verdict,
    pub rows: Vec<Line>,
    /// `+3 earlier`, when the log goes on beyond the rows.
    pub earlier: Option<String>,
    /// One line about the checks, only where something is not green.
    pub checks: Option<String>,
    /// Under that line, for each failing check whose notes were read: its name, the first five notes (a file, a line and the words) and `More on GitHub` where there are more (b3396). The window
    /// puts it in (`branch_plan_of`): the plan is made from what GitHub said of the pull request, and the notes come from another call.
    pub failing: Vec<super::branch_notes::Failing>,
    pub foot: Option<Foot>,
    /// The two switches of the pull request that looks after itself and the one line under them: only where the pull request is open and
    /// the window can merge (`loop_section`). The window puts it in (`branch_plan_of`): the plan is made from what GitHub said.
    pub looking: Option<LoopSection>,
    /// What the whole state comes to: the colour of the chip in the head of the panel.
    pub tone: Tone,
    /// Whether the open pull request is a draft, and the button that turns it the other way: none where there is no pull request or it is over.
    pub draft: Option<DraftRow>,
    /// Whether the base can be changed here: a branch with no pull request can be compared with another branch (the `Into main` of the verdict row opens the menu of them), and a
    /// pull request goes into the base that GitHub has for it, so there it cannot.
    pub pick: bool,
}

// ---- the pull request -----------------------------------------------------------------------

/// What one hold says in the chip, in a few words (the verdict and the sentences of `Hold::says` say more). These are the one set of words for what holds a pull request
/// back, in every list that tells it: the chip and the verdict here, the loop's waiting line, and the line under a card of the Board (`overview::merge::line_of`).
pub(in crate::workspace) fn hold_words(hold: &Hold, base: &str) -> String {
    match hold {
        Hold::Merged => tr!("merged").to_string(),
        Hold::Closed => tr!("closed").to_string(),
        Hold::Failing { count, .. } => failing_words(*count),
        Hold::Pending { running, .. } => tr_n!(*running, "{n} check running", "{n} checks running"),
        Hold::Conflicts => conflicts_with_base(base),
        Hold::ChangesRequested => tr!("changes requested").to_string(),
        Hold::ReviewRequired => tr!("needs a review").to_string(),
        Hold::Draft => tr!("draft").to_string(),
        Hold::Unsure => tr!("checking for conflicts").to_string(),
        Hold::Unclear => tr!("a check is unclear").to_string(),
    }
}

/// How many checks fail, as every list that counts them says it: `1 check failing`. The Board's line for checks that fail names them (`Failing: build`) and says this
/// only where it has no name to give.
pub(in crate::workspace) fn failing_words(count: usize) -> String {
    tr_n!(count, "{n} check failing", "{n} checks failing")
}

/// What is said of a pull request that GitHub says conflicts when the probe has not counted the places: the verdict, the foot and the chip
/// say it in these words, and the mark of the verdict reads a conflict by them (`mark`).
fn conflicts_with_base(base: &str) -> String {
    tr_f!("conflicts with {base}", base = base)
}

/// What one hold comes to as a colour: only a failure is red, a merged one is done, and what is waited for or is to be settled (checks that
/// run, a conflict, a review, GitHub that has not yet said whether it merges) is amber. What waits for nothing from him is the quiet grey, the
/// faint ink that an idle thing has: a closed pull request, a draft, and a check that is not known (his form of 2026-10-27, `pr_dot_colour`;
/// before it a draft and an unclear check were amber here and only here).
pub(in crate::workspace) fn hold_tone(hold: &Hold) -> Tone {
    match hold {
        Hold::Merged => Tone::Done,
        Hold::Closed | Hold::Draft | Hold::Unclear => Tone::Quiet,
        Hold::Failing { .. } => Tone::Danger,
        Hold::Pending { .. } | Hold::Conflicts | Hold::ChangesRequested | Hold::ReviewRequired | Hold::Unsure => Tone::Waiting,
    }
}

/// How loud a tone is where several holds stand together: a failure, then what is waited for or to be settled, then what is done, then what
/// asks nothing.
fn loudness(tone: Tone) -> u8 {
    match tone {
        Tone::Danger => 3,
        Tone::Waiting => 2,
        Tone::Done => 1,
        Tone::Quiet => 0,
    }
}

/// The hold that says what the pull request is: the loudest of them, and the first of those that are as loud (`Pr::holds` lists the checks
/// first). The words of the chip and of the verdict, and the dot, all come from it, so they cannot disagree: a conflict that stands beside a
/// check that is not known is the conflict, which a person can settle, and not the quiet check that came first in the list.
pub(in crate::workspace) fn leading(holds: &[Hold]) -> Option<&Hold> {
    holds.iter().fold(None, |lead: Option<&Hold>, hold| match lead {
        Some(lead) if loudness(hold_tone(hold)) <= loudness(hold_tone(lead)) => Some(lead),
        _ => Some(hold),
    })
}

/// The colour of the dot of a pull request: ONE rule for every place that has such a dot, which read it (`pr_dot_colour`, b206). The chip over
/// the field of a Thread, the head of the Branch view and the chip of the Changes panel (`ship::light_of` says it as a light where the branch
/// has no plan to read) were coloured by two rules that parted for a merged pull request, one with no checks or with checks that are not
/// known, a draft, one that waits for a review and one that GitHub has not yet worked out. It is the tone of the loudest hold (`leading`);
/// where nothing holds the pull request back it is `done` when its checks passed, and the quiet grey when it has none, which say nothing.
pub(in crate::workspace) fn pr_tone(pr: &Pr) -> Tone {
    match leading(&pr.holds()) {
        Some(hold) => hold_tone(hold),
        None if matches!(pr.checks.summary, Summary::Passing) => Tone::Done,
        None => Tone::Quiet,
    }
}

/// Whether nothing keeps the pull request from being merged.
pub(in crate::workspace) fn is_ready(pr: &Pr) -> bool {
    pr.state == PrState::Open && pr.holds().is_empty()
}

/// The words and the dot of the pull request: `#13 · 2 checks running`, `#12 · ready to merge`.
fn pr_chip(pr: &Pr) -> BranchChip {
    // The words say what holds it back (or that nothing does) and the dot is the one rule of `pr_tone`: a pull request with no checks that
    // nothing holds back is `ready to merge` with the quiet grey dot, for it has no checks to say it by.
    let words = match leading(&pr.holds()) {
        Some(hold) => hold_words(hold, &pr.base),
        None => tr!("ready to merge").to_string(),
    };
    BranchChip { words: format!("#{} \u{b7} {words}", pr.number), tone: Some(pr_tone(pr)) }
}

/// Whether the branch has commits of its own beside its base: what a pull request would be about.
pub(in crate::workspace) fn has_own_commits(graph: &Graph) -> bool {
    graph.branch.is_some() && graph.rows.iter().any(|row| row.lane == Lane::Branch)
}

/// What the chip over the field says, or none where there is nothing to say: nothing is known yet, GitHub could not be asked (no
/// repository, no `gh`, no login, no remote: the panel says why, in the words of `ship::explain`), or the branch has no pull request and
/// nothing of its own to make one of.
pub(in crate::workspace) fn chip(pr: Option<&Result<Option<Pr>, gitops::Error>>, graph: Option<&Result<Graph, gitops::Error>>) -> Option<BranchChip> {
    match pr? {
        Err(_) => None,
        Ok(Some(pr)) => Some(pr_chip(pr)),
        Ok(None) => {
            let graph = graph?.as_ref().ok()?;
            has_own_commits(graph).then(|| BranchChip { words: tr!("Create pull request").to_string(), tone: None })
        }
    }
}

// ---- the block ------------------------------------------------------------------------------

fn conflicts_said(count: usize, many: bool) -> String {
    match (count, many) {
        (_, true) => tr!("many conflicts").to_string(),
        (count, _) => tr_n!(count, "{conflicts} conflict", "{conflicts} conflicts", conflicts = crate::diff::thousands(count)),
    }
}

/// The conflicts of the probe: how many places clash, and whether there are more files than were read.
fn clashing(probe: Option<&Result<Probe, gitops::Error>>) -> Option<(usize, bool)> {
    match probe {
        Some(Ok(Probe::Conflicts { hunks, many, .. })) => Some((*hunks, *many)),
        _ => None,
    }
}

/// How long ago a commit was written, `now` being the moment of the plan: none where the commit has no time (0: an older server did not say).
/// A commit that is ahead of the clock says `0s`, as every span of the window does for a count below zero.
fn age_of(time: i64, now: i64) -> Option<String> {
    (time > 0).then(|| crate::elapsed::span(now.saturating_sub(time)))
}

/// The rows of the graph, each with, for a commit of the base that the probe found to clash with the branch, in how many places, and with
/// its age; the row where the branch left `base` has the base's name as its tag.
fn lines(graph: &Graph, probe: Option<&Result<Probe, gitops::Error>>, base: &str, now: i64) -> Vec<Line> {
    let clashes = |oid: &str| -> Option<usize> {
        let Some(Ok(Probe::Conflicts { files, .. })) = probe else { return None };
        let total: usize = files.iter().filter(|file| file.by.as_ref().is_some_and(|by| by.oid == oid)).map(|file| file.hunks).sum();
        (total > 0).then_some(total)
    };
    graph
        .rows
        .iter()
        .map(|row| Line {
            lane: row.lane,
            oid: row.commit.oid.clone(),
            short: row.commit.short.clone(),
            subject: row.commit.subject.clone(),
            fork: row.fork,
            clashes: if row.lane == Lane::Base { clashes(&row.commit.oid) } else { None },
            names: row.refs.clone(),
            age: age_of(row.commit.time, now),
            tag: row.fork.then(|| base.to_string()),
        })
        .collect()
}

/// A count of this view that may be a lower bound (`cut`: the list was cut short, or the log stopped at its limit). The plus is
/// `diff::at_least`'s, the one place that writes it (the Changes panel, the Board and the staged count take it from there too, b182); a
/// whole count has its thousands told apart, as every count of this view has (the conflicts, the commits at the foot, the pair `+n −n`),
/// where `at_least` writes a whole count as `to_string` does, for the lines of the Changes panel that were said so before it had a plus.
fn counted(count: usize, cut: bool) -> String {
    if cut { crate::diff::at_least(count, true) } else { crate::diff::thousands(count) }
}

fn earlier_said(graph: &Graph) -> Option<String> {
    (graph.earlier > 0).then(|| tr_f!("+{count} earlier", count = counted(graph.earlier, graph.capped)))
}

/// The line about the checks, only where something is not green: how many of how many are running, failing, or (when it is something
/// else that holds the pull request back) have passed.
fn checks_line(pr: &Pr) -> Option<String> {
    if pr.state != PrState::Open || pr.checks.items.is_empty() || is_ready(pr) {
        return None;
    }
    let total = pr.checks.items.len();
    Some(match pr.checks.summary {
        Summary::Pending(running) => tr_f!("{running} of {total} running", running = running, total = total),
        Summary::Failing(failing) => tr_f!("{failing} of {total} failing", failing = failing, total = total),
        Summary::Passing => tr_n!(total, "{n} of {n} check passed", "{n} of {n} checks passed"),
        Summary::None | Summary::Unknown => return None,
    })
}

/// The block for a branch that has a pull request.
fn with_pull_request(pr: &Pr, graph: Option<&Graph>, probe: Option<&Result<Probe, gitops::Error>>, merge_door: bool, now: i64) -> Plan {
    let holds = pr.holds();
    let first = leading(&holds);
    let state = match pr.state {
        PrState::Open if pr.draft => tr!("Draft"),
        PrState::Open => tr!("Open"),
        PrState::Closed => tr!("Closed"),
        PrState::Merged => tr!("Merged"),
    };
    let conflicts = holds.contains(&Hold::Conflicts);
    let clash = if conflicts { clashing(probe) } else { None };
    let verdict = match first {
        None => Verdict { words: tr!("ready").to_string(), tone: Tone::Done, conflicts: None },
        Some(Hold::Merged) => Verdict { words: tr!("merged").to_string(), tone: Tone::Done, conflicts: None },
        Some(Hold::Closed) => Verdict { words: tr!("closed without merging").to_string(), tone: Tone::Quiet, conflicts: None },
        Some(Hold::Pending { .. }) => Verdict { words: tr!("waiting for checks").to_string(), tone: Tone::Waiting, conflicts: None },
        Some(Hold::Conflicts) => match clash {
            Some((count, many)) => Verdict { words: conflicts_said(count, many), tone: Tone::Waiting, conflicts: Some(count) },
            None => Verdict { words: conflicts_with_base(&pr.base), tone: Tone::Waiting, conflicts: None },
        },
        Some(other) => Verdict { words: hold_words(other, &pr.base), tone: hold_tone(other), conflicts: None },
    };
    // The one thing to do: settle the conflicts of an open pull request (what the first hold says is not always that, so it is looked
    // for in all of them, since a failing check and a conflict can stand together and the conflict is what the person can settle with the
    // agent at once); merge one that nothing holds back; and where the checks run or something else is waited for, nothing.
    let foot = if pr.state != PrState::Open {
        None
    } else if conflicts {
        // The row above says how many (`3 conflicts`): the foot is the button alone.
        Some(Foot { words: String::new(), tone: Tone::Waiting, button: Some(Button::ResolveConflicts) })
    } else if holds.is_empty() {
        // The row above says `ready`: the foot is the button alone, and there is none where nothing here can merge.
        merge_door.then(|| Foot { words: String::new(), tone: Tone::Done, button: Some(Button::Merge) })
    } else {
        None
    };
    // While the checks run the button is not there, whatever else is true.
    let foot = foot.map(|mut foot| {
        if holds.iter().any(|hold| matches!(hold, Hold::Pending { .. })) {
            foot.button = None;
        }
        foot
    });
    Plan {
        head: Head { title: pr.title.clone(), number: Some(format!("#{}", pr.number)), state },
        base: pr.base.clone(),
        verdict,
        rows: graph.map(|graph| lines(graph, probe, &pr.base, now)).unwrap_or_default(),
        earlier: graph.and_then(earlier_said),
        checks: checks_line(pr),
        failing: Vec::new(),
        foot,
        looking: None,
        tone: pr_tone(pr),
        draft: draft_row(pr),
        pick: false,
    }
}

/// The line of the draft: for an open pull request, what it is now and the button that makes it the other; none for a merged or a closed one.
fn draft_row(pr: &Pr) -> Option<DraftRow> {
    if pr.state != PrState::Open {
        return None;
    }
    Some(if pr.draft {
        DraftRow { words: tr!("Draft"), button: Button::MarkReady, busy: false }
    } else {
        DraftRow { words: tr!("Ready for review"), button: Button::BackToDraft, busy: false }
    })
}

/// The block for a branch that has no pull request: its commits beside the base, what the merge would be, and the one button that makes
/// one, or settles the conflicts first where there are any.
fn without_pull_request(graph: &Graph, probe: Option<&Result<Probe, gitops::Error>>, now: i64) -> Plan {
    let ahead = graph.rows.iter().filter(|row| row.lane == Lane::Branch).count() + graph.earlier;
    let clash = clashing(probe);
    // The row says `Into main` at its left, so the words here do not name the base again.
    let verdict = match (clash, probe) {
        (Some((count, many)), _) => Verdict { words: conflicts_said(count, many), tone: Tone::Waiting, conflicts: Some(count) },
        (None, Some(Ok(Probe::Clean { .. }))) => Verdict { words: tr!("merges cleanly").to_string(), tone: Tone::Done, conflicts: None },
        _ => Verdict { words: tr!("not checked").to_string(), tone: Tone::Quiet, conflicts: None },
    };
    // The words are short: they share the line with the button, in a panel that is not wide.
    let foot = match clash {
        Some(_) => Some(Foot { words: String::new(), tone: Tone::Waiting, button: Some(Button::ResolveConflicts) }),
        None if has_own_commits(graph) => {
            let words = tr_n!(ahead, "{commits} commit", "{commits} commits", commits = crate::diff::thousands(ahead));
            Some(Foot { words, tone: Tone::Quiet, button: Some(Button::CreatePullRequest) })
        }
        None => None,
    };
    Plan {
        head: Head { title: graph.branch.clone().unwrap_or_default(), number: None, state: tr!("No pull request") },
        base: graph.base.clone(),
        verdict,
        rows: lines(graph, probe, &graph.base, now),
        earlier: earlier_said(graph),
        checks: None,
        failing: Vec::new(),
        foot,
        looking: None,
        tone: Tone::Quiet,
        draft: None,
        pick: true,
    }
}

/// The block of the Branch view, or none where there is nothing to show: nothing is known yet, or the branch has neither a pull request nor
/// anything of its own (the folder is on its base). Where GitHub could not be asked the graph and the probe still tell what they can, and
/// the foot has the words of what is the matter (`problem`, from `ship::explain`) and no button.
pub(in crate::workspace) fn plan(facts: &Facts, problem: Option<&str>) -> Option<Plan> {
    let graph = facts.graph.and_then(|graph| graph.as_ref().ok());
    match facts.pr? {
        Ok(Some(pr)) => Some(with_pull_request(pr, graph, facts.probe, facts.merge_door, facts.now)),
        Ok(None) => {
            let graph = graph?;
            has_own_commits(graph).then(|| without_pull_request(graph, facts.probe, facts.now))
        }
        Err(_) => {
            let graph = graph?;
            if !has_own_commits(graph) {
                return None;
            }
            let mut plan = without_pull_request(graph, facts.probe, facts.now);
            plan.foot = problem.map(|words| Foot { words: words.to_string(), tone: Tone::Quiet, button: None });
            Some(plan)
        }
    }
}

// ---- the pull request that looks after itself -----------------------------------------------

/// How tall one switch of the loop is: its name and the switch on a line of 20 points, and under them what it does in as many as two lines of
/// 14 (the panel's 244 points leave about 228 for those words, which is what the words of the cap need), with 2 between and 1 over and under.
pub(in crate::workspace) const LOOP_ROW: f32 = 52.0;

/// One switch of the loop: its name, the one line of words that says what it does and the cap, and whether it is on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct LoopSwitch {
    pub which: Which,
    pub label: &'static str,
    pub hint: String,
    pub on: bool,
    /// Whether it can be pressed: only while the pull request is open.
    pub enabled: bool,
}

/// How many characters of the loop's line one row holds: in the panel (counted at 244 points, where it began before `b868`: the dot, a gap and
/// 11.5 points of type leave room for about this many; at its 280 now a row holds a few more, so the line may keep a row that it does not fill
/// and never cuts one that it needs) and in the card of the popover (360 points). The words of a refusal are the long ones, and they are what the person must
/// read, so the line has as many rows as its words need, to `LOOP_LINE_ROWS`; an ellipsis comes only after the last.
pub(in crate::workspace) const LOOP_LINE_PANEL: usize = 34;
pub(in crate::workspace) const LOOP_LINE_CARD: usize = 50;
pub(in crate::workspace) const LOOP_LINE_ROWS: usize = 3;

/// How many rows of 14 points the loop's line takes (`in_card` is the popover's card).
pub(in crate::workspace) fn loop_line_rows(words: &str, in_card: bool) -> usize {
    let one = if in_card { LOOP_LINE_CARD } else { LOOP_LINE_PANEL };
    words.chars().count().div_ceil(one).clamp(1, LOOP_LINE_ROWS)
}

/// How tall the loop's line is: its rows of 14 points between 4 and 4 above and below them.
pub(in crate::workspace) fn loop_line_height(words: &str, in_card: bool) -> f32 {
    8.0 + 14.0 * loop_line_rows(words, in_card) as f32
}

/// The section under the checks line: the two switches, and, where the loop has something to say, ONE line with the dot of how it stands.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct LoopSection {
    pub fix: LoopSwitch,
    pub merge: LoopSwitch,
    pub line: Option<pr_loop::Line>,
}

/// The section for what the loop keeps of this pull request. Both switches are off until the person turns them on, for this pull request
/// only: the next one starts with both off. `open` is whether the pull request is open: where it is not, the switches stay as they were left
/// and cannot be pressed, and the section is there only for the line that says how it ended.
pub(in crate::workspace) fn loop_section(view: &LoopView, open: bool) -> LoopSection {
    LoopSection {
        fix: LoopSwitch {
            which: Which::Fix,
            label: tr!("Fix failing checks and comments"),
            hint: tr_n!(pr_loop::MOST_TRIES, "Up to {n} try", "Up to {n} tries"),
            on: view.switches.fix,
            enabled: open,
        },
        merge: LoopSwitch {
            which: Which::Merge,
            label: tr!("Merge when green"),
            hint: tr!("Squash merge").to_string(),
            on: view.switches.merge,
            enabled: open,
        },
        line: view.line.clone(),
    }
}

#[cfg(test)]
#[path = "branch_loop_tests.rs"]
mod loop_tests;

/// The room the panel's block keeps below its last part.
pub(in crate::workspace) const GAP: f32 = 8.0;

/// How tall the block's parts are, in points, without the room below them: every part has one fixed height and every line is cut with an
/// ellipsis, so this is a sum and not a measure.
fn parts(plan: &Plan, in_card: bool) -> f32 {
    const HEAD: f32 = 28.0;
    const VERDICT: f32 = 24.0;
    const ROW: f32 = 24.0;
    const LINE: f32 = 22.0;
    const DRAFT: f32 = 28.0;
    const FOOT: f32 = 36.0;
    HEAD + VERDICT
        + plan.rows.len() as f32 * ROW
        + if plan.earlier.is_some() { LINE } else { 0.0 }
        + if plan.checks.is_some() { LINE } else { 0.0 }
        + super::branch_notes::rows(&plan.failing) as f32 * LINE
        + plan.looking.as_ref().map_or(0.0, |section| {
            2.0 * LOOP_ROW + section.line.as_ref().map_or(0.0, |line| loop_line_height(&line.words, in_card))
        })
        + if plan.draft.is_some() { DRAFT } else { 0.0 }
        + if plan.foot.is_some() { FOOT } else { 0.0 }
}

/// How tall the block is drawn in the panel, for the rows of a list under it that stand at a place it must account for: its parts and the
/// gap below them.
pub(in crate::workspace) fn height(plan: &Plan) -> f32 {
    parts(plan, false) + GAP
}

/// How tall the card of the popover is: the block's parts with the room of a card (`design::card::PAD`) above and below them, which is in
/// place of the gap that the panel's block keeps at its foot.
pub(in crate::workspace) fn card_height(plan: &Plan) -> f32 {
    parts(plan, true) + 2.0 * crate::design::card::PAD
}

// ---- the line under the view ------------------------------------------------------------------

/// The one line under the view in the panel's Branch scope: how many files changed since `base`, and how many lines that came to
/// (`3 files changed since main · +186 −24`, the minus sign U+2212). `more` says that the list was cut at its end and there were more
/// files, so the number is at least what it says (`3,000+`). Where the lines are not known (`lines` is none) the pair is left out.
pub(in crate::workspace) fn changed_line(files: usize, more: bool, base: &str, lines: Option<(usize, usize)>) -> String {
    let count = counted(files, more);
    // A count that is a lower bound (`3,000+`) is said with the plural, whatever number it starts with.
    let mut line = tr_n!(if more { 0 } else { files }, "{count} file changed since {base}", "{count} files changed since {base}", count = count, base = base);
    if let Some((added, removed)) = lines {
        line.push_str(&format!(" \u{b7} +{} \u{2212}{}", crate::diff::thousands(added), crate::diff::thousands(removed)));
    }
    line
}

/// The line, from what the branch changed as a server said it (an older one says no lines, and the pair is then left out).
pub(in crate::workspace) fn changed_line_of(changes: &gitops::BranchChanges) -> String {
    changed_line(changes.files.len(), changes.more > 0, &changes.base, changes.counts.map(|count| (count.added, count.removed)))
}

// ---- the hover on the count of conflicts ----------------------------------------------------

/// How many places the hover tells with their two sides, and how much of a path and of each side: the card holds 420 characters, and
/// three places of about 130 fill it.
const TIP_PLACES: usize = 3;
const TIP_PATH: usize = 34;
const TIP_SIDE: usize = 34;

/// A text on one line and no longer than `most` characters; the end of a path is what tells it apart, the start of a line of code is.
fn tip_cut(text: &str, most: usize, keep_end: bool) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let letters: Vec<char> = flat.chars().collect();
    if letters.len() <= most {
        return flat;
    }
    if keep_end {
        format!("\u{2026}{}", letters[letters.len() - (most - 1)..].iter().collect::<String>())
    } else {
        format!("{}\u{2026}", letters[..most - 1].iter().collect::<String>())
    }
}

/// What a side wrote, for the hover: its lines on one, cut short, and `nothing` where it deleted what the other changed.
fn side_said(text: &str) -> String {
    let lines: Vec<&str> = text.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    if lines.is_empty() {
        return tr!("nothing").to_string();
    }
    format!("\"{}\"", tip_cut(&lines.join(" / "), TIP_SIDE, false))
}

/// What the hover on the count of conflicts says: the title (`3 conflicts with main`), and for the first places that clash the file, the
/// line and what each side wrote there (`src/a.rs:12 yours "let x = 1;" against main "let x = 2;"`), then how many more there are,
/// as one line a card can wrap. A file that was read without its sides is its name and how many places it has. None where the probe
/// found nothing to settle.
pub(in crate::workspace) fn conflict_tip(probe: &Probe) -> Option<(String, String)> {
    let Probe::Conflicts { base, files, hunks, .. } = probe else { return None };
    let (mut items, mut told) = (Vec::new(), 0);
    for clash in files {
        if items.len() >= TIP_PLACES {
            break;
        }
        let path = tip_cut(&clash.path, TIP_PATH, true);
        if clash.sides.is_empty() {
            items.push(tr_n!(clash.hunks, "{path} ({n} place)", "{path} ({n} places)", path = path));
            told += clash.hunks;
            continue;
        }
        for place in &clash.sides {
            if items.len() >= TIP_PLACES {
                break;
            }
            items.push(tr_f!(
                "{path}:{line} yours {yours} against {base} {theirs}",
                path = path,
                line = place.line,
                yours = side_said(&place.branch),
                base = base,
                theirs = side_said(&place.base)
            ));
            told += 1;
        }
    }
    let mut body = items.join("; ");
    if *hunks > told {
        let more = hunks - told;
        body.push_str("; ");
        body.push_str(&tr_n!(more, "and {n} more place", "and {n} more places"));
    }
    Some((probe.line(), body))
}

#[cfg(test)]
#[path = "branch_view_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "pr_tone_tests.rs"]
mod pr_tone_tests;

#[cfg(test)]
#[path = "branch_draft_tests.rs"]
mod draft_tests;

#[cfg(test)]
#[path = "branch_checks_tests.rs"]
mod checks_tests;
