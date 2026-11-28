//! The sheet that comes before the pull request of a task is merged on GitHub (`build11_board_merge`, the owner's way A of
//! `design10_board_card_acts`). It is the one place a merge is made from: the card's `Merge` only opens it, Cancel, Escape and a click
//! beside it close it, and Enter is its own `Merge into main` and nothing else. It says what will happen in plain lines, and holds the
//! button back, in a line each, while anything keeps the pull request from being merged (`Pr::holds`, which `gitops::pr_merge` asks again
//! before it calls `gh`).
//!
//! Only the pull request is merged, on GitHub, as one commit (squash): never forced, never as an administrator, no other way tried after a
//! refusal, and nothing in the folder of the person moves, so that the branch, the worktree and the person's own `main` stay as they are.
//! When GitHub itself would not (a protected branch, a merge queue, `gh` not signed in) its own sentence is shown and the button stays.
//! The words are made by plain functions (`merge_view`), and a test reads them.

use super::*;
use crate::gitops::{self, CheckState, Hold};

/// What the sheet says: its title, a line each, what its button says, and whether the button works.
pub(in crate::workspace::tasks) struct MergeView {
    pub(in crate::workspace::tasks) title: String,
    pub(in crate::workspace::tasks) lines: Vec<(String, Line)>,
    pub(in crate::workspace::tasks) button: String,
    pub(in crate::workspace::tasks) ready: bool,
}

/// What was said of a pull request that something holds back, after `Not yet:`: GitHub's words are sentences that begin with a capital, and
/// after a colon they are plain words again (a name, `GitHub`, and a digit keep what they are).
fn after_colon(words: &str) -> String {
    let mut letters = words.chars();
    match letters.next() {
        Some(first) if first.is_uppercase() && !words.starts_with("GitHub") => first.to_lowercase().chain(letters).collect(),
        _ => words.to_string(),
    }
}

/// One line for what holds the pull request back: what it is, what to do about it where there is something, and how it is told.
fn held_line(hold: &Hold, number: u64, base: &str) -> (String, Line) {
    let not_yet = |rest: &str| tr_f!("Not yet: {}", after_colon(rest));
    match hold {
        // The `#` is part of the hole: a line of the table that begins with `#` is a comment, so a text that began with it could never have a row.
        Hold::Merged => (tr_f!("{number} is merged already: nothing is left to merge.", number = format!("#{number}")), Line::Good),
        Hold::Closed => (tr_f!("{number} was closed without being merged, so there is nothing to merge.", number = format!("#{number}")), Line::Bad),
        Hold::Failing { .. } => (tr_f!("{} Fix it, and push.", not_yet(&hold.says(base))), Line::Bad),
        Hold::Conflicts => (tr_f!("{} Open the tab, resolve the conflicts and push.", not_yet(&hold.says(base))), Line::Bad),
        Hold::ChangesRequested => (not_yet(&hold.says(base)), Line::Bad),
        Hold::Pending { .. } | Hold::ReviewRequired | Hold::Draft | Hold::Unsure | Hold::Unclear => (not_yet(&hold.says(base)), Line::Warning),
    }
}

/// What the sheet says of a pull request that nothing holds back: what passed, what goes where and how, what is not in it, what stays.
fn ready_lines(pr: &gitops::Pr, state: &worktree::State, branch: &str, base: &str, clean_days: u32) -> Vec<(String, Line)> {
    let passed = pr.checks.items.iter().filter(|check| check.state == CheckState::Passed).count();
    let checks = match passed {
        0 => tr_f!("It has no checks to wait for, and it merges cleanly into {base}.", base = base),
        passed => tr_n!(passed, "Its one check passed, and it merges cleanly into {base}.", "All {n} checks passed, and it merges cleanly into {base}.", base = base),
    };
    // What is in the pull request is what was pushed: the commits after the last push are the worktree's own, and are said so below.
    let goes = match state.ahead.saturating_sub(state.alone) {
        0 => tr_f!("The commits of {branch} go into {base} on GitHub as one commit (squash). It is never forced.", branch = branch, base = base),
        count => tr_n!(
            count,
            "{n} commit of {branch} goes into {base} on GitHub as one commit (squash). It is never forced.",
            "{n} commits of {branch} go into {base} on GitHub as one commit (squash). It is never forced.",
            branch = branch,
            base = base
        ),
    };
    let mut lines = vec![(checks, Line::Good), (goes, Line::Plain)];
    // Said, and not held: the person may want exactly this, and the pull request is what GitHub has.
    if state.alone > 0 {
        lines.push((tr_n!(state.alone, "{n} commit after the last push is not in it.", "{n} commits after the last push are not in it."), Line::Warning));
    }
    if state.changed > 0 {
        lines.push((tr_n!(state.changed, "{n} file in the worktree is not committed.", "{n} files in the worktree are not committed."), Line::Warning));
    }
    lines.push((tr_f!("{} {base} in your folder is behind until you pull.", stay_words(clean_days), base = base), Line::Plain));
    lines
}

