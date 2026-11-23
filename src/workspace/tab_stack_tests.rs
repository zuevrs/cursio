//! The stack of cards in the strip (`build147`, t2; the owner's ask A565 of 2026-11-05 after a picture of Rex Beta): a tab of several panes draws a card for each
//! pane up to three, the pane that has the keyboard in front and the others behind it, each peeking out to the right; more than three say `+N` for the rest.
//! The stack lies inside the tab's chip at 410, 700 and 1100 points and for 1, 2, 3 and 6 panes, the title moves by the stack's width once, the compact chip of a
//! pinned tab grows to hold the whole stack and never cuts a card, and a press on a card behind brings its pane in front. Every look draws the stack (m2 of A681).
//! A window of GPUI's test platform with stand-in panes, in the plain look unless a test says another (`widgets::set_agent_icons`: a test starts with it, and each test is a
//! thread of its own).

use super::door_tests::{quiet_workspace, tab_of};
use super::popover_kit::{click_at, spots, window};
use super::*;
use crate::config::AgentIcons;
use crate::mark::stack;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, TestAppContext};
use std::collections::BTreeMap;

// Numbers that no other test gives a pane.
const FIRST: PaneId = 9960;
const WIDTHS: [f32; 3] = [410.0, 700.0, 1100.0];
const PANES: [usize; 4] = [1, 2, 3, 6];

struct Scene {
    _guard: crate::probe::WindowGuard,
    handle: AnyWindowHandle,
    view: gpui_kit::Entity<Workspace>,
}

/// A window `width` points wide in the look `look` with two tabs: the first holds `panes` panes, the second one pane. With `pinned` the first is pinned.
fn open_in(cx: &mut TestAppContext, look: AgentIcons, width: f32, panes: usize, pinned: bool) -> Scene {
    widgets::set_agent_icons(look);
    let (guard, handle, view) = window(cx, move |window, cx| {
        crate::app::bind_keys(cx);
        let mut ws = quiet_workspace(window, cx);
        let ids: Vec<PaneId> = (0..panes).map(|n| FIRST + n as PaneId).collect();
        tab_of(&mut ws, &ids, "many", window, cx);
        tab_of(&mut ws, &[FIRST + 50], "one", window, cx);
        ws.tabs[0].pinned = pinned;
        ws.active = 0;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        view.update(cx, |ws, cx| ws.focus_current(window, cx));
        window.render_frame(cx);
    })
    .expect("the window is open");
    Scene { _guard: guard, handle, view }
}

fn open(cx: &mut TestAppContext, width: f32, panes: usize, pinned: bool) -> Scene {
    open_in(cx, AgentIcons::Plain, width, panes, pinned)
}

fn strip(cx: &mut TestAppContext, scene: &Scene) -> BTreeMap<String, [f32; 4]> {
    for _ in 0..2 {
        spots(cx, scene.handle, "tab-");
    }
    spots(cx, scene.handle, "tab-")
}

fn titles(cx: &mut TestAppContext, scene: &Scene) -> BTreeMap<String, [f32; 4]> {
    spots(cx, scene.handle, "tabs-title-name-")
}

fn inside(inner: [f32; 4], outer: [f32; 4]) -> bool {
    inner[0] >= outer[0] - 0.5 && inner[1] >= outer[1] - 0.5 && inner[0] + inner[2] <= outer[0] + outer[2] + 0.5 && inner[1] + inner[3] <= outer[1] + outer[3] + 0.5
}

/// The probes of the cards of tab `ix`, by their place from the front.
fn cards(all: &BTreeMap<String, [f32; 4]>, ix: usize) -> Vec<(usize, [f32; 4])> {
    let mut found: Vec<(usize, [f32; 4])> = (0..8).filter_map(|n| all.get(&format!("tab-disc-{ix}-{n}")).map(|at| (n, *at))).collect();
    found.sort_by_key(|(n, _)| *n);
    found
}

