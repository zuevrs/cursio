//! What the list of the screen button has to offer, and what it says where it has less than it should (`screen_choose`).
//!
//! The list is made on the window's thread at every press of the button, so it waits for nothing. It reads the one answer of macOS that costs no wait (`screen::access`: the question that
//! `cursio screen check` asks, which shows the person nothing) and asks the system for its windows once. It never asks the eyes for a leave (`Eyes::leave`, `Eyes::may_record`): the Mac's
//! answer starts a program, reads how the app is signed and lists the windows again, which can take most of a second, and it is asked where a picture is made (`window_capture`), which tells
//! which reason stands behind a no in its own words. Nothing is kept from the press before: a person who went to allow the recording and came back finds the list as the system has it now.
//!
//! What macOS answered is one of three (`Permit`): the system says yes to this program, it says no, or it was not asked, as in an offscreen run and on a system that is not macOS, which say what is
//! allowed themselves. Only a no is said. It is said as what macOS answered and never as what System Settings shows, which Cursio cannot read, and the list still offers what it lists: a choice
//! only asks, the person's yes in the card is the one that starts a share, and a share that begins while macOS still says no is refused by the host in its own words and shows nothing. Where
//! macOS answered no and the copy that asked is not an app that stands in an Applications folder (a build that is tried beside the installed one, an app that was opened from a disk
//! image), one more line says where it runs from: macOS answers for the copy that asks, and which entry of System Settings belongs to which copy is not for this list to say. The other way to have
//! less is that the system gives no list of windows at all: the list says that, with what the system said, and offers the screens that the controller names.
//!
//! What the system says is read in `here`, the one place that asks `attach_window` for it, so that where the windows come from can change and the list stays as it is.

use super::*;
use crate::screen::Window as Seen;
#[cfg(any(not(windows), test))]
use crate::screen::Front;
#[cfg(test)]
use crate::screen::Leave;
#[cfg(any(not(windows), test))]
use crate::window_capture::{self, Eyes};
#[cfg(any(not(windows), test))]
use std::path::{Path, PathBuf};
#[cfg(test)]
use std::sync::atomic::{AtomicUsize, Ordering};

/// What macOS answered when it was asked whether Cursio may record the screen, as far as the list can say it without waiting: it is the passive answer, and says nothing of why a no stands.
/// Which reason stands behind a no (a copy that macOS has no entry for, a grant that waits for a restart, a program that cannot make pictures) is for `window_capture` to tell where a picture is made.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Permit {
    /// The system says yes to this program.
    Given,
    /// The system says no to this program.
    Denied,
    /// The system was not asked: an offscreen run and a system that is not macOS say what is allowed themselves, which is the yes of nobody and proves nothing about the copy that is installed. It
    /// is never read as `Given`. What such a run says is not allowed is `Denied`.
    Unasked,
}

/// The standing from what `screen::access` said and whether that was the system's own answer (`asked`).
fn permit_of(recording: bool, asked: bool) -> Permit {
    match (recording, asked) {
        (false, _) => Permit::Denied,
        (true, true) => Permit::Given,
        (true, false) => Permit::Unasked,
    }
}

/// What the system said when the list was asked for.
pub(super) struct Here {
    /// What macOS answered when it was asked whether Cursio may record the screen, without waiting for it.
    pub(super) permit: Permit,
    /// The windows that a person may pick from, front to back.
    pub(super) windows: Vec<Seen>,
    /// What the system said where it gave no list of windows at all: none where it gave one, even an empty one.
    pub(super) unlisted: Option<String>,
    /// Where the copy that asks runs from, where that is no Applications folder (`place_outside`): read only where macOS said no, and none where the program cannot say where it is.
    pub(super) outside: Option<String>,
}

/// Asks the system what the list has to offer: what macOS answers without a wait, and its windows, listed once.
#[cfg(not(all(windows, not(test))))]
pub(super) fn here() -> Here {
    let permit = permit_of(crate::screen::access().recording, asked_the_system());
    let eyes = attach_window::eyes();
    let (windows, unlisted) = listed(&*eyes, attach_window::MOST_OFFERED);
    let outside = if permit == Permit::Denied { outside_applications() } else { None };
    Here { permit, windows, unlisted, outside }
}

