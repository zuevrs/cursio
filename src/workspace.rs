//! The window's content: a bar of tabs along the top and, under it, the
//! panes of the current tab as cards on the glass.
use crate::design::Shaped;

// The modules that are added to the window from now on go into `workspace/more_mods.in`, one line each: git merges that file by union, so two changes that each add a module do not stop at a
// conflict in the long list below.
include!("workspace/more_mods.in");

mod actions;
mod dock_menu;
mod agent_switch;
// The keys that go from agent to agent: the next one and the one before (b3590).
mod agent_walk;
// The new tab's page, the window's side: the tab that shows it, what a tile does and the page of the window with no tab (`design32_new_tab_start_page`).
mod start_tab;
// Where an agent opens at a door that names no form, Thread or Terminal, by the person's choice for that agent (`agents::opens_in`).
mod opens_in;
// The start of an agent in the window of a Computer, by the form its person chose and the programs that Computer has (`agents::opens_in`).
mod computer_start;
mod connection_help;
#[cfg(all(test, feature = "offscreen"))]
mod connection_help_tests;
// The lists under the two chips of a new tab (the folder, and where it runs): recent folders, This Mac and the Computers (`build321_new_tab_pickers_work`).
mod page_pickers;
mod profile_tab;
mod attention;
mod bar;
mod strip_cut;
mod bar_menu;
mod customize_view;
mod browser_view;
mod card;
pub mod elsewhere;
mod files_panel;
// How the files of a project are read for the Files panel's search and for the one search, and what each says while they are not all there.
mod files_read;
// What the panel keeps of the trees it left, for the Tab that comes back to them (b5193).
mod files_memory;
mod files_view;
mod files_view_unfold;
mod firstrun;
mod forms;
mod goto;
// The lines that the last search of the files listed, for the keys that go to the next and the previous of them.
mod text_hits;
mod handoff;
mod handoff_door;
mod handoff_preview;
// A hand-off that was made and is not read yet, held against what was written down for the work (`handoff::waiting`).
mod handoff_waiting;
mod harness;
mod look;
mod menus;
mod overview;
mod palette;
mod pane_view;
mod panes;
mod peek;
mod port_forwards;
// What the window says to the file connection and the port forwards of a Computer when its session is up again or the Computer is let go of.
mod computer_channels;
mod far_upload;
mod project_follow;
mod project_rows;
mod open_from_outside;
mod auto_clean;
mod dispatch_rows;
mod model_reads;
mod open_repo;
mod prompts;
mod next_step;
mod quiet;
mod recent_path_list;
mod tab_facts;
mod rail_agents;
mod rail_menus;
mod rail_reply;
mod rail_words;
mod roster_frame;
mod send;
// `Stop the agent` by name: the palette's row and the Edit menu's line press the button's own Stop for the Thread in front.
mod stop_door;
// `Resume when the limit resets` and `Compact context` by name: the palette's rows press what the limit line and the ring's tray press for the Thread with the keyboard.
mod resume_compact_doors;
mod schedules;
mod settings;
mod ship;
mod sidebar;
// `pub(crate)`: the page of Settings that holds the row `Sidebar swipe` reads what the last gesture came to (`sidebar_swipe::last_heard`).
pub(crate) mod sidebar_swipe;
mod pinch_zoom;
// The window's width follows the tab list's while the switch `window_follows_list` is on (his A1046a).
mod sidebar_width;
// The card of a row of the list stands beside the list, level with the row, and not at the pointer (`card_beside_sidebar`, b1706).
mod beside_card;
// The wheel over the list walks the tabs while the switch `tabs_wheel` is on (b1850, B3).
mod sidebar_wheel;
// The word `hidden` of `tabs_hide`: the tabs that no pointer brings (his A1046b).
mod tabs_hidden;
// A key that shows what the window hides at the top for a few seconds.
mod glance;
// The glass under each pane (the switch `pane_glass`): which panes have a layer of the system's glass of their own, and how clear.
pub(crate) mod pane_glass;
mod tab_ops;
// What the switches of the card `Ask first` of Settings make a press ask: closing a program that runs, Unpin, Archive.
mod ask_first;
#[cfg(all(test, feature = "offscreen"))]
mod ask_first_tests;
// The quote of a Terminal's words: where a press on its chip goes back to the lines it was taken from.
mod excerpts;
#[cfg(all(test, feature = "offscreen"))]
mod excerpt_window_tests;
mod tab_title;
mod strip_hold;
mod strip_helpers;
// Where the strip rests so that it begins on a whole tab: the room it leaves free after its last chip, and the edge of a chip it is put at when it settles.
mod strip_rest;
mod pane_place;
mod tasks;
mod move_pane;
pub(crate) mod name_and_rest;
mod zoom;
// The two times of a question that the same press answers: read by the shell's Quit question of the quick terminal too.
pub(crate) mod confirm;
mod turn_undo;
mod files_choice;
mod schedules_view;
mod popover_kit;
pub mod prompt_bar;
mod switch_cover;
// What a Thread that had Cursio's tools says when it goes to an agent's own screen that starts without them.
mod switch_tools;
// The Thread's last picture while a switch to the agent's own screen is on its way (build226); its tests are declared in `forms.rs` beside the other tests of the switch.
mod switch_picture;
// What the head of a pane says while its other form is on its way: the words, the mark that breathes and the line that sweeps (design45).
mod switch_wait;
mod switch_timeline;
mod managers;
// What the vertical list draws for the helpers of a Manager: their rows 16 points in, the hairline, the count and the chevron (`sidebar_nest` is the model).
mod nest_rows;
// The chevron at the end of a heading that folds, turning a quarter as the heading folds or opens (b5231).
mod fold_turn;
// The doors between a helper and its Manager's tab: the chip in the head of a helper's pane, the button `To tab`, and `Show beside` in the menu of its tab.
mod helper_doors;
// The roster of a Terminal Manager's helpers: the chip in the head of its pane and the card that opens from it (`design38_helpers_fold`, T2).
mod roster_card;
// The chip of the roster in the arithmetic of the head, and the line of a tab's menu that closes the helpers that are done (b1692).
#[cfg(test)]
mod roster_logic_tests;
pub(crate) mod plugins;
mod plugin_actions;
mod plugin_viewers;
#[cfg(feature = "luau")]
mod plugin_messages;
pub(crate) mod plugin_panels;
mod carry_on;
mod lazy_shells;
#[cfg(test)]
mod stuck_folder_tests;
mod editor_door;
mod omp_door;
mod git_asks;
mod pill;
mod chain_hint;
mod key_mode_chip;
mod key_run;
mod key_commands;
mod notice;
/// How a notice stands, the mark that says it, and the column in which the window's notices stand at the person's place.
mod notice_card;
/// The notes, messages and pills of the column going when they are taken away.
mod notice_going;
/// The panes by kind and the scene that the remark key keeps (`remarks.rs`).
mod remark_report;
/// The list of the notices that the pane head's `...`, the palette and the View menu open (build240, item 4).
mod notices_list;
mod tab_drop;
mod tab_draft;
mod tab_hook;
mod proc_rows;
mod proc_card;
mod kids_beside;
mod update_notice;
// The update that a window on Windows makes of itself: the new build comes in beside the one that runs, and `Restart to update` starts it (build238, item 4).
mod update_window;
// What the window tells the Updates page of Settings about the update from the window, and what a press on that page asks of it (his b6165).
pub(crate) mod update_told;
mod pane_keys;
mod glide;
mod drop_preview;
mod tab_gap;
// A tab torn out into a window of its own, and the picture of the window while it is carried (`tabs::tear`).
mod tab_tear;
// A tab carried to the top or the foot of the list of the vertical tabs scrolls it, as it scrolls the strip (b1850, D8).
mod sidebar_pull;
mod park;
mod empty_window;
// What the window with no tab keeps beside its card: the bar's buttons that have a door there, and the button that gives the closed tab back (`build156`, D1 to D3).
mod empty_window_bar;
mod tab_pulse;
mod tab_wash;
// A row of the tab list whose agent comes to ask for the person, or is done, is lit once and lets the light go.
mod tab_flash;
// The line over the field of a Thread that offers the next step of git and GitHub, from the window's side (`g1`, `build95_git_where_the_thread_is`).
mod git_bar;
// The chips of the links to the project's own issues and pull requests in a Thread: what GitHub says of them is read away from the window (`g5`).
mod issue_chips;
// The notes of the card of an update, picked from the changelog that the build carries (b1584).
mod whats_new_notes;
mod whats_new;
mod image_launch;
// The question about a default key that moved: one card for each move, one at a time (his b4153).
mod moved_keys;
// Two lines of the palette in this window's own words, `Refresh sessions` and `Copy diagnostics report`, and the ladder of steps that `Set update automation...` lists (his b4163).
mod palette_words;
pub(crate) mod update_levels;
// What the two resets of the Diagnostics page do in a window: the panels' widths, and the answers that were kept (his b6168).
mod resets;
#[cfg(all(test, feature = "offscreen"))]
mod resets_tests;
// The ladder of the update steps: where the switches stand on it, what a pick writes, what is read back (his b4163).
#[cfg(test)]
mod update_levels_tests;
mod split_motion;
mod pane_ring;
mod pr_loop;
mod ship_steps;
mod ship_text;
mod ship_write;
mod nav_history;
mod pane_trail;
// Where the words of a dictation go: the pane the talk began in, and nowhere else.
mod dictation_target;
pub(crate) use dictation_target::Seat as DictationSeat;
// What the window tells window control each frame, and its one start (`screen::attended_host::station`).
pub(crate) mod attended_front;
// A Go lends a window to a Thread that a person began and to no other, and the Thread in front is the one with the keyboard in the window in use.
#[cfg(all(test, feature = "offscreen"))]
mod attended_front_tests;
mod pane_names;
mod pane_reset;
mod focus_areas;
mod cursor_bridge;
// A pane of omp that goes to its other form waits for the program it leaves to be gone, so that the form that comes finds the conversation's file free.
mod omp_end_wait;
mod quiet_switch;
mod return_trip;
mod kept_rows;
mod quick_look;
mod screen_link_list;
mod view_menu;
// The agents that `Ask an agent to review…` lists for a Thread.
mod reviewers;
#[cfg(all(test, feature = "offscreen"))]
mod kids_beside_omp_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod proc_rows_tests;
#[cfg(test)]
mod proc_rows_agent_tests;
#[cfg(test)]
mod proc_rows_own_tests;
#[cfg(test)]
mod proc_rows_first_child_tests;
#[cfg(all(test, feature = "offscreen"))]
mod proc_card_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod proc_adapter_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod proc_card_close_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod proc_refused_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod proc_thread_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod proc_head_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod door_tests;
// The calm chrome in a window: where the switch stands, which buttons the head and the bar draw, the lines of the menus (`build127`).
#[cfg(all(test, feature = "offscreen"))]
mod chrome_window_tests;
// The ink that the buttons of the frame wear at rest, in a window (build128, b674).
#[cfg(all(test, feature = "offscreen"))]
mod chrome_rest_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod scrollback_door_tests;
// The editor that a door started last: what Auto takes first (build261).
#[cfg(all(test, feature = "offscreen"))]
mod editor_last_tests;
#[cfg(test)]
mod scrollback_folder_tests;
#[cfg(all(test, feature = "offscreen"))]
mod menus_dead_ends_tests;
// The groups of the menu of a tab: one to four lines in each, the lines that close last and alone.
#[cfg(test)]
mod menu_groups_tests;
#[cfg(all(test, feature = "offscreen"))]
mod pane_menu_low_window_tests;
// The menus and the palette stand over the cards that a Thread docks over its field (`layers::Layer::Menu`).
#[cfg(all(test, feature = "offscreen"))]
mod menu_over_cards_window_tests;
// What the window says when the tab that it had is out in a window of its own.
#[cfg(all(test, feature = "offscreen"))]
mod empty_window_moved_tests;
#[cfg(all(test, feature = "offscreen"))]
mod move_list_low_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod switch_back_tests;
// One name through both forms of a session (build225 item 3).
#[cfg(all(test, feature = "offscreen"))]
mod switch_name_tests;
#[cfg(all(test, feature = "offscreen"))]
mod copy_note_tests;
#[cfg(all(test, feature = "offscreen"))]
mod progress_tests;
#[cfg(all(test, feature = "offscreen"))]
mod tab_drop_tests;
#[cfg(all(test, feature = "offscreen"))]
mod tab_draft_tests;
#[cfg(all(test, feature = "offscreen"))]
mod panel_keys_tests;
#[cfg(all(test, feature = "offscreen"))]
mod list_letters_tests;
// Picking files with the keys of the Files tree: ⌘A, Shift+Home and Shift+End, and Esc (b5202).
#[cfg(all(test, feature = "offscreen"))]
mod files_tree_select_keys_tests;
#[cfg(all(test, feature = "offscreen"))]
mod tab_order_tests;
#[cfg(all(test, feature = "offscreen"))]
mod rules_tests;
#[cfg(all(test, feature = "offscreen"))]
mod open_folder_tests;
#[cfg(all(test, feature = "offscreen"))]
mod open_repo_tests;
#[cfg(all(test, feature = "offscreen"))]
mod auto_clean_tests;
// The starts of a Manager that are no pane yet are rows of the roster over its field, are read from the ledger by a timer, and are taken back by Stop (`dispatch_rows.rs`).
#[cfg(all(test, feature = "offscreen"))]
mod dispatch_rows_tests;
#[cfg(all(test, feature = "offscreen"))]
mod model_reads_tests;
#[cfg(all(test, feature = "offscreen"))]
mod model_feet_tests;
#[cfg(all(test, feature = "offscreen"))]
mod start_words_tests;
#[cfg(all(test, feature = "offscreen"))]
mod omp_door_tests;
#[cfg(all(test, feature = "offscreen"))]
mod agent_door_tests;
#[cfg(all(test, feature = "offscreen"))]
mod agent_door_never_tests;
#[cfg(all(test, feature = "offscreen"))]
mod agent_page_doors_tests;
#[cfg(all(test, feature = "offscreen"))]
mod agent_switch_tests;
#[cfg(all(test, feature = "offscreen"))]
mod tab_menu_card_tests;
// The card of a row of the list stands beside the list (`beside_card.rs`, b1706).
#[cfg(all(test, feature = "offscreen"))]
mod beside_card_tests;
// The card of a row is painted over the cards docked over a Thread's field and not under them (b4648).
#[cfg(all(test, feature = "offscreen"))]
mod beside_over_dock_tests;
// The sheet of a picture is painted over the cards docked over a Thread's field, and not under them.
#[cfg(all(test, feature = "offscreen"))]
mod viewer_over_dock_tests;
#[cfg(all(test, feature = "offscreen"))]
mod close_leaks_tests;
#[cfg(all(test, feature = "offscreen"))]
#[cfg(all(test, feature = "offscreen"))]
mod sidebar_swipe_tests;
// The pinch that zooms a pane (b3489).
#[cfg(all(test, feature = "offscreen"))]
mod pinch_zoom_tests;
#[cfg(all(test, feature = "offscreen"))]
mod sidebar_width_tests;
#[cfg(all(test, feature = "offscreen"))]
mod tabs_hidden_tests;
#[cfg(all(test, feature = "offscreen"))]
mod hostile_size_tests;
#[cfg(all(test, feature = "offscreen"))]
mod font_nan_tests;
#[cfg(test)]
mod own_face_cluster_tests;
#[cfg(all(test, feature = "offscreen"))]
mod restore_old_tests;
// The layouts that the builds of the last weeks wrote, given to a window whose server is gone, and what the window says of itself when it saves.
#[cfg(all(test, feature = "offscreen"))]
mod restore_layouts_tests;
#[cfg(test)]
mod restore_carry_on_tests;
#[cfg(all(test, feature = "offscreen"))]
mod update_notice_tests;
#[cfg(all(test, feature = "offscreen"))]
mod update_card_tests;
// The card of the update from the window in its three states, at 520 and 720 points (build238, item 6).
#[cfg(all(test, feature = "offscreen"))]
mod update_window_tests;
// The update that goes by itself (`install_updates`, b3517): what it begins, what it waits for and what it leaves alone.
#[cfg(all(test, feature = "offscreen"))]
mod update_auto_window_tests;
// What the page is told of the update from the window, and a press on its row of Cursio (his b6165).
#[cfg(all(test, feature = "offscreen"))]
mod update_told_tests;
#[cfg(all(test, feature = "offscreen"))]
mod update_agents_tests;
// A newer Droid, Devin CLI, Hermes Agent and dsh get their row, one test for each kind of feed (`Text`, `Manifest`, `GithubTag`, `Npm`).
#[cfg(all(test, feature = "offscreen"))]
mod update_feeds_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod update_rows_tests;
// The chip of the update mark: the marks of what is newer, `+N`, the arrow (build285).
#[cfg(all(test, feature = "offscreen"))]
mod update_chip_tests;
// The list of the notices, in a window (`build240`, item 4).
#[cfg(all(test, feature = "offscreen"))]
mod notices_list_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod start_in_folder_tests;
// The first run's own Thread: the agent that the card chose, in the folder that was picked.
#[cfg(all(test, feature = "offscreen"))]
mod first_run_thread_tests;
// The same where the folder is closed to the app or has not answered: nothing opens, and the same folder opens one Thread when it may be read.
#[cfg(all(test, feature = "offscreen"))]
mod first_run_closed_folder_tests;
// The same where the person said where an agent's program is and what a Thread of it starts with.
#[cfg(all(test, feature = "offscreen"))]
mod first_run_program_tests;
#[cfg(all(test, feature = "offscreen"))]
mod open_from_outside_tests;
#[cfg(all(test, feature = "offscreen"))]
mod hidden_tab_place_tests;
#[cfg(all(test, feature = "offscreen"))]
mod header_split_tests;
#[cfg(all(test, feature = "offscreen"))]
mod pane_keys_tests;
#[cfg(test)]
mod glide_tests;
// The rows of the vertical list in a window: the rows of one change fade in together, and a closed row's picture stays under the rows that come up until its fade ends (b4260).
#[cfg(all(test, feature = "offscreen"))]
mod row_moves_window_tests;
#[cfg(test)]
mod drop_preview_tests;
#[cfg(all(test, feature = "offscreen"))]
mod drop_window_tests;
#[cfg(test)]
mod tab_gap_tests;
#[cfg(all(test, feature = "offscreen"))]
mod tab_tear_window_tests;
#[cfg(test)]
mod park_tests;
#[cfg(all(test, feature = "offscreen"))]
mod park_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod park_foot_tests;
#[cfg(all(test, feature = "offscreen"))]
mod empty_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod empty_window_bar_tests;
#[cfg(all(test, feature = "offscreen"))]
mod rest_asks_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod one_working_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod tab_color_tests;
#[cfg(all(test, feature = "offscreen"))]
mod move_tab_key_tests;
#[cfg(all(test, feature = "offscreen"))]
mod bell_tests;
#[cfg(all(test, feature = "offscreen"))]
mod secure_lock_tests;
#[cfg(all(test, feature = "offscreen"))]
mod secure_command_tests;
#[cfg(all(test, feature = "offscreen"))]
mod whats_new_tests;
#[cfg(all(test, feature = "offscreen", unix))]
mod image_launch_tests;
#[cfg(all(test, feature = "offscreen"))]
mod empty_window_keys_tests;
#[cfg(all(test, feature = "offscreen"))]
mod fold_long_output_tests;
#[cfg(all(test, feature = "offscreen"))]
mod lens_switch_tests;
#[cfg(all(test, feature = "offscreen"))]
mod shaped_lens_tests;
#[cfg(all(test, feature = "offscreen"))]
mod text_lens_tests;
#[cfg(all(test, feature = "offscreen"))]
mod images_in_view_tests;
mod command_line;
mod project_lock;
#[cfg(all(test, feature = "offscreen"))]
mod project_lock_tests;
#[cfg(all(test, feature = "offscreen"))]
mod history_fold_tests;
#[cfg(test)]
mod split_motion_tests;
#[cfg(all(test, feature = "offscreen"))]
mod split_motion_window_tests;
#[cfg(test)]
mod pane_ring_tests;
#[cfg(all(test, feature = "offscreen"))]
mod pane_ring_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod name_line_tests;
#[cfg(all(test, feature = "offscreen"))]
mod scrollback_alt_tests;
#[cfg(all(test, feature = "offscreen"))]
mod scheme_menus_tests;
#[cfg(all(test, feature = "offscreen"))]
mod empty_note_tests;
#[cfg(all(test, feature = "offscreen"))]
mod notice_ebb_tests;
#[cfg(all(test, feature = "offscreen"))]
mod agent_door_tip_tests;
#[cfg(all(test, feature = "offscreen"))]
mod agent_list_fit_tests;
#[cfg(all(test, feature = "offscreen"))]
mod agent_switch_refusals_tests;
mod float;
#[cfg(all(test, feature = "offscreen"))]
mod float_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod float_hand_tests;
#[cfg(all(test, feature = "offscreen"))]
mod float_frame_tests;
#[cfg(all(test, feature = "offscreen"))]
mod float_lives_tests;
#[cfg(all(test, feature = "offscreen"))]
mod pane_menu_tests;
#[cfg(all(test, feature = "offscreen"))]
mod menu_icons_tests;
mod restart;
#[cfg(all(test, feature = "offscreen"))]
mod restart_tests;
#[cfg(all(test, feature = "offscreen"))]
mod side_doors_tests;
pub(crate) mod notify_actions;
#[cfg(all(test, feature = "offscreen"))]
mod notify_actions_window_tests;
mod banner_address;
#[cfg(all(test, feature = "offscreen"))]
mod banner_address_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod banner_windows_tests;
// The tabs moved as the strip moves them, for the tests of the shell that press a banner after it (`shell/banner_return_tests.rs`).
#[cfg(all(test, feature = "offscreen"))]
mod banner_return_support;
pub(crate) mod limit_resume;
#[cfg(all(test, feature = "offscreen"))]
mod limit_resume_window_tests;
mod asleep;
mod asleep_watch;
#[cfg(all(test, feature = "offscreen"))]
mod asleep_watch_tests;
// The first key typed into a Thread that sleeps wakes its agent (b2409).
#[cfg(all(test, feature = "offscreen"))]
mod asleep_key_tests;
// The field of an old Thread in the window of the app while it loads or wakes: the pointer alone, a press, the first key, a helper's tab (his A1115).
#[cfg(all(test, feature = "offscreen"))]
mod field_kept_while_loading_tests;
// A warm adapter for the next switch to a Thread (`build226`): the rule as data, and the window's side of it.
mod warm;
#[cfg(test)]
mod warm_tests;
// The adapter held from the moment the agent's own screen is up (`warm_on_screen`, fix471).
#[cfg(test)]
mod warm_screen_tests;
// The first Thread of a window, which has no Thread before it to follow (b2408): the rule as data.
#[cfg(test)]
mod warm_first_tests;
// What the window says when something is missing or has failed, with its way on (`build262`): the sentences as data.
#[cfg(test)]
mod next_step_tests;
// The palette's commands of the blocks of a shell say why they found nothing, and where the Thread's own ways are.
mod block_nothing;
#[cfg(all(test, feature = "offscreen"))]
mod block_command_words_tests;
// A press on the room round a pane's screen or Thread (the padding of its body) makes it the pane that has the keyboard (`Workspace::press_on_body`).
#[cfg(all(test, feature = "offscreen"))]
mod pane_margin_press_tests;
mod warm_watch;
// What a held adapter would be started against, as the timer of the window reads it: kept, never asked of the disk by the window's own thread.
mod kept_stamp;
#[cfg(all(test, feature = "offscreen"))]
mod warm_watch_tests;
// The same, one account for a project: what a holder was started against is the account that its folder's project works on.
#[cfg(all(test, feature = "offscreen"))]
mod warm_watch_account_tests;
// The same, the window's side: the agent that a press of New Thread takes is the one that is held for (b2408).
#[cfg(all(test, feature = "offscreen"))]
mod warm_first_watch_tests;
// The way back from an agent's screen takes the held adapter, for each agent that holds one; a switch to a Thread that is alive starts nothing.
#[cfg(all(test, feature = "offscreen"))]
mod warm_back_tests;
#[cfg(all(test, feature = "offscreen"))]
mod switch_alive_tests;
// `Continue from a summary`: a new session of the same agent in the pane's place, with a summary in its field (`build55_carry_on_summary`).
mod carry_summary;
#[cfg(all(test, feature = "offscreen"))]
mod carry_summary_tests;
// A pane that is closed lets go of what it made: the views, the field of a Thread, the terminal under it.
#[cfg(all(test, feature = "offscreen"))]
mod closed_pane_lets_go_tests;
// The files that a Thread names, as chips, when its pane closes: the folder it wrote down, the menu of a chip, the presses that a frame still holds, and the Thread beside it that names the same file.
#[cfg(all(test, feature = "offscreen"))]
mod closed_pane_chips_tests;
mod awake;
#[cfg(all(test, feature = "offscreen"))]
mod project_settings_tests;
#[cfg(all(test, feature = "offscreen"))]
mod first_thread_tests;
#[cfg(all(test, feature = "offscreen"))]
mod first_minute_tests;
// `New Manager` of the palette: a Thread that is marked a Manager and briefed, with nothing sent.
#[cfg(all(test, feature = "offscreen"))]
mod new_manager_tests;
// `Make this agent a Manager` of a pane's menu: the mark, and the brief on the agent's line, with one note.
#[cfg(all(test, feature = "offscreen"))]
mod manager_make_tests;
#[cfg(all(test, feature = "offscreen"))]
mod switched_seam_tests;
#[cfg(all(test, feature = "offscreen"))]
mod agent_switch_note_tests;
#[cfg(all(test, feature = "offscreen"))]
mod across_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod closed_tab_seam_tests;
// The keys of the window are never left without a place to go (`fix114`, q2).
mod keys_kept;
#[cfg(all(test, feature = "offscreen"))]
mod keys_kept_window_tests;
// `Switch account` is not offered to a Thread of a Computer (`fix114`, q6).
#[cfg(all(test, feature = "offscreen"))]
mod switch_account_computer_window_tests;
// The window's model as a state machine: its commands and events in a random order, the invariants checked after each step.
#[cfg(all(test, feature = "offscreen"))]
mod model_walk_tests;
// What the walk found, each cut down to the steps that make it (and mended).
#[cfg(all(test, feature = "offscreen"))]
mod fuzz_found_tests;
// The row of `Stop the agent` over a Thread and the line of the Edit menu in a window: quiet while nothing runs, one stop where a turn does, and why where it cannot.
#[cfg(all(test, feature = "offscreen"))]
mod stop_door_window_tests;
// The strip of tabs asks for a few frames in a row and no more (`fix139`, i7).
mod strip_passes;
#[cfg(all(test, feature = "offscreen"))]
mod strip_passes_tests;
// A row of tabs that all fit does not scroll while its last tab goes out.
#[cfg(all(test, feature = "offscreen"))]
mod strip_closing_scroll_tests;
// A window that is drawn for longer than the bound ends its test (`testkit/wall.rs`, `fix139` i6).
#[cfg(all(test, feature = "offscreen"))]
mod wall_bound_window_tests;
// What the window monkey found with the keys of a hand (fix140), cut down and mended.
#[cfg(all(test, feature = "offscreen"))]
mod changes_keyboard_tests;
// A pane that is restored into a folder that is gone says so on its screen (fix146, b436).
#[cfg(all(test, feature = "offscreen"))]
mod restore_gone_folder_tests;
// The bar's menu gives the keyboard back to a pane that is drawn (fix145, c7: the monkey's seed 2092).
#[cfg(all(test, feature = "offscreen"))]
mod menu_keyboard_tests;
// A window made narrow and wide again keeps its panes, their drafts, their places and an open menu (`fix150`, b450).
#[cfg(all(test, feature = "offscreen"))]
mod narrow_window_tests;
// A tab split many times over comes back and is drawn (`fix150`, b462).
#[cfg(all(test, feature = "offscreen"))]
mod restore_deep_tests;
// What is typed into a pane that was restored a moment ago, before its agent is up (`fix150`, b462).
#[cfg(all(test, feature = "offscreen"))]
mod restore_typing_tests;
// An agent that ends a turn or asks while the window is away is told to the system with no frame drawn (`fix150`, b464).
#[cfg(all(test, feature = "offscreen"))]
mod away_status_tests;
// How a popover is put away: a press beside it, a second press on its own button, a wheel (`fix150`, b471).
#[cfg(all(test, feature = "offscreen"))]
mod popover_dismiss_tests;
// The tab to return to when the one in front is closed (`build96`, t1).
mod tab_history;
#[cfg(all(test, feature = "offscreen"))]
mod tab_history_tests;
// The x of the tab in front is drawn at rest (`build96`, t2).
#[cfg(all(test, feature = "offscreen"))]
mod tab_x_tests;
// The chip of a tab in the strip holds its mark, name and x in its middle where it is wider than they are (`fix398`).
// The rows of the one list of tabs: one line, the x under the pointer, one flat step to light a row, the eye's 46 (`build130_tab_list_one_list`).
#[cfg(all(test, feature = "offscreen"))]
mod tab_list_rows_tests;
// A project's heading folds on a press: the tab in front and what waits stay (`build130_tab_list_one_list`, group 5).
#[cfg(all(test, feature = "offscreen"))]
mod tab_list_fold_tests;
// The helpers of a Manager stand under its row, 16 points in, with how many there are and how many ask, and fold to the ones that ask (`design38_helpers_fold`).
#[cfg(all(test, feature = "offscreen"))]
mod tab_list_nest_tests;
// The chevron of a Manager's row is drawn only where a fold would put a helper away (his A1182).
#[cfg(all(test, feature = "offscreen"))]
mod tab_list_chevron_tests;
// A helper has no sign of a git branch in its tab or its row, and its Manager's row says how many helpers it has in words (his A992, H2 way A).
#[cfg(all(test, feature = "offscreen"))]
mod helper_signs_tests;
// A Manager and its helpers are one family wherever they are listed (his A1146e/f): the times end on one edge, the Manager's line names the helper that asks, the connector is the surface's own.
#[cfg(all(test, feature = "offscreen"))]
mod family_look_tests;
// The whole list goes away from a button and comes back from one: the head's hide button, the bar's show button, the palette's two commands, the View
// menu's line (`build130_tab_list_one_list`, group 6).
#[cfg(all(test, feature = "offscreen"))]
mod tab_list_hide_tests;
// A click on the tab of a Thread that was left comes back to it, whether it has begun or not, with the window leased while the Thread is told it is in front.
#[cfg(all(test, feature = "offscreen"))]
mod tab_return_tests;
// The mark of a conversation that stands still in a Thread out of sight: on its tab, on the chip of a folded project and in the list, and the press that goes back to the Thread.
#[cfg(all(test, feature = "offscreen"))]
mod tab_call_tests;
// The tabs have one way to be put away and one to bring back wherever they stand: the bar's button, the pin, the key and the two commands (his A1212c).
#[cfg(all(test, feature = "offscreen"))]
mod tab_control_tests;
// The project's chip of the bar is drawn only where there is a project to name (`build130_tab_list_one_list`, group 7).
#[cfg(all(test, feature = "offscreen"))]
mod tab_list_chip_tests;
// The head of the list for a person who never opened Customize View: the layout button is in the calm set and keeps a door (`build149`, t1); the eye is not (design36).
#[cfg(all(test, feature = "offscreen"))]
mod calm_list_head_tests;
// The key of the funnel of the tab list: Option-Command-I and, on a PC, Control-Shift-I (b2515).
#[cfg(all(test, feature = "offscreen"))]
mod activity_key_tests;
// The same key on a PC with a PC's keys bound: it reaches the command, no other command has it, and the tip of the funnel names it.
#[cfg(all(test, feature = "offscreen"))]
mod activity_pc_key_tests;
// The Sessions and the Projects have no button where the list of tabs holds them, and keep it everywhere else (`build297_sessions_in_the_list`, his A857, R5).
#[cfg(all(test, feature = "offscreen"))]
mod chrome_doors_tests;
// The filter of the list is a funnel in its foot, drawn whenever the list is; its line in the bar's one menu is for a list that is put away and for the drawer (design36, his A735 and A762).
#[cfg(all(test, feature = "offscreen"))]
mod filter_funnel_tests;
// A list that is put away leaves one row: the bar is not drawn, and the head at the top left wears the corner (`build149`, t2).
mod one_row;
// A Windows window has no one row (its bar is its caption: `one_row::one_row_allowed`), so what these read is a Mac's and a Linux's.
#[cfg(all(test, feature = "offscreen", not(windows)))]
mod one_row_tests;
// The button of Files and Changes in the first head of a window in one row, which has no bar to draw it (his A1027i).
#[cfg(all(test, feature = "offscreen"))]
mod files_door_one_row_tests;
// Choosing several tabs at once and closing them together (`build96`, t3).
mod tab_select;
#[cfg(all(test, feature = "offscreen"))]
mod tab_select_tests;
// One command folds every project but the one in front (`build96`, t4).
#[cfg(all(test, feature = "offscreen"))]
mod fold_all_tests;
// A tab or a project moved in the list of tabs, and the keys that move a tab up and down (`build96`, t5).
mod project_move;
#[cfg(all(test, feature = "offscreen"))]
mod move_tab_tests;
// A tab dropped on the heading of a project joins it, with the heading lit while the pointer is over it (b4266).
#[cfg(all(test, feature = "offscreen"))]
mod heading_drop_window_tests;
// `Focus filter` opens a shut filter and keeps the words of an open one (b4261).
#[cfg(all(test, feature = "offscreen"))]
mod focus_filter_tests;
// A tab moved to another project by words: the page of the palette, the line of the tab's menu and the two neighbours (b4266).
mod tab_to_project;
#[cfg(test)]
mod tab_to_project_tests;
#[cfg(all(test, feature = "offscreen"))]
mod tab_to_project_window_tests;
// A pane moved to another tab by words: the page of the other tabs, and the new tab that a typed name makes (b5118).
mod pane_to_tab;
// The tabs of a project kept under a name and put back by it (`Layouts...`, `Delete layout...`), and two panes of different tabs shown side by side for a while (`Compare with...`).
mod layouts;
mod compare_panes;
#[cfg(all(test, feature = "offscreen"))]
mod layouts_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod pane_to_tab_tests;
// `Next project`, `Previous project` and `Go to recent project`: a walk from one project to another by words (b5103, b5104, b5105).
mod project_walk;
#[cfg(all(test, feature = "offscreen"))]
mod project_walk_window_tests;
// `Back in project`, `Go to recent tab in project` and `Focus back in project`: Back, Go to recent tab and Focus back held to one project (b5108, b5109, b5114).
#[cfg(all(test, feature = "offscreen"))]
mod project_history_window_tests;
// `Rename project...`: a typed question that names the project of the tab in front (b5106).
mod project_rename;
#[cfg(all(test, feature = "offscreen"))]
mod project_rename_window_tests;
// `Send later…` on the Send button of a Thread: the question for the moment, and the look at what waits once a tick.
mod send_later;
#[cfg(all(test, feature = "offscreen"))]
mod send_later_window_tests;
// The settings key pressed again closes the settings (`build96`, t7).
#[cfg(all(test, feature = "offscreen"))]
mod settings_toggle_tests;
// `Make an automation…` on a message of a Thread: what the Thread is goes into the draft, and the settings open on the form (`automate.rs`).
#[cfg(all(test, feature = "offscreen"))]
mod automate_tests;
#[cfg(all(test, feature = "offscreen"))]
mod customize_doors_tests;

