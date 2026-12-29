//! The page `macOS permissions` (b2608): ONE place that says, for each thing Cursio asks macOS for, whether Cursio has it, what works because of it, and a button that
//! opens the pane of System Settings where it is switched on. Before it the asks were spread over three pages: `Also the screen` of the Tools page asked for the screen
//! and the mouse, the Dictation page for the microphone, and the key that points at the screen met the same Screen Recording by surprise.
//!
//! The page asks nothing by itself. A button asks (macOS shows its own question the first time) and opens the pane; what the person allowed there is read again when the
//! window comes back to the front, as the Tools page reads it.
//!
//! A Windows build has no such page: it is not in the list (`Page::listed`), for Windows asks a program for none of the four, and four rows that said so would be four
//! lines of nothing.
//!
//! macOS is never asked in a test. The page talks to the system through `System`, and a test puts `Fake` in its place.

use super::permissions_capture::capture_searchable;
use super::screen_behind::Behind;
use super::*;
use crate::screen::{MICROPHONE_PANE, NOTIFICATIONS_PANE, Need, SPEECH_PANE};
use crate::speech;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// System Settings itself, for a press whose pane this macOS does not have.
pub(crate) const SETTINGS_ROOT: &str = "x-apple.systempreferences:";

/// What Cursio asks macOS for, in the order the page lists it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Permission {
    ScreenRecording,
    Accessibility,
    Microphone,
    Notifications,
    /// The recognizer that turns what the microphone hears into words (Dictation): a leave of its own, in its own pane of System Settings, beside the microphone's.
    SpeechRecognition,
}

impl Permission {
    /// In the order of the page: the voice has the microphone and then the recognizer, and the banners come last.
    pub(super) const ALL: [Permission; 5] =
        [Permission::ScreenRecording, Permission::Accessibility, Permission::Microphone, Permission::SpeechRecognition, Permission::Notifications];

    /// The word that names its row to a script (`permission-screen-recording-open`).
    pub(super) const fn word(self) -> &'static str {
        match self {
            Permission::ScreenRecording => "screen-recording",
            Permission::Accessibility => "accessibility",
            Permission::Microphone => "microphone",
            Permission::SpeechRecognition => "speech-recognition",
            Permission::Notifications => "notifications",
        }
    }

    /// The title of its row: the name that System Settings gives the pane.
    pub(super) fn title(self) -> &'static str {
        match self {
            Permission::ScreenRecording => tr!("Screen Recording"),
            Permission::Accessibility => tr!("Accessibility"),
            Permission::Microphone => tr!("Microphone"),
            Permission::SpeechRecognition => tr!("Speech Recognition"),
            Permission::Notifications => tr!("Notifications"),
        }
    }

    /// What works because of it, in a sentence a person has the words for.
    pub(super) fn works(self) -> &'static str {
        match self {
            Permission::ScreenRecording => tr!("The screen tools and Point at the screen can see other apps"),
            Permission::Accessibility => tr!("The screen tools can click and type in other apps"),
            Permission::Microphone => tr!("Dictation hears you; it needs Speech Recognition as well"),
            Permission::SpeechRecognition => tr!("Dictation turns your voice into words; it needs the microphone as well"),
            Permission::Notifications => tr!("Banners when an agent needs you or has finished"),
        }
    }

    /// The words that find its row in a search, which it does not say itself.
    pub(super) const fn search_words(self) -> &'static str {
        match self {
            Permission::ScreenRecording => "permission permissions macos privacy security screen recording record capture picture screenshot point at the screen tools allow",
            Permission::Accessibility => "permission permissions macos privacy security accessibility mouse keyboard click type control screen tools read text window capture allow",
            Permission::Microphone => "permission permissions macos privacy security microphone mic speech recognition dictation voice listen allow",
            Permission::SpeechRecognition => "permission permissions macos privacy security speech recognition recognizer dictation voice words transcribe allow",
            Permission::Notifications => "permission permissions macos privacy security notifications banners alerts sounds allow",
        }
    }

    /// The probe name of the icon to drag, for the two whose lists take an app that is dragged into them (`permissions_drag`).
    pub(super) const fn drag_id(self) -> &'static str {
        match self {
            Permission::ScreenRecording => "permission-screen-recording-drag",
            Permission::Accessibility => "permission-accessibility-drag",
            Permission::Microphone => "permission-microphone-drag",
            Permission::SpeechRecognition => "permission-speech-recognition-drag",
            Permission::Notifications => "permission-notifications-drag",
        }
    }

    /// The probe name of the button of its row.
    const fn button_id(self) -> &'static str {
        match self {
            Permission::ScreenRecording => "permission-screen-recording",
            Permission::Accessibility => "permission-accessibility",
            Permission::Microphone => "permission-microphone",
            Permission::SpeechRecognition => "permission-speech-recognition",
            Permission::Notifications => "permission-notifications",
        }
    }
}

/// How macOS stands towards Cursio about one of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Standing {
    Allowed,
    /// Switched off, or refused when it was asked (macOS does not say which of the two for the screen and the mouse).
    NotAllowed,
    /// macOS has not been asked yet: it asks the first time something needs it, or when the button does.
    NotAsked,
    /// What the system would not say (a run outside an app bundle, or an answer that has not come yet).
    Unknown,
    /// A profile or Screen Time of this Mac keeps the person from switching it on: nothing in System Settings changes that, and the page only lets the person look.
    Restricted,
    /// Allowed when this window last looked and off now: it was switched off while Cursio ran, and what depends on it has stopped.
    Revoked,
    /// This copy of Cursio is not one that macOS lets ask (only an app with a bundle may), so there is nothing to ask for and nothing in the pane to switch.
    Unsupported,
    /// Screen Recording is on in System Settings, and macOS gives it only to a copy of Cursio that is opened after it was allowed (`Behind::Reopen`): the one step is to reopen Cursio. It is no refusal, and
    /// never a yes for the copy that runs: nothing that stands on the leave is lit by it.
    Reopen,
}

