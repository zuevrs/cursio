//! The sessions of omp to go back to, as the picker lists them (`/resume`): the rows made of what `sessions` reads of omp's own folder, in the
//! groups of the day (Today, Yesterday, This week, Earlier), and the preview that goes at the side of the lit one (what was asked first and
//! how it ended, read from the file and never more than `PREVIEW_CHARS` of each). Nothing here draws or asks omp anything. The file is
//! omp's: it is read and never written, and a session is never deleted from here (his answer to the question of deleting).

use super::picker::{Action, Badge, Do, Glance, Group, Item, Layout, Mood, Props, Size};
use crate::assets;
use crate::elapsed;
use crate::sessions::{self, Opening, Past, Product, Reach};
use std::path::Path;
use std::time::SystemTime;

/// Which sessions are listed: those of the Thread's folder, or those of every folder omp has kept any in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Scope {
    Folder,
    All,
}

impl Scope {
    pub(super) fn other(self) -> Scope {
        match self {
            Scope::Folder => Scope::All,
            Scope::All => Scope::Folder,
        }
    }

    /// What a report says of it.
    #[cfg(test)]
    pub(super) fn word(self) -> &'static str {
        match self {
            Scope::Folder => "folder",
            Scope::All => "all",
        }
    }

    pub(super) fn folder_label(self) -> &'static str {
        tr!("This folder")
    }

    pub(super) fn all_label(self) -> &'static str {
        tr!("All projects")
    }

    /// The same two choices one step shorter, for a sheet that has not the room for the whole words (`foot.rs`, `fix200` t1): words the window already uses for them,
    /// `Folder` and `All` (the Sessions panel's own chip), kept beside the whole ones so that no list of the foot's own is made.
    pub(super) fn folder_short(self) -> &'static str {
        tr!("Folder")
    }

    pub(super) fn all_short(self) -> &'static str {
        tr!("All")
    }
}

/// How many sessions are listed at most: the newest. A list is not a transcript: more than this is a search away.
pub(super) const MOST_SESSIONS: usize = 200;

/// How many characters of what was asked and what was answered the preview shows, each.
pub(super) const PREVIEW_CHARS: usize = 1200;

/// The groups of the list, by the day a session was last written to.
pub(super) const DAYS: [&str; 4] = [tr_const!("Today"), tr_const!("Yesterday"), tr_const!("This week"), tr_const!("Earlier")];

/// Which of `DAYS` a session of `at` is in, by the calendar days of the person's clock (`offset` is seconds east of UTC): the same day is
/// Today, the one before Yesterday, the five before that This week, and anything older Earlier. A time that is ahead of this clock (two
/// clocks that differ) is Today.
pub(super) fn day_of(now: SystemTime, at: SystemTime, offset: i64) -> usize {
    let day = |time: SystemTime| -> i64 {
        let secs = match time.duration_since(SystemTime::UNIX_EPOCH) {
            Ok(since) => since.as_secs() as i64,
            Err(before) => -(before.duration().as_secs() as i64),
        };
        (secs + offset).div_euclid(86_400)
    };
    match day(now) - day(at) {
        ..=0 => 0,
        1 => 1,
        2..=6 => 2,
        _ => 3,
    }
}

/// The folder as a person reads it: the home folder is `~`.
pub(super) fn folder_words(folder: &Path, home: Option<&Path>) -> String {
    if let Some(rest) = home.and_then(|home| folder.strip_prefix(home).ok()) {
        return if rest.as_os_str().is_empty() { "~".to_string() } else { crate::os_paths::tilde_form(rest) };
    }
    folder.display().to_string()
}

/// What the disk says of a session that the list shows: how big its file is, and where the main button opens it (`Past::opening_from`: the folder of the session is told from the Thread's by following the links of both). Both are
/// asked of the disk, so they are asked where the list is read, off the window's thread (`facts_of`), and the rows are made of them without asking anything (`props`): a folder that does not answer holds the reading of the list, and not a frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::chat_ui) struct Facts {
    pub size: Option<u64>,
    pub opens: Opening,
}

/// The facts of each of `pasts`, in their order. `thread` is the folder that the Thread's program said it works in. It asks the disk, so it is called off the window's thread.
pub(super) fn facts_of(pasts: &[Past], thread: Option<&Path>) -> Vec<Facts> {
    pasts
        .iter()
        .map(|past| Facts { size: past.file.as_ref().and_then(|file| std::fs::metadata(file).ok()).map(|meta| meta.len()), opens: past.opening_from(thread) })
        .collect()
}

