//! The sheet `Clean up branches` as data (`gitops::branches` is what it asks and what it does): what it says, the rows it lists and which of
//! them are ticked, what its buttons say and whether the one that deletes works, and the second question that comes before a branch is
//! deleted that git does not see as merged. It asks nothing and draws only the box of a tick: `tasks/sheet/cleanup.rs` draws the rest and asks git, so that
//! the words, the ticks and the second question are tests of plain functions.
//!
//! The ticks are the owner's: a branch whose upstream is gone is ticked at the start (what a merged pull request leaves behind), and a branch
//! that is only merged is not (it may be a branch that was just cut from main and has not been worked on yet). A branch that git does not
//! see as merged is never deleted by one press: the sheet asks a second, plain question first (`Stage::Sure`), and `gitops::branches::delete`
//! only uses `-D` for it when that was said yes to.

use crate::gitops::branches::{Because, Candidate, Cleaned, Cleanup, LeftAlone, Restored, Why};
use std::collections::BTreeSet;

/// How many names the second question gives before it says how many more.
const NAMES_SHOWN: usize = 3;

/// The box that a branch is ticked in: the one of the list of changed files (`ship_view::tick_box`), so that the two are one thing. The
/// only part of the sheet that this file draws.
pub(in crate::workspace) fn tick_box(id: impl Into<gpui_kit::ElementId>, on: bool, theme: crate::theme::Theme) -> gpui_kit::Stateful<gpui_kit::Div> {
    super::ship_view::tick_box(id, on, false, theme)
}

/// What the sheet is at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::workspace) enum Stage {
    /// The list, with its ticks.
    Pick,
    /// The second question, for what git does not see as merged.
    Sure,
    /// Git is deleting.
    Working,
}

/// One branch of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct Row {
    pub name: String,
    pub ticked: bool,
    /// The last commit's words, and how long ago it was made: none where git did not say when.
    pub subject: String,
    pub age: Option<String>,
}

/// A kind of branch and the rows of it: the gone ones first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct Section {
    pub title: String,
    pub why: String,
    pub rows: Vec<Row>,
}

/// Everything the sheet shows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::workspace) struct View {
    pub title: String,
    /// Dim lines under the title.
    pub lines: Vec<String>,
    pub sections: Vec<Section>,
    /// `left alone: main (the default branch), ...`, where something is.
    pub left_alone: Option<String>,
    /// What the button that deletes says, and whether it works.
    pub button: String,
    pub ready: bool,
    /// The second question's button is the one that says `anyway`.
    pub anyway: bool,
    /// What the other button says: Cancel, or Back from the second question.
    pub back: &'static str,
    /// How many are ticked.
    pub ticked: usize,
}

/// The line under the list that names the branches that are never deleted from here and why, in the window's words: `left alone: main (the default branch), task (checked out in ../task)`.
/// `gitops::branches::left_alone_line` says the same in English for `cursio git branches`, whose words a script reads; the window's own line is made here so that it is said in the window's language.
fn left_alone_words(left: &[LeftAlone]) -> Option<String> {
    (!left.is_empty()).then(|| {
        let named = left
            .iter()
            .map(|one| {
                let because = match (one.why, &one.path) {
                    (Why::Default, _) => tr!("the default branch").to_string(),
                    (Why::Current, _) => tr!("this folder is on it").to_string(),
                    (Why::Worktree, Some(path)) => tr_f!("checked out in {path}", path = path),
                    (Why::Worktree, None) => tr!("checked out in a worktree").to_string(),
                };
                format!("{} ({})", one.name, because)
            })
            .collect::<Vec<_>>()
            .join(", ");
        tr_f!("left alone: {named}", named = named)
    })
}

/// The folders of the Worktrees that keep a branch from being deleted, as a person writes a folder (`~/projects/alpha-worktrees/fix`), so that the
/// line that names them stays short; `cursio git branches` says them whole, for a script.
pub(in crate::workspace) fn home_as_tilde(mut found: Cleanup, home: Option<&std::path::Path>) -> Cleanup {
    if let Some(home) = home {
        for one in &mut found.left_alone {
            if let Some(path) = one.path.as_mut() {
                *path = crate::agent_sheet::tilde_in(home, std::path::Path::new(path.as_str()));
            }
        }
    }
    found
}

/// The ticks that the sheet starts with: every branch whose upstream is gone.
pub(in crate::workspace) fn start_ticks(found: &Cleanup) -> BTreeSet<String> {
    found.candidates.iter().filter(|branch| branch.gone).map(|branch| branch.name.clone()).collect()
}

