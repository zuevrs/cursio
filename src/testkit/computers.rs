//! A Computer called `devbox` and the folder of stand-in programs that stands for what is on it (an ssh that connects nowhere and says what a real one was seen to say):
//! what the tests of the Computers that speak use, and the tests of the engine that run a command on one.

use crate::config::MachineConfig;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;

/// A folder of stand-in programs that goes away with the test (a pass or a panic alike).
#[cfg(unix)]
pub struct Stand {
    dir: Scratch,
}

#[cfg(unix)]
impl Stand {
    pub fn new(name: &str) -> Stand {
        let dir = Scratch::new(name);
        dir.create();
        Stand { dir }
    }

    /// A program called `name` that runs `script` (the lines of an `sh` script), and the way to it. A name is used once in a folder: a
    /// second program of the same name replaces the first whole.
    #[cfg(unix)]
    pub fn program(&self, name: &str, script: &str) -> String {
        stage::executable(&self.dir.join(name), format!("#!/bin/sh\n{script}\n")).to_string_lossy().into_owned()
    }

    /// An ssh that connects nowhere and does what `script` says: the words of its own, and the exit it ends with.
    #[cfg(unix)]
    pub fn ssh(&self, name: &str, script: &str) -> String {
        self.program(name, script)
    }

    /// `ssh`, run once with no word at all before the test uses it, for a test whose clock starts when the connection does. The system holds back the
    /// first run of a program that it has not seen, one at a time over the whole Mac, and a gate that runs its shards together has that line seconds deep:
    /// a stand-in written a moment ago was not yet running when the six seconds that such a test waits for its first line were out, and was told as a
    /// computer that said nothing. The look is paid here, in the time of the test. A real ssh is always given the host and a stand-in that is run with no
    /// word is no call of it, so the script is not run then: it ends at once and says nothing.
    #[cfg(unix)]
    pub fn ssh_looked_at(&self, name: &str, script: &str) -> String {
        let way = self.program(name, &format!("[ \"$#\" -gt 0 ] || exit 0\n{script}"));
        stage::first_run(std::path::Path::new(&way));
        way
    }

    /// A file called `name` with `text` in it, as it is (a stand-in that must say a text with quotes in it reads it with `cat`), and the
    /// way to it.
    pub fn file(&self, name: &str, text: &str) -> String {
        let path = self.dir.join(name);
        std::fs::write(&path, text).unwrap();
        path.to_string_lossy().into_owned()
    }
}

/// A Computer called `devbox`. `command` is the Cursio there: none is the place that an update keeps, or `cursio` on its PATH.
pub fn computer(command: Option<&str>) -> MachineConfig {
    MachineConfig {
        name: "devbox".to_string(),
        host: "me@devbox.example.com".to_string(),
        command: command.map(str::to_string),
        ssh_args: Vec::new(),
        watch: false,
    }
}
