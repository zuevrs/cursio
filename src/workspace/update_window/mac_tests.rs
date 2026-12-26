//! The update from the window on a Mac, the whole way through the window (`update_window/mac.rs`): the dmg that the download kept is opened and its app copied out, the copy is asked who it is, the card says that it is
//! ready, and a window that cannot be seen replaces its own app, starts the helper and quits; and every step that can fail says why on the card and leaves the old app in its place. The windows are GPUI's test
//! platform on folders of the test's own. `hdiutil` and `ditto` are stand-ins that the test writes, the new app is a program that answers as a build does, and the helper that opens the new app is a stand-in
//! for `sh` that only writes what it was given: nothing here opens a real image, starts a real app, or reads or writes a file of the person who runs the tests. The dmg stands where the download keeps it,
//! with the `.sha256` that the download made beside it, and a press looks at it again before anything is opened (`update_download.rs`): `curl` is a stand-in that serves only what a test puts in the folder
//! `serve` (the release's own files, or none) and writes a line to the log for each start, and the signed lists are the fixtures of `signed`, whose key is given to the window for the test.

#![cfg(unix)]

use super::*;
use crate::mac_install::kit::{Ditto, Hdiutil, ditto, hdiutil, image_with, put_app, sq};
use crate::mac_install::{self, Programs};
use crate::testkit::scratch::fresh;
use crate::testkit::stage::executable;
use crate::testkit::update_check::signed::fixtures::{DL_KEY, DL_LIST, DL_LIST_SIG, DL_LIST_WRONG_SUM, DL_LIST_WRONG_SUM_SIG};
use crate::testkit::update_check::signed::use_key_in_this_test;
use crate::update_check::signed::Trust;
use crate::update_check::{self, Record, download};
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

// What the window does where the place or the disk is no longer as it was when the card was ready: the tests of it use the kit and the stand-ins of this file.
mod recover;
// A wait for a quiet moment that the person took after the card had asked about a program of the quick terminal.
mod held_idle;
// Text that was changed in a file and not saved, and the restart.
mod held_text;
// A program of the quick terminal that took the place of the one the card asked about.
mod replaced;

/// What the dmg that the download kept holds.
enum Image {
    /// One app of the version that was meant, speaking the language numbered so.
    Good(u32),
    /// One app that says it is another version.
    Version(&'static str),
    /// No app at all.
    NoApp,
}

/// The places of a test: the app that runs (with a space in its folder's name), the data folder of the notice, the dmg where the download keeps it, the release's files that the stand-in for `curl`
/// serves, and what the stand-ins write.
struct Kit {
    dir: PathBuf,
    app: PathBuf,
    root: PathBuf,
    dmg: PathBuf,
    log: PathBuf,
    arguments: PathBuf,
    /// The version that is out: `NEWEST`, or another where the signed lists of the fixtures are the ones that name its file.
    version: &'static str,
    curl: PathBuf,
    serve: PathBuf,
}

fn kit(name: &str, image: Image) -> Kit {
    kit_for(name, image, NEWEST)
}

/// The kit of the release `version`: its dmg stands at `updates/TAG/NAME` of the data folder, with the sum that the download wrote beside it, and the stand-in for `curl` has nothing to serve.
fn kit_for(name: &str, image: Image, version: &'static str) -> Kit {
    let dir = fresh(name);
    let (app, root) = (dir.join("My Apps").join("Cursio.app"), dir.join("Data folder"));
    let dmg = download::updates_dir(&root).join(download::tag_for(version).unwrap()).join(download::asset_name(version));
    std::fs::create_dir_all(dmg.parent().unwrap()).unwrap();
    put_app(&dir.join("My Apps"), "Cursio.app", INSTALLED, crate::wire::VERSION);
    image_with(&dmg, &[]);
    keep_sum_of(&dmg);
    let contents = PathBuf::from(format!("{}.contents", dmg.display()));
    match image {
        Image::Good(wire) => put_app(&contents, "Cursio.app", version, wire),
        Image::Version(other) => put_app(&contents, "Cursio.app", other, crate::wire::VERSION),
        Image::NoApp => {}
    }
    let (log, serve) = (dir.join("log.txt"), dir.join("serve"));
    std::fs::create_dir_all(&serve).unwrap();
    let curl = stand_in_curl(&dir.join("curl"), &serve, &log);
    Kit { log, arguments: dir.join("helper-arguments.bin"), dir, app, root, dmg, version, curl, serve }
}

/// The `.sha256` that a download writes beside its file, for the bytes that the file holds now.
fn keep_sum_of(file: &Path) {
    use sha2::{Digest as _, Sha256};
    let sum: String = Sha256::digest(std::fs::read(file).unwrap()).iter().map(|byte| format!("{byte:02x}")).collect();
    let name = file.file_name().unwrap().to_string_lossy().into_owned();
    std::fs::write(file.with_file_name(format!("{name}.sha256")), format!("{sum}  {name}\n")).unwrap();
}

/// GitHub as one `curl`: the head of a file that is in `serve` is a redirect to the asset host and the head of any other is a 404, and the get of a file writes what `serve` holds under that name.
/// Each start writes a line (`curl` and its arguments) to `log`, so that a test sees whether the network was asked at all.
fn stand_in_curl(path: &Path, serve: &Path, log: &Path) -> PathBuf {
    let (serve, log) = (sq(serve), sq(log));
    executable(
        path,
        format!(
            r#"#!/bin/sh
echo "curl $*" >> {log}
head=no; out=; url=
while [ $# -gt 0 ]; do
  case "$1" in
    --head) head=yes ;;
    -o) shift; out="$1" ;;
    -C) shift ;;
    --) shift; url="$1"; break ;;
  esac
  shift
done
name="${{url##*/}}"
if [ "$head" = yes ]; then
  if [ ! -f {serve}/"$name" ]; then printf 'HTTP/2 404 \r\n\r\n'; exit 0; fi
  printf 'HTTP/2 302 \r\nlocation: https://release-assets.githubusercontent.com/asset/%s\r\n\r\n' "$name"
  exit 0
fi
cat {serve}/"$name" > "$out" || exit 23
"#
        ),
    )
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
        mac_install::staged(&self.root, &self.app, self.version).unwrap()
    }

    /// The starts of the stand-in for `curl`, from the log.
    fn curl_starts(&self) -> Vec<String> {
        self.lines().into_iter().filter(|line| line.starts_with("curl ")).collect()
    }
}

