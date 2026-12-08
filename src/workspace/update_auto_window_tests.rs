//! The update that goes by itself (`install_updates`, b3517; `update_window.rs`, `Auto`): with the switch on, which it is unless the file says `false`, a file that is whole is opened beside the build that
//! runs with no press of `Update`, and a new build that has answered and speaks the language of the panes that run is made current and started when the window cannot be seen, and not before. A build of
//! another language, an update that stopped, a step that is under way, the switch off and the look off are left as they are. Mended to the new fact (the switch was off unless the file said `true`): a test
//! that wants the switch off says `install_updates = false`, and the one that turns it on starts from that. What holds a start back at a busy moment is walked in `update_busy_tests.rs`. The windows are GPUI's test platform on folders of the test's own with no zip and no build in them: a step
//! that is begun stops at once and says why, so nothing here opens a file of the person who runs the tests or starts a program, and the panes are never ended.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::window;
use super::update_window::{Auto, Inside, Phase, auto_step};
use super::*;
use crate::update_check::download::Standing;
use crate::update_check::{self, Record};
use crate::win_install::Install;
use crate::win_install::says::Language;
use gpui_kit::{AnyWindowHandle, TestAppContext, WindowVisibility};
pub(super) use crate::testkit::steps::settle;

const REPO: &str = "cursio-dev/cursio";
const INSTALLED: &str = "0.1.0-alpha.1";
pub(super) const NEWEST: &str = "0.1.0-alpha.2";

fn another() -> Phase {
    Phase::Ready(Language::Another { theirs: 99 })
}

/// A window that runs from the folders of an install, has been told that `NEWEST` is out and has the settings `config`, with the update at `phase` (none: not begun) and the file of the newest version
/// `whole` or not. The folders and the file are the test's own, in a folder that is new and empty.
pub(super) fn open(cx: &mut TestAppContext, name: &str, config: &str, phase: Option<Phase>, whole: bool) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>) {
    let dir = crate::testkit::scratch::fresh(&format!("update-auto-{name}"));
    let (file, root, zip) = (dir.join("update.json"), dir.join("Cursio"), dir.join("cursio-windows-x64.zip"));
    let config = Config::parse(config).expect("a config");
    let (guard, handle, view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        tab_of(&mut ws, &[1], "agent", window, cx);
        ws.config = config;
        ws.update.installed = INSTALLED.to_string();
        ws.update.repo = Some(REPO.to_string());
        ws.update.path = file;
        ws.update.install = Some(Install::at(root));
        ws.update.learn(Record { answered: update_check::now(), newest: NEWEST.to_string(), ..Record::default() });
        ws.update.standing = if whole { Standing::Whole(zip) } else { Standing::Nothing };
        ws.update.inside = phase.map(|phase| Inside::new(NEWEST, phase));
        ws
    });
    settle(cx, handle);
    (guard, handle, view)
}

pub(super) fn phase(cx: &mut TestAppContext, view: &Entity<Workspace>) -> Option<Phase> {
    cx.update(|cx| view.read(cx).update.inside.as_ref().map(|inside| inside.phase.clone()))
}

/// The window says that it can be seen, or cannot (what the platform tells it when it is minimized, hidden or behind every other window).
fn seen(cx: &mut TestAppContext, view: &Entity<Workspace>, in_sight: bool) {
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto_seen(in_sight, cx)));
}

fn look_again(cx: &mut TestAppContext, view: &Entity<Workspace>) {
    cx.update(|cx| view.update(cx, |ws, cx| ws.update_auto(cx)));
}

#[test]
fn the_step_is_chosen_from_how_far_the_update_has_got_and_whether_the_window_can_be_seen() {
    let ready = Phase::Ready(Language::Same);
    // Nothing begun: a file that is whole is opened, and a person who looks makes no difference to that (opening a file shows nothing); a file that is not whole yet is waited for.
    assert_eq!(auto_step(None, true, true), Auto::Begin);
    assert_eq!(auto_step(None, true, false), Auto::Begin);
    assert_eq!(auto_step(None, false, true), Auto::Wait);
    assert_eq!(auto_step(None, false, false), Auto::Wait);
    // Ready where the panes can stay: it waits while the window can be seen and goes when it cannot.
    assert_eq!(auto_step(Some(&ready), true, true), Auto::Wait);
    assert_eq!(auto_step(Some(&ready), true, false), Auto::Leave);
    // Another language ends the panes: never by itself, seen or not.
    assert_eq!(auto_step(Some(&another()), true, true), Auto::Wait);
    assert_eq!(auto_step(Some(&another()), true, false), Auto::Wait);
    // A step under way, a start under way and an update that stopped are left as they are: a stop is the person's to press again.
    for phase in [Phase::File, Phase::Open, Phase::Check, Phase::Leaving, Phase::Failed("it stopped".to_string())] {
        for whole in [true, false] {
            for in_sight in [true, false] {
                assert_eq!(auto_step(Some(&phase), whole, in_sight), Auto::Wait, "{phase:?}, whole {whole}, in sight {in_sight}");
            }
        }
    }
}

