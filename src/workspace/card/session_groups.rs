//! The Sessions list in groups (`Group by` in its funnel): the ways a person can ask for, the order of the groups, which of them are folded to
//! their head, and the layout the list draws from that, a head over each group and its rows under it.
//!
//! A group is a VIEW of the rows that the list shows already (`session_rows::Arranged`, cut by `rest_shown`): the same rows, the newest first
//! inside a group, put under heads. What the list counts, searches and tells (the foot's `More sessions`, the counts of the archived and of the
//! untitled, the keys) is the flat list's own, so grouping can neither hide a session nor add one. A list that is not grouped, and has no group
//! of the person's own, has no head and is drawn as it always was.
//!
//! The groups a person makes himself (`Mine`, kept in the marks file) come first, in the order he gave, and a session in one is listed whatever
//! the cut says, so that a group is never short of a session that it holds. The sessions in none stand under the groups of the way, or, where
//! there is no way, under a head `Ungrouped`.
//!
//! Everything here is plain data in and out, so that the order of the groups and what a row is grouped under are tested without a window:
//! `layout` takes the rows with what the groups need to know of each (`Row`), and gives back the entries to draw. Where a session ran
//! (`Where`) is read from the disk once for each folder, by the caller.

use super::session_rows::agent_key;
use super::session_show::Show;
use crate::config::SessionGroups;
use crate::projects;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::SystemTime;

/// How tall the head of a group is, in design points: the word, how many rows, the chevron, and at the end the button of the group's menu.
pub(super) const HEAD_HEIGHT: f32 = 30.0;

/// What the list is put in groups by, in the order the funnel lists the ways.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum GroupBy {
    /// One run of rows, no head: the list as it always was.
    #[default]
    Off,
    /// The project each session ran in: a worktree is in the project it belongs to.
    Project,
    /// The folder each session ran in: a worktree is a folder of its own.
    Folder,
    /// The day the session was written to last.
    Updated,
    /// Whether the session came back after it was archived, was archived, or is an earlier one.
    Status,
    /// Where it ran: in the project's own folder, in a worktree, or in a plain folder.
    Environment,
    /// The agent that made it.
    Agent,
}

impl GroupBy {
    /// Every way, in the order of the funnel's lines.
    pub(super) const WAYS: [GroupBy; 7] = [Self::Off, Self::Project, Self::Folder, Self::Updated, Self::Status, Self::Environment, Self::Agent];

    /// What the layout file, the scripts and the ids of the groups call the way.
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Off => "none",
            Self::Project => "project",
            Self::Folder => "folder",
            Self::Updated => "updated",
            Self::Status => "status",
            Self::Environment => "environment",
            Self::Agent => "agent",
        }
    }

    /// The way that a key names; an unknown key (a layout of a newer build) is no grouping.
    pub(super) fn from_key(key: &str) -> Self {
        Self::WAYS.into_iter().find(|way| way.key() == key).unwrap_or_default()
    }

    /// What the funnel's line says.
    pub(super) fn label(self) -> &'static str {
        match self {
            Self::Off => tr_const!("None"),
            Self::Project => tr_const!("Project"),
            Self::Folder => tr_const!("Folder"),
            Self::Updated => tr_const!("Updated"),
            Self::Status => tr_const!("Status"),
            Self::Environment => tr_const!("Environment"),
            Self::Agent => tr_const!("Agent"),
        }
    }

    /// Whether a row's place has to be read from the disk (`place_of`) to put it in a group of this way.
    pub(super) fn reads_places(self) -> bool {
        matches!(self, Self::Project | Self::Environment)
    }
}

/// How the groups of a list are ordered, and which are folded: what the window keeps of grouping (`SessionGroups` in the layout file), and with it what the rows say under
/// `Show` (`session_show`), which is kept in the same place.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct View {
    pub by: GroupBy,
    /// The groups stand in the order the person gave them, and not by what was written to last.
    pub by_hand: bool,
    /// The order the person gave, for each way (by its key): the ids of the groups, the first at the top.
    pub order: BTreeMap<String, Vec<String>>,
    /// The ids of the groups that are folded to their head.
    pub folded: BTreeSet<String>,
    /// Which of the five things a row can say are switched on.
    pub show: Show,
}