/// The ticked branches that are on the list, in the order of the list.
pub(in crate::workspace) fn ticked_names(found: &Cleanup, ticked: &BTreeSet<String>) -> Vec<String> {
    found.candidates.iter().filter(|branch| ticked.contains(&branch.name)).map(|branch| branch.name.clone()).collect()
}

/// The ticked branches that git does not see as merged: what the second question is about. A branch that is gone and not merged into the
/// default branch is what a squash merge leaves, and it is the only kind that can need `-D`.
pub(in crate::workspace) fn unmerged_ticks<'a>(found: &'a Cleanup, ticked: &BTreeSet<String>) -> Vec<&'a Candidate> {
    found.candidates.iter().filter(|branch| ticked.contains(&branch.name) && !branch.merged).collect()
}

/// The names of a list, the first few and how many more.
fn some_names(names: &[&str]) -> String {
    let shown = names.iter().take(NAMES_SHOWN).copied().collect::<Vec<_>>().join(", ");
    match names.len().saturating_sub(NAMES_SHOWN) {
        0 => shown,
        1 => tr_f!("{shown} and 1 more", shown = shown),
        more => tr_f!("{shown} and {more} more", shown = shown, more = more),
    }
}

fn row_of(branch: &Candidate, ticked: &BTreeSet<String>, now: i64) -> Row {
    Row {
        name: branch.name.clone(),
        ticked: ticked.contains(&branch.name),
        subject: branch.subject.clone(),
        age: (branch.time > 0).then(|| crate::elapsed::span(now.saturating_sub(branch.time))),
    }
}

/// What the sheet says. `found` is none while git is asked and holds why when it could not say; `now` is the moment the ages are told from.
pub(in crate::workspace) fn view(found: Option<&Result<Cleanup, String>>, ticked: &BTreeSet<String>, stage: Stage, project: &str, now: i64) -> View {
    let held = |lines: Vec<String>, left_alone: Option<String>| View {
        title: tr!("Clean up branches").to_string(),
        lines,
        sections: Vec::new(),
        left_alone,
        button: tr!("Delete").to_string(),
        ready: false,
        anyway: false,
        back: tr!("Cancel"),
        ticked: 0,
    };
    let found = match found {
        None => return held(vec![tr!("Looking at the branches\u{2026}").to_string()], None),
        Some(Err(problem)) => return held(vec![tr_f!("The branches could not be read: {problem}", problem = problem)], None),
        Some(Ok(found)) => found,
    };
    let left_alone = left_alone_words(&found.left_alone);
    let default = found.default.as_deref();
    if found.candidates.is_empty() {
        let words = match default {
            Some(default) => tr_f!("Nothing to clean up: no branch of {project} is merged into {default} or has lost its upstream.", project = project, default = default),
            None => tr_f!("Nothing to clean up: no branch of {project} has lost its upstream, and there is no main or master to be merged into.", project = project),
        };
        return held(vec![words], left_alone);
    }
    let count = ticked_names(found, ticked).len();
    let working = stage == Stage::Working;
    if stage == Stage::Sure {
        let unmerged = unmerged_ticks(found, ticked);
        let names: Vec<&str> = unmerged.iter().map(|branch| branch.name.as_str()).collect();
        let into = default.map_or_else(|| tr!("any branch").to_string(), str::to_string);
        // One branch is said as one and all of several as none of them, never "1 of the 1" or "3 of the 3". Each is a whole sentence: the noun
        // is counted in the first two, and the verb follows the number of the unmerged ones in the third.
        let first = match (names.len(), names.len() == count) {
            (1, true) => tr_f!("The branch you ticked is not in {into} as git sees it: {names}.", into = into, names = names[0]),
            (_, true) => tr_n!(
                count,
                "None of the {n} branch you ticked is in {into} as git sees it: {names}.",
                "None of the {n} branches you ticked is in {into} as git sees it: {names}.",
                into = into,
                names = some_names(&names)
            ),
            (many, false) => tr_n!(
                many,
                "{n} of the {count} branches you ticked is not in {into} as git sees it: {names}.",
                "{n} of the {count} branches you ticked are not in {into} as git sees it: {names}.",
                count = count,
                into = into,
                names = some_names(&names)
            ),
        };
        let lines = vec![
            tr_n!(
                names.len(),
                "Its upstream is gone. A pull request that was squash-merged on GitHub looks like this, and so does work that was never merged.",
                "Their upstream is gone. A pull request that was squash-merged on GitHub looks like this, and so does work that was never merged."
            ),
            if count == 1 {
                tr!("The tip is kept for 7 days: Undo brings the branch back.").to_string()
            } else {
                tr!("Each tip is kept for 7 days: Undo brings the branches back.").to_string()
            },
        ];
        let lines = [vec![first], lines].concat();
        return View {
            title: tr!("Delete branches that are not merged?").to_string(),
            lines,
            sections: Vec::new(),
            left_alone: None,
            button: tr_n!(count, "Delete {n} branch anyway", "Delete {n} branches anyway"),
            ready: count > 0,
            anyway: true,
            back: tr!("Back"),
            ticked: count,
        };
    }
    let lead = match default {
        Some(default) => tr_f!("Branches of {project} that are merged into {default}, or that lost their upstream on the remote. Nothing on the remote is touched.", project = project, default = default),
        None => tr_f!("Branches of {project} that lost their upstream on the remote. There is no main or master, so none is checked against one.", project = project),
    };
    let mut sections = Vec::new();
    let of_kind = |gone: bool| -> Vec<Row> {
        found.candidates.iter().filter(|branch| branch.gone == gone).map(|branch| row_of(branch, ticked, now)).collect()
    };
    let (gone, merged) = (of_kind(true), of_kind(false));
    if !gone.is_empty() {
        sections.push(Section { title: tr!("Upstream gone").to_string(), why: tr!("deleted on the remote, as a merged pull request leaves it").to_string(), rows: gone });
    }
    if !merged.is_empty() {
        let (title, why) = match default {
            Some(default) => (tr_f!("Merged into {default}", default = default), tr_f!("every commit of them is in {default}", default = default)),
            None => (tr!("Merged").to_string(), tr!("every commit of them is in the default branch").to_string()),
        };
        sections.push(Section { title, why, rows: merged });
    }
    View {
        title: tr!("Clean up branches").to_string(),
        lines: vec![lead],
        sections,
        left_alone,
        button: if working {
            tr!("Deleting\u{2026}").to_string()
        } else if count == 0 {
            tr!("Delete").to_string()
        } else {
            tr_n!(count, "Delete {n} branch", "Delete {n} branches")
        },
        ready: count > 0 && !working,
        anyway: false,
        back: tr!("Cancel"),
        ticked: count,
    }
}

