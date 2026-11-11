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
        for ix in 0..4 {
            if self.to_window[ix] && self.ring[ix] - self.owed[ix] > SAME {
                open[ix] = self.ring[ix] - self.owed[ix];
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
fn card_quad<'a>(seen: &'a Picture, rect: Rect, top: f32) -> Option<&'a gpui_kit::Quad> {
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

/// The whole table, as lines: for each size, look and light, each scene and each of its cards. Printed by the one test that is `ignore`d (`cargo test ... --ignored --nocapture
/// edges_table`), so that a change of the layout is read in numbers and not guessed.
#[gpui_kit::test]
#[ignore = "prints the table of the edges of every scene; run by hand"]
fn edges_table(cx: &mut TestAppContext) {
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
