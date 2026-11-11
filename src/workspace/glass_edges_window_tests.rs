//! Where the cards of a window end, read from what the window paints (`design31_glass_one_surface`; his words of 2026-11-11: "вижу в ui кривые границы хедеров и блоков в
//! гласс режиме. и вот внизу оно раунд обрезано, а сверху упирается прям в шапку"). For each card of a scene, on each of its four sides: the ground that lies between
//! it and the next thing (the window's edge, another card, the list), in points; the radius of each corner; the hairline it draws, and how far that is from the colour inside.
//! A scene is a window of a size, in a look, in a light, with its list at the left, at the right, put away or along the top, with panes and panels.
//!
//! The test platform draws no picture, so the ground is read as `glass_ground_window_tests` reads it: from the solid quads the window painted, laid one over another over nothing.

use super::*;
use crate::config::{InterfaceStyle, TabsLayout, TabsSide};
use crate::workspace::door_tests::{quiet_workspace, tab_of};
use crate::workspace::glass_ground_window_tests::{colour, picture, within_a_level, Picture};
use crate::workspace::popover_kit::spots;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AppContext as _, TestAppContext, WindowOptions};

/// How close two edges are to be called one: half a point, as the checks of the look say it.
const SAME: f32 = 0.5;

/// Where the list of the tabs stands in a scene.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum List {
    Left,
    Right,
    /// Put away: the card is the whole window (`one_row.rs`).
    Away,
    /// The tabs run along the top and there is no list.
    Top,
}

/// How the panes of the tab in front lie.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Panes {
    One,
    Beside,
    Stacked,
}

/// One window to read: its list, its panes, the panels beside them and whether one pane is a float.
#[derive(Clone, Copy, Debug)]
pub(super) struct Scene {
    pub(super) name: &'static str,
    pub(super) list: List,
    pub(super) panes: Panes,
    pub(super) sessions: bool,
    pub(super) files: Option<card::View>,
    pub(super) float: bool,
}

const fn scene(name: &'static str, list: List, panes: Panes, sessions: bool, files: Option<card::View>, float: bool) -> Scene {
    Scene { name, list, panes, sessions, files, float }
}

/// The scenes of the task: one pane, two side by side, two stacked; the list at the left, at the right, put away; the panels; a float; and the tabs along the top, which
/// have no list.
pub(super) const SCENES: &[Scene] = &[
    scene("one pane, list at left", List::Left, Panes::One, false, None, false),
    scene("two panes side by side, list at left", List::Left, Panes::Beside, false, None, false),
    scene("two panes stacked, list at left", List::Left, Panes::Stacked, false, None, false),
    scene("one pane, list at right", List::Right, Panes::One, false, None, false),
    scene("two panes side by side, list at right", List::Right, Panes::Beside, false, None, false),
    scene("one pane, list put away", List::Away, Panes::One, false, None, false),
    scene("two panes side by side, list put away", List::Away, Panes::Beside, false, None, false),
    scene("two panes stacked, list put away", List::Away, Panes::Stacked, false, None, false),
    scene("one pane, tabs along the top", List::Top, Panes::One, false, None, false),
    scene("one pane, Files dock at right", List::Left, Panes::One, false, Some(card::View::Files), false),
    scene("one pane, Changes dock at right", List::Left, Panes::One, false, Some(card::View::Changes), false),
    scene("one pane, Sessions panel at left", List::Left, Panes::One, true, None, false),
    scene("one pane, Sessions panel and Files dock", List::Left, Panes::One, true, Some(card::View::Files), false),
    scene("list put away, Files dock at right", List::Away, Panes::One, false, Some(card::View::Files), false),
    scene("list put away, Sessions panel at left", List::Away, Panes::One, true, None, false),
    scene("list at right, Files dock at right", List::Right, Panes::One, false, Some(card::View::Files), false),
    scene("a float over one tiled pane, list at left", List::Left, Panes::One, false, None, true),
];

/// The two looks the table reads.
pub(super) const LOOKS: [(&str, InterfaceStyle); 2] = [("Glass", InterfaceStyle::Glass), ("Classic", InterfaceStyle::Classic)];

