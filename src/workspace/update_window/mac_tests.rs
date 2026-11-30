//! The update from the window on a Mac, the whole way through the window (`update_window/mac.rs`): the dmg that the download kept is opened and its app copied out, the copy is asked who it is, the card says that it is
//! ready, and a window that cannot be seen replaces its own app, starts the helper and quits; and every step that can fail says why on the card and leaves the old app in its place. The windows are GPUI's test
//! platform on folders of the test's own. `hdiutil` and `ditto` are stand-ins that the test writes, the new app is a program that answers as a build does, and the helper that opens the new app is a stand-in
//! for `sh` that only writes what it was given: nothing here opens a real image, starts a real app, or reads or writes a file of the person who runs the tests.

#![cfg(unix)]

use super::*;
use crate::mac_install::kit::{Ditto, Hdiutil, ditto, hdiutil, image_with, put_app, sq};
use crate::mac_install::{self, Programs};
use crate::testkit::scratch::fresh;
use crate::testkit::stage::executable;
use crate::update_check::{self, Record};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::popover_kit::window;
use crate::workspace::update_auto_window_tests::{phase, settle};
use crate::workspace::update_notice::Notice;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

const REPO: &str = "cursio-dev/cursio";
const INSTALLED: &str = "0.1.0-alpha.1";
const NEWEST: &str = "0.1.0-alpha.2";

/// What the dmg that the download kept holds.
enum Image {
    /// One app of the version that was meant, speaking the language numbered so.
    Good(u32),
    /// One app that says it is another version.
    Version(&'static str),
    /// No app at all.
    NoApp,
}

/// The places of a test: the app that runs (with a space in its folder's name), the data folder of the notice, the dmg and what the stand-ins write.
struct Kit {
    dir: PathBuf,
    app: PathBuf,
    root: PathBuf,
    dmg: PathBuf,
    log: PathBuf,
    arguments: PathBuf,
}

fn kit(name: &str, image: Image) -> Kit {
    let dir = fresh(name);
    let (app, root, dmg) = (dir.join("My Apps").join("Cursio.app"), dir.join("Data folder"), dir.join("Cursio-0.1.0-alpha.2-arm64.dmg"));
    put_app(&dir.join("My Apps"), "Cursio.app", INSTALLED, crate::wire::VERSION);
    image_with(&dmg, &[]);
    let contents = PathBuf::from(format!("{}.contents", dmg.display()));
    match image {
        Image::Good(wire) => put_app(&contents, "Cursio.app", NEWEST, wire),
        Image::Version(version) => put_app(&contents, "Cursio.app", version, crate::wire::VERSION),
        Image::NoApp => {}
    }
    Kit { log: dir.join("log.txt"), arguments: dir.join("helper-arguments.bin"), dir, app, root, dmg }
}

impl Kit {
    fn programs(&self) -> Programs {
        Programs {
            hdiutil: hdiutil(&self.dir.join("hdiutil"), &self.log, Hdiutil { refuses: false, busy: 0 }),
            ditto: ditto(&self.dir.join("ditto"), &self.log, Ditto::Copies),
            open: self.dir.join("no-open"),
            sh: executable(&self.dir.join("sh"), format!("#!/bin/sh\nprintf '%s\\0' \"$@\" > {}\n", sq(&self.arguments))),
            detach_pause: Duration::from_millis(1),
        }
    }

    fn lines(&self) -> Vec<String> {
        std::fs::read_to_string(&self.log).unwrap_or_default().lines().map(str::to_string).collect()
    }

    /// The version that the app at `app` says it is in its plist.
    fn version_of(&self, app: &Path) -> String {
        let text = std::fs::read_to_string(app.join("Contents").join("Info.plist")).unwrap_or_default();
        let after = text.split("<key>CFBundleShortVersionString</key><string>").nth(1).unwrap_or("");
        after.split('<').next().unwrap_or("").to_string()
    }

    fn stage(&self) -> PathBuf {
        mac_install::staged(&self.root, &self.app, NEWEST).unwrap()
    }
}

/// A window that can replace its app (`mac`), has been told that `NEWEST` is out, has the settings `config` and has the file of that version `whole` (the dmg of the kit) or not.
fn open(cx: &mut TestAppContext, kit: &Kit, config: &str, programs: Programs) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (file, app, dmg) = (kit.root.join("update.json"), kit.app.clone(), kit.dmg.clone());
    let config = Config::parse(config).expect("a config");
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "agent", window, cx);
        ws.config = config;
        ws.update.installed = INSTALLED.to_string();
        ws.update.repo = Some(REPO.to_string());
        ws.update.path = file;
        ws.update.mac = Some(app);
        ws.update.programs = programs;
        ws.update.learn(Record { answered: update_check::now(), newest: NEWEST.to_string(), ..Record::default() });
        ws.update.standing = Standing::Whole(dmg);
        ws
    });
    settle(cx, handle);
    (guard, handle, view)
}

