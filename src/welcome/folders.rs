//! The page of folders that the first run can end on: "Pick a folder to start in", the folders that the person's own agents have
//! worked in, newest first, so that the first tab can be in one of them and not in the home folder.
//!
//! It is the history of the agents that keep files (`sessions::earlier_everywhere`, the list that the Sessions panel shows under
//! All folders), grouped by folder, and made into at most six rows: a folder that is gone is not offered, nor is the home folder or the
//! root of the disk (they are never a project, `projects.rs`), and a session in a Worktree is the project's, which is what is opened.
//! No history, or only folders that are gone, is no rows and so no page. Nothing here reads a title: what a person asked an agent is
//! not shown on a screen that may be shared, so a row does not even hold it.
//!
//! This is the page as plain values, and the one read of this Mac that makes them (`read_here`, which the window runs away from its own
//! thread). The drawing of the page is `welcome_ui`.

use crate::sessions::{Past, Product};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// How many rows the page has at most.
pub const MOST: usize = 6;

/// How many of the agents' newest sessions are read to find them. A person who works in a few folders has one session after another in
/// the same one, so the rows are looked for further back than six; the read looks at the heads of a few files more than this and takes
/// a few milliseconds, away from the window's thread.
pub const READ: usize = 120;

/// The page's title, over the line that says what the rows are. This and the words of the page below are the English keys of their texts, which
/// the page asks for where it draws them (`tr!(folders::TITLE)`).
pub const TITLE: &str = tr_const!("Pick a folder to start in");

/// What the rows are.
pub const LINE: &str = tr_const!("Folders your agents have worked in, newest first.");

/// What a page with no rows says: a clean machine has no history to name, and the way on is the system's dialog, or none.
pub const NONE: &str = tr_const!("No folders yet. Choose the one to start in.");

/// The row after the folders: the system's own dialog for any other folder.
pub const OTHER: &str = tr_const!("Choose another folder\u{2026}");

/// The same dialog as the button of a page with no rows, where no folder is "another".
pub const FIRST: &str = tr_const!("Choose a folder\u{2026}");

/// The foot of the page: leave it as the first screen alone would have, or start in the ticked folder.
pub const SKIP: &str = tr_const!("Skip");
pub const CHOOSE: &str = tr_const!("Choose");

/// The first Thread of the person's own choice has no agent's mark and no age: the row says that the folder was chosen by hand.
pub const BY_HAND: &str = tr_const!("Chosen by you");

/// The row that asks for the folders that the person's editors list as recent (`editors`), the words it says while it looks, and what it says when the lists gave no folder. Nothing of an editor is looked at
/// before the row is pressed.
pub const EDITORS: &str = tr_const!("Add recent folders from your editors");
pub const EDITORS_LOOKING: &str = tr_const!("Looking in your editors\u{2026}");
pub const EDITORS_NONE: &str = tr_const!("No recent folders in your editors.");

/// One row of the page: a folder and the agent that worked in it last.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    /// Where it is, as it is opened: the folder of the project when the sessions were in a Worktree of it.
    pub path: PathBuf,
    /// Its name, as a project is named. Control characters are made visible, for a name is text from the disk.
    pub name: String,
    /// Its path as it is said to a person: the home folder is `~`.
    pub shown: String,
    /// The agent whose session was the newest there: its mark is the row's. None for a folder that the person gave with the system's dialog: no history says an agent worked there.
    pub agent: Option<Product>,
    /// How long ago that session was last written to, as `elapsed::ago_at` says it, in the language of the window. Empty for a folder given by hand or listed by an editor.
    pub ago: String,
    /// The editor whose list of recent folders named it (`editors`), for a folder that no agent worked in and the person did not choose: its name is what the row says at its end. None for every other row.
    pub editor: Option<&'static str>,
}

impl Folder {
    /// What a screen reader says of the row: the folder, where it is, the agent, and how long ago; for a folder given by hand, that it was chosen by the person, and for one that an editor listed, which editor.
    pub fn spoken(&self) -> String {
        match (self.agent, self.editor) {
            (Some(agent), _) => format!("{}, {}, {}, {}", self.name, self.shown, agent.name(), self.ago),
            (None, Some(editor)) => format!("{}, {}, {}", self.name, self.shown, editor),
            (None, None) => format!("{}, {}, {}", self.name, self.shown, tr!(BY_HAND)),
        }
    }