/// One row of the list. `current` is the id of the session that this Thread is in now; `facts` say where the main button opens the row (the card of the session's agent and the folder the Thread works in decide) and
/// how big the file is. A row that opens in a new tab says why BEFORE the press: in the list of this folder, where no row says its folder, it carries the last name of its own, as the list of all projects carries the whole
/// folder of every row.
fn row(past: &Past, facts: Facts, scope: Scope, current: Option<&str>, now: SystemTime, offset: i64, home: Option<&Path>) -> Item {
    let Facts { size, opens } = facts;
    let is_current = current == Some(past.id.as_str());
    let folder = folder_words(&past.cwd, home);
    let mut badges = Vec::new();
    if is_current {
        badges.push(Badge::new(tr!("current"), Mood::Good, tr!("This Thread is in this session")));
    }
    Item {
        id: id_of(past),
        label: past.title.clone(),
        detail: match (scope, opens) {
            (Scope::All, _) => folder.clone(),
            (Scope::Folder, Opening::NewTab) => sessions::folder_name(&past.cwd),
            (Scope::Folder, Opening::Here) => String::new(),
        },
        facts: vec![
            elapsed::span(now.duration_since(past.at).map_or(0, |gone| gone.as_secs())),
            size.map(|bytes| crate::chat_tools::size_words(bytes as usize)).unwrap_or_default(),
        ],
        badges,
        group: day_of(now, past.at, offset),
        tip: format!("{} \u{b7} {folder}", elapsed::ago_at(now, past.at)),
        current: is_current,
        also: format!("{folder} {}", past.id),
        opens,
        ..Item::default()
    }
}

/// The picker of the sessions: `sessions` is the newest first, as `sessions::earlier` lists them, and `facts` is what the disk said of each (`facts_of`: asked off the window's thread, where the rows are made without a disk). A session is never listed
/// twice (omp writes one file for a session, but a folder that is a link to another is read twice), the first of its id is the one.
pub(super) fn props(sessions: &[Past], facts: &[Facts], scope: Scope, current: Option<&str>, now: SystemTime, home: Option<&Path>, folder: &str) -> Props {
    props_in(sessions, facts, scope, current, now, sessions::utc_offset(now), home, folder)
}

/// `props` for a Thread that has said no folder, with the facts read as they are on this computer, on a clock that is `offset` seconds east of UTC (a test says which, so that its days do not depend on where it runs).
#[cfg(test)]
pub(super) fn props_with(sessions: &[Past], scope: Scope, current: Option<&str>, now: SystemTime, offset: i64, home: Option<&Path>, folder: &str) -> Props {
    props_in(sessions, &facts_of(sessions, None), scope, current, now, offset, home, folder)
}

/// `props` on a clock that is `offset` seconds east of UTC. A session that has no facts (they are in the order of `sessions`) has none of its size and is opened where the Thread is.
#[allow(clippy::too_many_arguments)] // what the rows are made against: the list and what the disk said of it, the scope, this Thread's session, the clock, the home folder and the name of the folder
pub(super) fn props_in(sessions: &[Past], facts: &[Facts], scope: Scope, current: Option<&str>, now: SystemTime, offset: i64, home: Option<&Path>, folder: &str) -> Props {
    let mut seen: Vec<&str> = Vec::new();
    let items: Vec<Item> = sessions
        .iter()
        .enumerate()
        .filter(|(_, past)| {
            let fresh = !seen.contains(&past.id.as_str());
            seen.push(&past.id);
            fresh
        })
        .take(MOST_SESSIONS)
        .map(|(at, past)| row(past, facts.get(at).copied().unwrap_or_default(), scope, current, now, offset, home))
        .collect();
    let placeholder = match scope {
        Scope::Folder => tr_f!("Search sessions in {folder}\u{2026}", folder = folder),
        Scope::All => tr!("Search all sessions\u{2026}").to_string(),
    };
    Props {
        title: tr!("Resume a session").to_string(),
        subtitle: match scope {
            Scope::Folder => tr!("Sessions of omp in this folder").to_string(),
            Scope::All => tr!("Sessions of omp in every folder").to_string(),
        },
        placeholder,
        icon: assets::HISTORY,
        noun: tr_const!("sessions"),
        size: Size::Lg,
        layout: Layout::Cards,
        columns: Vec::new(),
        groups: DAYS.iter().map(|day| Group { label: tr!(*day).to_string() }).collect(),
        items,
        actions: actions(scope),
        empty: match scope {
            Scope::Folder => tr!("No sessions in this folder yet").to_string(),
            Scope::All => tr!("No sessions yet").to_string(),
        },
        ..Props::default()
    }
}

