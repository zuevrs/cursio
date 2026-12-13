//! The drawer of the list that hides, on the Glass (his A1037c, 2026-11-20: the list that comes with the pointer has another colour than the one that a hand opens, «у нее цвет другой при наведении»).
//! The list in the layout paints no fill of its own: the window's ground is under it (`Theme::window_ground`), so it shows that fill over what the system's glass shows behind the window. The drawer
//! used to paint ONE flat colour, worked out over an assumed grey desktop, which is the list's colour over that desktop and over no other: over his own it read 40 of 255 where the list read 22
//! (his two pictures of the day). Now the drawer lays no fill on the Glass and the layer under its strip is cut away, so the strip is the window's ground and reads what the list reads over any
//! desktop. The test platform draws no picture, so what is read is what the window painted (`Window::painted_quads`), at the same places with the list in the layout and with the drawer up, over panes
//! whose programs have painted a bright colour under the strip: a pane that showed through, or a cut that moved a pane, is seen at once. The shadow is cast beside the strip and not under it, and
//! the cut meets the drawer's box at every scale.

use super::glass_ground_window_tests::{Picture, picture, within_a_level};
use super::popover_kit::spots;
use super::sidebar_hide::drawer_edge;
use super::sidebar_hide_tests::{AT_THE_EDGE, IN_THE_DRAWER, MIDDLE, OVER_THE_PANES, draw, edit, motion, open_glass, pass, point_at, press_at, read, settle, up};
use super::*;
use crate::config::{Density, InterfaceStyle, TabsHide, TabsSide, UiScale};
use crate::sidebar as model;
use crate::theme::Appearance;
use gpui_kit::{AnyWindowHandle, TestAppContext};

/// How wide and how high the window is (`open_glass` makes it so).
const WIDTH: f32 = 860.0;
const HEIGHT: f32 = 700.0;

/// A place beside a list at the left, in the panes' own room: in the layout it is a place of the first pane, and with the drawer up it is beside the strip, in the same pane, which has the window to itself.
const PANE_BESIDE_THE_LEFT_LIST: (f32, f32) = (model::WIDTH + 40.0, 400.0);

/// The same for a list at the right: a hundred points before it.
const PANE_BESIDE_THE_RIGHT_LIST: (f32, f32) = (WIDTH - model::WIDTH - 100.0, 400.0);

/// The programs of the panes fill their screens with one bright background colour, as a full-screen program does: each pane then has something under the strip that is not the card's own tone.
fn brighten_the_panes(cx: &mut TestAppContext, workspace: &Entity<Workspace>) {
    use alacritty_terminal::vte::ansi::{Processor, StdSyncHandler};
    let fill = format!("\x1b[48;2;255;0;255m{}\x1b[0m", " ".repeat(400 * 80));
    cx.update(|cx| {
        let terminals: Vec<_> = workspace.read(cx).panes.values().map(|pane| pane.terminal.clone()).collect();
        for terminal in terminals {
            terminal.update(cx, |terminal, cx| {
                let mut parser = Processor::<StdSyncHandler>::new();
                parser.advance(&mut *terminal.term.lock(), fill.as_bytes());
                cx.notify();
            });
        }
        workspace.update(cx, |_, cx| cx.notify());
    });
}

/// Whether the scene has something laid over this place that was then cut away: a quad of some weight (a tenth solid or more: a card of the Glass is only part solid, a colour that a program painted is wholly
/// solid) whose box holds the place and whose cut does not. The panes lie under the strip of a drawer, and a test that reads the strip's colour proves nothing where no pane was laid under it; with this it says
/// what it proves.
fn cut_under(seen: &Picture, x: f32, y: f32) -> bool {
    seen.quads.iter().any(|quad| {
        let holds = |(left, top, width, height): (f32, f32, f32, f32)| x >= left && x < left + width && y >= top && y < top + height;
        quad.background.as_solid().is_some_and(|fill| fill.a >= 0.1) && holds(seen.within(quad.bounds)) && !holds(seen.within(quad.content_mask.bounds))
    })
}

