//! What a task changed and which checks were seen to end, under the row of its result (`Item::Report`, `notes/report.rs`).
//!
//! The window looks at the task that a helper did (`workspace/delegate/evidence.rs`: git, read only, and the commands of the helper's own Thread; nothing is run and no model is asked) and tells the Thread
//! what it made of it (`Evidences`). The Thread draws one line under the result: how many files were changed, how the checks that were seen to end came out (each kind apart: a command that
//! ended and told no code is never called a pass), the warnings that were read from the diff, what the report says of its checks against what was seen, and where the result no longer stands.
//! `Details` opens the files and the checks one by one. A file goes to the viewer at the line where its change begins and a command goes to its card in the helper's own Thread; both are the window's
//! to do (`ChatEvent::Evidence`), and it does them only for a result that it told in this Thread.
//!
//! WHAT IT NEVER DOES: it holds no text of any file and no output of any command, it asks nothing of the agent and it starts no check. A result of which the window has made nothing says nothing.
//! The line stands under the newest result of a helper only: an older row of the same helper is what it said then, and what stands now is not put under it.

use super::context_switch::{DOT, warm};
use super::*;
use crate::assistant_tasks::evidence::{Assessment, Cause, Currency, Form as FileForm, Gap, Link as Spot, Outcome, Signal, Standing, Why};
use crate::design::{Form, Lit, Shaped};
use crate::wire::AgentState;
use std::collections::BTreeMap;
use std::rc::Rc;

/// The most rows of one part of the details that are drawn; what is more is counted and is read where it is.
const MOST_ROWS: usize = 12;

/// What the window made of one result that it told: what the row said when it was told (the row that stands under this line is that one and no other that has the same helper), and what
/// was seen of the task.
#[derive(Clone, Debug, PartialEq)]
pub struct Evidenced {
    pub key: String,
    pub said: String,
    pub result: Rc<Assessment>,
}

/// What the window tells a Thread of the results that it looked at: by the pane of the helper that did the task. A Thread is told of the results that were told to it and of no other.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Evidences {
    pub by_pane: BTreeMap<u32, Evidenced>,
}

/// How the Thread asks the window what it made of the results that were told here: nothing where nothing was given.
pub type Source = Rc<dyn Fn(&App) -> Rc<Evidences>>;

/// What a press on the line asks of the window.
#[derive(Clone, Debug, PartialEq)]
pub enum Act {
    /// The details of the result of the helper `pane` were opened: look at it again, so that they say what is true now.
    Look(u32),
    /// A file or a command of the details of the result of the helper `pane` was pressed: go to where it can be read.
    Go { pane: u32, spot: Spot },
}

/// What the Thread keeps of it: where to ask. Whether the details are open is a disclosure of the rows, as every other is.
pub(crate) type ReviewAction = Rc<dyn Fn(Option<bool>, &mut App)>;

pub(super) struct SavedPage {
    pub files: bool,
    pub review: Option<(bool, ReviewAction)>,
    pub key: String,
    pub stamp: Option<String>,
    pub title: String,
    pub lines: Vec<String>,
    pub allowed: Rc<dyn Fn(&App) -> bool>,
}

#[derive(Default)]
pub(super) struct State {
    source: Option<Source>,
    pub(super) request: u64,
    pub(super) proof: Option<SavedPage>,
}

/// How one piece of the line is inked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Say {
    Quiet,
    Good,
    Bad,
    Warn,
    Plus,
    Minus,
}

/// A piece of the line, or of a row of the details.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Part {
    pub(super) words: String,
    pub(super) say: Say,
}

fn part(words: impl Into<String>, say: Say) -> Part {
    Part { words: words.into(), say }
}

/// One row of the details: what it names, how it came out, and where it can be read (none for a row that has nowhere to go).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Line {
    pub(super) words: String,
    pub(super) figures: Vec<Part>,
    pub(super) spot: Option<Spot>,
}

/// One kind of row of the details, with how many there are and how many are left out.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Section {
    pub(super) kind: &'static str,
    pub(super) heading: String,
    pub(super) lines: Vec<Line>,
    pub(super) more: usize,
}

