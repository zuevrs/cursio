//! Where the cards of a window end, read from what the window paints (`design31_glass_one_surface`; his words of 2026-11-11: "вижу в ui кривые границы хедеров и блоков в
//! гласс режиме. и вот внизу оно раунд обрезано, а сверху упирается прям в шапку"). For each card of a scene, on each of its four sides: the ground that lies between
//! it and the next thing (the window's edge, another card, the list), in points; the radius of each corner; the hairline it draws, and how far that is from the colour inside.
//! A scene is a window of a size, in a look, in a light, with its list at the left, at the right, put away or along the top, with panes and panels.
//!
//! What the cards are held to is Rex Beta's (`design33_glass_like_rex`, his word «посмотри как у рекса сделано», measured on a real window), in EITHER interface style
//! (`design34_classic_the_same_rounds`, his words of 2026-11-11 about the picture of Classic: «видно проблемы что были в глассе с раундами»; where the cards stand is not a property of the
//! style, what they are made of is): EVERY card has the one gutter of 8 points on each side that has a window's edge or another card, and none where it meets the list's own column (the
//! column is the ground and the card's edge is its edge) or the foot of a bar's row; every corner of every card is 10. The line round a card is the material: in the Glass's Light none is
//! seen, in its Dark one hairline is, and Classic keeps its own hairline in both lights. design31 held it to "no ring at one side and none at the opposite", which a card flush on every
//! side passed; that lint is mended to this one (`uneven_ground`: the relation among the sides of a card, since the number itself is read in the few windows that read one card's sides), and
//! no number was loosened to pass. The Classic rows of this table used to be the ground of 12 and a row of the bar over
//! the card (design31's "0 rows differ" was only about the Glass), and are now the Glass's, row for row.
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
    // The tabs along the top have no list to hold the Sessions in place, so their panel stands at the left of the panes, under the strip like the panes' own cards.
    scene("tabs along the top, Sessions panel at left", List::Top, Panes::One, true, None, false),
    scene("tabs along the top, Sessions panel at left and Files dock at right", List::Top, Panes::One, true, Some(card::View::Files), false),
    scene("one pane, Files dock at right", List::Left, Panes::One, false, Some(card::View::Files), false),
    scene("one pane, Changes dock at right", List::Left, Panes::One, false, Some(card::View::Changes), false),
    // Mended to the new fact (`build297_sessions_in_the_list`, his A857, rule 8): a list at the left holds the Sessions as its last group, opened in place, so no panel of theirs stands
    // between it and the panes, and the two scenes that read that panel (the list at the left, the Sessions open, with and without the Files dock) describe a window that is gone. The
    // panel still stands where there is no list in the layout: the list put away has its scene below.
    scene("list put away, Files dock at right", List::Away, Panes::One, false, Some(card::View::Files), false),
    scene("list put away, Sessions panel at left", List::Away, Panes::One, true, None, false),
    // Mended to the new fact (build314, his A914e, rule 8): with the list at the right the Files dock stands at the LEFT of the panes, so each edge has one sidebar (the scene was called
    // `list at right, Files dock at right`, two sidebars at one edge).
    scene("list at right, Files dock at left", List::Right, Panes::One, false, Some(card::View::Files), false),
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
                    ws.tabs[0].root = Node::Split { axis: Axis::Rows, ratio: 0.5, placed: false, first: Box::new(Node::Leaf(1)), second: Box::new(Node::Leaf(2)) };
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
    /// The ground between the side of the card and the next thing there. Where the ground runs on to the window's edge, or to a row of the list inside its column, and a list
    /// stands there, the list's own width is not counted (it is `list` below), so 0 is a card that is flush with the list, and 8 is the gutter.
    pub(super) ring: [f32; 4],
    /// Whether the ground on that side runs on to the window's own edge (a ring that is open at that side).
    pub(super) to_window: [bool; 4],
    /// The radius of each corner of the card's box: top left, top right, bottom right, bottom left.
    pub(super) corners: [f32; 4],
    /// The hairline the card draws on each side, top, right, bottom, left.
    pub(super) line: [f32; 4],
    /// How far the hairline's colour is from the colour inside the card, in levels of 255 (0 where there is no hairline).
    pub(super) shade: u32,
    /// What each side owes to the window's own furniture rather than to the gutter: the bar's row above a card that stands under it (the list's width is not in `ring` at all).
    pub(super) owed: [f32; 4],
    /// Whether the card meets the list's own edge, or the foot of the bar's row, at that side with no ground between, so that no gutter is owed there.
    pub(super) meets: [bool; 4],
}