impl Standing {
    /// The word of the status beside the button.
    pub(super) fn shown(self) -> &'static str {
        match self {
            Standing::Allowed => tr!("Allowed"),
            Standing::NotAllowed => tr!("Not allowed"),
            Standing::NotAsked => tr!("Not asked yet"),
            Standing::Unknown => tr!("Unknown"),
            Standing::Restricted => tr!("Restricted"),
            Standing::Revoked => tr!("Switched off"),
            Standing::Unsupported => tr!("Not available"),
            // The words that the list of the screen button of a Thread says for the same thing.
            Standing::Reopen => tr!("Reopen Cursio to use Screen Recording"),
        }
    }

    /// The same, as a script reads it from the page's line of the dump: one word with no blank in it, as the dump's other words are, never translated.
    pub(super) const fn word(self) -> &'static str {
        match self {
            Standing::Allowed => "allowed",
            Standing::NotAllowed => "not-allowed",
            Standing::NotAsked => "not-asked",
            Standing::Unknown => "not-known",
            Standing::Restricted => "restricted",
            Standing::Revoked => "revoked",
            Standing::Unsupported => "unsupported",
            Standing::Reopen => "reopen",
        }
    }
}

/// What the button that opens a pane of System Settings says: the pages of this window that send a person there say it one way.
pub(super) fn open_system_settings() -> &'static str {
    tr!("Open System Settings")
}

/// The button of a row, where a button helps, and none where it does not: a thing that is allowed has nothing to open, and the banners that were never asked are asked by the first banner,
/// so there is nothing in the pane yet. Where macOS has the thing not allowed (or the screen and the mouse not asked yet), the press asks it and opens the pane of System Settings, and the
/// button is the one that asks to be pressed; where the system would not say, the button only opens the pane, to look, and is quiet. The microphone that was never asked has the system's own
/// question, `Allow...`.
pub(super) fn button_of(which: Permission, standing: Standing) -> Option<(&'static str, Kind)> {
    let pane = open_system_settings();
    match (which, standing) {
        // Nothing to open for what is allowed, and nothing in any pane for what this copy of Cursio cannot ask for. Nor for the screen that is on and waits for Cursio to be opened again: there is nothing left to switch.
        (_, Standing::Allowed | Standing::Unsupported | Standing::Reopen) | (Permission::Notifications, Standing::NotAsked) => None,
        (Permission::Microphone | Permission::SpeechRecognition, Standing::NotAsked) => Some((tr!("Allow\u{2026}"), Kind::Secondary)),
        (_, Standing::Unknown | Standing::Restricted) => Some((pane, Kind::Quiet)),
        _ => Some((pane, Kind::Secondary)),
    }
}

/// What the system says of banners (`UNAuthorizationStatus`: 0 not asked, 1 refused, 2 allowed, 3 provisional, 4 ephemeral), or nothing yet.
pub(super) fn banners_standing(status: Option<isize>) -> Standing {
    match status {
        Some(0) => Standing::NotAsked,
        Some(1) => Standing::NotAllowed,
        Some(2..=4) => Standing::Allowed,
        _ => Standing::Unknown,
    }
}

/// What the page asks the Mac. The real one reads the system; a test puts `Fake` in its place, so that nothing is asked of macOS and no picture is taken.
pub(super) trait System {
    /// Whether macOS has let Cursio see the screen and work the mouse and the keyboard.
    fn screen(&self) -> crate::screen::Access;
    /// What stands behind a no of macOS to Screen Recording, as far as what is kept says it (`screen::no_kept`): nothing is asked and nothing is waited for, so the window's thread may read it. `Looking`
    /// where nothing is kept yet, and the look is to be made (`look_behind_the_no`). A system that says no to no program (a PC) has the plain refusal.
    fn behind_the_no(&self) -> Behind {
        Behind::Refused
    }
    /// The look that tells it, to be made off the window's thread: a new program of the same code is started and waited for (`screen::no_told`).
    fn look_behind_the_no(&self) -> Box<dyn FnOnce() -> Behind + Send> {
        Box::new(|| Behind::Refused)
    }
    /// What was kept of what the new program said is not trusted any more: the window came back to the front, and the person may have been in System Settings (`screen::forget_leave`).
    fn forget_behind_the_no(&self) {}
    /// The microphone and speech recognition: what Dictation says of its leave.
    fn microphone(&self) -> speech::Access;
    /// The same, each of the two by itself (`speech::standing`): which of them is off says which pane of System Settings to open.
    fn voice(&self) -> speech::Standing;
    /// Where a test of the voice would be recognized (`speech::path`): a read, with no microphone opened and no question put.
    fn path(&self, language: &str, on_device: bool) -> speech::Path;
    /// The name of the input that the Mac listens to, where it says (`speech::input_name`).
    fn input_name(&self) -> Option<String>;
    /// Whether a microphone of this program is open already (Dictation, a conversation: `speech::listening`): the test of the voice opens no second one.
    fn mic_busy(&self) -> bool;
    /// Has macOS put its own questions about the microphone and the speech recognition (`speech::ask`): the answer comes to `sink`.
    fn ask_voice(&mut self, sink: speech::Sink);
    /// Opens the microphone for the test of Dictation (`speech::listen`): what it hears comes to `sink`.
    fn listen(&mut self, settings: &speech::Settings, sink: speech::Sink) -> Result<Box<dyn speech::Ear>, String>;
    /// What the system said of banners (see `banners_standing`), when it has said.
    fn banners(&mut self) -> Option<isize>;
    /// Has macOS ask for one thing (its own question, the first time).
    fn ask(&mut self, need: Need);
    /// Opens an address: a pane of System Settings. Whether the system took it: a pane that this macOS has not is no pane, and `open_pane` then opens System Settings itself.
    fn open(&mut self, address: &str, cx: &gpui_kit::App) -> bool;
    /// Whether a Focus of the Mac is on, as the Mac says it to a program that was allowed to see it: read without the question that the first tone of a run asks, so that no card of the
    /// system comes of a page that looks. None where the Mac does not say (the question was never put, or was refused, or this is not a Mac).
    fn focus(&self) -> Option<bool> {
        None
    }
    /// Whether an answer that is not there yet will be there in a moment, so that the page looks again.
    fn answers_later(&self) -> bool {
        false
    }
    /// The app that this program is part of, as the folder that the list of an app in System Settings takes: none for a program that does not run from an app (`permissions_drag::bundle_of`).
    fn bundle(&self) -> Option<PathBuf> {
        None
    }
    /// Starts the system's drag of that app out of the window, from the press that is being handled; whether it began.
    fn drag_out(&mut self, _bundle: &Path, _window: &Window) -> bool {
        false
    }
    /// The pane where what a test of the voice lacks for `language` is mended, where there is one (a PC says it: the language that Windows has no recognizer for is added in its own settings).
    fn door(&self, _language: &str, _on_device: bool) -> Option<Door> {
        None
    }
}

