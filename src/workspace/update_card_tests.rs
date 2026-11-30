//! What the person sees of a newer Cursio (`update_notice.rs`): the card that comes once, the mark that stays at the right end of the bar and
//! the list that the mark opens. The windows are GPUI's test platform; the notice is given the answer of a check by hand (`learn`) with a file
//! of the test's own, so nothing here starts a program, reads the environment or touches the data folder of the person who runs the tests.

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click, spots};
use super::update_notice::{self, Action, Newer, Notice};
use super::*;
use crate::config::Config;
use crate::design;
use crate::update_check::{self, Record};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;
use crate::testkit::small::asks;
use crate::testkit::steps::{settle_clock as settle};

const REPO: &str = "cursio-dev/cursio";
const INSTALLED: &str = "0.1.0-alpha.1";
const NEWEST: &str = "0.1.0-alpha.2";
const LATEST: &str = "https://github.com/cursio-dev/cursio/releases/latest";

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>, PathBuf);

/// A folder of this test's own, where `update.json` is: new and empty, and gone when the test ends, whether it passed or failed.
fn folder(name: &str) -> PathBuf {
    crate::testkit::scratch::fresh(&format!("update-card-{name}"))
}

/// A window `width` points wide that has been told that `NEWEST` is out (what a check that found it would have told it). The file is the
/// window's own, in `dir`. `quiet` leaves the card out of the picture: it was drawn before, and the file says so.
fn open(cx: &mut TestAppContext, width: f32, name: &str, quiet: bool) -> Scene {
    open_with(cx, width, name, quiet, false)
}

/// The same, and `asking` has the pane of the tab stopped at a question from its first frame.
fn open_with(cx: &mut TestAppContext, width: f32, name: &str, quiet: bool, asking: bool) -> Scene {
    open_full(cx, width, name, quiet, asking, false)
}

/// The same, and `covered` has a sheet of the shell over the window from its first frame.
fn open_full(cx: &mut TestAppContext, width: f32, name: &str, quiet: bool, asking: bool, covered: bool) -> Scene {
    let guard = crate::probe::lock_window();
    let dir = folder(name);
    let path = dir.join("update.json");
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)),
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
                if asking {
                    ws.panes[&1].terminal.update(cx, |term, _| term.status = Some(asks()));
                }
                ws.update.installed = INSTALLED.to_string();
                ws.update.repo = Some(REPO.to_string());
                ws.update.covered = covered;
                ws.update.path = at;
                let shown = if quiet { NEWEST.to_string() } else { String::new() };
                ws.update.learn(Record { answered: update_check::now(), newest: NEWEST.to_string(), shown, ..Record::default() });
                ws
            })
        })
        .expect("a window")
    });
    let scene = (guard, handle, view, path);
    settle(cx);
    scene
}

/// Every control that the last frame drew, by name: its left and top edge, its width and its height.
pub(super) fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    settle(cx);
    spots(cx, handle, "")
}

pub(super) fn drawn(all: &BTreeMap<String, [f32; 4]>, name: &str) -> bool {
    all.contains_key(name)
}

pub(super) fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

fn row() -> Newer {
    Newer { name: "Cursio".to_string(), installed: INSTALLED.to_string(), newest: NEWEST.to_string(), action: Action::OpenPage(LATEST.to_string()) }
}

#[test]
fn the_words_of_the_card_the_tooltip_and_the_list_are_one_fact_written_from_the_row() {
    let row = row();
    assert_eq!(row.headline(), "Cursio 0.1.0-alpha.2 is out");
    assert_eq!(row.detail(), "You have 0.1.0-alpha.1. Update opens the download page.");
    assert_eq!(row.action.label(), Some("Update"));
}

