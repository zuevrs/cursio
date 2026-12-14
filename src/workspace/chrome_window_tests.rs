//! The calm chrome in a window (`build127_calm_chrome_rex_model`): where the switch of a pane's head stands whatever else the head has, which
//! buttons the head and the bar draw when the person hid some, the lines of the menu that stand for what is not drawn, and the arithmetic of
//! the widths of both. The windows are GPUI's test platform and the panes are stand-ins: nothing runs in them. What each list of Customize
//! View says is data and is tested beside it (`customize_view.rs`); here the menu is opened in a window and pressed.

use super::bar::{bar_draws, bar_keeps};
use super::door_tests::{quiet_workspace, tab_of};
use super::menus::{PaneMenuKind, pane_menu_lines};
use super::pane_view::{Buttons, HeaderChips, PaneHide, header_fit, short_title};
use super::popover_kit::{click, drawn, spots, window};
use super::*;
use crate::chrome_buttons::{Hidden, Place};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// Every button of a pane's head that a person can hide (`chrome_buttons`): the sign of Find, the four of the calm set that arrange panes, and the
/// switch between a Thread and the agent's screen (`build133` t5).
const EVERY_HIDEABLE_PANE_BUTTON: [&str; 6] = ["chat-find-open", "pane-zoom", "pane-split-right", "pane-split-down", "pane-float", "pane-switch"];

/// The same without the switch: the test of the switch's place hides everything else, so that the switch is still drawn (it can be hidden since
/// `build133` t5, and a hidden switch has no place to test).
const EVERY_PANE_BUTTON_BUT_THE_SWITCH: [&str; 5] = ["chat-find-open", "pane-zoom", "pane-split-right", "pane-split-down", "pane-float"];

fn strings(list: &[&str]) -> Vec<String> {
    list.iter().map(|word| word.to_string()).collect()
}

/// A window `width` points wide with one tab of `ids` side by side (stand-ins), the keys bound as the app binds them, and the two lists of
/// hidden buttons as the file would say them (`None` is a file that says nothing: nothing hidden in a test).
pub(super) fn scene(cx: &mut TestAppContext, width: f32, ids: &[PaneId], bar: Option<&[&str]>, pane: Option<&[&str]>) -> Scene {
    let ids = ids.to_vec();
    let (bar, pane) = (bar.map(strings), pane.map(strings));
    let (guard, handle, workspace) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        ws.config.bar_buttons_hidden = bar;
        ws.config.pane_buttons_hidden = pane;
        tab_of(&mut ws, &ids, "calm", window, cx);
        ws.focus_current(window, cx);
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    let time = Duration::from_millis(600);
    cx.executor().advance_clock(time);
    crate::widgets::advance_clock(time);
    cx.run_until_parked();
    (guard, handle, workspace)
}

/// What the agent says of a session that is ready: a first question and its answer, so that the Thread has a list.
pub(super) fn a_thread(pane: PaneId, said: &str) -> Vec<crate::chat::Event> {
    vec![
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("calm-{pane}")) },
        crate::chat::Event::User { text: "Which file calls new()?".into(), queued: false, files: Vec::new() },
        crate::chat::Event::Said { text: said.into(), fresh: true },
        crate::chat::Event::Done { how: crate::chat::How::Fine, words: "done".into(), secs: 1 },
    ]
}

/// A Thread that is ready and has nothing in it yet.
fn an_empty_thread(pane: PaneId) -> Vec<crate::chat::Event> {
    vec![
        crate::chat::Event::Reset,
        crate::chat::Event::Hello { who: "Claude".into(), cwd: format!("/w/{pane}"), ready: true, session: Some(format!("calm-{pane}")) },
    ]
}

/// The pane `pane` hears `events`, and the window is drawn again.
pub(super) fn hear(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, pane: PaneId, events: &[crate::chat::Event]) {
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&pane].terminal.clone();
        terminal.update(cx, |terminal, cx| terminal.hears(events, cx));
    });
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
}

/// Where the head of `pane`, its `...`, its switch (`pane-term` over a Thread, `pane-chat` over an agent's own screen) and its close button
/// stand: `(head, more, switch, close)`, each as left, top, width and height.
fn head_of(cx: &mut TestAppContext, handle: AnyWindowHandle, pane: PaneId, switch: &str) -> ([f32; 4], [f32; 4], [f32; 4], [f32; 4]) {
    let boxes = spots(cx, handle, "pane-");
    let at = |name: String| *boxes.get(&name).unwrap_or_else(|| panic!("no {name}; what is drawn: {:?}", boxes.keys().collect::<Vec<_>>()));
    (at(format!("pane-head-{pane}")), at(format!("pane-move-{pane}")), at(format!("{switch}-{pane}")), at(format!("pane-close-{pane}")))
}

