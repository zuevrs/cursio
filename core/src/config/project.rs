//! A few settings can differ for one project, over the general ones: `[projects."/path/to/folder"]` in the person's own
//! `config.toml`, with the key names of the top of the file (`chat_tools = "none"`, and `notifications.bell = false` or a table
//! `[projects."/path/to/folder".notifications]`).
//!
//! WHERE IT LIVES, AND WHERE IT NEVER DOES. Only in the person's own config (Settings writes it through `config_edit`, which goes
//! through `atomic_file`). A file inside a project's folder is never read, whatever it is called (`.cursio`, `cursio.toml` ...): a
//! settings file that a clone brings in would be a way for a stranger's repository to change what an agent may do on this Mac. A
//! folder that is moved or gone keeps its table, and nothing shows it.
//!
//! WHAT MAY DIFFER is `ALLOWED`: one table, a reason for each row, pinned by a test (at most `MOST_ROWS`). A key that a project's table
//! says and is not on it is IGNORED, with a line in the log and in `Projects::problems`, and the file KEEPS it (this module only reads;
//! `config_edit` changes a key at a time and leaves the rest as it found it). The Thread's usual mode, sandbox and approval are not on
//! the list for a plain reason: they are options of each agent's own (`chat_options.rs`), the config has no key for them, so a project
//! has nothing to say over.
//!
//! POWER. A key that says what an agent may do (`chat_tools`) is `Power::NotAboveGeneral`: a project's value may LOWER it freely and is
//! never above the general one, so that a project never starts a Thread with more than the person gave Threads in general (the way a
//! helper never starts with more power than its Manager, `server_power.rs`). Raising it is the general step: the same switch, in All
//! projects. A value above the general one in the file is not applied, and is told.
//!
//! WHAT A PERSON SAYS OF A PROJECT is in the same table but is not on that list: `name`, `logo` and `removed` (`ABOUT`) are facts about the project (what it is called where it is drawn, the mark before that name,
//! and whether Cursio leaves it out of its lists), not settings that hold over a general one, so a project has them or has not, and there is nothing for them to differ from. They belong to the one
//! folder whose table says them and to none of the folders under it (`Config::project_label`); a key that is wrong is told, left out, and left in the file, as any other.
//!
//! WHICH FOLDER. A pane's folder is in the project whose table is of the DEEPEST folder that is the pane's folder, one of the folders
//! above it, or one of those of the project it is a copy of (a linked worktree is its main project's: `projects::main_project_of`). Two
//! spellings are one folder when the disk says so: its own identity (device and inode; on Windows the serial number of the volume and the number of the folder on it) is what is compared, which is the same through a
//! symlink, a trailing slash, a `..`, and the other case of a name on a case-insensitive disk (where `realpath` keeps the case it was
//! given, so a canonical PATH would not do). A table whose folder is not there is compared by its words, as a path that is cleaned of
//! `.`, `..` and trailing slashes, in the case it was written (where the disk gives no identity, as for a folder that cannot be opened on Windows or a volume that numbers nothing, the words of every folder are
//! compared as `os_fs::same_place` compares them: in no case). The disk is looked at only when there is a table: no table, no look.

use super::{ChatTools, Config, NotificationConfig, ThreadBackground};
use std::path::{Component, Path, PathBuf};

/// The most rows that `ALLOWED` may have: a list that is longer is a second settings window, and a project's own is not that.
pub const MOST_ROWS: usize = 12;

/// Whether a key of a project's table can give an agent more that it may do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Power {
    /// No: it says where something is shown or kept, never what an agent may do. Any value is the person's to choose.
    Free,
    /// Yes: a project's value may lower it freely, and is never above the general one (raising it is the general step).
    NotAboveGeneral,
}

/// A key that a project may say. The order is that of `ALLOWED`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    DefaultChatAgent,
    ChatTools,
    Checkpoints,
    NotifyEnabled,
    NotifyBell,
    NotifyPrograms,
    NotifyFinishedAfter,
    NotifyAgentIdle,
    WorktreeCleanDays,
    WorktreeIdleDays,
    ThreadBackground,
}

/// One row of the allow-list: the key as the file says it (`table` is empty for a key at the top), whether it has to do with power,
/// and why a project may say it.
#[derive(Clone, Copy, Debug)]
pub struct Allowed {
    pub key: Key,
    pub table: &'static str,
    pub name: &'static str,
    pub power: Power,
    pub reason: &'static str,
}