#[test]
fn the_mark_is_the_dot_alone_under_480_points_and_takes_its_room_from_the_bar() {
    assert!(update_notice::dot_alone(479.9) && !update_notice::dot_alone(480.0) && !update_notice::dot_alone(1440.0));
    assert!(update_notice::dot_alone(360.0) && update_notice::dot_alone(0.0));
    // Nothing drawn takes no room; the dot alone takes a button of the bar (28 points, `design::rhythm::CONTROL`: it was 24 until `build133` t3) and
    // its gap, however many things are newer; the word takes more, never less than the dot, and `2 updates` takes more than `Update`.
    assert_eq!(update_notice::mark_room(0, 360.0), 0.0);
    assert_eq!(update_notice::mark_room(0, 1440.0), 0.0);
    assert_eq!(update_notice::mark_room(1, 360.0), controls::CONTROL + controls::SM);
    assert_eq!(update_notice::mark_room(3, 360.0), controls::CONTROL + controls::SM);
    assert!(update_notice::mark_room(1, 1440.0) > update_notice::mark_room(1, 360.0));
    assert!(update_notice::mark_room(2, 1440.0) > update_notice::mark_room(1, 1440.0));
}

#[test]
fn a_card_comes_for_a_version_that_has_not_had_it_and_a_version_that_had_it_does_not_bring_it_again() {
    let mut notice = Notice { installed: INSTALLED.to_string(), repo: Some(REPO.to_string()), ..Notice::default() };
    let record = |shown: &str, newest: &str| Record { answered: 5, newest: newest.to_string(), shown: shown.to_string(), ..Record::default() };
    notice.learn(record("", NEWEST));
    assert_eq!(notice.card, vec![row()], "a version that has not had its card");
    // The card that is up stays up when the next answer is the same: nothing that was asked for takes it away.
    notice.learn(record("", NEWEST));
    assert_eq!(notice.card, vec![row()]);
    notice.learn(record(NEWEST, NEWEST));
    assert_eq!(notice.card, vec![row()], "drawn already, and not put away: it is still up");
    // Put away, it is not made again for the same version, a restart included (the file says it was shown).
    notice.card = Vec::new();
    notice.learn(record(NEWEST, NEWEST));
    assert_eq!(notice.card, Vec::new());
    let mut restarted = Notice { installed: INSTALLED.to_string(), repo: Some(REPO.to_string()), ..Notice::default() };
    restarted.learn(record(NEWEST, NEWEST));
    assert_eq!((restarted.card, restarted.rows.len()), (Vec::new(), 1), "the mark is there, the card is not");
    // A version after it has its own card.
    notice.learn(record(NEWEST, "0.1.0-alpha.3"));
    assert_eq!(notice.card.iter().map(|card| card.newest.as_str()).collect::<Vec<_>>(), ["0.1.0-alpha.3"]);
}

#[gpui_kit::test]
fn the_card_is_under_the_bar_at_the_right_and_is_kept_as_shown_the_first_time_it_is_drawn(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, path) = open(cx, 1440.0, "card", false);
    let all = boxes(cx, handle);
    let (card, later, update) = (all["update-card"], all["update-card-later"], all["update-card-update"]);
    // Under the bar, one step of room from it, and at the right, one margin from the window's edge, 320 wide. MENDED to the new fact (`pack_strip_rex_numbers_1121`, rule 8): the bar that holds
    // the strip is the strip's own row (`strip_row()`, 46 in the comfortable look), not the 44 of every place, so the card is two points lower.
    assert!(near(card[1], strip_row() + design::SM), "under the bar: {card:?}");
    assert!(near(card[0] + card[2], 1440.0 - INSET), "at the right: {card:?}");
    assert!(near(card[2], 320.0), "the width of the sheet: {card:?}");
    // Its two buttons stand in one row at its bottom right, the main one last, and inside it.
    assert!(near(later[1], update[1]) && later[0] + later[2] < update[0], "Later, then Update: {later:?} {update:?}");
    assert!(update[0] + update[2] <= card[0] + card[2] && update[1] + update[3] <= card[1] + card[3], "inside the card: {update:?} {card:?}");
    // The mark is in the bar, before its buttons, on the bar's line.
    let (mark, search, more) = (all["update-mark"], all["palette"], all["bar-more"]);
    assert!(mark[0] + mark[2] <= search[0], "the mark is before the buttons: {mark:?} {search:?}");
    assert!(mark[1] + mark[3] <= BAR_HEIGHT && near(mark[3], controls::CONTROL), "{mark:?}");
    assert!(mark[2] > controls::CONTROL, "a dot and a word in a window this wide: {mark:?}");
    assert!(more[0] + more[2] <= 1440.0, "{more:?}");
    // The first frame that drew it kept the version as shown, in memory and in the file.
    assert_eq!(cx.update(|cx| workspace.read(cx).update.record.shown.clone()), NEWEST);
    assert_eq!(Record::load(&path).shown, NEWEST, "a restart does not bring the card again");
    // A later frame is the same card: it is still up.
    assert!(drawn(&boxes(cx, handle), "update-card"));
}

