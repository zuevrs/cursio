//! How much disk what Cursio keeps between runs takes (b3375): the folder of its own data (`config::data_dir`) counted by what is in it, as the Diagnostics page of the settings says
//! it under `Storage`. Five kinds are told apart because each is one that a person may want to clear or has to know the size of (the checkpoints that `Undo All` goes back to, the pictures
//! that Threads show, the pages that the browser pane keeps, the adapters that start the agents and the updates that were downloaded), and what is left is `Everything else`, which is the
//! window's state and the library and has to stay small: a trial home of 2.4 GB showed 2.3 GB of it when the adapters had no kind of their own. Nothing is deleted here and nothing is read
//! but sizes: a file counts for the disk it takes, a link is not followed, and a folder that cannot be read counts for nothing.
//!
//! The walk is for a thread of its own: a folder with a browser's cache in it is tens of thousands of files, so it stops at `MOST_ENTRIES` entries and the answer says `more_than`.
//! The worktrees of the tasks stand next to their projects, not here, so they are not counted.

use std::path::Path;

/// The most files and folders that one count looks at before it says what it has so far.
pub const MOST_ENTRIES: usize = 400_000;

/// What the folder holds, in bytes of disk: the whole, and the kinds that are told apart (the rest is `other`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub total: u64,
    /// `shadows/`: the copies of folders that have no git of their own, which `Undo All` goes back to.
    pub checkpoints: u64,
    /// `pasted/`, `images/` and `captures/`: the pictures that were pasted, that an agent gave, and that a capture took.
    pub pictures: u64,
    /// `browser/` and `person-web/`: what the browser pane keeps (its cookies, sites and cache).
    pub web: u64,
    /// `adapters/`: the programs that start Claude Code, Codex and pi, a folder for each version that was installed.
    pub adapters: u64,
    /// Of `adapters`, what `Remove old versions` gives back: the versions that no program runs from and that are not the newest (`old_adapter_bytes`). Said by `measure` alone.
    pub old_adapters: u64,
    /// `updates/`: what an update that was downloaded left.
    pub updates: u64,
    /// The count stopped at `MOST_ENTRIES` entries: the sizes are at least these.
    pub more_than: bool,
}

/// Which kind a file belongs to, by the name of the folder it is in under the root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Checkpoints,
    Pictures,
    Web,
    Adapters,
    Updates,
    Other,
}

impl Kind {
    fn of(name: &str) -> Kind {
        match name {
            "shadows" => Kind::Checkpoints,
            "pasted" | "images" | "captures" => Kind::Pictures,
            "browser" | "person-web" => Kind::Web,
            "adapters" => Kind::Adapters,
            "updates" => Kind::Updates,
            _ => Kind::Other,
        }
    }
}

impl Usage {
    /// What is none of the kinds: the state, the logs, the library and the rest.
    pub fn other(&self) -> u64 {
        self.total.saturating_sub(self.checkpoints + self.pictures + self.web + self.adapters + self.updates)
    }
}

/// The disk that a file takes: the blocks the system gave it where it says so (a file of ten bytes takes a block).
#[cfg(unix)]
fn disk_of(entry: &std::fs::DirEntry, _cluster: u64) -> u64 {
    use std::os::unix::fs::MetadataExt;
    entry.metadata().map(|meta| meta.blocks() * 512).unwrap_or(0)
}

/// The same on Windows, as the properties of a file say `Size on disk`: what the system says that a file takes (less than its length for a compressed or a sparse file, `os_query::bytes_on_disk`), and the length of what
/// it cannot say it for (a link is counted for itself and not followed), rounded up to the whole clusters of the volume (`cluster`, which is `cluster_of`), so that a file of ten bytes takes one.
#[cfg(windows)]
fn disk_of(entry: &std::fs::DirEntry, cluster: u64) -> u64 {
    let Ok(meta) = entry.metadata() else { return 0 };
    let taken = if meta.is_file() { crate::os_query::bytes_on_disk(&entry.path()) } else { None };
    rounded_up_to(taken.unwrap_or(meta.len()), cluster)
}

/// How many bytes the disk gives a file at a time on the volume that holds `root`: a cluster. Nothing on a Unix, which says the blocks that it gave, and nothing on Windows where the volume does not say (the length is then
/// all that is counted).
#[cfg(unix)]
fn cluster_of(_root: &Path) -> u64 {
    0
}

#[cfg(windows)]
fn cluster_of(root: &Path) -> u64 {
    crate::os_query::cluster_of(root).unwrap_or(0)
}

/// `bytes` rounded up to a whole number of `unit` bytes: the room that a disk gives, which is whole clusters. A unit that is not known (0 or 1) leaves the bytes as they are.
#[cfg(any(windows, test))]
fn rounded_up_to(bytes: u64, unit: u64) -> u64 {
    if unit <= 1 {
        return bytes;
    }
    bytes.div_ceil(unit).saturating_mul(unit)
}

/// Counts `root`, up to `MOST_ENTRIES` entries, and says how much of the adapters `Remove old versions` would give back.
pub fn measure(root: &Path) -> Usage {
    let mut usage = measure_up_to(root, MOST_ENTRIES);
    if usage.adapters > 0 {
        usage.old_adapters = old_adapter_bytes(&root.join("adapters")).min(usage.adapters);
    }
    usage
}

