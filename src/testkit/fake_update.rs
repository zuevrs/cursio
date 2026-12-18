//! Tests only: an agent that stands on a computer in more than one place, and an `update` that does what a test says, for the tests that check that an update came to what the row says of it
//! (`agent_update_run/verify_tests.rs`). The agent is Claude Code's `claude` and each copy is a script in a folder of the test's own: no program of the person's, no program of a vendor,
//! no network and no account is touched, and nothing is written outside the test's scratch folder.
//!
//! A copy says its version (`claude --version`) from the file `version` beside it, and `claude update` runs the file `update.sh` of its folder: what an update does is the text of that file, written by
//! the test (`Install::on_update`) and read by the shell that the line runs in, with `here` set to the folder of the copy that was run. The script of a copy never changes, so its size and the time
//! of its change stay what they were however many updates it takes, as a launcher's do that npm unpacks and a shim's of a version manager: a test of a program that IS replaced puts a new file in
//! its place (`Install::replace_with`).

use crate::agent_update_run::Way;
use crate::testkit::scratch::Scratch;
use crate::testkit::stage;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// What every copy is. Only what the shell has built in runs when it is asked its version (`read`, `echo`), so that the folders that it is run with are no matter: the PATH that a program is asked its
/// version with is the system's choice (`catalogue::path_for_agent_at`) and not the test's.
const SCRIPT: &str = "#!/bin/sh\nhere=\"${0%/*}\"\nif [ \"$1\" = update ]; then\n  . \"$here/update.sh\"\n  exit $?\nfi\nread -r said < \"$here/version\" || exit 1\necho \"$said (Claude Code)\"\n";

/// A computer of a test: a folder that the copies are put in, which goes away with the test.
pub struct Computer {
    root: Scratch,
}

/// One copy of the agent, in a folder of its own.
pub struct Install {
    folder: PathBuf,
    program: PathBuf,
}

impl Computer {
    /// A computer with nothing on it.
    pub fn new(name: &str) -> Computer {
        let root = Scratch::new(name);
        root.create();
        Computer { root }
    }

    /// The folder of the test's own that the copies are in.
    pub fn root(&self) -> &Path {
        self.root.path()
    }

    /// A copy of the agent in the folder `folder` of this computer (made if it is not), saying `version`. Its first run is made here, so that the system's look at a program that was never run
    /// is not in the time of the update that is under test. It does nothing when it is updated until `on_update` says what.
    pub fn install(&self, folder: &str, version: &str) -> Install {
        let folder = self.root().join(folder);
        std::fs::create_dir_all(&folder).expect("a folder for a stand-in copy");
        let program = stage::executable(&folder.join("claude"), SCRIPT);
        let install = Install { folder, program };
        install.says(version);
        install.on_update("");
        stage::first_run(&install.program);
        install
    }
}

impl Install {
    /// The program, as a folder of a PATH would hold it.
    pub fn program(&self) -> &Path {
        &self.program
    }

    /// The folder of the copy: where a PATH names it.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// What the copy says for `--version` from now on. The program is not written: its size and the time of its change are what they were.
    pub fn says(&self, version: &str) {
        std::fs::write(self.folder.join("version"), format!("{version}\n")).expect("the version of a stand-in copy");
    }

    /// What `claude update` of this copy does: the text of a shell script, with `here` the folder of the copy. `exit 3` ends the update with that code; the end of the text ends it well.
    pub fn on_update(&self, script: &str) {
        std::fs::write(self.folder.join("update.sh"), script).expect("the update of a stand-in copy");
    }

    /// Puts a program of another kind in the place of the copy, as an update that replaces the file does: the new one is staged beside it and renamed over it, and says what `script` says.
    pub fn replace_with(&self, script: &str) {
        stage::executable(&self.program, script);
        stage::first_run(&self.program);
    }

    /// Takes the program away (the folder stays).
    pub fn remove(&self) {
        std::fs::remove_file(&self.program).expect("a stand-in copy that goes");
    }
}

/// The programs whose kept version has been let go of on this thread (`catalogue::forget_version_of`), in the order it was: what a test asks when an update ended on the thread of its own.
pub fn forgotten() -> Vec<PathBuf> {
    crate::catalogue::forgotten_here()
}

/// Says, for this test's thread until what comes back is let go of, which copy the person's shell runs (`agents::copies`): the program of a card by name, and the way to the copy that is in one of the
/// places that the test gives. The shell is not asked and no program is run.
pub fn shell_runs(ways: &[(&str, &Path)]) -> crate::agents::copies::Said {
    crate::agents::copies::say(ways)
}

/// The way that a line is run in, with these folders on its PATH in their order and the time that it is given: a plain shell, so that no startup file of whoever runs the test is read.
pub fn way(folders: &[&Path], within: Duration) -> Way {
    let path = std::env::join_paths(folders).expect("folders that make a PATH");
    Way::stand_in("/bin/sh", &["-c"], within).with_path(Path::new(&path))
}