// Tab takes the row that is lit in the palette and the one search, as Return does (`build96`, t9).
#[cfg(all(test, feature = "offscreen"))]
mod palette_tab_tests;
// Who gave a tab its name: a program that names its pane (`cursio name`) never replaces a name that a person typed (`build105`, t1).
mod tab_naming;
#[cfg(all(test, feature = "offscreen"))]
mod tab_naming_tests;
// What the tabs hold for the number on the Dock icon: the Badge cells of the grid are asked of it (`build105`, `build106`, `fix163`).
mod dock_count;
// The tabs that the list of what goes on keeps for a program that runs in them or ended in them unseen, when `activity_idle` is on
// (`build117`, t1).
mod idle_tabs;
// The lines of what each busy pane of a tab is doing, under its name in the list of what goes on (`activity_each_process`, `build117` t2).
mod each_rows;
#[cfg(all(test, feature = "offscreen"))]
mod each_rows_tests;
#[cfg(all(test, feature = "offscreen"))]
mod tab_icon_colour_tests;
#[cfg(all(test, feature = "offscreen"))]
mod tabs_fill_tests;
#[cfg(all(test, feature = "offscreen"))]
mod shell_icons_tests;
// The numbers of the first nine tabs while Cmd is held, in the strip and in the list (`tab_numbers`, `build117` t6).
mod tab_numbers;
#[cfg(all(test, feature = "offscreen"))]
mod tab_numbers_tests;
// The icon of a tab behind that hops, again and again, while its agent asks or has ended its turn unseen (`tab_bounce`, `build117` t7; b3326).
mod tab_bounce;
#[cfg(all(test, feature = "offscreen"))]
mod tab_bounce_tests;
// The stack of cards that a tab of several panes is in the strip, and what a press on each card does (`build147`, t2).
mod tab_stack;
mod tab_fan;
#[cfg(all(test, feature = "offscreen"))]
mod tab_stack_tests;
// What the strip keeps for a carried chip's band and the plate that glides to the picked tab (b3337, b3313).
mod lone_tab;
mod strip_moves;
#[cfg(all(test, feature = "offscreen"))]
mod idle_tabs_tests;
// The number of a pane on the clipboard, as `cursio ps` prints it: the palette's command and the pane menu's line (`build105`, t5).
mod pane_number;
// The door of moving in to the person's own agent: which agents can be handed the keys, and the pane one starts in.
mod keys_agent;
// The tile of a tab for a pane that has no agent in it is the picture of the program in front of the pane (build101 t1).
mod program_tiles;
#[cfg(all(test, feature = "offscreen"))]
mod program_tiles_tests;
// The looks that a person writes by hand, in the window (build101 t3).
#[cfg(all(test, feature = "offscreen"))]
mod look_hand_tests;
// The panel at the right keeps its width and its page for each Tab (`build100_g3`, t1 and t2).
mod panel_memory;
#[cfg(all(test, feature = "offscreen"))]
mod panel_memory_tests;
// The tree of the files and its list as a Tab that comes back finds them (b5193).
#[cfg(all(test, feature = "offscreen"))]
mod files_memory_window_tests;
// The width of the work panel as a share of the room, the tree's own column and what a layout keeps of both (way B of the sessions study, his A1089a): the sums with no window.
#[cfg(all(test, feature = "offscreen"))]
mod panel_width_tests;
// The window that reads that width: the ways into the panel, the share that a first frame makes of a width in points, the window too narrow to hold it.
#[cfg(all(test, feature = "offscreen"))]
mod panel_width_window_tests;
// The keys of the window after the panel beside the panes was used with the mouse (b568).
#[cfg(all(test, feature = "offscreen"))]
mod page_keys_tests;
// The press of the copy of a folder at the top of the Files tree shuts the folder and brings the list back to its row (b5188).
#[cfg(all(test, feature = "offscreen"))]
mod files_fold_window_tests;
// A Project's colour: the person picks one of eight and it marks the chip, the group and the left edge of its tabs (`build100_g3`, t3).
mod project_colour;
#[cfg(all(test, feature = "offscreen"))]
mod project_colour_tests;
// The sheet that shows a picture as large as the window lets it, and zooms and pans it (`t4` of `build98_g2_threads_small_hands`).
mod picture_sheet;
// Back and Forward by their keys, through the real input path (build99, t1).
#[cfg(all(test, feature = "offscreen"))]
mod nav_history_tests;
// The side buttons of a mouse take the same two steps.
#[cfg(all(test, feature = "offscreen"))]
mod nav_mouse_tests;
// F6 between the areas and the arrow keys of the list of the tabs, through the real input path (build99, t2 and t3).
#[cfg(all(test, feature = "offscreen"))]
mod focus_areas_tests;
// The window that follows the system between two looks of the person's own (`build104` t1).
pub(crate) mod theme_pair;
#[cfg(all(test, feature = "offscreen"))]
mod theme_pair_tests;
// `Change keybinding...`: the list of the commands whose keys can be changed, and the pick that asks for the recorder (`build104` t2).
mod keybinding_pick;
// A key set on a command in the palette, and the Undo of the line that says so (b2510).
mod key_remap;
// `Explain a shortcut`: the next press is said in words and run by nobody.
mod explain_key;
mod version_copy;
// `Copy recent events` (b2577): what the window tells the diary, and the method that copies it.
mod diagnostics_copy;
// `Copy settings path` (`build132_rex_small_parity` t2, b649): the path of the settings file on the clipboard.
mod settings_path;
mod terminal_program;
#[cfg(all(test, feature = "offscreen"))]
mod keybinding_pick_tests;
#[cfg(all(test, feature = "offscreen"))]
mod key_remap_tests;
// The same, when the key is another command's: both lines are written, the foot names the command that lost the key, and Undo gives both back.
#[cfg(all(test, feature = "offscreen"))]
mod key_take_tests;
#[cfg(all(test, feature = "offscreen"))]
mod version_copy_tests;
#[cfg(all(test, feature = "offscreen"))]
mod diagnostics_copy_tests;
#[cfg(all(test, feature = "offscreen"))]
mod settings_path_tests;
// What the list of tabs calls this Mac (`this_mac_name`, `build132_rex_small_parity` t2, b649).
#[cfg(all(test, feature = "offscreen"))]
mod this_mac_tab_list_tests;
#[cfg(all(test, feature = "offscreen"))]
mod terminal_program_tests;
#[cfg(all(test, feature = "offscreen"))]
mod pane_style_tests;
// The panes of a tab made even when one opens or closes, when `autobalance_panes` says so (`build107`, t1).
mod autobalance;
#[cfg(all(test, feature = "offscreen"))]
mod autobalance_window_tests;
// A divider that takes the middle near it and keeps its cursor while it is held (`pane_divider.rs`; the numbers are Rex Beta's).
mod pane_divider;
#[cfg(all(test, feature = "offscreen"))]
mod pane_zone_window_tests;
// A saved layout that names a pane that is not there, or one twice, comes back put right and says so once (b490, `build107`, t5).
#[cfg(all(test, feature = "offscreen"))]
mod restore_mended_tests;
// A saved layout that names a pane that another pane took the place of comes back with the new pane in the old one's place (`PaneInfo::replaced`).
#[cfg(all(test, feature = "offscreen"))]
mod restore_replaced_tests;
// The fade of the panes that are not in front, by `fade_inactive`, `fade_amount` and `fade_window_inactive` (`build107`, t2).
mod pane_fade;
#[cfg(test)]
mod pane_fade_tests;
#[cfg(all(test, feature = "offscreen"))]
mod pane_fade_window_tests;
// The line round the pane that has the keyboard, as `focus_border_color`, `focus_border_strength` and `focus_border_animation` say (`build107`, t3).
mod focus_border;
#[cfg(all(test, feature = "offscreen"))]
mod focus_border_window_tests;
// A pane gets the keyboard when the pointer moves over it, when `focus_follows_mouse` says so (`build107`, t4).
mod hover_focus;
#[cfg(all(test, feature = "offscreen"))]
mod hover_focus_window_tests;
// The limit line's way on with another agent (`build109`: t2 the offer and the press, t3 the cases met by accident), and the banner that
// `cursio notify` asks for as a window says it (t5).
#[cfg(all(test, feature = "offscreen"))]
mod limit_continue_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod limit_continue_hostile_window_tests;
// The same line in a Thread that was begun on one account while another is in use: retry or Continue with goes by the account in use.
#[cfg(all(test, feature = "offscreen"))]
mod limit_continue_account_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod model_agent_switch_tests;
#[cfg(all(test, feature = "offscreen"))]
mod notify_banner_window_tests;
// The row `Terminal` of an empty Thread's list of agents: this tab becomes a plain shell in the same pane (`build115_new_tab_starts_calm`, t3).
#[cfg(all(test, feature = "offscreen"))]
mod agent_terminal_tests;
// The new tab's page: the window's list for its tiles, what a tile does, the tab's name and mark, and the page of the window with no tab (`design32_new_tab_start_page`).
#[cfg(all(test, feature = "offscreen"))]
mod start_page_tests;
// The chip of a new tab's page opens its list of folders, the list of places stands under the chip of a Thread's row, and what a choice does to the tab (`page_pickers`).
#[cfg(all(test, feature = "offscreen"))]
mod page_pickers_tests;
// A start in the window of a Computer: the page of the window with no tab starts here, `New tab on <Computer>` makes the tab the plus makes there, and the window of a Computer judges an agent by what that Computer has.
#[cfg(all(test, feature = "offscreen"))]
mod start_there_tests;
// The command that takes the window to full screen and back: its row of the palette and its line of the View menu, each in the words of what a press does now.
#[cfg(all(test, feature = "offscreen"))]
mod full_screen_tests;
// Deleting a look of the folder of looks from the picker, asked once (`build118` t1).
mod look_delete;
#[cfg(all(test, feature = "offscreen"))]
mod look_delete_tests;
// The name in the head of a Thread is a plain label where the foot has the row `Agent` (b632, `fix171`).
#[cfg(all(test, feature = "offscreen"))]
mod agent_head_label_tests;
// The name in the head where its room is short: a door's caret is counted with its words, and a name with room for under three letters is not drawn
// (`build158_thread_narrow_rules`).
#[cfg(all(test, feature = "offscreen"))]
mod head_name_tests;

// The switches of the Terminal and Notifications pages as palette commands: `set bell` (`build106`, t3).
mod setting_commands;
// What those commands do through the real keys of the palette, and with two windows (`build106`, t3).
#[cfg(all(test, feature = "offscreen"))]
mod setting_commands_tests;
// The doors of the palette to the rows of the settings pages, through its real keys (b3180).
#[cfg(all(test, feature = "offscreen"))]
mod setting_door_tests;
// The two interface styles in the window: the page of two names, the pick, `Toggle Glass` (`build119` t1).
#[cfg(all(test, feature = "offscreen"))]
mod interface_style_tests;
// The Glass in the window: its fills, and a frame of it at the widths a person has (`build119` t2).
#[cfg(all(test, feature = "offscreen"))]
mod glass_surfaces_window_tests;
// The tint of the Glass, and the Glass through a change of the look (`build119` t4).
#[cfg(all(test, feature = "offscreen"))]
mod glass_tint_tests;
// The Glass sidebar is the window's ground: the rim round the cards is the list's colour, and Classic is clear there (`fix308`).
#[cfg(all(test, feature = "offscreen"))]
mod glass_ground_window_tests;
// Where the cards of every scene end, read from what the window paints: the ring of ground, the corners, the hairline (`design31`).
#[cfg(all(test, feature = "offscreen"))]
mod glass_edges_window_tests;
// The bar's buttons over the head of the card at the window's right edge, and what the head gives up for them (`design33_glass_like_rex`).
#[cfg(all(test, feature = "offscreen"))]
mod glass_head_window_tests;

// The list of the vertical tabs that hides until the pointer is at the left edge (`tabs_hide`, `build124`).
#[cfg(all(test, feature = "offscreen"))]
mod sidebar_hide_tests;
// The drawer of that list: the pointer's ear, the frame, the doors of a hand and the mark of a waiting tab (`tabs_hide`, `build124` t3).
mod sidebar_hide;
// Where the sessions are shown, in every layout (his A1089a): the last group of the list, of its drawer, or a card that hangs from the clock of the strip.
mod sessions_door;
// The same drawer at the left edge for a list that a hand put away, with `tabs_hide` at `never` (his A964b).
#[cfg(all(test, feature = "offscreen"))]
mod sidebar_edge_away_tests;
// The same drawer on the Glass: it lays no fill, the layer under its strip is cut away, and the strip reads what the list reads over any desktop (his A1037c).
#[cfg(all(test, feature = "offscreen"))]
mod sidebar_hide_glass_tests;
// The list's ground leaves with its rows and comes back with them: at seven moments of the move no row is outside the ground (his A1163g).
#[cfg(all(test, feature = "offscreen"))]
mod sidebar_glide_edges_tests;
// The door of the `+` button: a right press on it ends with Customize view, under the other kind of new tab (`build129`, t1).
#[cfg(all(test, feature = "offscreen"))]
mod plus_door_tests;
// A plain press on the `+` is New Tab, and the assistant's line of its right press opens the sheet over it.
#[cfg(all(test, feature = "offscreen"))]
mod plus_menu_tests;
// The tile `New assistant…` of the new tab's page: a plain press on the plus shows it, a press on it opens the sheet over the page, and a saved assistant's Thread takes the page's tab.
#[cfg(all(test, feature = "offscreen"))]
mod start_assistant_tests;
// The Thread of an assistant: whose it is, and the empty tab that it takes the place of.
#[cfg(all(test, feature = "offscreen"))]
mod assistant_thread_tests;
// The profiles of the config in the menu of that button: a press starts a Thread of the profile's agent with its model, effort and mode (`build150` t2).
#[cfg(all(test, feature = "offscreen"))]
mod profile_tab_tests;
// A tab that is muted: its banners, its sounds and its share of the Dock number stop while its dot stays (`build129`, t3).
mod tab_mute;
#[cfg(all(test, feature = "offscreen"))]
mod tab_mute_tests;
// The lines of the menu of a tab that move it a place (left and right along the strip, up and down in the list), and none where the tab has no place to go.
#[cfg(all(test, feature = "offscreen"))]
mod tab_move_menu_tests;
// A tab carried to either end of a strip that goes on scrolls it by itself: how fast, for how long, with one timer, and the gap that goes to the chip under the pointer.
#[cfg(all(test, feature = "offscreen"))]
mod strip_pull_tests;
// The widths that the strip holds after a tab is closed by its x with the mouse, and what ends the hold.
#[cfg(all(test, feature = "offscreen"))]
mod strip_hold_tests;
#[cfg(test)]
mod strip_hold_slid_tests;
// Where a pane that is carried to the strip or to the list puts its tab: the line in the strip, the gap in the list, and the drop that puts the tab there.
#[cfg(all(test, feature = "offscreen"))]
mod pane_place_tests;
// The list of what goes on in two orders, by session or with what needs the person first (`eye_group`, `build129` t4).
#[cfg(all(test, feature = "offscreen"))]
mod eye_group_tests;
// The menu of the funnel for a person who has not chosen: both words stand and the new default is ticked (his b4160).
#[cfg(all(test, feature = "offscreen"))]
mod activity_default_tests;
// The cards that ask about a default key that moved: once for a move, one at a time, behind what is new (his b4153).
#[cfg(all(test, feature = "offscreen"))]
mod moved_keys_tests;

// The home that a window test has of its own (`t4`, b644).
#[cfg(all(test, feature = "offscreen"))]
mod home_isolation_tests;

// What a fork takes from the Thread it was made from: its title and the options that the person had chosen (`fix180_thread_quality` t1, b703).
mod fork_carry;
#[cfg(all(test, feature = "offscreen"))]
mod fork_carry_window_tests;
// A Thread that went on with another agent and was not spoken to since, opened again: a window that starts again, a tab that is brought back (`fix179`, t1, b695).
#[cfg(all(test, feature = "offscreen"))]
mod carried_thread_tests;
// What a restart tells of the Threads it could not bring back or cut in a turn, what `Opt-Cmd-Q` asks about, and a window that has no server (`build288_restart_tells_the_truth`).
#[cfg(all(test, feature = "offscreen"))]
mod restart_truth_tests;
// The Threads of a window whose session server was killed under it are still in the layout it writes (`saved_agent_for`).
#[cfg(all(test, feature = "offscreen"))]
mod lost_server_kept_tests;
// A window closed and opened again over the same data folder, on a PC: its place and size, its tabs in their order and the split, and the folders of the panes.
#[cfg(all(test, windows, feature = "offscreen"))]
mod window_restart_tests;
#[cfg(all(test, feature = "offscreen"))]
mod quit_truth_tests;
// The questions that the same press answers are said by one function, in plain words, for as long as they are kept.
#[cfg(all(test, feature = "offscreen"))]
mod question_voice_tests;

// The title that a Thread carried, and the one that an agent keeps for its session (`fix179`, t2, b700).
#[cfg(all(test, feature = "offscreen"))]
mod across_title_window_tests;

// What the rows of a pane say while an agent's hook runs (`fix179`, t4, b697).
#[cfg(test)]
mod proc_rows_hook_tests;

// The foot of the brief that a switch writes: the tool that reads the earlier Thread is named only where the new Thread has it (`fix179`, t8, b627).
#[cfg(all(test, feature = "offscreen"))]
mod brief_foot_window_tests;

// The card of a turn that the agent's provider refused, as the agent's own log said it: its sentence and the two ways out (`fix182` t1, b721).
#[cfg(all(test, feature = "offscreen"))]
mod provider_failure_window_tests;

// The Go-to list's row of a Thread's tab wears the mark of its agent (`fix182` t4, b720).
#[cfg(all(test, feature = "offscreen"))]
mod tab_mark_window_tests;

// A failure that is a limit is amber and says `Limit · back in 2h`, where it was red and said `Failed` (`fix186`, t1, b767). The bar of the Quick Entry says it too (b5054).
pub(crate) mod limit_mark;
#[cfg(all(test, feature = "offscreen"))]
mod limit_mark_window_tests;
// A Thread that the window found at the stop of its limit when it took its pane up (Cursio was started again) says the time that was kept for its own Thread, and counts none from the moment it was found.
mod limit_found;
#[cfg(all(test, feature = "offscreen"))]
mod limit_found_window_tests;
// An idle window is drawn again at the second a window of a plan resets (`look_at_limits_at`), where the feed's windows are the test's own.
#[cfg(all(test, feature = "offscreen"))]
mod limit_reset_look_window_tests;