/// What a project may say, and why. A new row needs a reason that a person who reads the file understands; one that changes what an
/// agent may do must be `Power::NotAboveGeneral`, and one that cannot be said to be safe is not added.
pub const ALLOWED: [Allowed; 11] = [
    Allowed {
        key: Key::DefaultChatAgent,
        table: "",
        name: "default_chat_agent",
        power: Power::Free,
        reason: "which of the person's own agents a new Thread starts with in this folder; each agent keeps its own flags and its own power",
    },
    Allowed {
        key: Key::ChatTools,
        table: "",
        name: "chat_tools",
        power: Power::NotAboveGeneral,
        reason: "what a Thread's agent may do through Cursio's tools here: a careful project turns them down, never above the general level",
    },
    Allowed {
        key: Key::Checkpoints,
        table: "",
        name: "checkpoints",
        power: Power::Free,
        reason: "whether the files are kept at each turn: a folder of generated files wants them off, one with a terminal agent wants them on",
    },
    Allowed {
        key: Key::NotifyEnabled,
        table: "notifications",
        name: "enabled",
        power: Power::Free,
        reason: "whether Cursio speaks up through the system for the panes of this folder: a scratch project can be quiet",
    },
    Allowed {
        key: Key::NotifyBell,
        table: "notifications",
        name: "bell",
        power: Power::Free,
        reason: "whether a program's bell is told, for the panes of this folder",
    },
    Allowed {
        key: Key::NotifyPrograms,
        table: "notifications",
        name: "programs",
        power: Power::Free,
        reason: "whether what a program asks to be told (agents do) is told, for the panes of this folder",
    },
    Allowed {
        key: Key::NotifyFinishedAfter,
        table: "notifications",
        name: "finished_after",
        power: Power::Free,
        reason: "how long a command runs before its end is told: a folder of long builds wants more seconds",
    },
    Allowed {
        key: Key::NotifyAgentIdle,
        table: "notifications",
        name: "agent_idle",
        power: Power::Free,
        reason: "how long an agent is quiet before it is told to be done or waiting: some projects have slow agents",
    },
    Allowed {
        key: Key::WorktreeCleanDays,
        table: "",
        name: "worktree_clean_days",
        power: Power::Free,
        reason: "how many days after a merge the Worktree of a Task of this project is cleaned away, where nothing in it would be lost: a project of big builds wants it soon, one that is revisited wants it never",
    },
    Allowed {
        key: Key::WorktreeIdleDays,
        table: "",
        name: "worktree_idle_days",
        power: Power::Free,
        reason: "how many days a Worktree of a Task of this project may lie unused before it is cleaned away, where nothing in it would be lost: a busy project wants a few weeks, a slow one a year",
    },
    Allowed {
        key: Key::ThreadBackground,
        table: "",
        name: "thread_background",
        power: Power::Free,
        reason: "what stands behind the Threads of this project, its empty room and its conversation: a scene that says which project a person is in, at a glance",
    },
];

// The table is held to its own rules where it is compiled: no more than `MOST_ROWS` rows, a reason for each, and each row where its
// key says it is (`Key::row` reads it by that place).
const _: () = {
    assert!(ALLOWED.len() <= MOST_ROWS);
    let mut at = 0;
    while at < ALLOWED.len() {
        assert!(!ALLOWED[at].reason.is_empty());
        assert!(ALLOWED[at].key as usize == at);
        at += 1;
    }
};

impl Key {
    /// Every key, in the order of `ALLOWED`. For the tests that go through all of them.
    #[cfg(any(test, test_support))]
    pub const ALL: [Key; 11] = [
        Key::DefaultChatAgent,
        Key::ChatTools,
        Key::Checkpoints,
        Key::NotifyEnabled,
        Key::NotifyBell,
        Key::NotifyPrograms,
        Key::NotifyFinishedAfter,
        Key::NotifyAgentIdle,
        Key::WorktreeCleanDays,
        Key::WorktreeIdleDays,
        Key::ThreadBackground,
    ];

    /// The row of the allow-list for it.
    pub fn row(self) -> &'static Allowed {
        &ALLOWED[self as usize]
    }

    /// The key as the file says it: `chat_tools`, `notifications.bell`.
    pub fn path(self) -> String {
        let row = self.row();
        if row.table.is_empty() { row.name.to_string() } else { format!("{}.{}", row.table, row.name) }
    }

    /// The key that a table and a name of the file stand for, if a project may say it.
    pub fn of(table: &str, name: &str) -> Option<Key> {
        ALLOWED.iter().find(|row| row.table == table && row.name == name).map(|row| row.key)
    }
}