fn cause_words(cause: &Cause) -> String {
    let words = match cause {
        Cause::Revision { .. } => tr!("the Worktree moved to another commit"),
        Cause::Files => tr!("other files differ now"),
        Cause::Edited => tr!("a file was edited after the result"),
        Cause::Other { .. } => tr!("it is not the Thread that did the task"),
    };
    words.to_string()
}

/// Where a result stands, when it does not stand: said as what moved, and never as that the result is wrong. A task that only read has no Worktree, which is no fault to say.
fn standing_part(standing: &Standing) -> Option<Part> {
    match standing {
        Standing::Current | Standing::Unproven => None,
        Standing::Stale { causes } => {
            let why: Vec<String> = causes.iter().map(cause_words).collect();
            Some(part(tr_f!("Out of date: {why}", why = why.join(", ")), Say::Warn))
        }
        Standing::Unavailable { why } => {
            let words = match why {
                Why::NoWorktree => tr!("No separate Worktree"),
                #[cfg(test)]
                Why::NoWitness => return None,
                Why::Elsewhere { .. } => tr!("It ran on another Computer, so its files are not looked at from here"),
                Why::Gone => tr!("The Worktree of the task is gone"),
                Why::NoBase => tr!("The Worktree of the task has no recorded starting point"),
                Why::Revoked { .. } => tr!("The assistant may not be used in that folder now"),
                Why::Unreadable { .. } => tr!("The Worktree of the task could not be read"),
            };
            Some(part(words, Say::Quiet))
        }
    }
}

/// How the checks that were seen to end and do not count divide, as `(older, unplaced)`: those that are older than the files (an edit after them, another commit, other files) and those that are tied to
/// none (`Currency::Unplaced`: the task has no Worktree to tie them to, or none that could be looked at), which are older than nothing and say nothing of any files. The tally keeps both as `stale` and its
/// rule stands (`assistant_tasks::evidence::tally`); the details name each check with its currency, so the split is read from them. A check that the details hold no row for (they are cut at a bound) is
/// counted as older, as every one of them was said before: the line does not call a check that it has not seen tied to none.
fn stale_split<'a>(stale: usize, currencies: impl IntoIterator<Item = &'a Currency>) -> (usize, usize) {
    let unplaced = currencies.into_iter().filter(|currency| **currency == Currency::Unplaced).count().min(stale);
    (stale - unplaced, unplaced)
}

/// The pieces of the line for the checks that do not count, each kind in words of its own: a check is said to be older than the files only where the files are what it is older than.
fn stale_parts(older: usize, unplaced: usize) -> Vec<Part> {
    let mut parts = Vec::new();
    if older > 0 {
        parts.push(part(tr_n!(older, "{n} check older than the files", "{n} checks older than the files"), Say::Warn));
    }
    if unplaced > 0 {
        parts.push(part(tr_n!(unplaced, "{n} check not tied to any files", "{n} checks not tied to any files"), Say::Quiet));
    }
    parts
}

/// What the line says of a report that says the checks passed when every check that was seen is older than the files or tied to none: that they are older where one is, and that none is tied to the files
/// where none is older.
fn outdated_claim(older: usize) -> Part {
    match older {
        0 => part(tr!("The report says the checks passed; none is tied to any files"), Say::Warn),
        _ => part(tr!("The report says the checks passed; they are older than the files"), Say::Warn),
    }
}

