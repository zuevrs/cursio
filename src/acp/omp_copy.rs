//! A copy of a session of omp, made so that a program of omp can go on from it (`fix174`, t4).
//!
//! omp has no way to be told "make another session of this one" by the session's id: its own `fork` takes the id of a MESSAGE of the session that
//! the program is in, answers `Invalid entry ID for forking` for anything else (the id of a session was sent as one for a long time), and moves the
//! program that runs it into the fork. What `session/fork` means for a Thread, a new session that begins as a copy of this one, is made here as
//! omp itself keeps one: the same rows in a file of a new id, whose header says whose copy it is (`parentSession`, the file of the original). The
//! program is then sent into the copy by its FILE (`switch_session`, which works for a file of the folder the program files in, and answers
//! `cancelled` for one of another folder: the real checks of 2026-11-02, C53 and C54), so the copy is made in that folder.
//!
//! The original is only read. A session that is being written to may end in half a row: that row is left out, so the copy is as whole as the
//! original was a moment ago. A copy is never written over another file, and one that cannot be made says why, in a word of `io_words`.

use crate::os_fs::OpenOptionsExt;
use serde_json::Value;
use std::collections::hash_map::RandomState;
use std::fs::{File, OpenOptions};
use std::hash::BuildHasher;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// The most bytes of a session that are copied: a file as big as this is a session of many hours with its pictures, and a copy of it would fill a disk
/// and keep a side waiting for minutes.
const COPY_AT_MOST: u64 = 512 << 20;

/// How many rows from the top of a file the header is looked for in: omp writes a `title` row first and the header second, pi the header first.
const HEADER_WITHIN: usize = 3;

/// The longest row that is read when only the top of a file is looked at.
const ROW_AT_MOST: u64 = 1 << 20;

/// What a copy is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    /// The file of the copy.
    pub path: PathBuf,
    /// The id the copy has in its header, which is what omp says it is in once it has gone to the file.
    pub id: String,
    /// The rows that were written, the header included.
    pub rows: usize,
    /// Whether the last row of the original was cut off in the middle (the agent was writing it) and was left out.
    pub left_out_last: bool,
}

/// Why no copy was made.
#[derive(Debug)]
pub enum Unmade {
    /// No file below the folders of omp's sessions has the id in its name.
    NotFound,
    /// The file has no header of a session in its first rows.
    NoHeader,
    /// The file is larger than `COPY_AT_MOST`: its size.
    TooBig(u64),
    /// A file of the name of the copy is there already: it is never written over.
    Exists(PathBuf),
    Io(std::io::Error),
}

impl Unmade {
    /// What is said of it to the engine, which puts it after `no session:` where a Thread's start fails: the agent's name, the session, and why.
    pub fn words(&self, who: &str, source: &str, root: &Path) -> String {
        let why = match self {
            Unmade::NotFound => format!("no file of it was found under {}", root.display()),
            Unmade::NoHeader => "its file has no header of a session".to_string(),
            Unmade::TooBig(bytes) => format!("its file is {} MiB, which is more than is copied", bytes >> 20),
            Unmade::Exists(path) => format!("{} is there already", path.display()),
            Unmade::Io(error) => crate::io_words::why(error),
        };
        format!("{who} could not copy the session {source}: {why}")
    }
}

/// An id for a new session, in the shape of omp's own (a version 7 UUID: the time in milliseconds first, then random bits), so that the copy sorts
/// among the sessions by the time it was made and is taken for a session of omp's by everything that reads one.
pub fn new_id(now: SystemTime) -> String {
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let millis = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
    let nanos = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    // `RandomState` is keyed at random for each process and each call, which is all the randomness that is wanted of an id and takes no crate.
    let a = RandomState::new().hash_one((nanos, std::process::id(), COUNTER.fetch_add(1, Ordering::Relaxed)));
    let b = RandomState::new().hash_one((a, nanos, COUNTER.fetch_add(1, Ordering::Relaxed)));
    let time = millis & 0xFFFF_FFFF_FFFF;
    let (rand_a, rand_b) = (a & 0x0FFF, b & 0x3FFF_FFFF_FFFF_FFFF);
    format!(
        "{:08x}-{:04x}-{:04x}-{:04x}-{:012x}",
        time >> 16,
        time & 0xFFFF,
        0x7000 | rand_a,
        0x8000 | (rand_b >> 48),
        rand_b & 0xFFFF_FFFF_FFFF
    )
}

