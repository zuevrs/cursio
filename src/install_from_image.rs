//! The start from a disk image: the app that was opened from the window of its disk image puts itself into Applications, opens the copy and lets the image go.
//!
//! A person who has opened the image double-clicks the one icon in it. That starts THIS program, from the image, and the first lines of `main` ask `start`
//! whether it runs there. If it does, nothing of the window, the session server or the config is touched: a small window of its own (`install_from_image_ui`)
//! shows a bar while the app is copied (`ditto --noqtn`: it keeps the signature, the executable bits, the links and the extended attributes of the app, and leaves the
//! quarantine mark off the copy, because the person has just allowed these very bytes to run), the copy is opened as an app of its own, and this program ends. The
//! copy is told which volume to let go (`--eject-image VOLUME`) and does it as soon as this program has ended, because a volume that a running program lives on cannot
//! be ejected. A program that runs from any other place (a folder, Applications, a stick) is never asked to move: `find_image` says no, and the start goes on as it always did.
//!
//! The decisions are in `plan` and `drive` and have no system call in them (`System` is the seam a test fills with a stand-in); what touches the machine is `Real`,
//! the facts it collects are `Place` and `App`, and the three variables `CURSIO_INSTALL_TO`, `CURSIO_INSTALL_FROM` and `CURSIO_INSTALL_NO_OPEN` are the way a test puts the installer in a folder
//! of its own without a real image.
//!
//! Three things are never done, whatever the state: a copy of Cursio that runs (its window or its session server, which holds the person's panes) is not quit, replaced or
//! killed; a volume is let go only after `hdiutil detach` asked for it with no `-force`; and nothing here asks the network or reads a login of any agent.

use std::ffi::{CStr, CString, OsString};
use std::io::{self, Read};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Receiver;
use std::time::Duration;

/// The first word the copy is started with, and the volume after it: the one to let go.
pub const EJECT_FLAG: &str = "--eject-image";
/// The flag of `statfs` that says a volume cannot be written.
const MNT_RDONLY: u32 = 0x0000_0001;
/// The room that a copy needs beyond the bytes of the app: the folder entries, the signature's seals and a little air.
const SLACK: u64 = 8 * 1024 * 1024;
/// How many times the copy asks for the volume to be let go, a second apart, before it leaves the volume as it is.
const LET_GO_TRIES: u32 = 20;

/// Where this program stands on the disk image: its bundle (`/Volumes/Cursio/Cursio.app`) and the volume to let go (`/Volumes/Cursio`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Image {
    pub bundle: PathBuf,
    pub volume: PathBuf,
}

/// What `main` is told first: an ordinary start, or an installer for the image this program stands on.
#[derive(Debug, PartialEq, Eq)]
pub enum Start {
    Normal,
    Installer(Image),
}

/// What the system says of the place a bundle stands on (`statfs`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mount {
    /// Where the volume is mounted.
    pub on: PathBuf,
    /// What it is mounted from: a device (`/dev/disk4s1`), and for the app that macOS has moved to a place of its own (App Translocation) the folder the app came from.
    pub from: String,
    pub read_only: bool,
    /// The name of its kind of file system (`hfs`, `apfs`, `nullfs`).
    pub fs: String,
}

/// The app that is on the image: its folder's name (`Cursio.app`, which it keeps), the program inside, its version and its size in bytes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct App {
    pub name: String,
    pub exe: String,
    pub version: String,
    pub bytes: u64,
}

/// What stands at one of the places Cursio can be put: the folder, whether the person may write in it, how many bytes are free there, and the copy of Cursio that is there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    pub folder: PathBuf,
    pub writable: bool,
    pub free: u64,
    pub installed: Option<Installed>,
}

/// A copy of Cursio that is in a place already.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Installed {
    /// Its version, empty when its list of properties cannot be read.
    pub version: String,
    /// Its program and its properties are the very bytes of the app on the image.
    pub same_build: bool,
    /// Its window or its session server is running: a program that was started from inside it and has no other job.
    pub running: bool,
}

/// Why nothing is copied when a copy is already there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Already {
    /// The very build of the image.
    Same,
    /// A newer version than the image has: the person is not taken back.
    Newer(String),
}

/// What to do about the image's app, once the places are known.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    /// Copy the app to `target`, beside the copy that is there when one is, and exchange them at the end.
    Copy { target: PathBuf, in_home: bool },
    /// Nothing to copy: open the one that is at `target` (`running`: it is open already, so it is brought forward and not started again).
    Open { target: PathBuf, already: Already, running: bool, in_home: bool },
    /// A different copy is open: nothing is touched.
    Running { version: String },
    /// The place has too few free bytes for the copy.
    NoRoom { needed: u64, free: u64, in_home: bool },
    /// No place can be written.
    NoPlace,
}

/// What the person is asked about when the install cannot go on by itself. Every one is answered with `Answer`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stuck {
    Running { version: String },
    NoRoom { needed: u64, free: u64, in_home: bool },
    NoPlace,
    /// The app on the image cannot be read, or the copy failed: `why` is the system's cause in the window's words (`io_words::why`).
    Failed { why: String },
    /// The copy is in place and the system would not open it.
    OpenFailed { why: String },
}

