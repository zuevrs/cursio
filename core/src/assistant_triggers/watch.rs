//! Looking at a project's files, on this computer and inside its own folder, so that nothing is asked of a model until the files that a trigger names really changed.
//!
//! A look answers one question with a fingerprint: of the files that the glob names, below the project's folder, what are their names, sizes and CONTENT. A touched file whose content is the same has
//! the same fingerprint (no event), and a file that was added, removed or edited has another. It is the only thing that decides whether a change is news, and it is made here, from the disk, with no
//! model, no shell and no program of the project's run (a trigger's glob is text, never a command).
//!
//! It is bounded in every way that a project can be large or hostile:
//!
//! - it goes only where the glob goes (the folder named before its first wildcard, as deep as the glob can name a file), never above the project's folder, and never through a link that leaves it (a link
//!   is not followed, and a folder that is a link to elsewhere is refused);
//! - what the project's `.gitignore` leaves out is left out, as for the rest of the program's looks at files;
//! - it stops at `MOST_WALKED` entries, `MOST_FILES` matching files, `MOST_READ` bytes of content and `BUDGET` of time, and says so (`Trouble::TooBroad`): a look that was cut is never taken for a change;
//! - a file above `MOST_FILE_BYTES` is told apart by its size and time and never read, and what was read once is not read again while its identity, change time, size and modification time are known and unchanged (`Cache`, kept in memory only).

mod stamp;

use crate::schedule;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::{Duration, Instant, UNIX_EPOCH};

/// How often, in seconds, a trigger that waits for files is looked at while the program runs.
pub const LOOK_EVERY: i64 = 5;
/// The most levels below its folder that a look goes.
const MOST_DEPTH: usize = 16;
/// The most entries, files and folders, that one look goes through.
pub const MOST_WALKED: usize = 20_000;
/// The most files that a glob may name before the trigger is called too broad.
pub const MOST_FILES: usize = 2_000;
/// The largest file that is read, in bytes; a larger one is told apart by its size and time.
pub const MOST_FILE_BYTES: u64 = 4 * 1024 * 1024;
/// The most bytes read in one look.
pub const MOST_READ: u64 = 64 * 1024 * 1024;
/// How long one look may take.
pub const BUDGET: Duration = Duration::from_secs(3);

/// Why a look could not be made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// The project's folder is not there.
    Missing(String),
    /// The disk did not let it look, or the glob leaves the project.
    Unreadable(String),
    /// More files than a look may go through: the glob is too broad for a trigger.
    TooBroad(String),
}

/// What a look found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    /// Of the names, sizes and content of the files that the glob names: the same files with the same content are the same fingerprint, whatever their times.
    pub fingerprint: String,
    pub files: usize,
}

/// What was learned of the files at earlier looks and may be used again: only reuse hashes with a matching change stamp. Never written to a disk.
#[derive(Debug, Default)]
pub struct Cache {
    files: BTreeMap<String, (stamp::Stamp, String)>,
}

/// How the files of a project are looked at: the disk, or a stand-in that says what it is told.
pub trait Eyes: Sync {
    /// What the files that `glob` names, below `folder`, are now.
    fn look(&self, folder: &Path, glob: &str, cache: &mut Cache) -> Result<Seen, Trouble>;
}

/// The disk.
pub struct Disk;

/// How many levels below its folder a glob can name a file: a `*` and a `?` stay inside one name, so a glob without `**` goes as deep as it has names after its folder, and no deeper is looked at.
fn depth(glob: &str) -> usize {
    if glob.contains("**") {
        return MOST_DEPTH;
    }
    let folder = schedule::glob_folder(glob);
    glob[folder.len()..].split('/').filter(|name| !name.is_empty()).count().clamp(1, MOST_DEPTH)
}

fn broad(what: String) -> Trouble {
    Trouble::TooBroad(what)
}

/// The hash of a file's content, or what stands for it where it is not read: a large file by its size and time, one that cannot be read by what could be seen of it.
fn content(path: &Path, stamp: &stamp::Stamp, at: u128, read: &mut u64) -> Result<String, Trouble> {
    let len = stamp.len;
    if len > MOST_FILE_BYTES {
        return Ok(format!("big:{len}:{at}"));
    }
    *read += len;
    if *read > MOST_READ {
        return Err(broad(format!("the files are more than {} MiB to read", MOST_READ / (1024 * 1024))));
    }
    let bytes = stamp::read_exact_file(path, stamp)
        .map_err(|error| Trouble::Unreadable(crate::io_words::why(&error)))?;
    Ok(crate::sha256::hex(&bytes))
}

