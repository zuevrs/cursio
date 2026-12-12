//! The line over the field that names the one step of git and GitHub that the folder of a Thread waits for, as ONE pill that is the button for it:
//! `Commit` once the agent has changed files that are not committed, `Push` when what was committed is not on the remote. What it needs is the window's to know (git is read for the folder of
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
    /// What was committed goes to the remote: the Changes panel's own push, with its guards (a branch that follows nothing is pushed, and follows it).
    Push,
    /// What was pushed has no pull request: the sheet of the Changes panel in which one is created (nothing is created before its own button).
    CreatePullRequest,
}

impl GitStep {
    /// The word on the button.
    pub fn label(self) -> &'static str {
        match self {
            GitStep::Commit => tr!("Commit"),
            GitStep::Push => tr!("Push"),
            GitStep::CreatePullRequest => tr!("Create pull request"),
        }
    }

    /// The name that a script presses the button by.
    pub fn probe(self) -> &'static str {
        match self {
            GitStep::Commit => "chat-git-commit",
            GitStep::Push => "chat-git-push",
            GitStep::CreatePullRequest => "chat-git-pr",
        }
    }

    /// What the button says when it is rested on: a title and a line more.
    fn tip(self) -> (&'static str, Option<&'static str>) {
        match self {
            GitStep::Commit => (tr!("Commit what the agent changed"), Some(tr!("Opens the commit box with its files in it"))),
            // The words of the Changes panel's own push (`ship_view`): what the first push does is said once, here.
            GitStep::Push => (tr!("Push to the remote"), Some(tr!("The first push sets what this branch follows"))),
            GitStep::CreatePullRequest => (tr!("Create a pull request from this branch"), Some(tr!("Opens the sheet to write it: nothing is created before you press Create"))),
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
    /// The branch follows a branch of the remote, and how far ahead and behind it it is.
    pub follows: bool,
    pub ahead: usize,
    pub behind: usize,
    /// The Changes panel's own guard of a push lets one through (`ship::push_row`: HEAD is on a branch with a commit, and a branch that follows
    /// something has something to send).
    pub pushable: bool,
    /// The branch has commits of its own beside its base.
    pub own_commits: bool,
    /// A first push has somewhere to go: GitHub was asked and did not say that the folder has no remote of its kind.
    pub remote: bool,
    /// A push that the line made is under way.
    pub pushing: bool,
    /// The Thread changed a file of this folder: the line is about what the agent did, so a Thread that did not has nothing to say of the branch.
    pub touched: bool,
    /// What GitHub said of a pull request for the branch.
    pub pr: PullRequest,
    /// Where a push of the branch goes (`origin/fix`), when the window knows: the remote that it follows and the branch's own name there.
    pub target: Option<String>,
}

/// What is known of the pull request of the branch.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PullRequest {
    /// GitHub was not asked yet.
    #[default]
    Unasked,
    /// GitHub says that the branch has none.
    Missing,
    /// It has one (open, merged or closed: the chip says which).
    Exists,
    /// GitHub could not be asked: no `gh`, not signed in, no remote of its kind, or it failed.
    Unusable,
}

/// What the line says: the step it offers and the words before the button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitBar {
    pub step: GitStep,
    pub words: String,
    /// The step is being done: the words say so and the button is not there to be pressed twice.
    pub busy: bool,
    /// Where a push goes, said on the pill of `Push` when it is rested on; none for the other steps.
    pub target: Option<String>,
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

