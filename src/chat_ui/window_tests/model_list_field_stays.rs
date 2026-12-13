//! The model's ONE list keeps the field of the empty Thread where it stands (the owner's A984a of 2026-11-17, `fix464`: «уплывает окно вниз при открытии выбора модели», the third ask on this
//! after A514 and A910).
//!
//! An agent that has one list of models and nothing under the second hairline of the first menu (OpenCode) has its model's chip open that list at once, with its field `Search models`
//! (`model_menu::Opens::List`). The clamp of A910 (`newroom::menu_clamp`: a menu that fits neither over its chip nor under it is held to the room there is and scrolls) was asked for the
//! first menu only, so this list, 360 points tall, in a pane that has less room than that over its chip and under it, was `MenuPlace::Glide`: the field came down to the foot of the pane
//! and went up again when the list was shut.
//!
//! Read by the boxes of the window in the empty Thread at the size of his window and at two lower ones, where the field stands in the middle of the pane: the field before the list, while it is
//! open and after it is shut, the list's own box and what a turn of the wheel does to it. The numbers go to stderr for the report (`cargo test ... -- --nocapture`).

use super::edit_and_revert::{click_named, Boxes};
use super::menus_and_slash::{close_menu, drawn_again, models_of, names_with};
use super::new_room_menu::{at, room_of, settled};
use super::*;
use crate::chat_ui::newroom::{menu_clamp, menu_place_of, MenuPlace, MENU_OVER_CHIP, MENU_UNDER_CHIP};

/// A box as the window's probes say it: left, top, width, height.
type Bx = (f32, f32, f32, f32);

/// The size of his window, and two lower ones: the list of 360 points has a place over its chip or under it in the first only where the pane is a little higher than this one is; in the others it has none.
/// Mended to the new fact (the composer's new numbers: the card's controls are 24 and the first line is 8 under its top, so the model's chip stands two points lower in the pane): his window, 1024 x 751,
/// has the room over the chip for the list of 360 now, by one point (361), so the list opens over it whole and the field does not move for it; that is the other branch of the rule, and in this window (whose
/// pane begins at the window's top) the library's 8 points from the edge would push a list that ends exactly there down over its chip. The first size is the one that keeps what this test is for, a list a little
/// too tall for its room, held to it: 1024 x 746, five points lower.
/// Mended to the new fact again (the line under the card is gone, so the card of the empty Thread stands at half the pane less 8, as high as the rule of the room says): at 746 the room over the chip is
/// 361 again, by one point, and the list would end three points inside the card, pushed down by the library's margin. The size that keeps what this test is for is five points lower still: 1024 x 741,
/// where the room over the chip is 358.5 and the list of 360 is held to it.
const SIZES: [(f32, f32); 3] = [(1024.0, 741.0), (900.0, 640.0), (700.0, 600.0)];

/// The forty models of a gateway that has five companies, as OpenCode lists the models it was given: more than eight, so the list has its field, and grouped by company.
fn forty_models() -> chat::Setting {
    let companies = ["Ollama Cloud", "Anthropic", "OpenAI", "Google", "DeepSeek"];
    let owned: Vec<(String, String, String)> = (0..40)
        .map(|n| {
            let company = companies[n / 8];
            (company.to_string(), format!("{}/model-{n}", company.to_lowercase().replace(' ', "-")), format!("{company}/Model {n}"))
        })
        .collect();
    let list: Vec<(&str, &str, &str, &str)> = owned.iter().map(|(company, value, name)| (company.as_str(), value.as_str(), name.as_str(), "")).collect();
    models_of(&list, "ollama-cloud/model-0")
}

/// The box of the library's menu that is drawn now (its rows and the air round them): none when no menu is open.
fn menu_box(window: &Window) -> Option<Bx> {
    let menus: Vec<Bx> = gpui_kit::base::test_support::snapshots(window)
        .iter()
        .filter(|one| one.role() == Some(gpui_kit::Role::Menu) && one.visible())
        .map(|one| {
            let bounds = one.bounds();
            (f32::from(bounds.origin.x), f32::from(bounds.origin.y), f32::from(bounds.size.width), f32::from(bounds.size.height))
        })
        .collect();
    assert!(menus.len() <= 1, "one list is open at a time: {menus:?}");
    menus.first().copied()
}

