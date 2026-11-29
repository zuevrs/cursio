//! The decisions of the install from a disk image, and the few things of it that touch real files: a stand-in fills `System`, so no test copies an app, opens a window or ejects a volume.

use super::*;
use std::cell::{Cell, RefCell};
use std::collections::VecDeque;
use std::os::unix::fs::PermissionsExt;
use std::sync::mpsc;

const MB: u64 = 1_000_000;

fn image() -> Image {
    Image { bundle: PathBuf::from("/Volumes/Cursio/Cursio.app"), volume: PathBuf::from("/Volumes/Cursio") }
}

fn app() -> App {
    App { name: "Cursio.app".into(), exe: "cursio".into(), version: "0.1.0-alpha.9".into(), bytes: 120 * MB }
}

fn installed(version: &str, same_build: bool, running: bool) -> Installed {
    Installed { version: version.into(), same_build, running }
}

fn place(folder: &str, writable: bool, free: u64, installed: Option<Installed>) -> Place {
    Place { folder: PathBuf::from(folder), writable, free, installed }
}

fn computer(installed: Option<Installed>) -> Place {
    place("/Applications", true, 50_000 * MB, installed)
}

fn home(installed: Option<Installed>) -> Place {
    place("/Users/me/Applications", true, 50_000 * MB, installed)
}

fn mount(on: &str, read_only: bool, fs: &str, from: &str) -> Mount {
    Mount { on: PathBuf::from(on), from: from.into(), read_only, fs: fs.into() }
}

// ---- the plan: one test for each state the window has ------------------------------------------------------------------------------------------------------

#[test]
fn an_empty_place_gets_a_copy() {
    assert_eq!(plan(&app(), &[computer(None), home(None)]), Plan::Copy { target: "/Applications/Cursio.app".into(), in_home: false });
}

#[test]
fn an_older_copy_that_does_not_run_is_replaced_in_its_place() {
    let places = [computer(Some(installed("0.1.0-alpha.8", false, false))), home(None)];
    assert_eq!(plan(&app(), &places), Plan::Copy { target: "/Applications/Cursio.app".into(), in_home: false });
}

#[test]
fn the_same_build_is_opened_and_nothing_is_copied() {
    let places = [computer(Some(installed("0.1.0-alpha.9", true, false))), home(None)];
    assert_eq!(plan(&app(), &places), Plan::Open { target: "/Applications/Cursio.app".into(), already: Already::Same, running: false, in_home: false });
}

#[test]
fn the_same_build_that_is_open_is_brought_forward_and_not_started_again() {
    let places = [computer(Some(installed("0.1.0-alpha.9", true, true)))];
    assert_eq!(plan(&app(), &places), Plan::Open { target: "/Applications/Cursio.app".into(), already: Already::Same, running: true, in_home: false });
}

#[test]
fn a_newer_copy_is_opened_and_the_person_is_not_taken_back() {
    let places = [computer(Some(installed("0.1.0-alpha.12", false, false)))];
    assert_eq!(
        plan(&app(), &places),
        Plan::Open { target: "/Applications/Cursio.app".into(), already: Already::Newer("0.1.0-alpha.12".into()), running: false, in_home: false }
    );
}

#[test]
fn a_different_copy_that_runs_is_never_replaced() {
    let places = [computer(Some(installed("0.1.0-alpha.8", false, true))), home(None)];
    assert_eq!(plan(&app(), &places), Plan::Running { version: "0.1.0-alpha.8".into() });
}

#[test]
fn a_copy_that_cannot_be_read_is_replaced_not_trusted() {
    // The list of its properties is unreadable, so nothing says that it is newer or the same.
    let places = [computer(Some(installed("", false, false)))];
    assert!(matches!(plan(&app(), &places), Plan::Copy { .. }));
}

#[test]
fn no_right_to_write_in_applications_puts_the_copy_in_the_home_folder() {
    let places = [place("/Applications", false, 50_000 * MB, None), home(None)];
    assert_eq!(plan(&app(), &places), Plan::Copy { target: "/Users/me/Applications/Cursio.app".into(), in_home: true });
}

#[test]
fn a_copy_that_may_not_be_replaced_does_not_stop_the_install_in_the_home_folder() {
    // Applications has an older copy that this person may not write over; the home folder is free: the copy goes there.
    let places = [place("/Applications", false, 50_000 * MB, Some(installed("0.1.0-alpha.8", false, false))), home(None)];
    assert_eq!(plan(&app(), &places), Plan::Copy { target: "/Users/me/Applications/Cursio.app".into(), in_home: true });
}

#[test]
fn the_place_that_has_a_copy_and_may_be_written_is_the_one_that_is_used() {
    // An earlier install went to the home folder: the next one goes there, not beside it in Applications.
    let places = [computer(None), home(Some(installed("0.1.0-alpha.8", false, false)))];
    assert_eq!(plan(&app(), &places), Plan::Copy { target: "/Users/me/Applications/Cursio.app".into(), in_home: true });
}