/// What is given back for a session: its file, which is what omp opens a session by; its id stands in for one that has no file here.
pub(super) fn id_of(past: &Past) -> String {
    past.file.as_ref().map_or_else(|| past.id.clone(), |file| file.to_string_lossy().into_owned())
}

/// The buttons of the foot: the scope, Close, New tab and Resume, the main one, last. Resume goes back to the session in this Thread (Return);
/// New tab (Command-Return) opens it as the Sessions panel does for a row of it, and leaves this Thread as it is. On a row that this Thread cannot go to (a session of
/// another folder, `Item::opens`) the sheet draws Return as New tab and no second button (`PickerSheet::foot_actions`): Resume would be a button that cannot do what it says.
pub(super) fn actions(scope: Scope) -> Vec<Action> {
    let _ = scope;
    vec![
        Action { what: Do::Scope, label: tr!("Scope").to_string(), key: tr!("Tab"), primary: false, left: true, off: None },
        Action { what: Do::Close, label: tr!("Close").to_string(), key: tr!("Esc"), primary: false, left: false, off: None },
        Action { what: Do::PickOther, label: tr!("New tab").to_string(), key: crate::keymap::live::chord_or("\u{2318}\u{21b5}", "ctrl-enter"), primary: false, left: false, off: None },
        Action { what: Do::Pick, label: tr!("Resume").to_string(), key: "\u{21b5}", primary: true, left: false, off: None },
    ]
}

/// The sessions of omp to list for `scope`, newest first. Reads files: it is called off the window's thread. A Thread's own session is among
/// them (it is being written to), marked as the one this Thread is in.
pub(super) fn list(folder: &Path, home: Option<&Path>, scope: Scope, now: SystemTime) -> Result<Vec<Past>, String> {
    list_within(folder, home, scope, now, Reach::ALL, MOST_SESSIONS + 100)
}

/// How many sessions the first read of the list holds at most: the newest, as many as fill the sheet with some to scroll through while the rest is read.
pub(in crate::chat_ui) const FIRST_SESSIONS: usize = 40;

/// The newest of what `list` gives, read from the newest files only (`sessions::FIRST_FILES` of the folder's, and the first `FIRST_SESSIONS` rows of all of them), so that the first rows of a
/// history of hundreds of files are known after a few dozen heads are read and not after all of them: the sheet lists them at once and reads the rest behind them (`rest_of`).
/// The rows are the first of `list`'s in the same order; a folder whose newest files are mostly of other folders (a session of a folder inside this one stands in its own) has fewer here than it has.
pub(super) fn list_first(folder: &Path, home: Option<&Path>, scope: Scope, now: SystemTime) -> Result<Vec<Past>, String> {
    let mut found = list_within(folder, home, scope, now, Reach::newest(sessions::FIRST_FILES), FIRST_SESSIONS)?;
    found.truncate(FIRST_SESSIONS);
    Ok(found)
}

/// `list` over `reach` files, and for the list of all folders at most `most` rows.
fn list_within(folder: &Path, home: Option<&Path>, scope: Scope, now: SystemTime, reach: Reach<'_>, most: usize) -> Result<Vec<Past>, String> {
    let Some(home) = home else { return Err("omp keeps its sessions in a folder that could not be found".to_string()) };
    if !home.join("sessions").is_dir() {
        return Ok(Vec::new());
    }
    let mut found = match scope {
        Scope::Folder => {
            let mut roots = vec![folder.to_path_buf()];
            if let Ok(real) = crate::os_fs::canonical(folder)
                && real != folder
            {
                roots.push(real);
            }
            crate::vendors::omp::omp_sessions(Product::Omp, &roots, home, now, true, reach)
        }
        Scope::All => crate::vendors::omp::omp_every_session(Product::Omp, home, now, true, reach, most),
    };
    found.sort_by_key(|past| std::cmp::Reverse(past.at));
    Ok(found)
}

/// The sessions of `whole`, the whole list, that the sheet does not list yet, with what the disk says of each (`facts_of`): the older ones, in the order `whole` has them, so many that the list is
/// at most `MOST_SESSIONS` long (`more_of`). `shown` is what the sheet lists. Reads files: it is called off the window's thread.
pub(super) fn rest_of(shown: &[Past], whole: Vec<Past>, thread: Option<&Path>) -> (Vec<Facts>, Vec<Past>) {
    let more = more_of(shown, whole);
    (facts_of(&more, thread), more)
}