/// The words of what a project may change, for a line that says it may not change another.
fn what_may_differ() -> String {
    ALLOWED.iter().map(|row| row.key.path()).collect::<Vec<_>>().join(", ")
}

/// How much a level gives: none, what only looks, the panes and the browser, and those and the screen.
pub(super) fn rank(level: ChatTools) -> u8 {
    match level {
        ChatTools::None => 0,
        ChatTools::Read => 1,
        ChatTools::Panes => 2,
        ChatTools::All => 3,
    }
}

/// Whether a project's level would give a Thread more than the general one: the table says `chat_tools` may not (`Power`).
fn above_general(asked: ChatTools, general: ChatTools) -> bool {
    Key::ChatTools.row().power == Power::NotAboveGeneral && rank(asked) > rank(general)
}

/// The level that a project's own choice comes to: what was asked, or the general level where the ask is above it. The settings window
/// asks it before it writes a level for a project, so that its switch never writes what the layer would not hold.
pub fn lowered(asked: ChatTools, general: ChatTools) -> ChatTools {
    if above_general(asked, general) { general } else { asked }
}

/// The most letters of a project's name that are drawn: a longer one is cut at the last whole letter (`graphemes::head`).
pub const NAME_MOST: usize = 40;

/// The most letters of a project's logo: one picture (a family of emoji is seven letters) or a few letters of text. A longer one is cut as a name is.
pub const LOGO_MOST: usize = 8;

/// What a person says of a project besides the settings that may differ, and why a project may say each. They are not on `ALLOWED`: nothing is general for them to differ from. Only the test that
/// pins the list reads it.
#[cfg(any(test, test_support))]
pub const ABOUT: [(&str, &str); 3] = [
    ("name", "what the project is called wherever Cursio draws it, where the name of its folder is not what the person calls it"),
    ("logo", "a mark that stands before the name wherever it is drawn: one picture or a few letters that tell the project apart at a glance"),
    ("removed", "whether Cursio leaves the project out of its lists: the folder and its Worktrees stay on the disk, and its name and logo are kept for the day it is put back"),
];

/// What a project's table says of the project itself: its name, its logo, and whether it is taken out of the lists. Left out, a project is drawn by the name of its folder, with no logo, and is listed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct About {
    pub name: Option<String>,
    pub logo: Option<String>,
    pub removed: bool,
}

/// A word of a project's table that is text on one line: without the spaces round it, cut at `most` letters (to the last whole one), and none where it is blank, has a line break or another
/// control character in it, or is no text.
fn text_of(value: &toml::Value, most: usize) -> Option<String> {
    let text = value.as_str()?.trim();
    if text.is_empty() || text.contains(char::is_control) {
        return None;
    }
    let cut = crate::graphemes::head(text, most).trim_end();
    (!cut.is_empty()).then(|| cut.to_string())
}

/// A number of days of a project's table: a whole number, 0 or more, held to the most that the general setting waits (`MOST_CLEAN_DAYS`), as the general number is.
fn days_of(value: &toml::Value) -> Option<u32> {
    let days = u32::try_from(value.as_integer()?).ok()?;
    Some(days.min(super::MOST_CLEAN_DAYS))
}

/// What one project's table says of the notifications, key by key.
#[derive(Clone, Debug, Default, PartialEq)]
struct Notify {
    enabled: Option<bool>,
    bell: Option<bool>,
    programs: Option<bool>,
    finished_after: Option<u64>,
    agent_idle: Option<u64>,
}

/// What one project's table says, key by key: a key that is left out, or that was wrong, is the general one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Table {
    default_chat_agent: Option<String>,
    chat_tools: Option<ChatTools>,
    checkpoints: Option<bool>,
    notifications: Notify,
    worktree_clean_days: Option<u32>,
    worktree_idle_days: Option<u32>,
    thread_background: Option<ThreadBackground>,
    about: About,
}

