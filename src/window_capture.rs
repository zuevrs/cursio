//! Window capture by one key (b2604): the key takes a picture of the window that is in front, of any app, and puts it on the line of the Thread that has the focus.
//! Nothing is sent: the picture waits in the field for the person's words.
//!
//! This file knows which window is meant, where the picture is kept and why there is none. The key is `Shell`'s (`shell/window_capture_key.rs`) and the line is
//! the workspace's (`Workspace::show_agent`). What the system is asked is behind `Eyes`: `Mac` asks it, and `StandIn` (a test, a scripted run) answers with
//! windows that are not there and a picture of one pixel, so that nothing here asks macOS for a leave or takes a real picture outside the Mac that runs the app.
//!
//! It is off until a person switches it on (Settings, macOS permissions: `[capture] enabled`); until then the key is not registered with the system at all.

mod observation;

use crate::glimpse::Glimpse;
use crate::screen::leave::{Build, Kind};
use crate::screen::{self, Front, Leave, Window};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// A window that is smaller than this is a bar, a badge or a pop-up, not what a person calls the window of an app.
const LEAST_WIDTH: f64 = 100.0;
const LEAST_HEIGHT: f64 = 60.0;

/// A capture that is on the disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shot {
    /// The picture: a file of Cursio's own folder, readable by the person alone.
    pub path: PathBuf,
    /// What the window is: the app that it belongs to, as the Mac names it, and its title. They go along with the picture as one chip (`glimpse.rs`).
    pub about: Glimpse,
    /// What became of the window's words (`[capture] text`): the pill says it where they are missing for a reason that the person can mend.
    pub text: Text,
}

/// What became of the words that the window shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Text {
    /// They were not asked for (the switch of the words is off).
    NotAsked,
    /// They are on the chip.
    Taken,
    /// They were asked for and macOS has not let Cursio read other apps (the Accessibility step of the setup).
    NoLeave,
    /// They were asked for and allowed, and the window showed none (or its app did not answer in time).
    Nothing,
}

/// Why there is no capture. `words` says it for the pill.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// macOS has not let Cursio record the screen (step 1 of the setup).
    NeedsRecording,
    /// The window in front is Cursio's own: a picture of what the person is looking at is no use to them.
    OwnWindow,
    /// The app in front has no window that a person would call one.
    NoWindow,
    /// The system could not make the picture or the disk could not keep it; what it said, in the words of `io_words` where it is the disk's.
    Failed(String),
    /// macOS has not let this copy of Cursio record the screen, and this is a copy that it may know by another entry than the one that Settings shows as on (a trial window, a program that
    /// is in no app, an app signed for this build only): the words say that it is this copy that is not let, and a trial is told as one.
    OtherCopy(Build),
    /// It could not be told whether macOS lets Cursio record the screen (the program that asks the system did not answer): nothing is refused and nothing is taken, and the next press asks once more.
    Unchecked,
}

impl Refusal {
    pub fn words(&self) -> String {
        match self {
            Refusal::NeedsRecording => tr!("macOS has not let Cursio record the screen: allow it in Settings, macOS permissions").to_string(),
            Refusal::OwnWindow => tr!("Cursio is in front: bring the window you want to the front and press the key again").to_string(),
            Refusal::NoWindow => tr!("The app in front has no window to take a picture of").to_string(),
            Refusal::Failed(why) => tr_f!("The window could not be captured: {why}", why = why),
            Refusal::OtherCopy(build) if build.kind() == Kind::Trial => tr!("macOS has not let this trial copy of Cursio record the screen: add it in Settings, macOS permissions").to_string(),
            Refusal::OtherCopy(_) => tr!("macOS has not let this copy of Cursio record the screen: allow it in Settings, macOS permissions").to_string(),
            Refusal::Unchecked => tr!("Whether macOS lets Cursio record the screen could not be checked: try again").to_string(),
        }
    }
}

