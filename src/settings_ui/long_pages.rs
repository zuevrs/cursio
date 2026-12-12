//! A long page made calm: the few rows a person comes for stand first in one card, and every other row stays where it was, under its head, behind `More` (`calm.rs`). The Appearance
//! page is such a page, and the Terminal page is one that has a named fold for each of its groups (`terminal_folds.rs`): nothing on them was taken away, the page shows less at once, and a search or a link that goes to a row behind a fold opens it.

use super::*;

/// Whether `item` is the row, pointer or block called `title`.
pub(super) fn called(item: &Item, title: &str) -> bool {
    match item {
        Item::Row(row) | Item::Pointer(row) => row.title == title,
        Item::Block { label, .. } => *label == title,
        _ => false,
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

impl SettingsView {
    /// The page as `items` has it, with the rows called `first` taken out of where they stand and put in one card at the top, in that order, and everything else behind the fold `fold`
    /// (`More (n)`), in the order and under the heads it had. A head that has no row left under it goes. A thing that a person set to something else than the usual one is still where it
    /// was: the fold opens by itself where the page's own rule says so (`advanced_set`) and where a search or a link goes to a row inside it.
    pub(super) fn calm_long_page(&self, items: Vec<Item>, first: &[&'static str], fold: &'static str, cx: &mut Context<Self>) -> Vec<Item> {
        let mut rest = items;
        let mut top = Vec::new();
        for title in first {
            let title = tr!(*title);
            if let Some(at) = rest.iter().position(|item| called(item, title)) {
                top.push(rest.remove(at));
            }
        }
        let mut kept: Vec<Item> = Vec::new();
        let mut waiting: Option<&'static str> = None;
        for item in rest {
            if let Item::Heading(title) = item {
                waiting = Some(title);
                continue;
            }
            // A fold draws rows and blocks, not heads: the head of a group stays as the quiet name of its rows, so that a long `More` is read in parts.
            if matches!(item, Item::Row(_) | Item::Pointer(_) | Item::Block { .. }) {
                kept.extend(waiting.take().map(|title| section(title, &self.theme)));
            }
            kept.push(item);
        }
        let mut page = lined(top);
        page.push(self.calm_more(calm::MoreFold { id: fold }, lined(kept), cx));
        page
    }
}

/// One line of a page's table for the search: its name, what it says, the words that find it and the fold it is in.
type Plan = (&'static str, String, &'static str, Option<&'static str>);

/// The table of a page that `calm_long_page` folds, in the order the page draws it: the entries called `first`, in that order, then the others in the order they had, each in the fold `fold`.
pub(super) fn fold_plan(entries: Vec<Plan>, first: &[&'static str], fold: &'static str) -> Vec<Plan> {
    let mut rest = entries;
    let mut page = Vec::new();
    for title in first {
        let title = tr!(*title);
        if let Some(at) = rest.iter().position(|(entry, ..)| *entry == title) {
            page.push(rest.remove(at));
        }
    }
    page.extend(rest.into_iter().map(|(title, detail, words, _)| (title, detail, words, Some(fold))));
    page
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

/// Whether a row behind the `More` of the Appearance page holds something that was set, as the config says it: the fold is open with the page then (`advanced_set`), and a value that a person
/// changed is not behind a line. The rows of the first card (the look, the place of the tabs, the style, the size, the compact layout, what a tab says and the list's own row) stand outside the fold and are not counted. The
/// looks themselves (the schemes of each mode, the person's own, the scene of the background) are blocks that say what is chosen in their own words and are not read here.
pub(super) fn appearance_more_is_set(config: &crate::config::Config) -> bool {
    let start = crate::config::Config::default();
    config.agent_icons != start.agent_icons
        || config.tab_icon_colour != start.tab_icon_colour
        || config.shell_icons != start.shell_icons
        || config.file_icons != start.file_icons
        || config.tab_icon_tint != start.tab_icon_tint
        || config.tab_icon_count != start.tab_icon_count
        || config.tab_facts != start.tab_facts
        || config.window_follows_list != start.window_follows_list
        || config.tabs_wheel != start.tabs_wheel
        || config.nav_buttons != start.nav_buttons
        || config.list_rows != start.list_rows
        || config.project_order != start.project_order
        || config.list_buttons != start.list_buttons
        || config.sidebar_text_size != start.sidebar_text_size
        || config.activity_idle != start.activity_idle
        || config.activity_each_process != start.activity_each_process
        || config.tabs_fill != start.tabs_fill
        || config.tab_numbers != start.tab_numbers
        || config.tab_bounce != start.tab_bounce
        || config.glass_amount != start.glass_amount
        || config.pane_glass != start.pane_glass
        || config.text_contrast != start.text_contrast
        || config.tint_with_theme != start.tint_with_theme
        || config.font_smoothing != start.font_smoothing
        || config.animation_style != start.animation_style
        || config.diff_colours != start.diff_colours
        || config.chrome_shows() != start.chrome_shows()
        || config.pane_head != start.pane_head
        || config.thread_background != start.thread_background
        || config.ui_font != start.ui_font
}

/// Whether the fold `More` of General holds something that was set: the artwork of the icon, the mask for a screen share, one of the three questions that a press asks first.
pub(super) fn general_more_is_set(config: &crate::config::Config) -> bool {
    let start = crate::config::Config::default();
    config.app_icon_art != start.app_icon_art
        || config.hide_private != start.hide_private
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
