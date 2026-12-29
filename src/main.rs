//! Cursio: an agentic development environment in Rust, on GPUI.
//!
//! This file is the command line. The window is `app`. Everything the session
//! server needs works without it, so that a computer with no screen can run
//! the server for a window on another one.

// A build without the window only runs the server, and a test build without `offscreen` opens no window: what only the window calls, and what only
// the tests of the window call, is unused in them (the tests that are built with `offscreen` are where each of those helpers is read for dead code).
// dead-allow: the window's side of talking to the server is unused in headless builds, and the helpers of the window tests in a test build with no window
#![cfg_attr(any(not(feature = "gui"), all(test, not(feature = "offscreen"))), allow(dead_code))]

// GPUI's macros expand to paths through a crate named `gpui`; the kit
// re-exports it under that name.
#[cfg(feature = "gui")]
extern crate gpui_kit as gpui;

// The window's words in the language a person chose: `tr!`, `tr_f!`, `tr_n!`. It is the first module because a macro is seen only by the modules
// that come after it.
#[macro_use]
mod i18n;

// The session server, and the protocol it is spoken to in.
mod accounts;
mod acp;
#[cfg(all(feature = "offscreen", not(test)))]
#[path = "acp/strict/mod.rs"]
mod scripted_strict;
mod appearance;
mod activity;
mod agent_sense;
mod agent_page;
mod agent_sheet;
mod agents;
mod agents_health;
mod ask;
mod asked;
// The search of the tasks that assistants gave to other agents (`assistant_find.rs`), which the palette's prefix `=` looks through, and what it finds and the door it is looked through by (`task_find.rs`).
mod assistant_find;
mod task_find;
// The command that an assistant's own tools run to ask for work to be handed to another agent, and the file it leaves for the window to read (`assistant_cmd.rs`, `assistant_hand.rs`).
mod assistant_cmd;
mod assistant_hand;
mod assistant_availability;
// What an assistant may hand to another agent: the preview a person says yes to, the rights they give and the rules they keep (`assistant_grants.rs`).
mod assistant_grants;
// The work that an assistant hands to another agent, and the file it is kept in (`assistant_tasks.rs`).
mod assistant_tasks;
// The local assistant card and the session server share the decision and trigger records.
mod assistant_memory;
mod assistant_triggers;
// What the page of an assistant shows (Today, Tasks, Memory, History, its conversations), made as plain data from the records of that one assistant in that one Project (`assistant_space.rs`).
#[cfg(feature = "gui")]
mod assistant_space;
// The assistants a person keeps, and the file they are kept in (`assistants.rs`): the window's sheet, the sidebar lines and the `@` of a Thread read them, and the session server builds them too.
mod assistants;
mod assistant_rooms;
mod assistant_skills;
#[path = "browser/mod.rs"]
mod browser_protocol;
#[path = "browser/desktop.rs"]
mod browser;
mod build_stamp;
mod chat;
mod chat_kept;
mod chat_options;
mod chat_restart;
mod checkpoint;
mod chrome_buttons;
mod cited;
mod cli_hooks;
mod closed_pipe;
mod cmdblocks;
mod codex_bridge;
mod codex_hooks;
// Two panes of different tabs shown side by side in a tab of their own for a while, and the way back (`compare.rs`, `workspace/compare.rs`).
mod compare;
mod complete;
mod completions;
mod config;
mod config_edit;
#[cfg(feature = "gui")]
mod connection_help;
mod control;
mod deed_voice;
mod diff;
mod disk;
mod doctor;
mod elapsed;
mod elicit;
mod excerpt;
mod facts;
mod far;
mod far_path;
mod figures;
mod firstrun;
mod flavour;
mod fold;
// What a paste is made of when it is typed into a program, and what the card of a paste that waits shows of it: the control characters left out, the hidden ones written by their code.
mod paste_safe;
mod code_fence;
mod fuzzy;
mod font_cells;
mod font_face;
mod resize_look;
mod fence;
mod forward;
mod gitops;
mod graphemes;
// Pictures that stand beside the words they belong to: the plain part of placing them (`inline_media.rs`), used by the Thread and by the engine.
mod inline_media;
// JSON that a tool printed, set out over lines and read as a tree: the engine spreads a result that is one line, the Thread folds it (`chat_ui/json_tree.rs`).
mod json_fold;
mod handoff;
mod highlight;
// What an agent is told about Cursio, built once for every place that tells it (the hook's note, a Thread, the tool server, the skill): `briefing.rs`.
mod briefing;
mod hint;
mod history;
mod hooks;
mod host;
#[cfg(feature = "gui")]
mod host_gui;
mod import;
mod install;
mod issue_ref;
mod io_words;
mod error_line;
#[cfg(test)]
mod error_line_tests;
// The folders that a person moved their agents' files to with a variable of their shell: asked of the login shell, once (`moved_homes.rs`).
mod moved_homes;
mod os_paths;
mod os_fs;
mod os_shell;
mod os_exec;
mod os_fonts;
mod os_identity;
mod os_console;
// The number over the taskbar button of the window, drawn by code and handed to Windows (`build209`, n5).
#[cfg(any(all(windows, feature = "gui"), test))]
mod os_taskbar;
// The icon of the program in the notification area of the taskbar, and what a click on it and its menu ask of the window (`build300`, item 1).
#[cfg(all(feature = "gui", any(windows, test)))]
mod tray;
mod os_recycle;
mod kept_pictures;
mod log_tidy;
#[cfg(test)]
mod error_words_tests;
mod customize;
mod library;
mod library_cmd;
mod library_import;
mod library_mcp;
mod library_skills;
// The file of the message that waits for a moment the person chose (`later_kept.rs`).
mod later_kept;
mod limits;
pub mod manager;
mod manager_notes;
mod marks;
mod os_pty;
mod os_conpty;
mod os_process;
mod mcp;
mod mcp_http;
mod mcp_setup;
mod menu;
mod motion_flags;
mod osc;
mod outside;
// The arithmetic of arranging panes from a command line (`cursio pane split|move|swap|resize`): the room for a split, the divider that a resize moves.
mod pane_arrange;
// The end of what a program printed that a read left unfinished (a letter, a sequence, a string), which a window that is shown the pane is sent after its picture.
mod pane_tail;
mod pane_tape;
// A line of JSON that a program written in JavaScript wrote with half of a letter in a string (`"\ud83d"`), which `serde_json` refuses: read with the replacement character in its place.
mod lone_halves;
// What a program said, read without waiting for a pipe that something it started holds open after it (the ask of the login shell, `agents::login_shell_output`).
mod pipe_drain;
// The Luau of the plugins that draw in the window: one VM for each plugin, on a thread of its own. The engine is the `luau` feature, a default one beside `gui`, and not in the server.
// `cursio plugin check` runs it (`plugin_check`), and so does the window (`luau_window`).
#[cfg(feature = "luau")]
mod luau_host;
// What the window runs of it: the code of this computer's own folders, read once and approved here, on a thread of its own (b2711).
#[cfg(feature = "luau")]
mod luau_window;
// A plugin that acts on the words that a person chose in a Thread: a line of the menu of selected words or of a message, a rewrite of the draft, and the preview that stands before either is done.
#[cfg(feature = "gui")]
mod plugin_action;
mod plugin_build;
mod plugin_check;
mod plugin_cmd;
mod plugin_customize;
mod plugin_host;
mod plugin_included;
mod plugin_install;
mod plugin_list;
mod plugin_message;
mod plugin_proto;
mod plugin_scaffold;
mod plugin_scaffold_visual;
mod plugin_scenes;
mod plugin_toast;
mod plugins;
mod procinfo;
mod profiles;
mod progress;
mod program_status;
mod project;
mod project_folders;
mod projects;
mod pty;
mod remote;
mod report;
mod remote_update;
mod remote_windows;
// The folders of the builds on Windows, and the update that a window makes of itself in them (build238): the window is the one caller.
#[cfg(any(feature = "gui", test))]
mod win_install;
// The update that a window makes of itself on a Mac, in its own app (the same line for a Mac that `win_install` makes on Windows): the window is the one caller.
#[cfg(any(feature = "gui", test))]
mod mac_install;
// What a restart of the window would end, one item at a time, and whether the person was shown each of them: the card of the update is the one caller.
#[cfg(any(feature = "gui", test))]
mod restart_impact;
// The words that only the windows hold and a restart would drop, told one by one with their revision, so that what the person confirmed is compared with what stands right before the app exits.
#[cfg(any(feature = "gui", test))]
mod restart_drafts;
// Whether a build has had a window that worked, written down at each start before anything of the person's is loaded, and the way out that is offered for a build that never gets to one: `app::run` is the one caller.
#[cfg(any(feature = "gui", test))]
mod launch_record;
#[cfg(any(feature = "gui", test))]
mod recovery;
// The version that a restart was begun into, so that a build that never worked is not started again by itself: the card of the update is the one caller.
#[cfg(any(feature = "gui", test))]
mod update_tried;
mod win_git;
mod win_help;
mod transfer;
mod running;
mod runs;
mod schedule;
mod schedule_agent_word;
mod schedule_check;
mod schedule_cmd;
mod scheduler;
mod screen;
mod scrollback_kept;
mod scrollsave;
// The rules of one message that waits for a moment the person chose (`send_later.rs`).
mod send_later;
mod send_policy;
mod sends_kept;
mod server;
mod server_cmd;
mod sessions;
mod session_index;
mod sha256;
mod shellint;
mod sign_in_refused;
// Whether this computer slept, read from two clocks: what the file connection and the forwards ask for themselves after a sleep.
mod slept;
mod snapshot;
mod ssh_agent;
// What ssh asks while a Computer is reached, answered in the window: the hub, and the program that ssh runs in place of a terminal (b4036).
mod ssh_ask;
#[cfg(feature = "gui")]
mod ssh_ask_ui;
mod start_folder;
mod start_prompt;
mod stdio;
mod stop_watch;
mod suggest;
mod typeahead;
mod term_images;
mod text_find;
mod thread_theme;
#[cfg(test)]
mod testkit;
#[cfg(test)]
mod application_tests;
#[cfg(any(feature = "gui", test))]
#[path = "voice/turns/press.rs"]
mod press_order;
#[cfg(test)]
mod text_folding_controls_tests;
#[cfg(test)]
mod text_folding_sorts_tests;
#[cfg(test)]
mod term_hostile_stream_tests;
#[cfg(test)]
mod term_hostile_places_tests;
#[cfg(test)]
mod term_hostile_images_tests;
#[cfg(test)]
mod term_hostile_guard_tests;
// A letter that two reads share (b2685) and what the image store charges for a picture (b2687).
#[cfg(test)]
mod osc_letters_tests;
// What a window is sent after the picture of a pane, held to the terminal itself in streams of every kind of sequence cut at every byte (`pane_tail`).
#[cfg(test)]
mod pane_tail_tests;
// The same for a read that cut the painting that a console of Windows makes of its screen after a resize, which `os_pty::advance` keeps for the next read.
#[cfg(test)]
mod pane_tail_painting_tests;
// Streams made up like the ones a pane on Windows is given, in every cut of their reads: the whole state of the pane, not its text alone.
#[cfg(test)]
mod term_stream_replay_tests;
#[cfg(test)]
mod term_frames_tests;
#[cfg(test)]
mod term_images_charge_tests;
#[cfg(test)]
mod wall_clock_bound_tests;
#[cfg(all(test, feature = "gui"))]
mod term_hostile_window_tests;
#[cfg(test)]
mod term_cancelled_sequence_tests;
// What a Task may cost before its agent is stopped (`task_budget` of the file): the rules and the file, read by the Thread and by the Subscriptions page.
#[cfg(feature = "gui")]
mod task_budget;
mod thread_title;
mod thread_usage;
// What the agents used lately, for the Subscriptions page of the settings (`build280_subscriptions_place`).
#[cfg(feature = "gui")]
mod spend_read;
mod tsp;
mod tsp_cards;
mod ttyio;
mod uninstall;
mod vendors;
mod wait_ladder;
mod waiting;
mod welcome;
mod window_log;
mod crash_file;
mod wire;
mod worker_word;
mod worktree;
mod zone;
mod catalogue;
mod tailscale;
mod wake;
mod omp_config;
mod atomic_file;
mod unpoisoned;
mod cursor_store;
#[cfg(test)]
mod cursor_store_tests;
mod thread_titles;
mod peer;
#[cfg(test)]
mod inbound_doors_tests;
#[cfg(test)]
mod remote_doors_tests;
#[cfg(test)]
mod term_doors_tests;
#[cfg(test)]
mod page_doors_tests;
#[cfg(test)]
mod program_doors_tests;
mod adapters;
mod switch_timeline;
#[cfg(test)]
mod program_table_tests;
// The descriptors that `libc` makes and `std` does not, and why none of them reaches a program that is started (the count only goes down).
#[cfg(test)]
mod descriptor_table_tests;
mod command_link;
mod open_door;
mod answer_files;
mod helper_worktree;
mod notify_verb;
// The tabs of a project kept under a name and put back by it (`named_layouts.rs`, `workspace/layouts.rs`).
mod named_layouts;
// The toast of Windows as the XML of the words of a banner (`build267`): GPUI posts it, so it is read in tests and called by nothing.
#[cfg(test)]
mod toast;

