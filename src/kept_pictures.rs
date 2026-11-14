//! Where the pictures that go along with a message are kept, and how much of the disk they may take (b449).
//!
//! A message that was sent keeps only the PATH of its pictures, so a picture has to stay where that path points for as long as a Thread shows the message.
//! They were kept in the system's temporary folder, which macOS tidies some days after a file was last used: a Thread that was open the week after showed an
//! empty sign where a pasted screenshot had been, and so did a session that was loaded from its history. They are kept in the folder of Cursio's own data
//! now, where nothing takes them away but the cap below. Who may read them and how a file is named stays as it was (`chat_ui::keep_file`, `acp::transcript`).

use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// The most that the pictures of one folder weigh. A screenshot of a Retina screen is one to five megabytes as a PNG and a photograph up to twenty, so this
/// holds a hundred of them or more, as many as a person looks back at in one Thread; it is a quarter of what the checkpoints of one project may hold (2 GiB),
/// so the pictures are never the greater part of what Cursio keeps on the disk. A picture that comes when the folder is over the cap takes the place of the one
/// that was used longest ago (`tidy`). It is a constant and no setting because nobody has a reason to want it another size.
pub(crate) const MOST_BYTES: u64 = 512 << 20;

/// Where the pictures that were pasted into a field, dropped on one or put on a card are kept (`pasted-HASH.png`).
#[cfg(feature = "gui")]
pub(crate) fn pasted_dir() -> PathBuf {
    crate::config::data_dir().join("pasted")
}

/// Where the pictures that an agent gave, in what it said or in what a tool gave back, are kept (`image-N-HASH.png`).
pub(crate) fn images_dir() -> PathBuf {
    crate::config::data_dir().join("images")
}

/// Where pasted pictures were kept before they were moved to the folder of the data: the system's temporary folder. A message that was sent then still names a
/// file there, so it is still known as a pasted picture (`chat_ui::is_pasted`) and its picture is drawn for as long as the system has not tidied it.
#[cfg(feature = "gui")]
pub(crate) fn old_pasted_dir() -> PathBuf {
    std::env::temp_dir().join("cursio-pasted")
}

/// Where the pictures of an agent were kept before: the same. A picture that an old message points at may still be taken into a question (`acp::transcript`).
/// A test build keeps them with the other folders of the test process, which go when it ends.
pub(crate) fn old_images_dir() -> PathBuf {
    #[cfg(test)]
    return crate::testkit::scratch::process_dir("cursio-images");
    #[cfg(not(test))]
    std::env::temp_dir().join("cursio-images")
}

/// The picture at `path`, which is in `dir`, was written or asked for just now: it is the newest of its folder and the last to go, and the folder is held to
/// `MOST_BYTES`. None of it is the caller's matter: a picture that cannot be touched or a folder that cannot be read is left as it is.
pub(crate) fn kept(path: &Path, dir: &Path) {
    held_to(path, dir, MOST_BYTES);
}

/// The most that one of Cursio's folders among the system's temporary files weighs: the files that go along with a message (`chat::context_dir`), the copies of a
/// pane's scrollback that an editor opens and the pictures of `cursio browser shot`. They were left there for the system to clear. macOS tidies a file some days
/// after it was last used, but Windows does not by itself (only its optional Storage Sense does), so there a file came for every paste, every scrollback that was
/// opened and every shot, and none went. Each of the folders is held to this many bytes now, the file that was used longest ago going first, which is what the
/// other systems did anyway. It is thousands of pastes or dozens of pictures, more than a Thread looks back at, and half of what the pictures of the data may hold.
pub(crate) const MOST_TEMP_BYTES: u64 = 256 << 20;

/// The file at `path`, which is in `dir`, was written or asked for just now: it is the newest of its folder and the last to go, and the folder is held to `most`
/// bytes (`MOST_BYTES` for the pictures of the data, `MOST_TEMP_BYTES` for a folder among the temporary files). None of it is the caller's matter: a file that cannot
/// be touched or a folder that cannot be read is left as it is.
pub(crate) fn held_to(path: &Path, dir: &Path, most: u64) {
    used_now(path);
    tidy(dir, path, most);
}

/// The picture at `path` was used just now (the same picture was pasted again): it is the newest of its folder, and the last to go.
fn used_now(path: &Path) {
    let _ = std::fs::File::options().write(true).open(path).and_then(|file| file.set_modified(SystemTime::now()));
}

