//! The line at the foot about default keys that an update changed (`shortcut_change.rs`, his A1404), in a window: the first window of a start that finds a command which lost a key asks ONCE, with
//! `Keep previous`, `Use new` and a link to the list; `Keep previous` writes the old keys through the setting event and `Use new` writes none, each takes today's table as the record and says what it
//! did with Undo, which puts the record and the keys back; the link opens the Keyboard page and answers nothing; a restart does not ask again, and a first start ever, an update that changed no
//! default, a command the person gave keys of their own, a trial window and a window of another computer have no line. A test says that a control is drawn and never how it looks. The windows are
//! GPUI's test platform; the record is the test's own file, in a folder that is gone when the test ends.

use super::door_tests::quiet_workspace;
use super::popover_kit::{click, spots, window};
use super::*;
use crate::config::KeysConfig;
use crate::config_edit::Pick;
use crate::keymap::moved::Keyboard;
use crate::keymap::shipped::{self, Record};
use crate::testkit::steps::settle_clock as settle;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;

/// The version whose table the old record is of; the version that runs is the crate's own.
const BEFORE: &str = "0.1.0-alpha.1";

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, PathBuf);

/// A window's thread leaves nothing held for the next test: the record the pages read and the answer that Undo takes back.
struct Forget;

impl Drop for Forget {
    fn drop(&mut self) {
        shipped::hold(None);
        crate::remarks::AS_TRIAL.with(|trial| trial.set(false));
    }
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| (*word).to_string()).collect()
}

/// The record that the start before left: today's table, with the keys that two commands had in the version before.
fn older() -> Record {
    let mut record = Record::of_today(BEFORE, Keyboard::Mac);
    record.keys.insert("close-tab".to_string(), words(&["cmd-shift-w"]));
    record.keys.insert("next-tab".to_string(), words(&["ctrl-tab", "cmd-shift-]"]));
    record
}

/// The record that a start with nothing to ask leaves: today's table of the version that runs.
fn today() -> Record {
    Record::of_today(env!("CARGO_PKG_VERSION"), Keyboard::Mac)
}

/// The keys of a person's file: a list for each command that is given.
fn keys_of(rows: &[(&str, &[&str])]) -> KeysConfig {
    let mut keys = KeysConfig::default();
    for (id, list) in rows {
        keys.rows.insert((*id).to_string(), words(list));
    }
    keys
}

/// A window whose first start found `found` in the record's file and the keys of the person's file, as `start_listening` makes the start.
fn open(cx: &mut TestAppContext, name: &str, found: Option<Record>, keys: KeysConfig) -> Scene {
    let dir = crate::testkit::scratch::fresh(&format!("shortcut-change-{name}"));
    let path = dir.join("shipped_keys.json");
    shipped::keep_at(path.clone());
    if let Some(record) = &found {
        record.save(&path);
    }
    let (guard, handle, view) = window(cx, quiet_workspace);
    cx.update(|cx| {
        view.update(cx, |ws, cx| {
            ws.config.keys = keys;
            ws.start_shortcut_change(cx);
        })
    });
    settle(cx);
    (guard, handle, view, path)
}

/// The window ends and starts again over the same folder: the line is gone, the pages hold nothing, and the start reads what the file says.
fn restart(cx: &mut TestAppContext, workspace: &Entity<Workspace>, keys: KeysConfig) {
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.notices.dismiss();
            shipped::hold(None);
            ws.config.keys = keys;
            ws.start_shortcut_change(cx);
        })
    });
    cx.run_until_parked();
}

/// The names that the window draws.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle) -> Vec<String> {
    settle(cx);
    spots(cx, handle, "").into_keys().collect()
}

fn asks(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    let all = drawn(cx, handle);
    ["shortcut-change-keep", "shortcut-change-use", "shortcut-change-list"].iter().all(|name| all.iter().any(|drawn| drawn == name))
}

fn offers_undo(cx: &mut TestAppContext, handle: AnyWindowHandle) -> bool {
    let all = drawn(cx, handle);
    all.iter().any(|name| name == "shortcut-change-undo") && !all.iter().any(|name| name == "shortcut-change-keep" || name == "shortcut-change-use")
}

/// What the window says to the shell as the person presses: the picks of the settings, in order, and the pages it was asked to open.
#[derive(Default)]
struct Heard {
    picks: Rc<RefCell<Vec<Pick>>>,
    opened: Rc<RefCell<Vec<bool>>>,
}

