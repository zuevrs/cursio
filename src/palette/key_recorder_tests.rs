//! A key set on a command where the command stands in the list (`key_recorder`, b2510): `⌘↵` begins the recording, the next press is the key (Esc leaves it, a plain key and a key that another
//! command has are refused and the recording stays), what the window is told when a key is set, and that the chip and the well are drawn for the lit row of a command that can be given a key
//! and for no other. The press goes through the window's own dispatch, so the interceptor that hears it is the one that a person's key meets.

use super::*;
use crate::theme::Appearance;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::{cell::RefCell, rc::Rc};

/// What the window that listens to the palette hears, in order.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Heard {
    Remap { now: crate::keymap::remap::Lines, before: crate::keymap::remap::Lines, words: String },
    Run(Choice),
    Dismiss,
}

pub(super) type Hearing = Rc<RefCell<Vec<Heard>>>;

/// A palette of these rows in a window of the test platform, the first row lit, and what it tells the window.
pub(super) fn open(cx: &mut TestAppContext, entries: Vec<Entry>) -> (crate::probe::WindowGuard, AnyWindowHandle, Entity<Palette>, Hearing) {
    let guard = crate::probe::lock_window();
    let (handle, palette) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| cx.new(|cx| Palette::chat_agents(entries, "none".to_string(), Theme::new(Appearance::Dark), window, cx)))
            .expect("a window")
    });
    let heard: Hearing = Rc::new(RefCell::new(Vec::new()));
    let log = heard.clone();
    cx.update(|cx| {
        cx.subscribe(&palette, move |_, event: &PaletteEvent, _| match event {
            PaletteEvent::Remap { now, before, words } => log.borrow_mut().push(Heard::Remap { now: now.clone(), before: before.clone(), words: words.clone() }),
            PaletteEvent::Run { choice, .. } => log.borrow_mut().push(Heard::Run(choice.clone())),
            PaletteEvent::Dismiss => log.borrow_mut().push(Heard::Dismiss),
            _ => {}
        })
        .detach();
    });
    (guard, handle, palette, heard)
}

/// `⌘↵` on the first row.
pub(super) fn begin(cx: &mut TestAppContext, handle: AnyWindowHandle, palette: &Entity<Palette>) {
    begin_at(cx, handle, palette, 0);
}

/// `⌘↵` on this row.
fn begin_at(cx: &mut TestAppContext, handle: AnyWindowHandle, palette: &Entity<Palette>, row: usize) {
    cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.run(row, true, false, window, cx))).expect("the window is open");
}

/// Where the row of this command is among the rows, and the row is lit.
fn light(cx: &mut TestAppContext, handle: AnyWindowHandle, palette: &Entity<Palette>, command: Command) -> usize {
    let row = cx.update(|cx| palette.read(cx).rows.iter().position(|row| row.entry.choice == Choice::Command(command)).expect("the command is listed"));
    cx.update_window(handle, |_, _, cx| palette.update(cx, |palette, cx| palette.point_at(row, cx))).expect("the window is open");
    row
}

/// A key as a person presses it, through the window's own dispatch: the interceptors first, then the bindings.
pub(super) fn press(cx: &mut TestAppContext, handle: AnyWindowHandle, keys: &str) {
    cx.update_window(handle, |_, window, cx| window.dispatch_keystroke(crate::testkit::keys::parse(keys).expect("a keystroke"), cx)).expect("the window is open");
}

pub(super) fn recording(cx: &mut TestAppContext, palette: &Entity<Palette>) -> Option<Command> {
    cx.update(|cx| palette.read(cx).recording_key_for())
}

pub(super) fn refused(cx: &mut TestAppContext, palette: &Entity<Palette>) -> Option<String> {
    cx.update(|cx| palette.read(cx).key_recording.as_ref().and_then(|now| now.refused.clone()))
}

/// The names that a frame drew, of those that start with `prefix`. The frame is drawn again a few times before it is said that none was: the list lays its rows out a frame late.
fn drawn(cx: &mut TestAppContext, handle: AnyWindowHandle, prefix: &str) -> Vec<String> {
    for _ in 0..6 {
        let names: Vec<String> = cx
            .update_window(handle, |_, window, cx| {
                window.render_frame(cx);
                crate::probe::forget_named(prefix);
                window.render_frame(cx);
                crate::probe::all().lines().filter_map(|line| line.split_once(": ").map(|(name, _)| name.to_string())).filter(|name| name.starts_with(prefix)).collect()
            })
            .expect("the window is open");
        if !names.is_empty() {
            return names;
        }
    }
    Vec::new()
}

#[gpui_kit::test]
fn a_press_while_a_key_is_recorded_sets_it_and_tells_the_window_what_to_write_and_what_it_wrote_before(cx: &mut TestAppContext) {
    let (_guard, handle, palette, heard) = open(cx, vec![Entry::command(Command::NextTab)]);
    begin(cx, handle, &palette);
    assert_eq!(recording(cx, &palette), Some(Command::NextTab));
    press(cx, handle, "ctrl-alt-j");
    let told = heard.borrow().clone();
    let [Heard::Remap { now, before, words }] = told.as_slice() else { panic!("the window was told the key, and nothing else: {told:?}") };
    assert_eq!(*now, vec![("next-tab", Some(vec!["ctrl-alt-j".to_string()]))], "the key stands in the place of the first one");
    assert_eq!(*before, vec![("next-tab", None)], "the file had no line for it: the way back takes the line out");
    let row = crate::keymap::table::row_of("next-tab").expect("the row");
    assert!(words.contains(row.title()), "the words name the command: {words:?}");
    assert_eq!(recording(cx, &palette), None, "the recording is over");
}