/// A turn of the wheel over the point `(x, y)` of the window: `by` points of the content go up, as a list scrolls down.
fn wheel_at(window: &mut Window, cx: &mut App, (x, y): (f32, f32), by: f32) {
    let event = gpui_kit::PlatformInput::Scroll(gpui_kit::ScrollEvent {
        position: gpui_kit::point(px(x), px(y)),
        delta: gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.0), px(-by))),
        modifiers: gpui_kit::Modifiers::none(),
        touch_phase: gpui_kit::TouchPhase::Moved,
        source: gpui_kit::ScrollSource::Pointer,
    });
    window.dispatch_event(event, cx);
}

/// What one round of the list measured, at one size of the window.
struct Round {
    what: String,
    height: f32,
    /// The card and the model's chip before the list is opened.
    card: Bx,
    chip: Bx,
    /// Where the Thread says the list opens, how tall it took it to be and the room it was held to (`open_limit`).
    way: MenuPlace,
    tall: f32,
    limit: Option<f32>,
    /// What the window draws while the list is open, the list's own box, and how far its first row went up under a turn of the wheel.
    during: Boxes,
    list: Option<Bx>,
    moved: Option<f32>,
    /// What the window draws once the list is shut.
    after: Boxes,
}

/// The model's chip pressed at `width` by `height`, the empty Thread read before it, while the list is open and after it is shut.
fn round_of_the_list(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<ChatView>, width: f32, height: f32) -> Round {
    let what = format!("{width}x{height}");
    let before = cx.update_window(handle, |_, window, cx| settled(window, cx, width, height)).unwrap();
    assert!(before.contains_key("chat-state-room"), "{what}: with no list open the field stands in the middle of the empty Thread");
    let (card, chip) = (at(&before, "chat-field"), at(&before, "chat-setting-model"));
    cx.update_window(handle, |_, window, cx| click_named(window, cx, "chat-setting-model")).unwrap();
    cx.run_until_parked();
    let (way, tall, limit, during) = cx
        .update_window(handle, |_, window, cx| {
            let (way, tall) = view.read(cx).open_menu().unwrap_or_else(|| panic!("{what}: the list is open and the Thread knows it"));
            let limit = view.read(cx).open_limit();
            (way, tall, limit, settled(window, cx, width, height))
        })
        .unwrap();
    let (list, moved) = cx
        .update_window(handle, |_, window, cx| {
            let list = menu_box(window);
            let rows = names_with(&during, "chat-setting-model-");
            let moved = match (list, rows.first()) {
                (Some(list), Some(first)) => {
                    let was = at(&during, first).1;
                    wheel_at(window, cx, (list.0 + list.2 / 2.0, list.1 + list.3 / 2.0), 90.0);
                    drawn_again(window, cx).get(first).map(|now| was - now.1)
                }
                _ => None,
            };
            (list, moved)
        })
        .unwrap();
    cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    cx.run_until_parked();
    let after = cx.update_window(handle, |_, window, cx| settled(window, cx, width, height)).unwrap();
    Round { what, height, card, chip, way, tall, limit, during, list, moved, after }
}

/// What the rule says of the room at this size: the room over the list's chip, the room under it (`newroom::menu_place_of`), the place the list has and, where it has none, the place and the room
/// it is clamped to (`newroom::menu_clamp`). The model's chip is a control inside the card (`field::model_under`) and its list clears the CARD (`ChatView::chip_geometry`), so for the rule the card is the
/// thing: it begins at the card's top and is as high as the card is drawn.
fn the_rule(round: &Round) -> (f32, f32, MenuPlace, Option<f32>) {
    let (under, high) = (0.0, round.card.3);
    let (over, beneath) = (round.card.1 + under - MENU_OVER_CHIP, round.height - round.card.1 - under - high - MENU_UNDER_CHIP);
    match menu_place_of(round.card.1, round.height - round.card.1, round.tall, under, high) {
        MenuPlace::Glide => {
            let clamped = menu_clamp(round.card.1, round.height - round.card.1, round.tall, under, high);
            (over, beneath, clamped.map_or(MenuPlace::Glide, |(place, _)| place), clamped.map(|(_, room)| room))
        }
        place => (over, beneath, place, None),
    }
}