/// The step that is waited for, or none. The one rule: a step is offered when the thing before it is done, so that nothing comes while
/// files wait to be committed, and a push is not offered to a branch that has fallen behind (git would refuse it, and the panel pulls first).
pub fn plan(facts: &GitFacts) -> Option<GitBar> {
    let bar = |step: GitStep, words: String| Some(GitBar { step, words, busy: false, target: facts.target.clone().filter(|_| step == GitStep::Push) });
    if facts.conflicted {
        return None;
    }
    if facts.uncommitted > 0 {
        return if facts.handed { None } else { bar(GitStep::Commit, tr!("Uncommitted").to_string()) };
    }
    // The line is about what the agent did here: a Thread that changed no file of the folder says nothing of the branch.
    if !facts.touched {
        return None;
    }
    if facts.pushing {
        return Some(GitBar { step: GitStep::Push, words: tr!("Pushing\u{2026}").to_string(), busy: true, target: None });
    }
    if facts.pushable && facts.behind == 0 {
        if facts.follows && facts.ahead > 0 {
            return bar(GitStep::Push, tr_n!(facts.ahead, "{shown} commit not pushed", "{shown} commits not pushed", shown = crate::diff::thousands(facts.ahead)));
        }
        // A pull request for the branch means GitHub has the branch already, and only the link to the local one is missing (the agent pushed it with a
        // plain `git push origin HEAD`): "not pushed yet" would be false, and the chip beside the line says the pull request. `remote` is true only once
        // GitHub has answered, so the answer about the pull request is in by then.
        if !facts.follows && facts.own_commits && facts.remote && facts.pr != PullRequest::Exists {
            return bar(GitStep::Push, tr!("Not pushed yet").to_string());
        }
    }
    // Pushed, with commits of its own, and GitHub says that there is no pull request for it.
    if facts.follows && facts.ahead == 0 && facts.own_commits && facts.pr == PullRequest::Missing {
        return bar(GitStep::CreatePullRequest, tr!("No pull request yet").to_string());
    }
    None
}

/// What the pills keep for the line: where to ask.
/// What a typed `/stage` or `/commit` asks of the window for the files of the Thread (`g4`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GitAsk {
    /// The files that the Thread changed are put in the next commit.
    Stage,
    /// The same, and the commit, with these words for its message (none: what the panel's commit box holds for the folder).
    Commit(String),
}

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
        self.terminal.read(cx).chat().map(|log| super::cursor::session_paths(&log.items, &super::govern::folder_of(&log.cwd))).unwrap_or_default()
    }

    /// What the window says of the folder now, for the places that look at it without drawing it (a script, a test).
    pub fn git_view_now(&self, cx: &App) -> GitView {
        self.pills.git.source.as_ref().map_or_else(GitView::default, |source| source(cx, self.pills.paths()))
    }

    /// The pill of the line: what is waited for and the one step after it, as ONE pill of the row (`foot_chips::pill`) that is lit and pressed as a whole, in the one ink that every pill has: Cursor's
    /// quick-action pill is one pressable with one label that fills as a whole (commands_keys/m08751: the pill is the button, it has no box of its own inside). The step was set in the full ink after the
    /// words in the quiet one, which made the pill two things; the pointer brings all of it up now, as it does every pill. While the step is under way the words stand alone in the frame and nothing
    /// is pressed. A press asks the window (`ChatEvent::GitBar`).
    pub(super) fn git_line(&self, bar: &GitBar, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let view = cx.entity().downgrade();
        let step = bar.step;
        let words = div().flex_none().whitespace_nowrap().child(SharedString::from(bar.words.clone()));
        if bar.busy {
            return named(super::foot_chips::pill_still(theme, words), || "chat-git-bar".to_string()).into_any_element();
        }
        let (title, hint) = step.tip();
        // A push says where it goes, so that a branch that follows another name is not taken to go into that one.
        let title = match (step, bar.target.as_deref()) {
            (GitStep::Push, Some(target)) => tr_f!("Push to {target}", target = target),
            _ => title.to_string(),
        };
        let verb = named(div().flex_none().whitespace_nowrap().child(step.label()), move || step.probe().to_string());
        let stop = self.stop_handle("chat-git-pill", cx);
        // What a reader hears is what the pill says: the words that are waited for and the step.
        let heard = SharedString::from(format!("{} {}", bar.words, step.label()).trim().to_string());
        let body = div().flex().items_center().gap(px(S3)).child(words).child(verb);
        let pill = super::foot_chips::pill(theme, "chat-git-pill", None, heard, body, false).tooltip(widgets::tip_rows_of(vec![(SharedString::from(title), None)], hint.map(SharedString::from), theme)).on_click(move |_: &ClickEvent, _, cx| {
            view.update(cx, |_, cx| cx.emit(ChatEvent::GitBar(step))).ok();
        });
        // A stop of the Tab key as the other pills of the row are, pressed by Enter and Space as by a click.
        let pill = crate::controls::key_stop(pill, &stop, "chat-git-pill", &theme);
        named(pill, || "chat-git-bar".to_string()).into_any_element()
    }
}

