//! The session server, command implementations and shared models. The desktop supplies its services through host.

// The window's words in the language a person chose: `tr!`, `tr_f!`, `tr_n!`. It is the first module because a macro is seen only by the modules
// that come after it.
#[macro_use]
#[path = "../../src/i18n.rs"]
pub mod i18n;

// The session server, and the protocol it is spoken to in.
pub mod accounts;
pub mod acp;
pub mod appearance;
pub mod activity;
pub mod agent_sense;
pub mod agent_sheet;
pub mod agents;
pub mod agents_health;
pub mod ask;
pub mod asked;

// The search of the tasks that assistants gave to other agents (`assistant_find.rs`), which the palette's prefix `=` looks through, and what it finds and the door it is looked through by (`task_find.rs`).
pub mod assistant_find;
pub mod task_find;

// The command that an assistant's own tools run to ask for work to be handed to another agent, and the file it leaves for the window to read (`assistant_cmd.rs`, `assistant_hand.rs`).
pub mod assistant_cmd;
pub mod assistant_hand;
pub mod assistant_availability;

// What an assistant may hand to another agent: the preview a person says yes to, the rights they give and the rules they keep (`assistant_grants.rs`).
pub mod assistant_grants;

// The work that an assistant hands to another agent, and the file it is kept in (`assistant_tasks.rs`).
pub mod assistant_tasks;

// The local assistant card and the session server share the decision and trigger records.
pub mod assistant_memory;
pub mod assistant_triggers;

// The assistants a person keeps, and the file they are kept in (`assistants.rs`): the window's sheet, the sidebar lines and the `@` of a Thread read them, and the session server builds them too.
pub mod assistants;
pub mod assistant_rooms;
pub mod assistant_skills;
#[path = "browser/mod.rs"]
pub mod browser_protocol;
pub mod build_stamp;
pub mod chat;
pub mod chat_kept;
pub mod chat_options;
pub mod chat_restart;
pub mod checkpoint;
pub mod chrome_buttons;
pub mod cited;
pub mod cli_hooks;
pub mod closed_pipe;
pub mod cmdblocks;
pub mod codex_bridge;
pub mod codex_hooks;

// Two panes of different tabs shown side by side in a tab of their own for a while, and the way back (`compare.rs`, `workspace/compare.rs`).
pub mod compare;
pub mod complete;
pub mod completions;
pub mod config;
pub mod config_edit;
pub mod control;
pub mod deed_voice;
pub mod diff;
pub mod disk;
pub mod doctor;
pub mod elapsed;
pub mod elicit;
pub mod excerpt;
pub mod facts;
pub mod far;
pub mod far_path;
pub mod figures;
pub mod firstrun;
pub mod flavour;
pub mod fold;

// What a paste is made of when it is typed into a program, and what the card of a paste that waits shows of it: the control characters left out, the hidden ones written by their code.
pub mod paste_safe;
pub mod code_fence;
pub mod fuzzy;
pub mod font_cells;
pub mod font_face;
pub mod resize_look;
pub mod fence;
pub mod gitops;
pub mod graphemes;

// Pictures that stand beside the words they belong to: the plain part of placing them (`inline_media.rs`), used by the Thread and by the engine.
pub mod inline_media;

// JSON that a tool printed, set out over lines and read as a tree: the engine spreads a result that is one line, the Thread folds it (`chat_ui/json_tree.rs`).
pub mod json_fold;
pub mod handoff;

// What an agent is told about Cursio, built once for every place that tells it (the hook's note, a Thread, the tool server, the skill): `briefing.rs`.
pub mod briefing;
pub mod hint;
pub mod history;
pub mod hooks;
pub mod host;
pub mod import;
pub mod install;
pub mod issue_ref;
pub mod io_words;
pub mod error_line;

// The folders that a person moved their agents' files to with a variable of their shell: asked of the login shell, once (`moved_homes.rs`).
pub mod moved_homes;
pub mod os_paths;
pub mod os_fs;
pub mod os_shell;
pub mod os_exec;
pub mod os_fonts;
pub mod os_console;
pub mod kept_pictures;
pub mod log_tidy;
pub mod customize;
pub mod library;
pub mod library_cmd;
pub mod library_import;
pub mod library_mcp;
pub mod library_skills;

// The file of the message that waits for a moment the person chose (`later_kept.rs`).
pub mod later_kept;
pub mod limits;
pub mod manager;
pub mod manager_notes;
pub mod marks;
pub mod os_pty;
pub mod os_conpty;
pub mod os_process;
pub mod mcp;
pub mod mcp_http;
pub mod mcp_setup;
pub mod menu;
pub mod motion_flags;
pub mod osc;
pub mod outside;

// The arithmetic of arranging panes from a command line (`cursio pane split|move|swap|resize`): the room for a split, the divider that a resize moves.
pub mod pane_arrange;

// The end of what a program printed that a read left unfinished (a letter, a sequence, a string), which a window that is shown the pane is sent after its picture.
pub mod pane_tail;
pub mod pane_tape;