#[gpui_kit::test]
fn later_puts_the_card_away_and_the_mark_stays(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, path) = open(cx, 1440.0, "later", false);
    assert!(drawn(&boxes(cx, handle), "update-card"));
    click(cx, handle, "", "update-card-later");
    let all = boxes(cx, handle);
    assert!(!drawn(&all, "update-card") && !drawn(&all, "update-card-later") && !drawn(&all, "update-card-update"), "the card is gone");
    assert!(drawn(&all, "update-mark"), "the mark stays");
    assert_eq!(cx.opened_url(), None, "Later opens nothing");
    assert_eq!(cx.update(|cx| workspace.read(cx).update.rows.len()), 1);
    assert_eq!(Record::load(&path).shown, NEWEST);
}

#[gpui_kit::test]
fn update_opens_the_download_page_and_puts_the_card_away_and_the_mark_stays(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace, _path) = open(cx, 1440.0, "update", false);
    assert!(drawn(&boxes(cx, handle), "update-card"));
    click(cx, handle, "", "update-card-update");
    assert_eq!(cx.opened_url().as_deref(), Some(LATEST), "the page of the latest release, and nothing else");
    let all = boxes(cx, handle);
    assert!(!drawn(&all, "update-card"), "the card is gone");
    assert!(drawn(&all, "update-mark"), "the mark stays until the version that runs is the newest");
}

