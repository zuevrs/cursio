//! A page refers to the original replay, never to a stored copy of its text.
mod transcript;
pub(crate) use transcript::Transcript;

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// A continuation within a Thread excludes the oldest row already shown.
/// Reverse the boundary so advancing through older rows still advances the cursor.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Cursor {
    pub thread: usize,
    depth: usize,
}

impl Cursor {
    pub fn at(thread: usize) -> Self {
        Self { thread, depth: 0 }
    }

    /// The caller counts all matches for navigation, including the inherited prefix
    /// and newer pages. Only the original rows in this window can supply snippets.
    pub fn window(self, thread: usize, inherited: usize) -> std::ops::Range<usize> {
        let end = if self.thread == thread { usize::MAX - self.depth } else { usize::MAX };
        inherited..end
    }

    /// Ask for one extra position, without constructing its snippet.
    pub fn trim<T>(thread: usize, rows: &mut Vec<T>, room: usize, row: impl Fn(&T) -> usize) -> Option<Self> {
        if rows.len() <= room {
            return None;
        }
        rows.truncate(room);
        let boundary = row(rows.last()?);
        Some(Self { thread, depth: usize::MAX - boundary })
    }
}

/// Keep the entire rewind chain and any verified fork source, shared by
/// all results. No transcript text survives the worker's read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Evidence {
    files: Vec<Part>,
    parent: Option<Box<Evidence>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Part {
    path: PathBuf,
    resolved: PathBuf,
    end: Option<u64>,
    len: u64,
    modified: SystemTime,
    #[cfg(unix)]
    identity: (u64, u64, i64, i64),
}

impl Part {
    fn inspect(path: PathBuf, end: Option<u64>) -> Option<Self> {
        let meta = path.symlink_metadata().ok()?;
        let len = meta.len();
        if !meta.is_file() || len == 0 || end.is_some_and(|offset| offset == 0 || offset > len) {
            return None;
        }
        #[cfg(unix)]
        let identity = {
            use std::os::unix::fs::MetadataExt;
            (meta.dev(), meta.ino(), meta.ctime(), meta.ctime_nsec())
        };
        Some(Self {
            resolved: path.canonicalize().ok()?, path, end, len, modified: meta.modified().ok()?,
            #[cfg(unix)]
            identity,
        })
    }
}

impl Evidence {
    pub fn inspect(
        parts: impl IntoIterator<Item = (PathBuf, Option<u64>)>,
        mut permits: impl FnMut(&Path, &Path) -> bool,
        remaining: &mut u64,
        limit: u64,
    ) -> Option<Self> {
        let mut files = Vec::new();
        let mut cost = 0u64;
        for (path, end) in parts {
            let part = Part::inspect(path, end)?;
            if !permits(&part.path, &part.resolved) || part.len > limit || files.iter().any(|old: &Part| old.resolved == part.resolved) {
                return None;
            }
            cost = cost.checked_add(part.len)?;
            files.push(part);
        }
        if cost > *remaining {
            // Signal a page boundary. An earlier transcript used part of
            // this page's budget and retrying on a fresh page may fit.
            *remaining = 0;
            return None;
        }
        if files.is_empty() {
            return None;
        }
        *remaining -= cost;
        Some(Self { files, parent: None })
    }

    pub fn unchanged(&self) -> bool {
        self.files.iter().all(|part| Part::inspect(part.path.clone(), part.end).as_ref() == Some(part))
            && self.parent.as_ref().is_none_or(|parent| parent.unchanged())
    }

    pub fn latest(&self) -> (u64, SystemTime) {
        let last = self.files.last().expect("a transcript has a source");
        (last.len, last.modified)
    }

    /// A rewind continues the same native id. Earlier pieces remain searchable.
    pub fn read<T>(&self, mut append: impl FnMut(&Path, Option<u64>, &mut Vec<T>) -> Option<()>) -> Option<Vec<T>> {
        let mut rows = Vec::new();
        for part in &self.files {
            append(&part.path, part.end, &mut rows)?;
        }
        self.unchanged().then_some(rows)
    }