/// A window that can replace its app (`mac`), has been told that the version of the kit is out and that its file was downloaded whole (the dmg of the kit, with its sum), and has the settings `config`.
fn open(cx: &mut TestAppContext, kit: &Kit, config: &str, programs: Programs) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let (file, app, curl, version) = (kit.root.join("update.json"), kit.app.clone(), kit.curl.clone(), kit.version);
    let config = Config::parse(config).expect("a config");
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "agent", window, cx);
        ws.config = config;
        ws.update.installed = INSTALLED.to_string();
        ws.update.repo = Some(REPO.to_string());
        ws.update.path = file;
        ws.update.mac_origin = mac_install::origin_of(&app);
        ws.update.mac = Some(app);
        ws.update.programs = programs;
        ws.update.program = Some(curl.into_os_string());
        let downloaded = download::tag_for(version).unwrap();
        ws.update.learn(Record { answered: update_check::now(), newest: version.to_string(), downloaded, ..Record::default() });
        ws.update.see_download();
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
    // The file was whole and this build holds no key: it was looked at again on the disk, the network was asked for nothing (an alpha with no signature is taken as it always was), and the
    // card says nothing of a signature that this build cannot check.
    assert!(kit.curl_starts().is_empty(), "{lines:?}");
    assert_eq!(detail(cx, &view), Phase::Ready(Language::Same).sentence());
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
    let pending = std::fs::read_to_string(mac_install::pending_file(&kit.root)).unwrap();
    assert_eq!(pending.lines().next(), Some(NEWEST));
    assert_eq!(pending, format!("{}\n", words[13]));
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
    let new_notice = || Notice { installed: INSTALLED.to_string(), repo: Some(REPO.to_string()), mac: Some(PathBuf::from("/Applications/Cursio.app")), ..Notice::default() };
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
    let mut notice = Notice { path: dir.join("update.json"), installed: INSTALLED.to_string(), ..Notice::default() };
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

/// What the card says under its first line.
fn detail(cx: &mut TestAppContext, view: &Entity<Workspace>) -> String {
    cx.update(|cx| {
        let ws = view.read(cx);
        ws.update_card_detail(&ws.update.card)
    })
}

/// The version whose file, in the signed lists of the fixtures, is the three bytes `abc`.
const SIGNED_VERSION: &str = "9.9.9";

/// The kit of that release: its dmg is `abc`, with the sum that the download made beside it, and nothing else is kept.
fn kit_of_the_signed_release(name: &str) -> Kit {
    let kit = kit_for(name, Image::Good(crate::wire::VERSION), SIGNED_VERSION);
    std::fs::write(&kit.dmg, b"abc").unwrap();
    keep_sum_of(&kit.dmg);
    kit
}

