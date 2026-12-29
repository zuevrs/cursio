//! The `cursio` command on the PATH of the person's own shell (build84, c1; the owner's form `tern_next` of 2026-10-27: Tern puts its
//! command where a shell finds it, so that `tern .` opens a folder, and Cursio had its command inside the app and nowhere a shell looks).
//!
//! The app is one program that is also its own command line (`cursio spawn`, `cursio git`, ...), but a terminal finds it only when it
//! stands in a folder of the PATH. This module links it there when the person says so: a symbolic link named `cursio`, in the first of
//! `~/.local/bin`, `~/bin`, `/usr/local/bin` and `/opt/homebrew/bin` that the person's shell searches and that Cursio can write to with no
//! one's password. What the shell searches is asked of the login shell once (`shell_path`), because an app that was opened from the Dock
//! has a bare PATH of its own and a terminal has the one that the startup files of the person made.
//!
//! The rules, each of them a test below: only the app's program is linked, and only from an `Applications` folder (a link to a copy on a
//! disk image, in a build folder or in a place that the system moves it from would break); a folder that does not exist is not made; a
//! folder that cannot be written is skipped, never asked for a password; a `cursio` that is not Cursio's own link (a file, a link to a
//! build, Homebrew's) is never replaced, moved or removed, and a removal takes only the links of this install (`owned`: another install's is left); a link of Cursio's that goes where this app is not (the app was moved) is
//! mended in one step, by a new link put over it whole, and not over a link that is not the one the person was shown (`install_shown`); and a shell that cannot be asked, or does not answer in time, means nothing is done.
//!
//! The pure parts take what they read as arguments, so that a test says what the Mac is like: the app's program, the folders of the PATH,
//! the home folder and the `Disk` (the real one, over a scratch folder, in the tests that touch it).

use std::ffi::OsStr;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

/// The name of the command.
pub const COMMAND: &str = "cursio";

/// The file that the link is: `cursio` where a shell finds a program by its name, and `cursio.exe` on Windows, where it is found only by the
/// extension that makes a file a program (`PATHEXT`).
pub const LINK_FILE: &str = if cfg!(windows) { "cursio.exe" } else { COMMAND };

/// How long the shell is given to say what its PATH is: a login shell reads every startup file of the person, and some are slow. A shell
/// that takes longer is asked once more with `ASK_AGAIN` (the system has its files by then), and one that is still not done is left alone and the answer is that it is not known.
const ASK_FOR: Duration = Duration::from_secs(5);
/// The time that a shell that was not done in `ASK_FOR` is given the second time.
const ASK_AGAIN: Duration = Duration::from_secs(30);
/// What the shell's answer begins with: a startup file may print anything, so only a line with this on it counts.
const MARK: &str = "cursio-path:";

// ---- where the link may go --------------------------------------------------------------------------------------------------------

/// The folders a link may go into, in the order they are tried: the ones that need no rights first. A Mac has four; Windows has the two of the
/// person's own (`~\.local\bin` is where the installers of the agents put `claude.exe`), the others are for a Unix and no place there.
pub fn places(home: &Path) -> Vec<PathBuf> {
    #[cfg(unix)]
    {
        vec![home.join(".local").join("bin"), home.join("bin"), PathBuf::from("/usr/local/bin"), PathBuf::from("/opt/homebrew/bin")]
    }
    #[cfg(windows)]
    {
        vec![home.join(".local").join("bin"), home.join("bin")]
    }
}

/// The folder that is named when none of `places` is searched by the shell: the one that a person of the system is most likely to have on the PATH.
pub fn usual_place(home: &Path) -> PathBuf {
    #[cfg(unix)]
    {
        let _ = home;
        PathBuf::from("/usr/local/bin")
    }
    #[cfg(windows)]
    {
        home.join(".local").join("bin")
    }
}

/// The folders of `places` in words, for a line that says why none of them could be used.
#[cfg(unix)]
pub const PLACES_WORDS: &str = "~/.local/bin, ~/bin, /usr/local/bin and /opt/homebrew/bin";
#[cfg(windows)]
pub const PLACES_WORDS: &str = r"~\.local\bin and ~\bin";