// What the menu of the eye says the list keeps (`build131_tab_list_computers_and_eye`, b755).
#[cfg(all(test, feature = "offscreen"))]
mod eye_keeps_tests;
// The right end of a row of the list at rest (`build131_tab_list_computers_and_eye`, t3).
#[cfg(all(test, feature = "offscreen"))]
mod tab_list_slot_tests;
// `Split pane best fit`: Split right or Split down, chosen by the shape of the pane (`build132_rex_small_parity` t1, b648).
#[cfg(all(test, feature = "offscreen"))]
mod split_best_fit_tests;
// `Send Key`: an entry `send-ctrl-u` of `[keys]` types a key into the Terminal pane that has the keyboard (`build132_rex_small_parity` t1, b648).
#[cfg(all(test, feature = "offscreen"))]
mod send_key_window_tests;
// Control-C in a Terminal pane on a PC, and the line that starts an agent in the shell of a pane.
#[cfg(all(test, feature = "offscreen"))]
#[path = "windows_pane_keys_tests.rs"]
mod windows_pane_keys_tests;
// One mark for each tab of the horizontal strip: the tile in front and a quiet `+N` (`build133`, t1).
#[cfg(all(test, feature = "offscreen"))]
mod strip_mark_tests;
// The pile of the vertical list: one or two cards behind the tile, told from the picked row's fill (`build133`, t1).
#[cfg(test)]
// The pin of a pinned tab: a button in the compact chip that is drawn under the pointer only (`build133`, t2).
#[cfg(all(test, feature = "offscreen"))]
mod tab_pin_tests;
// The bar's one height, one centre line and one table of gaps, read from the boxes it draws (`build133`, t3).
#[cfg(all(test, feature = "offscreen"))]
mod bar_rhythm_tests;
// The head's one centre line and one gap between its buttons, read from the boxes it draws (`build133`, t4).
#[cfg(all(test, feature = "offscreen"))]
mod head_rhythm_tests;
// The key of the head's switch between a Thread and the agent's own screen, pressed in a window (`build133`, t5).
#[cfg(all(test, feature = "offscreen"))]
mod switch_key_tests;
// `Check for Updates`: the look that a person asks for, with its sentence (`build135_updates_download`, t1).
mod update_now;
mod update_download;
mod update_official;
// The versions of the agents read again where the file under a kept version is not the program that runs now.
mod update_reread;
#[cfg(all(test, feature = "offscreen"))]
mod update_reread_tests;
#[cfg(all(test, feature = "offscreen"))]
mod update_now_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod update_download_window_tests;
// `Retry` on a failed download of a newer Cursio fetches the file again at once, and the row says how it ended.
#[cfg(all(test, feature = "offscreen"))]
mod update_retry_window_tests;
// The check of the program that runs, as the window starts it: once for its file, never for an older version.
#[cfg(all(test, feature = "offscreen"))]
mod update_official_window_tests;
// ⌘V with a picture and no words in an agent's Terminal pane types Ctrl+V for the agent to read it (`build141`, t2).
mod paste_picture;
#[cfg(all(test, feature = "offscreen"))]
mod paste_picture_window_tests;
// The stars of the list of models: a press is written to the config and told to the other Threads (`build138_thread_send_models` t2).
mod model_stars;
// The line under a Thread's row, the agent and the model, for `list_rows = "with_model"` (`build138_thread_send_models` t3).
mod model_rows;
#[cfg(all(test, feature = "offscreen"))]
mod model_rows_tests;
// A Thread that goes on by itself when its agent's limit resets, for the person who turned that on (`limit_go_on`, build137 t3, I03).
mod limit_go_on;
// What a spoken conversation takes from the window of one computer: the Thread it can be held with, its look, what the agent said and the words that go to it (`voice_call`).
mod voice_call;
#[cfg(all(test, feature = "offscreen"))]
mod limit_go_on_window_tests;
// One word to go on with every Thread that a limit stopped, once the limit has reset: `Continue all 3` on the banner and a command of the palette
// (`build230`, item 4, his A703).
mod continue_all;
#[cfg(all(test, feature = "offscreen"))]
mod continue_all_window_tests;
// One press for every Thread that a restart cut (b2414).
#[cfg(all(test, feature = "offscreen"))]
mod continue_cut_window_tests;
// The row of an agent's update: the line runs where `Update` is pressed, and the tab that `Open in Terminal` types it into is followed (`build139_agent_update_follows`, t1).
mod agent_update;
#[cfg(all(test, feature = "offscreen"))]
mod agent_update_window_tests;
// The update of an agent that runs where `Update` is pressed, and the row that says how it goes.
#[cfg(all(test, feature = "offscreen"))]
mod agent_update_in_place_tests;
// What the window tells the Settings window of the versions while an update runs, and what a line that changed nothing leaves behind (the mark, the count, the press).
#[cfg(all(test, feature = "offscreen"))]
mod agent_update_told_tests;
// What the window offers for a copy that its card's lines cannot reach or its way has not got yet, and what a line that needed the person leaves behind.
#[cfg(all(test, feature = "offscreen"))]
mod agent_update_reach_tests;
// `/upgrade` in a Thread: the same update, begun by the Thread, and the lines that the Thread says of it.
#[cfg(all(test, feature = "offscreen", unix))]
mod agent_update_thread_tests;
// The commands a person keeps for a Project in the pane's Services card (`[[service]]`, build145 t5 and t6, R17).
#[cfg(all(test, feature = "offscreen"))]
mod own_services_window_tests;
// A picture pasted into a Terminal pane whose agent no card knows is said once and not dropped in silence (`fix204` t5, b907).
#[cfg(all(test, feature = "offscreen"))]
mod paste_picture_note_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod agent_update_quiet_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod agent_update_not_run_window_tests;
// The end of a followed tab, a cancelled tab and a second press, told for the program that a Thread of the agent runs.
#[cfg(all(test, feature = "offscreen", unix))]
mod agent_update_selected_window_tests;
// The end of a command in a pane is told to the shell, which tells the Agents page of Settings.
#[cfg(all(test, feature = "offscreen"))]
mod command_ended_window_tests;
// What a scripted run says a pane runs (the step `procs`), so that the pictures of a pane's programs are the same in every draw (b949).
#[cfg(feature = "offscreen")]
mod proc_seed;
#[cfg(all(test, feature = "offscreen"))]
mod proc_seed_window_tests;
// The hud of a pane is told apart by the computer as well as by the pane's number (b993).
#[cfg(all(test, feature = "offscreen"))]
mod pane_hud_key_tests;
// The card of a head's list hangs under the bar of the pane's own find where one is up, and not over its field and its switches.
#[cfg(all(test, feature = "offscreen"))]
mod pane_hud_find_tests;
// The front mark of a row of the vertical list is the pane its title names, and its pile stands clear of the title (b991).
#[cfg(all(test, feature = "offscreen"))]
mod list_front_mark_tests;
// The quiet `+N` of a tab of more than three agents in the vertical list and the overview (b992).
#[cfg(all(test, feature = "offscreen"))]
mod stack_count_tests;
// Nothing of the list at the side moves under the pointer, across its controls or when it leaves, and the titles of single and stacked tabs begin at one place (A1572).
#[cfg(all(test, feature = "offscreen"))]
mod sidebar_still_tests;
// One rule for the colour of a tab and the first line of a row, whichever way the eye is (`build201_tabs_calm` t1, A666).
#[cfg(all(test, feature = "offscreen"))]
mod tab_one_rule_tests;
// A float that is put away stands as a chip in the strip along the foot of its tab and is a pane of the tab still (b681).
#[cfg(all(test, feature = "offscreen"))]
mod float_minimize_tests;
// The strip of chips is drawn from one place, in one row, clear of the floats and the pile, with a `+N` chip for what has no room (b681).
#[cfg(all(test, feature = "offscreen"))]
mod float_strip_tests;
// The chip in the bar that says a key mode is on, and the press on it that leaves the mode (k2 of build184).
#[cfg(all(test, feature = "offscreen"))]
mod key_mode_chip_tests;
// A key that runs a program of the person's own: the question of the first run, the run, the notice of a failure (k3 of build184).
#[cfg(all(test, feature = "offscreen"))]
mod key_run_tests;
// `Explain a shortcut`: the next press is said in a line and run by nobody, and each end of the wait leaves the next press to go where it goes.
#[cfg(all(test, feature = "offscreen"))]
mod explain_key_window_tests;
// What the answer says against where the press really goes: Russian presses, the keyboard moving between a Terminal and a Thread, two commands on one key, a key mode, and what is kept.
#[cfg(all(test, feature = "offscreen"))]
mod explain_key_recipient_window_tests;
// The same for the states a pane has of its own (copy mode, Option held with a letter, a permission that waits and a card that has the keyboard), and for the repeats of a key that was explained and is held.
#[cfg(all(test, feature = "offscreen"))]
mod explain_key_modes_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod key_mode_palette_tests;
// The window as the editor of a colour scheme sees it: the preview and the way back (`build185_rex_theme_editor`).
mod look_editor;
// `Insert recent path...` (`build186`, l2): the list, the typing of the path that is picked, and the key that a person gives it.
#[cfg(all(test, feature = "offscreen"))]
mod recent_paths_window_tests;
// `Insert recent path...` as a place to browse: a typed path is looked into, Tab completes it, the paths put into a pane come back first with a clock and Command-Delete takes one out.
#[cfg(all(test, feature = "offscreen"))]
mod insert_path_window_tests;
// The head of a pane is painted over the scene that lies behind its Thread, and the buttons of a float's head too (b4679).
#[cfg(all(test, feature = "offscreen"))]
mod head_over_scene_tests;
// With the list of the tabs at the left the head of a pane stands in the bar's row: one row at the top of the window, not two (`design22_one_row_chrome`).
mod head_row;
#[cfg(all(test, feature = "offscreen"))]
mod head_row_tests;
// A pointer that did not move brings no head: the window changed under it (the pill went, a pane moved) and the head that is newly under it is not lit until it moves (b4681).
mod heads_still;
#[cfg(all(test, feature = "offscreen"))]
mod heads_still_tests;
// The cards of the window as ONE surface, in either interface style of a Mac: how much ground they leave at the window's edges and what each side of a card meets (`design31_glass_one_surface`).
mod one_surface;
// The list of the vertical tabs at the right edge as well as the left (`tabs_side`, `build187`, b673): where it stands, from one place, and what a change of the side lets go of.
mod tabs_side;
// Where the cards stand for a list at either edge, and a window with the list at the right (`tabs_side`, `build187`, b673).
#[cfg(all(test, feature = "offscreen"))]
mod tabs_side_tests;
// A keyboard move between two panes of one tab is quiet: no strip, no swing of the cards, no frame asked (`build201_tabs_calm` t3, A669).
#[cfg(all(test, feature = "offscreen"))]
mod pane_switch_calm_tests;
// A press anywhere on a Thread's own area makes its pane the one that has the keyboard, with two Threads in a tab or a Thread beside a Terminal (`chat_ui::press_focus`).
#[cfg(all(test, feature = "offscreen"))]
mod thread_press_focus_tests;
// A pane that is started with the line of a Thread shows the Thread from its first frame, with the last of its session where it goes back to one, and a switch to a Thread has no card (`thread_at_once`).
mod thread_at_once;
#[cfg(all(test, feature = "offscreen"))]
mod thread_at_once_tests;
// What a Thread that comes back from the agent's own screen to an OpenCode session shows: the rows of the agent's database, or the words it left (fix471).
#[cfg(all(test, feature = "offscreen"))]
mod thread_at_once_tail_tests;
// Where the work of a new Thread runs, `This folder` or `New worktree`, as the window keeps the choice, looks at the folder and makes the worktree for the first
// message (`design27_new_task_as_a_chip`); the Thread draws the chip (`chat_ui::isolation`).
mod isolation;
// `Implement in a new Thread` under a plan that was decided: a new Thread of the same agent in the same folder with the plan in its field, unsent
// (`chat_ui::plan_door`, `b1535`).
mod plan_door;
#[cfg(all(test, feature = "offscreen"))]
mod plan_door_tests;
// The Run button in the head of a block of shell in a Thread: a new Terminal tab in the Thread's folder with the block typed into it (`chat_ui::run_block`).
mod block_run;
#[cfg(all(test, feature = "offscreen"))]
mod block_run_tests;
// `Copy Thread as markdown` in the head menu of a pane that shows a Thread: the Thread of the pane as a document on the clipboard (`chat::export`).
mod thread_export;
#[cfg(all(test, feature = "offscreen"))]
mod thread_export_tests;
// A press of the switch that goes back to the form it came from gives the Thread the rows above its session (`switch_back`).
#[cfg(all(test, feature = "offscreen"))]
mod switch_back_rows_tests;
// A screen that is only starting up again after a restart has no turn to break off, so the press of the switch asks nothing (`switch_of`).
#[cfg(all(test, feature = "offscreen"))]
mod switch_resuming_tests;
// A tab that is closed and brought back wears the name its pane wore (`closed_record`, `reopen_closed_tab`).
#[cfg(all(test, feature = "offscreen"))]
mod closed_tab_worn_tests;
// A Thread that nobody spoke in has no session to go back to: its tab comes back as a new Thread (`closed_record`, `reopen_closed_tab`, `fix_thread_start_burst`).
#[cfg(all(test, feature = "offscreen"))]
mod closed_tab_silent_tests;
// The words typed into a Thread and not sent are in its field when the tab that was closed is brought back.
#[cfg(all(test, feature = "offscreen"))]
mod closed_tab_words_tests;
// `No tab was closed lately` is a plain note, not an error (`reopen_closed_tab`, `open_closed_tabs`, b1887).
#[cfg(all(test, feature = "offscreen"))]
mod closed_tab_none_tests;
// A note that only tells (nothing to zoom, no pictures, no screen to read) is said with no mark: a tick would say that something was done.
#[cfg(all(test, feature = "offscreen"))]
mod plain_notes_tests;
// The `Set up Droid` pill of a pane's head puts hooks into Droid's folder as it does for every other agent, and the pane then reads its state like theirs.
#[cfg(all(test, feature = "offscreen"))]
mod droid_pill_window_tests;
// A press into a field that a Thread draws besides its line to write in (the bar of its find, the box that edits a message, the answer to a helper, the card
// that asks) makes that pane the one that has the keyboard (`Workspace::sync_focus`).
#[cfg(all(test, feature = "offscreen"))]
mod pane_focus_field_tests;
// A draft that Control-S puts aside in the Thread of one pane stays aside while the keyboard is in the shell beside, where the key is the shell's, and comes back
// with the key in the Thread.
#[cfg(all(test, feature = "offscreen"))]
mod draft_aside_panes_tests;
// The `Set up Antigravity` pill of a pane's head puts Cursio's own named hook into Antigravity's `config` folder as it does for every other agent, and the pane then reads its state like theirs.
#[cfg(all(test, feature = "offscreen"))]
mod antigravity_pill_window_tests;
// The `Set up Hermes Agent` pill of a pane's head puts Cursio's `hooks:` block into Hermes's `config.yaml` and its pairs into the allowlist, refuses a config that has a `hooks:` of its own, and the pane then
// reads its state like the others'.
#[cfg(all(test, feature = "offscreen"))]
mod hermes_pill_window_tests;
// The window's top row that shows only under the pointer while it is away (`chrome`, design40): the window's side of the pill, its ears, its frame and its glide
// (the rule is `sidebar::reveal`).
mod chrome_pill;
// The soft tone under the pill that comes over the panes (b3303).
mod chrome_scrim;
// The room that the top row gives back while it is concealed: the cards begin at the window's edge and the heads lie over their first rows.
mod top_room;
// The band of a card's body that a head lying over it covers, and what begins under it.
#[cfg(all(test, feature = "offscreen"))]
mod head_band_tests;
#[cfg(all(test, feature = "offscreen"))]
mod chrome_pill_tests;
// The name of the first head while the tab list goes away and comes back: never under the window's buttons, and no jump between two frames (`fix461`, his A979h).
#[cfg(all(test, feature = "offscreen"))]
mod head_row_while_list_moves_tests;
// The panes, the contents, the panel at the edge and the head's corner room move on the list's one curve for its one time (his A1044a-b, rule 18).
#[cfg(all(test, feature = "offscreen"))]
mod list_curve_tests;
// The fold of the list, frame by frame: the first pane and each control that stands before the door and after the move are where the list's one curve puts them in every frame, and the program in the pane is told its size once, when the move is over (his A1118).
#[cfg(all(test, feature = "offscreen"))]
mod sidebar_fold_tests;
// The head of the list is ONE row at the window's top, in every look and wherever the pointer is: the lights' room, the button that puts the list away, the chip of the projects and the search, none over another and none that moves (his A1283i, A1234c).
#[cfg(all(test, feature = "offscreen"))]
mod head_one_row_tests;
// The picked tab's shadow is not cut at the pill's own edge: the strip's box reaches past its first and its last chip, and the layout reads the room as it did (`fix406`).
#[cfg(all(test, feature = "offscreen"))]
mod strip_shadow_room_tests;
// The fades at the ends of a strip of tabs that goes on end in the colour of the bar behind them, not in the ground tone, which in a dark look is darker (`fix429`).
#[cfg(all(test, feature = "offscreen"))]
mod strip_fade_window_tests;
// What the person's hand made of the card of `Ask on the side` (`build279_side_card_moves_and_resizes`) is the window's: read from the layout when it begins,
// given to every Thread in one cell (`files.side_card`), and written with the rest of the layout.
#[cfg(all(test, feature = "offscreen"))]
mod side_card_tests;
// The list is ONE column (his A858, `research95`): its head holds the search and its foot the one menu while it stands in the layout, and the bar has neither then.
#[cfg(all(test, feature = "offscreen"))]
mod chrome_column_tests;
// The bar whose tabs hide: not in the layout while it is away, over the panes when it comes, under the menu bar's place in full screen (b3304, his A1151a).
mod fullscreen_host;
#[cfg(all(test, feature = "offscreen"))]
mod fullscreen_host_tests;
// What the room that the bar gives does to the panes: where they stand, that the bar moves none, that it takes the press that lands on it, and who takes the window.
#[cfg(all(test, feature = "offscreen"))]
mod bar_room_tests;
// A lone tab is drawn whole or told by the chip of the tabs, and the search and the menu are never cut by the window's edge, at every width.
#[cfg(all(test, feature = "offscreen"))]
mod lone_tab_tests;
// A capsule of the bar's right end that has no room is dropped whole and never cut by the window's edge (b4649).
#[cfg(all(test, feature = "offscreen"))]
mod bar_whole_capsules_tests;
// A helper whose Thread is on its way up is told to the roster over its Manager's field as starting, once the start has gone on for two seconds (`starting_helpers`).
#[cfg(all(test, feature = "offscreen"))]
mod family_starting_tests;
// A helper at work whose agent has said nothing for longer than it may is told to the roster over its Manager's field as quiet (`quiet_helpers`).
#[cfg(all(test, feature = "offscreen"))]
mod family_quiet_tests;
// The light over the top edge of a Glass window (`Theme::window_rim`, `Workspace::window_rim`, fix414): there in the Glass of a Mac and nowhere else, laid under the cards.
#[cfg(all(test, feature = "offscreen"))]
mod window_rim_tests;
// The Computers in the palette stand in the order that Settings, Computers keeps (`machine_order`).
#[cfg(all(test, feature = "offscreen"))]
mod palette_computers_order_tests;
// The chip at the left of the tabs and its menu: the strip shows the tabs of ONE project, or of all (`build311_horizontal_project_chip`, his A912a and A912b).
mod strip_scope;
#[cfg(all(test, feature = "offscreen"))]
mod strip_scope_tests;
// The folders that the layout keeps a lock, a colour or a scope for are asked together, away from the thread that draws (`stuck_disk::dirs_among`).
#[cfg(all(test, feature = "offscreen"))]
mod layout_disk_stuck_tests;
// A pane that takes the place of another is in the layout that is written at once, not after the moment the window waits.
#[cfg(all(test, feature = "offscreen"))]
mod replace_saves_layout_tests;
// The strip of the horizontal tabs at the window's foot (`strip_at = "bottom"`, his A1039f): its row, the room it takes and the places that stand over the foot of the panes.
mod strip_bottom;
#[cfg(all(test, feature = "offscreen"))]
mod strip_bottom_tests;
// The strip that hides until the pointer is at its edge (`tabs_hide = "auto"` read with the strip, his A1039f): the list's rule, fed the pointer as a mirror shows it.
mod strip_hide;
#[cfg(all(test, feature = "offscreen"))]
mod strip_hide_tests;
// Where whatever opens from the bar's controls or from a head's tools stands: four clear of the control's holder, on the side of the panes (`pack_head_and_bar_leftovers_1130`).
mod opens_from;
#[cfg(all(test, feature = "offscreen"))]
mod opens_from_tests;
// The Board's one cross in a window whose heads are the row (b4485).
#[cfg(all(test, feature = "offscreen"))]
mod board_close_tests;
// The card of a tab of the strip hangs from the chip and not from the pointer, so its edge is not across the labels of the chips beside (b3989).
mod strip_card;
#[cfg(all(test, feature = "offscreen"))]
mod strip_card_tests;
// The margin that keeps the strip that hides and the way it moves (a fade of 120 ms with a slide of eight points, no wait): Rex Beta's numbers, read for the strip.
#[cfg(all(test, feature = "offscreen"))]
mod strip_motion_tests;
// A switch of agent that would end what the old agent left running asks first (b2080): the window's side.
#[cfg(all(test, feature = "offscreen"))]
mod leaving_switch_window_tests;
// What another agent would receive, looked at before the switch: the card, and the switch that sends exactly what it showed.
#[cfg(all(test, feature = "offscreen"))]
mod handoff_preview_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod handoff_records_window_tests;
// What the assistant of a Project decided, on that card and in the words of the switch, with the account that the next agent starts with and a decision that was taken back.
#[cfg(all(test, feature = "offscreen"))]
mod handoff_decisions_window_tests;
// The brief that a new tab begins from, held against what the assistant decided until its agent reads it: a decision taken back, corrected or narrowed, two tabs at once, a closed or begun again tab, a folder that went.
#[cfg(all(test, feature = "offscreen"))]
mod handoff_new_tab_window_tests;
// `Resume at 18:40` on the limit line goes on by itself at the reset (b2064): the window's side.
#[cfg(all(test, feature = "offscreen"))]
mod limit_resume_hand_window_tests;
// The palette's `Resume when the limit resets` and `Compact context`: listed where the limit line's button and the tray's row are, and pressed through the real keys.
#[cfg(all(test, feature = "offscreen"))]
mod resume_compact_doors_window_tests;
// The clock is back in the strip: the button that opens the Sessions panel, first after the lights, and its line in the menu where a person hid it (`build_horizontal_sessions_door`, his A983b).
#[cfg(all(test, feature = "offscreen"))]
mod sessions_clock_window_tests;
// The vertical list's own chip of the projects in the second row of its head, and the list it narrows (`build_vertical_list_project_chip`, his A983a).
#[cfg(all(test, feature = "offscreen"))]
mod list_project_chip_tests;
// A look that the settings point at is worn while they do and put back when they leave (`try_choice`, `untry_choice`).
#[cfg(all(test, feature = "offscreen"))]
mod look_try_tests;
// `Minimize all floating panes` is a toggle and the menus of the chips start with `Show all` (b2272).
#[cfg(all(test, feature = "offscreen"))]
mod float_show_all_tests;
// `New floating pane`: a new shell floats over the pane under the keyboard, in a tab of one pane too (b2273).
#[cfg(all(test, feature = "offscreen"))]
mod float_new_pane_tests;
// A new float is told to the server after its shell was asked for, not before: the server answers `no such pane` to a word about a pane it does not have.
#[cfg(all(test, feature = "offscreen"))]
mod float_started_tests;
// A pane that floats is drawn once whatever the width: the layout docks floats by the room the panes END with, the float layer goes by the room of the frame (`float::frame::layout_holds_the_floats`).
#[cfg(all(test, feature = "offscreen"))]
mod float_docked_once_window_tests;
// The words of the window at the contrast of `text_contrast` (b2025): a window is made in it, takes it when the setting moves and puts it back.
#[cfg(all(test, feature = "offscreen"))]
mod text_contrast_window_tests;
// The window's side of `tint_with_theme` (b3480): a window is made with the colours of its look on its surfaces or not, takes the setting when it moves and puts it back.
#[cfg(all(test, feature = "offscreen"))]
mod tint_with_theme_window_tests;
// The shells of a PC as ways to open a new tab, the rows `New Tab: SHELL` of the palette and the lines of the menu of the `+` (`os_shell::list`, b2507): the window's side.
mod shell_tab;
#[cfg(all(test, feature = "offscreen"))]
mod shell_tab_tests;
#[cfg(all(test, feature = "offscreen"))]
mod shell_menu_tests;
// What a New Thread starts with when the settings name a profile for it (`default_profile`, `agent_switch::default_profile_start`).
#[cfg(all(test, feature = "offscreen"))]
mod default_profile_tests;
// The earlier line of a limit in the Thread in front, once for each window of a plan that is 80 per cent used (`limits::near`, b2780).
mod limit_near;
#[cfg(all(test, feature = "offscreen"))]
mod limit_near_window_tests;
// The picture of the window in front, which a key took, goes into the draft of the Thread that has the focus and is not sent (`window_capture`, b2604).
#[cfg(all(test, feature = "offscreen"))]
mod capture_door_tests;
// A command that the engine of a Thread runs for its agent through the client's terminal is a row of the pane's Processes that Stop ends, and the agent is not one; and the row of Devin
// in the Thread's list of agents (the card of Devin CLI).
#[cfg(test)]
mod proc_rows_client_terminal_tests;
#[cfg(all(test, feature = "offscreen"))]
mod devin_agent_row_tests;
// The tab of a helper that has finished, closed after the time that `[orchestration] helpers_close` says, unless it is pinned, in front, or anything of the helper is still at work or unsent.
mod helper_close;
#[cfg(all(test, feature = "offscreen"))]
mod helper_close_window_tests;
// The Thread of an agent that was typed in a Terminal pane, offered in the same pane as one quiet line with one button (`thread_offer`, b1588).
mod thread_offer;
// The words of a talk that began on a program's own screen and could not be typed there, kept over that screen for the person to put in (`screen_words`).
mod screen_words;
// The ways out that would let go of the words that a dictation kept for the person to put in (closing their pane, quitting, the restart for an update) ask first (`dictation_leave`).
mod dictation_leave;
// A new Thread of an agent whose plan is full says so before the first message, with the agent that is ready (`chat_ui::limit_ahead`, b2853).
#[cfg(all(test, feature = "offscreen"))]
mod limit_ahead_window_tests;
// The lists hold still under the pointer and settle when it leaves (`hold_still`, b2855). The sidebar's own tests call the real `Hold`.
pub(crate) mod hold_still;
#[cfg(all(test, feature = "offscreen"))]
mod list_hold_tests;
// What plugins put in the places of the window (`ui.place.set`, b2701): the chip next to the title of a pane's head, and the rule that a window on another Computer draws none.
mod plugin_places;
#[cfg(test)]
mod plugin_places_tests;
#[cfg(all(test, feature = "offscreen"))]
mod plugin_places_window_tests;
// The line under the field of a Thread and the item in the menu of a pane's head (`composer.line`, `pane.menu`, b2607): what the window keeps, makes and draws of them.
#[cfg(test)]
mod plugin_lines_menu_tests;
#[cfg(all(test, feature = "offscreen"))]
mod plugin_lines_menu_window_tests;
// The door between a Thread and the agent's own screen, by the id of a session, for the agents that are asked what they have (Droid first), and the Sessions panel that lists what they said.
#[cfg(all(test, feature = "offscreen"))]
mod switch_agents_door_tests;
// The messages that waited in the queue of a Thread come back in the field of the Thread that goes on with another agent.
#[cfg(all(test, feature = "offscreen"))]
mod switch_waiting_tests;
// The same in a window that is narrow, and through a second switch.
#[cfg(all(test, feature = "offscreen"))]
mod switch_waiting_narrow_tests;
#[cfg(all(test, feature = "offscreen"))]
mod switch_tools_window_tests;
// The head of a pane at rest is one rule for every card: a Thread of each card of the registry is walked through one table of states.
#[cfg(all(test, feature = "offscreen"))]
mod head_at_rest_cards_tests;
// The first slice of the Workspace area behind the language layer (`i18n_workspace_a`, his A1033): a counted noun, a sentence with a hole and a const key found in the
// Russian table, and no name that a machine reads put behind the language in the slice's 38 files.
#[cfg(test)]
mod language_a_tests;
// What the window does for a `cursio://` link (`b3637`, `deeplink`): a Thread of its own opens with the words on its line, or the reason is said as a note of the pane.
#[cfg(all(test, feature = "offscreen"))]
mod open_link_window_tests;
// The folder and the agent of a link, in the window (b2578).
#[cfg(all(test, feature = "offscreen"))]
mod link_open_window_tests;
// What the window does for the words and the files that another program's Services menu hands over (`b2582`, `Ask the agent in Cursio`, `Attach to a Cursio Thread`).
#[cfg(all(test, feature = "offscreen"))]
mod open_services_window_tests;
// What the person said of the + menu (`[agent_menu]`): the order of the agents in its list and the ones that are left out of it.
#[cfg(all(test, feature = "offscreen"))]
mod agent_menu_tests;
// The models that the person left out of an agent's list of models (`[model_hidden]`): the Threads that are open are told when the file changes.
mod model_hidden;
// What a new Thread of each agent starts with (`[agent_start.KEY]`): a level chosen in the foot of another agent's tab in the first menu is written there, and the Threads are told.
mod start_words;
// Quick Look of the links on the screen, in a window (b3544).
#[cfg(all(test, feature = "offscreen"))]
mod quick_look_window_tests;
// The next filter of the palette through the real keys (b3577).
#[cfg(all(test, feature = "offscreen"))]
mod palette_filter_tests;
// The palette that opens with the words of the last time (b3632), through the real keys.
#[cfg(all(test, feature = "offscreen"))]
mod palette_keeps_text_window_tests;
// The panes of a tab that has several, as rows of the one search (`palette_panes`): which have one, and what picking one does.
#[cfg(all(test, feature = "offscreen"))]
mod palette_panes_window_tests;
// The navigator of the panes (`Go to a pane`): the tabs and their panes as a tree, the pane in front lit, the computers that need a new try, and the same command closing it.
#[cfg(all(test, feature = "offscreen"))]
mod pane_navigator_tests;
// The View menu's submenus of choices in a window: the ticks follow the file, a line asks the door that Customize View asks (b3181).
#[cfg(all(test, feature = "offscreen"))]
mod view_menu_tests;
// A key that runs several commands one after another: the window's answer to its action, in the order of the file (b3659).
#[cfg(all(test, feature = "offscreen"))]
mod key_commands_tests;
// The limits of the agents at the foot of the tab list (b2837): the rule of a line and the strip that draws it; its window test reads where the strip stands and what a press on it asks for.
mod list_limits;
#[cfg(all(test, feature = "offscreen"))]
mod list_limits_window_tests;
// The standing agents at the foot of the tab list, a line `Talk to NAME` for each Automation that starts an agent, made as the strip of the limits is: its rule and the action of a press.
mod standing_strip;
// What the lists call the folder that Cursio made for one assistant alone: the assistant, by the name it has now.
mod assistant_folder_names;
// The assistants a person keeps (`crate::assistants`): what the window holds of them, the lines under the tabs, and what a press on one does; the sheet that makes or changes one; the strip that lists them.
mod assistant_allow;
mod assistant_models;
mod assistant_sheet;
pub(crate) mod assistant_identity;
mod assistant_strip;
mod assistant_room_host;
mod assistant_offer_card;
mod assistant_rules;
mod assistant_access;
// The page of an assistant that the Thread shows in place of its list: what the records say of that assistant in that Project, and where a press on a line of it leads.
pub(crate) mod assistant_toolbox;
mod assistant_files;
mod assistant_space;
mod assistant_transfer;
mod assistant_share;
mod assistant_computer;
mod assistant_persona;
mod assistants;
// `Make an automation…` in the menu of a message: the Thread's folder, agent and Computer are read for the draft that the settings open (`automate.rs`).
mod automate;
#[cfg(all(test, feature = "offscreen"))]
mod assistants_tests;
#[cfg(all(test, feature = "offscreen"))]
mod assistants_like_tests;
#[cfg(all(test, feature = "offscreen"))]
mod assistant_allow_tests;
#[cfg(all(test, feature = "offscreen"))]
mod assistant_models_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod assistant_recovery_tests;
#[cfg(all(test, feature = "offscreen"))]
mod assistant_home_denied_tests;
#[cfg(all(test, feature = "offscreen"))]
mod assistant_own_folder_tests;
// The work that an assistant hands to another agent: the preview a person says yes to, the Thread it is begun in and the result that comes back (`delegate.rs`).
mod delegate;
// What an assistant keeps in mind and what it did in the background, on a card.
mod assistant_notes;
mod assistant_review;
mod assistant_notes_background;
// What the first message of a conversation with an assistant tells of who it is and of what its person decided for it (`chat_ui::standing`).
mod assistant_told;
pub(crate) mod assistant_proposal;
#[cfg(all(test, feature = "offscreen"))]
mod assistant_notes_tests;
#[cfg(all(test, feature = "offscreen"))]
mod assistant_told_tests;
// What would be handed to an assistant named with `@` in a Thread, shown on a card before anything is handed over.
mod handover_card;
mod at_assistants;
#[cfg(all(test, feature = "offscreen"))]
mod handover_card_tests;
#[cfg(all(test, feature = "offscreen"))]
mod assistant_sheets_click_away_tests;
#[cfg(all(test, feature = "offscreen"))]
mod handover_card_keys_tests;
#[cfg(all(test, feature = "offscreen"))]
mod handover_late_words_tests;
#[cfg(all(test, feature = "offscreen"))]
mod handover_pair_tests;
// One reply that is written once and sent to several Threads that stay apart: the sheet, from the menu of the chosen tabs and the menu of a Manager's pane.
mod reply_sheet;
#[cfg(all(test, feature = "offscreen"))]
mod reply_sheet_window_tests;
// A Thread with no project works in a folder made for it, and a line of its tab's menu turns that folder into a project (`scratch_threads`).
mod thread_scratch;
#[cfg(all(test, feature = "offscreen"))]
mod thread_scratch_tests;
// A stand-in for an agent's adapter that leaves a marker where it works, and what the two lines of the menu of a Thread with no project leave of the agent.
#[cfg(all(test, feature = "offscreen"))]
mod thread_attach_kit_tests;
#[cfg(all(test, feature = "offscreen"))]
mod thread_scratch_stay_tests;
// A Thread with no project goes on in a project that exists, with the conversation it has (`Continue in project`): what decides it, the new Thread that is made ready apart, and the swap.
mod thread_attach;
#[cfg(all(test, feature = "offscreen"))]
mod thread_attach_tests;
// The list of tabs at the side put in order by the person's choice (`list_sort`): what each tab is read by, what the layout keeps, and the line of the funnel's menu that picks it.
mod list_sort;
#[cfg(all(test, feature = "offscreen"))]
mod list_sort_tests;
// The sections of the list at the side that the person makes (`list_sections`): the heading, its menu, the lines of a tab's menu and what a drop does.
mod list_sections;
#[cfg(all(test, feature = "offscreen"))]
mod list_sections_tests;
// The colours that a change is drawn in (`diff_colours`): a window is made in them, takes them when the setting moves and puts the look back.
#[cfg(all(test, feature = "offscreen"))]
mod diff_colours_window_tests;
// How much of the desktop shows through the Glass (`glass_amount`): a window is made with an amount, takes it when the setting moves and puts the look back at `0`.
#[cfg(all(test, feature = "offscreen"))]
mod glass_amount_window_tests;
// The text of a pane at `font.thin`: lighter when the setting moves while the window is open, and the weight it was when it goes back.
#[cfg(all(test, feature = "offscreen"))]
mod font_thin_window_tests;
// The name of a tab at `hide_private`: an address is a mask while the setting is on, and the tab is still called what it was.
#[cfg(all(test, feature = "offscreen"))]
mod hide_private_window_tests;
// The family and the size of code at `font.code_family` and `font.code_size`: a Thread that is open takes them when the setting moves, and the panes' own family is the one code has until another is named.
#[cfg(all(test, feature = "offscreen"))]
mod code_font_window_tests;
// The family of the words of the window at `ui_font`: a workspace names it for the library's theme when the setting moves, and the system's own is back when it is empty.
#[cfg(all(test, feature = "offscreen"))]
mod ui_font_window_tests;
// The order of the buttons in the head and in the foot of the list at `list_buttons`: a window draws them in the order the setting says, at either edge, and takes the other order when the setting moves.
#[cfg(all(test, feature = "offscreen"))]
mod list_buttons_window_tests;
// The line of keys at the foot of a menu, laid under its rows across the card (`b3307`).
#[cfg(all(test, feature = "offscreen"))]
mod pick_foot_tests;
// Cmd-W with nothing left to close closes the window; the key and the palette's row that open the Diagnostics page; the palette's row that opens the import dialog.
#[cfg(all(test, feature = "offscreen"))]
mod close_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod diagnostics_door_tests;
// `New standing agent`: the palette's row that opens the Automations page with the empty form of a new Automation open.
#[cfg(all(test, feature = "offscreen"))]
mod standing_agent_door_tests;
#[cfg(all(test, feature = "offscreen"))]
mod import_door_tests;
// `Import Thread...`: a file that was saved from a Thread opens in a tab of its own as a Thread with no agent in it, and the agent that is chosen goes on with it (`chat::thread_file`).
mod thread_import;
#[cfg(all(test, feature = "offscreen"))]
mod thread_import_tests;
// `Export Thread...`: the head menu and the palette ask the system for a place and write the Thread there, and what was written opens again as the same Thread.
#[cfg(all(test, feature = "offscreen"))]
mod thread_export_file_tests;
// The key of the search of the text of the files (Shift-Command-F) and its row in the one search.
#[cfg(all(test, feature = "offscreen"))]
mod text_search_keys_tests;
// The gallery of a Thread's pictures: its key, its sheet and the viewer over it.
#[cfg(all(test, feature = "offscreen"))]
mod picture_gallery_tests;
// The place that takes hold of a divider is wider than its gap and lies under the panes: which presses reach it and which do not.
#[cfg(all(test, feature = "offscreen"))]
mod divider_zone_tests;
// Split left and Split up: where the new pane goes in the tab's tree, and the three ways in.
#[cfg(all(test, feature = "offscreen"))]
mod split_toward_tests;
// New Thread on computer...: the list of the computers, what a pick asks of the shell, the cell that the window of that computer answers, and the key (b3539).
#[cfg(all(test, feature = "offscreen"))]
mod thread_on_computer_tests;
// The small picture of where a pane stands among the others of its tab, which the tile of its head shows when it is rested on.
mod pane_minimap;
#[cfg(all(test, feature = "offscreen"))]
mod pane_minimap_tests;
// When the head of a pane is drawn (`pane_head`: always, on hover or hidden) and the command that brings one back.
mod pane_head_shows;
#[cfg(all(test, feature = "offscreen"))]
mod pane_head_shows_tests;
// A finish that nobody has looked at is told to the system once (b2989): the next finish of that pane makes no banner and no tone, an ask or a failure still tells every time.
#[cfg(all(test, feature = "offscreen"))]
mod unread_finish_tests;
// Zen mode: one view over the whole window, with the chrome put away and put back as it was, and its ways out (`zen.rs`).
mod zen;
#[cfg(all(test, feature = "offscreen"))]
mod zen_tests;
// The palette's `Copy mode`: the Terminal pane in front goes into the mode and out of it (`b3462`).
#[cfg(all(test, feature = "offscreen"))]
mod copy_mode_command_tests;
// The ten lines of the palette for copy mode (b4267): listed over a Terminal, each reaching the mode of the pane in front.
#[cfg(all(test, feature = "offscreen"))]
mod copy_mode_lines_window_tests;
// The switcher of recent agents on Control-Tab and Control-Shift-Tab (b3699): the agents used last, opened by the chord and taken when Control is let go of.
mod recent_agents;
#[cfg(all(test, feature = "offscreen"))]
mod recent_agents_tests;
// The card of a pane and the line round the pane that has the keyboard bend continuously: the skins that a frame laid, read in a window.
#[cfg(all(test, feature = "offscreen"))]
mod pane_curve_window_tests;
// Copy and Paste in the menu of a file of the Files tree, and Move to Trash on a Mac (`b3369`): nothing is removed for good.
mod files_ops;
#[cfg(test)]
mod files_ops_tests;
#[cfg(all(test, feature = "offscreen"))]
mod files_ops_window_tests;
// Copy remote URL in the menu of a file (`b3385`).
mod files_remote_url;
// The window closed whole by its own key and its row of the palette (b3536), and Close tab that stays the tab's.
#[cfg(all(test, feature = "offscreen"))]
mod close_window_key_tests;
// Go to folder (b3545): the folders that a shell may be taken to, and the `cd` that the shell is given and runs.
mod go_to_directory;
#[cfg(all(test, feature = "offscreen"))]
mod go_to_directory_tests;
// The `...` in the head of the work panel: a new file or folder, and the panel over the whole window and back.
mod panel_menu;
// The panel of the files and the changes that fills the window (b3556), over the panes that stay where they are laid out.
mod files_fill;
#[cfg(all(test, feature = "offscreen"))]
mod files_fill_tests;
// The link of a Thread (b3588, b3634): copied from the pane in front, and opened by going back to the session and showing the message.
mod thread_link;
#[cfg(all(test, feature = "offscreen"))]
mod thread_link_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod quote_source_window_tests;
// The commands `Change light theme...` and `Change dark theme...`: a look picked for one side of the pair, written as that side only (b3360).
#[cfg(all(test, feature = "offscreen"))]
mod look_pair_commands_tests;
// A look that the editor of a colour scheme wrote: a window that follows the system keeps it for the side of its kind, any other window wears it.
#[cfg(all(test, feature = "offscreen"))]
mod look_save_tests;
// The panes of a tab as rows under it in the list (`b3340`): the chevron that opens them, a press on a line, its close cross, the card, the row that is shut again.
#[cfg(all(test, feature = "offscreen"))]
mod pane_well_tests;
// Which tabs have their panes unfurled and which lines they have, as the model of the list says them (`b3340`): no window, no frame.
#[cfg(test)]
mod pane_well_state_tests;
// The rows of the list in motion (`b3341`): the quiet rows of a heading that is pressed go and come over 200 ms, and the rows of the other view cross-fade in over the list's own move (`glide::ROW_SWAP`).
mod list_motion;
// How much of a fold's rows is listed as a function of the clock (`b3341`): no window, no frame.
#[cfg(test)]
mod list_motion_tests;
// The pictures of that motion, a frame at a time on a clock stepped by hand (`b3341`).
#[cfg(all(test, feature = "offscreen"))]
mod list_motion_window_tests;
// The foot of the list as a filter pill that widens while it is used (`b3342`): the field, the cross, the funnel in it, and where the pill is on its way.
mod foot_filter;
// How wide the pill is as a function of the clock (`b3342`): no window, no frame.
#[cfg(test)]
mod foot_filter_tests;
// The pill in a window: it takes the keyboard when it is pressed, widens, and takes the words back (`b3342`).
#[cfg(all(test, feature = "offscreen"))]
mod foot_filter_window_tests;
// The words typed in the foot narrow the tabs, the other computers and the Sessions as they are typed (`b3343`).
mod foot_narrow;
// Which words a row has to have and how the foot's words join the Sessions' own (`b3343`): no window, no frame.
#[cfg(test)]
mod foot_narrow_tests;
// The list narrowing in a window as words are typed (`b3343`).
#[cfg(all(test, feature = "offscreen"))]
mod foot_narrow_window_tests;
// Where the line that says what the window did stands (`notifications.position`, b3506): the foot of the middle of the panes, or one of five other places.
#[cfg(all(test, feature = "offscreen"))]
mod notice_position_tests;
// A notice set to the top stands under the heads of the first row of cards, with the tabs along the top as well as in the list.
#[cfg(all(test, feature = "offscreen"))]
mod notice_head_tests;
// What a notice does in the window: an error stays until it is put away, what goes by itself is held while it is read, a long message opens, and all of them stand in one column.
#[cfg(all(test, feature = "offscreen"))]
mod notice_card_window_tests;
// A program's progress on the marks of the strip: the ring on its pane's card and the working dots of a program that cannot say how far (b3328).
#[cfg(all(test, feature = "offscreen"))]
mod tab_progress_tests;
// A carried tab stays with its row: the strip's chip and the list's pill are held by the band (b3337).
#[cfg(all(test, feature = "offscreen"))]
mod band_ghost_tests;
// The plate that glides to the picked tab in the strip (b3313).
#[cfg(all(test, feature = "offscreen"))]
mod strip_plate_tests;
// A scroll over the list of the vertical tabs walks the tabs while `tabs_wheel` is on, and does nothing while it is off (b1850, B3).
#[cfg(all(test, feature = "offscreen"))]
mod sidebar_wheel_tests;
// Escape puts away one layer of the window at a time, the one on top first (b1850, D6).
#[cfg(all(test, feature = "offscreen"))]
mod escape_layers_tests;
// Home and End and the pages in the one search (b1850, D5).
#[cfg(all(test, feature = "offscreen"))]
mod palette_edge_keys_tests;
// PageUp, PageDown and typed letters on the list of the tabs (b1850, D5).
#[cfg(all(test, feature = "offscreen"))]
mod rail_page_keys_tests;
// A key given to a command that the table has no row written for runs it (b3549).
#[cfg(all(test, feature = "offscreen"))]
mod run_command_key_tests;
// A tab carried to either end of the list of the vertical tabs scrolls the list by itself: how fast, for how long, and with one timer (b1850, D8).
#[cfg(all(test, feature = "offscreen"))]
mod sidebar_pull_tests;
// The look of the window keeps the caps on the Worktrees of Tasks (`b3715`, `auto_clean.rs`; the rule is `worktree/cap.rs`): a cap that is set takes the Worktree used longest ago, in one line.
#[cfg(all(test, feature = "offscreen"))]
mod auto_cap_tests;
// The look of the window cleans away the Worktree of a Task that nobody has used (`b1554`, `auto_clean.rs`; the rule is `worktree/idle.rs`): each project's own days, one line, and what stays is said once.
#[cfg(all(test, feature = "offscreen"))]
mod auto_idle_tests;
// `tab_status` (b3179) in a window: with it off no tab draws the mark of how its agent stands, the head of a pane still does.
#[cfg(all(test, feature = "offscreen"))]
mod tab_status_tests;
// `tab_icon_count` (b3483) in a window: the strip, the list, the pinned chip and the overview's corner draw as many cards as it says, and `+N` for the rest.
#[cfg(all(test, feature = "offscreen"))]
mod tab_icon_count_tests;
// A key that shows what the window hides at the top for a few seconds: the window's side (`glance`), and the clock of the span (`sidebar::glance`).
#[cfg(all(test, feature = "offscreen"))]
mod glance_tests;
#[cfg(all(test, feature = "offscreen"))]
mod glance_heads_tests;
// The glass under each pane: the plan of the layers, and what a window in the Glass asks of the system.
#[cfg(all(test, feature = "offscreen"))]
mod pane_glass_tests;
// `Update when idle` (b3538): the update that waits goes on once no agent of the window is at work.
#[cfg(all(test, feature = "offscreen"))]
mod update_idle_window_tests;
// What holds the update that goes by itself back: a turn, a question, a command, a queued message and the person at the keys.
#[cfg(all(test, feature = "offscreen"))]
mod update_busy_tests;
// Review comments that no prompt has taken hold that update back too: it waits until they are added to a prompt or put away.
#[cfg(all(test, feature = "offscreen"))]
mod update_comments_tests;
// The words that a spoken conversation has not sent hold that update back too, and a press on `Restart` asks about them before the quit that would drop them.
#[cfg(all(test, feature = "offscreen"))]
mod update_call_tests;
// `Update when idle` on the card of an update that is ready: it waits for the agents alone, says what for, and can be cancelled.
#[cfg(all(test, feature = "offscreen"))]
mod update_restart_idle_window_tests;
// What a pane's menu says for the link or the path under the right button: Show in Finder, Preview (b3453).
#[cfg(all(test, feature = "offscreen"))]
mod menus_link_tests;
// The soft tap of the trackpad when a dragged divider takes the middle (b3438).
#[cfg(all(test, feature = "offscreen"))]
mod divider_tap_window_tests;
// `Close other panes`: the line of a pane's menu and the palette's command (b1618).
#[cfg(all(test, feature = "offscreen"))]
mod close_others_window_tests;
// The rim light of the line round the pane in front (`focus_border_sheen`, b3448).
#[cfg(all(test, feature = "offscreen"))]
mod focus_sheen_tests;
// The tools of a pane's head kept in sight at rest (`pane_buttons_at_rest`, b3452).
#[cfg(all(test, feature = "offscreen"))]
mod pane_buttons_rest_tests;
// What `animation_style` does to the panes, the line round the pane in front and the list of tabs: Off is at once, Natural is slower and swings past, the sidebar glides unless Off.
#[cfg(all(test, feature = "offscreen"))]
mod animation_style_window_tests;
// The key that opens the list of branches (Option-Command-.) and its row in the palette.
#[cfg(all(test, feature = "offscreen"))]
mod branch_picker_key_tests;
// The listening strip over a Thread's field follows dictation in the Thread that has the keyboard and in no other (`b3286`, `dictation_bar`).
#[cfg(all(test, feature = "offscreen"))]
mod dictation_bar_window_tests;
// What is dictated goes to the field of the Thread that is in front, and to the terminal of any other pane (`b3844`, `b3888`, `dictate`).
#[cfg(all(test, feature = "offscreen"))]
mod dictate_thread_window_tests;
// The words of a talk go to the pane it began in and to no other, whatever the keyboard did meanwhile: kept in the Thread, or let go, and never a byte into a terminal (`dictation_target`).
#[cfg(all(test, feature = "offscreen"))]
mod dictation_target_tests;
// A talk that began on a program's own screen and found the place changed keeps its words with that screen for the person to put in, and never types one of them (`screen_words`).
#[cfg(all(test, feature = "offscreen"))]
mod screen_words_tests;
// Words that a talk kept for the person to put in are asked about before a way of closing their pane lets them go, and the restart for an update waits for them (`dictation_leave`).
#[cfg(all(test, feature = "offscreen"))]
mod dictation_leave_tests;
#[cfg(all(test, feature = "offscreen"))]
mod update_kept_tests;
// The corrected words of a person at the window's level: which entries a Thread is given by its project and computer, what a press on the offer writes, and a word kept and used again after a restart.
#[cfg(all(test, feature = "offscreen"))]
mod dictation_terms_tests;
// Whether the place of a talk is there still, which is what the sound of a talk that failed is held for (`dictation_place_holds`).
#[cfg(all(test, feature = "offscreen"))]
mod dictation_place_tests;
// The order that the list stands its projects in (`project_order`: by hand, the one worked in last first, or the newest folder first).
#[cfg(all(test, feature = "offscreen"))]
mod project_order_tests;
// The faces of a pane at `font.bold_italic`: the ones the word names when the setting moves while the window is open, and both when it goes back.
#[cfg(all(test, feature = "offscreen"))]
mod font_bold_italic_window_tests;
// A whole tab put into the tab in front: the line of a tab's menu, and the offer over the panes while a tab is carried.
mod tab_merge;
#[cfg(all(test, feature = "offscreen"))]
mod tab_merge_tests;
// The landing of a pane that was let go on the strip: its card comes down into the place of the new tab's chip (b3338).
mod strip_landing;
#[cfg(all(test, feature = "offscreen"))]
mod strip_landing_tests;
// A tab behind says the line its agent waits with in the place of its title, for five seconds (`tab_words`, b3318).
mod tab_announce;
#[cfg(all(test, feature = "offscreen"))]
mod tab_announce_tests;
// The capsule after a tab's title that says how its agent stands in a word (`tab_words`, b3317).
mod tab_words;
#[cfg(all(test, feature = "offscreen"))]
mod tab_words_tests;
// The room for that word is the width of the title and not the count of its letters (b3918).
#[cfg(all(test, feature = "offscreen"))]
mod tab_words_room_tests;
// The window's own half of the plugins that are Luau code (b2711): started from this computer's folders, drawn as a program's chips and screens are, and no code of another Computer.
mod luau_half;
#[cfg(all(test, feature = "offscreen", feature = "luau"))]
mod luau_half_window_tests;
// The list of Threads at the side that a plugin gives: what the window asks of it, keeps, draws and puts back (`plugin_list.rs`, `plugin_list_view.rs`), and the sections that a plugin adds
// under the lanes of the Board by the same machinery (`plugin_board.rs`, drawn by `overview/trays_sections.rs`).
mod plugin_board;
mod plugin_list;
// What other plugins add to the rows of that list, in the room that its author leaves and the person agrees to (`plugin_list_slots.rs`).
mod plugin_list_slots;
#[cfg(test)]
mod plugin_list_slots_tests;
mod plugin_list_view;
#[cfg(all(test, feature = "offscreen", feature = "luau"))]
mod plugin_list_window_tests;
// The blocks of an answer that plugins draw, as the window asks for them: which plugin draws which language, and how the card of a block asks it (`plugin_host::blocks`).
mod plugin_blocks;
// The questions that plugins ask the person (`ui.input`, `ui.pick`, b2918): drawn in the one search, answered once for all the windows, and closed on the others.
mod plugin_prompt;
#[cfg(all(test, feature = "offscreen"))]
mod plugin_prompt_window_tests;
// The cross of the line of tips under the field of the empty Thread: the setting is written off and the Threads are told (`chat_ui::tips`, b3395).
mod tips;
// Which program opens each kind of file: the editor that the config names for the kind of the file (`[editor_kinds]`, through `editor::Ask`), and the one editor for every other.
#[cfg(all(test, feature = "offscreen"))]
mod editor_kinds_tests;
// The name and the logo of a project, wherever the window draws it (`[projects."/folder"]`, `Config::project_label`), and the lint that no place names a project by its folder without saying why.
#[cfg(all(test, feature = "offscreen"))]
mod project_name_tests;
// A project taken out of the list (`removed` of `[projects."/folder"]`): in no list of the window, nothing on the disk touched, listed again where it was once it is put back, and put back by a folder that is opened on purpose.
#[cfg(all(test, feature = "offscreen"))]
mod project_remove_tests;
// The account that a Thread goes on under after its limit: the one its folder is on, which is the project's where the project has one of its own (`accounts::use_for_project_in`).
#[cfg(all(test, feature = "offscreen"))]
mod limit_go_on_project_tests;
// Where a restart looks for the session of a Thread: on the account of its folder, which is the project's where the project has one of its own (`carry_on::session_exists_for`).
#[cfg(all(test, feature = "offscreen"))]
mod carry_on_account_tests;
// Taking the point where dividers meet (`Layout::junctions`): a press holds all of them and a pull moves them at once; a press along one divider holds that one alone.
#[cfg(all(test, feature = "offscreen"))]
mod junction_drag_tests;
// Go to recent pane and Focus back, in the tab and in the window: the order the panes had the keyboard in (`pane_trail`) and the four ways in.
#[cfg(all(test, feature = "offscreen"))]
mod pane_trail_window_tests;
// The name a person gives a pane (`pane_names`): the ways in, where it shows, what Escape and an empty name do, and what the layout keeps.
#[cfg(all(test, feature = "offscreen"))]
mod pane_names_tests;
// Reset terminal (`pane_reset`): the screen made new, its line in the menu, the command and the head's tool.
#[cfg(all(test, feature = "offscreen"))]
mod pane_reset_window_tests;
// The room that the head counts for its quiet tools (`pane_view::header_fit_with`).
#[cfg(test)]
mod pane_tools_tests;
// `Mark as unread` in the head menu of a Thread: the `New` line comes back over the work of its last turn (`b3289`, `thread_unread`).
mod thread_unread;
#[cfg(all(test, feature = "offscreen"))]
mod thread_unread_tests;
// Mark as unread on any tab or pane, Option-Command-U, and the marks that a file keeps over a restart (`unread_marks`, his b4146).
mod unread_marks;
// What each pane says of what was seen, for the list of what happened while away (`while_away`, `shell/while_away.rs`).
mod while_away;
#[cfg(all(test, feature = "offscreen"))]
mod while_away_tests;
#[cfg(test)]
mod unread_marks_tests;
#[cfg(all(test, feature = "offscreen"))]
mod unread_marks_window_tests;

