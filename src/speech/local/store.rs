//! Where the model is kept on the disk, what stands there, and what taking it away means.
//!
//! Everything is in a folder of Cursio's own, `speech/models/ID`, and Cursio touches nothing outside it. What stands there is told from the files and from nothing else (no flag that a crash could
//! leave true): the model in its place, the part that a download makes (`.part`), a small manifest that is written only after the model was checked and put in its place, and the lock of a download.
//! A file that stands where the model goes and has no manifest was not put there by Cursio (a person copied it, or an install was cut after the move and before the note): it is told as such, and
//! checked before it is used (`adopt`).
//!
//! Taking the model away removes the files that Cursio made, one by one, by name, and then the folders if they are empty. It never removes a folder with something else in it, and it is refused while
//! the model is in use.

use super::cancel::Cancel;
use super::pins::Model;
use super::verify::{self, Wrong};
use crate::update_check::download;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};

/// The note that is written when the model has been checked and put in its place.
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Manifest {
    id: String,
    bytes: u64,
    sha256: String,
    /// Seconds since 1970, when it was put in its place.
    installed: u64,
}

const MANIFEST: &str = "manifest.json";
const PART_END: &str = ".part";

/// What stands on the disk for the model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Standing {
    /// Nothing.
    Absent,
    /// A download stopped part way: this many bytes are there, and it can be taken up again.
    Partial { have: u64 },
    /// The model is there, was checked when it was put there, and is the size that was pinned.
    Installed,
    /// A file is where the model goes and Cursio did not put it there (or the note of it was lost): it has to be checked before it is used.
    Unverified,
    /// A file is there that is not the pinned one: short, or not a model at all.
    Damaged(Wrong),
    /// The folder or the file cannot be read: in the system's words.
    Unreadable(String),
}

/// Why the model could not be taken away.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NotRemoved {
    /// A recognition is using it, or is loading it.
    InUse,
    /// A download of it is going on.
    Downloading,
    /// A file could not be removed: in the system's words.
    Failed(String),
}

/// What taking the model away did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Removed {
    /// The bytes that were freed.
    pub bytes: u64,
    /// Whether the folder of the model still holds files that are not Cursio's: they were left where they are.
    pub left_alone: bool,
}

/// Settings and the recognizer construct independent handles to the same files.
#[derive(Clone, Debug)]
pub struct Store {
    root: PathBuf,
}

/// A recognition that uses the model: while it is held the model cannot be taken away.
#[derive(Debug)]
pub struct InUse(PathBuf);

static USERS: LazyLock<Mutex<HashMap<PathBuf, usize>>> = LazyLock::new(Default::default);

fn canonical(path: &Path) -> PathBuf {
    path.canonicalize().unwrap_or_else(|_| path.to_owned())
}

impl Drop for InUse {
    fn drop(&mut self) {
        let mut users = USERS.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(count) = users.get_mut(&self.0) {
            *count -= 1;
            if *count == 0 { users.remove(&self.0); }
        }
    }
}