/// Keep freshness, check outcomes and file counts on separate lines.
fn proof_rows(result: &Assessment) -> Vec<Vec<Part>> {
    let summary = &result.summary;
    let mut parts: Vec<Part> = standing_part(&summary.standing).into_iter().collect();
    let mut rows = Vec::new();
    if !parts.is_empty() {
        rows.push(std::mem::take(&mut parts));
    }
    let files = &summary.files;
    let checks = &summary.checks;
    if checks.failed > 0 {
        parts.push(part(tr_n!(checks.failed, "{n} check failed", "{n} checks failed"), Say::Bad));
    }
    if checks.skipped > 0 {
        parts.push(part(tr_n!(checks.skipped, "{n} check skipped", "{n} checks skipped"), Say::Warn));
    }
    if checks.not_run > 0 {
        parts.push(part(tr_n!(checks.not_run, "{n} check not run", "{n} checks not run"), Say::Quiet));
    }
    if checks.unknown > 0 {
        parts.push(part(tr_n!(checks.unknown, "{n} check with no result told", "{n} checks with no result told"), Say::Quiet));
    }
    // After a restart the receipt may predate the return of the check rows.
    // With no task checkout there are no files those checks could predate.
    let (older, unplaced) = if matches!(summary.standing, Standing::Unavailable { why: Why::NoWorktree }) {
        (0, checks.stale)
    } else {
        stale_split(checks.stale, result.details.checks.rows.iter().map(|row| &row.check.currency))
    };
    parts.extend(stale_parts(older, unplaced));
    if files.files > 0 && checks.counted() == 0 && checks.stale == 0 {
        parts.push(part(tr!("no check was seen"), Say::Quiet));
    }
    if summary.flags > 0 {
        parts.push(part(tr_n!(summary.flags, "{n} warning", "{n} warnings"), Say::Warn));
    }
    // What the report says of its checks is the helper's own word, set beside what was seen.
    let said = &summary.claims;
    if said.contradicted > 0 {
        parts.push(part(tr!("The report says the checks passed; one failed"), Say::Bad));
    } else if said.unsupported > 0 {
        parts.push(part(tr!("The report says the checks passed; none was seen"), Say::Warn));
    } else if said.outdated > 0 {
        parts.push(outdated_claim(older));
    } else if said.partly > 0 {
        parts.push(part(tr!("The report says the checks passed; some did not"), Say::Warn));
    }
    if checks.passed > 0 {
        parts.push(part(tr_n!(checks.passed, "{n} check passed", "{n} checks passed"), Say::Good));
    }
    if !parts.is_empty() {
        rows.push(std::mem::take(&mut parts));
    }
    if files.files > 0 {
        parts.push(part(tr_n!(files.files, "{n} file changed", "{n} files changed"), Say::Quiet));
        if files.added > 0 {
            parts.push(part(format!("+{}", crate::diff::thousands(files.added)), Say::Plus));
        }
        if files.removed > 0 {
            parts.push(part(format!("-{}", crate::diff::thousands(files.removed)), Say::Minus));
        }
        if summary.gaps.contains(&Gap::Partly) {
            parts.push(part(tr!("not all of it was read"), Say::Quiet));
        }
    }
    if !parts.is_empty() {
        rows.push(parts);
    }
    rows
}

fn signal_words(signal: &Signal) -> &'static str {
    match signal {
        Signal::OutsideFolders => tr!("outside the folders that were agreed"),
        Signal::TestTurnedOff { .. } => tr!("a test is turned off"),
        Signal::TestFileDeleted => tr!("a test file was deleted"),
        Signal::FewerTests { .. } => tr!("fewer tests than before"),
        Signal::CheckStepRemoved { .. } => tr!("a step that runs checks was removed"),
        Signal::ManifestChanged => tr!("a project manifest changed"),
    }
}

/// What a row of the checks says of whether the check still says anything of the files: older than them, or tied to none (a task that only read has no files, and the word `these` would point at some).
fn currency_words(currency: &Currency) -> Option<&'static str> {
    match currency {
        Currency::Current => None,
        Currency::Superseded => Some(tr!("replaced by a later run")),
        Currency::AfterEdit | Currency::OtherRevision { .. } | Currency::Changed => Some(tr!("older than the files")),
        Currency::Unplaced => Some(tr!("not tied to any files")),
    }
}

/// A missing count says nothing about the contents of a file Git does not track.
fn uncounted(form: FileForm) -> Option<Part> {
    let words = match form {
        FileForm::Unread => tr!("Untracked"),
        FileForm::Binary => tr!("not text"),
        FileForm::Link => tr!("Link"),
        FileForm::Submodule => tr!("Submodule"),
        FileForm::Text => return None,
    };
    Some(part(words, Say::Quiet))
}