#[gpui_kit::test]
fn a_restart_that_has_the_file_shows_the_mark_and_no_card(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace, _path) = open(cx, 1440.0, "again", true);
    let all = boxes(cx, handle);
    assert!(drawn(&all, "update-mark") && !drawn(&all, "update-card"), "{:?}", all.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_mark_opens_a_list_with_a_row_for_cursio_and_the_card_is_not_over_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _path) = open(cx, 1440.0, "list", false);
    assert!(drawn(&boxes(cx, handle), "update-card"));
    click(cx, handle, "", "update-mark");
    let all = boxes(cx, handle);
    assert!(!drawn(&all, "update-card"), "one card at a time: the list is the answer to the card");
    let (list, row_box, press) = (all["update-list"], all["update-list-row-app"], all["update-list-update-app"]);
    // MENDED to the new fact (`pack_strip_rex_numbers_1121`, rule 8): under the strip's row of the bar (46), as the card is.
    assert!(near(list[1], strip_row() + design::SM) && near(list[0] + list[2], 1440.0 - INSET), "under the bar at the right: {list:?}");
    assert!(near(list[2], 344.0), "{list:?}");
    assert!(row_box[1] >= list[1] && press[0] + press[2] <= list[0] + list[2], "the row and its button are in the list: {row_box:?} {press:?} {list:?}");
    assert!(press[0] > row_box[0] && near(press[1] + press[3] / 2.0, row_box[1] + row_box[3] / 2.0), "the button is at the right end of its row: {press:?} {row_box:?}");
    assert!(drawn(&all, "update-mark"), "the mark is under the list, and stays");
    // The card is over for this version: it does not come back when the list is shut.
    assert!(cx.update(|cx| workspace.read(cx).update.card.is_empty()));
    click(cx, handle, "", "update-mark");
    let all = boxes(cx, handle);
    assert!(!drawn(&all, "update-list") && !drawn(&all, "update-card") && drawn(&all, "update-mark"), "{:?}", all.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_button_of_the_row_opens_the_page_and_shuts_the_list(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace, _path) = open(cx, 1440.0, "row", true);
    click(cx, handle, "", "update-mark");
    assert!(drawn(&boxes(cx, handle), "update-list-update-app"));
    click(cx, handle, "", "update-list-update-app");
    assert_eq!(cx.opened_url().as_deref(), Some(LATEST));
    let all = boxes(cx, handle);
    assert!(!drawn(&all, "update-list") && drawn(&all, "update-mark"), "{:?}", all.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn a_click_elsewhere_and_escape_shut_the_list_and_give_the_keyboard_back(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _path) = open(cx, 1440.0, "away", true);
    click(cx, handle, "", "update-mark");
    assert!(drawn(&boxes(cx, handle), "update-list"));
    assert!(cx.update_window(handle, |_, window, cx| workspace.read(cx).update.focus.as_ref().is_some_and(|focus| focus.is_focused(window))).unwrap(), "the list has the keyboard");
    cx.simulate_keystrokes(handle, "escape");
    let all = boxes(cx, handle);
    assert!(!drawn(&all, "update-list") && drawn(&all, "update-mark"), "Escape shuts it: {:?}", all.keys().collect::<Vec<_>>());
    assert!(!cx.update_window(handle, |_, window, cx| workspace.read(cx).update.focus.as_ref().is_some_and(|focus| focus.is_focused(window))).unwrap(), "and the keyboard went back to the pane");
    // A click on the pane under it shuts it too.
    click(cx, handle, "", "update-mark");
    assert!(drawn(&boxes(cx, handle), "update-list"));
    click_beside(cx, handle, 300.0, 400.0);
    assert!(!drawn(&boxes(cx, handle), "update-list"));
}

/// A click on a point of the window that is not a control.
fn click_beside(cx: &mut TestAppContext, handle: AnyWindowHandle, x: f32, y: f32) {
    super::popover_kit::click_at(cx, handle, x, y);
}

/// The bar at one width of the sample: the width, the buttons it kept, and the state of the strip there (its plus, the chip of all its tabs and its tab drawn or not).
type BarAt = (f32, Vec<String>, (bool, bool, bool));

#[gpui_kit::test]
fn under_480_points_the_mark_is_the_dot_alone_and_the_bar_keeps_every_button_it_kept(cx: &mut TestAppContext) {
    // The first window has no mark (a version that has had its card and the switch of the settings is not what is tested here): the buttons
    // the bar keeps at each width are what the second one must keep too, with the mark in front of them.
    // MENDED to the new fact (`build_horizontal_sessions_door`, his A983c, rule 8): 330 is gone from the sample. The clock stands at the left of the strip again and takes 36 points of the row,
    // so the search and the one menu, which never give way, need a window of 360 with the dot in front of them (the app opens none under 560).
    let widths = [700.0_f32, 640.0, 600.0, 560.0, 520.0, 480.0, 479.0, 460.0, 444.0, 420.0, 360.0];
    let mut without = Vec::new();
    {
        let (_guard, handle, workspace, _path) = open(cx, 700.0, "bare", true);
        cx.update(|cx| {
            workspace.update(cx, |ws, cx| {
                ws.update.rows.clear();
                cx.notify();
            })
        });
        for &width in &widths {
            resize_to(cx, handle, width);
            let all = boxes(cx, handle);
            assert!(!drawn(&all, "update-mark"));
            without.push(all.keys().filter(|name| ["palette", "files", "bar-more", "bar-board"].contains(&name.as_str())).cloned().collect::<Vec<_>>());
        }
    }
    let (_guard, handle, _workspace, _path) = open(cx, 700.0, "marked", true);
    // What the dot costs the bar at each width of the sample, read after the loop (a window of 479 points tells nothing about one of 460, so the whole table is in the message).
    let mut costs: Vec<(f32, Vec<String>)> = Vec::new();
    // What the bar keeps at the width before (the sample is in falling order): a narrower window never keeps a button that the wider one took away, while the mark is the dot alone.
    let mut wider: Option<BarAt> = None;
    for (&width, kept) in widths.iter().zip(&without) {
        resize_to(cx, handle, width);
        let all = boxes(cx, handle);
        let mark = all["update-mark"];
        if width < 480.0 {
            assert!(near(mark[2], controls::CONTROL) && near(mark[3], controls::CONTROL), "{width}: the dot alone is a button of the bar: {mark:?}");
        } else {
            assert!(mark[2] > controls::CONTROL, "{width}: the dot and the word: {mark:?}");
        }
        // The two buttons that are never taken away are where a hand finds them, whole, and the mark is before them.
        let (search, more) = (all["palette"], all["bar-more"]);
        assert!(more[0] + more[2] <= width && search[0] + search[2] <= more[0], "{width}: {search:?} {more:?}");
        assert!(mark[0] + mark[2] <= search[0], "{width}: the mark is before the search: {mark:?} {search:?}");
        assert!(mark[0] >= 0.0, "{width}: {mark:?}");
        // What the bar kept without the mark it keeps with it. (The strip's chip is not one of these buttons: under 576 points it gives its words up, `strip_scope::COMPACT_UNDER`.)
        let now: Vec<String> = all.keys().filter(|name| ["palette", "files", "bar-more", "bar-board"].contains(&name.as_str())).cloned().collect();
        let before: Vec<String> = kept.clone();
        let lost: Vec<&String> = before.iter().filter(|name| !now.contains(name)).collect();
        // From 412 points to 479 the dot alone costs the bar none of its buttons: that is the range that is pinned, for it is what the word,
        // which is wider, would have cost (the files' button, which the bar takes away whole and never leaves one half out of the window).
        // Mended to the new fact by `build133` t3 (rule 8: it was 360 to 479): the buttons of the bar are 28 points and the new task and the
        // board need a window of 408, but the dot takes 36 of the room (a button and its gap), so from 408 to 443 the dot costs the bar the new
        // task and the board (the old range had 8 points of room to spare at its sample of 420, which 28-point buttons do not leave). Under
        // 408 the bar has no new task to lose, and the files' button of a bar of 330 points has no room to spare either.
        // Mended to the new fact by fix417 (his A852, rule 8): a new task is no button of the bar, the board needs a window of 376, and the dot takes 36 of the room, so
        // the range is from 412.
        // Mended to the new fact by `build311_horizontal_project_chip` (his A912a, rule 8): the strip's chip at the left (the folder and its dot under 480 points, 64 points with its gap)
        // takes more of the row than the clock did (36), so from 412 to 443 the dot costs the bar the board (seen at 420); the range that is pinned begins at 444, the lowest width of
        // the sample at which the bar keeps all of what it kept.
        // MENDED to the new fact (`build_horizontal_sessions_door`, his A983c, rule 8): the clock takes 36 of the points that the range of 444 to 479 was, so what the dot costs begins 36 points
        // higher: of the sample only 479 keeps all of what it kept, 460 and 444 lose the board (it was pinned after the loop, until the capsule-size pack deleted that pin), and the order in which the bar takes buttons away stands (pinned in it).
        costs.push((width, lost.iter().map(|name| name.to_string()).collect()));
        // The board goes before the files (`chrome_buttons::BAR_ORDER`): the bar never keeps the board's button where it took the files' away.
        assert!(!now.iter().any(|name| name == "bar-board") || now.iter().any(|name| name == "files"), "{width}: the board is kept and the files are not: {now:?}, the costs so far {costs:?}");
        // Mended to the new fact (the capsule-size pack, rule 8): where the strip is folded to the chip of its tabs the right side is charged what that chip needs and no more, and where the tab has the
        // room of its name the right side is charged that room (b4345), and the strip hands the plus to the one menu while the right side is short (b4346): across either change of the strip's state a
        // narrower window keeps a button that a wider one does not. With the buttons of the bar narrower the sample's 460 and 444 stand on its two sides. The window that keeps no more than a wider
        // one is judged between widths in which the strip is in the same state: the plus drawn or not, the chip of all its tabs drawn or not, and its tab drawn or not.
        let plus = (all.contains_key("new-tab"), all.contains_key("tabs-all"), all.contains_key("tab-0"));
        if let Some((wider_width, wider_kept, _)) = wider.as_ref().filter(|(wider_width, _, wider_plus)| width < 480.0 && *wider_width < 480.0 && *wider_plus == plus) {
            assert!(now.iter().all(|name| wider_kept.contains(name)), "{width} keeps {now:?}, which {wider_width}, a wider window, does not: {wider_kept:?}");
        }
        wider = Some((width, now.clone(), plus));
        // A tab strip is drawn from the narrowest window to the widest: the mark never lies over what stands before it.
        if let Some(tabs_end) = all.get("tab-strip").map(|strip| strip[0] + strip[2]) {
            assert!(tabs_end <= mark[0] + 0.5, "{width}: the tabs end at {tabs_end}, the mark begins at {}", mark[0]);
        }
    }
    // Deleted by the capsule-size pack (rule 8, a pin of LOOK): what the dot costs the bar at 479, 460 and 444 points (nothing at 479, the board at the other two) said at which widths the room of
    // the bar's buttons runs out, which is a sum of their sizes; the buttons are discs of 24 in a plate now and the widths of the sample fall elsewhere. What stays is above: the order in which
    // the bar takes buttons away, and that a window never keeps a button that a wider one with its strip in the same state took away.
}

/// The window made `width` points wide, and drawn again.
fn resize_to(cx: &mut TestAppContext, handle: AnyWindowHandle, width: f32) {
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx);
}

