//! What the Archive Task sheet, the palette and the Branch view's card say of the room a Task's Worktree takes, and `Clear build output`
//! (`build99_back_forward_and_worktree_clean`, t7 and t8; the measuring and the clearing themselves are `worktree::size`, which has no window).
//!
//! The sizes are measured away from the window's thread (bounded: at most 5 seconds and 50,000 entries for each of the two parts, and then the
//! words say `at least`). The sheet measures again each time it opens and keeps what it found for as long as it is open; the card of the Branch view
//! looks once for a folder and keeps it for as long as the window lives. Drawing never measures: a frame reads what is in the table.
//!
//! The button takes away the folders that a build makes again (`target`, `.next`), asks nothing when no agent is at work in the Worktree, and
//! REFUSES while one is, and says so. A Worktree on a Computer is not cleared from here: the window has no hold of its folder, and says where to do
//! it (`cursio worktree clear-build NAME --machine NAME`).

use super::*;
use crate::design;
use crate::worktree::ignored::{self, Ignored};
use crate::worktree::size::{self, Cleared, Size, Sizes};

/// How high the card's line of sizes is: a row of the quiet kind, smaller than the one over it.
const CARD_ROW: f32 = 24.0;

/// The first words of the one refusal of a press while an agent is at work in the Worktree.
pub(super) const AGENT_AT_WORK: &str = tr_const!("An agent is at work in this Worktree: clear its build output when it is done.");

/// What the window keeps of the sizes of Worktrees and of a clearing.
#[derive(Default)]
pub(in crate::workspace) struct Build {
    /// The sizes of a folder once they are measured; `None` where the folder is not a Worktree that Cursio made.
    sizes: HashMap<PathBuf, Option<Sizes>>,
    /// The measuring that goes on, by folder (held so that it is not stopped).
    measuring: HashMap<PathBuf, Task<()>>,
    /// The clearing that goes on: one at a time, and the folder it is about.
    clearing: Option<(PathBuf, Task<()>)>,
    /// What the last clearing said in the sheet: the folder it was about, the words, and whether it is a failure or a refusal.
    said: Option<(PathBuf, String, bool)>,
    /// The files that git ignores in a folder, once they are looked at for the sheet (`None` where git gave no answer).
    ignored: HashMap<PathBuf, Option<Ignored>>,
    /// The look at them that goes on, by folder (held so that it is not stopped).
    looking: HashMap<PathBuf, Task<()>>,
}

impl Build {
    /// The sizes of the Worktree at `root`, once they are known and it is one that Cursio made.
    pub(in crate::workspace) fn sizes(&self, root: &Path) -> Option<Sizes> {
        self.sizes.get(root).copied().flatten()
    }

    /// Whether the look at the files that git ignores in the Worktree at `root` is still going on: the sheet does not take it away before it says which go.
    pub(in crate::workspace) fn looking(&self, root: &Path) -> bool {
        self.looking.contains_key(root)
    }

    /// Whether a clearing is going on now (for any folder).
    pub(in crate::workspace) fn busy(&self) -> bool {
        self.clearing.is_some()
    }
}

/// A sentence from what a function said: the first letter is a capital and it ends with a full stop.
fn sentence(words: &str) -> String {
    let mut chars = words.trim().chars();
    let Some(first) = chars.next() else { return String::new() };
    let mut said: String = first.to_uppercase().chain(chars).collect();
    if !said.ends_with(['.', '!', '?']) {
        said.push('.');
    }
    said
}

impl Workspace {
    /// Measures the Worktree at `root` away from the window's thread, now, and puts what it finds in the table when it ends (a measuring that is
    /// going on for the same folder is put away). A folder that is no Worktree of ours is entered as such, and not measured.
    pub(in crate::workspace) fn build_measure(&mut self, root: &Path, cx: &mut Context<Self>) {
        // A Worktree on a Computer is not on this Mac's disk: its tab is in none that this window could take away.
        if self.machine.is_some() {
            return;
        }
        let asked = root.to_path_buf();
        let work = cx.spawn(async move |this, cx| {
            let at = asked.clone();
            let found = cx
                .background_executor()
                .spawn(async move { worktree::made_in(&at).filter(|here| here.root == at).map(|_| size::measure(&at, size::Limits::default())) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.build.measuring.remove(&asked);
                this.build.sizes.insert(asked, found);
                cx.notify();
            });
        });
        self.build.measuring.insert(root.to_path_buf(), work);
    }

    /// Looks at `root` once: measures it unless it is known or is being measured. The card of the Branch view asks this of each folder it is
    /// shown for, so a Task's card has its sizes without anything being asked of the person.
    pub(in crate::workspace) fn build_look(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.build.sizes.contains_key(root) || self.build.measuring.contains_key(root) {
            return;
        }
        self.build_measure(root, cx);
    }