impl Table {
    /// Reads one table of the file, key by key: what is wrong with one key is told, and does not take the others with it.
    fn read(label: &str, table: &toml::Table, problems: &mut Vec<String>) -> Table {
        let mut kept = Table::default();
        for (key, value) in table {
            match key.as_str() {
                "default_chat_agent" => match value.as_str().map(str::trim) {
                    Some(name) if !name.is_empty() && !name.contains(char::is_control) => kept.default_chat_agent = Some(name.to_string()),
                    _ => problems.push(format!("{label}.default_chat_agent is not the name of an agent: the general one is used")),
                },
                "chat_tools" => match value.as_str().and_then(ChatTools::parse) {
                    Some(level) => kept.chat_tools = Some(level),
                    None => problems.push(format!("{label}.chat_tools is not none, read, panes or all: the general level is used")),
                },
                "checkpoints" => match value.as_bool() {
                    Some(on) => kept.checkpoints = Some(on),
                    None => problems.push(format!("{label}.checkpoints is not true or false: the general one is used")),
                },
                "notifications" => kept.read_notifications(label, value, problems),
                "worktree_clean_days" => match days_of(value) {
                    Some(days) => kept.worktree_clean_days = Some(days),
                    None => problems.push(format!("{label}.worktree_clean_days is not a number of days, 0 or more: the general one is used")),
                },
                "worktree_idle_days" => match days_of(value) {
                    Some(days) => kept.worktree_idle_days = Some(days),
                    None => problems.push(format!("{label}.worktree_idle_days is not a number of days, 0 or more: the general one is used")),
                },
                "thread_background" => match value.as_str().and_then(ThreadBackground::from_word) {
                    Some(setting) => kept.thread_background = Some(setting),
                    None => problems.push(format!("{label}.thread_background is not a background (glyphs, off, aurora, dots, dusk or the key of a plugin's scene): the general one is used")),
                },
                "name" => match text_of(value, NAME_MOST) {
                    Some(name) => kept.about.name = Some(name),
                    None => problems.push(format!("{label}.name is not a name (words on one line): the name of the folder is used")),
                },
                "logo" => match text_of(value, LOGO_MOST) {
                    Some(logo) => kept.about.logo = Some(logo),
                    None => problems.push(format!("{label}.logo is not a logo (one picture or a few letters on one line): none is drawn")),
                },
                "removed" => match value.as_bool() {
                    Some(gone) => kept.about.removed = gone,
                    None => problems.push(format!("{label}.removed is not true or false: the project stays in the lists")),
                },
                other => problems.push(format!("{label}.{other} is not a setting that a project can change ({}): ignored, and left in the file", what_may_differ())),
            }
        }
        kept
    }

    fn read_notifications(&mut self, label: &str, value: &toml::Value, problems: &mut Vec<String>) {
        let toml::Value::Table(table) = value else {
            problems.push(format!("{label}.notifications is not a table: ignored"));
            return;
        };
        for (key, value) in table {
            let at = format!("{label}.notifications.{key}");
            let on = |slot: &mut Option<bool>, problems: &mut Vec<String>| match value.as_bool() {
                Some(on) => *slot = Some(on),
                None => problems.push(format!("{at} is not true or false: the general one is used")),
            };
            let seconds = |slot: &mut Option<u64>, problems: &mut Vec<String>| match value.as_integer().and_then(|number| u64::try_from(number).ok()) {
                Some(number) => *slot = Some(number),
                None => problems.push(format!("{at} is not a number of seconds, 0 or more: the general one is used")),
            };
            match key.as_str() {
                "enabled" => on(&mut self.notifications.enabled, problems),
                "bell" => on(&mut self.notifications.bell, problems),
                "programs" => on(&mut self.notifications.programs, problems),
                "finished_after" => seconds(&mut self.notifications.finished_after, problems),
                "agent_idle" => seconds(&mut self.notifications.agent_idle, problems),
                _ => problems.push(format!("{at} is not a setting that a project can change ({}): ignored, and left in the file", what_may_differ())),
            }
        }
    }
}

/// One `[projects."FOLDER"]` of the file.
#[derive(Clone, Debug, PartialEq)]
struct Entry {
    /// The folder as the file wrote it: what a change to the table is written under.
    key: String,
    /// The same, as a path that is cleaned (`~` taken for the home folder, `.`, `..` and trailing slashes gone).
    folder: PathBuf,
    table: Table,
}

/// The `[projects]` of the config: each table is read, and kept or not, by itself, so that one that is wrong is told and the
/// others hold (and so does the rest of the file, which a wrong word in this table must never take down).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Projects {
    entries: Vec<Entry>,
    /// What is wrong with the tables, a line each. Every line was said in the log as the file was read.
    pub problems: Vec<String>,
}

/// What a folder is on the disk, whatever it is called: device and inode, which are the same through a link, a `..`, a trailing slash
/// and the other case of a name where the disk does not tell cases apart. None where the folder is not there or is not a folder.
#[cfg(unix)]
fn identity(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::metadata(path).ok().filter(|meta| meta.is_dir())?;
    Some((meta.dev(), meta.ino()))
}

