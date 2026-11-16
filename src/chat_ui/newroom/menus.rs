//! How tall a menu of the footer is, said from what it is made of before it is open. The field of an empty Thread stands in the middle of the
//! pane, and a menu that is over its chip must not reach over the head of the pane (`menu_place`). Until now a menu was not measured and was
//! taken to be as tall as a menu can be (`MENU_HIGH`, 360 points), so the field came down for every menu in a pane lower than about 720
//! points, and the menus of the footer are rarely over 260. The plan of each menu is data (the rows of the model, the rows of the mode, the
//! values of an option), so its height is arithmetic: what the plan says is laid out the way the menu lays it out (a row, the gap, a hairline,
//! the block of levels), and a note is counted in lines that are taken to be as many as its words can come to, never fewer, so a height is
//! never short of the one that is drawn. A window test holds each of them to the menu that is drawn, for every agent of the fixtures.

use super::*;
use crate::chat_options::{ModeControl, ModelControl, OtherControl, OtherKind};
use crate::controls::card_kit;

/// What a menu of the component library puts round its rows: its padding (4) and its edge (1), at the top and at the foot.
const LIBRARY_AROUND: f32 = 10.0;
/// What the first menu of the model puts round its rows: its padding (`model_menu::PAD`, 4) and its edge (1), at the top and at the foot.
const FIRST_AROUND: f32 = 10.0;
/// What stands between two rows of either menu (the library's gap, and the first menu's `gap_y`).
const BETWEEN: f32 = 2.0;
/// A hairline of the first menu with its air: one point of line and two over it and under it.
const RULE: f32 = 5.0;
/// How tall the strip of the levels is where the agent words none of its levels: its air, the title and the level's name on one line, and the track
/// (`effort_card::STRIP_BLOCK`; a window test holds it to the strip that is drawn). It was 120 with `Faster`, `Smarter` and `Recommended` under and over the track.
const EFFORT_BLOCK: f32 = effort_card::STRIP_BLOCK;
/// What the block keeps under the track where the agent words its levels: two lines of the small print (`effort_card::card`, `room`), so that the block is
/// as tall on a level with a short note as on one with a long one.
const EFFORT_NOTE: f32 = 2.0 * MENU_SMALL_LINE;
/// How wide the words of the line that says a forced level are counted to stand (`first`): the panel less its padding and the line's own, taken a little narrow, so that the
/// words are never counted in fewer lines than they take.
const FORCED_WIDTH: f32 = 220.0;
/// How wide a letter of the small print is, taken high, in the size of the print: wider than the letters of the face are on the average, so that
/// a line is taken to hold fewer of them than it does, and a note is never counted in fewer lines than it takes.
const LETTER: f32 = 0.6;

/// How many letters of the small print one `char` takes, counted high: the wide ones (Chinese, Japanese and Korean, emoji) are as wide as two, which is
/// never less than they are, so a note in them is never counted in fewer lines than it takes.
fn cells(letter: char) -> f32 {
    if letter as u32 >= 0x1100 { 2.0 } else { 1.0 }
}

/// How many lines `words` come to in a box `width` wide at the size of the small print, counted high; none for no words.
pub(in crate::chat_ui) fn lines(words: &str, width: f32) -> f32 {
    if words.is_empty() {
        return 0.0;
    }
    let per_line = (width / (META * LETTER)).floor().max(1.0);
    words.split('\n').map(|line| (line.chars().map(cells).sum::<f32>() / per_line).ceil().max(1.0)).sum()
}

/// The start of `words` that stands on ONE line `width` wide, counted as `lines` counts it: all of `words` where it is that short, and else as many whole clusters
/// as leave a place for the ellipsis after them (`graphemes::clusters`: never half a family of emoji or a letter without its accents). A line that does not wrap is
/// a floor under the width of the list that holds it (the text is measured as one line when it is asked for its least width), so the note under a value of an option
/// is cut to the room that the list has in a Thread under 300 points (`cards::value_note`, b995).
pub(in crate::chat_ui) fn on_one_line(words: &str, width: f32) -> String {
    let per_line = (width / (META * LETTER)).floor().max(1.0);
    if words.chars().map(cells).sum::<f32>() <= per_line {
        return words.to_string();
    }
    let room = per_line - 1.0;
    let (mut used, mut end) = (0.0, 0);
    for (at, cluster) in crate::graphemes::clusters(words) {
        let wide: f32 = cluster.chars().map(cells).sum();
        if used + wide > room {
            break;
        }
        used += wide;
        end = at + cluster.len();
    }
    format!("{}\u{2026}", &words[..end])
}