    /// The sheet that takes a Task away was opened: what was known of this folder is forgotten (a sheet's numbers are its own) and it is measured.
    pub(super) fn build_for_sheet(&mut self, root: &Path, cx: &mut Context<Self>) {
        self.build.sizes.remove(root);
        self.build.ignored.remove(root);
        self.build.said = None;
        self.build_measure(root, cx);
        self.build_look_ignored(root, cx);
    }

    /// Looks at the files that git ignores in the Worktree at `root` away from the window's thread, and puts what it finds in the table when it ends: the
    /// sheet says which of them go with the Task, and holds its button until it does. Not for a Worktree on a Computer, whose folder this window has no hold of.
    fn build_look_ignored(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        let asked = root.to_path_buf();
        let work = cx.spawn(async move |this, cx| {
            let at = asked.clone();
            let found = cx.background_executor().spawn(async move { ignored::look_at(&at, size::Limits::default()) }).await;
            let _ = this.update(cx, |this, cx| {
                this.build.looking.remove(&asked);
                this.build.ignored.insert(asked, found);
                cx.notify();
            });
        });
        self.build.looking.insert(root.to_path_buf(), work);
    }

    /// The line of the Archive Task sheet that says which files that git ignores go with the Worktree, and its colour: a warning where a person may
    /// miss them. None before they are looked at and where there are none.
    pub(super) fn ignored_line(&self, root: &Path) -> Option<(String, Line)> {
        let (words, matters) = ignored::said(self.build.ignored.get(root))?;
        Some((words, if matters { Line::Warning } else { Line::Plain }))
    }

    /// The quiet line of the Branch view's card for a Task's folder: how much room it takes. None for a folder that is not a Task's, before it
    /// is measured, and where there is nothing in it.
    pub(in crate::workspace) fn build_card_line(&self, root: &Path) -> Option<String> {
        self.build.sizes(root)?.words()
    }

    /// The second quiet line under the Branch view's one line, for a Task's folder: `Worktree 1.2 GB, build output 900 MB`, a smaller row than
    /// the one above it, dim, and cut with an ellipsis where the panel is narrow.
    pub(in crate::workspace) fn build_card_row(&self, words: String) -> gpui_kit::AnyElement {
        let theme = self.theme;
        probe::named(
            div()
                .flex_none()
                .px(px(design::SM))
                .h(px(CARD_ROW))
                .flex()
                .items_center()
                .child(div().flex_1().min_w_0().truncate().text_size(px(11.5)).text_color(theme.text_dim).child(SharedString::from(words))),
            || "worktree-size-card".to_string(),
        )
        .into_any_element()
    }

    /// Whether the clearing is going on for the Worktree at `root`.
    fn build_clearing(&self, root: &Path) -> bool {
        self.build.clearing.as_ref().is_some_and(|(at, _)| at == root)
    }

