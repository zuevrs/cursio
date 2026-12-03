//! The card of the eye of the tabs along the top (b3344; the code is `sidebar_activity.rs`, the eye is the door `bar-activity` of `chrome_buttons.rs`). Rex Beta's strip has an eye
//! that opens a panel with the list of what the agents do, which can be pulled off and left where it is let go; ours had no list of the activity while the tabs run along the top.
//! The numbers of where it opens, how far a hand must pull and where a pulled card may stand are logic and are checked as such; the windows are GPUI's test platform with stand-in
//! panes, and ask what was drawn by the names that a script knows (`bar-activity`, `activity-card`, `activity-card-head`, `activity-card-close`, `side-tab-N`).

use super::activity_card::{Held, KEPT_IN, PULL, WIDTH, carried, left_in, opens_at, pulled, wide_in};
use super::sidebar_hide_tests::point_at;
use super::strip_bottom_tests::{frames, set_place, strip_scene};
use super::*;
use crate::config::{StripAt, TabsHide, TabsLayout};
use crate::wire::AgentState;
use crate::workspace::bar_menu::MoreDo;
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::float_window_tests::run;
use crate::workspace::popover_kit::{arrived, click, click_at, spots};
use crate::workspace::tab_list_rows_tests::{agent, set};
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, InputEvent as _, TestAppContext};
use std::collections::BTreeMap;
use crate::testkit::steps::{settle_clock as settle};

// Numbers that no other test gives a pane.
const SHELL: PaneId = 9971;
const WORKS: PaneId = 9972;
const DONE: PaneId = 9973;

type Scene = (crate::probe::WindowGuard, AnyWindowHandle, Entity<Workspace>);

/// A window `width` points wide with three tabs laid out as `layout` says: a plain Terminal, an agent at work and an agent that is done (`agents` false leaves the two without a
/// state: nothing runs). `tweak` says whatever else a test wants before the first frame.
fn open(cx: &mut TestAppContext, width: f32, layout: TabsLayout, agents: bool, tweak: impl FnOnce(&mut Workspace) + 'static) -> Scene {
    let guard = crate::probe::lock_window();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(
            gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)),
            gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)),
        ))),
        ..Default::default()
    };
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        gpui_kit::open_window(options, cx, |window, cx| {
            cx.new(|cx| {
                crate::app::bind_keys(cx);
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = layout;
                for (id, name) in [(SHELL, "a shell"), (WORKS, "works"), (DONE, "done")] {
                    tab_of(&mut ws, &[id], name, window, cx);
                }
                ws.active = 0;
                tweak(&mut ws);
                ws
            })
        })
        .expect("a window")
    });
    if agents {
        set(cx, &view, WORKS, agent(AgentState::Working, Some("Reading src/lib.rs")));
        set(cx, &view, DONE, agent(AgentState::Done, None));
    }
    settle(cx);
    (guard, handle, view)
}

/// Every control that the last frame drew, by name: its left and top edge, its width and its height.
fn boxes(cx: &mut TestAppContext, handle: AnyWindowHandle) -> BTreeMap<String, [f32; 4]> {
    settle(cx);
    spots(cx, handle, "")
}

fn names(seen: &BTreeMap<String, [f32; 4]>) -> Vec<&str> {
    seen.keys().map(String::as_str).collect()
}

fn near(a: f32, b: f32, within: f32) -> bool {
    (a - b).abs() <= within
}

/// The rows that the card draws, as the names the vertical list gives its rows (the tabs along the top draw none of their own by these names).
fn rows(seen: &BTreeMap<String, [f32; 4]>) -> Vec<&str> {
    seen.keys().map(String::as_str).filter(|name| name.strip_prefix("side-tab-").is_some_and(|rest| rest.chars().all(|letter| letter.is_ascii_digit()))).collect()
}

fn card_up(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).activity_card_open())
}

