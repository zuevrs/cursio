//! What each project of the list (the palette, the project that a click goes to) says of itself: the tab that is in it, what kind it is and the branch it is on. The tab is found by asking where the panes are
//! (their folders may be copies of the project, which is known by reading what git keeps for the copies), and the kind and the branch by looking in the folder, and each of the folders may lie on a mount that does
//! not answer. So the window's thread asks none of them: the panes are written down here as plain facts, and the disk is asked about each project once, on a thread of its own, and waited for a blink
//! (`stuck_disk`). A project whose folder has not answered has what was told of it before, and the tab that a pane is in by its folder as it is spelled; the next opening of the list asks again.

use super::*;
use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

/// Where a pane stands: the project it was found to be in (its root, what kind it is, the branch it is on), and the folder its program is in.
#[derive(Clone, Debug)]
pub(super) struct Stand {
    project: Option<(PathBuf, projects::Kind, Option<String>)>,
    cwd: Option<PathBuf>,
}

/// Where the panes of a tab stand: the one that has the keyboard and the floating ones.
#[derive(Clone, Debug)]
pub(super) struct TabStands {
    at: usize,
    front: Option<Stand>,
    floats: Vec<Stand>,
}

/// What a project says of itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Row {
    /// The tab that has a pane in the project, from the one in front on.
    pub open: Option<usize>,
    pub kind: projects::Kind,
    pub branch: Option<String>,
}

/// The most roots whose kind and branch are kept: a list of projects is a few dozen, and when the notes are full they begin again.
const NOTED_MOST: usize = 512;

/// The kind and the branch of each project that the disk has said something of.
type Notes = HashMap<PathBuf, (projects::Kind, Option<String>)>;

/// What the disk said of each project the last time it said anything: what kind it is and the branch it is on.
fn noted() -> MutexGuard<'static, Notes> {
    static NOTES: OnceLock<Mutex<Notes>> = OnceLock::new();
    NOTES.get_or_init(Mutex::default).lock().unwrap_or_else(PoisonError::into_inner)
}

/// The tab that has a pane in `root`, from the first of `order` on: one whose pane in front is in it before one that has another pane there. A pane is in the project when its project is, or when its folder is
/// inside the project or inside a live or archived copy of it; `by_disk` false takes the folders as they are spelled, which is what is left when the disk does not answer.
fn tab_among(root: &Path, order: &[TabStands], by_disk: bool) -> Option<usize> {
    // The copies of the project are read from the disk once for the pass, and only if a pane is outside it: many panes in a folder cost one read of it.
    let copies = std::cell::LazyCell::new(|| projects::CopyNames::new(root));
    let inside = |stand: &Stand| {
        stand.project.as_ref().is_some_and(|(found, ..)| if by_disk { projects::same_folder(found, root) } else { found == root })
            || stand.cwd.as_deref().is_some_and(|cwd| if by_disk { copies.holds(cwd) } else { crate::os_fs::is_within(cwd, root) })
    };
    order
        .iter()
        .find(|tab| tab.front.as_ref().is_some_and(inside))
        .or_else(|| order.iter().find(|tab| tab.floats.iter().any(&inside)))
        .map(|tab| tab.at)
}

/// What the disk says of `root`, as it says it: the tab, the kind and the branch. It runs on the disk's own thread, and keeps what it found for a look that the disk does not answer.
fn read_row(root: &Path, order: &[TabStands]) -> Row {
    let open = tab_among(root, order, true);
    let kind = projects::kind_of(root);
    let branch = (kind == projects::Kind::Git).then(|| crate::disk::branch_of(root)).flatten();
    let mut noted = noted();
    if noted.len() >= NOTED_MOST {
        noted.clear();
    }
    noted.insert(root.to_path_buf(), (kind, branch.clone()));
    Row { open, kind, branch }
}

/// What is known of `root` without the disk: the tab by the spelling of the folders, and the kind and the branch from a pane that is in the project, else from what the disk said before, else a plain folder.
fn row_kept(root: &Path, order: &[TabStands]) -> Row {
    let from_a_pane = order.iter().flat_map(|tab| tab.front.iter().chain(tab.floats.iter())).find_map(|stand| stand.project.as_ref().filter(|(found, ..)| found == root));
    let (kind, branch) = match from_a_pane {
        Some((_, kind, branch)) => (*kind, branch.clone()),
        None => noted().get(root).cloned().unwrap_or((projects::Kind::Folder, None)),
    };
    Row { open: tab_among(root, order, false), kind, branch }
}

/// What `root` says of itself, asked of its disk on a thread of the disk's own and waited for `patience`: the roots in one folder are one place, so a folder that does not answer holds the first look at one of
/// them for that long and the others, and the looks after it, not at all.
pub(super) fn row_of(root: &Path, order: &[TabStands], patience: Duration) -> Row {
    let place = crate::stuck_disk::place_of("project_row", root.parent().filter(|parent| !parent.as_os_str().is_empty()).unwrap_or(root));
    let (asked, stands) = (root.to_path_buf(), order.to_vec());
    crate::stuck_disk::within(&place, patience, move || read_row(&asked, &stands)).unwrap_or_else(|| row_kept(root, order))
}

