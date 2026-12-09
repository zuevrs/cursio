//! What a capsule may be (build16_pills, the owner's word of 2026-10-23 17:50, and Cursor's way: a pill says a STATE or a COUNT, "N Working",
//! "Jump to unread"; a choice, a label that is a control and a badge that names a kind are rectangles of the ladder).
//!
//! The survey found 137 places that draw a fully round corner (`rounded_full()` or `design::R_FULL`, which are now the capsule forms of `design::Form`) and turned the 25 that hold a choice, a label that
//! is a control or a badge that names a kind into rectangles (6 up to 26 points tall, 10 from 28: `controls::segmented`, `controls::segment`,
//! `widgets::pill` and 22 more by hand). Each of the 112 that were left then has a row below with its KIND and the reason it stays round (100 now:
//! the selection bar of r71 drew its two as one card with an edge, the model's menu of r72 took the slider and its four away, and `build16_form_calm` of r74
//! turned the eight that waited for it into rectangles; the table is mended to what the code has, which is the way it may go):
//!
//! - words: `state` says how something stands, `count` says a number or a figure that is read and not pressed, `later` is a label that is a control
//!   in a file that another change holds, which becomes a rectangle when that change has landed (the number of them only goes down);
//! - no words: `dot` (under 8 points on its smaller side), `bar` (a track or a bar), `disc` (a disc or a ring of a mark), `icon` (a round button
//!   with an icon and no word on it), `switch` and `slider` (an on/off track, a slider's well and knob);
//! - round by the design of the Shell (the owner's standing word of 2026-10-23: the tab chip and the rail's capsule stay round): `tab` (the chip of a tab, and what is drawn over
//!   or beside it that has its shape: its landing, its ring, its preview) and `plate` (the frame that holds a group of round things). Since the capsule forms of `design::Form` say what they are, these
//!   were counted at last: they were written as a corner worked out from the chip's height, which no grep read.
//!
//! The corner of a round button's keyboard ring is `Corner::CAPSULE`, which is counted as a capsule too (`icon`): when a control becomes a
//! rectangle its ring follows it (`card_stop`), and a capsule that is left in the code must be the ring of a round one.
//!
//! A new capsule fails here until its file has a row that says what it is, and a row that says more than its file has fails too: the table
//! only gets shorter. `src/design.rs` and the files of `src/design/` make the forms, and the unit tests of a file are not read (`programs`).

use super::*;

/// The kinds a capsule that stays may be of.
const KINDS: &[&str] = &["state", "count", "later", "dot", "bar", "disc", "icon", "switch", "slider", "tab", "plate"];

/// The most places that wait for the changes that hold their files (`later`). Every landing takes some off; none is put on. Ten at the survey; the
/// two of the selection bar went when r71 redrew it as a card, and the eight that were left (the usage button, the two pills over the field and the
/// computer and tools chips of the composer's footer in `cursor.rs`, "Send now" in `cards.rs` and the two chips of the composer's bar in
/// `view_hunks.rs`) became rectangles of the ladder when `build16_form_calm` rewrote those files (r74). None waits now, and a new one may not.
const LATER_CAP: usize = 0;

/// The files that hold a `later` place: none since r74 (the three files of the composer's strips, footer and bar were rewritten by
/// `build16_form_calm`).
const LATER_FILES: &[&str] = &[];