impl View {
    /// What the layout file kept.
    pub(super) fn from_saved(saved: &SessionGroups) -> Self {
        View {
            by: GroupBy::from_key(&saved.by),
            by_hand: saved.by_hand,
            order: saved.order.clone(),
            folded: saved.collapsed.iter().cloned().collect(),
            show: Show::from_saved(saved.show.as_deref()),
        }
    }

    /// What the layout file keeps: nothing for a list that is as it begins.
    pub(super) fn saved(&self) -> SessionGroups {
        SessionGroups {
            by: if self.by == GroupBy::Off { String::new() } else { self.by.key().to_string() },
            by_hand: self.by_hand,
            order: self.order.iter().filter(|(_, ids)| !ids.is_empty()).map(|(way, ids)| (way.clone(), ids.clone())).collect(),
            collapsed: self.folded.iter().cloned().collect(),
            show: self.show.saved(),
        }
    }

    /// Folds the group, or opens it again.
    pub(super) fn toggle_fold(&mut self, id: &str) {
        if !self.folded.remove(id) {
            self.folded.insert(id.to_string());
        }
    }

    /// Puts the group `id` one place up (`step` is -1) or down (1) among `shown`, the ids of the groups as the list stands now, and keeps that order
    /// whole for the way, so that a group that comes later is not put before the ones that were placed. Whether anything moved.
    pub(super) fn move_group(&mut self, shown: &[String], id: &str, step: isize) -> bool {
        let Some(at) = shown.iter().position(|one| one == id) else { return false };
        let to = at as isize + step;
        if to < 0 || to as usize >= shown.len() {
            return false;
        }
        let mut ids = shown.to_vec();
        ids.swap(at, to as usize);
        self.order.insert(self.by.key().to_string(), ids);
        self.by_hand = true;
        true
    }
}

/// What kind of place a session ran in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Env {
    /// A folder that is no git project.
    #[default]
    Plain,
    /// The folder of a git project itself.
    Main,
    /// A worktree of a project: the isolated checkout of a task.
    Worktree,
}

impl Env {
    fn label(self) -> &'static str {
        match self {
            Self::Plain => tr_const!("Plain folder"),
            Self::Main => tr_const!("Main folder"),
            Self::Worktree => tr_const!("Worktree"),
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Main => "main",
            Self::Worktree => "worktree",
        }
    }
}

/// Where a session ran, as the groups need it. The folder is known from the session; the project and the kind are read from the disk, once for each
/// folder (`place_of`), and only for the ways that ask (`GroupBy::reads_places`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Where {
    pub folder: String,
    pub folder_name: String,
    pub project: String,
    pub project_name: String,
    pub env: Env,
}

/// Where a session ran: its folder alone, for the ways that need nothing more.
pub(super) fn folder_of(cwd: &Path) -> Where {
    // The folder that was made for a Thread with no project is called by its two words, as its chip and its tab call it (`thread_scratch::display_name`).
    let folder_name = crate::thread_scratch::display_name(cwd).unwrap_or_else(|| projects::name_of(cwd));
    Where { folder: cwd.to_string_lossy().into_owned(), folder_name, ..Where::default() }
}

/// `folder_of`, where `home_name` is what the assistant is called now when the folder is the one that was made for it alone: the group is called by that name, and not by the last part of the
/// folder, which is the name the assistant had when the folder was made. The folder itself, which is what the group is kept under, is as it was.
pub(super) fn folder_of_named(cwd: &Path, home_name: Option<String>) -> Where {
    let mut place = folder_of(cwd);
    if let Some(name) = home_name {
        place.folder_name = name;
    }
    place
}