/// Where a thing that the voice lacks is mended, as the card of the test offers it: what the button says (the English of it, which the card asks the table for) and the pane that it opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Door {
    pub(super) label: &'static str,
    pub(super) pane: &'static str,
}

/// The system that a window asks: this PC's own Windows on Windows, which hears with the recognizers that Windows lists (`pc_voice`), and the Mac's everywhere else. A test of the window is the
/// Mac's on every system, and puts `Fake` in the place of it where it wants to know what would be asked.
pub(super) fn this_system() -> Box<dyn System> {
    #[cfg(windows)]
    {
        if !cfg!(test) {
            return Box::new(super::pc_voice::Pc::system());
        }
    }
    Box::new(Mac)
}

/// Hands the address of a pane of the system's settings to the system, or only notes it for a run that a script drives; a test never opens one (the test that wants to know what would be opened
/// puts `Fake` in the place of the system). Whether the system took it.
pub(super) fn open_address(address: &str, cx: &gpui_kit::App) -> bool {
    if cfg!(test) {
        return true;
    }
    crate::links::open_told(address, cx)
}

/// Hands one address of the system's settings to the system and says whether the system took it. System Settings itself (`SETTINGS_ROOT`) is the one address here that the generic door
/// (`links::open_told`) turns away, for `links::is_address` wants something after the colon of a scheme: the rule of that door stays as it is for every other address, and this one goes the way of
/// `links::open`, which a script only notes and a test's platform only keeps. Whether the system took it is not asked of that one: nothing follows it. Unlike `open_address` a test's platform keeps
/// the address, so that the doors of a call, which `open_system_pane` serves, show what they opened; a test that wants the system to say no says so (`pretend_panes_not_taken`, on a Mac only: a PC has
/// no pane to fall back from).
fn hand_over(address: &str, cx: &gpui_kit::App) -> bool {
    #[cfg(all(test, target_os = "macos"))]
    {
        HANDED.with(|handed| handed.borrow_mut().push(address.to_string()));
        if NOT_TAKEN.with(|not_taken| not_taken.borrow().iter().any(|refused| refused == address)) {
            return false;
        }
    }
    if address == SETTINGS_ROOT {
        crate::links::open(SETTINGS_ROOT, cx);
        return true;
    }
    crate::links::open_told(address, cx)
}

