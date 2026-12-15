//! What the question of an archive looks like: one panel that floats (the frame of a card of the calm way, `design::card`: its corner, its
//! tone and its one ring, no stroke of its own; the padding of a sheet) with a head (its title), the lines of words, and one foot at the
//! right end of its row. The New task card that stood here is gone: where the work runs is a chip of a new Thread's field (`isolation`).

use super::*;
// The anatomy of a card (its numbers, its frame, its head and its foot). `card` is already a module of `workspace`, the two panels.
use crate::design::card as anatomy;
use gpui_kit::Div;

mod cleanup;
mod merge;
#[cfg(test)]
mod programs_tests;
#[cfg(test)]
mod adopted_tests;
#[cfg(test)]
mod ignored_words_tests;

pub(in crate::workspace) use cleanup::CleanSheet;

/// The panel that the question is in: the frame of a sheet (`design::card::sheet_frame`: the corner of a card, the fill of what
/// floats with the far shadow of a sheet, and the one ring that is its edge) with the padding of a sheet all round and `MD` between its parts. It does not
/// clip: what opens under a button in the sheet is in the flow of the body that scrolls, and is reached by scrolling and not cut by an edge.
pub(super) fn panel(theme: &Theme) -> Div {
    anatomy::sheet_frame(theme).gap(px(controls::MD)).p(px(anatomy::SHEET_PAD))
}

/// What the question of an archive says of what is lost: one sentence, and how it is told. Taking a task away loses what is not
/// committed and leaves the commits on the branch; the words say what is true of this task and nothing more.
pub(super) fn archive_words(state: &worktree::State, agent_working: bool) -> (String, Line) {
    archive_words_with(state, agent_working, true)
}

/// `archive_words`, where `nothing_lost` is whether the sentence may promise that nothing is: it may not where the files that git ignores are a loss that a person may feel
/// (`Ignored::matters`), and the line under it says that a `.env` goes; it then says only what is true of git's own, that the branch keeps its commits.
pub(super) fn archive_words_with(state: &worktree::State, agent_working: bool, nothing_lost: bool) -> (String, Line) {
    // What is lost and what is only here are clauses that each tell their own count, so a language gives each its own form; the sentences join them.
    let lost = |changed: usize| tr_n!(changed, "{n} uncommitted file will be lost", "{n} uncommitted files will be lost");
    let branch = state.branch.as_deref().unwrap_or(tr!("its branch"));
    // The commits are never lost: the branch keeps them after the Worktree goes, and the sentence says so wherever it speaks of them, with files that are lost or without.
    let kept = |alone: usize| tr_n!(alone, "{n} commit exists only here; {branch} keeps it.", "{n} commits exist only here; {branch} keeps them.", branch = branch);
    let (mut words, how) = match (state.changed, state.alone) {
        // Git could not say what is not committed: nothing is promised, whatever else is true (`State::unread`).
        _ if state.unread => (unread_words(state), Line::Warning),
        // A branch that was there before the task is kept whatever it holds: the sentence does not promise that it goes (`State::adopted`).
        (0, 0) if state.merged && state.adopted => {
            (tr_f!("All of it is in {base}. {branch} is kept: it was there before the task.", base = state.base.as_str(), branch = branch), Line::Good)
        }
        (0, 0) if state.merged => (tr_f!("All of it is in {}: the branch goes too.", state.base), Line::Good),
        (0, 0) => (commits_kept(branch, nothing_lost), Line::Plain),
        (changed, 0) => (tr_f!("{lost}.", lost = lost(changed)), Line::Bad),
        (0, alone) => (kept(alone), Line::Warning),
        // Both: the files are what is lost, and the commits are only here until the branch is looked at, so the one sentence does not read as if they went with the files.
        (changed, alone) => (format!("{} {}", tr_f!("{lost}.", lost = lost(changed)), kept(alone)), Line::Bad),
    };
    if agent_working {
        words.push(' ');
        words.push_str(tr!("An agent is working in it and will be stopped."));
    }
    (words, how)
}

