//! The card of the helpers is the OPEN STATE of the tab `Agents N` (the one box, design H1, way A). It stands ON the strip with no gap, as wide as the strip and the field,
//! in the field's own ground, round at its top with the 14 points of a panel and square where it meets the strip, with a line of one point (the field's own edge) along its
//! top and its two sides, which keeps one point at the top of the box for itself as the strip's does (so the card is 73, 105 and 125 high where its head and rows are 72, 104
//! and 124); while it is open the strip under it has no top line and no round corners, so that card, strip and field are one block. Shut, the
//! card leaves one tab, `Agents N`, whose number is every helper that was started (the done ones too) and whose dot is the state of the one that most wants a look. A
//! helper's new question still opens the card by itself, and a press beside it shuts it. Read at 900 points (the Thread's column is 780 wide there and starts at 60: the 68 of the
//! design's picture is the same column in a pane that stands 8 points in from the window's edge) from the boxes that the window names and the quads that it painted (the test
//! platform draws no picture). No agent runs: the window is told the panes by hand.

use super::composer_and_bar::frames_of;
use super::edit_and_revert::{click_named, Boxes};
use super::files_strip_docked::STRIP;
use super::foot_ask_opens::{asking, listen, say, size_to, working};
use super::foot_height::frames_with_card;
use super::*;
use crate::chat_ui::foot_chips::dot_ink;
use crate::chat_ui::foot_row::Dot;
use crate::family::Kin;
use crate::rail::Look;

const AGENTS: &str = "chat-foot-chip-agents";
const SHORT: [&str; 3] = ["Allow once", "Always allow", "Reject"];
/// Where the Thread's column starts in a window of 900 points: the column is 780 wide and stands in the middle.
const COLUMN_X: f32 = 60.0;

/// A helper that is over and well.
fn done(pane: u32, name: &str) -> Kin {
    Kin { pane, name: name.into(), look: Look::Done, said: Some("Settings page written".into()), offers: None, how: None, mark: None, held: None }
}

/// A helper that failed.
fn failed(pane: u32, name: &str) -> Kin {
    Kin { pane, name: name.into(), look: Look::Error, said: Some("Build failed: missing semicolon".into()), offers: None, how: None, mark: None, held: None }
}

/// One quad of the last frame, in points: its box, the radius of its top corners and of its bottom ones, its fill where it is one colour, and its line (top, right, bottom,
/// left) with its colour.
pub(super) struct Painted {
    pub(super) at: (f32, f32, f32, f32),
    pub(super) top: f32,
    pub(super) bottom: f32,
    pub(super) fill: Option<gpui_kit::Rgba>,
    pub(super) line: [f32; 4],
    pub(super) line_ink: gpui_kit::Rgba,
}

pub(super) fn painted(window: &Window) -> Vec<Painted> {
    let scale = window.scale_factor();
    let points = |at: gpui_kit::ScaledPixels| f64::from(at) as f32 / scale;
    window
        .painted_quads()
        .into_iter()
        .map(|quad| {
            let (radii, bounds, widths) = (quad.corner_radii, quad.bounds, quad.border_widths);
            Painted {
                at: (points(bounds.origin.x), points(bounds.origin.y), points(bounds.size.width), points(bounds.size.height)),
                top: points(radii.top_left).max(points(radii.top_right)),
                bottom: points(radii.bottom_left).max(points(radii.bottom_right)),
                fill: quad.background.as_solid().map(|fill| fill.to_rgb()),
                line: [points(widths.top), points(widths.right), points(widths.bottom), points(widths.left)],
                line_ink: quad.border_color.to_rgb(),
            }
        })
        .collect()
}

pub(super) fn near(a: f32, b: f32) -> bool {
    (a - b).abs() <= 0.5
}

