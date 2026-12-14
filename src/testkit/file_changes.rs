//! What can happen to a program's file after something kept a version for it (`update_check::reread::Stamp`: where the file is, how big it is and when it changed): nothing, a byte more under the same time,
//! the time moved under the same size, and the same file put in another folder. Written once, so that every reader of a kept version is tried against the same cases; the files are stand-ins that a
//! test staged in a folder of its own, and no program is run.

use std::fs::OpenOptions;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

/// A thing that happens to a program's file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    /// Nothing: it is the file that the version was read from.
    Nothing,
    /// A byte was added and the time put back: only the size is another.
    Bigger,
    /// The time moved and the size is the same.
    Touched,
    /// The same bytes under the same time, in another folder: only the place is another.
    Moved,
}

impl Change {
    pub const ALL: [Change; 4] = [Change::Nothing, Change::Bigger, Change::Touched, Change::Moved];

    /// Whether the file that stands after the change is the one that a version read from the file before it is kept for.
    pub fn is_the_same_file(self) -> bool {
        self == Change::Nothing
    }

    /// Makes the change to `file` and says where the file stands then. `elsewhere` is a folder of the test's own that exists, which the file is moved into.
    pub fn make(self, file: &Path, elsewhere: &Path) -> PathBuf {
        let was = std::fs::metadata(file).and_then(|meta| meta.modified()).expect("a stand-in file says when it changed");
        match self {
            Change::Nothing => file.to_path_buf(),
            Change::Bigger => {
                OpenOptions::new().append(true).open(file).and_then(|mut open| open.write_all(b"# a byte more\n")).expect("a stand-in that grows");
                set_time(file, was);
                file.to_path_buf()
            }
            Change::Touched => {
                set_time(file, was + Duration::from_secs(60));
                file.to_path_buf()
            }
            Change::Moved => {
                let to = elsewhere.join(file.file_name().expect("a file has a name"));
                std::fs::rename(file, &to).expect("a stand-in that moves");
                to
            }
        }
    }
}

/// Puts the time of change of `file` at `time`.
fn set_time(file: &Path, time: SystemTime) {
    OpenOptions::new().write(true).open(file).and_then(|open| open.set_modified(time)).expect("the time of a stand-in");
}
