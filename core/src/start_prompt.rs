//! The first message of a Thread that an agent starts for itself (`cursio agent start --prompt`), carried in a file.
//!
//! The call used to wait until the helper's Thread was up and then typed the message into it, so a Manager whose tool calls run one after
//! the other (omp's do) paid a whole start for every helper. Now the message goes WITH the start: the line that starts the Thread names a
//! file (`cursio acp --prompt-file FILE`), the Thread reads it and takes it as its first message the moment it is ready (`Options::prompt`),
//! and the call returns the pane at once. A file and not the text on the line, because the line is typed into a shell that may not be ready
//! yet, and a terminal that is not reading yet holds a line of 1,024 bytes at most (`handoff::MOST_TYPED_LINE`).
//!
//! The file is made for the person alone, read once and taken away by the Thread that reads it. One that nothing read (the shell never came
//! up, the agent is not installed) is taken away by a start a day later. Only a file of this folder is ever read by `take`, so a line that
//! names any other file reads nothing and removes nothing.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The folder of the files: inside Cursio's own, for the person alone.
pub fn folder() -> PathBuf {
    crate::config::data_dir().join("start-prompts")
}

/// The most bytes of a first message that are read from a file: a message is words, and what is longer is a mistake that must not fill the memory
/// of a Thread that is starting.
pub const MOST_BYTES: u64 = 1 << 20;

/// How long a file that nothing read is kept before the next start takes it away.
const KEPT_FOR: Duration = Duration::from_secs(24 * 60 * 60);

/// The most names of the folder that a start looks at when it takes the old files away.
const LOOKED_AT: usize = 500;

/// Puts `text` in a file of the folder, and says where it is.
pub fn save(text: &str) -> std::io::Result<PathBuf> {
    save_in(&folder(), text)
}

/// `save` in a folder of the caller's choosing: a test keeps its files in one of its own.
pub fn save_in(folder: &Path, text: &str) -> std::io::Result<PathBuf> {
    static MADE: AtomicU64 = AtomicU64::new(0);
    forget_old_in(folder);
    let at = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_millis());
    let name = format!("{at}-{}-{}.txt", std::process::id(), MADE.fetch_add(1, Ordering::Relaxed));
    let path = folder.join(name);
    crate::atomic_file::write(&path, text.as_bytes(), crate::atomic_file::PRIVATE)?;
    Ok(path)
}

/// The first message that `file` holds, and the file is taken away: what `cursio acp --prompt-file` does. Only a plain file of the folder is
/// read; any other path is refused in words, and nothing is removed.
pub fn take(file: &str) -> Result<String, String> {
    take_in(&folder(), file)
}

/// `take` for a folder of the caller's choosing.
pub fn take_in(folder: &Path, file: &str) -> Result<String, String> {
    let shown = crate::graphemes::head(file, 120);
    let not_ours = || format!("{shown} is not a first message that Cursio saved");
    let path = Path::new(file);
    let found = crate::os_fs::canonical(path).map_err(|error| crate::io_words::cannot("read", shown, &error))?;
    let inside = crate::os_fs::canonical(folder).map_err(|_| not_ours())?;
    if found.parent() != Some(inside.as_path()) || !std::fs::symlink_metadata(&found).is_ok_and(|meta| meta.is_file()) {
        return Err(not_ours());
    }
    let size = std::fs::metadata(&found).map_err(|error| crate::io_words::cannot("read", shown, &error))?.len();
    if size > MOST_BYTES {
        return Err(format!("{shown} holds {size} bytes: a first message is at most {MOST_BYTES}"));
    }
    let text = std::fs::read_to_string(&found).map_err(|error| crate::io_words::cannot("read", shown, &error))?;
    let _ = std::fs::remove_file(&found);
    Ok(text)
}

/// Takes `file` away without reading it: a start that did not go on (a refused one, one the server already had) leaves none behind.
pub fn discard(file: &Path) {
    let _ = std::fs::remove_file(file);
}