// A literal dot directory can be named without making a wildcard below it
// include hidden files. On Windows the hidden attribute matters as well.
fn hidden(entry: &ignore::DirEntry) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if entry.metadata().is_ok_and(|meta| meta.file_attributes() & 2 != 0) {
            return true;
        }
    }
    entry.file_name().as_encoded_bytes().first() == Some(&b'.')
}

impl Eyes for Disk {
    fn look(&self, folder: &Path, glob: &str, cache: &mut Cache) -> Result<Seen, Trouble> {
        let began = Instant::now();
        let root = crate::os_fs::canonical(folder).map_err(|error| Trouble::Missing(format!("the project's folder cannot be opened: {}", crate::io_words::why(&error))))?;
        let below = schedule::glob_folder(glob);
        let mut builder = ignore::WalkBuilder::new(&root);
        builder.follow_links(false).git_global(false).parents(false).require_git(false).sort_by_file_name(|first, second| first.cmp(second));
        let mut levels = 0;
        if !below.is_empty() {
            // Validate each component before opening the next. Canonicalizing the whole
            // prefix would silently redirect a watch through a link inside the project.
            let mut start = root.clone();
            let invalid = || {
                let error = std::io::Error::from(std::io::ErrorKind::NotADirectory);
                Trouble::Unreadable(format!("`{below}` cannot be looked at: {}", crate::io_words::why(&error)))
            };
            for component in Path::new(below).components() {
                let std::path::Component::Normal(name) = component else {
                    return Err(invalid());
                };
                start.push(name);
                levels += 1;
                match start.symlink_metadata() {
                    Ok(meta) if meta.is_dir() && !stamp::redirected(&meta) => {}
                    Ok(_) => return Err(invalid()),
                    Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                        cache.files.clear();
                        return Ok(Seen { fingerprint: crate::sha256::hex(b""), files: 0 });
                    }
                    Err(error) => return Err(Trouble::Unreadable(format!("`{below}` cannot be looked at: {}", crate::io_words::why(&error)))),
                }
            }
            // Let the walker apply each ancestor's rules at its own directory.
            // Prune siblings before descent, even when the prefix itself is ignored.
            let explicit_hidden = below.split('/').any(|name| name.starts_with('.'));
            builder.hidden(!explicit_hidden).filter_entry(move |entry| {
                if start.starts_with(entry.path()) {
                    return true;
                }
                entry.path().starts_with(&start) && (!explicit_hidden || !hidden(entry))
            });
        }
        builder.max_depth(Some(levels + depth(glob)));
        let walk = builder.build();
        let (mut text, mut files, mut walked, mut read) = (String::new(), 0usize, 0usize, 0u64);
        let mut kept = BTreeMap::new();
        for entry in walk {
            let entry = entry.map_err(|_| Trouble::Unreadable("The project scan was incomplete.".into()))?;
            walked += 1;
            if walked > MOST_WALKED {
                return Err(broad(format!("more than {MOST_WALKED} files and folders are below it")));
            }
            if began.elapsed() > BUDGET {
                return Err(broad(format!("looking at them took longer than {} seconds", BUDGET.as_secs())));
            }
            if !entry.file_type().is_some_and(|kind| kind.is_file()) {
                continue;
            }
            let Some(name) = entry.path().strip_prefix(&root).ok().and_then(Path::to_str) else { continue };
            let name = crate::os_paths::with_slashes(name).into_owned();
            if !schedule::glob_matches(glob, &name) {
                continue;
            }
            files += 1;
            if files > MOST_FILES {
                return Err(broad(format!("it names more than {MOST_FILES} files")));
            }
            let meta = entry.metadata().map_err(|_| Trouble::Unreadable("A watched file disappeared during the scan.".into()))?;
            let at = meta.modified().ok().and_then(|time| time.duration_since(UNIX_EPOCH).ok()).map_or(0, |time| time.as_nanos());
            let len = meta.len();
            let stamp = stamp::Stamp::of(&meta);
            let hash = match cache.files.get(&name) {
                Some((previous, hash)) if previous == &stamp && stamp.reusable() => hash.clone(),
                _ => {
                    let hash = content(entry.path(), &stamp, at, &mut read)?;
                    let after = entry.path().symlink_metadata().map_err(|error| Trouble::Unreadable(crate::io_words::why(&error)))?;
                    if !after.is_file() || stamp::Stamp::of(&after) != stamp {
                        return Err(Trouble::Unreadable(crate::io_words::why(&std::io::Error::from(std::io::ErrorKind::InvalidData))));
                    }
                    hash
                }
            };
            text.push_str(&format!("{name}\0{len}\0{hash}\n"));
            kept.insert(name, (stamp, hash));
        }
        cache.files = kept;
        Ok(Seen { fingerprint: crate::sha256::hex(text.as_bytes()), files })
    }
}
