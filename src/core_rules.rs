//! The engine does not name the window, and this test reads the sources for what says otherwise, as `look_rules` does for the look.
//!
//! Cursio is two things in one package. The ENGINE is what runs with no window: the session server, the agents' protocols, the files and
//! the commands. The WINDOW is everything that draws. A window may use the engine as it likes; the engine may not name the window, because
//! the day the engine is a package of its own it cannot, and every place where it does is a place to mend first. Every module that
//! `main.rs` declares is on one of the two sides (`CORE` and `WINDOW` below; a module that only tests are built with has none), and
//! the production text of every file of a CORE module (what is left when each item of a test, whatever its indentation, is taken out;
//! comments and the text of strings are not read) is looked at for five things:
//!
//! - `crate::NAME` where NAME is a module of the window (`Kind::Window`), or is no module at all: a name that `main.rs` itself holds
//!   (`Kind::Root`), or a macro that is exported to the root (`Kind::Macro`);
//! - `feature = "gui"` or `feature = "offscreen"` in an attribute, which makes the code exist in one shape of the build only
//!   (`Kind::Gate`), or in `cfg!` (`Kind::GateRead`), which makes it say different things in two shapes;
//! - a line that names `gpui` or `gpui_kit` (`Kind::Gpui`);
//! - `env!("CURSIO_BUILD")` or `env!("CARGO_MANIFEST_DIR")` outside tests (`Kind::Env`): a number that only the build script knows, and a place
//!   that only this package has.
//!
//! What the engine still says about the window is in `ALLOWED`: a file, what kind, how many, and what takes it out. The table only gets
//! shorter: a file that says MORE than its row fails, and so does a row that says more than its file (lower it, or take it out). The exported
//! macros stay; they are paths into the engine's own root.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[path = "core_rules/scan_tests.rs"]
mod scan_tests;
#[path = "core_rules/test_edges.rs"]
mod test_edges;
#[path = "core_rules/test_edges_tests.rs"]
mod test_edges_tests;
#[path = "core_rules/unwrapped_locks_tests.rs"]
mod unwrapped_locks_tests;

/// The modules that are the engine. A module that a test is built with (`#[cfg(test)]`) is on neither side. `small_jobs`, `chat_kept`, `thread_scratch`,
/// `ssh_ask` and `git_pace` are plain data and files that the engine itself reads and that name nothing of a window, so they are on this side. `watch` is
/// still declared under `feature = "gui"` in `main.rs` (the libraries that listen to a folder are the window's), and the engine reaches it through `host`. `os_query` (what Windows says of a
/// thread, a file, a socket and a program) is asked for by the engine (`config`, `os_socket`) as much as by the window, so it is on this side; the one gate that it had, which lets a build with no
/// window leave unused the calls that only the window asks for, stands on its line in `main.rs`.
/// Some modules stand here that only the window asks for, because they are plain text and files with no window in them: the chores of an agent's page and of the
/// library (`agent_sheet`, `customize`, `library_*`, `omp_config`, `suggest`, `schedule_*`), the prices (`pricing`), the tools of a chat (`chat_tools`), the finder of a
/// file (`file_find`), the names of a tab (`tab_names`), the words of a refusal (`refusal_words`), the words of the Thread's states (`thread_states`), the offers of the field (`chat_offer`), the keys of the system-wide
/// hotkey (`hotkey`), the installer layout on Windows (`win_install`), the readout of how the window starts (`start_log`: a clock and a file, which `watch` writes a step to) the
/// question that a stuck folder is asked on a thread of its own (`stuck_disk`: a thread and a channel) and what the disk says of the paths that a list
/// is made of (`disk_seen`: a lock and a map; its file stands in the folder of `recent_paths`) and the folders that a person moved their agents' files to with a variable of their shell (`moved_homes`: asked of the login shell once). Their gates in `main.rs` are the window's to lift when the engine is a package of its own.
const CORE: &[&str] = &[
    "accounts", "acp", "action_list", "activity", "adapters", "agent_sense", "agent_sheet", "agents", "agents_health",
    "answer_files", "appearance", "ask", "asked", "assistant_availability", "assistant_cmd", "assistant_find", "assistant_grants", "assistant_hand", "assistant_memory", "assistant_rooms", "assistant_skills", "assistant_tasks", "assistant_triggers", "assistants", "atomic_file", "briefing", "browser", "build_stamp", "catalogue",
    "chat", "chat_kept", "chat_offer", "chat_options", "chat_restart", "chat_tools", "checkpoint", "chrome_buttons",
    "cited", "cli_hooks", "closed_pipe", "cmdblocks", "code_fence", "codex_bridge", "codex_hooks", "command_link", "complete", "completions",
    "config", "config_edit", "control", "crash_file", "cursor_store", "customize", "deed_voice", "deeplink", "diff", "disk", "disk_seen", "dispatch", "doctor",
    "dotenv", "elapsed", "elicit", "error_line", "escapes", "excerpt", "facts", "far", "far_path", "fence", "figures", "file_find",
    "firstrun", "flavour", "fold", "font_cells", "font_face", "fuzzy", "git_pace", "gitops", "graphemes", "handoff",
    "helper_worktree", "hint", "history", "hooks", "host", "hotkey", "i18n", "import", "inline_media", "install", "io_words",
    "issue_ref", "json_fold", "kept_pictures", "known_bad_file", "layout", "library", "library_cmd", "library_import",
    // The pure parts of the layouts of a project and of two panes shown side by side, which work on `layout`: they run with no window.
    "compare", "named_layouts",
    "later_kept", "library_mcp", "library_skills", "limits", "lineage", "loadmeter", "log_tidy", "lone_halves", "luau_host", "machine_order",
    "manager", "manager_notes", "marks", "mcp", "mcp_http", "mcp_setup", "memory", "menu", "models_probe", "models_said",
    "motion_flags", "moved_homes", "notify_verb", "omp_config", "open_door", "os_conpty", "os_console", "os_exec", "os_fonts", "os_fs",
    "os_paths", "os_process", "os_pty", "os_query", "os_shell", "os_socket", "os_time", "os_token", "os_words", "osc", "outside",
    "pane_arrange", "pane_tail", "pane_tape", "paste_safe", "peer", "pipe_drain", "plugin_action", "plugin_build", "plugin_check", "plugin_cmd", "plugin_customize", "plugin_host", "plugin_included",
    "plugin_install", "plugin_message", "plugin_proto", "plugin_scaffold", "plugin_scaffold_visual", "plugin_scenes", "plugin_toast", "plugins", "pricing",
    "procinfo", "profiles", "program_status", "progress", "project", "project_folders", "projects", "pty", "reasons", "refusal_words", "remarks",
    "remote", "remote_update", "remote_windows", "report", "resize_look", "running", "runs", "schedule",
    // `schedule_check` runs the free check of an Automation (a program, read by what it printed) and `schedule_make` reads `cursio automation add|edit|remove` and writes the config: the scheduler, the session
    // server and the command line ask for them, and neither draws or reads a window.
    "schedule_agent_word", "schedule_check", "schedule_cmd", "schedule_make", "schedule_words", "scheduler",
    "screen", "scrollback_kept", "scrollsave", "send_later", "send_policy", "sends_kept", "server",
    "server_cmd", "session_index", "sessions", "setting_cli", "sha256", "shellint", "sign_in_refused", "slept", "small_jobs", "snapshot",
    "ssh_agent", "ssh_ask", "start_folder", "start_log", "start_prompt", "stdio", "stop_watch", "stuck_disk", "suggest",
    "switch_timeline", "tab_names", "task_find", "term_images", "text_find", "thread_scratch", "thread_states", "thread_theme", "thread_titles",
    "thread_usage", "transfer", "tsp",
    "tsp_cards", "ttyio", "turn_check", "typeahead", "unpoisoned", "update_check", "update_version", "vendors", "wait_ladder", "waiting", "wake",
    "watch", "welcome", "win_exit_words", "win_git", "win_help", "win_install", "window_log", "wire", "worker_word",
    "workflow_run", "worktree", "zone",
];