fn sum_file_of(kit: &Kit) -> PathBuf {
    let name = kit.dmg.file_name().unwrap().to_string_lossy().into_owned();
    kit.dmg.with_file_name(format!("{name}.sha256"))
}

/// A file that was whole when the download made it, and that the disk changed since, is not opened: a press looks at it again, finds that it is not the file of its sum, and takes it again from
/// the release, and the update goes on only with the file that stands then.
#[gpui_kit::test]
fn a_file_that_the_disk_changed_since_it_was_made_whole_is_fetched_again_before_anything_is_opened(cx: &mut TestAppContext) {
    let kit = kit("mac-window-changed", Image::Good(crate::wire::VERSION));
    let name = kit.dmg.file_name().unwrap().to_string_lossy().into_owned();
    // The release has the file as it was made; the copy on the disk gained a byte.
    std::fs::copy(&kit.dmg, kit.serve.join(&name)).unwrap();
    std::fs::copy(sum_file_of(&kit), kit.serve.join(format!("{name}.sha256"))).unwrap();
    let made = std::fs::read(&kit.dmg).unwrap();
    std::fs::write(&kit.dmg, [made.clone(), b"x".to_vec()].concat()).unwrap();
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    assert_eq!(std::fs::read(&kit.dmg).unwrap(), made, "the file that stands is the release's, not the one that the disk changed");
    let starts = kit.curl_starts();
    assert_eq!(starts.iter().filter(|line| line.contains(" -o ")).count(), 2, "the sum and the file were asked for again: {starts:?}");
    let lines = kit.lines();
    assert_eq!(lines.iter().filter(|line| line.starts_with("hdiutil attach ")).count(), 1, "the image was opened once, after the file stood again: {lines:?}");
    assert_eq!(kit.version_of(&kit.stage()), NEWEST);
}

/// Where another window holds the folder of the downloads the file cannot be looked at, and a file that stands whole is then not one that was checked at this press: nothing is opened, and the
/// card says to try again.
#[gpui_kit::test]
fn a_press_that_cannot_look_at_the_file_because_another_window_holds_the_folder_opens_nothing(cx: &mut TestAppContext) {
    let kit = kit("mac-window-busy", Image::Good(crate::wire::VERSION));
    let _held = download::take(&download::updates_dir(&kit.root)).unwrap().expect("the lock was free");
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let stopped = to_ready(cx, handle, &view);
    assert_eq!(stopped, Some(Phase::Failed(tr!(ANOTHER_WINDOW_WORDS).to_string())), "the update stopped and said why");
    assert!(kit.lines().is_empty(), "nothing was opened and nothing was asked of the network: {:?}", kit.lines());
    assert!(!kit.stage().exists());
    assert_eq!(kit.version_of(&kit.app), INSTALLED);
    assert!(dmg_stands(&kit), "the file that another window may be taking is left alone");
}

fn dmg_stands(kit: &Kit) -> bool {
    kit.dmg.is_file() && sum_file_of(kit).is_file()
}

/// Where the file is there and the release's signed list has to be asked for again, and it cannot be (no pair of it was kept, and `curl` does not start): the file is not taken for one that was
/// checked at this press. Nothing is opened, the card says to try again, and the file stays for the next press, which asks again.
#[gpui_kit::test]
fn a_file_whose_signed_list_cannot_be_asked_for_again_is_left_in_place_and_nothing_is_opened(cx: &mut TestAppContext) {
    let _key = use_key_in_this_test(DL_KEY);
    let kit = kit_of_the_signed_release("mac-window-no-road");
    std::fs::remove_file(&kit.curl).unwrap();
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let stopped = to_ready(cx, handle, &view);
    assert_eq!(stopped, Some(Phase::Failed(tr!(UNCHECKED_AGAIN_WORDS).to_string())), "the update stopped and said why");
    assert!(kit.lines().is_empty(), "nothing was opened: {:?}", kit.lines());
    assert!(!kit.stage().exists());
    assert_eq!(kit.version_of(&kit.app), INSTALLED);
    assert!(dmg_stands(&kit), "a file that a road that is down could not vouch for is not thrown away: the next press asks again");
    assert!(detail(cx, &view).contains(tr!(UNCHECKED_AGAIN_WORDS)), "the card says why: {}", detail(cx, &view));
}