/// A path as a person reads it: the home folder is `~`.
pub fn shown(path: &Path, home: Option<&Path>) -> String {
    crate::projects::shown(path, home)
}

// ---- what is on the disk ----------------------------------------------------------------------------------------------------------

/// What stands where the command would, in one folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    /// Nothing is there (or the folder cannot be looked into).
    Nothing,
    /// A symbolic link: where it was made to point (as it was written), and whether what it points to is there.
    Link { to: PathBuf, works: bool },
    /// A file, a folder or anything else that is not a link.
    Other,
}

/// The disk, as far as this module looks at it and changes it: a trait so that the real one is only in the code that has to be real.
pub trait Disk {
    /// What stands at `dir/cursio`.
    fn entry(&self, dir: &Path) -> Entry;
    /// Whether `dir` is a folder, or a link to one, in which Cursio can make a file with no one's password.
    fn writable(&self, dir: &Path) -> bool;
    /// Puts a link at `at` that points to `to`, in place of a link that is there, whole: a second program that looks at `at` finds the name there,
    /// as the old link or the new one, never gone (on APFS a lookup that follows it in the hair of the move can fail once).
    fn link(&self, to: &Path, at: &Path) -> io::Result<()>;
    /// The private bin of a pane also accepts build names and the remote current link.
    fn pane_link(&self, to: &Path, at: &Path) -> io::Result<()> {
        self.link(to, at)
    }
    /// Takes the link at `at` away (only what is a link: the caller has looked).
    fn unlink(&self, at: &Path) -> io::Result<()>;
    /// Makes the folder `dir`, and the ones above it that are not there. Only Cursio's own folder for the panes is made (`panes`); the places of the
    /// person's PATH are never made.
    fn make_dir(&self, dir: &Path) -> io::Result<()>;
    /// Whether `dir`, or the nearest folder above it that is there, belongs to the user that runs this program.
    fn mine(&self, dir: &Path) -> bool;
}

/// How long a link that cannot be read is looked at again before it is taken for a link that goes nowhere (`entry_with`): the hair that the kernel keeps a link that is being
/// put over unreadable for is a microsecond, and this is the room that a Mac under a load of a hundred programs is given.
const HAIR: Duration = Duration::from_millis(250);

/// What stands at `at`, as `RealDisk::entry` says it, with `read` the way to read a link and `wait` how long a link that cannot be read is looked at again.
///
/// On APFS a link that another window is putting over answers `EINVAL` to a read for a hair, though `lstat` has just said that it is a link (`panes::tests` counts it: about one look
/// in a hundred of a reader that spins on the name). A target made empty from that answer is the target of a link that goes nowhere, which is not Cursio's own, and `make` never
/// touches what is not: a second window that looked in that hair was refused as if a stranger stood there (`Left::Stranger`, b1398). The look is taken again a thousandth of a second
/// later, until the link reads or `wait` is over; a link that is still unreadable then is what it looks like, a link with no target.
fn entry_with(at: &Path, read: &dyn Fn(&Path) -> io::Result<PathBuf>, wait: Duration) -> Entry {
    match std::fs::symlink_metadata(at) {
        Err(_) => Entry::Nothing,
        Ok(meta) if meta.file_type().is_symlink() => {
            let until = std::time::Instant::now() + wait;
            let to = loop {
                match read(at) {
                    Ok(to) => break to,
                    Err(_) if std::time::Instant::now() < until => std::thread::sleep(Duration::from_millis(1)),
                    Err(_) => break PathBuf::new(),
                }
            };
            // A missing app leaves a stale command we can remove. A loop or denied access
            // tells us nothing about the owner, just like a link that could not be read.
            match std::fs::metadata(at) {
                Ok(_) => Entry::Link { to, works: true },
                Err(error) if error.kind() == io::ErrorKind::NotFound => Entry::Link { to, works: false },
                Err(_) => Entry::Link { to: PathBuf::new(), works: false },
            }
        }
        Ok(_) => Entry::Other,
    }
}