/// What stays after the merge, and for how long, in the words of what is true: with the clean-up of merged Tasks off (`worktree_clean_days` is 0, which it
/// is unless it was turned on in Settings) the branch and the worktree stay until the Task is archived; with it on the worktree is cleaned away by itself
/// `clean_days` days after the merge, where nothing in it would be lost, and the branch stays either way.
fn stay_words(clean_days: u32) -> String {
    match clean_days {
        0 => tr!("The branch and the worktree stay.").to_string(),
        days => tr_f!(
            "The branch stays. The worktree is cleaned away {} after the merge if nothing in it would be lost.",
            crate::worktree::clean::days_said(days)
        ),
    }
}

/// What the sheet says, from what was looked at (`None`: not yet; `Err`: why it could not be). `branch` is the task's own, for the words
/// that come before there is a pull request to name. `working` is that GitHub was asked and its answer is waited for.
pub(super) fn merge_view(facts: Option<&Result<MergeFacts, String>>, branch: &str, working: bool) -> MergeView {
    merge_view_for(facts, branch, working, 0)
}

/// `merge_view` with the days that a merged Task's worktree is kept before it is cleaned away (`worktree_clean_days`; 0 is off), which is what the
/// last line of a pull request that is ready says stays.
pub(super) fn merge_view_for(facts: Option<&Result<MergeFacts, String>>, branch: &str, working: bool, clean_days: u32) -> MergeView {
    let held = |title: String, lines: Vec<(String, Line)>, button: String| MergeView { title, lines, button, ready: false };
    let facts = match facts {
        None => return held(tr_f!("Merge {branch}?", branch = branch), vec![(tr!("Looking at the pull request\u{2026}").to_string(), Line::Plain)], tr!("Merge").to_string()),
        Some(Err(problem)) => {
            let lines = vec![(tr_f!("The pull request did not load: {problem}", problem = problem), Line::Bad)];
            return held(tr_f!("Merge {branch}?", branch = branch), lines, tr!("Merge").to_string());
        }
        Some(Ok(facts)) => facts,
    };
    let base = facts.pr.as_ref().map_or(facts.state.base.as_str(), |pr| pr.base.as_str());
    let button = if working { tr!("Merging\u{2026}").to_string() } else { tr_f!("Merge into {base}", base = base) };
    let Some(pr) = &facts.pr else {
        let lines = vec![
            (tr_f!("{branch} has no pull request, and Cursio merges only a pull request.", branch = branch), Line::Warning),
            (tr!("Ship it first: the Changes panel makes the pull request.").to_string(), Line::Plain),
        ];
        return held(tr_f!("Merge {branch} into {base}?", branch = branch, base = base), lines, button);
    };
    let title = tr_f!("Merge #{} into {base}?", pr.number, base = base);
    let mut lines = vec![(pr.title.clone(), Line::Plain)];
    let holds = pr.holds();
    if !holds.is_empty() {
        lines.extend(holds.iter().map(|hold| held_line(hold, pr.number, base)));
        return held(title, lines, button);
    }
    lines.extend(ready_lines(pr, &facts.state, branch, base, clean_days));
    MergeView { title, lines, button, ready: !working }
}

/// Looks at the pull request of the task's branch and at how the worktree stands, away from the window: GitHub is asked and so is git.
fn merge_facts(root: &Path) -> Result<MergeFacts, String> {
    let state = worktree::archive(root, root, Mode::Check)?.state;
    let pr = gitops::pr_for_branch(root).map_err(|error| error.to_string())?;
    Ok(MergeFacts { pr, state })
}