// The panes of a tab as one surface cut by thin lines, the second look beside the cards (`pane_surface`, b3440): the drawing, and the tests of the arithmetic of it as the window lays it out.
mod sheet_look;
use sheet_look::pane_gap;
#[cfg(all(test, feature = "offscreen"))]
mod sheet_look_window_tests;
// The text of the terminals held to a higher floor where the programs chose their colours for the other ground, and the one line that says why (`News::ProgramsFor`, b4939).
mod raised_contrast;
#[cfg(all(test, feature = "offscreen"))]
mod raised_contrast_tests;
// `Go to recent folder...`: the list of the folders, the line that makes the pane go to the one that is picked, and the key that is the pane's at its prompt.
#[cfg(all(test, feature = "offscreen"))]
mod recent_directory_window_tests;
// A pane comes in and goes out as Rex Beta's windows do: it pops in about its own centre, a closed one shrinks and clears, the others glide on a spring (b3449).
#[cfg(test)]
mod split_pop_tests;
#[cfg(all(test, feature = "offscreen"))]
mod split_pop_window_tests;
// The palette's typed questions that set a number of a setting (Change line height...), the lists of the values of one setting and the page of the keys.
mod setting_asks;
#[cfg(all(test, feature = "offscreen"))]
mod palette_scene_tests;
#[cfg(all(test, feature = "offscreen"))]
mod setting_asks_tests;
mod setting_lists;
#[cfg(all(test, feature = "offscreen"))]
mod setting_lists_tests;
// The palette's commands for the look of the terminal, that Rex Beta's palette sets by words (b5130 to b5141): the lists and the typed questions, through the real keys of the palette.
mod terminal_look;
#[cfg(all(test, feature = "offscreen"))]
mod terminal_look_tests;
// The room round the text of a pane typed in points and the fill of it as a list (`Change horizontal padding...`, `Change vertical padding...`, `Change padding fill...`, b5143, b5144), through the real keys of the palette.
#[cfg(all(test, feature = "offscreen"))]
mod padding_commands_tests;
// The time between the cursor's blinks typed in milliseconds (`Change cursor blink interval...`, b5126), on the same question as the other typed numbers, through the real keys of the palette.
#[cfg(all(test, feature = "offscreen"))]
mod number_asks_tests;
// `Import theme file...`: ONE theme file, picked in the system's panel, read for its colours and worn (b5145), or, when it says it is a Thread theme, handed to the settings' sheet that says what it holds
// before anything is added; the dialog of a whole other terminal is `Import from another terminal...`.
mod theme_file_import;
#[cfg(all(test, feature = "offscreen"))]
mod theme_file_import_tests;
// The same row followed through the real shell to the sheet that a Thread theme or a theme of VS Code comes to, with the settings shut to start with.
#[cfg(all(test, feature = "offscreen"))]
mod theme_file_door_tests;
// `Remove NAME`: a computer taken off the list by the palette (b5107), after one question.
mod computer_forget;
#[cfg(all(test, feature = "offscreen"))]
mod computer_forget_tests;
mod key_help;
#[cfg(all(test, feature = "offscreen"))]
mod key_help_tests;
// The room that the first head keeps for the list's button in a window in one row: the same whether the pill has a capsule for the window's buttons or not.
#[cfg(test)]
mod chrome_head_room_tests;
// A tab that is carried is held with the strip as it is while it is carried, a window made narrower in between included (b3873).
#[cfg(all(test, feature = "offscreen"))]
mod strip_ghost_follows_tests;
// The menu of a computer's heading in the list: try again, ssh by hand, edit, remove (`b3339`).
mod computer_menu;
// Which rows a computer's menu has by how the computer stands: no window, no frame (`b3339`).
#[cfg(test)]
mod computer_menu_tests;
// The menu in a window: the right press on a heading, its rows, and what each one asks for (`b3339`).
#[cfg(all(test, feature = "offscreen"))]
mod computer_menu_window_tests;
// `Disconnect NAME` in the palette of the window: a line for each computer that is open, in the order Settings keeps, and what a pick asks for (`computers_disconnected`, b4147).
#[cfg(all(test, feature = "offscreen"))]
mod palette_disconnect_tests;
// The hole that the list opens for the tabs that are carried: the rows in their working order while they are in the air (`b3346`).
mod list_gap;
// Where the hole stands and how it moves: no window, no frame (`b3346`).
#[cfg(test)]
mod list_gap_tests;
// The hole in a window: a tab carried over the list, what the rows do and where a drop lands (`b3346`).
#[cfg(all(test, feature = "offscreen"))]
mod list_gap_window_tests;
// A block of rows that are not neighbours is taken up: the rows between them glide to the one hole and do not jump at the pick-up (`b3999`).
#[cfg(all(test, feature = "offscreen"))]
mod list_gap_block_window_tests;
// The tabs that are carried as one block over the strip: the one gap, the drop, the choice that stays (`b3347`).
#[cfg(all(test, feature = "offscreen"))]
mod block_drag_window_tests;
// The tabs by when they were in front, and the key that is held over them (b3647, b3648), and the key of Go to recent tab (b3540).
mod recent_tabs;
#[cfg(all(test, feature = "offscreen"))]
mod recent_tabs_tests;
// Control-R and Control-Shift-R in the list of recent paths, and Control-R left to the pane everywhere else (b3651).
#[cfg(all(test, feature = "offscreen"))]
mod recent_path_keys_tests;
// Control-J and Control-K in the lists of the palette, as Control-N and Control-P are, also where the key has another job (b4151).
#[cfg(all(test, feature = "offscreen"))]
mod palette_ctrl_jk_tests;
// Mute tab in the palette: the row that fits the tab in front, and one switch with the line of the tab's menu (b4152).
#[cfg(all(test, feature = "offscreen"))]
mod tab_mute_palette_tests;
// The fold of a Computer's heading, kept for the next run as the folds of the Sessions groups are (b4162).
#[cfg(all(test, feature = "offscreen"))]
mod computer_fold_kept_tests;
// What a pane is given for its size being dragged: the look the file names, and the look it takes when the setting moves with the window open.
#[cfg(all(test, feature = "offscreen"))]
mod resize_look_window_tests;
// The capsules of a strip that floats: the row of the tabs, the chip of the project and the buttons each in one, as Rex lays its toolbar (b3314).
mod strip_capsules;
// The capsule behind the window's own buttons in that bar (b4430), and the room that the bar's first piece keeps clear of it.
mod lights_capsule;
#[cfg(all(test, feature = "offscreen"))]
mod strip_capsules_tests;
// The plus of the strip along the top is the last button of the bar's right group and stays where it is (b3931).
#[cfg(all(test, feature = "offscreen"))]
mod strip_plus_tests;
// A pane held on another tab opens it (b3321).
mod spring_load;
#[cfg(all(test, feature = "offscreen"))]
mod spring_load_tests;
// The card of one pane, from its head (b3332).
mod pane_card;
#[cfg(all(test, feature = "offscreen"))]
mod pane_card_tests;
// A tab's title in a burst of changes (b3334).
mod title_hold;
// The key that opens the list of branches in a folder that is no repository: the panel is shown, no list is opened and the keyboard stays where it was (b3868).
#[cfg(all(test, feature = "offscreen"))]
mod branch_picker_nowhere_tests;
// A card whose question the server ended while the window was cut off goes at the next look at the server, with no answer sent (b3897).
#[cfg(all(test, feature = "offscreen"))]
mod plugin_prompt_look_tests;
// A question of a plugin that comes up while a person is writing leaves the keys and the Return to the field, and is answered by a Return only once the keyboard was used in it.
#[cfg(all(test, feature = "offscreen"))]
mod plugin_prompt_keys_tests;
// The window's side of `display_p3` (b3498): a window is in the screen's own gamut unless the file says off, takes the setting when it moves and tells the Mac's layer once.
#[cfg(all(test, feature = "offscreen"))]
mod display_p3_window_tests;
// The way `smooth_resize` (b3500) reaches the panes of a window: the ones that are open when it moves, and the one that is made after it.
#[cfg(all(test, feature = "offscreen"))]
mod smooth_resize_window_tests;
// The way `grid_anchor` (b3505) reaches the panes of a window: the ones that are open when it moves, and the one that is made after it.
#[cfg(all(test, feature = "offscreen"))]
mod anchor_window_tests;
// The two capsules of the bar's right end, one behind each group of buttons (b3302).
mod bar_capsules;
#[cfg(all(test, feature = "offscreen"))]
mod bar_capsules_tests;
// An agent taken out of the window into a window of its own, and given back when that window is closed.
pub(crate) mod agent_window;
#[cfg(all(test, feature = "offscreen"))]
mod agent_window_tests;
#[cfg(all(test, feature = "offscreen"))]
mod agent_window_move_tests;
// The ways in to that window: the palette's command and the line of an agent's row, of its pane's head and of its tab.
#[cfg(all(test, feature = "offscreen"))]
mod agent_window_door_tests;
// That window is a window like the first: its strip, its list of tabs, its panel, its size, its way back.
#[cfg(all(test, feature = "offscreen"))]
mod agent_window_chrome_tests;
// Where the window of an agent and the window of a torn tab open on a display that has its task bar at the top or at the left: Windows counts a place from the corner of what the bar leaves of it.
#[cfg(test)]
mod agent_window_bars_tests;
// An agent that signs in at the terminal of its pane keeps that screen in the window that takes it in or is given it back: the Thread is not drawn over the choice it is at.
#[cfg(all(test, feature = "offscreen"))]
mod agent_window_sign_in_tests;
// The settings that are changed, the size of the letters and the side the system turns to while an agent is out in a window of its own reach that window as they reach the first one.
#[cfg(all(test, feature = "offscreen"))]
mod agent_window_follow_tests;
// A session that a pane of an agent's window holds is found from the window of another agent of the same first window, and so is it from the first window.
#[cfg(all(test, feature = "offscreen"))]
mod agent_window_holder_tests;
// A card of a pane's head opens at the size it keeps: its first frame is as big as its last.
#[cfg(all(test, feature = "offscreen"))]
mod card_first_frame_tests;
// A tab that is closed and brought back stands in the section it stood in (`ClosedTab::section`, b3798).
#[cfg(all(test, feature = "offscreen"))]
mod closed_tab_section_tests;
// A tab that is closed and brought back stands in the row where it stood (`ClosedTab::at`).
#[cfg(all(test, feature = "offscreen"))]
mod closed_tab_place_tests;
// The switch of the status bar of a Thread, pushed to the Threads that are open (`chat_ui::branch_chip`, b3559).
mod status_bar;
#[cfg(all(test, feature = "offscreen"))]
mod tab_title_crossing_tests;
// `Open a link on the screen...` (b3628): the key, the list of the links of the Terminal in front, and the pick that opens one, through the real keys.
#[cfg(all(test, feature = "offscreen"))]
mod screen_links_window_tests;
// The way `alt_click_moves_cursor` (b3631) reaches the panes of a window: the ones that are open when it moves, and the one that is made after it.
#[cfg(all(test, feature = "offscreen"))]
mod alt_click_window_tests;
// The pill and the card that are carried down the list lean with the pointer and swing back where motion is shown (b3345).
#[cfg(all(test, feature = "offscreen"))]
mod lean_ghost_tests;
// The card that closing a tab or a pane asks while an agent of it is busy: it names each program, and is answered by `Cancel`, `Go to pane` or `Close` (b3322).
mod close_ask;
#[cfg(all(test, feature = "offscreen"))]
mod close_ask_tests;
// Why closing a tab that is not in front asks: what came since the person looked, five reasons, a line each on the same card (`close_reasons`, his b4154).
mod close_reasons;
#[cfg(test)]
mod close_reasons_tests;
// What closing does to what runs in the tab or pane, as one table (`close_rule`), and the words and facts that say it: the cross's tip, a menu line's note, the line after a close (`close_words`).
mod close_rule;
mod close_words;
#[cfg(all(test, feature = "offscreen"))]
mod close_plan_tests;
// The pane that has a state that wants the person comes to the front of its tab's stack in the strip (`tab_stack::promote`, b3329).
#[cfg(all(test, feature = "offscreen"))]
mod tab_stack_promote_tests;
// The tray of targets that opens beside a stack of cards in the strip once the pointer has stayed on it.
mod tab_tray;
#[cfg(test)]
mod tab_tray_tests;
// What the vertical list keeps of the glides of its rows between their forms (b3336).
mod row_morph;
#[cfg(all(test, feature = "offscreen"))]
mod row_morph_tests;
// The agents that run outside Cursio are on the rail only when `[rail] outside` is on, and it is off until it is turned on (his A1107a).
#[cfg(all(test, feature = "offscreen"))]
mod rail_outside_tests;
// A menu that is open keeps the keyboard when the Thread of a new page comes up under it (b4091).
#[cfg(all(test, feature = "offscreen"))]
mod menu_late_focus_tests;
// The bar under an agent's pane that goes back through what its screen was (`replay.rs`, b1703): what the window does when it opens, stands back, hears the server and comes back to Now.
mod replay_bar;
#[cfg(all(test, feature = "offscreen"))]
mod replay_bar_window_tests;
// A split of a pane that has no room for two is refused before a pane is started (`layout::room_to_split`, b4533).
#[cfg(all(test, feature = "offscreen"))]
mod tab_ops_room_tests;
// A key of the window never acts behind an open menu of the model, of its levels of effort or of the mode (b4778).
#[cfg(all(test, feature = "offscreen"))]
mod menu_keys_window_tests;
// What the window gives back of the memory it holds: the allocator's free pages after a pane has gone, and what can be built again when the system is short (`memory::pressure`).
mod memory_notice;
#[cfg(all(test, feature = "offscreen"))]
mod memory_notice_tests;
// The pictures that Threads draw, given back at the system's word that it is short of memory (`picture_cache::let_go_of_far`).
#[cfg(all(test, feature = "offscreen"))]
mod memory_notice_pictures_tests;
// The shorter wait for a Thread's agent that a system short of memory asks for (`asleep_watch.rs`).
#[cfg(all(test, feature = "offscreen"))]
mod asleep_pressure_tests;
// `Add folder…` in the head menu of a Thread: a folder for the next Thread of an agent that takes more than its own (`add_folder.rs`, b4764).
mod add_folder;
#[cfg(all(test, feature = "offscreen"))]
mod add_folder_tests;
// The folders that a Thread was started with besides its own are kept by its pane and named by its head and the tip of its path.
#[cfg(all(test, feature = "offscreen"))]
mod given_folders_tests;
// The folders that a Project keeps beside its own, given to the Threads that a person starts in it and carried by a switch of the agent (`project_roots.rs`).
mod project_roots;
#[cfg(all(test, feature = "offscreen"))]
mod project_roots_tests;
// The panel at the right turned to one of the repositories that the Thread in front works in (`project_repos.rs`).
mod project_repos;
#[cfg(all(test, feature = "offscreen"))]
mod project_repos_tests;
// What each of those repositories has changed: the counts in the row, and the list that puts them together (`repo_changes.rs`).
mod repo_changes;
#[cfg(all(test, feature = "offscreen"))]
mod repo_changes_tests;
// Control-G in the field of a Thread: the draft goes to the person's own editor in a tab of its own and comes back when the editor ends (`draft_edit.rs`).
mod draft_edit;
#[cfg(all(test, feature = "offscreen", unix))]
mod draft_edit_tests;
// The hand-off to the editor is written down while the editor is open, for a window that ends with it open (`draft_editor::left`).
#[cfg(all(test, feature = "offscreen", unix))]
mod draft_edit_left_tests;
// The speaker in the head of a Thread whose scene has a sound, and the lines of its volume and ambience in the pane's menu (`scene_sound_head.rs`).
mod scene_sound_head;
// An agent that a person started by hand comes back with the model, the level of thought and the word of power that it was typed with (`restore_line.rs`).
mod restore_line;
#[cfg(all(test, feature = "offscreen", unix))]
mod restore_line_window_tests;
#[cfg(all(test, feature = "offscreen", unix))]
mod restore_session_tests;
// A fork of an agent that has no fork of its own begins from a brief of the session (`handoff.rs`, `fork_by_brief`).
#[cfg(all(test, feature = "offscreen"))]
mod fork_by_brief_window_tests;
// The pane of a Thread keeps 2,000 lines of scrollback at the most, a Terminal the settings' number (b4997).
#[cfg(all(test, feature = "offscreen"))]
mod thread_scrollback_tests;
// The keyboard in a pane that is too narrow to draw its field leaves it by the key for the next pane, and what was typed there is in the field when the pane is wide again.
#[cfg(all(test, feature = "offscreen"))]
mod narrow_pane_keyboard_tests;
// The complete list of a row's files in a tab of two narrow Threads: the pane whose list is open has the keyboard, and the keyboard is in that pane's line when the list is put away.
#[cfg(all(test, feature = "offscreen"))]
mod attach_list_panes_tests;
// The keyboard is in one pane after each way of moving it, and what is typed, composed, pasted, undone or put on a pane for later goes to that pane alone while it moves (A1537).
#[cfg(all(test, feature = "offscreen"))]
mod keyboard_owner_tests;
// A Thread that is read far back keeps its place and its selected words through a picture that comes late and a question, while the Thread beside it composes in Russian and cancels, and the way back to the latest takes nothing from that Thread.
#[cfg(all(test, feature = "offscreen"))]
mod reading_beside_composition_tests;
// A paste is never written over a file, or through a link, that came to its name after the name was chosen (b4923).
#[cfg(test)]
mod files_ops_race_tests;
// The sheet of a pull request goes when another project comes to the front, and a press on Make that comes first makes nothing (b4853).
#[cfg(all(test, feature = "offscreen"))]
mod ship_sheet_project_window_tests;
// The line of a Thread's pane and the card of its agent agree on what is the agent's own program and what is a custom one (the tests of `vendors` used to ask it).
#[cfg(test)]
mod custom_acp_line_tests;
// The notices of these files that name the computer say it through the one word (the files that `os_words` reads for the same are in its own tests).
#[cfg(test)]
mod notice_files_tests;
// Words typed on the page of a new pane start a Thread beside a pane that is asked a question, as beside one that is not.
#[cfg(all(test, feature = "offscreen"))]
mod question_beside_start_page_tests;
// The pages of the one search keep their place: Escape and Backspace go back one page, a pick that ends the search or a click outside it lets them all go.
#[cfg(test)]
mod palette_pages_tests;
// Alt with a key that is a dead key is a chord that the window runs where the keyboard is in a place for text (`keymap/alt_text.rs`): Close tab on a Greek keyboard.
#[cfg(all(test, feature = "offscreen"))]
mod alt_text_window_tests;
// The palette lists `Close other tabs` and `Close tabs to the right` only where a press would close a tab, as the menu of a tab does.
#[cfg(all(test, feature = "offscreen"))]
mod palette_close_tabs_tests;
// A key that is held down is sent again and again: a held Escape, Backspace and key of the palette do what one press does and no more (`key_repeat.rs`).
#[cfg(test)]
mod held_keys_tests;
// Whether a tab is asleep, asked once for every list that shows tabs (b5420).
mod tab_rest;
// The mark of a spoken conversation that stands still in a Thread that is out of sight, on its tab, and the press on it that goes back to the Thread.
mod tab_call;
// `Move floating pane to the next corner`: one corner clockwise for the float that has the keyboard, a swap with the float that stood there.
#[cfg(all(test, feature = "offscreen"))]
mod float_next_corner_tests;
// Which pane speaks for a tab: a helper that only finished never takes the tab from the parent that still works.
mod lead_pane;
// What wants the person, in the order it is taken: the longest wait first; a finish nobody looked at is news for a day; a pane looked at for a second is seen.
mod needs_order;
// The key to the next pane that wants a look, pressed again and again: each of what is as pressing is gone to before one is gone to twice.
mod next_walk;
// A Thread that was opened a moment ago is saved by its start line before its program says a word, and a restart begins it again as a Thread (`saved_agent_for`).
#[cfg(all(test, feature = "offscreen"))]
mod saved_at_once_tests;
// The files that are open in the window, told to each Thread for its `@` list to name them first.
mod open_files;
#[cfg(all(test, feature = "offscreen"))]
mod open_files_tests;
// What the rail says of a pane whose agent says nothing and stands at a question on its own screen: the question's own words (`agent_sense::question`, `look_at_silent_agents`).
#[cfg(all(test, feature = "offscreen"))]
mod silent_question_window_tests;
// The window set walked by seed: agents taken out, given back, closed, signed in and typed in, and four rules read from the windows after every step.
#[cfg(all(test, feature = "offscreen"))]
mod agent_window_walk_tests;
// What a script is given to drive the windows of agents: the open ones by pane, and the red button of the newest.
#[cfg(all(test, feature = "offscreen"))]
mod agent_window_script_tests;
// An agent in a window of its own is counted by what the first window asks before it ends something, and the window of an agent asks about its own review comments.
#[cfg(all(test, feature = "offscreen"))]
mod agent_window_loss_tests;
// What was typed in the Changes panel of the window of an agent is written before that window goes, by its red button and by the end of the agent's program.
#[cfg(all(test, feature = "offscreen"))]
mod agent_window_words_tests;
// A window judges what it can start and offer by the programs of its own place: this Mac's, or what the Computer of its window said it has.
#[cfg(all(test, feature = "offscreen"))]
mod place_judges_tests;
// A search of the files whose read of the project never ends says so after a while, and Try again reads the files once more.
#[cfg(all(test, feature = "offscreen"))]
mod files_search_stalled_tests;
// The one search that borrowed the Files card's list while the card read is told when the read ends, and lists what it brought.
#[cfg(all(test, feature = "offscreen"))]
mod files_read_search_tests;
// Files that are not all read, in the Files panel's search and in the one search: on their way, not loaded and none are three things, and a project that is left lets its read go.
#[cfg(all(test, feature = "offscreen"))]
mod files_index_pending_tests;
// An ended Thread is judged by the programs of the place its window is in: a Thread of a Computer whose program only that Computer has is not "not installed" and offers the agent's own screen.
#[cfg(all(test, feature = "offscreen"))]
mod ended_place_judges_tests;
// The files that a search found take the chords of the ends and the pages from the field above them, and the field keeps its caret.
#[cfg(all(test, feature = "offscreen"))]
mod list_ends_tests;
// A double press on a bare place of a head fills the window with the panel, or zooms the pane: what makes one (its windows are tested in `card/head_press_window_tests.rs`).
mod head_press;
// The line at the foot that asks about default keys an update changed, and Undo for the answer (`keymap::shipped`).
mod shortcut_change;
#[cfg(all(test, feature = "offscreen"))]
mod shortcut_change_tests;
// Which rows of the palette are about the automations, and where each is listed (the list over a window with a tab, the picker where one exists, the runs where one is news).
mod automation_rows;
// The Terminal tab that sets a Computer up is followed to the end of its command, so that the Computer is asked again (`Workspace::open_set_up_tab`).
mod set_up_follow;
#[cfg(all(test, feature = "offscreen"))]
mod set_up_follow_window_tests;
// A window whose PATH holds a folder that does not answer draws an ended Thread at once and judges it again when the folders have answered.
#[cfg(all(test, feature = "offscreen"))]
mod kept_answer_tests;
// The pane that closes or is parked gives the keyboard back to the pane the person came from (`move_pane::focus_after`).
#[cfg(all(test, feature = "offscreen"))]
mod pane_return_window_tests;
// What a floating pane never loses, for every room and arrangement: its place in the tab, its chip, its way back and its pane when the tiled ones are closed.
#[cfg(all(test, feature = "offscreen"))]
mod float_law_tests;
// What the window's timers ask of the disk is read from memory: a disk that does not answer holds no timer, and what has not come in yet is "no change" and "not missing".
#[cfg(test)]
mod bounded_presses_tests;
// The ends of a Manager's helpers that come together are one notice in the Manager's name, and what the window keeps of them (`notify::helpers` is the rule).
mod helper_notice;
// A pane that is closed takes its banners and its notices with it, and a press on a banner of a tab that is closed says so.
mod pane_gone;
// What the fields of the window's Threads and prompt bars have not written when the window is closed is written before it goes (`Shell::closing`).
mod drafts_keep;
// Changing a plugin with an agent: its copy is made away from the window's thread and the draft for it waits, unsent, on the line of a new Thread (`plugin_customize`).
mod plugin_change;
#[cfg(all(test, feature = "offscreen"))]
mod plugin_change_window_tests;

use crate::actions::*;
use crate::agent_sense::{self, Seen, Sense};
use crate::agents::{self, Agent, Form};
use crate::ask;
use crate::assets;
use crate::chat_ui::{ChatEvent, ChatView};
use crate::config::{Config, State, SummonStyle, TabState, TabsSide, ThemeChoice, WindowState};
use crate::config_edit::{self, Change, Pick};
use crate::controls;
use crate::far::{self, Far, Question};
use crate::field::{Field, FieldEvent};
use crate::files;
use crate::files_list;
use crate::history;
use crate::layout::{self, Axis, Direction, Divider, Junction, Layout, Node, PaneId, Rect};
use crate::machines::{self, Machines};
use crate::mark::{self, Mark};
use crate::menu::Press;
use crate::notify::{self, Kind, Note};
use crate::palette::{Choice, Command, Entry, Go, Palette, PaletteEvent, Setup, Show, Sources};
use crate::probe;
use crate::procinfo::is_shell;
use crate::projects::{self, Found, Recents};
use crate::rail;
use crate::session::{News, Session};
use crate::tabs::{self, DraggedTab, TabGhost};
use move_pane::DraggedPane;
use browser_view::{PaneStep, history_of};
use crate::terminal::{Terminal, TerminalEvent};
use crate::theme::{Appearance, Scheme, Theme};
use crate::view::{TerminalView, TerminalViewEvent};
use crate::widgets;
use crate::wire::{AgentState, PaneInfo, Request};
use gpui_kit::component::menu::{PopupMenu, PopupMenuItem};
use gpui_kit::component::tree::{TreeEvent, TreeItem, TreeState};
use gpui_kit::prelude::FluentBuilder as _;
use crate::scale::px;
use gpui_kit::{
    Animation, AnimationExt as _, AppContext as _, ClickEvent, ClipboardItem, Context, DismissEvent, ElementId,
    Entity, EventEmitter, ExternalPaths, FocusHandle, Focusable as _, Hsla, InteractiveElement, IntoElement, KeyDownEvent, MouseButton, MouseDownEvent,
    MouseMoveEvent, ParentElement, Render, ScrollHandle, SharedString, Stateful,
    StatefulInteractiveElement, Styled, Subscription, Task, Window, div,
    canvas, point, svg,
};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Height of the title row in the comfortable look (`design::TOP_ROW_COMFORTABLE`): the bar of a window that holds no strip, and the list's first row. Everything pressed in it that is not a
/// tab's chip is 28 high (`design::rhythm::CONTROL`) and has 7 points of bar above and below it. The traffic lights sit in its left end (`traffic_light_position` in `app.rs` is worked out from it).
pub(crate) const BAR_HEIGHT: f32 = 42.0;
/// The title row in the look now (`design::top_row`, one table for both looks): the bar of a window with the list of the vertical tabs or with the strip at the foot, and the first row of the
/// list. A bar that holds the strip is `strip_row()` and the strip's own row at the foot is `foot_row()`; what stands in the window's bar asks `Workspace::bar_height`, which knows which of the
/// three it is. What stands in the title row, or is laid out from its foot, asks this and not the constant, which is the comfortable row and where the window's buttons are first put.
pub(crate) fn bar_row() -> f32 {
    crate::design::top_row().title
}
/// The bar's row when the strip of tabs stands in it (the tabs along the top) in the look now: taller than the title row, for chips that are taller than a button.
pub(crate) fn strip_row() -> f32 {
    crate::design::top_row().strip.row
}
/// The strip's own row at the window's foot in the look now (`strip_bottom.rs`): the very row of the strip along the top, which the foot is turned over.
pub(crate) fn foot_row() -> f32 {
    crate::design::top_row().strip.row
}
/// Where the window's three buttons go and how wide the capsule behind them is (the pill of `chrome_pill.rs`), as `(first button's left edge, top of the buttons, capsule's width)`, all in real
/// points, for a row whose middle is `middle` real points down from the window's top edge and buttons of the system's own `size`. The system draws them, does not scale them, puts a
/// button's centre half its frame's height below the top it is told (GPUI's `move_traffic_light`) and keeps the pitch it already has, so the top is the middle less half a frame, and the
/// first button stands `LightsSize::pad` inside the capsule's left edge, which is `EDGE` from the window's: the three are centred in the capsule both ways at any size. The size is the system's to
/// say (`macos::lights_size`) and not a number to halve by eye: 12 across was assumed and the buttons are 14 here, so they stood a point low, 7 points from the capsule's left edge and
/// 1 from its right (the owner's A865, measured on his picture). The height is the frame's own and not the width again: a classic button's frame is 16 high and 14 across, and halving
/// the 14 left the circles a point below the middle of their capsule (the owner's A1142, measured on his picture). The window's first placing (`app.rs`) and each move of the buttons to
/// one row and back (`one_row.rs`) take it through here, so that the two cannot part.
pub(crate) fn lights_fit(middle: f32, size: crate::sidebar::reveal::LightsSize) -> (f32, f32, f32) {
    lights_fit_in(middle, size, crate::sidebar::reveal::CAPSULE)
}
/// `lights_fit` for a capsule that is `thick` across: the bar along the top that lays its pieces in capsules gives the window's buttons the capsule of its own row (`strip_capsules::lights_capsule`), which is
/// thicker than the pill's, so the first button stands further in and the capsule is wider by the same.
pub(crate) fn lights_fit_in(middle: f32, size: crate::sidebar::reveal::LightsSize, thick: f32) -> (f32, f32, f32) {
    (crate::sidebar::reveal::EDGE + size.pad_in(thick), middle - size.height / 2.0, size.capsule_in(thick))
}
/// Space between the window edge and the panes.
const INSET: f32 = 12.0;
/// Space between neighbouring panes; a divider lives in it.
const GAP: f32 = 8.0;
/// What share of the room beside the list (the panes and the panel together) the work panel at the right is given until it is taken by its edge: half, as Cursor's
/// `glass/editorPanelRatio` begins (`files_panel::wanted_width`). A share the person made with the edge is kept as it was made.
const PANEL_SHARE: f32 = 0.5;
/// The least the work panel is made, and the width it is put away under (`files_panel::fit_docks_for`): the panel keeps its share until it cannot keep this beside the least of the panes,
/// which is a window 900 wide with the list shown.
const PANEL_LEAST: f32 = 324.0;
/// How wide the tree of the Files tab is until its own edge is taken, Cursor's `fileTreeSidebarWidth`, and the range its edge moves it in (`files_panel::tree_width`).
const TREE_WIDTH: f32 = 220.0;
const TREE_LEAST: f32 = 180.0;
const TREE_MOST: f32 = 460.0;
/// The least that is kept at the right of the tree when its edge is taken: what the file is read in is never pushed under what the tree itself may be made, which is Cursor's own sum for the
/// tab (`COLUMNS_LEAST` is the tree's width and this).
const TREE_BESIDE_LEAST: f32 = 180.0;
/// How wide the Files tab has to be for the tree and the file to stand side by side: the tree's own width and the least that is left for the file (Cursor folds the tree of a file tab away under
/// the same sum, `file-tab-sidebar-auto-collapse`). A narrower tab shows ONE of the two, the tree while no file is open and the file while one is (`files_panel::files_columns`).
const COLUMNS_LEAST: f32 = TREE_WIDTH + TREE_BESIDE_LEAST;
/// The least a head of a card is laid out for (the panel at the right has its own least, `PANEL_LEAST`): what the tests of the head and of the width of the panel measure by.
#[cfg(test)]
const FILES_LEAST: f32 = 180.0;
/// The least the panes are left beside the panel: a window too narrow for that puts the panel away (see
/// `files_panel::fit_docks_for`).
const PANES_LEAST: f32 = 320.0;
/// How often the folders that are open are read again, for changes.
const FILES_EVERY: Duration = Duration::from_secs(2);
/// How often what has not come yet from another computer is looked for, until it has.
const FILES_QUICKLY: Duration = Duration::from_millis(150);
/// How often the files are looked at again by the timer while the folder is listened to (see `watch`): it is the net
/// under what the listening misses, and not what shows a change.
const FILES_SLOW: Duration = Duration::from_secs(30);
/// How often git is asked what has changed in the project that is shown (and
/// not before three times as long as the last asking took).
const CHANGES_EVERY: Duration = Duration::from_secs(4);
/// How many files the search of the files lists.
const FOUND_MOST: usize = 200;
/// How often the folders of the panes are looked at for the project they are in.
const PROJECTS_EVERY: Duration = Duration::from_millis(1500);
/// How long what was found in the folders that projects are looked for in is taken to be so.
const SCANNED_EVERY: Duration = Duration::from_secs(60);
/// How long the files that the search looks through are taken to be what the
/// project has, before they are read again.
const INDEX_FRESH: Duration = Duration::from_secs(10);
/// Where the bar's content starts, clear of the traffic lights.
pub(crate) const BAR_LEFT: f32 = 88.0;
/// The least room (in unscaled window points) that the traffic lights need on the left.
const TRAFFIC_LIGHT_ROOM: f32 = 78.0;

/// The left padding (in design points) before the first control in the top bar or sidebar.
/// In Full Screen macOS hides the traffic lights so `controls::LG` (`16 pt`) is used; when windowed,
/// the real pixel reserve (`left_room * scale`) is never less than `TRAFFIC_LIGHT_ROOM` (`78 pt`).
/// A Windows window keeps no room for them at all (`left_room_for`).
pub(crate) fn left_room(fullscreen: bool, scale: f32) -> f32 {
    left_room_for(crate::caption::windows_window(), fullscreen, scale)
}