/// The rows of the details: the files, the checks and the warnings, each with where it can be read.
pub(super) fn sections_of(result: &Assessment) -> Vec<Section> {
    let details = &result.details;
    let mut sections = Vec::new();
    let files = &details.files;
    if !files.rows.is_empty() {
        let lines = files
            .rows
            .iter()
            .take(MOST_ROWS)
            .map(|row| {
                let mut figures = Vec::new();
                match (row.change.added, row.change.removed) {
                    (None, None) => figures.extend(uncounted(row.change.form)),
                    (added, removed) => {
                        if let Some(added) = added.filter(|count| *count > 0) {
                            figures.push(part(format!("+{}", crate::diff::thousands(added)), Say::Plus));
                        }
                        if let Some(removed) = removed.filter(|count| *count > 0) {
                            figures.push(part(format!("-{}", crate::diff::thousands(removed)), Say::Minus));
                        }
                    }
                }
                Line { words: row.change.path.clone(), figures, spot: Some(row.link.clone()) }
            })
            .collect();
        let total = files.rows.len() + files.more;
        sections.push(Section { kind: "file", heading: tr_n!(total, "{n} file", "{n} files"), lines, more: total.saturating_sub(MOST_ROWS) });
    }
    let checks = &details.checks;
    if !checks.rows.is_empty() {
        let lines = checks
            .rows
            .iter()
            .take(MOST_ROWS)
            .map(|row| {
                let (words, say) = match row.check.outcome {
                    Outcome::Passed => (tr!("passed"), Say::Good),
                    Outcome::Failed => (tr!("did not pass"), Say::Bad),
                    Outcome::Skipped => (tr!("skipped"), Say::Quiet),
                    Outcome::NotRun => (tr!("not run"), Say::Quiet),
                    Outcome::Unknown => (tr!("no result told"), Say::Quiet),
                };
                let mut figures = vec![part(words, say)];
                figures.extend(currency_words(&row.check.currency).map(|words| part(words, Say::Quiet)));
                Line { words: row.check.seen.name.clone(), figures, spot: row.output.clone() }
            })
            .collect();
        let total = checks.rows.len() + checks.more;
        sections.push(Section { kind: "check", heading: tr_n!(total, "{n} check", "{n} checks"), lines, more: total.saturating_sub(MOST_ROWS) });
    }
    let flags = &details.flags;
    if !flags.rows.is_empty() {
        let lines = flags
            .rows
            .iter()
            .take(MOST_ROWS)
            .map(|flag| Line { words: flag.path.clone(), figures: vec![part(signal_words(&flag.signal), Say::Warn)], spot: Some(flag.link.clone()) })
            .collect();
        let total = flags.rows.len() + flags.more;
        sections.push(Section { kind: "flag", heading: tr_n!(total, "{n} warning", "{n} warnings"), lines, more: total.saturating_sub(MOST_ROWS) });
    }
    sections
}

fn key(ix: usize) -> String {
    format!("evidence-{ix}")
}

/// The rows of the details of the row at `ix` are not drawn now: a script is not told of them. (The dash that ends the beginning keeps `chat-evidence-file-1-` from being the beginning of `-10-`.)
fn forget_rows(ix: usize) {
    for kind in ["file", "check", "flag"] {
        forget_named(&format!("chat-evidence-{kind}-{ix}-"));
    }
}

/// Nothing of the line under the row at `ix` is drawn now.
fn forget_evidence(ix: usize) {
    crate::probe::forget_exact(&format!("chat-evidence-{ix}"));
    crate::probe::forget_exact(&format!("chat-evidence-more-{ix}"));
    forget_rows(ix);
}

fn ink_of(say: Say, theme: Theme) -> gpui_kit::Hsla {
    match say {
        Say::Quiet => dim(theme),
        Say::Good => green(theme),
        Say::Bad => red(theme),
        Say::Warn => warm(theme),
        Say::Plus => diff_plus(theme),
        Say::Minus => diff_minus(theme),
    }
}

impl ChatView {
    /// Gives the Thread the window's answer to what it made of the results that were told here.
    pub fn set_evidence_source(&mut self, source: Source) {
        self.evidence.source = Some(source);
    }