/// What the installer tells its window, in the order things happen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    /// The copy begins (`in_home`: in the person's own Applications folder, not the computer's) and `done` of `total` bytes are in place.
    Copying { done: u64, total: u64, in_home: bool },
    /// The copy is in place and is being opened (`already`: nothing was copied, the one that stood there is opened; `in_home`: it is in the person's own Applications folder).
    Opening { already: Option<Already>, in_home: bool },
    /// The person has a choice to make.
    Stuck(Stuck),
}

/// What the person answers to a `Stuck`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    TryAgain,
    /// Run the app from the image as it is (never installed, no session server of its own).
    OpenFromImage,
    /// The window was closed.
    Close,
}

/// How `drive` ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The copy is opened (or brought forward) and the volume will be let go by it.
    Opened,
    OpenFromImage,
    Closed,
}

/// How a copy ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Copied {
    Whole,
    Stopped,
}

// ---------------------------------------------------------------------------------------------------------------------------------------------------------------
// What the first lines of `main` ask
// ---------------------------------------------------------------------------------------------------------------------------------------------------------------

/// The question that `main` asks before anything else is started. A start that is given any word (a verb, a path, a link) is never an install, and neither is one of a program that is
/// not at the root of a read-only disk image, so an ordinary start costs a `statfs` and nothing else. The start that the copy gets from the installer
/// (`--eject-image VOLUME`) makes a thread that lets the volume go, and goes on as an ordinary start.
pub fn start() -> Start {
    let words: Vec<String> = std::env::args_os().skip(1).map(|word| word.to_string_lossy().into_owned()).collect();
    if let Some(volume) = eject_request(&words) {
        let_the_image_go_in_the_background(volume);
        return Start::Normal;
    }
    // `CURSIO_RUN_FROM_IMAGE` is what `from_image_command` sets for the start that the person asked for from the image itself: an ordinary start, and not one that passes on.
    let on_purpose = var("CURSIO_RUN_FROM_IMAGE").is_some();
    if on_purpose {
        // SAFETY: this runs in the first lines of `main`, before the program has made a thread of its own.
        unsafe { remove("CURSIO_RUN_FROM_IMAGE") };
    }
    start_of(&words, on_purpose, find_image)
}

/// A variable of the environment as this program reads it: what it is set to, or nothing.
pub(crate) fn var(name: &str) -> Option<OsString> {
    std::env::var_os(name)
}

/// Takes a variable out of the environment of this program.
///
/// # Safety
/// No other thread of the program may be reading or changing the environment: call it only in the first lines of `main`.
unsafe fn remove(name: &str) {
    // SAFETY: the caller says that nothing else touches the environment.
    unsafe { std::env::remove_var(name) }
}

/// What `start` decides once the system has been asked what it asks: `find` is called only for a start with no word (and none that the program of a Finder adds), and never when the app was
/// started from the image on purpose.
pub fn start_of(words: &[String], from_image_on_purpose: bool, find: impl FnOnce() -> Option<Image>) -> Start {
    // An old Finder adds `-psn_0_12345` to the words of an app that it starts: it is no verb.
    if from_image_on_purpose || !words.iter().all(|word| word.starts_with("-psn_")) {
        return Start::Normal;
    }
    find().map_or(Start::Normal, Start::Installer)
}

/// The volume that the copy is asked to let go: `--eject-image VOLUME` as the first two words of the start.
pub fn eject_request(words: &[String]) -> Option<PathBuf> {
    match words {
        [flag, volume, ..] if flag == EJECT_FLAG && !volume.is_empty() => Some(PathBuf::from(volume)),
        _ => None,
    }
}

/// The words of the start without the request to let a volume go, which is no verb of the command line.
pub fn without_eject_request(words: Vec<String>) -> Vec<String> {
    if eject_request(&words).is_some() { words.into_iter().skip(2).collect() } else { words }
}

/// The words that start the copy so that it lets `volume` go.
pub fn open_args(target: &Path, volume: &Path, running: bool) -> Vec<OsString> {
    if running {
        // A copy that is open is brought forward, and a second one of it is not made: `open` hands no words to a program that is running already.
        return vec![target.as_os_str().to_owned()];
    }
    vec!["-n".into(), target.as_os_str().to_owned(), "--args".into(), EJECT_FLAG.into(), volume.as_os_str().to_owned()]
}

/// The start of `exe` that the person asks for from the image itself (`Open from the disk image`): an ordinary start (it does not ask again to be installed), whose session lives in
/// the window and not in a standalone server, because a server started from a volume that is to be ejected would hold it. A person who has said where the session lives
/// (`persist_is_set`: `CURSIO_PERSIST` is in the environment) is not overruled.
pub fn from_image_command(exe: PathBuf, persist_is_set: bool) -> Command {
    let mut command = Command::new(exe);
    command.env("CURSIO_RUN_FROM_IMAGE", "1");
    if !persist_is_set {
        command.env("CURSIO_PERSIST", "0");
    }
    command.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).process_group(0);
    command
}