/// Every file that draws a capsule: its path, how many of each kind ("dot 7, bar 4"), and why they stay round (or wait).
const CAPSULES: &[(&str, &str, &str)] = &[
    // Mended to the new fact (the ramp of the shimmer says its form once at each end, where it said `R_FULL` once for both): two bars and the two ends of the ramp.
    ("src/chat_states.rs", "bar 3", "the bars of the loading skeleton and the two ends of their shimmer ramp"),
    ("src/chat_ui/scroller.rs", "bar 1", "the thumb of the scroll bar, a bar a few points thick"),
    ("src/controls.rs", "icon 7", "the kit's round icon-only buttons (the disc, the round button and the one in a plate) say their form twice each, the box and the corner that its keyboard ring follows"),
    ("src/settings_ui/tab_icons_preview.rs", "tab 2", "the pictures of a tab chip that the Settings page shows beside its choices: the chip is a capsule, and a list row of the same picture is a control"),
    ("src/tabs.rs", "tab 1", "the chip that follows the pointer while a tab is carried is a capsule at the height of the tab it was"),
    // Mended to the new fact: the colour a person gave a tab (`tab_wash`) lies over the whole pill with the form of the chip, one more capsule of the tab.
    ("src/workspace/bar.rs", "tab 8, icon 1", "the chips of the tabs and their landing and ring are capsules (the bar's design), the colour a person gave a tab lies over its pill in the chip's own form, the two fades at the ends of the strip in its capsule have the round end of that capsule (so that a square corner does not stand out of it), and the round buttons of the bar stand in a plate"),
    ("src/workspace/bar_capsules.rs", "plate 1", "the plate of a group of round things in the bar"),
    ("src/workspace/bar_menu.rs", "count 1", "the number at the menu button's corner: how many buttons the bar had no room for, read and not pressed"),
    ("src/workspace/lights_capsule.rs", "plate 1", "the plate of the window's three round buttons in the bar that hides, as the plates of the groups beside it (b4430)"),
    ("src/workspace/browser_view/native_pane.rs", "tab 1", "the chip of a tab of the browser's own strip is a capsule, as the window's tabs are"),
    ("src/workspace/browser_view/tab_chip.rs", "tab 1", "the chip of a tab of the browser is a capsule, as the window's tabs are"),
    ("src/workspace/strip_capsules.rs", "plate 1", "the plate of a group of round things in the strip"),
    ("src/workspace/strip_landing.rs", "tab 1", "the shade that shows where a carried tab will land has the capsule of the chip it becomes"),
    ("src/workspace/tab_words.rs", "state 1", "the word that a tab says of its agent's state, in a capsule of its own colour"),
    // A new row (the status bead): the nine point disc that says how a tab stands, and the short lit line at its lower rim.
    ("src/widgets/gloss.rs", "disc 1, bar 1", "the status bead, a disc nine points wide lit from above, and the line a point thick where its lower rim catches the light"),
    ("src/chat_ui/btw_panel/card.rs", "icon 1", "the round Send and Stop button at the end of the side question panel's field (one button that is the one or the other), icon only, as the Thread's"),
    ("src/chat_ui/cards.rs", "switch 1, icon 6", "a switch's track and round icon-only buttons (the Stop of a message's corner is the fifth, and the sixth is the ring that the keyboard's stop draws round the field's round control, b4719: mended to the new fact, the ring is a capsule because its button is one); Send now is a rectangle of the ladder since build16_form_calm"),
    ("src/chat_ui/computer_card.rs", "icon 1", "the round close button at the corner of the card of the windows the agent looks at, icon only, as the other round close buttons of a card"),
    // MENDED to the new fact (the ring, its tip and its tray moved to `cursor/tray.rs`, and the menu's own bar and the dots of its three made-up parts went): a round revert arrow and the dot of a to-do are what this file draws.
    ("src/chat_ui/cursor.rs", "icon 1, dot 1", "a round revert arrow and the dot of a to-do; the pills over the field and the chips of the footer are rectangles of the ladder since build16_form_calm"),
    // A new row (the tray of the context ring): the bar of what the agent said, its one piece with two round ends or the first and the last of several, and the dot that starts each row of the tray.
    ("src/chat_ui/cursor/tray.rs", "bar 3, dot 1", "the bar of the context tray, a strip 5 points thick with round ends, and the 8 point dot that starts a row of it"),
    ("src/chat_ui/history_rail.rs", "dot 1", "a tick of the rail, 2 points thick"),
    ("src/chat_ui/media_row.rs", "icon 2", "the round remove button of a thumbnail and its hit box, icon only"),
    ("src/chat_ui/omp_sheets/view.rs", "bar 1", "the three loading bars of a glance that is not there yet, 8 points tall, as the bars of the Thread's loading skeleton"),
    // MENDED to the new fact (the owner's A959, P5): the jump pill is a round arrow with no word (icon), with the count of what is new on its corner (count); the `+` of the field and the
    // button that is Send, or the microphone in its place, are round with an icon only.
    // Mended again to the new fact (his A964e): the round buttons of the field's row are a click box of 28 with a smaller disc drawn in it (0.61 of the row for the `+`, 0.55 for Send and for
    // the microphone in its place, as Cursor's), so the `+` and Send have two round things each now: the box (the shape of the keyboard's ring) and the disc, which for the `+` stands behind the button.
    ("src/chat_ui/render.rs", "icon 5, count 1", "the round arrow to the end, the plus (its button and its disc) and the Send button (its box and its disc) are round with an icon only, and the count on the arrow's corner says a count"),
    ("src/chat_ui/rich.rs", "dot 1", "the ring of a pending step, 7 points"),
    ("src/chat_ui/rich/todo_tray.rs", "disc 2", "the filled mark of the task at work and the ring of a task still to do, 8 points, the marks of the tray's rows"),
    // Mended to the new fact (his A1037b): the box that edits his message ends in the field's own row, so its `+` and its round arrow are round with an icon only, each a click box with a smaller disc drawn
    // in it as the field's are (the `+` box and disc, the Send box and disc).
    ("src/chat_ui/rows.rs", "dot 1, icon 4", "the ring of a pending step, 7 points; the `+` (its box and its disc) and the round arrow (its box and its disc) of the box that edits a message, icon only, as the field's"),
    ("src/chat_ui/side/card.rs", "icon 1", "the round Send and Stop button at the end of the side's field (one button that is the one or the other), icon only, as the Thread's"),
    ("src/chat_ui/slots.rs", "icon 1", "the round overflow button of the composer's bar, icon only"),
    // A new row (the table is mended to the new fact, `pack_adapter_first_start_offline_1203`): the card of a first start that fetches draws its count as a line, as the loading skeleton does.
    ("src/chat_ui/start_card.rs", "bar 2", "the track of the line under the fetch card's words and the part of it that has come, a bar a few points thick"),
    // Mended to the new fact (his A964e): the Stop is a click box of 28 with a smaller disc drawn in it, as Send is: the box (the shape of the keyboard's ring) and the disc.
    ("src/chat_ui/view_draft.rs", "icon 2", "the round Stop button, icon only: its click box and the disc drawn in it"),
    // Mended to the new fact (the chip of what the Thread has off is a chip of the foot row, a rectangle of the ladder as the rest of it): the pill on the top edge of the field is the one capsule left.
    ("src/chat_ui/view_strips.rs", "state 1", "the pill on the top edge of the field says a state"),
    // The plan-left chip of the composer's bar is a rectangle of the ladder since design39 (it opens the card of the plan's limits, as the other chips open their menus), so the figure that was a count is gone.
    ("src/controls/limits_card.rs", "bar 2", "the track and the fill of a window's bar in the card of an agent's plan limits, 6 points thick"),
    ("src/files_list.rs", "dot 1", "the change dot of a row, 6 points"),
    // The find kit (b2692) is the one place that the button which empties the field of a find bar is drawn, for the Terminal's bar and the Thread's: a round button, icon only.
    ("src/find_kit.rs", "icon 1", "the round button that empties the field of a find bar, icon only"),
    ("src/findbar.rs", "icon 1", "the round buttons of the find bar, icon only"),
    ("src/jump_button.rs", "icon 1", "the round jump-to-bottom button of a Terminal pane: an arrow and no word, as the round buttons of the Thread are"),
    ("src/machines.rs", "dot 1", "the status dot of a computer, 7 points"),
    // A new row: the one ring that says an agent is at work, drawn in the corner of a tile, at the head of the rail card and at the foot of a card of the Board.
    ("src/mark.rs", "disc 1", "the hollow ring of work (`work_ring`), the one sign of an agent at work wherever it is said"),
    ("src/palette.rs", "dot 1", "the dots of a colour scheme's swatch, 5 points"),
    ("src/quick_entry_ui.rs", "icon 2", "the round Send button and the remove cross of a file chip, icon only"),
    // MENDED to the new fact (build167, s5): the session cost was the second count, a black chip; it is a word of the card's line of facts now.
    // MENDED to the new fact (design58_rail_modern_look): the state's dot went into the pill of the head (`head.rs`), the person's line is quoted by a bar, and the mark at
    // the corner of a tile is a disc and the ring round it (`corner.rs`).
    // MENDED to the new fact (his A991g): the small dots along the rim of a tile for the panes under it are gone (the tile has ONE dot), and the working dot of a helper moved from the block
    // `Agents` into the list that the one folded row opens: two dots out and one in, so the row is 6 to 5.
    ("src/rail_ui.rs", "count 1, dot 5, bar 5", "the number badge says a count; the rest are dots and bars (the bar that quotes what the person asked among them)"),
    // MENDED to the new fact: the hollow ring of work that stands still is `mark::work_ring`, the one ring that every place saying Working draws, so this file draws two: 3 to 2.
    ("src/rail_ui/corner.rs", "disc 2", "the mark at the corner of a tile: the halo that cuts a disc out of the tile and the ring round it where a person is wanted"),
    // MENDED to the new fact (build_rail_card_inside_one_look, his A992a): the pill that held the state of the head is gone; how the agent stands is a dot and one word in the word's own
    // ink with nothing round them (`head::state`), so the file draws the dot only: 2 to 1.
    ("src/rail_ui/head.rs", "dot 1", "the dot that says how the agent stands at the head of its card, with its word beside it and no pill round them"),
    ("src/rail_ui/runs.rs", "state 1, dot 1", "the chip that says how a run stands, and its dot"),
    ("src/region_ui.rs", "count 1", "the size of the frame (W x H) is a figure that is read and not pressed"),
    ("src/settings_ui/computers.rs", "bar 4, disc 1", "the transfer bar, the load meter and the disc of a step badge"),
    ("src/settings_ui/count_badge.rs", "count 1", "the number on a page of the list of pages that has something to look at, 14 points across"),
    ("src/settings_ui/leave.rs", "state 1", "the badge of a step in the sheets that take Cursio out says how the step stands: a check, an alert, a cross, or nothing yet"),
    ("src/settings_ui/notify_grid.rs", "dot 1", "the dot that says which state a row of the notification grid is, 7 points"),
    ("src/settings_ui/pc_setup_page.rs", "state 1", "the badge of a step on the page that sets this PC up says how the step stands: a check, an alert, or the number of the step"),
    ("src/settings_ui/plugins_page.rs", "state 1", "the plugin status pill says a state"),
    ("src/settings_ui/subscriptions_page/used.rs", "bar 2", "the track and the fill of the share bar of a model or a folder in the Used card, 3 points thick"),
    ("src/settings_ui/tools_page.rs", "disc 1", "the radio ring of a level"),
    ("src/shell.rs", "dot 1", "the breathing dot of a computer that is connecting"),
    ("src/tabs/tear.rs", "bar 1", "the lines of a screen in the picture of the window that a carried tab would become, 5 points thick, as the bars of the loading skeletons"),
    ("src/tsp_cards_view.rs", "dot 1", "a gutter tick of a node card, 4 points wide"),
    ("src/tsp_view.rs", "bar 2", "the progress track and its fill, 4 points"),
    ("src/view.rs", "dot 1", "a gutter mark of a command block, 4 points wide"),
    // MENDED to the new fact: the dot matrix is gone (the mark of work is the creature, drawn as a path), so the file has the round button and the dot.
    ("src/welcome_ui.rs", "dot 1", "the ring of the page's own colour round the dot at the corner of an agent's mark, so that the dot reads against the tile"),
    ("src/widgets.rs", "icon 1, dot 1", "round_button is round with an icon only, and the dot is a dot"),
    ("src/workspace.rs", "dot 1", "the handle of a split divider, 3 points"),
    ("src/workspace/browser_view.rs", "disc 1", "the ring of a click ripple over the page"),
    ("src/workspace/card/branch_block.rs", "disc 1", "the disc or the ring of the verdict's mark and the three points of its dotted line, round by nature"),
    ("src/workspace/card/session_rows.rs", "dot 1", "the dot of a pile of rows"),
    // build51_turn_diff_and_files: the keyboard ring of the turn picker's previous and next buttons, which are round with an icon only (`peek.rs`'s step buttons are the same).
    ("src/workspace/card/turn_group.rs", "icon 1", "the keyboard ring of the turn picker's round previous and next buttons, icon only"),
    ("src/workspace/empty_window.rs", "disc 2", "the ring about the terminal mark of the window with no tab, and the ripple that goes out of it"),
    // MENDED to the new fact (his A1089a): the Files tab has the tree in a column of its own, and the edge that resizes it is a second hairline of the same kind as the panel's own (1 point, 3 when it is held).
    ("src/workspace/files_view.rs", "dot 2", "two hairlines to resize by, 1 point: the edge of the panel and the edge of the tree inside it"),
    // MENDED to the new fact (`fix303`, the overview has one form): the Grid card's state chip and its round close face are gone, and with them the
    // two round things that `workspace/overview.rs` held: it has none left.
    // MENDED to the new fact: the List is gone, and the 4 pt dot that stood in the margin of its rows went with it. The count is the one
    // capsule left in this file.
    ("src/workspace/overview/trays.rs", "count 1", "the count of the cards of a tray, in the head of its lane"),
    // MENDED to the new fact (`design44_park_calm`): the pocket under the pile, a disc half below the foot, is gone. The drop is a slot of 28 points with the corner of
    // the ladder (`R_CONTROL`), a parked pane is a chip of the same height and corner, and the dot of how it stands is `widgets::dot`: `park/` draws no round thing of its own.
    // build54 (g_asleep): the chip `Asleep` is a state said in a word, the seventh state of a head.
    ("src/workspace/pane_view.rs", "state 7, count 1", "the chips of a pane's head say a state or how many are running"),
    // Mended to the new fact (the three dots in the head of a change): the menu of the file is a third round button of the head, so its keyboard ring is a third 999.
    // MENDED to the new fact (the review as one list of cards): the bar over the list, with its round close button, is drawn in `peek/cards_view.rs`, so this file keeps the rings of the
    // step and three-dots buttons: icon 3 to 2, and the close button's ring is the one icon of the new row.
    ("src/workspace/peek.rs", "dot 1, icon 2", "the marker track along a change, 4 points; the keyboard rings of the round step and three-dots buttons, icon only"),
    ("src/workspace/peek/cards_view.rs", "icon 1", "the keyboard ring of the round close button in the bar over the list of cards, icon only"),
    ("src/workspace/rail_menus.rs", "disc 2", "the colour swatch of a tab's mark and its disc"),
    // build130_tab_list_one_list: the split line of the Sessions section went with the section.
    // MENDED to the new fact (design36): the news dot on the filter's button went when the funnel moved from the head to the foot (the rows carry the news), so the
    // one dot left in this file is the resize edge.
    ("src/workspace/sidebar.rs", "dot 1, disc 3", "the resize edge, a dot under 8 points; the ring, the dot and the empty ring of the colour swatches in the menu of a tab"),
    // build124 (tabs_hide): the mark at the left edge of a hidden tab list that says a tab waits, in the colour of the waiting dot.
    ("src/workspace/sidebar_hide.rs", "dot 1", "the mark at the left edge that says a tab waits while the list is hidden, 4 points wide"),
    ("src/workspace/tab_hook.rs", "dot 1", "the drop line, 2 points"),
    // A new row (the capsules of the bar made the lit Update chip a pill in the bar's row, `render_update_mark`): the chip says that what a person uses has a newer version, "Update" or "3 updates".
    ("src/workspace/update_notice.rs", "state 1", "the Update chip in the bar says that something has a newer version, a pill of the row's one thickness beside the chips of the tabs"),
    ("src/workspace/zoom.rs", "state 1, dot 1", "the Zoomed chip says a state, and its dot"),
];

