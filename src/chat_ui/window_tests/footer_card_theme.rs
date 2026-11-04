//! A card or menu of the footer that is open while the look of the window changes (the card of `Undo off`, the popover of the Tools chip,
//! the model menu, the mode menu and the context ring menu: `T3-12`). The ground of a menu follows the look at once, so words that kept the
//! look of the moment the card opened were white on a white card.

use super::super::cards::{choice_row_element, mode_row_element, quiet_label_element};
use super::super::cursor::{tools_row, usage_breakdown_row, usage_compact_row, usage_value_row};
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
        let (quiet, tools) = (quiet_row(undo_off(), "chat-footer-undo".into(), live.clone()), tools_row(vec!["cursio".into()], live));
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
            live.clone(),
        );
        let breakdown_row = usage_breakdown_row((50, 30, 20), 12.0, live.clone());
        let used_row = usage_value_row("Used", "24,000 tokens".into(), "chat-usage-used", live.clone());
        let compact_row = usage_compact_row(live);

        assert_eq!(model_row(window, cx).style().text.color, Some(dark.text), "model choice row in Dark");
        assert_eq!(group_row(window, cx).style().text.color, Some(dark.text_faint), "model group label in Dark");
        assert_eq!(mode_row(window, cx).style().text.color, Some(dark.text), "mode row in Dark");
        assert_eq!(breakdown_row(window, cx).style().text.color, Some(dark.text), "context ring breakdown in Dark");
        assert_eq!(used_row(window, cx).style().text.color, Some(dark.text), "context ring value row in Dark");
        assert_eq!(compact_row(window, cx).style().text.color, Some(dark.text), "context ring compact row in Dark");

        view.update(cx, |view, cx| view.set_theme(light, cx));
        assert_eq!(model_row(window, cx).style().text.color, Some(light.text), "model choice row after switching to Light");
        assert_eq!(group_row(window, cx).style().text.color, Some(light.text_faint), "model group label after switching to Light");
        assert_eq!(mode_row(window, cx).style().text.color, Some(light.text), "mode row after switching to Light");
        assert_eq!(breakdown_row(window, cx).style().text.color, Some(light.text), "context ring breakdown after switching to Light");
        assert_eq!(used_row(window, cx).style().text.color, Some(light.text), "context ring value row after switching to Light");
        assert_eq!(compact_row(window, cx).style().text.color, Some(light.text), "context ring compact row after switching to Light");

        view.update(cx, |view, cx| view.set_theme(dark, cx));
        assert_eq!(model_row(window, cx).style().text.color, Some(dark.text), "model choice row back in Dark");
        assert_eq!(mode_row(window, cx).style().text.color, Some(dark.text), "mode row back in Dark");
        assert_eq!(used_row(window, cx).style().text.color, Some(dark.text), "context ring value row back in Dark");
    })
    .unwrap();
}

/// A card that is open when the look changes stays open, says the same words, and the view has the new look for it to read.
#[gpui_kit::test]
fn the_card_that_is_open_when_the_look_changes_stays_open_with_its_words_and_the_view_keeps_the_look_for_it(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_with_undo_off());
    let light = Theme::new(Appearance::Light);
    handle
        .update(cx, |_, window, cx| {
            // The card of `Undo off` is the card of the last chip of the row over the field now (fix186 t4, b770).
            click_on(window, cx, "chat-foot-chip-undo");
            let boxes = drawn_boxes(window, cx);
            assert!(boxes.contains_key("chat-foot-card-undo-reason"), "the card is open: {:?}", boxes.keys().collect::<Vec<_>>());
            view.update(cx, |view, cx| view.set_theme(light, cx));
            let after = drawn_boxes(window, cx);
            for part in ["chat-foot-card-undo-reason", "chat-foot-card-undo-todo", "chat-foot-card-undo-details"] {
                assert!(after.contains_key(part), "{part} is still drawn after the look changed: {:?}", after.keys().collect::<Vec<_>>());
            }
            assert_eq!(view.read(cx).card_theme.get(), light, "the look the card reads on each frame is the new one");
        })
        .unwrap();
}

/// The model menu, mode menu and context ring menu stay open with their rows drawn when the look changes while they are open (`T3-12`).
#[gpui_kit::test]
fn open_footer_menus_stay_open_with_their_rows_drawn_when_the_look_changes(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, a_turn_with_footer_menus());
    let (dark, light) = (Theme::new(Appearance::Dark), Theme::new(Appearance::Light));
    // Mended for `build16_form_calm`: the mode that is the usual and a context that is 12 per cent full are no chips of the bar, they are rows of
    // the model's first menu, so all three menus are reached through the chip of the model: the list of models, and the lists of the mode and
    // of the context beside their rows below the second hairline. The lists are the ones their chips open.
    for (trigger, row, expected_probe, next_theme) in [
        ("chat-model-picker", "chat-model-row-model", "chat-setting-model-sonnet", light),
        ("chat-model-picker", "chat-model-row-mode", "chat-setting-mode-default", dark),
        ("chat-model-picker", "chat-model-row-usage", "chat-usage-compact", light),
    ] {
        // The menu of the case before is gone after the update that pressed Escape, not in it: it is shut in a step of its own.
        handle.update(cx, |_, window, cx| super::menus_and_slash::close_menu(window, cx)).unwrap();
        handle
            .update(cx, |_, window, cx| {
                click_on(window, cx, trigger);
                drawn_boxes(window, cx);
                click_on(window, cx, row);
                let boxes = drawn_boxes(window, cx);
                assert!(boxes.contains_key(expected_probe), "{expected_probe} is open after clicking {trigger} and {row}: {:?}", boxes.keys().collect::<Vec<_>>());
                view.update(cx, |view, cx| view.set_theme(next_theme, cx));
                let after = drawn_boxes(window, cx);
                assert!(after.contains_key(expected_probe), "{expected_probe} stays drawn after theme switch: {:?}", after.keys().collect::<Vec<_>>());
                assert_eq!(view.read(cx).card_theme.get(), next_theme);
            })
            .unwrap();
    }
}