#[gpui_kit::test]
fn a_tab_draws_one_card_for_each_pane_up_to_three_and_a_quiet_count_for_the_rest(cx: &mut TestAppContext) {
    for width in WIDTHS {
        for panes in PANES {
            let scene = open(cx, width, panes, false);
            let all = strip(cx, &scene);
            let drawn: Vec<usize> = cards(&all, 0).into_iter().map(|(n, _)| n).collect();
            let expected: Vec<usize> = (0..stack::shown(stack::STRIP, panes)).collect();
            assert_eq!(drawn, expected, "at {width} points a tab of {panes} panes has a card for each pane up to three: {:?}", all.keys().collect::<Vec<_>>());
            assert_eq!(all.contains_key("tab-more-0"), panes > stack::MOST, "at {width} points {panes} panes: `+N` only for the panes more than three");
            // The tab of one pane beside it draws the same one card, whatever the other has.
            assert_eq!(cards(&all, 1).len(), 1, "at {width} the tab of one pane has its one card");
        }
    }
}

#[gpui_kit::test]
fn the_cards_stand_where_the_stack_puts_them_inside_the_chip_and_none_goes_past_its_fill(cx: &mut TestAppContext) {
    for width in WIDTHS {
        for panes in PANES {
            let scene = open(cx, width, panes, false);
            let all = strip(cx, &scene);
            let chip = all["tab-0"];
            let front = all["tab-disc-0-0"];
            assert_eq!((front[2], front[3]), (stack::STRIP.w, stack::STRIP.h), "at {width} with {panes} panes the card in front is 24 by 20");
            // Mended to the new fact (fix398, rule 8): a chip that hugs its title is at least `tabs::MIN_WIDTH` wide and holds its stack, title and x as one group in its middle, so the
            // stack is 4 from the chip's edge only where the group fills the chip. Where the chip has room over, the stack stands half of it further in and the x half of it short of the
            // other edge: the room before the stack is the room after the x and the one point by which the chip's two paddings differ (4 before the mark, 3 after the x). It is never
            // nearer the edge than the 4 of old.
            let close = all["tab-close-0"];
            // The x's box is the 24 points that a press finds; the room it takes in the row is its face of 16 in the middle of that box (`controls::small_button`).
            let face_right = close[0] + close[2] / 2.0 + controls::ICON_BUTTON_SMALL / 2.0;
            let (before, after) = (front[0] - chip[0], (chip[0] + chip[2]) - face_right);
            assert!(before >= 4.0 - 0.5, "at {width} with {panes} panes the stack is at least 4 from the chip's edge: chip {chip:?}, card {front:?}");
            // MENDED to the new fact (`pack_strip_rex_numbers_1121`, his A1044a, rule 8): the chip is the row's own height (34 in the strip in the bar, 26 at the foot) and the room before the
            // stack is the room above and under it, `(chip - DISC) / 2` (7 here, it was the 4 of a chip of 28), so the group is as far from the left edge as from the top and the bottom. The
            // room after the x is the 3 it was: the two paddings differ by 4 now, and the room before the stack is that much more than the room after the x wherever the chip has room over.
            let differ = (chip[3] - crate::tabs::DISC) / 2.0 - 3.0;
            assert!(
                (before - after - differ).abs() <= 0.5,
                "at {width} with {panes} panes the stack and the x are in the middle of the chip: {before} before the stack and {after} after the x, which is {differ} more: chip {chip:?}, card {front:?}, x {close:?}"
            );
            assert!((front[1] + front[3] / 2.0 - (chip[1] + chip[3] / 2.0)).abs() <= 1.0, "at {width} the card is on the chip's centre line");
            for (depth, at) in cards(&all, 0) {
                assert!(inside(at, chip), "at {width} with {panes} panes the card {depth} is inside the chip's fill: chip {chip:?}, card {at:?}");
                if depth > 0 {
                    // The strip of a card behind that a press takes: `peek` wide, after the card before it.
                    let slot = stack::slots(stack::STRIP, panes).into_iter().find(|slot| slot.depth == depth).expect("a slot");
                    let (x, y, w, h) = slot.sliver(stack::STRIP).expect("a strip");
                    let expected = [front[0] + x, front[1] + y, w, h];
                    for (got, want) in at.iter().zip(expected) {
                        assert!((got - want).abs() <= 0.5, "at {width} with {panes} panes the strip of card {depth} is {at:?} and the stack puts it at {expected:?}");
                    }
                }
            }
        }
    }
}

