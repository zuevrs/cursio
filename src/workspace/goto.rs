//! What the one search (the palette) is given by the window: which tabs were in front lately, the sessions of the projects, the
//! files of the project in front, the commands of its shell; and what going to a session does. The reading is done out of the way
//! of the window, and the palette is told when it has come.

use super::*;
use crate::palette::goto::Recent;
use crate::{asked, config, sessions};
use std::time::SystemTime;

/// How long what was read of the sessions is believed, and the files that this search read for itself.
const SESSIONS_FRESH: Duration = Duration::from_secs(30);
const FILES_FRESH: Duration = Duration::from_secs(30);
/// The projects whose sessions are looked through: the one in front and the latest others.
const SESSION_PROJECTS: usize = 8;
/// How many sessions of a project are read, and how many are kept of all.
const SESSIONS_EACH: usize = 12;
const SESSIONS_ALL: usize = 60;
/// How many tabs are remembered as visited.
const VISITED: usize = 64;

/// A session of an agent, and the name of the project it is in (for the line under its title).
pub(super) struct Heard {
    pub(super) past: sessions::Past,
    pub(super) project: String,
}

/// What the Sessions panel keeps of a session, which the one search says too: the name the person gave it, and whether it is put away.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Given {
    pub(super) name: Option<String>,
    pub(super) archived: bool,
}

/// What the one search keeps between the times it is opened.
pub(super) struct Goto {
    /// What was picked in it, by `Choice::Key`, the latest first: kept in the layout.
    pub(super) recent: Recent,
    /// The ids of the tabs, the one that was in front last first.
    visited: Vec<u64>,
    /// The sessions of the projects as last read, and when.
    sessions: Option<(Instant, Arc<Vec<Heard>>)>,
    reading_sessions: Option<Task<()>>,
    /// The files of a project, when this search had to read them itself.
    files: Option<FilesIndex>,
    reading_files: Option<Task<()>>,
    /// Asks the palette to look again for what was not there yet (the commands of a shell are read on a thread of their own).
    again: Option<Task<()>>,
}

impl Goto {
    pub(super) fn new(saved: &[String]) -> Goto {
        // What was picked lately is kept by a command's title: the commands' titles of today say which a kept one is.
        let titles: Vec<&str> = crate::palette::Command::ALL.iter().map(|command| command.title()).collect();
        Goto {
            recent: Recent::new(saved, &titles),
            visited: Vec::new(),
            sessions: None,
            reading_sessions: None,
            files: None,
            reading_files: None,
            again: None,
        }
    }

    /// The sessions that the search lists, as if they had just been read.
    #[cfg(test)]
    pub(super) fn set_test_heard(&mut self, heard: Vec<Heard>) {
        self.sessions = Some((Instant::now(), Arc::new(heard)));
    }

    /// A tab is in front now.
    pub(super) fn visit(&mut self, tab: u64) {
        if self.visited.first() == Some(&tab) {
            return;
        }
        self.visited.retain(|id| *id != tab);
        self.visited.insert(0, tab);
        self.visited.truncate(VISITED);
    }

    /// How long ago, by the tabs that were in front since, a tab was: none was never.
    fn visit_rank(&self, tab: u64) -> usize {
        self.visited.iter().position(|id| *id == tab).unwrap_or(usize::MAX)
    }
}

impl Workspace {
    // ---- what is looked through ------------------------------------------------

    /// The files and the commands the search looks through, as they are now; what is not read yet is being read, and the palette
    /// is told when it has come.
    pub(super) fn goto_sources(&mut self, cx: &mut Context<Self>) -> Sources {
        self.goto_sessions(cx);
        let (root, files, no_files) = self.goto_files(cx);
        let (history, no_history) = self.goto_history(cx);
        Sources { files, root, no_files, history, no_history }
    }

    /// The files of the project of the pane in front: those the Files card read when they are of that project, else those that this
    /// search read, else none and a read begins.
    fn goto_files(&mut self, cx: &mut Context<Self>) -> (Option<PathBuf>, Arc<Vec<String>>, String) {
        let none = Arc::new(Vec::new());
        if self.machine.is_some() && self.far.is_none() {
            return (None, none, "The files of another computer are looked through from its own tab.".to_string());
        }
        let Some(root) = self.tab_root_at(self.active) else {
            return (None, none, "This pane is not in a project folder, so there are no files to look through.".to_string());
        };
        if let Some(index) = self.files.index.as_ref().filter(|index| index.root == root) {
            return (Some(root), index.files.clone(), String::new());
        }
        if let Some(index) = self.goto.files.as_ref().filter(|index| index.root == root) {
            let files = index.files.clone();
            if index.at.elapsed() >= FILES_FRESH {
                self.goto_read_files(root.clone(), cx);
            }
            return (Some(root), files, String::new());
        }
        self.goto_read_files(root.clone(), cx);
        (Some(root), none, "Reading the files of this project\u{2026}".to_string())
    }

