//! The remark key in a window (`shell/remark.rs`), as the shell shows it: the chord opens a sheet only where the window is a trial, Return keeps what the window was when the key was
//! pressed and the line at the foot has the number, Escape keeps nothing, a second press or a second Return changes nothing, and the keyboard goes back to where it was. The shell is
//! GPUI's test platform over a session that is closed; the keeps go to the state folder of the test process (`remarks::root`), never to the home of the person. No test here pins a size, a
//! colour or the words of the sheet and its line: what is pinned is which files are in a keep, what `remark.txt` begins with, and what the window REPORTS of the sheet (`describe_remark`,
//! words of a script that do not follow the wording or the language of the window).

use super::*;
use crate::config::{Config, State};
use crate::remarks;
use crate::session::Session;
use crate::theme::Appearance;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::path::PathBuf;

struct Opened {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    shell: Entity<Shell>,
}

fn opened(cx: &mut TestAppContext) -> Opened {
    let guard = crate::probe::lock_window();
    crate::welcome_ui::stand_in_agents(Vec::new());
    let (handle, shell) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            let session = Session::connect(false).expect("test session");
            session.close();
            let scheme = crate::theme::schemes::default_for(Appearance::Dark);
            cx.new(|cx| Shell::new(scheme, Config::default(), session, State::default(), true, window, cx))
        })
        .expect("a window")
    });
    Opened { _guard: guard, handle, shell }
}

/// The window is a trial for the thread of this test alone (a test never sets `CURSIO_HOME`, which every test of the process reads).
fn as_trial() {
    remarks::AS_TRIAL.with(|set| set.set(true));
}

/// A frame is drawn, so that the window has the handlers of what is on it.
fn draw(cx: &mut TestAppContext, o: &Opened) {
    cx.run_until_parked();
    cx.update_window(o.handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// The keyboard is in the pane in front, as it is for a person.
fn focus_the_pane(cx: &mut TestAppContext, o: &Opened) {
    o.handle
        .update(cx, |_, window, cx| {
            o.shell.update(cx, |shell, cx| {
                if let Some(workspace) = shell.workspace() {
                    workspace.update(cx, |workspace, cx| workspace.focus(window, cx));
                }
            })
        })
        .expect("the window is open");
    draw(cx, o);
}

/// Where the keyboard is.
fn focus_of(cx: &mut TestAppContext, o: &Opened) -> Option<gpui_kit::FocusHandle> {
    o.handle.update(cx, |_, window, cx| window.focused(cx)).expect("the window is open")
}

/// The key pressed in a window that is a trial: what the action does where `CURSIO_HOME` is set.
fn press_the_chord(cx: &mut TestAppContext, o: &Opened) {
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.open_remark(true, window, cx))).expect("the window is open");
    cx.run_until_parked();
}

fn key(cx: &mut TestAppContext, o: &Opened, name: &'static str) {
    cx.update_window(o.handle, |_, window, cx| window.dispatch_keystroke(gpui_kit::Keystroke::parse(name).expect("a key"), cx)).expect("the window is open");
    cx.run_until_parked();
}

fn write_in_the_sheet(cx: &mut TestAppContext, o: &Opened, words: &str) {
    let typed = o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.type_into_remark(words, window, cx))).expect("the window is open");
    assert!(typed, "a sheet is up to type in");
}

/// What the window reports of the sheet.
fn said(cx: &mut TestAppContext, o: &Opened) -> String {
    o.shell.read_with(cx, |shell, cx| shell.describe_remark(cx))
}

/// The numbers of the keeps now.
fn kept_numbers() -> Vec<u64> {
    remarks::numbers(&remarks::root()).map(|all| all.into_iter().map(|(number, _)| number).collect()).unwrap_or_default()
}

fn folder_of(number: u64) -> PathBuf {
    remarks::root().join(remarks::name_of(number))
}

/// A moment later than the time that the words stay: the sheet's line has gone.
fn let_the_words_go(cx: &mut TestAppContext) {
    cx.executor().advance_clock(Duration::from_secs(7));
    cx.run_until_parked();
}