// The window.
#[cfg(feature = "gui")]
mod access;
// The weight of the window's text on a Mac, from the setting `font_smoothing` (b2899).
#[cfg(feature = "gui")]
mod font_smoothing;
#[cfg(feature = "gui")]
mod actions;
// How many arrow keys an Option-click on the line being typed is made of (`terminal.alt_click_moves_cursor`, b3631).
#[cfg(feature = "gui")]
mod alt_click;
#[cfg(feature = "gui")]
mod agent_row;
#[cfg(feature = "gui")]
mod app;
#[cfg(feature = "gui")]
mod chat_checkpoint;
#[cfg(feature = "gui")]
mod chat_offer;
#[cfg(any(feature = "gui", test))]
mod chat_branch;
#[cfg(feature = "gui")]
mod chat_msgs;
#[cfg(feature = "gui")]
mod chat_states;
// Every place that has nothing to show, with its one sentence and its one action, in one table.
#[cfg(feature = "gui")]
mod empty_steps;
#[cfg(feature = "gui")]
mod quiet_start;
// A text file of the project, changed in place from the file panel and written back whole or not at all.
#[cfg(feature = "gui")]
mod quick_edit;
#[cfg(feature = "gui")]
mod chat_tools;
#[cfg(feature = "gui")]
mod chat_ui;
#[cfg(feature = "gui")]
mod compose;
// What a person chose for each computer: the picture it has in the lists and whether the list of the tabs shows it (his A1065, b3510, b3512).
#[cfg(feature = "gui")]
mod computer_looks;
#[cfg(feature = "gui")]
mod controls;
#[cfg(feature = "gui")]
mod copy_flash;
#[cfg(feature = "gui")]
mod copy_mode;
#[cfg(feature = "gui")]
mod tsp_cards_view;
#[cfg(feature = "gui")]
mod tsp_view;
#[cfg(feature = "gui")]
mod design;
#[cfg(feature = "gui")]
mod diag_live;
#[cfg(feature = "gui")]
mod assets;
#[cfg(feature = "gui")]
mod blocks;
#[cfg(feature = "gui")]
mod dictation;
// The draft of a Thread's field handed to the person's own editor (Control-G): which editor the shell names, the file, what comes back, the line a tab runs.
#[cfg(feature = "gui")]
mod draft_editor;
#[cfg(feature = "gui")]
mod editor;
#[cfg(feature = "gui")]
mod echo_ahead;
#[cfg(feature = "gui")]
mod element;
#[cfg(feature = "gui")]
mod farwatch;
#[cfg(feature = "gui")]
mod field;
// The keys of a field that go by one letter (Backspace, Delete, Left, Right) take a whole letter; a view that draws a field puts it in the chain of the element that holds it.
#[cfg(feature = "gui")]
mod whole_letters;
#[cfg(feature = "gui")]
mod family;
#[cfg(feature = "gui")]
mod files;
#[cfg(feature = "gui")]
mod files_list;
#[cfg(feature = "gui")]
mod find_kit;
#[cfg(feature = "gui")]
mod findbar;
// A readout of the frames on request (`CURSIO_FRAME_LOG`), and the sample of the process while the window does not answer (b2026).
#[cfg(feature = "gui")]
mod frame_log;
// The window is repainted when an answer that it keeps (where a program is, which account a project works on) changed on its thread.
#[cfg(feature = "gui")]
mod kept_wake;
// A readout of how the window starts, on request (`CURSIO_START_LOG`): the first frame, the tabs, the list of sessions, the folders listened to.
#[cfg(feature = "gui")]
mod start_log;
// What is asked of a person's folder on the thread that draws the window is asked on a thread of its own and waited for a moment (a share that never answers). The engine's own files ask it too
// (`os_fs::asked_in_time`), so it is built in every shape of the program.
mod stuck_disk;
// What the disk says of the paths that a list is made of (the lists of recent paths, the list of projects), asked together and away from the window's thread: the file is in `recent_paths/`, and the list of projects
// (`projects::listed`) is built in every shape of the program, so the module is too.
#[path = "recent_paths/seen.rs"]
mod disk_seen;
// A window that is shown and draws nothing: looked at after a wake, a display change and a change to visible, and nudged (b945).
#[cfg(feature = "gui")]
mod frame_watch;
// The folders that a Thread was started with besides its own, read back from the line that started it, for the head and the tip of its path (`Add folder…`).
#[cfg(feature = "gui")]
mod given_folders;
#[cfg(feature = "gui")]
mod guide;
#[cfg(all(feature = "gui", target_os = "macos"))]
mod hang_watchdog;
// Whether the Mac is overloaded: the verdict that stood behind the chip over the field (b2026). Nothing reads it since the chip was taken out, so the window takes no readings
// for it (they woke it every 3 seconds, also hidden, for a verdict that nothing draws); it is built for tests, and what asks for it next takes the gate off and starts the sampler.
#[cfg(all(feature = "gui", test))]
mod pressure;
#[cfg(feature = "gui")]
mod harness;
// A memory of how lines of text were laid out, in front of the text engine (a long message is wrapped again from its first row at each key).
#[cfg(feature = "gui")]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod text_memo;
#[cfg(feature = "gui")]
mod hotkey;
#[cfg(all(feature = "gui", any(not(windows), test)))]
mod hud;
#[cfg(feature = "gui")]
mod import_ui;
#[cfg(feature = "gui")]
mod jump_button;
// What a view does with the keyboard when it is let go while a field of it has it (`Field` and the Thread's views take it from here).
#[cfg(feature = "gui")]
mod keyboard_let_go;
// A key that is held down is sent again and again: what Escape and the keys that turn a surface on and off do with a repeat (`key_repeat.rs`).
#[cfg(feature = "gui")]
mod key_repeat;
#[cfg(feature = "gui")]
mod keymap;
#[cfg(feature = "gui")]
mod keys;
// What the window draws over what: the one table of the order of the layers (the priority of every deferred one) and the one place for a layer that hangs from a head (`layers.rs`).
#[cfg(feature = "gui")]
mod layers;
#[cfg(all(test, feature = "gui"))]
mod layers_tests;
mod layout;
// The first window of a run plays the creature of the icon opening over itself (`launch_reveal.rs`, `b3308`).
#[cfg(feature = "gui")]
mod launch_reveal;
#[cfg(feature = "gui")]
mod lines;
#[cfg(feature = "gui")]
mod logging;
#[cfg(feature = "gui")]
mod links;
#[cfg(feature = "gui")]
mod quicklook;
mod machine_order;
#[cfg(feature = "gui")]
mod machines;
#[cfg(feature = "gui")]
mod mark;
mod memory;
#[cfg(feature = "gui")]
mod mouse;
#[cfg(feature = "gui")]
mod notify;
#[cfg(feature = "gui")]
mod assistant_notifications;
// The list of the notices of a window: what the foot line, the agents and the commands told (`workspace/notices_list.rs`, build240).
#[cfg(feature = "gui")]
mod notices;
// The outline of the icon's creature, which the mark in the menu bar and the launch reveal both draw (`pebble.rs`, `b3308`).
#[cfg(feature = "gui")]
mod pebble;
// The sound service of Windows, which plays the tones of `notify::tone` from memory (`build209`, n3).
#[cfg(all(windows, feature = "gui"))]
mod os_sound;
#[cfg(feature = "gui")]
mod palette;
// The two verbs that take a row out of the list, and the line under each, said once for every surface that says them (`row_verbs.rs`).
#[cfg(feature = "gui")]
mod row_verbs;
#[cfg(feature = "gui")]
mod pricing;
#[cfg(feature = "gui")]
mod panel;
#[cfg(feature = "gui")]
mod probe;
#[cfg(feature = "gui")]
mod proc_list;
#[cfg(feature = "gui")]
mod progress_bar;
#[cfg(feature = "gui")]
mod progress_ring;
#[cfg(feature = "gui")]
mod quick_entry;
#[cfg(feature = "gui")]
mod quick_entry_ui;
#[cfg(feature = "gui")]
mod rail;
#[cfg(feature = "gui")]
mod rail_ui;
#[cfg(feature = "gui")]
mod railplan;
#[cfg(feature = "gui")]
mod railstatus;
#[cfg(feature = "gui")]
mod open_paths;
#[cfg(feature = "gui")]
mod recent_paths;
#[cfg(feature = "gui")]
mod region;
#[cfg(feature = "gui")]
mod region_ui;
#[cfg(feature = "gui")]
mod reply_far;
#[cfg(feature = "gui")]
mod reply_group;
#[cfg(feature = "gui")]
mod resize_settle;
#[cfg(feature = "gui")]
mod runs_inbox;
// What happened in the Threads while the person was away: the list that the rail's card shows (`Show what happened while away`).
#[cfg(feature = "gui")]
mod while_away;
mod schedule_words;
#[cfg(feature = "gui")]
mod scale;
#[cfg(feature = "gui")]
mod search;
#[cfg(feature = "gui")]
mod secure_input;
#[cfg(feature = "gui")]
mod returns;
#[cfg(feature = "gui")]
mod session;
// The local socket of the session server, and the turn on a file, for every system (Windows has no Unix socket in the standard library).
mod os_socket;
// The zone of the clock and the CPU time of a thread, asked of each system its own way (a Windows `tm` has no offset from UTC).
mod os_time;
// What Windows says of a thread, a file, a socket and a program, by calls that are declared by hand: the Windows side of what a Unix's libc says in one call.
// The window asks for some of these and the session server for the rest: a build of one leaves the re-exports of the other unused (the calls themselves are covered by the allow of dead code that opens this file).
#[cfg(windows)]
#[cfg_attr(not(feature = "gui"), allow(unused_imports))]
mod os_query;
#[cfg(feature = "gui")]
mod settings_search;
#[cfg(feature = "gui")]
mod session_notes;
#[cfg(feature = "gui")]
mod session_snooze;
#[cfg(feature = "gui")]
mod settings_ui;
#[cfg(feature = "gui")]
mod settings_transfer;
mod small_jobs;
#[cfg(feature = "gui")]
mod model_line;
// What a screen share shows of a person: the words that hide an address and the name of a model of his own (`hide_private`).
#[cfg(feature = "gui")]
mod privacy;
// How large the code of a Thread, a diff and a previewed file is drawn (`font.code_size`).
#[cfg(feature = "gui")]
mod code_look;
#[cfg(feature = "gui")]
mod shell;
// The caption row of a Windows window: its buttons and the place that moves it, where a Mac has its traffic lights (`build177_win_keys_fonts_and_look`, t5).
#[cfg(feature = "gui")]
mod caption;
// The words that a system says its own way where the window says one thing on every system (a Mac says Quit, Windows says Exit): one function for each, so that no place keeps a copy.
// It is in the headless shape too: the doctor and the import of another terminal's keys say some of them.
mod os_words;
// What the computer that the window is on is called where its owner gave it no name: `This Mac`, and `This PC` on Windows (`os_words` has both).
#[cfg(feature = "gui")]
mod this_computer;
// Which way the system turns a two-finger scroll (natural scrolling on or off): the swipe of the tab list is about the fingers and asks it once for each gesture.
#[cfg(feature = "gui")]
mod scroll_direction;
// The boxes that go sideways by themselves (a block of code, a table): the swipe of the tab list is not begun over one (`workspace/sidebar_swipe.rs`).
#[cfg(feature = "gui")]
mod sideways;
// How big the text of the sidebar's rows is: the file's number, or the system's sidebar size where the file says none (`sidebar_text_size`).
#[cfg(feature = "gui")]
mod sidebar_text;
#[cfg(feature = "gui")]
mod sidebar;
#[cfg(feature = "gui")]
mod sidebar_nest;
#[cfg(feature = "gui")]
mod strip_nest;
#[cfg(feature = "gui")]
mod speech;
#[cfg(feature = "gui")]
mod spelling;
mod git_pace;
#[cfg(feature = "gui")]
mod summon;
#[cfg(feature = "gui")]
mod swap_keys;
#[cfg(feature = "gui")]
mod tabs;
#[cfg(feature = "gui")]
mod terminal;
#[cfg(feature = "gui")]
mod termfont;
#[cfg(feature = "gui")]
mod theme;
#[cfg(feature = "gui")]
mod thumb;
#[cfg(feature = "gui")]
mod picture_cache;
#[cfg(feature = "gui")]
mod view;
#[cfg(feature = "gui")]
mod voice;
// The small panel of a spoken conversation (`voice::turns`): the Thread and agent it is with, where it stands, what was said, and mute, stop and end.
#[cfg(feature = "gui")]
mod call_panel;
#[cfg(feature = "gui")]
mod watch;
#[cfg(feature = "gui")]
mod welcome_ui;
#[cfg(feature = "gui")]
mod wheel;
#[cfg(feature = "gui")]
mod widgets;
#[cfg(feature = "gui")]
mod words_running;
// Which of the places that move while an agent works moves, and which stands still because the Thread in front tells the work by its one line (A829).
#[cfg(feature = "gui")]
mod work_motion;
#[cfg(feature = "gui")]
mod workspace;
#[cfg(all(feature = "gui", target_os = "macos"))]
mod dock_icon;
#[cfg(all(feature = "gui", target_os = "macos"))]
mod services;
// What the Services menu's answers read off a pasteboard, and that the provider answers the messages that `Info.plist` names (b2582).
#[cfg(all(test, feature = "gui", target_os = "macos"))]
mod services_tests;
#[cfg(all(feature = "gui", target_os = "macos"))]
mod macos;
// What `macos.rs` is to the screen of a Mac, this is to a monitor of Windows (`build267`): its free part and the place of the pointer, in the points that GPUI
// counts in. It is plain numbers (the calls that read them are for Windows), so the tests of it run in every shape of the build.
#[cfg(any(all(feature = "gui", windows), test))]
mod windows;
#[cfg(all(feature = "gui", target_os = "macos"))]
mod statusbar;
mod loadmeter;
mod update_version;
mod update_check;
// An agent's own update line run where `Update` is pressed, with no tab: plain std, so a test of any shape builds it, and only the window starts one.
#[cfg(any(feature = "gui", test))]
mod agent_update_run;
mod known_bad_file;
#[cfg(feature = "gui")]
mod acp_registry;
mod lineage;
mod workflow_run;
#[cfg(feature = "gui")]
mod cursor_kit;
mod table_file;
mod pdf_pages;
#[cfg(feature = "gui")]
mod reason;
// `cursio actions`: every verb and every MCP tool as one list (`src/actions.rs` is the window's own actions) (build105, t7).
mod action_list;
// What a pane's padding and head are painted with while a program paints its whole screen in one colour (build108, t1).
#[cfg(feature = "gui")]
mod ground;
// The look of a selection when its corners or its colours were chosen (build108, t3).
#[cfg(feature = "gui")]
mod selection_look;
// What a window knows of its pane being held by another window at another size, and the note that says so (build108, t4).
#[cfg(feature = "gui")]
mod cede;
#[cfg(feature = "gui")]
mod size_note;
#[cfg(all(feature = "gui", target_os = "macos"))]
mod system_look;
mod version_info;
// The window's short diary that Help > Copy Recent Events puts on the clipboard (b2577): where the keyboard was, how many keys reached it, what the agents did lately.
#[cfg(feature = "gui")]
mod diary;
mod terminal_command;
// The theme's sixteen colours for the text of a pane that asks for them (`force_palette`, build116, t8).
#[cfg(feature = "gui")]
mod forced_palette;
// The numbers of the Glass interface style (`interface_style = "glass"`, build119, t1).
#[cfg(feature = "gui")]
mod glass_style;
// What the system draws behind a Windows window: Mica for the Classic style, acrylic for the Glass style (`build213_win_glass_backdrop`).
#[cfg(feature = "gui")]
mod backdrop;
// Whether a window sees through, and what it is drawn in where it does not: the one rule of the Glass on Windows.
#[cfg(feature = "gui")]
mod glass;
// The colour of the icon of a file by its type (`file_icons = "colour"`, build148).
#[cfg(feature = "gui")]
mod file_icon_colour;
// The sheet that edits a colour scheme: a name, five colours, and the window as the preview (build185).
#[cfg(feature = "gui")]
mod theme_editor_ui;
// Which colour of the look a part of the window is drawn with, said by the part as it is painted, for the sheet that edits a look.
#[cfg(feature = "gui")]
mod window_spots;
// What a terminal would act on in a stranger's text, read by ONE grammar for the places that read it.
mod escapes;
// The models of an agent that no Thread of the window has run, read for the first menu's tab of that agent (build322). It is of the window's build by its own first line.
mod models_probe;
// The models that a Thread of this Computer heard from its agent, by the agent and its account, for the question whether work that names a model fits here (`dispatch::real::fit_here`).
mod models_said;
// The dotenv file of a project's folder, that the tool which asks a person for a secret writes: private, whole or not at all, the lines it did not write kept.
mod dotenv;
// `cursio setting`: every setting of the settings file by its id, to read and to write from a program (b3520).
mod setting_cli;
// The remark key of a trial window and `cursio remarks`: the state of the window kept beside a line of words, under `~/.cursio-remarks/`.
mod remarks;
#[cfg(test)]
mod remarks_tests;
#[cfg(feature = "gui")]
mod remark_picture;
#[cfg(feature = "gui")]
mod remark_ui;

