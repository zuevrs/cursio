//! The settings sheet of the agents other than omp stands on the anatomy of a card (`design::card`): the sheet's padding on the head, the
//! page and the foot, every part of the page from the one left edge, the doors in the foot at the bottom right with the main one last,
//! and the lists in rows of `ROW` that stand `ROW_GAP` apart. Each of these was different before the sheet took the anatomy (a head of
//! 22, rows inset by 8, 12 and 20 points, the doors inside the well of the file), so each assertion fails on the old sheet.

use super::agent_sheet::{boxed, names, open, resize, thread_of};
use super::*;
use crate::agent_sheet::test_home::TestHome;
use crate::design::card as anatomy;

/// A home of Codex with what the sheet draws in every part: a file with keys, two servers and a rule file in the project.
fn a_home_with_every_part(name: &str) -> TestHome {
    let home = TestHome::new(name);
    home.write(
        ".codex/config.toml",
        "model = \"gpt-5\"\napproval_policy = \"on-request\"\nsandbox_mode = \"workspace-write\"\n\n[mcp_servers.cursio]\ncommand = \"/opt/cursio\"\nargs = [\"mcp\"]\n\n[mcp_servers.files]\ncommand = \"npx\"\nargs = [\"-y\", \"@modelcontextprotocol/server-filesystem\"]\n",
    );
    home.write("project/AGENTS.md", "Use tabs.\nRun the tests.\n");
    home
}

/// Two places are the same place: the window reports them to half a point.
fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.6
}

/// The library's button reports the box of what it holds, inside the 14 points of side padding that `widgets::button` gives it: the box
/// of the button itself is that many wider at each side.
const BUTTON_SIDE: f32 = 14.0;

#[gpui_kit::test]
fn every_part_of_the_page_stands_at_the_one_left_edge_of_the_card_at_every_width(cx: &mut TestAppContext) {
    let home = a_home_with_every_part("sheet-card-edge");
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    for width in [990.0_f32, 520.0] {
        resize(cx, handle, width, 700.0);
        open(cx, handle, &view);
        // The foot runs the card's width, so it is the card's own box in x.
        let (card_x, _, card_w, _) = boxed(cx, handle, "agent-foot");
        let edge = card_x + anatomy::SHEET_PAD;
        for name in [
            "agent-head-file",
            "agent-file",
            "agent-head-settings",
            "agent-row-approval",
            // The words of the row that only shows (the model), and the control of the row that writes (the approval).
            "agent-value-model",
            "agent-sheet-codex-approval",
            "agent-head-servers",
            "agent-server-cursio",
            "agent-head-rules",
            "agent-rule-0",
        ] {
            let (x, ..) = boxed(cx, handle, name);
            assert!(close(x, edge), "{width}: {name} begins at {x} and the sheet's one left edge is {edge}");
        }
        // The page's scroll runs the card's width, so its bar is at the card's edge and not inside the padding.
        let (page_x, _, page_w, _) = boxed(cx, handle, "agent-page");
        assert!(close(page_x, card_x) && close(page_w, card_w), "{width}: the page runs the card's width: {page_x} {page_w} in {card_x} {card_w}");
        // And what a row says stands under its label, from the same edge, whatever the width.
        let (_, row_y, row_w, _) = boxed(cx, handle, "agent-row-model");
        let (value_x, value_y, value_w, _) = boxed(cx, handle, "agent-value-model");
        assert!(close(value_x, edge) && value_y > row_y + 12.0, "{width}: the words are under their label, at its edge: {value_x},{value_y} in the row at {edge},{row_y}");
        assert!(value_x + value_w <= edge + row_w + 0.5, "{width}: and do not run out of the row");
    }
}

#[gpui_kit::test]
fn the_head_has_the_padding_and_the_close_button_stands_at_the_top_right(cx: &mut TestAppContext) {
    let home = a_home_with_every_part("sheet-card-head");
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    for width in [990.0_f32, 520.0] {
        resize(cx, handle, width, 700.0);
        open(cx, handle, &view);
        let (card_x, _, card_w, _) = boxed(cx, handle, "agent-foot");
        let (title_x, title_y, _, title_h) = boxed(cx, handle, "agent-title");
        let (close_x, close_y, close_w, _) = boxed(cx, handle, "agent-close");
        assert!(close(close_x + close_w, card_x + card_w - anatomy::SHEET_PAD), "{width}: the close button is the padding in from the card's right edge: {close_x} {close_w}");
        assert!(close(close_y, title_y), "{width}: and level with the top of the name: {close_y} {title_y}");
        // The name is the head of the anatomy: its line of 20 and under it the line of 16 that says how the card stands.
        assert!(close(title_h, anatomy::HEAD_LINE + 2.0 + anatomy::SUB_LINE), "{width}: the head is a name over a line of how it stands: {title_h}");
        // A tile of 32 points, and the anatomy's gap, come before the name.
        assert!(close(title_x, card_x + anatomy::SHEET_PAD + 32.0 + anatomy::GAP), "{width}: the name follows the tile: {title_x}");
    }
}