#[cfg(all(test, target_os = "macos"))]
std::thread_local! {
    /// What a test says the system does not take (for the thread of that test): the addresses that a macOS that has no such pane would say no to.
    static NOT_TAKEN: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    /// What the doors handed to the system since the test said what it does not take, in order (`hand_over`).
    static HANDED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// What a test said the system does not take is let go of when this is dropped, however the test ends: a thread of the test run may have another test after it.
#[cfg(all(test, target_os = "macos"))]
#[must_use]
pub(crate) struct PanesNotTaken;

#[cfg(all(test, target_os = "macos"))]
impl Drop for PanesNotTaken {
    fn drop(&mut self) {
        NOT_TAKEN.with(|not_taken| not_taken.borrow_mut().clear());
        HANDED.with(|handed| handed.borrow_mut().clear());
    }
}

/// A test says which addresses the system does not take, and forgets what was handed to it before. No addresses: it takes them all.
#[cfg(all(test, target_os = "macos"))]
pub(crate) fn pretend_panes_not_taken(addresses: &[&str]) -> PanesNotTaken {
    NOT_TAKEN.with(|not_taken| *not_taken.borrow_mut() = addresses.iter().map(|address| address.to_string()).collect());
    HANDED.with(|handed| handed.borrow_mut().clear());
    PanesNotTaken
}

/// The addresses that were handed to the system since the test last said what it does not take (`pretend_panes_not_taken`), in order.
#[cfg(all(test, target_os = "macos"))]
pub(crate) fn panes_handed() -> Vec<String> {
    HANDED.with(|handed| handed.borrow().clone())
}

/// What every door into a pane of System Settings does when the system will not open the pane (the panes are named otherwise from one macOS to the next): it opens System Settings itself, once, so
/// that a press never ends in nothing, and where that is not taken either it is over after the two. A pane that opens is followed by nothing, and nothing here asks macOS for anything, so a
/// refusal is never a second question. Only a pane of macOS has System Settings to fall back to: any other address (a page of the Settings of Windows) is opened as it always was, once. Whether
/// the system took the pane or, failing that, System Settings itself. `open` is how the one who calls hands an address over.
pub(super) fn open_pane_with(pane: &str, mut open: impl FnMut(&str) -> bool) -> bool {
    open(pane) || (pane != SETTINGS_ROOT && pane.starts_with(SETTINGS_ROOT) && open(SETTINGS_ROOT))
}

/// The way into a pane of System Settings for the doors that are not a Settings page's own: the strip of a spoken conversation (`Allow in System Settings` and the like) and its gear, which open
/// the pane that mends what the call lacks or where the input is chosen. They hand the pane over as the generic door does, and take the step that the rows of the page take where the system says no
/// (`open_pane_with`). Whether the system took the pane or System Settings itself.
pub(crate) fn open_system_pane(pane: &str, cx: &gpui_kit::App) -> bool {
    open_pane_with(pane, |address| hand_over(address, cx))
}

/// The Mac itself.
pub(super) struct Mac;

impl System for Mac {
    fn screen(&self) -> crate::screen::Access {
        crate::screen::access()
    }
    #[cfg(any(not(windows), test))]
    fn behind_the_no(&self) -> Behind {
        crate::screen::no_kept().map_or(Behind::Looking, |leave| Behind::of(&leave))
    }
    #[cfg(any(not(windows), test))]
    fn look_behind_the_no(&self) -> Box<dyn FnOnce() -> Behind + Send> {
        Box::new(|| Behind::of(&crate::screen::no_told()))
    }
    #[cfg(any(not(windows), test))]
    fn forget_behind_the_no(&self) {
        crate::screen::forget_leave();
    }
    fn microphone(&self) -> speech::Access {
        speech::access()
    }
    fn voice(&self) -> speech::Standing {
        speech::standing()
    }
    fn path(&self, language: &str, on_device: bool) -> speech::Path {
        speech::path(language, on_device)
    }
    fn input_name(&self) -> Option<String> {
        speech::input_name()
    }
    fn mic_busy(&self) -> bool {
        speech::listening() > 0
    }
    fn ask_voice(&mut self, sink: speech::Sink) {
        speech::ask(sink);
    }
    fn listen(&mut self, settings: &speech::Settings, sink: speech::Sink) -> Result<Box<dyn speech::Ear>, String> {
        speech::listen(settings, sink)
    }
    fn banners(&mut self) -> Option<isize> {
        #[cfg(target_os = "macos")]
        {
            // The answer that is there is the one of the last time: the system is asked again for the next look.
            let said = crate::macos::banner_status();
            crate::macos::ask_banner_status();
            said
        }
        #[cfg(not(target_os = "macos"))]
        None
    }
    fn ask(&mut self, need: Need) {
        crate::screen::ask_for(need);
    }
    fn open(&mut self, address: &str, cx: &gpui_kit::App) -> bool {
        // System Settings itself, which `open_pane` falls back to, goes the way that `hand_over` says: the generic door turns it away and keeps its rule for every other address.
        if address == SETTINGS_ROOT {
            return hand_over(address, cx);
        }
        // A test never opens System Settings: the test that wants to know what would be opened puts `Fake` in the place of the Mac. A run that a script drives opens nothing either:
        // `links` only notes the address for the script.
        open_address(address, cx)
    }
    fn focus(&self) -> Option<bool> {
        #[cfg(target_os = "macos")]
        {
            crate::macos::focus_status()
        }
        #[cfg(not(target_os = "macos"))]
        None
    }
    fn answers_later(&self) -> bool {
        cfg!(all(target_os = "macos", not(feature = "offscreen")))
    }
    fn bundle(&self) -> Option<PathBuf> {
        // Asked once: the app a program runs from does not change while it runs.
        static BUNDLE: std::sync::OnceLock<Option<PathBuf>> = std::sync::OnceLock::new();
        BUNDLE.get_or_init(|| std::env::current_exe().ok().and_then(|exe| super::permissions_drag::bundle_of(&exe))).clone()
    }
    fn drag_out(&mut self, bundle: &Path, window: &Window) -> bool {
        // As `open` does, a test and a run that a script drives never start the system's drag.
        !cfg!(test) && !cfg!(feature = "offscreen") && super::permissions_drag::start(bundle, window)
    }
}

/// What the system said at the last look, all of it, so that a frame draws what was read and not what the system says in the middle of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Standings {
    pub(super) screen: crate::screen::Access,
    /// What stands behind a no of macOS to Screen Recording: as far as a new program of the same code is told (`screen_behind`). Read only where the system said no, and no yes of the system is ever
    /// taken back by it.
    pub(super) behind: Behind,
    /// The microphone and the speech recognition, each by itself, and whether this copy of Cursio is one that macOS lets ask for them at all (`speech::standing`).
    pub(super) voice: speech::Standing,
    pub(super) banners: Option<isize>,
    /// What this window has seen allowed at any look: a thing that is off now and was allowed then was switched off while Cursio ran, and the page says so (`Standing::Revoked`).
    pub(super) was: Vec<Permission>,
}

impl Standings {
    /// Before the page has looked: nothing is allowed and nothing is known, and the page is never drawn so.
    pub(super) fn unread() -> Standings {
        Standings {
            screen: crate::screen::Access::default(),
            behind: Behind::Looking,
            voice: speech::Standing { microphone: speech::Grant::NotAsked, speech: speech::Grant::NotAsked, can_ask: true },
            banners: None,
            was: Vec::new(),
        }
    }