/// The four places that the tests read, where the column is the same in the list and in its drawer: the middle of it where it holds no row, a row of a tab at its end, the head above its buttons and the
/// foot under them. `at_right` is for a list at the right edge, whose places are the same distances from it.
fn four_places(cx: &mut TestAppContext, handle: AnyWindowHandle, at_right: bool) -> [(&'static str, f32, f32); 4] {
    let seen = spots(cx, handle, "");
    let row = seen["side-tab-0"];
    let from_the_edge = |x: f32| if at_right { WIDTH - x } else { x };
    [
        ("the middle of the column, where it holds no row", from_the_edge(IN_THE_DRAWER), 400.0),
        ("a row of a tab, at its end", row[0] + row[2] - 14.0, row[1] + row[3] / 2.0),
        ("the head, above its buttons", from_the_edge(150.0), 5.0),
        ("the foot, under its buttons", from_the_edge(150.0), HEIGHT - 5.0),
    ]
}

/// The look worn, the Glass in it.
fn wear(cx: &mut TestAppContext, handle: AnyWindowHandle, workspace: &Entity<Workspace>, look: Appearance) {
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_scheme(crate::theme::schemes::default_for(look), window, cx))).expect("the window is open");
    settle(cx);
}

/// His complaint, as numbers: the list in the layout and the drawer of the list that hides read the same colour at the same four places, in the dark look and in the light one, with panes under the strip
/// whose screens are bright. Before the fix the drawer read one flat colour over a grey that was not his desktop, so every place of the strip that held no row read another colour than the list's.
#[gpui_kit::test]
fn on_the_glass_the_drawer_reads_what_the_list_reads_at_the_same_four_places_over_panes_that_are_bright_under_it(cx: &mut TestAppContext) {
    if !crate::theme::glass_supported() {
        return;
    }
    let (_guard, handle, workspace) = open_glass(cx, TabsSide::Left, TabsHide::Never);
    brighten_the_panes(cx, &workspace);
    for look in [Appearance::Dark, Appearance::Light] {
        wear(cx, handle, &workspace, look);
        // The list in the layout: it paints nothing of its own, and its place is the window's ground.
        edit(cx, &workspace, |ws, cx| {
            ws.put_the_drawer_away(cx);
            ws.config.tabs_hide = TabsHide::Never;
            cx.notify();
        });
        settle(cx);
        let theme = read(cx, &workspace, |ws| ws.theme);
        assert!(theme.glass && theme.appearance == look, "{look:?}: the window wears the Glass in this look");
        let places = four_places(cx, handle, false);
        let in_the_layout = picture(cx, handle);
        let listed: Vec<[f32; 4]> = places.iter().map(|&(_, x, y)| in_the_layout.colour_at(x, y)).collect();
        let pane = in_the_layout.colour_at(PANE_BESIDE_THE_LEFT_LIST.0, PANE_BESIDE_THE_LEFT_LIST.1);
        // The same places in the drawer of a list that hides: the panes lie under the strip now.
        edit(cx, &workspace, |ws, cx| {
            ws.config.tabs_hide = TabsHide::Auto;
            ws.bring_the_drawer(cx);
        });
        settle(cx);
        assert!(up(cx, &workspace), "{look:?}: the drawer is up");
        // The panes have the room of the whole window now, and their screens are made that size: the programs fill them again.
        brighten_the_panes(cx, &workspace);
        let drawer = picture(cx, handle);
        for (&(what, x, y), listed) in places.iter().zip(&listed) {
            let drawn = drawer.colour_at(x, y);
            assert!(within_a_level(drawn, *listed), "{look:?}, {what} ({x}, {y}): the list reads {listed:?} and the drawer reads {drawn:?}");
        }
        let (_, x, y) = places[0];
        assert!(cut_under(&drawer, x, y), "{look:?}: a pane is laid under the strip, so that the cut is what keeps it from showing");
        assert!(drawer.colour_at(x, y)[3] < 1.0 - 1.0 / 255.0, "{look:?}: the glass shows through the drawer as it does through the list, so it is not solid");
        // The pane beside the strip is not cut: it reads what it read with the list in the layout.
        let beside = drawer.colour_at(PANE_BESIDE_THE_LEFT_LIST.0, PANE_BESIDE_THE_LEFT_LIST.1);
        assert!(within_a_level(beside, pane), "{look:?}: the pane beside the drawer is whole: it read {pane:?} beside the list and reads {beside:?}");
    }
}