// A line of JSON that a program written in JavaScript wrote with half of a letter in a string (`"\ud83d"`), which `serde_json` refuses: read with the replacement character in its place.
pub mod lone_halves;

// What a program said, read without waiting for a pipe that something it started holds open after it (the ask of the login shell, `agents::login_shell_output`).
pub mod pipe_drain;

// The Luau of the plugins that draw in the window: one VM for each plugin, on a thread of its own. The engine is the `luau` feature, a default one beside `gui`, and not in the server.
// `cursio plugin check` runs it (`plugin_check`), and so does the window (`luau_window`).
#[cfg(feature = "luau")]
pub mod luau_host;

// A plugin that acts on the words that a person chose in a Thread: a line of the menu of selected words or of a message, a rewrite of the draft, and the preview that stands before either is done.
#[cfg(feature = "gui")]
pub mod plugin_action;
pub mod plugin_build;
pub mod plugin_check;
pub mod plugin_cmd;
pub mod plugin_customize;
pub mod plugin_host;
pub mod plugin_included;
pub mod plugin_install;
pub mod plugin_message;
pub mod plugin_proto;
pub mod plugin_scaffold;
pub mod plugin_scaffold_visual;
pub mod plugin_scenes;
pub mod plugin_toast;
pub mod plugins;
pub mod procinfo;
pub mod profiles;
pub mod progress;
pub mod program_status;
pub mod project;
pub mod project_folders;
pub mod projects;
pub mod pty;
pub mod remote;
pub mod report;
pub mod remote_update;
pub mod remote_windows;

// The folders of the builds on Windows, and the update that a window makes of itself in them (build238): the window is the one caller.
#[cfg(any(feature = "gui", test, test_support))]
pub mod win_install;

// Whether a build has had a window that worked, written down at each start before anything of the person's is loaded, and the way out that is offered for a build that never gets to one: `app::run` is the one caller.
#[cfg(any(feature = "gui", test, test_support))]
pub mod launch_record;

// The version that a restart was begun into, so that a build that never worked is not started again by itself: the card of the update is the one caller.
#[cfg(any(feature = "gui", test, test_support))]
pub mod update_tried;
pub mod win_git;
pub mod win_help;
pub mod transfer;
pub mod running;
pub mod runs;
pub mod schedule;
pub mod schedule_agent_word;
pub mod schedule_check;
pub mod schedule_cmd;
pub mod scheduler;
pub mod screen;
pub mod scrollback_kept;
pub mod scrollsave;

// The rules of one message that waits for a moment the person chose (`send_later.rs`).
pub mod send_later;
pub mod send_policy;
pub mod sends_kept;
pub mod server;
pub mod server_cmd;
pub mod sessions;
pub mod session_index;
pub mod sha256;
pub mod shellint;
pub mod sign_in_refused;

// Whether this computer slept, read from two clocks: what the file connection and the forwards ask for themselves after a sleep.
pub mod slept;
pub mod snapshot;
pub mod ssh_agent;

// What ssh asks while a Computer is reached, answered in the window: the hub, and the program that ssh runs in place of a terminal (b4036).
pub mod ssh_ask;
pub mod start_folder;
pub mod start_prompt;
pub mod stdio;
pub mod stop_watch;
pub mod suggest;
pub mod typeahead;
pub mod term_images;
pub mod text_find;
pub mod thread_theme;
#[cfg(any(feature = "gui", test, test_support))]
#[path = "voice/turns/press.rs"]
pub mod press_order;

// The desktop and the Codex subscription interpret spoken controls the same way on every platform.
#[path = "voice/turns/control.rs"]
pub mod voice_control;
pub mod thread_usage;
pub mod tsp;
pub mod tsp_cards;
pub mod ttyio;
pub mod vendors;
pub mod wait_ladder;
pub mod waiting;
pub mod welcome;
pub mod window_log;
pub mod crash_file;
pub mod wire;
pub mod worker_word;
pub mod worktree;
pub mod zone;
pub mod catalogue;
pub mod wake;
pub mod omp_config;
pub mod atomic_file;
pub mod unpoisoned;
pub mod cursor_store;
pub mod thread_titles;
pub mod peer;
pub mod adapters;
pub mod switch_timeline;
pub mod command_link;
pub mod open_door;
pub mod answer_files;
pub mod helper_worktree;
pub mod notify_verb;

// The tabs of a project kept under a name and put back by it (`named_layouts.rs`, `workspace/layouts.rs`).
pub mod named_layouts;
#[cfg(feature = "gui")]
pub mod chat_offer;
#[cfg(any(feature = "gui", test, test_support))]
pub mod chat_branch;
#[cfg(feature = "gui")]
pub mod chat_tools;

// A readout of how the window starts, on request (`CURSIO_START_LOG`): the first frame, the tabs, the list of sessions, the folders listened to.
#[cfg(feature = "gui")]
pub mod start_log;

// What is asked of a person's folder on the thread that draws the window is asked on a thread of its own and waited for a moment (a share that never answers). The engine's own files ask it too
// (`os_fs::asked_in_time`), so it is built in every shape of the program.
pub mod stuck_disk;