    pub(super) fn read(system: &mut dyn System) -> Standings {
        let screen = system.screen();
        // What stands behind a no is asked only of a no: where the system says yes to this copy there is nothing behind it.
        let behind = if screen.recording { Behind::Looking } else { system.behind_the_no() };
        let mut now = Standings { screen, behind, voice: system.voice(), banners: system.banners(), was: Vec::new() };
        now.remember();
        now
    }

    /// The same look, with what the looks before it saw allowed kept.
    pub(super) fn after(mut self, before: &Standings) -> Standings {
        self.was = before.was.clone();
        self.remember();
        self
    }

    /// Notes what is allowed now.
    pub(super) fn remember(&mut self) {
        for which in Permission::ALL {
            if self.said(which) == Standing::Allowed && !self.was.contains(&which) {
                self.was.push(which);
            }
        }
    }

    /// How macOS stands towards one thing, as it says it now.
    fn said(&self, which: Permission) -> Standing {
        let yes_no = |yes: bool| if yes { Standing::Allowed } else { Standing::NotAllowed };
        let grant = |grant: speech::Grant| match grant {
            speech::Grant::Given => Standing::Allowed,
            speech::Grant::NotAsked => Standing::NotAsked,
            speech::Grant::Refused => Standing::NotAllowed,
            speech::Grant::Restricted => Standing::Restricted,
        };
        match which {
            Permission::ScreenRecording => yes_no(self.screen.recording),
            Permission::Accessibility => yes_no(self.screen.accessibility),
            // Only an app with a bundle may ask for the microphone, the recognizer and banners: a copy that runs from a build folder cannot, and the page says so rather than offer a button that would do nothing.
            Permission::Microphone | Permission::SpeechRecognition | Permission::Notifications if !self.voice.can_ask => Standing::Unsupported,
            Permission::Microphone => grant(self.voice.microphone),
            Permission::SpeechRecognition => grant(self.voice.speech),
            Permission::Notifications => banners_standing(self.banners),
        }
    }

    /// How macOS stands towards one thing: what it says now, and where that is a no for a thing that this window saw allowed, that it was switched off. A no to the screen that a new program of the same
    /// code is let for waits for Cursio to be opened again (whether or not this window saw the screen allowed before), and a no that could not be looked into is not told as one. A yes is never
    /// changed by what stands behind a no, and the mouse and the keyboard are no part of it.
    pub(super) fn of(&self, which: Permission) -> Standing {
        match (which, self.said(which)) {
            (Permission::ScreenRecording, Standing::NotAllowed) if self.behind == Behind::Reopen => Standing::Reopen,
            (Permission::ScreenRecording, Standing::NotAllowed) if self.behind == Behind::Unchecked => Standing::Unknown,
            (_, Standing::NotAllowed) if self.was.contains(&which) => Standing::Revoked,
            (_, standing) => standing,
        }
    }

    /// The pane to open for the voice: the one of Speech Recognition when that is what is off, and the microphone's otherwise.
    pub(super) fn pane_for_voice(voice: &speech::Standing) -> &'static str {
        match voice.speech {
            speech::Grant::Refused | speech::Grant::Restricted => SPEECH_PANE,
            _ => MICROPHONE_PANE,
        }
    }

    /// The pane that the button of a permission opens.
    pub(super) fn pane(&self, which: Permission) -> &'static str {
        match which {
            Permission::ScreenRecording => Need::Recording.pane_address(),
            Permission::Accessibility => Need::Accessibility.pane_address(),
            Permission::Microphone => MICROPHONE_PANE,
            Permission::SpeechRecognition => SPEECH_PANE,
            Permission::Notifications => NOTIFICATIONS_PANE,
        }
    }

    /// The line of the page in the dump that scripts read: each permission by its word (not the translated title) and how macOS stands.
    pub(super) fn line(&self) -> String {
        let said: Vec<String> = Permission::ALL.iter().map(|which| format!("{} {}", which.word(), self.of(*which).word())).collect();
        format!("  permissions: {}\n", said.join("; "))
    }
}