    /// The caller resolves the declared parent through the same grant as the
    /// child. Compare complete native entries after their different headers.
    /// Equal answers after the fork have their own ids and remain separate.
    pub fn fork(&mut self, parent: Self, child_start: u64, parent_start: u64) -> Option<u64> {
        use std::io::{BufRead, BufReader, Seek, SeekFrom};
        let child = self.files.last()?;
        let source = parent.files.last()?;
        if child.resolved == source.resolved || !parent.unchanged() {
            return None;
        }
        let after = |part: &Part, at: u64| {
            let mut file = std::fs::File::open(&part.path).ok()?;
            file.seek(SeekFrom::Start(at)).ok()?;
            Some(BufReader::new(file))
        };
        let mut a = after(child, child_start)?;
        let mut b = after(source, parent_start)?;
        let mut offset = child_start;
        let mut boundary = offset;
        loop {
            let left = a.fill_buf().ok()?;
            let right = b.fill_buf().ok()?;
            let size = left.len().min(right.len());
            if size == 0 { break }
            let common = left[..size].iter().zip(right).take_while(|(one, two)| one == two).count();
            if let Some(last) = left[..common].iter().rposition(|byte| *byte == b'\n') {
                boundary = offset + last as u64 + 1;
            }
            if common < size { break }
            a.consume(size);
            b.consume(size);
            offset += size as u64;
        }
        self.parent = Some(Box::new(parent));
        self.unchanged().then_some(boundary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copied_rows_end_at_the_first_different_native_entry() {
        let dir = std::env::temp_dir().join(format!("fork-{}-{:?}", std::process::id(), std::thread::current().id()));
        std::fs::create_dir(&dir).unwrap();
        let base = dir.join("base");
        let branch = dir.join("branch");
        let shared = format!("{}\n", "r".repeat(9000));
        std::fs::write(&base, format!("root\n{shared}id-a reply\n")).unwrap();
        std::fs::write(&branch, format!("child\n{shared}id-b reply\n")).unwrap();
        let inspect = |path: PathBuf| Evidence::inspect([(path, None)], |_, _| true, &mut 50000, 20000).unwrap();
        let mut child = inspect(branch.clone());
        assert_eq!(child.fork(inspect(base.clone()), 6, 5), Some(6 + shared.len() as u64));
        std::fs::remove_file(base).unwrap();
        assert!(!child.unchanged());
        std::fs::remove_file(branch).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }

    #[test]
    fn older_pages_preserve_the_replay_coordinates_even_for_identical_replies() {
        let mut start = Cursor::default();
        for thread in 0..4 {
            assert!(Cursor::at(thread) >= start);
            let inherited = thread * 3;
            let total = 5301 + thread;
            let mut shown = Vec::new();
            loop {
                let window = start.window(thread, inherited);
                let mut page = (0..total).rev().filter(|row| window.contains(row)).take(18).collect();
                let next = Cursor::trim(thread, &mut page, 17, |row| *row);
                shown.extend(page);
                let Some(next) = next else { break };
                assert!(next > start);
                start = next;
            }
            assert_eq!(shown, (inherited..total).rev().collect::<Vec<_>>());
        }
    }

    #[test]
    fn a_changed_or_unreadable_base_invalidates_the_entire_replay() {
        let base = std::env::temp_dir().join(format!("history-{}-{:?}", std::process::id(), std::thread::current().id()));
        std::fs::create_dir(&base).unwrap();
        let parent = base.join("parent");
        let child = base.join("child");
        std::fs::write(&parent, b"abcd").unwrap();
        std::fs::write(&child, b"ef").unwrap();
        let inspect = |allow: bool| Evidence::inspect([(parent.clone(), Some(2)), (child.clone(), None)],
            |path, _| allow || path != parent, &mut 32, 16);
        assert!(inspect(false).is_none());
        let mut evidence = inspect(true).unwrap();
        let mut remaining = 128;
        let original = Evidence::inspect([(parent.clone(), None)], |_, _| true, &mut remaining, 32).unwrap();
        assert_eq!(evidence.fork(original, 0, 0), Some(0));
        assert_eq!(evidence.latest().0, 2);
        let read = |source: &Evidence| source.read(|file, end, rows| {
            let bytes = std::fs::read(file).ok()?;
            rows.extend(bytes.into_iter().take(end.unwrap_or(u64::MAX) as usize));
            Some(())
        });
        assert_eq!(read(&evidence), Some(b"abef".to_vec()));
        std::fs::write(&parent, b"xyz").unwrap();
        assert!(read(&evidence).is_none());
        assert!(read(&inspect(true).unwrap()).is_some());
        std::fs::remove_file(&child).unwrap();
        assert!(inspect(true).is_none());
        std::fs::remove_file(parent).unwrap();
        std::fs::remove_dir(base).unwrap();
    }
}
