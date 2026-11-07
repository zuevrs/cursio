//! The first menu, with the block of the levels in it, in a pane that is narrower than its window (`build43_effort_in_menu`; the levels stood in a card
//! beside the menu until then, which r86 of 2026-10-25 found 21 points over a pane's right edge): at every width of a pane from 300 to 1200 points the
//! MENU and everything in it are inside the PANE, and the zones of its stops (`chat-setting-effort-*`) are inside the composer's field, as the layout
//! lint of `chat_footer_gui.sh` and `chat_options_gui.sh` holds them. The rule that kept the old card inside the WINDOW was wider than the pane by the rail
//! and the margin that the app puts beside it, and a test whose pane is the whole window could not see it. The Thread of these tests stands between
//! two margins, as the pane of the app does (the `ask_card_short` tests do the same for the height).

use super::effort_card::{FIVE, settings_with, without_motion};
use super::*;
use crate::chat_ui::effort_card::{CARD_PAD, CARD_W};
use gpui_kit::{Context, IntoElement, Render};

/// The window is this high: the menu is well inside it.
const HEIGHT: f32 = 760.0;
/// How wide the panel is with the block in it (the block and the panel's air at both sides, `model_menu`), and how far from the pane's edge the menu is
/// kept where the pane has room for that (`model_menu::EDGE`) and from the window's (the library's margin).
const PANEL: f32 = CARD_W + 8.0;
const EDGE: f32 = 4.0;
const WINDOW_EDGE: f32 = 8.0;

/// A Thread as the pane of the app holds it: with room beside it that is not the pane's (a rail at the left, a panel or the window's margin at
/// the right), and the pane is what is left between them.
struct Beside {
    chat: Entity<ChatView>,
    left: f32,
    right: f32,
}

impl Render for Beside {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().flex().pl(px(self.left)).pr(px(self.right)).child(div().flex_1().min_w_0().child(self.chat.clone()))
    }
}

/// A window with the Thread of Claude's pane between margins of `left` and `right` points.
pub(super) fn in_a_pane(cx: &mut TestAppContext, (left, right): (f32, f32)) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
    let (guard, first, _terminal, view) = chat_window(cx, true, vec![]);
    let theme = Theme::new(Appearance::Dark);
    let terminal = view.read_with(cx, |view, _| view.terminal.clone());
    // The window of the chat alone only lent its conversation: it is not the window that is looked at.
    cx.update_window(first, |_, window, _| window.remove_window()).unwrap();
    let options = gpui_kit::WindowOptions {
        window_bounds: Some(gpui_kit::WindowBounds::Windowed(gpui_kit::Bounds::new(gpui_kit::point(px(0.0), px(0.0)), gpui_kit::size(px(1000.0), px(HEIGHT))))),
        ..Default::default()
    };
    let (handle, chat) = cx.update(|cx| {
        let (handle, app) = gpui_kit::open_window(options, cx, |window, cx| {
            let chat = cx.new(|cx| {
                let mut view = ChatView::new(terminal.clone(), theme, "Menlo".into(), true, window, cx);
                view.draft_task = None;
                view.mentions = Default::default();
                view
            });
            cx.new(|_| Beside { chat, left, right })
        })
        .expect("a window");
        let chat = app.read(cx).chat.clone();
        (handle, chat)
    });
    (guard, handle, terminal, chat)
}

/// What the window draws with the first menu of Claude's model chip open (the levels are the block in it), in a pane `width` wide: the window is made as
/// wide as the pane and its margins, and the chip is pressed.
fn menu_in_a_pane(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, margins: (f32, f32), width: f32) -> Boxes {
    let items = settings_with(&FIVE, "medium");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(margins.0 + width + margins.1), px(HEIGHT)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        terminal.update(cx, |terminal, cx| {
            let hello = Event::Hello { who: "Claude".into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
            terminal.hears(&[hello, Event::Settings { items: items.clone() }], cx);
        });
        view.update(cx, |_, cx| cx.notify());
        window.render_frame(cx);
        window.click(("setting", chip_of(&items, "model")), cx);
        window.render_frame(cx);
        drawn_again(window, cx)
    })
    .unwrap()
}

/// How far from its chip's left edge the menu opens where nothing keeps it: measured in a pane that is wider than it can need.
fn natural_offset(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, margins: (f32, f32)) -> f32 {
    let boxes = menu_in_a_pane(cx, handle, terminal, view, margins, 1200.0);
    boxes["chat-model-menu"].0 - boxes["chat-setting-model"].0
}