/// The disk of this Mac.
pub struct RealDisk;

/// Reserve a sibling by creating the link itself. A previous run may have had
/// the same process id, and any occupied name belongs to someone else.
fn stage_link(to: &Path, at: &Path, serial: &std::sync::atomic::AtomicU64) -> io::Result<PathBuf> {
    for _ in 0..32 {
        let next = serial.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let beside = at.with_file_name(format!(".{COMMAND}-link-{}-{next}", std::process::id()));
        match crate::os_fs::symlink(to, &beside) {
            Ok(()) => return Ok(beside),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::ErrorKind::AlreadyExists.into())
}

impl RealDisk {
    fn put_link(&self, to: &Path, at: &Path, accepts: fn(&Path) -> bool) -> io::Result<()> {
        use std::sync::atomic::AtomicU64;
        static MADE: AtomicU64 = AtomicU64::new(0);
        match std::fs::symlink_metadata(at) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => match crate::os_fs::symlink(to, at) {
                // A second pane won the name. Check what it put there before replacing it.
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                result => return result,
            },
            Err(error) => return Err(error),
            Ok(_) => {}
        }
        let beside = stage_link(to, at, &MADE)?;
        // The command can change while the new link is being prepared.
        let replace = || {
            let dir = at.parent().unwrap_or(Path::new("/"));
            let Entry::Link { to, .. } = self.entry(dir) else {
                return Err(io::Error::from(io::ErrorKind::AlreadyExists));
            };
            if to.as_os_str().is_empty() || !accepts(&resolved(dir, &to)) {
                return Err(io::Error::from(io::ErrorKind::AlreadyExists));
            }
            crate::os_fs::rename_over(&beside, at)
        };
        replace().inspect_err(|_| {
            let _ = std::fs::remove_file(&beside);
        })
    }
}

impl Disk for RealDisk {
    fn entry(&self, dir: &Path) -> Entry {
        entry_with(&dir.join(LINK_FILE), &|at| std::fs::read_link(at), HAIR)
    }

    fn writable(&self, dir: &Path) -> bool {
        crate::os_fs::can_write_into(dir, true)
    }

    fn link(&self, to: &Path, at: &Path) -> io::Result<()> {
        self.put_link(to, at, is_cursio_binary)
    }

    fn pane_link(&self, to: &Path, at: &Path) -> io::Result<()> {
        self.put_link(to, at, panes::is_a_cursio_program)
    }

    fn unlink(&self, at: &Path) -> io::Result<()> {
        std::fs::remove_file(at)
    }

    fn make_dir(&self, dir: &Path) -> io::Result<()> {
        std::fs::create_dir_all(dir)
    }

    fn mine(&self, dir: &Path) -> bool {
        let Some(there) = dir.ancestors().find(|folder| folder.exists()) else {
            return false;
        };
        std::fs::metadata(there).is_ok_and(|meta| crate::os_fs::is_owned_by_me(&meta))
    }
}

/// Where a link was made to point, as a path that can be compared: a relative one is read from the folder the link is in.
fn resolved(dir: &Path, to: &Path) -> PathBuf {
    if to.is_absolute() { to.to_path_buf() } else { dir.join(to) }
}

/// The path with the links in it followed, when it is there; as it is when it is not.
fn real(path: &Path) -> PathBuf {
    crate::os_fs::canonical(path).unwrap_or_else(|_| path.to_path_buf())
}

/// Whether a path is the program of a Cursio app: `.../Cursio.app/Contents/MacOS/cursio`. A copy with more after the name
/// (`Cursio Beta.app`) is Cursio's too: it is what a link of Cursio's goes to when the app was renamed or moved.
pub fn is_cursio_binary(path: &Path) -> bool {
    let parts: Vec<&OsStr> = path.components().rev().take(4).map(Component::as_os_str).collect();
    matches!(parts.as_slice(), [program, macos, contents, app]
        if *program == COMMAND && *macos == "MacOS" && *contents == "Contents"
            && app.to_str().is_some_and(|app| app.starts_with("Cursio") && app.ends_with(".app")))
}