/// A menu of the library over rows `rows` tall, kept to the height that all of them have (`max_h(360)`: a taller one scrolls).
fn library(rows: &[f32]) -> f32 {
    (LIBRARY_AROUND + rows.iter().sum::<f32>() + BETWEEN * rows.len().saturating_sub(1) as f32).min(MENU_HIGH)
}

/// How tall the menu of the mode is (`cards::mode_menu`): each value is a row of the kit of cards (`card_kit::row_height`) of its name, which is one line, and under it what it
/// means on as many lines as that takes at the width of a note (`mode_rows::NOTE_MAX`: the note stands under the picture, so it has the width of the row; or what is left of the
/// pane's `room` for a menu where it is less than the menu's widest: a pane under 300 points, `model_menu::room_of`, b973).
pub(in crate::chat_ui) fn mode(control: &ModeControl, room: Option<f32>) -> f32 {
    let note = model_menu::within(MODE_MENU_MAX, room) - MENU_ROW_AROUND;
    let rows: Vec<f32> = control.rows.iter().map(|row| card_kit::row_height(lines(&row.note, note), false)).collect();
    library(&rows)
}

/// How tall the menu of an option besides the model and the mode is (`cards::other_menu`): a switch is one row with its note under its name; a choice
/// has the name of the option at its head, what the option is for under it, and a row for each value. The notes are counted at the width of the menu
/// (`OTHER_MENU_MAX`, or the pane's `room` for a menu where it is less: b973).
pub(in crate::chat_ui) fn other(control: &OtherControl, room: Option<f32>) -> f32 {
    let wide = model_menu::within(OTHER_MENU_MAX, room);
    match &control.kind {
        OtherKind::Switch { .. } => {
            let note = control.note.as_deref().map_or(0.0, |note| lines(note, wide - MENU_ROW_AROUND - SWITCH_W - S2) * MENU_SMALL_LINE);
            library(&[(2.0 * S1 + MENU_WORDS_LINE + note).max(MENU_ROW)])
        }
        OtherKind::Values => {
            let mut rows = vec![MENU_ROW];
            if let Some(note) = &control.note {
                rows.push((lines(note, wide - MENU_ROW_AROUND) * MENU_SMALL_LINE + S2).max(MENU_ROW));
            }
            // The values of the sandbox and the approval are rows of the kit of cards (`mode_rows::value_row_element`): one line with no note, two with the note that is cut to one.
            let kit = mode_rows::says_how_far(&control.id);
            rows.extend(control.rows.iter().map(|row| if kit { card_kit::row_height(f32::from(u8::from(row.note.as_deref().is_some_and(|note| !note.is_empty()))), false) } else { MENU_ROW }));
            library(&rows)
        }
    }
}

/// How tall the list of one part is when it is the whole menu of the chip (`model_menu::list_menu`): a row for each value, a label for each group of
/// models, the row of Fast mode, and the field that searches a long list.
pub(in crate::chat_ui) fn list(part: model_menu::Part, control: &ModelControl) -> f32 {
    let rows = match part {
        model_menu::Part::Context => control.context.as_ref().map_or(0, |context| context.rows.len()),
        model_menu::Part::Effort => control.levels.len(),
        model_menu::Part::Model => {
            let mut groups: Vec<&str> = control.rows.iter().map(|row| row.group.as_str()).filter(|group| !group.is_empty()).collect();
            groups.sort_unstable();
            groups.dedup();
            control.rows.len() + groups.len() + usize::from(control.fast.is_some()) + if control.searchable { 2 } else { 0 }
        }
        // The list of agents is read when it opens: it is taken as tall as a list can be.
        model_menu::Part::Agent => return MENU_HIGH,
    };
    library(&vec![MENU_ROW; rows.max(1)])
}

/// How tall the menu of the plan's limits is (`view_hunks::left_entry`): the card of what the agent told (`limits_card::height`, counted high) in the air of the library.
pub(in crate::chat_ui) fn left(said: &crate::limits::Said) -> f32 {
    library(&[crate::controls::limits_card::height(said)])
}

/// How tall the first menu of the model is (`model_menu::ModelMenu`): the rows of the parts, the rows below the second hairline (`extras`), the
/// hairlines that stand where `render` puts them, and the block of the levels where the agent's levels go from less to more. `agent_row` is whether
/// the menu has the row of the agent at its head (the window can switch the agent of this Thread).
pub(in crate::chat_ui) fn first(control: &ModelControl, extras: usize, agent_row: bool) -> f32 {
    first_plan(control, extras, agent_row, None, 0)
}