/// A PC has no list of windows here (it has no capture of them) and no macOS to say no, so nothing is asked and nothing is refused: what it can show is the screens that its controller names.
#[cfg(all(windows, not(test)))]
pub(super) fn here() -> Here {
    Here { permit: permit_of(true, false), windows: Vec::new(), unlisted: None, outside: None }
}

/// Whether `screen::access` is the system's own answer: it is where the app asks macOS, and in a test, which says it by hand (`screen::pretend_access`) as the leave of `screen` reads it. An
/// offscreen run and a system that is not macOS say what is allowed themselves.
#[cfg(any(not(windows), test))]
fn asked_the_system() -> bool {
    cfg!(test) || crate::screen::leave::asks_the_system(crate::flavour::offscreen(), cfg!(target_os = "macos"))
}

/// The windows to pick from and, where the system gave no list at all, what it said. The system is asked once: `window_capture::choices` filters what a list holds, and it is given the list that was
/// asked for (`Listed`), so that no second question is put to learn why the list was empty.
#[cfg(any(not(windows), test))]
fn listed(eyes: &dyn Eyes, most: usize) -> (Vec<Seen>, Option<String>) {
    match eyes.windows() {
        Ok(all) => (window_capture::choices(&Listed(all), most), None),
        Err(why) => (Vec::new(), Some(why)),
    }
}

/// A list that was already asked for, as eyes: it gives the same list again and can do nothing else, since it may not record and makes no picture.
#[cfg(any(not(windows), test))]
struct Listed(Vec<Seen>);

#[cfg(any(not(windows), test))]
impl Eyes for Listed {
    fn may_record(&self) -> bool {
        false
    }

    fn front(&self) -> Option<Front> {
        None
    }

    fn windows(&self) -> Result<Vec<Seen>, String> {
        Ok(self.0.clone())
    }

    fn picture(&self, _: &Seen, _: &Path) -> Result<(), String> {
        Err(String::new())
    }
}

/// Where the copy that runs stands against the Applications folders of the person (`place_outside`).
#[cfg(all(not(windows), not(test)))]
fn outside_applications() -> Option<String> {
    let home = crate::procinfo::home().unwrap_or_else(crate::os_paths::home_dir);
    let folders = crate::mac_install::standing::application_folders(&home);
    place_outside(&std::env::current_exe().ok()?, &folders, &home)
}

#[cfg(test)]
thread_local! {
    /// Where a test says that the copy that asks runs from, where it is not the installed one; the thread is the test's own.
    static OUTSIDE_IN_TEST: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

/// A test says where the copy that asks runs from, where it is not the installed one, or takes that away (`OUTSIDE_IN_TEST`): the test binary stands in no app, so it would always be elsewhere.
#[cfg(test)]
pub(super) fn outside_in_test(place: Option<&str>) {
    OUTSIDE_IN_TEST.with(|cell| *cell.borrow_mut() = place.map(str::to_string));
}

#[cfg(test)]
fn outside_applications() -> Option<String> {
    OUTSIDE_IN_TEST.with(|cell| cell.borrow().clone())
}

/// What the system says in a test where it gives no list of windows.
#[cfg(test)]
pub(super) const NO_LIST: &str = "the system does not give the list of windows";

/// A screen whose system gives no list of windows: what a test stands in the place of the Mac's (`attach_window::eyes_in_test`) where the list is not given, which `window_capture::StandIn`
/// cannot be.
#[cfg(test)]
pub(super) struct NoList;

#[cfg(test)]
impl Eyes for NoList {
    fn may_record(&self) -> bool {
        true
    }

    fn front(&self) -> Option<Front> {
        None
    }

    fn windows(&self) -> Result<Vec<Seen>, String> {
        Err(NO_LIST.to_string())
    }

    fn picture(&self, _: &Seen, _: &Path) -> Result<(), String> {
        Err("no picture is made here".to_string())
    }
}

/// What `Counting` was asked: the lists of windows, the probes of the recording (`Eyes::may_record` and `Eyes::leave`, which the Mac answers by starting a program) and the pictures.
#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Asked {
    pub(super) windows: usize,
    pub(super) probes: usize,
    pub(super) pictures: usize,
}