#[test]
fn too_little_room_is_told_with_the_bytes_that_are_needed_and_free() {
    let places = [place("/Applications", true, 100 * MB, None)];
    match plan(&app(), &places) {
        Plan::NoRoom { needed, free, in_home } => {
            assert_eq!(free, 100 * MB);
            assert_eq!(needed, needed_for(&app()));
            assert!(needed > 120 * MB, "the copy needs more than the bytes of the app: {needed}");
            assert!(!in_home);
        }
        other => panic!("expected no room, got {other:?}"),
    }
}

#[test]
fn room_for_exactly_what_is_needed_is_room() {
    let places = [place("/Applications", true, needed_for(&app()), None)];
    assert!(matches!(plan(&app(), &places), Plan::Copy { .. }));
}

#[test]
fn a_place_that_nobody_may_write_is_told_as_such() {
    assert_eq!(plan(&app(), &[place("/Applications", false, 0, None), place("/Users/me/Applications", false, 0, None)]), Plan::NoPlace);
    assert_eq!(plan(&app(), &[]), Plan::NoPlace);
}

#[test]
fn what_is_needed_grows_with_the_app() {
    let small = App { bytes: 10 * MB, ..app() };
    assert!(needed_for(&small) < needed_for(&app()));
    assert!(needed_for(&small) > small.bytes);
}

// ---- the bytes and the per cent ----------------------------------------------------------------------------------------------------------------------------

#[test]
fn per_cent_is_whole_clamped_and_zero_for_nothing_to_copy() {
    for (done, total, want) in [(0, 0, 0), (0, 100, 0), (1, 3, 33), (2, 3, 66), (50, 100, 50), (99, 100, 99), (100, 100, 100), (250, 100, 100), (u64::MAX, u64::MAX, 100)] {
        assert_eq!(percent(done, total), want, "{done} of {total}");
    }
}

// ---- whether this program stands on a disk image -----------------------------------------------------------------------------------------------------------

#[test]
fn the_app_folder_is_found_from_the_program_inside_it() {
    for (exe, want) in [
        ("/Volumes/Cursio/Cursio.app/Contents/MacOS/cursio", Some("/Volumes/Cursio/Cursio.app")),
        ("/Applications/Cursio.app/Contents/MacOS/cursio", Some("/Applications/Cursio.app")),
        ("/Users/me/Downloads/Cursio 2.app/Contents/MacOS/cursio", Some("/Users/me/Downloads/Cursio 2.app")),
        ("/Users/me/cursio/target/release/cursio", None),
        ("/usr/local/bin/cursio", None),
        ("cursio", None),
    ] {
        assert_eq!(bundle_of(Path::new(exe)), want.map(PathBuf::from), "{exe}");
    }
}

#[test]
fn only_the_root_of_a_volume_that_cannot_be_written_may_be_an_image() {
    let bundle = Path::new("/Volumes/Cursio/Cursio.app");
    assert!(at_the_root_of_a_read_only_volume(bundle, &mount("/Volumes/Cursio", true, "hfs", "/dev/disk4s1")));
    // The volume can be written (a stick, a folder of Applications).
    assert!(!at_the_root_of_a_read_only_volume(bundle, &mount("/Volumes/Cursio", false, "hfs", "/dev/disk4s1")));
    // The app is in a folder of the volume, not at its root: it is a place that a person made, not the image's window.
    assert!(!at_the_root_of_a_read_only_volume(Path::new("/Volumes/Cursio/old/Cursio.app"), &mount("/Volumes/Cursio", true, "hfs", "/dev/disk4s1")));
    // The disk of the computer is never an image's volume.
    assert!(!at_the_root_of_a_read_only_volume(Path::new("/Applications/Cursio.app"), &mount("/", true, "apfs", "/dev/disk3s1s1")));
}

#[test]
fn an_app_that_macos_moved_is_taken_back_to_where_it_came_from() {
    let moved = Path::new("/private/var/folders/xx/T/AppTranslocation/6A2B-0001/d/Cursio.app");
    let from_image = mount("/private/var/folders/xx/T/AppTranslocation/6A2B-0001/d", true, "nullfs", "/Volumes/Cursio/Cursio.app");
    assert_eq!(original_of(moved, &from_image), Some(PathBuf::from("/Volumes/Cursio/Cursio.app")));
    // A volume of any other kind, or a path that is not a moved one, is left as it is.
    assert_eq!(original_of(moved, &mount("/Volumes/Cursio", true, "hfs", "/dev/disk4s1")), None);
    assert_eq!(original_of(Path::new("/Volumes/Cursio/Cursio.app"), &mount("/Volumes/Cursio", true, "nullfs", "/Volumes/Cursio/Cursio.app")), None);
}

#[test]
fn a_start_with_words_is_never_an_install_and_does_not_ask_the_system() {
    let asked = Cell::new(false);
    for words in [vec!["status"], vec!["--daemon"], vec!["."], vec!["hook", "x"], vec!["--version"], vec!["cursio://prompt?text=hi"]] {
        let words: Vec<String> = words.into_iter().map(String::from).collect();
        let start = start_of(&words, false, || {
            asked.set(true);
            Some(image())
        });
        assert_eq!(start, Start::Normal, "{words:?}");
    }
    assert!(!asked.get(), "a start with words must not look at the volume");
}

#[test]
fn a_start_that_was_asked_for_from_the_image_is_ordinary() {
    let start = start_of(&[], true, || panic!("the person asked for the app as it is, and nothing asks again"));
    assert_eq!(start, Start::Normal);
}

