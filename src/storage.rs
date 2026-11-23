//! How much disk what Cursio keeps between runs takes (b3375): the folder of its own data (`config::data_dir`) counted by what is in it, as the Diagnostics page of the settings says
//! it under `Storage`. Three kinds are told apart because each is one that a person may want to clear (the checkpoints that `Undo All` goes back to, the pictures that Threads show, the
//! pages that the browser pane keeps), and what is left is `Everything else`. Nothing is deleted here and nothing is read but sizes: a file counts for the disk it takes, a link is not
//! followed, and a folder that cannot be read counts for nothing.
//!
//! The walk is for a thread of its own: a folder with a browser's cache in it is tens of thousands of files, so it stops at `MOST_ENTRIES` entries and the answer says `more_than`.
//! The worktrees of the tasks stand next to their projects, not here, so they are not counted.

use std::path::Path;

/// The most files and folders that one count looks at before it says what it has so far.
pub const MOST_ENTRIES: usize = 400_000;

/// What the folder holds, in bytes of disk: the whole, and the three kinds that are told apart (the rest is `other`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub total: u64,
    /// `shadows/`: the copies of folders that have no git of their own, which `Undo All` goes back to.
    pub checkpoints: u64,
    /// `pasted/`, `images/` and `captures/`: the pictures that were pasted, that an agent gave, and that a capture took.
    pub pictures: u64,
    /// `browser/` and `person-web/`: what the browser pane keeps (its cookies, sites and cache).
    pub web: u64,
    /// The count stopped at `MOST_ENTRIES` entries: the sizes are at least these.
    pub more_than: bool,
}

/// Which kind a file belongs to, by the name of the folder it is in under the root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Checkpoints,
    Pictures,
    Web,
    Other,
}

impl Kind {
    fn of(name: &str) -> Kind {
        match name {
            "shadows" => Kind::Checkpoints,
            "pasted" | "images" | "captures" => Kind::Pictures,
            "browser" | "person-web" => Kind::Web,
            _ => Kind::Other,
        }
    }
}

impl Usage {
    /// What is neither of the three kinds: the state, the logs, the library and the rest.
    pub fn other(&self) -> u64 {
        self.total.saturating_sub(self.checkpoints + self.pictures + self.web)
    }
}

/// The disk that a file takes: the blocks the system gave it where it says so (a file of ten bytes takes a block), else its length.
fn disk_of(meta: &std::fs::Metadata) -> u64 {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        meta.blocks() * 512
    }
    #[cfg(not(unix))]
    {
        meta.len()
    }
}

/// Counts `root`, up to `MOST_ENTRIES` entries.
pub fn measure(root: &Path) -> Usage {
    measure_up_to(root, MOST_ENTRIES)
}

/// `measure` with the most entries given, so that a test can reach the end of it with a few files.
pub fn measure_up_to(root: &Path, most: usize) -> Usage {
    let mut usage = Usage::default();
    let Ok(top) = std::fs::read_dir(root) else { return usage };
    let mut seen = 0usize;
    // The folders still to read, each with the kind that its top folder gave it.
    let mut pending: Vec<(std::path::PathBuf, Kind)> = Vec::new();
    for entry in top.flatten() {
        let kind = Kind::of(&entry.file_name().to_string_lossy());
        seen += 1;
        match entry.file_type() {
            Ok(file) if file.is_dir() => pending.push((entry.path(), kind)),
            Ok(_) => add(&mut usage, kind, entry.metadata().map(|meta| disk_of(&meta)).unwrap_or(0)),
            Err(_) => {}
        }
    }
    while let Some((folder, kind)) = pending.pop() {
        let Ok(found) = std::fs::read_dir(&folder) else { continue };
        for entry in found.flatten() {
            seen += 1;
            if seen > most {
                usage.more_than = true;
                return usage;
            }
            match entry.file_type() {
                Ok(file) if file.is_dir() => pending.push((entry.path(), kind)),
                Ok(_) => add(&mut usage, kind, entry.metadata().map(|meta| disk_of(&meta)).unwrap_or(0)),
                Err(_) => {}
            }
        }
    }
    usage
}