/// What must hold at every width: the menu, its rows, the block and the names that the stops have are inside the pane; the zones of the stops are
/// inside the field; the menu is as wide as the block makes it; and it stands over its chip where the pane has room for it there, and is moved only as
/// far as the pane needs where it has not (to the edge it is kept from, which is less where the pane is little wider than the menu).
fn menu_is_placed(boxes: &Boxes, margins: (f32, f32), width: f32, natural: f32) {
    let when = format!("in a pane of {width} between margins of {margins:?}");
    let pane = *boxes.get("chat").unwrap_or_else(|| panic!("the pane is drawn {when}: {:?}", names_with(boxes, "chat")));
    assert!((pane.0 - margins.0).abs() <= 0.5 && (pane.2 - width).abs() <= 0.5, "the pane is where the margins leave it {when}: {pane:?}");
    let pane_right = pane.0 + pane.2;
    let menu = *boxes.get("chat-model-menu").unwrap_or_else(|| panic!("the menu is open {when}: {:?}", names_with(boxes, "chat-")));
    assert!((menu.2 - PANEL).abs() <= 0.5, "the menu is as wide as the block makes it {when}: {menu:?}");
    assert!(menu.0 >= pane.0 - 0.5 && menu.0 + menu.2 <= pane_right + 0.5, "the menu is inside the pane [{}, {pane_right}] {when}: {menu:?}", pane.0);
    let card = *boxes.get("chat-effort-card").unwrap_or_else(|| panic!("the block is in the menu {when}: {:?}", names_with(boxes, "chat-")));
    assert!((card.2 - CARD_W).abs() <= 0.5, "the block is as wide as it is made {when}: {card:?}");
    let mut judged = 0;
    for (name, at) in boxes {
        let ours = name.starts_with("chat-effort-") || name.starts_with("chat-model-row-") || name.starts_with("chat-setting-effort-") || name == "chat-model-items";
        if !ours || at.2 <= 0.0 || at.3 <= 0.0 {
            continue;
        }
        judged += 1;
        assert!(at.0 >= pane.0 - 0.5 && at.0 + at.2 <= pane_right + 0.5, "{name} {at:?} is inside the pane [{}, {pane_right}] {when}", pane.0);
    }
    assert!(judged >= 12, "the menu, its row, the block, its track, its words and its five stops were judged {when}: {judged}");
    let field = *boxes.get("chat-field").unwrap_or_else(|| panic!("the field is drawn {when}"));
    let zones = names_with(boxes, "chat-setting-effort-");
    assert_eq!(zones.len(), 5, "a zone for each of the five levels {when}: {zones:?}");
    // The chips stand at the left of the stacked card, so there the menu that opens from one has its stops inside the field; in the one row they stand at the
    // right, the menu opens from its chip as far as the pane lets it (above, inside the pane), and its stops may stand past the card's edge.
    let span = if field.3 <= field::ONE_ROW + 0.5 { (pane.0, pane_right) } else { (field.0, field.0 + field.2) };
    for name in zones {
        let at = boxes[&name];
        assert!(at.0 >= span.0 - 0.5 && at.0 + at.2 <= span.1 + 0.5, "{name} {at:?} is inside {span:?} (the field is {field:?}) {when}");
    }
    // The track stands CARD_PAD in from the block's edges, so the first stop and the last are inside the field as the zones are.
    let track = boxes["chat-effort-track"];
    assert!((track.0 - card.0 - CARD_PAD).abs() <= 1.0 && (card.0 + card.2 - track.0 - track.2 - CARD_PAD).abs() <= 1.0, "the track is the block less its room {when}: {track:?} in {card:?}");
    // Over its chip where the pane and the window leave room for it there: not moved by a point.
    let (chip, window_right) = (boxes["chat-setting-model"], margins.0 + width + margins.1);
    let wanted = chip.0 + natural;
    let edge = EDGE.min(((width - PANEL) / 2.0).max(0.0));
    if wanted >= pane.0 + edge - 0.5 && wanted + PANEL + edge <= pane_right + 0.5 && wanted + PANEL + WINDOW_EDGE <= window_right + 0.5 {
        assert!((menu.0 - wanted).abs() <= 1.0, "with room it stands over its chip, not moved {when}: {menu:?} for a chip at {}", chip.0);
    }
}