/// How many times the window has asked to quit.
fn count_quits(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Rc<Cell<usize>> {
    let quits = Rc::new(Cell::new(0));
    let counted = quits.clone();
    cx.update(|cx| {
        cx.subscribe(view, move |_, event: &WorkspaceEvent, _| {
            if matches!(event, WorkspaceEvent::Quit) {
                counted.set(counted.get() + 1);
            }
        })
        .detach();
    });
    quits
}

/// The window says that it can be seen, or cannot.
fn seen(cx: &mut TestAppContext, view: &Entity<Workspace>, in_sight: bool) {
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto_seen(in_sight, cx)));
}

/// What the helper was given, as the stand-in for `sh` wrote it: every word ended by a NUL. The helper is a process of its own that runs after the window has asked to quit, so what it wrote is waited
/// for, as long as a slow Mac needs, where `expected` says that it must be there.
fn helper_words(kit: &Kit, expected: bool) -> Vec<String> {
    let until = std::time::Instant::now() + Duration::from_secs(60);
    loop {
        let bytes = std::fs::read(&kit.arguments).unwrap_or_default();
        if !expected || bytes.last() == Some(&0) || std::time::Instant::now() >= until {
            let mut words: Vec<String> = bytes.split(|byte| *byte == 0).map(|word| String::from_utf8_lossy(word).into_owned()).collect();
            words.pop();
            return words;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// The update is begun by a window in sight, and goes as far as `Ready`.
fn to_ready(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) -> Option<Phase> {
    seen(cx, view, true);
    settle(cx, handle);
    phase(cx, view)
}

#[gpui_kit::test]
fn a_window_that_can_replace_its_app_opens_the_dmg_checks_the_new_app_and_waits_for_a_press(cx: &mut TestAppContext) {
    let kit = kit("mac-window-ready", Image::Good(crate::wire::VERSION));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    // The row of Cursio has the button that updates from the window, and not the one that opens a page.
    assert_eq!(cx.update(|cx| view.read(cx).update.card.first().map(|row| row.action.clone())), Some(Action::InWindow));
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    // The copy is in the stage, whole, and the app that runs is as it was: nothing is replaced before the press.
    assert!(kit.stage().is_dir());
    assert_eq!(kit.version_of(&kit.app), INSTALLED);
    assert_eq!(kit.version_of(&kit.stage()), NEWEST);
    // The image was opened once and let go once, and nothing else was started.
    let lines = kit.lines();
    assert_eq!(lines.iter().filter(|line| line.starts_with("hdiutil attach ")).count(), 1, "{lines:?}");
    assert_eq!(lines.iter().filter(|line| line.starts_with("hdiutil detach ")).count(), 1, "{lines:?}");
    assert!(helper_words(&kit, false).is_empty(), "no helper before the press");
    // The card says where the old app is kept, once the new one is there.
    let note = cx.update(|cx| {
        let ws = view.read(cx);
        ws.update_inside_note(&ws.update.card)
    });
    assert_eq!(note, Some(WAY_BACK_NOTE));
    // A window in sight is left as it is, however often it is looked at.
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto(cx)));
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)));
}

#[gpui_kit::test]
fn a_window_that_cannot_be_seen_replaces_its_app_starts_the_helper_and_quits_once(cx: &mut TestAppContext) {
    let kit = kit("mac-window-go", Image::Good(crate::wire::VERSION));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    seen(cx, &view, false);
    settle(cx, handle);
    // The new app is in the place and the old one is kept beside the rest of what the update keeps, not deleted.
    assert_eq!(kit.version_of(&kit.app), NEWEST, "the new app is in the place of the one that ran");
    let way_back = mac_install::previous_of(&kit.root, &kit.app).unwrap();
    assert_eq!(kit.version_of(&way_back), INSTALLED, "the app that ran is the way back");
    assert_eq!(quits.get(), 1, "the window quits once, as a press of Quit does");
    assert_eq!(phase(cx, &view), Some(Phase::Leaving));
    // The helper was started with the places and the marker, for this process to end first, and the marker of a start under way is there for the new build to take away.
    let words = helper_words(&kit, true);
    assert_eq!(words[0], "-c");
    assert_eq!(words[3], std::process::id().to_string(), "the helper waits for this window's process");
    assert_eq!(words[5], kit.app.display().to_string());
    assert_eq!(words[7], way_back.display().to_string());
    assert_eq!(words[9], NEWEST);
    assert_eq!(std::fs::read_to_string(mac_install::pending_file(&kit.root)).unwrap(), format!("{NEWEST}\n"));
    // Looked at again, a window that has gone does not start anything twice.
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto(cx)));
    settle(cx, handle);
    assert_eq!(quits.get(), 1);
}