/// Whether the test variable `CURSIO_INSTALL_NO_OPEN` says that nothing is opened or let go: set to anything but empty or `0`, the app is copied and the line of what would have
/// been done is written to the error output instead.
fn no_open() -> bool {
    var("CURSIO_INSTALL_NO_OPEN").is_some_and(|value| !value.is_empty() && value != "0")
}

/// The folder that a test puts the app in, in the place of Applications (`CURSIO_INSTALL_TO`): the app is then `FOLDER/Cursio.app`, and no other place is tried.
fn folder_for_a_test() -> Option<OsString> {
    var("CURSIO_INSTALL_TO").filter(|value| !value.is_empty())
}

/// An app folder that a test says is the disk image (`CURSIO_INSTALL_FROM`; its parent is taken for the volume), so that the installer runs on a folder and needs no real image.
fn image_for_a_test() -> Option<OsString> {
    var("CURSIO_INSTALL_FROM").filter(|value| !value.is_empty())
}

// ---------------------------------------------------------------------------------------------------------------------------------------------------------------
// Whether this program stands on a disk image
// ---------------------------------------------------------------------------------------------------------------------------------------------------------------

/// The app folder that a program is inside (`/Volumes/Cursio/Cursio.app` for `/Volumes/Cursio/Cursio.app/Contents/MacOS/cursio`).
pub fn bundle_of(exe: &Path) -> Option<PathBuf> {
    exe.ancestors().skip(1).find(|folder| folder.extension().is_some_and(|extension| extension == "app")).map(Path::to_path_buf)
}

/// The place an app was moved from when macOS runs it from a folder of its own (App Translocation: a `nullfs` volume whose source is the app's own folder). An app on a disk image that
/// has been downloaded is started so, and it is the image's volume that is to be let go and the image's folder that is copied.
pub fn original_of(bundle: &Path, mount: &Mount) -> Option<PathBuf> {
    (mount.fs == "nullfs" && bundle.to_string_lossy().contains("/AppTranslocation/") && mount.from.starts_with('/')).then(|| PathBuf::from(&mount.from))
}

/// Whether a bundle may be on a disk image, from what the system says of its volume: it stands at the root of a volume that cannot be written. Only then is the system asked
/// whether the volume is an image (`is_disk_image`), because a volume that cannot be written is also a stick with its switch moved, and a folder of Applications is neither.
pub fn at_the_root_of_a_read_only_volume(bundle: &Path, mount: &Mount) -> bool {
    mount.read_only && bundle.parent() == Some(mount.on.as_path())
}

/// The image this program stands on, or none: the ordinary answer.
pub fn find_image() -> Option<Image> {
    if let Some(pretend) = image_for_a_test() {
        let bundle = PathBuf::from(pretend);
        let volume = bundle.parent()?.to_path_buf();
        return Some(Image { bundle, volume });
    }
    let exe = std::env::current_exe().ok()?;
    let bundle = std::fs::canonicalize(bundle_of(&exe)?).ok()?;
    let mut mount = mount_of(&bundle).ok()?;
    let mut bundle = bundle;
    if let Some(original) = original_of(&bundle, &mount) {
        bundle = std::fs::canonicalize(original).ok()?;
        mount = mount_of(&bundle).ok()?;
    }
    if !at_the_root_of_a_read_only_volume(&bundle, &mount) || !is_disk_image(&mount.on) {
        return None;
    }
    Some(Image { bundle, volume: mount.on })
}

fn c_string(path: &Path) -> io::Result<CString> {
    CString::new(path.as_os_str().as_bytes()).map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, tr!("the path has a zero in it")))
}

/// What `statfs` says of the volume `path` is on.
pub fn mount_of(path: &Path) -> io::Result<Mount> {
    let path = c_string(path)?;
    // SAFETY: `statfs` is plain data that the call fills in whole, and the path is a string with its end.
    let found = unsafe {
        let mut found: libc::statfs = std::mem::zeroed();
        if libc::statfs(path.as_ptr(), &mut found) != 0 {
            return Err(io::Error::last_os_error());
        }
        found
    };
    // SAFETY: the three names are strings with their end, which the call has written.
    let (on, from, fs) = unsafe {
        (
            CStr::from_ptr(found.f_mntonname.as_ptr()).to_string_lossy().into_owned(),
            CStr::from_ptr(found.f_mntfromname.as_ptr()).to_string_lossy().into_owned(),
            CStr::from_ptr(found.f_fstypename.as_ptr()).to_string_lossy().into_owned(),
        )
    };
    Ok(Mount { on: PathBuf::from(on), from, read_only: found.f_flags & MNT_RDONLY != 0, fs })
}

/// The text of a property list, which `get` reads for a `<key>NAME</key>` followed by `<string>VALUE</string>`: both lists that are read here (an app's and the disk utility's) are written so.
pub struct Plist<'a>(pub &'a str);

impl Plist<'_> {
    /// The string that is the value of `key`, or none when the key is not there or its value is no string.
    pub fn get(&self, key: &str) -> Option<String> {
        let text = self.0;
        let after = &text[text.find(&format!("<key>{key}</key>"))? + key.len() + 11..];
        let start = after.find("<string>")? + 8;
        // The value must be the next thing after the key: a key that has a number or a list for its value is not a string.
        if !after[..start - 8].trim().is_empty() {
            return None;
        }
        let end = after[start..].find("</string>")?;
        Some(after[start..start + end].to_string())
    }
}