/// The sentence that says the commits are kept, with the promise that nothing is lost in front of it where it may be made (`archive_words_with`).
fn commits_kept(branch: &str, nothing_lost: bool) -> String {
    if nothing_lost { tr_f!("Nothing is lost: {branch} keeps its commits.", branch = branch) } else { tr_f!("{branch} keeps its commits.", branch = branch) }
}

/// What the question says when git could not give the status of the folder (`State::unread`): the files are not promised safe, whatever else is true, and the
/// commits that git did say are said after it as they are when all was read.
fn unread_words(state: &worktree::State) -> String {
    let head = tr!("Its changes could not be checked, so uncommitted files in it may be lost.");
    if state.alone == 0 {
        return head.to_string();
    }
    let commits = archive_words(&worktree::State { unread: false, changed: 0, ..state.clone() }, false).0;
    format!("{head} {commits}")
}

/// What the question says when the Board has read that GitHub merged the task's pull request. A squash merge puts the branch's work into the
/// base as a commit that the branch does not have, so git alone says that the branch is not merged, and, once GitHub has deleted the branch
/// there and git has forgotten it, that its commits are only here: words that read as a loss for a task whose work is in. The branch is
/// kept with its commits either way, which is what the line says. Files that are not committed are still what they were (a loss), and a
/// branch that git itself finds merged says its own words, and so does a status that git could not give (nothing is calm while the files are not known).
/// `nothing_lost` is `archive_words_with`'s.
#[cfg(test)]
pub(super) fn archive_words_for(state: &worktree::State, agent_working: bool, merged_pr: Option<u64>) -> (String, Line) {
    archive_words_for_with(state, agent_working, merged_pr, true)
}

/// What the question says when the Board has read that GitHub merged the task's pull request (`archive_words_for`, which has the promise as it always was), with the
/// promise that nothing is lost left out where `nothing_lost` is false.
pub(super) fn archive_words_for_with(state: &worktree::State, agent_working: bool, merged_pr: Option<u64>, nothing_lost: bool) -> (String, Line) {
    let Some(number) = merged_pr.filter(|_| state.changed == 0 && !state.merged && !state.unread) else { return archive_words_with(state, agent_working, nothing_lost) };
    let branch = state.branch.as_deref().unwrap_or(tr!("its branch"));
    let kept = match state.alone {
        0 => commits_kept(branch, nothing_lost),
        alone => tr_n!(alone, "{n} commit of {branch} is only here, and it keeps it.", "{n} commits of {branch} are only here, and it keeps them.", branch = branch),
    };
    let mut words = tr_f!("Merged into {} as #{number}. {kept}", state.base, number = number, kept = kept);
    if agent_working {
        words.push(' ');
        words.push_str(tr!("An agent is working in it and will be stopped."));
    }
    (words, Line::Good)
}

/// How many of the programs that go with a task the question names; the rest it counts.
const PROGRAMS_NAMED: usize = 3;

/// What the question says of the programs that the Threads of a task left running, which end with the task's panes: how many, and the first `PROGRAMS_NAMED` by
/// name in the order they are given (oldest first); a longer list is counted for the rest. None where no program runs, and the question then says no more than it did.
pub(super) fn programs_words(programs: &[String]) -> Option<String> {
    if programs.is_empty() {
        return None;
    }
    let head = tr_n!(programs.len(), "It also stops {n} program:", "It also stops {n} programs:");
    let names = programs.iter().take(PROGRAMS_NAMED).map(String::as_str).collect::<Vec<_>>().join(", ");
    Some(match programs.len().saturating_sub(PROGRAMS_NAMED) {
        0 => format!("{head} {names}."),
        rest => format!("{head} {names} {}", tr_f!("and {rest} more.", rest = rest)),
    })
}

/// The lines of the question of an archive: what is lost (`archive_words_for`), and under it, when programs run, the line that names them (`programs_words`).
#[cfg(test)]
pub(super) fn archive_lines(state: &worktree::State, agent_working: bool, merged_pr: Option<u64>, programs: &[String]) -> Vec<(String, Line)> {
    archive_lines_with(state, agent_working, merged_pr, programs, true)
}