impl Workspace {
    /// Where the panes of every tab stand, from the tab in front on (the order that `tab_in` looks in): written down here so that the disk can be asked about them away from the window's thread.
    pub(super) fn tab_stands(&self, cx: &gpui_kit::App) -> Vec<TabStands> {
        let stand = |id: &PaneId| {
            self.panes.get(id).map(|pane| Stand {
                project: pane.project.as_ref().map(|found| (found.root.clone(), found.kind, found.branch.clone())),
                cwd: pane.terminal.read(cx).cwd.clone(),
            })
        };
        (self.active..self.tabs.len())
            .chain(0..self.active)
            .map(|at| {
                let tab = &self.tabs[at];
                TabStands { at, front: stand(&tab.focused), floats: self.float.panes(tab).iter().filter_map(stand).collect() }
            })
            .collect()
    }

    /// The tab that has a pane in a project, from the one in front on: one whose pane in front is in it before one that has another pane there. A click asks it, so the disk is waited for a moment (`PATIENCE_ASKED`).
    pub(super) fn tab_in(&self, root: &Path, cx: &gpui_kit::App) -> Option<usize> {
        let order = self.tab_stands(cx);
        // The folders of another computer are not ones of this Mac to ask about.
        if self.machine.is_some() {
            return tab_among(root, &order, false);
        }
        row_of(root, &order, crate::stuck_disk::PATIENCE_ASKED).open
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::stuck_disk::{hold_out, until_back};
    use std::time::Instant;

    fn pane_in(root: &Path, kind: projects::Kind, branch: &str) -> Stand {
        Stand { project: Some((root.to_path_buf(), kind, Some(branch.to_string()))), cwd: None }
    }

    /// `n` tabs whose panes all run in `cwd`, which is in no project.
    fn tabs_at(n: usize, cwd: &Path) -> Vec<TabStands> {
        (0..n).map(|at| TabStands { at, front: Some(Stand { project: None, cwd: Some(cwd.to_path_buf()) }), floats: Vec::new() }).collect()
    }

    #[test]
    fn the_copies_of_a_project_are_read_once_for_a_pass_and_not_once_for_each_pane() {
        let base = crate::testkit::scratch::fresh("rows-copies");
        let app = base.join("app");
        std::fs::create_dir_all(app.join(".git")).unwrap();
        std::fs::write(app.join(".git").join("HEAD"), "ref: refs/heads/main\n").unwrap();
        let outside = base.join("elsewhere").join("src");
        std::fs::create_dir_all(&outside).unwrap();
        let asked = |tabs: usize| {
            let before = crate::testkit::disk::asks();
            let open = tab_among(&app, &tabs_at(tabs, &outside), true);
            (crate::testkit::disk::asks() - before, open)
        };
        let ((one, open_one), (all, open_all)) = (asked(1), asked(8));
        assert_eq!((open_one, open_all), (None, None), "no pane is in the project");
        assert!(all <= one, "the disk was asked {all} times for 8 panes in one folder and {one} times for one: a pass reads the copies once, not once for each pane");
    }

    #[test]
    fn a_folder_that_does_not_answer_holds_no_row_and_the_row_has_what_is_known_of_the_project() {
        let parent = crate::testkit::scratch::fresh("rows-stuck");
        let (here, other, unseen) = (parent.join("here"), parent.join("other"), parent.join("unseen"));
        std::fs::create_dir_all(&here).unwrap();
        std::fs::create_dir_all(other.join(".git")).unwrap();
        std::fs::write(other.join(".git").join("HEAD"), "ref: refs/heads/topic\n").unwrap();
        // A pane of tab 2 believes that `here` is a repository on `feature`; the disk says that it is a plain folder.
        let order = vec![TabStands { at: 2, front: Some(pane_in(&here, projects::Kind::Git, "feature")), floats: Vec::new() }];
        let patience = crate::stuck_disk::patience();
        let (told_here, told_other) = (row_of(&here, &order, patience), row_of(&other, &order, patience));
        assert_eq!(told_here, Row { open: Some(2), kind: projects::Kind::Folder, branch: None }, "the disk answers: it is what the disk says, and the pane is in it");
        assert_eq!(told_other, Row { open: None, kind: projects::Kind::Git, branch: Some("topic".to_string()) });
        // The folder that holds the projects stops answering.
        let place = crate::stuck_disk::place_of("project_row", &parent);
        let release = hold_out(&place);
        let began = Instant::now();
        let a_blink = crate::testkit::slack_for(Duration::from_millis(20));
        let kept_here = row_of(&here, &order, a_blink);
        let kept_other = row_of(&other, &order, a_blink);
        let kept_unseen = row_of(&unseen, &order, a_blink);
        assert!(began.elapsed() < crate::testkit::slack_for(Duration::from_millis(500)), "the rows were held by a disk that does not answer");
        assert_eq!(kept_here, Row { open: Some(2), kind: projects::Kind::Git, branch: Some("feature".to_string()) }, "a pane in the project is what knows it, and its tab is found by the spelling of its folder");
        assert_eq!(kept_other, told_other, "a project that no pane is in has what the disk said of it before");
        assert_eq!(kept_unseen, Row { open: None, kind: projects::Kind::Folder, branch: None }, "and one that the disk has not been asked about is a plain folder");
        // The folder answers again: the next look asks the disk again.
        release.send(()).unwrap();
        until_back(&place);
        assert_eq!(row_of(&here, &order, patience), told_here);
    }
}