/// Whether two boxes are the same one, to half a point.
pub(super) fn same(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> bool {
    near(a.0, b.0) && near(a.1, b.1) && near(a.2, b.2) && near(a.3, b.3)
}

/// Whether two colours are the same one, to a hundredth of each part.
pub(super) fn alike(a: gpui_kit::Rgba, b: gpui_kit::Rgba) -> bool {
    (a.r - b.r).abs() <= 0.01 && (a.g - b.g).abs() <= 0.01 && (a.b - b.b).abs() <= 0.01 && (a.a - b.a).abs() <= 0.01
}

/// A colour of the design as a hex number, `#343434` and the like.
pub(super) fn hex(rgb: u32) -> gpui_kit::Rgba {
    let part = |shift: u32| ((rgb >> shift) & 0xff) as f32 / 255.0;
    gpui_kit::Rgba { r: part(16), g: part(8), b: part(0), a: 1.0 }
}

/// What the open card is in this frame, or what is wrong with it: the box with its ground, its corners and its line, standing on the strip, the strip joined to it
/// and the field under it, with the heights that the design gives (the card, and the whole stack from the top of the card to the bottom of the field). The card is its head
/// and its rows with the one point at its top that the line keeps for itself (`boxed_card`, as the strip keeps its own): 72, 104 and 124 points of them make the 73, 105 and
/// 125 of the card, and with the strip's 27 and the field's 40 the stack of the design's table, 140, 172 and 192. Mended to the new fact (A1013c): the strip is 27 high now, a line
/// of one point and a row of 26, and the stack was 145, 177 and 197 with the 28 that it was; and again with the one row of 40 (the controls' 24 and 8 over and under), where it was 44: the stack
/// was 144, 176 and 196.
fn the_card_is_one_box_with_the_strip(window: &Window, theme: Theme, boxes: &Boxes, card_high: f32, stack: f32, when: &str) {
    let (Some(&card), Some(&strip), Some(&field)) = (boxes.get("chat-foot-card"), boxes.get("chat-foot-row"), boxes.get("chat-field")) else {
        panic!("{when}: the card, the strip and the field are drawn: {:?}", names_with(boxes, "chat-f"));
    };
    assert!(near(card.0, COLUMN_X) && near(card.2, 780.0), "{when}: the card is as wide as the column, 780 points at x {COLUMN_X}: {card:?}");
    assert!(same((card.0, 0.0, card.2, 0.0), (strip.0, 0.0, strip.2, 0.0)) && same((strip.0, 0.0, strip.2, 0.0), (field.0, 0.0, field.2, 0.0)), "{when}: card, strip and field are one width: {card:?} {strip:?} {field:?}");
    assert!(near(card.1 + card.3, strip.1), "{when}: the card stands ON the strip, with no gap: card {card:?}, strip {strip:?}");
    assert!(near(strip.3, STRIP), "{when}: the strip is {STRIP} high: {strip:?}");
    assert!(near(strip.1 + strip.3, field.1), "{when}: and the strip is on the field: {strip:?} on {field:?}");
    assert!(near(card.3, card_high), "{when}: the card is {card_high} high: {card:?}");
    assert!(near(field.1 + field.3 - card.1, stack), "{when}: from the top of the card to the bottom of the field it is {stack} points: {:?}", field.1 + field.3 - card.1);
    let quads = painted(window);
    let ground = theme.field_ground().to_rgb();
    let edge = hex(0x343434);
    // The box: the field's own ground, with the corners of a panel at the top and square ones where it meets the strip.
    let Some(fill) = quads.iter().find(|quad| same(quad.at, card) && quad.fill.is_some_and(|fill| alike(fill, ground))) else {
        panic!("{when}: the card is a quad of the field's own ground: {:?}", quads.iter().filter(|quad| same(quad.at, card)).map(|quad| (quad.fill, quad.top)).collect::<Vec<_>>());
    };
    assert!(near(fill.top, crate::design::R_PANEL) && near(fill.bottom, 0.0), "{when}: round at its top ({}) and square at its foot: {} and {}", crate::design::R_PANEL, fill.top, fill.bottom);
    // Its line: one point on its top and its two sides, none under it, in the colour of the strip's own line, drawn over the box.
    let Some(ring) = quads.iter().find(|quad| same(quad.at, card) && quad.line.iter().any(|width| *width > 0.0)) else {
        panic!("{when}: the card has a line of its own");
    };
    assert!(
        near(ring.line[0], 1.0) && near(ring.line[1], 1.0) && near(ring.line[2], 0.0) && near(ring.line[3], 1.0),
        "{when}: the line is a point on the top and the two sides and none at the foot: {:?}",
        ring.line
    );
    assert!(alike(ring.line_ink, edge), "{when}: the line is #343434: {:?}", ring.line_ink);
    assert!(near(ring.top, crate::design::R_PANEL), "{when}: and it follows the round corners: {}", ring.top);
    // The strip under it is joined to it: the same ground, square at the top, a line along its two sides and none on its top.
    let Some(under) = quads.iter().find(|quad| same(quad.at, strip) && quad.fill.is_some_and(|fill| alike(fill, ground))) else {
        panic!("{when}: the strip is a quad of the field's own ground");
    };
    assert!(near(under.top, 0.0) && near(under.bottom, 0.0), "{when}: the strip has no round corners while the card stands on it: {} and {}", under.top, under.bottom);
    let Some(sides) = quads.iter().find(|quad| same(quad.at, strip) && quad.line.iter().any(|width| *width > 0.0)) else {
        panic!("{when}: the strip has its line at the sides");
    };
    assert!(near(sides.line[0], 0.0) && near(sides.line[1], 1.0) && near(sides.line[2], 0.0) && near(sides.line[3], 1.0), "{when}: the strip has no line on its top while the card is open: {:?}", sides.line);
    assert!(alike(sides.line_ink, edge) && alike(sides.line_ink, ring.line_ink), "{when}: it is the card's own line: {:?}", sides.line_ink);
}

#[gpui_kit::test]
fn the_card_of_one_helper_at_work_is_one_box_with_the_strip_and_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 900.0);
        say(&told, vec![working(4, "builder")]);
        let boxes = frames_with_card(window, cx, &view, AGENTS);
        let theme = view.read(cx).theme;
        the_card_is_one_box_with_the_strip(window, theme, &boxes, 73.0, 140.0, "one helper at work");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_of_two_helpers_that_are_done_is_one_box_with_the_strip_and_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 900.0);
        say(&told, vec![done(4, "builder"), done(5, "fixer")]);
        let boxes = frames_with_card(window, cx, &view, AGENTS);
        let theme = view.read(cx).theme;
        the_card_is_one_box_with_the_strip(window, theme, &boxes, 105.0, 172.0, "two helpers that are done");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_card_of_a_helper_that_asks_opens_by_itself_as_one_box_with_the_strip_and_the_field(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 900.0);
        say(&told, vec![asking(4, "reviewer", "Run cargo test?", &SHORT)]);
        view.update(cx, |_, cx| cx.notify());
        let boxes = frames_of(window, cx);
        assert_eq!(view.read(cx).foot_open(), Some(AGENTS), "the question of a helper opens the card in the frame in which it comes, and no press was made");
        let theme = view.read(cx).theme;
        the_card_is_one_box_with_the_strip(window, theme, &boxes, 125.0, 192.0, "one helper that asks");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_head_of_two_helpers_one_at_work_and_one_that_asks_fits_on_one_line_in_the_card(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 900.0);
        say(&told, vec![working(4, "builder"), asking(5, "reviewer", "Run cargo test?", &SHORT)]);
        view.update(cx, |_, cx| cx.notify());
        let boxes = frames_of(window, cx);
        let (words, pill, card, stop_all) = (boxes["chat-family-words"], boxes["chat-family-pill"], boxes["chat-foot-card"], boxes["chat-family-stop-all"]);
        let head = "2 agents started \u{b7} 1 working, 1 needs you";
        assert_eq!(view.read(cx).family_describe(cx).first().map(String::as_str), Some(format!("family bar: {head}").as_str()), "the words of the head");
        // The words keep the width that they need and are not cut for want of room: one line high, with room left between them and `Stop all` (the words give way to
        // what stands beside them before the room does, and the room that is left over is what is between the two).
        assert!(near(words.3, crate::design::card::HEAD_LINE), "one line high: {words:?}");
        assert!(stop_all.0 - (words.0 + words.2) > crate::design::card::GAP + 8.0, "room is left over after the words, so none of them is cut: {words:?} then {stop_all:?}");
        assert!(words.0 + words.2 <= card.0 + card.2 - crate::design::card::PAD && near(pill.2, card.2), "inside the card: {words:?} in {card:?}");
    })
    .unwrap();
}