/// The same on Windows: the serial number of the volume and the number of the folder on it (`os_query::file_identity`), which are the same through a junction, a `..`, a trailing backslash, the short name that the
/// system keeps for a long one and the other case of a name. Where the folder cannot be opened, or the volume numbers nothing, there is none, and the words of the path are all that is compared.
#[cfg(windows)]
fn identity(path: &Path) -> Option<(u64, u64)> {
    std::fs::metadata(path).ok().filter(|meta| meta.is_dir())?;
    crate::os_query::file_identity(path)
}

/// A path as words only: `.` and the trailing slash are gone, and a `..` takes the component before it (a `..` at the root has nothing
/// to take). No disk is looked at.
pub(super) fn cleaned(path: &Path) -> PathBuf {
    let mut kept = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if !kept.pop() && !path.has_root() {
                    kept.push("..");
                }
            }
            other => kept.push(other.as_os_str()),
        }
    }
    kept
}

impl Projects {
    /// Reads the `projects` of the file. Anything may be there: a value that is no table of folders is told and leaves none.
    pub(super) fn read(value: Option<&toml::Value>, home: Option<&Path>) -> Projects {
        let mut projects = Projects::default();
        let Some(value) = value else {
            return projects;
        };
        let toml::Value::Table(folders) = value else {
            projects.problems.push("projects is not a table of folders ([projects.\"/path/to/folder\"]): all of it is ignored".to_string());
            projects.say();
            return projects;
        };
        for (key, table) in folders {
            let label = format!("projects.\"{key}\"");
            let Some(folder) = crate::projects::expand_root(key, home).map(|folder| cleaned(&folder)) else {
                projects.problems.push(format!("{label} is not a folder (a path from the root, /…, or from the home folder, ~/…): ignored, and left in the file"));
                continue;
            };
            // The whole disk and the home folder are no project (`projects.rs`), and a table of either would hold for every pane.
            if folder.parent().is_none() || home.is_some_and(|home| crate::os_fs::same_place(&cleaned(home), &folder)) {
                projects.problems.push(format!("{label} is the whole disk or the home folder, which is no project: ignored, and left in the file"));
                continue;
            }
            let toml::Value::Table(table) = table else {
                projects.problems.push(format!("{label} is not a table: ignored, and left in the file"));
                continue;
            };
            let table = Table::read(&label, table, &mut projects.problems);
            projects.entries.push(Entry { key: key.clone(), folder, table });
        }
        projects.say();
        projects
    }

    /// Puts the tables in the order the file wrote them. `read` walks the parsed table, which keeps its keys in the order of their names and not of the file; the lists that are said to be in the order
    /// of the file (`project_tables`, `projects_given_words`) and the folder that two tables name as deeply as each other ("the first of the file's names", `entry_for`) go by the file's own order, which
    /// only the text has. A table that the text cannot name stays after the others, as it was.
    pub(super) fn in_file_order(&mut self, text: &str) {
        if self.entries.len() < 2 {
            return;
        }
        let Ok(document) = text.parse::<toml_edit::DocumentMut>() else { return };
        let Some(written) = document.get("projects").and_then(toml_edit::Item::as_table_like) else { return };
        let order: Vec<&str> = written.iter().map(|(key, _)| key).collect();
        self.entries.sort_by_key(|entry| order.iter().position(|key| *key == entry.key).unwrap_or(usize::MAX));
    }

    /// The lines that were found go to the log, once for each reading of the file.
    fn say(&self) {
        for line in &self.problems {
            note!("config: {line}");
        }
    }

    /// After the whole file is read: what a table says that the general settings do not allow it, told once and not applied
    /// (`Config::for_folder` applies the same rule each time it is asked).
    pub(super) fn settle(&mut self, general: &Config) {
        let level = general.chat_tools();
        let mut told = Vec::new();
        for entry in &self.entries {
            if let Some(asked) = entry.table.chat_tools
                && above_general(asked, level)
            {
                told.push(format!(
                    "projects.\"{}\".chat_tools is {}, above the general level, {}: the general level is used until it is raised for every project",
                    entry.key,
                    asked.word(),
                    level.word()
                ));
            }
        }
        for line in &told {
            note!("config: {line}");
        }
        self.problems.extend(told);
    }