#[test]
fn a_start_with_no_word_is_an_install_only_when_the_system_says_it_stands_on_an_image() {
    assert_eq!(start_of(&[], false, || None), Start::Normal);
    assert_eq!(start_of(&[], false, || Some(image())), Start::Installer(image()));
    // The words that an old Finder adds are no verb.
    assert_eq!(start_of(&["-psn_0_12345".to_string()], false, || Some(image())), Start::Installer(image()));
}

#[test]
fn the_request_to_let_a_volume_go_is_read_from_the_first_two_words_and_taken_off_the_line() {
    let words = |text: &[&str]| -> Vec<String> { text.iter().map(|word| word.to_string()).collect() };
    assert_eq!(eject_request(&words(&["--eject-image", "/Volumes/Cursio"])), Some(PathBuf::from("/Volumes/Cursio")));
    assert_eq!(eject_request(&words(&["--eject-image", "/Volumes/Cursio", "extra"])), Some(PathBuf::from("/Volumes/Cursio")));
    assert_eq!(eject_request(&words(&["--eject-image"])), None);
    assert_eq!(eject_request(&words(&["--eject-image", ""])), None);
    // Not first: it is a word of some other command, and is left alone.
    assert_eq!(eject_request(&words(&["status", "--eject-image", "/Volumes/Cursio"])), None);
    assert_eq!(without_eject_request(words(&["--eject-image", "/Volumes/Cursio"])), Vec::<String>::new());
    assert_eq!(without_eject_request(words(&["--eject-image", "/Volumes/Cursio", "."])), words(&["."]));
    assert_eq!(without_eject_request(words(&["status", "--eject-image", "x"])), words(&["status", "--eject-image", "x"]));
    assert_eq!(without_eject_request(words(&[])), Vec::<String>::new());
}

#[test]
fn the_copy_is_started_as_a_new_app_that_is_told_which_volume_to_let_go() {
    let target = Path::new("/Applications/Cursio.app");
    let volume = Path::new("/Volumes/Cursio");
    let args: Vec<String> = open_args(target, volume, false).into_iter().map(|word| word.to_string_lossy().into_owned()).collect();
    assert_eq!(args, ["-n", "/Applications/Cursio.app", "--args", "--eject-image", "/Volumes/Cursio"]);
    // The words that it gets are the ones that `without_eject_request` takes off.
    assert_eq!(eject_request(&args[3..]), Some(PathBuf::from(volume)));
}

#[test]
fn an_app_that_is_open_is_brought_forward_and_is_given_no_words() {
    let args = open_args(Path::new("/Applications/Cursio.app"), Path::new("/Volumes/Cursio"), true);
    assert_eq!(args, [OsString::from("/Applications/Cursio.app")]);
}

#[test]
fn the_start_from_the_image_itself_has_no_session_server_of_its_own() {
    let envs = |persist_is_set: bool| -> Vec<(String, Option<String>)> {
        from_image_command(PathBuf::from("/Volumes/Cursio/Cursio.app/Contents/MacOS/cursio"), persist_is_set)
            .get_envs()
            .map(|(name, value)| (name.to_string_lossy().into_owned(), value.map(|value| value.to_string_lossy().into_owned())))
            .collect()
    };
    let said = envs(false);
    assert!(said.contains(&("CURSIO_PERSIST".to_string(), Some("0".to_string()))), "the session lives in the window, so no standalone server holds the volume");
    assert!(said.contains(&("CURSIO_RUN_FROM_IMAGE".to_string(), Some("1".to_string()))), "the start is an ordinary one and does not ask to be installed again");
    // A person who has said where the session lives is not overruled.
    let chosen = envs(true);
    assert!(chosen.iter().all(|(name, _)| name != "CURSIO_PERSIST"));
    assert!(chosen.iter().any(|(name, _)| name == "CURSIO_RUN_FROM_IMAGE"));
}

#[test]
fn a_list_of_properties_is_read_for_the_strings_that_follow_their_keys() {
    let plist = "<plist><dict>\n  <key>CFBundleExecutable</key>\n  <string>cursio</string>\n  <key>LSUIElement</key><false/>\n  <key>CFBundleShortVersionString</key><string>0.1.0-alpha.9</string>\n</dict></plist>";
    assert_eq!(Plist(plist).get("CFBundleExecutable"), Some("cursio".into()));
    assert_eq!(Plist(plist).get("CFBundleShortVersionString"), Some("0.1.0-alpha.9".into()));
    // A key whose value is no string is not given the next string of the list.
    assert_eq!(Plist(plist).get("LSUIElement"), None);
    assert_eq!(Plist(plist).get("Missing"), None);
    assert_eq!(Plist("").get("CFBundleExecutable"), None);
}

// ---- the programs that run ---------------------------------------------------------------------------------------------------------------------------------

fn procargs(argc: i32, exec: &str, words: &[&str]) -> Vec<u8> {
    let mut buffer = argc.to_ne_bytes().to_vec();
    buffer.extend_from_slice(exec.as_bytes());
    buffer.extend_from_slice(&[0, 0, 0]);
    for word in words {
        buffer.extend_from_slice(word.as_bytes());
        buffer.push(0);
    }
    // The environment follows the words, and is never read.
    buffer.extend_from_slice(b"HOME=/x\0");
    buffer
}

