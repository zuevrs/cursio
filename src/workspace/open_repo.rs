//! `Open repository...` (b873): a repository brought to this Mac by its address, and opened as a Project when it is here.
//!
//! Two questions in the palette, one at a time. The address first (`gitops::clone::address` reads it whole, or says what is wrong with it where
//! the question was, and the question is asked again with what was typed). Then the folder: named for the repository, under the folder where the
//! person keeps projects (`default_parent`), and never one that is there already. Then a line at the foot of the window says how far the clone
//! has got, in git's own steps said calmly, and has a button that stops it (`notice::Action::CancelClone`); the Project opens when the clone ends.
//! A clone that fails or is stopped leaves nothing behind, and says why in one line. The clone itself, and all of what it refuses, is
//! `gitops::clone`: this file only asks, shows and opens.
//!
//! It is this Mac's: a window of another Computer has no such command.

use super::*;
use crate::gitops::clone::{self, Address, Cancel, Cloned, Limits};
use crate::{gitops, worktree};
use crate::palette::{Ask, Palette};
use futures::StreamExt as _;

/// Which question an answer of the palette is for.
pub(super) const ADDRESS: &str = "open-repository-address";
pub(super) const FOLDER: &str = "open-repository-folder";

const ADDRESS_HINT: &str = tr_const!("Which git repository? Its address (https://github.com/owner/repo) or owner/repo");
const FOLDER_HINT: &str = tr_const!("Where should it go? A folder that is not there yet is made for it");

/// What the window keeps of a clone that is going on: one at a time.
#[derive(Default)]
pub(super) struct State {
    running: Option<Running>,
}

impl State {
    /// The switch of the clone that is going on, for a test that stops it from another thread.
    #[cfg(test)]
    #[cfg(unix)]
    pub(super) fn cancel(&self) -> Option<Cancel> {
        self.running.as_ref().map(|running| running.cancel.clone())
    }

    /// Whether a clone is going on.
    #[cfg(test)]
    #[cfg(unix)]
    pub(super) fn is_running(&self) -> bool {
        self.running.is_some()
    }
}

struct Running {
    cancel: Cancel,
    /// What the line calls the repository: `owner/repo`, or its name.
    shown: String,
    /// The last of git's steps that was said (`clone::calm`), so that the line can be put again as it was.
    said: Option<String>,
}

impl Drop for Running {
    /// A window that goes away with a clone going on stops it, so that the half of a folder is taken away by the clone itself.
    fn drop(&mut self) {
        self.cancel.stop();
    }
}

/// What the question of the folder carries back: the address as it was typed (it is read again, and cannot have changed).
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub(super) struct Carried {
    pub(super) address: String,
}

/// What the clone's thread tells the window.
pub(super) enum Progress {
    Said(String),
    Done(Result<Cloned, gitops::Error>),
}

/// The line while a clone goes on: what is cloned and, once git has said, how far.
fn cloning_words(shown: &str, said: Option<&str>) -> String {
    match said {
        Some(said) => tr_f!("Cloning {shown}\u{2026} {said}", shown = shown, said = said),
        None => tr_f!("Cloning {shown}\u{2026}", shown = shown),
    }
}

/// The line when a clone did not end: what it was and why, in one line.
fn failed_words(shown: &str, error: &gitops::Error) -> String {
    crate::graphemes::head(&tr_f!("{shown} did not open: {}", clone::why(error, shown), shown = shown), 200).to_string()
}