/// While the drawer comes, the strip that is out already reads what the list reads and the pane beside it is not cut: the cut follows the drawer's own edge frame by frame, so no frame has a pane
/// that is cut where the drawer is not, or a strip that shows what is under it.
#[gpui_kit::test]
fn while_it_glides_the_strip_that_is_out_reads_what_the_list_reads_and_the_pane_beside_it_is_not_cut(cx: &mut TestAppContext) {
    if !crate::theme::glass_supported() {
        return;
    }
    let (_guard, handle, workspace) = open_glass(cx, TabsSide::Left, TabsHide::Never);
    brighten_the_panes(cx, &workspace);
    let ground = picture(cx, handle).colour_at(IN_THE_DRAWER, 400.0);
    edit(cx, &workspace, |ws, cx| {
        ws.config.tabs_hide = TabsHide::Auto;
        cx.notify();
    });
    settle(cx);
    draw(cx, handle);
    brighten_the_panes(cx, &workspace);
    // The panes with the whole window to themselves and no drawer: what they read beside a strip that is not there.
    let whole = picture(cx, handle);
    assert!(motion(cx, true), "motion is wanted in this test");
    draw(cx, handle);
    edit(cx, &workspace, |ws, cx| ws.bring_the_drawer(cx));
    draw(cx, handle);
    // Mended to the new fact (his A1044a-b, rule 8): the drawer takes the list's own 300 ms on a curve that is quick at first, so the middle of its way is at 50 ms and not at 100.
    pass(cx, handle, 50);
    let drawer = spots(cx, handle, "")["tabs-drawer"];
    let edge = drawer[0] + drawer[2];
    assert!(edge > 40.0 && edge < model::WIDTH - 40.0, "on its way in: its edge is at {edge}");
    let seen = picture(cx, handle);
    assert!(within_a_level(seen.colour_at(edge - 40.0, 400.0), ground), "the strip that is out is the list's ground: {:?} for {ground:?}", seen.colour_at(edge - 40.0, 400.0));
    assert!(within_a_level(seen.colour_at(edge - 3.0, 400.0), ground), "to the hairline at its edge: {:?} for {ground:?}", seen.colour_at(edge - 3.0, 400.0));
    assert!(cut_under(&seen, edge - 40.0, 400.0), "a pane is laid under the strip that is out");
    for beside in [edge + 1.0, edge + 40.0] {
        assert!(within_a_level(seen.colour_at(beside, 400.0), whole.colour_at(beside, 400.0)), "the pane is whole at {beside}, where the strip has ended: {:?} for {:?}", seen.colour_at(beside, 400.0), whole.colour_at(beside, 400.0));
    }
    pass(cx, handle, 250);
    let rest = spots(cx, handle, "")["tabs-drawer"];
    assert_eq!(rest[0] + rest[2], model::WIDTH, "all the way in");
    let seen = picture(cx, handle);
    assert!(within_a_level(seen.colour_at(IN_THE_DRAWER, 400.0), ground), "at rest the strip is the list's ground");
    assert!(within_a_level(seen.colour_at(model::WIDTH + 20.0, 400.0), whole.colour_at(model::WIDTH + 20.0, 400.0)), "and the pane beside it is whole");
    assert!(motion(cx, false));
}