#[gpui_kit::test]
fn the_strip_has_its_top_line_and_its_round_corners_back_when_the_card_is_shut(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 900.0);
        say(&told, vec![working(4, "builder")]);
        let shut = frames_of(window, cx);
        assert!(!shut.contains_key("chat-foot-card") && shut.contains_key(AGENTS), "no card is drawn and the tab is in the strip: {:?}", names_with(&shut, "chat-foot"));
        let (strip, theme) = (shut["chat-foot-row"], view.read(cx).theme);
        let ground = theme.field_ground().to_rgb();
        let quads = painted(window);
        let under = quads.iter().find(|quad| same(quad.at, strip) && quad.fill.is_some_and(|fill| alike(fill, ground))).expect("the strip is a quad of the field's ground");
        assert!(near(under.top, crate::design::R_PANEL) && near(under.bottom, 0.0), "shut, the strip is round at its top and square at its foot: {} and {}", under.top, under.bottom);
        let line = quads.iter().find(|quad| same(quad.at, strip) && quad.line.iter().any(|width| *width > 0.0)).expect("the strip has its line");
        assert!(near(line.line[0], 1.0) && near(line.line[1], 1.0) && near(line.line[2], 0.0) && near(line.line[3], 1.0), "and has its line on its top and its two sides: {:?}", line.line);
        // Open: the strip is joined to the card; a second press on the tab shuts the card and the strip is what it was.
        let open = frames_with_card(window, cx, &view, AGENTS);
        assert_eq!(view.read(cx).foot_open(), Some(AGENTS));
        assert!(same(open["chat-foot-row"], strip), "the strip does not move when the card opens: {:?} against {strip:?}", open["chat-foot-row"]);
        let joined = painted(window);
        let under = joined.iter().find(|quad| same(quad.at, strip) && quad.fill.is_some_and(|fill| alike(fill, ground))).expect("the strip is a quad");
        assert!(near(under.top, 0.0), "open, the strip has no round corners: {}", under.top);
        click_named(window, cx, AGENTS);
        let again = frames_of(window, cx);
        assert_eq!(view.read(cx).foot_open(), None, "a press on the tab shuts the card");
        assert!(!again.contains_key("chat-foot-card") && same(again["chat-foot-row"], strip), "and the strip is where it was: {:?}", names_with(&again, "chat-foot"));
        let back = painted(window);
        let under = back.iter().find(|quad| same(quad.at, strip) && quad.fill.is_some_and(|fill| alike(fill, ground))).expect("the strip is a quad");
        assert!(near(under.top, crate::design::R_PANEL), "shut again, the strip is round at its top: {}", under.top);
    })
    .unwrap();
}