/// The disk that taking away the old versions in the adapters' folder `adapters` would give back now, as the system counts it: none where it would take nothing (a version that a program
/// runs from stays, and where the running programs cannot be listed nothing is taken). The folders are named by `adapters`; the counting of a folder is this file's.
pub(crate) fn old_adapter_bytes(adapters: &Path) -> u64 {
    let Some(used) = crate::adapters::prune::in_use(adapters) else { return 0 };
    crate::adapters::prune::old_folders(adapters, &used).iter().map(|path| measure_up_to(path, usize::MAX).total).sum()
}

/// `measure` with the most entries given, so that a test can reach the end of it with a few files.
pub fn measure_up_to(root: &Path, most: usize) -> Usage {
    let mut usage = Usage::default();
    let Ok(top) = std::fs::read_dir(root) else { return usage };
    let cluster = cluster_of(root);
    let mut seen = 0usize;
    // The folders still to read, each with the kind that its top folder gave it.
    let mut pending: Vec<(std::path::PathBuf, Kind)> = Vec::new();
    for entry in top.flatten() {
        let kind = Kind::of(&entry.file_name().to_string_lossy());
        seen += 1;
        match entry.file_type() {
            Ok(file) if file.is_dir() => pending.push((entry.path(), kind)),
            Ok(_) => add(&mut usage, kind, disk_of(&entry, cluster)),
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
                Ok(_) => add(&mut usage, kind, disk_of(&entry, cluster)),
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
        Kind::Adapters => usage.adapters += bytes,
        Kind::Updates => usage.updates += bytes,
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
        put(&root, "person-web/engine/cache", BIG);
        put(&root, "adapters/claude-1.0.0/node_modules/pkg/index.js", BIG);
        put(&root, "adapters/claude.current", 10);
        put(&root, "updates/Cursio.zip", BIG);
        put(&root, "state.json", BIG);
        put(&root, "logs/window.log", BIG);
        let usage = measure(&root);
        let (one, near) = (BIG as u64, 2 * BIG as u64);
        assert!((one..one + 65_536).contains(&usage.checkpoints), "{usage:?}");
        assert!((3 * one..3 * one + 3 * 65_536).contains(&usage.pictures), "the three folders of pictures are one kind: {usage:?}");
        assert!((near..near + 2 * 65_536).contains(&usage.web), "{usage:?}");
        assert!((one..one + 2 * 65_536).contains(&usage.adapters), "the adapters are a kind of their own, pointers and all: {usage:?}");
        assert!((one..one + 65_536).contains(&usage.updates), "what an update left is another: {usage:?}");
        assert!((near..near + 2 * 65_536).contains(&usage.other()), "the state and the logs are the rest: {usage:?}");
        assert_eq!(usage.total, usage.checkpoints + usage.pictures + usage.web + usage.adapters + usage.updates + usage.other(), "{usage:?}");
        assert!(!usage.more_than, "{usage:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_home_of_adapters_is_told_by_name_and_what_remove_old_versions_would_give_back_is_part_of_it() {
        // A trial home that was seeded from another one held ten versions of three adapters, and all of it stood as `Everything else`.
        let root = folder("adapters");
        for version in ["claude-7.99.0", "claude-7.113.0", "claude-7.115.1"] {
            put(&root, &format!("adapters/{version}/node_modules/pkg/index.js"), BIG);
        }
        std::fs::write(root.join("adapters/claude.current"), "claude-7.115.1\n").expect("the pointer");
        put(&root, "state.json", 100);
        let usage = measure(&root);
        assert!(usage.adapters >= 3 * BIG as u64 && usage.other() < usage.adapters / 10, "the adapters are counted as what they are: {usage:?}");
        assert!(usage.old_adapters >= 2 * BIG as u64 && usage.old_adapters < usage.adapters, "two of the three are old: {usage:?}");
        // With one version of each there is nothing to give back.
        let one = folder("adapters-one");
        put(&one, "adapters/claude-7.115.1/node_modules/pkg/index.js", BIG);
        assert_eq!(measure(&one).old_adapters, 0);
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&one);
    }

    /// The disk that taking the old versions away would give back is the old folders' alone. The count is this file's and only the window has it, so the test is here and not with the
    /// tests of the adapters, which are built without a window too.
    #[test]
    fn the_disk_that_would_be_given_back_is_the_old_folders_alone() {
        let root = folder("old-bytes");
        let adapters = root.join("adapters");
        for version in ["claude-7.99.0", "claude-7.115.1"] {
            put(&root, &format!("adapters/{version}/node_modules/index.js"), 4096);
            put(&root, &format!("adapters/{version}/big"), 512 * 1024);
        }
        std::fs::write(adapters.join("claude.current"), "claude-7.115.1\n").expect("the pointer");
        let old = old_adapter_bytes(&adapters);
        let whole = measure_up_to(&adapters, usize::MAX).total;
        assert!(old >= 512 * 1024 && old < whole, "one of two folders: {old} of {whole}");
        crate::adapters::prune::remove_old(&adapters);
        assert_eq!(old_adapter_bytes(&adapters), 0, "nothing is left to take");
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

#[cfg(test)]
mod rounding_tests;

#[cfg(all(test, windows))]
mod room_tests;