/// `archive_lines`, with the promise that nothing is lost left out where `nothing_lost` is false (`archive_words_with`).
pub(super) fn archive_lines_with(state: &worktree::State, agent_working: bool, merged_pr: Option<u64>, programs: &[String], nothing_lost: bool) -> Vec<(String, Line)> {
    let mut lines = vec![archive_words_for_with(state, agent_working, merged_pr, nothing_lost)];
    lines.extend(programs_words(programs).map(|words| (words, Line::Plain)));
    lines
}

/// Whether taking the task away would lose work, as the question puts it: what is not committed, and commits that no remote has, unless
/// GitHub merged the pull request (then those are the branch that was deleted over there, and the branch here keeps them). A status that git could not give
/// is a risk too: what is in the folder is not known. Commits that only a branch has are no risk where the branch was the person's before the task: it stays
/// (`State::adopted`).
pub(super) fn archive_risky(state: &worktree::State, merged_pr: Option<u64>) -> bool {
    state.unread || state.changed > 0 || (state.alone > 0 && merged_pr.is_none() && !state.adopted)
}

/// How the task is taken away. `Mode::Remove` is the one that never loses work, and it refuses commits that no remote has; for a merged pull
/// request they are not a loss, and the removal that passes them is `Mode::Merged`, which is only given when nothing is uncommitted and the status
/// was read (the caller looks again at the moment of the removal) and which asks git without `--force`: the look at the question is older than the
/// command that the person gave to run before the removal, so git is the one that says no to what came after it. `Mode::Force` is the person's own
/// word, the button that says anyway. The branch is kept either way unless git finds it merged.
pub(super) fn archive_mode(force: bool, state: &worktree::State, merged_pr: Option<u64>) -> Mode {
    if force {
        Mode::Force
    } else if state.alone > 0 && state.changed == 0 && !state.unread && merged_pr.is_some() {
        Mode::Merged
    } else {
        Mode::Remove
    }
}

/// The words on the way on of the question (S3-9 of the third audit, the owner's call): taking a task away removes its Worktree, which the
/// word Archive alone does not say (for a session it only folds the row away). The line above the button tells the rest, whether the branch
/// goes too (all of it is in the base) or is kept with its commits, so the button names what the question is about and no more. When
/// something would be lost the way on is the other button and says so with "anyway", and while the removal runs it says what is being done.
/// The question opens only from a tab that is in a Worktree and git looks in that folder, so there is always a Worktree to remove: no state
/// of the card says a plain "Archive".
pub(super) fn archive_button(risky: bool, working: bool) -> &'static str {
    match (working, risky) {
        (true, _) => tr!("Removing Worktree\u{2026}"),
        (false, false) => tr!("Archive and remove Worktree"),
        (false, true) => tr!("Archive and remove Worktree anyway"),
    }
}

impl Workspace {
    /// The colour of a line of words: what it says is plain, good, a warning, or bad.
    fn task_ink(&self, how: Line) -> gpui_kit::Hsla {
        let theme = self.theme;
        match how {
            Line::Plain => theme.text_dim,
            Line::Good => theme.ok,
            Line::Warning => theme.warn,
            Line::Bad => theme.danger,
        }
    }

    /// A line of words, in the colour of what it says.
    pub(super) fn task_line(&self, words: String, how: Line) -> gpui_kit::AnyElement {
        div().text_size(px(12.5)).text_color(self.task_ink(how)).child(SharedString::from(words)).into_any_element()
    }

    /// What the question says of the task: one sentence of what is lost, and whether something would be.
    pub(super) fn archive_task_lines(&self, ask: &ArchiveTask, cx: &gpui_kit::App) -> (Vec<(String, Line)>, bool) {
        let (mut lines, risky) = self.archive_state_lines(ask, cx);
        // An agent in a window of its own is no one that "will be stopped": the question says what is in the way, first.
        if self.task_agent_in_own_window(&ask.here.root, cx) {
            lines.insert(0, (tr!("An agent is working in it in a window of its own. Stop it there first.").to_string(), Line::Bad));
        }
        (lines, risky)
    }