    /// What the row says at its end: how long ago an agent last worked there, the editor that listed it, or that the person chose it.
    pub fn at_the_end(&self) -> String {
        match (self.agent, self.editor) {
            (Some(_), _) => self.ago.clone(),
            (None, Some(editor)) => editor.to_string(),
            (None, None) => tr!(BY_HAND).to_string(),
        }
    }

    /// The row of a folder that the person chose with the system's dialog.
    pub fn by_hand(path: &Path, home: Option<&Path>) -> Folder {
        Folder {
            name: plain(&crate::projects::name_of(path)),
            shown: plain(&crate::projects::shown(path, home)),
            path: path.to_path_buf(),
            agent: None,
            ago: String::new(),
            editor: None,
        }
    }

    /// The row of a folder that the list of recent folders of an editor named: no agent worked there that the history knows of, and the person did not choose it, so it says which editor listed it.
    pub fn from_editor(path: &Path, home: Option<&Path>, editor: &'static str) -> Folder {
        Folder { editor: Some(editor), ..Folder::by_hand(path, home) }
    }
}

/// Text from the disk as it is drawn: a control character (a line break in a folder's name) would break the row, so it is shown as the
/// replacement character.
fn plain(text: &str) -> String {
    text.chars().map(|ch| if ch.is_control() { '\u{FFFD}' } else { ch }).collect()
}

/// The rows, from the sessions that the agents had (`past`, in any order) at `now`.
///
/// `home` is the home folder, which is never a row. `is_dir` says whether a folder is still there, `project_of` gives the folder of the
/// project that a Worktree is of (none for a folder that is not one) and `real` gives the one spelling that tells whether two rows are the
/// same folder (the links of its path followed: macOS keeps `/tmp` as a link to `/private/tmp`, and one agent writes the one and another the
/// other); all three are given and not asked of the disk here, so that what is listed is a function of what they say. A folder that was
/// spelled two ways is ONE row, spelled as the newest of its sessions spelled it. The newest session of a folder gives its agent and its
/// age. At most `MOST` rows, newest first.
pub fn rows(
    past: &[Past],
    now: SystemTime,
    home: Option<&Path>,
    is_dir: impl Fn(&Path) -> bool,
    project_of: impl Fn(&Path) -> Option<PathBuf>,
    real: impl Fn(&Path) -> PathBuf,
) -> Vec<Folder> {
    let mut newest_first: Vec<&Past> = past.iter().collect();
    newest_first.sort_by_key(|one| std::cmp::Reverse(one.at));
    // A folder that has several sessions is looked at once: what is made of it does not depend on which of them is asked.
    let mut tried: HashSet<&Path> = HashSet::new();
    let mut listed: HashSet<PathBuf> = HashSet::new();
    let real_home = home.map(&real);
    let mut out = Vec::new();
    for one in newest_first {
        if !tried.insert(one.cwd.as_path()) || suggestion_scratch(&one.cwd) {
            continue;
        }
        let path = project_of(&one.cwd).unwrap_or_else(|| one.cwd.clone());
        // The home folder and the root of the disk are no project, and a folder that is not spelled from the root cannot be opened from
        // here: what a session says of where it was is text from a file. The home folder is told by its one spelling, as every folder is: a
        // session may write it in other letters than the ones the disk keeps, and the disk takes both for the same folder.
        if !path.is_absolute() || path.parent().is_none() || !is_dir(&path) {
            continue;
        }
        let spelled = real(&path);
        if suggestion_scratch(&spelled) || real_home.as_ref() == Some(&spelled) || !listed.insert(spelled) {
            continue;
        }
        out.push(Folder {
            name: plain(&crate::projects::name_of(&path)),
            shown: plain(&crate::projects::shown(&path, home)),
            path,
            agent: Some(one.product),
            ago: crate::elapsed::ago_at(now, one.at),
            editor: None,
        });
        if out.len() == MOST {
            break;
        }
    }
    out
}