    /// What the window made of the task that the helper `pane` did, for the row that said `said`: a row of that helper that said something else is another result, and has none of this.
    fn evidence_of(&self, ix: usize, pane: u32, said: &str, cx: &App) -> Option<Rc<Assessment>> {
        let source = self.evidence.source.as_ref()?;
        let told = source(cx);
        let Item::Report { task_key: Some(key), .. } = self.terminal.read(cx).chat()?.items.get(ix)? else { return None };
        told.by_pane.get(&pane).filter(|one| one.key == *key && one.said == said).map(|one| one.result.clone())
    }

    /// Whether the row at `ix` is the newest result of the helper `pane` in this Thread: what stands now is put under that one only.
    fn is_newest_result(&self, ix: usize, pane: u32, cx: &App) -> bool {
        let Some(log) = self.terminal.read(cx).chat() else { return false };
        !log.items.iter().skip(ix + 1).any(|item| matches!(item, Item::Report { pane: later, state: AgentState::Done, .. } if *later == pane))
    }

    /// The window made something new of the task that the helper `pane` did: its rows are measured again, because the line stands under them.
    pub fn evidence_changed(&mut self, pane: u32, cx: &mut Context<Self>) {
        let rows: Vec<usize> = self
            .terminal
            .read(cx)
            .chat()
            .map(|log| log.items.iter().enumerate().filter_map(|(ix, item)| matches!(item, Item::Report { pane: child, .. } if *child == pane).then_some(ix)).collect())
            .unwrap_or_default();
        for ix in rows {
            if let Some(rows) = self.list_rows_of(ix) {
                self.list.update(cx, |list, cx| {
                    list.remeasure_items(rows, cx);
                });
            }
        }
        cx.notify();
    }

    /// The card of the command whose call has this id is brought into view, where this Thread has it: the Thread goes to it, and a shut run of work that holds it is opened first.
    pub fn show_call(&mut self, call: &str, cx: &mut Context<Self>) -> bool {
        let at = self.terminal.read(cx).chat().and_then(|log| log.items.iter().position(|item| matches!(item, Item::Tool(tool) if tool.id == call)));
        let Some(at) = at else { return false };
        self.reveal(at, cx);
        cx.notify();
        true
    }