#[gpui_kit::test]
fn escape_leaves_the_key_as_it_is_and_is_not_the_palettes_own_escape(cx: &mut TestAppContext) {
    let (_guard, handle, palette, heard) = open(cx, vec![Entry::command(Command::NextTab)]);
    begin(cx, handle, &palette);
    press(cx, handle, "escape");
    assert_eq!(recording(cx, &palette), None, "the recording is left");
    assert!(heard.borrow().is_empty(), "the palette is not asked to close, and no key is set: {:?}", heard.borrow());
}

#[gpui_kit::test]
fn a_plain_key_is_refused_with_its_reason_and_the_recording_stays_for_the_next_press(cx: &mut TestAppContext) {
    let (_guard, handle, palette, heard) = open(cx, vec![Entry::command(Command::NextTab)]);
    begin(cx, handle, &palette);
    press(cx, handle, "a");
    assert_eq!(recording(cx, &palette), Some(Command::NextTab), "the recording goes on");
    assert!(refused(cx, &palette).is_some_and(|why| !why.is_empty()), "the reason is kept to be said in the well");
    assert!(heard.borrow().is_empty(), "nothing was set: {:?}", heard.borrow());
    press(cx, handle, "ctrl-alt-j");
    assert!(matches!(heard.borrow().as_slice(), [Heard::Remap { .. }]), "the press after the refused one is the key: {:?}", heard.borrow());
}

// Mended to the new fact (`key_take_tests`): a key that a command of the table has is taken from it, so the key here is one of a command that the Keyboard page does not change.
#[gpui_kit::test]
fn a_key_that_a_command_that_cannot_be_changed_has_is_refused_and_says_which(cx: &mut TestAppContext) {
    let (_guard, handle, palette, heard) = open(cx, vec![Entry::command(Command::NextTab)]);
    // The app's keys are bound, so that what a press runs is found by asking the keymap.
    cx.update(crate::app::bind_keys);
    begin(cx, handle, &palette);
    press(cx, handle, "shift-f10");
    assert_eq!(recording(cx, &palette), Some(Command::NextTab), "the key is not taken from the command that has it, and the recording goes on");
    let why = refused(cx, &palette).expect("the well says why");
    assert!(why.contains(crate::keymap::table::row_of("context-menu").expect("the row").title()), "it names the command that has the key: {why:?}");
    assert!(heard.borrow().is_empty(), "nothing was set: {:?}", heard.borrow());
}

#[gpui_kit::test]
fn the_key_the_command_has_already_ends_the_recording_and_changes_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, palette, heard) = open(cx, vec![Entry::command(Command::NextTab)]);
    begin(cx, handle, &palette);
    let own = crate::keymap::table::row_of("next-tab").expect("the row").default_chords()[0];
    press(cx, handle, own);
    assert_eq!(recording(cx, &palette), None);
    assert!(heard.borrow().is_empty(), "the file is not told anything: {:?}", heard.borrow());
}

#[gpui_kit::test]
fn the_chip_is_drawn_for_the_lit_row_of_a_command_that_can_be_given_a_key_and_the_well_takes_its_place_while_a_key_is_recorded(cx: &mut TestAppContext) {
    let (_guard, handle, palette, _heard) = open(cx, vec![Entry::command(Command::NextTab), Entry::command(Command::ZoomWindow)]);
    let next = light(cx, handle, &palette, Command::NextTab);
    assert_eq!(drawn(cx, handle, "palette-set-shortcut"), ["palette-set-shortcut"], "the lit row has the chip");
    assert!(drawn(cx, handle, "palette-key-well").is_empty(), "and no well");
    begin_at(cx, handle, &palette, next);
    assert_eq!(drawn(cx, handle, "palette-key-well"), ["palette-key-well"], "the well asks for the press");
    assert!(drawn(cx, handle, "palette-set-shortcut").is_empty(), "and the chip is not drawn beside it");
    // The pointer going to another row leaves the recording, and that row (a command with no key to change) has no chip.
    light(cx, handle, &palette, Command::ZoomWindow);
    assert_eq!(recording(cx, &palette), None, "the recording is of the row that it began on");
    assert!(drawn(cx, handle, "palette-set-shortcut").is_empty(), "a command with no row on the Keyboard page has no chip");
}

#[gpui_kit::test]
fn a_command_with_no_key_to_change_cannot_be_recorded(cx: &mut TestAppContext) {
    let (_guard, handle, palette, _heard) = open(cx, vec![Entry::command(Command::ZoomWindow)]);
    cx.update_window(handle, |_, window, cx| palette.update(cx, |palette, cx| palette.record_key(Command::ZoomWindow, window, cx))).expect("the window is open");
    assert_eq!(recording(cx, &palette), None);
}

#[gpui_kit::test]
fn beginning_again_on_the_same_row_leaves_the_recording(cx: &mut TestAppContext) {
    let (_guard, handle, palette, _heard) = open(cx, vec![Entry::command(Command::NextTab)]);
    begin(cx, handle, &palette);
    begin(cx, handle, &palette);
    assert_eq!(recording(cx, &palette), None, "`⌘↵` a second time is the way out, as a press on the well of the Keyboard page is");
}