/// The project that a folder is a Worktree of, when it is one: a linked worktree is a copy of its project and never a project of its own
/// (`projects.rs`), so a session that was in one is listed, and opened, as the project.
pub fn project_of_worktree(dir: &Path, home: Option<&Path>) -> Option<PathBuf> {
    let (project, copy) = crate::projects::project_of(dir, None, home)?;
    copy.map(|_| project.root)
}

/// A folder's one spelling, for telling whether two rows are the same folder: the links of its path followed. A folder that cannot be followed
/// (it is gone, or not to be read) is its own spelling.
pub(crate) fn real_spelling(dir: &Path) -> PathBuf {
    crate::os_fs::canonical(dir).unwrap_or_else(|_| dir.to_path_buf())
}

/// Whether two paths are one folder: the system takes them for one place (`os_fs::same_place`), or, on a Unix, they are spelled alike but for the case of their letters and for the way a letter with
/// a mark is written (`fold::lower`) and the disk has them as one folder. A Mac's disk takes `Work` and `work` for one name, and `й` written whole and written as `и` and a mark; the history of an agent
/// has the spelling that a shell typed, and the dialog gives the one that the disk keeps. The disk is asked, once for each, only of two paths that spell alike, so that a disk that tells the case
/// apart (two folders, `Work` and `work`) is not made one, and nothing is asked of a folder that cannot be the one.
pub(crate) fn same_folder(a: &Path, b: &Path) -> bool {
    crate::os_fs::same_place(a, b)
        || (cfg!(unix) && crate::fold::lower(&a.to_string_lossy()) == crate::fold::lower(&b.to_string_lossy()) && real_spelling(a) == real_spelling(b))
}

/// The rows as this Mac's agents have them: the newest `READ` sessions of every agent that keeps files, made into rows. It reads files
/// and asks the disk, so the window runs it away from its own thread and shows the page when it has rows.
pub fn read_here() -> Vec<Folder> {
    let Some(homes) = crate::sessions::Homes::here() else {
        return Vec::new();
    };
    let now = crate::sessions::wall_now();
    let past = crate::sessions::earlier_everywhere(&homes, READ, now);
    let home = crate::procinfo::home();
    rows(&past, now, home.as_deref(), Path::is_dir, |dir| project_of_worktree(dir, home.as_deref()), real_spelling)
}

/// The page as it stands: its rows and the one that is ticked, which Start opens. The first row, the newest, is ticked at first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    rows: Vec<Folder>,
    ticked: usize,
}

impl Pick {
    /// The page for these rows, or none when there are none: with no history there is no page.
    pub fn new(rows: Vec<Folder>) -> Option<Pick> {
        (!rows.is_empty()).then_some(Pick { rows, ticked: 0 })
    }

    pub fn rows(&self) -> &[Folder] {
        &self.rows
    }

    /// The page with a folder that the person gave by hand on it, ticked: at its top, where the newest is, and in place of an earlier one given by hand. A folder that is on the page already
    /// is ticked where it stands, and none is added twice. Two spellings of one place are one folder as the system takes them (Windows does not tell `C:\work\Beta`, `c:/work/beta` and
    /// `\\?\C:\work\beta` apart, nor does a Mac tell a letter written whole from the same letter written as a letter and a mark), because the dialog and the history of an agent do not spell a
    /// folder the same way.
    pub fn with_chosen(page: Option<Pick>, chosen: Folder) -> Pick {
        let mut rows = page.map(|page| page.rows).unwrap_or_default();
        if let Some(at) = rows.iter().position(|row| same_folder(&row.path, &chosen.path)) {
            return Pick { rows, ticked: at };
        }
        // An earlier folder of the person's own choice is replaced; what the agents' history and the person's editors name stays.
        rows.retain(|row| row.agent.is_some() || row.editor.is_some());
        rows.insert(0, chosen);
        Pick { rows, ticked: 0 }
    }

    /// The page with more folders at its end (the recent folders of the person's editors): a folder that is on the page already is not added again, two spellings of one place being one
    /// folder (`same_folder`), and the tick stays on the row it was on. With no page yet (a clean machine) the first of them is ticked, as the first row of any page is. How many were added.
    pub fn with_more(page: Option<Pick>, more: Vec<Folder>) -> (Option<Pick>, usize) {
        let (mut rows, ticked) = match page {
            Some(page) => (page.rows, page.ticked),
            None => (Vec::new(), 0),
        };
        let before = rows.len();
        for folder in more {
            if !rows.iter().any(|row| same_folder(&row.path, &folder.path)) {
                rows.push(folder);
            }
        }
        let added = rows.len() - before;
        ((!rows.is_empty()).then_some(Pick { rows, ticked }), added)
    }