#[gpui_kit::test]
fn the_menu_is_inside_the_pane_and_its_stops_inside_the_field_at_every_width_from_300_to_1200_between_the_margins_of_the_app(cx: &mut TestAppContext) {
    // The margins of the e2e window of r86: the pane began at 25 and the window went 25 past its right edge (480 of pane in a window of 530).
    let margins = (25.0, 25.0);
    let (_guard, handle, terminal, view) = in_a_pane(cx, margins);
    without_motion(cx, |cx| {
        let natural = natural_offset(cx, handle, &terminal, &view, margins);
        // Every twentieth point, and the widths where the rule changes: a pane that is little wider than the menu (300 to 320), and the one where
        // the menu first has room to stand over its chip (the chip's left, the menu, and the edge it is kept from).
        let mut widths: Vec<f32> = (300..=1200).step_by(20).map(|width| width as f32).collect();
        widths.extend([301.0, 303.0, 304.0, 310.0, 319.0, 321.0, 349.0, 350.0, 351.0, 1199.0]);
        for width in widths {
            let boxes = menu_in_a_pane(cx, handle, &terminal, &view, margins, width);
            menu_is_placed(&boxes, margins, width, natural);
        }
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
}

#[gpui_kit::test]
fn a_rail_at_the_left_or_a_panel_at_the_right_does_not_move_the_menu_out_of_the_pane(cx: &mut TestAppContext) {
    // The pane is what is between the margins, not the window: with 240 of rail at the left the pane's edge is far from the window's.
    for margins in [(240.0, 25.0), (25.0, 240.0), (0.0, 0.0)] {
        let (_guard, handle, terminal, view) = in_a_pane(cx, margins);
        without_motion(cx, |cx| {
            let natural = natural_offset(cx, handle, &terminal, &view, margins);
            for width in [300.0, 320.0, 360.0, 410.0, 480.0, 560.0, 640.0, 860.0, 900.0, 1440.0] {
                let boxes = menu_in_a_pane(cx, handle, &terminal, &view, margins, width);
                menu_is_placed(&boxes, margins, width, natural);
            }
            cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
        });
    }
}

#[gpui_kit::test]
fn the_pane_that_the_menu_is_told_of_is_the_pane_that_is_drawn(cx: &mut TestAppContext) {
    let margins = (240.0, 25.0);
    let (_guard, handle, terminal, view) = in_a_pane(cx, margins);
    without_motion(cx, |cx| {
        for width in [320.0, 480.0, 760.0] {
            let boxes = menu_in_a_pane(cx, handle, &terminal, &view, margins, width);
            let pane = boxes["chat"];
            let span = view.read_with(cx, |view, _| view.rest.marks.pane_span()).expect("a frame has drawn the pane");
            assert!((span.0 - pane.0).abs() <= 0.5 && (span.1 - (pane.0 + pane.2)).abs() <= 0.5, "the span {span:?} is the box of `chat` {pane:?} at {width}");
        }
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
}

#[gpui_kit::test]
fn the_rows_the_block_and_the_list_beside_a_row_are_where_a_press_finds_them_after_the_menu_is_moved_in(cx: &mut TestAppContext) {
    // In a pane of 300 the menu is moved 50 points or more from where it opens: what it draws and what a press reaches must have moved together.
    let margins = (25.0, 25.0);
    let (_guard, handle, terminal, view) = in_a_pane(cx, margins);
    without_motion(cx, |cx| {
        // Where the menu opens with room is measured first: the window is left at the width of the pane that is pressed in.
        let wide = menu_in_a_pane(cx, handle, &terminal, &view, margins, 1200.0)["chat-model-menu"];
        let before = menu_in_a_pane(cx, handle, &terminal, &view, margins, 300.0);
        let stop = before["chat-effort-stop-4"];
        super::forget_told();
        cx.update_window(handle, |_, window, cx| {
            // The press is where the stop is drawn (the middle of its box), through the window's real input path.
            click_on(window, cx, "chat-effort-stop-4");
        })
        .unwrap();
        // The slider's events reach the block when the update that pressed ends, so what the block draws is looked at in the next one.
        let boxes = cx.update_window(handle, |_, window, cx| drawn_again(window, cx)).unwrap();
        let (menu, handle_box) = (boxes.get("chat-model-menu").copied(), boxes["chat-effort-handle"]);
        assert!(menu.is_some(), "the press did not shut the menu: stop at {stop:?}, {:?}", names_with(&boxes, "chat-"));
        let menu = menu.unwrap();
        assert!(menu.0 < wide.0 - 10.0, "the menu was moved in from where it opens ({wide:?}): {menu:?}");
        assert!(super::said_so().iter().any(|said| matches!(said, chat::Input::Set { id, value } if id == "effort" && value == "max")), "a press at the place the top stop is drawn at asked for the top level: said {:?}, stop {stop:?}, menu {menu:?}, handle {handle_box:?}", super::said_so());
        assert!(handle_box.0 >= menu.0 && handle_box.0 + handle_box.2 <= menu.0 + menu.2, "the handle has come to the top stop, inside the menu: {handle_box:?} {menu:?}");
        assert!(handle_box.0 + handle_box.2 / 2.0 > menu.0 + menu.2 / 2.0, "and that is the right end of the track: {handle_box:?} {menu:?}, the stop was at {stop:?}");
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
}
