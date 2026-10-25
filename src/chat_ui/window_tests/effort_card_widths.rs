//! The effort card in a pane that is narrower than its window (`design16_effort_slider`, after r86 of 2026-10-25): at every width of a pane from
//! 300 to 1200 points the card and everything on it are inside the PANE, and the zones of its stops (`chat-setting-effort-*`) are inside the
//! composer's field, as the layout lint of `chat_footer_gui.sh` and `chat_options_gui.sh` holds them. In r86 the card of Claude in a pane of 480
//! stood 21 points over the pane's right edge: the rule kept it inside the WINDOW, which is wider than the pane by the rail and the margin that
//! the app puts beside it, and a test whose pane is the whole window could not see it. The Thread of these tests stands between two margins, as
//! the pane of the app does (the `ask_card_short` tests do the same for the height).

use super::effort_card::{FIVE, settings_with, without_motion};
use super::*;
use crate::chat_ui::effort_card::{CARD_PAD, CARD_W};
use gpui_kit::{Context, IntoElement, Render};

/// The window is this high: the menu and the card are well inside it.
const HEIGHT: f32 = 760.0;
/// How far a list stands from the first menu (`model_menu::GAP_SIDE`), and how far from the pane's edge the card stands where it has room
/// (the field's margin, `effort_card::FIELD_INSET`).
const GAP: f32 = 2.0;
const FIELD_INSET: f32 = 16.0;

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
fn in_a_pane(cx: &mut TestAppContext, (left, right): (f32, f32)) -> (WindowGuard, AnyWindowHandle, Entity<Terminal>, Entity<ChatView>) {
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

/// What the window draws with the card of Claude's levels open, in a pane `width` wide: the window is made as wide as the pane and its margins,
/// the first menu is opened over the model's chip, and the press on its row of `Effort` opens the card.
fn card_in_a_pane(cx: &mut TestAppContext, handle: AnyWindowHandle, terminal: &Entity<Terminal>, view: &Entity<ChatView>, margins: (f32, f32), width: f32) -> Boxes {
    let items = settings_with(&FIVE, "medium");
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(margins.0 + width + margins.1), px(HEIGHT)));
        window.bounds_changed(cx);
        for _ in 0..3 {
            window.render_frame(cx);
        }
        open_menu(window, cx, terminal, view, "Claude", &items, chip_of(&items, "model"));
        open_part(window, cx, "effort")
    })
    .unwrap()
}