#[gpui_kit::test]
fn a_new_build_that_is_ready_is_started_when_the_window_cannot_be_seen_and_not_before(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "leave", "install_updates = true\n", Some(Phase::Ready(Language::Same)), true);
    // A person can see the window: it waits, however often it is looked at.
    seen(cx, &view, true);
    look_again(cx, &view);
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "it waits while the window can be seen");
    // The window goes out of sight: the new build is made current at once.
    seen(cx, &view, false);
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "the new build is being made current");
    // The folders of the test hold no build and no small program: the step stops and says why, nothing is started, and no pane is ended.
    settle(cx, handle);
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "{:?}", phase(cx, &view));
    assert!(cx.update(|cx| view.read(cx).panes.contains_key(&1)), "the panes are not ended");
}

#[gpui_kit::test]
fn the_switch_off_the_look_off_the_other_language_and_an_update_that_stopped_are_left_as_they_are(cx: &mut TestAppContext) {
    let stopped = Phase::Failed("it stopped".to_string());
    let cases = [
        ("off", "install_updates = false\n", Phase::Ready(Language::Same)),
        ("look-off", "install_updates = true\ncheck_updates = false\n", Phase::Ready(Language::Same)),
        ("another", "install_updates = true\n", another()),
        ("stopped", "install_updates = true\n", stopped),
    ];
    for (name, config, start) in cases {
        let (_guard, handle, view) = open(cx, name, config, Some(start.clone()), true);
        seen(cx, &view, false);
        look_again(cx, &view);
        settle(cx, handle);
        assert_eq!(phase(cx, &view), Some(start), "{name}: left as it was, out of sight");
    }
}

#[gpui_kit::test]
fn a_file_that_is_whole_is_opened_with_no_press_only_with_the_switch_on(cx: &mut TestAppContext) {
    {
        let (_guard, handle, view) = open(cx, "begin-off", "install_updates = false\n", None, true);
        look_again(cx, &view);
        settle(cx, handle);
        assert_eq!(phase(cx, &view), None, "with the switch off nothing is begun by itself");
    }
    {
        let (_guard, handle, view) = open(cx, "begin-on", "install_updates = true\n", None, true);
        // Deliberate change (a press looks at the file again before it opens anything): the step that begins is the file's, which the download looks at again where it is whole; the window of the test
        // has no `curl` that starts and no file in the folder of the downloads, so that step stops at once and says why, and nothing is opened.
        cx.update(|cx| view.update(cx, |ws, _| ws.update.program = Some("/no/such/curl".into())));
        look_again(cx, &view);
        assert_eq!(phase(cx, &view), Some(Phase::File), "the file is looked at before the zip is opened beside the build that runs");
        // A stop is the person's to press again, so looking again begins nothing.
        settle(cx, handle);
        assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "{:?}", phase(cx, &view));
        look_again(cx, &view);
        assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "a stop is not begun again by itself: {:?}", phase(cx, &view));
    }
    let (_guard, handle, view) = open(cx, "begin-wait", "install_updates = true\n", None, false);
    look_again(cx, &view);
    settle(cx, handle);
    assert_eq!(phase(cx, &view), None, "a file that is not whole yet is waited for");
}

#[gpui_kit::test]
fn turning_the_switch_on_in_settings_goes_on_at_once_where_the_window_cannot_be_seen(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "turned-on", "install_updates = false\n", Some(Phase::Ready(Language::Same)), true);
    cx.update(|cx| view.update(cx, |ws, _| ws.update.in_sight = false));
    let on = Config::parse("install_updates = true\n").expect("a config");
    cx.update(|cx| view.update(cx, |ws, cx| ws.apply_config(&on, cx)));
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "the switch was turned on while the new build waited out of sight");
    settle(cx, handle);
}

#[gpui_kit::test]
fn the_window_learns_whether_it_can_be_seen_with_its_first_frame(cx: &mut TestAppContext) {
    let (_guard, _handle, view) = open(cx, "sight", "install_updates = true\n", None, false);
    assert!(cx.update(|cx| view.read(cx).update.sight.is_some()), "the look at the window's visibility is made with a frame");
}

#[gpui_kit::test]
fn the_platform_saying_that_the_window_is_hidden_makes_the_ready_build_current_and_saying_it_is_shown_again_begins_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, view) = open(cx, "platform", "install_updates = true\n", Some(Phase::Ready(Language::Same)), true);
    assert!(cx.update(|cx| view.read(cx).update.in_sight), "a window that is being drawn can be seen");
    assert_eq!(phase(cx, &view), Some(Phase::Ready(Language::Same)), "it waits while the window can be seen");
    cx.simulate_window_visibility_change(handle, WindowVisibility::Hidden);
    assert!(!cx.update(|cx| view.read(cx).update.in_sight), "the platform said that the window is not presented");
    assert_eq!(phase(cx, &view), Some(Phase::Leaving), "the new build is made current when the window goes out of sight");
    // The folders of the test hold no build: the step stops. The window being shown again begins nothing, and the stop is left for the person.
    settle(cx, handle);
    cx.simulate_window_visibility_change(handle, WindowVisibility::Visible);
    assert!(cx.update(|cx| view.read(cx).update.in_sight), "the platform said that the window is presented again");
    assert!(matches!(phase(cx, &view), Some(Phase::Failed(_))), "{:?}", phase(cx, &view));
}