/// The modules that are the window. `agent_page`, `uninstall` and the twenty that stand with them (`highlight`, ...) have no gate in `main.rs` and are drawn or
/// read by the window alone, so they are on this side whatever the build says; so is `diag_live`, the logic of the cards of the Diagnostics page, which only a
/// program with a window has. `pressure` (what reads the load of the machine) is built for the tests only since the chip that showed it went, so it is on neither
/// side, and the disk-image installer that `install_from_image` was is gone.
const WINDOW: &[&str] = &[
    "access", "acp_registry", "actions", "agent_page", "agent_row", "agent_update_run", "alt_click", "app", "assets", "assistant_notifications", "assistant_space",
    "backdrop", "blocks", "call_panel", "caption", "cede", "chat_branch", "chat_checkpoint", "chat_checkpoint", "chat_msgs", "chat_states", "chat_ui", "code_look",
    "compose", "computer_looks", "connection_help", "controls", "copy_flash", "copy_mode", "cursor_kit", "design", "diag_live", "diary",
    "dictation", "dock_icon", "dock_menu", "draft_editor", "echo_ahead", "editor", "element", "empty_steps", "family", "farwatch", "field",
    "file_icon_colour", "files", "files_list", "find_kit", "findbar", "font_smoothing", "forced_palette", "forward",
    "frame_log", "frame_watch", "given_folders", "glass", "glass_style", "glimpse", "ground", "guide", "hang_watchdog", "harness",
    "highlight", "host_gui", "hud", "import_ui", "jump_button",
    // What a view does with the keyboard when it is let go while one of its fields has it: it asks the window's own focus state (`gpui_kit`), and is built only with a window.
    "keyboard_let_go",
    // What the window does with a key that is held down: it reads the window's own key events (`gpui_kit`), and is built only with a window.
    "key_repeat",
    // What tells every Thread at work, once, that the computer came back after a sleep or a lost link: it reads the window's own wake and link signals.
    "returns",
    // The repaint of the window when an answer that it keeps came in on a thread of its own.
    "kept_wake",
    "keymap", "keys", "launch_record", "launch_reveal", "layers", "lines", "links",
    "list_memory", "logging", "luau_window", "mac_install", "machines", "macos", "mark", "model_line", "mouse",
    "notices", "notify", "open_paths", "os_identity", "os_recycle", "os_sound", "os_taskbar", "palette", "panel",
    "pc_setup", "pdf_pages", "pebble", "picture_cache", "plugin_list", "privacy", "probe", "proc_list", "progress_bar",
    "progress_ring", "quick_edit", "quick_entry", "quick_entry_ui", "quick_terminal", "quicklook", "quiet_start", "rail", "rail_ui",
    "railplan", "railstatus",
    // The reads of a folder that may stand still, made on another thread so that the window keeps drawing: it takes the window's background executor (`gpui_kit`), and is built only with a window.
    "read_later",
    "reason", "recent_paths", "recovery", "region", "region_ui", "remark_picture", "remark_ui", "replay",
    "replay_ui", "reply_far", "reply_group", "resize_settle", "restart_drafts", "restart_impact", "row_verbs", "runs_inbox", "scale", "scroll_direction", "search", "secure_input", "selection_look",
    "services", "session", "session_notes", "session_snooze", "settings_search", "settings_ui", "shell", "sidebar", "sidebar_nest",
    // The sheet that moves some of the settings to another computer or from one: Settings opens it and nothing outside the window asks for it, so it stands beside `settings_ui`.
    "settings_transfer",
    "sidebar_text", "sideways", "size_note", "speech", "spelling", "spend_read", "spotlight", "ssh_ask_ui", "statusbar", "storage",
    "strip_nest", "summon", "swap_keys", "system_look", "table_file", "tabs", "tailscale", "task_budget", "termfont",
    "terminal", "terminal_command",
    // What the window's text system remembers of what the text engine said about lines: it stands in front of the engine that the window's platform gives (`gpui_kit`), and is built only with a window.
    "text_memo",
    "theme", "theme_editor_ui", "this_computer", "thread_title", "thumb", "tray",
    "tsp_cards_view", "tsp_view", "uninstall", "update_tried", "version_info", "view", "voice", "welcome_ui", "wheel", "while_away", "whole_letters", "widgets",
    "window_capture", "window_spots", "windows", "words_running", "work_motion", "workspace",
];