    /// Reads the files of a project, out of the way of the window.
    fn goto_read_files(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        if self.goto.reading_files.is_some() {
            return;
        }
        let far = self.far.clone();
        self.goto.reading_files = Some(cx.spawn(async move |this, cx| {
            let listed = {
                let root = root.clone();
                cx.background_executor()
                    .spawn(async move {
                        match far {
                            Some(far) => {
                                far.ask(Question::Index { root: far::text_of(&root) }).map(|told| told.files).unwrap_or_default()
                            }
                            None => files::index(&root),
                        }
                    })
                    .await
            };
            let _ = this.update(cx, |this, cx| {
                this.goto.reading_files = None;
                this.goto.files = Some(FilesIndex { root, files: Arc::new(listed), at: Instant::now(), partial: false });
                this.refresh_palette(cx);
            });
        }));
    }

    /// The commands of the shell of the pane in front, the latest first, and what to say when there are none. They are read on a
    /// thread of their own the first time, and the palette looks again soon after.
    fn goto_history(&mut self, cx: &mut Context<Self>) -> (Arc<Vec<String>>, String) {
        let none = Arc::new(Vec::new());
        if let Some(name) = &self.machine {
            return (none, format!("The commands of {name} are listed with \u{2318}R."));
        }
        let in_front = self
            .focused_pane()
            .and_then(|pane| pane.terminal.read(cx).process.clone())
            .filter(|process| is_shell(process));
        let name = in_front.unwrap_or_else(crate::pty::shell_name);
        let Some(kind) = history::Kind::of(&name) else {
            return (none, format!("The commands are read from zsh, bash and fish. {name} keeps them in its own way."));
        };
        let commands = self.history.commands(kind);
        if !commands.is_empty() {
            return (commands, String::new());
        }
        if self.goto.again.is_none() {
            self.goto.again = Some(cx.spawn(async move |this, cx| {
                for wait in [250u64, 600, 1200] {
                    cx.background_executor().timer(Duration::from_millis(wait)).await;
                    if this.update(cx, |this, cx| this.refresh_palette(cx)).is_err() {
                        return;
                    }
                }
                let _ = this.update(cx, |this, _| this.goto.again = None);
            }));
        }
        (none, format!("No command of {} has been kept yet.", kind.name()))
    }