/// What the capture asks of the system. The calls can be slow (a list of the windows, a picture), so a capture is made off the window's thread, which is why the
/// eyes are `Send + Sync`.
pub trait Eyes: Send + Sync {
    /// Whether the windows are offered and a picture is asked for: `leave().lets()`, asked afresh at every call.
    fn may_record(&self) -> bool;
    /// What macOS lets Cursio do about recording the screen and, where it does not, which reason stands behind the no (`screen::Leave`): asked afresh at every call, and the same as `may_record`
    /// says (`may_record` is `leave().lets()`). It WAITS for the system when it has to look (a few seconds at most), so that a program that is slow to answer is not taken for one that said no:
    /// a caller asks on a thread that is not the window's. Eyes that know no more than a yes and a no say `Given` and `Refused`.
    fn leave(&self) -> Leave {
        if self.may_record() { Leave::Given } else { Leave::Refused }
    }
    /// What macOS lets Cursio do about recording the screen after it refused a picture that `leave` said would be made: asked afresh, and with no yes believed, so that a leave that was taken away
    /// while the app ran is told from a window that is no longer there. Eyes that know no more than `leave` say what it says.
    fn leave_after_a_refusal(&self) -> Leave {
        self.leave()
    }
    /// The app that has the keyboard.
    fn front(&self) -> Option<Front>;
    /// The windows on the screen, front to back.
    fn windows(&self) -> Result<Vec<Window>, String>;
    /// A picture of one window, in the file `out`: the window alone, with no shadow and no sound.
    fn picture(&self, window: &Window, out: &Path) -> Result<(), String>;
    /// The system refused to make a picture that the leave said it would: what was kept of its yes is not to be trusted for the next call. The picture is the proof of a leave, a yes is only the question.
    fn refused_a_picture(&self) {}
    /// Whether macOS lets Cursio read what other apps show (Accessibility): the words of a window are asked for only when it does.
    fn may_read(&self) -> bool {
        false
    }
    /// The words that one window shows, none where it shows none or its app does not answer in time.
    fn text(&self, _window: &Window) -> Option<String> {
        None
    }
    fn enrich(&self, window: &Window, _bytes: &mut Vec<u8>) -> Result<Option<String>, Refusal> {
        Ok(self.text(window))
    }
    fn layout(&self) -> Option<String> {
        None
    }
    /// When the program `pid` began, in microseconds since 1970, as the system keeps it: none for a program that is gone or that the system will not say. A number is given to another program when
    /// one ends, so a list of windows notes it beside each program that it shows (`screen::Program`), and the press that chooses a window holds the list to it. It reads one row of the system's
    /// table and waits for nothing.
    fn began(&self, _pid: i32) -> Option<u64> {
        None
    }
}

/// The Mac's own eyes: what `cursio screen` reads, the same calls.
pub struct Mac;

impl Eyes for Mac {
    fn may_record(&self) -> bool {
        self.leave().lets()
    }

    fn leave(&self) -> Leave {
        screen::leave_now()
    }

    fn leave_after_a_refusal(&self) -> Leave {
        screen::leave_after_a_refusal()
    }

    fn front(&self) -> Option<Front> {
        screen::app_in_front()
    }

    fn windows(&self) -> Result<Vec<Window>, String> {
        screen::windows_on_screen()
    }

    fn picture(&self, window: &Window, out: &Path) -> Result<(), String> {
        #[cfg(target_os = "macos")]
        return screen::leave::capture_png(window.id, out);
        #[cfg(not(target_os = "macos"))]
        screen::picture_of_window(window, out)
    }

    #[cfg(target_os = "macos")]
    fn layout(&self) -> Option<String> {
        observation::layout()
    }

    #[cfg(target_os = "macos")]
    fn enrich(&self, window: &Window, bytes: &mut Vec<u8>) -> Result<Option<String>, Refusal> {
        observation::enrich(window, bytes)
    }