/// A window the way the app opens it (`theme::open_window`), laid out as `scene` says, in a look and a light, at a size, settled.
pub(super) fn open_scene(
    cx: &mut TestAppContext,
    scene: Scene,
    style: InterfaceStyle,
    light: bool,
    size: (f32, f32),
) -> (crate::probe::WindowGuard, gpui_kit::AnyWindowHandle, Entity<Workspace>) {
    let guard = crate::probe::lock_window();
    let (handle, view) = cx.update(|cx| {
        gpui_kit::init(cx);
        crate::theme::open_window(WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| {
                let mut ws = quiet_workspace(window, cx);
                ws.config.tabs = if scene.list == List::Top { TabsLayout::Horizontal } else { TabsLayout::Vertical };
                ws.config.tabs_side = if scene.list == List::Right { TabsSide::Right } else { TabsSide::Left };
                ws.sidebar.away = scene.list == List::Away;
                let panes: &[PaneId] = match scene.panes {
                    Panes::One if !scene.float => &[1],
                    Panes::One => &[1, 2],
                    Panes::Beside | Panes::Stacked => &[1, 2],
                };
                tab_of(&mut ws, panes, "shell", window, cx);
                if scene.panes == Panes::Stacked {
                    ws.tabs[0].root = Node::Split { axis: Axis::Rows, ratio: 0.5, first: Box::new(Node::Leaf(1)), second: Box::new(Node::Leaf(2)) };
                }
                ws.active = 0;
                ws.files.sessions.open = scene.sessions;
                ws.files.open = scene.files.is_some();
                if let Some(view) = scene.files {
                    ws.files.card.view = view;
                }
                ws
            })
        })
        .expect("a window")
    });
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |ws, cx| {
            ws.set_interface_style(style, window, cx);
            let appearance = if light { crate::theme::Appearance::Light } else { crate::theme::Appearance::Dark };
            ws.set_scheme(crate::theme::schemes::default_for(appearance), window, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
    resize(cx, handle, size);
    if scene.float {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |ws, cx| {
                ws.tabs[0].focused = 2;
                assert!(ws.pop_out(2, window, cx), "the second pane pops out");
            })
        })
        .unwrap();
        resize(cx, handle, size);
    }
    (guard, handle, view)
}

/// Put the window at a size and let everything that eases with it (the docks, the sidebar's own width, a pane's ring) settle before a box is read.
pub(super) fn resize(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, (width, height): (f32, f32)) {
    for _ in 0..3 {
        cx.update_window(handle, |_, window, cx| {
            window.resize(gpui_kit::size(gpui_kit::px(width), gpui_kit::px(height)));
            window.bounds_changed(cx);
            window.render_frame(cx);
            window.render_frame(cx);
        })
        .unwrap();
        cx.executor().advance_clock(std::time::Duration::from_millis(600));
        crate::widgets::advance_clock(std::time::Duration::from_millis(600));
        cx.run_until_parked();
    }
}

/// What the picture says of one card on its four sides. Every number is in points; the sides run top, right, bottom, left.
#[derive(Clone, Debug)]
pub(super) struct Edges {
    pub(super) card: String,
    pub(super) rect: Rect,
    /// The ground between the side of the card and the next thing there. Where the ground runs on to the window's edge and a list stands there, the list's own width is
    /// not counted (it is `list` below), so 0 is a card that is flush with the list, and 12 is the rim.
    pub(super) ring: [f32; 4],
    /// Whether the ground on that side runs on to the window's own edge (a ring that is open at that side).
    pub(super) to_window: [bool; 4],
    /// The radius of each corner of the card's box: top left, top right, bottom right, bottom left.
    pub(super) corners: [f32; 4],
    /// The hairline the card draws on each side, top, right, bottom, left.
    pub(super) line: [f32; 4],
    /// How far the hairline's colour is from the colour inside the card, in levels of 255 (0 where there is no hairline).
    pub(super) shade: u32,
    /// What each side owes to the window's own furniture rather than to a ring: the 12 points beside a list (they are the list's ground, with the card's one line that ends it)
    /// and the bar's band above a card that stands under it.
    pub(super) owed: [f32; 4],
}

impl Edges {
    /// The ring of ground that is open to the window's edge at each side and is not the furniture's: what the eye reads as a margin that the card keeps from the window.
    pub(super) fn open_rings(&self) -> [f32; 4] {
        let mut open = [0.0; 4];
        for (ix, open) in open.iter_mut().enumerate() {
            if self.to_window[ix] && self.ring[ix] - self.owed[ix] > SAME {
                *open = self.ring[ix] - self.owed[ix];
            }
        }
        open
    }