#[gpui_kit::test]
fn with_the_switch_off_the_card_the_mark_and_the_list_are_gone_at_once(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, path) = open(cx, 1440.0, "off", false);
    assert!(drawn(&boxes(cx, handle), "update-card"));
    let turn_off = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            workspace.update(cx, |ws, cx| {
                let config = Config { check_updates: Some(false), ..ws.config.clone() };
                ws.apply_config(&config, cx);
            })
        });
    };
    // The card is up: off takes it, and the mark.
    turn_off(cx);
    let all = boxes(cx, handle);
    assert!(!drawn(&all, "update-card") && !drawn(&all, "update-mark"), "{:?}", all.keys().collect::<Vec<_>>());
    assert!(!path.exists() || Record::load(&path) == Record::default(), "and what was found is let go of in the file");
    // On again: nothing comes back before the next start asks.
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let config = Config { check_updates: Some(true), ..ws.config.clone() };
            ws.apply_config(&config, cx);
        })
    });
    let all = boxes(cx, handle);
    assert!(!drawn(&all, "update-card") && !drawn(&all, "update-mark"), "{:?}", all.keys().collect::<Vec<_>>());
}

#[gpui_kit::test]
fn the_list_that_is_open_when_the_switch_goes_off_goes_with_it(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _path) = open(cx, 1440.0, "off-list", true);
    click(cx, handle, "", "update-mark");
    assert!(drawn(&boxes(cx, handle), "update-list"));
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            let config = Config { check_updates: Some(false), ..ws.config.clone() };
            ws.apply_config(&config, cx);
        })
    });
    let all = boxes(cx, handle);
    assert!(!drawn(&all, "update-list") && !drawn(&all, "update-mark"), "{:?}", all.keys().collect::<Vec<_>>());
    assert!(!cx.update_window(handle, |_, window, cx| workspace.read(cx).update.focus.as_ref().is_some_and(|focus| focus.is_focused(window))).unwrap(), "the keyboard is not held by what is gone");
}