/// The program of this app, when it stands where a link to it can last: in `/Applications` or `~/Applications`. A copy in a build folder,
/// on a disk image or in the temporary place that the system runs a downloaded app from would leave a link that points at nothing, and a
/// trial build must never become the person's command. `exe` is the running program; the result is the path with its links followed.
pub fn linkable_binary(exe: &Path, home: Option<&Path>) -> Option<PathBuf> {
    let exe = real(exe);
    if !is_cursio_binary(&exe) {
        return None;
    }
    let folder = exe.ancestors().nth(4)?;
    let mine = home.map(|home| real(&home.join("Applications")));
    (folder == Path::new("/Applications") || mine.as_deref() == Some(folder)).then_some(exe)
}

// ---- what the shell searches ------------------------------------------------------------------------------------------------------

/// The line that a shell is given to print its PATH, by the shell's name; none for a shell whose words are not known (what cannot be
/// asked is left alone).
fn path_script(shell: &str) -> Option<&'static str> {
    match shell {
        "zsh" | "bash" | "sh" | "ksh" | "dash" => Some("printf 'cursio-path:%s\\n' \"$PATH\""),
        "fish" => Some("printf 'cursio-path:%s\\n' (string join : $PATH)"),
        _ => None,
    }
}

/// The folders in a shell's answer: those of the last line that carries the mark (a startup file may print before it). Only absolute
/// folders count, as a relative one is another place at each prompt. None when no line carries the mark or no folder is left.
fn path_from(text: &str) -> Option<Vec<PathBuf>> {
    let line = text.lines().rev().find_map(|line| line.find(MARK).map(|at| &line[at + MARK.len()..]))?;
    // Cut where the system cuts a PATH (`:` on a Unix, `;` on Windows, where `:` is also what follows a drive).
    let dirs: Vec<PathBuf> = crate::os_exec::split_search_path(std::ffi::OsStr::new(line.trim())).into_iter().filter(|dir| dir.is_absolute()).collect();
    (!dirs.is_empty()).then_some(dirs)
}

/// The folders that a terminal opened by this person would search, as their own login shell says (the one in `$SHELL`, as a terminal
/// starts it). Slow, as it starts a shell: it runs out of the way of the window. Only the PATH is asked for and kept; nothing else the
/// shell prints is read. None when the shell is not one whose words are known, does not answer in time, or says nothing usable.
pub fn shell_path() -> Option<Vec<PathBuf>> {
    let shell = crate::os_paths::login_shell_path()?;
    let script = path_script(shell.file_name()?.to_str()?)?;
    path_from(&crate::agents::login_shell_patiently(&shell, script, ASK_FOR, ASK_AGAIN))
}

// ---- where things stand -----------------------------------------------------------------------------------------------------------

/// How things stand with the command, as far as the person's shell is concerned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum State {
    /// This Cursio does not stand in an `Applications` folder (or is not an app at all): there is no program to link that would last.
    NotInApplications,
    /// What the shell searches could not be asked just now.
    Unknown,
    /// The shell finds `at`, a link of Cursio's, and it goes to this app.
    Linked { at: PathBuf },
    /// The shell would find `at`, a link of Cursio's, but it goes to `to`: an app that is gone, or another copy of Cursio. `another` is whether that app is there and is not this one: another install of Cursio keeps its
    /// command in the link, and a removal leaves it where it is (`owned`), so a Remove has nothing to do over it. A link to an app that is gone is nobody's: no command runs through it, and a removal takes it.
    Stale { at: PathBuf, to: PathBuf, another: bool },
    /// The shell finds a `cursio` at `at` that is not a link of Cursio's (a file, Homebrew's, a link to a build): it is left as it is.
    Elsewhere { at: PathBuf },
    /// The shell finds no `cursio`. `place` is the folder a link would go into, none when no folder of the four can have one.
    Missing { place: Option<PathBuf> },
}