/// The tab `Agents N` as the row plans it now: its words and its dot, and where it is drawn, the dot's colour as it was painted in the tab.
fn the_tab(window: &Window, view: &Entity<ChatView>, boxes: &Boxes, cx: &App) -> (String, Option<Dot>, Option<gpui_kit::Rgba>) {
    let (words, dot) = view.read(cx).agents_chip(cx).expect("the tab is planned");
    let chip = *boxes.get(AGENTS).expect("the tab is drawn");
    let drawn = painted(window).into_iter().find(|quad| near(quad.at.2, 7.0) && near(quad.at.3, 7.0) && quad.at.0 >= chip.0 - 0.5 && quad.at.0 + quad.at.2 <= chip.0 + chip.2 + 0.5 && quad.at.1 >= chip.1 - 0.5 && quad.at.1 + quad.at.3 <= chip.1 + chip.3 + 0.5);
    (words, dot, drawn.and_then(|quad| quad.fill))
}

#[gpui_kit::test]
fn the_tab_counts_every_helper_that_was_started_and_has_one_dot_of_the_state_that_most_wants_a_look(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        size_to(window, cx, 900.0);
        let theme = view.read(cx).theme;
        // Each: the helpers, what the tab says and the dot that it has.
        let table: [(&str, Vec<Kin>, &str, Dot); 4] = [
            ("two that are done", vec![done(4, "builder"), done(5, "fixer")], "Agents 2", Dot::Done),
            ("one at work and one done", vec![working(4, "builder"), done(5, "fixer")], "Agents 2", Dot::Working),
            ("one that failed and one done", vec![failed(4, "fixer"), done(5, "builder"), done(6, "scout")], "Agents 3", Dot::Danger),
            ("one that asks, one at work and one that failed", vec![asking(4, "reviewer", "Run cargo test?", &SHORT), working(5, "builder"), failed(6, "fixer")], "Agents 3", Dot::Waiting),
        ];
        let mut widths = Vec::new();
        for (what, kids, words, dot) in table {
            say(&told, kids);
            view.update(cx, |_, cx| cx.notify());
            let boxes = frames_of(window, cx);
            let (said, planned, drawn) = the_tab(window, &view, &boxes, cx);
            assert_eq!((said.as_str(), planned), (words, Some(dot)), "{what}: the tab counts every helper and has the dot of the one that most wants a look");
            let ink = dot_ink(dot, theme).to_rgb();
            assert!(drawn.is_some_and(|drawn| alike(drawn, ink)), "{what}: the dot that is drawn in the tab is {dot:?} ({ink:?}): {drawn:?}");
            widths.push((what, boxes[AGENTS].2));
        }
        // The tab always has its dot, so the number is what moves its width: the same digits are the same width whatever the dot, and ten helpers are wider than two.
        assert!(near(widths[0].1, widths[1].1), "two helpers are the same width of tab with the dot of done and with the dot of work: {widths:?}");
        say(&told, (0..12).map(|pane| done(pane + 4, "builder")).collect());
        view.update(cx, |_, cx| cx.notify());
        let boxes = frames_of(window, cx);
        let (said, _, _) = the_tab(window, &view, &boxes, cx);
        assert_eq!(said, "Agents 12", "the done ones are counted too");
        assert!(boxes[AGENTS].2 > widths[0].1 + 3.0, "and a number of two digits is a wider tab: {} against {}", boxes[AGENTS].2, widths[0].1);
    })
    .unwrap();
}