/// What a finding is about; each kind has its own rows in `ALLOWED`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Kind {
    /// `crate::NAME` where NAME is a module of the window.
    Window,
    /// `crate::NAME` where NAME is no module: an item that `main.rs` holds (`BUILD`, `usage_of`).
    Root,
    /// `crate::NAME!`, a macro that is exported to the root of the package.
    Macro,
    /// `feature = "gui"` or `feature = "offscreen"` in an attribute.
    Gate,
    /// The same in `cfg!(..)`: a read at run time.
    GateRead,
    /// A line that names `gpui` or `gpui_kit`.
    Gpui,
    /// `env!("CURSIO_BUILD")` (or `option_env!`) and `env!("CARGO_MANIFEST_DIR")`.
    Env,
    /// `crate::NAME` where NAME is a module that only tests are built with (`words_test`, `cli_contract_tests`): read in the tests of the engine only.
    RootTest,
}

// What takes a row out, each as the sentence of the cut, so that a row whose cut is done is known by it.
const MACROS: &str = "a macro that is exported is a path into the engine's own root, and stays";
const NATIVE: &str = "the native web view is a module of the window";
const ACP_FOR_THE_WINDOW: &str = "strict mode is built into the test builds and the scripted app only, so that the app that is shipped holds none of it (the strict mode of the ACP client); `keeping` (the Delete and the rename of a Sessions row) and the words of the sign-in question are asked for by the window only, so a build with no window leaves them out";
const WINDOW_ASKS: &str = "only the window asks for it, so a build with no window leaves it out and holds no function that nothing calls: it moves to the window's side when the engine is cut out";
const CLOCK: &str = "the scripted app has a fixed clock (`widgets::deterministic_clock`), which is read where a time is said";
const MEMORY: &str = "the verdict of the Mac's memory (`memory::pressure`) is read by the window and by the tests only, so it is built for them";
const SCRIPTED_HOME: &str = "the layout of the folders of the agents in a home of its own (`Folders::under`) is asked for by the tests and by the scripted app (built with `offscreen`), which gives Settings, Agents such a home, and never by the app that is shipped";
const TASK_DOORS: &str = "what an assistant may do with work that it handed out, beyond the start and the look at it (more words to a Thread that exists, an answer to its question, the reading back of the book), is asked for by the tests and the session server's commands only, until the window offers it";
const PALETTE_ONLY: &str = "the messages that stand next to a hit in the palette and the ring of periods that narrows the words of the Threads are asked for by the palette alone, so a build with no window leaves them out";