fn kept(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> bool {
    cx.update(|cx| workspace.read(cx).sidebar.popup.card.is_some_and(|card| card.kept))
}

fn front(cx: &mut TestAppContext, workspace: &Entity<Workspace>) -> usize {
    cx.update(|cx| workspace.read(cx).active)
}

/// Whether the card holds the keyboard.
fn has_the_keyboard(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) -> bool {
    cx.update_window(handle, |_, window, cx| workspace.read(cx).sidebar.popup.focus.as_ref().is_some_and(|focus| focus.is_focused(window))).expect("the window is open")
}

fn at(x: f32, y: f32) -> gpui_kit::Point<gpui_kit::Pixels> {
    gpui_kit::point(gpui_kit::px(x), gpui_kit::px(y))
}

/// The button goes down on this point, as the mouse puts it.
fn down(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position: at(x, y), modifiers: Default::default(), click_count: 1, first_mouse: false };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

/// The pointer goes to this point with the button down, and a frame is drawn there.
fn glide(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::MouseMoveEvent { position: at(x, y), pressed_button: Some(gpui_kit::MouseButton::Left), modifiers: Default::default() };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
}

fn up(cx: &mut TestAppContext, handle: AnyWindowHandle, (x, y): (f32, f32)) {
    cx.update_window(handle, |_, window, cx| {
        let event = gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position: at(x, y), modifiers: Default::default(), click_count: 1 };
        window.dispatch_event(event.to_platform_input(), cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    settle(cx);
}

/// The card is opened with a press on the eye, and has arrived.
fn open_the_card(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>) {
    click(cx, handle, "bar-activity", "bar-activity");
    assert!(card_up(cx, workspace), "a press on the eye opens the card");
    arrived(cx, handle, "activity-card");
}

#[test]
fn the_card_hangs_from_the_eye_between_the_margins_of_the_window_and_from_a_menu_line_at_the_right_end() {
    let (window, top) = (1000.0, 48.0);
    assert_eq!(opens_at(Some(500.0), window, top), (500.0 - WIDTH / 2.0, top), "an eye in the middle: the card is centred under it");
    assert_eq!(opens_at(Some(2.0), window, top).0, INSET, "an eye at the left edge: the card keeps its margin");
    assert_eq!(opens_at(Some(998.0), window, top).0, window - INSET - WIDTH, "an eye at the right edge: the card ends at the margin");
    assert_eq!(opens_at(None, window, top).0, window - INSET - WIDTH, "a line of the menu has no button to hang from: the right end");
    // A window that is narrower than the card: the card is the window less its margins, and stands at the left margin.
    let narrow = 300.0;
    assert_eq!(wide_in(narrow), narrow - 2.0 * INSET);
    assert_eq!(opens_at(Some(150.0), narrow, top).0, INSET);
    assert_eq!(wide_in(10_000.0), WIDTH, "never wider than the card is");
}

#[test]
fn a_card_of_the_eye_that_was_opened_in_a_wide_window_stays_in_a_window_made_narrower() {
    let (left, _) = opens_at(Some(900.0), 1100.0, 40.0);
    // In the window it opened in it is where it opened; in a narrow one it is between the margins, whole (his A1146e/f: the card stayed at its old place, off the window).
    assert_eq!(left_in(left, false, 1100.0), left);
    let narrow = 640.0;
    let drawn = left_in(left, false, narrow);
    assert!(drawn + wide_in(narrow) <= narrow, "the card ends inside the window: {drawn}");
    assert!(drawn >= 0.0, "and begins inside it: {drawn}");
    // One that a hand carried is left where the hand put it, as far as the window still keeps part of it.
    assert_eq!(left_in(500.0, true, 1100.0), 500.0);
    assert!(left_in(5000.0, true, narrow) < narrow, "a carried card does not leave the window altogether when it gets narrower");
}

#[test]
fn a_press_that_wavers_is_no_pull_and_a_pulled_card_follows_the_pointer_and_never_leaves_the_window() {
    let held = Held { press: (400.0, 60.0), at: (300.0, 48.0) };
    assert!(!pulled(held, (400.0 + PULL / 2.0, 60.0)), "less than the pull is only a press");
    assert!(pulled(held, (400.0 + PULL, 60.0)), "the pull is reached");
    let window = (1000.0, 700.0);
    assert_eq!(carried(held, (350.0, 160.0), window), (250.0, 148.0), "the card goes as far as the pointer went from the press");
    // Far out to the right and down: a part of the card stays in the window, so that its head can be taken again.
    let (left, top) = carried(held, (5000.0, 5000.0), window);
    assert_eq!((left, top), (window.0 - KEPT_IN, window.1 - KEPT_IN));
    let (left, top) = carried(held, (-5000.0, -5000.0), window);
    assert_eq!((left, top), (KEPT_IN - WIDTH, 0.0));
}

#[gpui_kit::test]
fn the_tabs_along_the_top_have_an_eye_and_a_press_on_it_opens_the_card_with_the_rows_of_the_agents_that_work(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, true, |_| {});
    let seen = boxes(cx, handle);
    assert!(seen.contains_key("bar-activity"), "the strip has the eye: {:?}", names(&seen));
    assert!(!seen.contains_key("activity-card") && rows(&seen).is_empty(), "and no card until it is pressed: {:?}", names(&seen));
    open_the_card(cx, handle, &workspace);
    let seen = boxes(cx, handle);
    assert!(seen.contains_key("activity-card") && seen.contains_key("activity-card-head"), "the card is drawn with its head: {:?}", names(&seen));
    let (eye, card) = (seen["bar-activity"], seen["activity-card"]);
    assert!(card[0] <= eye[0] + eye[2] / 2.0 && eye[0] + eye[2] / 2.0 <= card[0] + card[2], "it hangs from the eye: {eye:?} {card:?}");
    assert!(card[1] >= eye[1] + eye[3], "under the bar and not over the eye: {eye:?} {card:?}");
    assert_eq!(rows(&seen), ["side-tab-1", "side-tab-2"], "the rows are what the agents do: the Terminal with no agent has none");
    assert!(!seen.contains_key("activity-card-close"), "a card that stands on the bar has no close of its own: the eye, Escape and a press beside put it away");
}

#[gpui_kit::test]
fn a_window_where_nothing_runs_says_so_in_the_card(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, false, |_| {});
    open_the_card(cx, handle, &workspace);
    let seen = boxes(cx, handle);
    assert!(rows(&seen).is_empty(), "no agent, no row: {:?}", names(&seen));
    assert!(seen.contains_key("activity-card-empty"), "the card says that nothing runs: {:?}", names(&seen));
}

#[gpui_kit::test]
fn a_press_on_a_row_brings_its_tab_to_the_front_and_the_card_has_done_what_it_was_opened_for(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, true, |_| {});
    open_the_card(cx, handle, &workspace);
    assert_eq!(front(cx, &workspace), 0);
    click(cx, handle, "side-tab-", "side-tab-2");
    assert_eq!(front(cx, &workspace), 2, "the tab of the row is in front");
    assert!(!card_up(cx, &workspace) && !boxes(cx, handle).contains_key("activity-card"), "and the card is gone");
}