/// The keys that the lines of the head menu of this pane say beside their words, by the line's key.
fn head_menu_shortcuts(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> std::collections::BTreeMap<String, &'static str> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(pane, PaneMenuKind::Head, cx)).groups.into_iter().flatten().map(|line| (line.key, line.shortcut)).collect()
    })
}

/// The keys of the lines of the head menu of this pane, in the order they are shown.
fn head_menu_keys(cx: &mut TestAppContext, workspace: &Entity<Workspace>, pane: PaneId) -> Vec<String> {
    cx.update(|cx| {
        let ws = workspace.read(cx);
        pane_menu_lines(PaneMenuKind::Head, ws.pane_facts(pane, PaneMenuKind::Head, cx)).groups.into_iter().flatten().map(|line| line.key).collect()
    })
}

pub(super) fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 0.5
}

// ---- the head ----------------------------------------------------------------------------------------------------------------------------

/// build127 t4, the fault that was there: the switch stood BEFORE the head's hover-only buttons, which keep their room while they are not
/// drawn, so at rest it floated 100 points from the end of the head, and its distance from the close button changed with the number of
/// buttons (a pane that is alone in its tab has no zoom and no float; a narrow one has folded its buttons). Now the switch is the third
/// from the end of the head, the `...` and the close button after it, one button and a gap from each other, in every head.
#[gpui_kit::test]
fn the_switch_stands_two_buttons_before_the_end_whatever_else_the_head_has(cx: &mut TestAppContext) {
    let long = "The parser keeps its own copy of the tokens, so the second pass reads the same list again and the cost doubles for long files.";
    type Case<'a> = (&'a str, f32, &'a [PaneId], Option<&'a [&'a str]>, Vec<crate::chat::Event>);
    let cases: [Case; 7] = [
        ("a Thread alone in its tab: no zoom, no float", 1100.0, &[91], None, a_thread(91, "src/main.rs calls it twice.")),
        ("a Thread with company: zoom and float are drawn", 1500.0, &[91, 92], None, a_thread(91, "src/main.rs calls it twice.")),
        // Mended to the new fact (`build133` t5, rule 8): the list of every button that can be hidden now holds the switch, which would take the very
        // button this test measures away, so the case hides every other one.
        ("the same with every other button that can be hidden hidden", 1500.0, &[91, 92], Some(&EVERY_PANE_BUTTON_BUT_THE_SWITCH), a_thread(91, "src/main.rs calls it twice.")),
        ("a narrow pane alone", 380.0, &[91], None, a_thread(91, "src/main.rs calls it twice.")),
        ("a narrow pane with company", 760.0, &[91, 92], None, a_thread(91, "src/main.rs calls it twice.")),
        ("an empty Thread", 1100.0, &[91], None, an_empty_thread(91)),
        ("a Thread with a long sentence", 1100.0, &[91], None, a_thread(91, long)),
    ];
    let mut offsets = Vec::new();
    for (what, width, ids, hidden, events) in cases {
        let (_guard, handle, workspace) = scene(cx, width, ids, None, hidden);
        hear(cx, handle, &workspace, 91, &events);
        let (head, more, switch, close) = head_of(cx, handle, 91, "pane-term");
        let step = controls::ICON_BUTTON + crate::design::rhythm::BETWEEN_BUTTONS;
        assert!(near(close[0] - more[0], step), "{what}: the `...` is right before the close button: {more:?} {close:?}");
        assert!(near(more[0] - switch[0], step), "{what}: the switch is right before the `...`: {switch:?} {more:?}");
        offsets.push((what, head[0] + head[2] - (switch[0] + switch[2])));
    }
    let first = offsets[0].1;
    for (what, offset) in &offsets {
        assert!(near(*offset, first), "{what}: the switch is {offset} points from the end of the head, and {first} in the first scene: {offsets:?}");
    }
}

/// The screen of an agent has the same arrangement, with the switch that goes to its Thread.
#[gpui_kit::test]
fn the_switch_of_an_agents_own_screen_is_in_the_same_place(cx: &mut TestAppContext) {
    let mut offsets = Vec::new();
    for (width, ids) in [(1100.0, &[91][..]), (1500.0, &[91, 92][..]), (380.0, &[91][..])] {
        let (_guard, handle, workspace) = scene(cx, width, ids, None, None);
        cx.update(|cx| {
            let screen = workspace.read(cx).panes[&91].terminal.clone();
            screen.update(cx, |terminal, _| terminal.process = Some("claude".to_string()));
        });
        let (head, more, switch, close) = head_of(cx, handle, 91, "pane-chat");
        let step = controls::ICON_BUTTON + crate::design::rhythm::BETWEEN_BUTTONS;
        assert!(near(close[0] - more[0], step) && near(more[0] - switch[0], step), "at {width}: {switch:?} {more:?} {close:?}");
        offsets.push(head[0] + head[2] - (switch[0] + switch[2]));
    }
    assert!(offsets.iter().all(|offset| near(*offset, offsets[0])), "{offsets:?}");
}

/// The head's right group in a roomy head, from the left: Find, Zoom, Split right, Split down, Float pane, the switch, the `...` and
/// Close, each one button and a gap from the next, so that nothing stands alone in the middle of the head.
#[gpui_kit::test]
fn the_right_group_of_a_roomy_head_is_one_run_of_buttons_that_ends_with_the_switch_the_menu_and_close(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92], None, None);
    hear(cx, handle, &workspace, 91, &a_thread(91, "src/main.rs calls it twice."));
    let boxes = spots(cx, handle, "");
    let names = ["chat-find-open", "pane-zoom-91", "pane-split-right-91", "pane-split-down-91", "pane-float-91", "pane-term-91", "pane-move-91", "pane-close-91"];
    let at: Vec<[f32; 4]> =
        names.iter().map(|name| *boxes.get(*name).unwrap_or_else(|| panic!("no {name}; what is drawn: {:?}", boxes.keys().collect::<Vec<_>>()))).collect();
    for (pair, words) in at.windows(2).zip(names.windows(2)) {
        assert!(near(pair[1][0] - pair[0][0], controls::ICON_BUTTON + crate::design::rhythm::BETWEEN_BUTTONS), "{} then {}: {:?} {:?}", words[0], words[1], pair[0], pair[1]);
        assert!(near(pair[1][1], pair[0][1]), "{} and {} are on one line: {:?} {:?}", words[0], words[1], pair[0], pair[1]);
    }
}