/// Where a session ran, with its project and what kind of place the folder is, read from the disk: a worktree is in the project that it belongs to
/// (a copy that was archived is found by the folder it was made in), a folder that is no git project is a project of its own.
pub(super) fn place_of(cwd: &Path, home: Option<&Path>) -> Where {
    let mut place = folder_of(cwd);
    let (root, name, env) = match projects::project_of(cwd, None, home) {
        Some((project, Some(_))) => (project.root, project.name, Env::Worktree),
        Some((project, None)) => {
            let env = if project.kind == projects::Kind::Git { Env::Main } else { Env::Plain };
            (project.root, project.name, env)
        }
        None => match projects::infer_copy_root(cwd) {
            Some((project, _)) => {
                let name = projects::name_of(&project);
                (project, name, Env::Worktree)
            }
            None => (cwd.to_path_buf(), crate::thread_scratch::display_name(cwd).unwrap_or_else(|| projects::name_of(cwd)), Env::Plain),
        },
    };
    place.project = root.to_string_lossy().into_owned();
    place.project_name = name;
    place.env = env;
    place
}

/// Where a session stands among the earlier ones, for the way `Status`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Phase {
    /// Not archived.
    #[default]
    Earlier,
    /// Archived, and its agent has written to it since: a row of the list again.
    Back,
    /// Archived and listed.
    Archived,
}

/// What the groups need to know of one row of the list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Row {
    /// Its place among the items of the list.
    pub at: usize,
    /// When its agent wrote to it last.
    pub updated: Option<SystemTime>,
    pub agent: String,
    pub phase: Phase,
    pub place: Where,
    /// The group of the person's own that it is in (`Mine::id`), where it is in one that is there.
    pub mine: Option<String>,
}

/// A group that the person made: what the marks file kept of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Mine {
    pub id: String,
    pub name: String,
}

/// What the layout is made from.
pub(super) struct Input<'a> {
    /// The pinned rows, in the order of the list: all of them are listed.
    pub pinned: &'a [Row],
    /// The others, in the order of the list; `most` of them are listed, and every one that is in a group of the person's own besides.
    pub rest: &'a [Row],
    pub most: usize,
    pub view: &'a View,
    pub now: SystemTime,
    /// Seconds east of UTC, for the days of the way `Updated`.
    pub offset: i64,
    /// The groups of the person's own, in the order they stand.
    pub mine: &'a [Mine],
    /// Whether the list is cut by words, an agent or the like: a group of his that holds nothing of what is left has no head then.
    pub narrowed: bool,
}

/// What a group is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    /// The pinned rows, which stand out of the groups.
    Pinned,
    /// A group of the way the list is grouped by.
    Auto,
    /// The rows that no group of the person's holds, where the list has groups of his own and no way.
    Rest,
    /// A group that the person made.
    Mine,
}

/// One group: what its head says and the rows under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Section {
    /// What the group is kept under (folded, ordered): `pinned`, `rest`, `mine:` and the group's id, or the way's key and the group's own, `project:/work/api`.
    pub id: String,
    pub label: String,
    pub kind: Kind,
    /// Its rows, as places among the items, in the order they are drawn.
    pub rows: Vec<usize>,
}

/// One thing the list draws, top to bottom.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Entry {
    /// The head of the group at this place among `Layout::sections`.
    Head(usize),
    /// A row, by its place among the items.
    Row(usize),
}

/// What the list draws.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Layout {
    pub sections: Vec<Section>,
    pub entries: Vec<Entry>,
    /// The rows that are drawn, as places among the items, in the order they are drawn: what a key walks.
    pub rows: Vec<usize>,
    /// How many of the others the cut left out, which `More sessions` counts.
    pub hidden: usize,
}

impl Layout {
    /// Whether the list has heads at all.
    pub(super) fn grouped(&self) -> bool {
        !self.sections.is_empty()
    }

    /// Where the row at this place among the drawn rows stands among the entries.
    pub(super) fn entry_of_row(&self, row: usize) -> Option<usize> {
        self.entries.iter().enumerate().filter(|(_, entry)| matches!(entry, Entry::Row(_))).nth(row).map(|(at, _)| at)
    }
}

/// Today, Yesterday, the days before that in the week, in the month, and the rest: which of these a time is, by the calendar days of the person's clock
/// (`offset` is seconds east of UTC). A time that is ahead of this clock (two clocks that differ) is today.
fn day_of(now: SystemTime, at: Option<SystemTime>, offset: i64) -> (usize, &'static str) {
    let day = |time: SystemTime| -> i64 {
        let secs = match time.duration_since(SystemTime::UNIX_EPOCH) {
            Ok(since) => since.as_secs() as i64,
            Err(before) => -(before.duration().as_secs() as i64),
        };
        (secs + offset).div_euclid(86_400)
    };
    let Some(at) = at else { return (4, tr_const!("Older")) };
    match day(now) - day(at) {
        ..=0 => (0, tr_const!("Today")),
        1 => (1, tr_const!("Yesterday")),
        2..=6 => (2, tr_const!("This week")),
        7..=29 => (3, tr_const!("This month")),
        _ => (4, tr_const!("Older")),
    }
}