use wire::Request;

/// Which build this is: the commit it was made from (see build.rs).
pub const BUILD: &str = env!("CURSIO_BUILD");

const HELP_HEAD: &str = "\
cursio: an agentic development environment for coding agents

usage: cursio                 open the window
       cursio open [PATH] [--machine NAME] [--focus]
                              open a folder as a new tab with a Terminal in it, or show a file in the viewer, in the window
                              of this Mac, and start Cursio when it is not running. PATH is a folder or a file, and `cursio .`
                              is the folder you are in; `cursio PATH` is the same where PATH is no verb, and `cursio` typed
                              alone in a terminal opens the folder it is in. A path that is not there is said, exit 2. With
                              --machine NAME the path is a folder of that Computer, written in full, and its tab opens behind
                              the front one. --focus asks for the front, which the window gives only where the person turned on
                              agents_may_focus. `cursio ADDRESS [--focus]` takes a link of Cursio's (`cursio://open?folder=PATH`,
                              `cursio://prompt?agent=KEY&text=WORDS`, ...) to the window as a link pressed in a browser or a
                              tracker is, and says why when the link is refused
       cursio -e [--name NAME] [--wait [--timeout SECONDS] | --close] COMMAND [-- ARGUMENT...]
                              run COMMAND in a new tab, in the folder you are in, named by the command, and end when the tab
                              is open; with --wait wait for the program to end and end with its code (124 when --timeout runs
                              out); with --close the tab ends by itself when the program ends well, and a program that fails
                              leaves it open, with what it printed, until Return. The arguments of the program go after --.
                              A command that starts a worker with more power than its Manager has is refused whole, exit 5,
                              as cursio spawn refuses it
       cursio --safe          open the window or run the server with all plugins off
       cursio --list          list the panes the session server is running
       cursio --kill-server   end the session server and everything it runs (`cursio server stop` is the same)
       cursio server status|start|stop|logs [-n N | --lines N] [--follow]
                              the session server of this computer, a word each: status says in a line whether it
                              runs (its program and port on Windows, since when, how many panes) and ends with 1
                              when it does not; start starts one as a window or cursio spawn would, and says when
                              one is already running; stop ends it and everything it runs; logs writes the last
                              40 lines of its log (-n for another number), and with --follow goes on writing what
                              is added to it until you stop it with Ctrl+C
       cursio --daemon        run the session server in this terminal
       cursio --stdio         join this computer's session server to standard input
                              and output (what a window on another computer runs
                              over ssh to show the shells here)
       cursio --far           answer a window on another computer about this one's
                              disk (the files of a project, its branch, what Tab
                              offers), over ssh, a question a line
       cursio --version
       cursio --build         which build this is (the commit it was made from): what
                              tells whether the Cursio on another computer is this one
       cursio --wire          the number of the language a window and a session server
                              speak to each other: a build that says another number
                              cannot take over the panes that a running one holds
       cursio --skill         print the Markdown skill guide for coding agents
       cursio status working|waiting|done|error [message]
                              say how the agent in this pane is (see `cursio hooks`)
       cursio hooks [install|uninstall|status|look] [claude|codex|gemini|cursor|grok|droid|antigravity|pi|opencode|dsh|devin|hermes]
                    [--dry-run] [--no-trust] [--machine NAME]
                              how to have Claude Code, Codex, Gemini CLI, Cursor
                              Agent, Grok Build, Droid, Antigravity, pi, OpenCode,
                              dsh, Devin or Hermes Agent say it by themselves
                              (install does it, keeping the settings as they were,
                              and for Codex tells it to trust them, unless
                              --no-trust; with --machine, on another computer;
                              look says how each stands, a line each, and is what
                              the settings read over ssh).
                              omp needs no hooks: it says how it is by itself
       cursio hooks [install|uninstall|status] omp --context [--dry-run]
                              the one optional thing for omp: an extension that has a
                              Thread show what omp's context is made of. No other
                              command puts it in: install does, and --dry-run says
                              first what it would write; with no verb it prints the
                              file. Settings, Agents, omp has it too, with no terminal
       cursio hooks install|uninstall|status|look claude --usage [--dry-run]
                              show how much of Claude Code's 5-hour and weekly limits
                              is used, in the card and the rail: Claude Code tells it
                              only to its status line, so this has Cursio's run it, and
                              run yours inside it (uninstall puts yours back as it was)
       cursio statusline      what that status line runs: reads what Claude Code says
                              on standard input, keeps the limits, prints a short line
       cursio acp [--approve ask|read|all] [--prompt TEXT [--once]] [--cwd DIR] [--auth ID]
                  [--name NAME] [--thoughts] [--resume ID | --fork ID] [--tools none|read|panes|all]
                  [--list] [--omp-rpc] [--no-color] -- AGENT...
                              talk with an agent that speaks the Agent Client
                              Protocol (Gemini CLI, ...) in this pane; it is on
                              the rail like the others (cursio acp --help)
       cursio doctor [--machines] [--agents [--json]]
       cursio doctor --session AGENT ID [--cwd DIR] [--json]
       cursio doctor --session AGENT --file FILE [--json]
                              what is set up for Cursio and what is not, and what to
                              run for the rest (changes nothing); --agents says what
                              the card of each agent says, --session what a Thread
                              would show at once from one session (cursio doctor --help)
       cursio adapters list|install|update|path [NAME] [--json]
                              the adapters that Claude Code, Codex and pi speak
                              through, kept on this computer and started without
                              npx (cursio adapters help; CURSIO_ADAPTERS=npx keeps
                              the npx line)
       cursio browser open|snapshot|click|type|shot|... 
                              a browser of its own for agents (cursio browser --help)
       cursio mcp [install|status|tools|config] [--read-only] [--all]
                              Cursio's panes and browser as tools for any agent that
                              speaks the Model Context Protocol (cursio mcp --help)
       cursio screen windows|shot|click|type|key|... [--only APP]
                              look at windows and use the mouse and keyboard, as a
                              person would, where macOS has been told to allow it
                              (cursio screen --help; `cursio screen check` says what
                              it allows)
       cursio git [--root DIR | --pane PANE] [--json] [--machine NAME] VERB ...
                              VERB is status|branch-status|diff|stage|unstage|stage-hunk|unstage-hunk|revert-hunk|discard|
                              commit|push|pull|branches|switch|log|undo-commit|stash|tag|pr|issue|base|remotes|checks|check-log|
                              ci-report|pr-comments|author|message|graph|probe|halfway|clone
                              what a person does with git before the work leaves
                              the machine, and the pull request of the branch
                              through gh (cursio git --help)
       cursio project root|files|read|thread|notes|services [--pane PANE] [--find NAME] [--limit N] [--from N] [--to N] [--tail N] [--json] [--machine NAME]
                              the folders and files of the project that a pane is
                              in, the text of one, the last rows of an earlier
                              Thread of it, the notes that its Manager keeps of the
                              work, and the commands it offers to run
                              (cursio project --help)
       cursio voice health [--json]
                              check local voice files and report the backend
                              and warmup state of this process
       cursio --voice [phrases]
                              whether dictation can work: the permissions it has,
                              and the language it would listen in; `phrases` has
                              this Mac's recognizer hear two phrases that its own
                              voice says into memory, with no microphone and
                              nothing played, and stops where dictation could not run
       cursio checkpoint save|list|diff|undo|prune [--scope S] [--root DIR] [--machine NAME] [--json]
                              the files of a project as they were at the start and the
                              end of each turn of an agent, what a turn changed, and
                              a turn's edits taken back (cursio checkpoint --help)
       cursio schedule list|run|history|add|edit|remove|enable|disable|check [--machine NAME]
                              runs that start by themselves, on a time or an event,
                              kept by the session server (`[[schedule]]` in the
                              config; cursio schedule --help; the window calls
                              them automations, and `cursio automation` is the same).
                              add and edit take --when, --agent, --prompt, --command,
                              --project and --queue; from an agent they only ask, and
                              the person says yes on a card
       cursio library list|show|remove prompt|skill|server [NAME] [--agent NAME] [--json]
       cursio library add prompt|skill|server NAME [--text TEXT] [--file FILE] [--from DIR]
                    [--url ADDRESS] [--command PROGRAM] [--arg WORD] [--env NAME[=VALUE]]
                    [--header NAME[=VALUE]] [--description TEXT] [--off] [--replace]
       cursio library install|uninstall skill|server [NAME...] [--agent NAME] [--dry-run] [--json]
       cursio library import [--agent NAME]... [skill|prompt|server NAME]... [--give AGENT]... [--dry-run] [--json]
                              one library of prompts, skills and MCP servers for every
                              agent: install gives a skill (a link in the agent's skills
                              folder) or a server (an entry in the agent's own list) to
                              the agents, and takes back only what it gave; import lists
                              what an agent already has and takes in only what you pick;
                              --dry-run says which files it would write and writes none
                              (cursio library --help)
       cursio assistant hand --title TEXT [--statement TEXT|-] [--access read|edit] [--folder DIR] [--file PATH]... [--passage SOURCE=TEXT]... [--press KEY] [--json]
       cursio assistant status TASK [--json]
                              what an assistant's own tools ask of the window: hand shows
                              its person work that it would hand to another agent, for a
                              yes on a card (the command starts nothing); status says
                              where a task stands (cursio assistant --help)
       cursio sessions [--root DIR] [--product NAME] [--within DAYS] [--limit N] [--json] [--machine NAME]
       cursio sessions --all [--archived] [--within DAYS] [--limit N] [--json] [--machine NAME]
       cursio sessions --find WORDS [--product NAME] [--within DAYS] [--limit N] [--json] [--machine NAME]
                              the sessions that agents had before, a project's or all
                              of Codex's, newest first; --find lists the Threads of every
                              folder in which the words were said (cursio sessions --help)
       cursio account [list|add|use|status|rotate|auto-rotate] [AGENT] [PROFILE] [--json]
                              named account profiles and quota status for coding
                              agents (cursio account --help)
       cursio rail status [--json]
                              what the rail's windows are as the system has them
                              (Spaces, level, Dock icon), asked of the window that runs
       cursio completions zsh|bash|fish|powershell
       cursio completions install [zsh|bash|fish|powershell] [--yes] [--dir DIR]
                              the completions of this whole command line for your
                              shell, printed, or put where the shell looks (a line
                              for ~/.zshrc is shown first and added only if you say
                              yes; cursio completions --help)
       cursio completions uninstall [zsh|bash|fish|powershell] [--dry-run] [--dir DIR]
                              takes out what install put in place and nothing else: the
                              script, and the comment with its lines at the end of
                              ~/.zshrc or ~/.bash_profile; --dry-run says what it would
                              take out and takes nothing
       cursio uninstall [--dry-run] [--yes]
                              the way back, in one command: takes Cursio out of your
                              agents (hooks, the skill link, its tools, Claude Code's
                              status line), takes out the completions, removes the
                              cursio command link, turns Open at login off and ends the
                              session server; then says what stays, with sizes and how
                              to take it away. --dry-run changes nothing and --yes does
                              not ask; the app itself you take out by hand
                              (cursio uninstall --help)
       cursio report [--out DIR]
                              a file to read, and to send yourself if you want: the
                              version, your config without its keys and passwords,
                              what doctor says, the end of the logs, the names and
                              states of the panes (nothing is sent; cursio report --help)
       cursio import [--from ghostty|wezterm|iterm|alacritty|terminal] [--file PATH] [--keys] [--dry-run] [--json] [--undo]
                              bring along what you set up in another terminal: its font and
                              size, its colours (as a look of Cursio's own, called
                              \"Imported: ...\"), how much it keeps above the screen and its
                              Option key; what is left behind is listed, with the reason. With
                              no --from it says which terminals left settings here, and reads
                              none; --dry-run reads one and writes nothing; --file reads that
                              file (a .itermcolors, a Ghostty theme, an Alacritty colour
                              file); --keys lists the keys that tmux, zellij, kitty,
                              Herdr, WezTerm, Alacritty, Ghostty and iTerm2 left here, each
                              with the command it comes to in Cursio, and the ones that
                              come to none, with the reason (nothing is written; Settings,
                              Appearance, Import adds them to [keys]); --undo puts the
                              config back as it was before the last import (a copy,
                              config.toml.cursio-backup-TIME, is made first)
       cursio omp-config [--machine NAME] [--profile DIR] [--json] list [--tab TAB] | get ID | set ID VALUE... | reset ID
                              read, set and reset the settings of omp (cursio omp-config --help)
       cursio setting [--json] list [--changed] [WORDS...] | get ID | set ID VALUE... | reset ID
                              every setting of the settings file by its id, for a program to read and to write: list says
                              each with what it is now (--changed: only the ones that the file sets), get says one, set
                              writes one as Settings does and refuses a value that the file cannot take (nothing is
                              written then, exit 1), and reset takes it out of the file so that its default answers
                              (cursio setting --help)
       cursio actions [--json]
                              every verb of this command line and every tool of the MCP server, as one list: the name, a
                              line about it, its flags, and whether it takes --json and a Computer; --json prints it for a
                              program to read (cursio actions --help)
";

const HELP_TAIL: &str = "\
Programs started in Cursio keep running when the window is closed; opening it
again brings them back. Settings: \u{2318}, in the window, or
~/.config/cursio/config.toml
";

fn help() -> String {
    if win_help::here() { help_as(true, &config::config_path_text()) } else { help_as(false, "") }
}

/// `help` for a system that is Windows (`windows`) or is not, so that one test says both. Where it is not, the text is what it always was; where it is, it is
/// the same text with the verbs that Windows refuses left out, the phrases that name the Mac said as a PC says them, and the last paragraph naming the
/// key and the file `settings` (`win_help`, w5 of `build208_win_words_and_dead_rows`).
fn help_as(windows: bool, settings: &str) -> String {
    let usage = format!("{HELP_HEAD}{}{}\n{}\n", worktree::USAGE, control::USAGE, control::NOTES);
    if windows { win_help::text(&usage, HELP_TAIL, settings) } else { format!("{usage}{HELP_TAIL}") }
}

/// The words of a command line as text, or why one of them is not: a word that is not UTF-8 (a name that a shell's glob made from a
/// file of another system can be) ended the program with the panic of `std::env::args` and the code 101. Every command here reads its
/// words as text, so one that cannot be read is said, with where it stands, and nothing is done with the rest.
fn cli_words(args: impl Iterator<Item = std::ffi::OsString>) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    for (at, arg) in args.enumerate() {
        match arg.into_string() {
            Ok(text) => out.push(text),
            Err(raw) => return Err(word_not_text(at, raw)),
        }
    }
    Ok(out)
}

/// What is said of the word `at` (from 0) of the command line that is not text.
#[cfg(unix)]
fn word_not_text(at: usize, raw: std::ffi::OsString) -> String {
    use std::os::unix::ffi::OsStrExt as _;
    // Where the word stops being text, and the end of the text before it, are what a person can find the word by.
    let bytes = raw.as_bytes();
    let bad = std::str::from_utf8(bytes).err().map_or(0, |error| error.valid_up_to());
    let before = String::from_utf8_lossy(&bytes[..bad]);
    let after = if bad == 0 { String::new() } else { format!(", after {:?}", graphemes::tail(&before, 20)) };
    let byte = bytes.get(bad).copied().unwrap_or(0);
    format!("word {} of the command line is not valid UTF-8: its byte {} is {byte:#04x}{after}", at + 1, bad + 1)
}

/// The same on Windows, where a word is 16-bit units and has no bytes to give: one that is not text holds half of a pair that has no other
/// half, so what is said is where that stands and the text before it. A replacement character that the word holds itself (a name that was damaged on its way) is text, and is not the place.
#[cfg(windows)]
fn word_not_text(at: usize, raw: std::ffi::OsString) -> String {
    use std::os::windows::ffi::OsStrExt as _;
    let mut before = String::new();
    for unit in char::decode_utf16(raw.encode_wide()) {
        match unit {
            Ok(character) => before.push(character),
            Err(_) => break,
        }
    }
    let after = if before.is_empty() { String::new() } else { format!(", after {:?}", graphemes::tail(&before, 20)) };
    format!("word {} of the command line is not valid Unicode: its character {} is half of a pair{after}", at + 1, before.chars().count() + 1)
}

fn cli_args() -> Vec<String> {
    let words = match cli_words(std::env::args_os().skip(1)) {
        Ok(words) => words,
        Err(message) => {
            eprintln!("cursio: {message}");
            std::process::exit(2);
        }
    };
    let mut out = Vec::new();
    let mut after_dashdash = false;
    for arg in words {
        if !after_dashdash && arg == "--" {
            after_dashdash = true;
            out.push(arg);
        } else if !after_dashdash && arg == "--safe" {
            plugin_host::set_safe_mode(true);
        } else {
            out.push(arg);
        }
    }
    out
}

/// The verb that a word of the window stands for: an automation is what `cursio schedule` runs, a task what `cursio worktree` makes. The
/// command line answers to both words and keeps its own (scripts and `--machine` ask the other computer for the old one).
fn verb_of(word: &str) -> &str {
    match word {
        "automation" => "schedule",
        "task" => "worktree",
        other => other,
    }
}

fn main() {
    // Before anything else is started: a program that Windows will not run is an error that Cursio words, and never a window of the system that waits for a click (b2823).
    os_exec::fail_with_a_code_and_no_window();
    // What kind of program this is, for the engine to ask while it works (`flavour`): told before anything is read (the call above asks nothing of it).
    flavour::set(flavour::Flavour { offscreen: cfg!(feature = "offscreen"), window: cfg!(feature = "gui") });
    // What only a program with a window has (the log, the languages of the system, the regular expressions of a page, the listening to a plugin's folder) is handed to the engine in one call (`host`).
    #[cfg(feature = "gui")]
    host::set(host_gui::hooks());
    // The number of this build and the two tables of the command line are the root's, and the engine asks them where it needs them (`build_stamp`, `cli_hooks`).
    build_stamp::set(BUILD);
    cli_hooks::register(usage_of, |verb| far_verb(verb).is_some());
    // What `cursio import --keys` says of the keys a person has set already is worded by the table of commands, which only a program with a window has: it hands the function over.
    #[cfg(feature = "gui")]
    import::keys_cli::set_remarks(keymap::keys_apply::remarks);
    // ssh runs this program in place of a terminal to put a question to the window (`ssh_ask`): that is all it does then, and no word of it is a verb.
    #[cfg(feature = "gui")]
    if let Some(code) = ssh_ask::askpass_run() {
        std::process::exit(code);
    }
    let args = cli_args();
    // Every command but the window and the server it starts ends quietly, as the commands of a shell do, when what reads its output has gone.
    if !matches!(args.first().map(String::as_str), Some("--daemon") | None) {
        closed_pipe::install();
    }
    if let Some(text) = args.first().filter(|_| asks_for_help(&args[1..])).and_then(|verb| verb_help(verb_of(verb))) {
        print!("{text}");
        std::process::exit(0);
    }
    let verb = args.first().map(String::as_str).map(verb_of);
    // Windows: a verb that is not there yet says so once and leaves with 3, not 1 or 2 (which are what a verb that ran and failed or was misused
    // says); a script that must tell the two apart reads the number. The table is compiled and read on every system (a build of a Mac has no field
    // of it that nothing reads), and it refuses where this is Windows only.
    let screen_diagnostic = verb == Some("screen") && matches!(args.get(1).map(String::as_str), Some("doctor" | "trace"));
    if let Some(shown) = args.first().filter(|shown| cfg!(windows) && !screen_diagnostic && windows_not_yet(verb_of(shown))) {
        eprintln!("{}", windows_refusal(shown));
        std::process::exit(3);
    }
    // A verb of `FAR_VERBS`: with `--machine NAME` Cursio on that computer runs it, and without, this one does.
    if let Some((verb, here)) = verb.and_then(|verb| far_verb(verb).map(|here| (verb, here))) {
        std::process::exit(on_machine(verb, &rest()).unwrap_or_else(|| here(&rest())));
    }
    match verb {
        Some("--daemon") => {
            // Windows: a server that has the token of an administrator is a way up for any program of the person's that can read its key, and every pane of it would have that token
            // too (`os_token`). It ends before it takes the folder, and says what to do.
            #[cfg(windows)]
            {
                if let Err(error) = os_token::refuse_elevated(os_token::is_elevated()) {
                    eprintln!("cursio: session server: {}", crate::io_words::why(&error));
                    std::process::exit(1);
                }
            }
            // `--resume FILE` is the server that takes the place of another build of itself with the panes running (`server_swap`): the file is what the old one handed over.
            let resume = args.iter().position(|word| word.as_str() == "--resume").and_then(|at| args.get(at + 1)).map(std::path::PathBuf::from);
            // The server hands its Threads the folders that the person moved their agents' files to, so it asks the login shell for them as it starts.
            moved_homes::begin();
            let ran = match resume {
                Some(file) => server::run_daemon_resumed(&file),
                None => server::run_daemon(),
            };
            if let Err(error) = ran {
                eprintln!("cursio: session server: {}", crate::io_words::why(&error));
                std::process::exit(1);
            }
        }
        // What this build reads of the file that a server hands over, and the language it speaks: asked by the server that is to turn into it (`server_swap`).
        Some("--resume-formats") => println!("{}", server::resume_formats_line()),
        Some("--stdio") => {
            if let Err(error) = stdio::run() {
                eprintln!("cursio: {}", io_words::why(&error));
                std::process::exit(1);
            }
        }
        Some("--far") => {
            if let Err(error) = far::run() {
                eprintln!("cursio: {}", io_words::why(&error));
                std::process::exit(1);
            }
        }
        Some("--list") => list_panes(),
        Some("voice") => std::process::exit(voice_health(&args[1..])),
        Some("--voice") => voice_report(),
        // `cursio server stop` says it in the same words: it is the same function.
        Some("--kill-server") => std::process::exit(server_cmd::stop()),
        Some("server") => std::process::exit(server_cmd::command(&rest())),
        Some("status") => std::process::exit(hooks::status_command(&rest())),
        // What Claude Code's status line runs once `cursio hooks install claude --usage` has set it: it must be quick, and
        // it must never fail Claude.
        Some("statusline") => std::process::exit(limits::statusline_command()),
        Some("hook") => std::process::exit(hooks::hook_command(&rest())),
        Some("acp") => std::process::exit(acp::command(&rest())),
        // What Codex's chat goes through to be the shared server's client (see `codex_bridge`); the adapter starts the
        // second one in the place of `codex app-server`.
        Some("codex-bridge") => std::process::exit(codex_bridge::command(&rest())),
        Some("app-server") => std::process::exit(codex_bridge::relay(&rest())),
        Some("adapters") => std::process::exit(adapters::command(&rest())),
        Some("browser") => std::process::exit(browser::command(&rest())),
        Some("mcp") => std::process::exit(mcp::command(&rest())),
        Some("screen") => std::process::exit(screen::command(&rest())),
        #[cfg(feature = "gui")]
        Some("rail") => std::process::exit(railstatus::run(&rest())),
        Some("library") => std::process::exit(library_cmd::command(&rest())),
        Some("assistant") => std::process::exit(assistant_cmd::command(&rest())),
        Some("completions") => std::process::exit(completions::command(&rest())),
        Some("uninstall") => std::process::exit(uninstall::command(&rest())),
        Some("report") => std::process::exit(report::command(&rest())),
        Some("actions") => std::process::exit(action_list::command(&rest())),
        Some("setting") => std::process::exit(setting_cli::command(&rest())),
        Some("remarks") => std::process::exit(remarks::command(&rest())),
        Some("import") => std::process::exit(import::command(&rest())),
        Some(command) if control::run_known(command) => {
            std::process::exit(control::run(command, &rest()).unwrap_or(2))
        }
        Some("--version" | "-V") => println!("{}", version_info::version_line()),
        Some("--build") => println!("{}", version_info::build_line()),
        Some("--wire") => println!("{}", version_info::wire_line()),
        Some("--skill" | "skill") => print!("{}", control::skill_markdown()),
        Some("hint") => std::process::exit(hint::command(&rest())),
        Some("--help" | "-h") => print!("{}", help()),
        Some("wake") => std::process::exit(wake::command(&rest())),
        // `cursio cursio://prompt?text=...`: the link of a page, a tracker or a notification, handed over as the one word of the command (the launcher of a PC does it for a link that is pressed there); the
        // window reads it and does what a link does (`open_door::Asked::Link`). It is told from a path by its first letters, before a file of that name could be looked for.
        Some(word) if control::is_link_word(word) => std::process::exit(control::run("open", &args).unwrap_or(2)),
        // `cursio .`, `cursio some/folder` and `cursio some/file`: a word that is no verb and names a path opens it, as `cursio open` does.
        Some(word) if control::is_path_word(word) => std::process::exit(control::run("open", &args).unwrap_or(2)),
        // A task of the Jump List of Windows starts the program with `--dock-action N` (the words that GPUI writes for it): the window that runs does the N-th task of its menu, and with none running the
        // program starts and does it once its window is there (`dock_menu::asked_of_the_window`).
        #[cfg(feature = "gui")]
        Some("--dock-action") => {
            if !dock_menu::asked_of_the_window(&rest()) {
                run_app();
            }
        }
        Some(other) => {
            eprintln!("cursio: unknown option {other}\n\n{}", help());
            std::process::exit(2);
        }
        // `cursio` typed alone in a terminal opens the folder it is in (`cursio open`); started by the Dock or by Finder it opens the window.
        None if control::typed_alone() => std::process::exit(control::run("open", &[]).unwrap_or(2)),
        None => run_app(),
    }
}

/// The verbs that do not run on Windows yet, each with its reason (the table is `verbs.tsv` of `build113`): `screen` and `rail` are about a Mac's own
/// screen and panel, and `--voice` is dictation (Apple's speech). `app-server`, the relay to the Unix socket of the shared Codex server, was one of them and is run now: it goes to
/// the socket that Codex keeps in its home (`codex_bridge`). `browser` was another: it handed Chrome its debugging pipe as the descriptors 3 and 4, a Unix way, and it is run now, with
/// the two handles that Windows lets a child inherit and a job that ends the browser with its host (`browser::win`). Every other verb is files, text or
/// the socket of the server, and is run. They are the verbs of `doctor::windows::NOT_YET`, so that what is refused here and what `cursio doctor` lists
/// as not working yet are the same list.
fn windows_not_yet(verb: &str) -> bool {
    doctor::windows::NOT_YET.iter().any(|row| row.verb == Some(verb))
}

/// The one line that a verb of `windows_not_yet` says on Windows before it leaves with 3. The browser says it in the words that the card in Settings, the panel and the agents' tools use, so that
/// one sentence is met everywhere.
fn windows_refusal(shown: &str) -> String {
    match verb_of(shown) {
        "browser" => format!("cursio: browser: {}", browser::Standing::NotOnThisSystemYet.sentence()),
        _ => format!("cursio {shown} is not available on Windows yet"),
    }
}

#[cfg(feature = "gui")]
fn voice_report() {
    let (config, _) = config::Config::load();
    // `phrases` runs the recognizer of this Mac over two phrases that its own voice says into memory. It asks nobody, and says why where it cannot run (the status is 2).
    if rest().first().is_some_and(|word| word == "phrases") {
        let status = speech::prove(&config.voice.language);
        if status != 0 {
            std::process::exit(status);
        }
        return;
    }
    print!("{}", speech::report(&config.voice.language));
}

#[cfg(not(feature = "gui"))]
fn voice_report() {
    eprintln!("cursio: this build has no window, and no dictation");
    std::process::exit(2);
}

fn voice_health_json(args: &[String]) -> Option<bool> {
    match args {
        [verb] if verb == "health" => Some(false),
        [verb, flag] if verb == "health" && flag == "--json" => Some(true),
        _ => None,
    }
}

fn voice_health(args: &[String]) -> i32 {
    let Some(json) = voice_health_json(args) else {
        eprintln!("usage: cursio voice health [--json]");
        return 2;
    };
    #[cfg(not(feature = "gui"))]
    {
        let _ = json;
        eprintln!("cursio: voice health requires the desktop build");
        3
    }
    #[cfg(feature = "gui")]
    {
        use speech::local::cli_health::{VoiceHealthReport, format_human, to_json};
        let report = match VoiceHealthReport::inspect() {
            Ok(report) => report,
            Err(error) => {
                eprintln!("cursio voice health: {}", io_words::why(&error));
                return 1;
            }
        };
        if json {
            match to_json(&report) {
                Ok(text) => println!("{text}"),
                Err(error) => {
                    eprintln!("cursio voice health: {error}");
                    return 1;
                }
            }
        } else {
            print!("{}", format_human(&report));
        }
        0
    }
}

/// What follows the command on the command line.
fn rest() -> Vec<String> {
    rest_of(&cli_args())
}

/// What follows the verb in `args`, the command line from the verb on.
fn rest_of(args: &[String]) -> Vec<String> {
    let words: Vec<String> = args.iter().skip(1).cloned().collect();
    // These screen commands parse their own help and reject conflicting arguments.
    let own_help = matches!(args, [verb, leaf, ..] if verb_of(verb) == "screen" && matches!(leaf.as_str(), "attended" | "doctor" | "trace"));
    let documented = args.first().is_some_and(|verb| usage_of(verb_of(verb)).is_some());
    if documented && !own_help && words.len() > 1 && asks_for_help(&words) {
        return vec!["--help".to_string()];
    }
    words
}

/// Whether the words after a verb ask for its usage: `--help` anywhere before a `--` (what comes after it is the program's own), or `-h` as
/// the first word. `docs/REFERENCE.md` says that each verb has `--help`; most of the control family had no word for it.
fn asks_for_help(words: &[String]) -> bool {
    words.first().is_some_and(|word| word == "-h") || words.iter().take_while(|word| word.as_str() != "--").any(|word| word == "--help")
}

/// The lines of `cursio --help` that are about one verb: from the line that names it to the next line that names another verb, or to an
/// empty line. A verb with more than one line (`tab new`, `tab go`) has them all.
fn usage_of(verb: &str) -> Option<String> {
    let verb = match verb {
        "list" => "ps",
        "kill" => "close",
        other => other,
    };
    let usage = help();
    let mut text = String::new();
    let mut inside = false;
    for line in usage.lines() {
        // The first line of a usage text that goes on after a `\` has lost its indent.
        if let Some(named) = line.strip_prefix("       cursio ").or_else(|| line.strip_prefix("cursio ")) {
            inside = named.split_whitespace().next() == Some(verb);
        } else if line.trim().is_empty() {
            inside = false;
        }
        if inside {
            text.push_str(line);
            text.push('\n');
        }
    }
    (!text.is_empty()).then_some(text)
}

/// The verbs whose module has no words of its own for `--help`: their help is their lines of `cursio --help`, and for the control family
/// the notes that say what its exit codes are. The flags that are commands by themselves (`--kill-server`, `--list`, `--daemon` ...) are here
/// too: before the audit `cursio --kill-server --help`, typed to read what it does, ended the session server and every pane it ran.
const HELP_FROM_USAGE: &[&str] = &[
    "ps", "list", "whoami", "spawn", "read", "send", "keys", "answer", "wait", "name", "close", "kill", "restart", "notify", "tab", "agent", "status",
    "statusline", "hooks", "machine", "actions", "setting", "--list", "--kill-server", "server", "--daemon", "--stdio", "--far", "--voice", "voice", "run", "workflow", "events", "pane",
];

fn verb_help(verb: &str) -> Option<String> {
    if !HELP_FROM_USAGE.contains(&verb) {
        return None;
    }
    let mut text = usage_of(verb)?;
    if control::run_known(verb) {
        text.push('\n');
        text.push_str(control::NOTES);
    }
    Some(text)
}

/// A verb of `FAR_VERBS` and the function that runs it on this computer (its words after the verb, and the exit it ends with).
type FarVerb = (&'static str, fn(&[String]) -> i32);

/// The verbs that `--machine NAME` hands to Cursio on another computer, each with what runs it here when no computer is named. This is the
/// ONE list: the dispatcher reads it (`far_verb`), and so does the sweep of `computers_tests::sweep`, which holds a shape of failure for
/// each verb that is in it and fails for a verb that is in one and not in the other. Before the list there was an `on_machine` in each arm
/// of the dispatcher, and the far Cursio's words were lost for all eleven of them without any test knowing which they were (`fix129`, F6).
const FAR_VERBS: &[FarVerb] = &[
    ("hooks", hooks::hooks_command),
    ("doctor", doctor::command),
    ("checkpoint", checkpoint::command),
    ("git", gitops::command),
    ("project", project::command),
    ("worktree", worktree::command),
    ("schedule", schedule_cmd::command),
    ("plugin", plugin_cmd::command),
    ("sessions", sessions::command),
    ("account", accounts::command),
    ("omp-config", omp_config::command),
];

/// What runs the verb here, when it is one that `--machine` hands to another computer.
fn far_verb(verb: &str) -> Option<fn(&[String]) -> i32> {
    FAR_VERBS.iter().find(|(name, _)| *name == verb).map(|(_, here)| *here)
}

/// A command that is about the computer it is run on, with `--machine NAME`:
/// Cursio on that machine runs it, and what it prints is printed here. Says how
/// it ended; `None` when no machine was named, and the command is for this one.
fn on_machine(command: &str, rest: &[String]) -> Option<i32> {
    // An automation is made, changed or removed from a pane on this computer only: on another computer the command would run as a person's, with no pane to look at and no card.
    if command == "schedule"
        && let Ok((Some(_), words)) = control::take_machine(rest)
        && let Some(refusal) = schedule_make::far_refusal_here(&words)
    {
        eprintln!("cursio: {refusal}");
        return Some(control::EXIT_REFUSED);
    }
    on_machine_with(&remote::program(), &config::Config::load, command, rest, &mut std::io::stderr())
}

/// `on_machine` with what it asks of the world given: the ssh to run, the way the config is read (and only when a Computer is named: a
/// command that names none has no use for it here) and where the words go, so that a test runs it with a stand-in for each.
///
/// The far Cursio's standard output is this program's own (`remote::exec` hands it down), and what it said on its standard error is written
/// to `err` after it has ended, as it came: a command that fails there fails here in the same words, and its exit code is kept. Only an end
/// that was ssh's own (255, when ssh could not do its part) has no far words to give, and is told in `remote::explain`'s.
fn on_machine_with(
    program: &str,
    load: &dyn Fn() -> (config::Config, Option<String>),
    command: &str,
    rest: &[String],
    err: &mut dyn std::io::Write,
) -> Option<i32> {
    // A write that fails (a closed pipe) is not a reason to stop saying the rest, nor to panic as `eprintln!` would.
    let mut say = |text: &str| {
        let _ = writeln!(err, "{text}");
    };
    let (machine, words) = match control::take_machine(rest) {
        Ok(taken) => taken,
        Err(message) => {
            say(&format!("cursio: {message}"));
            return Some(2);
        }
    };
    let name = machine?;
    let (config, problem) = load();
    if let Some(problem) = problem {
        say(&format!("cursio: {problem}"));
    }
    let machine = match control::find_machine(&config, &name) {
        Ok(machine) => machine,
        Err(message) => {
            say(&format!("cursio: {message}"));
            return Some(2);
        }
    };
    if command == "project"
        && let Some(words) = project::far_wants_a_pane(&words)
    {
        say(&format!("cursio: {words}"));
        return Some(2);
    }
    let mut args = vec![command.to_string()];
    args.extend(words);
    Some(match remote::exec_with(program, &machine, &args, true) {
        // The far shell could not run Cursio: what it said, and where to look, in the Computer's words. The exit is the shell's own.
        Ok(done) if remote::cursio_is_not_there(done.code, &done.stderr) => {
            let _ = writeln!(err, "cursio: {}: {}", remote::one_line(&machine.name), remote::not_there_words(&machine, done.code, &done.stderr));
            done.code
        }
        Ok(done) => {
            let _ = err.write_all(done.stderr.as_bytes());
            done.code
        }
        Err(error) => {
            let _ = writeln!(err, "cursio: {}: {}", remote::one_line(&machine.name), crate::io_words::why(&error));
            1
        }
    })
}

fn list_panes() {
    match server::ask(Request::List) {
        Ok(Some(wire::Reply::Panes(panes))) => {
            if panes.is_empty() {
                println!("no panes");
            }
            for pane in panes {
                println!(
                    "{:>4}  pid {:<7} {:>3}x{:<3} {:<14} {}{}",
                    pane.id,
                    pane.pid,
                    pane.cols,
                    pane.rows,
                    pane.process,
                    pane.cwd.as_deref().unwrap_or("-"),
                    pane.exited
                        .map(|code| format!("  (exited {code})"))
                        .unwrap_or_default(),
                );
                if let Some(status) = &pane.status {
                    println!(
                        "      {} {}",
                        status.state.word(),
                        status.message.as_deref().unwrap_or("")
                    );
                }
            }
        }
        Ok(_) => {}
        Err(error) => {
            eprintln!("cursio: {}", control::server_words(&error));
            std::process::exit(1);
        }
    }
}

#[cfg(feature = "gui")]
fn run_app() {
    // The card of the offer (`recovery`) is this program started again by a start that is held back: it is no start of Cursio, takes no claim on the home and is no one's second window.
    if recovery::is_offer_window() {
        recovery::offer_window();
        return;
    }
    // Windows: a console that was made for the window alone (a double-click, a shortcut, `start`) is let go of before anything else, so that no console
    // window stands beside the app; one that a person typed the program into stays that terminal's (`os_console`). The verbs never come here.
    #[cfg(windows)]
    os_console::let_go_when_alone();
    // Windows: a second Cursio for this home is not a second window and a second icon in the notification area (b1929): it asks the window that runs to come forward, and where that
    // did, it ends here and says nothing. A window that cannot be asked, or does not answer that it did, leaves it to start as it always did. A scripted run is a test and is no one's second.
    // The window that opens holds the claim on the home until it ends (b2596): a second start that comes before the door of the first is open waits for the door, and does not open a window too.
    #[cfg(windows)]
    let _claim = if std::env::var_os("CURSIO_SCRIPT").is_none() {
        match open_door::start() {
            open_door::Start::Forward => return,
            open_door::Start::Window(claim) => claim,
        }
    } else {
        None
    };
    // Windows: the taskbar is told what the program is before the first window is made, so that the pinned icon and the window are one.
    #[cfg(windows)]
    os_identity::set();
    // The folders that the person moved their agents' files to are asked of the login shell now, off this thread, so that the lists that read them have the answer when they look. A scripted run asks nobody.
    if std::env::var_os("CURSIO_SCRIPT").is_none() {
        moved_homes::begin();
    }
    app::run();
}

#[cfg(not(feature = "gui"))]
fn run_app() {
    eprintln!(
        "cursio: this build has no window; it runs the session server for a window \
         on another computer (`cursio --daemon`, `cursio --stdio`).\n\n{}",
        help()
    );
    std::process::exit(2);
}

#[cfg(test)]
mod docs_tests;

#[cfg(test)]
mod words_test;

#[cfg(test)]
mod accent_rules;

#[cfg(test)]
mod dead_rules;

#[cfg(test)]
mod look_rules;

#[cfg(test)]
mod core_rules;

#[cfg(test)]
mod settings_kit_rules;

#[cfg(test)]
mod docs_gif_tests;

#[cfg(test)]
mod outbound_tests;

#[cfg(test)]
mod clock_rules;

#[cfg(test)]
mod panic_rules;

#[cfg(test)]
mod lock_rules;

#[cfg(test)]
mod hostile_readers_tests;

#[cfg(test)]
mod cli_contract_tests;

#[cfg(all(test, feature = "gui"))]
mod scale_audit_tests;

#[cfg(test)]
mod words_insiders_tests;

#[cfg(test)]
mod computers_tests;

#[cfg(test)]
mod agent_files_tests;

#[cfg(test)]
mod release_version_tests;

#[cfg(test)]
mod workflow_tests;

#[cfg(test)]
mod term_combining_tests;

#[cfg(test)]
mod win_rules;

#[cfg(test)]
mod release_floor_tests;

#[cfg(test)]
mod gitignore_tests;

#[cfg(test)]
mod tree_tests;

#[cfg(test)]
mod win_image_tests;

#[cfg(test)]
mod tree_hygiene_tests;

#[cfg(test)]
mod line_end_tests;

#[cfg(test)]
mod docs_voice_tests;

// What a plugin that checks a turn at its end says, and what the host makes of it (`b1508`): the rules that need no server and no process.
mod turn_check;

#[cfg(test)]
mod pinned_strings_tests;

#[cfg(test)]
mod build_stamp_tests;

#[cfg(test)]
mod places_followups_tests;

// The token that the standalone server runs with on Windows: a reduced copy of an elevated program's own, and the check that the server makes of its own (`b2447`).
#[cfg(any(windows, test))]
mod os_token;

// What Windows ends a program with when it crashes or cannot be loaded, said in hex and in words (`b2228`): a plain table, so that a test on any system holds it.
#[cfg(any(windows, test))]
mod win_exit_words;
// The key that takes a picture of the window in front, of any app, into the draft of the Thread (`b2604`). A Mac's: a PC has no such key yet. Written as
// `not(all(windows, not(test)))`, which is `any(not(windows), test)`: the lint of the clocks takes a file whose `mod` line has the bare word `test` for a test's file.
#[cfg(all(feature = "gui", not(all(windows, not(test)))))]
mod window_capture;
// What goes along with a capture of a window: the app, the title of the window and, where it was switched on, the words that it shows (b2604).
#[cfg(feature = "gui")]
mod glimpse;
// The menu on the app's icon (`b2579`): the Dock menu of a Mac and the Jump List of Windows, with New Thread and New Terminal, the agents that wait and the recent projects.
#[cfg(feature = "gui")]
mod dock_menu;
// What Spotlight is given of the Threads of this Mac, and what a press on a result of it does (`b2583`).
#[cfg(all(feature = "gui", target_os = "macos"))]
mod spotlight;
// The `cursio://` links that the system hands to the app (`b3637`): the words of a prompt for a new Thread, a pull request to review, and an MCP server for the form of Customize that adds one.
mod deeplink;
#[cfg(all(test, feature = "gui"))]
mod deeplink_tests;
// The link of a Thread (b3588, b3634): `cursio://thread?agent=KEY&session=ID`, and the N-th message of the person in it.
#[cfg(all(test, feature = "gui"))]
mod deeplink_thread_tests;
// The folder and the agent of a link (b2578): `cursio://open?folder=PATH` and `cursio://prompt?agent=KEY&text=WORDS`.
#[cfg(all(test, feature = "gui"))]
mod deeplink_open_tests;
// What the Services menu hands over, read as strictly as a link is: the words that were selected and the files that were picked (b2582).
#[cfg(all(test, feature = "gui"))]
mod deeplink_services_tests;
// `cursio://settings` and `cursio://diagnostics` (b5156): the links that open the settings without a row.
#[cfg(all(test, feature = "gui"))]
mod deeplink_verbs_tests;
#[cfg(all(test, feature = "gui"))]
mod open_paths_links_tests;
// The folder that a Thread with no project works in (`scratch_threads`): where it is, how it is named, made and taken away.
mod thread_scratch;
// What the list of tabs at the side remembers of each tab for its sorts (`list_sort`).
#[cfg(feature = "gui")]
mod list_memory;
// What Cursio keeps on disk between runs, counted by kind, for the Diagnostics page of the settings (b3375).
#[cfg(feature = "gui")]
mod storage;
// What the page that sets this PC up as a Computer stands on: the look at the PC, and the four steps that it makes (b2449). The window is the one caller, and nothing in it is a sentence that a person reads: its texts
// are commands for PowerShell, the values that a look reads, and the codes of what the page says, so it is no module of the window for the lint of the words.
#[cfg(any(feature = "gui", test))]
mod pc_setup;
// Going back through the tape of an agent's pane (b1703): what the window holds of it and how the screen of an earlier time is drawn.
#[cfg(feature = "gui")]
mod replay;
#[cfg(feature = "gui")]
mod replay_ui;
// The quick terminal: ONE terminal in a panel over any app, with a key of its own (`quick_terminal.rs`).
#[cfg(feature = "gui")]
mod quick_terminal;
// What a person typed to find a file, read against a list of paths (the Files panel and the `@` offer of a Thread's field): plain work on paths, split out of `files`.
#[cfg(any(feature = "gui", test))]
mod file_find;
// What a tab is called (the name a person types, the title a program sets, and whether a title is only the agent's own): plain text work, split out of `tabs`.
#[cfg(any(feature = "gui", test))]
mod tab_names;
// What a parent's row says when the server refused to start an agent for it, and what the note means: plain text work, split out of `family`.
#[cfg(any(feature = "gui", test))]
mod refusal_words;
// What a conversation says while it goes back to a session, when it cannot, and when its agent has ended, as words and facts with no drawing in them: split out of `chat_states`, which draws them.
#[cfg(any(feature = "gui", test))]
mod thread_states;
// The tests of the command line that name the root's own tables (`help`, `usage_of`, `far_verb`): the root's test folder, `src/cli_tests/`.
#[cfg(test)]
mod cli_tests;
// What the settings, the first screen and the notices of the window say about the computer, read from their source: the tests of `os_words` that name files of the window.
#[cfg(test)]
mod os_words_pages_tests;
// Reads of a folder that may stand still (a mount that does not answer), made off the window's thread so that the window keeps drawing and answering keys: the list of the files beside a crumb and the path page.
#[cfg(feature = "gui")]
mod read_later;
// `cursio automation add|edit|remove`: what an agent asks of the person, and what a person's own command writes to the config.
mod schedule_make;
// Why a press that does nothing says so: one table of the sentences, with the places that say them, and the test that keeps its form.
#[cfg(any(feature = "gui", test))]
mod reasons;

// Where new work of a Manager may go when the person allowed more than one Computer: the judging of each, the assignments on disk and the steps that place them (`dispatch.rs`).
mod dispatch;

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeMap, BTreeSet};

    /// What the usage text says of each verb: the lines from the one that names it (seven spaces, `cursio`, the verb) to the
    /// next that names one, joined. A verb that has two lines (`agent start`, `agent prompt`) has both.
    fn blocks_of(usage: &str) -> BTreeMap<String, String> {
        let mut blocks: BTreeMap<String, String> = BTreeMap::new();
        let mut current: Option<String> = None;
        for line in usage.lines() {
            // The first line of a usage text that goes on after a `\` has lost its indent.
            if let Some(rest) = line.strip_prefix("       cursio ").or_else(|| line.strip_prefix("cursio ")) {
                let verb = rest.split_whitespace().next().unwrap_or("").to_string();
                // `cursio ... --machine NAME` is about all of them.
                current = (!verb.starts_with("...")).then_some(verb);
            } else if line.trim().is_empty() {
                current = None;
            }
            if let Some(verb) = &current {
                let block = blocks.entry(verb.clone()).or_default();
                block.push_str(line);
                block.push('\n');
            }
        }
        blocks
    }

    /// The words of a text, as runs of letters, digits and dashes.
    fn tokens(text: &str) -> Vec<&str> {
        text.split(|ch: char| !(ch.is_ascii_alphanumeric() || ch == '-')).filter(|token| !token.is_empty()).collect()
    }

    #[test]
    fn main_the_usage_text_and_the_completions_name_the_same_verbs() {
        let usage = help();
        let in_usage: BTreeSet<String> = blocks_of(&usage).into_keys().collect();
        let in_list: BTreeSet<String> = completions::VERBS.iter().map(|verb| verb.name.to_string()).collect();
        let missing: Vec<_> = in_usage.difference(&in_list).collect();
        let extra: Vec<_> = in_list.difference(&in_usage).collect();
        assert!(missing.is_empty(), "in the usage text and not in completions::VERBS: {missing:?}");
        assert!(extra.is_empty(), "in completions::VERBS and not in the usage text: {extra:?}");
    }

    #[test]
    fn main_an_automation_is_a_schedule_and_a_task_a_worktree_on_the_command_line() {
        assert_eq!(verb_of("automation"), "schedule");
        assert_eq!(verb_of("task"), "worktree");
        // every other word is left as it was: the verbs the two stand for, and the ones that only look like them
        for word in ["schedule", "worktree", "tasks", "automations", "git", "--machine", ""] {
            assert_eq!(verb_of(word), word);
        }
        // the aliases are said beside the verb they stand for, and are no verbs of their own for the completions
        let usage = help();
        let blocks = blocks_of(&usage);
        assert!(blocks["schedule"].contains("`cursio automation` is the same"), "{}", blocks["schedule"]);
        assert!(blocks["worktree"].contains("`cursio task` is the same command"), "{}", blocks["worktree"]);
        assert!(!blocks.contains_key("automation") && !blocks.contains_key("task"));
    }

    #[test]
    fn main_what_the_completions_offer_after_a_verb_is_in_its_usage_and_the_reverse_for_flags() {
        let usage = help();
        let blocks = blocks_of(&usage);
        for verb in completions::VERBS {
            let block = tokens(&blocks[verb.name]);
            for word in verb.then {
                assert!(block.contains(word), "{}: the usage text does not say `{word}`", verb.name);
            }
            // A flag the completions know is a flag the command line has, said somewhere in the usage text, or in the text that the usage sends the reader to:
            // for `plugin` it names the subcommands and says that `cursio plugin --help` has the flags of each, so that text counts as well. Mended to the new
            // fact (b5058): the completions offer the flags of `plugin new`, `build`, `install`, `update` and `search` since, and the usage says them there only.
            let sent_to = if verb.name == "plugin" { plugin_cmd::usage_on(win_help::here()) } else { String::new() };
            for flag in verb.flags {
                assert!(tokens(&usage).contains(flag) || tokens(&sent_to).contains(flag), "{}: no `{flag}` in the usage text", verb.name);
            }
            // And every flag the usage text gives a verb is offered for it.
            for word in block.iter().filter(|word| word.starts_with("--") && word.len() > 2 && **word != verb.name) {
                assert!(verb.flags.contains(word), "{}: the usage text has {word}, the completions do not", verb.name);
            }
        }
    }

    #[test]
    fn main_cursio_rig_is_an_unknown_command_with_the_usage_line() {
        assert!(!control::run_known("rig"));
        assert_eq!(control::run("rig", &[]), None);
        let usage = help();
        assert!(!blocks_of(&usage).contains_key("rig"), "{usage}");
        assert!(!blocks_of(&usage).contains_key("manager"), "{usage}");
        // The main dispatch prints `cursio: unknown option <word>\n\n<help>` and exits 2 for any unknown command.
        let out = format!("cursio: unknown option rig\n\n{usage}");
        // Mended to the new fact: the about line of the help says what Cursio is as the package does, and no longer "a terminal workspace".
        assert!(out.starts_with("cursio: unknown option rig\n\ncursio: an agentic development environment for coding agents\n\nusage: cursio"), "{out}");
    }
}