#[test]
fn the_words_of_a_program_are_read_from_what_the_system_gives_and_nothing_after_them() {
    let buffer = procargs(2, "/Applications/Cursio.app/Contents/MacOS/cursio", &["cursio", "--daemon"]);
    assert_eq!(parse_arguments(&buffer), Some(vec!["cursio".to_string(), "--daemon".to_string()]));
    assert_eq!(parse_arguments(&procargs(1, "/bin/cat", &["cat"])), Some(vec!["cat".to_string()]));
    // A buffer that ends early says nothing, and a short one is no panic.
    assert_eq!(parse_arguments(&procargs(3, "/bin/cat", &["cat"])[..14]), None);
    assert_eq!(parse_arguments(&[]), None);
    assert_eq!(parse_arguments(&[1, 0, 0]), None);
}

#[test]
fn only_the_window_and_the_session_server_hold_the_app() {
    let words = |text: &[&str]| -> Vec<String> { text.iter().map(|word| word.to_string()).collect() };
    assert!(holds_the_app(None), "a program whose words cannot be read is taken to hold it");
    assert!(holds_the_app(Some(&words(&["cursio"]))));
    assert!(holds_the_app(Some(&words(&["cursio", "--daemon"]))));
    assert!(holds_the_app(Some(&words(&["cursio", "--dock-action", "1"]))));
    assert!(holds_the_app(Some(&words(&["cursio", "-psn_0_1234"]))));
    // The copy that the installer opened is a window: the two words that tell it which volume to let go are not a verb, and a second double-click must find it running.
    assert!(holds_the_app(Some(&words(&["cursio", "--eject-image", "/Volumes/Cursio"]))));
    assert!(holds_the_app(Some(&words(&["cursio", "--eject-image", "/Volumes/Cursio", "--daemon"]))));
    assert!(!holds_the_app(Some(&words(&["cursio", "--eject-image", "/Volumes/Cursio", "status"]))));
    // The commands of the line end by themselves, and an agent's tool server is not the app.
    for command in [["cursio", "mcp"], ["cursio", "hook"], ["cursio", "status"], ["cursio", "acp"], ["cursio", "statusline"]] {
        assert!(!holds_the_app(Some(&words(&command))), "{command:?}");
    }
}

#[test]
fn nothing_runs_from_a_folder_that_has_nothing_in_it() {
    let folder = crate::testkit::scratch::fresh("install-nothing-runs");
    assert!(!running_from(&folder.join("Cursio.app")));
}

// ---- the driver, with a stand-in for the machine -----------------------------------------------------------------------------------------------------------

struct Fake {
    app: App,
    /// The places that each look at the machine finds; the last is kept for every look after.
    places: RefCell<VecDeque<Vec<Place>>>,
    copies: RefCell<VecDeque<io::Result<Copied>>>,
    progress: Vec<u64>,
    running_late: Cell<bool>,
    put_fails: Cell<bool>,
    open_fails: RefCell<VecDeque<io::Error>>,
    calls: RefCell<Vec<String>>,
}

impl Fake {
    fn new(places: Vec<Vec<Place>>) -> Fake {
        Fake {
            app: app(),
            places: RefCell::new(places.into()),
            copies: RefCell::new(VecDeque::new()),
            progress: vec![40 * MB, 80 * MB],
            running_late: Cell::new(false),
            put_fails: Cell::new(false),
            open_fails: RefCell::new(VecDeque::new()),
            calls: RefCell::new(Vec::new()),
        }
    }

    fn note(&self, call: &str) {
        self.calls.borrow_mut().push(call.to_string());
    }

    fn calls(&self) -> Vec<String> {
        self.calls.borrow().clone()
    }

    fn count(&self, call: &str) -> usize {
        self.calls.borrow().iter().filter(|each| *each == call).count()
    }
}

impl System for Fake {
    fn app_on_image(&self, _image: &Image) -> io::Result<App> {
        self.note("read");
        Ok(self.app.clone())
    }

    fn places(&self, _image: &Image, _app: &App) -> Vec<Place> {
        let mut places = self.places.borrow_mut();
        if places.len() > 1 { places.pop_front().unwrap() } else { places.front().cloned().unwrap_or_default() }
    }

    fn copy(&self, _from: &Path, _to: &Path, _stop: &AtomicBool, progress: &mut dyn FnMut(u64)) -> io::Result<Copied> {
        self.note("copy");
        for done in &self.progress {
            progress(*done);
        }
        // A reading that goes back (the destination is looked at while the files are still being made) is told as it is.
        progress(10 * MB);
        self.copies.borrow_mut().pop_front().unwrap_or(Ok(Copied::Whole))
    }

    fn clean(&self, _made: &Path) {
        self.note("clean");
    }

    fn is_running(&self, _target: &Path) -> bool {
        self.note("is_running");
        self.running_late.get()
    }

    fn put_in_place(&self, _made: &Path, _target: &Path) -> io::Result<()> {
        self.note("put");
        if self.put_fails.get() { Err(io::Error::from(io::ErrorKind::PermissionDenied)) } else { Ok(()) }
    }