/// The id and the words of the group a row is in, for a way.
fn group_of(by: GroupBy, row: &Row, now: SystemTime, offset: i64) -> (String, String) {
    match by {
        GroupBy::Off => (String::new(), String::new()),
        GroupBy::Project => (row.place.project.clone(), row.place.project_name.clone()),
        GroupBy::Folder => (row.place.folder.clone(), row.place.folder_name.clone()),
        GroupBy::Updated => {
            let (number, words) = day_of(now, row.updated, offset);
            (number.to_string(), tr!(words).to_string())
        }
        GroupBy::Status => match row.phase {
            Phase::Back => ("back".to_string(), tr!("Active again").to_string()),
            Phase::Archived => ("archived".to_string(), tr!("Archived").to_string()),
            Phase::Earlier => ("earlier".to_string(), tr!("Past sessions").to_string()),
        },
        GroupBy::Environment => (row.place.env.key().to_string(), tr!(row.place.env.label()).to_string()),
        GroupBy::Agent => (agent_key(&row.agent), row.agent.clone()),
    }
}

/// What two ids of a group are held against each other by: the id itself, except that on Windows, which does not tell `C:\Work\App` from `c:/work/app` (`os_fs::same_place`), the folder or the
/// project of a way that groups by a place is read as that rule reads it, so that rows that spell one folder two ways are one group. Only a path with a drive or a share is read so: a folder that
/// an agent wrote as a Unix path (a WSL or a remote session) is told apart by its case, as it always was. Made once for each row, not once for each pair.
#[cfg(windows)]
fn group_key(by: GroupBy, id: &str) -> String {
    let of_this_machine = |place: &str| place.starts_with("\\\\") || place.starts_with("//") || matches!(place.as_bytes(), [drive, b':', ..] if drive.is_ascii_alphabetic());
    match id.split_once(':') {
        Some((way, place)) if matches!(by, GroupBy::Project | GroupBy::Folder) && of_this_machine(place) => format!("{way}:{}", crate::os_fs::place_key(place)),
        _ => id.to_string(),
    }
}

#[cfg(not(windows))]
fn group_key(_by: GroupBy, id: &str) -> String {
    id.to_string()
}

/// The groups of a way for the rows `rows`, each with its newest row's time, in the order the rows came.
fn auto_sections(by: GroupBy, rows: &[&Row], now: SystemTime, offset: i64) -> Vec<(Section, Option<SystemTime>)> {
    let mut sections: Vec<(Section, Option<SystemTime>)> = Vec::new();
    let mut keys: Vec<String> = Vec::new();
    for row in rows {
        let (id, label) = group_of(by, row, now, offset);
        let id = format!("{}:{id}", by.key());
        let key = group_key(by, &id);
        match keys.iter().position(|have| *have == key) {
            Some(at) => {
                let (section, newest) = &mut sections[at];
                section.rows.push(row.at);
                if row.updated > *newest {
                    *newest = row.updated;
                }
            }
            None => {
                keys.push(key);
                sections.push((Section { id, label, kind: Kind::Auto, rows: vec![row.at] }, row.updated));
            }
        }
    }
    sections
}