/// A button that the person hid is not drawn, in any pane, and the head's menu has a line for it (the key and the menu stay).
#[gpui_kit::test]
fn a_button_the_person_hid_is_not_drawn_and_its_line_is_in_the_menu_of_the_head(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92], None, Some(&EVERY_HIDEABLE_PANE_BUTTON));
    hear(cx, handle, &workspace, 91, &a_thread(91, "src/main.rs calls it twice."));
    let names = drawn(cx, handle, "");
    // Mended to the new fact (`build133` t5, rule 8): the switch is one of the buttons that a person may hide (`pane-switch`), so it is gone from the
    // head here and has its line in the menu, with its key; it was the one that stayed on every pane that has the choice.
    for gone in ["chat-find-open", "pane-zoom-91", "pane-split-right-91", "pane-split-down-91", "pane-float-91", "pane-term-91", "pane-zoom-92", "pane-split-right-92", "pane-float-92"] {
        assert!(!names.contains(&gone.to_string()), "{gone} is hidden and not drawn: {names:?}");
    }
    for stays in ["pane-move-91", "pane-close-91", "pane-move-92", "pane-close-92"] {
        assert!(names.contains(&stays.to_string()), "{stays} cannot be hidden: {names:?}");
    }
    let keys = head_menu_keys(cx, &workspace, 91);
    for line in ["split-right", "split-down", "float", "zoom", "find-in-thread", "form-screen"] {
        assert!(keys.contains(&line.to_string()), "the menu has a line `{line}`: {keys:?}");
    }
    // Each line that stands for a button that the head does not draw says the key that does the same, switch included.
    let shortcuts = head_menu_shortcuts(cx, &workspace, 91);
    for (line, key) in [("split-right", "split-right"), ("split-down", "split-down"), ("float", "pop-out-pane"), ("zoom", "zoom-pane"), ("find-in-thread", "find"), ("form-screen", "switch-form")] {
        assert_eq!(shortcuts.get(line).copied(), Some(crate::keymap::live::shown(key)), "the line `{line}` says the key of `{key}`: {shortcuts:?}");
    }
}

/// The calm head: the sign of Find, the `...` and Close; no split, no zoom, no picture in picture, and no switch (`build133` t5: it was the one that
/// stood alone at the far right of an otherwise empty head, the owner's pictures 02 and 03, and its line is in the `...` menu with its key).
#[gpui_kit::test]
fn the_calm_head_draws_find_the_menu_and_close_and_nothing_to_switch_split_zoom_or_float(cx: &mut TestAppContext) {
    let calm = Hidden::calm(Place::Pane);
    let calm: Vec<&str> = calm.written().iter().map(String::as_str).collect();
    let (_guard, handle, workspace) = scene(cx, 1500.0, &[91, 92], None, Some(&calm));
    hear(cx, handle, &workspace, 91, &a_thread(91, "src/main.rs calls it twice."));
    let names = drawn(cx, handle, "");
    let head: Vec<&String> = names.iter().filter(|name| name.starts_with("pane-") && name.ends_with("-91")).collect();
    assert!(names.contains(&"chat-find-open".to_string()), "Find stays where there is a Thread: {names:?}");
    for stays in ["pane-move-91", "pane-close-91"] {
        assert!(names.contains(&stays.to_string()), "{stays}: {head:?}");
    }
    for gone in ["pane-zoom-91", "pane-split-right-91", "pane-split-down-91", "pane-float-91", "pane-term-91"] {
        assert!(!names.contains(&gone.to_string()), "{gone} is not in the calm head: {head:?}");
    }
    assert!(head_menu_keys(cx, &workspace, 91).contains(&"form-screen".to_string()), "the switch is a line of the `...` menu then");
}

