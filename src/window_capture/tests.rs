//! The window capture (b2604, a): which window the key means, where the picture is kept and what is said when there is none. The system is `StandIn`: nothing here asks
//! macOS for a leave or takes a real picture.

use super::*;
use crate::testkit::scratch::Scratch;

/// A window of an app on the normal layer, big enough to be one.
fn window(id: u32, pid: i32, app: &str, title: &str) -> Window {
    Window { id, pid, app: app.to_string(), title: title.to_string(), layer: 0, alpha: 1.0, x: 10.0, y: 10.0, width: 640.0, height: 480.0 }
}

fn front(name: &str, pid: i32) -> Option<Front> {
    Some(Front { name: name.to_string(), bundle: None, pid: Some(pid) })
}

/// A screen of what is said, with the leave to record.
fn screen(front: Option<Front>, windows: Vec<Window>) -> StandIn {
    StandIn { recording: true, front, windows, broken: None, taken: AtomicUsize::new(0), reading: true, words: None, told: AtomicUsize::new(0) }
}

/// The folder of the captures that has not been made yet, and the file that a capture is to be kept in.
fn place(name: &str) -> (Scratch, PathBuf) {
    let scratch = Scratch::new(name);
    let into = scratch.join("captures").join(picture_name(1_795_000_000, 1));
    (scratch, into)
}

#[test]
fn the_window_in_front_is_the_topmost_of_the_app_that_has_the_keyboard_whatever_lies_above_it() {
    let eyes = screen(
        front("Notes", 4101),
        vec![
            window(1, 4102, "Safari", "Docs"),
            window(2, 4101, "Notes", "Shopping list"),
            window(3, 4101, "Notes", "Old note"),
            window(4, 4103, "Mail", "Inbox"),
        ],
    );
    let found = in_front(&eyes).unwrap();
    assert_eq!((found.id, found.title.as_str()), (2, "Shopping list"), "the first of the Notes windows in the list, which is front to back");
    // Without a process the app is told by its name, in any case.
    let by_name = screen(Some(Front { name: "notes".to_string(), bundle: None, pid: None }), vec![window(1, 4102, "Safari", "Docs"), window(2, 4101, "Notes", "Shopping list")]);
    assert_eq!(in_front(&by_name).unwrap().id, 2);
    // Nobody has the keyboard: the topmost window of any app is the one.
    assert_eq!(in_front(&screen(None, vec![window(1, 4102, "Safari", "Docs"), window(2, 4101, "Notes", "x")])).unwrap().id, 1);
}

#[test]
fn a_window_of_cursio_is_never_taken_and_the_key_in_cursio_says_so() {
    let own = std::process::id() as i32;
    // The keyboard is in Cursio: its own window is what the person looks at, and no picture is made.
    let eyes = screen(front("Cursio", own), vec![window(1, own, "Cursio", "Cursio"), window(2, 4101, "Notes", "x")]);
    assert_eq!(in_front(&eyes), Err(Refusal::OwnWindow));
    assert_eq!(capture_front(&eyes, Path::new("/nowhere/never.png"), false), Err(Refusal::OwnWindow));
    assert_eq!(eyes.taken.load(Ordering::SeqCst), 0, "nothing was asked of the system");
    // The keyboard is in another app and Cursio's window lies above its own: the other app's window is the one.
    let eyes = screen(front("Notes", 4101), vec![window(1, own, "Cursio", "Cursio"), window(2, 4101, "Notes", "x")]);
    assert_eq!(in_front(&eyes).unwrap().id, 2);
    // A process of Cursio's own with another number is Cursio's too, by its name.
    let eyes = screen(None, vec![window(1, 999_999, "Cursio", "Cursio"), window(2, 4101, "Notes", "x")]);
    assert_eq!(in_front(&eyes).unwrap().id, 2, "the window of an app called Cursio is not offered");
}