/// The name omp gives the file of a session: the time as `2026-11-02T20-55-44-123Z`, an underscore, the id and `.jsonl`.
pub fn file_name(now: SystemTime, id: &str) -> String {
    let millis = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as i64;
    let (secs, ms) = (millis.div_euclid(1000), millis.rem_euclid(1000));
    let (year, month, day) = crate::zone::civil_from_days(secs.div_euclid(86_400));
    let rest = secs.rem_euclid(86_400);
    format!("{year:04}-{month:02}-{day:02}T{:02}-{:02}-{:02}-{ms:03}Z_{id}.jsonl", rest / 3600, rest % 3600 / 60, rest % 60)
}

/// Whether the file name `name` is the file of the session `id`: omp puts the time before the id, pi and older files may have the id alone.
fn is_file_of(name: &str, id: &str) -> bool {
    name.strip_suffix(".jsonl").is_some_and(|stem| stem == id || stem.strip_suffix(id).is_some_and(|before| before.ends_with('_')))
}

/// The file of the session `id` among the folders of `root` (`<root>/<folder>/<time>_<id>.jsonl`), found by the names of the files and no more: nothing
/// is opened to look for it. None for an id that could not be a name.
pub fn find(root: &Path, id: &str) -> Option<PathBuf> {
    if !crate::sessions::valid_session_id(id) {
        return None;
    }
    for folder in std::fs::read_dir(root).ok()?.flatten() {
        if !folder.file_type().is_ok_and(|kind| kind.is_dir()) {
            continue;
        }
        let Ok(inside) = std::fs::read_dir(folder.path()) else { continue };
        for entry in inside.flatten() {
            if entry.file_name().to_str().is_some_and(|name| is_file_of(name, id)) && entry.file_type().is_ok_and(|kind| kind.is_file()) {
                return Some(entry.path());
            }
        }
    }
    None
}

/// The first rows of a file, each cut at `ROW_AT_MOST`, at most `count` of them.
fn top_rows(path: &Path, count: usize) -> std::io::Result<Vec<Vec<u8>>> {
    let mut reader = BufReader::new(File::open(path)?);
    let mut rows = Vec::new();
    while rows.len() < count {
        let mut row = Vec::new();
        if (&mut reader).take(ROW_AT_MOST).read_until(b'\n', &mut row)? == 0 {
            break;
        }
        rows.push(row);
    }
    Ok(rows)
}

/// The header of a session among its first rows, as a value, and its place.
fn header_of(rows: &[Vec<u8>]) -> Option<(usize, Value)> {
    rows.iter().enumerate().find_map(|(at, row)| {
        let value: Value = serde_json::from_slice(row).ok()?;
        (value.get("type").and_then(Value::as_str) == Some("session")).then_some((at, value))
    })
}

/// The folder that the header of the session file `path` says the session was made in (`cwd`): none for a file that cannot be read, has no header among
/// its first rows, or says no folder. Only the top of the file is read.
pub fn header_cwd(path: &Path) -> Option<PathBuf> {
    let rows = top_rows(path, HEADER_WITHIN).ok()?;
    let (_, header) = header_of(&rows)?;
    header.get("cwd").and_then(Value::as_str).filter(|cwd| !cwd.is_empty()).map(PathBuf::from)
}

