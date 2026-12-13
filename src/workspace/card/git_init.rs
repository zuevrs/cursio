//! A folder that is in no git repository, and the button that starts one (b3402). The Changes panel said `Not in a git repository` and the words that start one, and left the person to
//! a terminal; now it has a button. The button asks first, as the window does for what is hard to take back (`confirm::Confirm`: the same press again, once the question could be
//! read), though `git init` only makes a `.git` folder in the folder that is shown and takes nothing away.
//!
//! It is for a folder of THIS computer that is in no repository and is neither the home folder nor the top of a disk (a repository there would take in every file the person has, and
//! the prompt of each shell would read them all). A folder of another computer is out of reach of a process of this window, and for these places the words say what to run.

use super::ship_view::{empty_changes, no_git_words};
use super::*;
use crate::workspace::confirm::{self, Confirm};
use gpui_kit::AnyElement;

/// The button, and what it says once it has asked.
const BUTTON: &str = tr_const!("Start a git repository");
const BUTTON_ASKED: &str = tr_const!("Sure? Start it here");
/// The line under the title while the button is there to be pressed: Undo works without a repository, and this is what the repository adds.
const LINE: &str = tr_const!("Undo works without it. Start one to review and commit what changes here");
/// The line under the title of the home folder and the top of a disk: they are no project, so no repository is offered there (`offered`) and nobody is told to start one.
const NOT_A_PROJECT: &str = tr_const!("Undo works without it. Open a project folder to review and commit");
/// What the panel says while `git init` runs, and when it did not work.
const WORKING: &str = tr_const!("Starting a git repository\u{2026}");
const FAILED: &str = tr_const!("The git repository did not start");
/// What the line under that says of a folder that was taken away while the panel was open.
const GONE: &str = tr_const!("The folder is not there any more");

/// Whether a folder is offered a repository of its own. Another computer's folder (`machine`) is out of reach of a process of this window; the home folder holds the files of
/// many projects and the top of a disk those of a whole computer, and a repository over either is not what anyone means.
pub(super) fn offered(machine: Option<&str>, root: &Path, home: Option<&Path>) -> bool {
    machine.is_none() && root.parent().is_some() && home != Some(root)
}

/// What a press of the button did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Outcome {
    /// It asked: the button says so, and waits for the same press again.
    Asked,
    /// It was the answer: `git init` runs.
    Start,
}

/// What the button keeps: the question it asked, the start that is going on, and what git said of the last one that failed.
#[derive(Default)]
pub(super) struct State {
    /// The folder that was asked about, and when: the same press again, once the question could be read, answers it.
    asking: Confirm<PathBuf>,
    /// Puts the question away when it has waited long enough, and has the window drawn without it.
    expiry: Option<Task<()>>,
    /// The start that is going on, with the folder it is for.
    working: Option<(PathBuf, Task<()>)>,
    /// A start that git refused, with the folder it was for and the error.
    failed: Option<(PathBuf, gitops::Error)>,
}

impl State {
    /// A press of the button of `root` at `now`; `repeated` is the second click of a double click, which answers nothing.
    pub(super) fn press(&mut self, root: &Path, now: Instant, repeated: bool) -> Outcome {
        if self.asking.press(root.to_path_buf(), now, repeated) { Outcome::Start } else { Outcome::Asked }
    }

    /// Whether the question stands for this folder.
    pub(super) fn asked(&self, root: &Path) -> bool {
        self.asking.asked().is_some_and(|asked| asked == root)
    }

    /// Whether `git init` is running for this folder.
    pub(super) fn working(&self, root: &Path) -> bool {
        self.working.as_ref().is_some_and(|(at, _)| at == root)
    }

    /// Whether the last start in this folder was refused, and what git said.
    pub(super) fn failed(&self, root: &Path) -> Option<&gitops::Error> {
        self.failed.as_ref().filter(|(at, _)| at == root).map(|(_, error)| error)
    }