/// What the engine still says about the window: the file, the kind, how many times, and what takes it out. The table only gets shorter.
const ALLOWED: &[(&str, Kind, usize, &str)] = &[
    ("src/acp.rs",                     Kind::Gate,       4, ACP_FOR_THE_WINDOW),
    ("src/acp/auth.rs",                Kind::Gate,       1, WINDOW_ASKS),
    ("src/acp/engine.rs",              Kind::Macro,      1, MACROS),
    // NEW rows, the fact of a deliberate change: the tasks and grants of assistants are built into the app (the window starts handed-over work and shows it), and the parts that the window does not ask for yet stay behind the gate that the build with no window has.
    ("src/assistant_grants/book.rs",   Kind::Gate,       2, TASK_DOORS),
    ("src/assistant_grants/confine.rs", Kind::Gate,       3, TASK_DOORS),
    ("src/assistant_grants/guard.rs",  Kind::Gate,       3, TASK_DOORS),
    ("src/assistant_grants/handoffs.rs", Kind::Gate,      14, TASK_DOORS),
    ("src/assistant_grants/packet.rs", Kind::Gate,       1, TASK_DOORS),
    ("src/assistant_grants/record.rs", Kind::Gate,       2, TASK_DOORS),
    ("src/assistant_grants/scope.rs",  Kind::Gate,       1, TASK_DOORS),
    // One gate less here and no row for `src/assistants/store.rs`, the fact of a deliberate change: the look at what a helper changed and ran (`evidence`) is built into the app, so its module and the question of whether an assistant may still be used in a folder stand in every build.
    // The window now shares the durable follow-up claims with the session server.
    ("src/assistant_tasks.rs",         Kind::Gate,      12, TASK_DOORS),
    ("src/assistant_tasks/answer.rs",  Kind::Gate,       9, TASK_DOORS),
    ("src/assistant_tasks/ask.rs",     Kind::Gate,      11, TASK_DOORS),
    ("src/assistant_tasks/book.rs",    Kind::Gate,       1, TASK_DOORS),
    ("src/assistant_tasks/deliver.rs", Kind::Gate,       3, TASK_DOORS),
    ("src/assistant_tasks/follow.rs",  Kind::Gate,       1, TASK_DOORS),
    ("src/assistant_tasks/phase.rs",   Kind::Gate,       1, TASK_DOORS), // lowered to the new fact: Outcome::words is built into the app for sibling context too
    ("src/assistant_tasks/ports.rs",   Kind::Gate,       5, TASK_DOORS),
    ("src/assistant_tasks/recover.rs", Kind::Gate,       4, TASK_DOORS),
    ("src/assistant_tasks/refusal.rs", Kind::Gate,       6, TASK_DOORS),
    ("src/assistant_tasks/report.rs",  Kind::Gate,       4, TASK_DOORS),
    ("src/assistant_tasks/restore.rs", Kind::Gate,       5, TASK_DOORS),
    ("src/assistant_tasks/steer.rs",   Kind::Gate,       3, TASK_DOORS),
    // A NEW row, the fact of a deliberate change: the trigger checks are built into the app, and the refusals of a message, an answer and a missing Thread stay behind the gate. The row of `src/assistants/boundary.rs` is out: that file holds none now.
    ("src/assistant_triggers/door.rs", Kind::Gate,       2, TASK_DOORS),
    ("src/browser.rs",                 Kind::Gate,       1, NATIVE),
    ("src/browser/native/macos.rs",    Kind::Gpui,       3, NATIVE),
    ("src/browser/native/mod.rs",      Kind::Gpui,       2, NATIVE),
    ("src/browser/native/mod.rs",      Kind::Gate,       1, NATIVE),
    ("src/browser/native/mod.rs",      Kind::GateRead,   1, NATIVE),
    ("src/browser/native/windows/chords.rs", Kind::Window,     6, NATIVE),
    ("src/browser/native/windows/chords.rs", Kind::Gpui,       1, NATIVE),
    ("src/browser/native/windows/cursor.rs", Kind::Gpui,       1, NATIVE),
    ("src/browser/native/windows/layer.rs", Kind::Gpui,       2, NATIVE),
    ("src/browser/native/windows/mod.rs", Kind::Gpui,       1, NATIVE),
    ("src/browser/native/windows/mouse.rs", Kind::Gpui,       1, NATIVE),
    ("src/browser/native/windows/place.rs", Kind::Gpui,       1, NATIVE),
    ("src/browser/native/windows/tabs.rs", Kind::Gpui,       1, NATIVE),
    ("src/chat.rs",                    Kind::Gate,       1, WINDOW_ASKS), // lowered to the new fact: the second gate left with the window's read of the tree of the calls, which moved out of this file
    ("src/chat/filed_rows.rs",         Kind::Gate,       3, WINDOW_ASKS),
    ("src/gitops.rs",                  Kind::Gate,       1, WINDOW_ASKS),
    // A NEW row, the fact of a deliberate change: the scripted app points Settings, Agents at the home of its run, so `Folders::under` is built for it as well as for the tests.
    ("src/library.rs",                 Kind::Gate,       1, SCRIPTED_HOME),
    // A NEW row, the fact of a deliberate change: the press of a switch for a server in an agent's own list is Settings', so the re-export of `switch_server` carries one `allow` that only the build with no window needs.
    ("src/library_mcp.rs",             Kind::Gate,       1, WINDOW_ASKS),
    ("src/limits.rs",                  Kind::Window,     1, CLOCK),
    ("src/limits.rs",                  Kind::Gate,       1, CLOCK),
    ("src/memory/pressure.rs",         Kind::Gate,      19, MEMORY), // six more since the verdict for Linux and Windows came (idle tabs sleep sooner); the window-side items of that file would need ONE gate on a module to leave the table again
    // A NEW row, the fact of a deliberate change: the module that finds the messages next to a hit, its two names and the ring of periods are the palette's alone, so three gates, which go when that module moves to the window's side.
    ("src/session_index.rs",          Kind::Gate,       3, PALETTE_ONLY),
    ("src/small_jobs.rs",             Kind::Gate,       2, WINDOW_ASKS), // MENDED to the new fact (a new Thread starts at the level a person picked last): `picked` and the two names it gives are asked for by the window only, and the row goes when that module moves to the window's side
    ("src/vendors/mod.rs",            Kind::Gate,       1, WINDOW_ASKS), // the table of what each vendor calls its servers (`vendors::service`), read by the words of a failed connection (`thread_states::reach`), which a build with a window and the tests hold
    ("src/welcome/choice.rs",         Kind::Window,     1, WINDOW_ASKS), // what Continue would change for the chosen agent is read from the dry run of Settings, Agents, which the first screen says it by
    ("src/welcome/choice.rs",         Kind::Gate,       3, WINDOW_ASKS),
];

/// One place that says something the engine may not: the file (as `src/...`), the line, the kind and the words of the line.
#[derive(Clone, Debug)]
pub(crate) struct Finding {
    pub(crate) file: String,
    pub(crate) line: usize,
    pub(crate) kind: Kind,
    pub(crate) text: String,
}