/// What of `whole` is to be added to the end of `shown`: a row that is listed stays where it is and as it was read, and a row that is not listed comes after them, so that the rows that a person is
/// looking at do not move when the rest of the list comes in. A session that was written to between the two reads, and so stands above the rows that are listed now (omp's own session of a Thread
/// that is going on), is not added above them: it is the newest of the list the next time the sheet is opened. A session is listed once (by its id, as `props` makes the rows), and the list is at most
/// `MOST_SESSIONS` long.
pub(super) fn more_of(shown: &[Past], whole: Vec<Past>) -> Vec<Past> {
    let mut seen: std::collections::HashSet<String> = shown.iter().map(|past| past.id.clone()).collect();
    let oldest = shown.iter().map(|past| past.at).min();
    let room = MOST_SESSIONS.saturating_sub(seen.len());
    let mut more = Vec::new();
    for past in whole {
        if more.len() >= room {
            break;
        }
        if oldest.is_some_and(|oldest| past.at > oldest) || !seen.insert(past.id.clone()) {
            continue;
        }
        more.push(past);
    }
    more
}

/// What is read of a session's file for the pane at the side of the list.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Preview {
    /// What the person asked first.
    pub first: String,
    /// What was said last, by the agent.
    pub last: String,
    /// Whether the file could not be read (it was moved, or it is not a session of omp).
    pub unreadable: bool,
}

/// How far from the start and from the end of a file the preview reads: a session is as long as its work was, and the preview is two
/// pieces of it, so a file of a hundred megabytes costs what one of a few kilobytes does.
const READ_AT_MOST: u64 = 96 * 1024;

/// The first thing asked and the last thing said of the session in `file`, each cut at `PREVIEW_CHARS` characters whole.
pub(super) fn preview_of(file: &Path) -> Preview {
    let Some(head) = sessions::head_lines(file, READ_AT_MOST) else {
        return Preview { unreadable: true, ..Preview::default() };
    };
    let mut first = String::new();
    for line in &head {
        let Ok(record) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        let Some(message) = record.get("message").filter(|_| record.get("type").and_then(|kind| kind.as_str()) == Some("message")) else { continue };
        if message.get("role").and_then(|role| role.as_str()) == Some("user")
            && let Some(asked) = message.get("content").and_then(sessions::asked)
        {
            first = asked;
            break;
        }
    }
    let last = tail_lines(file, READ_AT_MOST)
        .iter()
        .rev()
        .find_map(|line| {
            let record = serde_json::from_str::<serde_json::Value>(line).ok()?;
            let message = record.get("message").filter(|_| record.get("type").and_then(|kind| kind.as_str()) == Some("message"))?;
            match message.get("role").and_then(|role| role.as_str()) {
                Some("assistant") => message.get("content").and_then(sessions::last_words),
                _ => None,
            }
        })
        .unwrap_or_default();
    Preview { first: cut(&first), last: cut(&last), unreadable: false }
}

/// A piece of what was said, at most `PREVIEW_CHARS` characters, never in the middle of a letter with its accents or a family of emoji, and
/// with an ellipsis where it was cut.
pub(super) fn cut(words: &str) -> String {
    let words = words.trim();
    if words.chars().count() <= PREVIEW_CHARS {
        return words.to_string();
    }
    format!("{}\u{2026}", crate::graphemes::head(words, PREVIEW_CHARS))
}

/// The whole lines among the last `limit` bytes of a file: the first of them is dropped when the read began in the middle of one.
fn tail_lines(path: &Path, limit: u64) -> Vec<String> {
    use std::io::{Read, Seek, SeekFrom};
    let Ok(mut file) = std::fs::File::open(path) else { return Vec::new() };
    let Ok(length) = file.metadata().map(|meta| meta.len()) else { return Vec::new() };
    let start = length.saturating_sub(limit);
    if file.seek(SeekFrom::Start(start)).is_err() {
        return Vec::new();
    }
    let mut bytes = Vec::new();
    if file.take(limit).read_to_end(&mut bytes).is_err() {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&bytes);
    let mut lines = text.lines();
    if start > 0 {
        lines.next();
    }
    lines.map(str::to_string).collect()
}

/// The pane at the side of the list for a session: its title, where and when and how big, and what was asked first and said last. Reads the
/// file: it is called off the window's thread.
pub(super) fn glance_of(past: &Past, now: SystemTime, home: Option<&Path>) -> Glance {
    let size = past.file.as_ref().and_then(|file| std::fs::metadata(file).ok()).map(|meta| meta.len());
    let preview = past.file.as_deref().map(preview_of).unwrap_or_default();
    glance_from(past, &preview, size, now, home)
}