#[gpui_kit::test]
fn a_window_that_is_no_trial_has_no_remark_key_and_no_sheet(cx: &mut TestAppContext) {
    let o = opened(cx);
    let before = kept_numbers();
    // The action is answered with nothing where `CURSIO_HOME` is not set (`remarks::is_trial` is what the window asks).
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.open_remark(false, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(said(cx, &o), "", "no sheet");
    assert!(!o.shell.read_with(cx, |shell, _| shell.remark_in_the_way()));
    // No binding is made for the chord in such a window, and one is in a trial.
    assert!(cx.update(|cx| crate::remark_ui::bindings_for(false, cx)).is_empty(), "no chord is bound outside a trial");
    assert_eq!(cx.update(|cx| crate::remark_ui::bindings_for(true, cx)).len(), 1, "one chord is bound in a trial");
    if std::env::var_os("CURSIO_HOME").is_none() {
        assert!(cx.update(|cx| crate::remark_ui::bindings(cx)).is_empty(), "this test's window has no data folder of its own, so the app binds nothing");
        // And the chord itself does nothing, though a binding were there: the action asks the window.
        cx.update(|cx| cx.bind_keys(crate::remark_ui::bindings_for(true, cx)));
        focus_the_pane(cx, &o);
        cx.simulate_keystrokes(o.handle, remarks::chord(true).expect("the chord of a trial"));
        cx.run_until_parked();
        assert_eq!(said(cx, &o), "", "the action of a window that is no trial opens nothing");
    }
    assert_eq!(kept_numbers(), before, "nothing was kept");
}

#[gpui_kit::test]
fn the_chord_pressed_on_the_keyboard_opens_the_sheet_where_the_keyboard_is(cx: &mut TestAppContext) {
    as_trial();
    let o = opened(cx);
    cx.update(|cx| cx.bind_keys(crate::remark_ui::bindings(cx)));
    focus_the_pane(cx, &o);
    let was = focus_of(cx, &o);
    cx.simulate_keystrokes(o.handle, remarks::chord(true).expect("the chord of a trial"));
    cx.run_until_parked();
    assert_eq!(said(cx, &o), "remark: writing \"\"\n", "the chord is bound, reaches the window and opens the sheet");
    assert_ne!(focus_of(cx, &o), was, "the sheet has the keyboard");
    key(cx, &o, "escape");
    assert_eq!(said(cx, &o), "");
    assert_eq!(focus_of(cx, &o), was, "and the keyboard is where it was");
}

#[gpui_kit::test]
fn the_chord_opens_a_sheet_that_takes_what_is_typed_and_return_keeps_it(cx: &mut TestAppContext) {
    let o = opened(cx);
    let before = kept_numbers();
    press_the_chord(cx, &o);
    assert_eq!(said(cx, &o), "remark: writing \"\"\n");
    write_in_the_sheet(cx, &o, "the draft is gone after a resize");
    assert_eq!(said(cx, &o), "remark: writing \"the draft is gone after a resize\"\n");
    key(cx, &o, "enter");

    let after = kept_numbers();
    assert_eq!(after.len(), before.len() + 1, "one keep was made: {before:?} then {after:?}");
    let number = *after.last().unwrap();
    assert!(said(cx, &o).starts_with(&format!("remark: kept {}", remarks::name_of(number))), "the window reports the number: {:?}", said(cx, &o));
    let folder = folder_of(number);
    let text = std::fs::read_to_string(folder.join(remarks::REMARK_FILE)).expect("remark.txt is in the keep");
    assert!(text.starts_with("remark: the draft is gone after a resize\n"), "{text}");
    for piece in [remarks::DESCRIBE_FILE, remarks::LOG_FILE, remarks::SCENE_FILE, remarks::PANES_FILE] {
        // The log of a test window may be none: then the piece is said to be missing and the others stand.
        if piece == remarks::LOG_FILE && !folder.join(piece).exists() {
            assert!(text.contains(&format!("{piece}: not kept, because ")), "{text}");
            continue;
        }
        assert!(folder.join(piece).is_file(), "{piece} is in the keep");
    }
    let describe = std::fs::read_to_string(folder.join(remarks::DESCRIBE_FILE)).unwrap();
    assert!(!describe.contains("remark: writing"), "the window was gathered before the sheet was up: {describe}");
    let panes = std::fs::read_to_string(folder.join(remarks::PANES_FILE)).unwrap();
    assert!(panes.contains("keyboard:"), "the pane file says where the keyboard was: {panes}");

    // The line at the foot goes after a moment, and the key works again.
    let_the_words_go(cx);
    assert_eq!(said(cx, &o), "", "the line has gone");
    assert!(!o.shell.read_with(cx, |shell, _| shell.remark_in_the_way()));
}

#[gpui_kit::test]
fn escape_keeps_nothing_and_the_sheet_goes(cx: &mut TestAppContext) {
    let o = opened(cx);
    let before = kept_numbers();
    press_the_chord(cx, &o);
    write_in_the_sheet(cx, &o, "never mind");
    key(cx, &o, "escape");
    assert_eq!(said(cx, &o), "", "the sheet is gone");
    assert_eq!(kept_numbers(), before, "nothing was kept");
    // A keep is not made later either.
    let_the_words_go(cx);
    assert_eq!(kept_numbers(), before);
}

#[gpui_kit::test]
fn the_key_that_closes_a_pane_closes_the_sheet_and_keeps_nothing(cx: &mut TestAppContext) {
    let o = opened(cx);
    let before = kept_numbers();
    focus_the_pane(cx, &o);
    press_the_chord(cx, &o);
    cx.update_window(o.handle, |_, window, cx| window.dispatch_action(Box::new(crate::actions::ClosePane), cx)).expect("the window is open");
    cx.run_until_parked();
    assert_eq!(said(cx, &o), "");
    assert_eq!(kept_numbers(), before);
    // And the pane that was in front is still there: the key closed the sheet and nothing else.
    assert!(o.shell.read_with(cx, |shell, _| shell.workspace().is_some()));
}

#[gpui_kit::test]
fn a_second_press_of_the_chord_while_the_sheet_is_up_changes_nothing(cx: &mut TestAppContext) {
    let o = opened(cx);
    press_the_chord(cx, &o);
    write_in_the_sheet(cx, &o, "half a line");
    press_the_chord(cx, &o);
    press_the_chord(cx, &o);
    assert_eq!(said(cx, &o), "remark: writing \"half a line\"\n", "what was written is still there, in the one sheet");
}

#[gpui_kit::test]
fn a_second_press_and_a_second_return_while_the_keep_is_made_leave_one_keep(cx: &mut TestAppContext) {
    let o = opened(cx);
    let before = kept_numbers();
    press_the_chord(cx, &o);
    write_in_the_sheet(cx, &o, "twice");
    // Both Returns and the chord come before anything is let run: the keep is still being made.
    o.handle
        .update(cx, |_, window, cx| {
            window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").expect("a key"), cx);
            window.dispatch_keystroke(gpui_kit::Keystroke::parse("enter").expect("a key"), cx);
            o.shell.update(cx, |shell, cx| shell.open_remark(true, window, cx));
        })
        .expect("the window is open");
    cx.run_until_parked();
    assert_eq!(kept_numbers().len(), before.len() + 1, "one keep for two Returns and a press");
    // The line at the foot is the one of that keep, and it goes in its time.
    assert!(said(cx, &o).starts_with("remark: kept "), "{:?}", said(cx, &o));
    let_the_words_go(cx);
    assert_eq!(said(cx, &o), "");
    assert_eq!(kept_numbers().len(), before.len() + 1);
}

#[gpui_kit::test]
fn a_press_while_the_line_of_the_last_keep_is_up_makes_a_new_sheet(cx: &mut TestAppContext) {
    let o = opened(cx);
    press_the_chord(cx, &o);
    write_in_the_sheet(cx, &o, "first");
    key(cx, &o, "enter");
    assert!(said(cx, &o).starts_with("remark: kept "));
    // The line is no sheet: the key opens one at once, and the first keep is not undone by it.
    let first = kept_numbers();
    press_the_chord(cx, &o);
    assert_eq!(said(cx, &o), "remark: writing \"\"\n");
    key(cx, &o, "escape");
    assert_eq!(kept_numbers(), first);
}

#[gpui_kit::test]
fn a_line_with_no_words_is_a_keep_all_the_same(cx: &mut TestAppContext) {
    let o = opened(cx);
    let before = kept_numbers();
    press_the_chord(cx, &o);
    key(cx, &o, "enter");
    let after = kept_numbers();
    assert_eq!(after.len(), before.len() + 1, "the state is the point, and it is kept");
    let text = std::fs::read_to_string(folder_of(*after.last().unwrap()).join(remarks::REMARK_FILE)).unwrap();
    assert!(text.starts_with(&format!("remark: {}\n", remarks::NO_WORDS)), "{text}");
}

#[gpui_kit::test]
fn a_keep_that_failed_is_reported_with_its_reason_and_stays_longer_than_one_that_went_well(cx: &mut TestAppContext) {
    let o = opened(cx);
    press_the_chord(cx, &o);
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.remark_kept(Err("the disk is full".to_string()), window, cx))).expect("the window is open");
    assert_eq!(said(cx, &o), "remark: not kept: the disk is full\n", "the reason is told, and a number is not");
    // The two seconds of a keep that went well are not enough to read a reason in.
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
    assert!(said(cx, &o).starts_with("remark: not kept"), "{:?}", said(cx, &o));
    let_the_words_go(cx);
    assert_eq!(said(cx, &o), "");
    assert!(!o.shell.read_with(cx, |shell, _| shell.remark_in_the_way()), "and the key works again");
}