/// Makes the copy of the session in `original` as the session `new_id`, in `folder` (made if it is not there), at the time `now`. The header of the
/// copy is the original's with the new id and `parentSession` naming the original's file; every other row is written as it was, byte for byte.
pub fn make(original: &Path, folder: &Path, new_id: &str, now: SystemTime) -> Result<Made, Unmade> {
    let size = std::fs::metadata(original).map_err(Unmade::Io)?.len();
    if size > COPY_AT_MOST {
        return Err(Unmade::TooBig(size));
    }
    let mut reader = BufReader::new(File::open(original).map_err(Unmade::Io)?);
    std::fs::create_dir_all(folder).map_err(Unmade::Io)?;
    let path = folder.join(file_name(now, new_id));
    let mut out = match OpenOptions::new().write(true).create_new(true).mode(0o600).open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => return Err(Unmade::Exists(path)),
        Err(error) => return Err(Unmade::Io(error)),
    };
    let copied = copy_rows(&mut reader, &mut out, original, new_id);
    match copied {
        Ok((rows, left_out_last)) => Ok(Made { path, id: new_id.to_string(), rows, left_out_last }),
        Err(error) => {
            // What was written of a copy that failed is no session: it goes, and the original was never touched.
            drop(out);
            let _ = std::fs::remove_file(&path);
            Err(error)
        }
    }
}

/// The rows of `reader` into `out`: the header of a session among the first rows with its new id and its parent, the others as they were. A last
/// row with no end of line is whole only if it reads as JSON; one that does not is left out. How many rows, and whether the last was left out.
fn copy_rows(reader: &mut impl BufRead, out: &mut File, original: &Path, new_id: &str) -> Result<(usize, bool), Unmade> {
    let (mut rows, mut header_done, mut left_out_last) = (0usize, false, false);
    let mut row = Vec::new();
    for at in 0usize.. {
        row.clear();
        if reader.read_until(b'\n', &mut row).map_err(Unmade::Io)? == 0 {
            break;
        }
        let whole = row.ends_with(b"\n");
        if !whole && serde_json::from_slice::<Value>(&row).is_err() {
            left_out_last = true;
            break;
        }
        let mut rewritten = false;
        if !header_done
            && at < HEADER_WITHIN
            && let Ok(mut value) = serde_json::from_slice::<Value>(&row)
            && value.get("type").and_then(Value::as_str) == Some("session")
            && let Some(object) = value.as_object_mut()
        {
            object.insert("id".to_string(), Value::String(new_id.to_string()));
            object.insert("parentSession".to_string(), Value::String(original.to_string_lossy().into_owned()));
            row = serde_json::to_vec(&value).map_err(|error| Unmade::Io(error.into()))?;
            row.push(b'\n');
            (header_done, rewritten) = (true, true);
        }
        // A last row that is whole but has no end of line is given one, as every row of the file has.
        if !rewritten && !whole {
            row.push(b'\n');
        }
        out.write_all(&row).map_err(Unmade::Io)?;
        rows += 1;
    }
    if !header_done {
        return Err(Unmade::NoHeader);
    }
    out.flush().map_err(Unmade::Io)?;
    Ok((rows, left_out_last))
}

/// What a fork of the session `source` (by its id) comes to once omp has said where it files its sessions (`state` is its `get_state`): the copy,
/// made where the program files its own sessions because that is the only folder whose files omp opens by `switch_session`, or the plain words that
/// say why there is none. The original may be of any folder of omp's sessions: it is found by the name of its file.
pub fn fork_by_copy(source: &str, state: Option<&Value>, now: SystemTime) -> Result<Made, String> {
    let own_file = state.and_then(|data| data.get("sessionFile")).and_then(Value::as_str).filter(|file| !file.is_empty()).map(Path::new);
    let own_folder = own_file.and_then(Path::parent);
    let root = own_folder
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .or_else(|| crate::sessions::Homes::here().map(|homes| homes.omp.join("sessions")))
        .unwrap_or_default();
    let words = |error: Unmade| error.words("omp", source, &root);
    let original = find(&root, source).ok_or_else(|| words(Unmade::NotFound))?;
    let folder = own_folder.or_else(|| original.parent()).unwrap_or(&root);
    make(&original, folder, &new_id(now), now).map_err(words)
}