impl SettingsView {
    /// The four rows, one for each thing that Cursio asks macOS for, in one card, and under them the setup of the capture of the window in front (`permissions_capture`).
    pub(super) fn permissions_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let mut rows: Vec<_> = Permission::ALL.iter().map(|which| self.permission_row(*which, cx)).collect();
        let status = div().flex_none().text_size(px(12.0)).text_color(self.theme.text_dim).child(self.screen_doctor.summary());
        let again = named(widgets::button("screen-doctor-refresh", tr!("Check again"), widgets::Kind::Quiet, self.theme)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.refresh_screen_doctor(cx))),
            || "screen-doctor-refresh".to_owned());
        let header = div().flex().items_center().gap(px(controls::MD)).child(status).child(again);
        rows.push(self.calm_drawn(tr!("Screen"), None, "screen doctor permissions", header));
        rows.extend(self.screen_doctor_rows());
        let mut items = self.calm_group(calm::Group::untitled(), rows);
        items.extend(self.capture_items(cx));
        items
    }

    /// One row: the name macOS gives it, what works because of it in one line that is drawn under the name, and at the right how macOS stands and, where it helps, the button of the row.
    fn permission_row(&self, which: Permission, cx: &mut Context<Self>) -> Item {
        let theme = self.theme;
        let control = self.standing_and_button(which, which.button_id(), cx);
        // The icon of Cursio to drag into the list of System Settings stands left of the word that says how macOS stands, for the two whose lists take an app (`permissions_drag`); its own tip says where it goes.
        let drag = self.drag_icon(which, cx);
        let works = which.works().to_string();
        let control = match drag {
            Some(icon) => div().flex_none().flex().items_center().gap(px(controls::MD)).child(icon).child(control),
            None => control,
        };
        // A thing that cannot be had says why in the place of what it is for: a profile of this Mac keeps it off, or this copy of Cursio is not one that macOS lets ask.
        let detail = match self.permissions.of(which) {
            Standing::Restricted => Some((tr!("A profile or Screen Time keeps it off").to_string(), theme.warn)),
            Standing::Unsupported => Some((tr!("macOS lets only Cursio.app ask: this copy does not run from it").to_string(), theme.text_dim)),
            _ => Some((works, theme.text_dim)),
        };
        // The line is drawn for every row, as a person reads why a thing is asked for before deciding on it: what it is for, or why it cannot be had.
        self.calm_drawn(which.title(), detail, which.search_words(), control)
    }

    /// How macOS stands for one thing, in a word, and the button that goes with it where one helps. `id` names the two for a script (`ID-standing`, `ID-open`) and is the button's own:
    /// the row of the permission and the step of the capture that needs it are two places for the one answer, and a press on either does the same.
    pub(super) fn standing_and_button(&self, which: Permission, id: &'static str, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let standing = self.permissions.of(which);
        let tone = match standing {
            Standing::Allowed => theme.ok,
            Standing::NotAllowed | Standing::Revoked | Standing::Restricted | Standing::Reopen => theme.warn,
            Standing::NotAsked | Standing::Unknown | Standing::Unsupported => theme.text_dim,
        };
        let status = named(div().flex_none().text_size(px(12.0)).text_color(tone).child(standing.shown()), move || format!("{id}-standing"));
        let button = button_of(which, standing).map(|(label, kind)| {
            named(
                widgets::button(id, label, kind, theme).on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.permission_pressed(which, cx))),
                move || format!("{id}-open"),
            )
        });
        div().flex_none().flex().items_center().gap(px(controls::MD)).child(status).children(button)
    }

    /// What a press on the button of a row does, and no more: asks macOS for what the button is for, and opens the pane of System Settings where it is switched on. macOS shows its own
    /// question the first time and says nothing to a second ask, so the screen and the mouse are asked once while this window lives, and a press after that only opens the pane. The voice
    /// that was never asked is the system's own question, which the window asks (`SettingsEvent::AllowVoice`, as the Dictation page's button does) and no pane is opened, for there is nothing in
    /// the pane to switch yet. What was refused, restricted or switched off is opened and never asked again.
    pub(super) fn permission_pressed(&mut self, which: Permission, cx: &mut Context<Self>) {
        let standing = self.permissions.of(which);
        let pane = self.permissions.pane(which);
        match which {
            Permission::ScreenRecording | Permission::Accessibility => {
                let need = if which == Permission::ScreenRecording { Need::Recording } else { Need::Accessibility };
                if standing != Standing::Allowed && !self.permissions_asked.contains(&which) {
                    self.permissions_asked.push(which);
                    self.permissions_system.ask(need);
                }
                self.open_pane(pane, cx);
            }
            Permission::Microphone | Permission::SpeechRecognition if standing == Standing::NotAsked => cx.emit(SettingsEvent::AllowVoice),
            Permission::Microphone | Permission::SpeechRecognition | Permission::Notifications => self.open_pane(pane, cx),
        }
        self.read_permissions(cx);
    }

    /// Opens a pane of System Settings and, where this macOS has no such pane (the panes are named otherwise from one macOS to the next), System Settings itself, so that a press never ends in nothing
    /// (`open_pane_with`, which the strip of a call and its gear take too). The Tools page's button goes through here as well.
    pub(super) fn open_pane(&mut self, pane: &str, cx: &mut Context<Self>) {
        open_pane_with(pane, |address| self.permissions_system.open(address, cx));
    }

    /// What macOS has let Cursio do is read again: when the page opens, when the window comes back to the front (the person was in System Settings, switching it on),
    /// after a press, and when the system has answered about banners. Only this page looks, and only while it is the page: what is not drawn is not looked into.
    pub(super) fn read_permissions(&mut self, cx: &mut Context<Self>) {
        // The page `Notifications` tells when macOS has refused banners (`banners_refused_row`) and looks at nothing else of the Mac.
        if self.page == Page::Notifications {
            self.read_banners(cx);
            return;
        }
        if self.page != Page::Permissions {
            return;
        }
        self.refresh_screen_doctor(cx);
        self.read_permissions_once(cx);
        // The system answers about banners a moment after it is asked: the page looks again when it has had time to.
        if self.permissions.banners.is_none() && self.permissions_system.answers_later() {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(400)).await;
                let _ = this.update(cx, |this, cx| this.read_permissions_once(cx));
            })
            .detach();
        }
    }

    fn read_permissions_once(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::Permissions {
            return;
        }
        let now = Standings::read(&mut *self.permissions_system).after(&self.permissions);
        if now != self.permissions {
            self.permissions = now;
            cx.notify();
        }
        // The system says no to the screen and nothing is told of why: a new program of the same code is asked, off this thread, and the page says what it found when it is told.
        if self.permissions.behind.is_to_ask(self.permissions.screen.recording) {
            self.look_behind_the_no(cx);
        }
    }

    /// What macOS says of banners, read again for the page `Notifications` and for nothing else: as the page of the permissions looks, and again a moment later where the system answers late.
    fn read_banners(&mut self, cx: &mut Context<Self>) {
        // The page is looked at again (it was opened, or the window came back to the front): what a press on Play was told is of the look before.
        self.events.told = None;
        self.read_banners_once(cx);
        if self.permissions.banners.is_none() && self.permissions_system.answers_later() {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(400)).await;
                let _ = this.update(cx, |this, cx| this.read_banners_once(cx));
            })
            .detach();
        }
    }

    fn read_banners_once(&mut self, cx: &mut Context<Self>) {
        if self.page != Page::Notifications {
            return;
        }
        let now = self.permissions_system.banners();
        if now != self.permissions.banners {
            self.permissions.banners = now;
            self.permissions.remember();
            cx.notify();
        }
        // The events card tells which ways a Focus holds back: what the Mac says of a Focus is read here, as the banners are, and never with the question that the first tone of a run asks.
        let focus = self.permissions_system.focus();
        if focus != self.events.focus {
            self.events.focus = focus;
            cx.notify();
        }
    }

    /// Whether macOS has refused banners: what it says when it was asked and the person said no, or switched them off in System Settings. Not while they are allowed, never asked or not known.
    fn banners_are_refused(&self) -> bool {
        matches!(self.permissions.of(Permission::Notifications), Standing::NotAllowed | Standing::Revoked)
    }

    /// The line of the page `Notifications` that says macOS has refused banners, and has the button to the pane where they are switched on: the row of the page of the permissions (`permission_row`), with
    /// the same name, the same words and the same button, and none while banners are not refused. The switch of banners says yes either way; this is where a person learns why nothing is shown.
    pub(super) fn banners_refused_row(&self, cx: &mut Context<Self>) -> Option<Item> {
        self.banners_are_refused().then(|| self.permission_row(Permission::Notifications, cx))
    }

    /// The row of the table of the search that goes with that line, where the line stands.
    pub(super) fn banners_refused_searchable(&self) -> Option<(&'static str, String, &'static str, Option<&'static str>)> {
        let which = Permission::Notifications;
        self.banners_are_refused().then(|| (which.title(), which.works().to_string(), which.search_words(), None))
    }

    /// What a search looks through on this page: the four rows, and the three of the capture of the window in front.
    pub(super) fn permissions_searchable(&self) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        if mac_only::windows_here() {
            return Vec::new();
        }
        let mut rows: Vec<_> = Permission::ALL.iter().map(|which| (which.title(), which.works().to_string(), which.search_words(), None)).collect();
        rows.extend(capture_searchable(self.config.capture.enabled));
        rows
    }

    /// The lines of the dump that scripts read, only while the page is open: how macOS stands, and how the capture of the window in front stands.
    pub(super) fn permissions_describe(&self) -> String {
        if self.page != Page::Permissions {
            return String::new();
        }
        format!("{}{}", self.permissions.line(), self.capture_line())
    }
}