/// The words of a row's kinds as pairs: "icon 4, later 1" is `[("icon", 4), ("later", 1)]`. A word that is no kind, or a number that is not
/// one, gives `Err` with what was read.
fn kinds_of(row: &str) -> Result<Vec<(&str, usize)>, String> {
    row.split(',')
        .map(|part| {
            let (kind, number) = part.trim().split_once(' ').ok_or_else(|| format!("`{part}` is not `kind number`"))?;
            let number = number.trim().parse::<usize>().map_err(|_| format!("`{number}` is not a number"))?;
            match (KINDS.contains(&kind), number) {
                (true, 1..) => Ok((kind, number)),
                _ => Err(format!("`{kind} {number}` is no kind of a capsule that stays, or none of it")),
            }
        })
        .collect()
}

/// Whether the byte before or after a name makes it a longer name (`MANAGER_FULL` is no `R_FULL`).
fn is_name_byte(byte: Option<&u8>) -> bool {
    byte.is_some_and(|byte| byte.is_ascii_alphanumeric() || *byte == b'_')
}

/// What says a capsule in the code: the four capsule forms of the family (`Round` for a dot, a disc or a bar, `Press` for a round button, `Switch` and `Plate`), the capsule corner itself
/// (`Corner::CAPSULE`, which a ring or a wash is handed where its button is round) and the disc that stands in a plate (`design::in_plate()`).
const CAPSULE_NAMES: &[&str] = &["Form::Round", "Form::Press", "Form::Switch", "Form::Plate", "Corner::CAPSULE", "in_plate()"];

