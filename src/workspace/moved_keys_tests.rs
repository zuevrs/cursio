//! The question about a default key that moved (`moved_keys.rs`, his b4153), in a window: the card of the first move comes where the update card is, once, and tells its file when it is drawn; `Keep` writes the person's own
//! keys through the setting event and `Use` writes nothing, and each puts the card away and brings the next; a restart does not bring a card that was drawn, and brings the ones that were not; a command that the person
//! gave keys of their own, a first start ever and a start of the same version have no card; a sheet of the shell or a question of a pane keeps it back; and it comes after the card that says Cursio was updated. A test says
//! that a card is drawn and never how big it is. The windows are GPUI's test platform; the files are the test's own, in a folder that is gone when the test ends.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, spots};
use super::*;
use crate::config::KeysConfig;
use crate::config_edit::Pick;
use crate::keymap::moved::{self, Asked, Keyboard, MOVED_DEFAULTS, Moved};
use crate::update_check::Record;
use crate::wire::{AgentState, PaneStatus};
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;
use std::time::Duration;

const REPO: &str = "cursio-dev/cursio";
/// The version that moved the keys, and the release before it.
const RUNNING: &str = "0.1.0-alpha.6";
const BEFORE: &str = "0.1.0-alpha.5";

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, PathBuf);

/// What is in the way of the card from the first frame.
#[derive(Clone, Copy, Default)]
struct Way {
    /// A sheet of the shell is over the window.
    covered: bool,
    /// The pane of the tab has stopped at a question.
    asking: bool,
    /// The card that says Cursio was updated is due too: the window has read the repository that the notes are of.
    updated: bool,
}

/// The move of a command on a Mac.
fn move_of(action: &str) -> Moved {
    *MOVED_DEFAULTS.iter().find(|one| one.action == action && one.keyboard == Keyboard::Mac).expect("the table has a move of the command")
}

/// The keys of a person's file: a list for each command that is given.
fn keys_of(rows: &[(&str, &[&str])]) -> KeysConfig {
    let mut keys = KeysConfig::default();
    for (id, list) in rows {
        keys.rows.insert((*id).to_string(), list.iter().map(|word| (*word).to_string()).collect());
    }
    keys
}

/// A window that has read `update.json` as it starts (`last_run`: no file, or the version that ran before) and the keys of the person's file, and has made out the moves, as the check does it.
fn open(cx: &mut TestAppContext, name: &str, last_run: Option<&str>, keys: KeysConfig, way: Way) -> Scene {
    let guard = crate::probe::lock_window();
    let dir = crate::testkit::scratch::fresh(&format!("moved-keys-{name}"));
    let path = dir.join("update.json");
    if let Some(version) = last_run {
        Record { last_run_version: version.to_string(), ..Record::default() }.save(&path);
    }
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(1440.0), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let at = path.clone();
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                tab_of(&mut ws, &[1], "agent", window, cx);
                if way.asking {
                    ws.panes[&1].terminal.update(cx, |term, _| term.status = Some(asks()));
                }
                ws.config.keys = keys;
                ws.update.installed = RUNNING.to_string();
                ws.update.repo = Some(REPO.to_string());
                ws.update.covered = way.covered;
                ws.update.path = at.clone();
                ws.update.learn(Record::load(&at));
                ws.moved_keys_learn();
                if way.updated {
                    ws.whats_new_learn(cx);
                }
                ws
            })
        })
        .expect("a window")
    });
    let scene = (guard, handle, view, path);
    settle(cx);
    scene
}

/// Time passes for what eases in, and what was deferred from the frame is done.
fn settle(cx: &mut TestAppContext) {
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
}

/// The names that the window draws.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    settle(cx);
    spots(cx, handle, "")
}

/// Whether the card is drawn: its frame and its two buttons.
fn card_is_up(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    let all = drawn(cx, handle);
    ["moved-keys-card", "moved-keys-keep", "moved-keys-use"].iter().all(|name| all.contains_key(*name))
}

fn asks() -> PaneStatus {
    PaneStatus {
        state: AgentState::Waiting,
        message: Some("May I run the tests?".to_string()),
        serial: 1,
        task: Some("Fix the build".to_string()),
        activity: None,
        agent: Some("claude".to_string()),
        subagents: Vec::new(),
        session: None,
        doing: None,
    }
}

/// What the window says to the shell as the person presses: the picks of the settings, in order.
fn listen(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (std::rc::Rc<std::cell::RefCell<Vec<Pick>>>, gpui_kit::Subscription) {
    let says = std::rc::Rc::new(std::cell::RefCell::new(Vec::<Pick>::new()));
    let seen = says.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                seen.borrow_mut().push(pick.clone());
            }
        })
    });
    (says, listening)
}