/// `left_room` for a window that is a Windows one (`windows`) or is not, so that a test reads either whatever it is built for. A Windows window has no traffic lights: its
/// three buttons stand at the right end of the bar (`caption.rs`, `build199_win_one_row_native`), and what the bar draws starts a margin (`INSET`, 12 points) from the
/// edge, where the cards do, in a window and in full screen alike.
pub(crate) fn left_room_for(windows: bool, fullscreen: bool, scale: f32) -> f32 {
    if windows {
        INSET
    } else if fullscreen {
        controls::LG
    } else {
        let scale = scale.max(0.5);
        BAR_LEFT.max(TRAFFIC_LIGHT_ROOM / scale)
    }
}

/// The most characters kept of a project or tab name in `window_title` before it ends with `…`.
const TITLE_PART_MAX: usize = 36;

/// Truncates `text` (trimmed) to at most `max_chars` characters, ending with `…` when cut.
fn truncate_title_part(text: &str, max_chars: usize) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    let count = trimmed.chars().count();
    if count <= max_chars {
        return Some(trimmed.to_string());
    }
    let keep = max_chars.saturating_sub(1);
    let mut out = crate::graphemes::head(trimmed, keep).to_string();
    out.push('…');
    Some(out)
}

/// The window's title for Mission Control, the Dock menu, and the `Window` menu:
/// `Cursio · <project> · <tab>` (or `Cursio · <tab>` when no project is known, or `Cursio` when
/// nothing is open). Each part (`<project>` and `<tab>`) is trimmed and capped at `TITLE_PART_MAX`
/// (36 characters, with `…` as the 36th character when longer); if `<project>` and `<tab>` match
/// after trimming, the name is shown once (`Cursio · <project>`).
pub(crate) fn window_title(project: Option<&str>, tab: Option<&str>) -> String {
    let project = project.and_then(|p| truncate_title_part(p, TITLE_PART_MAX));
    let tab = tab.and_then(|t| truncate_title_part(t, TITLE_PART_MAX));
    match (project, tab) {
        (Some(p), Some(t)) if p == t => tr_f!("Cursio \u{b7} {p}", p = p),
        (Some(p), Some(t)) => tr_f!("Cursio \u{b7} {p} \u{b7} {t}", p = p, t = t),
        (Some(p), None) => tr_f!("Cursio \u{b7} {p}", p = p),
        (None, Some(t)) => tr_f!("Cursio \u{b7} {t}", t = t),
        (None, None) => tr!("Cursio").to_string(),
    }
}
const FONT_STEP: f32 = 1.0;
const FONT_MIN: f32 = 9.0;
const FONT_MAX: f32 = 32.0;

/// A few words that a pane says, for a moment: that something was copied, that an agent is followed, that something could not be done. It is drawn
/// in the column of what the window says (`notice_card::stack`), at the place the person chose, and not in the pane's own corner.
#[derive(Clone)]
struct PaneNote {
    /// Which note it is (each is its own animation).
    id: u64,
    text: String,
    /// It says that something went wrong.
    bad: bool,
    /// How long it stays.
    lasts: Duration,
    /// It is about the Thread's field (why a choice of agent did not go on, what git refused): at the foot of the window the column stands over the field
    /// while it is up, where the foot would have it over the lower edge of the field's buttons.
    above_field: bool,
    /// It says what failed and why (`say_error`): no time ends it, it stays until it is put away.
    error: bool,
    /// It only tells (a download that is under way, nothing to look at, a stop that the person asked for): it is neither done nor a fault, so it has no mark, where a tick would say that it worked.
    plain: bool,
    /// What the pointer has done to it: a note that goes by itself is kept while the pointer is on it, as the line at the foot is (`notice::Hold`).
    hold: notice::Hold,
}

impl PaneNote {
    /// How it stands, which is its mark: an error, something that could not be done, something that was done, or words that only tell and have none.
    fn level(&self) -> plugins::Level {
        if self.error {
            plugins::Level::Error
        } else if self.bad {
            plugins::Level::Warn
        } else if self.plain {
            plugins::Level::Info
        } else {
            plugins::Level::Ok
        }
    }
}

/// The room under what a Thread draws at the foot of its pane: the body's own padding (`pb` of the body in `pane_view`).
const BODY_FOOT: f32 = 10.0;
/// The room between a note that stands over a Thread's field and the field.
const NOTE_GAP: f32 = 6.0;

/// The note of a pane as a card of the column (`notice_card::card`): it comes in over `widgets::FADE`; an error (`say_error`) comes in and stays until it is put away, and a note that goes
/// by itself is kept, clear, while the pointer is on it (`pointed`) or its message is open; a click on it puts it away (`away`). `width` is how wide the column leaves a card: a sentence that
/// cannot be told in one line of that room (the refusal of a choice is sixty letters) is cut by its line and has the words that open it (`toggle`), where an error has its cross as well (`close`).
#[allow(clippy::too_many_arguments)]
fn pane_note(
    note: &PaneNote,
    theme: Theme,
    cx: &gpui_kit::App,
    width: f32,
    pointed: impl Fn(&bool, &mut Window, &mut gpui_kit::App) + 'static,
    away: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    toggle: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    close: impl Fn(&ClickEvent, &mut Window, &mut gpui_kit::App) + 'static,
    going: Option<(f32, f32)>,
) -> gpui_kit::AnyElement {
    let (copy, lasts, held) = (note.id, (!note.error).then_some(note.lasts), note.hold.keeps());
    let whole = note.text.trim();
    let long = notice_card::is_long(cx, whole, width, if note.error { notice_card::CROSS } else { 0.0 });
    let face = notice_card::Face {
        level: note.level(),
        who: None,
        title: SharedString::from(notice_card::shut_words(whole)),
        more: None,
        full: long.then(|| SharedString::from(whole.to_string())),
        open: note.hold.read,
        button: None,
        toggle: long.then(|| Box::new(toggle) as notice_card::Handler),
        away: note.error.then(|| Box::new(close) as notice_card::Handler),
        picture: going.is_some(),
    };
    let name = if going.is_some() { "pane-note-going" } else { "pane-note" };
    let build = || notice_card::card(&theme, name, (name, copy), copy, width, face);
    let card = if going.is_some() { probe::unnamed(build) } else { build() };
    let card = card.cursor_pointer().on_hover(pointed).on_click(away);
    match going {
        // A note that was taken away is the picture of the card that it was, from how it stood: no probe, and nothing in it does anything.
        Some(from) => notice_card::go(card, ("pane-note-going-in", copy), from),
        None => notice_card::come(widgets::moves(), probe::named(card, || "pane-note".to_string()), ("note", copy), lasts, held),
    }
}

/// What it takes to put the agent of a pane in its other form.
struct Switch {
    product: crate::sessions::Product,
    /// The form it is in.
    from: Form,
    /// The session it is in, when it has said: what it is gone back to by. Without one, the other form starts anew.
    session: Option<String>,
    /// A turn is going on, or a question waits: to switch is to break it off.
    working: bool,
    cwd: Option<PathBuf>,
}

struct Pane {
    view: Entity<TerminalView>,
    /// The conversation, when the program in the pane tells one (`cursio acp`): it shows in the place of
    /// the screen, which is one click away.
    chat: Option<Entity<ChatView>>,
    resume_draft: Option<forms::ResumeDraft>,
    /// Whether it is the conversation that is shown, when there is one.
    chat_shown: bool,
    terminal: Entity<Terminal>,
    /// The document of a program that speaks the Tern Surface Protocol, drawn over the screen while it has one open
    /// (`TspView::shows`), for a window that was told it (`tsp_native`).
    tsp: Entity<crate::tsp_view::TspView>,
    started: Instant,
    /// A bell rang while nobody was looking: an agent finished, a build broke.
    attention: bool,
    /// Since when the person has been looking at the pane: it is the pane in front, in a window that is in front. What rang counts as seen after a second of it
    /// (`needs_order::seen_after`), so a pane passed through on the way to another keeps its ring.
    in_front_since: Option<Instant>,
    /// The bell rang while it was in view: which flash it is showing, and
    /// until the time it fades.
    flash: Option<u64>,
    /// What the pane says for a moment: what the mouse or ⌘C just copied,
    /// that an agent is followed.
    note: Option<PaneNote>,
    /// What the pane has looked like, to tell an agent that is not known by
    /// name.
    sense: Sense,
    /// When the screen was last read to tell an agent that is not known by name: it is read again once it has printed (`look_for_unknown_agents`).
    sense_read: Option<Instant>,
    /// Since when the pane has been in a tab that is not in front, if it is
    /// in one: after a while it lets go of most of its history.
    hidden_since: Option<Instant>,
    /// What the screen of an agent that says nothing shows of how it is.
    seen: Option<Seen>,
    /// When that screen was last read: it is read again once it has printed (`look_at_silent_agents`).
    seen_read: Option<Instant>,
    /// The words that this screen asks with while `seen` says that it asks (`agent_sense::question`): the rail says them beside its sign that the pane waits.
    seen_asks: Option<String>,
    /// What the user marked the pane with: a colour and a picture to tell
    /// its agent by.
    mark: Mark,
    /// The project the folder of the pane is in, and its branch, as they were
    /// last looked at.
    project: Option<Found>,
    _subscriptions: Vec<Subscription>,
    /// What the pane keeps while it is switched between the conversation and the agent's own screen, until the other form has
    /// drawn: the name and tile its head and tab go on showing, and what the card over its body says (`switch_cover`).
    switching: Option<switch_cover::Switching>,
    /// The switch of a pane that gave up opening the other form (`switch_cover::Cover::GaveUp`), kept when it has a way back: the pane is left as it is (a
    /// shell with the program's error), and the form it came from can still be opened again from it (`switch_offer`, `switch_form_with`).
    given_up: Option<switch_cover::Switching>,
    /// The name the pane was started with (`cursio agent start --name`): what it is called in a tab that other panes share (`Workspace::own_name`).
    own_name: Option<String>,
    /// The name that a person gave the pane (`Rename pane…`, `pane_names.rs`): what its head, the lines and notes that name it and the search say instead of what it is called
    /// otherwise. Kept in the layout file, and carried to the pane that takes this one's place.
    given_name: Option<String>,
    /// The sheet of omp's settings, while it is open over omp's own screen in this pane (`omp_door`). A Thread holds its own.
    omp_sheet: Option<crate::chat_ui::OmpDoor>,
    /// Whether the pane's Thread is the new tab's page (`start_page`, `Workspace::show_page`): nothing has been chosen on it yet, so its tab is called `New tab`, its
    /// mark is neutral and its head says no agent. Where the person chooses, this is false again and the pane is the Thread (or the Terminal) of the choice.
    page: bool,
    /// The page is cold: the agent that a new tab would take opens in its own screen where its person said so (`opens_in`), so no Thread of it was started under the page, and what holds
    /// the page is a Thread with no agent (`start_tab::open_page_tab_in`). Its lit tile is that agent all the same (`Lit::NewTab`), and a choice of it makes the screen. False once the page is answered.
    cold_page: bool,
    /// The bot Thread that opened this blank split. A page alone never grants access to the bot.
    bot_split: Option<(PaneId, assistants::Of)>,
    /// Whether the pane has been told that a picture is not pasted into the program it runs (`paste_picture`): said once for the pane (b907).
    picture_told: bool,
    /// Where the keyboard is when the pane is the Browser (`browser_view::pane`): the pane is a tab of the Browser kind, which shows the window's one browser, and the shell
    /// under it (every pane has a program) is nobody's business. None for every other pane.
    browser: Option<browser_view::BrowserSeat>,
    /// The start of the program for which the person pressed the cross of the line that offers its Thread (`thread_offer`): that start is not offered again, the next one is.
    offer_closed: Option<Instant>,
    /// The words of a talk that began on this pane's own screen and could not be typed there when they came (`screen_words`): shown over the screen until the person puts them in or lets them go.
    screen_words: Option<String>,
    /// The Thread of this pane is being continued in a project while this stands (`thread_attach.rs`): the new Thread that is made ready apart from the window, and which try it is.
    attaching: Option<thread_attach::Attaching>,
}

impl Pane {
    /// Whether what is shown is the conversation, and not the screen.
    fn shows_chat(&self) -> bool {
        self.chat_shown && self.chat.is_some()
    }

    /// Where the keyboard is when it is in this pane: in the sheet of omp's settings while that is open over the screen, else in the field of
    /// the conversation, or on the screen.
    fn focus_handle(&self, cx: &gpui_kit::App) -> FocusHandle {
        // The Browser's pane keeps the keyboard in the page, which the window's one browser draws (`browser_view::pane`).
        if let Some(seat) = &self.browser {
            return seat.page.clone();
        }
        if let Some(door) = self.omp_sheet.as_ref().filter(|_| !self.shows_chat()) {
            return door.focus(cx);
        }
        match &self.chat {
            Some(chat) if self.chat_shown => chat.read(cx).focus.clone(),
            _ => self.view.read(cx).focus.clone(),
        }
    }

    /// Whether the keyboard is in this pane: where `focus_handle` says, or in a field that its Thread draws besides the line to write in (the card that asks,
    /// the bar of the find, the box that edits a message, the answer to a helper). Those have handles of their own and are not inside the line's: GPUI's
    /// `contains_focused` reads what a handle's element holds, and they are drawn beside it.
    fn holds_keyboard(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.focus_handle(cx).is_focused(window)
            || self.chat.as_ref().filter(|_| self.chat_shown).is_some_and(|chat| chat.read(cx).keyboard_in_a_field(window, cx))
            // The Browser's address is a field of its own, beside the page.
            || self.browser.as_ref().is_some_and(|seat| seat.address.is_focused(window))
    }
}

/// The colour of the disc of a pane that has no agent in it and was not marked.
pub(crate) const SHELL_GREY: u32 = 0x8b92a1;

/// The disc a tab shows for one of its panes (and the tile the head of the pane draws, `mark::head_tile`).
pub(crate) struct Badge {
    pub(crate) pane: PaneId,
    pub(crate) face: widgets::Face,
    pub(crate) tint: widgets::Tint,
    pub(crate) look: rail::Look,
    /// It finished, or rang, while nobody was looking: what a finished agent says until it was seen.
    pub(crate) unseen: bool,
    /// Its failure is a limit of its plan (`rail::stopped_at_limit`): the mark is the amber `Limit` and not the red `Failed`.
    pub(crate) limit: bool,
    /// What it is and how it is, in a line, for the tooltip.
    pub(crate) said: String,
}

impl Badge {
    /// How the pane stands, as the one mark of its tile, its tab and its ring: what `Status::of` says, with a limit told from a failure.
    pub(crate) fn status(&self) -> Option<mark::Status> {
        mark::Status::of_stop(self.look, self.unseen, self.limit)
    }
}

/// The menu to mark a pane with, open under the bar.
struct MarkMenu {
    pane: PaneId,
    /// Where it was asked for, across the window.
    at: f32,
    /// The name of the tab the pane is in. What is typed in it is the name as it is typed: the menu has no Save.
    name: Entity<Field>,
    _name_changes: Subscription,
}

struct Tab {
    id: u64,
    root: Node,
    focused: PaneId,
    /// The name the user gave it; without one it shows what runs in it.
    name: Option<String>,
    /// The project the user kept it with: it stays among that project's tabs, whatever its shell does.
    kept_with: Option<PathBuf>,
    /// Pinned to the start of the row, as a browser pins a tab: it stands before the others, small, and is closed only
    /// when asked twice.
    pinned: bool,
    /// The pane that fills the whole tab while the others, which keep running, are not drawn (see `zoom`).
    zoomed: Option<PaneId>,
}

/// A tab's name being typed, in the place of the name; or, with `section`, the name of a section of the list at the side (`list_sections.rs`), in the place of its heading: it names no tab.
struct Renaming {
    tab: u64,
    /// The name that the section has now, when what is being typed is a section's.
    section: Option<String>,
    field: Entity<Field>,
    /// What the field held when it was put there. A tab's name that is still this when the rename ends was not touched: it stays as it is (an automatic one goes on following its agent).
    was: String,
}

/// How long an agent that said it was at work may print nothing before it is
/// taken to have been stopped, which it does not report.
const STALE_WORK: Duration = Duration::from_secs(30);

/// How long what the folder of an agent says of Cursio is taken to be so,
/// before it is read again.
const STANDING_EVERY: Duration = Duration::from_secs(4);

/// The same, for another computer, which is asked over ssh.
const STANDING_THERE_EVERY: Duration = Duration::from_secs(20);

/// How long the pane flashes when the bell rings: half a second, as Tern's (`glide::BELL`; it was `Motion::SLOW`, 300 ms).
const FLASH: Duration = glide::BELL;

/// How long a pane says that something was copied, or done.
const NOTED: Duration = Duration::from_millis(1100);
/// A copy of this many characters or more is told to be one that can be asked about,
/// the first few times in a run of Cursio.
const ASK_HINT_FROM: usize = 24;
const ASK_HINTS: u8 = 4;

/// How long a word about the whole window stays, and one about a trouble.
const SETTLED: Duration = Duration::from_millis(2600);
const TROUBLED: Duration = Duration::from_secs(7);

/// How long the terminals of a tab are in the background before they let go
/// of most of their history (the server has it, and gives it back).
pub(crate) const LIGHT_AFTER: Duration = Duration::from_secs(5);

/// The same, for a test, which cannot wait that long.
pub(crate) fn light_after() -> Duration {
    std::env::var("CURSIO_LIGHT_AFTER_MS")
        .ok()
        .and_then(|ms| ms.parse().ok())
        .map(Duration::from_millis)
        .unwrap_or(LIGHT_AFTER)
}

/// How long a program has to have run before it is looked at for being an
/// agent: a command that is over in a moment is not one.
const SENSE_AFTER: Duration = Duration::from_secs(5);

/// How long a screen that has printed nothing is trusted to show what it showed when it was read, by the looks that read a pane's screen to tell an agent (`look_for_unknown_agents`,
/// `look_at_silent_agents`): after it the screen is read again, for a resize or a scroll through the history changes the text with no print.
const SCREEN_REREAD: Duration = Duration::from_secs(10);

/// How long after words are typed into an agent that Return follows.
const REPLY_DELAY: Duration = Duration::from_millis(160);

/// How long between the keys that answer a menu.
const KEY_DELAY: Duration = Duration::from_millis(70);

/// A divider that the pointer has hold of.
#[derive(Clone)]
struct Held {
    path: Vec<bool>,
    axis: Axis,
    parent: Rect,
    /// The divider is at the middle of its room because THIS drag took it there (`pane_divider.rs`): it keeps it a little farther out than it took it.
    at_middle: bool,
}

impl Held {
    fn new(path: Vec<bool>, axis: Axis, parent: Rect) -> Held {
        Held { path, axis, parent, at_middle: false }
    }
}

/// The divider or dividers being dragged: one that was pressed along its gap, or every divider that meets at a point that was pressed (`Layout::junctions`), each pulled by the
/// pointer along its own way.
struct Drag {
    holds: Vec<Held>,
    /// How many taps of the trackpad this drag has asked for, each for a move that took a divider to the middle (`pane_divider::takes_the_middle`): what a test reads, as
    /// an offscreen build makes no tap.
    taps: u32,
}

impl Drag {
    /// Whether the pointer holds dividers of both ways, a point that two meet at: it takes the cursor of a frame's corner and not of an edge.
    fn at_a_point(&self) -> bool {
        self.holds.iter().any(|held| held.axis == Axis::Columns) && self.holds.iter().any(|held| held.axis == Axis::Rows)
    }
}

/// What the window needs to hear from a workspace.
// An event is made, heard and dropped at once, and the one large variant (the agents' versions) comes only when a read ends: a box would add an allocation and save nothing that is felt.
#[allow(clippy::large_enum_variant)]
#[derive(Clone)]
pub enum WorkspaceEvent {
    /// The last tab was closed: there is nothing left to show.
    Emptied,
    /// The user picked light or dark; every machine follows.
    Appearance(Appearance),
    /// The user zoomed; every machine follows.
    FontSize(f32),
    /// A machine was picked in the palette.
    OpenMachine(String),
    /// The window is to go away, and the programs stay.
    Quit,
    /// The window is to go away, and the programs end.
    QuitAndEnd,
    /// Something happened that the user would want to hear of while the
    /// window is away.
    Notify(Note),
    /// Something to say that is about no pane.
    Tell(String),
    /// The rail's card is asked for, as the inbox key asks for it.
    Inbox,
    /// A frame is to be drawn over the screen, as its key asks for it.
    PointAtScreen,
    /// The config file was changed from here: every machine takes it up.
    ConfigChanged,
    /// The settings are asked for, from the palette or the menu.
    Settings,
    /// The welcome is asked for, from the palette or the menu.
    Welcome,
    /// A choice was made from the palette (the layout of the tabs), to be written in the file.
    RailPick(Pick),
    /// The settings are to be opened at the other computers.
    AddComputer,
    /// The settings are to be opened at the tools that agents are given.
    Tools,
    AssistantNotifications,
    /// A choice about the look of the window was made here, to be written in the file: every machine follows.
    Setting(Pick),
    /// The agent that has waited for the user longest is to be gone to, as its key asks for it.
    NextWaiting,
    /// Cursio is to be shown over full-screen apps, or not any more (the palette's way to the menu bar's switch).
    RailOverFullScreen,
    /// Something is to be done to a computer (the one that this tab is on), where they are looked after: the settings.
    ComputerDo(String, crate::settings_ui::Computing),
    /// Files were dropped on a tab of another computer: the computer, the files, and the folder (there) the tab is in.
    Upload(String, Vec<PathBuf>, String),
    /// The rail's card of the runs of the schedules is asked for, from the palette.
    ScheduleRuns,
    /// The settings are to be opened at the chat agents, with the form of one of your own open.
    ChatAgents,
    /// The settings are to be opened at the schedules, with the form of the template that has this place in their list open (the
    /// bar's popover of the schedules).
    Schedules(Option<usize>),
    /// The quick-entry bar is to be opened, or put away when it is open (the palette's way to the menu bar's row).
    QuickEntry,
    /// The settings are to be opened where the agents are taught about Cursio and the caps on agents that start agents are (the
    /// palette's Teach My Agents About Cursio, and the note on a row that was refused a start).
    TeachAgents,
    /// The plugins on this computer changed (or were first told): the page of them and the chips on the rail are made again.
    PluginsChanged,
    /// The settings are to be opened at the Plugins page (the palette's row, a chip with no command).
    OpenPlugins,
    /// The sheet of Customize is to be opened, on a pill and narrowed to an agent where they are named (the palette, the agent's sheet, the `/` menu).
    Customize(Option<crate::vendors::customize::Kind>, Option<crate::vendors::VendorId>),
    /// A card of the Board pressed an offer of what a Terminal agent asks on its screen: the pane, the offer's place in the dialog, and its
    /// words as the card drew them. The shell answers it as it answers a press on the rail's card (`Shell::answer_from_board`: held for
    /// `[rail] undo` seconds, then typed after the dialog is read again), and tells the card, in its line, when nothing was typed.
    BoardAnswer { pane: PaneId, option: usize, label: String },
    /// A Thread that stopped for its agent's limit can go on: the limit has reset and nobody is looking at the pane. The banner's words, and the
    /// id of the conversation it is about (the `Continue` on it is for THAT conversation: `limit_resume`), and how many Threads stand stopped by the
    /// same limit, this one among them: from two on the banner has `Continue all` (`continue_all.rs`).
    LimitReset { note: Note, thread: String, all: usize },
    /// The palette's `Change keybinding...` picked a command: Settings opens at the Keyboard page with that command's row recording
    /// (`SettingsView::show_key_recording`). The id is the row's (`keymap::table`).
    ChangeKeybinding(&'static str),
    /// Something happened to a pane that has a tone in the notification grid (`config::grid`), and the window is away: the shell plays it
    /// (`Notifier::tone`), with the banner or without it, each by its own cell.
    Tone(Note),
    /// A window of a Computer was asked to `Check for Updates` (the palette): the app is on this Mac, so the shell hands the look to this Mac's
    /// window (`update_now.rs`).
    CheckForUpdates,
    /// A look for a newer Cursio that a person asked for ended in ONE sentence (`update_check::now::said`): the shell tells the About page, which
    /// shows it at its row. The same sentence went out as a `Tell` for the note.
    UpdateChecked(String),
    /// What the download of a newer Cursio stands at (`update_download.rs`), told to the About page whenever it changes.
    UpdateStanding(crate::update_check::download::Standing),
    /// What the updates of agents that the window follows say now (`agent_update.rs`): told to the Agents page of Settings when an update begins and
    /// whenever one goes to another stage, in the words of the notice's list (b918).
    AgentUpdates(Vec<crate::update_check::follow::Said>),
    /// The settings are to be opened at the Agents page with every agent that Cursio knows listed, the ones that are not installed with the line that installs
    /// each: the last line of the Thread's list of agents, `Add an agent…` (`build162_agent_list_plain`).
    AgentCatalogue,
    /// The settings are to be opened at the Subscriptions page: what each agent says of its plan, and what the agents used (the palette's row, the `...` menu's line).
    Subscriptions,
    /// A Computer is gone to for a start (`New Thread on computer...` of the palette, `New tab on <Computer>` at its heading in the list): the Computer comes to the front, opened first when it
    /// is not, and what `id` names (`agent_list::NEW_THREAD`, `agent_list::NEW_TAB`, an agent's id or the Terminal's) is made in its own window, in `folder` (none: where its shell begins)
    /// with the `words` that came with it.
    StartOnComputer { computer: String, id: String, folder: Option<PathBuf>, words: String },
    /// A door of a Thread, or of the agent's own screen (`/settings`, the row of the list under the field, the row of the head's menu, the row of the palette), asked for the settings of
    /// an agent: Settings open on the page of that agent, over the window, with the Thread in front (where there is one) said to the page (`Shell::open_agent_settings`).
    AgentSettings(crate::vendors::VendorId),
    /// The settings are to be opened at the Diagnostics page, with the keyboard in them (the palette's row; its key is `OpenDiagnostics`, which the shell hears itself).
    OpenDiagnostics,
    /// The dialog that brings another terminal's settings and colours along is to be opened (the palette's `Import from another terminal...`).
    ImportFromTerminal,
    /// The settings are to be opened at a row of a page, which is lit, with the group of advanced settings that holds it open (the palette's line for each row, `settings_ui::rows`, b3180).
    SettingRow { page: crate::settings_ui::Page, title: &'static str, group: Option<&'static str> },
    /// The card that chooses what stands behind the Threads is to be opened over the window (the palette's `Scene...`, `shell/scene.rs`): every background as a live thumbnail, tried behind the card.
    Scene,
    /// The quick terminal is to be shown over every app, or put away (the palette's `Show Quick Terminal`, which works with no key and turns the feature on).
    QuickTerminal,
    /// The window of an agent that was taken out of another window is to end and give back what it holds (`agent_window.rs`, `Move back to window`): the window that holds the
    /// workspace answers it, and the shell does not hear it.
    BackHome,
    /// A command ended in one of the panes (the shell's own word that it is over, `OSC 133;D`): told to the Settings window, whose Agents page looks again at what is installed when it
    /// is open, so that an install that was just run in a pane is not still said to be missing.
    CommandEnded,
    /// `Tell` for what failed and why: the banner says it, and the window's line says it and stays until the person puts it away.
    TellError(String),
    /// The settings are to be opened at the page `macOS permissions`, with the keyboard in them (the palette's row). The first card, if it is open, stays: the line of the card that says what macOS may
    /// ask for opens the same page the same way.
    OpenPermissions,
    /// The settings are to be opened at the sheet that brings Cursio into every agent that is here (the palette's `Set up agents in Settings`).
    BringInAgents,
    /// The settings are to be opened at the sheet that takes Cursio out of every agent that has something of it (the palette's `Take Cursio out of agents`).
    TakeCursioOut,
    /// What the window knows of the agents' versions now (`update.json` as the window holds it), told to the Settings window with every telling of `AgentUpdates`, and when a row of the list is let go of:
    /// the Updates page read the file once when it was opened, and an update that took, or that changed nothing, left it offering the same `Update` again (`SettingsView::agent_versions`).
    AgentVersions(crate::update_check::Record),
    /// The command that was typed into the Terminal tab that sets the Computer of this name up ended (`set_up_follow.rs`): told once to the Settings window, whose Computers page asks that
    /// Computer again, as its `Check` does, and shows what comes back.
    SetUpEnded(String),
    /// A look for a newer Cursio began, asked for by a press or made by the window on its own (`update_now.rs`): told to the About page so that its row says that it looks until the
    /// sentence of `UpdateChecked` comes, and a press on its button meanwhile is the same look.
    UpdateLooking,
    /// The ends of a Manager's helpers came together while the window was away: `note` is told in the Manager's name as ONE notice, and the line that the first of `helpers` was told with is
    /// taken away (`Notifier::group`).
    NotifyHelpers { note: Note, helpers: Vec<PaneId> },
    /// A pane was closed: what is on show in the system for it goes with it (`Notifier::forget_pane`).
    PaneClosed { machine: Option<String>, pane: PaneId },
    /// The microphone's menu of a Thread asked for a spoken conversation with its agent, hands-free where the person chose it (`shell/call.rs`).
    Converse { pane: PaneId, hands_free: bool },
    /// A way of the strip of the conversation that is tied to the Thread of `pane` was pressed (`shell/call.rs`).
    Call { pane: PaneId, event: crate::call_panel::CallPanelEvent },
    /// Help with a connection was asked for, from `Get help` on a card or the palette: the pane whose Thread has the trouble (none for the window as a whole), and the window opens the sheet
    /// (`Shell::open_connection_help`, `connection_help`).
    ConnectionHelp { pane: Option<PaneId> },
    /// The rail's card of what the Threads did while the person was away is asked for, from the palette (`Shell::show_while_away`).
    WhileAway,
    /// `Make an automation…` in the menu of a message of a Thread: the settings are to be opened at the Automations with the form of a new one, drafted from the message (`schedule_make::sketch`).
    /// Nothing is saved until the person saves the form there.
    ScheduleDraft(Box<crate::schedule_make::sketch::Sketch>),
    /// The host did not turn the plugin of this name on: its folder was written again after the list that the card was read from, so the yes was for something else. Told once to the
    /// Settings window, whose Plugins page puts the card up again, read from the list as it stands now (`SettingsView::plugin_read_again`).
    PluginNotTurnedOn(String),
    /// `Import theme file…` was given a file that says it is a Thread theme (scenes and pictures shared as one file). It has no colours to wear, so the settings open on Appearance with the
    /// sheet that says what the file holds, and what is not in it, before anything is added (`SettingsView::show_thread_theme`): the sheet that `Import…` of that page shows for the same file.
    ThreadThemeFile(PathBuf),
    /// `Import theme file…` was given a theme of VS Code (JSON, with comments or not). Its colours are mapped to a look and nothing is kept: the shell shows them in the sheet over the window in front, which wears them while
    /// it is open and says what the file had that a look has no place for, as the settings' `Import theme` shows the same file (`Shell::open_theme_review`). The look is kept only when the person saves it there.
    ReviewLook(Box<crate::import::vscode::Reading>),
}

impl EventEmitter<WorkspaceEvent> for Workspace {}

/// What the window keeps about itself, saved with this Mac's layout.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extras {
    /// The machines that are open, besides this one.
    pub machines: Vec<String>,
    /// The machine that was in front.
    pub machine: Option<String>,
    pub style: Option<SummonStyle>,
    /// Whether the window comes over full-screen apps, when chosen.
    pub fullscreen: Option<bool>,
    /// The edge the rail is on, when it was moved from the one the config says.
    pub rail_side: Option<crate::config::RailSide>,
    /// How far down the edge the rail is, when it was taken along it.
    pub rail_at: Option<f64>,
    /// How the rail puts its slots in order (`rail-sort-mode`). The rail keeps it for the whole process; it is here to be saved.
    pub rail_sort: crate::rail::SortMode,
}

/// The projects the panes are in, and the latest of those that were worked in.
#[derive(Default)]
struct Projects {
    rooms: assistant_room_host::Host,
    recents: Recents,
    /// The agent that a Thread was last started or switched to in each project: a new Thread takes it (`agent_switch.rs`).
    agents: agent_switch::LastAgents,
    /// The folder of the pane in front, as it was last looked at.
    front: Option<PathBuf>,
    /// When the folders of the panes were last looked at; nothing when they
    /// are to be looked at now.
    at: Option<Instant>,
    reading: Option<Task<()>>,
    /// What the window of a Computer has asked about the folders of its panes and still waits for.
    far_pass: project_follow::FarPass,
    /// Looks at the folders every little while, so that a branch that was
    /// changed is seen in a window that nothing else is drawing.
    watch: Option<Task<()>>,
    /// Where home is on the other computer, as it said, for what is shown of
    /// the folders (`~/code/app`).
    far_home: Option<PathBuf>,
    /// The projects in the folders that the config names, as they were last
    /// looked for, and when; the look is taken out of the way of the window.
    scanned: Vec<PathBuf>,
    scanned_at: Option<Instant>,
    scanning: Option<Task<()>>,
    /// When each project's folder was made (`project_order = "created"`), as the system said, or none where it does not say: asked once for each folder, out of the way of the window (`read_project_times`).
    created: std::collections::HashMap<PathBuf, Option<std::time::SystemTime>>,
    times: Option<Task<()>>,
}

/// What the panel beside the panes keeps of itself: whether it is open and how wide it was made once its edge
/// was taken (the edge being taken now is `FilesPanel::resizing`).
#[derive(Default)]
struct Dock {
    open: bool,
    width: Option<files_panel::Made>,
    tree_width: Option<f32>,
}

/// What the sessions of the project keep of themselves: whether the group `Earlier` of the list is open, which is the one flag that the list, its drawer and the card that the strip opens
/// all read (`sessions_door.rs`). They have no panel beside the panes and no width.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Group {
    open: bool,
}