    /// The rows that the Archive Task sheet has for the room the Worktree takes: the sizes in quiet text with the button `Clear build output` at
    /// their end (where there is build output to clear), and under them what the last press said.
    pub(super) fn archive_build_rows(&self, ask: &ArchiveTask, cx: &mut Context<Self>) -> Vec<gpui_kit::AnyElement> {
        let theme = self.theme;
        let root = &ask.here.root;
        let mut rows = Vec::new();
        let sizes = self.build.sizes(root);
        if let Some(words) = sizes.and_then(|sizes| sizes.words()) {
            let clearing = self.build_clearing(root);
            let has_build = sizes.is_some_and(|sizes| sizes.build.bytes > 0 || sizes.build.at_least);
            let button = has_build.then(|| {
                probe::named(
                    widgets::button("worktree-clear-build", if clearing { tr!("Clearing\u{2026}") } else { tr!("Clear build output") }, widgets::Kind::Quiet, theme)
                        .when(ask.working || clearing, |button| button.opacity(0.5))
                        .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.clear_build_pressed(window, cx))),
                    || "worktree-clear-build".to_string(),
                )
            });
            rows.push(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(controls::MD))
                    .child(probe::named(div().min_w_0().child(self.task_line(words, Line::Plain)), || "worktree-size".to_string()))
                    .children(button)
                    .into_any_element(),
            );
        }
        if let Some((at, words, bad)) = &self.build.said
            && at == root
        {
            let how = if *bad { Line::Bad } else { Line::Good };
            rows.push(probe::named(div().child(self.task_line(words.clone(), how)), || "worktree-clear-said".to_string()).into_any_element());
        }
        rows
    }

    /// What the dump of the window says of the sheet's sizes, for a script.
    pub(super) fn build_report(&self, root: &Path) -> String {
        let mut said = String::new();
        if let Some(words) = self.build.sizes(root).and_then(|sizes| sizes.words()) {
            said.push_str(&format!("    sizes: {words}\n"));
        }
        if let Some((at, words, _)) = &self.build.said
            && at == root
        {
            said.push_str(&format!("    clear-build: {words}\n"));
        }
        said
    }

    /// `Clear build output` was pressed in the sheet.
    pub(super) fn clear_build_pressed(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        let Some(Dialog::Archive(ask)) = &self.task else { return };
        // The Worktree is being taken away, or the clearing is going on already (a second press is not a second walk).
        if ask.working || self.build.busy() {
            return;
        }
        let (root, name) = (ask.here.root.clone(), ask.here.name.clone());
        if self.task_agent_working(&root, cx) {
            self.build.said = Some((root, tr!(AGENT_AT_WORK).to_string(), true));
            cx.notify();
            return;
        }
        self.clear_build_run(root, name, cx);
    }

    /// The palette's `Clear build output of this Worktree`: for the Task that the tab in front is in.
    pub(in crate::workspace) fn clear_build_here(&mut self, cx: &mut Context<Self>) {
        if let Some(machine) = self.machine.as_deref() {
            // The command is a hole of the sentence: it is no part of a language, so the English text and the Russian one are one text, and a command that a person types has no marks round it in either.
            cx.emit(WorkspaceEvent::Tell(tr_f!(
                "A Worktree on the Computer {machine} is cleared from there: run {command} in a terminal.",
                machine = machine,
                command = format!("cursio worktree clear-build NAME --machine {machine}")
            )));
            return;
        }
        let Some(here) = self.task_here(cx) else {
            cx.emit(WorkspaceEvent::Tell(tr!("This tab is not in a task that Cursio made.").to_string()));
            return;
        };
        if self.task_agent_working(&here.root, cx) {
            cx.emit(WorkspaceEvent::Tell(tr!(AGENT_AT_WORK).to_string()));
            return;
        }
        if self.build.busy() {
            cx.emit(WorkspaceEvent::Tell(tr!("Build output is being cleared already.").to_string()));
            return;
        }
        self.clear_build_run(here.root, here.name, cx);
    }

    /// Takes the build output away, away from the window's thread; what it did is said when it is over.
    fn clear_build_run(&mut self, root: PathBuf, name: String, cx: &mut Context<Self>) {
        self.build.said = None;
        let asked = root.clone();
        let work = cx.spawn(async move |this, cx| {
            let at = asked.clone();
            let done = cx.background_executor().spawn(async move { size::clear_build(&at, None) }).await;
            let _ = this.update(cx, |this, cx| this.clear_build_done(asked, name, done, cx));
        });
        self.build.clearing = Some((root, work));
        cx.notify();
    }

    /// The clearing ended: what was freed is out of the sizes (and they are measured again), and the words are in the sheet if it is still open
    /// for this Worktree, and told to the window if it is not.
    fn clear_build_done(&mut self, root: PathBuf, name: String, done: Result<Cleared, String>, cx: &mut Context<Self>) {
        self.build.clearing = None;
        let (words, bad) = match &done {
            Ok(cleared) => (cleared.words(), cleared.kept.iter().any(|kept| kept.failed)),
            Err(error) => (sentence(error), true),
        };
        if let Ok(cleared) = &done
            && let Some(Some(sizes)) = self.build.sizes.get_mut(&root)
        {
            sizes.worktree.bytes = sizes.worktree.bytes.saturating_sub(cleared.freed.bytes);
            if cleared.kept.is_empty() {
                sizes.build = Size::default();
            }
        }
        self.build_measure(&root, cx);
        let in_sheet = matches!(&self.task, Some(Dialog::Archive(ask)) if ask.here.root == root);
        if in_sheet {
            self.build.said = Some((root, words, bad));
        } else {
            cx.emit(WorkspaceEvent::Tell(format!("{name}: {words}")));
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sentence_has_a_capital_and_a_full_stop_and_keeps_what_is_already_so() {
        assert_eq!(sentence("that folder is not a Worktree that Cursio made"), "That folder is not a Worktree that Cursio made.");
        assert_eq!(sentence("Done."), "Done.");
        assert_eq!(sentence("  no  "), "No.");
        assert_eq!(sentence(""), "");
        // A letter with an accent, or one that has a capital of two letters, is not cut in the middle.
        assert_eq!(sentence("\u{df} it"), "SS it.");
        assert_eq!(sentence("\u{e9}tait"), "\u{c9}tait.");
    }
}