#[gpui_kit::test]
fn a_dmg_with_no_app_and_one_with_another_version_stop_the_update_with_words_and_leave_the_stage_clean(cx: &mut TestAppContext) {
    for (name, image, words) in [("mac-window-noapp", Image::NoApp, "no app in it"), ("mac-window-other", Image::Version("0.1.0-alpha.9"), "0.1.0-alpha.9")] {
        let kit = kit(name, image);
        let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
        let stopped = to_ready(cx, handle, &view);
        assert!(matches!(&stopped, Some(Phase::Failed(said)) if said.contains(words)), "{name}: {stopped:?}");
        assert_eq!(kit.version_of(&kit.app), INSTALLED, "{name}: the app that runs is as it was");
        assert!(!kit.stage().exists(), "{name}: a copy that is not the build that was meant is not left");
        assert!(helper_words(&kit, false).is_empty(), "{name}");
        // A stop is the person's to press again: it is left as it is, seen or not.
        seen(cx, &view, false);
        settle(cx, handle);
        assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "{name}");
    }
}

#[gpui_kit::test]
fn a_build_of_another_language_waits_for_the_person_and_is_never_started_by_itself(cx: &mut TestAppContext) {
    let kit = kit("mac-window-language", Image::Good(crate::wire::VERSION + 1));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Another { theirs: crate::wire::VERSION + 1 })));
    seen(cx, &view, false);
    settle(cx, handle);
    assert_eq!(kit.version_of(&kit.app), INSTALLED, "the panes would have to end: the person decides");
    assert_eq!(quits.get(), 0);
    assert!(helper_words(&kit, false).is_empty());
}

#[gpui_kit::test]
fn a_helper_that_cannot_be_started_puts_the_old_app_back_and_the_card_says_why(cx: &mut TestAppContext) {
    let kit = kit("mac-window-nohelper", Image::Good(crate::wire::VERSION));
    let mut programs = kit.programs();
    programs.sh = kit.dir.join("no-sh-here");
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", programs);
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    seen(cx, &view, false);
    settle(cx, handle);
    let stopped = phase(cx, &view);
    assert!(matches!(&stopped, Some(Phase::Failed(said)) if said.contains("sh was not found")), "{stopped:?}");
    assert_eq!(kit.version_of(&kit.app), INSTALLED, "the person has the app that ran");
    assert_eq!(kit.version_of(&kit.stage()), NEWEST, "the copy waits in the stage, so that a press can try again");
    assert!(!mac_install::pending_file(&kit.root).exists(), "no marker is left for a start that did not begin");
    assert_eq!(quits.get(), 0, "the window stays");
}

#[gpui_kit::test]
fn a_copy_that_is_gone_when_the_press_comes_stops_the_update_and_moves_nothing(cx: &mut TestAppContext) {
    let kit = kit("mac-window-gone", Image::Good(crate::wire::VERSION));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    std::fs::remove_dir_all(kit.stage().parent().unwrap()).unwrap();
    seen(cx, &view, false);
    settle(cx, handle);
    let stopped = phase(cx, &view);
    assert!(matches!(&stopped, Some(Phase::Failed(said)) if said.contains("not in its folder")), "{stopped:?}");
    assert_eq!(kit.version_of(&kit.app), INSTALLED);
    assert_eq!(quits.get(), 0);
    assert!(helper_words(&kit, false).is_empty());
}