    /// Begins to read the sessions of the project in front and of the latest others, when they were never read or are old. Those of
    /// another computer are not looked through here: the card lists them.
    fn goto_sessions(&mut self, cx: &mut Context<Self>) {
        if self.machine.is_some() {
            return;
        }
        let stale = self.goto.sessions.as_ref().is_none_or(|(at, _)| at.elapsed() >= SESSIONS_FRESH);
        if stale && self.goto.reading_sessions.is_none() {
            let mut roots: Vec<PathBuf> = Vec::new();
            for root in self.tab_root_at(self.active).into_iter().chain(self.projects.recents.list().iter().cloned()) {
                if !roots.contains(&root) {
                    roots.push(root);
                }
            }
            roots.truncate(SESSION_PROJECTS);
            self.goto.reading_sessions = Some(cx.spawn(async move |this, cx| {
                let heard = cx
                    .background_executor()
                    .spawn(async move {
                        let Some(homes) = sessions::Homes::here() else {
                            return Vec::new();
                        };
                        let dir = config::data_dir();
                        let now = sessions::wall_now();
                        read_goto_sessions(&roots, &homes, &dir, SESSIONS_EACH, SESSIONS_ALL, now)
                    })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    this.goto.reading_sessions = None;
                    this.goto.sessions = Some((Instant::now(), Arc::new(heard)));
                    this.refresh_palette(cx);
                });
            }));
        }
    }

    /// The rows of the sessions that were read, newest first, called by the name the user gave them when they gave one, and the ones
    /// that were put away after the others, saying so. The window is what asks for them to be read (`goto_sources`); these are what is
    /// there now.
    pub(super) fn session_entries(&self) -> Vec<Entry> {
        let Some((_, heard)) = &self.goto.sessions else {
            return Vec::new();
        };
        let now = sessions::wall_now();
        session_entries_of(heard, |past| self.given_in_the_panel(past), now)
    }

    /// What the Sessions panel keeps of a session that the search lists: the name (the marks first, then the names an older layout
    /// kept) and whether it is in the archive. They are the panel's own readings (`session_given`, `session_archived`), so that the
    /// search and the list never tell two stories of one session.
    fn given_in_the_panel(&self, past: &sessions::Past) -> Given {
        let key = sessions::name_key(past.product, &past.id);
        Given { name: self.session_given(&key), archived: self.session_archived(&key, past.at) }
    }

    /// The tabs for the one search: those that ask first, then those that were in front lately (the one in front last), so that
    /// of two tabs that match as well, it is the one that was visited last that is the first.
    pub(super) fn tabs_by_visit(&self, mut tabs: Vec<Entry>) -> Vec<Entry> {
        tabs.sort_by_key(|entry| match entry.choice {
            Choice::Tab(index) => {
                let id = self.tabs.get(index).map_or(0, |tab| tab.id);
                (!entry.urgent, index == self.active, self.goto.visit_rank(id))
            }
            _ => (true, false, usize::MAX),
        });
        tabs
    }

    // ---- going to what is found ----------------------------------------------------

    /// Goes back to a session that an agent had, as the card's row of it does: a tab in the folder it was in, which tells the agent
    /// to carry on from it. `as_chat` is the agent's conversation, drawn by Cursio; `beside` is a split of the pane in front.
    pub(super) fn resume_found(
        &mut self,
        past: &sessions::Past,
        as_chat: bool,
        beside: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let local = self.machine.is_none();
        let Some((command, session)) = past.product.resume_pane(&past.id, as_chat, local) else {
            return;
        };
        // Whether a folder over there is there is for its shell to say, in the tab that goes to it.
        if self.machine.is_some() && self.far.is_none() {
            return;
        }
        if self.machine.is_none() && !past.cwd.is_dir() {
            let shown = projects::shown(&past.cwd, crate::procinfo::home().as_deref());
            cx.emit(WorkspaceEvent::Tell(format!("{shown} is not there any more.")));
            return;
        }
        if beside && !self.tabs.is_empty() {
            // The new shell begins where this pane is: it is told to go to the folder of the session first, unless it is there.
            let input = if self.current_directory(cx).as_deref() == Some(past.cwd.as_path()) {
                Some(format!("{command}\r"))
            } else {
                cd_then(&past.cwd, &command)
            };
            let Some(input) = input else {
                self.say_here(crate::view::NOT_TYPED.to_string(), true, cx);
                return;
            };
            self.split_with(Axis::Columns, Some(input), window, cx);
        } else {
            self.open_tab(Some(past.cwd.clone()), Some(format!("{command}\r")), window, cx);
        }
        if let Some(pane) = self.tabs.get(self.active).map(|tab| tab.focused) {
            self.pane_resumes(pane, &session, cx);
        }
        self.found_is_open(past, beside, cx);
    }

    /// What follows a session that was opened from the one search, as it follows one that was opened from the panel: a session that has a
    /// name goes back to its tab with it, and one that was put away is taken out of the archive (`session_taken_up`).
    pub(super) fn found_is_open(&mut self, past: &sessions::Past, beside: bool, cx: &mut Context<Self>) {
        let key = sessions::name_key(past.product, &past.id);
        if let Some(name) = self.session_given(&key)
            && !beside
            && let Some(tab) = self.tabs.get_mut(self.active)
        {
            tab.name = Some(name);
        }
        self.session_taken_up(&key, cx);
    }
}

/// Reads the earlier sessions of `root` from both file-backed stores (`homes`) and the `asked` cache in `dir`,
/// ranked together by time and capped at `limit`.
fn project_sessions(
    root: &Path,
    homes: &sessions::Homes,
    dir: &Path,
    limit: usize,
    now: SystemTime,
) -> Vec<sessions::Past> {
    let mut list = sessions::earlier(root, homes, limit, now);
    let known: HashSet<String> = list.iter().map(|past| past.id.clone()).collect();
    let known_refs: HashSet<&str> = known.iter().map(String::as_str).collect();
    list.extend(asked::earlier(dir, root, &known_refs, limit));
    list.sort_by_key(|past| std::cmp::Reverse(past.at));
    list.dedup_by(|a, b| a.product == b.product && a.id == b.id);
    list.truncate(limit);
    list
}