/// A list at the right edge has its drawer come out of that edge, and the cut is the same the other way round.
#[gpui_kit::test]
fn a_list_at_the_right_has_its_drawer_cut_the_other_way_round(cx: &mut TestAppContext) {
    if !crate::theme::glass_supported() {
        return;
    }
    let (_guard, handle, workspace) = open_glass(cx, TabsSide::Right, TabsHide::Never);
    brighten_the_panes(cx, &workspace);
    let places = four_places(cx, handle, true);
    let in_the_layout = picture(cx, handle);
    let listed: Vec<[f32; 4]> = places.iter().map(|&(_, x, y)| in_the_layout.colour_at(x, y)).collect();
    edit(cx, &workspace, |ws, cx| {
        ws.config.tabs_hide = TabsHide::Auto;
        cx.notify();
    });
    settle(cx);
    brighten_the_panes(cx, &workspace);
    // The panes with the whole window to themselves and no drawer: what they read beside a strip that is not there.
    let whole = picture(cx, handle);
    edit(cx, &workspace, |ws, cx| ws.bring_the_drawer(cx));
    settle(cx);
    assert!(up(cx, &workspace), "the drawer is up");
    let drawer = spots(cx, handle, "")["tabs-drawer"];
    assert_eq!(drawer[0], WIDTH - model::WIDTH, "it comes out of the right edge");
    let seen = picture(cx, handle);
    for (&(what, x, y), listed) in places.iter().zip(&listed) {
        let drawn = seen.colour_at(x, y);
        assert!(within_a_level(drawn, *listed), "{what} ({x}, {y}): the list at the right reads {listed:?} and its drawer {drawn:?}");
    }
    let (_, x, y) = places[0];
    assert!(cut_under(&seen, x, y), "a pane is laid under the strip");
    // Mended to the new fact (his A1085g; rule 8): the first column beside the strip, `drawer[0] - 1.0`, now carries the card's one line (`design::card_line`, as where the list is docked), so the pane is read from the column after it.
    for beside in [PANE_BESIDE_THE_RIGHT_LIST.0, drawer[0] - 20.0, drawer[0] - 2.0] {
        assert!(within_a_level(seen.colour_at(beside, y), whole.colour_at(beside, y)), "the pane is whole at {beside}, beside the strip: {:?} for {:?}", seen.colour_at(beside, y), whole.colour_at(beside, y));
    }
}

/// The width that a hand dragged the list to in the test of the shadow: one that this window leaves a list at every scale. A window under 720 points gives its list a third of it at most (`sidebar::width`),
/// and this one of 860 real points is 688 points at 125 per cent and 614 at 140, where a third is 229 and 204 (a list is never under 200); so the width that every scale lays as it was dragged is one
/// of 204 or less. This one is rounded to the half point at both (251.5 and 281.5).
const DRAGGED: f32 = 201.0;