fn waiting(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> Vec<&'static str> {
    cx.update(|cx| workspace.read(cx).update.moved_keys.due.iter().map(|one| one.action).collect())
}

#[gpui_kit::test]
fn the_first_start_of_a_version_that_moved_keys_draws_the_card_of_the_first_move_and_tells_its_file_once_it_is_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, path) = open(cx, "card", Some(BEFORE), KeysConfig::default(), Way::default());
    assert!(card_is_up(cx, handle), "{:?}", drawn(cx, handle).keys().collect::<Vec<_>>());
    let (close, next, previous) = (move_of("close-tab"), move_of("next-tab"), move_of("previous-tab"));
    let file = Asked::load(&Asked::beside(&path));
    assert!(file.has(&close) && !file.kept(&close), "the first frame that drew it told the file, so a restart does not bring it again: {:?}", file.moves);
    assert!(file.waits(&next) && file.waits(&previous), "the cards that come after it are made out in the file, so that a start before they are drawn still owes them");
    assert_eq!(waiting(cx, &workspace), ["close-tab", "next-tab", "previous-tab"], "the moves are in the order of the table");
    let cards = drawn(cx, handle).keys().filter(|name| name.starts_with("moved-keys-card")).count();
    assert_eq!(cards, 1, "one card at a time");
    assert!(card_is_up(cx, handle), "and a later frame is the same card");
    assert_eq!(Asked::load(&Asked::beside(&path)).moves.len(), 3, "and the file has a line for each move and no more");
}

#[gpui_kit::test]
fn use_writes_no_key_puts_the_card_away_and_the_next_move_comes_until_there_are_none(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, path) = open(cx, "use", Some(BEFORE), KeysConfig::default(), Way::default());
    let (says, _listening) = listen(cx, &workspace);
    for (left, drawn_now) in [(2, "next-tab"), (1, "previous-tab")] {
        click(cx, handle, "", "moved-keys-use");
        cx.run_until_parked();
        assert_eq!(waiting(cx, &workspace).len(), left);
        assert!(card_is_up(cx, handle), "the next card comes");
        let file = Asked::load(&Asked::beside(&path));
        let one = move_of(drawn_now);
        assert!(file.has(&one), "{drawn_now} was drawn, and the file says so");
    }
    click(cx, handle, "", "moved-keys-use");
    cx.run_until_parked();
    assert!(!drawn(cx, handle).contains_key("moved-keys-card"), "no card is left");
    assert!(waiting(cx, &workspace).is_empty());
    assert!(says.borrow().is_empty(), "`Use` writes no key: {:?}", says.borrow());
    let file = Asked::load(&Asked::beside(&path));
    assert!(MOVED_DEFAULTS.iter().filter(|one| one.keyboard == Keyboard::Mac).all(|one| file.has(one) && !file.kept(one) && !file.waits(one)), "{:?}", file.moves);
}

#[gpui_kit::test]
fn keep_writes_the_keys_of_the_command_through_the_setting_event_and_the_file_remembers_the_answer(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, path) = open(cx, "keep", Some(BEFORE), KeysConfig::default(), Way::default());
    let (says, _listening) = listen(cx, &workspace);
    click(cx, handle, "", "moved-keys-keep");
    cx.run_until_parked();
    let close = move_of("close-tab");
    assert_eq!(*says.borrow(), [Pick::Keys(moved::keep(&close, &KeysConfig::default()))], "the keys that `keep` says, and nothing else is written");
    let file = Asked::load(&Asked::beside(&path));
    assert!(file.has(&close) && file.kept(&close), "{:?}", file.moves);
    assert_eq!(waiting(cx, &workspace), ["next-tab", "previous-tab"]);
    assert!(card_is_up(cx, handle), "and the card of the next move comes");
}

#[gpui_kit::test]
fn a_restart_does_not_bring_back_a_card_that_was_drawn_and_brings_the_ones_that_were_not(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, path) = open(cx, "restart", Some(BEFORE), KeysConfig::default(), Way::default());
    assert!(card_is_up(cx, handle));
    // The window ends with the first card drawn and not answered. The record says which version ran, as the next start finds it.
    Record { last_run_version: RUNNING.to_string(), ..Record::default() }.save(&path);
    workspace.update(cx, |ws, cx| {
        ws.update.moved_keys = Default::default();
        ws.update.learn(Record::load(&path));
        ws.moved_keys_learn();
        cx.notify();
    });
    assert_eq!(waiting(cx, &workspace), ["next-tab", "previous-tab"], "the card that was drawn is not asked again, and the ones that were not drawn are still owed");
    // The two that were owed are drawn and answered: the start after that has nothing.
    for _ in 0..2 {
        assert!(card_is_up(cx, handle));
        click(cx, handle, "", "moved-keys-use");
        cx.run_until_parked();
    }
    assert!(!drawn(cx, handle).contains_key("moved-keys-card"));
    workspace.update(cx, |ws, _| {
        ws.update.moved_keys = Default::default();
        ws.moved_keys_learn();
    });
    assert!(waiting(cx, &workspace).is_empty(), "once for each move");
}

