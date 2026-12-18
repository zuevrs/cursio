//! A card or menu of the footer that is open while the look of the window changes (the tools rows of the `+` list, the model menu, the mode menu and
//! the context ring menu: `T3-12`; the card of `Undo off` went with its chip, fix227). The ground of a menu follows the look at once, so words that kept the
//! look of the moment the card opened were white on a white card.

use super::super::cards::{choice_row_element, quiet_label_element};
// Mended for design39: the mode row is the kit's row now (`mode_rows`), and it takes the agent's `mode_look`; a card that names no kind is the row of a dot.
use super::super::mode_rows::mode_row_element;
use super::super::calm::RingTone;
use super::super::cursor::tray::{Buttons, Doors, body as usage_tray, tray_of};
use super::super::cursor::{Compact, Look, Parts};
use super::super::tools_list::{tool_rows, tools_row};
use super::super::view_strips::quiet_row;
use super::*;
use crate::chat::{Choose, Event, How, Quiet, QuietKey, Setting};
use crate::chat_options::ModeRow;

/// What the engine says when the folder is too big for undo to keep it, as the card of `Undo off` says it.
fn undo_off() -> Quiet {
    Quiet {
        word: "Undo off".into(),
        reason: "This folder has more than 50000 files, which is too many for undo to keep.".into(),
        what_to_do: "Open the Thread in a smaller folder.".into(),
        details: "To keep more, raise checkpoints_max_files in the config file.".into(),
    }
}

/// A short turn, with `Undo off` said before it.
fn a_turn_with_undo_off() -> Vec<Event> {
    vec![
        Event::Quiet { key: QuietKey::Undo, quiet: Some(undo_off()) },
        Event::User { text: "tidy the notes".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done, nothing was left over.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

/// A turn that also gives the footer a model chip, a mode chip and a context ring (`T3-12`).
fn a_turn_with_footer_menus() -> Vec<Event> {
    vec![
        Event::Settings {
            items: vec![
                Setting {
                    id: "model".into(),
                    name: "Model".into(),
                    category: "model".into(),
                    note: String::new(),
                    current: "sonnet".into(),
                    choices: vec![
                        Choose { value: "sonnet".into(), name: "Claude Sonnet 4.5".into(), note: "Fast and capable".into(), group: "Anthropic".into() },
                        Choose { value: "opus".into(), name: "Claude Opus 4.1".into(), note: String::new(), group: "Anthropic".into() },
                    ],
                },
                Setting {
                    id: "mode".into(),
                    name: "Mode".into(),
                    category: "mode".into(),
                    note: String::new(),
                    current: "default".into(),
                    choices: vec![
                        Choose { value: "default".into(), name: "Default".into(), note: "Asks before running commands".into(), group: String::new() },
                        Choose { value: "plan".into(), name: "Plan".into(), note: "Reads and plans without editing".into(), group: String::new() },
                    ],
                },
            ],
        },
        Event::Usage { used: 24_000, size: 200_000, cost: None },
        Event::User { text: "tidy the notes".into(), queued: false, files: Vec::new() },
        Event::Said { text: "Done, nothing was left over.".into(), fresh: true },
        Event::Done { how: How::Fine, words: "done".into(), secs: 3 },
    ]
}

/// A row of a card that was built in one look is drawn in the look that the window has by the next frame: the row is the one the menu keeps and
/// asks again for, so it must read the look afresh each time it is asked and not keep the one it was built in. The ink of the card, the colour
/// that its words take where they name none, is the plain one of the look.
#[gpui_kit::test]
fn a_row_of_a_card_that_was_opened_in_one_look_is_drawn_in_the_next_one_when_the_look_changes(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_with_undo_off());
    let (dark, light) = (Theme::new(Appearance::Dark), Theme::new(Appearance::Light));
    assert_ne!(dark.text, light.text, "the two looks have two plain inks, or this proves nothing");
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.set_theme(dark, cx));
        let live = view.read(cx).card_theme.clone();
        // fix227: the card of `Undo off` is gone with its chip, so its words are only the sample of a quiet word here; `quiet_row` is the row of the cards of the words that still have one.
        let (quiet, tools) = (quiet_row(undo_off(), "chat-footer-undo".into(), live.clone()), tools_row(tool_rows(crate::config::ChatTools::Panes, &[], None), live));
        assert_eq!(quiet(window, cx).style().text.color, Some(dark.text), "the card of a quiet word, opened in Dark");
        assert_eq!(tools(window, cx).style().text.color, Some(dark.text), "the Tools popover, opened in Dark");
        view.update(cx, |view, cx| view.set_theme(light, cx));
        assert_eq!(quiet(window, cx).style().text.color, Some(light.text), "the same row, asked again after the look changed to Light");
        assert_eq!(tools(window, cx).style().text.color, Some(light.text), "the same popover row, asked again after the look changed to Light");
        view.update(cx, |view, cx| view.set_theme(dark, cx));
        assert_eq!(quiet(window, cx).style().text.color, Some(dark.text), "and back to Dark");
    })
    .unwrap();
}