/// A press and a let-go of the left button at a point of the window, through the real input path.
fn press_at(window: &mut Window, cx: &mut App, x: f32, y: f32) {
    let position = gpui_kit::point(px(x), px(y));
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseDown(gpui_kit::MouseDownEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1, first_mouse: false }),
        cx,
    );
    window.dispatch_event(
        gpui_kit::PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: gpui_kit::MouseButton::Left, position, modifiers: gpui_kit::Modifiers::none(), click_count: 1 }),
        cx,
    );
    window.render_frame(cx);
}

#[gpui_kit::test]
fn a_press_beside_the_card_shuts_it_and_a_press_in_it_or_on_the_strip_does_not_shut_it_by_itself(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let open = cx
        .update_window(handle, |_, window, cx| {
            let told = listen(&view, cx);
            size_to(window, cx, 900.0);
            say(&told, vec![working(4, "builder")]);
            let open = frames_with_card(window, cx, &view, AGENTS);
            assert_eq!(view.read(cx).foot_open(), Some(AGENTS));
            open
        })
        .unwrap();
    // A press on an empty place of the card's own is no press away from it. What a press away does is done after the press has done what it was for, so it is read in the
    // next turn of the window.
    let card = open["chat-foot-card"];
    cx.update_window(handle, |_, window, cx| press_at(window, cx, card.0 + 3.0, card.1 + card.3 - 3.0)).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, _, cx| assert_eq!(view.read(cx).foot_open(), Some(AGENTS), "a press inside the card leaves it open")).unwrap();
    // A press beside it, over the Thread above it, shuts it.
    cx.update_window(handle, |_, window, cx| press_at(window, cx, card.0 + card.2 / 2.0, (card.1 / 2.0).max(10.0))).unwrap();
    cx.run_until_parked();
    cx.update_window(handle, |_, window, cx| {
        assert_eq!(view.read(cx).foot_open(), None, "a press beside the card shuts it");
        let shut = frames_of(window, cx);
        assert!(!shut.contains_key("chat-foot-card") && shut.contains_key(AGENTS), "the tab is what is left: {:?}", names_with(&shut, "chat-foot"));
    })
    .unwrap();
}

#[gpui_kit::test]
fn a_card_that_is_taller_than_the_thread_has_room_for_scrolls_inside_its_box_and_keeps_its_line_all_round_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    cx.update_window(handle, |_, window, cx| {
        let told = listen(&view, cx);
        window.resize(gpui_kit::size(px(900.0), px(330.0)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        say(&told, (0..9).map(|pane| done(pane + 4, &format!("helper-{pane}"))).collect());
        let boxes = frames_with_card(window, cx, &view, AGENTS);
        let card = boxes["chat-foot-card"];
        assert!(card.3 < 36.0 + 9.0 * 28.0, "the card is cut to the room that the Thread has: {card:?}");
        assert!(card.1 >= 0.0, "and it is inside the window: {card:?}");
        let quads = painted(window);
        let ring = quads.iter().find(|quad| same(quad.at, card) && quad.line.iter().any(|width| *width > 0.0));
        assert!(ring.is_some(), "its line is as tall as the box that scrolls, not as tall as what is in it: {:?}", quads.iter().filter(|quad| near(quad.at.0, card.0)).map(|quad| quad.at).collect::<Vec<_>>());
    })
    .unwrap();
}
