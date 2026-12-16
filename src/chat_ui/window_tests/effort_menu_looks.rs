//! The nine looks of the block inside the model's first menu (`build43_effort_in_menu`): whichever agent it is, the block stands in the panel, its
//! track is as wide as the cells were made for (the cells stand on a grid of `PITCH` points: 264 points at 5.5 a cell are 48 columns; the cell was 6 points
//! and 44 columns until `build64_effort_show_details` s2 measured the post's grid at 5.45 points a column, and 5.5 is the pitch that keeps the 48 of `MOST_COLS`),
//! and the head says its title and the lit level's name between the block's two airs, the name of the top stop included (Claude's `Ultrathink` is
//! the word of its top stop). What the show looks like in Dark and Light is in the pictures `golden_effort_menu_*`; here is what a picture cannot say.

use super::effort_card::{FIVE, settings_with, without_motion};
use super::effort_menu_block::{menu_as, within};
use super::*;
use crate::chat_ui::effort_card::{CARD_PAD, CARD_W, PITCH};

/// The nine agents of the cards of `vendors`, as each calls itself.
const NINE: [&str; 9] = ["Claude Code", "Codex", "Cursor Agent", "Gemini CLI", "Grok", "OpenCode", "omp", "Pi", "dsh"];

/// A name that an agent might give a level in words: longer than the head holds, with a family of emoji in it at the place where it is cut.
const LONG: &str = "Maximum depth for the hardest problems \u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466} only";

#[gpui_kit::test]
fn every_agents_block_is_inside_its_panel_with_the_track_the_show_is_made_for_and_the_name_between_the_airs(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    without_motion(cx, |cx| {
        for who in NINE {
            // The handle is at the top stop, where the look's own word and the show are on.
            let boxes = menu_as(cx, handle, &terminal, &view, who, &settings_with(&FIVE, "max"));
            let (menu, card, track) = (*boxes.get("chat-model-menu").unwrap_or_else(|| panic!("{who}: the menu")), boxes["chat-effort-card"], boxes["chat-effort-track"]);
            assert!(within(card, menu), "{who}: the block is inside the panel: {card:?} {menu:?}");
            assert!((card.2 - CARD_W).abs() <= 0.5, "{who}: the block is as wide as it is made: {card:?}");
            let way = CARD_W - 2.0 * CARD_PAD;
            assert!((track.2 - way).abs() <= 1.0 && (track.0 - card.0 - CARD_PAD).abs() <= 1.0, "{who}: the track is the block less its air: {track:?} in {card:?}");
            // MENDED for build64 s2: the pitch is the video's 5.5 points (was 6), so the 264 points of the track are 48 columns (were 44).
            // MENDED to the new fact, over its line: the grid's columns were counted by `engine::columns_for`, which is gone with the grid that filled the whole track; the cells
            // of the track stand on a grid of `PITCH` points, so the columns that the width holds are the width over the pitch.
            assert_eq!((track.2 / PITCH).floor() as usize, 48, "{who}: the cells have the columns they were made with at this width: {track:?}");
            let (title, name) = (boxes["chat-effort-title"], boxes["chat-effort-name"]);
            assert!(title.0 >= card.0 + CARD_PAD - 0.5 && title.0 + title.2 <= name.0 + 0.5, "{who}: the title is at the left of the name: {title:?} {name:?}");
            assert!(name.0 + name.2 <= card.0 + card.2 - CARD_PAD + 0.5, "{who}: the name ends inside the air of the block: {name:?} in {card:?}");
        }
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
}

#[gpui_kit::test]
fn a_name_that_is_longer_than_the_head_holds_is_cut_and_stays_inside_it(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, vec![]);
    let levels = [("low", "Low", ""), ("medium", "Medium", ""), ("high", "High", ""), ("xhigh", "Extra High", ""), ("max", LONG, "")];
    without_motion(cx, |cx| {
        let boxes = menu_as(cx, handle, &terminal, &view, "Codex", &settings_with(&levels, "max"));
        let (card, name) = (boxes["chat-effort-card"], boxes["chat-effort-name"]);
        assert!(name.0 + name.2 <= card.0 + card.2 - CARD_PAD + 0.5, "the long name ends inside the air of the block: {name:?} in {card:?}");
        // A name that was cut is as wide as twenty letters at most, a third of the head at the least to be a name at all.
        assert!(name.2 > 60.0 && name.2 < card.2 - 2.0 * CARD_PAD - 60.0, "the cut name takes a part of the head and leaves room for the rest: {name:?}");
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
}