fn listen(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (Heard, gpui_kit::Subscription) {
    let heard = Heard::default();
    let (picks, opened) = (heard.picks.clone(), heard.opened.clone());
    let listening = cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| match event {
            WorkspaceEvent::Setting(pick) => picks.borrow_mut().push(pick.clone()),
            WorkspaceEvent::SettingRow { page, .. } => opened.borrow_mut().push(matches!(page, crate::settings_ui::Page::Shortcuts)),
            _ => {}
        })
    });
    (heard, listening)
}

fn said(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> String {
    cx.update(|cx| workspace.read(cx).notice_report())
}

fn waiting(keys: &KeysConfig) -> Vec<&'static str> {
    shipped::waiting(keys).iter().map(|change| change.id).collect()
}

#[gpui_kit::test]
fn an_update_that_took_keys_away_asks_once_in_one_line_with_two_answers_and_a_link_and_a_restart_does_not_ask_again(cx: &mut TestAppContext) {
    let _forget = Forget;
    let (_guard, handle, workspace, path) = open(cx, "ask", Some(older()), KeysConfig::default());
    assert!(asks(cx, handle), "{:?}", drawn(cx, handle));
    assert!(!said(cx, &workspace).is_empty(), "the line is one of the window's lines");
    let file = Record::load(&path).expect("the start left the record");
    assert_eq!(file.told, ["close-tab", "next-tab"], "the commands that the line is about are written when it is put, so that each is asked once");
    assert_eq!((file.version.as_str(), file.keys), (BEFORE, older().keys), "and the record is still the old table until an answer");

    // The start after it: nothing is drawn as a line, and what waits is still held for the quiet line of the Keyboard page.
    restart(cx, &workspace, KeysConfig::default());
    assert!(said(cx, &workspace).is_empty() && !asks(cx, handle), "a change is asked once, however the line went away");
    assert_eq!(waiting(&KeysConfig::default()), ["close-tab", "next-tab"], "the Keyboard page keeps it until it is answered");
}

#[gpui_kit::test]
fn keep_previous_writes_the_old_keys_through_the_setting_event_says_so_with_undo_and_undo_puts_the_keys_and_the_record_back(cx: &mut TestAppContext) {
    let _forget = Forget;
    let (_guard, handle, workspace, path) = open(cx, "keep", Some(older()), KeysConfig::default());
    let (heard, _listening) = listen(cx, &workspace);
    click(cx, handle, "", "shortcut-change-keep");
    cx.run_until_parked();

    let picks = heard.picks.borrow().clone();
    let [Pick::Keys(lines)] = picks.as_slice() else { panic!("one write of keys and nothing else: {picks:?}") };
    let close = lines.iter().find(|(id, _)| *id == "close-tab").and_then(|(_, keys)| keys.clone()).expect("the command that moved has keys of its own now");
    assert_eq!(close.first().map(String::as_str), Some("cmd-shift-w"), "its old key first");
    assert!(close.iter().any(|word| word == "alt-cmd-w"), "and the key it has now besides: {close:?}");
    assert_eq!(Record::load(&path), Some(today()), "the record is today's table, with nothing left to ask");
    assert!(offers_undo(cx, handle), "the line says what was done and has Undo: {:?}", drawn(cx, handle));
    assert!(waiting(&KeysConfig::default()).is_empty(), "nothing waits any more");

    click(cx, handle, "", "shortcut-change-undo");
    cx.run_until_parked();
    let picks = heard.picks.borrow().clone();
    assert_eq!(picks.len(), 2, "Undo writes once more: {picks:?}");
    let Pick::Keys(back) = &picks[1] else { panic!("keys: {picks:?}") };
    assert!(back.iter().any(|(id, keys)| *id == "close-tab" && keys.is_none()), "the command has no keys of its own again, as the file had it: {back:?}");
    let file = Record::load(&path).expect("the record");
    assert_eq!((file.version.as_str(), file.keys.clone()), (BEFORE, older().keys), "the record is the old one, so that the change waits again");
    assert_eq!(waiting(&KeysConfig::default()), ["close-tab", "next-tab"]);
    assert!(!asks(cx, handle) && !offers_undo(cx, handle), "and it is not a line again, which is asked once");
}