/// Whether the volume is a disk image, as the system's own disk utility says (its `BusProtocol` is `Disk Image`). Nothing else is believed: a start that cannot be told is an ordinary one.
pub fn is_disk_image(volume: &Path) -> bool {
    let Ok(output) = Command::new("/usr/sbin/diskutil").args(["info", "-plist"]).arg(volume).stdin(Stdio::null()).stderr(Stdio::null()).output() else {
        return false;
    };
    output.status.success() && Plist(&String::from_utf8_lossy(&output.stdout)).get("BusProtocol").is_some_and(|bus| bus.eq_ignore_ascii_case("Disk Image"))
}

// ---------------------------------------------------------------------------------------------------------------------------------------------------------------
// The decision
// ---------------------------------------------------------------------------------------------------------------------------------------------------------------

/// How many bytes a copy of the app needs free.
pub fn needed_for(app: &App) -> u64 {
    app.bytes + app.bytes / 50 + SLACK
}

/// What to do, from the app and the places in the order they are tried (the computer's Applications, then the person's own). The copy goes where a copy of Cursio is already
/// and may be written to; else to the first place that may be written to.
pub fn plan(app: &App, places: &[Place]) -> Plan {
    let chosen = places.iter().find(|place| place.writable && place.installed.is_some()).or_else(|| places.iter().find(|place| place.writable));
    let Some(place) = chosen else {
        return Plan::NoPlace;
    };
    let target = place.folder.join(&app.name);
    let in_home = places.first().is_some_and(|first| first.folder != place.folder);
    if let Some(installed) = &place.installed {
        if installed.same_build {
            return Plan::Open { target, already: Already::Same, running: installed.running, in_home };
        }
        if !installed.version.is_empty() && crate::update_version::is_newer(&app.version, &installed.version) {
            return Plan::Open { target, already: Already::Newer(installed.version.clone()), running: installed.running, in_home };
        }
        if installed.running {
            return Plan::Running { version: installed.version.clone() };
        }
    }
    let needed = needed_for(app);
    if place.free < needed {
        return Plan::NoRoom { needed, free: place.free, in_home };
    }
    Plan::Copy { target, in_home }
}

/// The share of the bytes that are in place, in whole per cent and never past 100.
pub fn percent(done: u64, total: u64) -> u32 {
    if total == 0 { 0 } else { (u128::from(done.min(total)) * 100 / u128::from(total)) as u32 }
}

/// The name that a copy has while it is being made: a hidden folder beside its place, which no list of apps shows and no program starts, and which is exchanged for the real one at the end.
pub fn made_name(app: &App, pid: u32) -> String {
    format!(".{}.installing-{pid}", app.name)
}

/// What the person can do with the machine around it, as the installer needs it. A test fills it with a stand-in.
pub trait System {
    fn app_on_image(&self, image: &Image) -> io::Result<App>;
    /// The places, in the order they are tried.
    fn places(&self, image: &Image, app: &App) -> Vec<Place>;
    /// Copy `from` to `to` (which does not exist), telling how many bytes are in place so far; stop when `stop` is set, leaving no promise about `to`.
    fn copy(&self, from: &Path, to: &Path, stop: &AtomicBool, progress: &mut dyn FnMut(u64)) -> io::Result<Copied>;
    /// Make sure that the copy carries no quarantine mark, on the app or on any file in it.
    fn clean(&self, made: &Path);
    /// Whether a window or a session server of the copy at `target` is running now.
    fn is_running(&self, target: &Path) -> bool;
    /// Put the finished copy where `target` is; a copy that is there leaves with it.
    fn put_in_place(&self, made: &Path, target: &Path) -> io::Result<()>;
    /// Remove what is left of a copy that was not finished.
    fn discard(&self, made: &Path);
    /// Open the app at `target`; `running` is true when it is open already.
    fn open(&self, target: &Path, image: &Image, running: bool) -> io::Result<()>;
}

/// Waits for what the person says to a `Stuck`: a window that is gone is a `Close`.
fn ask(emit: &mut dyn FnMut(Event), answers: &Receiver<Answer>, stuck: Stuck) -> Answer {
    emit(Event::Stuck(stuck));
    answers.recv().unwrap_or(Answer::Close)
}