    fn discard(&self, _made: &Path) {
        self.note("discard");
    }

    fn open(&self, _target: &Path, _image: &Image, running: bool) -> io::Result<()> {
        self.note(&format!("open:{running}"));
        match self.open_fails.borrow_mut().pop_front() {
            Some(error) => Err(error),
            None => Ok(()),
        }
    }
}

/// Runs the install against `fake`, with the person's answers in the order they are given (and a window that is gone after the last).
fn run(fake: &Fake, answers: &[Answer]) -> (Outcome, Vec<Event>) {
    let (tx, rx) = mpsc::channel();
    for answer in answers {
        tx.send(*answer).unwrap();
    }
    drop(tx);
    let mut events = Vec::new();
    let outcome = drive(fake, &image(), &rx, &AtomicBool::new(false), &mut |event| events.push(event));
    (outcome, events)
}

fn stucks(events: &[Event]) -> Vec<&Stuck> {
    events.iter().filter_map(|event| if let Event::Stuck(stuck) = event { Some(stuck) } else { None }).collect()
}

#[test]
fn a_first_install_copies_checks_puts_in_place_and_opens_in_that_order() {
    let fake = Fake::new(vec![vec![computer(None), home(None)]]);
    let (outcome, events) = run(&fake, &[]);
    assert_eq!(outcome, Outcome::Opened);
    assert_eq!(fake.calls(), ["read", "copy", "clean", "is_running", "put", "open:false"]);
    assert_eq!(events.first(), Some(&Event::Copying { done: 0, total: 120 * MB, in_home: false }));
    assert_eq!(events.last(), Some(&Event::Opening { already: None, in_home: false }));
    assert!(stucks(&events).is_empty());
}

#[test]
fn the_bar_only_goes_forward_and_ends_full_before_the_copy_is_opened() {
    let fake = Fake::new(vec![vec![computer(None)]]);
    let (_, events) = run(&fake, &[]);
    let done: Vec<u64> = events.iter().filter_map(|event| if let Event::Copying { done, .. } = event { Some(*done) } else { None }).collect();
    assert!(done.windows(2).all(|pair| pair[0] <= pair[1]), "the bar went back: {done:?}");
    assert_eq!(done.last(), Some(&(120 * MB)));
    let at_open = events.iter().position(|event| matches!(event, Event::Opening { .. })).unwrap();
    assert!(matches!(events[at_open - 1], Event::Copying { done, total, .. } if done == total));
}

#[test]
fn a_copy_that_fails_is_removed_and_nothing_is_put_in_its_place() {
    let fake = Fake::new(vec![vec![computer(Some(installed("0.1.0-alpha.8", false, false)))]]);
    fake.copies.borrow_mut().push_back(Err(io::Error::from(io::ErrorKind::StorageFull)));
    let (outcome, events) = run(&fake, &[Answer::Close]);
    assert_eq!(outcome, Outcome::Closed);
    assert_eq!(fake.calls(), ["read", "copy", "discard"]);
    assert_eq!(stucks(&events), [&Stuck::Failed { why: "the disk is full".into() }]);
}

#[test]
fn try_again_starts_over_from_what_the_machine_says_now() {
    let fake = Fake::new(vec![vec![computer(None)]]);
    fake.copies.borrow_mut().push_back(Err(io::Error::from(io::ErrorKind::PermissionDenied)));
    let (outcome, events) = run(&fake, &[Answer::TryAgain]);
    assert_eq!(outcome, Outcome::Opened);
    assert_eq!(fake.count("copy"), 2);
    assert_eq!(fake.count("discard"), 1);
    assert_eq!(fake.count("put"), 1);
    assert_eq!(stucks(&events).len(), 1);
}

#[test]
fn a_copy_that_opens_while_the_new_one_is_made_is_not_replaced() {
    let fake = Fake::new(vec![vec![computer(Some(installed("0.1.0-alpha.8", false, false)))]]);
    fake.running_late.set(true);
    let (outcome, events) = run(&fake, &[Answer::Close]);
    assert_eq!(outcome, Outcome::Closed);
    assert_eq!(fake.count("put"), 0, "a copy that runs was replaced under its feet");
    assert_eq!(fake.count("open:false"), 0);
    assert_eq!(fake.count("discard"), 1);
    assert_eq!(stucks(&events), [&Stuck::Running { version: "0.1.0-alpha.8".into() }]);
}

#[test]
fn a_copy_that_could_not_be_put_in_place_is_removed_and_the_person_is_asked() {
    let fake = Fake::new(vec![vec![computer(None)]]);
    fake.put_fails.set(true);
    let (outcome, events) = run(&fake, &[Answer::OpenFromImage]);
    assert_eq!(outcome, Outcome::OpenFromImage);
    assert_eq!(fake.calls(), ["read", "copy", "clean", "is_running", "put", "discard"]);
    assert_eq!(stucks(&events), [&Stuck::Failed { why: "permission was denied".into() }]);
}

#[test]
fn a_stop_during_the_copy_ends_it_and_removes_what_was_made() {
    let fake = Fake::new(vec![vec![computer(None)]]);
    fake.copies.borrow_mut().push_back(Ok(Copied::Stopped));
    let (outcome, events) = run(&fake, &[]);
    assert_eq!(outcome, Outcome::Closed);
    assert_eq!(fake.calls(), ["read", "copy", "discard"]);
    assert!(stucks(&events).is_empty());
}