    /// One line of the table: the card, its four rings (`~` marks a ring that is open to the window's edge, `w` that the card meets it), its four corners and its hairlines.
    pub(super) fn line_of(&self) -> String {
        let ring = |ix: usize| -> String {
            let note = if self.to_window[ix] && self.ring[ix] > SAME { "~" } else { "" };
            format!("{}{}", trim(self.ring[ix]), note)
        };
        format!(
            "{:<10} T {:>5} R {:>5} B {:>5} L {:>5} | corners {}/{}/{}/{} | line {}{}{}{} d{}",
            self.card,
            ring(0),
            ring(1),
            ring(2),
            ring(3),
            trim(self.corners[0]),
            trim(self.corners[1]),
            trim(self.corners[2]),
            trim(self.corners[3]),
            trim(self.line[0]),
            trim(self.line[1]),
            trim(self.line[2]),
            trim(self.line[3]),
            self.shade
        )
    }
}

fn trim(points: f32) -> String {
    let tenths = (points * 10.0).round() / 10.0;
    if tenths.fract() == 0.0 { format!("{}", tenths as i32) } else { format!("{tenths:.1}") }
}

/// A premultiplied colour laid over another.
fn over(top: [f32; 4], under: [f32; 4]) -> [f32; 4] {
    let mut out = [0.0; 4];
    for (out, (above, below)) in out.iter_mut().zip(top.into_iter().zip(under)) {
        *out = above + below * (1.0 - top[3]);
    }
    out
}

/// How far the ground goes from a point in a direction before it is something else, in points, at most `limit`.
fn ground_run(seen: &Picture, ground: [f32; 4], from: (f32, f32), toward: (f32, f32), limit: f32) -> f32 {
    let mut run = 0.0f32;
    while run < limit {
        let (x, y) = (from.0 + toward.0 * (run + SAME / 2.0), from.1 + toward.1 * (run + SAME / 2.0));
        if !within_a_level(seen.colour_at(x, y), ground) {
            break;
        }
        run += SAME;
    }
    run.min(limit)
}

/// The quad that is a card's own box: the biggest solid one with the card's left edge, width and foot, that starts at or above the card's top.
fn card_quad(seen: &Picture, rect: Rect, top: f32) -> Option<&gpui_kit::Quad> {
    seen.quads
        .iter()
        .filter(|quad| {
            let (left, up, width, height) = seen.within(quad.bounds);
            quad.background.as_solid().is_some()
                && (left - rect.x).abs() <= SAME
                && (width - rect.w).abs() <= SAME
                && (up + height - (rect.y + rect.h)).abs() <= SAME
                && up <= top + SAME
        })
        .max_by(|a, b| {
            let area = |quad: &gpui_kit::Quad| {
                let (_, _, width, height) = seen.within(quad.bounds);
                width * height
            };
            // The card's own box is the one that carries its line and its corners: a plain fill of the same box is painted under it (and more than once: the frames drawn to settle
            // the scene are kept), so of the quads of one size the one with the most line and radius is the card, and of those the first.
            let drawn = |quad: &gpui_kit::Quad| {
                let (widths, radii) = (quad.border_widths, quad.corner_radii);
                [widths.top, widths.right, widths.bottom, widths.left, radii.top_left, radii.top_right, radii.bottom_right, radii.bottom_left].into_iter().map(|size| seen.points(size)).sum::<f32>()
            };
            area(a).total_cmp(&area(b)).then(drawn(a).total_cmp(&drawn(b))).then(b.order.cmp(&a.order))
        })
}

/// What the window itself has round its cards: the list's width at the left and at the right, and the height of the bar's band above the cards that stand under it.
#[derive(Clone, Copy)]
struct Furniture {
    list: (f32, f32),
    band: f32,
}