#[test]
fn what_is_no_window_of_an_app_is_not_one_to_take() {
    let mut bar = window(1, 4101, "Notes", "toolbar");
    bar.height = 24.0;
    let mut menu = window(2, 4101, "Notes", "menu");
    menu.layer = 25;
    let mut glass = window(3, 4101, "Notes", "glass");
    glass.alpha = 0.0;
    let mut badge = window(4, 4101, "Notes", "badge");
    badge.width = 30.0;
    let server = window(5, 4101, "Window Server", "Backstop");
    let eyes = screen(front("Notes", 4101), vec![bar, menu, glass, badge, server]);
    assert_eq!(in_front(&eyes), Err(Refusal::NoWindow), "a bar, a menu, clear glass, a badge and the system's own are none of them a window");
    assert_eq!(in_front(&screen(front("Notes", 4101), Vec::new())), Err(Refusal::NoWindow));
}

#[test]
fn a_list_of_windows_that_the_system_will_not_give_is_a_failure_with_its_words() {
    struct NoList;
    impl Eyes for NoList {
        fn may_record(&self) -> bool {
            true
        }
        fn front(&self) -> Option<Front> {
            None
        }
        fn windows(&self) -> Result<Vec<Window>, String> {
            Err("the system does not give the list of windows".to_string())
        }
        fn picture(&self, _: &Window, _: &Path) -> Result<(), String> {
            unreachable!("there is no window to take a picture of")
        }
    }
    assert_eq!(in_front(&NoList), Err(Refusal::Failed("the system does not give the list of windows".to_string())));
}

#[test]
fn without_the_leave_to_record_the_system_is_asked_for_nothing_and_nothing_is_made() {
    let (scratch, into) = place("window-capture-no-leave");
    let mut eyes = screen(front("Notes", 4101), vec![window(1, 4101, "Notes", "x")]);
    eyes.recording = false;
    assert_eq!(capture_front(&eyes, &into, false), Err(Refusal::NeedsRecording));
    assert_eq!(eyes.taken.load(Ordering::SeqCst), 0, "no picture was asked for");
    assert!(!scratch.path().exists(), "no folder was made");
}

#[test]
fn a_capture_is_a_picture_in_a_folder_of_its_own_that_only_the_person_can_read_and_nothing_else_is_left() {
    let (scratch, into) = place("window-capture-made");
    let eyes = screen(front("Notes", 4101), vec![window(1, 4101, "Notes", "Shopping list")]);
    let shot = capture_front(&eyes, &into, false).unwrap();
    assert_eq!(shot, Shot { path: into.clone(), about: Glimpse::new("Notes", "Shopping list", None), text: Text::NotAsked }, "the app and the title of the window ride with the picture");
    assert_eq!(eyes.taken.load(Ordering::SeqCst), 1);
    let bytes = std::fs::read(&into).unwrap();
    assert!(bytes.starts_with(b"\x89PNG\r\n\x1a\n"), "a PNG");
    // The folder has the picture and nothing else: the file the system wrote is gone.
    let left: Vec<String> = std::fs::read_dir(into.parent().unwrap()).unwrap().map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(left, [picture_name(1_795_000_000, 1)]);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode(&into), 0o600, "the picture is the person's alone from its first byte");
        assert_eq!(mode(into.parent().unwrap()), 0o700, "so is the folder");
    }
    drop(scratch);
}

#[test]
fn a_picture_that_the_system_cannot_make_leaves_no_file_and_says_why() {
    let (scratch, into) = place("window-capture-broken");
    let mut eyes = screen(front("Notes", 4101), vec![window(1, 4101, "Notes", "x")]);
    eyes.broken = Some("the window 1 could not be pictured (is it minimised, or on another desktop?)".to_string());
    let refused = capture_front(&eyes, &into, false).unwrap_err();
    assert_eq!(refused, Refusal::Failed("the window 1 could not be pictured (is it minimised, or on another desktop?)".to_string()));
    assert!(!into.exists(), "no capture");
    let left = std::fs::read_dir(into.parent().unwrap()).unwrap().count();
    assert_eq!(left, 0, "and nothing half made beside it");
    assert!(refused.words().ends_with("(is it minimised, or on another desktop?)"), "{}", refused.words());
    drop(scratch);
}

/// Eyes that make a picture of what they are given: nothing, for a picture that is empty.
struct Writes(Vec<u8>);