#[gpui_kit::test]
fn a_keep_that_only_lacks_what_the_machine_may_not_have_is_said_as_plainly_as_a_whole_one(cx: &mut TestAppContext) {
    let o = opened(cx);
    press_the_chord(cx, &o);
    let kept = remarks::Kept {
        number: 7,
        missing: vec![(remarks::LOG_FILE, "window.log cannot be read: it is not there".to_string()), (remarks::PICTURE_FILE, "this build has none".to_string())],
    };
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.remark_kept(Ok(kept), window, cx))).expect("the window is open");
    assert_eq!(said(cx, &o), "remark: kept 007\n");
    // It is no trouble, so the two seconds are all that it stays.
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
    assert_eq!(said(cx, &o), "", "the line has gone");
    // A keep that lost what the window said of itself is told with what, and stays longer.
    press_the_chord(cx, &o);
    let lost = remarks::Kept { number: 8, missing: vec![(remarks::SCENE_FILE, "no window is open on this computer".to_string())] };
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.remark_kept(Ok(lost), window, cx))).expect("the window is open");
    assert_eq!(said(cx, &o), "remark: kept 008 without scene.txt\n");
    cx.executor().advance_clock(Duration::from_secs(3));
    cx.run_until_parked();
    assert!(said(cx, &o).starts_with("remark: kept 008"), "a keep that lost a piece stays longer than two seconds");
    let_the_words_go(cx);
    assert_eq!(said(cx, &o), "");
}