    /// What a script is told of the button of a folder: `failed`, `working`, `asked`, or `ready` where it waits for a first press.
    pub(super) fn word(&self, root: &Path) -> &'static str {
        if self.failed(root).is_some() {
            "failed"
        } else if self.working(root) {
            "working"
        } else if self.asked(root) {
            "asked"
        } else {
            "ready"
        }
    }

    /// The question is as old as it would be after `by` (a test does not wait for a person to read it).
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn age_for_test(&mut self, by: Duration) {
        self.asking.age_for_test(by);
    }
}

impl Workspace {
    /// Whether the Changes of this folder offer the button; the places that do not say the words only, which say what to run.
    pub(super) fn init_offered(&self, tree: &files::Tree) -> bool {
        offered(self.machine.as_deref(), tree.root(), crate::procinfo::home().as_deref())
    }

    /// The line under the title of a folder that is offered the button: what a repository adds, or, once the button has asked, where it would be started.
    pub(super) fn init_line(&self, root: &Path) -> String {
        if self.files.card.git_init.asked(root) {
            let folder = root.file_name().map_or_else(|| root.display().to_string(), |name| name.to_string_lossy().into_owned());
            tr_f!("A git repository will start in {folder}", folder = folder)
        } else {
            tr!(LINE).to_string()
        }
    }

    /// What the Changes panel says when there is nothing to list: a repository with nothing changed says which branch it is on, and a folder with no repository is
    /// `changes_without_repository`.
    pub(in crate::workspace) fn changes_nothing(&self, tree: &files::Tree, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        if self.in_repository(tree) {
            empty_changes(true, tree.branch(), theme).into_any_element()
        } else {
            self.changes_without_repository(tree, theme, cx)
        }
    }

    /// What the Changes panel shows for a folder that is in no repository: the title and a line, and, where one can be started, the button.
    pub(in crate::workspace) fn changes_without_repository(&self, tree: &files::Tree, theme: Theme, cx: &mut Context<Self>) -> AnyElement {
        let root = tree.root().to_path_buf();
        let state = &self.files.card.git_init;
        // A folder that is not there any more is in no repository too, and a button that starts one would start it in nothing: the panel says that the folder is gone and
        // offers the way to another project.
        if tree.root_shut() == Some(std::io::ErrorKind::NotFound) {
            return state_block(Phase::Empty, Room::Panel, tr!(FOLDER_GONE), &theme)
                .icon(assets::FOLDER)
                .action("changes-go-to-project", tr!(GO_TO_PROJECT), cx.listener(|this, _: &ClickEvent, window, cx| this.open_projects(window, cx)))
                .named("state-changes-gone")
                .into_any_element();
        }
        if !self.init_offered(tree) {
            let block = empty_changes(false, None, theme);
            // Another computer's folder is told what to run there; this Mac's home folder and the top of a disk are told to open a project.
            return if self.machine.is_none() { block.hint(tr!(NOT_A_PROJECT)) } else { block }.into_any_element();
        }
        if state.working(&root) {
            return state_block(Phase::Loading, Room::Panel, tr!(WORKING), &theme).named("state-changes-init-working").into_any_element();
        }
        if let Some(error) = state.failed(&root) {
            let (title, why) = match error {
                gitops::Error::NoGit => {
                    let (title, line) = no_git_words(None);
                    (title, Why::plain(line))
                }
                gitops::Error::NotARepo => (tr!(FAILED).to_string(), Why::plain(tr!(GONE))),
                other => (
                    tr!(FAILED).to_string(),
                    match other.output() {
                        Some(said) => Why::said(said, SharedString::from(self.config.font.family.clone())),
                        None => Why::plain(other.to_string()),
                    },
                ),
            };
            let again = Way::retry("changes-git-init-again", cx.listener(move |this, _: &ClickEvent, _, cx| this.git_init_start(root.clone(), cx)));
            return StateBlock::failed(Room::Panel, title, why, again, &theme).named("state-changes-init-failed").into_any_element();
        }
        let label = if state.asked(&root) { tr!(BUTTON_ASKED) } else { tr!(BUTTON) };
        let line = self.init_line(&root);
        let press = cx.listener(move |this, event: &ClickEvent, _, cx| this.git_init_press(root.clone(), event.click_count() > 1, cx));
        empty_changes(false, None, theme).hint(line).action("changes-git-init", label, press).into_any_element()
    }