/// What the list draws: the rows that are listed, and, when the list is in groups, a head over each group.
///
/// With no way and no group, the pinned rows and then the others, in one run, as the list was before groups. In groups, the pinned rows are the
/// first group, then the person's own groups in the order he gave them, and under them the groups of the way, the one with the newest row first,
/// or in the order that the person gave (`View::by_hand`; a group that the order does not name comes after the ones it names). Where there is
/// no way, the rows that are in none of his groups stand under `Ungrouped`. The rows of a folded group are not drawn.
///
/// The cut (`most`) counts the rows that are in none of the person's groups: the ones that are in one are listed whatever it says, and `hidden`
/// is what it left out.
pub(super) fn layout(input: &Input) -> Layout {
    let mut taken = 0usize;
    let listed: Vec<&Row> = input
        .rest
        .iter()
        .filter(|row| {
            if row.mine.is_some() {
                return true;
            }
            taken += 1;
            taken <= input.most
        })
        .collect();
    let hidden = input.rest.len() - listed.len();
    let by = input.view.by;
    if by == GroupBy::Off && input.mine.is_empty() {
        let rows: Vec<usize> = input.pinned.iter().chain(listed.iter().copied()).map(|row| row.at).collect();
        return Layout { entries: rows.iter().map(|&at| Entry::Row(at)).collect(), rows, hidden, sections: Vec::new() };
    }
    let mut sections: Vec<Section> = Vec::new();
    if !input.pinned.is_empty() {
        sections.push(Section { id: "pinned".to_string(), label: tr!("Pinned").to_string(), kind: Kind::Pinned, rows: input.pinned.iter().map(|row| row.at).collect() });
    }
    // His own groups: one with nothing in it keeps its head (it is a place to drop a row on), unless the list is cut to what he looked for.
    for group in input.mine {
        let rows: Vec<usize> = listed.iter().filter(|row| row.mine.as_deref() == Some(group.id.as_str())).map(|row| row.at).collect();
        if rows.is_empty() && input.narrowed {
            continue;
        }
        sections.push(Section { id: format!("mine:{}", group.id), label: group.name.clone(), kind: Kind::Mine, rows });
    }
    let others: Vec<&Row> = listed.iter().copied().filter(|row| row.mine.is_none()).collect();
    if by == GroupBy::Off {
        if !others.is_empty() {
            sections.push(Section { id: "rest".to_string(), label: tr!("Ungrouped").to_string(), kind: Kind::Rest, rows: others.iter().map(|row| row.at).collect() });
        }
    } else {
        let mut groups = auto_sections(by, &others, input.now, input.offset);
        match input.view.by_hand.then(|| input.view.order.get(by.key())).flatten() {
            Some(order) => {
                let place = |id: &str| order.iter().position(|one| one == id).unwrap_or(usize::MAX);
                groups.sort_by_key(|(section, _)| place(&section.id));
            }
            // The newest first; groups of one time stay as the rows came.
            None => groups.sort_by_key(|(_, newest)| std::cmp::Reverse(*newest)),
        }
        sections.extend(groups.into_iter().map(|(section, _)| section));
    }
    let mut entries = Vec::new();
    let mut rows = Vec::new();
    for (place, section) in sections.iter().enumerate() {
        entries.push(Entry::Head(place));
        if input.view.folded.contains(&section.id) {
            continue;
        }
        for &at in &section.rows {
            entries.push(Entry::Row(at));
            rows.push(at);
        }
    }
    Layout { sections, entries, rows, hidden }
}

/// The head of a group of a project or of a folder that another head of the list is called as well says where its folder is, after its name (`cursio · cursio-dev`: `projects::tell_apart`), so that
/// two heads are never the same words. What the group is kept under (its id) is not touched: a fold and an order stay with the folder. `home` is what a folder that is under it says as `~`.
pub(super) fn told_apart(by: GroupBy, sections: &mut [Section], home: Option<&Path>) {
    if !matches!(by, GroupBy::Project | GroupBy::Folder) {
        return;
    }
    let prefix = format!("{}:", by.key());
    let told = projects::told_by(sections, home, |section| {
        let place = section.id.strip_prefix(&prefix).filter(|_| section.kind == Kind::Auto)?;
        Some(projects::Named { label: &section.label, root: Path::new(place), computer: None })
    });
    for (section, place) in sections.iter_mut().zip(told) {
        if let Some(place) = place {
            section.label = projects::with_place(&section.label, Some(&place));
        }
    }
}

#[cfg(test)]
#[path = "session_groups_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "session_group_scratch_tests.rs"]
mod scratch_tests;

#[cfg(test)]
#[path = "session_group_alike_tests.rs"]
mod alike_tests;

#[cfg(test)]
#[path = "session_group_home_tests.rs"]
mod home_tests;

#[cfg(test)]
mod text_folding_tests;