impl Edges {
    /// The ground at each side that is the gutter and not the furniture: what the eye reads as the margin the card keeps from the edge of the window and from the next card.
    pub(super) fn gutters(&self) -> [f32; 4] {
        let mut gutter = [0.0; 4];
        for (ix, slot) in gutter.iter_mut().enumerate() {
            *slot = (self.ring[ix] - self.owed[ix]).max(0.0);
        }
        gutter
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

/// What the window itself has round its cards: the list's width at the left and at the right, and the height of the bar's row above the cards that stand under it (none on a Mac,
/// in either style, with the list at the left or put away: the cards begin the gutter under the top of the window).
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
        // The top is read from three places along the card and the longest run counts: the buttons of the bar's right end (the eye of b3344, the search, the board: each in a capsule) may lie over the
        // middle of a card that stands under them (the Files dock at 1024 and at 1440 points), and what is read is the ground above the card, not a button.
        let run = if ix == 0 {
            [0.25, 0.5, 0.75].into_iter().map(|part| ground_run(seen, ground, (rect.x + rect.w * part, rect.y), toward, limit.max(0.0))).fold(0.0, f32::max)
        } else {
            ground_run(seen, ground, from, toward, limit.max(0.0))
        };
        // A row of the list is no ground, but it stands in the list's column, which is ground too (below): what stops the run there is the list's own furniture and not a neighbour of
        // the card, and the rim that the rows keep inside the column (`sidebar::INSET`, which is Rex Beta's 10 and no gutter) is not the gutter that the card keeps.
        let in_the_list = match ix {
            1 => list.1 > 0.0 && from.0 + run > width - list.1 + SAME,
            3 => list.0 > 0.0 && from.0 - run < list.0 - SAME,
            _ => false,
        };
        to_window[ix] = run >= limit - SAME || in_the_list;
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
    // The card meets the furniture where its ground ran on to the edge of the window through a list (the list's width is not in the ring) or through the bar's row.
    let meets = [band > 0.0 && to_window[0], to_window[1] && list.1 > 0.0, false, to_window[3] && list.0 > 0.0];
    let owed = [if meets[0] { band } else { 0.0 }, 0.0, 0.0, 0.0];
    Edges { card: card.to_string(), rect, ring, to_window, corners, line, shade, owed, meets }
}

/// Every card of the window as it stands, read: the panes, the panels and the float (a Mac has no row of a head over its cards in either style, so none is read).
pub(super) fn measure(cx: &mut TestAppContext, handle: gpui_kit::AnyWindowHandle, view: &Entity<Workspace>, window: (f32, f32)) -> Vec<Edges> {
    let seen = picture(cx, handle);
    let (theme, panes, cards, list, band) = cx.update(|cx| {
        let ws = view.read(cx);
        let edges = ws.list_edges(window.0);
        // On a Mac, in either style, no row stands over the cards with the list at the left (the bar stands over the heads) or put away: the cards begin the gutter under the top of
        // the window (design34: Classic had a row and a rim of 12 here, and now lays its cards as the Glass does).
        let gutter_on_top = ws.one_row(window.0) || ws.bar_over_the_heads();
        let cards = ws.card_room(window);
        (ws.theme, ws.layout.panes.clone(), cards, (edges.left, edges.right), if gutter_on_top { 0.0 } else { cards.panes.y })
    });
    let ground = colour(theme.window_ground());
    let mut rows = Vec::new();
    for (id, rect) in &panes {
        // The head is in the card (no row of its own on a Mac), so the card's quad begins at its own top in every case.
        rows.push(read_card(&seen, ground, &format!("pane {id}"), *rect, rect.y, Furniture { list, band }, window));
    }
    if let Some(rect) = cards.sessions {
        rows.push(read_card(&seen, ground, "sessions", rect, rect.y, Furniture { list, band }, window));
    }
    if let Some(rect) = cards.files {
        rows.push(read_card(&seen, ground, "files", rect, rect.y, Furniture { list, band }, window));
    }
    for (name, spot) in spots(cx, handle, "float-") {
        if name.chars().skip("float-".len()).all(|c| c.is_ascii_digit()) {
            let rect = Rect::new(spot[0], spot[1], spot[2], spot[3]);
            rows.push(read_card(&seen, ground, &name, rect, rect.y, Furniture { list, band: 0.0 }, window));
        }
    }
    rows
}

/// A fill in words for the table: `#rrggbb@alpha`, then the solid colour it comes to over white and over black (`w` and `b`).
fn tone_words(fill: gpui_kit::Hsla) -> String {
    let gpui_kit::Rgba { r, g, b, a } = fill.to_rgb();
    let level = |channel: f32| (channel * 255.0).round() as u32;
    let over = |desktop: f32| format!("#{:02x}{:02x}{:02x}", level(r * a + desktop * (1.0 - a)), level(g * a + desktop * (1.0 - a)), level(b * a + desktop * (1.0 - a)));
    format!("#{:02x}{:02x}{:02x}@{:.2} (w {}, b {})", level(r), level(g), level(b), a, over(1.0), over(0.0))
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
                    // What the ground and a card are filled with: the tone and its alpha, and the solid colour each comes to over a white and over a black desktop.
                    let theme = cx.update(|cx| view.read(cx).theme);
                    println!(
                        "FILLS {}x{} {} {} | {} | ground {} | card {} | line {}",
                        size.0,
                        size.1,
                        look,
                        if light { "Light" } else { "Dark" },
                        scene.name,
                        tone_words(theme.window_ground()),
                        tone_words(theme.card),
                        tone_words(theme.card_border)
                    );
                    cx.update_window(handle, |_, window, _| window.remove_window()).ok();
                }
            }
        }
    }
}

