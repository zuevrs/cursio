//! The helpers of the pages that fold their long lists behind named folds: the few rows a person comes for stand first in one card, and every other row stays where it was, in a fold of its own
//! (`terminal_folds.rs`, `appearance_folds.rs`): nothing on them was taken away, the page shows less at once, and a search or a link that goes to a row behind a fold opens it.

use super::*;

/// Whether `item` is the row, pointer or block called `title`.
pub(super) fn called(item: &Item, title: &str) -> bool {
    match item {
        Item::Row(row) | Item::Pointer(row) => row.title == title,
        Item::Block { label, .. } => *label == title,
        _ => false,
    }
}

/// The title of the row, pointer or block `item` is, as the page says it.
pub(super) fn title_of(item: &Item) -> Option<&'static str> {
    match item {
        Item::Row(row) | Item::Pointer(row) => Some(row.title),
        Item::Block { label, .. } if !label.is_empty() => Some(*label),
        _ => None,
    }
}

/// The rows of one line in the calm shape. A row that is tall (a picture, chips that wrap) keeps the shape it has: a line of 36 points would cut it.
pub(super) fn lined(items: Vec<Item>) -> Vec<Item> {
    items
        .into_iter()
        .map(|item| match item {
            Item::Row(row) if row.fit == RowFit::Line && !row.calm => calm::calmed_all(vec![Item::Row(row)]).remove(0),
            Item::Pointer(row) if !row.calm => calm::calmed_all(vec![Item::Pointer(row)]).remove(0),
            other => other,
        })
        .collect()
}

/// The name of a group of rows inside a fold: a block with no label of its own, so that a search does not list it.
pub(super) fn section(title: &'static str, theme: &Theme) -> Item {
    let body = div()
        .w_full()
        .px(px(controls::MD))
        .text_size(px(12.0))
        .line_height(px(16.0))
        .font_weight(gpui_kit::FontWeight::MEDIUM)
        .text_color(theme.text_dim)
        .child(title)
        .into_any_element();
    Item::Block { label: "", #[cfg(test)] words: "", body }
}

/// Whether a row behind the folds of the Terminal page holds something that was set, as the config says it: the fold that holds it is open with the page then (`terminal_folds::folds_set`, which tells which), and a value that a person
/// changed is not behind a line. The rows of the first card (the face and its size, the shape of the cursor, the lines kept, copy on select) stand outside the fold and are not counted. The
/// settings of the panes that the page also has are another section of the file and are not read here: a fold that holds only those opens by the person's press, or by a search.
pub(super) fn terminal_more_is_set(config: &crate::config::Config) -> bool {
    let start = crate::config::Config::default();
    let rest = |config: &crate::config::Config| {
        let (mut terminal, mut font) = (config.terminal.clone(), config.font.clone());
        // A path of spaces is no path.
        terminal.history_file = terminal.history_file.trim().to_string();
        terminal.scrollback = start.terminal.scrollback;
        terminal.copy_on_select = start.terminal.copy_on_select;
        terminal.cursor_shape = start.terminal.cursor_shape;
        // What the file keeps in the same table and another page shows: the visual bell and the notice of a long command (Notifications), the resuming of agents (Agents), the extended palette
        // (Appearance) and the swap of Ctrl and Cmd, which no row has.
        terminal.visual_bell = start.terminal.visual_bell;
        terminal.notify_commands = start.terminal.notify_commands;
        terminal.resume_agents = start.terminal.resume_agents;
        terminal.extended_palette = start.terminal.extended_palette;
        terminal.extended_palette_dark = start.terminal.extended_palette_dark;
        terminal.extended_palette_light = start.terminal.extended_palette_light;
        terminal.swap_ctrl_cmd = start.terminal.swap_ctrl_cmd;
        // What the file may still say and no row shows any more: it keeps its effect, and it is no setting that a fold could open.
        terminal.smooth_resize = start.terminal.smooth_resize;
        terminal.resize_anchors_bottom = start.terminal.resize_anchors_bottom;
        terminal.resize_slides_rows = start.terminal.resize_slides_rows;
        terminal.resize_rewrap = start.terminal.resize_rewrap;
        terminal.grid_anchor = start.terminal.grid_anchor;
        terminal.history_at_once = start.terminal.history_at_once;
        terminal.lens_json = start.terminal.lens_json;
        terminal.lens_stacktrace = start.terminal.lens_stacktrace;
        terminal.lens_long = start.terminal.lens_long;
        font.family = start.font.family.clone();
        font.family_named = start.font.family_named;
        font.size = start.font.size;
        (terminal, font)
    };
    rest(config) != rest(&start)
}

/// Whether the fold `More` of General holds something that was set: the artwork of the icon, the trackpad gestures.
pub(super) fn general_more_is_set(config: &crate::config::Config) -> bool {
    let start = crate::config::Config::default();
    config.app_icon_art != start.app_icon_art || config.trackpad_gestures != start.trackpad_gestures
}

/// Whether the fold `Confirmations & privacy` of General holds something that was set: the mask for a screen share, one of the three questions that a press asks first.
pub(super) fn general_privacy_is_set(config: &crate::config::Config) -> bool {
    let start = crate::config::Config::default();
    config.hide_private != start.hide_private
        || config.ask_before_close_running != start.ask_before_close_running
        || config.ask_before_unpin != start.ask_before_unpin
        || config.ask_before_archive != start.ask_before_archive
}

/// Whether the fold `More` of Dictation holds something that was set: how the key works, the Return after the words, the recognition on the Mac, the words that send.
pub(super) fn dictation_more_is_set(config: &crate::config::Config) -> bool {
    let (voice, start) = (&config.voice, crate::config::Config::default().voice);
    voice.mode != start.mode || voice.send != start.send || voice.on_device != start.on_device || voice.send_words != start.send_words
}

/// Whether the fold of the Rail page holds something that was set: how long an answer can be taken back, the keys of the tiles, the taps for the pull, the peeks. The place along the edge is
/// the shell's own and is no setting, so a rail that was dragged does not open it.
pub(super) fn rail_more_is_set(config: &crate::config::Config) -> bool {
    let (rail, start) = (&config.rail, crate::config::Config::default().rail);
    rail.undo != start.undo || rail.tile_keys != start.tile_keys || rail.haptics != start.haptics || rail.peeks != start.peeks
}

/// The folds of Notifications that hold something that was set: the tones of the four states, the bell, the notice of a program or of a long command, and what an agent that goes quiet or a
/// limit that is reset says.
pub(super) fn notifications_folds_set(config: &crate::config::Config) -> Vec<&'static str> {
    let (told, start) = (&config.notifications, crate::config::Config::default());
    let was = &start.notifications;
    let mut open = Vec::new();
    if told.working_tone != was.working_tone || told.needs_tone != was.needs_tone || told.error_tone != was.error_tone || told.done_tone != was.done_tone {
        open.push(notifications_page::SOUNDS_ID);
    }
    if told.bell != was.bell
        || told.programs != was.programs
        || told.finished_after != was.finished_after
        || config.terminal.visual_bell != start.terminal.visual_bell
        || config.terminal.notify_commands != start.terminal.notify_commands
    {
        open.push(notifications_page::TERMINAL_ID);
    }
    if told.agent_idle != was.agent_idle || told.banner_buttons != was.banner_buttons || told.limit_reset != was.limit_reset {
        open.push(notifications_page::AGENTS_ID);
    }
    open
}