/// Does the install from start to end, and tells the window what happens. It ends when the copy is opened, when the person asks for the app to run from the image or when the window is closed.
///
/// A failed step leaves the machine as it was found: the half copy is removed, a copy that was in place stays whole (the new one is put beside it and exchanged in one step), and nothing is
/// quit, killed or replaced that runs.
pub fn drive(system: &dyn System, image: &Image, answers: &Receiver<Answer>, stop: &AtomicBool, emit: &mut dyn FnMut(Event)) -> Outcome {
    // A step that goes wrong asks, and the answer is what the loop does next.
    macro_rules! stuck {
        ($stuck:expr) => {
            match ask(emit, answers, $stuck) {
                Answer::TryAgain => continue,
                Answer::OpenFromImage => return Outcome::OpenFromImage,
                Answer::Close => return Outcome::Closed,
            }
        };
    }
    loop {
        if stop.load(Ordering::SeqCst) {
            return Outcome::Closed;
        }
        let app = match system.app_on_image(image) {
            Ok(app) => app,
            Err(error) => stuck!(Stuck::Failed { why: crate::io_words::why(&error) }),
        };
        let places = system.places(image, &app);
        match plan(&app, &places) {
            Plan::NoPlace => stuck!(Stuck::NoPlace),
            Plan::NoRoom { needed, free, in_home } => stuck!(Stuck::NoRoom { needed, free, in_home }),
            Plan::Running { version } => stuck!(Stuck::Running { version }),
            Plan::Open { target, already, running, in_home } => {
                emit(Event::Opening { already: Some(already), in_home });
                match system.open(&target, image, running) {
                    Ok(()) => return Outcome::Opened,
                    Err(error) => stuck!(Stuck::OpenFailed { why: crate::io_words::why(&error) }),
                }
            }
            Plan::Copy { target, in_home } => {
                let made = target.with_file_name(made_name(&app, std::process::id()));
                let total = app.bytes;
                emit(Event::Copying { done: 0, total, in_home });
                let mut last = 0;
                let copied = system.copy(&image.bundle, &made, stop, &mut |done| {
                    last = last.max(done);
                    emit(Event::Copying { done: last, total, in_home });
                });
                match copied {
                    Ok(Copied::Whole) => {}
                    Ok(Copied::Stopped) => {
                        system.discard(&made);
                        return Outcome::Closed;
                    }
                    Err(error) => {
                        system.discard(&made);
                        stuck!(Stuck::Failed { why: crate::io_words::why(&error) })
                    }
                }
                emit(Event::Copying { done: total, total, in_home });
                system.clean(&made);
                // A copy that was started while this one was being made is looked for once more before anything is put in its place.
                if system.is_running(&target) {
                    system.discard(&made);
                    let version = places.iter().find_map(|place| place.installed.as_ref()).map(|installed| installed.version.clone()).unwrap_or_default();
                    stuck!(Stuck::Running { version })
                }
                if let Err(error) = system.put_in_place(&made, &target) {
                    system.discard(&made);
                    stuck!(Stuck::Failed { why: crate::io_words::why(&error) })
                }
                emit(Event::Opening { already: None, in_home });
                match system.open(&target, image, false) {
                    Ok(()) => return Outcome::Opened,
                    Err(error) => stuck!(Stuck::OpenFailed { why: crate::io_words::why(&error) }),
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------------------------------------
// The machine
// ---------------------------------------------------------------------------------------------------------------------------------------------------------------

/// The `System` that is the machine itself.
pub struct Real;

impl System for Real {
    fn app_on_image(&self, image: &Image) -> io::Result<App> {
        app_at(&image.bundle)
    }

    fn places(&self, image: &Image, app: &App) -> Vec<Place> {
        let folders: Vec<PathBuf> = match folder_for_a_test() {
            Some(folder) => vec![PathBuf::from(folder)],
            None => {
                let mut folders = vec![PathBuf::from("/Applications")];
                if let Some(home) = var("HOME").filter(|home| !home.is_empty()) {
                    folders.push(PathBuf::from(home).join("Applications"));
                }
                folders
            }
        };
        folders.iter().map(|folder| place_at(folder, &image.bundle, app)).collect()
    }

    fn copy(&self, from: &Path, to: &Path, stop: &AtomicBool, progress: &mut dyn FnMut(u64)) -> io::Result<Copied> {
        copy_with_ditto(from, to, stop, progress)
    }

    fn clean(&self, made: &Path) {
        remove_quarantine_below(made);
    }

    fn is_running(&self, target: &Path) -> bool {
        running_from(target)
    }

    fn put_in_place(&self, made: &Path, target: &Path) -> io::Result<()> {
        put_in_place(made, target)
    }

    fn discard(&self, made: &Path) {
        let _ = std::fs::remove_dir_all(made);
    }

    fn open(&self, target: &Path, image: &Image, running: bool) -> io::Result<()> {
        if no_open() {
            eprintln!("cursio: install: would open {} and let {} go", target.display(), image.volume.display());
            return Ok(());
        }
        let output = Command::new("/usr/bin/open").args(open_args(target, &image.volume, running)).stdin(Stdio::null()).output()?;
        if !output.status.success() {
            return Err(io::Error::other(String::from_utf8_lossy(&output.stderr).trim().to_string()));
        }
        if running {
            // The program that is open has been given no words, so it cannot let the volume go; a helper that outlives this program does.
            let_the_image_go_later(&image.volume);
        }
        Ok(())
    }
}

/// The app that stands at `bundle`, read from its list of properties and its files.
pub fn app_at(bundle: &Path) -> io::Result<App> {
    let plist = std::fs::read_to_string(bundle.join("Contents/Info.plist"))?;
    let name = bundle.file_name().map(|name| name.to_string_lossy().into_owned()).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, tr!("it is not an app")))?;
    let exe = Plist(&plist).get("CFBundleExecutable").ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, tr!("it is not an app")))?;
    let version = Plist(&plist).get("CFBundleShortVersionString").unwrap_or_default();
    Ok(App { name, exe, version, bytes: tree_bytes(bundle) })
}

/// The bytes in the files of a folder and all that is under it; a link counts its own bytes and is not followed.
pub fn tree_bytes(root: &Path) -> u64 {
    let mut total = 0;
    let mut folders = vec![root.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else { continue };
        for entry in entries.flatten() {
            let Ok(meta) = entry.path().symlink_metadata() else { continue };
            if meta.is_dir() {
                folders.push(entry.path());
            } else {
                total += meta.len();
            }
        }
    }
    total
}

/// The nearest folder at or above `path` that is there: where a folder that is not made yet would be made, and so what decides whether it may be and how much is free.
fn nearest_existing(path: &Path) -> PathBuf {
    path.ancestors().find(|folder| folder.is_dir()).map_or_else(|| PathBuf::from("/"), Path::to_path_buf)
}

fn writable(folder: &Path) -> bool {
    c_string(folder).is_ok_and(|path| {
        // SAFETY: the path is a string with its end.
        unsafe { libc::access(path.as_ptr(), libc::W_OK | libc::X_OK) == 0 }
    })
}

/// The bytes that a person (not the system) may still write on the volume of `folder`.
fn free_bytes(folder: &Path) -> Option<u64> {
    let path = c_string(folder).ok()?;
    // SAFETY: `statvfs` is plain data that the call fills in whole, and the path is a string with its end.
    let found = unsafe {
        let mut found: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(path.as_ptr(), &mut found) != 0 {
            return None;
        }
        found
    };
    Some(u64::from(found.f_bavail).saturating_mul(found.f_frsize))
}

fn place_at(folder: &Path, image_bundle: &Path, app: &App) -> Place {
    let near = nearest_existing(folder);
    let target = folder.join(&app.name);
    let installed = target.symlink_metadata().ok().map(|_| Installed {
        version: std::fs::read_to_string(target.join("Contents/Info.plist")).ok().and_then(|plist| Plist(&plist).get("CFBundleShortVersionString")).unwrap_or_default(),
        same_build: same_build(image_bundle, &target, &app.exe),
        running: running_from(&target),
    });
    Place { folder: folder.to_path_buf(), writable: writable(&near), free: free_bytes(&near).unwrap_or(0), installed }
}

/// Whether two files have the same bytes; the sizes are asked first, so that two builds that differ in size are told apart without a read.
fn same_file(one: &Path, other: &Path) -> bool {
    let (Ok(a), Ok(b)) = (std::fs::metadata(one), std::fs::metadata(other)) else { return false };
    if a.len() != b.len() {
        return false;
    }
    let (Ok(mut one), Ok(mut other)) = (std::fs::File::open(one), std::fs::File::open(other)) else { return false };
    let (mut left, mut right) = (vec![0u8; 1 << 20], vec![0u8; 1 << 20]);
    loop {
        let Ok(read) = one.read(&mut left) else { return false };
        if read == 0 {
            return true;
        }
        if other.read_exact(&mut right[..read]).is_err() || left[..read] != right[..read] {
            return false;
        }
    }
}

/// Whether the app at `copy` is the very build of the app at `image`: the same list of properties and the same program.
pub fn same_build(image: &Path, copy: &Path, exe: &str) -> bool {
    same_file(&image.join("Contents/Info.plist"), &copy.join("Contents/Info.plist")) && same_file(&image.join("Contents/MacOS").join(exe), &copy.join("Contents/MacOS").join(exe))
}

// ---------------------------------------------------------------------------------------------------------------------------------------------------------------
// The programs that run
// ---------------------------------------------------------------------------------------------------------------------------------------------------------------

/// The words a program was started with, from the buffer that `sysctl` gives for it (`KERN_PROCARGS2`: the count of the words, the path of the program, its padding, then the words).
pub fn parse_arguments(buffer: &[u8]) -> Option<Vec<String>> {
    let count = i32::from_ne_bytes(buffer.get(..4)?.try_into().ok()?);
    let mut at = 4;
    while *buffer.get(at)? != 0 {
        at += 1;
    }
    while buffer.get(at) == Some(&0) {
        at += 1;
    }
    let mut words = Vec::new();
    for _ in 0..count.max(0) {
        let start = at;
        while *buffer.get(at)? != 0 {
            at += 1;
        }
        words.push(String::from_utf8_lossy(&buffer[start..at]).into_owned());
        at += 1;
    }
    Some(words)
}

/// Whether a program that was started with these words (the program's own name first) is the window or the session server of Cursio, which are what must not be replaced
/// under their feet: the window has no word, the server has `--daemon`, a task of the Dock menu has `--dock-action`. A program that is a command of the line (a hook, an agent's tool server, a status)
/// ends by itself and does not hold the app. A program whose words cannot be read is taken to hold it.
pub fn holds_the_app(words: Option<&[String]>) -> bool {
    match words {
        None => true,
        Some(words) => {
            // The copy that the installer started is told which volume to let go; those two words are no verb, and the program is the window.
            let tail = without_eject_request(words.iter().skip(1).cloned().collect());
            tail.first().is_none_or(|first| matches!(first.as_str(), "--daemon" | "--dock-action" | "--safe") || first.starts_with("-psn_"))
        }
    }
}

fn arguments_of(pid: i32) -> Option<Vec<String>> {
    let mut name = [libc::CTL_KERN, libc::KERN_PROCARGS2, pid];
    let mut size: libc::size_t = 0;
    // SAFETY: the name is three numbers, and a call with no buffer only says how large one must be.
    if unsafe { libc::sysctl(name.as_mut_ptr(), 3, std::ptr::null_mut(), &mut size, std::ptr::null_mut(), 0) } != 0 || size < 8 {
        return None;
    }
    let mut buffer = vec![0u8; size];
    // SAFETY: the buffer is as large as the call said, and the call says how much of it it has filled.
    if unsafe { libc::sysctl(name.as_mut_ptr(), 3, buffer.as_mut_ptr().cast(), &mut size, std::ptr::null_mut(), 0) } != 0 {
        return None;
    }
    buffer.truncate(size);
    parse_arguments(&buffer)
}

fn all_pids() -> Vec<i32> {
    // SAFETY: a call with no buffer only says how many bytes of the list there are.
    let count = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) };
    if count <= 0 {
        return Vec::new();
    }
    // Room for a few that start while the list is read.
    let mut pids = vec![0i32; count as usize + 64];
    // SAFETY: the buffer is as large as the size that is passed with it.
    let filled = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), (pids.len() * std::mem::size_of::<i32>()) as i32) };
    pids.truncate(filled.max(0) as usize);
    pids.retain(|pid| *pid > 0);
    pids
}