#[gpui_kit::test]
fn escape_a_press_beside_and_the_eye_again_each_put_the_card_away_and_the_keyboard_goes_back_to_the_pane(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, true, |_| {});
    open_the_card(cx, handle, &workspace);
    assert!(has_the_keyboard(cx, handle, &workspace), "the card has the keyboard while it stands on the bar");
    cx.simulate_keystrokes(handle, "escape");
    assert!(!card_up(cx, &workspace), "Escape puts it away");
    assert!(!has_the_keyboard(cx, handle, &workspace), "and the keyboard is the pane's again");
    open_the_card(cx, handle, &workspace);
    click_at(cx, handle, 40.0, 600.0);
    assert!(!card_up(cx, &workspace), "a press on the window beside the card puts it away");
    open_the_card(cx, handle, &workspace);
    click(cx, handle, "bar-activity", "bar-activity");
    assert!(!card_up(cx, &workspace), "the eye again puts it away and does not open it again");
    assert_eq!(front(cx, &workspace), 0, "none of this moved the tab in front");
}

#[gpui_kit::test]
fn a_pull_on_the_head_takes_the_card_off_the_bar_and_it_stays_where_the_hand_lets_go_while_the_panes_are_the_windows_again(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, true, |_| {});
    open_the_card(cx, handle, &workspace);
    let seen = boxes(cx, handle);
    let (before, head) = (seen["activity-card"], seen["activity-card-head"]);
    let from = (head[0] + 30.0, head[1] + head[3] / 2.0);
    let to = (from.0 - 140.0, from.1 + 160.0);
    down(cx, handle, from);
    assert!(!kept(cx, &workspace), "a press is not yet a pull");
    glide(cx, handle, (from.0 - 20.0, from.1 + 20.0));
    glide(cx, handle, to);
    glide(cx, handle, to);
    up(cx, handle, to);
    assert!(kept(cx, &workspace), "the card is kept where the hand let it go");
    assert!(!has_the_keyboard(cx, handle, &workspace), "and it takes no keyboard: the keys are the pane's");
    let seen = boxes(cx, handle);
    let after = seen["activity-card"];
    assert!(near(after[0], before[0] - 140.0, 3.0) && near(after[1], before[1] + 160.0, 3.0), "it went as far as the hand went: {before:?} then {after:?}");
    assert!(seen.contains_key("activity-card-close"), "a kept card has its own close: {:?}", names(&seen));
    // The panes are the window's again: a press on one does not take the card away, and a tab that comes to the front leaves it where it is.
    click_at(cx, handle, 20.0, 650.0);
    assert!(card_up(cx, &workspace), "a press beside does not put a kept card away");
    run(cx, handle, &workspace, |ws, window, cx| ws.select_tab_at(1, window, cx));
    assert!(card_up(cx, &workspace) && boxes(cx, handle).contains_key("activity-card"), "another tab in front does not either");
    click(cx, handle, "activity-card-", "activity-card-close");
    assert!(!card_up(cx, &workspace) && !boxes(cx, handle).contains_key("activity-card"), "its own close does");
}