/// The folder that a repository is put in when the person does not say: where they keep projects. The first folder that the settings name for
/// finding projects (`project_roots`) that is there; else the folder that holds most of the projects they work in, as long as it is a folder
/// of their own (not the home folder itself); else the folder that holds a worktree folder they have named (`worktree_dir`), on the same
/// terms; else `Projects` in the home folder, which the clone makes when it is not there.
pub(super) fn default_parent(roots: &[PathBuf], projects: &[PathBuf], worktrees: Option<&Path>, home: Option<&Path>) -> PathBuf {
    // A folder is asked of its disk for a blink (`stuck_disk`): one that does not answer is not known to be there, and the next place is looked at.
    let is_there = |folder: &Path| crate::stuck_disk::is_dir_in("clone", folder).unwrap_or(false);
    if let Some(root) = roots.iter().find(|root| is_there(root)) {
        return root.clone();
    }
    let own = |folder: &Path| home.is_some_and(|home| folder.starts_with(home) && folder != home) && is_there(folder);
    let mut counts: Vec<(PathBuf, usize)> = Vec::new();
    for project in projects {
        let Some(parent) = project.parent().filter(|parent| own(parent)) else { continue };
        match counts.iter_mut().find(|(seen, _)| seen == parent) {
            Some((_, count)) => *count += 1,
            None => counts.push((parent.to_path_buf(), 1)),
        }
    }
    // The most, and of those the one that was worked in latest (the list begins with it).
    let most = counts.iter().map(|(_, count)| *count).max();
    if let Some((parent, _)) = counts.iter().find(|(_, count)| Some(*count) == most) {
        return parent.clone();
    }
    if let Some(parent) = worktrees.and_then(Path::parent).filter(|parent| own(parent)) {
        return parent.to_path_buf();
    }
    home.map_or_else(|| PathBuf::from("Projects"), |home| home.join("Projects"))
}

/// The folder that was typed for the clone, whole: nothing typed is the default (`parent` and the repository's `name`); a name alone goes under
/// `parent`; `~` is the home folder; anything else has to be a whole path. A folder is named and never walked to (`..`), and has no line break
/// or other control character in it.
pub(super) fn folder_for(typed: &str, name: &str, parent: &Path, home: Option<&Path>) -> Result<PathBuf, String> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Ok(parent.join(name));
    }
    if typed.chars().any(|ch| ch.is_control() || crate::graphemes::is_unseen(ch)) {
        return Err(tr!("A folder has no line break or hidden mark in its name").to_string());
    }
    let path = if typed.contains('/') || typed.starts_with('~') {
        PathBuf::from(worktree::expand(typed, home))
    } else {
        parent.join(typed)
    };
    if !path.is_absolute() {
        return Err(tr!("Give the whole path of the folder, or begin it with ~/").to_string());
    }
    if path.components().any(|part| matches!(part, std::path::Component::ParentDir | std::path::Component::CurDir)) {
        return Err(tr!("A folder is named, not walked to: take the .. or the . out of it").to_string());
    }
    if path.parent().is_none() {
        return Err(tr!("That is the whole disk: give a folder of its own").to_string());
    }
    Ok(path.components().collect())
}

impl Workspace {
    /// The command: asks which repository, unless a clone is going on (it is said, and its line is put up again if something took its place).
    pub(super) fn open_repository(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        if let Some(running) = &self.open_repo.running {
            let words = cloning_words(&running.shown, running.said.as_deref());
            let action = notice::Action::CancelClone(running.cancel.clone());
            if !self.notices.shown().is_some_and(|line| line.action.as_ref() == Some(&action)) {
                self.notice_asking(words, action, window, cx);
            }
            return;
        }
        self.ask_address(String::new(), tr!(ADDRESS_HINT).to_string(), window, cx);
    }