/// The text of a file with its comments blanked, and the same with the text of its strings and characters blanked too. Both have the length
/// of the file and every line break where it was, so that a place in one is the place in the other and in the file.
pub(crate) fn mask(text: &str) -> (String, String) {
    let bytes = text.as_bytes();
    let n = bytes.len();
    let mut kept = Vec::with_capacity(n);
    let mut plain = Vec::with_capacity(n);
    let blank = |out: &mut Vec<u8>, from: usize, to: usize| out.extend(bytes[from..to].iter().map(|&b| if b == b'\n' { b'\n' } else { b' ' }));
    let mut i = 0;
    while i < n {
        let b = bytes[i];
        if bytes[i..].starts_with(b"//") {
            let end = bytes[i..].iter().position(|&c| c == b'\n').map_or(n, |at| i + at);
            blank(&mut kept, i, end);
            blank(&mut plain, i, end);
            i = end;
            continue;
        }
        if bytes[i..].starts_with(b"/*") {
            let (mut depth, mut j) = (1, i + 2);
            while j < n && depth > 0 {
                if bytes[j..].starts_with(b"/*") {
                    depth += 1;
                    j += 2;
                } else if bytes[j..].starts_with(b"*/") {
                    depth -= 1;
                    j += 2;
                } else {
                    j += 1;
                }
            }
            blank(&mut kept, i, j);
            blank(&mut plain, i, j);
            i = j;
            continue;
        }
        let word_before = i > 0 && (bytes[i - 1].is_ascii_alphanumeric() || bytes[i - 1] == b'_');
        // A raw string: r"..", r#".."#, br"..".
        if (b == b'r' || b == b'b') && !word_before {
            let mut j = i + usize::from(b == b'b');
            if bytes.get(j) == Some(&b'r') {
                j += 1;
                let hashes = bytes[j..].iter().take_while(|&&c| c == b'#').count();
                j += hashes;
                if bytes.get(j) == Some(&b'"') {
                    let close: Vec<u8> = std::iter::once(b'"').chain(std::iter::repeat_n(b'#', hashes)).collect();
                    let from = j + 1;
                    let end = bytes[from..].windows(close.len()).position(|w| w == close.as_slice()).map_or(n, |at| from + at + close.len());
                    kept.extend_from_slice(&bytes[i..end]);
                    blank(&mut plain, i, end);
                    i = end;
                    continue;
                }
            }
        }
        if b == b'"' || (b == b'b' && bytes.get(i + 1) == Some(&b'"') && !word_before) {
            let mut j = i + if b == b'b' { 2 } else { 1 };
            while j < n && bytes[j] != b'"' {
                j += if bytes[j] == b'\\' { 2 } else { 1 };
            }
            let end = (j + 1).min(n);
            kept.extend_from_slice(&bytes[i..end]);
            blank(&mut plain, i, end);
            i = end;
            continue;
        }
        if b == b'\'' {
            // A character is `'x'` or `'\n'` or `'\u{..}'`; `'a` in a type is a lifetime and has no second quote.
            let end = if bytes.get(i + 1) == Some(&b'\\') {
                bytes[i + 2..n.min(i + 14)].iter().position(|&c| c == b'\'').map(|at| i + 2 + at + 1)
            } else {
                let width = text[i + 1..].chars().next().map_or(0, char::len_utf8);
                (width > 0 && bytes.get(i + 1 + width) == Some(&b'\'')).then_some(i + 1 + width + 1)
            };
            if let Some(end) = end {
                kept.extend_from_slice(&bytes[i..end]);
                blank(&mut plain, i, end);
                i = end;
                continue;
            }
        }
        kept.push(b);
        plain.push(b);
        i += 1;
    }
    (String::from_utf8(kept).unwrap_or_default(), String::from_utf8(plain).unwrap_or_default())
}

/// The index just after the bracket that closes the one at `open` (`(`, `[` or `{`), or the end of the text.
fn match_close(text: &[u8], open: usize) -> usize {
    let (open_byte, close_byte) = match text[open] {
        b'(' => (b'(', b')'),
        b'[' => (b'[', b']'),
        _ => (b'{', b'}'),
    };
    let mut depth = 0;
    for (at, &byte) in text.iter().enumerate().skip(open) {
        if byte == open_byte {
            depth += 1;
        } else if byte == close_byte {
            depth -= 1;
            if depth == 0 {
                return at + 1;
            }
        }
    }
    text.len()
}

fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// The word that begins at `from` (letters, digits, underscores) and the index after it.
fn word_at(text: &[u8], from: usize) -> (&str, usize) {
    let end = text[from..].iter().position(|&b| !is_word_byte(b)).map_or(text.len(), |at| from + at);
    (std::str::from_utf8(&text[from..end]).unwrap_or(""), end)
}

fn skip_space(text: &[u8], mut at: usize) -> usize {
    while at < text.len() && text[at].is_ascii_whitespace() {
        at += 1;
    }
    at
}

/// Whether a `cfg` predicate is true only when the tests are built: `test`, or `all(test, ..)`, or an `any(..)` of those. `not(test)` is the program.
pub(crate) fn is_test_only(predicate: &str) -> bool {
    let predicate = predicate.trim();
    let (word, end) = word_at(predicate.as_bytes(), 0);
    let rest = predicate[end..].trim_start();
    if word == "test" && rest.is_empty() {
        return true;
    }
    let Some(inner) = rest.strip_prefix('(').and_then(|inside| inside.trim_end().strip_suffix(')')) else { return false };
    if !matches!(word, "all" | "any") {
        return false;
    }
    let (mut parts, mut depth, mut from) = (Vec::new(), 0, 0);
    for (at, ch) in inner.char_indices() {
        match ch {
            '(' => depth += 1,
            ')' => depth -= 1,
            ',' if depth == 0 => {
                parts.push(&inner[from..at]);
                from = at + 1;
            }
            _ => {}
        }
    }
    parts.push(&inner[from..]);
    let parts: Vec<&str> = parts.into_iter().filter(|part| !part.trim().is_empty()).collect();
    if word == "all" { parts.iter().any(|part| is_test_only(part)) } else { !parts.is_empty() && parts.iter().all(|part| is_test_only(part)) }
}

/// Whether what begins at `from` is an item (`fn`, `struct`, `use` ...) and not a statement, a field or an arm.
fn begins_an_item(text: &[u8], from: usize) -> bool {
    const ITEMS: &[&str] = &["fn", "pub", "mod", "impl", "struct", "enum", "trait", "use", "const", "static", "type", "unsafe", "extern", "async", "macro_rules", "union"];
    let mut at = from;
    let (word, end) = word_at(text, at);
    if word == "pub" {
        at = skip_space(text, end);
        if text.get(at) == Some(&b'(') {
            at = skip_space(text, match_close(text, at));
        }
    }
    ITEMS.contains(&word_at(text, at).0)
}