/// A hidden button gives its room back and takes nothing from the rest: at no width does anything else of the head go that stayed without the
/// hiding, and the buttons fold at a narrower head.
#[test]
fn hiding_a_button_never_takes_anything_else_from_the_head() {
    let heads = [
        HeaderChips { heading_chars: 12, form: true, folder_chars: 16, branch_chars: 4, sentence_chars: 40, find: true, zoomable: true, ..Default::default() },
        HeaderChips { heading_chars: 3, form: true, state_chars: Some(9), zoomable: true, find: true, running: true, ..Default::default() },
        HeaderChips { heading_chars: 30, form: true, folder_chars: 30, branch_chars: 12, sentence_chars: 80, zoomable: true, ..Default::default() },
    ];
    let hide = PaneHide { zoom: true, split_right: true, split_down: true, float: true, ..Default::default() };
    for head in heads {
        for width in (120..1400).step_by(4) {
            let width = width as f32;
            let (before, after) = (header_fit(width, head), header_fit(width, HeaderChips { hidden: hide, ..head }));
            assert!(
                after.sentence >= before.sentence
                    && after.branch >= before.branch
                    && after.folder >= before.folder
                    && after.state >= before.state
                    && after.form >= before.form
                    && after.find >= before.find
                    && after.zoomed >= before.zoomed
                    && after.running >= before.running,
                "at {width}: hiding took something: {before:?} {after:?}"
            );
            assert!(!(before.buttons == Buttons::Full && after.buttons == Buttons::Folded), "at {width}: the buttons fold sooner for hiding some");
        }
    }
    let head = heads[0];
    let folds = |chips: HeaderChips| (120..1400).rev().find(|width| header_fit(*width as f32, chips).buttons == Buttons::Folded);
    let (all, fewer) = (folds(head).expect("the buttons fold somewhere"), folds(HeaderChips { hidden: hide, ..head }));
    assert!(fewer.is_none_or(|fewer| fewer < all), "four buttons less: the head folds the rest at a narrower width ({all} before)");
}

/// A sign of Find that the person hid counts for no room, the same as a sign that never was.
#[test]
fn a_hidden_sign_of_find_takes_no_room_and_a_hidden_button_that_is_not_there_takes_none() {
    let head = HeaderChips { heading_chars: 12, form: true, folder_chars: 16, branch_chars: 4, sentence_chars: 40, find: true, ..Default::default() };
    let bare = HeaderChips { find: false, ..head };
    let hidden = HeaderChips { hidden: PaneHide { find: true, ..Default::default() }, ..head };
    for width in (120..1400).step_by(4) {
        assert_eq!(header_fit(width as f32, hidden), header_fit(width as f32, bare), "at {width}");
    }
    // A pane that is alone in its tab has no zoom and no float, so hiding them changes nothing there.
    let alone = HeaderChips { zoomable: false, ..head };
    let alone_hidden = HeaderChips { hidden: PaneHide { zoom: true, float: true, ..Default::default() }, ..alone };
    for width in (120..1400).step_by(4) {
        assert_eq!(header_fit(width as f32, alone), header_fit(width as f32, alone_hidden), "at {width}");
    }
}

/// The calm head's title: the first clause of the agent's last line and not more than 36 letters, nothing for a line that ends in a colon.
#[test]
fn the_title_of_a_calm_head_is_the_first_clause_cut_at_36_letters_and_never_a_line_that_ends_in_a_colon() {
    let table: [(&str, Option<&str>); 18] = [
        ("Fixed the failing test", Some("Fixed the failing test")),
        ("Fixed the failing test, then ran the suite", Some("Fixed the failing test")),
        ("Done.", Some("Done")),
        ("Let me look at these files:", None),
        ("Fixed it. Next, let me check these:", None),
        ("Updated v1.2.3 of the parser", Some("Updated v1.2.3 of the parser")),
        ("Read src/a.rs, then src/b.rs", Some("Read src/a.rs")),
        ("It is slow - the second pass reads the list again", Some("It is slow")),
        ("Why does it fail? Let me check.", Some("Why does it fail")),
        ("First line\nsecond line", Some("First line")),
        ("Wait: a moment", Some("Wait: a moment")),
        ("Done: the checks ran, one test fails", Some("Done: the checks ran")),
        ("", None),
        ("   ", None),
        ("Renamed the module and moved its tests next to the code they cover", Some("Renamed the module and moved its\u{2026}")),
        ("Supercalifragilisticexpialidocious_and_more_letters_here", Some("Supercalifragilisticexpialidocious_\u{2026}")),
        ("\u{418}\u{441}\u{43f}\u{440}\u{430}\u{432}\u{438}\u{43b} \u{442}\u{435}\u{441}\u{442}, \u{43f}\u{43e}\u{442}\u{43e}\u{43c} \u{437}\u{430}\u{43f}\u{443}\u{441}\u{442}\u{438}\u{43b}", Some("\u{418}\u{441}\u{43f}\u{440}\u{430}\u{432}\u{438}\u{43b} \u{442}\u{435}\u{441}\u{442}")),
        ("A line of exactly thirty-six letters!", Some("A line of exactly thirty-six letters")),
    ];
    for (line, title) in table {
        assert_eq!(short_title(line).as_deref(), title, "{line:?}");
    }
    for line in ["a very long first clause that goes on and on without any mark at all for many words", "Renamed the module and moved its tests next to the code"] {
        let title = short_title(line).expect("a title");
        assert!(title.chars().count() <= 36, "{title:?} is {} letters", title.chars().count());
    }
}