    fn refused_a_picture(&self) {
        screen::forget_leave();
    }

    fn may_read(&self) -> bool {
        screen::access().accessibility
    }

    #[cfg(not(target_os = "macos"))]
    fn text(&self, window: &Window) -> Option<String> {
        screen::words_of_window(window, crate::glimpse::MOST_TEXT)
    }

    fn began(&self, pid: i32) -> Option<u64> {
        #[cfg(target_os = "macos")]
        {
            screen::attended_mac::process_started(pid)
        }
        #[cfg(not(target_os = "macos"))]
        {
            let _ = pid;
            None
        }
    }
}

/// Eyes for a screen that is not there: a test, and a scripted run (which has no screen to take a picture of). The windows and the app in front are what the
/// fields say, and a picture is the one-pixel placeholder of `region`.
pub struct StandIn {
    pub recording: bool,
    pub front: Option<Front>,
    pub windows: Vec<Window>,
    /// What the system says when it is asked for a picture and cannot (None: it makes one).
    pub broken: Option<String>,
    /// How many pictures were asked for.
    pub taken: AtomicUsize,
    /// Whether macOS lets Cursio read what other apps show (Accessibility).
    pub reading: bool,
    /// What every window shows, when it is asked (None: it shows no words).
    pub words: Option<String>,
    /// How many times the words were asked for.
    pub told: AtomicUsize,
}

impl StandIn {
    /// When every program of a screen that is not there began (the 14th of November 2023), in microseconds since 1970: made up, as its windows are.
    pub const BEGAN: u64 = 1_700_000_000_000_000;

    /// A screen with Cursio's own window on top and two windows of other apps below it; the app in front is the first of those.
    pub fn sample() -> StandIn {
        let window = |id: u32, pid: i32, app: &str, title: &str, y: f64| Window {
            id,
            pid,
            app: app.to_string(),
            title: title.to_string(),
            layer: 0,
            alpha: 1.0,
            x: 40.0,
            y,
            width: 800.0,
            height: 600.0,
        };
        StandIn {
            recording: true,
            front: Some(Front { name: "Notes".to_string(), bundle: Some("com.apple.Notes".to_string()), pid: Some(4101) }),
            windows: vec![
                window(101, std::process::id() as i32, "Cursio", "Cursio", 20.0),
                window(102, 4101, "Notes", "Shopping list", 40.0),
                window(103, 4102, "Safari", "Cursio docs", 60.0),
            ],
            broken: None,
            taken: AtomicUsize::new(0),
            reading: true,
            words: Some("Milk\nEggs\nBread".to_string()),
            told: AtomicUsize::new(0),
        }
    }
}

impl Eyes for StandIn {
    fn may_record(&self) -> bool {
        self.recording
    }

    fn front(&self) -> Option<Front> {
        self.front.clone()
    }

    fn windows(&self) -> Result<Vec<Window>, String> {
        Ok(self.windows.clone())
    }

    fn picture(&self, _: &Window, out: &Path) -> Result<(), String> {
        self.taken.fetch_add(1, Ordering::SeqCst);
        if let Some(why) = &self.broken {
            return Err(why.clone());
        }
        std::fs::write(out, crate::region::placeholder()).map_err(|error| crate::io_words::why(&error))
    }

    fn may_read(&self) -> bool {
        self.reading
    }

    fn text(&self, _: &Window) -> Option<String> {
        self.told.fetch_add(1, Ordering::SeqCst);
        self.words.clone()
    }

    fn began(&self, pid: i32) -> Option<u64> {
        (pid > 0).then_some(StandIn::BEGAN)
    }
}

/// Other eyes with the standing of the leave that is said: a test shows each reason that stands behind a no without a Mac to put in that state (`StandIn` has no more than a yes
/// and a no). Everything but the leave is the eyes' own, and `may_record` is what the leave lets, as it is for the Mac's.
#[cfg(test)]
pub struct WithLeave<E: Eyes>(pub E, pub Leave);