    /// The line under the row at `ix`, which is the result of the helper `pane` that said `said`, and under it the details where they are open. None where the row is no result, where it is not the
    /// newest of its helper, where the window made nothing of the task for this row, or where there is nothing to say.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn evidence_block(&self, ix: usize, pane: u32, said: &str, state: AgentState, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> Option<AnyElement> {
        let block = self.evidence_lines(ix, pane, said, state, theme, view, cx);
        if block.is_none() {
            forget_evidence(ix);
        }
        block
    }

    #[allow(clippy::too_many_arguments)]
    fn evidence_lines(&self, ix: usize, pane: u32, said: &str, state: AgentState, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> Option<AnyElement> {
        if state != AgentState::Done {
            return None;
        }
        let result = self.evidence_of(ix, pane, said, cx)?;
        let rows = proof_rows(&result);
        if rows.is_empty() || !self.is_newest_result(ix, pane, cx) {
            return None;
        }
        let sections = sections_of(&result);
        let open = !sections.is_empty() && self.is_open(&key(ix), false);
        let mut words = div().flex_1().min_w_0().flex().flex_col().text_size(px(THREAD_META)).line_height(relative(1.5)).text_color(dim(theme));
        for parts in rows {
            let mut row = div().w_full().flex().flex_wrap().items_center().gap_x(px(S1));
            for (at, piece) in parts.into_iter().enumerate() {
                if at > 0 {
                    row = row.child(div().flex_none().child(DOT.trim()));
                }
                row = row.child(div().min_w_0().text_color(ink_of(piece.say, theme)).child(SharedString::from(piece.words)));
            }
            words = words.child(row);
        }
        let summary = div().w_full().flex().items_start().child(named(words, move || format!("chat-evidence-{ix}")));
        let summary = match sections.is_empty() {
            true => summary,
            false => summary.child(super::notes::out_of_the_line(self.evidence_toggle(ix, pane, open, theme, view, cx))),
        };
        let mut block = div().w_full().flex().flex_col().gap(px(1.0)).child(summary);
        if open {
            for section in &sections {
                block = block.child(self.evidence_section(ix, pane, section, theme, view, cx));
            }
        } else {
            forget_rows(ix);
        }
        Some(block.into_any_element())
    }

    /// The button at the end of the line that opens the details and shuts them (`chat-evidence-more-N`), the same one that a note's `Details` is. Opening them asks the window to look at the task
    /// again, so that what they say is what the Worktree holds now.
    fn evidence_toggle(&self, ix: usize, pane: u32, open: bool, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
        let name = format!("chat-evidence-more-{ix}");
        let handle = self.stop_handle(&name, cx);
        let view = view.clone();
        let toggle = div()
            .id(("chat-evidence-more", ix))
            .flex_none()
            .h(px(PILL))
            .min_w(px(PILL))
            .mt(px(-super::notes::LIFT))
            .px(px(S1))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .shaped(Form::Chip)
            .text_size(px(THREAD_META))
            .text_color(dim(theme))
            .lit_shaped(&theme, Lit::Link)
            .child(crate::chat_states::details_trigger(open, theme.text_faint))
            .on_click(move |_: &ClickEvent, _, cx| {
                view.update(cx, |this, cx| {
                    let opening = !this.is_open(&key(ix), false);
                    this.toggle(&key(ix), ix, cx);
                    if opening {
                        cx.emit(ChatEvent::Evidence(Act::Look(pane)));
                    }
                })
                .ok();
            });
        let shown = name.clone();
        named(crate::controls::key_stop(toggle, &handle, name, &theme), move || shown.clone()).into_any_element()
    }

    /// One kind of row of the details: a quiet heading and its rows.
    fn evidence_section(&self, ix: usize, pane: u32, section: &Section, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
        let mut rows = div().w_full().flex().flex_col().child(
            div().w_full().min_w_0().truncate().text_size(px(THREAD_META)).line_height(relative(1.5)).text_color(dim(theme)).child(SharedString::from(section.heading.clone())),
        );
        for (at, line) in section.lines.iter().enumerate() {
            rows = rows.child(self.evidence_row(ix, pane, section.kind, at, line, theme, view, cx));
        }
        if section.more > 0 {
            let more = tr_n!(section.more, "and {n} more", "and {n} more");
            rows = rows.child(div().w_full().text_size(px(THREAD_META)).line_height(relative(1.5)).text_color(dim(theme)).child(SharedString::from(more)));
        }
        rows.into_any_element()
    }

    /// A row of the details: what it names, how it came out, and where a press on it goes (`chat-evidence-{file|check|flag}-N-K`), by the keyboard as by the pointer.
    #[allow(clippy::too_many_arguments)]
    fn evidence_row(&self, ix: usize, pane: u32, kind: &str, at: usize, line: &Line, theme: Theme, view: &WeakEntity<ChatView>, cx: &App) -> AnyElement {
        let name = format!("chat-evidence-{kind}-{ix}-{at}");
        let mut row = div()
            .id(SharedString::from(name.clone()))
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(S2))
            .text_size(px(THREAD_META))
            .line_height(relative(1.5))
            .text_color(dim(theme))
            .child(div().flex_1().min_w_0().truncate().child(SharedString::from(line.words.clone())));
        for piece in &line.figures {
            row = row.child(div().flex_none().text_color(ink_of(piece.say, theme)).child(SharedString::from(piece.words.clone())));
        }
        let Some(spot) = line.spot.clone() else {
            return row.into_any_element();
        };
        let handle = self.stop_handle(&name, cx);
        let (asked, lit, shown) = (view.clone(), theme.text, name.clone());
        let button = row
            .cursor_pointer()
            .shaped(Form::Chip)
            .hover(move |style| style.text_color(lit))
            .tooltip(widgets::tip_of(line.words.clone(), None, theme))
            .on_click(move |_: &ClickEvent, _, cx| {
                asked.update(cx, |_, cx| cx.emit(ChatEvent::Evidence(Act::Go { pane, spot: spot.clone() }))).ok();
            });
        named(crate::controls::key_stop(button, &handle, name, &theme), move || shown.clone()).into_any_element()
    }
}

#[cfg(test)]
mod tests;