fn exe_of(pid: i32) -> Option<PathBuf> {
    let mut buffer = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];
    // SAFETY: the buffer is as large as the size that is passed with it.
    let length = unsafe { libc::proc_pidpath(pid, buffer.as_mut_ptr().cast(), buffer.len() as u32) };
    (length > 0).then(|| PathBuf::from(OsString::from_vec(buffer[..length as usize].to_vec())))
}

/// Whether a window or a session server of the app at `bundle` is running: a program whose file is inside it, other than this one, that `holds_the_app`.
pub fn running_from(bundle: &Path) -> bool {
    let inside = std::fs::canonicalize(bundle).unwrap_or_else(|_| bundle.to_path_buf()).join("Contents");
    let me = std::process::id() as i32;
    all_pids().into_iter().filter(|pid| *pid != me).any(|pid| exe_of(pid).is_some_and(|exe| exe.starts_with(&inside)) && holds_the_app(arguments_of(pid).as_deref()))
}

// ---------------------------------------------------------------------------------------------------------------------------------------------------------------
// The copy
// ---------------------------------------------------------------------------------------------------------------------------------------------------------------

/// `ditto` copies the app (see the top of the file), and this reads the bytes that have arrived while it runs. A `stop` ends it and leaves what it had made to the caller.
pub fn copy_with_ditto(from: &Path, to: &Path, stop: &AtomicBool, progress: &mut dyn FnMut(u64)) -> io::Result<Copied> {
    let mut child = Command::new("/usr/bin/ditto").arg("--noqtn").arg(from).arg(to).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn()?;
    loop {
        if stop.load(Ordering::SeqCst) {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(Copied::Stopped);
        }
        if let Some(status) = child.try_wait()? {
            if status.success() {
                return Ok(Copied::Whole);
            }
            let mut said = String::new();
            if let Some(mut errors) = child.stderr.take() {
                let _ = errors.read_to_string(&mut said);
            }
            return Err(ditto_failure(&said, status.code()));
        }
        progress(tree_bytes(to));
        std::thread::sleep(Duration::from_millis(60));
    }
}