/// What is known when the state is asked for: the program of this app (when it can be linked), the folders of the shell's PATH (when
/// they could be asked), and the home folder.
#[derive(Clone, Copy, Debug)]
pub struct Know<'a> {
    pub binary: Option<&'a Path>,
    pub path: Option<&'a [PathBuf]>,
    pub home: &'a Path,
}

/// The first of the four places that the shell searches, that is a folder Cursio can write to, and that has no `cursio` in it. A folder
/// that does not exist is not one: it is not made.
fn first_place(know: &Know, disk: &dyn Disk) -> Option<PathBuf> {
    let path = know.path?;
    places(know.home)
        .into_iter()
        .find(|place| path.iter().any(|dir| dir == place) && disk.writable(place) && disk.entry(place) == Entry::Nothing)
}

/// How things stand: what the shell finds under the name, first in its PATH, and what to do about it.
pub fn state(know: &Know, disk: &dyn Disk) -> State {
    let Some(binary) = know.binary else {
        return State::NotInApplications;
    };
    let Some(path) = know.path else {
        return State::Unknown;
    };
    for dir in path {
        let at = dir.join(LINK_FILE);
        match disk.entry(dir) {
            Entry::Nothing => {}
            Entry::Link { to, works } => {
                let to = resolved(dir, &to);
                if works && real(&to) == real(binary) {
                    return State::Linked { at };
                }
                // A link to an app of Cursio's that is there and is not this one is another install's (`owned::owner_of` says the same of it); one to an app that is gone is nobody's.
                if is_cursio_binary(&to) {
                    return State::Stale { at, to, another: works };
                }
                // Someone else's link that goes somewhere: it is what the shell runs. One that goes nowhere is skipped by the shell, and so
                // it is here.
                if works {
                    return State::Elsewhere { at };
                }
            }
            Entry::Other => return State::Elsewhere { at },
        }
    }
    State::Missing { place: first_place(know, disk) }
}

// ---- doing it ---------------------------------------------------------------------------------------------------------------------

/// What `install` did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Done {
    /// A new link was made at this path.
    Linked(PathBuf),
    /// A link of Cursio's that went elsewhere now goes to this app.
    Repaired(PathBuf),
    /// The link was there and right: nothing was changed.
    Already(PathBuf),
}

impl Done {
    /// What is said of it, in one line.
    pub fn says(&self, home: Option<&Path>) -> String {
        match self {
            Done::Linked(at) => format!("Linked cursio at {}: type cursio in a terminal.", shown(at, home)),
            Done::Repaired(at) => format!("Mended the link at {}: it goes to this Cursio again.", shown(at, home)),
            Done::Already(at) => format!("cursio is already linked at {}.", shown(at, home)),
        }
    }
}

/// The command a person can run for the link themselves. A Unix has `ln -sf`, quoted for the shell, with `sudo` where the folder cannot be written
/// without a password. Windows has no such program: PowerShell, which is the shell that a pane there starts with, makes a link with `New-Item`, whose
/// single quotes read every letter as it stands (a quote inside a name is written twice, as `os_shell` has it). There is no `sudo` to put in front
/// of it: what a link asks of the person on Windows (Developer Mode, or a terminal run as an administrator) is said where a link was refused (`install`).
pub fn by_hand(binary: &Path, dir: &Path, password: bool) -> String {
    #[cfg(unix)]
    {
        let quote = |text: &str| format!("'{}'", text.replace('\'', "'\\''"));
        format!(
            "{}ln -sf {} {}",
            if password { "sudo " } else { "" },
            quote(&binary.display().to_string()),
            quote(&dir.join(LINK_FILE).display().to_string())
        )
    }
    #[cfg(windows)]
    {
        let _ = password;
        let quote = |text: &str| crate::os_shell::PowerShell::single_quoted(text).unwrap_or_else(|| format!("'{text}'"));
        format!(
            "New-Item -ItemType SymbolicLink -Force -Path {} -Target {}",
            quote(&dir.join(LINK_FILE).display().to_string()),
            quote(&binary.display().to_string())
        )
    }
}