    fn ask_address(&mut self, preset: String, hint: String, window: &mut Window, cx: &mut Context<Self>) {
        let ask = Ask { what: ADDRESS, state: String::new(), hint, preset };
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::asking(ask, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    fn ask_folder(&mut self, carried: &Carried, preset: String, hint: String, window: &mut Window, cx: &mut Context<Self>) {
        let ask = Ask { what: FOLDER, state: serde_json::to_string(carried).unwrap_or_default(), hint, preset };
        let theme = self.theme;
        let palette = cx.new(|cx| Palette::asking(ask, theme, window, cx));
        self.show_palette(palette, window, cx);
    }

    /// The folder a repository goes in when none is said, from what this window knows of where its person keeps projects.
    pub(super) fn repository_parent(&self) -> PathBuf {
        let home = crate::procinfo::home();
        let roots: Vec<PathBuf> = self.config.project_roots.iter().filter_map(|named| projects::expand_root(named, home.as_deref())).collect();
        let known = self.listed_projects();
        let worktrees = self.config.worktree_dir.as_deref().and_then(|dir| worktree::resolve_dir(dir, home.as_deref()).ok());
        default_parent(&roots, &known, worktrees.as_deref(), home.as_deref())
    }

    /// An answer of the palette that was one of this window's questions: whether it was.
    pub(super) fn open_repo_answered(&mut self, what: &str, state: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match what {
            ADDRESS => self.address_answered(text, window, cx),
            FOLDER => self.folder_answered(state, text, window, cx),
            _ => return false,
        }
        true
    }

    fn address_answered(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let found = match clone::address(text) {
            Ok(found) => found,
            // Asked again, with what was typed and what is wrong with it said where the question was.
            Err(why) => {
                self.ask_address(text.trim().to_string(), tr_f!("{why}. Type it again", why = why), window, cx);
                return;
            }
        };
        let parent = self.repository_parent();
        let preset = projects::shown(&parent.join(&found.name), crate::procinfo::home().as_deref());
        self.ask_folder(&Carried { address: text.trim().to_string() }, preset, tr!(FOLDER_HINT).to_string(), window, cx);
    }

    fn folder_answered(&mut self, state: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(carried) = serde_json::from_str::<Carried>(state) else { return };
        let Ok(found) = clone::address(&carried.address) else { return };
        let home = crate::procinfo::home();
        let typed = text.trim().to_string();
        let dest = match folder_for(&typed, &found.name, &self.repository_parent(), home.as_deref()) {
            Ok(dest) => dest,
            Err(why) => {
                self.ask_folder(&carried, typed, tr_f!("{why}. Type it again", why = why), window, cx);
                return;
            }
        };
        // A folder that is there is never written over, and an empty one is not taken either: it is asked again, with the reason.
        // A disk that does not answer has not said that it is there: the clone meets it if it is, and says so.
        let asked = dest.clone();
        if crate::stuck_disk::looked_in("clone", &dest, move || asked.symlink_metadata().is_ok()).unwrap_or(false) {
            let hint = tr_f!("{} is there already. A clone is never written over a folder: give one that is not there.", projects::shown(&dest, home.as_deref()));
            self.ask_folder(&carried, projects::shown(&dest, home.as_deref()), hint, window, cx);
            return;
        }
        self.start_clone(found, dest, window, cx);
    }

    /// The clone runs away from the window's thread (the way in is chosen there too: `gh` is asked whether it is signed in), and tells what it
    /// is doing as it goes; the line at the foot of the window shows the last of it, and its button stops the clone.
    fn start_clone(&mut self, found: Address, dest: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let shown = found.shown().to_string();
        let cancel = Cancel::default();
        self.open_repo.running = Some(Running { cancel: cancel.clone(), shown: shown.clone(), said: None });
        self.notice_asking(cloning_words(&shown, None), notice::Action::CancelClone(cancel.clone()), window, cx);
        let (tx, mut rx) = futures::channel::mpsc::unbounded::<Progress>();
        let (stop, folder) = (cancel.clone(), dest);
        cx.background_executor()
            .spawn(async move {
                let source = clone::Source::for_address(&found, clone::gh_signed_in);
                let told = tx.clone();
                let done = clone::clone(&source, &folder, Limits::USUAL, &stop, &mut |words| {
                    let _ = told.unbounded_send(Progress::Said(words.to_string()));
                });
                let _ = tx.unbounded_send(Progress::Done(done));
            })
            .detach();
        cx.spawn_in(window, async move |this, cx| {
            let mut ended = false;
            while let Some(progress) = rx.next().await {
                ended = matches!(progress, Progress::Done(_));
                if this.update_in(cx, |this, window, cx| this.clone_went(&cancel, &shown, progress, window, cx)).is_err() || ended {
                    break;
                }
            }
            // The thread went without saying how it ended: the window is not left waiting for it.
            if !ended {
                let lost = gitops::Error::Failed { code: None, output: "the clone stopped without saying why".to_string() };
                let _ = this.update_in(cx, |this, window, cx| this.clone_went(&cancel, &shown, Progress::Done(Err(lost)), window, cx));
            }
        })
        .detach();
    }

    /// What the clone said, or how it ended.
    pub(super) fn clone_went(&mut self, cancel: &Cancel, shown: &str, progress: Progress, window: &mut Window, cx: &mut Context<Self>) {
        let action = notice::Action::CancelClone(cancel.clone());
        match progress {
            Progress::Said(words) => {
                if let Some(running) = self.open_repo.running.as_mut().filter(|running| running.cancel == *cancel) {
                    running.said = Some(words.clone());
                }
                // The line is changed where it stands while it is still the clone's: one that was put away, or taken over by other words, is
                // not brought back by each step.
                if self.notices.refresh(&action, &cloning_words(shown, Some(&words))) {
                    cx.notify();
                }
            }
            Progress::Done(result) => {
                self.open_repo.running = None;
                self.notices.withdraw(&action);
                match result {
                    Ok(cloned) => {
                        let home = crate::procinfo::home();
                        let where_to = projects::shown(&cloned.path, home.as_deref());
                        self.open_folder_chosen(cloned.path, window, cx);
                        self.notice(tr_f!("Cloned {shown} into {where_to}", shown = shown, where_to = where_to), false, cx);
                    }
                    Err(gitops::Error::Cancelled) => self.notice(tr_f!("Stopped cloning {shown}. Nothing of it was kept.", shown = shown), false, cx),
                    Err(error) => self.notice(failed_words(shown, &error), true, cx),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tree of folders of the test's own under the temp folder (the temp folder of a Mac is a link, so it is told as the system tells it).
    fn tree(name: &str, folders: &[&str]) -> PathBuf {
        let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap_or_else(|_| std::env::temp_dir()).join(format!("cursio-open-repo-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        for folder in folders {
            std::fs::create_dir_all(base.join(folder)).unwrap();
        }
        base
    }

    #[test]
    fn the_folder_for_a_repository_is_where_the_person_keeps_projects_by_the_first_that_says_so() {
        let base = tree("parent", &["home/code", "home/dev/a", "home/dev/b", "home/other/c", "home/x/a", "home/y/b", "home/Work/.wt"]);
        let home = base.join("home");
        let at = |path: &str| home.join(path);
        // The settings name it: the first that is there.
        assert_eq!(default_parent(&[at("nope"), at("code")], &[at("dev/a")], None, Some(&home)), at("code"));
        // Else the folder that holds most of the projects that are worked in.
        assert_eq!(default_parent(&[], &[at("dev/a"), at("other/c"), at("dev/b")], None, Some(&home)), at("dev"));
        // Of folders that hold as many, the one that was worked in latest (the list begins with it).
        assert_eq!(default_parent(&[], &[at("y/b"), at("x/a")], None, Some(&home)), at("y"));
        // A project that is in the home folder itself says nothing of where projects are kept, and nor does one outside it.
        let outside = base.join("outside/p");
        std::fs::create_dir_all(&outside).unwrap();
        assert_eq!(default_parent(&[], &[home.join("loose"), outside.clone()], None, Some(&home)), at("Projects"));
        // Else the folder that holds the folder of worktrees that they named, when that is a folder of their own.
        assert_eq!(default_parent(&[], &[], Some(&at("Work/.wt")), Some(&home)), at("Work"));
        assert_eq!(default_parent(&[], &[], Some(&at(".cursio-wt")), Some(&home)), at("Projects"), "its folder is the home folder: no");
        // Else `Projects`, which is made when it is not there; and with no home at all, a name that the clone puts where the program is.
        assert_eq!(default_parent(&[], &[], None, Some(&home)), at("Projects"));
        assert_eq!(default_parent(&[], &[], None, None), PathBuf::from("Projects"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn the_folder_that_was_typed_is_a_whole_folder_that_is_named_and_not_walked_to() {
        // A path from the root is a whole path on Windows only under a drive: `whole` is the folder as the system spells it, and `slashed` is how a person
        // there types it, with `/` between the names, as a person on a Unix does.
        let whole = |text: &str| PathBuf::from(crate::testkit::whole(text));
        let slashed = |text: &str| crate::testkit::whole(text).replace('\\', "/");
        let (parent, home) = (whole("/h/Projects"), whole("/h"));
        let folder = |typed: &str| folder_for(typed, "repo", &parent, Some(&home));
        assert_eq!(folder(""), Ok(whole("/h/Projects/repo")), "nothing typed is the folder that was offered");
        assert_eq!(folder("   "), Ok(whole("/h/Projects/repo")));
        assert_eq!(folder("mine"), Ok(whole("/h/Projects/mine")), "a name alone goes where projects are kept");
        assert_eq!(folder("~/Code/x"), Ok(whole("/h/Code/x")));
        assert_eq!(folder("~"), Ok(whole("/h")), "it is a folder that is there: it is refused where that is looked at");
        assert_eq!(folder(&slashed("/srv/git/x")), Ok(whole("/srv/git/x")));
        assert_eq!(folder(&slashed("/srv//git/./x/")), Ok(whole("/srv/git/x")), "spelled once");
        for bad in ["rel/x", "./x", "../x", "~other/x", "/a/../b", "/a/b/..", "..", "/", "x\ny", "/a/b\u{202e}c", "/a/\u{0}"] {
            let bad = if bad.starts_with('/') { slashed(bad) } else { bad.to_string() };
            assert!(folder(&bad).is_err(), "{bad:?} was taken: {:?}", folder(&bad));
        }
        assert!(folder("../x").unwrap_err().contains("whole path"));
        assert!(folder(&slashed("/a/../b")).unwrap_err().contains("not walked to"));
    }

    #[test]
    fn the_lines_say_what_is_cloned_how_far_it_is_and_why_it_failed_in_one_line() {
        assert_eq!(cloning_words("owner/repo", None), "Cloning owner/repo\u{2026}");
        assert_eq!(cloning_words("owner/repo", Some("downloading 42%")), "Cloning owner/repo\u{2026} downloading 42%");
        let words = failed_words("owner/repo", &gitops::Error::GhNotSignedIn);
        assert!(words.starts_with("owner/repo did not open: ") && words.contains("gh auth login") && !words.contains('\n'), "{words}");
        let long = failed_words("o/r", &gitops::Error::Failed { code: Some(1), output: "x".repeat(1000) });
        assert!(long.chars().count() <= 200, "a line is a line");
    }

    #[test]
    fn a_folder_that_does_not_answer_is_not_the_one_a_repository_is_put_in_and_holds_no_press() {
        use crate::testkit::stuck_disk::{hold_out, until_back};
        let base = tree("parent-stuck", &["home/code", "home/dev/a"]);
        let home = base.join("home");
        let (code, project) = (home.join("code"), home.join("dev/a"));
        assert_eq!(default_parent(std::slice::from_ref(&code), std::slice::from_ref(&project), None, Some(&home)), code, "the disk answers: the first folder of the settings that is there");
        // The folder that holds the folders of the settings and of the projects stops answering.
        let place = crate::stuck_disk::place_of("clone", &home);
        let release = hold_out(&place);
        let began = std::time::Instant::now();
        assert_eq!(default_parent(std::slice::from_ref(&code), std::slice::from_ref(&project), None, Some(&home)), home.join("Projects"), "a folder that has not answered is not known to be there");
        assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_millis(500)), "the press was held by a disk that does not answer");
        release.send(()).unwrap();
        until_back(&place);
        assert_eq!(default_parent(std::slice::from_ref(&code), &[project], None, Some(&home)), code, "and once it has answered the folder is the one");
        let _ = std::fs::remove_dir_all(&base);
    }
}