/// Where the item, the statement, the field or the arm that begins at `from` ends: after the `;` or the block that closes it, or the `,` that parts it from the next.
fn item_end(text: &[u8], from: usize) -> usize {
    let n = text.len();
    let item = begins_an_item(text, from);
    let (mut round, mut at) = (0i32, from);
    while at < n {
        match text[at] {
            b'(' | b'[' => round += 1,
            b')' | b']' => round -= 1,
            b'{' if round <= 0 => {
                at = match_close(text, at);
                let next = skip_space(text, at);
                if !item && text[next..].starts_with(b"else") {
                    at = next + 4;
                    continue;
                }
                if !item && matches!(text.get(next), Some(b';' | b',')) {
                    return next + 1;
                }
                return at;
            }
            b';' if round <= 0 => return at + 1,
            b',' if round <= 0 && !item => return at + 1,
            _ => {}
        }
        at += 1;
    }
    n
}

/// Where each item that only a test builds stands in the masked text (`#[cfg(test)]`, `#[cfg(all(test, ..))]`, at any indentation): from its attribute to its end,
/// with the index where the item itself begins after its attributes. In order; an item inside another (a test inside a test module) is part of the outer one.
pub(crate) fn test_item_spans(plain: &str) -> Vec<(usize, usize, usize)> {
    let bytes = plain.as_bytes();
    let mut spans: Vec<(usize, usize, usize)> = Vec::new();
    for (start, _) in plain.match_indices("#[cfg(") {
        let open = start + "#[cfg".len();
        let close = match_close(bytes, open);
        if !is_test_only(&plain[open + 1..close - 1]) {
            continue;
        }
        let mut at = skip_space(bytes, close);
        if bytes.get(at) == Some(&b']') {
            at += 1;
        }
        loop {
            let next = skip_space(bytes, at);
            if bytes[next..].starts_with(b"#[") {
                at = match_close(bytes, next + 1);
            } else {
                at = next;
                break;
            }
        }
        spans.push((start, item_end(bytes, at), at));
    }
    spans.sort();
    let mut merged: Vec<(usize, usize, usize)> = Vec::new();
    for (from, to, body) in spans {
        match merged.last_mut() {
            Some(last) if from < last.1 => last.1 = last.1.max(to),
            _ => merged.push((from, to, body)),
        }
    }
    merged
}

/// The text with each span blanked (`inside`) or with everything but the spans blanked, every line break kept where it was.
fn blank_spans(text: &str, spans: &[(usize, usize, usize)], inside: bool) -> String {
    let bytes = text.as_bytes();
    let blank = |out: &mut Vec<u8>, from: usize, to: usize| out.extend(bytes[from..to].iter().map(|&b| if b == b'\n' { b'\n' } else { b' ' }));
    let mut out = Vec::with_capacity(bytes.len());
    let mut at = 0;
    for &(from, to, _) in spans {
        if inside {
            out.extend_from_slice(&bytes[at..from]);
            blank(&mut out, from, to);
        } else {
            blank(&mut out, at, from);
            out.extend_from_slice(&bytes[from..to]);
        }
        at = to;
    }
    if inside {
        out.extend_from_slice(&bytes[at..]);
    } else {
        blank(&mut out, at, bytes.len());
    }
    String::from_utf8(out).unwrap_or_default()
}

/// Both masked texts with every item that only a test builds taken out (`#[cfg(test)]`, `#[cfg(all(test, ..))]`, at any indentation), blanked.
pub(crate) fn without_test_items(kept: &str, plain: &str) -> (String, String) {
    let spans = test_item_spans(plain);
    if spans.is_empty() {
        return (kept.to_string(), plain.to_string());
    }
    (blank_spans(kept, &spans, true), blank_spans(plain, &spans, true))
}

/// The other half: both masked texts with everything blanked but the items that only a test builds.
pub(crate) fn only_test_items(kept: &str, plain: &str) -> (String, String) {
    let spans = test_item_spans(plain);
    (blank_spans(kept, &spans, false), blank_spans(plain, &spans, false))
}

/// A `mod NAME;` of a file: what it is called, whether only a test builds it, and the `#[path = ".."]` it carries.
#[derive(Debug)]
pub(crate) struct Declaration {
    pub(crate) name: String,
    pub(crate) test_only: bool,
    pub(crate) path: Option<String>,
}

/// The modules that a file declares as files of their own (`mod NAME;`), with the attributes in front of each.
pub(crate) fn declarations(kept: &str, plain: &str) -> Vec<Declaration> {
    let bytes = plain.as_bytes();
    let n = bytes.len();
    let (mut found, mut attributes, mut at) = (Vec::new(), Vec::<(usize, usize)>::new(), 0);
    while at < n {
        let byte = bytes[at];
        if byte.is_ascii_whitespace() {
            at += 1;
        } else if byte == b'#' && bytes.get(at + 1) == Some(&b'[') {
            let end = match_close(bytes, at + 1);
            attributes.push((at, end));
            at = end;
        } else if is_word_byte(byte) {
            let (word, end) = word_at(bytes, at);
            at = end;
            if word == "pub" {
                let next = skip_space(bytes, at);
                if bytes.get(next) == Some(&b'(') {
                    at = match_close(bytes, next);
                }
                continue;
            }
            if word == "mod" {
                let start = skip_space(bytes, at);
                let (name, end) = word_at(bytes, start);
                let next = skip_space(bytes, end);
                if !name.is_empty() && bytes.get(next) == Some(&b';') {
                    let mut test_only = false;
                    let mut path = None;
                    for &(from, to) in &attributes {
                        let attribute = &plain[from..to];
                        if let Some(predicate) = attribute.strip_prefix("#[cfg(").and_then(|inside| inside.trim_end().strip_suffix(")]")) {
                            test_only |= is_test_only(predicate);
                        }
                        if attribute.starts_with("#[path") {
                            let text = &kept[from..to];
                            path = text.split('"').nth(1).map(str::to_string);
                        }
                    }
                    found.push(Declaration { name: name.to_string(), test_only, path });
                    at = next + 1;
                }
            }
            attributes.clear();
        } else {
            attributes.clear();
            at += 1;
        }
    }
    found
}