/// Takes away the files of the folder that nothing read for `KEPT_FOR`.
fn forget_old_in(folder: &Path) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let now = SystemTime::now();
    for entry in entries.flatten().take(LOOKED_AT) {
        let path = entry.path();
        let old = path.extension().is_some_and(|extension| extension == "txt")
            && entry.metadata().and_then(|meta| meta.modified()).is_ok_and(|made| now.duration_since(made).is_ok_and(|age| age > KEPT_FOR));
        if old {
            let _ = std::fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let folder = std::env::temp_dir().join(format!("cursio-start-prompt-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn a_saved_message_is_read_once_whole_and_the_file_is_taken_away() {
        let folder = scratch("once");
        let text = "line one\nit's \"quoted\" and has a tail \u{1f600}\n\n";
        let path = save_in(&folder, text).unwrap();
        assert_eq!(path.parent(), Some(folder.as_path()));
        assert_eq!(take_in(&folder, &path.display().to_string()).as_deref(), Ok(text));
        assert!(!path.exists(), "the file is taken away once it is read");
        let again = take_in(&folder, &path.display().to_string()).unwrap_err();
        assert!(again.starts_with("cannot read "), "{again}");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[cfg(unix)]
    #[test]
    fn the_file_and_its_folder_are_for_the_person_alone() {
        use std::os::unix::fs::PermissionsExt;
        let folder = scratch("private");
        let path = save_in(&folder, "secret plan").unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(std::fs::metadata(&folder).unwrap().permissions().mode() & 0o777, 0o700);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn two_messages_made_at_once_are_two_files() {
        let folder = scratch("two");
        let (one, two) = (save_in(&folder, "one").unwrap(), save_in(&folder, "two").unwrap());
        assert_ne!(one, two);
        assert_eq!(take_in(&folder, &two.display().to_string()).as_deref(), Ok("two"));
        assert_eq!(take_in(&folder, &one.display().to_string()).as_deref(), Ok("one"));
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_file_that_is_not_of_the_folder_is_neither_read_nor_removed() {
        let folder = scratch("elsewhere");
        let kept = save_in(&folder, "mine").unwrap();
        let other = scratch("other-file");
        std::fs::create_dir_all(&other).unwrap();
        let stranger = other.join("notes.txt");
        std::fs::write(&stranger, "not for this").unwrap();
        let said = take_in(&folder, &stranger.display().to_string()).unwrap_err();
        assert!(said.contains("is not a first message that Cursio saved"), "{said}");
        assert!(stranger.exists(), "a file outside the folder is left as it was");
        // A way in through `..` names a file of the folder as a file of another place, and the same goes for it.
        let sideways = folder.join("..").join(other.file_name().unwrap()).join("notes.txt");
        assert!(take_in(&folder, &sideways.display().to_string()).is_err());
        assert!(stranger.exists());
        assert!(kept.exists());
        let _ = std::fs::remove_dir_all(&folder);
        let _ = std::fs::remove_dir_all(&other);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_in_the_folder_is_never_followed_out_of_it() {
        let folder = scratch("link");
        std::fs::create_dir_all(&folder).unwrap();
        let other = scratch("link-target");
        std::fs::create_dir_all(&other).unwrap();
        let target = other.join("precious.txt");
        std::fs::write(&target, "precious").unwrap();
        let link = folder.join("0-1-1.txt");
        std::os::unix::fs::symlink(&target, &link).unwrap();
        assert!(take_in(&folder, &link.display().to_string()).is_err());
        assert!(target.exists(), "what the link points at is not removed");
        let _ = std::fs::remove_dir_all(&folder);
        let _ = std::fs::remove_dir_all(&other);
    }

    #[test]
    fn a_message_beyond_the_bound_is_refused_in_words_and_left_for_the_day_it_is_old() {
        let folder = scratch("long");
        let path = save_in(&folder, &"x".repeat(MOST_BYTES as usize + 1)).unwrap();
        let said = take_in(&folder, &path.display().to_string()).unwrap_err();
        assert!(said.contains("a first message is at most"), "{said}");
        assert!(path.exists());
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_start_takes_away_the_files_that_nothing_read_for_a_day_and_no_other() {
        let folder = scratch("old");
        let old = save_in(&folder, "nobody came").unwrap();
        let mate = folder.join("keep.log");
        std::fs::write(&mate, "not ours").unwrap();
        let long_ago = SystemTime::now() - KEPT_FOR - Duration::from_secs(60);
        std::fs::File::options().write(true).open(&old).unwrap().set_modified(long_ago).unwrap();
        std::fs::File::options().write(true).open(&mate).unwrap().set_modified(long_ago).unwrap();
        let new = save_in(&folder, "now").unwrap();
        assert!(!old.exists(), "a file a day old is taken away by the next start");
        assert!(new.exists());
        assert!(mate.exists(), "a file that is not a first message is left alone");
        let _ = std::fs::remove_dir_all(&folder);
    }
}