#[gpui_kit::test]
fn a_pane_that_asks_keeps_the_card_back_until_it_is_answered_and_the_mark_stays(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _path) = open_with(cx, 1440.0, "asks", false, true);
    let all = boxes(cx, handle);
    assert!(!drawn(&all, "update-card"), "a question is not covered by a card: {:?}", all.keys().collect::<Vec<_>>());
    assert!(drawn(&all, "update-mark"), "the mark is not a card");
    assert_eq!(cx.update(|cx| workspace.read(cx).update.record.shown.clone()), "", "a card that was not drawn is not kept as shown");
    // Answered: the card comes, once.
    cx.update(|cx| {
        let terminal = workspace.read(cx).panes[&1].terminal.clone();
        terminal.update(cx, |term, _| term.status = None);
        workspace.update(cx, |_, cx| cx.notify());
    });
    assert!(drawn(&boxes(cx, handle), "update-card"));
    assert_eq!(cx.update(|cx| workspace.read(cx).update.record.shown.clone()), NEWEST);
}

#[gpui_kit::test]
fn a_window_of_another_computer_has_no_mark_and_no_card(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _path) = open(cx, 1440.0, "remote", false);
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.machine = Some("far".to_string());
            cx.notify();
        })
    });
    let all = boxes(cx, handle);
    assert!(!drawn(&all, "update-card") && !drawn(&all, "update-mark"), "{:?}", all.keys().collect::<Vec<_>>());
}

/// The shell says that a sheet came (`true`) or went.
fn cover(cx: &mut TestAppContext, workspace: &Entity<Workspace>, covered: bool) {
    cx.update(|cx| workspace.update(cx, |ws, cx| ws.set_update_covered(covered, cx)));
}