    /// Whether there is a table at all: with none, no folder is looked at. For the tests.
    #[cfg(any(test, test_support))]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The folders that have a table, as the file wrote them. For the tests.
    #[cfg(any(test, test_support))]
    pub fn keys(&self) -> impl Iterator<Item = &str> {
        self.entries.iter().map(|entry| entry.key.as_str())
    }

    /// The table that is of exactly this folder, and of none above it or of the project it is a copy of: what a person says OF a project (`About`) is of that project alone. The words of the
    /// folder are compared as the file wrote it cleaned, with no look at the disk.
    fn entry_of(&self, folder: &Path) -> Option<&Entry> {
        if self.entries.is_empty() {
            return None;
        }
        let folder = cleaned(folder);
        self.entries.iter().find(|entry| crate::os_fs::same_place(&entry.folder, &folder))
    }

    /// The table that holds for `dir` (see the head of this file for which). `home` is what `~` stands for where the project is looked for.
    fn entry_for(&self, dir: &Path, home: Option<&Path>) -> Option<&Entry> {
        if self.entries.is_empty() || !dir.is_absolute() {
            return None;
        }
        // The places that say which project a pane is in: its folder (as written, and as the disk has it) and the ones above, and the
        // same of the project it is a copy of, which is where a task's worktree finds the table of the project it was made from.
        let real = crate::os_fs::canonical(dir).unwrap_or_else(|_| cleaned(dir));
        let mut places: Vec<PathBuf> = Vec::new();
        for start in [cleaned(dir), real, crate::projects::main_project_of(dir, home)] {
            for above in start.ancestors() {
                if !places.iter().any(|known| known == above) {
                    places.push(above.to_path_buf());
                }
            }
        }
        let ids: Vec<Option<(u64, u64)>> = places.iter().map(|place| identity(place)).collect();
        let mut best: Option<(usize, &Entry)> = None;
        for entry in &self.entries {
            let id = identity(&entry.folder);
            // Where the disk gives no identity (a folder that cannot be opened on Windows), a table written with a link to the project (a junction, a symbolic link) is the
            // project's by where the link leads, as the places of the pane are (they are `real` above).
            let leads_to = crate::os_fs::canonical(&entry.folder).ok();
            let holds = places.iter().zip(&ids).any(|(place, seen)| {
                crate::os_fs::same_place(place, &entry.folder)
                    || leads_to.as_deref().is_some_and(|real| crate::os_fs::same_place(place, real))
                    || (id.is_some() && *seen == id)
            });
            // Of two that hold, the deeper folder is the nearer one, as the disk has it; of two as deep, the first of the file's names.
            let depth = leads_to.as_deref().unwrap_or(&entry.folder).components().count();
            if holds && best.is_none_or(|(deepest, _)| depth > deepest) {
                best = Some((depth, entry));
            }
        }
        best.map(|(_, entry)| entry)
    }
}

/// What a folder sees of the settings that may differ: the general value, or the project's where its table says one. What a place of the
/// window reads, instead of `Config`, for a thing that happens in a folder.
#[derive(Clone, Debug, PartialEq)]
pub struct View {
    /// The agent that a new Thread starts with: its name or id in the catalogue. None: the first that is ready.
    pub default_chat_agent: Option<String>,
    /// What the agent of a new Thread is given of Cursio's tools.
    pub chat_tools: ChatTools,
    checkpoints: Option<bool>,
    pub notifications: NotificationConfig,
    /// Days after a merge when the Worktree of a Task is cleaned away (0 is off), and days unused when it is.
    pub worktree_clean_days: u32,
    pub worktree_idle_days: u32,
    /// What stands behind the Threads of the folder: the setting `thread_background`, or the project's own word for it (`chat_ui::backdrops::worn_in`).
    pub thread_background: ThreadBackground,
    set: Vec<Key>,
    key: Option<String>,
}

impl View {
    /// What every folder sees where no table speaks.
    fn general(config: &Config) -> View {
        View {
            default_chat_agent: config.default_chat_agent.clone(),
            chat_tools: config.chat_tools(),
            checkpoints: config.checkpoints,
            notifications: config.notifications.clone(),
            worktree_clean_days: config.worktree_clean_days,
            worktree_idle_days: config.worktree_idle_days,
            thread_background: config.thread_background.clone(),
            set: Vec::new(),
            key: None,
        }
    }

    /// Whether the Thread of a folder keeps the files at each turn: unless this says no (`Config::checkpoints_in_chats`).
    pub fn checkpoints_in_chats(&self) -> bool {
        self.checkpoints != Some(false)
    }