#[gpui_kit::test]
fn a_card_that_was_not_kept_goes_when_another_tab_comes_to_the_front_and_every_card_goes_when_the_list_comes_into_the_layout(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, true, |_| {});
    open_the_card(cx, handle, &workspace);
    run(cx, handle, &workspace, |ws, window, cx| ws.select_tab_at(1, window, cx));
    assert!(!card_up(cx, &workspace) && !boxes(cx, handle).contains_key("activity-card"), "the card was the choice of the moment that it was opened in");
    // A card that is kept goes when the list takes the activity into itself: the vertical list has the eye as its filter.
    open_the_card(cx, handle, &workspace);
    run(cx, handle, &workspace, |ws, _, cx| {
        let mut card = ws.sidebar.popup.card.expect("the card is up");
        card.kept = true;
        ws.sidebar.popup.card = Some(card);
        ws.config.tabs = TabsLayout::Vertical;
        cx.notify();
    });
    let seen = boxes(cx, handle);
    assert!(!card_up(cx, &workspace) && !seen.contains_key("activity-card"), "the layout with the list has no card: {:?}", names(&seen));
    assert!(!seen.contains_key("bar-activity"), "and no eye of the strip: {:?}", names(&seen));
}

#[gpui_kit::test]
fn an_eye_that_a_person_put_away_is_a_line_of_the_one_menu_and_the_line_opens_the_card_at_the_right_end(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, true, |ws| ws.config.bar_buttons_hidden = Some(vec!["bar-activity".to_string()]));
    let seen = boxes(cx, handle);
    assert!(!seen.contains_key("bar-activity"), "the eye that was put away is not drawn: {:?}", names(&seen));
    assert!(cx.update(|cx| workspace.read(cx).bar_away.borrow().contains(&"bar-activity")), "it is a line of the one menu");
    run(cx, handle, &workspace, |ws, window, cx| ws.more_do(MoreDo::Button("bar-activity"), at(0.0, 0.0), window, cx));
    let seen = boxes(cx, handle);
    assert!(card_up(cx, &workspace) && seen.contains_key("activity-card"), "the line does what the eye did: {:?}", names(&seen));
    let card = seen["activity-card"];
    assert!(near(card[0] + card[2], 1000.0 - INSET, 3.0), "and the card hangs at the right end, as a line has no button to hang from: {card:?}");
}

#[gpui_kit::test]
fn the_eye_stands_beside_the_search_and_over_no_other_button_of_the_bar(cx: &mut TestAppContext) {
    let (_guard, handle, _workspace) = open(cx, 1000.0, TabsLayout::Horizontal, true, |_| {});
    let seen = boxes(cx, handle);
    let eye = seen["bar-activity"];
    for (name, other) in &seen {
        // Mended to the new fact (b3302): a capsule of the bar's right end is the plate BEHIND the buttons of its group, and the eye is one of them, so it lies over the plate by design.
        if (!name.starts_with("bar-") && name != "palette") || name == "bar-activity" || name.starts_with("bar-capsule-") {
            continue;
        }
        let apart = eye[0] + eye[2] <= other[0] + 0.5 || other[0] + other[2] <= eye[0] + 0.5 || eye[1] + eye[3] <= other[1] + 0.5 || other[1] + other[3] <= eye[1] + 0.5;
        assert!(apart, "the eye {eye:?} is over {name} {other:?}");
    }
    assert!(seen.contains_key("palette"), "the search is still drawn: {:?}", names(&seen));
}