/// The shadow is cast BESIDE the strip and not under it, and the cut meets the drawer's box at every scale of the interface, with a width that a hand dragged and that the scale rounds. A shadow is not
/// cut out under the box that casts it, so on a box that lets the glass through it would darken the strip itself; it is cast from a second box of the drawer's size, one hair further out than the drawer so that
/// the scene does not drop it (a shadow whose rectangle does not reach into its cut is dropped, and the rectangle ends where the box does), inside a cut that begins at the drawer's edge. The layer is cut at that
/// edge too: the bar's door of the drawer lies under the strip and has no width left. The edge is the one `drawer_edge` works out (pinned below on its own), to the half point, because that is where the box is laid
/// (281.5 at 140 per cent for a width of 201); a probe writes a box in whole points, so the box that it reads ends up to half a point past that edge, and that is all the room this test gives it (the first
/// version of the test took the probe's whole point for the edge and failed at 140 per cent, where the cut was right and the reading was the rounded one).
#[gpui_kit::test]
fn the_shadow_is_cast_beside_the_strip_and_the_cut_meets_the_drawers_box_at_every_scale(cx: &mut TestAppContext) {
    if !crate::theme::glass_supported() {
        return;
    }
    let (_guard, handle, workspace) = open_glass(cx, TabsSide::Left, TabsHide::Auto);
    edit(cx, &workspace, |ws, cx| {
        ws.sidebar.width = Some(DRAGGED);
        cx.notify();
    });
    // The interface goes to 140 per cent at most (`UiScale::snapped` takes a number above `UiScale::MOST` down to it), so that is the widest this reads.
    for percent in [100, 125, UiScale::MOST] {
        crate::scale::set(UiScale(percent), Density::Comfortable);
        edit(cx, &workspace, |ws, cx| {
            ws.put_the_drawer_away(cx);
            cx.notify();
        });
        settle(cx);
        draw(cx, handle);
        let seen = spots(cx, handle, "");
        assert!(!seen.contains_key("tabs-drawer") && !seen.contains_key("tabs-drawer-shadow"), "{percent}: no drawer, no shadow of it: {:?}", seen.keys().collect::<Vec<_>>());
        let door = crate::probe::visible_part("tabs-list").unwrap_or_else(|| panic!("{percent}: the bar's door of the drawer is drawn"));
        assert!(door[2] > 1.0, "{percent}: with no drawer the door is whole: {door:?}");
        edit(cx, &workspace, |ws, cx| ws.bring_the_drawer(cx));
        settle(cx);
        draw(cx, handle);
        let seen = spots(cx, handle, "");
        let (drawer, cast) = (seen["tabs-drawer"], seen["tabs-drawer-shadow"]);
        let design_width = WIDTH / (percent as f32 / 100.0);
        assert_eq!(model::width(design_width, true, Some(DRAGGED)), DRAGGED, "{percent}: a window of {design_width} points leaves the list the width that was dragged (`sidebar::width`), so that the edge below is where that width puts it");
        let edge = drawer_edge(DRAGGED, 1.0);
        assert!((drawer[0] + drawer[2] - edge).abs() < 0.51, "{percent}: the box that the probe reads ends within its whole-point rounding of the edge {edge}: {drawer:?}");
        // Mended to the new fact (his A1085g; rule 8): the box that casts the shadow is the drawer's own size one hair further out, and the cut begins at the edge itself, so no column of the strip is in it. The cut
        // began one hair inside the edge, under the drawer's own hairline, and a Light look of the Glass draws none, where that column showed the body of the shadow as a line that a list put away by hand does not have.
        let moved = [drawer[0] + 1.0, drawer[1], drawer[2], drawer[3]];
        assert!(cast.iter().zip(moved).all(|(a, b)| (a - b).abs() < 0.01), "{percent}: the box that casts the shadow is the drawer's own box one hair further out: {cast:?} for {drawer:?}");
        let part = crate::probe::visible_part("tabs-drawer-shadow").expect("the box of the shadow was painted");
        assert!((part[0] - edge).abs() < 0.01 && (part[2] - 1.0).abs() < 0.01, "{percent}: of the box only the hair past the edge is in the cut that begins at the edge {edge}: {part:?}");
        let door = crate::probe::visible_part("tabs-list").expect("the bar's door was painted");
        assert!(door[2] <= 0.01, "{percent}: the door lies under the strip and is cut away with the rest of the layer: {door:?}");
    }
    crate::scale::set(UiScale(UiScale::WHOLE), Density::Comfortable);
}