/// Reads the sessions of `roots` (the project in front and the recent ones), up to `each` per project and `all` in all.
fn read_goto_sessions(
    roots: &[PathBuf],
    homes: &sessions::Homes,
    dir: &Path,
    each: usize,
    all: usize,
    now: SystemTime,
) -> Vec<Heard> {
    let mut heard: Vec<Heard> = Vec::new();
    for root in roots {
        let project = projects::name_of(root);
        for past in project_sessions(root, homes, dir, each, now) {
            if !heard.iter().any(|known| known.past.product == past.product && known.past.id == past.id) {
                heard.push(Heard { past, project: project.clone() });
            }
        }
    }
    heard.sort_by_key(|found| std::cmp::Reverse(found.past.at));
    heard.truncate(all);
    heard
}

/// Builds the palette session entries from `heard`: each is called by the name the person gave it (`given`), and says how long ago it
/// was, or, for a session that was put away, `Archived` in that place. The sessions that were put away come after the others, so that of
/// two that match as well it is the one in the list that is first (the ranking keeps the order of those that tie).
pub(super) fn session_entries_of(heard: &[Heard], given: impl Fn(&sessions::Past) -> Given, now: SystemTime) -> Vec<Entry> {
    let (mut listed, mut away) = (Vec::new(), Vec::new());
    for found in heard {
        let given = given(&found.past);
        let title = given.name.as_deref().unwrap_or(found.past.title.as_str());
        let when = if given.archived { ARCHIVED_SAID.to_string() } else { crate::elapsed::ago_at(now, found.past.at) };
        let entry = Entry::session(&found.past, title, &found.project, &when);
        if given.archived { away.push(entry) } else { listed.push(entry) }
    }
    listed.extend(away);
    listed
}

/// What the line of a session in the one search says where it says how long ago, when the session was put away.
pub(super) const ARCHIVED_SAID: &str = "Archived";

/// What is typed into a new shell to go to a folder and run a command there, with the line break that sends it. None when the name
/// of the folder holds a control character (see `view::shell_quote`): nothing is typed for it.
fn cd_then(folder: &Path, command: &str) -> Option<String> {
    Some(format!("cd {} && {command}\r", crate::view::shell_quote(&folder.to_string_lossy())?))
}

/// The last lines of what a screen shows, as words to find its tab by: what was run and what it said.
pub(super) fn last_lines(screen: &str, count: usize) -> String {
    let lines: Vec<&str> = screen.lines().map(str::trim).filter(|line| !line.is_empty()).collect();
    let from = lines.len().saturating_sub(count);
    lines[from..].iter().map(|line| line.chars().take(120).collect::<String>()).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_lines_of_a_screen_are_what_a_tab_is_found_by() {
        let screen = "$ cargo build\n   Compiling cursio\n\n   Finished release\n\n\n";
        assert_eq!(last_lines(screen, 2), "Compiling cursio Finished release");
        assert_eq!(last_lines(screen, 9), "$ cargo build Compiling cursio Finished release");
        assert_eq!(last_lines("", 2), "");
        let long = "x".repeat(500);
        assert_eq!(last_lines(&long, 1).len(), 120);
    }

    #[test]
    fn a_session_goes_back_through_a_cd_to_its_folder_that_is_quoted_and_not_typed_for_a_name_with_a_control_character() {
        assert_eq!(cd_then(Path::new("/p/app"), "claude --resume x").as_deref(), Some("cd /p/app && claude --resume x\r"));
        assert_eq!(cd_then(Path::new("/p/my app"), "codex resume y").as_deref(), Some("cd '/p/my app' && codex resume y\r"));
        for name in ["/p/a\nb", "/p/a\rb", "/p/\u{1b}[2J", "/p/a\u{3}", "/p/a\u{7f}"] {
            assert_eq!(cd_then(Path::new(name), "claude"), None, "{name:?}");
        }
    }

    #[test]
    fn the_tabs_that_were_in_front_lately_are_remembered_in_order() {
        let mut goto = Goto::new(&[]);
        goto.visit(3);
        goto.visit(5);
        goto.visit(3);
        assert_eq!(goto.visit_rank(3), 0);
        assert_eq!(goto.visit_rank(5), 1);
        assert_eq!(goto.visit_rank(9), usize::MAX);
        for id in 0..200 {
            goto.visit(id);
        }
        assert_eq!(goto.visited.len(), VISITED);
        assert_eq!(goto.visit_rank(199), 0);
    }
}

#[cfg(test)]
#[path = "goto_asked_tests.rs"]
mod goto_asked_tests;

