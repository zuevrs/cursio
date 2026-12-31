//! What the list of changes of a visit may hold: the preferences of Settings that are put back by writing the old value, and nothing else.
//!
//! A preference only changes how Cursio looks or behaves for the person, so writing the old value back loses nothing and starts nothing.
//! Everything else stays out of the list on purpose, and a key that is new stays out until somebody has read this table and added it. Out are:
//! what an agent may do (permissions, its tools, and the questions that guard them), what fetches or starts something (updates, programs,
//! commands, the keys that register with the system, the microphone and the screen), what takes files or lines away (the clean-up of
//! Worktrees, the lines a terminal keeps), what reaches a credential, what is text that is sent to an agent, and every list of computers,
//! agents, programs or projects (those are entries that are added and removed, not a value that is put back).

use super::{Scope, SettingId};
use crate::config::project::Key;

/// The keys of the general settings that may be listed, by table (the table is empty for a key at the top of the file). Every one of them is
/// written by a row of Settings, or is an older key that such a row takes out of the file with the newer one, and a test holds a real row of
/// each table to this list.
pub(in crate::settings_ui) const GENERAL: &[(&str, &[&str])] = &[
    // How the window looks.
    (
        "",
        &[
            "theme",
            "theme_light",
            "theme_dark",
            "language",
            "interface_style",
            "glass",
            "glass_amount",
            "pane_glass",
            "animation_style",
            "app_icon_art",
            "ui_scale",
            "density",
            "pane_style",
            "pane_head",
            "pane_buttons_at_rest",
            "pane_surface",
            "ui_font",
            "text_contrast",
            "tint_with_theme",
            "font_smoothing",
            "diff_colours",
            "chrome",
            "fade_inactive",
            "fade_amount",
            "fade_window_inactive",
            "focus_border",
            "focus_border_animation",
            "focus_border_color",
            "focus_border_opacity",
            "focus_border_strength",
            "sheet_lines",
            "sheet_line_tone",
            "thread_background",
            "file_icons",
            "shell_icons",
            "agent_icons",
            "bot_icons",
            "tab_icon_colour",
            "tab_icon_count",
            "tab_icon_tint",
        ],
    ),
    // What the tabs, the lists and the bars show, and where.
    (
        "",
        &[
            "tabs",
            "tabs_side",
            "tabs_fill",
            "tabs_hide",
            "tabs_wheel",
            "tab_bounce",
            "tab_facts",
            "tab_numbers",
            "tab_status",
            "tab_words",
            "activity_each_process",
            "activity_idle",
            "list_buttons",
            "list_rows",
            "list_sort",
            "project_order",
            "window_follows_list",
            "nav_buttons",
            "strip_at",
            "put_away_at",
            "eye_group",
            "show_status_bar",
            "show_tips",
            "show_ignored_files",
            "sidebar_text_size",
            "computer_card",
            "computers_only_online",
            "limits_in_list",
            "limits_left",
            "limit_near",
            "dock_badge",
            "chain_hints",
            "palette_keeps_text",
            "palette_panes",
            "autobalance_panes",
            "bar_buttons_hidden",
            "pane_buttons_hidden",
        ],
    ),
    // How a Thread reads and how it is sent from. What a switched agent carries over is not here: it decides what another vendor is shown.
    (
        "",
        &[
            "thread_calls",
            "show_thoughts",
            "hide_calls",
            "thread_sleep",
            "thread_text",
            "thread_width",
            "thinking_summaries",
            "wrap_code",
            "sticky_prompt",
            "sticky_todos",
            "suggest_next",
            "spell_check",
            "send_with",
            "send_while_working",
            "queue_send_now",
            "offer_compact",
            "diff_view",
        ],
    ),
    // Small habits of the window and of what a new Thread starts with.
    (
        "",
        &[
            "new_tab",
            "show_window_on_launch",
            "keep_awake",
            "menubar_click",
            "trackpad_gestures",
            "focus_follows_mouse",
            "browser_panel",
            "browser_zoom",
            "browser_search",
            "checkpoints",
            "default_chat_agent",
            "merge_drop_agent_line",
        ],
    ),
    (
        "font",
        &[
            "bold_italic",
            "cell_width",
            "code_family",
            "code_size",
            "fallback",
            "family",
            "ligatures",
            "line_height",
            "size",
            "stroke_weight",
            "style",
            // The older keys that `stroke_weight` and `bold_italic` take out of the file when they are written: the reader still reads them
            // where the key says nothing, so they go back with it.
            "weight",
            "thicken",
            "thin",
            "force_styles",
        ],
    ),
    ("menubar", &["dock", "icon"]),
    // `banner_buttons` is not here: a button on a banner can answer an agent.
    (
        "notifications",
        &["agent_idle", "bell", "enabled", "finished_after", "focus_mute", "limit_reset", "position", "programs", "sound_volume"],
    ),
    // `key` is not here: it registers a key with the system.
    ("rail", &["haptics", "outside", "peeks", "show", "side", "tile_keys", "undo"]),
    // The lines a terminal keeps (`scrollback`, `scrollback_saved`), the questions that guard a paste or a link (`paste_confirm`, `app_links`, `web_links`),
    // the file of the history and how the shell starts (`history_file`, `shell_integration`) are not here.
    (
        "terminal",
        &[
            "alt_click_moves_cursor",
            "command_blocks",
            "copy_flash",
            "copy_on_select",
            "cursor_blink",
            "cursor_blink_interval",
            "cursor_fade",
            "cursor_glide",
            "cursor_glow",
            "cursor_shape",
            "cursor_trail",
            "cursor_trail_style",
            "display_p3",
            "extended_palette",
            "extended_palette_dark",
            "extended_palette_light",
            "force_palette",
            "match_program_background",
            "match_program_head",
            "notify_commands",
            "option_as_meta",
            "overscroll",
            "padding_colour",
            "padding_x",
            "padding_y",
            "pane_tape",
            "recent_paths",
            "remote_echo",
            "scroll_speed",
            "scrollbar",
            "selection_bg",
            "selection_fg",
            "selection_reverse",
            "selection_round",
            "smooth_scroll",
            "suggest",
            "tab_menu",
            "tab_title",
            "terminal_min_contrast",
            "transient_prompts",
            "visual_bell",
            // The older keys that `cursor_blink_interval`, `terminal_min_contrast` and the padding of both sides take out of the file when
            // they are written, so that they go back with them.
            "cursor_blink_speed",
            "min_contrast",
            "padding",
        ],
    ),
    // `enabled` and `key` are not here: they register a key with the system.
    ("quick_terminal", &["display", "edge", "height", "hide_during_sharing", "hide_on_blur", "width"]),
    ("agent_menu", &["hidden", "order"]),
];

/// Whether a change to this setting may be listed and put back.
pub(in crate::settings_ui) fn may_hold(id: &SettingId) -> bool {
    match &id.scope {
        Scope::General => GENERAL.iter().any(|(table, keys)| *table == id.table && keys.contains(&id.key)),
        Scope::Project(_) => Key::of(id.table, id.key).is_some_and(a_project_preference),
    }
}

/// A key of a project's own table that is a preference. The list of what a project may say (`config::project::ALLOWED`) is the one that
/// says what a project may differ in; this says which of those are put back by a list. Each is matched by name, so that a key that is added
/// there is not listed before somebody has said here whether it is a preference.
fn a_project_preference(key: Key) -> bool {
    match key {
        Key::DefaultChatAgent
        | Key::Checkpoints
        | Key::NotifyEnabled
        | Key::NotifyBell
        | Key::NotifyPrograms
        | Key::NotifyFinishedAfter
        | Key::NotifyAgentIdle
        | Key::ThreadBackground => true,
        // What an agent may do, and when the files of a Worktree are taken away: not put back by writing the old number.
        Key::ChatTools | Key::WorktreeCleanDays | Key::WorktreeIdleDays => false,
    }
}