#[test]
fn a_stop_that_was_asked_before_anything_began_does_nothing_at_all() {
    let fake = Fake::new(vec![vec![computer(None)]]);
    let (_tx, rx) = mpsc::channel();
    let stop = AtomicBool::new(true);
    let mut events = Vec::new();
    assert_eq!(drive(&fake, &image(), &rx, &stop, &mut |event| events.push(event)), Outcome::Closed);
    assert!(fake.calls().is_empty() && events.is_empty());
}

#[test]
fn the_same_build_is_opened_with_no_copy_and_nothing_is_made() {
    let fake = Fake::new(vec![vec![computer(Some(installed("0.1.0-alpha.9", true, false)))]]);
    let (outcome, events) = run(&fake, &[]);
    assert_eq!(outcome, Outcome::Opened);
    assert_eq!(fake.calls(), ["read", "open:false"]);
    assert_eq!(events, [Event::Opening { already: Some(Already::Same), in_home: false }]);
}

#[test]
fn the_same_build_that_is_open_is_brought_forward_not_started_again() {
    let fake = Fake::new(vec![vec![computer(Some(installed("0.1.0-alpha.9", true, true)))]]);
    let (outcome, _) = run(&fake, &[]);
    assert_eq!(outcome, Outcome::Opened);
    assert_eq!(fake.calls(), ["read", "open:true"]);
}

#[test]
fn a_different_copy_that_runs_is_asked_about_and_nothing_is_copied_or_touched() {
    let fake = Fake::new(vec![vec![computer(Some(installed("0.1.0-alpha.8", false, true)))]]);
    let (outcome, events) = run(&fake, &[Answer::OpenFromImage]);
    assert_eq!(outcome, Outcome::OpenFromImage);
    assert_eq!(fake.calls(), ["read"]);
    assert_eq!(stucks(&events), [&Stuck::Running { version: "0.1.0-alpha.8".into() }]);
}

#[test]
fn try_again_after_quitting_the_copy_that_ran_goes_on_to_the_copy() {
    let running = vec![computer(Some(installed("0.1.0-alpha.8", false, true)))];
    let closed = vec![computer(Some(installed("0.1.0-alpha.8", false, false)))];
    let fake = Fake::new(vec![running, closed]);
    let (outcome, events) = run(&fake, &[Answer::TryAgain]);
    assert_eq!(outcome, Outcome::Opened);
    assert_eq!(stucks(&events).len(), 1);
    assert_eq!(fake.count("put"), 1);
}

#[test]
fn too_little_room_is_asked_about_and_nothing_is_copied() {
    let fake = Fake::new(vec![vec![place("/Applications", true, 10 * MB, None)]]);
    let (outcome, events) = run(&fake, &[Answer::Close]);
    assert_eq!(outcome, Outcome::Closed);
    assert_eq!(fake.calls(), ["read"]);
    assert_eq!(stucks(&events), [&Stuck::NoRoom { needed: needed_for(&app()), free: 10 * MB, in_home: false }]);
}

#[test]
fn a_computer_where_nothing_can_be_written_says_so() {
    let fake = Fake::new(vec![vec![place("/Applications", false, 0, None)]]);
    let (_, events) = run(&fake, &[]);
    assert_eq!(stucks(&events), [&Stuck::NoPlace]);
    assert_eq!(fake.count("copy"), 0);
}

#[test]
fn a_copy_that_the_system_will_not_open_is_asked_about_and_can_be_opened_again() {
    let fake = Fake::new(vec![vec![computer(None)]]);
    fake.open_fails.borrow_mut().push_back(io::Error::other("the application cannot be opened"));
    let (outcome, events) = run(&fake, &[Answer::TryAgain]);
    assert_eq!(outcome, Outcome::Opened);
    assert_eq!(stucks(&events), [&Stuck::OpenFailed { why: "the application cannot be opened".into() }]);
    // The stand-in still finds nothing in the place, so the second round copies again before it opens.
    assert_eq!(fake.count("open:false"), 2);
}

#[test]
fn a_window_that_is_gone_is_a_close() {
    let fake = Fake::new(vec![vec![place("/Applications", false, 0, None)]]);
    let (outcome, _) = run(&fake, &[]);
    assert_eq!(outcome, Outcome::Closed);
}

// ---- the real files ----------------------------------------------------------------------------------------------------------------------------------------

/// A small app folder: a program with its executable bit, a list of properties, a link inside it.
fn make_app(folder: &Path, version: &str, program: &[u8]) -> PathBuf {
    let bundle = folder.join("Cursio.app");
    std::fs::create_dir_all(bundle.join("Contents/MacOS")).unwrap();
    std::fs::create_dir_all(bundle.join("Contents/Frameworks")).unwrap();
    std::fs::write(
        bundle.join("Contents/Info.plist"),
        format!("<plist><dict><key>CFBundleExecutable</key><string>cursio</string><key>CFBundleShortVersionString</key><string>{version}</string></dict></plist>"),
    )
    .unwrap();
    let exe = bundle.join("Contents/MacOS/cursio");
    std::fs::write(&exe, program).unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::os::unix::fs::symlink("../MacOS/cursio", bundle.join("Contents/Frameworks/link")).unwrap();
    bundle
}