/// The folder to name when Cursio can put the link nowhere: the first of the places that the shell searches, else the usual one.
fn by_hand_dir(know: &Know) -> PathBuf {
    let path = know.path.unwrap_or_default();
    places(know.home).into_iter().find(|place| path.iter().any(|dir| dir == place)).unwrap_or_else(|| usual_place(know.home))
}

/// The command for the person to run for the link, where this app has a program to link: into the folder `by_hand_dir` names, with `sudo`
/// when Cursio could not write there.
pub fn by_hand_for(know: &Know, disk: &dyn Disk) -> Option<String> {
    let dir = by_hand_dir(know);
    know.binary.map(|binary| by_hand(binary, &dir, !disk.writable(&dir)))
}

/// Where a copy of Cursio stands that Cursio will not link, as far as the words of the row and the doctor need to tell them apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outside {
    /// On a disk image (`/Volumes/...`): a link to it would point at nothing once the image is ejected, so no line is offered for it.
    Image,
    /// Run by macOS from the temporary place that it copies a downloaded app to until it is moved (`AppTranslocation`): the link would break at the
    /// next start, so no line is offered for it.
    Moved,
    /// A copy in any other folder (Downloads, the Desktop, a build folder): it is left alone, and the line for a person to link it by hand is offered.
    Elsewhere,
}

/// How a Windows stands towards the command. Cursio makes no link there (`cursio doctor` says so in `doctor::windows`), so what a person can be told is where this program is and which
/// `cursio`, if any, the PATH finds: the same two facts that `doctor::windows::Facts` has under the same names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OnWindows {
    /// This program, written as a person reads a place (`%LOCALAPPDATA%\Programs\Cursio\cursio.exe`).
    pub exe: String,
    /// Where a `cursio` is on the PATH, if one is.
    pub on_path: Option<String>,
}

impl OnWindows {
    /// This computer, where it is a Windows: the two facts that `cursio doctor` tells, gathered the way it gathers them. Nothing on a Mac or a Linux.
    pub fn here() -> Option<OnWindows> {
        #[cfg(windows)]
        {
            let (exe, on_path) = crate::doctor::windows::command_facts();
            Some(OnWindows { exe, on_path })
        }
        #[cfg(not(windows))]
        {
            None
        }
    }
}

/// Which of the three a running program is.
pub fn outside_of(running: &Path) -> Outside {
    let parts: Vec<&OsStr> = running.components().map(Component::as_os_str).collect();
    if parts.iter().any(|part| *part == "AppTranslocation") {
        Outside::Moved
    } else if parts.get(1).is_some_and(|part| *part == "Volumes") && parts.len() > 2 {
        Outside::Image
    } else {
        Outside::Elsewhere
    }
}

/// The command for a person to run to link a copy that stands outside Applications, where they choose to: into the folder `by_hand_dir` names,
/// with `sudo` when Cursio could not write there.
pub fn by_hand_outside(running: &Path, know: &Know, disk: &dyn Disk) -> String {
    let dir = by_hand_dir(know);
    by_hand(running, &dir, !disk.writable(&dir))
}

/// The one line that says why a copy outside Applications is left alone, and what to do: with the line to run where there is one (`Elsewhere`).
pub fn outside_words(kind: Outside, by_hand: Option<&str>) -> String {
    match (kind, by_hand) {
        (Outside::Image, _) => "Cursio is running from a disk image, so it left the command alone: drag it to Applications and it is linked when it starts there".to_string(),
        (Outside::Moved, _) => "macOS is running this Cursio from a temporary place, so it left the command alone: move it to Applications and it is linked when it starts there".to_string(),
        (Outside::Elsewhere, Some(command)) => format!("This copy is not in Applications, so Cursio left the command alone: a link to it would break when it moves. To link it yourself, run: {command}"),
        (Outside::Elsewhere, None) => "This copy is not in Applications, so Cursio left the command alone: a link to it would break when it moves".to_string(),
    }
}