/// Read one card's four sides. `top` is where the card's quad may begin, `furniture` what the window has round it, `window` the size.
fn read_card(seen: &Picture, ground: [f32; 4], card: &str, rect: Rect, top: f32, furniture: Furniture, window: (f32, f32)) -> Edges {
    let Furniture { list, band } = furniture;
    let (width, height) = window;
    // Where to look from along each side: well away from a head, a float and a corner.
    let across = (rect.x + rect.w / 2.0, rect.y + rect.h * 0.25);
    let sides = [
        ((across.0, rect.y), (0.0, -1.0), rect.y),
        ((rect.x + rect.w, across.1), (1.0, 0.0), width - rect.right()),
        ((across.0, rect.y + rect.h), (0.0, 1.0), height - rect.bottom()),
        ((rect.x, across.1), (-1.0, 0.0), rect.x),
    ];
    let mut ring = [0.0; 4];
    let mut to_window = [false; 4];
    for (ix, (from, toward, limit)) in sides.into_iter().enumerate() {
        let run = ground_run(seen, ground, from, toward, limit.max(0.0));
        to_window[ix] = run >= limit - SAME;
        ring[ix] = run;
    }
    // A list that stands at the left or the right is ground too: what is left of the run is the ring proper.
    if to_window[3] {
        ring[3] = (ring[3] - list.0).max(0.0);
    }
    if to_window[1] {
        ring[1] = (ring[1] - list.1).max(0.0);
    }
    let (mut corners, mut line, mut shade) = ([0.0; 4], [0.0; 4], 0);
    if let Some(quad) = card_quad(seen, rect, top) {
        let radii = quad.corner_radii;
        corners = [seen.points(radii.top_left), seen.points(radii.top_right), seen.points(radii.bottom_right), seen.points(radii.bottom_left)];
        let widths = quad.border_widths;
        line = [seen.points(widths.top), seen.points(widths.right), seen.points(widths.bottom), seen.points(widths.left)];
        if line.iter().any(|width| *width > 0.0) {
            let inside = seen.colour_at(rect.x + rect.w / 2.0, rect.y + rect.h * 0.25);
            let drawn = over(colour(quad.border_color), inside);
            shade = drawn.iter().zip(inside).take(3).map(|(a, b)| ((a - b).abs() * 255.0).round() as u32).max().unwrap_or(0);
        }
    }
    let beside = |width: f32| if width > 0.0 { INSET } else { 0.0 };
    Edges { card: card.to_string(), rect, ring, to_window, corners, line, shade, owed: [band, beside(list.1), 0.0, beside(list.0)] }
}

/// Every card of the window as it stands, read: the panes, the panels, the float and the row of a head that stands in the bar.
pub(super) fn measure(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, view: &Entity<Workspace>, window: (f32, f32)) -> Vec<Edges> {
    let seen = picture(cx, handle);
    let (theme, panes, cards, list, in_the_bar) = cx.update(|cx| {
        let ws = view.read(cx);
        let edges = ws.list_edges(window.0);
        (ws.theme, ws.layout.panes.clone(), ws.card_room(window), (edges.left, edges.right), ws.heads_in_the_bar(window.0) && !ws.one_row(window.0))
    });
    let ground = colour(theme.window_ground());
    let mut rows = Vec::new();
    for (id, rect) in &panes {
        // The row of a head that stands in the bar is a quad of its own above the card's, so the card's begins at its own top in every case.
        rows.push(read_card(&seen, ground, &format!("pane {id}"), *rect, rect.y, Furniture { list, band: cards.panes.y }, window));
        // The head that stands in the bar is one box with the card under it: the row's own quad begins at the window's top.
        if in_the_bar && (rect.y - cards.panes.y).abs() <= SAME {
            let row = seen.quads.iter().find(|quad| {
                let (left, up, width, _) = seen.within(quad.bounds);
                quad.background.as_solid().is_some() && up.abs() <= SAME && (left - rect.x).abs() <= SAME && (width - rect.w).abs() <= SAME
            });
            if let Some(quad) = row {
                let (_, _, _, height) = seen.within(quad.bounds);
                rows.push(read_card(&seen, ground, &format!("row {id}"), Rect::new(rect.x, 0.0, rect.w, height), 0.0, Furniture { list, band: 0.0 }, window));
            }
        }
    }
    if let Some(rect) = cards.sessions {
        rows.push(read_card(&seen, ground, "sessions", rect, rect.y, Furniture { list, band: cards.panes.y }, window));
    }
    if let Some(rect) = cards.files {
        rows.push(read_card(&seen, ground, "files", rect, rect.y, Furniture { list, band: cards.panes.y }, window));
    }
    for (name, spot) in spots(cx, handle, "float-") {
        if name.chars().skip("float-".len()).all(|c| c.is_ascii_digit()) {
            let rect = Rect::new(spot[0], spot[1], spot[2], spot[3]);
            rows.push(read_card(&seen, ground, &name, rect, rect.y, Furniture { list, band: 0.0 }, window));
        }
    }
    rows
}