// ---- the bar -----------------------------------------------------------------------------------------------------------------------------

/// With nothing hidden the bar's right side draws what it drew before a person could hide a button, at every room.
#[test]
fn with_nothing_hidden_the_bar_draws_what_it_always_drew_at_every_room() {
    let nothing = Hidden::saved(&[]);
    for room in (-60..800).map(|room| room as f32) {
        let (old, now) = (bar_keeps(room), bar_draws(room, &nothing, false, true));
        assert_eq!((now.project, now.board, now.files), (old.project, old.board, old.files), "at a room of {room}");
        assert!(now.palette, "the search is never taken away ({room})");
        let without_project = bar_draws(room, &nothing, false, false);
        assert!(!without_project.project && (without_project.board, without_project.files) == (old.board, old.files), "at a room of {room}");
    }
}

/// The calm bar has no board, and it is a line of the one menu; its project gives way 48 points of room later (80 with the new task, which is no button
/// of the bar since fix417, his A852, rule 8: the new fact), because the board is not in front of it.
#[test]
fn the_calm_bar_leaves_the_board_to_the_menu_and_gives_up_the_project_then_the_files() {
    let (nothing, calm) = (Hidden::saved(&[]), Hidden::calm(Place::Bar));
    for room in (-60..800).map(|room| room as f32) {
        let now = bar_draws(room, &calm, false, true);
        assert!(!now.board, "hidden by the person: not drawn at {room}");
        assert!(now.away.contains(&"bar-board") && !now.away.contains(&"bar-new-task"), "it has its line in the one menu, and a new task has none: {:?}", now.away);
        assert!(now.palette);
        assert!(!now.project || now.files, "the project goes before the files at {room}: {now:?}");
    }
    let first_with_project = |hidden: &Hidden| (0..900).map(|room| room as f32).find(|room| bar_draws(*room, hidden, false, true).project).expect("a room that holds it");
    // The board takes 48 points (a button of 28, its gap and the room of the number).
    assert_eq!(first_with_project(&nothing) - first_with_project(&calm), 48.0);
    let first_with_files = |hidden: &Hidden| (0..900).map(|room| room as f32).find(|room| bar_draws(*room, hidden, false, true).files).expect("a room that holds it");
    assert_eq!(first_with_files(&nothing), first_with_files(&calm), "the files' button goes at the room it went at");
}

/// The board comes back, with its number, while something waits for the person, though the button is hidden.
#[test]
fn the_board_comes_back_while_something_waits_and_goes_again() {
    let calm = Hidden::calm(Place::Bar);
    let waiting = bar_draws(700.0, &calm, true, true);
    assert!(waiting.board, "{waiting:?}");
    assert!(!waiting.away.contains(&"bar-board"), "{:?}", waiting.away);
    let quiet = bar_draws(700.0, &calm, false, true);
    assert!(!quiet.board, "{quiet:?}");
}

/// The badge on the menu's button counts what the ROOM took and never what a person hid (`BarDraws::took`): a bar with room for everything took nothing, a button that a person hid is in `away` and not
/// in `took` at any room, and every button that the room took is one of the menu's lines too.
#[test]
fn the_buttons_that_the_room_took_are_told_apart_from_the_ones_a_person_hid() {
    let (nothing, calm) = (Hidden::saved(&[]), Hidden::calm(Place::Bar));
    for hidden in [&nothing, &calm] {
        let wide = bar_draws(900.0, hidden, false, true);
        assert!(wide.took.is_empty(), "the room holds every button: {wide:?}");
    }
    assert!(bar_draws(900.0, &calm, false, true).away.contains(&"bar-board"), "a person's hiding is a line of the menu all the same");
    assert!(!bar_draws(0.0, &nothing, false, true).took.is_empty(), "a bar with no room for its buttons took some");
    for room in (-60..900).map(|room| room as f32) {
        let (now, hidden) = (bar_draws(room, &nothing, false, true), bar_draws(room, &calm, false, true));
        assert!(now.took.iter().all(|id| now.away.contains(id)), "a taken button is a line of the menu at {room}: {now:?}");
        assert!(!hidden.took.contains(&"bar-board"), "the board that a person hid is theirs and not the room's at {room}: {hidden:?}");
    }
}