#[gpui_kit::test]
fn the_title_is_moved_by_the_width_of_the_stack_once(cx: &mut TestAppContext) {
    for width in WIDTHS {
        for panes in PANES {
            let scene = open(cx, width, panes, false);
            let all = strip(cx, &scene);
            let named = titles(cx, &scene);
            let (title0, title1) = (named["tabs-title-name-0"], named["tabs-title-name-1"]);
            // Mended to the new fact (fix398, rule 8): the stack, title and x stand as one group in the middle of a chip that hugs its title, so the chip's edge no longer says where the
            // group begins (4 before the card only where the group fills the chip). The title is measured from the front card, where the group begins.
            let (card0, card1) = (all["tab-disc-0-0"], all["tab-disc-1-0"]);
            // A tab of one pane: the card, 8 before the title.
            let single = title1[0] - card1[0];
            assert!((single - (stack::width(stack::STRIP, 1) + 8.0)).abs() <= 0.5, "at {width} the title of a one-card tab stands {single} from its card");
            // The tab of many: the same, and the stack's width more, once, and the `+N` and its gap where a tab says one.
            let moved = (title0[0] - card0[0]) - single;
            let by = stack::width(stack::STRIP, panes) - stack::width(stack::STRIP, 1);
            if panes <= stack::MOST {
                assert!((moved - by).abs() <= 0.5, "at {width} with {panes} panes the title moves by the stack's width ({by}) once, and it moved {moved}");
            } else {
                let more = all["tab-more-0"];
                assert!(moved >= by + more[2] - 0.5, "at {width} with {panes} panes the title is after the stack and its `+N`: moved {moved}, stack {by}, +N {more:?}");
                assert!(more[0] >= all["tab-disc-0-2"][0] + all["tab-disc-0-2"][2] - 0.5, "at {width} the `+N` stands after the cards and not over them");
            }
        }
    }
}

#[gpui_kit::test]
fn the_compact_chip_of_a_pinned_tab_grows_to_hold_its_whole_stack_and_cuts_no_card(cx: &mut TestAppContext) {
    for width in WIDTHS {
        let mut least = f32::MAX;
        for panes in PANES {
            let scene = open(cx, width, panes, true);
            let all = strip(cx, &scene);
            let chip = all["tab-0"];
            let expected = tabs::pinned_width(stack::width(stack::STRIP, panes));
            assert_eq!(chip[2], expected, "at {width} with {panes} panes a pinned tab's chip is as wide as its stack needs");
            assert!(chip[2] >= tabs::PINNED_WIDTH, "a chip never gets narrower than the compact chip of old");
            least = least.min(chip[2]);
            for (depth, at) in cards(&all, 0) {
                assert!(inside(at, chip), "at {width} with {panes} panes the card {depth} lies whole inside the compact chip: chip {chip:?}, card {at:?}");
            }
            assert_eq!(cards(&all, 0).len(), stack::shown(stack::STRIP, panes), "at {width} every card of the stack is drawn, none cut away for the chip");
            assert!(!all.contains_key("tab-more-0"), "at {width} the compact chip says no `+N`: the card of panes says it");
            let pin = all["tab-pin-0"];
            let last = cards(&all, 0).into_iter().map(|(_, at)| at[0] + at[2]).fold(0.0, f32::max);
            assert!(inside(pin, chip), "at {width} the pin is inside the chip: chip {chip:?}, pin {pin:?}");
            assert!(pin[0] >= last - 0.5, "at {width} with {panes} panes the pin stands after the last card: pin {pin:?}, last edge {last}");
        }
        println!("at {width} the pinned chips are {} to {} wide", least, tabs::pinned_width(stack::width(stack::STRIP, stack::MOST)));
    }
}

