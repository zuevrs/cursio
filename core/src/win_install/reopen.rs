//! The way back of the row `Session server` on Windows: once the window that asked to end all panes and restart has ended, a small helper opens Cursio again. The Mac's is `mac_install::open_again`,
//! and this is the same function for the same row: the window hands the opening to a helper that outlives it (`Shell::reopen`), and the row says that Cursio opens again only where it has one.
//!
//! WHY after the end. A second Cursio that starts while this one still runs asks the window that runs to come forward (`open_door`), and a window that has not ended answers, so the second one ends and no
//! new window comes (a window that is leaving for a new build says no, `open_door::leaving`, which is how the update of a window starts its build at once; the end of the panes quits the window a moment
//! later and says nothing of the kind). So the new window is started by a helper that waits for this process to end first.
//!
//! The helper is Windows PowerShell, which every Windows 10 and 11 has and which `pc_setup::probe` runs the same way: by its whole path, with no profile, with one line of text that has no double quote in it, so
//! that the one argument it is given is the same on every way of quoting. It waits for this process by its number (`Wait-Process`, at most two minutes, and then it does nothing: a window that has not
//! ended in two minutes is not ending, and the next start of Cursio is the person's own), and runs the small program that stands beside the builds (`STUB`), the one that a double click on the Start menu's
//! entry runs, from the folder that it stands in, as the update of a window starts it (`beside::start`). The number and the place are given in the environment of the helper and never put into its text,
//! so a place with a space or a quote in it is what it is.
//!
//! The helper is started as every helper of ours is (`os_exec::command`: no console window, a group of its own), which is also what keeps it alive when this window ends: it is in no job with the window.
//! It is NOT started with `DETACHED_PROCESS`, as the standalone server is: PowerShell that has no console at all ends at once without running its text, and says no error (tried with the PowerShell 5.1
//! of Windows 11).

use super::{Install, STUB};
use crate::io_words;
use std::io;
use std::path::PathBuf;
use std::process::{Command, Stdio};

/// How long the helper waits for this window to end, in seconds: the helper of the Mac waits as long (`mac_install::relaunch`).
const WAITS_SECONDS: u32 = 120;

/// The variable that says which process the helper waits for.
const PID: &str = "CURSIO_REOPEN_PID";
/// The variable that says what the helper runs once that process has ended.
const OPEN: &str = "CURSIO_REOPEN_OPEN";
/// The variable that says how many seconds the helper waits.
const WAIT: &str = "CURSIO_REOPEN_WAIT";

/// The whole of the helper, on one line: wait for the process (a number that is no process is no wait), do nothing where it is still there at the end of the wait, and else run the program that opens Cursio.
/// It has no double quote, and nothing of what it works on is spliced into it (`PID`, `OPEN`, `WAIT`).
const SCRIPT: &str = "$id = [int]$env:CURSIO_REOPEN_PID; Wait-Process -Id $id -Timeout ([int]$env:CURSIO_REOPEN_WAIT) -ErrorAction SilentlyContinue; \
                      if (Get-Process -Id $id -ErrorAction SilentlyContinue) { exit 0 }; & $env:CURSIO_REOPEN_OPEN";

/// The programs the helper needs, as places: a test names its own.
#[derive(Clone, Debug)]
pub struct Programs {
    /// Windows PowerShell, by its whole path: a name on the PATH is whatever is first there.
    pub powershell: PathBuf,
    /// What opens Cursio: the small program beside the builds (`Install::stub`), which starts the build that is current and ends.
    pub open: PathBuf,
}

impl Programs {
    /// The programs of this PC, for the install that this window runs from.
    pub fn of(install: &Install) -> Programs {
        Programs { powershell: windows_powershell(), open: install.stub() }
    }
}

/// The Windows PowerShell that every Windows has, by its whole path (`SystemRoot` names the system folder; a value that is no place from the root is not believed).
fn windows_powershell() -> PathBuf {
    let root = std::env::var_os("SystemRoot").map(PathBuf::from).filter(|root| root.is_absolute()).unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
    root.join("System32").join("WindowsPowerShell").join("v1.0").join("powershell.exe")
}

/// What starts the helper. The only place where a process is made, so that a test that wants to see what would start puts its own.
pub(super) type Start<'a> = &'a dyn Fn(&mut Command) -> io::Result<()>;

/// The helper, as a command that has not been started: PowerShell with no profile and nothing to ask, the text of `SCRIPT`, and in its environment the process to wait for, for how long, and what to run after it, started in
/// the folder of that program as the update starts it.
pub(super) fn helper(programs: &Programs, pid: u32, wait_seconds: u32) -> Command {
    let mut command = crate::os_exec::command(&programs.powershell);
    command.args(["-NoProfile", "-NonInteractive", "-Command", SCRIPT]).env(PID, pid.to_string()).env(OPEN, &programs.open).env(WAIT, wait_seconds.to_string());
    if let Some(folder) = programs.open.parent().filter(|folder| !folder.as_os_str().is_empty()) {
        command.current_dir(folder);
    }
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    command
}

/// Opens Cursio again once this window has ended, for the person who asked to end all panes and restart: the helper is started and waits for this process to end. Nothing is moved or kept: the build that runs is
/// the one that opens. Words where the helper could not be started, and then nothing was opened.
pub fn open_again(programs: &Programs) -> Result<(), String> {
    reopen(programs, std::process::id(), WAITS_SECONDS, &|command| command.spawn().map(drop))
}

/// `open_again` for another process than this one to wait for, another wait, and another way to start the helper. The program that opens Cursio is looked for first: it is the one file that an update from
/// a window never brings, and it is told in the words of the update when it is gone, before anything is started.
pub(super) fn reopen(programs: &Programs, pid: u32, wait_seconds: u32, start: Start) -> Result<(), String> {
    if !super::plain_file(&programs.open) {
        return Err(tr_f!("{stub} is not beside the builds, so run the setup again", stub = STUB));
    }
    // A restart of the session server must not select a cancelled update.
    if let Some(root) = programs.open.parent() {
        super::beside::recovery::before_open(&Install::at(root)).map_err(|error| io_words::why(&error))?;
    }
    start(&mut helper(programs, pid, wait_seconds)).map_err(|error| io_words::not_started("PowerShell", &error))
}