/// The corner and the shorter side, in points, of the fill that the window laid over the button `name` while the pointer was on its middle. A button has no fill of its own at rest and the
/// capsule's quad is far bigger than the button, so the quad over the very box that the probe gave the button is the one that lights it.
fn lit(cx: &mut TestAppContext, handle: AnyWindowHandle, name: &str) -> (f32, f32) {
    let [x, y, w, h] = *boxes(cx, handle).get(name).unwrap_or_else(|| panic!("{name} is not drawn"));
    point_at(cx, handle, x + w / 2.0, y + h / 2.0);
    // The fill comes up over a fade of the motion clock: the clock goes past its end, and the frames after it draw the whole fill.
    settle(cx);
    frames(cx, handle);
    let (scale, quads) = cx.update_window(handle, |_, window, _| (window.scale_factor(), window.painted_quads())).expect("the window is open");
    let points = |pixels: f64| pixels as f32 / scale;
    let over: Vec<(f32, f32)> = quads
        .iter()
        .filter(|quad| {
            let at = [quad.bounds.origin.x, quad.bounds.origin.y, quad.bounds.size.width, quad.bounds.size.height].map(|side| points(f64::from(side)));
            at.iter().zip([x, y, w, h]).all(|(seen, wanted)| (seen - wanted).abs() <= 1.0) && quad.background.as_solid().is_some_and(|colour| colour.a > 0.0)
        })
        .map(|quad| (points(f64::from(quad.corner_radii.top_left)), points(f64::from(quad.bounds.size.width).min(f64::from(quad.bounds.size.height)))))
        .collect();
    over.last().copied().unwrap_or_else(|| panic!("no fill is laid over {name} {:?} while the pointer is on it", [x, y, w, h]))
}

/// His A1151b: the pointer on the eye lit a rounded square where the search beside it lit a disc, and in the capsule that Rex draws the same eye is lit as a disc. Inside a capsule every button
/// of the bar's right end is lit as one disc (a corner that is half its side), whether each group has a capsule of its own (the strip stays) or the strip's one capsule holds them all (the
/// strip hides and comes with the pointer at the top). What is read is the shape of the fill that the window laid, never its size or its colour.
#[gpui_kit::test]
fn the_eye_is_lit_as_the_same_disc_as_the_search_beside_it_in_either_capsule_of_the_bar(cx: &mut TestAppContext) {
    let (_held, handle, workspace) = strip_scene(cx, 1000.0, 3, TabsLayout::Horizontal, StripAt::Top, TabsHide::Never);
    for (hide, capsule) in [(TabsHide::Never, "bar-capsule-actions"), (TabsHide::Auto, "strip-capsule-buttons")] {
        set_place(cx, &workspace, handle, StripAt::Top, hide);
        point_at(cx, handle, 500.0, 2.0);
        frames(cx, handle);
        let seen = boxes(cx, handle);
        assert!(seen.contains_key(capsule), "the premise: the buttons stand in {capsule}: {:?}", names(&seen));
        for button in ["palette", "bar-activity"] {
            let (corner, side) = lit(cx, handle, button);
            assert!(near(corner * 2.0, side, 0.6), "{capsule}: {button} is lit as a disc, its corner (half) {corner} against its side {side}");
        }
        assert_eq!(lit(cx, handle, "bar-activity"), lit(cx, handle, "palette"), "{capsule}: the eye is lit as the search beside it is");
    }
}

/// The card of the eye opens at the size it keeps: every frame that draws it, for three seconds, has the size of the first (the rule of the head's cards, `card_first_frame_tests`).
#[gpui_kit::test]
fn the_card_of_the_eye_opens_at_the_size_it_keeps(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open(cx, 1000.0, TabsLayout::Horizontal, true, |_| {});
    crate::probe::forget_exact("activity-card");
    click(cx, handle, "bar-activity", "bar-activity");
    assert!(card_up(cx, &workspace), "a press on the eye opens the card");
    let mut drawn_in = 0;
    for _ in 0..30 {
        cx.update_window(handle, |_, window, cx| window.render_frame(cx)).expect("the window is open");
        if let Some((_, _, w, h, ..)) = crate::probe::drawn_of("activity-card") {
            let first = crate::probe::first_size("activity-card").expect("a card that is drawn has a first frame");
            assert!(near(first.0, w, 0.5) && near(first.1, h, 0.5), "the card opened at {first:?} and is {:?} now", (w, h));
            drawn_in += 1;
        }
        cx.executor().advance_clock(std::time::Duration::from_millis(100));
        crate::widgets::advance_clock(std::time::Duration::from_millis(100));
        cx.run_until_parked();
    }
    assert!(drawn_in >= 3, "the card was drawn in {drawn_in} frames: too few to say that it keeps its size");
}