/// The whole table, as lines: for each size, look and light, each scene and each of its cards. Printed by the one test that asks for it
/// (`CURSIO_EDGES_TABLE=1 cargo test ... edges_table -- --nocapture`), so that a change of the layout is read in numbers and not guessed. It is no `#[ignore]`: the
/// Windows lint counts the ignored tests and never lets that count grow, and a dump that does nothing without its variable costs a gate nothing.
#[gpui_kit::test]
fn edges_table(cx: &mut TestAppContext) {
    if std::env::var_os("CURSIO_EDGES_TABLE").is_none() {
        return;
    }
    let only = std::env::var("CURSIO_EDGES_SCENES").ok();
    for size in [(1024.0, 660.0), (1440.0, 900.0)] {
        for (look, style) in LOOKS {
            for light in [false, true] {
                for scene in SCENES {
                    if only.as_deref().is_some_and(|only| !scene.name.contains(only)) {
                        continue;
                    }
                    let (_guard, handle, view) = open_scene(cx, *scene, style, light, size);
                    for row in measure(cx, handle, &view, size) {
                        println!(
                            "EDGES {}x{} {} {} | {} | {}",
                            size.0,
                            size.1,
                            look,
                            if light { "Light" } else { "Dark" },
                            scene.name,
                            row.line_of()
                        );
                    }
                    cx.update_window(handle, |_, window, _| window.remove_window()).ok();
                }
            }
        }
    }
}

/// Scenes in which a card with a ring of ground open to the window at one side and none at the opposite one is wanted, and why. A float is a card laid over a pane: what
/// lies round it is the pane, not the window's own ground.
const ONE_SIDED_WANTED: &[(&str, &str)] = &[("float-", "a float lies over a tiled pane, so what is round it is the pane and not the window's ground")];

/// The faults in the cards of one scene: a ring of ground that is open to the window's edge on one side of a card and none on the opposite side. The ground beside a list
/// and the bar's band above a card are the window's furniture and not a ring (`Edges::open_rings`).
fn one_sided(rows: &[Edges]) -> Vec<String> {
    let mut faults = Vec::new();
    for row in rows {
        if ONE_SIDED_WANTED.iter().any(|(prefix, _)| row.card.starts_with(prefix)) {
            continue;
        }
        let open = row.open_rings();
        for (axis, one, other) in [("top and foot", 0, 2), ("left and right", 3, 1)] {
            if (open[one] > 0.0) != (open[other] > 0.0) {
                let at = row.rect;
                faults.push(format!(
                    "{} ({:.0} x {:.0} at {:.0}, {:.0}): a ring of {:.0} points at one of {axis} of the window and none at the other: {}",
                    row.card,
                    at.w,
                    at.h,
                    at.x,
                    at.y,
                    open[one].max(open[other]),
                    row.line_of()
                ));
            }
        }
    }
    faults
}

fn card(name: &str, ring: [f32; 4]) -> Edges {
    Edges {
        card: name.to_string(),
        rect: Rect::new(0.0, 0.0, 100.0, 100.0),
        ring,
        to_window: ring.map(|ring| ring > 0.0),
        corners: [0.0; 4],
        line: [0.0; 4],
        shade: 0,
        owed: [0.0; 4],
    }
}

#[test]
fn the_lint_fails_on_a_ring_at_the_foot_and_the_right_with_none_at_the_top_and_the_left_and_passes_on_the_same_ring_all_round() {
    let today = card("pane 1", [0.0, 12.0, 12.0, 0.0]);
    assert_eq!(one_sided(&[today]).len(), 2, "a ring at the right and the foot with none at the left and the top is two faults");
    assert!(one_sided(&[card("pane 1", [12.0, 12.0, 12.0, 12.0])]).is_empty(), "the same ring on every side is one surface that floats");
    assert!(one_sided(&[card("pane 1", [0.0; 4])]).is_empty(), "no ring on any side is one surface that goes on to the edges");
    assert!(one_sided(&[card("float-2", [0.0, 12.0, 12.0, 0.0])]).is_empty(), "a float is wanted to have a ring on some sides and not on others");
    let mut beside_a_list = card("pane 1", [0.0, 0.0, 0.0, 12.0]);
    beside_a_list.owed = [0.0, 0.0, 0.0, 12.0];
    assert!(one_sided(&[beside_a_list]).is_empty(), "the 12 points beside a list are the list's ground, not a ring");
    let mut under_the_bar = card("files", [44.0, 0.0, 0.0, 0.0]);
    under_the_bar.owed = [44.0, 0.0, 0.0, 0.0];
    assert!(one_sided(&[under_the_bar]).is_empty(), "the bar's band above a card is the window's, not a ring");
}