    /// The place of the ticked row.
    pub fn ticked(&self) -> usize {
        self.ticked
    }

    /// The ticked folder: what Start opens.
    pub fn folder(&self) -> &Folder {
        &self.rows[self.ticked]
    }

    /// Takes the row at `ix` off the page (a folder that turned out not to be there any more): the tick stays with its row, or goes to the one that took its place, or to the last. Whether
    /// any row is left.
    pub fn without(&mut self, ix: usize) -> bool {
        if ix < self.rows.len() {
            self.rows.remove(ix);
            if ix < self.ticked {
                self.ticked -= 1;
            }
        }
        self.ticked = self.ticked.min(self.rows.len().saturating_sub(1));
        !self.rows.is_empty()
    }

    /// Ticks the row at `ix`. Whether the tick moved: a row that is not there, or is ticked already, changes nothing.
    pub fn tick(&mut self, ix: usize) -> bool {
        if ix < self.rows.len() && ix != self.ticked {
            self.ticked = ix;
            return true;
        }
        false
    }

    /// The tick goes up a row, and stops at the first.
    pub fn up(&mut self) -> bool {
        self.ticked.checked_sub(1).is_some_and(|ix| self.tick(ix))
    }

    /// The tick goes down a row, and stops at the last.
    pub fn down(&mut self) -> bool {
        self.tick(self.ticked + 1)
    }
}

#[path = "folders/trial.rs"]
mod trial;
/// Both history and editor imports use this filter. A manual selection bypasses it.
pub(crate) fn suggestion_scratch(path: &Path) -> bool {
    trial::trial_scratch(path) || path.ancestors().any(|dir| crate::thread_scratch::display_name(dir).is_some())
}

#[cfg(test)]
#[path = "folders/text_folding_tests.rs"]
mod text_folding_tests;

#[cfg(test)]
#[path = "folders/by_hand_tests.rs"]
mod by_hand_tests;