#[cfg(test)]
use std::cell::RefCell;

/// What a test puts in the place of the Mac: what it says, and what was asked of it. The test keeps a handle (`Rc`) to read the record after the window has taken
/// the other end.
#[cfg(test)]
pub(super) struct Fake {
    pub(super) screen: crate::screen::Access,
    pub(super) microphone: speech::Access,
    pub(super) banners: Option<isize>,
    pub(super) asked: Vec<Need>,
    pub(super) opened: Vec<String>,
    /// How many times the page looked: a page that is not open looks at nothing.
    pub(super) looked: std::cell::Cell<usize>,
    /// The app that the program says it is part of (none, as a test binary is), and the apps whose drag was asked for.
    pub(super) bundle: Option<PathBuf>,
    pub(super) dragged: Vec<PathBuf>,
    /// What the Mac says of a Focus (none: it does not say), and how many times a page asked.
    pub(super) focus: Option<bool>,
    pub(super) focus_looked: std::cell::Cell<usize>,
    /// What the Mac says of the microphone and the speech recognition each by itself (none: what `microphone` says, with a refusal laid to the microphone).
    pub(super) voice: Option<speech::Standing>,
    /// Where the voice would be recognized, and for which language and place of the voice that was asked.
    pub(super) path: speech::Path,
    pub(super) paths_asked: Vec<(String, bool)>,
    /// The input that the Mac says it listens to.
    pub(super) input: Option<String>,
    /// Whether another part of the program has a microphone open.
    pub(super) busy: bool,
    /// How many microphones were opened, and what the last ones were told to hear in (the language and whether the voice stays on the Mac).
    pub(super) listened: usize,
    pub(super) listened_in: Vec<(String, bool)>,
    /// How many times the Mac was asked for its own questions about the voice.
    pub(super) voice_asked: usize,
    /// What the next microphone says instead of opening: an error.
    pub(super) listen_error: Option<String>,
    /// The channels that the page gave, in the order it gave them, so that a test can say into them what a microphone or a recognizer would.
    pub(super) sinks: Vec<speech::Sink>,
    /// How many times the microphones that were opened were told to stop, and to let go.
    pub(super) stops: Rc<std::cell::Cell<usize>>,
    pub(super) cancels: Rc<std::cell::Cell<usize>>,
    /// The addresses that this Mac does not take: it says no when it is asked to open one, as a macOS that has no such pane does.
    pub(super) refuses: Vec<String>,
    /// What a new program of the same code is told where the system says no to the screen: a plain refusal while a test says nothing. What a look found is kept as `screen::leave` keeps it (`kept`),
    /// and how many looks were made is `looks`.
    pub(super) behind: Behind,
    pub(super) kept: std::sync::Arc<std::sync::Mutex<Kept>>,
    pub(super) looks: usize,
}