impl ChatView {
    /// The window says what it did for a step of git that was typed: in a note of the Thread's own kind, which is not a row of the agent's,
    /// quiet where it only tells and red where it was refused.
    pub fn put_note(&mut self, words: &str, bad: bool, cx: &mut Context<Self>) {
        self.terminal.update(cx, |terminal, cx| terminal.chat_put(Item::Note { text: words.to_string(), bad }, cx));
        self.sync(cx);
        self.list.update(cx, |list, cx| list.scroll_to_end(cx));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(uncommitted: usize) -> GitFacts {
        GitFacts { uncommitted, ..GitFacts::default() }
    }

    /// A branch that follows another and has `ahead` commits that it does not.
    fn ahead(ahead: usize) -> GitFacts {
        GitFacts { follows: true, ahead, pushable: ahead > 0, own_commits: true, remote: true, touched: true, ..GitFacts::default() }
    }

    /// A branch of its own that follows nothing yet.
    fn unpublished() -> GitFacts {
        GitFacts { pushable: true, own_commits: true, remote: true, touched: true, ..GitFacts::default() }
    }

    #[test]
    fn files_the_thread_changed_and_nobody_committed_are_offered_to_commit() {
        let bar = plan(&facts(3)).expect("a step");
        assert_eq!(bar.step, GitStep::Commit);
        assert_eq!(bar.words, "Uncommitted");
        assert!(!bar.busy);
        assert_eq!(GitStep::Commit.label(), "Commit");
        assert_eq!(GitStep::Commit.probe(), "chat-git-commit");
    }

    #[test]
    fn nothing_is_offered_where_there_is_nothing_to_commit_or_the_files_are_in_conflict_or_the_commit_was_handed_on() {
        assert_eq!(plan(&facts(0)), None, "committed or undone: the line is gone");
        assert_eq!(plan(&GitFacts { conflicted: true, ..facts(2) }), None, "files in conflict are for the person to settle");
        assert_eq!(plan(&GitFacts { handed: true, ..facts(2) }), None, "it never asks twice for the same files");
        assert_eq!(plan(&GitFacts { handed: true, uncommitted: 2, ..ahead(2) }), None, "and no Push comes after it while files still wait to be committed");
    }

    #[test]
    fn a_branch_that_is_ahead_of_what_it_follows_is_offered_a_push_that_says_how_many() {
        let one = plan(&ahead(1)).expect("a step");
        assert_eq!((one.step, one.words.as_str()), (GitStep::Push, "1 commit not pushed"));
        let many = plan(&ahead(1200)).expect("a step");
        assert_eq!(many.words, "1,200 commits not pushed", "a count has its thousands told apart, as every count of the window does");
        assert_eq!(GitStep::Push.label(), "Push");
        assert_eq!(GitStep::Push.probe(), "chat-git-push");
    }

    #[test]
    fn a_branch_of_its_own_that_follows_nothing_is_offered_its_first_push_where_there_is_a_remote_for_it() {
        let first = plan(&unpublished()).expect("a step");
        assert_eq!((first.step, first.words.as_str()), (GitStep::Push, "Not pushed yet"));
        assert_eq!(plan(&GitFacts { remote: false, ..unpublished() }), None, "no remote that GitHub knows of, or nothing heard yet: the first push waits");
        assert_eq!(plan(&GitFacts { own_commits: false, ..unpublished() }), None, "no commit of its own: the base is nobody's to push");
        assert_eq!(plan(&GitFacts { pr: PullRequest::Exists, ..unpublished() }), None, "GitHub has a pull request for it, so it is pushed and only unlinked: never `Not pushed yet`");
        let missing = plan(&GitFacts { pr: PullRequest::Missing, ..unpublished() }).expect("a step");
        assert_eq!(missing.words, "Not pushed yet", "and where GitHub says there is no pull request, the first push is still offered");
    }

    #[test]
    fn no_push_is_offered_where_the_panel_would_refuse_it_or_the_branch_has_fallen_behind() {
        assert_eq!(plan(&GitFacts { pushable: false, ..ahead(2) }), None, "the panel's own guard says no: detached head, no commit, nothing new");
        assert_eq!(plan(&GitFacts { behind: 1, ..ahead(2) }), None, "behind and ahead: git would refuse, and the panel pulls first");
        assert_eq!(plan(&GitFacts { ahead: 0, pushable: false, follows: true, ..GitFacts::default() }), None, "up to date: nothing to push");
    }

    #[test]
    fn while_a_push_is_under_way_the_line_says_so_and_has_no_button_to_press_twice() {
        let busy = plan(&GitFacts { pushing: true, ..ahead(1) }).expect("a line");
        assert!(busy.busy);
        assert_eq!(busy.words, "Pushing\u{2026}");
        assert_eq!(plan(&GitFacts { pushing: true, ..facts(2) }).map(|bar| bar.step), Some(GitStep::Commit), "files to commit come before it");
    }

    #[test]
    fn a_push_says_where_it_goes_and_no_other_step_says_anything_of_it() {
        let target = Some("origin/fix".to_string());
        let push = plan(&GitFacts { target: target.clone(), ..ahead(2) }).expect("a step");
        assert_eq!((push.step, push.target.as_deref()), (GitStep::Push, Some("origin/fix")));
        let first = plan(&GitFacts { target: target.clone(), ..unpublished() }).expect("a step");
        assert_eq!((first.step, first.target.as_deref()), (GitStep::Push, Some("origin/fix")), "the first push says it too, where it is known");
        assert_eq!(plan(&ahead(2)).map(|bar| bar.target), Some(None), "where the window does not know, the push says nothing of it");
        let commit = plan(&GitFacts { target: target.clone(), ..facts(2) }).expect("a step");
        assert_eq!((commit.step, commit.target), (GitStep::Commit, None), "a commit goes nowhere");
        let sheet = plan(&GitFacts { target, ..pushed() }).expect("a step");
        assert_eq!((sheet.step, sheet.target), (GitStep::CreatePullRequest, None), "nor does the sheet of a pull request");
    }

    /// A branch that is pushed (it follows, nothing ahead), with commits of its own, and GitHub says it has no pull request.
    fn pushed() -> GitFacts {
        GitFacts { follows: true, own_commits: true, remote: true, touched: true, pr: PullRequest::Missing, ..GitFacts::default() }
    }

    #[test]
    fn a_pushed_branch_that_has_no_pull_request_is_offered_the_sheet_to_make_one() {
        let bar = plan(&pushed()).expect("a step");
        assert_eq!((bar.step, bar.words.as_str(), bar.busy), (GitStep::CreatePullRequest, "No pull request yet", false));
        assert_eq!(GitStep::CreatePullRequest.label(), "Create pull request");
        assert_eq!(GitStep::CreatePullRequest.probe(), "chat-git-pr");
    }

    #[test]
    fn no_pull_request_is_offered_where_one_exists_or_cannot_be_asked_for_or_the_branch_is_not_pushed_or_has_nothing_of_its_own() {
        assert_eq!(plan(&GitFacts { pr: PullRequest::Exists, ..pushed() }), None, "one exists: the chip says how it stands");
        assert_eq!(plan(&GitFacts { pr: PullRequest::Unusable, ..pushed() }), None, "no gh, not signed in, no GitHub remote: not offered");
        assert_eq!(plan(&GitFacts { pr: PullRequest::Unasked, ..pushed() }), None, "GitHub has not said yet");
        assert_eq!(plan(&GitFacts { follows: false, ..pushed() }), None, "not pushed: GitHub does not know the branch");
        assert_eq!(plan(&GitFacts { own_commits: false, ..pushed() }), None, "the base itself, or a branch with nothing new on it");
        assert_eq!(plan(&GitFacts { ahead: 2, pushable: true, ..pushed() }).map(|bar| bar.step), Some(GitStep::Push), "commits that are not pushed come first");
        assert_eq!(plan(&GitFacts { uncommitted: 1, ..pushed() }).map(|bar| bar.step), Some(GitStep::Commit), "so do files that are not committed");
    }

    #[test]
    fn a_thread_that_changed_no_file_of_the_folder_has_nothing_to_say_of_its_branch() {
        assert_eq!(plan(&GitFacts { touched: false, ..pushed() }), None);
        assert_eq!(plan(&GitFacts { touched: false, ..ahead(2) }), None);
        assert_eq!(plan(&GitFacts { touched: false, ..unpublished() }), None);
        assert_eq!(plan(&GitFacts { touched: false, ..facts(2) }).map(|bar| bar.step), Some(GitStep::Commit), "files that wait are the Thread's by their being asked for");
    }
}