#[gpui_kit::test]
fn the_keyboard_goes_back_to_where_it_was_whether_the_sheet_was_kept_or_left(cx: &mut TestAppContext) {
    for way in ["enter", "escape"] {
        let o = opened(cx);
        focus_the_pane(cx, &o);
        let was = focus_of(cx, &o);
        press_the_chord(cx, &o);
        assert_ne!(focus_of(cx, &o), was, "{way}: the sheet has the keyboard");
        key(cx, &o, way);
        assert_eq!(focus_of(cx, &o), was, "{way}: the keyboard is where it was");
        let_the_words_go(cx);
    }
}

#[gpui_kit::test]
fn a_press_with_the_palette_open_keeps_the_palette_in_the_state_and_gives_it_the_keyboard_back(cx: &mut TestAppContext) {
    let o = opened(cx);
    focus_the_pane(cx, &o);
    cx.update_window(o.handle, |_, window, cx| window.dispatch_action(Box::new(crate::actions::TogglePalette), cx)).expect("the window is open");
    draw(cx, &o);
    let describe = |cx: &mut TestAppContext| o.shell.read_with(cx, |shell, cx| shell.describe(cx));
    assert!(describe(cx).contains("palette:"), "the palette is open: {}", describe(cx));
    let was = focus_of(cx, &o);
    press_the_chord(cx, &o);
    write_in_the_sheet(cx, &o, "over the palette");
    key(cx, &o, "enter");
    let number = *kept_numbers().last().expect("a keep was made");
    let kept = std::fs::read_to_string(folder_of(number).join(remarks::DESCRIBE_FILE)).unwrap();
    assert!(kept.contains("palette:"), "the palette is in the state that was kept: {kept}");
    let_the_words_go(cx);
    assert!(describe(cx).contains("palette:"), "the palette is still open");
    assert_eq!(focus_of(cx, &o), was, "and the keyboard is in it again");
}

#[gpui_kit::test]
fn a_press_with_another_sheet_up_keeps_that_sheet_in_the_state_and_gives_the_keyboard_back_to_it(cx: &mut TestAppContext) {
    let o = opened(cx);
    // The card of the scene is another sheet over the window; the key is pressed over it.
    o.handle.update(cx, |_, window, cx| o.shell.update(cx, |shell, cx| shell.open_scene_card(window, cx))).expect("the window is open");
    cx.run_until_parked();
    let other = o.shell.read_with(cx, |shell, cx| shell.describe_scene_card(cx));
    let first_line = other.lines().next().expect("the card says something of itself").to_string();
    let was = focus_of(cx, &o);
    press_the_chord(cx, &o);
    write_in_the_sheet(cx, &o, "over a sheet");
    key(cx, &o, "enter");
    let number = *kept_numbers().last().expect("a keep was made");
    let describe = std::fs::read_to_string(folder_of(number).join(remarks::DESCRIBE_FILE)).unwrap();
    // What the other sheet says of itself is in the keep, and the sheet of the key is not.
    assert!(describe.contains(&first_line), "the sheet that was up is in describe.txt: {first_line:?}");
    assert!(!describe.contains("remark: writing"));
    let_the_words_go(cx);
    assert!(o.shell.read_with(cx, |shell, _| shell.scene_card.is_some()), "the sheet that was up is still up");
    assert_eq!(focus_of(cx, &o), was, "the keyboard went back to the sheet that had it");
}