/// The project's panel beside the panes, the files and the changes at the right, and the sessions, which stand in the list of the tabs. The fields that are not said to be of the sessions
/// are of the panel.
#[derive(Default)]
struct FilesPanel {
    /// The panel at the right is open: the files and the changes.
    open: bool,
    /// The sessions of the project, the last group of the list of the tabs.
    sessions: Group,
    /// Where the sessions are shown in this window and what the strip's card asks of the frame (`sessions_door.rs`).
    pop: sessions_door::Pop,
    /// The folder of the pane it follows, as it was last looked at.
    following: Option<PathBuf>,
    /// The repository that the panel was turned to, when the Thread in front works in more than one (`project_repos.rs`): it is followed in place of the folder of the pane while it holds.
    turned: Option<project_repos::Turned>,
    /// What was read of the other repositories of that Thread, and whether the Changes list them together (`repo_changes.rs`).
    repos: repo_changes::Reads,
    /// The folders of panes that did not answer when the files were asked where they are rooted, and were said so: said once, and again only after one has answered in between.
    silent: std::collections::HashSet<PathBuf>,
    /// The folder of the pane in front, while it has not answered where its files are rooted (`files_rooted`): the panel says so, and what it is waiting for, in place of the files of the folder that it showed
    /// before. None once the folder has answered, or when the pane in front is in another one.
    unanswered: Option<PathBuf>,
    tree: Option<files::Tree>,
    /// The tree of the library that draws the rows of it, made when the files are first shown; what its rows were
    /// last made of (a summary), the folder of the pane at the time, how many there were, and what git marks them with.
    list: Option<Entity<TreeState>>,
    list_made: u64,
    list_here: Option<PathBuf>,
    list_rows: usize,
    looks: files_list::Looks,
    /// The rows of the files as the list was last made from them, whole: what a folder's opening is told from any other change by (`files_view_unfold`). The folder that a person opened or
    /// shut since (or whose files came), and whether it was opened, shut or neither; the move it makes; and what the list is drawn with for it.
    list_target: Vec<files::Row>,
    unfold_hint: Option<(PathBuf, Option<bool>)>,
    unfold: Option<files_view_unfold::Unfold>,
    moving: Option<files_list::Moving>,
    /// Reads the open folders again now and then, for as long as they are shown.
    watch: Option<Task<()>>,
    /// How wide the panel at the right is, once it was taken by its edge: a share of the room (`files_panel::Made`).
    width: Option<files_panel::Made>,
    /// Its edge is being dragged.
    resizing: bool,
    /// How wide the tree of the Files tab is, once its own edge was taken: none is `TREE_WIDTH`.
    tree_width: Option<f32>,
    /// The edge of the tree is being dragged.
    tree_resizing: bool,
    /// What the file that is read in the panel was drawn as in the last frame (the panel's width, the tree's and the file's), none while no file is drawn: a scripted run reads it, and
    /// the keyboard that a file holds is let go of when none was drawn (`files_panel::ReadSeen`).
    read_seen: std::cell::Cell<Option<files_panel::ReadSeen>>,
    /// What the change that is looked at in the panel was drawn as in the last frame (the panel's width, the height of its body and how the list and the diff share them), none while no change is
    /// drawn: a scripted run reads it (`card::diff_columns::ChangeSeen`).
    change_seen: std::cell::Cell<Option<card::diff_columns::ChangeSeen>>,
    /// A file that was asked for and is to be shown in the tree: its folders are opened down to it and its row is picked and brought into view as soon as the tree of its project is there
    /// (`follow_reveal`).
    revealing: Option<PathBuf>,
    /// What the person's hand made of the card of `Ask on the side` (carried it, made it wider or taller): ONE record for the window, in a cell that every Thread
    /// is given (`chat_ui::side`), which a card reads when it opens and writes when the hand moves it; the layout keeps it as `side_card`.
    side_card: Rc<Cell<Option<crate::config::SideCardState>>>,
    /// Where a file is looked for by a few letters of its name. It is made
    /// when it is first wanted.
    search: Option<Entity<Field>>,
    /// What the search looks through: the files of the project as they were
    /// last read, and the reading that is on its way.
    index: Option<FilesIndex>,
    reading: Option<Task<()>>,
    /// How long that read has been out: a search that waits for it says after a while that it takes longer than expected and has `Try again`.
    reading_slow: Option<crate::controls::SlowWatch>,
    /// The last read of the files that did not come back with a list (a Computer that did not answer, or said why not): the search says that the files did not load, and why, and is not told that
    /// the project has no file. A read that comes back with a list, a change of project and `Try again` take it away.
    index_failed: Option<files_read::IndexFailure>,
    /// What goes with what was typed, as places in the index, the best first,
    /// and which of them the keys are on.
    found: Vec<usize>,
    /// How many files went with it in all, which is more than `found` has when it keeps only the best.
    found_all: usize,
    /// What the search keeps from one key to the next (`file_find::Narrowing`): a key that adds a letter looks at the paths that went with the words before it and not at the whole list.
    narrowing: crate::file_find::Narrowing,
    pick: usize,
    results: ScrollHandle,
    /// On another computer: the project of the folder of the pane is being asked of it.
    finding: Option<Task<()>>,
    /// On another computer: the folders that are open are being asked of it.
    reading_far: Option<Task<()>>,
    /// On another computer: why it could not be asked, in words.
    trouble: Option<String>,
    /// What git is asked of what has changed in the project, when it was last
    /// asked, and how long that took.
    changing: Option<Task<()>>,
    changes_at: Option<Instant>,
    changes_took: Duration,
    /// Something changed while git was being asked, or before the time was up that a big project is given: it is
    /// asked again when it can be (the task is the wait).
    changes_again: bool,
    changes_retry: Option<Task<()>>,
    /// What listens to the folder while a panel is open, and what an agent's word wakes.
    live: files_panel::Live,
    /// Only the files that have changed are listed.
    changed_only: bool,
    /// What else the panels show: the sessions and the changes.
    card: card::Card,
    /// How wide the panel was drawn in the last frame (0: not drawn, closed or with no room). A scripted run reads it.
    drawn: std::cell::Cell<f32>,
    /// The edge of the panes that the panel at the right stood at in the last frame (`tabs_side::FilesAt`): the bar's button follows it, and a scripted run reads it.
    at: std::cell::Cell<tabs_side::FilesAt>,
    /// Where the panel's left side was drawn in the last frame and at which edge, and the panel that is crossing to the other edge now (`files_panel::Crossing`).
    stood: Option<(f32, tabs_side::FilesAt)>,
    crossing: Option<files_panel::Crossing>,
    crossings: u64,
    /// The wake that draws the window once more when the glide is over, so that the panel is put back under the panes' layer and its edge to drag comes back.
    crossing_end: Option<Task<()>>,
    /// Key `(root, tree.revision(), here, changed_only)` of the last `sync_files_list` run.
    list_revision: Option<(PathBuf, u64, Option<PathBuf>, bool)>,
    /// How many times `sync_files_list` rebuilt the tree items from `tree.rows()`.
    pub(super) list_rebuilds: std::cell::Cell<usize>,
    /// Background task refreshing the open local folders of the tree.
    refreshing_local: Option<Task<()>>,
    /// The folders were heard to change while that task was out: what it reads began before, so they are read once more when it lands (`refresh_local_in_background`).
    refresh_again: bool,
    /// How many times the open folders of a local project were read in the background.
    pub(super) local_readings: std::cell::Cell<usize>,
    /// Background tasks listing individual newly opened local folders.
    listing_tasks: Vec<Task<()>>,
    /// What was typed on the tree in the last half second (`files_view::type_ahead_pick`).
    typed: files_view::TypedAhead,
    /// What each Tab kept of the panel's width and page, and which Tab the panel's own are (`panel_memory`).
    memory: panel_memory::PanelMemory,
    /// The trees of the folders the panel left and how far the list was scrolled in each, for the Tab that comes back (`files_memory`).
    tree_memory: files_memory::TreeMemory,
    /// What Copy in the menu of a file took: a file or a folder of this Mac, kept to be pasted into a folder (`files_ops`).
    copied: Option<PathBuf>,
    /// How a file goes to the Trash, where a test puts a stand-in in place of the system's (`files_ops`).
    #[cfg(target_os = "macos")]
    trash_with: Option<files_ops::TrashCall>,
    /// The panel at the right fills the whole window, over the panes (`files_fill.rs`, b3556): asked by the key, ended by it, by putting the panel away and by a window with
    /// no room for it. The panes are laid out as they were.
    fills: bool,
    /// The keyboard is being taken to the panel that fills the window: a call for the panes' keyboard that comes of it goes to the panes, and does not ask for the panel again.
    fill_keeps: bool,
    /// Whether the panel filled the window in the last frame that drew it, and the box it was drawn at (the glide's, while one ran): none while it is not drawn. The next frame finds by it that the
    /// panel began to fill the window or stopped, and the glide between its card and the room it fills begins from that box (`files_fill::follow_files_fill`).
    fill_stood: Option<(bool, Rect)>,
    /// The panel on its way between its card and the room it fills, for as long as that takes.
    fill_glide: Option<files_fill::FillGlide>,
}

/// The files of a project, by their paths from its root.
struct FilesIndex {
    root: PathBuf,
    files: Arc<Vec<String>>,
    at: Instant,
    /// Only the files of the folders that have been read so far: what is looked through while the rest is on its way.
    partial: bool,
}

/// The menu of a file or a folder of the files, open where it was asked for.
struct FilesMenu {
    /// Where, across the window and down it.
    at: (f32, f32),
    /// The menu itself, the library's: it has the keys, and says when it is let go.
    popup: Entity<PopupMenu>,
    _let_go: Subscription,
}

/// The menu of a pane, open where the right button was pressed in it.
struct PaneMenu {
    pane: PaneId,
    /// Where, across the window and down it.
    at: (f32, f32),
    /// What `describe` says it has: the words of its lines.
    says: String,
    /// It is the door of a hand-off (`handoff_door`) and not the menu of the pane: whose door it is.
    door: Option<handoff_door::Door>,
    /// The menu itself, the library's: it has the keys, and says when it is let go.
    popup: Entity<PopupMenu>,
    _let_go: Subscription,
}

/// What the menu of a pane does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PaneDo {
    /// What is selected on the pane's screen goes on the clipboard (a Thread's menu holds its own words in the line: `LineDo::Words`).
    Copy,
    /// The clipboard goes where the pane takes words: the program on its screen, or the field of its Thread.
    Paste,
    /// What is selected is put on the line of the agent that takes it (`send::Taker`): "Ask agent".
    Ask,
    /// The same, to an agent that is picked from a list of them: "Ask agent…".
    AskWhich,
    SelectAll,
    Clear,
    /// The pane zoomed, or put back when it is the zoomed one.
    Zoom,
    /// The pane moved to the tab with this id (what the line says is the tab, the id is what it keeps being).
    MoveTo(u64),
    /// The pane taken out to a tab of its own.
    BreakOut,
    /// The pane popped out of the split as a float, or a float put back (`float`): one hand for every door.
    Float,
    /// What Command-F does, with the keyboard in this pane: the find bar of its screen.
    Find,
    /// The pane's screen and what has scrolled off above it, as a file in the chosen editor (`Open scrollback in editor`).
    OpenScrollback,
    /// The pane closed as the key closes it (a pane where an agent works, or the last one of a pinned tab, asks first).
    Close,
    /// The pane's shell ended and a fresh one started in the same folder, place and name (`restart`); a program in front of the shell asks first.
    Restart,
    /// A float that was put away comes back out of the strip, to the box it had (`float/minimize.rs`): the first line of the menu of its chip, and
    /// each line of the menu of the `+N` chip, which is opened for the first pane it lists and names the one a line brings back.
    Show(PaneId),
    /// Every float of the tab that is put away comes back (`float/minimize.rs`, b2272): the first line of the menu of a chip and of the `+N` chip, while two or
    /// more are put away.
    ShowAll,
    /// A new shell starts in the folder of the pane and floats over it in the next free corner (`float/fresh.rs`, b2273): a line of the menu of a pane.
    NewFloat,
    /// What the agent of the pane did is taken as looked at: the window does not ring for it any more (`card/read_marks.rs`, b3705).
    MarkRead,
    /// The agent of the pane, looked at, is marked for a look again: the window rings for it as it does for one that finished while nobody was there.
    MarkUnread,
    /// Every other pane of the tab is closed, the floats among them (`Workspace::close_other_panes`, b1618): a pane where an agent works or waits for an answer asks first.
    CloseOthers,
    /// The pane's name is asked for in a card under its head (`pane_names.rs`): a line of the menu of a pane.
    Rename,
    /// The pane's terminal is made new: the screen and the lines above it, the modes and the scrolling region (`pane_reset.rs`); a line of the menu of a Terminal.
    Reset,
    /// The agent of the pane is taken out of the window into a window of its own (`agent_window.rs`): a line of the head's menu of an agent.
    MoveToWindow,
    /// The agent of the pane goes back to the window it was taken out of, with what the window of its own holds (`agent_window.rs`): the line of the head's menu of an agent in a window of its own.
    MoveBackToWindow,
}

/// An agent that something can be put on the line of: where it is, and how it looks.
#[derive(Clone)]
struct Recipient {
    pane: PaneId,
    name: String,
    /// The name of the tab, or the folder it is in.
    place: Option<String>,
    tint: widgets::Tint,
    face: widgets::Face,
    look: rail::Look,
}

/// Which agent something goes to when it is sent to "the agent", from where
/// the keyboard is.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Who {
    /// The pane the keyboard is in is an agent: it goes there.
    Here(String),
    /// The keyboard is in a pane that is not one, and there is one agent.
    One(String),
    /// And there are several: they are listed, and one is picked.
    Many,
    /// There is none.
    Nobody,
}

/// What is sent to an agent that is picked.
#[derive(Clone, Debug)]
enum Send {
    /// What was selected, made ready to be asked about (`ask::for_agent`).
    Ask(String),
    /// A file or a folder: its name, as that agent takes names.
    Mention(PathBuf),
    /// A piece of a change that is looked at.
    Hunk(String),
    /// The comments written on the lines of the changes, as one message.
    Review(String),
    /// The picture of a part of the screen: where it is, as it is typed, and the file. A chat takes the file along with
    /// the next message, as a pasted picture is; a terminal is typed the path. The picture of a window that a key took has what the window is as well
    /// (`glimpse`), which a chat takes along as ONE chip beside the picture.
    Picture(String, PathBuf, Option<crate::glimpse::Glimpse>),
    /// No words at all: the agent in this pane goes under the manager that is picked (`adopt_under`), as if it had started it.
    Adopt(PaneId),
    /// Words that were selected in a Terminal, as a quote of their own (`Workspace::quote_terminal`): a Thread that takes files has them as ONE chip with the way back to the command; any other pane is
    /// put the words as an ask puts them.
    Excerpt(Box<crate::excerpt::Capture>),
}

impl Send {
    /// What the list of agents asks.
    fn question(&self) -> &'static str {
        match self {
            // The one act of putting a file, some lines, a piece of a change or the comments on an agent's prompt has the one name
            // (`card::ADD_TO_PROMPT`) here and where it is said afterwards: nothing is sent, the text lands on the input line.
            Send::Ask(_) | Send::Mention(_) | Send::Hunk(_) | Send::Review(_) | Send::Excerpt(_) => tr!("Add to which agent\u{2019}s prompt?"),
            Send::Picture(..) => tr!("Show the picture to which agent?"),
            Send::Adopt(_) => tr!("Add to which manager?"),
        }
    }

    /// What is said where it was put.
    fn said(&self) -> &'static str {
        match self {
            Send::Ask(_) => tr!("Added to the prompt: add your question, then send it"),
            Send::Mention(_) => tr!("Name added to the prompt"),
            Send::Hunk(_) => tr!("Added to the prompt: add to it, then send it"),
            Send::Review(_) => tr!("Comments added to the prompt: add to them, then send"),
            Send::Picture(..) => tr!("Picture put on the line: say what about it"),
            Send::Adopt(_) => tr!("Added to the manager"),
            Send::Excerpt(_) => tr!("Quote added to the prompt: add your question, then send it"),
        }
    }
}

/// Where the picture of a part of the screen was put.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shown {
    /// On the line of the agent of that name.
    Agent(String),
    /// A list of agents was opened, to pick one.
    Asking,
    /// On the line of the pane in front: there is no agent.
    Pane,
    /// There was no pane.
    Nowhere,
}

/// The list of agents that something is to be sent to one of.
struct AgentPick {
    send: Send,
    choices: Vec<Recipient>,
    /// Which is lit for the keyboard.
    cursor: usize,
    /// Where, across the window and down it.
    at: (f32, f32),
}

/// What the menu of a file does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FilesDo {
    /// Its name goes on the line of the pane.
    Mention,
    /// Its name goes on the line of an agent that is not the pane in front: the only one, or one that is picked.
    MentionAgent,
    /// A tab in the folder.
    Tab,
    /// A tab that shows what changed in the file.
    Diff,
    Show,
    Open,
    /// With an editor: the name of the app.
    Edit(&'static str),
    CopyPath,
    CopyRelative,
    /// A file of another computer, fetched to this Mac: the sheet that fetches is shown, with the file in it.
    Download,
    /// In the editor that is chosen (`editor`), on this Mac or over ssh; true for a folder.
    OpenInEditor(bool),
    /// The file that is read, in the editor that the config or the environment names when that has no door (an app, a program of a
    /// terminal): what the head's own button did before it had one button. Only the three dots of that head have it.
    PreviewEdit,
    /// The file as the last commit has it, read only in the viewer (`build100_g3`, t5): the line `View at HEAD` of a file that git says has changed.
    ViewAtHead,
    /// The commits that touched the file, listed in the foot of the Changes panel (`ship_history`): a file of this Mac.
    History,
    /// The file or the folder is kept to be pasted (`files_ops`).
    CopyFile,
    /// What was copied is pasted into the folder, or beside the file (`files_ops`).
    PasteFile,
    /// The file or the folder goes to the system's Trash, from where it can be put back (`files_ops`).
    #[cfg(target_os = "macos")]
    Trash,
    /// The address of the file on the site of its project's remote goes to the clipboard (`files_remote_url`): a file of this Mac that git keeps.
    CopyRemoteUrl,
    /// The text of the file that is read is changed where it is read, in the panel (`preview_edit_here`).
    EditHere,
    /// A folder of another computer that a file of this Mac is chosen for (a panel asks which one): the sheet that sends is shown, with both in it, and nothing is sent until it is pressed.
    Upload,
}

pub struct Workspace {
    pub theme: Theme,
    tabs: Vec<Tab>,
    active: usize,
    panes: HashMap<PaneId, Pane>,
    next_tab: u64,
    session: Session,
    config: Config,
    default_font_size: f32,
    font_size: f32,
    /// The machine whose shells these are; `None` for this Mac.
    machine: Option<String>,
    machines: Entity<Machines>,
    /// What the computer that these shells are on tells of its disk: the files
    /// and projects of its panes, and what Tab offers there. None for this Mac.
    far: Option<Arc<Far>>,
    /// The commands that were run in the shells here, as they were last read:
    /// what the grey rest of a command is taken from.
    history: Arc<history::Cache>,
    /// Whether this is the machine in front of the window.
    in_front: bool,
    /// What the window keeps about itself.
    extras: Extras,
    /// How many panes here were last said to be asking for attention.
    reported_attention: usize,
    /// Where the last run of presses of the key to the next pane that wants a look has been (`next_walk.rs`).
    next_walk: next_walk::Walk,
    /// The wait for one press to say in words and run by nobody, while `Explain a shortcut` has one (`explain_key.rs`).
    explaining: Option<explain_key::Explaining>,
    /// The panes whose finish was told to the system and has not been looked at since: the next finish of one of them is marked but not told again (`attend`).
    finish_told: HashSet<PaneId>,
    /// What was told of the ends of each Manager's helpers since the person last looked: the notice of the ends that came together is made from it (`helper_notice.rs`).
    helper_ends: helper_notice::Ends,
    /// The panes of the Terminal tabs that set a Computer up, each with the Computer's name, the entry of the file that its line was typed for and, for a tab that was opened beside one forward
    /// that was refused a login, that forward (its port here and its port there): the end of the first command in one is told once, while the file still has that host for the name
    /// (`set_up_follow.rs`).
    set_up_panes: HashMap<PaneId, (String, Option<crate::config::MachineConfig>, Option<(u16, u16)>)>,
    /// Where the current tab's panes were last put.
    layout: Layout,
    /// What the cards were laid out in at the last frame: the margins, the panels and whether the Glass makes them one surface (`one_surface.rs`). Written by `render`
    /// before the panes are drawn, read by what draws a card, so that its lines and corners come from the one place that knows where the window's edges are.
    surface: std::cell::Cell<one_surface::Surface>,
    drag: Option<Drag>,
    tab_scroll: ScrollHandle,
    /// The projects whose tabs are folded into one chip in the strip (their root folders).
    folded: HashSet<PathBuf>,
    /// The projects whose past sessions are folded to their heading in the list at the side (their root folders), kept in the layout of the computer the window is of (`State::past_folded`).
    past_folded: HashSet<PathBuf>,
    /// The projects the person locked (their root folders): a tab of one asks before it closes, as a pinned tab does (`project_lock.rs`).
    locked: HashSet<PathBuf>,
    /// What the strip of tabs was last seen to be (its room, how many tabs,
    /// whether it is moved): its room depends on what is laid out in it, so a
    /// change is looked at once more, until what is laid out and the room agree.
    strip_seen: (f32, usize, bool),
    /// The strip was changed and has not been put on a whole tab yet.
    strip_settling: bool,
    /// The roster of agents that the frame being built has read from the panes, for the asks that follow it in that frame (`roster_frame.rs`).
    roster: roster_frame::Frame,
    /// How many frames in a row the strip asked for one more, and that it stops asking at a limit (`strip_passes.rs`).
    strip_pass: strip_passes::Passes,
    /// Whether the Rex-style horizontal thumbnail gallery strip is expanded.
    pub(super) strip_expanded: bool,
    /// The tab that was opened last: it arrives (fades in) rather than appears.
    arrived: Option<u64>,
    /// A pane that was let go on the strip, on its way down into the place of its new tab's chip (`strip_landing.rs`): the chip is not drawn until the plate is down.
    landing: Option<strip_landing::Landing>,
    /// The lines that tabs behind say in the place of their titles while their agents wait for the person, and what was said lately (`tab_announce.rs`): in memory, never saved.
    announcing: tab_announce::Announcing,
    /// The spoken conversation of this window that stands still, and the Thread it is held in (`tab_call.rs`): taken from the strip that the Thread is given, so that the tab of a Thread out of
    /// sight can say that it waits. In memory, never saved.
    call_held: Option<tab_call::Held>,
    /// The words that a spoken conversation holds and has not sent, as the conversation last told this window (`voice_call.rs`): what closing the Thread of the call and the restart for an update ask
    /// about before they drop them. In memory, never saved.
    call_unsent: Option<voice_call::Unsent>,
    /// The words that the person said yes to dropping (the message of a call, the words that a dictation kept), each by the key of the question that named them, and when: a yes stands for exactly
    /// those words for as long as a question does (`confirm::KEPT_FOR`), so that the question that follows it on the same way out does not bring that one back (`ask_before_dropping_words`). In
    /// memory, never saved.
    words_yes: Vec<(u64, Instant)>,
    /// The tabs that were closed lately, the latest first (see `tabs::remember`): "Reopen Closed Tab" brings one back.
    closed: Vec<crate::config::ClosedTab>,
    /// A pinned tab that was asked to be closed, and when: asking again soon enough closes it.
    closing_pinned: confirm::Confirm<u64>,
    /// The pane and the note (`PaneNote::id`) where `put_question` said the last question that the same press answers, so that the answer can take its words away (`question_over`).
    asked_in: Option<(PaneId, u64)>,
    /// The card that asks about closing a tab or a pane whose agent is busy, while it is up (`close_ask.rs`).
    close_ask: close_ask::State,
    /// The project whose tabs were asked to be closed all at once, and when: the same ask again closes them.
    closing_project: confirm::Confirm<PathBuf>,
    /// The press of Unpin on a tab, or of Archive on a session, that asked first because the switch of `Ask first` is on (`ask_first.rs`), and when: the same press again answers it.
    asking: confirm::Confirm<ask_first::Ask>,
    /// What was closed a moment ago and is drawn on its way out; only while motion is wanted (see `tab_ops::Leaving`).
    leaving: Vec<tab_ops::Leaving>,
    /// How wide the free space after the tabs was when last drawn: with the
    /// strip itself, the room the tabs have.
    spare: Rc<Cell<f32>>,
    /// The width that the tabs keep after one was closed by its x, until the pointer leaves the strip (`strip_hold.rs`).
    strip_hold: strip_hold::Hold,
    /// Where the pointer rests on a stack of cards in the strip and the tray that opened from it (`tab_tray.rs`): read and changed while a frame is drawn, so it is in a cell.
    stack_tray: std::cell::RefCell<tab_tray::Tray>,
    /// The room the strip leaves free after its last chip so that its end is a whole tab, and what it was made from in the last frame (`strip_rest.rs`). In memory only.
    strip_rest: strip_rest::StripRest,
    /// The Managers whose helpers have tabs in the strip, and which of those tabs stand behind the Manager's chip, as the last frame found them (`strip_helpers.rs`): by the numbers of the tabs, so
    /// that what the keys ask (`tab_folded`) and what the strip draws (`strip_items`) are told by one answer.
    strip_nests: Vec<crate::strip_nest::Nest>,
    /// Where a pane that is carried to the strip or the list would put its tab, and what the last frame drew of the two rows to tell it by (`pane_place.rs`).
    pane_place: pane_place::PanePlace,
    /// Whether the last frame folded the strip to no width (`tabs::strip_is_folded`): the room it measured then has a gap in it that
    /// the strip took back, and the list of all tabs in it, which are told from the room of a strip that stands.
    strip_folded: Cell<bool>,
    /// Whether the last frame had the list of all tabs beside the strip, and how wide that list was when it was drawn (in the window's own
    /// points, 0 until it has been): it takes its room from the strip while it stands, and what the strip does with the room that it
    /// measured has to know that (`tabs::strip_cell_for`).
    strip_listed: Cell<bool>,
    /// Whether the window filled the screen when the last frame was drawn: the palette's row for it says `Exit full screen` then, and `Enter full screen` otherwise
    /// (the rows are made where there is no window to ask), and the View menu's line follows (`note_full_screen`).
    full_screen: Cell<bool>,
    /// The choices that the View menu's submenus ticked when the last frame was drawn (`view_menu.rs`): the menu is built again when a frame finds others.
    view_ticked: Cell<Option<crate::app::ViewTicks>>,
    /// The buttons of the bar that the last frame did not draw, whether a person hid them or the room took them (`bar::bar_draws`): the
    /// bar's one menu has a line for each, and is built from here when it opens.
    bar_away: std::cell::RefCell<Vec<&'static str>>,
    /// How many of those lines the room took and not a person's hiding (`bar::BarDraws::took`, and the plus that gave way): the badge on the one menu's button says it.
    bar_took: Cell<usize>,
    chip_width: Rc<Cell<f32>>,
    /// What the strip keeps for the band of a carried chip and for the plate of the picked tab (`strip_moves.rs`): in memory, never saved.
    strip_moves: Rc<strip_moves::StripMoves>,
    /// A pane that is carried and rests on a tab: the wait, the blink and the opening of the tab (`spring_load.rs`). In memory only.
    spring: spring_load::Spring,
    /// What the tabs' titles show while they change in bursts, and how far the first of each has come in (`title_hold.rs`). In memory only.
    title_holds: std::cell::RefCell<title_hold::Holds>,
    files: FilesPanel,
    /// The browser: the page an agent drives, shown in the panes of the Browser kind (`browser_view::pane`).
    browser: browser_view::Browser,
    /// The sidebar of vertical tabs: how wide it is, what it lists, its menu.
    sidebar: sidebar::SidebarState,
    projects: Projects,
    /// What the tabs say of themselves (see `facts`): what git said of their folders, what their agents said last.
    facts: tab_facts::FactsState,
    /// The one timer that looks at the starts of this window's Threads and forms that are on the clock (`switch_timeline`).
    start_looks: switch_timeline::Looks,
    files_menu: Option<FilesMenu>,
    /// Where the keyboard was put while that menu was open, to be taken out of it if the menu goes without being closed.
    files_menu_focus: Option<FocusHandle>,
    pane_menu: Option<PaneMenu>,
    pane_menu_focus: Option<FocusHandle>,
    /// Where the keyboard was right before a context menu opened, so that Esc gives the keyboard right back to that control.
    menu_return_focus: Option<FocusHandle>,
    /// The list of agents that something is to be sent to one of.
    pick: Option<AgentPick>,
    pick_focus: FocusHandle,
    /// The list of the agents used last, while Control-Tab holds it open (`recent_agents.rs`), and the keyboard's place while it is.
    recent: Option<recent_agents::RecentAgents>,
    recent_focus: FocusHandle,
    /// The last pane the person asked to put under a manager, the manager, and when: what the server says of it (the pane has a
    /// parent, or the caps refused) is said once, where the person is looking, and not for what other windows or agents do.
    adopting: Option<(PaneId, PaneId, std::time::Instant)>,
    /// How many times a copy told that it can be asked about.
    ask_hints: u8,
    /// Where the keyboard is while a change is looked at.
    peek_focus: FocusHandle,

    /// Whether the arrangement of the window is kept for next time.
    /// Whether the screen is what a pane shows when its program tells a conversation, as the user last chose.
    screen_first: bool,
    /// A pane whose agent is at work was asked to be switched to its other form: the second ask, in time, is
    /// what breaks the turn off.
    switching: confirm::Confirm<PaneId>,
    persist: bool,
    /// The folds of the headings of the computers as the layout last had them (`State::computers_folded`): news from the computers that changes none asks for no write (`sidebar_computers.rs`).
    computer_folds: Vec<String>,
    /// The user picked light or dark with the keyboard, and means it.
    appearance_chosen: bool,
    look: look::Look,
    save_task: Option<Task<()>>,
    last_saved: String,
    /// Where the window is, to open it there next time.
    window_state: Option<WindowState>,

    renaming: Option<Renaming>,
    /// How many times a pane has flashed; each flash is its own animation.
    flashes: u64,
    /// The same for the notes of the panes.
    notes: u64,
    /// Programs the user said are no agents (until Cursio is opened again).
    not_agents: HashSet<String>,
    mark_menu: Option<MarkMenu>,
    /// The panes that the person marked as unread, as the file keeps them, and the pane that was marked while in front (`unread_marks.rs`).
    unread: unread_marks::State,
    /// The name of a pane being typed, while its card is open (`pane_names.rs`).
    pane_naming: Option<pane_names::PaneNaming>,
    /// Where the keyboard is while the menu to mark a pane is open, so that Esc closes it.
    mark_focus: FocusHandle,
    /// How the agents that run here stand with Cursio, as their folders say:
    /// looked at now and then, and when it is when they were looked at.
    standings: HashMap<crate::welcome::Agent, (Instant, crate::welcome::Standing)>,
    /// The look at how they stand on another computer, while it is being taken.
    looking_there: Option<Task<()>>,
    /// Panes whose agent said it was at work, and then showed a question on its
    /// screen: to be told of to the user at the next look.
    asked: Vec<PaneId>,
    /// What the queue of asks says of each pane here (`set_queue_view`): the dots of the tabs follow it.
    queue_view: HashMap<PaneId, crate::waiting::Standing>,

    /// What the find bar looked for last, offered again when it is reopened.
    last_find: String,

    /// The Board, while it is open.
    overview: Option<overview::Overview>,
    /// The design gallery over the window (see `design::gallery`).
    gallery: bool,