/// The same for a menu that has the row of tabs at its head (`agent_tabs`, where two agents are ready; the row `Agent` is not there then, the `+` tab has what it had): the head is one
/// child, as tall as its row of tabs, hairline, field and list (`agent_tabs::head_height` of `list_rows` rows: `agent_tabs::list_rows` where the room is not short, else fewer, down to
/// `agent_tabs::LEAST_ROWS`: `newroom::menu_fit`), with a hairline under it, and the row `Model` is the head's list and is not counted. `model_door` is omp, whose row `Model` stays as
/// the door to its own window.
pub(in crate::chat_ui) fn first_tabbed(control: &ModelControl, extras: usize, model_door: bool, list_rows: usize) -> f32 {
    first_plan(control, extras, false, Some(model_door), list_rows)
}

/// How tall everything under the head of a menu with the row of tabs is: the rows, the hairlines, the block of the levels and the lines under it, with the gaps between them and the one
/// that follows the head. A tab that is not the Thread's own agent's has none of it, and its list is that much taller, so the menu keeps its height while the tabs are walked.
pub(in crate::chat_ui) fn below_head(control: &ModelControl, extras: usize, model_door: bool) -> f32 {
    let least = agent_tabs::LEAST_ROWS;
    first_plan(control, extras, false, Some(model_door), least) - FIRST_AROUND - agent_tabs::head_height(least)
}

/// `first` and `first_tabbed`: `tabs` is none for a menu with no row of tabs, and says whether the agent has the door to its models' window for one that has; `list_rows` is the
/// rows of the head's list then.
fn first_plan(control: &ModelControl, extras: usize, agent_row: bool, tabs: Option<bool>, list_rows: usize) -> f32 {
    let block = effort_card::takes_a_card(control);
    let mut parts = agent_tabs::rows_for(control, tabs.is_some(), tabs == Some(true));
    if block {
        parts.retain(|row| row.part != model_menu::Part::Effort);
    }
    let agent = usize::from(agent_row);
    // Two lines more where the agent words its levels (`card.rs` keeps them under the track whichever level is lit).
    let words = block && control.levels.iter().any(|level| level.tip.is_some());
    let shown = parts.len() + agent;
    // The hairline over the model, when it is not the first row; the second one, over the rows below it; the third, over the block.
    let rule_model = parts.iter().position(|row| row.part == model_menu::Part::Model).is_some_and(|at| at + agent > 0);
    let rule_extras = extras > 0 && shown > 0;
    let rule_block = block && shown + extras > 0;
    // Where the agent's own settings force the level (`model_menu::quiet_line`) one line stands in the block's place: the air over and under it, the name on a line of its own and
    // the words under it, counted in lines as a note is, and a hairline over it.
    let forced = control.forced.as_ref().filter(|_| !block);
    let forced_height = forced.map_or(0.0, |forced| 2.0 * S1 + MENU_WORDS_LINE + BETWEEN + lines(&forced.words, FORCED_WIDTH) * MENU_SMALL_LINE);
    let rule_forced = forced.is_some() && (shown + extras > 0 || tabs.is_some());
    // Where the agent's own report says its last turn ran at another level than the one that was set (`ModelControl::ran`) one quiet line stands last, under the block or the forced level's line,
    // with no hairline: the air over and under it, and its words counted in lines as a note is.
    let ran = control.ran.as_deref();
    let ran_height = ran.map_or(0.0, |ran| 2.0 * S1 + lines(ran, FORCED_WIDTH) * MENU_SMALL_LINE);
    let rows = shown + extras;
    // The head of a menu with a row of tabs, and the hairline under it (`ModelMenu::render`: it stands where there is any row or the block under it).
    let head = tabs.map_or(0.0, |_| agent_tabs::head_height(list_rows));
    let rule_head = tabs.is_some() && (rows > 0 || block);
    let rules = usize::from(rule_model) + usize::from(rule_extras) + usize::from(rule_block) + usize::from(rule_forced) + usize::from(rule_head);
    let children = rows + rules + usize::from(block) + usize::from(forced.is_some()) + usize::from(ran.is_some()) + usize::from(tabs.is_some());
    FIRST_AROUND
        + rows as f32 * MENU_ROW
        + rules as f32 * RULE
        + if block { EFFORT_BLOCK + if words { EFFORT_NOTE } else { 0.0 } } else { 0.0 }
        + head
        + forced_height
        + ran_height
        + BETWEEN * children.saturating_sub(1) as f32
}