/// How many capsules a program draws: each of `CAPSULE_NAMES` as a whole name, in a line that is not a comment or a `use` (the tail of a line after `//` is not read).
fn capsules_in(text: &str) -> usize {
    text.lines()
        .map(str::trim_start)
        .filter(|line| !line.starts_with("//") && !line.starts_with("use ") && !line.starts_with("pub use "))
        .map(|line| {
            let code = line.split("//").next().unwrap_or("");
            let bytes = code.as_bytes();
            CAPSULE_NAMES
                .iter()
                .map(|name| {
                    code.match_indices(name)
                        .filter(|(at, found)| {
                            !(at.checked_sub(1).is_some_and(|before| is_name_byte(bytes.get(before))) || is_name_byte(bytes.get(at + found.len())))
                        })
                        .count()
                })
                .sum::<usize>()
        })
        .sum()
}

#[test]
fn every_capsule_of_the_program_is_in_the_table_with_its_kind_and_a_reason_and_no_row_says_more_than_its_file_has() {
    let mut found = std::collections::BTreeMap::new();
    for (path, text) in programs() {
        // The family defines the pill.
        let drawn = if path == "src/design.rs" || path.starts_with("src/design/") { 0 } else { capsules_in(&text) };
        if drawn > 0 {
            found.insert(path, drawn);
        }
    }
    let mut faults = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (path, row, reason) in CAPSULES {
        if !seen.insert(*path) {
            faults.push(format!("{path} has two rows"));
        }
        if reason.split_whitespace().count() < 5 {
            faults.push(format!("{path}: the reason is not in words: {reason:?}"));
        }
        let drawn = found.get(*path).copied().unwrap_or(0);
        match kinds_of(row) {
            Err(why) => faults.push(format!("{path}: {why}")),
            Ok(kinds) => {
                let said: usize = kinds.iter().map(|(_, number)| number).sum();
                if said > drawn {
                    faults.push(format!("{path}: the row says {said} capsules and the file draws {drawn}: mend the table down"));
                }
                if said < drawn {
                    faults.push(format!("{path}: the file draws {drawn} capsules and the row says {said}: a capsule is a state or a count, or round by nature; say which"));
                }
            }
        }
    }
    for (path, drawn) in &found {
        if !seen.contains(path.as_str()) {
            faults.push(format!(
                "{path} draws {drawn} capsule(s) that no row says: a pill holds a state or a count, and a choice or a label that is a control is a rectangle (`Form::Chip`, `Form::Control`)"
            ));
        }
    }
    assert!(faults.is_empty(), "the capsules of the program are not as the table says:\n{}", faults.join("\n"));
}