/// What the row says on a Windows: where the `cursio` of the PATH is, or that the PATH finds none and where this program is, as `cursio doctor` says of the same two facts (`doctor::windows`).
/// Cursio makes no link there, so no line to run and nothing to press is offered.
pub fn windows_words(on: &OnWindows) -> String {
    match &on.on_path {
        Some(at) => tr_f!("{at} is on your PATH: type cursio in any terminal", at = at),
        None => tr_f!(
            "No cursio is on your PATH, so a terminal outside Cursio finds nothing to type (a pane of Cursio has its folder first on its PATH, and finds it). Cursio makes no link on Windows yet: run {exe}, or add its folder to your PATH",
            exe = on.exe
        ),
    }
}

/// What a person is told when Cursio cannot do it: the whole line. Where no folder will do, it ends with the command for the person to run.
fn refusal_words(state: &State, know: &Know, disk: &dyn Disk) -> String {
    match state {
        State::NotInApplications => "Cursio can put the command on your PATH once it is in Applications: move it there first.".to_string(),
        State::Unknown => "Cursio could not ask your shell where it looks for commands just now: try again in a moment.".to_string(),
        State::Elsewhere { at } => format!("There is a cursio at {} already, and Cursio leaves it as it is.", shown(at, Some(know.home))),
        _ => {
            let none = format!("None of {PLACES_WORDS} is searched by your shell and open to Cursio without a password.");
            match by_hand_for(know, disk) {
                Some(command) => format!("{none} To link it yourself, run: {command}"),
                None => none,
            }
        }
    }
}

/// Links the command, or mends the link that is there, as the state says. Never replaces what is not Cursio's own link. The error is
/// the line to tell the person.
pub fn install(know: &Know, disk: &dyn Disk) -> Result<Done, String> {
    let current = state(know, disk);
    let Some(binary) = know.binary else {
        return Err(refusal_words(&current, know, disk));
    };
    let wrote = |at: &Path, done: fn(PathBuf) -> Done| match disk.link(binary, at) {
        Ok(()) => Ok(done(at.to_path_buf())),
        Err(error) => Err(format!(
            "Cursio could not link cursio at {}: {}. To link it yourself, run: {}",
            shown(at, Some(know.home)),
            crate::io_words::why(&error),
            by_hand(binary, at.parent().unwrap_or(Path::new("/")), true)
        )),
    };
    match current {
        State::Linked { at } => Ok(Done::Already(at)),
        State::Stale { at, .. } => wrote(&at, Done::Repaired),
        State::Missing { place: Some(dir) } => wrote(&dir.join(LINK_FILE), Done::Linked),
        other => Err(refusal_words(&other, know, disk)),
    }
}

/// `install` for an Install or a Repair that a row asks for over what it showed (`seen`): a link of Cursio's that stands there now and is not the one that was shown is left as it is, and the words say where it goes now.
/// A row is read once and pressed later, and in between another install may have made its own link over the name (`owned`): an Install or a Repair would put this app over a link that the person was not shown. The
/// row reads the disk again after the press, so the next press is made over what it shows then.
pub fn install_shown(know: &Know, disk: &dyn Disk, seen: &State) -> Result<Done, String> {
    let now = state(know, disk);
    if let State::Stale { at, to, .. } = &now
        && now != *seen
    {
        let app = to.as_path().ancestors().nth(3).unwrap_or(to.as_path());
        return Err(format!(
            "The link at {} changed since the row showed it: it goes to {} now, so it was left as it is.",
            shown(at, Some(know.home)),
            shown(app, Some(know.home))
        ));
    }
    install(know, disk)
}

/// Takes away the links of Cursio's: the one the shell finds, and any other in the four places. Only a symbolic link that goes to a Cursio
/// app is taken; what else stands under the name is left. Returns what was removed. A link that cannot be taken (a folder that is not the person's to write in) does not keep the ones
/// behind it from being taken: the answer is then the words of each that was refused, and of the ones that were taken.
#[cfg(any(test, test_support))]
pub fn remove(know: &Know, disk: &dyn Disk) -> Result<Vec<PathBuf>, String> {
    remove_some(know, disk).map_err(|refused| refused.words)
}