fn mark_quarantined(path: &Path) {
    let name = CString::new("com.apple.quarantine").unwrap();
    let value = b"0083;5f0e1a2b;Safari;";
    let path = c_string(path).unwrap();
    // SAFETY: the names are strings with their end, and the value is as long as the number says.
    let done = unsafe { libc::setxattr(path.as_ptr(), name.as_ptr(), value.as_ptr().cast(), value.len(), 0, libc::XATTR_NOFOLLOW) };
    assert_eq!(done, 0, "{}", io::Error::last_os_error());
}

#[test]
fn the_app_is_read_for_its_name_program_version_and_bytes() {
    let folder = crate::testkit::scratch::fresh("install-read-app");
    let bundle = make_app(&folder, "0.1.0-alpha.9", &[7u8; 5000]);
    let read = app_at(&bundle).unwrap();
    assert_eq!((read.name.as_str(), read.exe.as_str(), read.version.as_str()), ("Cursio.app", "cursio", "0.1.0-alpha.9"));
    assert!(read.bytes >= 5000, "{}", read.bytes);
    // A folder that is no app is said so, and is not a panic.
    assert!(app_at(&folder).is_err());
}

#[test]
fn the_same_build_is_told_from_one_that_differs_in_a_single_byte() {
    let folder = crate::testkit::scratch::fresh("install-same-build");
    let a = make_app(&folder.join("a"), "0.1.0-alpha.9", &[1u8; 3_000_000]);
    let b = make_app(&folder.join("b"), "0.1.0-alpha.9", &[1u8; 3_000_000]);
    assert!(same_build(&a, &b, "cursio"));
    let mut changed = vec![1u8; 3_000_000];
    changed[2_999_999] = 2;
    std::fs::write(b.join("Contents/MacOS/cursio"), changed).unwrap();
    assert!(!same_build(&a, &b, "cursio"), "a program that differs in its last byte is another build");
    std::fs::write(b.join("Contents/MacOS/cursio"), [1u8; 10]).unwrap();
    assert!(!same_build(&a, &b, "cursio"), "a program of another size is another build");
    let c = make_app(&folder.join("c"), "0.1.0-alpha.10", &[1u8; 3_000_000]);
    assert!(!same_build(&a, &c, "cursio"), "another version is another build");
    assert!(!same_build(&a, &folder.join("missing.app"), "cursio"));
}

#[test]
fn a_copy_keeps_the_links_and_the_executable_bit_and_the_mark_is_gone_after() {
    let folder = crate::testkit::scratch::fresh("install-ditto");
    let from = make_app(&folder.join("image"), "0.1.0-alpha.9", &[9u8; 200_000]);
    mark_quarantined(&from);
    mark_quarantined(&from.join("Contents/MacOS/cursio"));
    // A file deep in the app that was marked too, as the files of an app that came out of a downloaded archive are.
    std::fs::create_dir_all(from.join("Contents/Resources/deep")).unwrap();
    std::fs::write(from.join("Contents/Resources/deep/licences.txt"), b"licences").unwrap();
    mark_quarantined(&from.join("Contents/Resources/deep/licences.txt"));
    let to = folder.join("Applications").join(".Cursio.app.installing-1");
    std::fs::create_dir_all(to.parent().unwrap()).unwrap();
    let copied = copy_with_ditto(&from, &to, &AtomicBool::new(false), &mut |_| {}).unwrap();
    assert_eq!(copied, Copied::Whole);
    assert_eq!(std::fs::read_link(to.join("Contents/Frameworks/link")).unwrap(), PathBuf::from("../MacOS/cursio"), "a link was turned into a file");
    let mode = std::fs::metadata(to.join("Contents/MacOS/cursio")).unwrap().permissions().mode();
    assert_eq!(mode & 0o111, 0o111, "the program lost its executable bit: {mode:o}");
    assert_eq!(tree_bytes(&from), tree_bytes(&to));
    // Whatever `ditto` does with the mark, the copy is cleaned of it: at the folder, at the program and at a file deep inside, and the link is not followed.
    Real.clean(&to);
    assert!(!has_quarantine(&to), "the copy still carries the quarantine mark");
    assert!(!has_quarantine(&to.join("Contents/MacOS/cursio")), "the program of the copy still carries the quarantine mark");
    assert!(!has_quarantine(&to.join("Contents/Resources/deep/licences.txt")), "a file deep in the copy still carries the quarantine mark");
    assert_eq!(remove_quarantine_below(&to), 0, "nothing was left to take off");
    // And the image is untouched: it is what the person has allowed.
    assert!(has_quarantine(&from) && has_quarantine(&from.join("Contents/MacOS/cursio")) && has_quarantine(&from.join("Contents/Resources/deep/licences.txt")));
}

#[test]
fn a_copy_that_is_stopped_ends_at_once_and_says_stopped() {
    let folder = crate::testkit::scratch::fresh("install-ditto-stop");
    let from = make_app(&folder.join("image"), "0.1.0-alpha.9", &[9u8; 100_000]);
    let to = folder.join("made");
    let stopped = copy_with_ditto(&from, &to, &AtomicBool::new(true), &mut |_| {}).unwrap();
    assert_eq!(stopped, Copied::Stopped);
}