impl Store {
    /// The store under `root` (`speech` in Cursio's own folder). Nothing is made until something is written.
    pub fn new(root: impl Into<PathBuf>) -> Store {
        Store { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    fn models(&self) -> PathBuf {
        self.root.join("models")
    }

    /// The folder of one model.
    pub fn dir(&self, model: &Model) -> PathBuf {
        self.models().join(model.id)
    }

    /// Where the model is when it is in its place.
    pub fn path(&self, model: &Model) -> PathBuf {
        self.dir(model).join(model.file)
    }

    /// Where a download of it is made.
    pub fn part(&self, model: &Model) -> PathBuf {
        self.dir(model).join(format!("{}{PART_END}", model.file))
    }

    fn manifest(&self, model: &Model) -> PathBuf {
        self.dir(model).join(MANIFEST)
    }

    /// Makes the folder of the model.
    pub fn make_dir(&self, model: &Model) -> std::io::Result<()> {
        std::fs::create_dir_all(self.dir(model))
    }

    /// Notes that the model is in use, for as long as the value lives.
    pub fn use_model(&self, model: &Model) -> InUse {
        let mut users = USERS.lock().unwrap_or_else(|e| e.into_inner());
        let path = canonical(&self.path(model));
        *users.entry(path.clone()).or_default() += 1;
        InUse(path)
    }

    #[cfg(test)]
    pub fn users(&self) -> usize {
        let root = canonical(self.root());
        USERS.lock().unwrap_or_else(|e| e.into_inner()).iter()
            .filter(|(path, _)| path.starts_with(&root)).map(|(_, count)| *count).sum()
    }

    /// Whether the note of the model says that this very model was put in its place.
    fn noted(&self, model: &Model) -> bool {
        let Some(text) = crate::os_fs::read_note(&self.manifest(model)) else { return false };
        serde_json::from_str::<Manifest>(&text).is_ok_and(|note| note.id == model.id && note.bytes == model.bytes && note.sha256 == model.sha256)
    }

    /// What stands on the disk for `model`: told from the files, with the cheap check (size and head) and not the digest.
    pub fn standing(&self, model: &Model) -> Standing {
        let path = self.path(model);
        match std::fs::symlink_metadata(&path) {
            Ok(meta) if meta.is_dir() => Standing::Unreadable(crate::io_words::why(&std::io::Error::from(std::io::ErrorKind::IsADirectory))),
            Ok(_) => match verify::quick(&path, model.bytes) {
                Ok(_) if self.noted(model) => Standing::Installed,
                Ok(_) => Standing::Unverified,
                Err(Wrong::Unreadable(why)) => Standing::Unreadable(why),
                Err(wrong) => Standing::Damaged(wrong),
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => match std::fs::metadata(self.part(model)) {
                Ok(meta) if meta.len() > model.bytes => Standing::Damaged(Wrong::Size { want: model.bytes, got: meta.len() }),
                Ok(meta) => Standing::Partial { have: meta.len() },
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => Standing::Absent,
                Err(error) => Standing::Unreadable(crate::io_words::why(&error)),
            },
            Err(error) => Standing::Unreadable(crate::io_words::why(&error)),
        }
    }

    /// Puts the part in the model's place and notes it. The part must already have been checked: this only moves it, whole, and the move is one rename, so the model is there entirely or not at all.
    pub fn install(&self, model: &Model, now: u64) -> std::io::Result<()> {
        crate::os_fs::rename_over(self.part(model), self.path(model))?;
        super::live::model_changed(&self.path(model));
        self.note(model, now)
    }

    fn note(&self, model: &Model, now: u64) -> std::io::Result<()> {
        let note = Manifest { id: model.id.to_string(), bytes: model.bytes, sha256: model.sha256.to_string(), installed: now };
        let text = serde_json::to_string_pretty(&note).map_err(std::io::Error::other)?;
        crate::atomic_file::write(&self.manifest(model), text.as_bytes(), crate::atomic_file::Mode::Usual)
    }

    /// Checks a model that Cursio did not put in its place (a person copied it) against its digest, and notes it if it is the pinned one. A file that is not is left where it is: it is the person's,
    /// and `remove` is the way to be rid of it. `read` and `stop` are those of `verify::sha256_of`.
    pub fn adopt(&self, model: &Model, now: u64, read: &mut dyn FnMut(u64), stop: &Cancel) -> Result<(), Wrong> {
        verify::deep(&self.path(model), model.bytes, model.sha256, read, stop)?;
        super::live::model_changed(&self.path(model));
        self.note(model, now).map_err(|error| Wrong::Unreadable(crate::io_words::why(&error)))
    }

    /// Takes the model away: its file, its part and its note, by name, and then its folder if nothing else is in it. Other files in the folder, and every other folder, are left alone.
    pub fn remove(&self, model: &Model) -> Result<Removed, NotRemoved> {
        // Keep acquisition and unlink mutually exclusive. Release the registry
        // before retiring a host, which may itself drop a model guard.
        let users = USERS.lock().unwrap_or_else(|e| e.into_inner());
        if users.contains_key(&canonical(&self.path(model))) {
            return Err(NotRemoved::InUse);
        }
        let dir = self.dir(model);
        // A download that is going on holds the lock of the folder; the lock is taken for the removal and let go of with it.
        let lock = if dir.exists() {
            match download::take(&dir) {
                Ok(Some(lock)) => Some(lock),
                Ok(None) => return Err(NotRemoved::Downloading),
                Err(error) => return Err(NotRemoved::Failed(crate::io_words::why(&error))),
            }
        } else {
            None
        };
        let mut bytes = 0;
        for file in [self.path(model), self.part(model), self.manifest(model)] {
            match std::fs::symlink_metadata(&file) {
                // Not Cursio's: a folder where a file of Cursio's goes is somebody's own.
                Ok(meta) if meta.is_dir() => {}
                Ok(meta) => {
                    std::fs::remove_file(&file).map_err(|error| NotRemoved::Failed(crate::io_words::why(&error)))?;
                    bytes += meta.len();
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(NotRemoved::Failed(crate::io_words::why(&error))),
            }
        }
        drop(users);
        drop(lock);
        // Folders go only when empty (`remove_dir` refuses a folder with anything in it).
        let left_alone = dir.exists() && std::fs::remove_dir(&dir).is_err();
        if !left_alone {
            let _ = std::fs::remove_dir(self.models());
            let _ = std::fs::remove_dir(&self.root);
        }
        super::live::model_changed(&self.path(model));
        Ok(Removed { bytes, left_alone })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::speech::local::fake_tests::{model_bytes as fake_bytes, model_of as fake_model};
    use crate::testkit::scratch::Scratch;

    fn place(store: &Store, model: &Model, name: &Path, bytes: &[u8]) {
        store.make_dir(model).unwrap();
        std::fs::write(name, bytes).unwrap();
    }

    #[test]
    fn nothing_is_made_until_something_is_written() {
        let scratch = Scratch::new("store-empty");
        let store = Store::new(scratch.path().join("speech"));
        let model = fake_model(&fake_bytes(2000));
        assert_eq!(store.standing(&model), Standing::Absent);
        assert!(!scratch.path().exists(), "asking what stands there makes no folder");
    }

    #[test]
    fn a_part_is_a_partial_download_and_one_that_is_too_big_is_damaged() {
        let scratch = Scratch::new("store-part");
        let store = Store::new(scratch.path().join("speech"));
        let bytes = fake_bytes(2000);
        let model = fake_model(&bytes);
        place(&store, &model, &store.part(&model), &bytes[..700]);
        assert_eq!(store.standing(&model), Standing::Partial { have: 700 });
        place(&store, &model, &store.part(&model), &fake_bytes(2500));
        assert_eq!(store.standing(&model), Standing::Damaged(Wrong::Size { want: 2000, got: 2500 }));
    }

    #[test]
    fn a_model_that_was_installed_is_told_installed_and_one_that_was_copied_is_told_unverified() {
        let scratch = Scratch::new("store-installed");
        let store = Store::new(scratch.path().join("speech"));
        let bytes = fake_bytes(3000);
        let model = fake_model(&bytes);
        place(&store, &model, &store.part(&model), &bytes);
        store.install(&model, 1_700_000_000).unwrap();
        assert_eq!(store.standing(&model), Standing::Installed);
        assert!(!store.part(&model).exists(), "the part was moved, not copied");
        std::fs::remove_file(store.manifest(&model)).unwrap();
        assert_eq!(store.standing(&model), Standing::Unverified, "no note: it was not checked here");
        store.adopt(&model, 1_700_000_001, &mut |_| {}, &Cancel::new()).unwrap();
        assert_eq!(store.standing(&model), Standing::Installed);
    }

    #[test]
    fn a_note_of_another_model_does_not_vouch_for_this_one() {
        let scratch = Scratch::new("store-note");
        let store = Store::new(scratch.path().join("speech"));
        let bytes = fake_bytes(1000);
        let model = fake_model(&bytes);
        place(&store, &model, &store.path(&model), &bytes);
        std::fs::write(store.manifest(&model), r#"{"id":"fake-model","bytes":1000,"sha256":"00","installed":1}"#).unwrap();
        assert_eq!(store.standing(&model), Standing::Unverified);
        std::fs::write(store.manifest(&model), "not json").unwrap();
        assert_eq!(store.standing(&model), Standing::Unverified);
    }

    #[test]
    fn a_file_of_the_right_size_with_other_content_is_not_adopted_and_is_left_where_it_is() {
        let scratch = Scratch::new("store-adopt-bad");
        let store = Store::new(scratch.path().join("speech"));
        let bytes = fake_bytes(1500);
        let model = fake_model(&bytes);
        let mut other = bytes.clone();
        other[900] ^= 1;
        place(&store, &model, &store.path(&model), &other);
        assert_eq!(store.standing(&model), Standing::Unverified);
        let result = store.adopt(&model, 1, &mut |_| {}, &Cancel::new());
        assert!(matches!(result, Err(Wrong::Digest { .. })), "{result:?}");
        assert!(store.path(&model).exists(), "it is the person's file: only a press of Remove takes it");
        assert_ne!(store.standing(&model), Standing::Installed);
    }

    #[test]
    fn a_file_of_the_wrong_size_or_head_is_damaged_and_a_folder_in_its_place_is_unreadable() {
        let scratch = Scratch::new("store-damaged");
        let store = Store::new(scratch.path().join("speech"));
        let bytes = fake_bytes(1200);
        let model = fake_model(&bytes);
        place(&store, &model, &store.path(&model), &bytes[..1100]);
        assert_eq!(store.standing(&model), Standing::Damaged(Wrong::Size { want: 1200, got: 1100 }));
        place(&store, &model, &store.path(&model), &vec![b'z'; 1200]);
        assert!(matches!(store.standing(&model), Standing::Damaged(Wrong::Head(_))));
        std::fs::remove_file(store.path(&model)).unwrap();
        std::fs::create_dir(store.path(&model)).unwrap();
        assert!(matches!(store.standing(&model), Standing::Unreadable(_)));
    }

    #[test]
    fn taking_the_model_away_removes_what_cursio_made_and_leaves_other_files_and_other_models() {
        let scratch = Scratch::new("store-remove");
        let store = Store::new(scratch.path().join("speech"));
        let bytes = fake_bytes(2000);
        let model = fake_model(&bytes);
        place(&store, &model, &store.part(&model), &bytes);
        store.install(&model, 5).unwrap();
        std::fs::write(store.part(&model), b"half").unwrap();
        std::fs::write(store.dir(&model).join("notes.txt"), b"mine").unwrap();
        let other = store.models().join("another-model");
        std::fs::create_dir_all(&other).unwrap();
        std::fs::write(other.join("another.gguf"), b"theirs").unwrap();
        let note_len = std::fs::metadata(store.manifest(&model)).unwrap().len();
        let removed = store.remove(&model).unwrap();
        assert_eq!(removed, Removed { bytes: 2000 + 4 + note_len, left_alone: true });
        assert!(!store.path(&model).exists() && !store.part(&model).exists() && !store.manifest(&model).exists());
        assert!(store.dir(&model).join("notes.txt").exists(), "a file that Cursio did not make is not removed");
        assert!(other.join("another.gguf").exists(), "another model is not touched");
        assert_eq!(store.standing(&model), Standing::Absent);
    }

    #[test]
    fn taking_the_only_model_away_leaves_no_folder_behind() {
        let scratch = Scratch::new("store-clean");
        let store = Store::new(scratch.path().join("speech"));
        let bytes = fake_bytes(900);
        let model = fake_model(&bytes);
        place(&store, &model, &store.part(&model), &bytes);
        store.install(&model, 5).unwrap();
        let note_len = std::fs::metadata(store.manifest(&model)).unwrap().len();
        assert_eq!(store.remove(&model), Ok(Removed { bytes: 900 + note_len, left_alone: false }));
        assert!(!store.root().exists(), "an empty speech folder is not left");
        assert!(scratch.path().exists());
        assert_eq!(store.remove(&model), Ok(Removed { bytes: 0, left_alone: false }), "taking away what is not there is not a failure");
    }

    #[test]
    fn the_model_is_not_taken_away_while_it_is_used_or_downloaded() {
        let scratch = Scratch::new("store-busy");
        let store = Store::new(scratch.path().join("speech"));
        let bytes = fake_bytes(800);
        let model = fake_model(&bytes);
        place(&store, &model, &store.part(&model), &bytes);
        store.install(&model, 5).unwrap();
        let using = store.use_model(&model);
        let other = Store::new(store.root().join("models/.."));
        let second = other.use_model(&model);
        assert_eq!(other.remove(&model), Err(NotRemoved::InUse));
        assert_eq!(store.users(), 2);
        assert_eq!(store.remove(&model), Err(NotRemoved::InUse));
        drop(using);
        assert_eq!(store.remove(&model), Err(NotRemoved::InUse), "one of two is still using it");
        drop(second);
        assert_eq!(store.users(), 0);
        let lock = download::take(&store.dir(&model)).unwrap().expect("the lock is free");
        assert_eq!(store.remove(&model), Err(NotRemoved::Downloading));
        assert!(store.path(&model).exists());
        drop(lock);
        assert!(store.remove(&model).is_ok());
        assert!(!store.path(&model).exists());
    }
}

/// Piper publishes a pair of files together. Its partial directory becomes
/// resumable only once the receipt for both empty files is on disk.
#[cfg(target_os = "macos")]
pub(crate) mod piper {
    use std::fs::{self, File, OpenOptions};
    use std::io::{self, Seek as _, SeekFrom, Write};
    use std::os::unix::fs::{DirBuilderExt as _, MetadataExt as _, OpenOptionsExt as _};
    use std::path::{Path, PathBuf};

    /// A failed create or receipt write must not occupy the retry path.
    /// Only remove names we created, never sweep an unrecognised directory.
    pub(crate) fn prepare<E: From<io::Error>>(
        stage: &Path,
        names: [&str; 2],
        receipt: &str,
        initialize: impl FnOnce(&Path) -> Result<(), E>,
    ) -> Result<(), E> {
        if stage.try_exists()? {
            return Ok(());
        }
        let temp = crate::atomic_file::staging_beside(stage);
        fs::DirBuilder::new().mode(0o700).create(&temp)?;
        let result = initialize(&temp).and_then(|()| {
            crate::os_fs::rename_over(&temp, stage).map_err(E::from)
        });
        if result.is_err() {
            for name in names.into_iter().chain([receipt]) {
                let _ = fs::remove_file(temp.join(name));
            }
            let _ = fs::remove_dir(temp);
        }
        result
    }

    /// Keep the same handle across the network wait, verification and sync.
    /// A name checked before the request can point elsewhere on return.
    pub(crate) struct Part {
        path: PathBuf,
        file: File,
        synced: Option<fs::Metadata>,
    }

    impl Part {
        pub(crate) fn open(path: &Path) -> io::Result<Self> {
            let file = OpenOptions::new()
                .write(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(path)?;
            let part = Self { path: path.to_owned(), file, synced: None };
            part.ensure_current()?;
            Ok(part)
        }

        pub(crate) fn ensure_current(&self) -> io::Result<()> {
            let held = self.file.metadata()?;
            let named = self.path.symlink_metadata()?;
            if !named.is_file()
                || held.nlink() != 1
                || held.mode() & 0o177 != 0
                || (held.dev(), held.ino()) != (named.dev(), named.ino())
            {
                return Err(io::ErrorKind::InvalidData.into());
            }
            // A second writer can change the bytes without replacing the inode
            // while the other half of the pair is still in flight.
            if let Some(before) = &self.synced
                && (held.len(), held.mtime(), held.mtime_nsec(), held.ctime(), held.ctime_nsec())
                    != (before.len(), before.mtime(), before.mtime_nsec(), before.ctime(), before.ctime_nsec())
            {
                return Err(io::ErrorKind::InvalidData.into());
            }
            Ok(())
        }

        pub(crate) fn reset(&self) -> io::Result<()> {
            self.ensure_current()?;
            self.file.set_len(0)
        }

        /// A 200 reply to a range starts at zero. Overwrite in place so
        /// a second disconnect before the first byte retains the prefix.
        pub(crate) fn restart_at(&mut self, start: u64) -> io::Result<()> {
            self.ensure_current()?;
            if start > self.file.metadata()?.len() {
                return Err(io::ErrorKind::UnexpectedEof.into());
            }
            self.file.seek(SeekFrom::Start(start))?;
            Ok(())
        }

        /// A previous attempt can leave all bytes present even when sync
        /// failed. Retry the flush before trusting a complete local part.
        pub(crate) fn finish(&mut self) -> io::Result<()> {
            self.ensure_current()?;
            self.file.sync_all()?;
            self.synced = Some(self.file.metadata()?);
            Ok(())
        }
    }

    impl Write for Part {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            // Cancellation and progress callbacks can run between chunks.
            self.ensure_current()?;
            self.file.write(bytes)
        }

        fn flush(&mut self) -> io::Result<()> {
            self.file.flush()
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use crate::testkit::scratch::Scratch;

        fn empty(path: &Path) -> io::Result<File> {
            OpenOptions::new().mode(0o600).create_new(true).write(true).open(path)
        }

        #[test]
        fn failure_before_the_receipt_does_not_block_retry_or_adopt_a_stranger() {
            let temp = Scratch::new("piper-stage");
            let stage = temp.create().join("pending");
            let names = ["model", "sidecar"];
            let result = prepare(&stage, names, ".receipt", |dir| {
                empty(&dir.join(names[0]))?;
                Err(io::Error::from(io::ErrorKind::StorageFull))
            });
            assert_eq!(result.unwrap_err().kind(), io::ErrorKind::StorageFull);
            assert!(!stage.exists());
            prepare(&stage, names, ".receipt", |dir| -> io::Result<()> {
                for name in names {
                    empty(&dir.join(name))?;
                }
                empty(&dir.join(".receipt"))?;
                Ok(())
            })
            .unwrap();
            let model = stage.join(names[0]);
            let mut part = Part::open(&model).unwrap();
            part.write_all(b"kept").unwrap();
            prepare::<io::Error>(&stage, names, ".receipt", |_| panic!("already staged")).unwrap();
            assert_eq!(fs::read(model).unwrap(), b"kept");
        }

        #[test]
        fn a_disconnect_after_a_range_was_ignored_keeps_the_existing_prefix() {
            let temp = Scratch::new("piper-prefix");
            let path = temp.create().join("model");
            empty(&path).unwrap().write_all(b"prior").unwrap();
            let mut part = Part::open(&path).unwrap();
            part.restart_at(0).unwrap();
            part.write_all(b"pr").unwrap();
            drop(part);
            assert_eq!(fs::read(&path).unwrap(), b"prior");
            let mut retry = Part::open(&path).unwrap();
            assert!(retry.restart_at(6).is_err());
            retry.restart_at(5).unwrap();
            retry.write_all(b"ity").unwrap();
            retry.finish().unwrap();
            assert_eq!(fs::read(path).unwrap(), b"priority");
        }

        #[test]
        fn verification_expires_when_another_writer_changes_the_same_file() {
            let temp = Scratch::new("piper-overwrite");
            let path = temp.create().join("model");
            let mut other = empty(&path).unwrap();
            let mut part = Part::open(&path).unwrap();
            part.write_all(b"verified").unwrap();
            part.finish().unwrap();
            part.ensure_current().unwrap();
            other.set_len(0).unwrap();
            other.write_all(b"other content").unwrap();
            assert!(part.ensure_current().is_err());
            assert!(part.reset().is_err());
            assert_eq!(fs::read(path).unwrap(), b"other content");
        }

        #[test]
        fn a_replacement_during_transfer_cannot_receive_bytes_or_be_reset() {
            let temp = Scratch::new("piper-swap");
            let path = temp.create().join("staged");
            empty(&path).unwrap();
            let mut part = Part::open(&path).unwrap();
            part.write_all(b"partial").unwrap();
            let original = temp.path().join("before");
            crate::os_fs::rename_over(&path, &original).unwrap();
            empty(&path).unwrap().write_all(b"personal").unwrap();
            assert!(part.write_all(b"tail").is_err());
            assert!(part.reset().is_err());
            assert!(part.finish().is_err());
            assert_eq!(fs::read(&path).unwrap(), b"personal");
            assert_eq!(fs::read(&original).unwrap(), b"partial");
        }
    }
}