/// Whether a file is a test by its name, as the tests of the words do: `tests.rs`, `*_tests.rs`, and what is in a folder `tests` or `window_tests`.
fn is_test_file(path: &str) -> bool {
    crate::words_test::is_test_file(path)
}

/// The line number (from 1) of each byte index given in ascending order.
fn line_numbers(text: &str, indexes: &[usize]) -> Vec<usize> {
    let bytes = text.as_bytes();
    let (mut line, mut seen, mut out) = (1, 0, Vec::with_capacity(indexes.len()));
    for &index in indexes {
        line += bytes[seen..index.min(bytes.len())].iter().filter(|&&b| b == b'\n').count();
        seen = index.min(bytes.len());
        out.push(line);
    }
    out
}

/// The words of the line that holds the byte index, cut to a length that fits a message.
fn line_text(text: &str, index: usize) -> String {
    let start = text[..index].rfind('\n').map_or(0, |at| at + 1);
    let end = text[index..].find('\n').map_or(text.len(), |at| index + at);
    text[start..end].trim().chars().take(100).collect()
}

/// What the production text of one file says that the engine may not.
pub(crate) fn findings_of(file: &str, text: &str, core: &[&str], window: &[&str]) -> Vec<Finding> {
    let (kept, plain) = mask(text);
    let (kept, plain) = without_test_items(&kept, &plain);
    let mut found = Vec::new();
    let add = |found: &mut Vec<Finding>, index: usize, kind: Kind, line: usize, source: &str| {
        found.push(Finding { file: file.to_string(), line, kind, text: line_text(source, index) });
    };
    // `crate::NAME` and `crate::{NAME, ..}`.
    let bytes = plain.as_bytes();
    let mut paths: Vec<(usize, Kind)> = Vec::new();
    for (start, _) in plain.match_indices("crate::") {
        if start > 0 && is_word_byte(bytes[start - 1]) {
            continue;
        }
        let after = start + "crate::".len();
        let mut names: Vec<(usize, String, bool)> = Vec::new();
        if bytes.get(after) == Some(&b'{') {
            let end = match_close(bytes, after);
            let (mut depth, mut from) = (0, after + 1);
            for at in after + 1..end {
                match bytes[at] {
                    b'{' => depth += 1,
                    b'}' if depth > 0 => depth -= 1,
                    b',' | b'}' if depth == 0 => {
                        let begin = skip_space(bytes, from);
                        let (name, _) = word_at(bytes, begin);
                        if !name.is_empty() && name != "self" {
                            names.push((begin, name.to_string(), false));
                        }
                        from = at + 1;
                    }
                    _ => {}
                }
            }
        } else {
            let (name, end) = word_at(bytes, after);
            let next = skip_space(bytes, end);
            let is_macro = bytes.get(next) == Some(&b'!') && bytes.get(next + 1) != Some(&b'=');
            if !name.is_empty() {
                names.push((after, name.to_string(), is_macro));
            }
        }
        for (index, name, is_macro) in names {
            if core.contains(&name.as_str()) {
                continue;
            }
            let kind = if window.contains(&name.as_str()) {
                Kind::Window
            } else if is_macro {
                Kind::Macro
            } else {
                Kind::Root
            };
            paths.push((index, kind));
        }
    }
    paths.sort_by_key(|&(index, _)| index);
    let lines = line_numbers(&plain, &paths.iter().map(|&(index, _)| index).collect::<Vec<_>>());
    for (&(index, kind), line) in paths.iter().zip(lines) {
        add(&mut found, index, kind, line, &plain);
    }
    // `feature = "gui"` and `feature = "offscreen"`, in an attribute or in `cfg!`.
    let kept_bytes = kept.as_bytes();
    let reads: Vec<(usize, usize)> = kept.match_indices("cfg!(").filter(|(at, _)| *at == 0 || !is_word_byte(kept_bytes[at - 1])).map(|(at, _)| (at, match_close(kept_bytes, at + "cfg!".len()))).collect();
    let mut gates: Vec<(usize, Kind)> = Vec::new();
    for name in ["gui", "offscreen"] {
        for (start, _) in kept.match_indices("feature") {
            let rest = kept[start + "feature".len()..].trim_start();
            let Some(value) = rest.strip_prefix('=').map(str::trim_start) else { continue };
            if value.starts_with(&format!("\"{name}\"")) && (start == 0 || !is_word_byte(kept_bytes[start - 1])) {
                let kind = if reads.iter().any(|&(from, to)| start > from && start < to) { Kind::GateRead } else { Kind::Gate };
                gates.push((start, kind));
            }
        }
    }
    gates.sort_by_key(|&(index, _)| index);
    gates.dedup_by_key(|&mut (index, _)| index);
    let lines = line_numbers(&kept, &gates.iter().map(|&(index, _)| index).collect::<Vec<_>>());
    for (&(index, kind), line) in gates.iter().zip(lines) {
        add(&mut found, index, kind, line, &kept);
    }
    // A line that names gpui.
    for (number, line) in plain.lines().enumerate() {
        let names_gpui = ["gpui", "gpui_kit"].iter().any(|name| {
            line.match_indices(name).any(|(at, _)| {
                let before = line.as_bytes().get(at.wrapping_sub(1)).copied();
                let after = line.as_bytes().get(at + name.len()).copied();
                !before.is_some_and(is_word_byte) && !after.is_some_and(is_word_byte)
            })
        });
        if names_gpui {
            found.push(Finding { file: file.to_string(), line: number + 1, kind: Kind::Gpui, text: line.trim().chars().take(100).collect() });
        }
    }
    // The number and the place that only the build knows.
    let mut envs: Vec<usize> = Vec::new();
    for (start, _) in kept.match_indices("env!(") {
        let after = skip_space(kept_bytes, start + "env!(".len());
        if kept[after..].starts_with("\"CURSIO_BUILD\"") || kept[after..].starts_with("\"CARGO_MANIFEST_DIR\"") {
            envs.push(start);
        }
    }
    let lines = line_numbers(&kept, &envs);
    for (&index, line) in envs.iter().zip(lines) {
        add(&mut found, index, Kind::Env, line, &kept);
    }
    found.sort_by_key(|finding| (finding.line, finding.kind));
    found
}