#[gpui_kit::test]
fn a_sheet_over_the_window_keeps_the_card_back_until_it_is_gone_and_the_mark_stays(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, path) = open_full(cx, 1440.0, "covered", false, false, true);
    let all = boxes(cx, handle);
    assert!(!drawn(&all, "update-card"), "the card is not drawn beside a sheet: {:?}", all.keys().collect::<Vec<_>>());
    assert!(drawn(&all, "update-mark"), "the mark is the bar's, under the sheet's veil, as the rest of the bar");
    assert_eq!(cx.update(|cx| workspace.read(cx).update.record.shown.clone()), "", "a card that was not drawn is not kept as shown");
    assert!(!path.exists() || Record::load(&path).shown.is_empty(), "nor in the file");
    // The sheet is gone: the card comes, once.
    cover(cx, &workspace, false);
    assert!(drawn(&boxes(cx, handle), "update-card"));
    assert_eq!(cx.update(|cx| workspace.read(cx).update.record.shown.clone()), NEWEST);
    // A sheet that comes while the card is up takes it away for the time it is there, and it is the same card after: not put away, not new.
    cover(cx, &workspace, true);
    assert!(!drawn(&boxes(cx, handle), "update-card"));
    cover(cx, &workspace, false);
    assert!(drawn(&boxes(cx, handle), "update-card"));
}

#[gpui_kit::test]
fn a_sheet_that_comes_while_the_list_is_open_puts_the_list_away_and_the_mark_opens_it_again(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _path) = open(cx, 1440.0, "covered-list", true);
    click(cx, handle, "", "update-mark");
    assert!(drawn(&boxes(cx, handle), "update-list"));
    cover(cx, &workspace, true);
    let all = boxes(cx, handle);
    assert!(!drawn(&all, "update-list") && drawn(&all, "update-mark"), "{:?}", all.keys().collect::<Vec<_>>());
    // It does not come back by itself when the sheet goes (the keyboard it held went to the sheet): the mark opens it. The version had
    // its card, so none comes either.
    cover(cx, &workspace, false);
    let all = boxes(cx, handle);
    assert!(!drawn(&all, "update-list") && !drawn(&all, "update-card"), "{:?}", all.keys().collect::<Vec<_>>());
    click(cx, handle, "", "update-mark");
    assert!(drawn(&boxes(cx, handle), "update-list"));
}
#[gpui_kit::test]
fn the_description_says_what_the_notice_draws_so_that_a_script_waits_for_the_line(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _path) = open(cx, 1440.0, "describe", false);
    let said = |cx: &mut TestAppContext| cx.update(|cx| workspace.read(cx).describe(cx));
    let line = |what: &str| format!("update: Cursio 0.1.0-alpha.1 -> 0.1.0-alpha.2 ({what})\n");
    assert!(said(cx).contains(&line("card up")), "{}", said(cx));
    click(cx, handle, "", "update-card-later");
    boxes(cx, handle);
    assert!(said(cx).contains(&line("mark only")), "{}", said(cx));
    click(cx, handle, "", "update-mark");
    boxes(cx, handle);
    assert!(said(cx).contains(&line("list open")), "{}", said(cx));
    // One line, and none when nothing is newer: the descriptions that every other window of a test and of a picture gives are as they were.
    assert_eq!(said(cx).matches("update: ").count(), 1);
    cx.update(|cx| {
        workspace.update(cx, |ws, cx| {
            ws.update.rows.clear();
            cx.notify();
        })
    });
    assert!(!said(cx).contains("update: "), "{}", said(cx));
}

#[gpui_kit::test]
fn the_description_says_that_a_card_waits_under_a_sheet(cx: &mut TestAppContext) {
    let (_guard, handle, workspace, _path) = open_full(cx, 1440.0, "describe-covered", false, false, true);
    boxes(cx, handle);
    let said = cx.update(|cx| workspace.read(cx).describe(cx));
    assert!(said.contains("(card waits)\n"), "{said}");
    cover(cx, &workspace, false);
    boxes(cx, handle);
    assert!(cx.update(|cx| workspace.read(cx).describe(cx)).contains("(card up)\n"));
}