/// What must hold at every width: the card, its parts and the names that the stops have are inside the pane; the zones of the stops are
/// inside the field; the card is beside the first menu where the pane has room for it at the right of it, and otherwise over its rows with its
/// right edge where the pane lets it (the field's edge, or the middle of a pane that is little wider than the card).
fn card_is_placed(boxes: &Boxes, margins: (f32, f32), width: f32) {
    let when = format!("in a pane of {width} between margins of {margins:?}");
    let pane = *boxes.get("chat").unwrap_or_else(|| panic!("the pane is drawn {when}: {:?}", names_with(boxes, "chat")));
    assert!((pane.0 - margins.0).abs() <= 0.5 && (pane.2 - width).abs() <= 0.5, "the pane is where the margins leave it {when}: {pane:?}");
    let pane_right = pane.0 + pane.2;
    let card = *boxes.get("chat-effort-card").unwrap_or_else(|| panic!("the card is open {when}: {:?}", names_with(boxes, "chat-")));
    assert!((card.2 - CARD_W).abs() <= 0.5, "the card is as wide as it is made {when}: {card:?}");
    let mut judged = 0;
    for (name, at) in boxes {
        let ours = name.starts_with("chat-effort-") || name.starts_with("chat-model-side") || name.starts_with("chat-setting-effort-");
        if !ours || at.2 <= 0.0 || at.3 <= 0.0 {
            continue;
        }
        judged += 1;
        assert!(at.0 >= pane.0 - 0.5 && at.0 + at.2 <= pane_right + 0.5, "{name} {at:?} is inside the pane [{}, {pane_right}] {when}", pane.0);
    }
    assert!(judged >= 12, "the card, its track, its words, its five stops and the side were judged {when}: {judged}");
    let field = *boxes.get("chat-field").unwrap_or_else(|| panic!("the field is drawn {when}"));
    let zones = names_with(boxes, "chat-setting-effort-");
    assert_eq!(zones.len(), 5, "a zone for each of the five levels {when}: {zones:?}");
    for name in zones {
        let at = boxes[&name];
        assert!(at.0 >= field.0 - 0.5 && at.0 + at.2 <= field.0 + field.2 + 0.5, "{name} {at:?} is inside the field {field:?} {when}");
    }
    // The track stands CARD_PAD in from the card's edges, so the first stop and the last are inside the field as the zones are.
    let track = boxes["chat-effort-track"];
    assert!((track.0 - card.0 - CARD_PAD).abs() <= 1.0 && (card.0 + card.2 - track.0 - track.2 - CARD_PAD).abs() <= 1.0, "the track is the card less its room {when}: {track:?} in {card:?}");
    let menu = boxes["chat-model-menu"];
    let edge = FIELD_INSET.min(((width - CARD_W) / 2.0).max(0.0));
    if menu.0 + menu.2 + GAP + CARD_W + edge <= pane_right {
        assert!(card.0 >= menu.0 + menu.2 - 0.5 && card.0 <= menu.0 + menu.2 + GAP + 0.5, "with room it is beside the menu {when}: {card:?} {menu:?}");
    } else {
        assert!((card.0 + card.2 - (pane_right - edge)).abs() <= 1.0, "without room its right edge is the pane's limit {when}: {card:?}");
        assert!(card.0 < menu.0 + menu.2 + GAP, "and it is over the menu's rows {when}: {card:?} {menu:?}");
    }
}

#[gpui_kit::test]
fn the_card_is_inside_the_pane_and_its_stops_inside_the_field_at_every_width_from_300_to_1200_between_the_margins_of_the_app(cx: &mut TestAppContext) {
    // The margins of the e2e window of r86: the pane began at 25 and the window went 25 past its right edge (480 of pane in a window of 530).
    let margins = (25.0, 25.0);
    let (_guard, handle, terminal, view) = in_a_pane(cx, margins);
    without_motion(cx, |cx| {
        // Every twentieth point, and the widths where the rule changes: a pane that is little wider than the card (300 to 320), and the one
        // where the card first has room at the right of the menu (the menu's right edge, the gap, the card and the field's margin: 626).
        let mut widths: Vec<f32> = (300..=1200).step_by(20).map(|width| width as f32).collect();
        widths.extend([301.0, 310.0, 319.0, 321.0, 609.0, 625.0, 626.0, 627.0, 1199.0]);
        for width in widths {
            let boxes = card_in_a_pane(cx, handle, &terminal, &view, margins, width);
            card_is_placed(&boxes, margins, width);
        }
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
}

#[gpui_kit::test]
fn a_rail_at_the_left_or_a_panel_at_the_right_does_not_move_the_card_out_of_the_pane(cx: &mut TestAppContext) {
    // The pane is what is between the margins, not the window: with 240 of rail at the left the pane's edge is far from the window's.
    for margins in [(240.0, 25.0), (25.0, 240.0), (0.0, 0.0)] {
        let (_guard, handle, terminal, view) = in_a_pane(cx, margins);
        without_motion(cx, |cx| {
            for width in [300.0, 320.0, 360.0, 410.0, 480.0, 560.0, 640.0, 900.0] {
                let boxes = card_in_a_pane(cx, handle, &terminal, &view, margins, width);
                card_is_placed(&boxes, margins, width);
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
            let boxes = card_in_a_pane(cx, handle, &terminal, &view, margins, width);
            let pane = boxes["chat"];
            let span = view.read_with(cx, |view, _| view.rest.marks.pane_span()).expect("a frame has drawn the pane");
            assert!((span.0 - pane.0).abs() <= 0.5 && (span.1 - (pane.0 + pane.2)).abs() <= 0.5, "the span {span:?} is the box of `chat` {pane:?} at {width}");
        }
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
}