/// The buttons of the bar, by their names: none of them may lie over another, or outside the window, at any width, with nothing hidden or with
/// the calm set; and each width draws what the old rule drew (the board down to a window of 376, the files down to 328; the new task and the layout button are no buttons since fix417).
#[gpui_kit::test]
fn the_buttons_of_the_bar_never_overlap_at_any_width(cx: &mut TestAppContext) {
    // MENDED to the new fact (`build_horizontal_sessions_door`, his A983c, rule 8): the clock is a button of the strip's bar again, and it stands before the scope's chip at every width.
    const NAMES: [&str; 8] = ["sessions", "strip-scope-chip", "tabs-all", "new-tab", "palette", "files", "bar-board", "bar-more"];
    let calm = Hidden::calm(Place::Bar);
    let calm: Vec<&str> = calm.written().iter().map(String::as_str).collect();
    for (set, hidden) in [("nothing hidden", Some(&[][..])), ("the calm set", Some(&calm[..]))] {
        // MENDED to the new fact (`build_horizontal_sessions_door`, his A983c, rule 8): the clock takes 36 points of the strip's row, so the narrowest window of the sample is 330 (at 300 the left
        // group ended past the search, which the app never shows, for it opens no window under 560) and the board's button needs 36 points more than the 376 it needed: 412.
        for width in [330.0, 360.0, 396.0, 450.0, 520.0, 700.0, 1100.0] {
            let (_guard, handle, _workspace) = scene(cx, width, &[1], hidden, None);
            let boxes = spots(cx, handle, "");
            let there: Vec<(&str, [f32; 4])> = NAMES.iter().filter_map(|name| boxes.get(*name).map(|at| (*name, *at))).collect();
            let has = |name: &str| there.iter().any(|(there, _)| *there == name);
            // MENDED to the new fact (`search_given_up`): where the room of the right side is short (the window of 330 drew the strip's chip, the chip of the tabs and the one menu, the search and the
            // plus gone to the menu) the search is a line of the one menu, and it is the one menu that is never taken away. Where the room holds the search it is drawn, as in every window from 396 up.
            const SEARCH_SURE: f32 = 396.0;
            assert!(has("bar-more"), "{set} at {width}: the one menu is never taken away: {there:?}");
            assert!(has("palette") || width < SEARCH_SURE, "{set} at {width}: the search is not drawn in a window that has the room for it: {there:?}");
            // MENDED to the new fact (b4345, his A1151: a lone tab keeps the room its name asks of the strip, `tabs::CROWDED_WIDTH` at the least, and not the chip's `ALL_TABS_ROOM`, so the buttons give way
            // before the name is cut): the board's button needs what the tab asks over that chip more than it did, 484 and not 412.
            // MENDED again to the new fact (`pack_tab_list_one_rule_1202`, his A1212c, rule 8): the bar has the one control of the tabs first (a button and its gap, `strip_control_room`), 36 points of the row, so the
            // board's button needs 36 points more than it did. The 484 above was the least that the arithmetic gave, and the samples never stood on its edge (450 and 520), so it was read as an exact width only
            // while 520 stood well past it; with the control the least is 520, the window of 520 draws no board (seen in the boxes of its failure, with room between the tab and the buttons), and the exact width
            // is somewhere between 520 and 700. So what is read is what the samples can say: no board in a window narrower than the least, and the board in every one as wide as 700.
            let board_least = 412.0 + crate::tabs::CROWDED_WIDTH - crate::tabs::ALL_TABS_ROOM + crate::design::rhythm::CONTROL + crate::design::rhythm::BETWEEN_THINGS;
            const BOARD_SURE: f32 = 700.0;
            assert!(!has("bar-board") || (set == "nothing hidden" && width >= board_least), "{set} at {width}: the board is drawn in a window that has not the room for it: {there:?}");
            assert!(has("bar-board") || !(set == "nothing hidden" && width >= BOARD_SURE), "{set} at {width}: the board is not drawn in a window that has the room for it: {there:?}");
            assert!(!boxes.contains_key("bar-new-task") && !boxes.contains_key("tabs-layout"), "{set} at {width}: a new task and the layout button are no buttons of the bar: {:?}", boxes.keys().collect::<Vec<_>>());
            for (n, (name, at)) in there.iter().enumerate() {
                assert!(at[0] >= -0.5 && at[0] + at[2] <= width + 0.5, "{set} at {width}: {name} {at:?} is outside the window");
                for (other, over) in &there[n + 1..] {
                    assert!(at[0] + at[2] <= over[0] + 0.5 || over[0] + over[2] <= at[0] + 0.5, "{set} at {width}: {name} {at:?} lies over {other} {over:?}");
                }
            }
        }
    }
}