/// The sizes the scenes of the Glass are read at: his picture's and a wide window's.
const SIZES: [(f32, f32); 2] = [(1024.0, 660.0), (1440.0, 900.0)];

#[gpui_kit::test]
fn in_the_glass_no_card_has_a_ring_of_ground_at_one_side_of_the_window_and_none_at_the_opposite_side(cx: &mut TestAppContext) {
    if !crate::theme::glass_supported() {
        return;
    }
    let mut faults = Vec::new();
    for size in SIZES {
        for light in [false, true] {
            for scene in SCENES {
                let (_guard, handle, view) = open_scene(cx, *scene, InterfaceStyle::Glass, light, size);
                let rows = measure(cx, handle, &view, size);
                assert!(!rows.is_empty(), "{}: no card was read", scene.name);
                for fault in one_sided(&rows) {
                    faults.push(format!("{} {}x{} {}: {fault}", scene.name, size.0, size.1, if light { "Light" } else { "Dark" }));
                }
                cx.update_window(handle, |_, window, _| window.remove_window()).ok();
            }
        }
    }
    assert!(faults.is_empty(), "a card has a ring of ground at one side of the window and none at the other:\n{}", faults.join("\n"));
}

/// Where the first card of a window stands, read from the layout: in the Glass it goes on to the window's right edge and foot, to its left edge where no list stands, and to its
/// top where the list is put away; in Classic it keeps the ground of `INSET` on every side that it always had.
#[gpui_kit::test]
fn the_glass_card_goes_on_to_the_windows_edges_and_classics_keeps_its_ground(cx: &mut TestAppContext) {
    let size = (1024.0, 660.0);
    for (look, style) in LOOKS {
        let glass = style == InterfaceStyle::Glass;
        if glass && !crate::theme::glass_supported() {
            continue;
        }
        for scene in SCENES.iter().filter(|scene| scene.panes == Panes::One && !scene.sessions && scene.files.is_none() && !scene.float) {
            let (_guard, handle, view) = open_scene(cx, *scene, style, false, size);
            let (rect, edges, top) = cx.update(|cx| {
                let ws = view.read(cx);
                (ws.layout.panes[0].1, ws.list_edges(size.0), ws.cards_top(size.0))
            });
            let beside = |list: f32| if list > 0.0 || !glass { INSET } else { 0.0 };
            let (left, right) = (edges.left + beside(edges.left), edges.right + beside(edges.right));
            let (want_x, want_right) = (left, size.0 - right);
            let (want_bottom, want_top) = (if glass { size.1 } else { size.1 - INSET }, if scene.list == List::Away && !glass { INSET } else { top });
            let what = format!("{look}, {}", scene.name);
            assert!((rect.x - want_x).abs() <= SAME, "{what}: the card begins at x={} and should at {want_x}", rect.x);
            assert!((rect.right() - want_right).abs() <= SAME, "{what}: the card ends at x={} and should at {want_right}", rect.right());
            assert!((rect.bottom() - want_bottom).abs() <= SAME, "{what}: the card ends at y={} and should at {want_bottom}", rect.bottom());
            assert!((rect.y - want_top).abs() <= SAME, "{what}: the card begins at y={} and should at {want_top}", rect.y);
            if glass && scene.list == List::Away {
                assert!(rect.y.abs() <= SAME, "{what}: with the list put away the card is the whole window and begins at its top, at y={}", rect.y);
            }
            cx.update_window(handle, |_, window, _| window.remove_window()).ok();
        }
    }
}