#[gpui_kit::test]
fn a_command_that_the_person_gave_keys_of_their_own_has_no_card_and_the_file_is_not_made(cx: &mut TestAppContext) {
    let theirs = keys_of(&[("close-tab", &["cmd-shift-x"]), ("next-tab", &["f9"]), ("previous-tab", &[])]);
    let (_guard, handle, workspace, path) = open(cx, "theirs", Some(BEFORE), theirs, Way::default());
    assert!(!drawn(cx, handle).contains_key("moved-keys-card"), "all three are the person's own: nobody asks");
    assert!(waiting(cx, &workspace).is_empty());
    assert!(!Asked::beside(&path).exists(), "and there is nothing to keep");
}

#[gpui_kit::test]
fn a_command_that_has_the_tables_own_keys_is_asked_whatever_else_the_persons_file_has(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _path) = open(cx, "theirs-one", Some(BEFORE), keys_of(&[("close-tab", &["cmd-shift-x"])]), Way::default());
    assert!(card_is_up(cx, handle));
    assert_eq!(waiting(cx, &workspace), ["next-tab", "previous-tab"], "Close tab is theirs, the other two are not");
}

#[gpui_kit::test]
fn a_first_start_ever_has_no_card_and_no_file(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace, path) = open(cx, "first", None, KeysConfig::default(), Way::default());
    assert!(!drawn(cx, handle).contains_key("moved-keys-card"), "a person who has just come has no habit to keep");
    assert!(!Asked::beside(&path).exists());
}

#[gpui_kit::test]
fn a_start_of_the_same_version_has_no_card_and_no_file(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace, path) = open(cx, "same", Some(RUNNING), KeysConfig::default(), Way::default());
    assert!(!drawn(cx, handle).contains_key("moved-keys-card"));
    assert!(!Asked::beside(&path).exists());
}

#[gpui_kit::test]
fn a_sheet_of_the_shell_keeps_the_card_back_and_it_is_drawn_and_told_to_the_file_when_the_sheet_is_gone(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, path) = open(cx, "sheet", Some(BEFORE), KeysConfig::default(), Way { covered: true, ..Way::default() });
    assert!(!drawn(cx, handle).contains_key("moved-keys-card"), "under a sheet it is not drawn");
    let close = move_of("close-tab");
    let file = Asked::load(&Asked::beside(&path));
    assert!(!file.has(&close) && file.waits(&close), "and what was not drawn was not asked: {:?}", file.moves);
    workspace.update(cx, |ws, cx| ws.set_update_covered(false, cx));
    assert!(card_is_up(cx, handle), "the sheet is gone: the card comes");
    assert!(Asked::load(&Asked::beside(&path)).has(&close));
}

#[gpui_kit::test]
fn a_pane_that_asks_the_person_something_keeps_the_card_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, path) = open(cx, "question", Some(BEFORE), KeysConfig::default(), Way { asking: true, ..Way::default() });
    assert!(!drawn(cx, handle).contains_key("moved-keys-card"), "the question comes first");
    assert!(!Asked::load(&Asked::beside(&path)).has(&move_of("close-tab")));
    workspace.update(cx, |ws, cx| {
        ws.panes[&1].terminal.update(cx, |term, _| term.status = None);
        cx.notify();
    });
    assert!(card_is_up(cx, handle), "answered: the card is drawn");
}

#[gpui_kit::test]
fn the_card_comes_after_the_card_that_says_cursio_was_updated(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace, path) = open(cx, "after", Some(BEFORE), KeysConfig::default(), Way { updated: true, ..Way::default() });
    let all = drawn(cx, handle);
    assert!(all.contains_key("whats-new-card"), "{:?}", all.keys().collect::<Vec<_>>());
    assert!(!all.contains_key("moved-keys-card"), "what is new is told first, and the two are not one over the other");
    assert!(!Asked::load(&Asked::beside(&path)).has(&move_of("close-tab")));
    click(cx, handle, "", "whats-new-close");
    assert!(card_is_up(cx, handle), "the card of the first move comes when it is put away");
    assert!(!drawn(cx, handle).contains_key("whats-new-card"));
}