/// A release whose list was signed by the key and names the file: the pair that vouched for it is kept beside it, so a press settles it with no network, and the card says that it is signed.
#[gpui_kit::test]
fn a_release_whose_signed_list_names_the_file_is_opened_with_no_network_and_the_card_says_it_is_signed(cx: &mut TestAppContext) {
    let _key = use_key_in_this_test(DL_KEY);
    let kit = kit_of_the_signed_release("mac-window-signed");
    let folder = kit.dmg.parent().unwrap().to_path_buf();
    std::fs::write(folder.join("SHA256SUMS"), DL_LIST).unwrap();
    std::fs::write(folder.join("SHA256SUMS.sig"), DL_LIST_SIG).unwrap();
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    assert!(kit.curl_starts().is_empty(), "the kept pair settles it: {:?}", kit.curl_starts());
    assert_eq!(detail(cx, &view), format!("{} {}", Phase::Ready(Language::Same).sentence(), trust_words(Trust::Signed).unwrap()));
    assert_eq!(cx.update(|cx| view.read(cx).update.record.download_trust.clone()), "signed", "the page says the same as the card");
    assert_eq!(kit.version_of(&kit.stage()), SIGNED_VERSION);
    assert_eq!(kit.version_of(&kit.app), INSTALLED, "nothing is replaced before the press");
}

/// A file whose signed list gives it another checksum than the one beside it is not opened, and it is not kept: the update stops with the words of that, and the next press fetches it again.
#[gpui_kit::test]
fn a_whole_file_that_the_signed_list_does_not_stand_behind_is_removed_and_nothing_is_opened(cx: &mut TestAppContext) {
    let _key = use_key_in_this_test(DL_KEY);
    let kit = kit_of_the_signed_release("mac-window-not-signed-for");
    std::fs::write(kit.serve.join("SHA256SUMS"), DL_LIST_WRONG_SUM).unwrap();
    std::fs::write(kit.serve.join("SHA256SUMS.sig"), DL_LIST_WRONG_SUM_SIG).unwrap();
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let words = download::Failure::NotTheSigned.words();
    // MENDED to the new fact: the card says the stop in the words of the window (`Failure::shown`); the record keeps the English sentence as its key, and the page's standing is told that one.
    let shown = download::Failure::NotTheSigned.shown();
    let stopped = to_ready(cx, handle, &view);
    assert!(matches!(&stopped, Some(Phase::Failed(said)) if said == &shown), "{stopped:?}");
    assert!(!kit.dmg.exists() && !sum_file_of(&kit).exists(), "the file that the signed list does not stand behind is not kept");
    let lines = kit.lines();
    assert!(!lines.iter().any(|line| line.starts_with("hdiutil ")), "nothing was opened: {lines:?}");
    assert!(!kit.stage().exists());
    assert_eq!(kit.version_of(&kit.app), INSTALLED);
    assert!(detail(cx, &view).contains(&shown), "the card says why: {}", detail(cx, &view));
    assert_eq!(cx.update(|cx| view.read(cx).update_standing()), Standing::Failed(words), "and so does the page");
    // A stop is the person's to press again: looked at again, nothing is begun.
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto(cx)));
    settle(cx, handle);
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))));
}

/// A release that has no signature at all (an alpha of before signing), met by a build that holds the key and asks for none from that version: it is taken, as it always was, and the card says in so
/// many words that it is not signed.
#[gpui_kit::test]
fn a_release_with_no_signature_is_opened_and_the_card_says_it_is_not_signed(cx: &mut TestAppContext) {
    let _key = use_key_in_this_test(DL_KEY);
    let kit = kit_of_the_signed_release("mac-window-unsigned");
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    let starts = kit.curl_starts();
    assert_eq!(starts.len(), 1, "one head, for the signature, which the release does not have: {starts:?}");
    assert!(starts[0].contains("SHA256SUMS.sig"), "{starts:?}");
    assert_eq!(detail(cx, &view), format!("{} {}", Phase::Ready(Language::Same).sentence(), trust_words(Trust::Unsigned).unwrap()));
    assert_eq!(cx.update(|cx| view.read(cx).update.record.download_trust.clone()), "unsigned");
    assert_eq!(kit.version_of(&kit.stage()), SIGNED_VERSION);
}