#[gpui_kit::test]
fn use_new_writes_no_key_takes_todays_table_as_the_record_and_undo_waits_again(cx: &mut TestAppContext) {
    let _forget = Forget;
    let (_guard, handle, workspace, path) = open(cx, "use", Some(older()), KeysConfig::default());
    let (heard, _listening) = listen(cx, &workspace);
    click(cx, handle, "", "shortcut-change-use");
    cx.run_until_parked();
    assert!(heard.picks.borrow().is_empty(), "`Use new` writes no key: {:?}", heard.picks.borrow());
    assert_eq!(Record::load(&path), Some(today()));
    assert!(offers_undo(cx, handle), "{:?}", drawn(cx, handle));

    click(cx, handle, "", "shortcut-change-undo");
    cx.run_until_parked();
    assert!(heard.picks.borrow().is_empty(), "there was nothing written, so there is nothing to put back");
    assert_eq!(Record::load(&path).map(|file| file.keys), Some(older().keys), "the record is the old one again");
    assert_eq!(waiting(&KeysConfig::default()), ["close-tab", "next-tab"]);
}

#[gpui_kit::test]
fn the_link_opens_the_keyboard_page_and_answers_nothing(cx: &mut TestAppContext) {
    let _forget = Forget;
    let (_guard, handle, workspace, path) = open(cx, "link", Some(older()), KeysConfig::default());
    let (heard, _listening) = listen(cx, &workspace);
    click(cx, handle, "", "shortcut-change-list");
    cx.run_until_parked();
    assert_eq!(*heard.opened.borrow(), [true], "the Keyboard page is asked for");
    assert!(heard.picks.borrow().is_empty(), "and no key is written");
    assert_eq!(Record::load(&path).map(|file| file.keys), Some(older().keys), "the record is the old one: nothing was answered");
    assert_eq!(waiting(&KeysConfig::default()), ["close-tab", "next-tab"], "so the page has the quiet line for it");
}

#[gpui_kit::test]
fn nothing_is_asked_at_a_first_start_an_update_that_changed_no_default_a_command_the_person_set_a_trial_or_another_computer(cx: &mut TestAppContext) {
    let _forget = Forget;
    // A first start ever: no record. It is written, and that is all.
    let (_guard, handle, workspace, path) = open(cx, "quiet", None, KeysConfig::default());
    assert!(said(cx, &workspace).is_empty() && !asks(cx, handle), "no record, no line");
    assert_eq!(Record::load(&path), Some(today()), "the first start writes today's table");

    // An update that changed no default: the record moves to the new version, and nothing is asked.
    Record::of_today(BEFORE, Keyboard::Mac).save(&path);
    restart(cx, &workspace, KeysConfig::default());
    assert!(said(cx, &workspace).is_empty(), "a version that kept every default asks nothing");
    assert_eq!(Record::load(&path), Some(today()));

    // The two commands that changed are ones the person set a key for: theirs, whatever the table does.
    older().save(&path);
    let mine = keys_of(&[("close-tab", &["cmd-w"]), ("next-tab", &["ctrl-n"])]);
    restart(cx, &workspace, mine.clone());
    assert!(said(cx, &workspace).is_empty() && waiting(&mine).is_empty(), "a key that the person set is not in the difference");
    assert_eq!(Record::load(&path), Some(today()), "and the record moves on");

    // One of them is, and one is not: the line is about the other.
    older().save(&path);
    let one = keys_of(&[("close-tab", &["cmd-w"])]);
    restart(cx, &workspace, one.clone());
    assert!(asks(cx, handle), "{:?}", drawn(cx, handle));
    assert_eq!(waiting(&one), ["next-tab"]);

    // Another computer's window: the keys are this computer's.
    older().save(&path);
    cx.update(|cx| workspace.update(cx, |ws, _| ws.machine = Some("elsewhere".to_string())));
    restart(cx, &workspace, KeysConfig::default());
    assert!(said(cx, &workspace).is_empty(), "a window of another computer asks nothing");
    assert_eq!(Record::load(&path), Some(older()), "and writes nothing");
    cx.update(|cx| workspace.update(cx, |ws, _| ws.machine = None));

    // A trial window keeps its data apart: it neither asks nor writes.
    crate::remarks::AS_TRIAL.with(|trial| trial.set(true));
    restart(cx, &workspace, KeysConfig::default());
    assert!(said(cx, &workspace).is_empty() && waiting(&KeysConfig::default()).is_empty(), "a trial holds nothing for the pages either");
    assert_eq!(Record::load(&path), Some(older()), "and the file is as it was");
}