#[cfg(all(test, unix))]
#[path = "folders/mac_spelling_tests.rs"]
mod mac_spelling_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::{spelled_as_unix, whole};
    use std::time::Duration;

    // The folders of these tests are written from the root as a Unix writes them, and are made whole for the system that runs them where a session is
    // given one (`whole`); a folder that comes out is said as a Unix says it (`spelled_as_unix`), so what is expected is read as it was written.
    const HOME: &str = "/Users/me";

    /// The home folder, whole for the system that runs the test.
    fn home() -> PathBuf {
        PathBuf::from(whole(HOME))
    }

    /// A session of `product` in `cwd`, last written `secs` before `now`, that was asked `title` (which the page must never show).
    fn past(product: Product, cwd: &str, secs: u64, title: &str, now: SystemTime) -> Past {
        Past {
            product,
            id: format!("{cwd}-{secs}"),
            title: title.to_string(),
            cwd: PathBuf::from(whole(cwd)),
            at: now - Duration::from_secs(secs),
            file: None,
            archived: false,
            named: false,
        }
    }

    /// A spelling that is its own: no links in these paths.
    fn as_spelled(dir: &Path) -> PathBuf {
        dir.to_path_buf()
    }

    /// The rows over folders that all exist, none of which is a Worktree.
    fn rows_of(list: &[Past], now: SystemTime) -> Vec<Folder> {
        rows(list, now, Some(home().as_path()), |_| true, |_| None, as_spelled)
    }

    fn names(list: &[Folder]) -> Vec<&str> {
        list.iter().map(|row| row.name.as_str()).collect()
    }

    #[test]
    fn trial_sessions_and_links_to_scratch_do_not_use_a_recent_slot() {
        let now = SystemTime::now();
        let scratch = "/Users/me/.cursio-trial-window/home/scratch";
        let list = [
            past(Product::Claude, scratch, 1, "", now),
            past(Product::Codex, "/Users/me/link", 2, "", now),
            past(Product::Codex, "/Users/me/scratch", 3, "", now),
        ];
        let found = rows(&list, now, Some(&home()), |_| true, |_| None, |dir| {
            if dir.ends_with("link") { PathBuf::from(whole(scratch)) } else { dir.to_owned() }
        });
        assert_eq!(names(&found), ["scratch"]);
        assert_eq!(found[0].path, list[2].cwd);
    }

    #[test]
    fn generated_threads_are_filtered_before_the_limit_but_manual_choices_survive() {
        let root = crate::thread_scratch::root();
        let generated = root.join("2026-11-23-0455-a1b2c3");
        let now = SystemTime::now();
        let mut history = vec![past(Product::Codex, "/work/project", 90, "", now)];
        for i in 0..MOST {
            let mut session = past(Product::Claude, "/work", i as u64, "", now);
            session.cwd = root.join(format!("2026-11-23-0455-{i:06x}")).join("src");
            history.push(session);
        }
        let found = rows_of(&history, now);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].path, history[0].cwd);
        assert_eq!(found[0].agent, Some(Product::Codex));
        assert_eq!(Folder::by_hand(&generated, None).path, generated);
        assert!(!suggestion_scratch(&root.join("project")));
        assert!(!suggestion_scratch(&PathBuf::from(whole("/work/2026-11-23-0455-a1b2c3"))));
    }

    #[test]
    fn sessions_in_one_folder_are_one_row_and_the_rows_are_the_newest_first_whatever_the_order_given() {
        let now = SystemTime::now();
        let list = [
            past(Product::Claude, "/Users/me/projects/beta", 90_000, "t1", now),
            past(Product::Codex, "/Users/me/projects/alpha", 3_600, "t2", now),
            past(Product::Claude, "/Users/me/projects/beta", 200_000, "t3", now),
            past(Product::Omp, "/work/billing", 172_800, "t4", now),
            past(Product::Claude, "/Users/me/projects/alpha", 7_200, "t5", now),
        ];
        let folders = rows_of(&list, now);
        assert_eq!(names(&folders), ["alpha", "beta", "billing"]);
        assert_eq!(
            folders.iter().map(|row| (spelled_as_unix(&row.shown), row.ago.as_str())).collect::<Vec<_>>(),
            [("~/projects/alpha".to_string(), "1h ago"), ("~/projects/beta".to_string(), "yesterday"), ("/work/billing".to_string(), "2d ago")]
        );
        assert_eq!(folders[0].path, PathBuf::from(whole("/Users/me/projects/alpha")));
    }

    #[test]
    fn two_agents_in_one_folder_give_the_row_the_mark_of_the_newer_one() {
        let now = SystemTime::now();
        let list = [past(Product::Claude, "/work/app", 7_200, "a", now), past(Product::Codex, "/work/app", 600, "b", now)];
        let folders = rows_of(&list, now);
        assert_eq!(folders.len(), 1);
        assert_eq!((folders[0].agent, folders[0].ago.as_str()), (Some(Product::Codex), "10m ago"));
        // The same the other way about in the list: it is the time and not the place in the list that says which is the newer.
        let reversed = [list[1].clone(), list[0].clone()];
        assert_eq!(rows_of(&reversed, now)[0].agent, Some(Product::Codex));
    }

    #[test]
    fn there_are_at_most_six_rows() {
        let now = SystemTime::now();
        let list: Vec<Past> = (0..10).map(|n| past(Product::Claude, &format!("/work/p{n}"), 100 + n * 100, "t", now)).collect();
        let folders = rows_of(&list, now);
        assert_eq!(MOST, 6);
        assert_eq!(names(&folders), ["p0", "p1", "p2", "p3", "p4", "p5"]);
    }

    #[test]
    fn a_folder_that_is_gone_is_not_offered_and_does_not_take_a_place_from_one_that_is_there() {
        let now = SystemTime::now();
        let list = [
            past(Product::Claude, "/work/gone", 100, "t", now),
            past(Product::Claude, "/work/here", 200, "t", now),
            past(Product::Codex, "/work/also-gone", 300, "t", now),
            past(Product::Pi, "/work/last", 400, "t", now),
        ];
        let folders = rows(&list, now, Some(home().as_path()), |dir| !dir.to_string_lossy().contains("gone"), |_| None, as_spelled);
        assert_eq!(names(&folders), ["here", "last"]);
    }

    #[test]
    fn the_home_folder_and_the_root_of_the_disk_are_never_rows_and_nor_is_a_folder_with_no_root() {
        let now = SystemTime::now();
        let list = [
            past(Product::Claude, HOME, 100, "t", now),
            past(Product::Claude, "/", 200, "t", now),
            past(Product::Claude, "relative/place", 250, "t", now),
            past(Product::Claude, "/Users/me/", 300, "t", now),
            past(Product::Codex, "/Users/me/inside", 400, "t", now),
        ];
        // A folder inside home is a row; home itself is not, however it is spelled.
        assert_eq!(names(&rows_of(&list, now)), ["inside"]);
        // With no home known only the root and the unrooted are left out, and a folder spelled two ways is one row.
        let unknown = rows(&list, now, None, |_| true, |_| None, as_spelled);
        assert_eq!(unknown.iter().map(|row| spelled_as_unix(&row.shown)).collect::<Vec<_>>(), ["/Users/me", "/Users/me/inside"]);
    }

    #[test]
    fn a_session_in_a_worktree_is_a_row_of_its_project_with_its_own_newest_time() {
        let now = SystemTime::now();
        let project = PathBuf::from(whole("/Users/me/work/app"));
        let worktrees = PathBuf::from(whole("/Users/me/work/app-worktrees"));
        let of = |dir: &Path| dir.starts_with(&worktrees).then(|| project.clone());
        let list = [
            past(Product::Claude, "/Users/me/work/app-worktrees/fix-login", 600, "t", now),
            past(Product::Codex, "/Users/me/work/app", 7_200, "t", now),
            past(Product::Pi, "/Users/me/work/app-worktrees/old-task/src", 9_000, "t", now),
            past(Product::Omp, "/Users/me/work/lib", 10_000, "t", now),
        ];
        let folders = rows(&list, now, Some(home().as_path()), |_| true, of, as_spelled);
        // The two worktrees and the project itself are one row, with the mark and the time of the newest of them.
        assert_eq!(names(&folders), ["app", "lib"]);
        assert_eq!((folders[0].path.as_path(), folders[0].shown.as_str(), folders[0].agent, folders[0].ago.as_str()), (project.as_path(), "~/work/app", Some(Product::Claude), "10m ago"));
    }

    #[test]
    fn a_worktree_on_disk_is_found_as_its_project_and_a_folder_that_is_none_is_left_as_it_is() {
        let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap().join(format!("cursio-welcome-folders-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("main/.git/worktrees/side")).unwrap();
        std::fs::create_dir_all(base.join("side/src")).unwrap();
        std::fs::create_dir_all(base.join("plain/sub")).unwrap();
        std::fs::write(base.join("main/.git/HEAD"), "ref: refs/heads/main\n").unwrap();
        std::fs::write(base.join("main/.git/worktrees/side/HEAD"), "ref: refs/heads/side\n").unwrap();
        std::fs::write(base.join("side/.git"), format!("gitdir: {}\n", base.join("main/.git/worktrees/side").display())).unwrap();
        let home = base.join("home");
        std::fs::create_dir_all(&home).unwrap();

        assert_eq!(project_of_worktree(&base.join("side/src"), Some(&home)), Some(base.join("main")));
        // The project itself, a folder with no git and a folder that is not there are not Worktrees.
        assert_eq!(project_of_worktree(&base.join("main"), Some(&home)), None);
        assert_eq!(project_of_worktree(&base.join("plain/sub"), Some(&home)), None);
        assert_eq!(project_of_worktree(&base.join("nothing"), Some(&home)), None);

        // The whole way, with the disk's own answers: the worktree and the project are one row, a gone folder is not one.
        let now = SystemTime::now();
        let list = [
            past(Product::Claude, base.join("side/src").to_str().unwrap(), 100, "t", now),
            past(Product::Codex, base.join("main").to_str().unwrap(), 200, "t", now),
            past(Product::Pi, base.join("plain").to_str().unwrap(), 300, "t", now),
            past(Product::Omp, base.join("deleted").to_str().unwrap(), 50, "t", now),
        ];
        let folders = rows(&list, now, Some(&home), Path::is_dir, |dir| project_of_worktree(dir, Some(&home)), real_spelling);
        assert_eq!(folders.iter().map(|row| (row.path.clone(), row.agent)).collect::<Vec<_>>(), [(base.join("main"), Some(Product::Claude)), (base.join("plain"), Some(Product::Pi))]);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn one_folder_that_two_agents_spelled_two_ways_is_one_row_spelled_as_the_newest_session_spelled_it() {
        let now = SystemTime::now();
        // macOS keeps /tmp as a link to /private/tmp: Claude Code writes the one and Codex the other.
        let (link, target) = (PathBuf::from(whole("/tmp")), PathBuf::from(whole("/private/tmp")));
        let real = |dir: &Path| match dir.strip_prefix(&link) {
            Ok(rest) => target.join(rest),
            Err(_) => dir.to_path_buf(),
        };
        let list = [
            past(Product::Codex, "/tmp/twin", 3_600, "t", now),
            past(Product::Claude, "/private/tmp/twin", 10_800, "t", now),
            past(Product::Pi, "/Users/me/projects/alpha", 18_000, "t", now),
        ];
        let folders = rows(&list, now, Some(home().as_path()), |_| true, |_| None, real);
        assert_eq!(names(&folders), ["twin", "alpha"]);
        assert_eq!((folders[0].path.as_path(), folders[0].agent, folders[0].ago.as_str()), (Path::new(&whole("/tmp/twin")), Some(Product::Codex), "1h ago"));
        // It is the newer session's spelling that is the row's, whichever of the two it is, and the older one is not a second row.
        let other = [past(Product::Codex, "/tmp/twin", 10_800, "t", now), past(Product::Claude, "/private/tmp/twin", 3_600, "t", now)];
        let folders = rows(&other, now, Some(home().as_path()), |_| true, |_| None, real);
        assert_eq!(folders.iter().map(|row| (row.path.as_path(), row.agent)).collect::<Vec<_>>(), [(Path::new(&whole("/private/tmp/twin")), Some(Product::Claude))]);
        // A folder that the same spelling names twice is one row as before, and two folders that only look alike are two.
        let alike = [past(Product::Claude, "/tmp/twin", 100, "t", now), past(Product::Claude, "/tmp/twin2", 200, "t", now)];
        assert_eq!(names(&rows(&alike, now, Some(home().as_path()), |_| true, |_| None, real)), ["twin", "twin2"]);
    }

    #[cfg(unix)]
    #[test]
    fn a_folder_reached_through_a_link_on_the_disk_is_one_row_and_a_folder_that_is_gone_is_its_own_spelling() {
        let base = crate::os_fs::canonical(std::env::temp_dir()).unwrap().join(format!("cursio-welcome-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("disk/proj")).unwrap();
        std::fs::create_dir_all(base.join("home")).unwrap();
        std::os::unix::fs::symlink(base.join("disk"), base.join("link")).unwrap();
        let now = SystemTime::now();
        let list = [
            past(Product::Claude, base.join("link/proj").to_str().unwrap(), 100, "t", now),
            past(Product::Codex, base.join("disk/proj").to_str().unwrap(), 200, "t", now),
        ];
        let folders = rows(&list, now, Some(&base.join("home")), Path::is_dir, |_| None, real_spelling);
        assert_eq!(folders.iter().map(|row| (row.path.clone(), row.agent)).collect::<Vec<_>>(), [(base.join("link/proj"), Some(Product::Claude))]);
        assert_eq!(real_spelling(&base.join("link/proj")), base.join("disk/proj"));
        assert_eq!(real_spelling(&base.join("nothing/here")), base.join("nothing/here"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn no_sessions_give_no_rows_and_no_page() {
        let now = SystemTime::now();
        assert!(rows_of(&[], now).is_empty());
        assert_eq!(Pick::new(Vec::new()), None);
        // Nor does a history that only names folders that are gone.
        let list = [past(Product::Claude, "/work/gone", 100, "t", now)];
        assert!(rows(&list, now, None, |_| false, |_| None, as_spelled).is_empty());
    }

    #[test]
    fn a_row_never_holds_what_the_person_asked_an_agent() {
        let now = SystemTime::now();
        let secret = "rotate the production key for acme";
        let folders = rows_of(&[past(Product::Claude, "/work/acme", 100, secret, now)], now);
        assert_eq!(folders.len(), 1);
        let everything = format!("{:?} {}", folders[0], folders[0].spoken());
        assert!(!everything.contains("rotate") && !everything.contains("production key") && !everything.contains(secret), "{everything}");
    }

    #[test]
    fn a_control_character_in_a_folders_name_is_shown_and_does_not_break_the_row() {
        let now = SystemTime::now();
        let folders = rows_of(&[past(Product::Claude, "/work/two\nlines\u{7}", 100, "t", now)], now);
        assert_eq!(folders[0].name, "two\u{FFFD}lines\u{FFFD}");
        assert_eq!(spelled_as_unix(&folders[0].shown), "/work/two\u{FFFD}lines\u{FFFD}");
        // What is opened is the folder as the disk spells it.
        assert_eq!(folders[0].path, PathBuf::from(whole("/work/two\nlines\u{7}")));
    }

    #[test]
    fn a_row_is_read_to_a_screen_reader_as_folder_path_agent_and_age() {
        let now = SystemTime::now();
        let folders = rows_of(&[past(Product::Claude, "/Users/me/projects/alpha", 3_600, "t", now)], now);
        assert_eq!(folders[0].spoken(), "alpha, ~/projects/alpha, Claude Code, 1h ago");
    }

    /// The ages were English in a Russian window once. `elapsed::ago_at` says its words in the language of the window itself now (`just now`, `yesterday`, the unit of a span and the word after
    /// it), so a row holds them in it and a screen reader reads them so.
    #[test]
    fn an_age_is_said_in_the_language_of_the_window_and_in_english_it_is_what_elapsed_says() {
        use crate::i18n::{self, Lang};
        let now = SystemTime::now();
        let ago = |secs| rows_of(&[past(Product::Claude, "/Users/me/projects/alpha", secs, "t", now)], now).remove(0);
        let secs = [0, 86_400, 600, 3_600, 2 * 86_400, 21 * 86_400, 120 * 86_400, 365 * 86_400];
        assert_eq!(secs.map(|secs| ago(secs).ago), ["just now", "yesterday", "10m ago", "1h ago", "2d ago", "3w ago", "4mo ago", "1y ago"]);
        let _speaking = i18n::forced::speak(Lang::Ru);
        let said: Vec<String> = secs.iter().map(|&secs| ago(secs).ago).collect();
        assert_eq!(said, ["только что", "вчера", "10мин назад", "1ч назад", "2д назад", "3нед назад", "4мес назад", "1г назад"]);
        assert_eq!(ago(3_600).spoken(), "alpha, ~/projects/alpha, Claude Code, 1ч назад");
    }

    #[test]
    fn the_tick_starts_on_the_newest_and_keys_move_it_and_stop_at_the_ends() {
        let now = SystemTime::now();
        let list: Vec<Past> = (0..3).map(|n| past(Product::Claude, &format!("/work/p{n}"), 100 + n * 100, "t", now)).collect();
        let mut pick = Pick::new(rows_of(&list, now)).expect("rows");
        assert_eq!((pick.ticked(), pick.folder().name.as_str()), (0, "p0"));
        assert!(!pick.up(), "the first row is the top");
        assert!(pick.down() && pick.down());
        assert_eq!((pick.ticked(), pick.folder().name.as_str()), (2, "p2"));
        assert!(!pick.down(), "the last row is the bottom");
        assert!(pick.up());
        assert_eq!(pick.ticked(), 1);
        // A click ticks a row; one that is not there, or already ticked, changes nothing.
        assert!(pick.tick(0));
        assert!(!pick.tick(0) && !pick.tick(3) && !pick.tick(usize::MAX));
        assert_eq!(pick.ticked(), 0);
    }

    #[test]
    fn the_words_of_the_page_are_the_ones_he_chose() {
        assert_eq!(TITLE, "Pick a folder to start in");
        assert_eq!(LINE, "Folders your agents have worked in, newest first.");
        assert_eq!(OTHER, "Choose another folder\u{2026}");
        // Mended to the new fact: the step has no Start (it only selects; the review starts), its button is Continue, and the system's dialog asks to `Choose`.
        assert_eq!((SKIP, CHOOSE), ("Skip", "Choose"));
    }
}