/// Takes away the copy `copy_id` among the folders of `root`, if it is one: its header says it is a copy (`parentSession`) of the file of the session
/// `parent_id`. A file that is anything else is left where it is (a fork that a person made of the session keeps the parent too, with another id,
/// and is never asked for here). What omp keeps beside the file for that one session (a lock, a folder of what its tools wrote) goes with it: those
/// names carry the id of the copy, which no other session has. Whether anything was taken away.
pub fn remove(root: &Path, copy_id: &str, parent_id: &str) -> std::io::Result<bool> {
    let Some(path) = find(root, copy_id) else { return Ok(false) };
    let rows = top_rows(&path, HEADER_WITHIN)?;
    let Some((_, header)) = header_of(&rows) else { return Ok(false) };
    let is_copy = header.get("id").and_then(Value::as_str) == Some(copy_id)
        && header.get("parentSession").and_then(Value::as_str).is_some_and(|parent| !parent_id.is_empty() && parent.contains(parent_id));
    if !is_copy {
        return Ok(false);
    }
    std::fs::remove_file(&path)?;
    if let Some(folder) = path.parent() {
        let stem = path.file_stem().map(|stem| stem.to_string_lossy().into_owned()).unwrap_or_default();
        for entry in std::fs::read_dir(folder)?.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_lock = name.starts_with('.') && name.contains(copy_id);
            let is_folder_of_it = name == stem && entry.file_type().is_ok_and(|kind| kind.is_dir());
            if is_folder_of_it {
                let _ = std::fs::remove_dir_all(entry.path());
            } else if is_lock {
                let _ = std::fs::remove_file(entry.path());
            }
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::time::Duration;

    const PARENT: &str = "01a19dcf-67d4-73f2-8379-f6fc06616d7e";

    fn rows(id: &str) -> Vec<String> {
        vec![
            r#"{"type":"title","v":1,"title":"A title","source":"auto"}"#.to_string(),
            format!(r#"{{"type":"session","version":3,"id":"{id}","timestamp":"2026-11-02T20:00:00.000Z","cwd":"/tmp"}}"#),
            r#"{"type":"message","id":"u1","parentId":null,"message":{"role":"user","content":[{"type":"text","text":"héllo \"quoted\" \u00e9"}]}}"#.to_string(),
        ]
    }

    /// A root of omp's sessions with the original in the folder `held_in`.
    fn root_with_original(name: &str, held_in: &str) -> (PathBuf, PathBuf) {
        let root = crate::testkit::scratch::fresh(name).join("sessions");
        let original = root.join(held_in).join(format!("2026-11-02T20-00-00-000Z_{PARENT}.jsonl"));
        std::fs::create_dir_all(original.parent().unwrap()).unwrap();
        std::fs::write(&original, rows(PARENT).join("\n") + "\n").unwrap();
        (root, original)
    }

    fn at(secs: u64, ms: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_millis(secs * 1000 + ms)
    }

    #[test]
    fn an_id_has_the_shape_of_omps_own_and_is_never_the_same_twice() {
        let ids: Vec<String> = (0..2000).map(|_| new_id(SystemTime::now())).collect();
        for id in &ids {
            let parts: Vec<&str> = id.split('-').collect();
            assert_eq!(parts.iter().map(|part| part.len()).collect::<Vec<_>>(), [8, 4, 4, 4, 12], "{id}");
            assert!(id.chars().all(|c| c == '-' || c.is_ascii_hexdigit() && !c.is_ascii_uppercase()), "{id}");
            assert!(parts[2].starts_with('7'), "a version 7 id: {id}");
            assert!(matches!(parts[3].chars().next(), Some('8' | '9' | 'a' | 'b')), "the variant of an RFC id: {id}");
            assert!(crate::sessions::valid_session_id(id), "{id}");
        }
        let mut sorted = ids.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), ids.len(), "two ids made in one millisecond differ");
        // The time is in front: an id made later sorts after one made earlier.
        assert!(new_id(at(1_000, 0)) < new_id(at(2_000, 0)));
    }

    #[test]
    fn the_file_is_named_by_the_time_an_underscore_and_the_id() {
        let days = crate::zone::days_from_civil(2026, 11, 2) as u64;
        let time = at(days * 86_400 + 20 * 3600 + 55 * 60 + 44, 123);
        assert_eq!(file_name(time, "abc-1"), "2026-11-02T20-55-44-123Z_abc-1.jsonl");
        assert_eq!(file_name(at(0, 7), "x"), "1970-01-01T00-00-00-007Z_x.jsonl");
    }

    #[test]
    fn the_file_of_a_session_is_found_by_the_names_of_the_files_in_any_folder() {
        let (root, original) = root_with_original("omp-copy-find", "--Users-p-project--");
        assert_eq!(find(&root, PARENT), Some(original));
        assert_eq!(find(&root, "01a19dcf"), None, "the start of an id is no id");
        assert_eq!(find(&root, "../etc"), None);
        assert_eq!(find(&root, ""), None);
        assert_eq!(find(&root.join("nowhere"), PARENT), None);
        // A name that only ENDS in the id is not the file of that session, and a folder that is a link is not followed out of the sessions.
        std::fs::write(root.join("--Users-p-project--").join(format!("x{PARENT}.jsonl")), "x").unwrap();
        let elsewhere = crate::testkit::scratch::fresh("omp-copy-find-link");
        std::fs::write(elsewhere.join(format!("t_{}.jsonl", "01a19dcf-0000-7000-8000-00000000beef")), "x").unwrap();
        // (A junction on Windows, where a symbolic link needs a right that a person may not have.)
        crate::os_fs::link_folder(&elsewhere, &root.join("--linked--")).unwrap();
        assert_eq!(find(&root, "01a19dcf-0000-7000-8000-00000000beef"), None);
        assert_eq!(find(&root, PARENT).map(|path| path.file_name().unwrap().to_string_lossy().into_owned()).as_deref(), Some(format!("2026-11-02T20-00-00-000Z_{PARENT}.jsonl").as_str()));
    }

    #[test]
    fn a_copy_has_its_own_id_and_its_parent_and_every_other_row_as_it_was() {
        let (root, original) = root_with_original("omp-copy-make", "--Users-p-project--");
        let before = std::fs::read(&original).unwrap();
        let folder = root.join("--private-tmp--");
        let made = make(&original, &folder, "01a19dcf-0000-7000-8000-000000000001", at(1_790_000_000, 5)).unwrap();
        assert_eq!((made.rows, made.left_out_last), (3, false));
        assert_eq!(made.path.parent(), Some(folder.as_path()));
        assert!(made.path.to_string_lossy().ends_with("_01a19dcf-0000-7000-8000-000000000001.jsonl"));
        let text = std::fs::read_to_string(&made.path).unwrap();
        let copy: Vec<&str> = text.lines().collect();
        let original_rows = rows(PARENT);
        assert_eq!((copy[0], copy[2]), (original_rows[0].as_str(), original_rows[2].as_str()), "every other row, byte for byte");
        let header: Value = serde_json::from_str(copy[1]).unwrap();
        assert_eq!(header["id"], "01a19dcf-0000-7000-8000-000000000001");
        assert_eq!(header["parentSession"], original.to_string_lossy().as_ref());
        assert_eq!((header["cwd"].as_str(), header["version"].as_i64()), (Some("/tmp"), Some(3)), "what else the header says is kept");
        assert_eq!(std::fs::read(&original).unwrap(), before, "the original is only read");
        // (A Windows file has no mode.)
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&made.path).unwrap().permissions().mode() & 0o777, 0o600, "as private as the sessions of omp are");
        }
    }

    #[test]
    fn pi_has_its_header_in_the_first_row_and_the_copy_gets_the_same_two_words() {
        let (root, original) = root_with_original("omp-copy-pi", "--Users-p-project--");
        let pi_rows = &rows(PARENT)[1..];
        std::fs::write(&original, pi_rows.join("\n") + "\n").unwrap();
        let made = make(&original, &root.join("--Users-p-project--"), "new-1", at(5, 0)).unwrap();
        let first: Value = serde_json::from_str(std::fs::read_to_string(&made.path).unwrap().lines().next().unwrap()).unwrap();
        assert_eq!((first["id"].as_str(), first["type"].as_str()), (Some("new-1"), Some("session")));
        assert!(first["parentSession"].is_string());
    }

    #[test]
    fn a_copy_is_never_written_over_a_file_that_is_there() {
        let (_, original) = root_with_original("omp-copy-exists", "--private-tmp--");
        let folder = original.parent().unwrap();
        let first = make(&original, folder, "same-id", at(10, 1)).unwrap();
        std::fs::write(&first.path, b"someone else's words\n").unwrap();
        let again = make(&original, folder, "same-id", at(10, 1));
        assert!(matches!(again, Err(Unmade::Exists(ref path)) if *path == first.path), "{again:?}");
        assert_eq!(std::fs::read(&first.path).unwrap(), b"someone else's words\n");
    }

    #[test]
    fn a_row_that_the_agent_was_writing_is_left_out_and_a_whole_one_with_no_end_of_line_is_kept() {
        let (_, original) = root_with_original("omp-copy-half", "--private-tmp--");
        let folder = original.parent().unwrap();
        let mut bytes = std::fs::read(&original).unwrap();
        let whole = bytes.clone();
        bytes.extend_from_slice(br#"{"type":"message","id":"u2","message":{"role":"us"#);
        std::fs::write(&original, &bytes).unwrap();
        let made = make(&original, folder, "half-1", at(20, 0)).unwrap();
        assert_eq!((made.rows, made.left_out_last), (3, true));
        assert!(!std::fs::read_to_string(&made.path).unwrap().contains("\"u2\""));
        // Whole, but its end of line was not written yet: kept, and given one.
        let mut bytes = whole;
        bytes.extend_from_slice(br#"{"type":"message","id":"u2","message":{"role":"user","content":[]}}"#);
        std::fs::write(&original, &bytes).unwrap();
        let made = make(&original, folder, "whole-1", at(21, 0)).unwrap();
        assert_eq!((made.rows, made.left_out_last), (4, false));
        let text = std::fs::read_to_string(&made.path).unwrap();
        assert!(text.ends_with("\"content\":[]}}\n"), "{text}");
    }

    #[test]
    fn a_file_with_no_header_is_no_session_and_no_copy_is_left() {
        let (_, original) = root_with_original("omp-copy-noheader", "--private-tmp--");
        let folder = original.parent().unwrap();
        std::fs::write(&original, "not a row\n{\"type\":\"message\"}\n").unwrap();
        let before = names_of(folder);
        let made = make(&original, folder, "none-1", at(30, 0));
        assert!(matches!(made, Err(Unmade::NoHeader)), "{made:?}");
        assert_eq!(names_of(folder), before, "what was written of the copy is taken away");
        assert!(matches!(make(&folder.join("not-there.jsonl"), folder, "none-2", at(31, 0)), Err(Unmade::Io(_))));
    }

    fn names_of(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
        names.sort();
        names
    }

    #[test]
    fn a_file_that_is_too_big_to_copy_is_not_opened() {
        let (_, original) = root_with_original("omp-copy-big", "--private-tmp--");
        let file = File::options().write(true).open(&original).unwrap();
        file.set_len(COPY_AT_MOST + 1).unwrap();
        let made = make(&original, original.parent().unwrap(), "big-1", at(40, 0));
        assert!(matches!(made, Err(Unmade::TooBig(size)) if size > COPY_AT_MOST), "{made:?}");
    }

    #[test]
    fn a_copy_is_taken_away_when_it_is_one_and_nothing_else_is() {
        let (root, original) = root_with_original("omp-copy-remove", "--Users-p-project--");
        let folder = root.join("--private-tmp--");
        let made = make(&original, &folder, "gone-1", at(50, 0)).unwrap();
        // What omp keeps beside the file of that one session goes with it; another session's lock stays.
        let stem = made.path.file_stem().unwrap().to_string_lossy().into_owned();
        std::fs::create_dir_all(folder.join(&stem).join("artifacts")).unwrap();
        std::fs::write(folder.join(".gone-1.lock.os"), b"").unwrap();
        std::fs::write(folder.join(".other-2.lock.os"), b"").unwrap();
        // The original is no copy (no parent), and a copy of another parent is not this parent's.
        assert!(!remove(&root, PARENT, "any").unwrap());
        assert!(!remove(&root, "gone-1", "another-parent").unwrap());
        assert!(made.path.exists() && original.exists());
        assert!(remove(&root, "gone-1", PARENT).unwrap());
        assert_eq!(names_of(&folder), [".other-2.lock.os"]);
        assert!(original.exists(), "the original stays");
        assert!(!remove(&root, "gone-1", PARENT).unwrap(), "nothing is there any more, and that is no failure");
        assert!(!remove(&root, "", PARENT).unwrap() && !remove(&root, "gone-1", "").unwrap());
    }

    #[test]
    fn a_copy_that_the_program_still_holds_open_is_taken_away_all_the_same() {
        let (root, original) = root_with_original("omp-copy-held", "--Users-p-project--");
        let made = make(&original, &root.join("--private-tmp--"), "held-1", at(55, 0)).unwrap();
        // The program of a side keeps its session file open while it runs, and a side is over a moment before its program has quite ended.
        let holding = File::open(&made.path).unwrap();
        assert!(remove(&root, "held-1", PARENT).unwrap());
        assert!(!made.path.exists(), "the copy is gone while a handle of it is still open");
        drop(holding);
        assert!(original.exists(), "the original stays");
    }

    #[test]
    fn a_fork_by_copy_is_made_in_the_folder_of_the_program_and_says_in_plain_words_why_it_was_not() {
        let (root, original) = root_with_original("omp-copy-fork", "--Users-p-project--");
        let own = root.join("--private-tmp--");
        let state = json!({"sessionFile": own.join("2026-11-02T10-00-00-000Z_fresh-0.jsonl"), "sessionId": "fresh-0"});
        let made = fork_by_copy(PARENT, Some(&state), at(60, 0)).unwrap();
        assert_eq!(made.path.parent(), Some(own.as_path()));
        assert!(original.exists());
        let words = fork_by_copy("01a19dcf-0000-7000-8000-00000000dead", Some(&state), at(61, 0)).unwrap_err();
        assert!(words.starts_with("omp could not copy the session 01a19dcf-0000-7000-8000-00000000dead: "), "{words}");
        assert!(words.contains("no file of it was found"), "{words}");
        assert!(!words.contains("os error"), "{words}");
    }

    #[test]
    fn every_reason_that_no_copy_was_made_is_said_with_the_program_the_session_and_why() {
        let root = Path::new("/h/.omp/agent/sessions");
        let said = |error: Unmade| error.words("omp", "s-1", root);
        assert_eq!(said(Unmade::NotFound), "omp could not copy the session s-1: no file of it was found under /h/.omp/agent/sessions");
        assert_eq!(said(Unmade::NoHeader), "omp could not copy the session s-1: its file has no header of a session");
        assert_eq!(said(Unmade::TooBig(900 << 20)), "omp could not copy the session s-1: its file is 900 MiB, which is more than is copied");
        assert!(said(Unmade::Exists(PathBuf::from("/x/y.jsonl"))).ends_with("/x/y.jsonl is there already"));
        let io = said(Unmade::Io(std::io::Error::from(std::io::ErrorKind::PermissionDenied)));
        assert!(io.starts_with("omp could not copy the session s-1: ") && !io.contains("os error"), "{io}");
    }
}