impl Eyes for Writes {
    fn may_record(&self) -> bool {
        true
    }
    fn front(&self) -> Option<Front> {
        front("Notes", 4101)
    }
    fn windows(&self) -> Result<Vec<Window>, String> {
        Ok(vec![window(1, 4101, "Notes", "x")])
    }
    fn picture(&self, _: &Window, out: &Path) -> Result<(), String> {
        std::fs::write(out, &self.0).map_err(|error| error.to_string())
    }
}

#[test]
fn a_picture_with_nothing_in_it_is_no_capture() {
    let (scratch, into) = place("window-capture-empty");
    let refused = capture_front(&Writes(Vec::new()), &into, false).unwrap_err();
    assert!(matches!(refused, Refusal::Failed(_)), "{refused:?}");
    assert!(!into.exists());
    // What the system wrote is read whole, whatever it is, and kept as it is.
    let shot = capture_front(&Writes(b"not even a picture".to_vec()), &into, false).unwrap();
    assert_eq!(std::fs::read(&shot.path).unwrap(), b"not even a picture");
    drop(scratch);
}

#[test]
fn a_folder_that_cannot_be_made_is_told_in_the_words_of_the_disk() {
    let (scratch, _) = place("window-capture-no-folder");
    let root = scratch.create().to_path_buf();
    // A file stands where the folder should be.
    std::fs::write(root.join("captures"), b"in the way").unwrap();
    let eyes = screen(front("Notes", 4101), vec![window(1, 4101, "Notes", "x")]);
    let refused = capture_front(&eyes, &root.join("captures").join(picture_name(1, 1)), false).unwrap_err();
    let words = refused.words();
    assert!(words.starts_with("The window could not be captured: ") && words.contains("cannot be made"), "{words}");
    assert!(!words.contains("os error"), "{words}");
}

#[test]
fn the_names_go_up_with_time_and_the_counter_keeps_two_of_one_second_apart() {
    assert_eq!(picture_name(1_795_000_000, 1), "window-001795000000-001.png");
    assert!(picture_name(1_795_000_000, 2) > picture_name(1_795_000_000, 1));
    assert!(picture_name(1_795_000_001, 1) > picture_name(1_795_000_000, 999));
    assert_ne!(picture_name(5, 1), crate::region::picture_name(5, 1), "a capture and a frame never have one name");
}

#[test]
fn the_captures_are_kept_in_the_folder_of_the_data_where_nothing_tidies_them_away_but_the_cap() {
    assert!(directory().starts_with(crate::config::data_dir()), "{:?}", directory());
    assert_eq!(directory().file_name().and_then(|name| name.to_str()), Some("captures"));
    assert_ne!(directory(), crate::region::directory(), "not where the frames' pictures are, which are pruned to fifty");
    // The newest of a full folder is never the one that goes (`kept_pictures`).
    let (scratch, into) = place("window-capture-kept");
    let eyes = screen(front("Notes", 4101), vec![window(1, 4101, "Notes", "x")]);
    capture_front(&eyes, &into, false).unwrap();
    assert!(into.exists());
    drop(scratch);
}

#[test]
fn every_refusal_has_words_that_say_what_to_do_or_what_happened() {
    for (refusal, wanted) in [
        (Refusal::NeedsRecording, "Settings, macOS permissions"),
        (Refusal::OwnWindow, "bring the window you want to the front"),
        (Refusal::NoWindow, "no window"),
        (Refusal::Failed("the disk is full".to_string()), "the disk is full"),
    ] {
        let words = refusal.words();
        assert!(words.contains(wanted), "{refusal:?}: {words}");
        assert!(!words.ends_with('.'), "a line of the foot has no full stop: {words}");
    }
}

#[test]
fn the_pill_names_the_app_and_where_the_picture_went() {
    assert_eq!(on_the_line("Notes"), "Window of Notes put on the line");
    let added = added_to("Claude Code", "Notes");
    assert!(added.contains("Notes") && added.contains("Claude Code") && added.ends_with("prompt"), "{added}");
    assert!(!added.to_lowercase().contains("sent"), "nothing was sent: {added}");
    assert!(to_pick("Notes").contains("Notes"));
    let shot = Shot { path: PathBuf::from("/data/captures/window-1-001.png"), about: Glimpse::new("Notes", "", None), text: Text::NotAsked };
    let kept = kept_at(&shot);
    assert!(kept.contains("Notes") && kept.contains("/data/captures/window-1-001.png"), "{kept}");
}