// ---- Customize View in a window ------------------------------------------------------------------------------------------------------------

/// The settings that the window asks the shell to write, in order, while the returned handle is kept.
fn listen(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> (Rc<RefCell<Vec<Pick>>>, gpui_kit::Subscription) {
    let heard = Rc::new(RefCell::new(Vec::<Pick>::new()));
    let ears = heard.clone();
    let listening = cx.update(|cx| {
        cx.subscribe(workspace, move |_, event: &WorkspaceEvent, _| {
            if let WorkspaceEvent::Setting(pick) = event {
                ears.borrow_mut().push(pick.clone());
            }
        })
    });
    (heard, listening)
}

/// Opens Customize View at a place of the bar, as a right press there would.
fn open_customize(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| ws.open_customize_view(gpui_kit::point(gpui_kit::px(300.0), gpui_kit::px(30.0)), window, cx))
        })
        .expect("the window is open");
    cx.run_until_parked();
}

/// The menu has the six lists in Rex's order, and a list opens in the place of the menu with a line for each button, with its Reset last.
#[gpui_kit::test]
fn customize_view_opens_its_six_lists_and_the_list_of_buttons_has_a_line_for_each_button_and_a_reset(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 900.0, &[1], Some(&[]), Some(&[]));
    open_customize(cx, handle, &workspace);
    let top = drawn(cx, handle, "customize-");
    for list in ["customize-color-scheme", "customize-tab-style", "customize-pane-style", "customize-interface-style", "customize-tab-buttons", "customize-pane-buttons"] {
        assert!(top.contains(&list.to_string()), "{list}: {top:?}");
    }
    click(cx, handle, "customize-", "customize-tab-buttons");
    let bar = drawn(cx, handle, "customize-");
    // MENDED to the new fact (`build_horizontal_sessions_door`, his A983c, rule 8): the clock is the strip's button again, so its row is the first of the list.
    for line in ["customize-button-sessions", "customize-button-new-tab", "customize-button-palette", "customize-button-bar-board", "customize-button-files", "customize-reset-bar"] {
        assert!(bar.contains(&line.to_string()), "{line}: {bar:?}");
    }
    // build311_horizontal_project_chip (his A912a): the bar's own project chip is not drawn in the strip (the scope's chip is nobody's to hide), so Customize View has no row for it.
    assert!(!bar.contains(&"customize-button-projects-chip".to_string()), "customize-button-projects-chip is no button of the strip now: {bar:?}");
    // fix417 (his A852, rule 8): a new task and the layout button are no buttons, so the list has no line for them.
    for line in ["customize-button-bar-new-task", "customize-button-tabs-layout"] {
        assert!(!bar.contains(&line.to_string()), "{line} is no button now: {bar:?}");
    }
    assert!(!bar.contains(&"customize-button-bar-more".to_string()), "the one menu cannot be hidden, so it has no line: {bar:?}");
    // Mended to the new fact (design36, his A735, rule 8): `build149` gave the eye of the list a line here; the funnel of the filter is drawn whenever the list is, so no.
    assert!(!bar.contains(&"customize-button-side-eye".to_string()), "the funnel of the filter cannot be hidden, so it has no line: {bar:?}");
    click(cx, handle, "customize-", "customize-back");
    click(cx, handle, "customize-", "customize-pane-buttons");
    let pane = drawn(cx, handle, "customize-");
    for line in ["customize-button-chat-find-open", "customize-button-pane-zoom", "customize-button-pane-split-right", "customize-button-pane-split-down", "customize-button-pane-float", "customize-reset-pane"] {
        assert!(pane.contains(&line.to_string()), "{line}: {pane:?}");
    }
    for line in ["customize-button-pane-move", "customize-button-pane-close"] {
        assert!(!pane.contains(&line.to_string()), "the `...` and Close cannot be hidden, so they have no line: {pane:?}");
    }
}

/// A press on the line of a button writes the list WITH that one button hidden, a second press takes it out, Reset takes the key out of the
/// file; the bar changes behind the open menu and the menu stays.
#[gpui_kit::test]
fn a_press_on_a_line_hides_or_shows_that_one_button_and_reset_takes_the_key_out(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 900.0, &[1], Some(&[]), Some(&[]));
    let (heard, _listening) = listen(cx, &workspace);
    open_customize(cx, handle, &workspace);
    click(cx, handle, "customize-", "customize-tab-buttons");
    click(cx, handle, "customize-", "customize-button-bar-board");
    assert_eq!(*heard.borrow(), [Pick::BarButtons(Some(vec!["bar-board".to_string()]))], "one button hidden, the list is the file's own");
    assert!(drawn(cx, handle, "customize-").contains(&"customize-button-bar-board".to_string()), "the menu stays open");
    // The shell has not written it in a test, so the window is told what the file now says.
    workspace.update(cx, |ws, _| ws.config.bar_buttons_hidden = Some(vec!["bar-board".to_string()]));
    let names = drawn(cx, handle, "");
    assert!(!names.contains(&"bar-board".to_string()), "the board is gone from the bar: {names:?}");
    click(cx, handle, "customize-", "customize-button-bar-board");
    assert_eq!(heard.borrow().last(), Some(&Pick::BarButtons(Some(Vec::new()))), "a second press shows it again");
    click(cx, handle, "customize-", "customize-reset-bar");
    assert_eq!(heard.borrow().last(), Some(&Pick::BarButtons(None)), "Reset is no list at all: the file has no key, which is the calm set");
}