    palette: Option<Entity<Palette>>,
    palette_events: Option<Subscription>,
    /// What the one search remembers: what was picked, which tabs were in front, what it read.
    goto: goto::Goto,
    /// The question before a task is archived, merged or cleaned up (see `tasks`).
    task: Option<tasks::Dialog>,
    /// Every agent that could be offered, and which programs were found, so
    /// that the palette shows the ones that can actually be started.
    candidates: Vec<Agent>,
    /// Which programs the candidates run as, kept for as long as they are the same (`is_agent`).
    agent_programs: std::cell::RefCell<attention::AgentPrograms>,
    found: HashSet<String>,
    scanned: bool,
    _scan: Option<Task<()>>,
    /// Looks for agents that have gone quiet.
    _quiet: Option<Task<()>>,
    /// Hears of panes that something else started, named, or closed.
    _news: Option<Task<()>>,
    /// The agents that run outside Cursio, as the server last said.
    elsewhere: elsewhere::Elsewhere,
    /// What the schedules of this computer did that the person has not seen, as the server last said.
    runs: schedules::Runs,
    /// Asks another computer for the commands that were run in its shell.
    remote_history: Option<Task<()>>,
    /// The schedules, as a popover that hangs from the bar, while it is open.
    schedules_open: Option<schedules_view::Open>,
    /// The pane whose header is being carried: the other panes show where it can be dropped while it is (see `move_pane`).
    carrying: Option<PaneId>,
    /// What the carry of a pane looks like now: the box over the panes that says where it would land, and the pane that is dimmed.
    drop_look: drop_preview::Look,
    /// The gap that the strip opens while a tab is carried over it, and for the moment after, when it closes where nothing moved.
    tab_gap: Option<tab_gap::Gap>,
    /// Whether the tab that is carried would be torn out into a window of its own where the pointer is (`tab_tear.rs`): the root works it out in every move of the drag, and the picture that follows the pointer reads it.
    tear_flag: Rc<Cell<bool>>,
    /// The room that the panes had in the last frame, which a tab that is not in front is offered to (`render_tab_offer`) and so is not torn out over.
    pane_room: Cell<Rect>,
    /// The panes that are parked, oldest first: each is in `panes` and runs on, and is in no tab (`park`). Not the "parked" of the Board's lanes
    /// (`ship.rs`) or of the Thread's list (`chat_ui/list_slots.rs`).
    parked_panes: Vec<PaneId>,
    /// What the window knows of the pile and the hand besides which panes are parked.
    park: park::Park,
    /// The panes that float over their tab, by the tab (`float`): each is in `panes` and in no tree.
    float: float::Floats,
    /// The layouts that a person named for the projects of this Computer, and the comparison of two panes that may be going on (`layouts.rs`, `compare_panes.rs`).
    layouts: layouts::Kept,
    /// Where the keyboard is when no tab is open (`empty_window.rs`): the window itself, which hears Cmd-T and the palette's key.
    empty_focus: FocusHandle,
    /// What the window has seen of where its keyboard is, so that one that is nowhere is given back to the pane in front (`keys_kept.rs`).
    keys: keys_kept::Watch,
    _subscriptions: Vec<Subscription>,
    /// The plugins of this computer, as the server last said (none from a server that does not host them).
    plugins: Vec<crate::plugin_proto::PluginSummary>,
    /// What the window keeps of plugins besides their list: the messages that are up, the commands that were asked of them.
    plugin_state: plugins::State,
    /// Saved agents from the previous session waiting for staggered launch or on-demand resume (`Command::ResumeLastSessionAgents`).
    pending_carry_on: HashMap<PaneId, crate::config::SavedAgent>,
    /// Whether the session server of this Computer was replaced while the window stayed open (`carry_on_lost`): the list of panes that the window met the server with
    /// (`Session::panes`) is then that of the server that went, and says nothing of what runs there now.
    server_replaced: bool,
    /// The note that says a program opened a tab, with its Go button (`pill.rs`).
    tab_pill: pill::Pills,
    /// What the column of cards remembers of the notes, messages and pills it drew, so that one that is taken away goes (`notice_going.rs`).
    going_cards: notice_going::Goings,
    /// The line at the foot of the window that says what the window just did (`notice.rs`).
    notices: notice::Notices,
    /// What the window keeps of the notices that the foot line, the agents and the commands told, and the list that shows them (`notices_list.rs`).
    notices_list: notices_list::State,
    /// The window title last sent to the platform (`window.set_window_title`), so it is updated only when it changes.
    last_window_title: String,
    /// What the window knows of a newer Cursio being out, and the card, the mark and the list that say so (`update_notice.rs`).
    update: update_notice::Notice,
    /// Whether Secure Keyboard Entry is on now (`secure_input.rs`), as the shell, which holds the ask of the system, last said: the pane that has
    /// the keyboard draws a lock while it is (`Workspace::secure_lock`).
    secure_on: bool,
    /// The Threads that stopped for their agent's limit, and when each resets (`limit_resume.rs`); kept in the layout file.
    limit_waits: limit_resume::Waits,
    /// The tabs that are muted (`tab_mute.rs`); kept in the layout file as the numbers of their panes.
    muted: tab_mute::Muted,
    /// What the list at the side remembers of each tab for its sorts (`list_sort.rs`); kept in the layout file as the numbers of the panes of the tabs.
    list: crate::list_memory::ListMemory,
    /// How long each Thread has been quiet, for the one that may let its agent go (`asleep_watch.rs`).
    idle: asleep_watch::Idle,
    /// Since when each helper's tab has stood calm, for the one that is closed after a time (`helper_close.rs`).
    calm_helpers: helper_close::Calm,
    /// The adapters that are started ahead for the next switch to a Thread, and the ones that Threads took (`warm_watch.rs`).
    warm: warm_watch::Warm,
    awake: awake::Awake,
    /// The tabs that were chosen with Cmd-click and Shift-click, to be closed together (`tab_select.rs`); never saved.
    chosen: tab_select::Chosen,
    /// The colour the person gave each Project (`project_colour.rs`); kept in the layout file.
    colours: project_colour::Colours,
    /// The sheet that shows a picture as large as the window lets it, while one is open (`picture_sheet.rs`).
    viewer: Option<gpui_kit::Entity<crate::chat_ui::PictureViewer>>,
    /// The sheet that lists the pictures of the Thread in front side by side, while it is open; the viewer that one of its tiles opens stands over it (`picture_sheet.rs`).
    picture_gallery: Option<gpui_kit::Entity<crate::chat_ui::PictureGallery>>,
    /// The places the person has been in, for Back and Forward (`nav_history.rs`).
    nav: nav_history::Nav,
    /// What a key held over the list of the recently used tabs keeps while it is open (`recent_tabs.rs`).
    recent_tabs: recent_tabs::Recent,
    /// What F6 and the arrow keys of the list of the tabs keep: the ring of the area that got the keyboard, the tab that is picked (`focus_areas.rs`).
    areas: focus_areas::Areas,
    /// What the window knows of the room that Worktrees take and of a clearing of build output that goes on (`tasks/clear_build.rs`).
    build: tasks::Build,
    /// How many panes each tab had when `autobalance_panes` last looked, so that a tab that gained or lost one is made even (`autobalance.rs`).
    even: autobalance::Even,
    /// Where each pane of the tab in front is on its way to being faded or clear (`pane_fade.rs`); empty while nothing is set to fade.
    fades: pane_fade::Looks,
    /// Where the keyboard was in the tab in front on the frame before, and the line round the pane that has it, if it is on its way (`focus_border.rs`).
    focus_edge: focus_border::Memory,
    /// Where the pointer was at its last move over a pane, so that a pane that moved under it is not the pointer coming to it (`hover_focus.rs`).
    pointer: hover_focus::Pointer,
    /// Whether the foot of each agent's Thread had the row `Agent` the last time that agent was up, by the agent's name (`handoff_door.rs`): the head of a
    /// Thread that starts is drawn as that foot will be, and the foot has no chip while the agent is on its way.
    foot_menus: std::cell::RefCell<std::collections::HashMap<String, bool>>,
    /// What the page's tiles found of the agents a moment ago, so that the page does not look at every frame (`agent_switch.rs`).
    start_kept: std::cell::RefCell<agent_switch::StartKept>,
    /// The agents that were asked to sign in in a Thread of this window and have said nothing since, kept when the Thread is gone (`sign_in_memory.rs`).
    sign_ins: std::cell::RefCell<sign_in_memory::Memory>,
    /// The Threads that connection help made to ask an agent about a trouble, so that a second press opens the one that is there and an agent whose help Thread failed is not asked again (`connection_help.rs`).
    help_threads: Vec<connection_help::HelpThread>,
    /// The page that the window with no tab shows in place of its card, made at its first frame and kept (`start_tab.rs`).
    empty_page: Option<start_tab::EmptyPage>,
    /// The panes that a layout was saved with as a page that nobody answered, and whose Thread is not up yet: each is the page again as soon as it is (`start_tab.rs`).
    pending_pages: HashSet<PaneId>,
    /// The panes whose head a hand brought whole with `Reveal pane head`, until the command is run again for them (`pane_head_shows.rs`).
    head_revealed: HashSet<PaneId>,
    /// Whether the heads may be lit by what lies under a pointer that has not moved (`heads_still.rs`, b4681).
    heads_still: heads_still::HeadsStill,
    /// The clone that `Open repository...` is making, if one is going on (`open_repo.rs`).
    open_repo: open_repo::State,
    /// The look that cleans away the Worktree of a Task whose pull request was merged, when the setting is on (`auto_clean.rs`, b872).
    auto_clean: auto_clean::State,
    /// The starts of Managers that are no pane yet and the timer that keeps them (`dispatch_rows.rs`).
    dispatch: dispatch_rows::State,
    /// The loop that reads the models of the agents with a tab, soon after the first paint (`model_reads.rs`).
    model_reads: model_reads::State,
    /// What Run, Test and Build started for each Task, so that a second start goes into the same tab on the same port (`tasks/run.rs`, b1720).
    task_runs: crate::worktree::run::Runs,
    /// The command lines of the keys that run a program that were said yes to, and the question that is open (`key_run.rs`; kept in the layout file).
    key_run: key_run::Here,
    /// The assistants that the person keeps, the sheet that makes one and the Threads that were begun for one (`assistants.rs`).
    assistants: assistants::Here,
    review: Option<assistant_review::Review>,
    /// The work that the assistants hand to other agents, and what the window knows of it (`delegate.rs`).
    delegate: delegate::Delegate,
    /// The sheet that writes one reply for several Threads, while it is open (`reply_sheet.rs`).
    reply: Option<reply_sheet::Sheet>,
    /// The words of the last reply that did not reach some Threads, for the next sheet that lists them (`reply_sheet.rs`); in memory only, and no Thread's own.
    reply_kept: Option<reply_sheet::Kept>,
    /// What each new Thread's chip says of where its work will run, and what git said of the folders it looked at (`isolation.rs`).
    isolation: isolation::State,
    /// The editor that a door to the editor started last (`editor_door.rs`): what Auto takes first. Kept in the layout file (`State::last_editor`),
    /// never in the config.
    last_editor: Option<crate::editor::Editor>,
    /// The project whose tabs the strip shows alone, as the chip at its left says (`strip_scope.rs`, `build311_horizontal_project_chip`); none is every project, which is
    /// what the strip always showed. It sits beside `folded` and changes nothing of it. Kept in the layout file (`State::strip_scope`).
    strip_scope: Option<PathBuf>,
    /// Zen mode while it is on: one view over the whole window and the chrome put away (`zen.rs`). It is not kept in the layout file: a window opens out of it.
    zen: Option<zen::Zen>,
    /// In the window that holds one agent that came out of another: the window it came from, to give the agent back to and to ask for what only that window does
    /// (`agent_window.rs`). None in every other window.
    agent: Option<agent_window::Home>,
    /// The agents of this window that are in windows of their own, each with the place its tab had (`agent_window.rs`): the layout file saves them as the tabs they were.
    moved: Vec<agent_window::Seat>,
    /// What the window keeps for giving memory back: which panes it had at its last look, the ask for the allocator's free pages that a pane that went is owed, and the pages of a web view
    /// that was let go of for want of memory (`memory_notice.rs`).
    giving: memory_notice::Giving,
    /// The folders that were added from the menu of a Thread, each with the agent it was added for, until the next Thread of that agent begins (`add_folder.rs`); never saved.
    added_folders: Vec<(crate::vendors::VendorId, PathBuf)>,
    /// The drafts of Threads that are with the person's own editor (Control-G), each with the tab that runs it and the file it was given; never saved, and the file goes with the entry (`draft_edit.rs`).
    draft_edits: Vec<draft_edit::Edit>,
    /// What was read of the words that an agent started by hand in each pane was typed with, for the program that was in front when it was read, so that the process table is
    /// read once for a program and not at every save of the layout (`restore_line.rs`).
    typed_by_hand: std::cell::RefCell<HashMap<PaneId, restore_line::Read>>,
    /// The paths that were put into a pane through `Insert recent path...`, newest first, in a file of Cursio's own (in memory under test): the rows of that list that have a clock
    /// (`recent_path_list.rs`).
    inserted_paths: crate::recent_paths::chosen::Chosen,
    /// What the disk said of the paths that this window's lists of recent paths and projects were made of, for the next look when a share does not answer (`recent_paths::seen`).
    seen_notes: crate::recent_paths::seen::Notes,
    /// Whether the window can be seen and has the keyboard, as the system said and as the window's own looks found (`window_sight.rs`): what its Terminals are told of where they stand.
    sight: window_sight::WindowSight,
}

/// Where the commands that were run are: in the files of this Mac, or on the
/// computer that the shells of a window are on.
fn history_place(config: &Config, machine: Option<&str>) -> history::Place {
    match machine {
        None => history::Place::Here(config.terminal.history_file.clone()),
        Some(name) => match config.machines.iter().find(|known| known.name == name) {
            Some(known) => history::Place::There(known.clone()),
            None => history::Place::Nowhere,
        },
    }
}

/// What a machine of the config tells of its disk.
fn far_of(config: &Config, machine: Option<&str>) -> Option<Arc<Far>> {
    let name = machine?;
    config.machines.iter().find(|known| known.name == name).map(Far::new)
}

// ---- drawing -------------------------------------------------------------

pub(crate) fn glyph(path: &'static str, size: f32, color: Hsla) -> gpui_kit::Svg {
    svg().path(path).size(px(size)).flex_none().text_color(color)
}

/// What a pane is told by when no picture was chosen for it: the logo of the
/// program in it, when that is one that is known, else its letters (one, when
/// discs lie over one another), and the prompt for a pane that is no agent.
fn own_face(agent: Option<&rail::Agent>, one_letter: bool) -> widgets::Face {
    match agent {
        Some(agent) => match agent.logo() {
            Some(path) => widgets::Face::Logo(path),
            None if one_letter => widgets::Face::Initials(rail::letters(&agent.monogram(), 1).to_string()),
            None => widgets::Face::Initials(agent.monogram()),
        },
        None => widgets::Face::Glyph(assets::PROMPT),
    }
}

pub(crate) use crate::widgets::round_button;

impl Workspace {
    /// Updates the platform window title (`Cursio · <project> · <tab>`) when the project or active tab changes.
    fn sync_window_title(&mut self, window: &mut Window, cx: &gpui_kit::App) {
        if !self.in_front {
            return;
        }
        let project = self
            .tab_root_at(self.active)
            .map(|root| self.folder_label(&root))
            .or_else(|| {
                let name = self.sessions_project_name("");
                (!name.is_empty() && name != projects::NO_PROJECT).then_some(name)
            });
        let tab = (!self.tabs.is_empty()).then(|| self.tab_label(self.active, cx).0);
        let title = window_title(project.as_deref(), tab.as_deref());
        if title != self.last_window_title {
            window.set_window_title(&title);
            self.last_window_title = title;
        }
    }

    /// The menu of a pane: what the right button brings up in it.
    fn render_pane_menu(&self, menu: &PaneMenu, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let this = cx.entity();
        let away: widgets::MenuDismiss = Rc::new(move |window, cx| {
            this.update(cx, |this, cx| this.close_pane_menu(window, cx));
        });
        popover_kit::layer("pane-menu", &menu.popup, menu.at, away)
    }

    /// The menu of a file or a folder of the files.
    fn render_files_menu(&self, menu: &FilesMenu, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let this = cx.entity();
        let away: widgets::MenuDismiss = Rc::new(move |window, cx| {
            this.update(cx, |this, cx| this.close_files_menu(window, cx));
        });
        popover_kit::layer("files-menu", &menu.popup, menu.at, away)
    }

    /// The list of agents that something is to be sent to one of: each with its
    /// disc, its name, and where it is, with the first lit for the keyboard.
    fn render_pick(&self, pick: &AgentPick, window_size: (f32, f32), cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let height = widgets::menu_height(pick.choices.len(), 0) + 26.0 + crate::design::keys_line::HEIGHT;
        let mut rows: Vec<gpui_kit::AnyElement> = vec![div()
            .px(px(10.0))
            .pt(px(4.0))
            .pb(px(6.0))
            .text_size(px(11.0))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .text_color(theme.text_faint)
            .child(pick.send.question())
            .into_any_element()];
        for (ix, choice) in pick.choices.iter().enumerate() {
            let ring = match choice.look {
                rail::Look::Working => Some(theme.working()),
                rail::Look::Waiting => Some(theme.waiting),
                rail::Look::Error => Some(theme.danger),
                _ => None,
            };
            let hint = match (&choice.place, ix < 9) {
                (Some(place), true) => format!("{place}  \u{b7}  {}", ix + 1),
                (Some(place), false) => place.clone(),
                (None, true) => (ix + 1).to_string(),
                (None, false) => String::new(),
            };
            rows.push(
                probe::named(
                    widgets::menu_row(
                        ("pick-item", ix),
                        choice.name.clone(),
                        Some(hint.into()),
                        Some(widgets::disc(20.0, choice.tint, choice.face.clone(), ring, theme).into_any_element()),
                        true,
                        pick.cursor == ix,
                        theme,
                    )
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.pick_do(ix, window, cx);
                    })),
                    move || format!("pick-{ix}"),
                )
                .into_any_element(),
            );
        }
        let this = cx.entity();
        let dismiss: widgets::MenuDismiss = Rc::new({
            let this = this.clone();
            move |window, cx| this.update(cx, |this, cx| this.close_pick(window, cx))
        });
        let keys: widgets::MenuKeys =
            Rc::new(move |event, window, cx| this.update(cx, |this, cx| this.pick_key(event, window, cx)));
        // The keys that work in the list stand at its foot, as they do under the completions and the offers (`design::keys_line`).
        let foot = probe::named(
            crate::design::keys_line::foot(&theme, crate::design::Tone::Floating, |line| {
                line.child(gpui_kit::SharedString::from(crate::design::keys_line::words(crate::design::keys_line::PICK)))
            }),
            || "pick-keys".to_string(),
        )
        .into_any_element();
        // The question is the first row, so the choice that the keys are on is one further.
        popover_kit::overlay_lit("pick", &self.pick_focus, pick.at, window_size, 280.0, height, rows, Some(foot), Some(keys), Some(pick.cursor + 1), dismiss, theme)
    }

    /// A divider: the pill in the middle of its gap and the place that takes hold of it (`pane_divider::hit_rect`: the gap and a little of each pane beside it). It lies UNDER
    /// the panes, so a scrollbar, a button of a pane's head or a card that a pane draws over its edge takes its own press first, and the divider has the rest.
    fn render_divider(
        &self,
        index: usize,
        divider: &Divider,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let theme = self.theme;
        let rect = pane_divider::hit_rect(divider.rect, divider.axis, self.divider_reach(divider.axis));
        let group = SharedString::from(format!("divider-{index}"));
        let axis = divider.axis;
        let path = divider.path.clone();
        let parent = divider.parent;
        let handle = div()
            .shaped(crate::design::Form::Round)
            .bg(gpui_kit::transparent_black())
            .group_hover(group.clone(), |style| style.bg(theme.text_faint));
        let handle = match axis {
            Axis::Columns => handle.w(px(3.0)).h(px(44.0)),
            Axis::Rows => handle.h(px(3.0)).w(px(44.0)),
        };
        div()
            .id(("divider", index))
            .group(group)
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .flex()
            .items_center()
            .justify_center()
            .when(axis == Axis::Columns, |this| this.cursor_col_resize())
            .when(axis == Axis::Rows, |this| this.cursor_row_resize())
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    this.divider_mouse_down(path.clone(), axis, parent, event.click_count, cx);
                }),
            )
            .child(handle)
    }

    /// The place that takes hold of every divider that meets at a point (`Layout::junctions`): a square of `pane_divider::HIT` points about the middle of the crossing, with the cursor of
    /// a frame's corner. It lies over the dividers' own places and under the panes as they do, so a press in it is the point's and does not reach the dividers, and a press along a divider
    /// away from it is that divider's alone.
    fn render_junction(&self, index: usize, junction: &Junction, dividers: &[Divider], cx: &mut Context<Self>) -> impl IntoElement {
        let rect = pane_divider::junction_rect(junction.at);
        let held: Vec<Held> = junction.dividers.iter().filter_map(|at| dividers.get(*at)).map(|divider| Held::new(divider.path.clone(), divider.axis, divider.parent)).collect();
        div()
            .id(("junction", index))
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.w))
            .h(px(rect.h))
            .cursor_crosshair()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.junction_mouse_down(held.clone(), event.click_count, cx);
                }),
            )
    }
}

/// A press on a free part of the bar that takes the window: the system moves it, and a double press does what a double press on a title bar does. On Windows both calls do
/// nothing (the window has no title bar of the system's, and the move is the system's own once the hit test says `HTCAPTION`): a free part asks `caption::drags_the_window`,
/// which says what it is for there and uses this press elsewhere.
pub(crate) fn drag_window(event: &MouseDownEvent, window: &mut Window, _: &mut gpui_kit::App) {
    if event.click_count >= 2 {
        window.titlebar_double_click();
    } else {
        window.start_window_move();
    }
}