/// The pictures of `dir` are held to `most` bytes: while they weigh more, the one that was used longest ago goes, never `keep` (the picture that was just
/// written), a name that begins with a dot (a write that is not done) or a thing that is no file. A file that cannot be taken away is left, so what comes
/// back is only how many went.
fn tidy(dir: &Path, keep: &Path, most: u64) -> usize {
    let Ok(entries) = std::fs::read_dir(dir) else { return 0 };
    let mut files: Vec<(SystemTime, u64, PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            let unfinished = entry.file_name().to_string_lossy().starts_with('.');
            (meta.is_file() && !unfinished).then(|| (meta.modified().unwrap_or(SystemTime::UNIX_EPOCH), meta.len(), entry.path()))
        })
        .collect();
    let mut total: u64 = files.iter().map(|(_, size, _)| size).sum();
    if total <= most {
        return 0;
    }
    files.sort_by_key(|(used, _, _)| *used);
    let mut gone = 0;
    for (_, size, path) in files {
        if total <= most {
            break;
        }
        if path != keep && std::fs::remove_file(&path).is_ok() {
            total -= size;
            gone += 1;
        }
    }
    gone
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::scratch::Scratch;
    use std::time::Duration;

    /// `count` files of `size` bytes each, named `p0` to `pN`, the first used longest ago and each a minute after the one before it.
    fn pictures(dir: &Path, count: usize, size: usize) -> Vec<PathBuf> {
        let then = SystemTime::now() - Duration::from_secs(60 * 60);
        (0..count)
            .map(|at| {
                let path = dir.join(format!("p{at}.png"));
                std::fs::write(&path, vec![7u8; size]).unwrap();
                std::fs::File::options().write(true).open(&path).unwrap().set_modified(then + Duration::from_secs(60 * at as u64)).unwrap();
                path
            })
            .collect()
    }

    #[test]
    fn the_pictures_are_kept_in_the_folder_of_the_data_and_not_in_the_temporary_folder() {
        let data = crate::config::data_dir();
        assert!(images_dir().starts_with(&data), "{:?} in {data:?}", images_dir());
        #[cfg(feature = "gui")]
        {
            assert!(pasted_dir().starts_with(&data), "{:?} in {data:?}", pasted_dir());
            assert_ne!(pasted_dir(), images_dir(), "a pasted picture and one that an agent gave have a folder each");
            assert_eq!(old_pasted_dir().file_name().and_then(|name| name.to_str()), Some("cursio-pasted"), "the old name is the one that old messages carry");
        }
        assert_eq!(old_images_dir().file_name().and_then(|name| name.to_str()), Some("cursio-images"), "the old name is the one that old messages carry");
    }

    #[test]
    fn a_folder_over_the_cap_loses_the_pictures_that_were_used_longest_ago_first() {
        let place = Scratch::new("kept-pictures-cap");
        let dir = place.create();
        let files = pictures(dir, 6, 100);
        assert_eq!(tidy(dir, &files[5], 350), 3, "600 bytes held to 350 take the three oldest of 100");
        let left: Vec<bool> = files.iter().map(|file| file.exists()).collect();
        assert_eq!(left, [false, false, false, true, true, true], "the oldest went first");
    }

    #[test]
    fn the_picture_that_was_just_written_is_never_the_one_that_goes() {
        let place = Scratch::new("kept-pictures-keep");
        let dir = place.create();
        let files = pictures(dir, 3, 100);
        assert_eq!(tidy(dir, &files[0], 100), 2, "the oldest is the one that is to stay, and the other two go for it");
        assert!(files[0].exists() && !files[1].exists() && !files[2].exists());
        assert_eq!(tidy(dir, &files[0], 0), 0, "a cap that nothing can meet takes nothing that is to stay");
        assert!(files[0].exists());
    }

    #[test]
    fn a_folder_within_the_cap_and_what_is_no_picture_of_ours_are_left_alone() {
        let place = Scratch::new("kept-pictures-alone");
        let dir = place.create();
        let files = pictures(dir, 3, 100);
        assert_eq!(tidy(dir, &files[2], 300), 0, "300 bytes are within a cap of 300");
        assert!(files.iter().all(|file| file.exists()));
        std::fs::write(dir.join(".pasted-half.png"), vec![1u8; 1000]).unwrap();
        std::fs::create_dir(dir.join("folder")).unwrap();
        assert_eq!(tidy(dir, &files[2], 100), 2, "a write that is not done and a folder are not pictures to count or to take away");
        assert!(dir.join(".pasted-half.png").exists() && dir.join("folder").is_dir() && files[2].exists());
        assert_eq!(tidy(&dir.join("nothing here"), &files[2], 0), 0, "a folder that is not there has nothing to take away");
    }

    #[test]
    fn a_picture_that_is_used_again_is_the_newest_of_its_folder() {
        let place = Scratch::new("kept-pictures-used");
        let dir = place.create();
        let files = pictures(dir, 3, 100);
        used_now(&files[0]);
        assert_eq!(tidy(dir, &files[2], 200), 1);
        assert!(files[0].exists() && !files[1].exists() && files[2].exists(), "the one that was pasted again outlived the one before it");
        used_now(&dir.join("not there"));
    }

    /// The weight of the files of a folder, and how many there are.
    fn weight(dir: &Path) -> (u64, usize) {
        let files: Vec<u64> = std::fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().metadata().unwrap().len()).collect();
        (files.iter().sum(), files.len())
    }

    #[test]
    fn a_folder_among_the_temporary_files_stays_within_its_cap_however_many_files_come_to_it() {
        // A folder that nothing sweeps (a Windows `%TEMP%`) got a file for every paste: here three hundred files of a kilobyte come in a blink, far faster than a
        // week of heavy use would bring them, to a folder that may hold ten.
        let place = Scratch::new("kept-pictures-temp-cap");
        let dir = place.create();
        let mut last = dir.join("none");
        for at in 0..300 {
            last = dir.join(format!("paste-{at:012x}.txt"));
            std::fs::write(&last, vec![b'x'; 1_000]).unwrap();
            held_to(&last, dir, 10_000);
        }
        let (bytes, files) = weight(dir);
        assert!(bytes <= 10_000, "{files} files of {bytes} bytes are in a folder that may hold 10000");
        assert!(last.is_file(), "the file that came last is the one that is never taken");
    }

    #[test]
    fn a_file_of_the_temporary_folder_that_is_used_again_outlives_the_ones_that_came_after_it() {
        let place = Scratch::new("kept-pictures-temp-used");
        let dir = place.create();
        let files = pictures(dir, 4, 100);
        // The same text pasted again is the same file: it is written again and is the newest, though it is the first that was there.
        held_to(&files[0], dir, 250);
        assert!(files[0].is_file(), "the file that was asked for is kept");
        assert_eq!(weight(dir).0, 200, "four files of 100 held to 250 are two");
        assert!(!files[1].exists() && !files[2].exists() && files[3].is_file(), "the ones that were used longest ago went");
    }
}