#[cfg(test)]
impl<E: Eyes> Eyes for WithLeave<E> {
    fn may_record(&self) -> bool {
        self.1.lets()
    }

    fn leave(&self) -> Leave {
        self.1.clone()
    }

    fn front(&self) -> Option<Front> {
        self.0.front()
    }

    fn windows(&self) -> Result<Vec<Window>, String> {
        self.0.windows()
    }

    fn picture(&self, window: &Window, out: &Path) -> Result<(), String> {
        self.0.picture(window, out)
    }

    fn refused_a_picture(&self) {
        self.0.refused_a_picture()
    }

    fn may_read(&self) -> bool {
        self.0.may_read()
    }

    fn text(&self, window: &Window) -> Option<String> {
        self.0.text(window)
    }

    fn began(&self, pid: i32) -> Option<u64> {
        self.0.began(pid)
    }
}

/// The eyes of this run: a screen that is not there for a run that a script drives and for a test (which never asks macOS for a leave or takes a real picture), the
/// Mac's own for the app.
pub fn eyes(stand_in: bool) -> Arc<dyn Eyes> {
    if stand_in || cfg!(test) { Arc::new(StandIn::sample()) } else { Arc::new(Mac) }
}

/// The eyes for a part of the window that is not told whether a script drives the run (the `+` of a field): a screen that is not there when one does (`CURSIO_SCRIPT`, as the shell's
/// key is told), the Mac's own when a person does.
pub fn eyes_of_the_run() -> Arc<dyn Eyes> {
    eyes(std::env::var_os("CURSIO_SCRIPT").is_some())
}

/// Whether a capture may be of this window: a window of an app, big enough to be one, and not Cursio's.
fn takeable(window: &Window) -> bool {
    window.is_app_window() && !window.is_cursios() && window.width >= LEAST_WIDTH && window.height >= LEAST_HEIGHT
}

/// The window in front: the topmost window of the app that has the keyboard.
pub fn in_front(eyes: &dyn Eyes) -> Result<Window, Refusal> {
    let front = eyes.front();
    if front.as_ref().is_some_and(Front::is_cursio) {
        return Err(Refusal::OwnWindow);
    }
    let windows = eyes.windows().map_err(Refusal::Failed)?;
    let mut tops = windows.into_iter().filter(takeable);
    let found = match &front {
        Some(front) => tops.find(|window| front.owns(window)),
        // Nobody has the keyboard (the system did not say): the topmost window of any app is the one.
        None => tops.next(),
    };
    found.ok_or(Refusal::NoWindow)
}

/// What stops a capture before a picture is asked for, none where the leave lets one be asked for. A leave that is not given is the step of the setup that says so (`Refusal::NeedsRecording`, and
/// `Refusal::OtherCopy` where this is a copy that macOS may know by another entry than the one that Settings shows as on); a list of windows that the system does not give is a capture that cannot be made,
/// in the system's words (`Refusal::Failed`), so that the pill does not send a person to Settings for what Settings does not mend; and a check that could not be made is said as that
/// (`Refusal::Unchecked`), which is no refusal. A leave that lets is only the question that costs nothing: the picture that follows is made now, and the system decides it.
fn blocked(eyes: &dyn Eyes) -> Option<Refusal> {
    refusal_of(eyes.leave())
}

/// What a leave says to a capture that is about to be made: none where it lets.
fn refusal_of(leave: Leave) -> Option<Refusal> {
    match leave {
        Leave::Given | Leave::Restart | Leave::Unasked => None,
        Leave::NoList(why) => Some(Refusal::Failed(why)),
        Leave::Refused => Some(Refusal::NeedsRecording),
        Leave::OtherCopy(build) => Some(Refusal::OtherCopy(build)),
        Leave::Unknown => Some(Refusal::Unchecked),
    }
}