/// The rows of the model menu, the mode menu and the context ring menu (`T3-12`) read `card_theme` on every frame they are drawn, so a menu
/// opened in Dark draws in Light as soon as the look switches.
#[gpui_kit::test]
fn the_model_menu_mode_menu_and_context_ring_rows_follow_the_look_when_it_changes_while_open(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_with_footer_menus());
    let (dark, light) = (Theme::new(Appearance::Dark), Theme::new(Appearance::Light));
    assert_ne!(dark.text, light.text);
    assert_ne!(dark.text_faint, light.text_faint);
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| view.set_theme(dark, cx));
        let live = view.read(cx).card_theme.clone();
        let model_row = choice_row_element("model", "sonnet", "Claude Sonnet 4.5", Some("Fast and capable"), true, live.clone());
        let group_row = quiet_label_element("Anthropic", "chat-model-group-anthropic".into(), live.clone());
        let mode_row = mode_row_element(
            "mode",
            &ModeRow { value: "default".into(), title: "Default".into(), note: "Asks before running commands".into(), current: true },
            crate::vendors::NO_MODE_LOOK,
            None,
            live.clone(),
        );
        // Mended to the new fact: the tray is one body with the compact button inside it (the button of the product's own, drawn from the look of each frame), so the one body is held to the look; the
        // compact row that was a line of its own is gone with its function.
        // And the doors carry the buttons as the Thread has them now (`Buttons`, in the cell that the Thread writes at every frame), and not a copy of them.
        let buttons = std::rc::Rc::new(std::cell::Cell::new(Buttons { compact: Compact::Row { wait: None, word: "compact" }, parts: Parts::No, look: Look::Idle }));
        let doors = Doors { buttons, seen: Default::default(), ui: Default::default(), view: view.downgrade(), menu: WeakEntity::new_invalid() };
        let used_row = usage_tray(tray_of(&chat::Usage { used: 24_000, size: 200_000, cost: None }, None), RingTone::Calm, live, doors);

        assert_eq!(model_row(window, cx).style().text.color, Some(dark.text), "model choice row in Dark");
        assert_eq!(group_row(window, cx).style().text.color, Some(dark.text_faint), "model group label in Dark");
        assert_eq!(mode_row(window, cx).style().text.color, Some(dark.text), "mode row in Dark");
        assert_eq!(used_row(window, cx).style().text.color, Some(dark.text), "context ring value row in Dark");

        view.update(cx, |view, cx| view.set_theme(light, cx));
        assert_eq!(model_row(window, cx).style().text.color, Some(light.text), "model choice row after switching to Light");
        assert_eq!(group_row(window, cx).style().text.color, Some(light.text_faint), "model group label after switching to Light");
        assert_eq!(mode_row(window, cx).style().text.color, Some(light.text), "mode row after switching to Light");
        assert_eq!(used_row(window, cx).style().text.color, Some(light.text), "context ring value row after switching to Light");

        view.update(cx, |view, cx| view.set_theme(dark, cx));
        assert_eq!(model_row(window, cx).style().text.color, Some(dark.text), "model choice row back in Dark");
        assert_eq!(mode_row(window, cx).style().text.color, Some(dark.text), "mode row back in Dark");
        assert_eq!(used_row(window, cx).style().text.color, Some(dark.text), "context ring value row back in Dark");
    })
    .unwrap();
}

// fix227 (the owner's A612): the test of the card of `Undo off` that stayed open, with its words, when the look changed went with the card (it was the card of the last chip of the row
// over the field, fix186 t4, b770, and there is no such chip now). What the cards read on each frame, `card_theme`, is still pinned by the tests above and below.

/// The model menu, mode menu and context ring menu stay open with their rows drawn when the look changes while they are open (`T3-12`).
#[gpui_kit::test]
fn open_footer_menus_stay_open_with_their_rows_drawn_when_the_look_changes(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_with_footer_menus());
    let (dark, light) = (Theme::new(Appearance::Dark), Theme::new(Appearance::Light));
    // Mended for `build16_form_calm`: the mode that is the usual is no chip of the bar, it is a row of the model's first menu, so the list of models and the list of the mode are
    // reached through the chip of the model, beside their rows. Mended again for the owner's A870 (`design57`): the context has no row of that menu, its card opens from the ring. And for
    // the owner's A1399: the mode is a row of that menu for every agent, so the chip of the model opens the menu and not the list of the models at once.
    for (trigger, row, expected_probe, next_theme) in [
        ("chat-model-picker", Some("chat-model-row-model"), "chat-setting-model-sonnet", light),
        ("chat-model-picker", Some("chat-opt-mode"), "chat-setting-mode-default", dark),
        ("chat-context-ring", None, "chat-usage-compact", light),
    ] {
        // The menu of the case before is gone after the update that pressed Escape, not in it: it is shut in a step of its own.
        handle.update(cx, |_, window, cx| super::menus_and_slash::close_menu(window, cx)).unwrap();
        handle
            .update(cx, |_, window, cx| {
                click_on(window, cx, trigger);
                drawn_boxes(window, cx);
                if let Some(row) = row {
                    click_on(window, cx, row);
                }
                let boxes = drawn_boxes(window, cx);
                assert!(boxes.contains_key(expected_probe), "{expected_probe} is open after clicking {trigger} and {row:?}: {:?}", boxes.keys().collect::<Vec<_>>());
                view.update(cx, |view, cx| view.set_theme(next_theme, cx));
                let after = drawn_boxes(window, cx);
                assert!(after.contains_key(expected_probe), "{expected_probe} stays drawn after theme switch: {:?}", after.keys().collect::<Vec<_>>());
                assert_eq!(view.read(cx).card_theme.get(), next_theme);
            })
            .unwrap();
    }
}