/// The card says of the signature what the record kept for the file of that version, and nothing where it kept none.
#[test]
fn the_card_says_of_the_signature_only_what_the_record_kept_for_the_file_of_that_version() {
    let tag = download::tag_for(NEWEST).unwrap();
    let notice = |trust: &str| Notice { record: Record { downloaded: tag.clone(), download_trust: trust.to_string(), ..Record::default() }, ..Notice::default() };
    assert_eq!(notice("signed").download_trust(NEWEST), Trust::Signed);
    assert_eq!(notice("unsigned").download_trust(NEWEST), Trust::Unsigned);
    assert_eq!(notice("").download_trust(NEWEST), Trust::Unchecked, "a build with no key kept no word");
    assert_eq!(notice("signed").download_trust("0.1.0-alpha.9"), Trust::Unchecked, "a word that was kept for the file of another version is not this one's");
    assert_eq!(notice("signed").download_trust("../other"), Trust::Unchecked, "and a version that is no name of a file has none");
    assert_eq!(trust_words(Trust::Unchecked), None);
    assert!(trust_words(Trust::Signed).is_some() && trust_words(Trust::Unsigned).is_some());
    assert_ne!(trust_words(Trust::Signed), trust_words(Trust::Unsigned), "a signed release and one with no signature are told apart");
}

// ---- a program of the quick terminal holds the restart ----------------------------------------------------------------------------

/// A terminal that stands for the shell of the quick terminal's panel, told to the window as the shell tells it, with `program` in front of it. It is a plain terminal of a session that is closed: no
/// shell runs, and what is in front is said by hand.
fn a_shell_of_the_panel(cx: &mut TestAppContext, view: &Entity<Workspace>, program: &str) -> Entity<Terminal> {
    let session = cx.update(|cx| view.read(cx).session.clone());
    let id = session.new_pane_id();
    let palette = crate::theme::Theme::new(crate::theme::Appearance::Dark).term;
    let terminal = cx.update(|cx| cx.new(|cx| Terminal::spawn(&session, id, None, None, 100, palette, cx)));
    session.unregister(id);
    cx.update(|cx| view.update(cx, |ws, _| ws.set_panel_shell(terminal.downgrade())));
    runs(cx, &terminal, program);
    terminal
}

/// What the shell of the panel is told is in front of it: a program, or its own prompt.
fn runs(cx: &mut TestAppContext, terminal: &Entity<Terminal>, program: &str) {
    cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.process_is(program, cx)));
}

/// A press on the button of the card (`Restart to update`), and what follows it.
fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.update_press(0, window, cx))).expect("the window is open");
    settle(cx, handle);
}

/// A press with no time after it, as a double press is: `press` settles the window, and that moves the clock past the time that the line takes to be read.
fn press_at_once(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<Workspace>) {
    handle.update(cx, |_, window, cx| view.update(cx, |ws, cx| ws.update_press(0, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

/// Whether the app of the window was replaced, the helper started, or anything of the stage used: what a restart that was not begun leaves untouched.
fn nothing_moved(kit: &Kit) -> bool {
    kit.version_of(&kit.app) == INSTALLED && kit.stage().is_dir() && helper_words(kit, false).is_empty() && !mac_install::pending_file(&kit.root).exists()
}

/// A program of the quick terminal's shell ends with the restart (the app hangs the shell up as it quits), where the panes of the window stay in the session server. The card says so on its own line and
/// moves nothing: the app that runs is as it was and no helper is started. A double press answers nothing; the press after the line could be read goes on, and the window quits once.
#[gpui_kit::test]
fn a_program_of_the_quick_terminal_makes_the_card_ask_before_anything_is_moved_and_the_press_after_the_reading_goes_on(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let kit = kit("mac-window-held", Image::Good(crate::wire::VERSION));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    let _shell = a_shell_of_the_panel(cx, &view, "sleep");
    // The press asks: the card is back at its button with the one line, and nothing is moved.
    press_at_once(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the card stays at its button");
    assert_eq!(detail(cx, &view), tr!(HELD_WORDS));
    assert!(nothing_moved(&kit), "the app is where it was, the stage is whole and no helper was started");
    assert_eq!(quits.get(), 0);
    assert!(!cx.update(|cx| view.read(cx).update_is_leaving()));
    // A double press answers nothing: the line stands.
    crate::widgets::advance_clock(READ_FOR / 2);
    press_at_once(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)));
    assert_eq!(detail(cx, &view), tr!(HELD_WORDS));
    assert!(nothing_moved(&kit) && quits.get() == 0);
    // The press after the line could be read is the answer: the new app is put in place, the helper is started and the window quits, once.
    crate::widgets::advance_clock(READ_FOR);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving));
    assert!(cx.update(|cx| view.read(cx).update_is_leaving()), "the shell is told, by this, that the question was put and answered");
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(quits.get(), 1);
    assert!(!helper_words(&kit, true).is_empty(), "the helper that opens the new app was started");
    // Pressed again while it leaves, nothing starts twice.
    press(cx, handle, &view);
    assert_eq!(quits.get(), 1);
}

/// The question is for a program that runs: one that ended since the card asked takes the line away as the card is drawn, and the press goes on at once.
#[gpui_kit::test]
fn a_program_that_ended_since_the_card_asked_takes_the_line_away_and_the_next_press_goes_on(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let kit = kit("mac-window-held-over", Image::Good(crate::wire::VERSION));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    let shell = a_shell_of_the_panel(cx, &view, "sleep");
    press(cx, handle, &view);
    assert_eq!(detail(cx, &view), tr!(HELD_WORDS));
    // The shell is at its prompt again; the card is drawn.
    runs(cx, &shell, "zsh");
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_question_refresh(cx)));
    assert_eq!(detail(cx, &view), Phase::Ready(Language::Same).sentence(), "the card says its sentence of the step again");
    // Not even the time to read is needed: nothing runs, so nothing is asked.
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving));
    assert_eq!(quits.get(), 1);
    assert_eq!(kit.version_of(&kit.app), NEWEST);
}