/// Every file of a module that is built outside the tests: the file of the module and the files its `mod NAME;` lines name, except the
/// ones that only a test builds and the ones that are tests by their names.
fn module_files(root: &Path, module: &str) -> Vec<String> {
    let first = format!("src/{module}.rs");
    let first = if root.join(&first).exists() { first } else { format!("src/{module}/mod.rs") };
    let mut found = Vec::new();
    let mut open = vec![first];
    while let Some(file) = open.pop() {
        let Ok(text) = fs::read_to_string(root.join(&file)) else { continue };
        found.push(file.clone());
        let (kept, plain) = mask(&text);
        let path = Path::new(&file);
        let folder = path.parent().unwrap_or(Path::new("src"));
        let stem = path.file_stem().and_then(|stem| stem.to_str()).unwrap_or("");
        let children = if stem == "mod" { folder.to_path_buf() } else { folder.join(stem) };
        for declared in declarations(&kept, &plain) {
            if declared.test_only {
                continue;
            }
            let child: PathBuf = match &declared.path {
                Some(path) => folder.join(path),
                None => {
                    let as_file = children.join(format!("{}.rs", declared.name));
                    if root.join(&as_file).exists() { as_file } else { children.join(&declared.name).join("mod.rs") }
                }
            };
            let child = child.to_string_lossy().replace('\\', "/");
            if !is_test_file(&child) && root.join(&child).exists() {
                open.push(child);
            }
        }
    }
    found.sort();
    found
}

/// Everything the engine says that it may not: every file of every CORE module, read as `findings_of` does.
pub(crate) fn findings() -> Vec<Finding> {
    let root = crate::testkit::tree::root();
    let mut found = Vec::new();
    for module in CORE {
        for file in module_files(root, module) {
            if let Ok(text) = fs::read_to_string(root.join(&file)) {
                found.extend(findings_of(&file, &text, CORE, WINDOW));
            }
        }
    }
    found
}

/// The modules that `main.rs` declares and builds outside the tests, in the order it lists them.
fn modules_of_main() -> Vec<String> {
    let text = fs::read_to_string(crate::testkit::tree::root().join("src/main.rs")).unwrap_or_default();
    let (kept, plain) = mask(&text);
    declarations(&kept, &plain).into_iter().filter(|declared| !declared.test_only).map(|declared| declared.name).collect()
}

fn row(file: &str, kind: Kind, count: usize) -> String {
    format!("    (\"{file}\", Kind::{kind:?}, {count}, \"\"),")
}

#[test]
fn every_module_of_main_is_on_one_side_of_the_engine_and_the_window() {
    let main = modules_of_main();
    let mut problems = Vec::new();
    for module in &main {
        match (CORE.contains(&module.as_str()), WINDOW.contains(&module.as_str())) {
            (true, false) | (false, true) => {}
            (false, false) => problems.push(format!("`{module}` is on neither side: put it in CORE if it runs with no window, in WINDOW if it draws or reads the window")),
            (true, true) => problems.push(format!("`{module}` is on both sides")),
        }
    }
    for module in CORE.iter().chain(WINDOW) {
        if !main.iter().any(|declared| declared == module) {
            problems.push(format!("`{module}` is in a list but `main.rs` does not build it outside the tests: take it out"));
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn the_engine_names_nothing_of_the_window_that_the_table_does_not_say() {
    let mut counted: BTreeMap<(String, Kind), Vec<(usize, String)>> = BTreeMap::new();
    for finding in findings() {
        counted.entry((finding.file, finding.kind)).or_default().push((finding.line, finding.text));
    }
    let mut problems = Vec::new();
    let mut new_rows = Vec::new();
    for ((file, kind), found) in &counted {
        let allowed = ALLOWED.iter().find(|row| row.0 == file.as_str() && row.1 == *kind).map_or(0, |row| row.2);
        if found.len() > allowed {
            let says: Vec<String> = found.iter().map(|(line, text)| format!("    {line}: {text}")).collect();
            problems.push(format!("{file}: {kind:?} {} times, the table allows {allowed}: the engine may not say this\n{}", found.len(), says.join("\n")));
        }
        if found.len() != allowed {
            new_rows.push(row(file, *kind, found.len()));
        }
    }
    for (file, kind, count, why) in ALLOWED {
        let found = counted.get(&(file.to_string(), *kind)).map_or(0, Vec::len);
        if found < *count {
            problems.push(format!("{file}: {kind:?} the table says {count} ({why}) and the file says {found}: lower the row, or take it out"));
        }
        if why.is_empty() {
            problems.push(format!("{file}: {kind:?} has no reason in the table"));
        }
    }
    assert!(problems.is_empty(), "{}\n\nThe rows as the files stand now:\n{}", problems.join("\n"), new_rows.join("\n"));
}

#[test]
fn the_table_names_only_files_of_the_engine_and_has_no_row_twice() {
    let root = crate::testkit::tree::root();
    let mut seen: Vec<(&str, Kind)> = Vec::new();
    for (file, kind, count, _) in ALLOWED {
        assert!(root.join(file).exists(), "{file} is in the table and not in the tree");
        assert!(!seen.contains(&(*file, *kind)), "{file} has two rows of {kind:?}: one row, with the sum");
        assert!(*count > 0, "{file}: a row of {kind:?} that says 0 is a row to take out");
        seen.push((file, *kind));
    }
}