/// Why the system refused a picture that the leave said would be made, `why` in its own words: asked afresh, with no yes believed (`Eyes::leave_after_a_refusal`). A leave that is gone says so and
/// sends the person to the setup; a leave that stands, or cannot be told, leaves the refusal to the system's words, which are about the window, since the screen is no fault of the leave.
fn explained(eyes: &dyn Eyes, why: String) -> Refusal {
    match eyes.leave_after_a_refusal() {
        Leave::Refused => Refusal::NeedsRecording,
        Leave::OtherCopy(build) => Refusal::OtherCopy(build),
        _ => Refusal::Failed(why),
    }
}

/// A capture of the window in front, kept in the file `into`; with its words where `with_text` says so and macOS has let Cursio read other apps.
pub fn capture_front(eyes: &dyn Eyes, into: &Path, with_text: bool) -> Result<Shot, Refusal> {
    if let Some(refusal) = blocked(eyes) {
        return Err(refusal);
    }
    let window = in_front(eyes)?;
    take(eyes, &window, into, with_text)
}

/// A picture of `window`, kept in the file `into`: made beside it first, so that `into` is whole or not there (`atomic_file`), and readable by the person alone. The words that the
/// window shows are asked of Accessibility after the picture, and only when `with_text` is so and macOS has let Cursio read other apps: a picture is never held back for them.
pub fn take(eyes: &dyn Eyes, window: &Window, into: &Path, with_text: bool) -> Result<Shot, Refusal> {
    let recording = screen::leave::recording_generation();
    let began = eyes.began(window.pid);
    let layout = eyes.layout();
    observation::current(eyes, window, began)?;
    let Some(folder) = into.parent() else {
        return Err(Refusal::Failed(tr!("the folder of the pictures is not known").to_string()));
    };
    let name = into.file_name().and_then(|name| name.to_str()).unwrap_or("window.png");
    if let Err(error) = crate::atomic_file::make_private_folders(folder) {
        let why = crate::io_words::why(&crate::atomic_file::folder_cause(folder, error));
        return Err(Refusal::Failed(tr_f!("{folder} cannot be made: {why}", folder = folder.display(), why = why)));
    }
    // The system writes its own file; it starts with a dot, which the folder's tidying leaves alone, and is gone when it has been read.
    let serial = MADE.fetch_add(1, Ordering::Relaxed);
    let made = observation::Temporary(folder.join(format!(".{name}.{}.{serial}.shot", std::process::id())));
    let asked = eyes.picture(window, &made.0).map_err(|why| {
        eyes.refused_a_picture();
        explained(eyes, why)
    });
    let read = asked.and_then(|()| {
        observation::read(&made.0).map_err(|error| Refusal::Failed(tr_f!("the picture cannot be read: {why}", why = crate::io_words::why(&error))))
    });
    drop(made);
    let mut bytes = read?;
    if bytes.is_empty() {
        return Err(Refusal::Failed(tr!("the window made an empty picture").to_string()));
    }
    let may = with_text && eyes.may_read();
    let words = if may { eyes.enrich(window, &mut bytes)? } else { None };
    observation::current(eyes, window, began)?;
    if recording != screen::leave::recording_generation() {
        return Err(Refusal::Unchecked);
    }
    if layout != eyes.layout() {
        return Err(Refusal::NoWindow);
    }
    if let Err(error) = crate::atomic_file::write(into, &bytes, crate::atomic_file::PRIVATE) {
        return Err(Refusal::Failed(tr_f!("{path} cannot be written: {why}", path = into.display(), why = crate::io_words::why(&error))));
    }
    crate::kept_pictures::kept(into, folder);
    let mut about = Glimpse::new(&window.app, &window.title, words.as_deref());
    let text = match (with_text, may, about.text.is_some()) {
        (false, ..) => Text::NotAsked,
        (true, false, _) => Text::NoLeave,
        (true, true, true) => Text::Taken,
        (true, true, false) => Text::Nothing,
    };
    if let Some(displays) = layout && may {
        about.locate(window, &displays);
    }
    Ok(Shot { path: into.to_path_buf(), about, text })
}