/// Eyes that count what they are asked, over the eyes of a test: the list is to list the windows once and to ask for no leave, no probe and no picture, and a test says that by what was
/// asked after it.
#[cfg(test)]
pub(super) struct Counting {
    inside: Box<dyn Eyes>,
    windows: AtomicUsize,
    probes: AtomicUsize,
    pictures: AtomicUsize,
}

#[cfg(test)]
impl Counting {
    pub(super) fn of(inside: impl Eyes + 'static) -> Counting {
        Counting { inside: Box::new(inside), windows: AtomicUsize::new(0), probes: AtomicUsize::new(0), pictures: AtomicUsize::new(0) }
    }

    pub(super) fn asked(&self) -> Asked {
        Asked { windows: self.windows.load(Ordering::SeqCst), probes: self.probes.load(Ordering::SeqCst), pictures: self.pictures.load(Ordering::SeqCst) }
    }
}

#[cfg(test)]
impl Eyes for Counting {
    fn may_record(&self) -> bool {
        self.probes.fetch_add(1, Ordering::SeqCst);
        self.inside.may_record()
    }

    fn leave(&self) -> Leave {
        self.probes.fetch_add(1, Ordering::SeqCst);
        self.inside.leave()
    }

    fn front(&self) -> Option<Front> {
        self.inside.front()
    }

    fn windows(&self) -> Result<Vec<Seen>, String> {
        self.windows.fetch_add(1, Ordering::SeqCst);
        self.inside.windows()
    }

    fn picture(&self, window: &Seen, out: &Path) -> Result<(), String> {
        self.pictures.fetch_add(1, Ordering::SeqCst);
        self.inside.picture(window, out)
    }
}

/// Where the program at `exe` runs from, where that is not one of `folders` (the Applications folders of the person whose home is `home`): the app that holds the program
/// (`X.app/Contents/MacOS/program`), or the program itself where it is in no app, as a person reads the path. An app that stands directly in one of the folders is the installed one and has none.
/// Only where it stands is told, and never which copy macOS has an entry for: that is for the page of macOS permissions to show.
#[cfg(any(not(windows), test))]
fn place_outside(exe: &Path, folders: &[PathBuf], home: &Path) -> Option<String> {
    let app = bundle_of(exe);
    let stands_in = |folder: &Path| folders.iter().any(|known| known == folder || same_place(known, folder));
    if app.and_then(Path::parent).is_some_and(stands_in) {
        return None;
    }
    Some(super::newroom::shown_path(&app.unwrap_or(exe).display().to_string(), home.to_str()))
}

/// The app that the program at `exe` belongs to: `<X>.app/Contents/MacOS/<program>` is three folders deep in `<X>.app`. A path with no app there is none.
#[cfg(any(not(windows), test))]
fn bundle_of(exe: &Path) -> Option<&Path> {
    exe.ancestors().nth(3).filter(|app| app.extension().is_some_and(|extension| extension == "app"))
}

/// Whether two folders are one place, as a link to a folder is the folder it goes to: false where either is not there to be asked.
#[cfg(any(not(windows), test))]
fn same_place(one: &Path, other: &Path) -> bool {
    matches!((std::fs::canonicalize(one), std::fs::canonicalize(other)), (Ok(one), Ok(other)) if one == other)
}