#[gpui_kit::test]
fn the_models_one_list_opens_over_or_under_its_chip_and_the_field_of_the_empty_thread_stays_at_his_size_and_in_lower_panes(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = room_of(cx, "OpenCode", vec![forty_models()]);
    let mut rounds = Vec::new();
    for (width, height) in SIZES {
        rounds.push(round_of_the_list(cx, handle, &view, width, height));
    }
    for round in &rounds {
        let (over, beneath, wanted, room) = the_rule(round);
        eprintln!(
            "fix464 {}: over {over:.1}, beneath {beneath:.1}, tall {:.1}; the rule says {wanted:?} (room {room:?}), the list opened {:?} (limit {:?}); field top before {:.2}, open {:.2}, after {:.2}; list {:?} under the chip {:?}, first row up {:?} for a turn of 90",
            round.what,
            round.tall,
            round.way,
            round.limit,
            round.card.1,
            at(&round.during, "chat-field").1,
            at(&round.after, "chat-field").1,
            round.list,
            round.list.map(|list| list.1 - (round.chip.1 + round.chip.3)),
            round.moved,
        );
    }
    for round in &rounds {
        let what = &round.what;
        let (over, beneath, wanted, room) = the_rule(round);
        assert!(
            round.during.contains_key("chat-model-search") && !round.during.contains_key("chat-model-menu"),
            "{what}: the chip opens the one list with its field, not the first menu: {:?}",
            names_with(&round.during, "chat-model")
        );
        assert_ne!(
            round.way,
            MenuPlace::Glide,
            "{what}: the list is {:.1} points tall, the room over its chip is {over:.1} and under it {beneath:.1}: it is held to the room there is and scrolls, the field is not brought down for it",
            round.tall
        );
        assert_eq!(round.way, wanted, "{what}: the place of the list is the rule's own: over {over:.1}, beneath {beneath:.1}, tall {:.1}", round.tall);
        match (round.limit, room) {
            (Some(held), Some(room)) => assert!((held - room).abs() <= 0.5, "{what}: the list is held to the room the rule says: {held} {room}"),
            (held, room) => assert_eq!(held.is_some(), room.is_some(), "{what}: a list that has a place is held to nothing, one that has none to its room: {held:?} {room:?}"),
        }
        let (field_during, field_after) = (at(&round.during, "chat-field"), at(&round.after, "chat-field"));
        assert!((field_during.1 - round.card.1).abs() <= 0.5, "{what}: the field's top edge is where it was while the list is open: {:?} {field_during:?}", round.card);
        assert!(round.during.contains_key("chat-state-room"), "{what}: and the room stands in the middle while the list is open");
        let list = round.list.unwrap_or_else(|| panic!("{what}: the list is drawn: {:?}", names_with(&round.during, "chat-")));
        let foot = list.1 + list.3;
        assert!(list.1 >= -0.5, "{what}: the list does not reach over the head of the pane: {list:?}");
        // What is read of the room under the chip is that the list ends inside the window. The four points between a list and its chip's lower edge are NOT read: they are a gap of the look. The pane
        // here is the whole window, and the library keeps a popup eight points from the window's edge (`LIBRARY_WINDOW_MARGIN`), so a list that is exactly the room under its chip is pushed back over
        // the chip, by four. In a window of the app every card stands at least the gutter (`design::GLASS_GUTTER`, eight points, `one_surface::Margins`) over the window's foot, which is that
        // margin, so the list is not pushed there. That pin of the gap is DELETED.
        match round.way {
            MenuPlace::Below => {
                assert!(foot <= round.height + 0.5, "{what}: a list that opens down ends inside the pane: {foot}");
                assert!(list.1 >= round.card.1 + round.card.3 + MENU_UNDER_CHIP - 0.5, "{what}: and begins under the card that its chip stands in: {list:?} {:?}", round.card);
            }
            _ => assert!(foot <= round.card.1 - MENU_OVER_CHIP + 0.5, "{what}: a list that opens up ends four points over the CARD that its chip stands in: {list:?} {:?}", round.card),
        }
        assert!(list.3 <= round.limit.unwrap_or(round.tall) + 0.5, "{what}: it is as tall as the room it is held to, or as its plan says: {} of {:?} {}", list.3, round.limit, round.tall);
        let rows = names_with(&round.during, "chat-setting-model-");
        assert_eq!(rows.len(), 40, "{what}: every model is a row of the list: {}", rows.len());
        let last = at(&round.during, rows.last().unwrap());
        assert!(last.1 + last.3 > foot + 0.5, "{what}: the list shows the first of forty rows and scrolls to the rest: the last row ends at {} and the list at {foot}", last.1 + last.3);
        assert!(round.moved.is_some_and(|moved| moved >= 20.0), "{what}: a turn of the wheel over the list moves its rows: {:?}", round.moved);
        assert!((field_after.1 - round.card.1).abs() <= 0.5, "{what}: and the field is where it was after the list is shut: {:?} {field_after:?}", round.card);
        assert!(round.after.contains_key("chat-state-room"), "{what}: in the middle");
    }
}