#[test]
fn a_copy_of_something_that_is_not_there_fails_in_the_systems_words() {
    let folder = crate::testkit::scratch::fresh("install-ditto-missing");
    let error = copy_with_ditto(&folder.join("nothing.app"), &folder.join("made"), &AtomicBool::new(false), &mut |_| {}).unwrap_err();
    assert!(!crate::io_words::why(&error).contains("os error"), "{error}");
    assert!(!folder.join("made").exists());
}

#[test]
fn the_failures_of_ditto_are_told_by_their_cause_and_never_with_a_path() {
    for (said, want) in [
        ("ditto: /Applications/.Cursio.app.installing-1/x: No space left on device\n", io::ErrorKind::StorageFull),
        ("ditto: /Applications/.Cursio.app.installing-1: Permission denied\n", io::ErrorKind::PermissionDenied),
        ("ditto: /Applications/x: Operation not permitted\n", io::ErrorKind::PermissionDenied),
        ("ditto: /Volumes/Cursio: Read-only file system\n", io::ErrorKind::ReadOnlyFilesystem),
        ("ditto: /nowhere: No such file or directory\n", io::ErrorKind::NotFound),
    ] {
        assert_eq!(ditto_failure(said, Some(1)).kind(), want, "{said}");
    }
    let other = ditto_failure("ditto: /x/y: Something nobody has a word for\n", Some(1));
    assert_eq!(other.to_string(), "Something nobody has a word for");
    assert!(ditto_failure("", Some(3)).to_string().contains('3'));
}

#[test]
fn a_finished_copy_goes_to_an_empty_place_with_one_move() {
    let folder = crate::testkit::scratch::fresh("install-place-empty");
    let made = make_app(&folder.join("made"), "0.1.0-alpha.9", b"new");
    let target = folder.join("Cursio.app");
    put_in_place(&made, &target).unwrap();
    assert_eq!(std::fs::read(target.join("Contents/MacOS/cursio")).unwrap(), b"new");
    assert!(!made.exists());
}

#[test]
fn a_finished_copy_is_exchanged_for_the_old_one_and_the_old_one_is_gone_after() {
    let folder = crate::testkit::scratch::fresh("install-place-swap");
    let old = make_app(&folder.join("there"), "0.1.0-alpha.8", b"old");
    let made = folder.join("there").join(".Cursio.app.installing-1");
    let fresh = make_app(&folder.join("fresh"), "0.1.0-alpha.9", b"new");
    std::fs::rename(&fresh, &made).unwrap();
    put_in_place(&made, &old).unwrap();
    assert_eq!(std::fs::read(old.join("Contents/MacOS/cursio")).unwrap(), b"new");
    assert!(Plist(&std::fs::read_to_string(old.join("Contents/Info.plist")).unwrap()).get("CFBundleShortVersionString").is_some_and(|version| version == "0.1.0-alpha.9"));
    assert!(!made.exists(), "the old app was left behind under the temporary name");
    let leftovers: Vec<_> = std::fs::read_dir(folder.join("there")).unwrap().flatten().map(|entry| entry.file_name()).collect();
    assert_eq!(leftovers, [OsString::from("Cursio.app")]);
}

#[test]
fn the_name_of_a_copy_in_the_making_is_hidden_and_belongs_to_one_run() {
    let name = made_name(&app(), 4242);
    assert_eq!(name, ".Cursio.app.installing-4242");
    assert!(!name.ends_with(".app"), "a name that ends in .app would be a program that the system lists and starts");
}

// ---- what the installer must never do ----------------------------------------------------------------------------------------------------------------------

/// The text of a source file with its comments and its tests left out, which is what runs.
fn code_of(path: &str) -> String {
    let text = crate::testkit::sources::rust_files().get(path).unwrap_or_else(|| panic!("{path} is not a source file of the program"));
    // A file may declare its tests near the top (`#[cfg(test)] mod tests;`): that line is no end of the code.
    let without_the_module = text.replace("#[cfg(test)]\nmod tests;", "");
    let before_tests = without_the_module.split("#[cfg(test)]").next().unwrap_or(&without_the_module).to_string();
    before_tests.lines().filter(|line| !line.trim_start().starts_with("//")).collect::<Vec<_>>().join("\n")
}

#[test]
fn the_installer_never_touches_the_server_the_workspace_the_network_or_a_process_that_is_not_its_own() {
    for path in ["src/install_from_image.rs", "src/install_from_image_ui.rs"] {
        let code = code_of(path);
        for word in [
            "server::", "Session::", "connect_or_inside", "workspace::", "Workspace", "shell::", "Config::save", "State::save", "state::", "reqwest", "TcpStream", "UdpSocket", "curl",
            "http://", "https://", "libc::kill", "killpg", "pkill", "killall", "osascript", "\"-force\"", "forceUnmount", "Keychain", "security find", "auth.json", "credentials",
        ] {
            assert!(!code.contains(word), "{path} names `{word}`: the install must not touch it");
        }
    }
}