#[gpui_kit::test]
fn the_doors_are_the_foot_at_the_bottom_right_and_the_config_file_the_main_one_is_last(cx: &mut TestAppContext) {
    let home = a_home_with_every_part("sheet-card-foot");
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    for width in [990.0_f32, 520.0] {
        resize(cx, handle, width, 700.0);
        open(cx, handle, &view);
        let (card_x, card_y, card_w, card_h) = boxed(cx, handle, "agent-foot");
        let (file_x, file_y, file_w, file_h) = boxed(cx, handle, "agent-open-file");
        let (folder_x, folder_y, folder_w, folder_h) = boxed(cx, handle, "agent-open-folder");
        assert!(file_x > folder_x, "{width}: the main door, the config file, stands last: {file_x} after {folder_x}");
        assert!(
            close(file_x + file_w + BUTTON_SIDE, card_x + card_w - anatomy::SHEET_PAD),
            "{width}: at the right, the padding in from the card's edge: {file_x} {file_w} in {card_x} {card_w}"
        );
        assert!(
            close(folder_x + folder_w + BUTTON_SIDE + anatomy::GAP + BUTTON_SIDE, file_x),
            "{width}: the doors are GAP apart: {folder_x} {folder_w} then {file_x}"
        );
        assert!(close(file_y, folder_y) && close(file_h, folder_h), "{width}: in one row");
        // The foot's own bottom is the card's, and its doors are the padding up from it (the foot is the box that ends where the card does).
        assert!(close(file_y + file_h, card_y + card_h - anatomy::SHEET_PAD), "{width}: at the bottom, the padding up from the card's edge: {file_y} {file_h} in {card_y} {card_h}");
        // The doors are not in the well of the file any more: it holds the place and what is known of the file.
        let (_, well_y, _, well_h) = boxed(cx, handle, "agent-file");
        assert!(file_y > well_y + well_h, "{width}: the doors are under the page and not in the file's well: {file_y} vs {well_y} {well_h}");
    }
}

#[test]
fn the_last_door_of_the_foot_is_a_tone_and_the_folders_is_a_word_only_while_a_file_door_stands_after_it() {
    use crate::chat_ui::agent_sheet::door_kinds;
    use crate::widgets::Kind;
    assert_eq!(door_kinds(true), (Kind::Quiet, Kind::Secondary), "the folder is a word and the file, the main door, a tone");
    assert_eq!(door_kinds(false).0, Kind::Secondary, "with no file the folder is the foot's one door, and so its main one");
}

#[gpui_kit::test]
fn the_servers_and_the_rules_are_a_list_of_rows_of_the_anatomy(cx: &mut TestAppContext) {
    let home = a_home_with_every_part("sheet-card-list");
    let (_guard, handle, _terminal, view) = thread_of(cx, "Codex", &home);
    resize(cx, handle, 990.0, 700.0);
    open(cx, handle, &view);
    let drawn = names(cx, handle);
    assert!(drawn.iter().any(|name| name == "agent-server-files"), "{drawn:?}");
    let (_, cursio_y, _, cursio_h) = boxed(cx, handle, "agent-server-cursio");
    let (_, files_y, _, files_h) = boxed(cx, handle, "agent-server-files");
    assert!(close(cursio_h, anatomy::ROW) && close(files_h, anatomy::ROW), "a row of a list is ROW high: {cursio_h} {files_h}");
    assert!(close(files_y, cursio_y + cursio_h + anatomy::ROW_GAP), "and the rows stand ROW_GAP apart: {cursio_y} {cursio_h} then {files_y}");
    let (_, _, _, rule_h) = boxed(cx, handle, "agent-rule-0");
    assert!(close(rule_h, anatomy::ROW), "a rule file's row is ROW high too: {rule_h}");
}