// ---- what is said when it is done ----------------------------------------------------

/// Why branches stayed, in a line: how many, and the first one's reason.
fn stayed(kept: &[crate::gitops::branches::Kept]) -> Option<String> {
    let first = kept.first()?;
    let said = match first.because {
        Because::NotMerged => tr!("git does not see it as merged").to_string(),
        _ => first.said.clone(),
    };
    Some(if kept.len() == 1 {
        tr_f!("{name} stayed: {said}", name = first.name, said = said)
    } else {
        tr_f!("{count} stayed, {name} first: {said}", count = kept.len(), name = first.name, said = said)
    })
}

/// The line at the foot of the window for a clean-up that deleted something: what went, and what stayed and why.
pub(in crate::workspace) fn deleted_words(done: &Cleaned) -> String {
    let mut words = tr_n!(done.deleted.len(), "Deleted {n} branch", "Deleted {n} branches");
    if let Some(stayed) = stayed(&done.kept) {
        words.push_str(&format!(". {stayed}"));
    }
    words
}

/// What the sheet says when nothing was deleted: the reason of the first branch that stayed.
pub(in crate::workspace) fn nothing_deleted_words(done: &Cleaned) -> String {
    match stayed(&done.kept) {
        Some(stayed) => tr_f!("Nothing was deleted. {stayed}.", stayed = stayed),
        None => tr!("Nothing was deleted.").to_string(),
    }
}

/// The line for Undo: what came back, and what stayed as it is.
pub(in crate::workspace) fn restored_words(back: &Restored) -> String {
    let mut words = tr_n!(back.restored.len(), "Brought back {n} branch", "Brought back {n} branches");
    if !back.taken.is_empty() {
        let names = some_names(&back.taken.iter().map(String::as_str).collect::<Vec<_>>());
        words.push_str(". ");
        words.push_str(&tr_n!(back.taken.len(), "{names} stayed as it is: the name is in use again", "{names} stayed as they are: the name is in use again", names = names));
    }
    words
}

#[cfg(test)]
#[path = "branch_cleanup_tests.rs"]
mod tests;