impl Workspace {
    /// The light over the window's very top edge (`Theme::window_rim`, fix414), or nothing: ONE gradient of white, 3 points tall in a dark look and a line of 1 in a light one, the
    /// brightest at the edge. The window lays it first, over its ground and before everything else, so the cards, the bar and the bar's words are all over it. It is the window's own
    /// edge and is not scaled with the interface's zoom. A window that has none (Classic, Windows, Reduce transparency) forgets the probe name, so a script never finds one that is gone.
    fn window_rim(&self) -> Option<gpui_kit::Div> {
        let Some(rim) = self.theme.window_rim() else {
            probe::forget_exact("window-rim");
            return None;
        };
        let [top, foot] = rim.ends().map(|alpha| crate::design::fade(gpui_kit::white(), alpha));
        let light = gpui_kit::linear_gradient(180.0, gpui_kit::linear_color_stop(top, 0.0), gpui_kit::linear_color_stop(foot, 1.0));
        Some(probe::named(div().absolute().top_0().left_0().right_0().h(gpui_kit::px(rim.reach)).bg(light), || "window-rim".to_string()))
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::frame_log::count("workspace");
        // The rows of the list say, as they are drawn, which of them have a card to stand beside it (`beside_card.rs`).
        self.sidebar.beside.begin_frame();
        // The rows that the frame before did not draw are forgotten by the list's flashes: a row that comes into sight is seen for the first time (`tab_flash.rs`).
        self.sidebar.flashes.next_frame();
        // The boxes that go sideways by themselves say, as they are built, where the swipe of the list must leave the fingers to them (`sideways.rs`).
        crate::sideways::begin_frame(window);
        // How the panes, the line round the pane in front and the list of tabs move is this window's word (`animation_style`), said before anything of them is laid out.
        crate::design::springs::set_style(self.config.animation_style);
        self.note_full_screen(window, cx);
        self.note_view_ticks(cx);
        // The last tab closed leaves the window as it is, with nothing to start from but one button (`empty_window.rs`).
        if self.is_empty_window() {
            // It has no view to keep: Zen mode ends with the last tab.
            self.zen = None;
            // It has no panes to make a row of: the window's buttons go back to the middle of its bar (`one_row.rs`).
            self.note_one_row(false, false, &[], 0.0, window);
            return self.render_empty(window, cx);
        }
        crate::start_log::once_with("tabs_drawn", self.tabs.len());
        // In Zen mode the tab in front shows the one pane that has the keyboard, decided before anything is laid out (`zen.rs`).
        self.zen_hold();
        // The tab in front is always in the strip: a tab that came to the front from another project (a notification, the palette, the Board, a hook) takes the strip's scope
        // to its project, and a scope that has no tab left is every project again (`strip_scope.rs`). Before the strip's room is asked, which reads what the scope leaves.
        self.settle_scope(cx);
        // The list that a plugin gives is asked for the picture that the window has now, once for each change of it and never for each frame (`plugin_list.rs`).
        self.plugin_lists_follow(window, cx);
        // The tabs of a Manager's helpers that are quiet stand behind one chip after its tab: which they are is worked out once for the frame, before anything asks what the strip shows.
        self.refresh_strip_nests(window, cx);
        // The strip of tabs is laid out by the room the last frame found for it, and
        // that room changes with what is laid out (the button that lists the tabs
        // is there or not, and its number is wider): when it did, once more.
        let seen = (
            self.strip_room() + self.strip_pass.wobble_now(),
            self.strip_items().len(),
            self.tab_scroll.max_offset().x > px(tabs::rest::SCROLLS),
        );
        if (seen.0 - self.strip_seen.0).abs() > 0.5 || seen.1 != self.strip_seen.1 || seen.2 != self.strip_seen.2 {
            self.strip_seen = seen;
            self.strip_settling = true;
            // A layout that undoes itself never agrees with its room: after a few asks in a row the strip stays as it is laid.
            if self.strip_pass.may_ask_again(seen) {
                cx.spawn(async move |this, cx| {
                    let _ = this.update(cx, |_, cx| cx.notify());
                })
                .detach();
            }
        } else if self.strip_settling {
            // What is laid out and the room agree now: the strip is put on a whole tab,
            // and the one in front is in view. The edge of the tab is read from where the chips stand (`strip_rest.rs`): a step of one cell from the strip's start is
            // not where they stand once a Manager's chip is among them, and it was a step in design points taken from a scroll in the window's own.
            self.strip_pass.settled();
            self.strip_settling = false;
            self.rest_strip();
            self.scroll_to_tab(self.active);
        } else {
            self.strip_pass.settled();
        }
        // The tab in front is where the keyboard is: its project is not folded away, however it came to be in front. That is the strip's rule: it
        // has one chip for the tabs of a folded project and no place for the one in front. The list of tabs keeps the tab in front listed under a
        // folded heading (`sidebar::folded`), so a fold that was pressed there stays (`build130_tab_list_one_list`, group 5).
        if !self.vertical()
            && let Some(root) = self.tab_root_at(self.active)
            && self.folded.remove(&root)
        {
            self.touch(cx);
        }
        // The tab being named may have gone away since.
        if self
            .renaming
            .as_ref()
            .is_some_and(|renaming| renaming.section.is_none() && !self.tabs.iter().any(|tab| tab.id == renaming.tab))
        {
            self.renaming = None;
        }
        // Clicking anywhere else takes the keyboard from the name, and that
        // ends the renaming. (Asked here rather than of a focus event, which
        // a window that is not the active one is not sent.)
        if self
            .renaming
            .as_ref()
            .is_some_and(|renaming| !renaming.field.read(cx).focus.is_focused(window))
        {
            self.finish_rename(true, false, window, cx);
        }
        // The same for the name of a session that is being typed in the Sessions panel.
        self.naming_left(window, cx);
        // The same for the name of a pane that is being typed in its card (`pane_names.rs`).
        self.tend_pane_naming(window, cx);
        self.session_tend(window, cx);
        // The field of the foot's filter, and where its pill is going (`foot_filter.rs`).
        self.foot_tend(window, cx);
        // The pane being marked may have gone away since.
        if self.mark_menu.as_ref().is_some_and(|menu| !self.panes.contains_key(&menu.pane)) {
            self.mark_menu = None;
        }
        // The keyboard does not stay in a menu that is not there any more.
        if self.mark_menu.is_none() && self.mark_focus.is_focused(window) {
            self.focus_current(window, cx);
        }
        if self.files_menu.is_none() && self.files_menu_focus.as_ref().is_some_and(|focus| focus.is_focused(window)) {
            self.focus_current(window, cx);
        }
        // The pane that was asked of may have gone away since.
        if self.pane_menu.as_ref().is_some_and(|menu| !self.panes.contains_key(&menu.pane)) {
            self.pane_menu = None;
        }
        if self.pane_menu.is_none() && self.pane_menu_focus.as_ref().is_some_and(|focus| focus.is_focused(window)) {
            self.focus_current(window, cx);
        }
        // The agents that were to be picked from may have gone away since.
        if let Some(pick) = self.pick.as_mut() {
            pick.choices.retain(|choice| self.panes.contains_key(&choice.pane));
            pick.cursor = pick.cursor.min(pick.choices.len().saturating_sub(1));
            if pick.choices.is_empty() {
                self.pick = None;
            }
        }
        if self.pick.is_none() && self.pick_focus.is_focused(window) {
            self.focus_current(window, cx);
        }
        // The agents of the switcher may have gone away since it opened: its rows are the ones that are still panes, and the keyboard comes back when the list is gone.
        if let Some(open) = self.recent.as_mut() {
            open.rows.retain(|row| self.panes.contains_key(&row.who.pane));
            open.at = open.at.min(open.rows.len().saturating_sub(1));
        }
        if self.recent.is_none() && self.recent_focus.is_focused(window) {
            self.focus_current(window, cx);
        }
        if !self.change_is_in_panel(window) && !self.file_is_in_panel(window) && self.peek_focus.contains_focused(window, cx) {
            self.focus_current(window, cx);
        }
        self.card_keep_keyboard(window, cx);
        self.panels_keep_keyboard(window, cx);
        self.keys_kept(window, cx);
        self.focus_areas_tend(window, cx);
        self.ship_keep(window, cx);
        // The chrome is laid out in design points: what the window says is divided by the scale, and `px` multiplies it back.
        crate::scale::apply(window);
        let viewport = crate::scale::viewport(window);
        self.overview_settle((f32::from(viewport.width), f32::from(viewport.height)), window, cx);
        self.keep_panes_told_of_the_board(cx);
        // The lines of the files that were there are not, perhaps.
        probe::forget_named("file-");
        probe::forget_named("files-");
        probe::forget_named("card-");
        probe::forget_named("browser-");
        probe::forget_named("session-");
        probe::forget_named("sessions-");
        probe::forget_named("change-");
        probe::forget_named("peek-");
        probe::forget_named("changes-diff");
        probe::forget_named("preview-");
        probe::forget_named("review-");
        probe::forget_named("ship-");
        probe::forget_named("pane-menu-");
        probe::forget_named("pane-plugin-");
        probe::forget_named("handoff-door");
        probe::forget_named("pick-");
        probe::forget_named("overview-");
        probe::forget_named("pane-branch-");
        probe::forget_named("pane-split-");
        probe::forget_named("pane-zoom");
        probe::forget_named("pane-move-");
        probe::forget_named("pane-drag-");
        probe::forget_named("drop-");
        probe::forget_named("park-");
        // The empty window's and the gap in the strip are there for a while only.
        probe::forget_named("empty-");
        probe::forget_exact("tab-gap");
        probe::forget_named("focus-ring-");
        probe::forget_named("projects-");
        probe::forget_named("tabs-");
        probe::forget_named("tab-fold");
        probe::forget_named("side-");
        probe::forget_named("sidebar");
        probe::forget_named("tab-menu-");
        probe::forget_named("schedules-pop-");
        update_notice::forget_names();
        notices_list::forget_names();
        if self.task.is_none() {
            probe::forget_named("task-");
        }
        probe::forget_tabs();
        self.keep_sidebar_menu(window, cx);
        self.keep_ages(window, cx);
        self.follow_files(cx);
        // The person's own pages in the Browser are made, kept and let go of here, before the frame is built (`browser_view/native_pane.rs`).
        self.native_follow(window, cx);
        self.follow_projects(cx);
        // What GitHub and git say of the branch of each folder that a Thread is shown in (the chip over the field).
        self.branch_follow(window, cx);
        // Whether the window can be seen, for the update that goes by itself (`install_updates`).
        self.update_sight(window, cx);
        self.sync_window_title(window, cx);
        // The sidebar, when the tabs are in it, takes the left or the right of the window from top to bottom (`tabs_side`): `edges` says how much at each,
        // and everything beside it is laid out from them (`tabs_side::room`). `left` is what is taken at the left, which is the whole list at the left.
        let edges = self.list_edges(f32::from(viewport.width));
        let left = edges.left;
        // A list that hides is not in the layout (`edges` are 0); its drawer, when it is up, lies over the panes (`sidebar_hide.rs`).
        let drawer = self.hide_frame(window, cx);
        // The strip of the horizontal tabs that hides is looked at the same way: how far out it is, when it hides (`strip_hide.rs`).
        self.strip_frame(window, cx);
        // The top buttons that come only under the pointer while the list is away (`chrome_pill.rs`): decided before the one row is, which asks whether it has a corner.
        let chrome = self.chrome_frame(window, cx);
        // The files and the changes take the right of what is left (beside the sidebar when it is at the right: from the window's edge, the list, then the panel), and the panes what is
        // left: a panel that is open and has no room is not drawn (see `fit_docks`). The sessions have no panel: where they are shown is `sessions_door`.
        // A width in points that a layout from before the share kept is a share of this room from now on.
        self.settle_made_width(f32::from(viewport.width));
        let files_width = self.files_dock(f32::from(viewport.width));
        self.files.drawn.set(files_width);
        // What a file or a change in the panel was drawn as is told again by the panel's own render, when it is drawn.
        self.files.read_seen.set(None);
        self.files.change_seen.set(None);
        self.files.pop.door.set(self.sessions_door(f32::from(viewport.width)));
        // With the list at the right the files and the changes stand at the LEFT of the panes, so that each edge of the window has one sidebar (`tabs_side::FilesAt`).
        let files_at = self.files_edge(f32::from(viewport.width));
        self.files.at.set(files_at);
        let bar_h = self.bar_height();
        // A list that is put away leaves one row: the bar is not drawn and the cards (the panes and the panels beside them) begin the gutter of 8 below the window's top edge, as they
        // keep it at the other three, so the heads of the panes are the row (`one_row.rs`).
        let one_row = self.one_row(f32::from(viewport.width));
        // The whole bar at the window's foot (`strip_at = "bottom"`, `strip_bottom.rs`) leaves the top the same one row: the cards begin at the gutter and the head of the first pane wears the room of the window's buttons.
        let at_foot = self.bar_at_foot();
        let top = self.cards_top(f32::from(viewport.width));
        // The ground the cards leave: the one gutter of 8 all round and between the cards, none beside a list, in a window of a Mac in either style; the rim of a ground in a window of
        // Windows (`one_surface.rs`).
        let margins = self.margins(f32::from(viewport.width));
        // The bar at the window's foot takes its row off the height that the cards have (`strip_bottom.rs`).
        let cards = tabs_side::room((f32::from(viewport.width), self.cards_height(f32::from(viewport.height))), edges, top, files_width, margins, files_at);
        // A panel that went to the other edge since the frame before glides across (`files_panel::Crossing`); the panes are laid out where they end.
        self.follow_files_edge(cards.files.map(|rect| (rect.x, files_at)), cx);
        // A list that came or went since the frame before: the left edge of the panes goes from where it was to where it ends, on the list's one curve, and their right edge stays, so each card is laid
        // at the room it has in THIS frame (`folding_area`) and nothing in it is made at the width of the end and drawn shifted. What the move ends at is told to it first (`follow_sidebar`), with how wide
        // the window is: where it changed size in this frame the move keeps the layer that is drawn shifted.
        self.sidebar.window_now = f32::from(viewport.width);
        self.follow_sidebar(edges.list(), cards.panes.x, cx);
        let area = self.folding_area(cards.panes);
        self.surface.set(one_surface::Surface { panes: area, margins });
        self.know_panes_for_autobalance();
        self.finish_seen(window);
        if self.sync_focus(window, cx) {
            self.touch(cx);
        }
        // The pane that has the keyboard now goes to the front of the panes that had it (`pane_trail.rs`).
        self.note_trail();
        self.note_diary_seat(window, cx);
        self.tell_window_control(window, cx);
        self.report_attention(cx);
        // A zoomed pane has all the room; the others are not drawn, and go on running behind it.
        // A tab with less room across than a float can have (`float::model::NARROW`) takes its floats into the split for as long as it is that
        // narrow: they come back to their corners when it grows. The tree they are docked in is made for this layout only.
        let docked = cards.panes.w < float::model::NARROW && self.float.drawn(self.tabs[self.active].id).next().is_some();
        self.layout = if docked {
            self.float.docked_tree(&self.tabs[self.active], area).layout_zoomed(area, pane_gap(), self.tabs[self.active].zoomed)
        } else {
            self.tabs[self.active].root.layout_zoomed(area, pane_gap(), self.tabs[self.active].zoomed)
        };
        // Where the panes stand and whether the pill is up, for the rule that a pointer which did not move brings no head (`heads_still.rs`).
        let sight = self.heads_sight();
        self.heads_still.frame(sight);
        // What the row is, told to the heads and the panel that are drawn below: which card wears the window's corner, and which heads take the window by.
        self.note_one_row(one_row, at_foot, &self.layout.panes, top, window);
        // In a window of a Mac, in either style, the heads stay in their cards and the bar's buttons stand over the right end of the head of the card at the window's right edge: the
        // pane, or Files and Changes (`HeadRow::over`). In a window of Windows, with the list at the left, the heads of the panes at the top stand in the bar's row and the cards
        // begin under it (`head_row.rs`): one row, not two.
        let over = self.bar_goes_over_the_heads(f32::from(viewport.width));
        self.note_head_row(!one_row && self.heads_in_the_bar(f32::from(viewport.width)), over, &self.layout.panes, cards.files, top);
        // The rows that the tips of the bar's buttons and of the heads' tools stand clear of, on the panes' side (`opens_from.rs`).
        self.note_bar_rows(window);
        // A tab that went by a way that does not know of the choice (parked, moved into another tab) is let go of, and so is a row that the Sessions list does not show now.
        self.forget_gone_chosen();
        self.forget_gone_rows(cx);
        // Where the plate of a pane that landed on the strip is in this frame, before the strip is drawn (`strip_landing.rs`).
        self.landing_frame(window);
        // A header that was carried is let go of when the drag is over, whichever way it ended.
        if !cx.has_active_drag() {
            self.put_down_pane();
            self.end_tab_gap();
            self.spring.stop();
            self.tear_flag.set(false);
        }
        let focused = self.tabs[self.active].focused;
        let layout = self.layout.clone();
        self.look_at_the_panes(focused, window, cx);
        // From here the frame is built and nothing of what the roster reads is changed by it: the panes are asked for the roster once (`roster_frame.rs`), and the scope ends with this draw.
        let _roster = self.roster.open();
        // The cards that a Thread docks over its field are laid after the tree, over everything plain; while a picture, the question about a task or the sheet or the card of an assistant is over the
        // panes they stand in their place, under it (`chat_ui::sheet_over_cards`): a press that is meant for the sheet must not be a press on a card that waits for a yes.
        crate::chat_ui::sheet_over_cards(
            crate::chat_ui::SheetOf::Window,
            self.viewer.is_some()
                || self.picture_gallery.is_some()
                || self.task.is_some()
                || self.assistants.sheet.is_some()
                || self.assistants.persona.is_some()
                || self.assistants.allow.is_some()
                || self.assistants.notes.card.is_some()
                || self.assistants.handing.is_some()
                || self.reply.is_some(),
        );

        // A tray of a stack in the strip that is open has to be drawn again in this frame to stay (`tab_tray.rs`).
        self.stack_tray.borrow_mut().frame_begins();
        // Files that were carried are not once the drag is over, and a tray that they opened goes with them.
        self.stack_tray.borrow_mut().drag_ends(cx.has_active_drag());
        let mut root = div()
            .size_full()
            .relative()
            // The window has ONE ground, the sidebar's own tone (`Theme::window_ground`), under the bar, the list, the rim round the cards and the gaps between them: the list
            // paints nothing of its own (`side_column`), it IS the ground, so the rim is the list's colour and the one line between them is the card's own. On the Glass it is
            // the sidebar's fill, and a card lies on it, so over the glass a dark card is about 96 per cent solid where it was 84, a light one about 89 where it was 72. In
            // Classic it is the same tone, solid: nothing used to be laid there, the system's glass showed in the list, the bar and the gaps, a grey as light as the desktop
            // round a card that is darker (`fix314`). The Classic look of a window of Windows has its own ground, which `caption` lays under this one, and it is left to that; its Glass lays this
            // one as a Mac's does (build324), over the acrylic, and `caption` lays nothing under it. While the Board is open on the Glass
            // this is the Board's own solid ground (`header_ground`), so the header that stands above the Board is not see-through over a Board that is not (`fix441`).
            .when(!crate::caption::windows_window() || self.theme.glass, |root| root.bg(self.header_ground()))
            .key_context(self.root_context())
            // A pane that is carried: the zone of the pane that the pointer is over says the box that shows where it would land.
            .on_drag_move::<DraggedPane>(cx.listener(|this, event: &gpui_kit::DragMoveEvent<DraggedPane>, window, cx| {
                // A pane in the hand is in a closed hand wherever the pointer is (Rex Beta's); the head that took it up wears an open one at rest and gave the carry that.
                if cx.active_drag_cursor_style() != Some(gpui_kit::CursorStyle::ClosedHand) {
                    cx.set_active_drag_cursor_style(gpui_kit::CursorStyle::ClosedHand, window);
                }
                this.carry_over(event.event.position, cx);
                // Over the strip or the list the pane's tab has a place, which they show (`pane_place.rs`).
                this.pane_over_rows(event.event.position, window, cx);
            }))
            // A row of an earlier session that is carried: the pane that the pointer is over shows the box that says what a drop does.
            .on_drag_move::<card::DraggedSession>(cx.listener(|this, event: &gpui_kit::DragMoveEvent<card::DraggedSession>, _, cx| {
                this.session_over(event.event.position, cx);
            }))
            // A tab that is carried far from its row is torn out into a window of its own where nothing takes it (`tab_tear.rs`): the picture says it while it is carried, and a drop that no place took, or a
            // release outside the window, makes the window.
            .on_drag_move::<DraggedTab>(cx.listener(|this, event: &gpui_kit::DragMoveEvent<DraggedTab>, window, cx| {
                let id = event.drag(cx).id;
                this.tear_aim(id, event.event.position, window, cx);
            }))
            .on_drop(cx.listener(|this, carried: &DraggedTab, window, cx| this.tear_drop(carried, window, cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, event: &gpui_kit::MouseUpEvent, window, cx| this.tear_release(event, window, cx)))
            // The side buttons of a mouse go back and forward through the places the person was in, as `⌥⌘[` and `⌥⌘]` do (`nav_history.rs`). What has a use of its own for them under the
            // pointer (the page of a Browser pane) takes the press first and stops it, so that one press is one step.
            .on_mouse_down(MouseButton::Navigate(gpui_kit::NavigationDirection::Back), cx.listener(|this, _: &gpui_kit::MouseDownEvent, window, cx| this.nav_go(false, window, cx)))
            .on_mouse_down(MouseButton::Navigate(gpui_kit::NavigationDirection::Forward), cx.listener(|this, _: &gpui_kit::MouseDownEvent, window, cx| this.nav_go(true, window, cx)))
            // Every press of a mouse button in the window is heard by a child that draws nothing: the update that goes by itself waits until the person has left the keys and the mouse alone for a few minutes (`update_window::hear_the_clicks`).
            .child(update_window::hear_the_clicks())
            // The first listener of the window, for the keys that are held down and let go of: a held Escape goes no further than here, and the table that tells a held key from a second press is kept
            // (`key_repeat.rs`). It is called also when an interceptor has taken the press.
            .capture_key_down(|event, window, cx| {
                // A key that goes down anew is no pane's until a pane hears it, whatever is written down of an earlier press of the key (`view/taken_presses.rs`).
                crate::view::press_arrived(event);
                crate::key_repeat::heard(event, window, cx)
            })
            .capture_key_up(|event, window, _| crate::key_repeat::released(window, &event.keystroke))
            // A key that a pane's program saw pressed, let go of after the keyboard left the pane, is let go of to that pane and to no other (`view/taken_presses.rs`).
            .capture_key_up(|event, window, cx| crate::view::hand_over_release(&event.keystroke, window, cx))
            // A key typed while a float is over the pane that has the keyboard: the float turns see-through over where the person types.
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| {
                this.float_key(cx);
                // The ring that F6 drew says where the keyboard went; a key typed there takes it away.
                this.focus_ring_key(event, cx);
            }))
            // Escape lets the chosen tabs go (`tab_select.rs`) and is used up by it, unless something over the window has the first one.
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.chosen_key(event, window, cx)))
            // Cmd held for a moment shows the numbers of the tabs (`tab_numbers.rs`); the root hears it wherever the keyboard is in the window.
            .on_modifiers_changed(cx.listener(Self::on_tab_numbers_modifiers))
            .on_modifiers_changed(cx.listener(Self::on_recent_agents_modifiers))
            // The key that held the list of the recently used tabs open is let go of: the tab that is lit comes to the front (`recent_tabs.rs`).
            .on_modifiers_changed(cx.listener(Self::on_recent_tabs_modifiers))
            // Escape puts the drawer of a hidden list away, and is not sent on to the program of the pane when it did (`sidebar_hide.rs`).
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.hide_key(event, window, cx)))
            // The same for the strip that hides (`strip_hide.rs`).
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, _, cx| this.strip_key(event, cx)))
            // The second of two Escapes leaves Zen mode, and goes no further; the first is the pane's own (`zen.rs`).
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, _, _| this.zen_key(event)))
            // Alt with a key that is a dead key on a PC's layout is a chord and no accent: the window runs it where the keyboard is in a place for text, which GPUI would give the press to (`keymap/alt_text.rs`).
            .capture_key_down(crate::keymap::alt_text::heard)
            .on_action(cx.listener(Self::on_new_tab))
            .on_action(cx.listener(Self::on_new_terminal))
            .on_action(cx.listener(|this, action: &RunKeyScript, window, cx| this.run_key_script(action.0, window, cx)))
            .on_action(cx.listener(|this, action: &RunKeyCommands, window, cx| this.run_key_commands(action.0, window, cx)))
            .on_action(cx.listener(Self::on_run_command))
            .on_action(cx.listener(Self::on_close_tab))
            .on_action(cx.listener(Self::on_rename_tab))
            .on_action(cx.listener(Self::on_hard_reload))
            .on_action(cx.listener(Self::on_close_pane))
            .on_action(cx.listener(Self::on_split_right))
            .on_action(cx.listener(Self::on_split_down))
            .on_action(cx.listener(Self::on_split_best_fit))
            .on_action(cx.listener(Self::on_split_left))
            .on_action(cx.listener(Self::on_go_to_recent_pane))
            .on_action(cx.listener(Self::on_go_to_recent_pane_in_tab))
            .on_action(cx.listener(Self::on_focus_back_in_tab))
            .on_action(cx.listener(Self::on_focus_back_in_window))
            .on_action(cx.listener(Self::on_split_up))
            .on_action(cx.listener(Self::on_next_attention))
            .on_action(cx.listener(Self::on_next_agent))
            .on_action(cx.listener(Self::on_previous_agent))
            .on_action(cx.listener(Self::on_next_tab))
            .on_action(cx.listener(Self::on_previous_tab))
            .on_action(cx.listener(Self::on_open_recent_agents))
            .on_action(cx.listener(Self::on_open_least_recent_agents))
            .on_action(cx.listener(Self::on_show_all_tabs))
            .on_action(cx.listener(Self::on_toggle_activity_filter))
            .on_action(cx.listener(Self::on_select_tab))
            .on_action(cx.listener(Self::on_next_pane))
            .on_action(cx.listener(Self::on_previous_pane))
            .on_action(cx.listener(|this, _: &FocusPaneLeft, window, cx| {
                if !this.page_walks(PaneStep::Left, window, cx) {
                    this.move_focus(Direction::Left, window, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &FocusPaneRight, window, cx| {
                if !this.page_walks(PaneStep::Right, window, cx) {
                    this.move_focus(Direction::Right, window, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &FocusPaneUp, window, cx| {
                this.move_focus(Direction::Up, window, cx)
            }))
            .on_action(cx.listener(|this, _: &FocusPaneDown, window, cx| {
                this.move_focus(Direction::Down, window, cx)
            }))
            .on_action(cx.listener(Self::on_equalize))
            .on_action(cx.listener(|this, _: &ParkPane, window, cx| this.park_focused(window, cx)))
            .on_action(cx.listener(|this, _: &PopOutPane, window, cx| this.toggle_float_focused(window, cx)))
            .on_action(cx.listener(|this, _: &SwitchForm, window, cx| this.switch_form_focused(window, cx)))
            .on_action(cx.listener(|this, _: &ParkedPanes, window, cx| this.toggle_hand(window, cx)))
            .on_action(cx.listener(|this, _: &MoveTabLeft, _, cx| this.move_front_tab(-1, cx)))
            .on_action(cx.listener(|this, _: &MoveTabRight, _, cx| this.move_front_tab(1, cx)))
            .on_action(cx.listener(|this, _: &MoveTabUp, window, cx| this.move_front_row(-1, window, cx)))
            .on_action(cx.listener(|this, _: &MoveTabDown, window, cx| this.move_front_row(1, window, cx)))
            .on_action(cx.listener(|this, _: &ResizePaneLeft, _, cx| this.resize_by_key(Direction::Left, cx)))
            .on_action(cx.listener(|this, _: &ResizePaneRight, _, cx| this.resize_by_key(Direction::Right, cx)))
            .on_action(cx.listener(|this, _: &ResizePaneUp, _, cx| this.resize_by_key(Direction::Up, cx)))
            .on_action(cx.listener(|this, _: &ResizePaneDown, _, cx| this.resize_by_key(Direction::Down, cx)))
            .on_action(cx.listener(|this, _: &MovePaneLeft, window, cx| this.move_by_key(Direction::Left, window, cx)))
            .on_action(cx.listener(|this, _: &MovePaneRight, window, cx| this.move_by_key(Direction::Right, window, cx)))
            .on_action(cx.listener(|this, _: &MovePaneUp, window, cx| this.move_by_key(Direction::Up, window, cx)))
            .on_action(cx.listener(|this, _: &MovePaneDown, window, cx| this.move_by_key(Direction::Down, window, cx)))
            .on_action(cx.listener(|this, _: &ZenMode, window, cx| this.toggle_zen(window, cx)))
            .on_action(cx.listener(Self::on_zoom_pane))
            .on_action(cx.listener(Self::on_toggle_appearance))
            .on_action(cx.listener(Self::on_bigger))
            .on_action(cx.listener(Self::on_smaller))
            .on_action(cx.listener(Self::on_reset_size))
            .on_action(cx.listener(Self::on_zoom_interface_in))
            .on_action(cx.listener(Self::on_zoom_interface_out))
            .on_action(cx.listener(Self::on_zoom_interface_reset))
            .on_action(cx.listener(Self::on_minimize))
            .on_action(cx.listener(Self::on_zoom))
            .on_action(cx.listener(Self::on_toggle_full_screen))
            .on_action(cx.listener(Self::on_quick_look))
            .on_action(cx.listener(Self::on_open_screen_link))
            .on_action(cx.listener(Self::on_archive_session))
            .on_action(cx.listener(Self::on_install_update_when_idle))
            .on_action(cx.listener(Self::on_place_tabs))
            .on_action(cx.listener(Self::on_pick_scheme))
            .on_action(cx.listener(Self::on_style_panes))
            .on_action(cx.listener(Self::on_style_interface))
            .on_action(cx.listener(Self::on_glance_at_bar))
            .on_action(cx.listener(Self::on_glance_at_heads))
            .on_action(cx.listener(Self::on_toggle_palette))
            .on_action(cx.listener(Self::on_open_settings))
            .on_action(cx.listener(Self::on_open_welcome))
            .on_action(cx.listener(Self::on_open_customize))
            .on_action(cx.listener(Self::on_open_find))
            .on_action(cx.listener(Self::on_find_next))
            .on_action(cx.listener(Self::on_find_previous))
            .on_action(cx.listener(Self::on_open_history))
            .on_action(cx.listener(Self::on_ask_agent))
            .on_action(cx.listener(Self::on_toggle_files))
            .on_action(cx.listener(Self::on_toggle_files_fill))
            .on_action(cx.listener(Self::on_copy_thread_link))
            .on_action(cx.listener(Self::on_show_keyboard_shortcuts))
            .on_action(cx.listener(Self::on_focus_sessions))
            .on_action(cx.listener(Self::on_focus_files))
            .on_action(cx.listener(Self::on_focus_changes))
            .on_action(cx.listener(Self::on_open_branch_picker))
            .on_action(cx.listener(Self::on_go_to_line))
            .on_action(cx.listener(Self::on_next_unviewed))
            .on_action(cx.listener(Self::on_go_back))
            .on_action(cx.listener(Self::on_go_forward))
            .on_action(cx.listener(Self::on_focus_next_area))
            .on_action(cx.listener(Self::on_focus_previous_area))
            .on_action(cx.listener(Self::on_find_file))
            .on_action(cx.listener(Self::on_open_projects))
            .on_action(cx.listener(Self::on_open_tabs))
            .on_action(cx.listener(Self::on_open_sessions))
            .on_action(cx.listener(Self::on_open_notices))
            .on_action(cx.listener(Self::on_pin_tab))
            .on_action(cx.listener(Self::on_mark_as_unread))
            .on_action(cx.listener(Self::on_reopen_closed_tab))
            .on_action(cx.listener(Self::on_new_thread))
            .on_action(cx.listener(Self::on_new_thread_on_computer))
            .on_action(cx.listener(Self::on_toggle_sessions))
            .on_action(cx.listener(Self::on_toggle_tab_layout))
            .on_action(cx.listener(Self::on_toggle_tab_list))
            .on_action(cx.listener(Self::on_customize_view))
            .on_action(cx.listener(Self::on_context_menu))
            .on_action(cx.listener(Self::on_ask_on_the_side))
            .on_action(cx.listener(Self::on_insert_recent_path))
            .on_action(cx.listener(Self::on_go_to_recent_directory))
            .on_action(cx.listener(Self::on_undo_archive))
            .on_action(cx.listener(Self::on_redo_archive))
            .on_action(cx.listener(Self::on_search_in_files))
            .on_action(cx.listener(Self::on_next_search_result))
            .on_action(cx.listener(Self::on_previous_search_result))
            .on_action(cx.listener(Self::on_open_gallery))
            .on_action(cx.listener(Self::on_recent_tabs))
            .on_action(cx.listener(Self::on_recent_tabs_oldest))
            .on_action(cx.listener(Self::on_go_to_recent_tab))
            // The Edit menu's Stop the Agent is heard only while the Thread in front has something to stop: the system draws a line that nothing hears dim (`stop_door.rs`).
            .when(self.can_stop_the_agent(cx), |root| root.on_action(cx.listener(Self::on_stop_agent)))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                this.drag_divider(event, cx);
                this.drag_float(event, window, cx);
                this.drag_docks(event, f32::from(crate::scale::viewport(window).width), cx);
                this.drag_tree(event, f32::from(crate::scale::viewport(window).width), cx);
                this.drag_sidebar(event, f32::from(crate::scale::viewport(window).width), cx);
                this.browser_drag(event);
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    if this.drag.take().is_some() {
                        this.touch(cx);
                        cx.notify();
                    }
                    // The edge of the panel, and the edge of the tree inside it, are let go.
                    if std::mem::take(&mut this.files.resizing) | std::mem::take(&mut this.files.tree_resizing) {
                        this.touch(cx);
                        cx.notify();
                    }
                    this.let_go_of_sidebar_edge(cx);
                    this.let_go_of_float(cx);
                }),
            )
            // The light over the window's top edge (`window_rim`): the first thing laid on the ground, so every card and the bar are over it.
            .children(self.window_rim())
            // Over glass the bar has a fill of its own, under what is drawn in it: its colour is the cards'. A row with no bar has none. A window of a Mac has none either, in either style:
            // a row that is left over its cards (a list at the right, the tabs along the top, a narrow window) stands on the ground, as Rex's list column does.
            // Since build324 no window has it (`glass_cards` is every Glass's): it stays for the day `rex_geometry` says no.
            .when(self.theme.glass && !one_row && !at_foot && !self.glass_cards(), |root| {
                root.child(div().absolute().top_0().left(px(left)).right(px(edges.right)).h(px(bar_h)).bg(self.theme.bar))
            })
            // The ear of the swipe that puts the list of the tabs away (`sidebar_swipe.rs`): a layer that paints nothing, and none while the gesture is off.
            .children(self.swipe_ears(cx))
            // Behind the swipe's ear, so that the swipe hears each scroll first: the wheel that walks the tabs (`tabs_wheel`, b1850 B3).
            .children(self.wheel_ears(cx))
            // The ear of the pinch that zooms a pane (`pinch_zoom.rs`): a layer that paints nothing, and none while the gestures are off.
            .children(self.pinch_ears(cx))
            // The ear of the drawer (`sidebar_hide.rs`): the pointer at the list's edge, a press, the pointer leaving; none while the list does not hide.
            .children(self.hide_ears(cx))
            // The ear of the strip that hides (`strip_hide.rs`): the pointer at its edge, a press, the pointer leaving; none while the strip does not hide.
            .children(self.strip_ears(cx))
            // The gutter above the cards, where the bar that hides is not: a place to take the window by.
            .children(self.host_edge_drag(window))
            // The ear of the pill (`chrome_pill.rs`): the pointer in the strip at the top left corner, a press, the pointer leaving; none unless the buttons are asked to show on hover.
            .children(self.chrome_ears(cx))
            // The ear of the heads (`heads_still.rs`): where the pointer moves, so that a head is lit only by a move that was made.
            .child(self.heads_ear(cx));
        // The window's width follows the list's, when the switch says so (`sidebar_width.rs`).
        self.keep_work_width(edges.list(), window, cx);
        // The bar's buttons that stand OVER the heads of the cards (a window of a Mac) are laid after the cards, over them: see below.
        let mut layer: Vec<gpui_kit::AnyElement> = Vec::new();
        // The whole bar at the window's foot (`strip_at = "bottom"`): it is the last row of the window, laid in the layer after the panes, under the menus and sheets, while it does not hide; the one that hides comes
        // over the panes below.
        let mut foot: Option<gpui_kit::AnyElement> = None;
        // The bar whose tabs hide is not in the layout and not made while it is away: it comes over the panes, after them, on a scrim of its own at the top (`fullscreen_host.rs`), or alone at the foot.
        // Every other bar is the row under which the cards begin (or the row at the foot that they end over), and is laid first.
        let hosted = !one_row && !over && self.bar_is_a_host();
        let hosted_at_foot = !one_row && !over && at_foot && self.strip_hides();
        if !one_row && !over && !hosted && !hosted_at_foot {
            let bar = self.render_bar(edges, window, cx);
            if at_foot { foot = Some(bar) } else { layer.push(bar) }
        }
        // The sessions have no panel beside the panes: nothing is drawn here for them, and no pointer is on one (`hold_still`, b2855).
        self.files.card.hold.away();
        // The panel of the files and the changes: before the panes, or over them while it glides to the other edge (`render_files_layers`), or over the whole window while it fills it (`files_fill.rs`).
        let fill = self.files_fill_rect(&cards, one_row);
        self.follow_files_fill(cards.files, fill);
        let mut files_over_panes = Vec::new();
        if let Some(rect) = cards.files.filter(|_| fill.is_none()) {
            let (files, over) = self.render_files_layers(rect, window, cx);
            if over { files_over_panes = files } else { layer.extend(files) }
        }
        // The names of what a float draws are not where they were when it is gone.
        probe::forget_named("float-");
        // The dividers are laid BEFORE the panes: the place that takes hold of one is wider than its gap and reaches over the edge of each pane beside it, and what a pane draws
        // there (a scrollbar, a button of its head) is to take its own press.
        // On a sheet the seams carry their own lines and strips (`sheet_look`, drawn over the panes); on cards each divider is its gap.
        for (index, divider) in layout.dividers.iter().enumerate().filter(|_| !docked && !crate::design::sheet::on()) {
            layer.push(self.render_divider(index, divider, cx).into_any_element());
        }
        // Where dividers of the two ways meet, one place over theirs that takes them all.
        for (index, junction) in layout.junctions.iter().enumerate().filter(|_| !docked) {
            layer.push(self.render_junction(index, junction, &layout.dividers, cx).into_any_element());
        }
        layer.extend(self.render_panes(&layout.panes, focused, window, cx));
        // The line round the pane that has the keyboard, when it is not the pane's own border of the one point it always was (`focus_border`).
        layer.extend(self.render_focus_line(&layout.panes, focused));
        layer.extend(files_over_panes);
        if let Some(rect) = fill {
            layer.extend(self.render_files_fill(rect, window, cx));
        }
        // The bar's buttons over the heads of the cards: after the cards, which they stand on, and before what floats over the panes. The bar that hides comes there too, with its scrim under it.
        if (over && self.bar_over_the_heads_is_drawn(f32::from(viewport.width))) || ((hosted || hosted_at_foot) && self.strip_shown()) {
            layer.extend(self.host_scrim());
            let bar = self.render_bar(edges, window, cx);
            if at_foot { foot = Some(bar) } else { layer.push(bar) }
        } else if over {
            // The bar's buttons over the heads are not drawn while the row is away, so nothing measures where they begin: the heads have nothing to stop short of until they come.
            self.sidebar.one_row.group_left.set(f32::MAX);
        }
        if !self.strip_hides() {
            layer.extend(foot.take());
        }
        // What lies over the panes themselves, in the order it lies in: the floats, and what is drawn over them while a pane or a tab is carried. It is part of the panes' layer unless the
        // pages are the system's views (see `over_pages` below).
        let mut above: Vec<gpui_kit::AnyElement> = Vec::new();
        above.extend(self.render_floats(area, window, cx));
        // While a pane is carried: where it would land, said by one box over the panes.
        above.extend(self.drop_preview(window));
        // While a tab is carried: the panes offer to take it in (`Move into current tab`).
        self.pane_room.set(area);
        above.extend(self.render_tab_offer(area, cx));
        // The pocket that a carried pane parks in, and the pile of the parked ones, or the hand that fans them.
        above.extend(self.render_park(area, window, cx));
        // While a divider is held, the layer that keeps its cursor wherever the pointer goes (`pane_divider.rs`).
        above.extend(self.divider_shield());
        // The list that hides has its drawer over the panes. On the Glass the drawer lays no fill of its own (`drawer_fill`): what lies under its strip is cut away instead, so that the strip is the window's ground, which is
        // what the list shows (`layer_beside_drawer`). It is told here, after the panes are made, because a native page of the Browser keeps the drawer's fill and may have been made by them.
        let leaving = self.sidebar_leaving();
        let drawer = drawer.filter(|_| edges.list() <= 0.0 && leaving.is_none());
        let drawer_fill = self.drawer_fill();
        let design_size = (f32::from(viewport.width), f32::from(viewport.height));
        // A float is a card over a pane, so where a pane shows a page of the system's own it is drawn with the window's own layer, over the page, and not with the panes, which the page covers
        // (a float over a Browser tile was out of sight and out of reach). A drawer that lays no fill cuts away what lies under it from the panes' layer only, so while one is up the floats stay
        // in it: such a drawer is one that no page is drawn under (`drawer_fill_of`), so nothing covers them there.
        let over_pages = self.native_layered() && !(drawer.is_some() && drawer_fill.is_none());
        let over = if over_pages { std::mem::take(&mut above) } else { Vec::new() };
        layer.append(&mut above);
        root = match drawer {
            Some((out, width)) if drawer_fill.is_none() => self.layer_beside_drawer(root, layer, width, out, design_size, window.viewport_size()),
            _ => self.slide_layer(root, layer, design_size),
        };
        // While the person's own pages in the Browser are the system's view, everything laid over the panes below is one layer drawn with `deferred`: the window's composition puts
        // the view between the panes and that layer, so a menu, a sheet or the palette is over the page and not under it. With the pictures nothing is changed.
        let (mut root, panes) = if self.native_layered() { (div().absolute().top_0().left_0().size_full(), Some(root)) } else { (root, None) };
        // The floats come first in it, so that everything else of the layer (the list, the cards, the menus) lies over them as it lies over the panes' layer, and they go along with the panes
        // when a list comes or goes.
        if !over.is_empty() {
            root = self.slide_layer_as(root, over, design_size, "sidebar-slides-over-pages");
        }
        // The sidebar is over the layer, so that it can be reached while the panes still slide over where it is.
        if edges.list() > 0.0 || leaving.is_some() {
            root = root.child(self.render_sidebar(leaving.unwrap_or(edges.list()), window, cx));
        } else if let Some((out, width)) = drawer {
            // The list that hides: its drawer is over the panes, which do not move for it.
            if drawer_fill.is_none() {
                root = root.child(self.render_drawer_cast(width, out));
            }
            root = root.child(self.render_drawer(width, out, drawer_fill, window, cx));
        } else if let Some(mark) = self.render_hide_mark(window, cx) {
            // No drawer and a tab that needs the person: a thin mark at the left edge says so.
            root = root.child(mark);
        }
        // The bar at the window's foot that hides: over the panes, under the menus and sheets, as the drawer is.
        if let Some(foot) = foot.take() {
            root = root.child(foot);
        }
        // The ring that F6 drew round the area that got the keyboard.
        if let Some(ring) = self.render_focus_ring(&layout.panes, focused, window) {
            root = root.child(ring);
        }
        // The top buttons that came under the pointer while the list is away: over the panes and the panels, under every menu and sheet.
        if let Some(pill) = chrome.and_then(|frame| self.render_chrome_pill(frame, cx)) {
            root = root.child(pill);
        }
        if self.overview.is_some() {
            root = root.child(self.render_overview((f32::from(viewport.width), f32::from(viewport.height)), window, cx));
        }
        if let Some(menu) = &self.mark_menu
            && let Some(card) = self.render_mark_menu(menu, f32::from(viewport.width), cx)
        {
            root = root.child(card);
        }
        if let Some(menu) = &self.files_menu {
            root = root.child(self.render_files_menu(menu, cx));
        }
        // The Branch view from the chip over the field, where the panel at the right has no room for it.
        if let Some(popover) = self.render_branch_popover((f32::from(viewport.width), f32::from(viewport.height)), cx) {
            root = root.child(popover);
        }
        // The card that a newer Cursio is out, or the list that its mark opened: under the sheets of the shell, over the panes.
        if let Some(notice) = self.render_update_overlay((f32::from(viewport.width), f32::from(viewport.height)), window, cx) {
            root = root.child(notice);
        }
        // The list of the notices, from the `...` of a pane's head, the palette or the View menu: over the panes as the update list is.
        if let Some(list) = self.render_notices_overlay((f32::from(viewport.width), f32::from(viewport.height)), window, cx) {
            root = root.child(list);
        }
        // The card of what the agents do, from the eye of the tabs along the top (b3344): over the panes as the lists are, and over the bar while it hangs from it.
        if let Some(card) = self.render_activity_card((f32::from(viewport.width), f32::from(viewport.height)), window, cx) {
            root = root.child(card);
        }
        // The sessions of the project as a card, from the clock of the tabs along the top (`sessions_door.rs`): over the panes as the card of the eye is.
        if let Some(card) = self.render_sessions_card((f32::from(viewport.width), f32::from(viewport.height)), window, cx) {
            root = root.child(card);
        }
        // The card of the row of the list that the pointer rests on, at the side of the list (`beside_card.rs`): over the panes and the drawer, under the menus.
        if let Some(card) = self.render_beside_card(window, cx) {
            root = root.child(card);
        }
        // The question that the first run of a line of a key that runs a program asks (`key_run.rs`): over the panes, under the menus.
        if let Some(ask) = self.render_key_run_ask((f32::from(viewport.width), f32::from(viewport.height)), cx) {
            root = root.child(ask);
        }
        // The sheet that makes an assistant or changes one (`assistant_sheet.rs`): over the panes, under the menus.
        if let Some(sheet) = self.render_assistant_sheet((f32::from(viewport.width), f32::from(viewport.height)), window, cx) {
            root = root.child(sheet);
        }
        if let Some(sheet) = self.render_persona((f32::from(viewport.width), f32::from(viewport.height)), window, cx) {
            root = root.child(sheet);
        }
        // The card that asks which Project an assistant may work in (`assistant_allow.rs`): over the panes, under the menus.
        if let Some(card) = self.render_assistant_allow((f32::from(viewport.width), f32::from(viewport.height)), cx) {
            root = root.child(card);
        }
        // The card of what an assistant keeps in mind and what it did (`assistant_notes.rs`): over the panes, under the menus.
        if let Some(card) = self.render_assistant_notes((f32::from(viewport.width), f32::from(viewport.height)), window, cx) {
            root = root.child(card);
        }
        if let Some(card) = self.render_assistant_review((f32::from(viewport.width), f32::from(viewport.height)), window, cx) {
            root = root.child(card);
        }
        // The card of what would be handed to an assistant named with `@` (`handover_card.rs`): over the panes, under the menus.
        if let Some(card) = self.render_handover_card((f32::from(viewport.width), f32::from(viewport.height)), cx) {
            root = root.child(card);
        }
        // The sheet that writes one reply for several Threads (`reply_sheet.rs`): over the panes, under the menus.
        if let Some(sheet) = self.render_reply_sheet((f32::from(viewport.width), f32::from(viewport.height)), window, cx) {
            root = root.child(sheet);
        }
        // The question that closing a tab or a pane with a busy agent asks (`close_ask.rs`): over the panes, under the menus.
        if let Some(ask) = self.render_close_ask((f32::from(viewport.width), f32::from(viewport.height)), cx) {
            root = root.child(ask);
        }
        // The question that `Delete…` on a row of the Sessions list asks (`card/session_agent.rs`): over the panes, under the menus.
        if let Some(ask) = self.render_session_delete_ask((f32::from(viewport.width), f32::from(viewport.height)), cx) {
            root = root.child(ask);
        }
        if let Some(menu) = self.session_menu_layer(cx) {
            root = root.child(menu);
        }
        if let Some(pick) = &self.pick {
            root = root.child(self.render_pick(pick, (f32::from(viewport.width), f32::from(viewport.height)), cx));
        }
        if let Some(open) = &self.recent {
            root = root.child(self.render_recent_agents(open, (f32::from(viewport.width), f32::from(viewport.height)), cx));
        }
        if let Some(menu) = &self.pane_menu {
            root = root.child(self.render_pane_menu(menu, cx));
        }
        // The `...` menu of the person's own page in the Browser.
        for menu in self.native_menu_layer(cx) {
            root = root.child(menu);
        }
        if let Some(menu) = &self.sidebar.menu {
            root = root.child(self.render_tab_menu(menu, cx));
        }
        // What hangs from the bar (the schedules) is over the panes and under the form of a task.
        if let Some(open) = &self.schedules_open {
            root = root.child(open.view().clone());
        }
        // The form of a task is under the palette, which is the one that is always on top.
        if let Some(task) = self.render_task(window, cx) {
            root = root.child(task);
        }
        // The plate of a pane that is coming down into the place of its tab comes over the strip and the panes.
        if let Some(plate) = self.render_landing() {
            root = root.child(plate);
        }
        // While the key after the prefix is waited for, what each key does is listed in a card at the foot of the panes.
        if let Some(hint) = self.render_chain_hint(area, window) {
            root = root.child(hint);
        }
        // After a step of Back that the capsule does not count (it is off at rest), how many places back the person is.
        if let Some(badge) = self.render_place_back(area) {
            root = root.child(badge);
        }
        // What the window says stands in ONE column over the panes, at the place that the person chose (`notifications.position`), over everything but the palette: what the window just did,
        // the error that stays, the messages of plugins and the note that a program opened a tab.
        if let Some(notice) = self.render_notice(area, cx) {
            root = root.child(notice);
        }
        if self.gallery {
            root = root.child(crate::design::gallery::sheet(&self.theme));
        }
        // The gallery of a Thread's pictures is under the viewer that it opens, so that Escape in the viewer comes back to it.
        if let Some(gallery) = &self.picture_gallery {
            root = root.child(gallery.clone());
        }
        // The sheet of a picture is over the panes and the bar, under the palette (which is always on top).
        if let Some(viewer) = &self.viewer {
            root = root.child(viewer.clone());
        }
        // The palette is over the cards that a Thread docks over its field as the menus are (`layers::Layer::Menu`), or the card of what runs would stand over its last lines in a low window.
        if let Some(palette) = &self.palette {
            root = root.child(gpui_kit::deferred(palette.clone()).with_priority(crate::layers::Layer::Menu.level()));
        }
        // The first window of a run plays the launch reveal over all of it, the palette too (`launch_reveal`; a test, a script and a second window have none).
        if let Some(film) = crate::launch_reveal::frame(&self.theme, window) {
            root = root.child(film);
        }
        // The last listener of the scroll events that the ear of the swipe hears first (`sidebar_swipe.rs`): nothing is laid after it, so a step that comes to it is one that no box took.
        if let Some(witness) = self.swipe_witness() {
            root = root.child(witness);
        }
        self.stack_tray.borrow_mut().frame_ends();
        match panes {
            // The last children of the window hide the views that no card put in this frame: the Browser's page, and the visuals of the Threads.
            Some(panes) => panes.child(gpui_kit::deferred(root).with_priority(crate::layers::Layer::Window.level())).children(self.native_sentinel(cx)).child(crate::chat_ui::visual::sentinel()),
            None => root,
        }
    }
}

/// Where the first shell starts: the directory the app was run from, or home
/// when that is the root of a disk, as it is when a launcher starts the app.
pub(crate) fn start_directory() -> Option<PathBuf> {
    start_directory_given(std::env::current_dir().ok(), crate::os_paths::home_var().map(PathBuf::from))
}

/// `start_directory` for the folder the app was run from and the home that are given.
fn start_directory_given(current: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    match current {
        // The root of a disk (`/`, `C:\`, `D:\`) is where a launcher starts a program that it gave no folder.
        Some(dir) if !(dir.has_root() && dir.parent().is_none()) => Some(dir),
        _ => home.or(current),
    }
}

#[cfg(test)]
mod start_directory_tests;

// What the list of tabs and the Changes panel keep where they were while what they list goes from one state to the next.
#[cfg(all(test, feature = "offscreen"))]
mod steady_states_tests;

// The palette's `Restart agent`: listed over a Thread and over no Terminal, found by its title, and the Thread's engine is told once (`ChatView::restart_agent`).
#[cfg(all(test, feature = "offscreen"))]
mod restart_agent_window_tests;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_of_a_file_is_for_the_computer_it_is_on() {
        let keys = |dir: bool, far: bool, changed: bool, agent: &Who| -> Vec<String> {
            Workspace::files_menu_items(dir, far, changed, agent, None).into_iter().map(|(_, key, _)| key).collect()
        };
        // A folder on another computer has no Finder in its menu, and has the way to send a file into it; one on this Mac has the Finder and nothing to send.
        assert_eq!(keys(true, true, false, &Who::Nobody), ["mention", "tab", "upload", "copy", "copy-relative"]);
        assert!(!keys(true, false, false, &Who::Nobody).contains(&"upload".to_string()), "a folder here has nothing to send a file to");
        assert!(!keys(false, true, false, &Who::Nobody).contains(&"upload".to_string()), "a file there is not a place a file goes");
        assert_eq!(keys(true, false, false, &Who::Nobody), ["mention", "tab", "show", "copy", "copy-relative"]);
        // A file on another computer can be downloaded, and one on this Mac has nothing to download.
        assert_eq!(keys(false, true, false, &Who::Nobody), ["mention", "download", "copy", "copy-relative"]);
        assert!(!keys(false, false, false, &Who::Nobody).contains(&"download".to_string()));
        assert!(!keys(true, true, false, &Who::Nobody).contains(&"download".to_string()));
        // A file that git says changed can be shown as it changed; a folder cannot.
        assert!(keys(false, true, true, &Who::Nobody).contains(&"diff".to_string()));
        assert!(!keys(true, false, true, &Who::Nobody).contains(&"diff".to_string()));
        // An agent that is not in front is another place its name can go.
        assert_eq!(keys(true, true, false, &Who::Many)[1], "mention-agent");
    }

    #[test]
    fn the_chosen_editor_is_in_the_menu_of_a_file_or_a_folder_here_or_on_another_computer_next_to_the_finder() {
        use crate::editor::Editor;
        let zed = (Editor::Zed, "Open in Zed on devbox".to_string());
        let items = |dir: bool, far: bool, door: Option<&(Editor, String)>| Workspace::files_menu_items(dir, far, false, &Who::Nobody, door);
        let keys = |list: &[(String, String, FilesDo)]| list.iter().map(|(_, key, _)| key.clone()).collect::<Vec<_>>();
        // After the Finder where there is one, and after what stands in for it on another computer.
        assert_eq!(keys(&items(true, false, Some(&zed))), ["mention", "tab", "show", "open-editor", "copy", "copy-relative"]);
        assert_eq!(keys(&items(true, true, Some(&zed))), ["mention", "tab", "upload", "open-editor", "copy", "copy-relative"]);
        assert_eq!(keys(&items(false, true, Some(&zed))), ["mention", "download", "open-editor", "copy", "copy-relative"]);
        let file = items(false, false, Some(&zed));
        let at = keys(&file).iter().position(|key| key == "open-editor").unwrap();
        assert_eq!(keys(&file)[at - 2..at], ["show", "open"]);
        // It says what the door says, and opens a file or a folder as such.
        assert_eq!(file[at].0, "Open in Zed on devbox");
        assert_eq!(file[at].2, FilesDo::OpenInEditor(false));
        assert_eq!(items(true, true, Some(&zed))[3].2, FilesDo::OpenInEditor(true));
        // With no editor there is no entry; the editor of the door is not also offered as an app of the Mac.
        assert!(!keys(&items(true, false, None)).contains(&"open-editor".to_string()));
        let cursor = (Editor::Cursor, "Open in Cursor".to_string());
        assert!(!keys(&items(false, false, Some(&cursor))).contains(&"edit-cursor".to_string()));
        // A script finds it by the name the task gave it, and the rest by the name the menu gives them.
        assert_eq!(menus::files_menu_probe("open-editor"), "files-open-editor");
        assert_eq!(menus::files_menu_probe("show"), "files-menu-show");
    }
}