#[gpui_kit::test]
fn a_press_on_a_card_behind_brings_its_pane_in_front_and_the_stack_follows(cx: &mut TestAppContext) {
    let scene = open(cx, 700.0, 3, false);
    strip(cx, &scene);
    let order = |cx: &mut TestAppContext| -> (PaneId, Vec<PaneId>) {
        cx.update(|cx| {
            let ws = scene.view.read(cx);
            let tab = &ws.tabs[0];
            let leaves = ws.float.panes(tab);
            (tab.focused, leaves.into_iter().filter(|pane| *pane != tab.focused).collect())
        })
    };
    let (front, behind) = order(cx);
    assert_eq!(behind.len(), 2);
    for round in 0..2 {
        let (front, behind) = if round == 0 { (front, behind.clone()) } else { order(cx) };
        let all = strip(cx, &scene);
        let card = cards(&all, 0).into_iter().find(|(n, _)| *n == 1).expect("a card behind").1;
        click_at(cx, scene.handle, card[0] + card[2] / 2.0, card[1] + card[3] / 2.0);
        let (now, _) = order(cx);
        assert_eq!(now, behind[0], "round {round}: a press on the card right behind the front ({front}) brings that pane ({}) in front", behind[0]);
        assert_eq!(cx.update(|cx| scene.view.read(cx).active), 0, "a press on a card keeps the tab in front and does not go through to the chip's own press");
    }
    // The second card behind is a press of its own.
    let (_, behind) = order(cx);
    let all = strip(cx, &scene);
    let card = cards(&all, 0).into_iter().find(|(n, _)| *n == 2).expect("a second card behind").1;
    click_at(cx, scene.handle, card[0] + card[2] / 2.0, card[1] + card[3] / 2.0);
    assert_eq!(order(cx).0, behind[1], "a press on the last card brings the last pane in front");
}

/// m2 of A681 («стопки везде должны быть а не только для определенной. одинаковые»). Mended to the NEW fact: this test said that the other three looks kept the one
/// square tile and a `+2` after it for three panes; now every look draws the stack, a tab of one pane is the front card alone, and a pinned chip is as wide as its stack.
#[gpui_kit::test]
fn every_look_draws_the_same_stack_and_none_keeps_the_one_tile_and_the_plus(cx: &mut TestAppContext) {
    for look in [AgentIcons::Plain, AgentIcons::Colour] {
        let scene = open_in(cx, look, 700.0, 3, false);
        let all = strip(cx, &scene);
        // One window at a time: a scene holds the window lock until it is dropped, and the pinned one below takes it again.
        drop(scene);
        let drawn: Vec<usize> = cards(&all, 0).into_iter().map(|(n, _)| n).collect();
        assert_eq!(drawn, [0, 1, 2], "{look:?}: a card for each of the three panes");
        let front = all["tab-disc-0-0"];
        assert_eq!((front[2], front[3]), (stack::STRIP.w, stack::STRIP.h), "{look:?}: the card in front is the strip's 24 by 20, not the old square tile");
        assert!(!all.contains_key("tab-more-0"), "{look:?}: three panes have no `+N`, the stack has a card for each");
        let single = all["tab-disc-1-0"];
        assert_eq!((single[2], single[3]), (stack::STRIP.w, stack::STRIP.h), "{look:?}: the tab of one pane is the front card alone");
        assert_eq!(cards(&all, 1).len(), 1, "{look:?}: and nothing stands behind it");
        let pinned = open_in(cx, look, 700.0, 3, true);
        let chip = strip(cx, &pinned)["tab-0"];
        assert_eq!(chip[2], tabs::pinned_width(stack::width(stack::STRIP, 3)), "{look:?}: a pinned tab's chip is as wide as its stack of three");
    }
}