/// What the Board is told once GitHub took the merge, in a line at the foot of the window, from what GitHub said when it was asked again.
fn merged_told(number: u64, after: Option<&gitops::Pr>, clean_days: u32) -> String {
    match after {
        Some(pr) if pr.state == gitops::PrState::Merged => {
            tr_f!("{number} was merged into {}. {}", pr.base, stays_after_merge(clean_days), number = format!("#{number}"))
        }
        Some(_) => tr_f!("GitHub took the merge of #{number}, but does not say it is merged yet: it may be waiting in a merge queue.", number = number),
        None => tr_f!("GitHub took the merge of #{number}. The card follows when GitHub says so.", number = number),
    }
}

/// What stays once GitHub took the merge, as the line at the foot of the window says it: off, the branch and the worktree until the task is archived;
/// on (`clean_days`), the branch, and the worktree for that many days (or until the task is archived), and then it is cleaned away where nothing in it
/// would be lost.
fn stays_after_merge(clean_days: u32) -> String {
    match clean_days {
        0 => tr!("The branch and the worktree stay until you archive the task.").to_string(),
        days => tr_f!(
            "The branch stays. The worktree stays for {}, or until you archive the task, and is then cleaned away if nothing in it would be lost.",
            crate::worktree::clean::days_said(days)
        ),
    }
}

impl Workspace {
    /// Opens the sheet for the task that the tab in front is in: the pull request and the worktree are looked at first, away from the window.
    pub(in crate::workspace) fn open_merge_task(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(here) = self.task_here(cx) else {
            cx.emit(WorkspaceEvent::Tell(tr!("This tab is not in a task that Cursio made.").to_string()));
            return;
        };
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let work = self.merge_look(here.root.clone(), cx);
        self.task = Some(Dialog::Merge(Box::new(MergeTask { here, facts: None, working: false, problem: None, focus, work: Some(work) })));
        cx.notify();
    }

    /// The job that looks at the pull request and the worktree of `root`, and tells the sheet what it found.
    fn merge_look(&mut self, root: PathBuf, cx: &mut Context<Self>) -> Task<()> {
        cx.spawn(async move |this, cx| {
            let facts = cx.background_executor().spawn(async move { merge_facts(&root) }).await;
            let _ = this.update(cx, |this, cx| this.task_merge_facts(facts, cx));
        })
    }

    /// The pull request and the worktree were looked at.
    fn task_merge_facts(&mut self, facts: Result<MergeFacts, String>, cx: &mut Context<Self>) {
        if let Some(Dialog::Merge(ask)) = &mut self.task {
            ask.facts = Some(facts);
            ask.work = None;
            cx.notify();
        }
    }

    /// What the sheet says now: its lines, its button, and whether the button works.
    pub(in crate::workspace::tasks) fn merge_task_view(&self, ask: &MergeTask) -> MergeView {
        let branch = ask.here.branch.as_deref().unwrap_or(&ask.here.name);
        merge_view_for(ask.facts.as_ref(), branch, ask.working, self.config.for_folder(&ask.here.root).worktree_clean_days)
    }

    /// The sheet's `Merge into main`: the one place a merge is asked of GitHub. It does nothing while the sheet is still looking, while
    /// anything holds the pull request back, or while GitHub is being waited for; and the pull request that is merged is the one the sheet
    /// showed, by its number, which `gitops::pr_merge` finds to be the branch's own before it calls `gh`.
    pub(in crate::workspace::tasks) fn merge_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Whether the lines of the commits that name an agent are left out of the message of the merge (the key `merge_drop_agent_line`, off until it is turned on).
        let drop_agent_line = self.config.merge_drop_agent_line;
        let Some(Dialog::Merge(ask)) = &mut self.task else { return };
        if ask.working || !merge_view_ready(ask) {
            return;
        }
        let Some(Ok(MergeFacts { pr: Some(pr), .. })) = &ask.facts else { return };
        // The Board keeps what it reads of a pull request by the branch of the folder, which is the worktree's own.
        let (number, branch) = (pr.number, ask.here.branch.clone().unwrap_or_else(|| pr.head.clone()));
        // The commit that the sheet's lines are about: GitHub is asked to merge that one, and a push that came after it is not merged (the sheet
        // says so and looks again).
        let seen = Some(pr.head_sha.clone()).filter(|sha| !sha.is_empty());
        let root = ask.here.root.clone();
        ask.working = true;
        ask.problem = None;
        ask.work = Some(cx.spawn_in(window, async move |this, cx| {
            let from = root.clone();
            let done = cx
                .background_executor()
                .spawn(async move {
                    gitops::pr_merge_with(&from, number, seen.as_deref(), gitops::MergeAs { drop_agent_line })?;
                    // The card follows what GitHub says now, and not a timer or a guess: it is asked again once the merge is made.
                    Ok::<_, gitops::Error>(gitops::pr_for_branch(&from).ok().flatten())
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| this.task_merged(done, &root, &branch, number, window, cx));
        }));
        cx.notify();
    }