/// One line that the list says where it has less than it should.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Line {
    /// A dimmed line that says how things stand, and what it says when it is pointed at.
    Says { name: &'static str, words: String, tip: Option<String> },
    /// The line that takes the person to the page of macOS permissions (`ChatEvent::OpenPermissions`), where the copy that runs shows how it stands.
    Permissions { name: &'static str, words: String },
}

/// The lines that come first in the list, in order: none where the system has said nothing to be said. Where macOS answered no, the line says so, says where the copy runs from where that is
/// not the installed app, and gives the way to the page of macOS permissions; where the system gave no list of windows, a line says that and what the system said. A yes, and a run that asked
/// nothing, say nothing.
pub(super) fn lines(here: &Here) -> Vec<Line> {
    let mut lines = Vec::new();
    if here.permit == Permit::Denied {
        let words = if here.outside.is_some() { tr!("macOS has not let this copy of Cursio record the screen") } else { tr!("macOS has not let Cursio record the screen") };
        let tip = tr!("Allow Screen Recording in Settings, macOS permissions, then open this list again");
        lines.push(Line::Says { name: "chat-screen-blind", words: words.to_string(), tip: Some(tip.to_string()) });
        if let Some(place) = &here.outside {
            lines.push(Line::Says {
                name: "chat-screen-copy",
                words: tr!("Cursio is not running from Applications").to_string(),
                tip: Some(tr_f!("This copy runs from {place}", place = place)),
            });
        }
        lines.push(Line::Permissions { name: "chat-screen-permissions", words: tr!("Open macOS permissions").to_string() });
    }
    if let Some(why) = &here.unlisted {
        let tip = tr_f!("Open this list again to try once more ({why})", why = why);
        lines.push(Line::Says { name: "chat-screen-unlisted", words: tr!("The windows could not be listed").to_string(), tip: Some(tip) });
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat_ui::attach_window::eyes_in_test;
    use crate::screen::Access;
    use crate::testkit::screen::pretend_access;
    use crate::window_capture::{StandIn, WithLeave};
    use std::sync::Arc;

    /// What a test says of the screen is taken back when the test ends, whatever the thread goes on to do.
    struct Reset;

    impl Drop for Reset {
        fn drop(&mut self) {
            eyes_in_test(None);
            outside_in_test(None);
            pretend_access(None);
        }
    }

    /// What macOS answers when it is asked, without a wait, whether Cursio may record the screen: the answer that the list reads (`screen::access`).
    fn macos_says(recording: bool) {
        pretend_access(Some(Access { recording, accessibility: true }));
    }

    fn here_with(permit: Permit, unlisted: Option<&str>, outside: Option<&str>) -> Here {
        Here { permit, windows: Vec::new(), unlisted: unlisted.map(str::to_string), outside: outside.map(str::to_string) }
    }

    fn names(lines: &[Line]) -> Vec<&'static str> {
        lines.iter().map(|line| match line {
            Line::Says { name, .. } | Line::Permissions { name, .. } => *name,
        }).collect()
    }

    fn tip_of<'a>(lines: &'a [Line], wanted: &str) -> Option<&'a str> {
        lines.iter().find_map(|line| match line {
            Line::Says { name, tip, .. } if *name == wanted => tip.as_deref(),
            _ => None,
        })
    }

    fn says_of<'a>(lines: &'a [Line], wanted: &str) -> &'a str {
        lines.iter().find_map(|line| match line {
            Line::Says { name, words, .. } if *name == wanted => Some(words.as_str()),
            _ => None,
        }).unwrap_or_else(|| panic!("no line {wanted}: {lines:?}"))
    }

    #[test]
    fn a_copy_that_stands_in_an_applications_folder_is_the_installed_one_and_any_other_is_told_by_where_it_runs_from() {
        let home = Path::new("/Users/me");
        let folders = [PathBuf::from("/Applications"), home.join("Applications")];
        let of = |exe: &str| place_outside(Path::new(exe), &folders, home);
        assert_eq!(of("/Applications/Cursio.app/Contents/MacOS/cursio"), None, "the app in Applications");
        assert_eq!(of("/Users/me/Applications/Cursio.app/Contents/MacOS/cursio"), None, "and the one in the person's own Applications");
        assert_eq!(
            of("/Users/me/work/cursio/target/r12/Cursio.app/Contents/MacOS/cursio").as_deref(),
            Some("~/work/cursio/target/r12/Cursio.app"),
            "an app that is tried beside the installed one is named by its app, with the home as ~"
        );
        assert_eq!(of("/Volumes/Cursio/Cursio.app/Contents/MacOS/cursio").as_deref(), Some("/Volumes/Cursio/Cursio.app"), "an app on a disk image");
        assert_eq!(of("/Applications/Utilities/Cursio.app/Contents/MacOS/cursio").as_deref(), Some("/Applications/Utilities/Cursio.app"), "only an app that stands directly in the folder is installed");
        assert_eq!(of("/Users/me/work/cursio/target/release/cursio").as_deref(), Some("~/work/cursio/target/release/cursio"), "a program that is in no app is named itself");
    }

    #[test]
    fn a_yes_and_a_run_that_asked_nothing_have_no_line_in_front() {
        for permit in [Permit::Given, Permit::Unasked] {
            assert!(lines(&here_with(permit, None, None)).is_empty(), "{permit:?}");
            // Where the recording is not refused the place of the copy is no matter: it is not read, and it would not be said.
            assert!(lines(&here_with(permit, None, Some("/Volumes/Cursio/Cursio.app"))).is_empty(), "{permit:?}");
        }
    }

    #[test]
    fn where_macos_said_no_the_list_says_so_and_has_the_way_to_the_page_and_names_the_copy_only_where_it_is_not_the_installed_one() {
        let installed = lines(&here_with(Permit::Denied, None, None));
        assert_eq!(names(&installed), ["chat-screen-blind", "chat-screen-permissions"], "{installed:?}");
        let elsewhere = lines(&here_with(Permit::Denied, None, Some("~/work/cursio/target/r12/Cursio.app")));
        assert_eq!(names(&elsewhere), ["chat-screen-blind", "chat-screen-copy", "chat-screen-permissions"], "{elsewhere:?}");
        assert_ne!(says_of(&installed, "chat-screen-blind"), says_of(&elsewhere, "chat-screen-blind"), "the copy that asks is not said to be the installed one");
        let tip = tip_of(&elsewhere, "chat-screen-copy").expect("the line of the copy says where it runs from when it is pointed at");
        assert!(tip.contains("~/work/cursio/target/r12/Cursio.app"), "{tip}");
        for line in &elsewhere {
            if let Line::Says { words, .. } = line {
                assert!(!words.contains("~/work"), "the place is for the tip and not for the line: {words}");
            }
        }
    }

    #[test]
    fn a_system_that_gives_no_list_is_told_apart_from_macos_saying_no() {
        for permit in [Permit::Given, Permit::Unasked] {
            let unlisted = lines(&here_with(permit, Some(NO_LIST), None));
            assert_eq!(names(&unlisted), ["chat-screen-unlisted"], "{permit:?}: {unlisted:?}");
            let tip = tip_of(&unlisted, "chat-screen-unlisted").expect("it says what the system said when it is pointed at");
            assert!(tip.contains(NO_LIST), "{tip}");
        }
        let both = lines(&here_with(Permit::Denied, Some("no list"), None));
        assert_eq!(names(&both), ["chat-screen-blind", "chat-screen-permissions", "chat-screen-unlisted"], "both are said, the answer of macOS first: {both:?}");
    }

    #[test]
    fn what_nobody_asked_is_never_a_yes_and_what_a_run_says_is_not_allowed_is_a_no() {
        assert_eq!(permit_of(true, true), Permit::Given, "the system says yes");
        assert_eq!(permit_of(false, true), Permit::Denied, "the system says no");
        assert_eq!(permit_of(true, false), Permit::Unasked, "a run that asked nothing has the yes of nobody");
        assert_eq!(permit_of(false, false), Permit::Denied, "and a run that says no says it");
    }

    #[test]
    fn the_answer_of_macos_is_read_afresh_at_every_call_and_nothing_is_kept() {
        let _reset = Reset;
        eyes_in_test(Some(Arc::new(StandIn::sample())));
        macos_says(false);
        assert_eq!(here().permit, Permit::Denied);
        // A test is read as the shipped app, whose yes is the system's, so that what a person allowed in between is the next call's.
        macos_says(true);
        assert_eq!(here().permit, Permit::Given, "what was allowed in between is seen at the next call");
        macos_says(false);
        assert_eq!(here().permit, Permit::Denied, "and what was taken back");
    }

    // Mended to the new fact: the answer of macOS is the passive one (`macos_says`) and not what the eyes say of the recording, which the list no longer asks.
    #[test]
    fn the_mac_is_asked_again_at_every_call_and_says_no_and_why_there_is_no_list_apart() {
        let _reset = Reset;
        macos_says(false);
        eyes_in_test(Some(Arc::new(StandIn::sample())));
        let said_no = here();
        assert!(said_no.permit == Permit::Denied && said_no.unlisted.is_none() && !said_no.windows.is_empty(), "no is not an empty list: {} {:?}", said_no.windows.len(), said_no.unlisted);
        macos_says(true);
        let now = here();
        assert!(now.permit == Permit::Given && now.outside.is_none() && !now.windows.is_empty(), "what was allowed in between is seen at the next call, and nothing is kept");
        eyes_in_test(Some(Arc::new(NoList)));
        let nothing = here();
        assert!(nothing.permit == Permit::Given && nothing.windows.is_empty(), "a system that gives no list leaves no window");
        assert_eq!(nothing.unlisted.as_deref(), Some(NO_LIST));
        // Windows that are all Cursio's own are an empty list and not a list that was not given.
        eyes_in_test(Some(Arc::new(StandIn { windows: Vec::new(), ..StandIn::sample() })));
        let empty = here();
        assert!(empty.windows.is_empty() && empty.unlisted.is_none(), "an empty screen is no fault of the system");
    }

    #[test]
    fn the_copy_that_asks_is_read_only_where_macos_said_no() {
        let _reset = Reset;
        outside_in_test(Some("/Volumes/Cursio/Cursio.app"));
        eyes_in_test(Some(Arc::new(StandIn::sample())));
        macos_says(true);
        assert_eq!(here().outside, None, "no copy is named where nothing was refused");
        macos_says(false);
        assert_eq!(here().outside.as_deref(), Some("/Volumes/Cursio/Cursio.app"));
        outside_in_test(None);
        assert_eq!(here().outside, None, "the installed one is none");
    }

    #[test]
    fn the_windows_are_listed_once_and_the_eyes_are_asked_for_no_leave_no_probe_and_no_picture() {
        let _reset = Reset;
        // A screen with windows, a screen with none to pick and a system that gives no list: each is asked for its windows once, where macOS says no and where it says yes.
        for recording in [false, true] {
            macos_says(recording);
            let screens: [Counting; 3] = [Counting::of(StandIn::sample()), Counting::of(StandIn { windows: Vec::new(), ..StandIn::sample() }), Counting::of(NoList)];
            for screen in screens {
                let screen = Arc::new(screen);
                eyes_in_test(Some(screen.clone()));
                here();
                assert_eq!(screen.asked(), Asked { windows: 1, probes: 0, pictures: 0 }, "macOS says {recording}");
            }
        }
    }

    #[test]
    fn the_answer_of_macos_comes_from_the_passive_question_and_not_from_what_the_eyes_would_say_of_a_leave() {
        let _reset = Reset;
        // Eyes that would refuse, where macOS says yes: nothing is said of a no, and the eyes are not asked what they would say.
        let refusing = Arc::new(Counting::of(WithLeave(StandIn::sample(), Leave::Refused)));
        eyes_in_test(Some(refusing.clone()));
        macos_says(true);
        let yes = here();
        assert!(yes.permit == Permit::Given && !yes.windows.is_empty() && lines(&yes).is_empty(), "macOS says yes: {:?}", lines(&yes));
        assert_eq!(refusing.asked().probes, 0, "the leave that the eyes would give is for the capture");
        // And eyes that would let, where macOS says no: the list says what macOS said.
        let letting = Arc::new(Counting::of(WithLeave(StandIn::sample(), Leave::Given)));
        eyes_in_test(Some(letting.clone()));
        macos_says(false);
        let no = here();
        assert_eq!(no.permit, Permit::Denied);
        assert_eq!(letting.asked().probes, 0, "and the eyes are not asked again to make it a yes");
    }
}