#[gpui_kit::test]
fn the_rule_for_the_colour_of_a_tabs_icons_decides_each_card_and_never_is_a_stack_of_quiet_cards_one_ink_a_shade_deeper_each_step(cx: &mut TestAppContext) {
    use crate::config::TabIconColour::{ActivePanes, ActiveTabs, Always, Never};
    let scene = open(cx, 700.0, 3, false);
    // The tab in front: the pane that has the keyboard, then the panes behind it; then the same for the tab that is not in front.
    let table = [
        (Always, [true, true, true, true]),
        (ActiveTabs, [true, true, false, false]),
        (ActivePanes, [true, false, false, false]),
        (Never, [false, false, false, false]),
    ];
    for (rule, expected) in table {
        let got = cx.update(|cx| {
            scene.view.update(cx, |ws, _| {
                ws.config.tab_icon_colour = rule;
                [ws.tab_in_colour(0, true), ws.tab_in_colour(0, false), ws.tab_in_colour(1, true), ws.tab_in_colour(1, false)]
            })
        });
        assert_eq!(got, expected, "{rule:?}: the pane in front and the panes behind in the tab in front, then in the other tab");
    }
    // What a card is with that answer: the colour of its program where it is true (the colour look, in which a card has some); where it is false, the quiet card with the muted ink.
    let theme = cx.update(|cx| scene.view.read(cx).theme);
    let spec = crate::vendors::all().iter().map(|id| id.spec()).find(|spec| spec.key == "claude").expect("Claude has a card");
    let (tint, face) = (widgets::Tint::from(crate::mark::auto_rgb(spec.key)), widgets::Face::Logo(spec.logo));
    widgets::set_agent_icons(AgentIcons::Colour);
    let paint = |depth: usize, colour: bool| widgets::card_painted(widgets::Place { depth, ..stack::front(stack::STRIP) }, tint, &face, colour, theme);
    assert_ne!(paint(0, true).on, theme.text_dim, "shown, the picture on the card is Claude's own colour");
    assert_ne!(paint(0, true).on, paint(0, false).on, "and not the muted ink");
    for depth in 0..3 {
        let card = paint(depth, false);
        assert!(card.card.is_some() && card.bands.is_none() && !card.shaded, "with no colour the card at depth {depth} is a flat card of the stack");
        assert_eq!(card.on, theme.text_dim, "and its ink is the one muted ink");
    }
    let plates: Vec<f32> = (0..3).map(|depth| paint(depth, false).plate.l).collect();
    assert!(plates[0] > plates[1] && plates[1] > plates[2], "each card behind is a shade deeper than the one before it: {plates:?}");
}

#[gpui_kit::test]
fn the_titles_of_the_vertical_list_stand_on_one_line_whatever_stack_is_beside_them_and_no_row_grows(cx: &mut TestAppContext) {
    widgets::set_agent_icons(AgentIcons::Plain);
    let counts = [1usize, 2, 3, 6];
    let (_guard, handle, _view) = window(cx, move |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        for (n, panes) in counts.into_iter().enumerate() {
            let ids: Vec<PaneId> = (0..panes).map(|k| FIRST + 200 + (n * 10 + k) as PaneId).collect();
            tab_of(&mut ws, &ids, &format!("tab {n}"), window, cx);
        }
        ws.active = 0;
        ws.config.tabs = crate::config::TabsLayout::Vertical;
        ws
    });
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(gpui_kit::px(1000.0), gpui_kit::px(700.0)));
        window.bounds_changed(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    for _ in 0..2 {
        spots(cx, handle, "side-");
    }
    let all = spots(cx, handle, "side-");
    let names: Vec<[f32; 4]> = (0..counts.len()).map(|n| all[&format!("side-title-name-{n}")]).collect();
    let rows: Vec<[f32; 4]> = (0..counts.len()).map(|n| all[&format!("side-tab-{n}")]).collect();
    for (n, name) in names.iter().enumerate() {
        assert!((name[0] - names[0][0]).abs() < 0.5, "the title of the row of {} panes starts at {} and the first at {}: a stack moves no title", counts[n], name[0], names[0][0]);
        assert!((rows[n][3] - rows[0][3]).abs() < 0.5, "the row of {} panes is {} high and the first {}", counts[n], rows[n][3], rows[0][3]);
    }
    assert!(names[0][0] - rows[0][0] >= controls::MD + tabs::DISC, "the title stands after the mark's own column");
}