    /// Whether the hooks of an agent in a terminal pane keep them: only when this says yes (`Config::checkpoints_in_hooks`).
    pub fn checkpoints_in_hooks(&self) -> bool {
        self.checkpoints == Some(true)
    }

    /// Whether the project's table says this key and it holds (a `chat_tools` above the general level does not hold).
    pub fn is_set(&self, key: Key) -> bool {
        self.set.contains(&key)
    }

    /// Whether this view has the value of `key` that `general` has. A project that says a key with the very value the general settings have still says it (`is_set`):
    /// the general value may change and the project's stays, so what a page tells of the key is `is_set`, and this only says that the two are the same now.
    pub fn same_as(&self, general: &View, key: Key) -> bool {
        match key {
            Key::DefaultChatAgent => self.default_chat_agent == general.default_chat_agent,
            Key::ChatTools => self.chat_tools == general.chat_tools,
            Key::Checkpoints => self.checkpoints == general.checkpoints,
            Key::NotifyEnabled => self.notifications.enabled == general.notifications.enabled,
            Key::NotifyBell => self.notifications.bell == general.notifications.bell,
            Key::NotifyPrograms => self.notifications.programs == general.notifications.programs,
            Key::NotifyFinishedAfter => self.notifications.finished_after == general.notifications.finished_after,
            Key::NotifyAgentIdle => self.notifications.agent_idle == general.notifications.agent_idle,
            Key::WorktreeCleanDays => self.worktree_clean_days == general.worktree_clean_days,
            Key::WorktreeIdleDays => self.worktree_idle_days == general.worktree_idle_days,
            Key::ThreadBackground => self.thread_background == general.thread_background,
        }
    }

    /// The folder that the table that holds was written under, if one does.
    pub fn project_key(&self) -> Option<&str> {
        self.key.as_deref()
    }
}

impl Config {
    /// The settings of a folder: each key that may differ (`ALLOWED`) as the project's table says it, over the general one. Where no
    /// table is of this folder or above it, or of the project it is a copy of, it is the general value, and nothing is looked at.
    pub fn for_folder(&self, folder: &Path) -> View {
        self.for_folder_at(folder, crate::procinfo::home().as_deref())
    }

    /// `for_folder` where `~` of the file is the folder given, so that a test does not depend on the home of whoever runs it.
    pub(super) fn for_folder_at(&self, folder: &Path, home: Option<&Path>) -> View {
        let mut view = View::general(self);
        let Some(entry) = self.projects.entry_for(folder, home) else {
            return view;
        };
        view.key = Some(entry.key.clone());
        let table = &entry.table;
        if let Some(name) = &table.default_chat_agent {
            view.default_chat_agent = Some(name.clone());
            view.set.push(Key::DefaultChatAgent);
        }
        // Never above the general level: a project turns tools down, and turning them up is the general step.
        if let Some(asked) = table.chat_tools
            && !above_general(asked, view.chat_tools)
        {
            view.chat_tools = asked;
            view.set.push(Key::ChatTools);
        }
        if let Some(on) = table.checkpoints {
            view.checkpoints = Some(on);
            view.set.push(Key::Checkpoints);
        }
        for (key, set) in [
            (Key::WorktreeCleanDays, table.worktree_clean_days.map(|days| view.worktree_clean_days = days).is_some()),
            (Key::WorktreeIdleDays, table.worktree_idle_days.map(|days| view.worktree_idle_days = days).is_some()),
        ] {
            if set {
                view.set.push(key);
            }
        }
        if let Some(setting) = &table.thread_background {
            view.thread_background = setting.clone();
            view.set.push(Key::ThreadBackground);
        }
        let (here, says) = (&mut view.notifications, &table.notifications);
        for (key, set) in [
            (Key::NotifyEnabled, says.enabled.map(|on| here.enabled = on).is_some()),
            (Key::NotifyBell, says.bell.map(|on| here.bell = on).is_some()),
            (Key::NotifyPrograms, says.programs.map(|on| here.programs = on).is_some()),
            (Key::NotifyFinishedAfter, says.finished_after.map(|seconds| here.finished_after = seconds).is_some()),
            (Key::NotifyAgentIdle, says.agent_idle.map(|seconds| here.agent_idle = seconds).is_some()),
        ] {
            if set {
                view.set.push(key);
            }
        }
        view
    }

    /// What no table changes: the settings for a thing that is in no folder. The same as `for_folder` of a folder that has no table.
    pub fn general_view(&self) -> View {
        View::general(self)
    }