/// What a failed `ditto` is told as: the system's own sentence when it gave one (`No space left on device`), with the path it names taken off.
fn ditto_failure(said: &str, code: Option<i32>) -> io::Error {
    let last = said.lines().rev().find(|line| !line.trim().is_empty()).unwrap_or("");
    let cause = last.rsplit(": ").next().unwrap_or(last).trim();
    if cause == "No space left on device" {
        io::Error::from(io::ErrorKind::StorageFull)
    } else if cause == "Permission denied" || cause == "Operation not permitted" {
        io::Error::from(io::ErrorKind::PermissionDenied)
    } else if cause == "Read-only file system" {
        io::Error::from(io::ErrorKind::ReadOnlyFilesystem)
    } else if cause == "No such file or directory" {
        io::Error::from(io::ErrorKind::NotFound)
    } else if cause.is_empty() {
        io::Error::other(tr_f!("the copy ended with the number {code}", code = code.unwrap_or(-1)))
    } else {
        io::Error::other(cause.to_string())
    }
}

/// The name of the extended attribute that the system puts on what was downloaded.
const QUARANTINE: &CStr = c"com.apple.quarantine";

fn quarantine_name() -> *const libc::c_char {
    QUARANTINE.as_ptr()
}

/// Whether the quarantine mark is on `path` itself (a link is not followed).
pub fn has_quarantine(path: &Path) -> bool {
    let Ok(path) = c_string(path) else { return false };
    // SAFETY: both names are strings with their end, and no buffer is given, so the call only says how large the value is.
    unsafe { libc::getxattr(path.as_ptr(), quarantine_name(), std::ptr::null_mut(), 0, 0, libc::XATTR_NOFOLLOW) >= 0 }
}