/// A removal that was refused, whole or in part: what it says, and how many links it took away all the same. A removal that took one is a removal that was asked for, and a place that keeps
/// the person's word (the mark of `first_run`) keeps it for that, and not only for a removal that went whole.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refused {
    pub words: String,
    pub taken: usize,
}

/// `remove`, with the number of links that were taken away kept next to the words that refuse the rest.
pub fn remove_some(know: &Know, disk: &dyn Disk) -> Result<Vec<PathBuf>, Refused> {
    let mut dirs: Vec<PathBuf> = know.path.unwrap_or_default().to_vec();
    dirs.extend(places(know.home));
    let mut seen = Vec::new();
    let mut gone = Vec::new();
    let mut refused = Vec::new();
    for dir in dirs {
        if seen.contains(&dir) {
            continue;
        }
        seen.push(dir.clone());
        let Entry::Link { to, .. } = disk.entry(&dir) else {
            continue;
        };
        if !is_cursio_binary(&resolved(&dir, &to)) {
            continue;
        }
        let at = dir.join(LINK_FILE);
        match disk.unlink(&at) {
            Ok(()) => gone.push(at),
            Err(error) => refused.push(tr_f!("Cursio could not remove the link at {at}: {why}.", at = shown(&at, Some(know.home)), why = crate::io_words::why(&error))),
        }
    }
    if refused.is_empty() {
        return Ok(gone);
    }
    let taken: Vec<String> = gone.iter().map(|at| shown(at, Some(know.home))).collect();
    let refused = refused.join(" ");
    let words = match taken.as_slice() {
        [] => refused,
        [one] => tr_f!("{refused} The link at {one} was taken away.", refused = refused, one = one),
        many => tr_f!("{refused} The links at {many} were taken away.", refused = refused, many = many.join(", ")),
    };
    Err(Refused { words, taken: taken.len() })
}

// ---- what this process knows ------------------------------------------------------------------------------------------------------

/// What this process knows of its own part, owned: the program of this app (when a link to it can last), the folders the shell searches
/// (when they were asked), and the home folder. `know` lends it to the functions above.
pub struct Gathered {
    pub binary: Option<PathBuf>,
    pub path: Option<Vec<PathBuf>>,
    pub home: PathBuf,
}

impl Gathered {
    /// The program of this app and the home folder: quick, nothing is started. The folders of the PATH are not asked.
    pub fn of_this_app() -> Gathered {
        Gathered::from_process(crate::procinfo::home(), std::env::current_exe().ok())
    }

    /// `of_this_app` with what the process says given. A home that is not known is the folder of the account (`os_paths::home_dir`) and never an empty one:
    /// the places of `places` are written under it, and under an empty home they are `.local/bin` and `bin`, which are the folders of wherever the program
    /// happens to be running.
    pub fn from_process(home: Option<PathBuf>, exe: Option<PathBuf>) -> Gathered {
        let home = home.unwrap_or_else(crate::os_paths::home_dir);
        let binary = exe.and_then(|exe| linkable_binary(&exe, Some(&home)));
        Gathered { binary, path: None, home }
    }

    /// The same, with the folders that the person's shell searches, asked of it (slow: a login shell is started).
    pub fn with_shell_path(mut self) -> Gathered {
        self.path = shell_path();
        self
    }

    /// The same, with the PATH of this process: what `cursio doctor` uses, as it runs in the person's shell and so has the PATH that
    /// shell has (no second shell is started to ask).
    pub fn with_own_path(mut self) -> Gathered {
        self.path = std::env::var_os("PATH").map(|path| crate::agents::path_dirs(&path));
        self
    }

    pub fn know(&self) -> Know<'_> {
        Know { binary: self.binary.as_deref(), path: self.path.as_deref(), home: &self.home }
    }
}

pub mod owned;
pub mod world;

#[cfg(test)]
mod tests;

pub mod panes;
pub mod first_run;
#[cfg(test)]
mod pane_tests;
#[cfg(test)]
mod first_run_tests;
#[cfg(test)]
mod windows_words_tests;
#[cfg(test)]
mod home_tests;
#[cfg(test)]
mod owned_tests;