    /// A press of the button: the first asks, the same press again once the question could be read starts the repository.
    pub(super) fn git_init_press(&mut self, root: PathBuf, repeated: bool, cx: &mut Context<Self>) {
        if self.files.card.git_init.working.is_some() {
            return;
        }
        match self.files.card.git_init.press(&root, Instant::now(), repeated) {
            Outcome::Start => self.git_init_start(root, cx),
            Outcome::Asked => {
                // A question that is not answered goes away by itself: the window is drawn again when it does.
                self.files.card.git_init.expiry = Some(cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(confirm::KEPT_FOR + Duration::from_millis(50)).await;
                    let _ = this.update(cx, |this, cx| {
                        this.files.card.git_init.asking.expire(Instant::now());
                        cx.notify();
                    });
                }));
                cx.notify();
            }
        }
    }

    /// `git init` runs in `root`, out of the way of the window; what it said is `git_init_done`.
    pub(super) fn git_init_start(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        let state = &mut self.files.card.git_init;
        if state.working.is_some() {
            return;
        }
        state.asking.forget();
        state.failed = None;
        let at = root.clone();
        state.working = Some((
            root,
            cx.spawn(async move |this, cx| {
                let there = at.clone();
                let said = cx.background_executor().spawn(async move { gitops::init(&there) }).await;
                let _ = this.update(cx, |this, cx| this.git_init_done(at, said, cx));
            }),
        ));
        cx.notify();
    }

    /// `git init` is over. A repository that was made is read at once, so that the panel shows what it holds and not the words of the folder that had none; one that was refused
    /// says why, with the button that asks git again.
    pub(super) fn git_init_done(&mut self, root: PathBuf, said: Result<(), gitops::Error>, cx: &mut Context<Self>) {
        self.files.card.git_init.working = None;
        match said {
            Ok(()) => {
                self.files.card.git_init.failed = None;
                let ship = &mut self.files.card.ship;
                ship.trouble = None;
                ship.failed_at = None;
                ship.stale = true;
                self.card_woken(cx);
                self.card_follow(cx);
            }
            Err(error) => self.files.card.git_init.failed = Some((root, error)),
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(start: Instant, millis: u64) -> Instant {
        start + Duration::from_millis(millis)
    }

    #[test]
    fn a_folder_of_this_computer_is_offered_a_repository_and_the_home_folder_the_top_of_a_disk_and_another_computer_are_not() {
        let home = Path::new("/Users/someone");
        assert!(offered(None, Path::new("/Users/someone/project"), Some(home)));
        assert!(offered(None, Path::new("/Users/someone/project"), None));
        assert!(!offered(None, home, Some(home)), "the home folder is not one project");
        assert!(!offered(None, Path::new("/"), Some(home)), "the top of a disk is not a folder to start one in");
        assert!(offered(None, Path::new("/Users/someone2"), Some(home)), "a folder that only begins like the home folder is another");
        assert!(!offered(Some("build box"), Path::new("/srv/project"), Some(home)), "a process of this window cannot start one on another computer");
    }

    #[test]
    fn the_first_press_asks_and_the_same_press_after_the_pause_starts_it() {
        let (mut state, folder, start) = (State::default(), Path::new("/work/notes"), Instant::now());
        assert_eq!(state.press(folder, start, false), Outcome::Asked);
        assert!(state.asked(folder));
        assert_eq!(state.press(folder, at(start, 100), false), Outcome::Asked, "a press at once is the same gesture, not an answer");
        assert_eq!(state.press(folder, at(start, 1500), false), Outcome::Start, "a press after the question could be read is the answer");
        assert!(!state.asked(folder), "the question is answered");
    }

    #[test]
    fn a_double_click_and_another_folder_are_no_answer() {
        let (mut state, folder, start) = (State::default(), Path::new("/work/notes"), Instant::now());
        assert_eq!(state.press(folder, start, false), Outcome::Asked);
        assert_eq!(state.press(folder, at(start, 2000), true), Outcome::Asked, "the second click of a double click answers nothing");
        let other = Path::new("/work/other");
        assert_eq!(state.press(other, at(start, 4000), false), Outcome::Asked, "the question was of the other folder");
        assert!(state.asked(other) && !state.asked(folder));
    }
}