    /// What the question says of how the task stands, by what git said.
    fn archive_state_lines(&self, ask: &ArchiveTask, cx: &gpui_kit::App) -> (Vec<(String, Line)>, bool) {
        let working = self.task_agent_working(&ask.here.root, cx);
        match &ask.standing {
            None => (vec![(tr!("Looking at what is in it\u{2026}").to_string(), Line::Plain)], false),
            Some(Err(problem)) => (vec![(sentence(problem), Line::Bad)], false),
            Some(Ok((state, _))) => {
                let ignored = self.ignored_line(&ask.here.root);
                // A line that warns of what git ignores is not said under "Nothing is lost".
                let nothing_lost = !ignored.as_ref().is_some_and(|(_, how)| matches!(how, Line::Warning));
                let mut lines = archive_lines_with(state, working, ask.merged_pr, &self.task_programs(&ask.here.root, cx), nothing_lost);
                // What git ignores goes with the folder and is no part of what `state` counts: it is said here, last, and changes neither the button nor the colour of the others.
                lines.extend(ignored);
                (lines, archive_risky(state, ask.merged_pr))
            }
        }
    }

    /// The question before a task is taken away: its name, one line, and two buttons.
    pub(super) fn archive_task_body(&self, ask: &ArchiveTask, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (lines, risky) = self.archive_task_lines(ask, cx);
        let ready = matches!(ask.standing, Some(Ok(_)))
            && !ask.working
            && !self.build.busy()
            && !self.build.looking(&ask.here.root)
            && !self.task_agent_in_own_window(&ask.here.root, cx);
        let build_rows = self.archive_build_rows(ask, cx);
        let cancel = probe::named(
            widgets::button("task-archive-cancel", tr!("Cancel"), widgets::Kind::Secondary, theme)
                .when(ask.working, |button| button.opacity(0.5))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.close_task(window, cx))),
            || "task-archive-cancel".to_string(),
        );
        let go = if risky {
            probe::named(
                widgets::button("task-archive-force", archive_button(true, ask.working), widgets::Kind::Secondary, theme)
                    .text_color(theme.danger)
                    .when(!ready, |button| button.opacity(0.5))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.archive_task_now(true, window, cx))),
                || "task-archive-force".to_string(),
            )
        } else {
            probe::named(
                widgets::button("task-archive-confirm", archive_button(false, ask.working), widgets::Kind::Primary, theme)
                    .when(!ready, |button| button.opacity(0.5))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.archive_task_now(false, window, cx))),
                || "task-archive-confirm".to_string(),
            )
        };
        let status = ask.problem.as_ref().map(|problem| self.task_line(problem.clone(), Line::Bad));
        // The same card as the sheet: its name is the one head of a card, and its two actions are the one foot, the main one last.
        let title = probe::named(anatomy::head(&theme, tr_f!("Archive {}?", ask.here.name), std::iter::empty()), || "task-archive-title".to_string());
        let foot = probe::named(anatomy::foot([cancel.into_any_element(), go.into_any_element()]), || "task-archive-foot".to_string());
        probe::named(
            panel(&theme)
                .child(title)
                .children(lines.into_iter().map(|(words, how)| self.task_line(words, how)))
                .children(build_rows)
                .children(status)
                .child(foot),
            || "task-archive-card".to_string(),
        )
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(changed: usize, alone: usize, ahead: usize, merged: bool) -> worktree::State {
        worktree::State { branch: Some("cursio/fix".to_string()), base: "main".to_string(), changed, ahead, alone, merged, ..Default::default() }
    }

    #[test]
    fn archiving_says_in_one_sentence_what_is_lost() {
        let (words, how) = archive_words(&state(3, 0, 0, false), false);
        assert_eq!(words, "3 uncommitted files will be lost.");
        assert!(matches!(how, Line::Bad));
        assert_eq!(archive_words(&state(1, 0, 0, false), false).0, "1 uncommitted file will be lost.");
        let (words, how) = archive_words(&state(0, 2, 2, false), false);
        assert_eq!(words, "2 commits exist only here; cursio/fix keeps them.");
        assert!(matches!(how, Line::Warning));
        assert_eq!(archive_words(&state(0, 1, 1, false), false).0, "1 commit exists only here; cursio/fix keeps it.");
    }

    /// Files that are lost and a commit that is only on the branch, in one question: the sentence says that the branch keeps the commit, as the sentence of a commit alone does. It was
    /// "2 uncommitted files will be lost, and 1 commit exists only here.", which reads as if the commit went too (the Worktree is removed and the branch stays, with the commit).
    #[test]
    fn archiving_files_and_commits_together_says_the_branch_keeps_the_commits() {
        let (words, how) = archive_words(&state(2, 1, 1, false), false);
        assert!(matches!(how, Line::Bad), "the files are lost: the line stays the warning of a loss");
        assert!(words.contains("2 uncommitted files will be lost"), "what is lost is named: {words}");
        assert!(words.contains("cursio/fix"), "the branch that keeps the commit is named: {words}");
        let (words, _) = archive_words(&state(1, 3, 3, false), false);
        assert!(words.contains("1 uncommitted file will be lost") && words.contains("3 commits") && words.contains("cursio/fix"), "{words}");
    }

    #[test]
    fn archiving_what_is_safe_says_so_and_what_has_an_agent_working_says_that_too() {
        let (words, how) = archive_words(&state(0, 0, 0, true), false);
        assert_eq!(words, "All of it is in main: the branch goes too.");
        assert!(matches!(how, Line::Good));
        let (words, how) = archive_words(&state(0, 0, 3, false), false);
        assert_eq!(words, "Nothing is lost: cursio/fix keeps its commits.");
        assert!(matches!(how, Line::Plain));
        assert!(archive_words(&state(0, 0, 0, true), true).0.ends_with("An agent is working in it and will be stopped."));
    }

    #[test]
    fn a_status_that_was_not_read_is_never_calm_and_never_forced_by_a_merged_pull_request() {
        // What `state_of` says of a Task with one commit that no remote has, once git could not give its status.
        let read = state(0, 1, 1, false);
        let unread = worktree::State { unread: true, ..state(0, 1, 1, false) };
        // (Merged was Force: b4546, the removal is asked of git without --force.)
        assert_eq!(archive_mode(false, &read, Some(12)), Mode::Merged, "what goes on working: GitHub merged it, and the commit is on the branch");
        assert_eq!(archive_mode(false, &unread, Some(12)), Mode::Remove, "Merged takes what is not committed to be nothing, and nobody knows what that is");
        assert_eq!(archive_mode(true, &unread, Some(12)), Mode::Force, "unless the person pressed the button that says anyway");
        assert!(!archive_risky(&read, Some(12)) && archive_risky(&unread, Some(12)) && archive_risky(&unread, None));
        let nothing = worktree::State { unread: true, ..state(0, 0, 0, true) };
        assert!(archive_risky(&nothing, None) && archive_risky(&nothing, Some(12)), "not even a Task that is all in main is calm while its files are not known");
        // The words do not say that nothing is lost, with GitHub's word or without it, and the commits that git did say are said after them.
        let head = "Its changes could not be checked, so uncommitted files in it may be lost.";
        for merged_pr in [None, Some(12)] {
            let (words, how) = archive_words_for(&unread, false, merged_pr);
            assert_eq!(words, format!("{head} 1 commit exists only here; cursio/fix keeps it."));
            assert!(matches!(how, Line::Warning));
            let (words, how) = archive_words_for(&nothing, false, merged_pr);
            assert_eq!(words, head);
            assert!(matches!(how, Line::Warning));
        }
        assert!(archive_words(&nothing, true).0.ends_with("An agent is working in it and will be stopped."));
    }
}
