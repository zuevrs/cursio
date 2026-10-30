//! The line over the field that names the one step of git and GitHub that the folder of a Thread waits for, with ONE text button for it:
//! `Commit` once the agent has changed files that are not committed. What it needs is the window's to know (git is read for the folder of
//! the pane, away from the window), so the window hands the Thread a source to ask, as it does for the chip of the branch (`branch_chip`);
//! this file holds the rule that picks the step from what is known (`plan`), its words, and its drawing. A press goes back as
//! `ChatEvent::GitBar`, and each step is a door that already exists in the window (`workspace/git_bar.rs` names it): the line has no git of
//! its own. Nothing is drawn at rest: where there is no step there is no line, and none while the agent works.

use super::*;
use std::rc::Rc;

/// The one thing that the line offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitStep {
    /// What the Thread changed is committed: the Changes panel's own commit, with the files in it.
    Commit,
}

impl GitStep {
    /// The word on the button.
    pub fn label(self) -> &'static str {
        match self {
            GitStep::Commit => "Commit",
        }
    }

    /// The name that a script presses the button by.
    pub fn probe(self) -> &'static str {
        match self {
            GitStep::Commit => "chat-git-commit",
        }
    }

    /// What the button says when it is rested on: a title and a line more.
    fn tip(self) -> (&'static str, Option<&'static str>) {
        match self {
            GitStep::Commit => ("Commit what the agent changed", Some("Opens the commit box with its files in it")),
        }
    }
}

/// What the window knows of the folder, as `plan` needs it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GitFacts {
    /// How many of the files that the Thread changed are still not committed (git lists them, staged or not).
    pub uncommitted: usize,
    /// The press of `Commit` was made for these very files already: the line does not ask twice.
    pub handed: bool,
    /// Files are in conflict: nothing is offered until they are settled.
    pub conflicted: bool,
}

/// What the line says: the step it offers and the words before the button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitBar {
    pub step: GitStep,
    pub words: String,
}

/// What the window answers for one pane: whether git has said where the folder stands (then the old offer to ask the agent to commit, over
/// the field, is not drawn: this line is its place), and the step that is waited for, when there is one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GitView {
    pub known: bool,
    pub bar: Option<GitBar>,
}

/// How the window answers the line of one pane, given the files the Thread changed (paths as the agent said them).
pub type GitSource = Rc<dyn Fn(&App, &[String]) -> GitView>;

/// The step that is waited for, or none. The one rule: a step is offered when the thing before it is done.
pub fn plan(facts: &GitFacts) -> Option<GitBar> {
    if facts.conflicted {
        return None;
    }
    if facts.uncommitted > 0 {
        return (!facts.handed).then(|| GitBar { step: GitStep::Commit, words: "Not committed".to_string() });
    }
    None
}

/// What the pills keep for the line: where to ask.
#[derive(Default)]
pub(super) struct GitHold {
    source: Option<GitSource>,
}

impl ChatView {
    /// The window tells how to ask what the line says for this Thread. Without it there is no line.
    pub fn set_git_source(&mut self, source: GitSource) {
        self.pills.git.source = Some(source);
    }

    /// The files that the conversation changed, as the agent said them, in the order they were first changed: what the window holds against
    /// what git lists to know which of the uncommitted files are the Thread's.
    pub fn changed_paths(&self, cx: &App) -> Vec<String> {
        self.terminal.read(cx).chat().map(|log| super::cursor::session_paths(&log.items)).unwrap_or_default()
    }

    /// What the window says of the folder now, for the places that look at it without drawing it (a script, a test).
    pub fn git_view_now(&self, cx: &App) -> GitView {
        self.pills.git.source.as_ref().map_or_else(GitView::default, |source| source(cx, self.pills.paths()))
    }

    /// The line: what is waited for, in the dim ink of a note, and the one button in the ladder's 24 points, with no box round it until it
    /// is pointed at. A press asks the window (`ChatEvent::GitBar`).
    pub(super) fn git_line(&self, bar: &GitBar, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let view = cx.entity().downgrade();
        let step = bar.step;
        let button = widgets::button((step.probe(), 0usize), step.label(), widgets::Kind::Quiet, theme)
            .h(px(PILL))
            .px(px(S2))
            .text_size(px(META + 1.0))
            .tab_stop(false)
            .on_click(move |_: &ClickEvent, _, cx| {
                view.update(cx, |_, cx| cx.emit(ChatEvent::GitBar(step))).ok();
            });
        let button = named(button, move || step.probe().to_string());
        let (title, hint) = step.tip();
        let line = div()
            .flex_none()
            .h(px(PILL))
            .flex()
            .items_center()
            .gap(px(S1))
            .child(div().flex_none().whitespace_nowrap().text_size(px(META)).text_color(dim(theme)).child(SharedString::from(bar.words.clone())))
            .child(div().id("chat-git-tip").flex_none().tooltip(widgets::tip(title, hint, None, theme)).child(button));
        named(line, || "chat-git-bar".to_string()).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(uncommitted: usize) -> GitFacts {
        GitFacts { uncommitted, ..GitFacts::default() }
    }

    #[test]
    fn files_the_thread_changed_and_nobody_committed_are_offered_to_commit() {
        let bar = plan(&facts(3)).expect("a step");
        assert_eq!(bar.step, GitStep::Commit);
        assert_eq!(bar.words, "Not committed");
        assert_eq!(GitStep::Commit.label(), "Commit");
        assert_eq!(GitStep::Commit.probe(), "chat-git-commit");
    }

    #[test]
    fn nothing_is_offered_where_there_is_nothing_to_commit_or_the_files_are_in_conflict_or_the_commit_was_handed_on() {
        assert_eq!(plan(&facts(0)), None, "committed or undone: the line is gone");
        assert_eq!(plan(&GitFacts { conflicted: true, ..facts(2) }), None, "files in conflict are for the person to settle");
        assert_eq!(plan(&GitFacts { handed: true, ..facts(2) }), None, "it never asks twice for the same files");
    }
}