#[gpui_kit::test]
fn a_window_that_cannot_replace_its_app_keeps_the_button_that_opens_the_page_and_says_why_in_one_line(cx: &mut TestAppContext) {
    let kit = kit("mac-window-page", Image::Good(crate::wire::VERSION));
    let (file, dir) = (kit.root.join("update.json"), kit.dir.clone());
    let why = mac_install::Running::Translocated.why();
    let (_guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "agent", window, cx);
        ws.update.installed = INSTALLED.to_string();
        ws.update.repo = Some(REPO.to_string());
        ws.update.path = file;
        ws.update.mac = None;
        ws.update.mac_why = why;
        ws.update.programs = Programs { hdiutil: dir.join("no-hdiutil"), ditto: dir.join("no-ditto"), open: dir.join("no-open"), sh: dir.join("no-sh"), detach_pause: Duration::from_millis(1) };
        ws.update.learn(Record { answered: update_check::now(), newest: NEWEST.to_string(), ..Record::default() });
        ws
    });
    settle(cx, handle);
    let (action, note) = cx.update(|cx| {
        let ws = view.read(cx);
        (ws.update.card.first().map(|row| row.action.clone()), ws.update_inside_note(&ws.update.card))
    });
    assert!(matches!(action, Some(Action::OpenPage(_))), "{action:?}");
    assert_eq!(note, why, "the one line that says why the page is what is offered");
    assert!(note.is_some_and(|words| words.contains("Applications")));
    assert!(kit.lines().is_empty());
}

#[test]
fn a_start_that_did_not_come_up_is_told_on_the_row_of_its_version_once_and_a_note_of_another_version_is_dropped() {
    let learn = |notice: &mut Notice, newest: &str| notice.learn(Record { answered: update_check::now(), newest: newest.to_string(), ..Record::default() });
    let new_notice = || {
        let mut notice = Notice::default();
        notice.installed = INSTALLED.to_string();
        notice.repo = Some(REPO.to_string());
        notice.mac = Some(PathBuf::from("/Applications/Cursio.app"));
        notice
    };
    let said = "the new build did not start, so the old one was put back".to_string();
    // A row for the version that was tried: the update stopped, with the words that the old build was left with, and the card comes up with them.
    let mut notice = new_notice();
    notice.stopped = Some((NEWEST.to_string(), said.clone()));
    learn(&mut notice, NEWEST);
    let inside = notice.inside.as_ref().expect("the update stopped");
    assert_eq!(inside.version, NEWEST);
    assert_eq!(inside.phase, Phase::Failed(said));
    assert_eq!(notice.card.len(), 1);
    assert_eq!(notice.stopped, None, "told once");
    // A note about a version that is not the newest says nothing, and is dropped.
    let mut notice = new_notice();
    notice.stopped = Some(("0.1.0-alpha.0".to_string(), "an old story".to_string()));
    learn(&mut notice, NEWEST);
    assert!(notice.inside.is_none());
    assert_eq!(notice.stopped, None);
    // A window that cannot replace its app has no such row to tell it on: the note waits, which is no harm.
    let mut notice = new_notice();
    notice.mac = None;
    notice.stopped = Some((NEWEST.to_string(), "words".to_string()));
    learn(&mut notice, NEWEST);
    assert!(notice.inside.is_none());
}

#[test]
fn the_new_build_takes_the_marker_away_at_its_start_and_the_old_one_reads_the_note_only_on_a_mac() {
    let dir = fresh("mac-window-see");
    let mut notice = Notice::default();
    notice.path = dir.join("update.json");
    notice.installed = INSTALLED.to_string();
    let root = notice.root();
    let (pending, note) = (mac_install::pending_file(&root), mac_install::note_file(&root));
    std::fs::create_dir_all(pending.parent().unwrap()).unwrap();
    std::fs::write(&pending, format!("{INSTALLED}\n")).unwrap();
    std::fs::write(&note, format!("{NEWEST}\nthe words\n")).unwrap();
    notice.see_mac();
    // A test binary is no app: nothing can be replaced, and no reason is told to a test.
    assert_eq!((notice.mac.clone(), notice.mac_why), (None, None));
    assert!(!notice.installs_itself());
    if cfg!(target_os = "macos") {
        assert!(!pending.exists(), "a build whose version is the marker's says that it came up");
        assert_eq!(notice.stopped, Some((NEWEST.to_string(), "the words".to_string())));
        assert!(!note.exists(), "the note is read once");
    } else {
        assert!(pending.exists() && note.exists() && notice.stopped.is_none(), "no other system has a start of an app to take part in");
    }
    // The marker of another version is not the one of this build, and is left for the build that it names.
    std::fs::write(&pending, format!("{NEWEST}\n")).unwrap();
    notice.see_mac();
    assert!(pending.exists());
}