#[test]
fn the_screen_of_a_scripted_run_has_cursio_on_top_and_a_window_in_front_that_is_another_apps() {
    let eyes = eyes(true);
    assert!(eyes.may_record());
    let windows = eyes.windows().unwrap();
    assert!(windows.first().is_some_and(Window::is_cursios), "Cursio's own window is the topmost, as it is when the key is pressed from another app and Cursio lies above");
    let found = in_front(&*eyes).unwrap();
    assert_eq!((found.app.as_str(), found.title.as_str()), ("Notes", "Shopping list"));
}

// ---- the words of the window (b2604, c) ----------------------------------------------------------------------------------------------------------------------

/// A screen whose window says `words` when Accessibility is asked, and that does or does not let Cursio read other apps.
fn reading(words: Option<&str>, may: bool) -> StandIn {
    let mut eyes = screen(front("Notes", 4101), vec![window(1, 4101, "Notes", "Shopping list")]);
    eyes.reading = may;
    eyes.words = words.map(str::to_string);
    eyes
}

#[test]
fn the_words_of_the_window_are_asked_for_only_when_the_switch_is_on_and_macos_has_allowed_it() {
    // Not asked for: Accessibility is not asked for anything, and the picture goes alone.
    let (_scratch, into) = place("window-capture-no-words");
    let eyes = reading(Some("Milk\nEggs"), true);
    let shot = capture_front(&eyes, &into, false).unwrap();
    assert_eq!((shot.text, shot.about.text.as_deref()), (Text::NotAsked, None));
    assert_eq!(eyes.told.load(Ordering::SeqCst), 0, "the words were not asked for");
    // Asked for and allowed: the words ride with the picture, and the app and the title with them.
    let (_scratch, into) = place("window-capture-words");
    let eyes = reading(Some("Milk\nEggs"), true);
    let shot = capture_front(&eyes, &into, true).unwrap();
    assert_eq!((shot.text, shot.about.text.as_deref()), (Text::Taken, Some("Milk\nEggs")));
    assert_eq!((shot.about.app.as_str(), shot.about.title.as_str()), ("Notes", "Shopping list"));
    assert_eq!(eyes.told.load(Ordering::SeqCst), 1);
    // Asked for and not allowed: the picture is made all the same, Accessibility is asked for nothing, and the capture knows why there are no words.
    let (_scratch, into) = place("window-capture-no-leave-to-read");
    let eyes = reading(Some("Milk"), false);
    let shot = capture_front(&eyes, &into, true).unwrap();
    assert_eq!((shot.text, shot.about.text), (Text::NoLeave, None));
    assert_eq!(eyes.told.load(Ordering::SeqCst), 0, "no leave, no ask");
    assert_eq!(eyes.taken.load(Ordering::SeqCst), 1, "the picture was made");
    // A window that shows no words, or only blanks, has none.
    for words in [None, Some("  \n\t ")] {
        let (_scratch, into) = place("window-capture-empty");
        let shot = capture_front(&reading(words, true), &into, true).unwrap();
        assert_eq!((shot.text, shot.about.text), (Text::Nothing, None), "{words:?}");
    }
}

#[test]
fn the_pill_says_why_there_are_no_words_and_says_nothing_where_there_are_or_none_were_asked_for() {
    let shot = |text| Shot { path: PathBuf::from("/data/captures/window-1-001.png"), about: Glimpse::new("Notes", "", None), text };
    assert_eq!(text_note(&shot(Text::NotAsked)), None);
    assert_eq!(text_note(&shot(Text::Taken)), None);
    let off = text_note(&shot(Text::NoLeave)).expect("a reason");
    assert!(off.contains("without its text") && off.contains("macOS"), "{off}");
    let none = text_note(&shot(Text::Nothing)).expect("a reason");
    assert!(none.contains("no text"), "{none}");
}

// ---- the windows that the `+` of a field offers (b2604, d) ----------------------------------------------------------------------------------------------------