/// fix417 (his A852, item 5): a check in Tab buttons or in Pane buttons does not close Customize view, press after press, so a person ticks and unticks several in one go; the menu
/// leaves with a press beside it, not with a check. (`Do::Toggle` is `closes: false`; the real window's popover is the same layer, which this window test draws.)
#[gpui_kit::test]
fn a_check_in_tab_buttons_or_pane_buttons_keeps_customize_view_open_press_after_press(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 900.0, &[1], Some(&[]), Some(&[]));
    let (heard, _listening) = listen(cx, &workspace);
    open_customize(cx, handle, &workspace);
    click(cx, handle, "customize-", "customize-tab-buttons");
    // Mended to the new fact by build311_horizontal_project_chip (his A912a, rule 8): the clock had no line here, the plus stood in its place. MENDED again to the new fact
    // (`build_horizontal_sessions_door`, his A983c, rule 8): the clock has its line again, and it is one of the presses.
    for line in ["customize-button-bar-board", "customize-button-files", "customize-button-sessions", "customize-button-bar-board"] {
        click(cx, handle, "customize-", line);
        assert!(drawn(cx, handle, "customize-").contains(&"customize-reset-bar".to_string()), "the list of the bar is still open after {line}");
    }
    click(cx, handle, "customize-", "customize-back");
    click(cx, handle, "customize-", "customize-pane-buttons");
    for line in ["customize-button-pane-zoom", "customize-button-chat-find-open", "customize-button-pane-float"] {
        click(cx, handle, "customize-", line);
        assert!(drawn(cx, handle, "customize-").contains(&"customize-reset-pane".to_string()), "the list of the head is still open after {line}");
    }
    assert_eq!(heard.borrow().len(), 7, "and each press was heard: {:?}", heard.borrow());
}

/// The palette and the View menu reach the same menu, and so does the row of Settings, for each list.
#[gpui_kit::test]
fn the_palette_row_opens_customize_view(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 900.0, &[1], Some(&[]), Some(&[]));
    assert!(Command::ALL.contains(&Command::CustomizeView));
    assert_eq!(Command::CustomizeView.title(), "Customize view");
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.run_command(Command::CustomizeView, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(drawn(cx, handle, "customize-").contains(&"customize-tab-buttons".to_string()), "the palette's row opens the menu");
    handle.update(cx, |_, window, cx| workspace.update(cx, |ws, cx| ws.open_customize_buttons(Place::Pane, window, cx))).expect("the window is open");
    cx.run_until_parked();
    assert!(drawn(cx, handle, "customize-").contains(&"customize-button-pane-zoom".to_string()), "the row of Settings opens the list of the head's buttons");
}

// ---- Customize View from a tab -------------------------------------------------------------------------------------------------------------

/// build127 t5 gave the menu of a tab a foot, `Customize view...`; fix417 (his A852: Customize view "seems redundant, it is all in the settings") takes it out of the menu
/// of a tab (rule 8: the new fact): the menu ends with its closing lines, and the right press on the bar's free part, the View menu and the palette still open Customize View.
#[gpui_kit::test]
fn the_menu_of_a_tab_ends_with_its_closing_lines_and_has_no_customize_view_line(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = scene(cx, 900.0, &[1], Some(&[]), Some(&[]));
    handle
        .update(cx, |_, window, cx| {
            workspace.update(cx, |ws, cx| {
                let tab = ws.tabs[0].id;
                ws.open_tab_menu(tab, gpui_kit::point(gpui_kit::px(120.0), gpui_kit::px(50.0)), window, cx);
            })
        })
        .expect("the window is open");
    cx.run_until_parked();
    let lines = spots(cx, handle, "tab-menu-");
    let lowest = lines.iter().filter(|(name, _)| !name.starts_with("tab-menu-color")).max_by(|a, b| a.1[1].total_cmp(&b.1[1])).map(|(name, _)| name.clone());
    assert_eq!(lowest.as_deref(), Some("tab-menu-close-after"), "the closing lines are the foot of the menu; drawn: {:?}", lines.keys().collect::<Vec<_>>());
    assert!(!lines.contains_key("tab-menu-customize"), "no Customize view line: {:?}", lines.keys().collect::<Vec<_>>());
}