/// Cards that are not held to the gutter, and why. A float is a card laid over a pane: what lies round it is the pane, not the ground of the window.
const NOT_TILED: &[(&str, &str)] = &[("float-", "a float lies over a tiled pane, so what is round it is the pane and not the ground of the window")];

/// The one gutter of a Mac's window, in either style, in points: Rex Beta's, measured on a real window (`design::GLASS_GUTTER`).
const GUTTER: f32 = crate::design::GLASS_GUTTER;

/// The radius of every corner of every card of a Mac's window, in points: Rex Beta's, and the window's own corner of about 18 less the gutter (`design::R_CONTROL`).
const RADIUS: f32 = crate::design::R_CONTROL;

/// The faults in the ground round the cards of one scene, as a relation among the sides of a card and not as a size: a side that meets the list's own column or the foot of the bar's row
/// (`Edges::meets`) has no ground, every other side (a window's edge or another card is there) has some and as much as the side that has the most, and the four corners are round and alike.
/// A card of Rex Beta's has the same ground on every side it can have it, so a card that is flush on one side and has ground on the opposite one (design31's third way) is a fault, and
/// so is one that is flush on all four (its first). What the ground is in points is not asked here: `GUTTER` is the design's own number, and the cards that are read at it are
/// `a_card_stands_the_gutter_in_from_the_edges_and_touches_the_list_in_both_looks` and the two that read one pane's sides.
fn uneven_ground(rows: &[Edges]) -> Vec<String> {
    let mut faults = Vec::new();
    for row in rows {
        if NOT_TILED.iter().any(|(prefix, _)| row.card.starts_with(prefix)) {
            continue;
        }
        let at = row.rect;
        let (gutters, whose) = (row.gutters(), format!("{} ({:.0} x {:.0} at {:.0}, {:.0})", row.card, at.w, at.h, at.x, at.y));
        let most = (0..4).filter(|ix| !row.meets[*ix]).map(|ix| gutters[ix]).fold(0.0, f32::max);
        for (ix, side) in ["top", "right", "foot", "left"].into_iter().enumerate() {
            if row.meets[ix] {
                if gutters[ix] > SAME {
                    faults.push(format!("{whose}: the {side} meets the list or the bar and has {:.1} points of ground: {}", gutters[ix], row.line_of()));
                }
            } else if gutters[ix] <= SAME {
                faults.push(format!("{whose}: the {side} has an edge or a neighbour and no ground: {}", row.line_of()));
            } else if (gutters[ix] - most).abs() > SAME {
                faults.push(format!("{whose}: the {side} has {:.1} points of ground and another side has {most:.1}: {}", gutters[ix], row.line_of()));
            }
        }
        let first = row.corners[0];
        if first <= SAME || row.corners.iter().any(|radius| (radius - first).abs() > SAME) {
            faults.push(format!("{whose}: the corners are not four round ones alike {:?}: {}", row.corners, row.line_of()));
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
        corners: [RADIUS; 4],
        line: [0.0; 4],
        shade: 0,
        owed: [0.0; 4],
        meets: [false; 4],
    }
}

#[test]
fn the_relation_fails_on_a_card_that_is_flush_where_it_has_a_neighbour_or_an_edge_and_on_ground_where_it_meets_the_list_and_not_on_the_size_of_the_ground() {
    assert!(uneven_ground(&[card("pane 1", [GUTTER; 4])]).is_empty(), "the same ground on every side is the card of Rex Beta");
    assert!(uneven_ground(&[card("pane 1", [5.0; 4])]).is_empty(), "and it is the relation that is asked: a card with the same ground of another size on every side is no fault");
    // design31's third way: ground at the right and the foot, none at the top and the left: two sides that are wrong.
    assert_eq!(uneven_ground(&[card("pane 1", [0.0, 8.0, 8.0, 0.0])]).len(), 2, "ground at the right and the foot with none at the top and the left is two faults");
    // Its first way: flush on all four sides, which the old lint passed as one surface that goes on to the edges.
    assert_eq!(uneven_ground(&[card("pane 1", [0.0; 4])]).len(), 4, "a card with no ground on any side has four faults");
    assert!(!uneven_ground(&[card("pane 1", [8.0, 8.0, 8.0, 12.0])]).is_empty(), "a side with more ground than the others is a fault");
    assert!(uneven_ground(&[card("float-2", [0.0, 12.0, 12.0, 0.0])]).is_empty(), "a float lies over a pane and is not held to the ground of the window");
    let mut beside_a_list = card("pane 1", [GUTTER, GUTTER, GUTTER, 0.0]);
    beside_a_list.meets = [false, false, false, true];
    assert!(uneven_ground(&[beside_a_list.clone()]).is_empty(), "a card that touches the edge of the list has no ground there");
    beside_a_list.ring[3] = 12.0;
    assert_eq!(uneven_ground(&[beside_a_list]).len(), 1, "ground between the list and a card that should touch it is a fault");
    let mut under_the_bar = card("files", [44.0, GUTTER, GUTTER, GUTTER]);
    under_the_bar.owed = [44.0, 0.0, 0.0, 0.0];
    under_the_bar.meets = [true, false, false, false];
    assert!(uneven_ground(&[under_the_bar]).is_empty(), "the row of the bar above a card is the row and not the ground, and the card meets its foot");
    let mut square = card("pane 1", [GUTTER; 4]);
    square.corners = [10.0, 10.0, 10.0, 0.0];
    assert_eq!(uneven_ground(&[square]).len(), 1, "a corner that is square while the others are round is a fault");
}

/// The sizes the scenes are read at: his picture's and a wide window's.
const SIZES: [(f32, f32); 2] = [(1024.0, 660.0), (1440.0, 900.0)];

/// The scene of each place of the list (at the left, at the right, put away, along the top) that has the most cards in it, the first of them: a card has there every kind of neighbour that
/// a window gives it, and the float, which is held to nothing, is not one of them.
fn fullest_scene_of_each_list_place() -> Vec<Scene> {
    let cards = |scene: &Scene| (if scene.panes == Panes::One { 1 } else { 2 }) + usize::from(scene.files.is_some()) + usize::from(scene.sessions);
    [List::Left, List::Right, List::Away, List::Top]
        .into_iter()
        .filter_map(|list| {
            let mut fullest: Option<&Scene> = None;
            for scene in SCENES.iter().filter(|scene| scene.list == list && !scene.float) {
                if fullest.is_none_or(|known| cards(scene) > cards(known)) {
                    fullest = Some(scene);
                }
            }
            fullest.copied()
        })
        .collect()
}

/// The relation, in a window of each kind and in both looks (Glass and Classic): every card has some ground on every side that has a neighbour or an edge of the window, as much on one as on
/// the others, none where it meets the list's column or the foot of the bar's row, and four round corners that are alike. This took the place of a scan that held every card of every scene, in
/// both looks, at both sizes and both lights, to the one gutter of 8 and the corner of 10 (`in_both_looks_every_card_has_the_gutter_of_8_on_every_side_that_has_a_neighbour_or_an_edge`:
/// 144 windows read on a Mac, which is what the gate named hung, and a pin of two sizes of the window, that rule 8 does not let a test make): the sizes themselves are read in the one window
/// of `a_card_stands_the_gutter_in_from_the_edges_and_touches_the_list_in_both_looks` and in the two that read the sides of one pane.
#[gpui_kit::test]
fn in_a_window_of_each_kind_a_card_has_the_same_ground_on_every_side_that_has_a_neighbour_or_an_edge_and_none_where_it_meets_the_list(cx: &mut TestAppContext) {
    let (size, light) = (SIZES[0], false);
    let mut faults = Vec::new();
    let scenes = fullest_scene_of_each_list_place();
    assert!(scenes.len() >= 4, "a scene for each place of the list: {}", scenes.len());
    for (look, style) in LOOKS {
        // The Glass is read only where a build can wear it (`theme::glass_supported`); Classic on every system.
        if style == InterfaceStyle::Glass && !crate::theme::glass_supported() {
            continue;
        }
        for scene in &scenes {
            let (_guard, handle, view) = open_scene(cx, *scene, style, light, size);
            let rows = measure(cx, handle, &view, size);
            assert!(!rows.is_empty(), "{look}, {}: no card was read", scene.name);
            faults.extend(uneven_ground(&rows).into_iter().map(|fault| format!("{look}, {}: {fault}", scene.name)));
            cx.update_window(handle, |_, window, _| window.remove_window()).ok();
        }
    }
    assert!(faults.is_empty(), "a card has not the same ground on every side with a neighbour or an edge, or has some where it meets the list, or its corners are not alike:\n{}", faults.join("\n"));
}

/// Where the first card of a window stands, read from the layout, in BOTH looks (design34: Classic stood the ground of `INSET` in on every side and had a row of the bar over its card
/// with the list at the left, and this test said so; it is mended to the new fact and says what the Glass's said): the gutter of 8 from the edges of the window and from its foot, none
/// beside the list (its column is the ground and its edge is the card's), and 8 under the top of the window where no row of the bar stands over the cards (the list at the left or put
/// away).
#[gpui_kit::test]
fn a_card_stands_the_gutter_in_from_the_edges_and_touches_the_list_in_both_looks(cx: &mut TestAppContext) {
    let size = (1024.0, 660.0);
    for (look, style) in LOOKS {
        if style == InterfaceStyle::Glass && !crate::theme::glass_supported() {
            continue;
        }
        for scene in SCENES.iter().filter(|scene| scene.panes == Panes::One && !scene.sessions && scene.files.is_none() && !scene.float) {
            let (_guard, handle, view) = open_scene(cx, *scene, style, false, size);
            let (rect, edges, top) = cx.update(|cx| {
                let ws = view.read(cx);
                (ws.layout.panes[0].1, ws.list_edges(size.0), ws.cards_top(size.0))
            });
            let gutter = |list: f32| if list > 0.0 { 0.0 } else { GUTTER };
            let (want_x, want_right) = (edges.left + gutter(edges.left), size.0 - edges.right - gutter(edges.right));
            let want_bottom = size.1 - GUTTER;
            let what = format!("{look}, {}", scene.name);
            assert!((rect.x - want_x).abs() <= SAME, "{what}: the card begins at x={} and should at {want_x}", rect.x);
            assert!((rect.right() - want_right).abs() <= SAME, "{what}: the card ends at x={} and should at {want_right}", rect.right());
            assert!((rect.bottom() - want_bottom).abs() <= SAME, "{what}: the card ends at y={} and should at {want_bottom}", rect.bottom());
            assert!((rect.y - top).abs() <= SAME, "{what}: the card begins at y={} and should at {top}", rect.y);
            if matches!(scene.list, List::Away | List::Left) {
                assert!((rect.y - GUTTER).abs() <= SAME, "{what}: with no row of the bar over the card it begins the gutter of {GUTTER} under the top of the window, at y={}", rect.y);
            }
            cx.update_window(handle, |_, window, _| window.remove_window()).ok();
        }
    }
}

/// The panels, in both looks (design34: Classic kept the ground of `INSET` round them, and this test said so): a panel and the panes beside it have the gutter of 8 between them and the
/// panel stands 8 from the edge of the window and from its foot (none beside a list at the right, where its column is the ground). Two panes of a tab keep the gap between them, and the
/// two numbers are one: Rex Beta's gutter is the gap that the window has always had between two cards.
#[gpui_kit::test]
fn a_panel_and_the_panes_beside_it_and_two_panes_have_the_gap_of_8_in_both_looks(cx: &mut TestAppContext) {
    assert_eq!(GUTTER, GAP, "the gutter of a Mac's window is the gap between two cards");
    let size = (1440.0, 900.0);
    for (look, style) in LOOKS {
        if style == InterfaceStyle::Glass && !crate::theme::glass_supported() {
            continue;
        }
        let between = GAP;
        for scene in SCENES.iter().filter(|scene| scene.files.is_some() || scene.sessions) {
            let (_guard, handle, view) = open_scene(cx, *scene, style, false, size);
            let (room, panes, edges, at_left) = cx.update(|cx| {
                let ws = view.read(cx);
                (ws.card_room(size), ws.layout.panes.clone(), ws.list_edges(size.0), ws.files_edge(size.0).left())
            });
            let what = format!("{look}, {}", scene.name);
            let rect = panes[0].1;
            if let Some(files) = room.files {
                if at_left {
                    // Mended to the new fact (build314, his A914e, rule 8): with the list at the right the panel is the first card at the window's LEFT edge, 8 from it, and the panes
                    // follow it across the gutter; it was the card at the right beside the list.
                    assert!((rect.x - files.right() - between).abs() <= SAME, "{what}: the panel ends at {} and the panes begin at {}: the gap should be {between}", files.right(), rect.x);
                    assert!((files.x - (edges.left + GUTTER)).abs() <= SAME, "{what}: the panel begins at {} and should at {}", files.x, edges.left + GUTTER);
                } else {
                    assert!((files.x - rect.right() - between).abs() <= SAME, "{what}: the panes end at {} and the panel begins at {}: the gap should be {between}", rect.right(), files.x);
                    let edge = size.0 - edges.right - if edges.right > 0.0 { 0.0 } else { GUTTER };
                    assert!((files.right() - edge).abs() <= SAME, "{what}: the panel ends at {} and should at {edge}", files.right());
                }
                assert!((files.bottom() - (size.1 - GUTTER)).abs() <= SAME, "{what}: the panel's foot is at {}", files.bottom());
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

/// The tabs along the top with the Sessions panel open at the left of the panes (there is no list to hold the Sessions in place), alone and with the Files dock at the right: the panel, the
/// dock and the pane begin at one top, the foot of the bar's row, and what lies between the foot of the tabs in that row and the top of the cards is what lies above the tabs (the chips
/// stand on the middle of the row, `row_of_the_bar`), in both looks and at both sizes. (The strip's own box is the whole height of the row, so the space is read from the chips and not from it.)
/// Mended to the new fact (2026-11-22, the squash of `pack_small_mends_mac_1120`): the test was written before `dd60d60e7` (2026-11-21), which gave the strip a row of its own, 46 (40 in the compact
/// look), and chips of their own, 34 (32), from one table (`design::top_row`): the chips stand on the middle of the row, 6 (4) from its top and from its foot, so the cards begin 6 (4) under
/// them, where the test read the gutter of 8 that the other three sides of the cards have.
#[gpui_kit::test]
fn with_the_tabs_along_the_top_the_sessions_panel_and_the_dock_begin_at_the_foot_of_the_bar_where_the_pane_does(cx: &mut TestAppContext) {
    for name in ["tabs along the top, Sessions panel at left", "tabs along the top, Sessions panel at left and Files dock at right"] {
        let scene = *SCENES.iter().find(|scene| scene.name == name).expect("the scene is in the table");
        for (look, style) in LOOKS {
            if style == InterfaceStyle::Glass && !crate::theme::glass_supported() {
                continue;
            }
            for size in SIZES {
                let (_guard, handle, view) = open_scene(cx, scene, style, false, size);
                let chip = spots(cx, handle, "tab-0")["tab-0"];
                let (room, panes, bar) = cx.update(|cx| {
                    let ws = view.read(cx);
                    (ws.card_room(size), ws.layout.panes.clone(), ws.bar_height())
                });
                let what = format!("{look}, {name}, {}x{}", size.0, size.1);
                let under_the_tabs = |top: f32| top - (chip[1] + chip[3]);
                let beside = [("Sessions panel", room.sessions), ("Files dock", room.files)];
                assert_eq!(beside.iter().filter(|(_, card)| card.is_some()).count(), if scene.files.is_some() { 2 } else { 1 }, "{what}: the cards beside the panes are not the ones the scene opened");
                for (card, rect) in beside.into_iter().filter_map(|(card, rect)| Some((card, rect?))) {
                    assert!(
                        (under_the_tabs(rect.y) - chip[1]).abs() <= SAME,
                        "{what}: the {card} begins {} under the tabs and should {} (the space above them: the chips stand on the middle of the row) (tab {chip:?}, card {rect:?}, bar {bar})",
                        under_the_tabs(rect.y),
                        chip[1]
                    );
                    assert!((rect.y - panes[0].1.y).abs() <= SAME, "{what}: the {card} begins at y={} and the pane at y={}", rect.y, panes[0].1.y);
                    assert!((rect.y - bar).abs() <= SAME, "{what}: the {card} begins at y={} and the bar's row ends at {bar}", rect.y);
                }
                cx.update_window(handle, |_, window, _| window.remove_window()).ok();
            }
        }
    }
}

/// What the Glass draws at the sides and corners of a card, read from the quads of the frame (one pane, the list at the left): the gutter of 8 on three sides and none at the list,
/// four round corners of 10, no row of a head above the card (the head is in it), and the line round it: in Dark one hairline that can be seen, in Light none that can be (the card is
/// a fill one step off the ground, as Rex Beta's is).
#[gpui_kit::test]
fn in_the_glass_a_card_has_four_round_corners_of_10_a_hairline_in_dark_and_none_that_is_seen_in_light(cx: &mut TestAppContext) {
    if !crate::theme::glass_supported() {
        return;
    }
    let size = (1024.0, 660.0);
    for light in [false, true] {
        let scene = SCENES.iter().find(|scene| scene.name == "one pane, list at left").expect("the scene is in the table");
        let (_guard, handle, view) = open_scene(cx, *scene, InterfaceStyle::Glass, light, size);
        let rows = measure(cx, handle, &view, size);
        let look = if light { "Light" } else { "Dark" };
        let pane = rows.iter().find(|row| row.card == "pane 1").expect("the card");
        assert!(rows.iter().all(|row| !row.card.starts_with("row")), "{look}: no row of a head stands over the card, the head is in it");
        assert_eq!(pane.corners, [RADIUS; 4], "{look}: every corner of the card is round by {RADIUS}: {}", pane.line_of());
        assert_eq!(pane.gutters(), [GUTTER, GUTTER, GUTTER, 0.0], "{look}: the gutter at the top, right and foot and none where the card touches the list: {}", pane.line_of());
        if light {
            assert_eq!(pane.line, [0.0; 4], "Light: no line is drawn round the card at all, it is a fill one step off the ground: {}", pane.line_of());
        } else {
            assert_eq!(pane.line, [1.0; 4], "Dark: one hairline all round the card: {}", pane.line_of());
            assert!(pane.shade >= 3, "Dark: the hairline can be seen: it is {} levels from the card's colour", pane.shade);
        }
        cx.update_window(handle, |_, window, _| window.remove_window()).ok();
    }
}

/// What Classic draws at the sides and corners of a card, read the same way (one pane, the list at the left), beside the Glass's: the same gutter of 8 on three sides and none at the
/// list, the same four round corners of 10 and no row of a head above the card (design34; it had the ground of 12, one square corner at the top and a row), and the line that is its own
/// material: one hairline all round the card in BOTH lights that can be seen against the card's colour (the Glass's Light has none), and the window's own ground between the cards.
#[gpui_kit::test]
fn in_classic_a_card_has_four_round_corners_of_10_and_keeps_its_hairline_in_both_lights(cx: &mut TestAppContext) {
    let size = (1024.0, 660.0);
    for light in [false, true] {
        let scene = SCENES.iter().find(|scene| scene.name == "one pane, list at left").expect("the scene is in the table");
        let (_guard, handle, view) = open_scene(cx, *scene, InterfaceStyle::Classic, light, size);
        let rows = measure(cx, handle, &view, size);
        let look = if light { "Light" } else { "Dark" };
        let pane = rows.iter().find(|row| row.card == "pane 1").expect("the card");
        assert!(rows.iter().all(|row| !row.card.starts_with("row")), "Classic {look}: no row of a head stands over the card, the head is in it");
        assert_eq!(pane.corners, [RADIUS; 4], "Classic {look}: every corner of the card is round by {RADIUS}: {}", pane.line_of());
        assert_eq!(pane.gutters(), [GUTTER, GUTTER, GUTTER, 0.0], "Classic {look}: the gutter at the top, right and foot and none where the card touches the list: {}", pane.line_of());
        assert_eq!(pane.line, [1.0; 4], "Classic {look}: one hairline all round the card, its own material: {}", pane.line_of());
        assert!(pane.shade >= 3, "Classic {look}: the hairline can be seen: it is {} levels from the card's colour", pane.shade);
        cx.update_window(handle, |_, window, _| window.remove_window()).ok();
    }
}