#[test]
fn the_plus_offers_the_windows_of_other_apps_front_to_back_and_never_cursios_own_or_what_is_no_window() {
    let own = std::process::id() as i32;
    let mut bar = window(5, 4101, "Notes", "toolbar");
    bar.height = 24.0;
    let eyes = screen(
        front("Cursio", own),
        vec![window(1, own, "Cursio", "Cursio"), window(2, 4101, "Notes", "Shopping list"), bar, window(3, 4102, "Safari", "Docs"), window(4, 4101, "Notes", "Old note")],
    );
    let titles: Vec<String> = choices(&eyes, 10).into_iter().map(|window| format!("{} {}", window.app, window.title)).collect();
    assert_eq!(titles, ["Notes Shopping list", "Safari Docs", "Notes Old note"], "the order of the screen, with Cursio's own window and a bar left out");
    assert_eq!(choices(&eyes, 2).len(), 2, "not more than were asked for");
    assert!(choices(&screen(None, Vec::new()), 5).is_empty());
    struct NoList;
    impl Eyes for NoList {
        fn may_record(&self) -> bool {
            true
        }
        fn front(&self) -> Option<Front> {
            None
        }
        fn windows(&self) -> Result<Vec<Window>, String> {
            Err("the system does not give the list of windows".to_string())
        }
        fn picture(&self, _: &Window, _: &Path) -> Result<(), String> {
            unreachable!("there is no window to take a picture of")
        }
    }
    assert!(choices(&NoList, 5).is_empty(), "a list that the system will not give is no windows");
}

#[test]
fn a_window_that_was_picked_is_the_picture_taken_and_without_the_leave_to_record_nothing_is_asked() {
    let (_scratch, into) = place("window-capture-picked");
    let eyes = screen(front("Notes", 4101), vec![window(1, 4101, "Notes", "Shopping list"), window(2, 4102, "Safari", "Docs")]);
    // Not the window in front, but the one that was picked.
    let picked = window(2, 4102, "Safari", "Docs");
    let shot = capture_one(&eyes, &picked, &into, false).unwrap();
    assert_eq!((shot.about.app.as_str(), shot.about.title.as_str(), shot.text), ("Safari", "Docs", Text::NotAsked));
    assert_eq!(eyes.taken.load(Ordering::SeqCst), 1);
    let (_other, again) = place("window-capture-picked-no-leave");
    let mut blind = screen(front("Notes", 4101), vec![picked.clone()]);
    blind.recording = false;
    assert_eq!(capture_one(&blind, &picked, &again, false), Err(Refusal::NeedsRecording));
    assert_eq!(blind.taken.load(Ordering::SeqCst), 0, "no picture was asked for");
    assert!(!again.exists());
}

#[test]
fn the_names_of_captures_that_are_asked_for_one_after_the_other_are_all_different_and_go_up() {
    let (first, second) = (next_path(), next_path());
    assert_ne!(first, second, "two captures in one second are two files");
    assert_eq!(first.parent(), Some(directory().as_path()));
    assert!(first.file_name().is_some_and(|name| name.to_string_lossy().starts_with("window-")), "{first:?}");
    assert!(first.file_name() < second.file_name(), "names go up with the time, which is how the one used longest ago is told");
}

// ---- the tone of a capture (b2604, e) ---------------------------------------------------------------------------------------------------------------------------

#[test]
fn a_tone_is_wanted_for_a_capture_only_where_a_sound_of_the_notifications_is_on() {
    use crate::config::Config;
    assert!(!sound_wanted(&Config::default()), "every sound is off as a file starts: the capture is as quiet as the rest");
    for key in ["working_sound", "needs_sound", "error_sound", "done_sound"] {
        let config = Config::parse(&format!("[notifications]\n{key} = true\n")).unwrap();
        assert!(sound_wanted(&config), "{key} is on");
    }
    // The master of the banners does not take a tone away, and a sound that is off is no tone.
    assert!(sound_wanted(&Config::parse("[notifications]\nenabled = false\ndone_sound = true\n").unwrap()));
    assert!(!sound_wanted(&Config::parse("[notifications]\ndone_sound = false\n").unwrap()));
}