// `LATER_CAP` is 0 since r74, where `<=` reads as `==`: the comparison stays a ceiling for the day a place has to wait again.
#[allow(clippy::absurd_extreme_comparisons)]
#[test]
fn the_places_that_wait_for_other_workers_are_where_they_were_and_only_get_fewer() {
    let mut later = 0;
    for (path, row, _) in CAPSULES {
        for (kind, number) in kinds_of(row).unwrap_or_default() {
            if kind == "later" {
                later += number;
                assert!(LATER_FILES.contains(path), "{path} has a place that waits, and no change holds it: it becomes a rectangle");
            }
        }
    }
    assert!(later <= LATER_CAP, "{later} places wait and the cap is {LATER_CAP}: a place that waits is taken off when its change has landed, none is put on");
}

#[test]
fn the_grep_for_capsules_reads_a_call_and_a_radius_of_a_pill_and_leaves_a_comment_a_use_and_a_longer_name() {
    let sample = "\
div().shaped(Form::Round).bg(fill);
    // div().shaped(Form::Press) is said here in words
use crate::design::{Form, SM};
let end = Form::Plate.corner().points();
const MANAGER_ROUND: f32 = 1.0;
let wrong = Form::Rounder;
div().shaped(Form::Switch).child(a).shaped(Form::Card); // Form::Press
self.card_stop(id, button, Corner::CAPSULE, window, cx, f);
let disc = rounded_by(design::in_plate());
let longer = [MyForm::Round, Form::Press2];
";
    assert_eq!(
        capsules_in(sample),
        5,
        "three forms, a form in a let, the corner of a ring and the disc of a plate; not the comment, the use, the longer names or a name that goes on"
    );
    assert_eq!(capsules_in(""), 0);
    assert_eq!(kinds_of("dot 7, bar 4"), Ok(vec![("dot", 7), ("bar", 4)]));
    assert!(kinds_of("dots 7").is_err() && kinds_of("dot 0").is_err() && kinds_of("dot").is_err() && kinds_of("dot x").is_err());
}