/// A program of the quick terminal and review comments that no prompt has taken are both lost with the restart: the card asks about the program on its own line, the window asks about the comments
/// after it, and the yes to the program stands while the comments are asked about, so that nothing is asked twice and nothing is moved before both are answered.
#[gpui_kit::test]
fn a_program_and_review_comments_are_each_asked_about_once_before_anything_is_moved(cx: &mut TestAppContext) {
    let _clock = crate::widgets::step_clock_in_test();
    let kit = kit("mac-window-held-and-comments", Image::Good(crate::wire::VERSION));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    let _shell = a_shell_of_the_panel(cx, &view, "sleep");
    cx.update(|cx| view.update(cx, |ws, _| ws.review_for_test(PathBuf::from("/some/project"), 2, 0)));
    // The program is asked about first, on the card's own line.
    press_at_once(cx, handle, &view);
    assert_eq!(detail(cx, &view), tr!(HELD_WORDS));
    assert!(nothing_moved(&kit) && quits.get() == 0);
    // Its yes brings the question of the comments, and the line of the card stays as it was: the program is not asked about a second time.
    crate::widgets::advance_clock(READ_FOR);
    press_at_once(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the comments are asked about before anything is moved");
    assert_eq!(detail(cx, &view), tr!(HELD_WORDS), "the yes to the program stands");
    let said = cx.update(|cx| view.read(cx).notes_for_test());
    assert!(said.len() == 1 && said[0].contains("2 comments"), "the window says how many comments go: {said:?}");
    assert!(nothing_moved(&kit) && quits.get() == 0);
    // The press after the time to read that question answers it, and goes on: the new app is put in place, the helper is started and the window quits, once.
    cx.update(|cx| view.update(cx, |ws, _| ws.age_quit_confirm_for_test(Duration::from_secs(1))));
    crate::widgets::advance_clock(READ_FOR);
    press(cx, handle, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving));
    assert_eq!(kit.version_of(&kit.app), NEWEST);
    assert_eq!(quits.get(), 1);
}

/// The start that goes by itself waits for a program of the quick terminal as it waits for a command of an agent, and never asks: the person is not at the window to answer.
#[gpui_kit::test]
fn the_start_that_goes_by_itself_waits_for_a_program_of_the_quick_terminal_and_goes_when_it_has_ended(cx: &mut TestAppContext) {
    let kit = kit("mac-window-held-by-itself", Image::Good(crate::wire::VERSION));
    let (_guard, handle, view) = open(cx, &kit, "install_updates = true\n", kit.programs());
    let quits = count_quits(cx, &view);
    assert_eq!(to_ready(cx, handle, &view), Some(Phase::Ready(Language::Same)));
    let shell = a_shell_of_the_panel(cx, &view, "sleep");
    seen(cx, &view, false);
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "the window cannot be seen, and still the start waits");
    assert_eq!(detail(cx, &view), Phase::Ready(Language::Same).sentence(), "nothing asked: nobody is there to answer");
    assert!(nothing_moved(&kit) && quits.get() == 0);
    runs(cx, &shell, "zsh");
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto(cx)));
    settle(cx, handle);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "the program ended, and the start goes");
    assert_eq!(quits.get(), 1);
}