    /// The fewest seconds that a command has to run, in any folder, to be told of when it ends: the general number or a project's own,
    /// whichever is less (0 is Off, and is no number). A terminal lets a command through when it ran this long, and the folder of the pane
    /// says the rest, so that a project that wants fewer seconds than the general number is heard.
    pub fn finished_after_anywhere(&self) -> u64 {
        shortest(self.notifications.finished_after, self.projects.entries.iter().map(|entry| entry.table.notifications.finished_after))
    }

    /// The fewest seconds of quiet, in any folder, after which an agent that says nothing of itself is told to be done or waiting: the
    /// general number or a project's own, whichever is less (0 is Off). How often the window looks for such agents is set by it.
    pub fn agent_idle_anywhere(&self) -> u64 {
        shortest(self.notifications.agent_idle, self.projects.entries.iter().map(|entry| entry.table.notifications.agent_idle))
    }

    /// Whether the table of any project says a background of its own: where none does, no Thread has to ask which project it is in (`chat_ui::backdrops::worn_in`).
    pub fn projects_say_thread_background(&self) -> bool {
        self.projects.entries.iter().any(|entry| entry.table.thread_background.is_some())
    }

    /// What the file says of the project at `folder` itself (its own table; the folders under it are not it): nothing, for a project that has no table or says none of the three.
    pub fn project_about(&self, folder: &Path) -> About {
        self.projects.entry_of(folder).map(|entry| entry.table.about.clone()).unwrap_or_default()
    }

    /// What the project is called where it is drawn: the name that was given it, else the name of its folder (`projects::name_of`), and for a folder that was made for a Thread with no project, which keeps its
    /// date and id on the disk, the two words that every place says for it (`thread_scratch::display_name`).
    pub fn project_name(&self, folder: &Path) -> String {
        self.projects.entry_of(folder).and_then(|entry| entry.table.about.name.clone()).unwrap_or_else(|| {
            if let Some(words) = crate::thread_scratch::display_name(folder) {
                return words;
            }
            crate::projects::name_of(folder)
        })
    }

    /// The logo that was given the project, if one was.
    pub fn project_logo(&self, folder: &Path) -> Option<&str> {
        self.projects.entry_of(folder)?.table.about.logo.as_deref()
    }

    /// The words that draw the project: its logo and a space before its name, or the name alone. A project that was given neither is its folder's name, as it always was.
    pub fn project_label(&self, folder: &Path) -> String {
        match self.project_logo(folder) {
            Some(logo) => format!("{logo} {}", self.project_name(folder)),
            None => self.project_name(folder),
        }
    }

    /// Whether the project was taken out of the lists (`removed = true`).
    pub fn project_removed(&self, folder: &Path) -> bool {
        self.projects.entry_of(folder).is_some_and(|entry| entry.table.about.removed)
    }

    /// The folders that were taken out of the lists, in the order of the file.
    pub fn projects_removed(&self) -> Vec<PathBuf> {
        self.projects.entries.iter().filter(|entry| entry.table.about.removed).map(|entry| entry.folder.clone()).collect()
    }

    /// The folders that were given a name or a logo, in the order of the file.
    pub fn projects_given_words(&self) -> Vec<PathBuf> {
        self.projects.entries.iter().filter(|entry| entry.table.about.name.is_some() || entry.table.about.logo.is_some()).map(|entry| entry.folder.clone()).collect()
    }

    /// The folder as the file wrote it in the header of the table of that project, if it has one: what a change to its table is written under, so that a project is never given a second table.
    pub fn project_table_key(&self, folder: &Path) -> Option<&str> {
        self.projects.entry_of(folder).map(|entry| entry.key.as_str())
    }

    /// Every table of a project that the file has and that holds, each as the file wrote its folder and as a cleaned path, in the order of the file: what a list of the settings that projects say for
    /// themselves walks, so that the project of a table that is no longer in any list is walked too. A table that was ignored (not a folder, the whole disk, the home folder) is none.
    pub fn project_tables(&self) -> Vec<(String, PathBuf)> {
        self.projects.entries.iter().map(|entry| (entry.key.clone(), entry.folder.clone())).collect()
    }
}

/// The least of the numbers that are on, of the general one and of what the projects say; 0 where none is.
fn shortest(general: u64, projects: impl Iterator<Item = Option<u64>>) -> u64 {
    std::iter::once(general).chain(projects.flatten()).filter(|seconds| *seconds > 0).min().unwrap_or(0)
}

#[cfg(all(test, windows))]
mod identity_tests;
