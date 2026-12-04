//! The arrow in the head of the block that puts the level back on the agent's own default (`build43_effort_in_menu`, the arrow of the mock of
//! `design17_first_run_and_menu`): it is there only where the agent has a stop of its own to go back to (Claude's Default, OpenCode's Default, omp's Auto,
//! dsh's Provider default; Codex, Cursor Agent and pi name none) and the level is not that stop; one press asks the agent for that stop by the path of a
//! press on the stop itself; and the name of the level, whatever its length, ends before it.

use super::effort_card::{settings_with, without_motion};
use super::effort_menu_block::menu_as;
use super::*;
use crate::chat_options;
use crate::testkit::chat_options::fixtures;
use crate::chat_ui::effort_card::{CARD_PAD, STRIP_PAD, Stops};

/// A name that an agent might give a level in words, longer than the head holds, with a family of emoji in it where it is cut.
const LONG: &str = "Maximum depth for the hardest problems \u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466} only";

/// The agents of the cards with the settings that their own fixtures say, and whether the agent names a default stop.
fn agents() -> Vec<(&'static str, Vec<chat::Setting>, bool)> {
    vec![
        ("Claude", fixtures::learned(&fixtures::claude_code()), true),
        ("OpenCode", fixtures::learned(&fixtures::opencode()), true),
        ("omp", fixtures::learned(&fixtures::omp_reasoning()), true),
        ("dsh", fixtures::learned(&fixtures::dsh()), true),
        ("Codex", fixtures::learned(&fixtures::codex()), false),
        ("Cursor", fixtures::learned(&fixtures::cursor_select()), false),
        ("pi", fixtures::learned(&fixtures::pi()), false),
    ]
}

fn stops_of(who: &str, items: &[chat::Setting]) -> Stops {
    Stops::of(&chat_options::footer(who, items).model.unwrap_or_else(|| panic!("{who}: a model control"))).unwrap_or_else(|| panic!("{who}: a track for its levels"))
}

/// The settings of an agent with its levels at `value`.
fn at_level(who: &str, items: &[chat::Setting], value: &str) -> Vec<chat::Setting> {
    let id = stops_of(who, items).id;
    let mut items = items.to_vec();
    items.iter_mut().find(|setting| setting.id == id).expect("the setting of the levels").current = value.into();
    items
}

#[gpui_kit::test]
fn the_arrow_is_in_the_head_only_where_the_agent_has_a_default_and_the_level_is_not_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        let (mut with, mut without) = (0, 0);
        for (who, items, has_default) in agents() {
            let stops = stops_of(who, &items);
            assert_eq!(stops.default.is_some(), has_default, "{who}: whether the agent names a default stop");
            for (index, stop) in stops.stops.iter().enumerate() {
                let boxes = menu_as(cx, handle, &terminal, &view, who, &at_level(who, &items, &stop.value));
                let (card, track) = (*boxes.get("chat-effort-card").unwrap_or_else(|| panic!("{who}: the block")), boxes["chat-effort-track"]);
                let wanted = stops.default.is_some_and(|default| default != index);
                assert_eq!(boxes.contains_key("chat-effort-reset"), wanted, "{who} at `{}`: the arrow is there only off the default stop of an agent that has one", stop.label);
                if !wanted {
                    without += 1;
                    continue;
                }
                with += 1;
                let (arrow, name) = (boxes["chat-effort-reset"], boxes["chat-effort-name"]);
                assert!((arrow.2 - 22.0).abs() <= 0.5 && (arrow.3 - 22.0).abs() <= 0.5, "{who}: a square of 22 points: {arrow:?}");
                assert!((arrow.0 + arrow.2 - (card.0 + card.2 - CARD_PAD)).abs() <= 1.0, "{who}: at the right end of the head: {arrow:?} in {card:?}");
                assert!(arrow.1 >= card.1 + STRIP_PAD - 0.5 && arrow.1 + arrow.3 <= track.1, "{who}: in the head, over the track: {arrow:?} {track:?}");
                assert!(name.0 + name.2 <= arrow.0 - 2.0, "{who} at `{}`: the name ends before the arrow: {name:?} {arrow:?}", stop.label);
            }
        }
        assert!(with >= 12 && without >= 12, "levels with the arrow and levels without it were looked at: {with} {without}");
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
}

#[gpui_kit::test]
fn a_press_on_the_arrow_asks_for_the_default_as_a_press_on_its_stop_does_and_the_menu_stays(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let items = fixtures::learned(&fixtures::claude_code());
    let stops = stops_of("Claude", &items);
    let default = stops.default.expect("Claude names a default");
    let high = stops.stops.iter().find(|stop| stop.label == "High").expect("a High").value.clone();
    let asked = stops.stops[default].value.clone();
    without_motion(cx, |cx| {
        menu_as(cx, handle, &terminal, &view, "Claude", &at_level("Claude", &items, &high));
        super::forget_told();
        let after = cx
            .update_window(handle, |_, window, cx| {
                click_on(window, cx, "chat-effort-reset");
                drawn_again(window, cx)
            })
            .unwrap();
        let by_arrow = super::said_so();
        assert_eq!(by_arrow, [chat::Input::Set { id: stops.id.clone(), value: asked.clone() }], "the arrow asks for the default stop, once");
        assert!(after.contains_key("chat-model-menu") && after.contains_key("chat-effort-card"), "the menu stays: {:?}", names_with(&after, "chat-"));
        assert!(!after.contains_key("chat-effort-reset"), "the handle is on the default stop and the arrow has nothing to do: {:?}", names_with(&after, "chat-effort"));
        let (track, handle_box) = (after["chat-effort-track"], after["chat-effort-handle"]);
        assert!(handle_box.0 + handle_box.2 / 2.0 < track.0 + 30.0, "the handle is at the first stop, the default of Claude: {handle_box:?} {track:?}");

        // The same level by a press on the stop: the very same request.
        menu_as(cx, handle, &terminal, &view, "Claude", &at_level("Claude", &items, &high));
        super::forget_told();
        cx.update_window(handle, |_, window, cx| {
            click_on(window, cx, &format!("chat-effort-stop-{default}"));
            drawn_again(window, cx)
        })
        .unwrap();
        assert_eq!(super::said_so(), by_arrow, "a press on the stop asks the same");
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
}

#[gpui_kit::test]
fn the_name_of_the_level_ends_before_the_arrow_whatever_it_is_called(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let levels = [("default", "Default", ""), ("low", "Low", ""), ("medium", "Medium", ""), ("high", "High", ""), ("max", LONG, "")];
    without_motion(cx, |cx| {
        let claude = fixtures::learned(&fixtures::claude_code());
        for (case, items) in [("Claude's top word", at_level("Claude", &claude, "max")), ("a name in words", settings_with(&levels, "max"))] {
            let boxes = menu_as(cx, handle, &terminal, &view, "Claude", &items);
            let (arrow, name, card) = (boxes["chat-effort-reset"], boxes["chat-effort-name"], boxes["chat-effort-card"]);
            assert!(name.0 + name.2 <= arrow.0 - 4.0, "{case}: the name ends before the arrow, with air between: {name:?} {arrow:?}");
            assert!(arrow.0 + arrow.2 <= card.0 + card.2 - CARD_PAD + 0.5, "{case}: the arrow is inside the block's air: {arrow:?} in {card:?}");
        }
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
}