/// `glance_of` with the file read already: what the pane says, as data.
pub(super) fn glance_from(past: &Past, preview: &Preview, size: Option<u64>, now: SystemTime, home: Option<&Path>) -> Glance {
    let mut facts = vec![
        (tr!("Folder").to_string(), folder_words(&past.cwd, home)),
        (tr!("Last used").to_string(), elapsed::ago_at(now, past.at)),
    ];
    if let Some(bytes) = size {
        facts.push((tr!("Size").to_string(), crate::chat_tools::size_words(bytes as usize)));
    }
    facts.push((tr!("Session").to_string(), crate::graphemes::head(&past.id, 8).to_string()));
    let mut turns = Vec::new();
    if preview.unreadable {
        turns.push(("".to_string(), tr!("This session's file could not be read.").to_string()));
    } else {
        if !preview.first.is_empty() {
            turns.push((tr!("You asked").to_string(), preview.first.clone()));
        }
        if !preview.last.is_empty() {
            turns.push((tr!("omp said last").to_string(), preview.last.clone()));
        }
    }
    Glance { title: past.title.clone(), facts, turns, chips: Vec::new(), warn: String::new(), unreadable: preview.unreadable }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::Product;
    use std::path::PathBuf;
    use std::time::Duration;

    /// Noon on the 27th of October 2026 in UTC.
    fn noon() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_793_102_400)
    }

    fn ago(secs: u64) -> SystemTime {
        noon() - Duration::from_secs(secs)
    }

    fn past(id: &str, title: &str, at: SystemTime, cwd: &str) -> Past {
        Past { product: Product::Omp, id: id.into(), title: title.into(), cwd: PathBuf::from(cwd), at, file: None, archived: false, named: false }
    }

    fn ids(list: &[Past]) -> Vec<&str> {
        list.iter().map(|past| past.id.as_str()).collect()
    }

    #[test]
    fn what_is_added_to_a_list_is_the_older_rows_after_the_listed_ones_and_nothing_above_them() {
        let shown = vec![past("a", "A", ago(60), "/w"), past("b", "B", ago(120), "/w")];
        // The whole list: the two that are listed, one older, and one that was written to since the first read (it stands above the listed rows now).
        let whole = vec![past("n", "New", ago(10), "/w"), past("a", "A", ago(60), "/w"), past("b", "B", ago(120), "/w"), past("c", "C", ago(180), "/w"), past("d", "D", ago(240), "/w")];
        assert_eq!(ids(&more_of(&shown, whole)), ["c", "d"], "the older rows, in their order; the rows that stand stay as they are and the newer one is left for the next time");
    }

    #[test]
    fn an_empty_first_part_takes_the_whole_list_and_a_session_is_added_once() {
        let whole = vec![past("a", "A", ago(60), "/w"), past("a", "A again", ago(61), "/w"), past("b", "B", ago(120), "/w")];
        assert_eq!(ids(&more_of(&[], whole)), ["a", "b"], "nothing is listed: every row is new, and a session that is in the list twice is listed once (the first of its id)");
    }

    #[test]
    fn the_rows_of_a_list_that_grew_begin_with_the_rows_it_had_each_in_its_place_and_its_group() {
        // The newest rows are of today and of yesterday; the older ones that join them are of yesterday, of this week and of earlier.
        let first = vec![past("a", "A", ago(3_600), "/w"), past("b", "B", ago(7_200), "/w"), past("c", "C", ago(86_400), "/w")];
        let whole = vec![
            first[0].clone(),
            first[1].clone(),
            first[2].clone(),
            past("d", "D", ago(90_000), "/w"),
            past("e", "E", ago(4 * 86_400), "/w"),
            past("f", "F", ago(40 * 86_400), "/w"),
        ];
        let grown: Vec<Past> = first.iter().cloned().chain(more_of(&first, whole)).collect();
        let before = props_in(&first, &[], Scope::Folder, None, noon(), 0, None, "w");
        let after = props_in(&grown, &[], Scope::Folder, None, noon(), 0, None, "w");
        let places = |props: &Props| props.items.iter().map(|item| (item.id.clone(), item.group)).collect::<Vec<_>>();
        assert_eq!(after.items.len(), 6);
        assert_eq!(places(&after)[..3], places(&before)[..], "the rows that were listed are the first rows, in their order and in their groups");
        let laid = |props: &Props| super::super::picker::shown(props, "").lines;
        assert_eq!(laid(&after)[..laid(&before).len()], laid(&before)[..], "and the lines that were drawn are the first lines now: nothing that stood moves when the older rows come");
    }

    #[test]
    fn the_list_with_what_is_added_is_never_longer_than_the_most_that_the_sheet_lists() {
        let shown: Vec<Past> = (0..30).map(|at| past(&format!("s{at}"), "S", ago(60 + at), "/w")).collect();
        let whole: Vec<Past> = (0..400).map(|at| past(&format!("s{at}"), "S", ago(60 + at), "/w")).collect();
        let more = more_of(&shown, whole);
        assert_eq!(shown.len() + more.len(), MOST_SESSIONS);
        assert_eq!(more.first().map(|past| past.id.as_str()), Some("s30"), "the rows that follow the listed ones");
    }

    /// An omp home with `count` sessions of `/w` in the folder omp files them in, the newest called `Session 000`, each a minute older than the one before it.
    fn home_with(name: &str, count: usize) -> PathBuf {
        let home = crate::testkit::scratch::fresh(&format!("resume-first-{name}"));
        let dir = home.join("sessions").join("--w--");
        std::fs::create_dir_all(&dir).unwrap();
        let now = sessions::wall_now();
        for at in 0..count {
            let path = dir.join(format!("2026-10-27T09-00-00-000Z_s{at:04}.jsonl"));
            let lines = [
                format!(r#"{{"type":"title","title":"Session {at:03}"}}"#),
                format!(r#"{{"type":"session","id":"s{at:04}","cwd":"/w"}}"#),
                r#"{"type":"message","message":{"role":"user","content":"Go"}}"#.to_string(),
            ];
            std::fs::write(&path, lines.join("\n") + "\n").unwrap();
            std::fs::File::options().write(true).open(&path).unwrap().set_modified(now - Duration::from_secs(300 + 60 * at as u64)).unwrap();
        }
        home
    }

    #[test]
    fn the_first_read_is_the_front_of_the_whole_list_and_has_few_rows_of_a_long_history() {
        let home = home_with("front", 120);
        let now = sessions::wall_now();
        for scope in [Scope::Folder, Scope::All] {
            let first = list_first(Path::new("/w"), Some(&home), scope, now).unwrap();
            let whole = list(Path::new("/w"), Some(&home), scope, now).unwrap();
            assert_eq!(first.len(), FIRST_SESSIONS, "{scope:?}: only the newest");
            assert!(whole.len() > FIRST_SESSIONS, "{scope:?}: and the whole list has more");
            assert_eq!(ids(&first), ids(&whole[..first.len()]), "{scope:?}: the same rows in the same order, so that the rest can follow them");
        }
    }

    #[test]
    fn a_session_is_in_the_group_of_the_day_it_was_written_to_by_the_persons_own_clock() {
        // Noon: three hours ago is today, half past midnight is today, a quarter to midnight before is yesterday.
        assert_eq!(day_of(noon(), ago(3 * 3600), 0), 0);
        assert_eq!(day_of(noon(), ago(11 * 3600 + 30 * 60), 0), 0, "half past midnight");
        assert_eq!(day_of(noon(), ago(12 * 3600 + 15 * 60), 0), 1, "a quarter to midnight before");
        assert_eq!(day_of(noon(), ago(2 * 86_400), 0), 2);
        assert_eq!(day_of(noon(), ago(6 * 86_400), 0), 2, "the six days before are the week");
        assert_eq!(day_of(noon(), ago(7 * 86_400), 0), 3);
        assert_eq!(day_of(noon(), ago(400 * 86_400), 0), 3);
        // A time in the future (two clocks) is today.
        assert_eq!(day_of(noon(), noon() + Duration::from_secs(5 * 3600), 0), 0);
        // The same instants on a clock three hours east: 3 am the next morning, the day turns at 21:00 UTC.
        assert_eq!(day_of(noon(), ago(14 * 3600), 3 * 3600), 0, "22:00 UTC the day before is 01:00 here: today");
        assert_eq!(day_of(noon(), ago(16 * 3600), 3 * 3600), 1, "20:00 UTC the day before is 23:00 here: yesterday");
    }

    #[test]
    fn the_rows_are_the_sessions_in_the_order_given_each_once_with_the_time_and_the_group() {
        let sessions = [
            past("a", "Fix the build", ago(3 * 3600), "/w/cursio"),
            past("b", "Add a flag", ago(30 * 3600), "/w/cursio"),
            past("a", "Fix the build", ago(3 * 3600), "/w/cursio"),
            past("c", "Old idea", ago(30 * 86_400), "/w/other"),
        ];
        let p = props_with(&sessions, Scope::Folder, None, noon(), 0, Some(Path::new("/w")), "cursio");
        let rows: Vec<(&str, &str, usize)> = p.items.iter().map(|item| (item.label.as_str(), item.facts[0].as_str(), item.group)).collect();
        assert_eq!(rows, [("Fix the build", "3h", 0), ("Add a flag", "1d", 1), ("Old idea", "4w", 3)], "a session listed twice is one row");
        assert_eq!(p.groups.iter().map(|group| group.label.as_str()).collect::<Vec<_>>(), DAYS);
        assert!(p.items.iter().all(|item| item.detail.is_empty()), "in the folder's own view the row does not say the folder");
        assert_eq!(p.items[0].tip, "3h ago \u{b7} ~/cursio");
    }

    #[test]
    fn the_view_of_all_projects_says_the_folder_of_each_row_and_searches_it() {
        let sessions = [past("a", "Fix the build", ago(3600), "/w/cursio"), past("b", "Fix the build", ago(7200), "/w/other")];
        let p = props_with(&sessions, Scope::All, None, noon(), 0, Some(Path::new("/w")), "cursio");
        assert_eq!(p.items.iter().map(|item| item.detail.as_str()).collect::<Vec<_>>(), ["~/cursio", "~/other"]);
        assert_eq!(p.placeholder, "Search all sessions\u{2026}");
        let found = super::super::picker::shown(&p, "other");
        assert_eq!(found.items().collect::<Vec<_>>(), [1], "the folder is a word of the search");
    }

    #[test]
    fn a_row_of_another_folder_says_that_it_opens_in_a_new_tab_and_in_the_threads_own_list_says_its_folders_last_name() {
        let sessions = [past("a", "Fix the build", ago(3600), "/w/cursio"), past("b", "Old idea", ago(7200), "/w/other")];
        let thread = Some(Path::new("/w/cursio"));
        let home = Some(Path::new("/w"));
        // The list of the Thread's folder is read from the folder of its pane, which is the Thread's own as a rule; where it is not, the row of the other folder says where it is.
        let own = props_in(&sessions, &facts_of(&sessions, thread), Scope::Folder, None, noon(), 0, home, "cursio");
        assert_eq!(own.items.iter().map(|item| (item.opens, item.detail.as_str())).collect::<Vec<_>>(), [(Opening::Here, ""), (Opening::NewTab, "other")]);
        // All projects says the folder in words on every row, as it did; only what the main button does differs.
        let all = props_in(&sessions, &facts_of(&sessions, thread), Scope::All, None, noon(), 0, home, "cursio");
        assert_eq!(all.items.iter().map(|item| (item.opens, item.detail.as_str())).collect::<Vec<_>>(), [(Opening::Here, "~/cursio"), (Opening::NewTab, "~/other")]);
        // A Thread that has said no folder cannot be shown to be elsewhere than a session: every row is as it was.
        let none = props_in(&sessions, &facts_of(&sessions, None), Scope::Folder, None, noon(), 0, home, "cursio");
        assert!(none.items.iter().all(|item| item.opens == Opening::Here && item.detail.is_empty()));
    }

    #[test]
    fn the_rows_are_made_of_what_the_disk_said_when_the_list_was_read_and_ask_the_disk_nothing() {
        // The file is not there and the session is of the Thread's own folder: a row that asked the disk would have no size and would open here.
        let mut only = past("a", "Fix the build", ago(3600), "/w/cursio");
        only.file = Some(PathBuf::from("/w/cursio/not-there/session.jsonl"));
        let told = [Facts { size: Some(2048), opens: Opening::NewTab }];
        let p = props_in(std::slice::from_ref(&only), &told, Scope::Folder, None, noon(), 0, Some(Path::new("/w")), "cursio");
        assert_eq!(p.items[0].opens, Opening::NewTab, "where it opens is what was said");
        assert_eq!(p.items[0].facts[1], crate::chat_tools::size_words(2048), "and so is its size");
        // A session that has no facts is a row with no size that opens here: nothing is asked for it.
        let bare = props_in(std::slice::from_ref(&only), &[], Scope::Folder, None, noon(), 0, Some(Path::new("/w")), "cursio");
        assert_eq!((bare.items[0].opens, bare.items[0].facts[1].as_str()), (Opening::Here, ""));
    }

    #[test]
    fn the_session_that_this_thread_is_in_is_marked_and_the_buttons_name_where_they_go() {
        let sessions = [past("a", "Fix the build", ago(3600), "/w/cursio")];
        let p = props_with(&sessions, Scope::Folder, Some("a"), noon(), 0, None, "cursio");
        assert!(p.items[0].current && p.items[0].badges.iter().any(|badge| badge.text == "current"));
        assert_eq!(p.action(Do::Scope).map(|action| (action.label.as_str(), action.key)), Some(("Scope", "Tab")), "Tab swaps the two views, whichever is shown");
        assert_eq!(props_with(&sessions, Scope::All, None, noon(), 0, None, "cursio").action(Do::Scope).map(|action| action.label.as_str()), Some("Scope"));
        assert_eq!(p.action(Do::Pick).map(|action| (action.label.as_str(), action.primary)), Some(("Resume", true)));
        assert!(p.actions.last().is_some_and(|action| action.primary), "the main button is the last");
        assert_eq!(Scope::Folder.other(), Scope::All);
        assert_eq!(Scope::All.other(), Scope::Folder);
    }

    #[test]
    fn the_list_has_the_newest_two_hundred_and_says_what_an_empty_one_means() {
        let sessions: Vec<Past> = (0..MOST_SESSIONS + 20).map(|n| past(&n.to_string(), "A session", ago(60 * n as u64 + 60), "/w")).collect();
        assert_eq!(props_with(&sessions, Scope::Folder, None, noon(), 0, None, "w").items.len(), MOST_SESSIONS);
        let empty = props_with(&[], Scope::Folder, None, noon(), 0, None, "cursio");
        assert_eq!(empty.empty, "No sessions in this folder yet");
        assert_eq!(props_with(&[], Scope::All, None, noon(), 0, None, "cursio").empty, "No sessions yet");
    }

    #[test]
    fn the_folder_is_said_the_way_a_person_says_it() {
        assert_eq!(folder_words(Path::new("/Users/me/cursio"), Some(Path::new("/Users/me"))), "~/cursio");
        assert_eq!(folder_words(Path::new("/Users/me"), Some(Path::new("/Users/me"))), "~");
        assert_eq!(folder_words(Path::new("/opt/x"), Some(Path::new("/Users/me"))), "/opt/x");
        assert_eq!(folder_words(Path::new("/opt/x"), None), "/opt/x");
    }

    fn session_file(lines: &[&str]) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir().join(format!("cursio-resume-preview-{}-{}", std::process::id(), lines.len()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("2026-10-27T10-00-00-000Z_abc.jsonl");
        std::fs::write(&file, lines.join("\n") + "\n").unwrap();
        (dir, file)
    }

    #[test]
    fn the_preview_is_what_was_asked_first_and_what_was_said_last() {
        let (dir, file) = session_file(&[
            r#"{"type":"title","title":"Fix"}"#,
            r#"{"type":"session","id":"abc","cwd":"/w"}"#,
            r#"{"type":"message","message":{"role":"user","content":"Fix the flaky build"}}"#,
            r#"{"type":"message","message":{"role":"assistant","content":[{"type":"text","text":"Looking at it."}]}}"#,
            r#"{"type":"message","message":{"role":"user","content":"And the tests?"}}"#,
            r#"{"type":"message","message":{"role":"assistant","content":[{"type":"text","text":"All green now."},{"type":"toolCall","name":"bash"}]}}"#,
        ]);
        let preview = preview_of(&file);
        assert_eq!((preview.first.as_str(), preview.last.as_str(), preview.unreadable), ("Fix the flaky build", "All green now.", false));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_file_that_is_not_there_is_unreadable_and_a_long_message_is_cut_whole() {
        assert!(preview_of(Path::new("/nonexistent/session.jsonl")).unreadable);
        let long = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} ".repeat(PREVIEW_CHARS);
        let cut = cut(&long);
        assert!(cut.chars().count() <= PREVIEW_CHARS + 1 && cut.ends_with('\u{2026}'), "{}", cut.chars().count());
        assert!(!cut.trim_end_matches('\u{2026}').ends_with('\u{200d}'), "never in the middle of a family");
        assert_eq!(super::cut("  short  "), "short");
    }

    #[test]
    fn a_glance_of_a_file_that_could_not_be_read_says_so_so_that_it_can_be_read_again() {
        let session = past("a", "A", ago(60), "/w");
        let lost = glance_from(&session, &Preview { unreadable: true, ..Preview::default() }, None, noon(), None);
        assert!(lost.unreadable && lost.turns.iter().any(|(_, what)| what.contains("could not be read")), "{lost:?}");
        let found = glance_from(&session, &Preview { first: "Fix it".into(), last: "Done.".into(), unreadable: false }, Some(120), noon(), None);
        assert!(!found.unreadable && found.turns.len() == 2, "{found:?}");
    }

    #[test]
    fn the_end_of_a_big_file_is_read_without_its_partial_first_line() {
        let big = "x".repeat(200_000);
        let line = format!(r#"{{"type":"message","message":{{"role":"user","content":"{big}"}}}}"#);
        let last = r#"{"type":"message","message":{"role":"assistant","content":"The end."}}"#;
        let (dir, file) = session_file(&[&line, last, last]);
        let tail = tail_lines(&file, 4096);
        assert_eq!(tail, [last, last], "the line that the read began in the middle of is dropped");
        assert_eq!(preview_of(&file).last, "The end.");
        let _ = std::fs::remove_dir_all(dir);
    }
}