    /// GitHub took the merge, or would not: the sheet goes and the card says what GitHub says, or the sheet stays and says GitHub's own
    /// sentence, with its button.
    fn task_merged(
        &mut self,
        done: Result<Option<gitops::Pr>, gitops::Error>,
        root: &Path,
        branch: &str,
        number: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match done {
            Ok(after) => {
                // A sheet that took the place of this one meanwhile is not put away.
                if matches!(&self.task, Some(Dialog::Merge(_))) {
                    self.task = None;
                    probe::forget_named("task-");
                    self.keyboard_after_form(window, cx);
                }
                self.board_merged(root, branch, after.clone(), cx);
                // The chip over the field of a Thread in this folder says what GitHub says now, and not what it said before the merge.
                self.branch_fed(root, &Ok(after.clone()), cx);
                // The Changes panel keeps a poll of its own, and its `ship pr:` line and its chip are read from that: left alone it asks again when
                // it is next due, two minutes (`gitops::watcher::QUIET`) after its last look at a pull request that nothing waits on, so it would
                // say `open` for that long after the merge. It is asked to look again now.
                self.ship_pr_changed(cx);
                cx.emit(WorkspaceEvent::Tell(merged_told(number, after.as_ref(), self.config.for_folder(root).worktree_clean_days)));
            }
            Err(error) => {
                if matches!(error, gitops::Error::HeadMoved) {
                    // The cards that drew the old commit read the pull request again too, so that `look again` shows the new one wherever the
                    // person looks (the watcher never lets two asks be less than 15 seconds apart).
                    self.branch_nudge(root, cx);
                    self.ship_pr_changed(cx);
                }
                // What changed since the sheet looked (a check that failed, a push that made a conflict) is not merged over: the sheet looks again,
                // so that its lines and its button say how the pull request stands now.
                let changed = matches!(error, gitops::Error::NotReady { .. } | gitops::Error::NotItsOwn { .. } | gitops::Error::NoSuchItem { .. } | gitops::Error::HeadMoved);
                let again = changed.then(|| self.merge_look(root.to_path_buf(), cx));
                if let Some(Dialog::Merge(ask)) = &mut self.task {
                    ask.working = false;
                    ask.problem = Some(error.to_string());
                    ask.work = again;
                    if changed {
                        ask.facts = None;
                    }
                }
            }
        }
        cx.notify();
    }

    /// The sheet: its title, what it says in a line each, GitHub's own sentence when it refused, and the two buttons.
    pub(in crate::workspace::tasks) fn merge_task_body(&self, ask: &MergeTask, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let view = self.merge_task_view(ask);
        let cancel = probe::named(
            widgets::button("task-merge-cancel", tr!("Cancel"), widgets::Kind::Secondary, theme)
                .when(ask.working, |button| button.opacity(0.5))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.close_task(window, cx))),
            || "task-merge-cancel".to_string(),
        );
        let go = probe::named(
            widgets::button("task-merge-confirm", view.button.clone(), widgets::Kind::Primary, theme)
                .when(!view.ready, |button| button.opacity(0.5))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.merge_now(window, cx))),
            || "task-merge-confirm".to_string(),
        );
        let status = ask.problem.as_ref().map(|problem| self.task_line(problem.clone(), Line::Bad));
        super::panel(&theme)
            .child(div().text_size(px(15.0)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text).child(SharedString::from(view.title)))
            .children(view.lines.into_iter().map(|(words, how)| self.task_line(words, how)))
            .children(status)
            .child(div().flex().items_center().justify_end().gap(px(controls::SM)).child(cancel).child(go))
            .into_any_element()
    }
}

/// Whether the sheet's button works now: what it looked at is there and nothing holds the pull request back.
fn merge_view_ready(ask: &MergeTask) -> bool {
    let branch = ask.here.branch.as_deref().unwrap_or(&ask.here.name);
    merge_view(ask.facts.as_ref(), branch, false).ready
}

#[cfg(test)]
#[path = "merge_tests.rs"]
mod tests;