/// The windows that a person may pick from the `+` of a field, front to back, at most `most` of them: the same that the key may take from (an app's own window, big enough, not
/// Cursio's), and none where the system will not give the list.
pub fn choices(eyes: &dyn Eyes, most: usize) -> Vec<Window> {
    eyes.windows().map(|windows| windows.into_iter().filter(takeable).take(most).collect()).unwrap_or_default()
}

/// A capture of one window that a person picked, kept in the file `into`: the key's capture, of that window and not of the one in front.
pub fn capture_one(eyes: &dyn Eyes, window: &Window, into: &Path, with_text: bool) -> Result<Shot, Refusal> {
    if let Some(refusal) = blocked(eyes) {
        return Err(refusal);
    }
    take(eyes, window, into, with_text)
}

/// How many captures this run has asked a name for: the counter of the names, so that the key and a press of the `+` in one second are two files.
static MADE: AtomicU32 = AtomicU32::new(0);

/// Where the next capture is kept: a name that no other capture of this run has, in the folder of the captures.
pub fn next_path() -> PathBuf {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
    directory().join(picture_name(secs, MADE.fetch_add(1, Ordering::SeqCst) + 1))
}

/// Where the captures are kept: in the folder of Cursio's own data, where nothing takes them away but the cap of `kept_pictures` (half a gigabyte, the one used
/// longest ago going first), so that a capture is there for as long as a Thread shows it. The frames of `region` are not kept here: they are pruned to fifty.
pub fn directory() -> PathBuf {
    crate::config::data_dir().join("captures")
}

/// The name of the capture that is the `counter`th of this run, made at `unix_secs`: names go up with time, and the counter keeps two in one second apart.
pub fn picture_name(unix_secs: u64, counter: u32) -> String {
    format!("window-{unix_secs:012}-{counter:03}.png")
}

/// What the pill says when the capture is on the line of the pane in front, as a path is (a terminal, or no Thread to take it).
pub fn on_the_line(app: &str) -> String {
    tr_f!("Window of {app} put on the line", app = app)
}

/// What it says when the capture is in the draft of the agent called `name`.
pub fn added_to(name: &str, app: &str) -> String {
    tr_f!("Window of {app} added to {name}\u{2019}s prompt", app = app, name = name)
}

/// What it says when there are several agents and the one that is to have it is to be picked.
pub fn to_pick(app: &str) -> String {
    tr_f!("Pick the agent for the window of {app}", app = app)
}

/// What it says when there is no pane at all: the picture is kept, and the line says where.
pub fn kept_at(shot: &Shot) -> String {
    tr_f!("No pane to put the window of {app} in: the picture is at {path}", app = shot.about.app, path = shot.path.display())
}

/// Whether a tone says that a capture is made: where the person has switched on a sound in Notifications (any of the four, the one thing that says that they want to be told with a sound).
/// With all of them off, which is how a file starts, the capture is as quiet as the rest of Cursio.
pub fn sound_wanted(config: &crate::config::Config) -> bool {
    use crate::config::grid::{STATES, Way, fires};
    STATES.into_iter().any(|state| fires(state, Way::Sound, config))
}

/// What the pill adds where the words of the window were asked for and are not there for a reason that the person can mend or should know.
pub fn text_note(shot: &Shot) -> Option<String> {
    match shot.text {
        Text::NoLeave => Some(tr!("without its text: macOS has not let Cursio read other apps").to_string()),
        Text::Nothing => Some(tr!("the window showed no text").to_string()),
        Text::NotAsked | Text::Taken => None,
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod leave_tests;
#[cfg(test)]
mod began_tests;