fn add(usage: &mut Usage, kind: Kind, bytes: u64) {
    usage.total += bytes;
    match kind {
        Kind::Checkpoints => usage.checkpoints += bytes,
        Kind::Pictures => usage.pictures += bytes,
        Kind::Web => usage.web += bytes,
        Kind::Other => {}
    }
}

/// A size in the words of the window: `812 B`, `12 KB`, `1.4 MB`, `2.3 GB` (the units are 1024, as `facts::size_words` has them).
pub fn words(bytes: u64) -> String {
    const GB: u64 = 1024 * 1024 * 1024;
    if bytes >= GB {
        tr_f!("{size} GB", size = format!("{:.1}", bytes as f64 / GB as f64))
    } else {
        crate::facts::size_words(bytes as usize)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of this test's own, with files of known lengths in the folders that each kind is told by.
    fn folder(name: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("cursio-storage-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("a folder to count");
        root
    }

    fn put(root: &Path, at: &str, len: usize) {
        let path = root.join(at);
        std::fs::create_dir_all(path.parent().expect("a parent")).expect("a folder to put it in");
        std::fs::write(path, vec![7u8; len]).expect("a file of a known length");
    }

    const BIG: usize = 256 * 1024;

    #[test]
    fn a_file_is_counted_under_the_kind_of_the_folder_it_is_in_and_the_whole_is_the_sum() {
        let root = folder("kinds");
        put(&root, "shadows/aa.git/objects/pack/one", BIG);
        put(&root, "pasted/one.png", BIG);
        put(&root, "images/deep/down/one.png", BIG);
        put(&root, "captures/one.png", BIG);
        put(&root, "browser/default/profile/cache", BIG);
        put(&root, "person-web/webview2/cache", BIG);
        put(&root, "state.json", BIG);
        put(&root, "logs/window.log", BIG);
        let usage = measure(&root);
        let (one, near) = (BIG as u64, 2 * BIG as u64);
        assert!((one..one + 65_536).contains(&usage.checkpoints), "{usage:?}");
        assert!((3 * one..3 * one + 3 * 65_536).contains(&usage.pictures), "the three folders of pictures are one kind: {usage:?}");
        assert!((near..near + 2 * 65_536).contains(&usage.web), "{usage:?}");
        assert!((near..near + 2 * 65_536).contains(&usage.other()), "the state and the logs are the rest: {usage:?}");
        assert_eq!(usage.total, usage.checkpoints + usage.pictures + usage.web + usage.other(), "{usage:?}");
        assert!(!usage.more_than, "{usage:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_folder_that_is_not_there_or_has_nothing_counts_for_nothing() {
        let root = folder("empty");
        assert_eq!(measure(&root).total, 0, "an empty folder has nothing");
        assert_eq!(measure(&root.join("not-here")).total, 0, "a folder that is not there has nothing, and nothing panics");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_count_stops_at_the_most_entries_and_says_that_it_is_at_least_this_much() {
        let root = folder("most");
        for at in 0..20 {
            put(&root, &format!("logs/file-{at}"), 10);
        }
        let all = measure_up_to(&root, 100);
        assert!(!all.more_than, "twenty files are inside a hundred entries: {all:?}");
        let cut = measure_up_to(&root, 5);
        assert!(cut.more_than && cut.total < all.total, "five entries are not twenty: {cut:?} {all:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_is_not_followed_so_a_folder_that_points_at_itself_ends() {
        let root = folder("links");
        put(&root, "logs/one", BIG);
        std::os::unix::fs::symlink(&root, root.join("logs/loop")).expect("a link back to the root");
        std::os::unix::fs::symlink(root.join("logs/one"), root.join("shadows-link")).expect("a link to a file");
        let usage = measure(&root);
        assert!(usage.total >= BIG as u64 && usage.total < 2 * BIG as u64, "the file is counted once: {usage:?}");
        assert!(!usage.more_than, "{usage:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_size_is_worded_in_the_units_of_the_window_up_to_gigabytes() {
        assert_eq!(words(0), "0 B");
        assert_eq!(words(812), "812 B");
        assert_eq!(words(12 * 1024), "12 KB");
        assert_eq!(words(1_468_006), "1.4 MB");
        assert_eq!(words(3 * 1024 * 1024 * 1024), "3.0 GB");
        assert_eq!(words(2_469_606_195), "2.3 GB");
    }
}