/// Where the drawer is not all the way out its box is where it is, and the cut is at its right edge there, which `drawer_edge` says without a window: the width and the part of it that is still out of the
/// window, each as the box is laid.
#[test]
fn the_cut_is_where_the_drawers_edge_is_all_the_way_out_and_part_way() {
    crate::scale::set(UiScale(UiScale::WHOLE), Density::Comfortable);
    assert_eq!(drawer_edge(260.0, 1.0), 260.0, "all the way out: the width");
    assert_eq!(drawer_edge(260.0, 0.5), 130.0, "half way");
    assert_eq!(drawer_edge(260.0, 0.0), 0.0, "all the way in: nothing of it");
    crate::scale::set(UiScale(125), Density::Comfortable);
    assert_eq!(drawer_edge(301.0, 0.5), 188.5, "the box is laid at -188 (the part that is out, to the half point) and is 376.5 wide: it ends at 188.5, where one length of the part that is in would say 188");
    for percent in [125, 135, UiScale::MOST] {
        crate::scale::set(UiScale(percent), Density::Comfortable);
        for (width, out) in [(260.0, 1.0), (271.0, 0.37), (301.0, 0.5), (333.3, 0.81)] {
            let wanted = crate::scale::lens(width) + crate::scale::lens(-width * (1.0 - out));
            assert_eq!(drawer_edge(width, out), wanted, "{percent} per cent, width {width}, out {out}: the edge is the width and the way still to go, each as the box is laid");
        }
    }
    crate::scale::set(UiScale(UiScale::WHOLE), Density::Comfortable);
}

/// Classic is solid and was exact already: the drawer keeps its own fill and its own shadow, and nothing is cut: there is no box that casts the shadow beside it, and the bar's door under it keeps its width.
#[gpui_kit::test]
fn classic_keeps_its_solid_drawer_and_cuts_nothing(cx: &mut TestAppContext) {
    let (_guard, handle, workspace) = open_glass(cx, TabsSide::Left, TabsHide::Auto);
    cx.update_window(handle, |_, window, cx| workspace.update(cx, |ws, cx| ws.set_interface_style(InterfaceStyle::Classic, window, cx))).expect("the window is open");
    settle(cx);
    edit(cx, &workspace, |ws, cx| ws.bring_the_drawer(cx));
    settle(cx);
    assert!(up(cx, &workspace), "the drawer is up");
    assert!(!read(cx, &workspace, |ws| ws.theme.glass), "the window is in Classic");
    let seen = spots(cx, handle, "");
    assert!(seen.contains_key("tabs-drawer") && !seen.contains_key("tabs-drawer-shadow"), "the drawer casts its own shadow in Classic: {:?}", seen.keys().collect::<Vec<_>>());
    let door = crate::probe::visible_part("tabs-list").expect("the bar's door was painted");
    assert!(door[2] > 1.0, "nothing of the layer is cut in Classic: {door:?}");
    let place = picture(cx, handle).colour_at(IN_THE_DRAWER, 400.0);
    assert!((place[3] - 1.0).abs() <= 1.0 / 255.0, "the drawer is solid in Classic: {place:?}");
}

/// The strip occludes as it did: a press in it is the drawer's own and does not reach the pane under it (a press in a pane puts the drawer away at once), and a press beside it is a press in the pane.
#[gpui_kit::test]
fn a_press_in_the_clear_drawer_does_not_reach_the_pane_under_it(cx: &mut TestAppContext) {
    if !crate::theme::glass_supported() {
        return;
    }
    let (_guard, handle, workspace) = open_glass(cx, TabsSide::Left, TabsHide::Auto);
    brighten_the_panes(cx, &workspace);
    point_at(cx, handle, AT_THE_EDGE, MIDDLE);
    point_at(cx, handle, IN_THE_DRAWER, MIDDLE);
    assert!(up(cx, &workspace), "the drawer is up");
    press_at(cx, handle, IN_THE_DRAWER, MIDDLE + 200.0, 1);
    assert!(up(cx, &workspace), "a press in the strip is the drawer's own, with a pane under it");
    point_at(cx, handle, OVER_THE_PANES, MIDDLE);
    press_at(cx, handle, OVER_THE_PANES, MIDDLE, 1);
    assert!(!up(cx, &workspace), "a press beside the strip is a press in the pane, and puts the drawer away");
}