/// What the look at the new program kept, as `screen::leave` keeps it: the answer, and how many times it was forgotten, which a look that began before a forgetting is told by and does not keep what it found.
#[cfg(test)]
#[derive(Default)]
pub(super) struct Kept {
    pub(super) told: Option<Behind>,
    pub(super) forgotten: usize,
}

/// A microphone that is no microphone: it counts what it is told.
#[cfg(test)]
pub(super) struct FakeEar {
    stops: Rc<std::cell::Cell<usize>>,
    cancels: Rc<std::cell::Cell<usize>>,
}

#[cfg(test)]
impl speech::Ear for FakeEar {
    fn stop(&self) {
        self.stops.set(self.stops.get() + 1);
    }
    fn cancel(&self) {
        self.cancels.set(self.cancels.get() + 1);
    }
}

#[cfg(test)]
impl Fake {
    pub(super) fn saying(screen: crate::screen::Access, microphone: speech::Access, banners: Option<isize>) -> Rc<RefCell<Fake>> {
        Rc::new(RefCell::new(Fake {
            screen,
            microphone,
            banners,
            asked: Vec::new(),
            opened: Vec::new(),
            looked: std::cell::Cell::new(0),
            bundle: None,
            dragged: Vec::new(),
            focus: None,
            focus_looked: std::cell::Cell::new(0),
            voice: None,
            path: speech::Path::OnThisMac,
            paths_asked: Vec::new(),
            input: None,
            busy: false,
            listened: 0,
            listened_in: Vec::new(),
            voice_asked: 0,
            listen_error: None,
            sinks: Vec::new(),
            stops: Rc::new(std::cell::Cell::new(0)),
            cancels: Rc::new(std::cell::Cell::new(0)),
            refuses: Vec::new(),
            behind: Behind::Refused,
            kept: std::sync::Arc::default(),
            looks: 0,
        }))
    }
}

#[cfg(test)]
impl System for Rc<RefCell<Fake>> {
    fn screen(&self) -> crate::screen::Access {
        let fake = self.borrow();
        fake.looked.set(fake.looked.get() + 1);
        fake.screen
    }
    fn behind_the_no(&self) -> Behind {
        self.borrow().kept.lock().unwrap().told.unwrap_or(Behind::Looking)
    }
    fn look_behind_the_no(&self) -> Box<dyn FnOnce() -> Behind + Send> {
        let mut fake = self.borrow_mut();
        fake.looks += 1;
        let (kept, told) = (fake.kept.clone(), fake.behind);
        let began = kept.lock().unwrap().forgotten;
        Box::new(move || {
            let mut kept = kept.lock().unwrap();
            if kept.forgotten == began {
                kept.told = Some(told);
            }
            told
        })
    }
    fn forget_behind_the_no(&self) {
        let fake = self.borrow();
        let mut kept = fake.kept.lock().unwrap();
        kept.told = None;
        kept.forgotten += 1;
    }
    fn microphone(&self) -> speech::Access {
        self.borrow().microphone.clone()
    }
    fn voice(&self) -> speech::Standing {
        let fake = self.borrow();
        fake.voice.unwrap_or(match &fake.microphone {
            speech::Access::Ready => speech::Standing::GIVEN,
            speech::Access::Undecided => speech::Standing { microphone: speech::Grant::NotAsked, speech: speech::Grant::NotAsked, can_ask: true },
            speech::Access::Refused(why) if why.starts_with("Speech") => speech::Standing { speech: speech::Grant::Refused, ..speech::Standing::GIVEN },
            speech::Access::Refused(_) => speech::Standing { microphone: speech::Grant::Refused, ..speech::Standing::GIVEN },
        })
    }
    fn path(&self, language: &str, on_device: bool) -> speech::Path {
        let mut fake = self.borrow_mut();
        fake.paths_asked.push((language.to_string(), on_device));
        fake.path.clone()
    }
    fn input_name(&self) -> Option<String> {
        self.borrow().input.clone()
    }
    fn mic_busy(&self) -> bool {
        self.borrow().busy
    }
    fn ask_voice(&mut self, sink: speech::Sink) {
        let mut fake = self.borrow_mut();
        fake.voice_asked += 1;
        fake.sinks.push(sink);
    }
    fn listen(&mut self, settings: &speech::Settings, sink: speech::Sink) -> Result<Box<dyn speech::Ear>, String> {
        let mut fake = self.borrow_mut();
        fake.listened += 1;
        #[cfg(target_os = "macos")]
        fake.listened_in.push((settings.language.clone(), settings.on_device));
        #[cfg(not(target_os = "macos"))]
        let _ = settings;
        if let Some(why) = fake.listen_error.clone() {
            return Err(why);
        }
        fake.sinks.push(sink);
        Ok(Box::new(FakeEar { stops: fake.stops.clone(), cancels: fake.cancels.clone() }))
    }
    fn banners(&mut self) -> Option<isize> {
        self.borrow().banners
    }
    fn focus(&self) -> Option<bool> {
        let fake = self.borrow();
        fake.focus_looked.set(fake.focus_looked.get() + 1);
        fake.focus
    }
    fn ask(&mut self, need: Need) {
        self.borrow_mut().asked.push(need);
    }
    fn open(&mut self, address: &str, _: &gpui_kit::App) -> bool {
        let mut fake = self.borrow_mut();
        fake.opened.push(address.to_string());
        !fake.refuses.iter().any(|refused| refused == address)
    }
    fn bundle(&self) -> Option<PathBuf> {
        self.borrow().bundle.clone()
    }
    fn drag_out(&mut self, bundle: &Path, _: &Window) -> bool {
        self.borrow_mut().dragged.push(bundle.to_path_buf());
        true
    }
}