/// The panels: in the Glass a panel and the panes beside it touch (the panel's line is the one between them) and the panel goes on to the window's edge; in Classic there is the
/// gap of `GAP` between them and the ground of `INSET` round them, as there always was. Two panes of a tab keep the gap between them in both looks.
#[gpui_kit::test]
fn in_the_glass_a_panel_lies_against_the_panes_and_two_panes_keep_their_gap(cx: &mut TestAppContext) {
    let size = (1440.0, 900.0);
    for (look, style) in LOOKS {
        let glass = style == InterfaceStyle::Glass;
        if glass && !crate::theme::glass_supported() {
            continue;
        }
        let between = if glass { 0.0 } else { GAP };
        for scene in SCENES.iter().filter(|scene| scene.files.is_some() || scene.sessions) {
            let (_guard, handle, view) = open_scene(cx, *scene, style, false, size);
            let (room, panes, edges) = cx.update(|cx| {
                let ws = view.read(cx);
                (ws.card_room(size), ws.layout.panes.clone(), ws.list_edges(size.0))
            });
            let what = format!("{look}, {}", scene.name);
            let rect = panes[0].1;
            if let Some(files) = room.files {
                assert!((files.x - rect.right() - between).abs() <= SAME, "{what}: the panes end at {} and the panel begins at {}: the gap should be {between}", rect.right(), files.x);
                let edge = size.0 - edges.right - if glass && edges.right <= 0.0 { 0.0 } else { INSET };
                assert!((files.right() - edge).abs() <= SAME, "{what}: the panel ends at {} and should at {edge}", files.right());
                assert!((files.bottom() - if glass { size.1 } else { size.1 - INSET }).abs() <= SAME, "{what}: the panel's foot is at {}", files.bottom());
            }
            if let Some(sessions) = room.sessions {
                assert!((rect.x - sessions.right() - between).abs() <= SAME, "{what}: the panel ends at {} and the panes begin at {}: the gap should be {between}", sessions.right(), rect.x);
            }
            cx.update_window(handle, |_, window, _| window.remove_window()).ok();
        }
        for name in ["two panes side by side, list at left", "two panes stacked, list at left"] {
            let scene = SCENES.iter().find(|scene| scene.name == name).expect("the scene is in the table");
            let (_guard, handle, view) = open_scene(cx, *scene, style, false, size);
            let panes = cx.update(|cx| view.read(cx).layout.panes.clone());
            let (first, second) = (panes[0].1, panes[1].1);
            let gap = if scene.panes == Panes::Beside { second.x - first.right() } else { second.y - first.bottom() };
            assert!((gap - GAP).abs() <= SAME, "{look}, {name}: the gap between the two panes is {gap} and should stay {GAP}");
            cx.update_window(handle, |_, window, _| window.remove_window()).ok();
        }
    }
}

/// What the Glass draws at the card's sides and corners (one hairline, no ring, no round corner at the window's edge), read from the quads of the frame: with the list at the
/// left the card has ONE line, at its left, where the list's ground ends, and its corners are square; the row of its head above it has the same line down its side.
#[gpui_kit::test]
fn in_the_glass_the_card_has_one_hairline_where_the_list_ends_and_square_corners(cx: &mut TestAppContext) {
    if !crate::theme::glass_supported() {
        return;
    }
    let size = (1024.0, 660.0);
    for light in [false, true] {
        let scene = SCENES.iter().find(|scene| scene.name == "one pane, list at left").expect("the scene is in the table");
        let (_guard, handle, view) = open_scene(cx, *scene, InterfaceStyle::Glass, light, size);
        let rows = measure(cx, handle, &view, size);
        let (pane, row) = (rows.iter().find(|row| row.card == "pane 1").expect("the card"), rows.iter().find(|row| row.card == "row 1").expect("the row of its head"));
        assert_eq!(pane.line, [0.0, 0.0, 0.0, 1.0], "the card's line is one hairline, at its left, where the list's ground ends: {}", pane.line_of());
        assert_eq!(row.line, [0.0, 0.0, 0.0, 1.0], "the row of its head has the same line down its side: {}", row.line_of());
        assert_eq!(pane.corners, [0.0; 4], "no corner of the card is round: the window's own mask is the one round corner there: {}", pane.line_of());
        assert_eq!(pane.open_rings(), [0.0; 4], "no ring of ground is left round the card: {}", pane.line_of());
        assert!(pane.shade >= 3, "the hairline can be seen: it is {} levels from the card's colour", pane.shade);
        cx.update_window(handle, |_, window, _| window.remove_window()).ok();
    }
}