/// Takes the quarantine mark off `path`.
pub fn remove_quarantine(path: &Path) -> io::Result<()> {
    let path = c_string(path)?;
    // SAFETY: both names are strings with their end.
    if unsafe { libc::removexattr(path.as_ptr(), quarantine_name(), libc::XATTR_NOFOLLOW) } == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

/// Takes the quarantine mark off `root` and off every file and folder under it, and says how many had one. A link is looked at as it is and never followed. The copy is of the bits
/// that the person has just allowed to run, and no file of it may make macOS ask again: `ditto --noqtn` leaves out what it would add by itself, but a mark that a file of the app already carried
/// is copied with it.
pub fn remove_quarantine_below(root: &Path) -> usize {
    let mut taken_off = 0;
    let mut pending = vec![root.to_path_buf()];
    while let Some(path) = pending.pop() {
        if has_quarantine(&path) && remove_quarantine(&path).is_ok() {
            taken_off += 1;
        }
        if path.symlink_metadata().is_ok_and(|meta| meta.is_dir())
            && let Ok(entries) = std::fs::read_dir(&path)
        {
            pending.extend(entries.flatten().map(|entry| entry.path()));
        }
    }
    taken_off
}

/// Puts the finished copy where `target` is. A copy that is there is exchanged for it in one step (`renamex_np` with `RENAME_SWAP`), so that there is never a moment with no app in
/// that place, and it is removed after; where the volume cannot exchange, the old one is moved aside and moved back if the new one cannot be put where it was.
pub fn put_in_place(made: &Path, target: &Path) -> io::Result<()> {
    if target.symlink_metadata().is_err() {
        return std::fs::rename(made, target);
    }
    let (from, to) = (c_string(made)?, c_string(target)?);
    // SAFETY: both paths are strings with their end.
    if unsafe { libc::renamex_np(from.as_ptr(), to.as_ptr(), libc::RENAME_SWAP) } == 0 {
        // `made` is the old app now.
        let _ = std::fs::remove_dir_all(made);
        return Ok(());
    }
    let mut aside = made.as_os_str().to_owned();
    aside.push(".old");
    let aside = PathBuf::from(aside);
    std::fs::rename(target, &aside)?;
    if let Err(error) = std::fs::rename(made, target) {
        let _ = std::fs::rename(&aside, target);
        return Err(error);
    }
    let _ = std::fs::remove_dir_all(&aside);
    Ok(())
}

// ---------------------------------------------------------------------------------------------------------------------------------------------------------------
// Letting the volume go
// ---------------------------------------------------------------------------------------------------------------------------------------------------------------

/// Whether the volume is one that this program may let go: a disk image, read-only, mounted where it says. Anything else is left alone, whatever the words of the start say.
fn may_let_go(volume: &Path) -> bool {
    let Ok(mount) = mount_of(volume) else { return false };
    mount.read_only && mount.on == std::fs::canonicalize(volume).unwrap_or_else(|_| volume.to_path_buf()) && is_disk_image(&mount.on)
}

fn detach_once(volume: &Path) -> bool {
    Command::new("/usr/bin/hdiutil").args(["detach", "-quiet"]).arg(volume).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|status| status.success())
}

/// Asks, a second apart, for the volume to be let go, never forced: a volume that a program still runs from is busy until that program ends, which is why the copy does it and not the installer.
pub fn let_the_image_go(volume: &Path) -> bool {
    if no_open() || !may_let_go(volume) {
        return false;
    }
    for _ in 0..LET_GO_TRIES {
        if detach_once(volume) {
            return true;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    false
}

fn let_the_image_go_in_the_background(volume: PathBuf) {
    let _ = std::thread::Builder::new().name("let-go-of-the-image".into()).spawn(move || {
        let _ = let_the_image_go(&volume);
    });
}

/// The same for an app that was open already and so could be given no words: a small helper that goes on after this program has ended asks.
fn let_the_image_go_later(volume: &Path) {
    if no_open() || !may_let_go(volume) {
        return;
    }
    let _ = Command::new("/bin/sh")
        .arg("-c")
        .arg(format!("i=0; while [ $i -lt {LET_GO_TRIES} ]; do sleep 1; /usr/bin/hdiutil detach -quiet \"$1\" >/dev/null 2>&1 && exit 0; i=$((i+1)); done"))
        .arg("sh")
        .arg(volume)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
}

/// Starts the app on the image as it is, for the person who asked for that (`Open from the disk image`): an ordinary start whose session lives in the window.
pub fn open_from_image() -> io::Result<()> {
    from_image_command(std::env::current_exe()?, var("CURSIO_PERSIST").is_some()).spawn().map(|_| ())
}

#[cfg(test)]
mod tests;