// What the disk says of the paths that a list is made of (the lists of recent paths, the list of projects), asked together and away from the window's thread: the file is in `recent_paths/`, and the list of projects
// (`projects::listed`) is built in every shape of the program, so the module is too.
#[path = "recent_paths/seen.rs"]
pub mod disk_seen;
#[cfg(feature = "gui")]
pub mod hotkey;
pub mod layout;
pub mod machine_order;
pub mod memory;
#[cfg(feature = "gui")]
pub mod pricing;
pub mod schedule_words;

// The local socket of the session server, and the turn on a file, for every system (Windows has no Unix socket in the standard library).
pub mod os_socket;

// The zone of the clock and the CPU time of a thread, asked of each system its own way (a Windows `tm` has no offset from UTC).
pub mod os_time;

// What Windows says of a thread, a file, a socket and a program, by calls that are declared by hand: the Windows side of what a Unix's libc says in one call.
// The window asks for some of these and the session server for the rest: a build of one leaves the re-exports of the other unused (the calls themselves are covered by the allow of dead code that opens this file).
#[cfg(windows)]
#[cfg_attr(not(feature = "gui"), allow(unused_imports))]
pub mod os_query;
pub mod small_jobs;

// The words that a system says its own way where the window says one thing on every system (a Mac says Quit, Windows says Exit): one function for each, so that no place keeps a copy.
// It is in the headless shape too: the doctor and the import of another terminal's keys say some of them.
#[path = "../../src/os_words.rs"]
pub mod os_words;
pub mod git_pace;
#[cfg(feature = "gui")]
pub mod watch;
pub mod loadmeter;
pub mod update_version;
pub mod update_check;
pub mod known_bad_file;
pub mod lineage;
pub mod workflow_run;

// `cursio actions`: every verb and every MCP tool as one list (`src/actions.rs` is the window's own actions) (build105, t7).
pub mod action_list;

// What a terminal would act on in a stranger's text, read by ONE grammar for the places that read it.
pub mod escapes;

// The models of an agent that no Thread of the window has run, read for the first menu's tab of that agent (build322). It is of the window's build by its own first line.
pub mod models_probe;

// The models that a Thread of this Computer heard from its agent, by the agent and its account, for the question whether work that names a model fits here (`dispatch::real::fit_here`).
pub mod models_said;

// The dotenv file of a project's folder, that the tool which asks a person for a secret writes: private, whole or not at all, the lines it did not write kept.
pub mod dotenv;

// `cursio setting`: every setting of the settings file by its id, to read and to write from a program (b3520).
pub mod setting_cli;

// The remark key of a trial window and `cursio remarks`: the state of the window kept beside a line of words, under `~/.cursio-remarks/`.
pub mod remarks;

// What a plugin that checks a turn at its end says, and what the host makes of it (`b1508`): the rules that need no server and no process.
pub mod turn_check;

// The token that the standalone server runs with on Windows: a reduced copy of an elevated program's own, and the check that the server makes of its own (`b2447`).
#[cfg(any(windows, test, test_support))]
pub mod os_token;

// What Windows ends a program with when it crashes or cannot be loaded, said in hex and in words (`b2228`): a plain table, so that a test on any system holds it.
#[cfg(any(windows, test, test_support))]
pub mod win_exit_words;

// The `cursio://` links that the system hands to the app (`b3637`): the words of a prompt for a new Thread, a pull request to review, and an MCP server for the form of Customize that adds one.
pub mod deeplink;

// The folder that a Thread with no project works in (`scratch_threads`): where it is, how it is named, made and taken away.
pub mod thread_scratch;

// What a person typed to find a file, read against a list of paths (the Files panel and the `@` offer of a Thread's field): plain work on paths, split out of `files`.
#[cfg(any(feature = "gui", test, test_support))]
pub mod file_find;

// What a tab is called (the name a person types, the title a program sets, and whether a title is only the agent's own): plain text work, split out of `tabs`.
#[cfg(any(feature = "gui", test, test_support))]
pub mod tab_names;

// What a parent's row says when the server refused to start an agent for it, and what the note means: plain text work, split out of `family`.
#[cfg(any(feature = "gui", test, test_support))]
pub mod refusal_words;

// What a conversation says while it goes back to a session, when it cannot, and when its agent has ended, as words and facts with no drawing in them: split out of `chat_states`, which draws them.
#[cfg(any(feature = "gui", test, test_support))]
pub mod thread_states;

// `cursio automation add|edit|remove`: what an agent asks of the person, and what a person's own command writes to the config.
pub mod schedule_make;

// Why a press that does nothing says so: one table of the sentences, with the places that say them, and the test that keeps its form.
#[cfg(any(feature = "gui", test, test_support))]
pub mod reasons;

// Where new work of a Manager may go when the person allowed more than one Computer: the judging of each, the assignments on disk and the steps that place them (`dispatch.rs`).
pub mod dispatch;

#[cfg(any(test, test_support))]
#[path = "../../src/testkit/shared.rs"]
pub mod testkit;
