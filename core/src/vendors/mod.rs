//! One table of facts for every coding-agent vendor Cursio knows (`Claude`, `Codex`, `Omp`, `Pi`, `Cursor`,
//! `OpenCode`, `Gemini`, `Grok`, `Dsh`, `Droid`, `Antigravity`). Each vendor's facts live in `src/vendors/<agent>.rs`; this module
//! provides `VendorId`, `VendorSpec`, and the lookups by key and by binary.

pub mod antigravity;
pub mod background;
pub mod claude;
pub mod codex;
pub mod cursor;
pub mod delivery;
pub mod droid;
mod droid_helpers;
pub mod dsh;
mod dsh_helpers;
mod dsh_read;
pub mod effort_look;
pub mod first_hour;
pub mod sign_in_status;
pub mod session_facts;
// One typed read of what the session of a Thread can do (confirmed, unsupported, unknown or blocked with its reason), made from what the agent said in this run, its card and what the Thread is doing.
pub mod session_actions;
// What an agent says in `initialize` that it can do with the sessions it keeps (`delete`, `title`, `additionalDirectories`): what the Sessions row and the Thread's menu may offer.
pub mod session_reach;
// The file an agent reads for the rules of a project, where its own `/init` cannot run from the Thread: what the empty Thread offers to have written.
pub mod rules_file;
pub mod gemini;
pub mod grok;
pub mod hermes;
mod hermes_command;
mod hermes_tail;
mod hermes_written;
// What a test of a Thread says this computer has for the record that Hermes's loaded writes are read from (`hermes_written::record_missing`).
#[cfg(any(test, test_support))]
pub use hermes_written::HereInTest;
// The path that Droid says as the only words of a read that a loaded session tells as ended (`VendorAcpQuirks::result_without_marks`).
mod droid_reads;
pub mod devin;
mod devin_exit;
mod devin_tail;
mod droid_tail;
mod grok_tail;
// The transcripts of the unified program (`cursor-agent` and `grok` of the 2.x line), read from their end for the preview of a Thread that goes back to one of its sessions.
mod unified_tail;
mod antigravity_tail;
pub mod omp;
pub mod opencode;
pub mod pi;
// The default road of a Thread of pi, `pi --mode rpc` driven by Cursio itself (the adapter is the other, `pi::Route`): the card of pi with the words of that road.
pub mod pi_rpc;
pub mod power;
// Told only where a window or a test reads it (`thread_states`): no headless build has a Thread to name a company in.
pub mod service;
pub mod settings_sheet;
pub mod tested_versions;
pub mod update_feed;
pub mod menu_notes;
pub mod side;
pub mod wake;
pub mod npm_spec;
pub mod views;
pub mod extension;
pub mod hook_words;
pub mod own_log;
pub mod launch;
pub mod launch_folder;
pub mod logos;
pub mod outer_session;
pub mod own_files;
pub mod rpc_ui;
pub mod draft_frame;
// What each agent keeps of the seven kinds of the Customize view, and where (build172, C1).
pub mod customize;
pub mod own_screen;
// Which agents say to their own model that Cursio's tools are gone when the screen starts without them (Droid).
pub mod screen_tools;
pub mod terminal_picks;
// The words of a start line that a person typed by hand which a card names, kept for the next time the agent is brought back.
pub mod restore_flags;
pub mod forced_effort;
pub mod auto_nudge;
// The briefing as a flag on the start line that Cursio makes, for the agents whose card names one (`delivery.flag`).
pub mod briefing_flag;
pub mod windows;
// What each agent can do in a Thread (plan, go back, model, effort, the ways to answer a permission, …) in one table keyed by the agent, with what shows each cell.
pub mod thread_caps;
// Whether the voice call of an agent itself may be offered: what stops it for good and the six things that must all be shown first (nothing is shown yet).
pub mod native_live;
#[cfg(test)]
mod delivery_tests;
#[cfg(test)]
mod briefing_flag_tests;
#[cfg(test)]
mod auto_nudge_tests;
#[cfg(test)]
mod effort_look_tests;
// What the recorded starts of dsh and Devin say of levels of effort, and what the footer makes of each (`effort_support_tests.rs`).
#[cfg(test)]
mod effort_support_tests;
#[cfg(test)]
mod terminal_stop_tests;
#[cfg(test)]
mod extension_files_tests;
#[cfg(test)]
mod pi_briefing_tests;
// What the variable of an account moves for pi, and what it leaves as it was (`pi.rs`, `config_env_var`).
#[cfg(test)]
mod pi_account_tests;
// What the page counts of pi's extensions: its folder's and a project's (`pi.rs`, `CUSTOMIZE`).
#[cfg(test)]
mod pi_extensions_tests;
#[cfg(test)]
mod extension_program_gone_tests;
#[cfg(test)]
mod power_tests;
#[cfg(test)]
mod power_words_tests;
#[cfg(test)]
mod power_new_flags_tests;
#[cfg(test)]
mod power_worktree_tests;
#[cfg(test)]
mod update_feed_tests;
#[cfg(test)]
mod version_args_tests;
#[cfg(test)]
mod power_mode_tests;
#[cfg(test)]
mod power_profile_tests;
#[cfg(test)]
mod power_now_tests;
#[cfg(test)]
mod power_mode_words_tests;
#[cfg(test)]
mod side_tests;
#[cfg(test)]
mod tools_door_tests;
#[cfg(test)]
mod real_shapes_tests;
#[cfg(test)]
mod by_name_tests;
#[cfg(test)]
mod adapter_pin_tests;
#[cfg(test)]
mod tested_versions_tests;
#[cfg(test)]
mod install_tests;
#[cfg(test)]
mod sign_in_tests;
#[cfg(test)]
mod known_bad_tests;
#[cfg(test)]
mod own_files_tests;
#[cfg(test)]
mod own_files_fourth_tests;
// What the check for an agent's own file does when a folder it must look at does not answer (the stuck-disk stand-in).
#[cfg(test)]
mod own_files_stuck_tests;
#[cfg(test)]
mod outer_session_tests;
// A tenth card that a test build has and no other build knows of: the pin that one more agent costs one card (`one_card_tests`).
#[cfg(any(test, test_support))]
pub mod tenth;
#[cfg(test)]
mod one_card_tests;
// A mode of omp's own protocol is no power (fix187, t4): the two modes ask for the same and a Manager in either is the same Manager.
#[cfg(test)]
mod power_rpc_ui_tests;
// The words that a person half typed on an agent's own screen (build140, t1).
#[cfg(test)]
mod draft_frame_tests;
// What a Thread may do NOW as the window that holds it reads it, from the line its pane was started with and the mode it says (build137, t3).
#[cfg(test)]
mod power_thread_tests;
// A start of Claude Code that names no mode begins in `auto` since the adapter 0.101.0 (build224, A2): the reading as arithmetic (the door is
// `server_power_bare_tests.rs`).
#[cfg(test)]
mod power_bare_tests;
#[cfg(test)]
mod power_shells_tests;
#[cfg(test)]
mod power_bounds_tests;
#[cfg(test)]
mod power_names_tests;
// The screens that the agents really draw (fix203, t1): one table of the captures, and the lint of it. The tests that read the screens come after it.
#[cfg(any(test, test_support))]
pub mod real_screens_tests;
// The reader of the box on those screens (fix203, t2, t3 and t8).
#[cfg(test)]
mod draft_frame_real_tests;
// The raw streams of the same captures, replayed through the app's own emulator (fix203, t8).
#[cfg(test)]
mod replay_tests;
// What the tab and the typing guard make of the questions that an agent asks in a folder it has not met, on the recordings and on stand-ins.
#[cfg(test)]
mod first_run_screens_tests;
// The other readers of a screen on the same captures (fix203, t4).
#[cfg(test)]
mod readers_tests;
// What an empty box is told from: a screen that is not at its box (build143, t3).
#[cfg(test)]
mod draft_frame_look_tests;
// What each card keeps of the seven kinds of the Customize view, and that the `/` menu scan reads the cards (build172, C1).
#[cfg(test)]
mod customize_tests;
// The subagent files that `@agent-NAME` names.
#[cfg(test)]
mod subagent_files_tests;
#[cfg(test)]
mod own_screen_tests;
// The places that a card and an agent's own files name, on a system whose paths have a drive and `\` (build179, t1).
#[cfg(test)]
mod windows_paths_tests;
// What the cards know of their agents on Windows (build180, t1).
#[cfg(test)]
mod windows_facts_tests;
// What a PC is shown to get an agent, and what it is told of Node.js (build264).
#[cfg(test)]
mod first_hour_words_tests;
// What Claude Code's hook says of the level that its last turn ran at (build203, item 1).
#[cfg(test)]
mod claude_level_tests;
// The name that a row of Claude Code wears: the one a person gave the session, else the short title that Claude Code wrote, else the first words (build243, rows 1.1 and 1.2).
#[cfg(test)]
mod claude_names_tests;
// What a session's own record says its picks are, laid over what a switch held, and the flag that starts the screen in the Thread's mode.
pub mod session_picks;
// The readers of the picks, and the one way OpenCode's database is asked (`sqlite3`, read-only, with a time to answer in): the Thread's tail of OpenCode (`sessions::opencode_tail`) asks it too.
pub mod session_picks_read;
// What the lines of Claude Code's and Codex's own screens say that a person chose on them before sending a message (no file exists yet).
pub mod session_picks_screen;
mod session_picks_cursor;
mod session_picks_dsh;
// What the unified `cursor-agent` leaves for a session in its own folder (the model and the level it thinks at, two small files).
mod session_picks_unified;
// What Droid, Devin, Grok, Gemini CLI and Hermes Agent keep of a session that says what a person picked on their screens.
mod session_picks_newer;
#[cfg(test)]
mod session_picks_tests;
// What the tests of `session_picks` and of the window's switch lay down in a made-up home (OpenCode's database, its stored picks).
#[cfg(any(test, test_support))]
pub mod session_picks_fixture;
// What the fixture does with the folders that it makes: they go with the test that asked for them.
#[cfg(test)]
mod session_picks_fixture_tests;
// What the lines of the agents' session files say that a person changed on their screens (omp, pi, Claude Code, Codex).
#[cfg(test)]
mod session_picks_lines_tests;
// The flag that starts an agent's screen in the mode of its Thread.
#[cfg(test)]
mod session_picks_mode_tests;
// The rows of Claude Code's and Codex's own screens, on the real shapes of their starts.
#[cfg(test)]
mod session_picks_screen_tests;
// What kind each of an agent's modes is, for the picture before it in the Thread's menus (`design39`).
pub mod mode_look;
#[cfg(test)]
mod mode_look_tests;
// Whether an agent has a second screen onto a session that runs, and who keeps the session for it (`build273`): what `Join a session...` reads of a card.
pub mod join;
// What Cursor Agent's folder says that a person did on its screen (the chat's store, its `meta.json`, the config the menu writes) and how the options named by their ids are laid over.
#[cfg(test)]
mod session_picks_cursor_tests;
// What the two small files of the unified `cursor-agent`'s session folder say that a person picked, on the shapes that its 2.0.9 wrote.
#[cfg(test)]
mod session_picks_unified_tests;
// What dsh's session log says that its newest request ran with.
#[cfg(test)]
mod session_picks_dsh_tests;
// What each reader does with a file that is hostile: very large, cut, with one huge line, a BOM, CRLF, wrong types, a device, a pipe, no permission (`build221`, question 8).
#[cfg(test)]
mod session_picks_hostile_tests;
// What the readers of the five newer agents make of the shapes that were seen of their records, and of words that no agent writes.
#[cfg(test)]
mod session_picks_newer_tests;
// Where OpenCode's database is when its own variable moves it, and the one table of every agent's variable that moves its folder.
#[cfg(test)]
mod moved_database_tests;
// A Claude Code session that opens with the summary of a compaction is called by what the person asked, whatever words the summary has.
#[cfg(test)]
mod claude_compact_head_tests;
// How an agent's own permission ask says No, the one answer a plugin may give at a helper's ask: the words on the cards and the pick on real screens.
pub mod refusal;
#[cfg(test)]
mod refusal_tests;
// How an agent's models are read with no Thread of it (`models_probe`, build322): what the first menu's tab of ANOTHER agent lists. Only the window reads it.
pub mod model_list;
// What the Grok card says of how it is started, updated, signed in to, installed and read: one test for each fact of the pages.
#[cfg(test)]
mod grok_tune_tests;
// What the Grok card makes of what Grok Build 1.0.89 REALLY sent and printed when it was run once: the payloads of its hooks, its Customize cells, the question of a folder it has not met, and its start words and power.
#[cfg(test)]
mod grok_real_hooks_tests;
#[cfg(test)]
mod grok_customize_tests;
// Codex's custom agents, the TOML files of `agents` and `.codex/agents`, as the Customize view reads them.
#[cfg(test)]
mod codex_agents_tests;
// What the Grok card says of the 2.x program, which is Grok's own since 2026-11-30 (`grok` and `cursor-agent` are one file): its words of power, its modes and the screen's start in plan.
#[cfg(test)]
mod grok_unified_tests;
#[cfg(test)]
mod grok_trust_screen_tests;
#[cfg(test)]
mod grok_real_card_tests;
// What the Gemini CLI card says of the one fault of its own that a page names (its hooks over ACP) and where it stops saying it.
#[cfg(test)]
mod gemini_tune_tests;
// The card of Gemini CLI against a real Gemini CLI 0.68.0 (a run of 2026-11-21): the payloads its hooks gave, its sessions and its `--help`.
#[cfg(test)]
mod gemini_real_hooks_tests;
#[cfg(test)]
mod gemini_real_sessions_tests;
#[cfg(test)]
mod gemini_real_help_tests;
// The card of Droid (Factory): what it says of itself, how it is had and signed in to, what its start words let it do, its look and what is said of Windows.
#[cfg(test)]
mod droid_card_tests;
#[cfg(test)]
mod droid_home_tests;
#[cfg(test)]
mod droid_first_hour_tests;
#[cfg(test)]
mod droid_slices_tests;
#[cfg(test)]
mod droid_look_tests;
#[cfg(test)]
mod droid_windows_tests;
// What a real Droid 1.17.0 showed (2026-11-21) and the card now says: its hooks, merged into the two files of its folder that hold them (`droid_hooks_tests`), and the
// variable that names its home, its version flag, its list of servers, its screen's model and what it keeps for Windows (`droid_seen_tests`).
#[cfg(test)]
mod droid_hooks_tests;
#[cfg(test)]
mod droid_seen_tests;
// What the card of Hermes Agent says and what each of its slices stands on (`hermes.rs`), one file of tests for each item of it.
#[cfg(test)]
mod hermes_tests;
// The title that a Hermes Agent delegation takes from its first goal, and where a long goal is cut (`hermes_goal_title_tests.rs`).
#[cfg(test)]
mod hermes_goal_title_tests;
// The fact that Antigravity's card puts on the card of a helper, and where a long workspace is cut (`antigravity_helper_workspace_tests.rs`).
#[cfg(test)]
mod antigravity_helper_workspace_tests;
// Antigravity as a card: its names, how it is started and where it stands in the catalogue (`antigravity.rs`).
#[cfg(test)]
mod antigravity_card_tests;
// Where Antigravity keeps its own things, as far as its pages say, and what is therefore claimed for it (`antigravity_home_tests.rs`).
#[cfg(test)]
mod antigravity_home_tests;
// What a person meets in the first hour with Antigravity: its install line, the words a PC is given in its place, its sign-in and what nothing says yet (`antigravity_first_hour_tests.rs`).
#[cfg(test)]
mod antigravity_first_hour_tests;
// What its power table, its mode kinds and its settings sheet say, and the facts of its card that stay empty on purpose (`antigravity_slices_tests.rs`).
#[cfg(test)]
mod antigravity_slices_tests;
// Its mark, the notice that says whose drawing it is, and the one name the window gives it (`antigravity_mark_tests.rs`).
#[cfg(test)]
mod antigravity_mark_tests;
// What its card says of a PC: a program of its own, no folder or need that no page names, and the version that `--mode auto` asks for there (`antigravity_windows_tests.rs`).
#[cfg(test)]
mod antigravity_windows_tests;
// Its hooks, as SEEN on a real `agy` 1.5.11 over ACP: the six events and their payloads, the layout each takes in its file, and Cursio's own named hook among the person's (`antigravity_hooks_tests.rs`).
#[cfg(test)]
mod antigravity_hooks_tests;
// What the same real run saw of its files: the version words, the two keys of its settings, the places of the Customize view and its servers' file with both spellings of an address (`antigravity_files_tests.rs`).
#[cfg(test)]
mod antigravity_files_tests;
// What it saw of the first screen, the flags, the modes, the models and the words of its tool results, and what the header of the card claims (`antigravity_seen_tests.rs`).
#[cfg(test)]
mod antigravity_seen_tests;
// The plan that its `plan` mode writes as a file: the one write that is that plan and the writes near it that are not (`antigravity_plan_tests.rs`).
#[cfg(test)]
mod antigravity_plan_tests;
// What the row of a command says: what it printed and its code, and none of the header that the agent writes before them (`antigravity_command_tests.rs`).
#[cfg(test)]
mod antigravity_command_tests;
// The card of Devin CLI, part by part (the checklist of a new agent): the names and the rows that start it, its files and the words of its servers, its first hour, the power of its
// words, its look and its build for Windows.
#[cfg(test)]
mod devin_card_tests;
#[cfg(test)]
mod devin_files_tests;
#[cfg(test)]
mod devin_first_hour_tests;
#[cfg(test)]
mod devin_ran_words_tests;
#[cfg(test)]
mod devin_power_tests;
#[cfg(test)]
mod devin_look_tests;
#[cfg(test)]
mod devin_windows_tests;
// What the hooks of Devin say, how they are put into its `config.json` without the person's own, and how a session that also runs the copy in Claude Code's settings is told once.
#[cfg(test)]
mod devin_hooks_tests;
// One test for each of the five modes that a session of the real Devin offered.
#[cfg(test)]
mod devin_modes_tests;
// `cursio mcp install` for Devin, against a stand-in program that writes what the real one wrote.
#[cfg(test)]
mod devin_mcp_tests;
// The same for Droid, Antigravity and Gemini CLI (A1061b item 2): the commands that were run against the real programs, given to a stand-in.
#[cfg(test)]
mod mcp_cli_cards_tests;
// The words of the screens the real program drew, and what the card and the screen reader make of them.
#[cfg(test)]
mod devin_screens_tests;
// The flags of the real `devin --help` that the card uses: the version, the model and the words that go back to a session.
#[cfg(test)]
mod devin_flags_tests;
// What a start line that a bound of the power reader cuts asks for when it names an agent, one case for each bound and at each bound, and what the scan for the agent costs.
#[cfg(test)]
mod power_cut_tests;
// What the scan of a cut line finds in a name that the line continues, and that it names every agent that the reader reads.
#[cfg(test)]
mod power_scan_tests;
// What a card that has no native way on Windows says of WSL, and how the list that `wsl.exe -l -q` prints is read.
#[cfg(test)]
mod windows_wsl_tests;
// Gemini CLI's folder holds Antigravity's (`~/.gemini/antigravity-cli`), so a folder is its home only where it holds a file of its own (b2804).
#[cfg(test)]
mod gemini_home_tests;
// Gemini CLI's and Grok's skills are read from the folders of the study of the agents' skill folders, and the cards give them none (`gemini_grok_skills_tests.rs`).
#[cfg(test)]
mod gemini_grok_skills_tests;
// Gemini CLI's and Antigravity's subagents are read from the folders of the same study (`gemini_antigravity_subagents_tests.rs`).
#[cfg(test)]
mod gemini_antigravity_subagents_tests;
// What the cards say of their agents' own screens, read across all of them at once (the first message on the command line).
#[cfg(test)]
mod screen_door_tests;
// What the thirteen cards say side by side: a row for each card, and a reason for each cell that a card leaves empty (`parity_tests.rs`).
#[cfg(test)]
mod parity_tests;
// A redirection glued to a word of a start line (`claude>/dev/tty --flag`) ends the word, as a shell ends it, so the agent and its flags are read (b2811).
#[cfg(test)]
mod power_redirect_tests;
// Hermes's hooks (the block of its `config.yaml`, its allowlist, what a report comes to) and the text editor of a YAML block that they and its MCP servers share.
pub mod hermes_hooks;
pub mod yaml_block;
#[cfg(test)]
mod hermes_hooks_tests;
#[cfg(test)]
mod hermes_offer_tests;
#[cfg(test)]
mod yaml_block_tests;
// Cursio's own entry on a list of servers that is YAML (Hermes's `mcp_servers:`), one block of its lines.
pub mod yaml_mcp;
#[cfg(test)]
mod yaml_mcp_tests;
// The sessions that Gemini CLI keeps as chat files, read for the one folder in place of the list that it cannot give (`asked::refresh`).
pub mod gemini_sessions;
#[cfg(test)]
mod gemini_sessions_tests;
// What a Gemini CLI session that is loaded again says of its calls, told as they were live from what the chat file of the session keeps (`VendorAcpQuirks::replayed_call`).
mod gemini_replayed;
// The sessions that Hermes's own screen began, read off the table of `hermes sessions list --source cli` and added to what its protocol lists (`asked::refresh`).
pub mod hermes_sessions;
#[cfg(test)]
mod hermes_sessions_tests;
#[cfg(test)]
mod hostile_fourth_tests;
// What the power reader reads of a line that hides its start in the ways of a Windows shell: an encoded script, `iex`, a name in a variable, the one word of `Start-Process -ArgumentList` (b2682).
#[cfg(test)]
mod power_hidden_tests;
// What the first screen promises of Grok, whose hooks are not run in a folder until it is trusted (b3249).
#[cfg(test)]
mod grok_gives_tests;
// What the Grok card says of its servers (the file, the shape), and what the Tools page and the Library make of them (b3781).
#[cfg(test)]
mod grok_mcp_group_tests;
// A start line is read as `cursio acp` runs it: the words after it are cut by the one walker that `parse_args` takes its cut from (b4538).
#[cfg(test)]
mod power_acp_cut_tests;
// What Gemini CLI's card says of how it tells a saved session again, and that no other card says it (b4736).
#[cfg(test)]
mod gemini_replay_tests;
// A box of bars with no mark is read by its shape (OpenCode, `Edge::Bar`): its hostile cases and its real screens (b4734).
#[cfg(test)]
mod draft_frame_bar_tests;
// How tall that box grows before the field scrolls inside itself: a third of the window's rows (b4828).
#[cfg(test)]
mod draft_frame_bar_cap_tests;
// How a card says a call that its agent worded in a way of its own (`reword_call`), from the real words of five agents' calls of Cursio's `pane_list` (b5380).
#[cfg(test)]
mod reword_tests;
// What Grok's card leaves out of the answer of a read, the number and the arrow before the first line (b5361).
#[cfg(test)]
mod grok_read_tests;
// What Grok's card makes of the end of a call of a tool of a server, whose words are in `rawOutput` and not in the content (`result_without_marks`): the real frame and the shapes that look like it.
#[cfg(test)]
mod grok_result_tests;
// What Grok's card reads of a fire of its schedule (the notice, and the helper whose description begins `loop: `): the real frame and the shapes that look like it.
#[cfg(test)]
mod grok_loop_tests;
// What Cursor Agent's card makes of a call of a tool of a server, of a read and of their ends where the program is the unified one, which is Grok's.
#[cfg(test)]
mod cursor_unified_words_tests;
// How Grok's card words its question tool when the call is first told, on the real frame and the shapes that look like it.
#[cfg(test)]
mod grok_question_row_tests;
// What Hermes Agent's card leaves out of a result that its adapter heads with the tool's name and marks as a bullet (`result_without_marks`): the real frames and the texts that only look like them.
#[cfg(test)]
mod hermes_result_tests;
// What Hermes Agent's card makes of the title of a shell call (the command alone, with the agent's name for the tool and its count of the other commands cut where the frame bears that out) and of its search for tools.
#[cfg(test)]
mod hermes_rows_tests;
// What Hermes Agent's card makes of the titles of its calls that write a file, patch one and search for files (the plain verb and the file, and no name of the agent's tool).
#[cfg(test)]
mod hermes_file_rows_tests;
// What Antigravity's card makes of the title of a call that writes a file (`Edit` and the path), and what it leaves alone (the plan that the agent writes into its own folder).
#[cfg(test)]
mod antigravity_file_rows_tests;
// What Hermes Agent's card makes of the two calls that it makes for its own books: the answer of its search for tools, which is the model's to read, and the call that writes its list of tasks, which the plan card draws.
#[cfg(test)]
mod hermes_bookkeeping_tests;
// What dsh's card says of its calls `wait_agent` and `list_agents`, and of the `{"timedOut":false}` that a wait gives back: the real frames and the shapes that look like them.
#[cfg(test)]
mod dsh_helper_rows_tests;
// What dsh's card reads of its helpers from the three answers that its ACP profile gives (`subagent`, `list_agents`, `wait_agent`): the real frames of `traces/dsh/dsh_first.jsonl` with their words replaced, and the shapes that only look like them.
#[cfg(test)]
mod dsh_helpers_tests;
// The programs that a card names as the agent's own machinery (`own_programs`): so far OpenCode's manager of terminals.
#[cfg(test)]
mod own_programs_tests;
// What Droid's card reads of a helper from the two frames of its `Task` call that say it (`Running in background` and the report that ends the call): the real frames of `traces/droid/droid_helper.jsonl` and the shapes that look like them.
#[cfg(test)]
mod droid_helpers_tests;
// What Droid's card reads of the result of a command: its last line, `[Process exited with code N]`, is the command's code and no output (`command_result`): the real words and the ones that only look like them.
#[cfg(test)]
mod droid_result_tests;
// What Gemini CLI's card makes of the error of a tool of a server that its adapter wraps in the call and the response (`result_without_marks`): the real frame and the wrappers that do not parse.
#[cfg(test)]
mod gemini_result_tests;
// What Claude Code's card makes of the message of a call that failed, which its adapter passes on in the tags that the model reads it by (`result_without_marks`).
#[cfg(test)]
mod claude_result_tests;
// The boxes of Droid, Grok, Gemini CLI, Devin, Antigravity, Hermes Agent and pi: what each must never read, and every cut of their real screens.
#[cfg(test)]
mod draft_frame_newer_tests;
// Gemini CLI's box in a pane that has true colour: a band of half blocks over it and one under it where the other captures have blank rows, read from three real screens.
#[cfg(test)]
mod draft_frame_band_tests;
// omp's eight composer shapes on the screens that omp 19 really drew in each, and its default one in 19.0.0: the words in the box, the row of a prompt, and what is not the box.
#[cfg(test)]
pub mod draft_frame_omp_shapes_tests;
// The line that ends each agent's own screen (`exit_line`): one row for each card, and what a line may never be.
#[cfg(test)]
mod exit_line_tests;
// The recorded go-backs (`traces/NAME/NAME_resume.jsonl`) that the cards of Droid, Antigravity, Gemini CLI, Grok, Hermes Agent and Devin name in their `wake` line.
#[cfg(test)]
mod wake_traces_tests;
// The box of OpenCode 2.4.5 and of pi 1.8.0 on their real screens, read at the cursor.
#[cfg(test)]
mod draft_frame_versions_tests;
// The last exchanges of a Gemini CLI chat file, read from its end for a Thread that goes back to the session (`gemini_sessions::tail_in`).
#[cfg(test)]
mod gemini_tail_tests;
// What every reader of an agent's own record says of the note that Cursio puts before the person's first words: the words after it, and never the note.
#[cfg(test)]
mod preview_note_tests;
// The tool of pi's extension that asks the person, put to a real door of a Thread, and the card of pi's own protocol that makes it possible (`extensions/pi.ts`, `pi_rpc::SPEC`).
#[cfg(test)]
mod pi_ask_tests;
// The profiles of the agent whose forms are profiles, held to the words of its card (`profile_forms`).
#[cfg(test)]
mod profile_forms_tests;
// The default look is asked for by the window's effort card (and by the tests), never by the headless server.
#[allow(unused_imports)]
pub use effort_look::{DEFAULT_EFFORT_LOOK, EffortLook};
// The kinds are asked for by the window's mode rows (and by the tests), never by the headless server.
#[allow(unused_imports)]
pub use mode_look::{ModeKind, ModeLook, NO_MODE_LOOK};
pub use settings_sheet::SettingsSheet;
// How the Thread says a call that its agent worded in a way of its own: a tool of a server as `mcp__server__tool`, a read as `Read` and its file (`VendorAcpQuirks::reword_call`).
pub mod reword;
pub use reword::{CallWords, Reworded};
// An agent's review of one of its own calls, said as a call of its own: an approved one has no row in the Thread (`VendorAcpQuirks::review_of`).
pub mod call_review;
pub use call_review::{CallReview, Review};
// An agent whose two forms are two profiles of one program (dsh's `acp` Thread and `tui` screen): which word of a line goes with a form, what starts the screen, and whether it is there (`VendorSpec::profile_forms`).
pub mod profile_forms;
// What of an agent's start line comes back after a restart, by the rule that the person chose for the agent.
pub mod restart_words;
#[cfg(test)]
mod restart_words_tests;
// The session that a line names for itself: `opencode --session ID`, `codex resume ID`.
pub mod restart_session;
// How the fire of a task of an agent's own schedule is read, by the cards of the two agents that run the one program that tells it (Grok Build and Cursor Agent).
mod scheduled;
use std::path::{Path, PathBuf};

/// Every first-class coding-agent vendor Cursio knows, in the order shown on the Settings Agents page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum VendorId {
    Claude,
    Codex,
    Omp,
    Pi,
    Cursor,
    OpenCode,
    Gemini,
    Grok,
    Dsh,
    Droid,
    Hermes,
    Antigravity,
    Devin,
    /// The card of a test build only (`tenth.rs`): not one of `ALL`, and in `all()` only inside `with_tenth`.
    #[cfg(any(test, test_support))]
    Tenth,
}

/// The serialization shape of an agent's MCP server configuration file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum McpConfigShape {
    /// Standard JSON object under `top_key` (`"mcpServers"`): `{"mcpServers": {"name": {"command": "...", "args": [...]}}}`.
    StandardMcpServers { top_key: &'static str },
    /// OpenCode JSON/JSONC object under `"mcp"`: `{"mcp": {"name": {"type": "local", "command": ["cmd", "arg"], "environment": {...}}}}`.
    OpenCodeMcp,
    /// Codex TOML `[mcp_servers.<name>]` table in `config.toml`.
    CodexToml,
    /// Hermes's YAML mapping `mcp_servers:` in `config.yaml`: `NAME: {command, args, env}` or `NAME: {url}`. Cursio has no YAML reader, so the names are read by the lines of the file
    /// (`yaml_block::names_under`) and Cursio's own entry is written as one block between two marker lines (`yaml_mcp.rs`); the library writes none of it (`library_mcp::shape_of`).
    YamlMcpServers,
}

impl McpConfigShape {
    /// The top-level key or table name under which MCP servers are listed.
    pub const fn top_key(self) -> &'static str {
        match self {
            McpConfigShape::StandardMcpServers { top_key } => top_key,
            McpConfigShape::OpenCodeMcp => "mcp",
            McpConfigShape::CodexToml => "mcp_servers",
            McpConfigShape::YamlMcpServers => "mcp_servers",
        }
    }
}

/// How an agent's own file says that one of its servers is off, where the file has a flag for it that Cursio may set (`VendorSpec::mcp_switch`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum McpSwitch {
    /// No flag that Cursio knows: the agent keeps whether a server is on somewhere else, or not at all, and a server of it has no switch here.
    None,
    /// `enabled = false` in the entry of the server (OpenCode's `enabled`, Codex's `enabled`); an entry that does not say is on.
    Enabled,
    /// `disabled = true` in the entry (Antigravity's and Droid's own word, which their `mcp add` writes as `false`); an entry that does not say is on.
    Disabled,
    /// `enabled = false` in the entry AND the name in the list `disabled_mcp_servers` at the top of the file, which is what Grok's own `mcp disable` writes.
    EnabledAndListed,
}

/// CLI arguments used by `cursio mcp install` / `uninstall` when an agent provides its own `mcp add` / `mcp remove` subcommand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct McpCliSetup {
    /// Prefix words before `<exe> mcp <serve...>` (or before `<description> -- <exe> mcp <serve...>` when `deferred_description` is true).
    pub add_prefix: &'static [&'static str],
    /// Words passed to the agent's binary to remove Cursio's MCP server.
    pub remove_args: &'static [&'static str],
    /// Whether `add_prefix` takes a dynamic description string followed by `"--"` (`pi mcp add`).
    pub deferred_description: bool,
}

/// What the value of the variable that moves an agent's folder (`config_env_vars`) names. Most agents are told the folder itself
/// (`CLAUDE_CONFIG_DIR=/x` makes `/x` the folder). Droid is told the folder that HOLDS its folder: with `FACTORY_HOME_OVERRIDE=/x` it reads
/// `/x/.factory/settings.json` and makes `.factory` under `/x` (seen on Droid 1.17.0), as if `/x` were the person's home.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HomeVariable {
    /// The value is the agent's folder.
    Folder,
    /// The value is the agent's HOME: the folder is `default_home_rel` below it.
    Parent,
}

/// What the provider's own mark is drawn in: the colours of its original icon, sampled from an icon that is on the developer's Mac and
/// never from memory (the card's `VendorMark::source` says which). The colour of an agent's mark is read from here and from nowhere
/// else (`mark::auto_rgb`, `widgets::brand_tile`); Cursio's own palette is only for programs that have no card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkInk {
    /// One colour, `0xRRGGBB`.
    Solid(u32),
    /// A gradient down the mark: these colours from its top to its bottom, evenly spaced.
    Gradient(&'static [u32]),
    /// No colour of its own: the original is black and white (it reads on both themes only in the text's colour, which is white on
    /// the dark theme and black on the light one), or no original could be sampled here. Nothing is invented for it.
    Mono,
}

/// How an agent's mark is coloured, and where the colours came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VendorMark {
    pub ink: MarkInk,
    /// The icon the colours were sampled from (an app, a package or a file of this Mac) and the pixels or fills that were read, or why
    /// there are none: a card that says `Mono` for lack of an icon says so here, and is mended by one line when the icon is at hand.
    pub source: &'static str,
}

/// How a Stop is typed into an agent's own screen (a pane that runs the agent as a Terminal: a Thread's and the TSP's Stop are frames
/// and have no keys): the stop key, Escape, pressed `presses` times with `gap_ms` between one press and the next. Each press is a write
/// of its own, because two Escape bytes in ONE write are read by a terminal program as a single Alt+Esc and not as two presses.
/// What a card says here is a fact of that agent, found with the real one; an agent whose card says nothing ends its turn on ONE
/// Escape (`TerminalStop::ONE`, what Cursio always typed).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TerminalStop {
    /// How many times Escape is pressed. Never less than one: `presses()` says it.
    pub presses: u8,
    /// How long one press rests before the next one is written, in milliseconds. Not read when there is one press.
    pub gap_ms: u64,
}

impl TerminalStop {
    /// One Escape and nothing after it: what ends a turn of Claude Code, omp, Cursor Agent and pi, and of Codex (whose own shell
    /// command it leaves running, which is Codex's fact and not a second press).
    pub const ONE: TerminalStop = TerminalStop { presses: 1, gap_ms: 0 };

    /// How many presses there are: at least one, whatever a card says.
    pub const fn presses(self) -> u8 {
        if self.presses == 0 { 1 } else { self.presses }
    }

    /// How long one press rests before the next.
    pub const fn gap(self) -> std::time::Duration {
        std::time::Duration::from_millis(self.gap_ms)
    }
}

/// Static facts about a coding-agent vendor: its identity, binaries, launch defaults, and home folder.
///
/// A card is a `static` (`claude::SPEC`), never a `const`: a `const` is copied into each unit of the compiler that reads it, and a card with the
/// text of its extension was in the program ten times over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VendorSpec {
    pub id: VendorId,
    /// Short canonical vendor slug (`"claude"`, `"codex"`, `"omp"`, `"pi"`, `"cursor"`, `"opencode"`, `"gemini"`, `"grok"`, `"dsh"`).
    pub key: &'static str,
    /// Full display name (`"Claude Code"`, `"Codex"`, `"omp"`, `"pi"`, `"Cursor Agent"`, `"OpenCode"`, `"Gemini CLI"`, `"Grok"`, `"dsh"`).
    pub display_name: &'static str,
    /// Compact label for narrow chips (`"Claude"`, `"Codex"`, `"omp"`, `"pi"`, `"Cursor"`, `"OpenCode"`, `"Gemini"`, `"Grok"`, `"dsh"`).
    pub chip_label: &'static str,
    /// The binary that runs the agent in its own terminal screen (`"cursor-agent"` for Cursor; equal to `key` for the rest).
    pub tui_binary: &'static str,
    /// All binary names that identify this vendor in a terminal or ACP command line.
    pub binaries: &'static [&'static str],
    /// Alternate human or CLI spellings accepted by `by_key` (`"claude-code"`, `"oh-my-pi"`, `"open-code"`, `"gemini-cli"`, …).
    pub aliases: &'static [&'static str],
    /// The default ACP command line (`Product::adapter` and `agents::KNOWN`).
    pub default_acp_command: Option<&'static str>,
    /// Whether the entry of the agent in the palette starts as a Thread by default rather than in its own screen: `agents::starts_as_chat_unless_told` reads it, and the settings
    /// `acp_agents` and `own_screen_agents` say otherwise. Nothing else reads it: what the page of a new tab opens is the page's own, and `cursio doctor` only prints the cell.
    pub starts_as_thread: bool,
    /// Whether the ACP adapter (such as `npx -y pi-acp`) still requires `tui_binary` on `PATH`.
    pub requires_base_binary_on_path: bool,
    /// Flag prefix placed before a single-quoted initial prompt in a terminal launch (`Some("")` for positional, `Some("--prompt ")`, `Some("-i ")`, or `None`).
    pub initial_prompt_flag: Option<&'static str>,
    /// Environment variable Cursio sets when launching the agent with an isolated account profile directory.
    pub config_env_var: Option<&'static str>,
    /// Environment variables the vendor reads to locate its configuration and session directory, in precedence order.
    pub config_env_vars: &'static [&'static str],
    /// Default configuration/session directory relative to the user's home directory (`".claude"`, `".codex"`, `".omp/agent"`, …).
    pub default_home_rel: &'static str,
    /// Whether Cursio reads session files directly from the local filesystem for this vendor.
    pub keeps_local_session_files: bool,
    /// Whether `file://` links in terminal output retain their address when rendered.
    pub link_keeps_address: bool,
    /// Field-name suffix used by the vendor's elicitation schema for free-text "other" notes.
    pub elicit_other_suffix: Option<&'static str>,
    /// Built-in SVG asset path for the vendor's mark.
    pub logo: &'static str,
    /// Relative path to the agent's primary MCP configuration file (relative to `default_home_rel`, or to the home root when `mcp_config_in_home_root` is true).
    pub mcp_config_rel: Option<&'static str>,
    /// Candidate filenames checked in order when the agent accepts more than one filename (`["opencode.json", "opencode.jsonc"]`).
    pub mcp_config_alt_rels: &'static [&'static str],
    /// Whether `mcp_config_rel` sits directly in the user's home root (or `$CLAUDE_CONFIG_DIR`) rather than inside `default_home_rel`.
    pub mcp_config_in_home_root: bool,
    /// Serialization shape of the agent's MCP configuration file.
    pub mcp_shape: Option<McpConfigShape>,
    /// Whether stdio/http entries in `StandardMcpServers` include `"type": "stdio"` / `"type": "http"` (`Claude`, `Droid`, `Omp`).
    pub mcp_entry_has_type: bool,
    /// JSON key used for a remote server's URL in `StandardMcpServers` or `CodexToml` (`"httpUrl"` for Gemini, `"url"` for the rest).
    pub mcp_remote_url_key: &'static str,
    /// Optional CLI subcommand specification for registering `cursio mcp` via the agent's own binary (`mcp_setup.rs`).
    pub mcp_cli_setup: Option<McpCliSetup>,
    /// Project-relative MCP config paths, in the order the agent reads them; for an agent with no settings sheet (omp) they are the files of a project that the
    /// Customize view lists servers from (`customize::server_files`).
    pub mcp_project_discovery_rels: &'static [&'static str],
    /// Home-relative MCP config paths; for an agent with no settings sheet they are the person's files that the Customize view lists servers from
    /// besides `mcp_config_rel` (`customize::server_files`).
    pub mcp_home_discovery_rels: &'static [&'static str],
    /// Whether the user-level MCP config file contains an embedded `"projects": { "<root>": { "mcpServers": ... } }` map (`Claude`).
    pub mcp_has_embedded_projects_table: bool,
    /// Subdirectory under the agent's home folder where skills (`<name>/SKILL.md`) are linked (`Some("skills")` or `None`).
    pub skills_subdir: Option<&'static str>,
    /// Explanation shown when the agent is in the Library list but is not offered skills (`Gemini`).
    pub no_skills_reason: Option<&'static str>,
    /// Whether the parent of `default_home_rel` existing on disk (`~/.omp`, `~/.pi`) counts as the agent having been run here.
    pub parent_dir_marks_presence: bool,
    /// Whether the agent has a start-of-session hook that can take Cursio's Teach hint (`library::Agent::can_take_hint`).
    pub can_take_session_start_hint: bool,
    /// Subdirectories under the agent's home folder where slash commands / prompts live (`(subdir, is_toml)`), used by `library_import`.
    pub prompt_folders: &'static [(&'static str, bool)],
    /// Hook parsing and installation behavior for this vendor (`None` when the agent speaks Warp's protocol natively with nothing to install, i.e. `omp`).
    pub hooks: Option<&'static dyn VendorHooks>,
    /// Local session file storage, listing, digest folding, and handoff parsing for this vendor (`None` when the agent keeps no local session files Cursio reads directly).
    pub sessions: Option<&'static dyn VendorSessionStore>,
    /// Single-agent ACP wire quirks, custom JSON-RPC methods, settings synthesis, and option-label overrides.
    pub acp_quirks: &'static dyn VendorAcpQuirks,
    /// Session listing and content lookup for vendors whose sessions are kept by the agent itself and discovered via ACP `session/list` (`crate::asked`).
    pub asked_sessions: Option<&'static dyn VendorAskedStore>,
    /// The colours of the agent's own mark, as its provider draws it (`mark::auto_rgb`, `widgets::brand_tile`).
    pub mark: VendorMark,
    /// What the in-window settings sheet of this agent reads from the agent's own files and says (`agent_sheet`), names of keys and files
    /// only (`None` for omp, whose sheet is its own, `chat_ui::omp_settings`, and for Grok).
    pub settings_sheet: Option<&'static SettingsSheet>,
    /// How the effort card of the model's menu looks for this agent: the word of its top stop where it has one, the kind of show, the
    /// palettes for Dark and Light and the shape of the handle (`effort_look`, drawn by `chat_ui::effort_card`). `DEFAULT_EFFORT_LOOK` for
    /// a card that has no look of its own.
    pub effort_look: EffortLook,
    /// What the words of a start line mean for how much the agent may do without the person's yes, and what it is at least (`power`). The cap
    /// on a helper's power reads it: a helper never starts with more than its Manager. `power::NO_POWER` says `unknown`, which is never refused.
    pub power: power::PowerTable,
    /// Where the newest version of the agent is told, and how the check reads it (`update_feed`, `update_check.rs`): nothing, a page, the latest
    /// release of a GitHub repository, a package of npm, a JSON manifest or an install script. `Feed::None` gives the agent no row in the list of
    /// newer versions.
    pub update_feed: update_feed::Feed,
    /// The line that updates the agent, as the agent's own `--help` words it (looked at on 2026-10-25, help text only, nothing was run), or, for an
    /// agent whose help names none, the card's own `npm install -g PACKAGE` way of getting it, which fetches the newest from the package that the feed reads:
    /// the notices' `Update` runs it where it is pressed, as a child of the person's login shell with no terminal (`agent_update_run.rs`), and
    /// `Open in Terminal`, which a row offers where the line needs the person, TYPES it into a new terminal tab, where Return is the person's.
    /// `None` where no line can stand: a newer version of that agent is told, and the row says in plain words to update it in its own screen.
    pub update_line: Option<&'static str>,
    /// The agent's own way to a newer MAJOR line where `update_line` stays inside the line that runs (`update_feed::Major`): the row of such a jump says what the agent says it does and
    /// offers `Open in Terminal`, which types the line and never runs it. `None` for an agent whose `update_line` goes across lines.
    pub update_major: Option<update_feed::Major>,
    /// The one mode of the agent in which it only reads, and what is known of a fork of its session (`side`): a SIDE, a question asked beside
    /// a Thread, is offered only for an agent that has one (`chat_ui/side`). `side::NO_SIDE` says it has none, and then it is never offered.
    pub side: Option<side::SideWay>,
    /// How the agent comes back from its session after its process was ended while its Thread was quiet (`wake`): `session/load`,
    /// `session/resume`, or never, with the reason. Only an agent that is certain to come back with what was said is let go of
    /// (`workspace/asleep.rs`); `wake::NOT_KNOWN` is what an agent with no card says.
    pub wake: wake::Wake,
    /// How the agent takes the tool servers that a session is given (`mcpServers` of `session/new`, `load` and `resume`): as programs it starts
    /// itself, which is the protocol's baseline, as an address, or not at all, the agent starting only the servers of its own list (`ToolsDoor`).
    pub tools_door: ToolsDoor,
    /// Whether the agent has no tool of its own that asks the person a question, or has one in some of its modes only (dsh's ACP profile has none:
    /// a call of one ends in `unknown tool`; Codex has `request_user_input` in its Plan mode and none in its Default mode). Cursio gives such an
    /// agent its own `ask_user_question` among the tools it offers. The words of that tool say whose tool is the one to use: a card with no
    /// fact about a mode of its own (dsh) sends a model to its own tool first where it has one, and a card that has one in ONE mode says which
    /// (`VendorAcpQuirks::question_tool_in_one_mode`, Codex), so that in every other mode this tool is the one. Every other card has a way of
    /// its own to ask in every mode and is not given a second.
    pub lacks_question_tool: bool,
    /// How a person gets the agent, the way to prefer first (`first_hour`): the lines are shown, copied, or typed into a terminal and never run.
    /// The first screen, the Thread's band of an agent that is not installed and the Agents page all read this one list, in this order, and the
    /// first line is the one that `Install in a terminal` types. Empty where no way is known to be right: the homepage is where to look.
    pub install: &'static [first_hour::InstallWay],
    /// The line that is typed into a Terminal to sign in to the agent (`firstrun::sign_in_line` reads it): its own program, and the way it has to be
    /// told where it has one (`claude auth login`); where it has none it asks on its first screen, and the line is only the program.
    pub sign_in: &'static str,
    /// Windows of versions of the agent's program that are known not to work, with the words that say so (`first_hour::KnownBad`, A3); empty where
    /// no version is known to be bad. Only an agent that has a row is asked for its `--version`, and only a version inside a window is told of.
    pub known_bad: &'static [first_hour::KnownBad],
    /// What the first screen says of the agent beside the rest of its card (`first_hour::FirstScreen`; `STANDARD` where the card says nothing): what setting it up
    /// gives, whether it says when it asks, whether its program has to be here, whether it needs nothing, and what says it is signed in. The first screen
    /// shows every card, and reads this where it used to read a table of the nine.
    pub first_screen: first_hour::FirstScreen,
    /// The flag that a Terminal helper started with a model takes for it (`--model`), where the agent's CLI has one (`catalogue::terminal_model_flag`).
    pub terminal_model_flag: Option<&'static str>,
    /// What the rest of Cursio asks of the card about its sessions (`session_facts::SessionFacts`; `NONE` where it keeps none): the words that go back to one,
    /// how its file is written, how its own screen forks one, whose skills folders it reads, and its word in the JSON of a list of sessions.
    pub session: session_facts::SessionFacts,
    /// Whether `cursio mcp install` puts Cursio's tools on the agent's own list of servers (`mcp_setup::Agent`): true for the agents it was
    /// built and tried for, each by a command or a file that was run against the real program. A card that says false has its list read by the
    /// library and never written to by this, and its row on the Tools page says that the person adds the tools by hand (`mcp_setup::apart`).
    pub mcp_install: bool,
    /// The extension of Cursio's that the agent loads from a folder of its own (`extension::Extension`; `plugins::Which` is one for every card that
    /// has one): pi's and OpenCode's. None for an agent that has nothing of the kind to install.
    pub extension: Option<extension::Extension>,
    /// What `cursio hook` reads of the card by the agent's name (`hook_words::HookWords`; `NONE` where the agent runs no such command).
    pub hook_words: hook_words::HookWords,
    /// What the agent does with the folder it is started in, and the flag of its own that keeps it where the Thread says (`launch_folder::LaunchFolder`;
    /// `STAYS` where it works in the folder it was started in). omp started in the person's home folder works in `/tmp`.
    pub launch_folder: launch_folder::LaunchFolder,
    /// The places under the person's home, besides `default_home_rel`, where the agent keeps files of its own (`own_files`: a plan it writes, a
    /// note, a session): OpenCode's DATA folder holds its sessions and its sign-in and is not the folder of its settings. Empty where the agent
    /// keeps all it has in its home folder.
    pub own_places: &'static [&'static str],
    /// The second mode of the agent's own protocol that carries the questions of its tools over the same pipe (`rpc_ui::RpcUi`; fix187: omp's `--mode rpc-ui`).
    /// The card says what the mode is; whether the installed program lists it is read from its own `--help` (`acp::omp_mode`). None where there is no such mode.
    pub rpc_ui: Option<rpc_ui::RpcUi>,
    /// Whether the agent refuses a tool server that is a program: dsh's ACP profile takes tool servers at an address only, and a program in
    /// `mcpServers` ends in an error that names them. Such an agent is given Cursio's own tools at an address and nothing else, and the Thread
    /// says what it left out. False for every other card: an agent that is given Cursio's own tools at an address (`tools_door`) and starts
    /// programs all the same is still given the person's other tool servers as programs, as it ever was.
    pub refuses_programs: bool,
    /// Whether the agent is told that this program runs commands for it (ACP `clientCapabilities.terminal`, answered by `terminal/create` and the four
    /// that follow it: `acp::engine::client_terminal`). A SPIKE of fix188 (t3): false for every card, so that no real agent is told, and the only
    /// thing that turns it on is a stand-in begun with `cursio acp --client-terminal`. A command that the client runs is not inside the agent's own
    /// sandbox, so a card turns this on only after one real turn has been looked at (`fix188_agent_doors`).
    pub client_terminal: bool,
    /// The names that a SESSION of this agent leaves in the environment of what it runs (`outer_session`, b856), and that a program of Cursio's must not
    /// carry on to a pane or to an agent it starts: Claude Code's `CLAUDECODE` and its session ids, which make a Claude Code started under them
    /// take itself for a nested session; Gemini CLI's `GEMINI_CLI_IN_SHELL`, which its own guard against a nested interactive session reads. Exact
    /// names only, never a folder an agent reads for itself (`config_env_vars`) and never a person's own `ANTHROPIC_*`. Empty where no agent of this card
    /// leaves such names that were seen or that its published source sets.
    pub outer_session_env: &'static [&'static str],
    /// How the agent's own screen draws the box that holds what is typed and not sent (`draft_frame::DraftFrame`, `build140` t1): where it starts and ends,
    /// its mark, the rows that are no words (rules, hint lines, a placeholder) and what says the screen is not at its box. The switch to the Thread reads
    /// the words out of the screen with it, and only where the whole frame is there; a diagnostic that asks where an agent's prompt is (`server_prompt`)
    /// finds the box by the same frames. None where nobody has written the frame: nothing is read from that agent's screen. Every card has one but Cursor
    /// Agent's (the reason is beside its `None`; the unified program that the name can be now is read by Grok's frame, `draft_frame_for`) and dsh's (its screen is a profile that only exists where a person made it, and none was captured). Claude Code, Codex, omp and OpenCode were read on their real screens
    /// of 2026-11-05, Droid, Grok, Gemini CLI, Devin, Antigravity, Hermes Agent and pi on those of 2026-12-04. A card is `ghost` where the screen's text cannot say
    /// which words are the person's (omp completes the word being typed in a dim colour, Hermes Agent shows an example sentence, pi has no mark), so it is read only
    /// with the cursor.
    pub draft_frame: Option<&'static draft_frame::DraftFrame>,
    /// The words that the agent's own program is started with to say which version of it is installed, as its own `--help` words them
    /// (`-v, --version`; the program's first line is the answer, `update_check::agents::installed_in` reads the version out of it). The check
    /// reads it, and so does the row of an update that the window follows once the agent's `update_line` has ended (`update_check::agents::
    /// read_again`). `None` where no such way was looked at: the version of that agent is not read and a newer one is not told of.
    pub version_args: Option<&'static [&'static str]>,
    /// How long a start of this agent takes when the Mac is busy, in seconds (fix209, `typical_start`): a Thread says that the agent has not answered
    /// yet (`chat_ui::cards::Starting`) only after this long, for a start that is slow for every agent of its kind is no silence. omp's session came 4 s
    /// after the request on a quiet Mac and 14 to 17 s after it on a loaded one (the owner's helper Threads and the throwaway server of fix209), so its
    /// card says 45; `DEFAULT_TYPICAL_START_SECS` is for the rest.
    pub typical_start_secs: u64,
    /// How long the FIRST session that a run of this agent is asked for from nothing (`session/new`, and the fork that a first start makes) may go unanswered, in seconds, where the
    /// agent's first start is known to take longer than the 120 s that every session is given (`acp::engine::SESSION_WITHIN`): a Thread waits that long for it before it says that the agent
    /// said nothing (b2793: the very first `session/new` of a Hermes Agent with a fresh home took over 120 s). A session that goes back to one of an earlier time, one that is opened in
    /// a Thread that is up, and every session of a card that says `None` are given the 120 s. It is a bound that the card chose and not a time that was measured, and it only lengthens
    /// a wait: a number below 120 changes nothing. The engine names no agent: this is how the card says it.
    pub first_session_within_secs: Option<u64>,
    /// What this agent keeps of the seven kinds that the Customize view lists (skills, MCP servers, rules, commands, hooks, subagents, plugins),
    /// and where Cursio reads each from (`customize.rs`; build172, C1). The Thread's `/` menu reads its folders from here too
    /// (`customize::slash_places`). A kind that nobody has looked up is `Cell::Unknown`: drawn as a quiet line, never as a zero.
    pub customize: customize::Customize,
    /// Which of a Thread's options the agent's own screen is started with when the Thread is switched to it (`Product::terminal_with`, `build176_switch_keeps_the_picks` s2): the model
    /// (with `terminal_model_flag`) and how much it thinks, each only where the agent's own `--help` names a flag for it.
    /// `TerminalPicks::NONE` where it names none: the screen of that agent begins as it always did, at the agent's own defaults.
    pub terminal_picks: terminal_picks::TerminalPicks,
    /// A level of effort that the agent's own settings force on every session, whatever a Thread or a flag asks (`forced_effort`, `build176_switch_keeps_the_picks` s3): the key, the levels it
    /// takes and the files it is read from. A Thread of such an agent says the level and where it is set instead of offering a slider that does nothing. None where no such setting was seen.
    pub forced_effort: Option<forced_effort::ForcedEffort>,
    /// What the card knows of the agent on Windows (`windows::OnWindows`, `build180` t1): whether it has a program of its own there or runs in
    /// WSL only, where its program and its files stand under the profile, and what it asks of the computer. Only what a saved page of the plan
    /// says is written; an agent that none was read for is `OnWindows::UNKNOWN`. A card that says `NeedsWsl` has no install line on Windows
    /// (`windows::install_here`), and neither has one that says where to look in the place of a line (`OnWindows::install_words`); a card that
    /// names the line that is for Windows (`install_with`) is shown that one there.
    pub windows: windows::OnWindows,
    /// How a switch between the agent's own screen and its Thread keeps what the person picked on either side (`session_picks`): how the agent's own files say what they set on the
    /// screen since it began (laid over what the pane held, so that the Thread shows what the screen did), and the flag that starts the screen in the Thread's mode. `NO_PICKS` where no
    /// file was seen to say it and the agent's help names no such flag: the pane's held picks stand and the screen begins in the agent's own mode.
    pub session_picks: session_picks::SessionPicks,
    /// How to read what the agent says runs now, for the group `Running` of the Sessions panel (`sessions::Reader`, build272): the function and how often
    /// it is asked. It READS what the agent keeps, or asks a program that only lists, and never starts the agent, resumes or stops a session, or writes
    /// into the agent's folder. `None` where the agent has no list that can be had that way, and the card says why in a line over its `running`.
    pub running: Option<crate::sessions::Reader>,
    /// What KIND each of the agent's modes is (`mode_look`, `design39`): asks first, edits only, plans, auto, full access, read only. The Thread's mode rows and the chip of
    /// the bar wear one picture for each kind (`chat_ui::mode_rows`); the agent's own line about a mode is never reworded. `NO_MODE_LOOK` where nobody has read the agent's
    /// modes: every row is a quiet dot, which claims nothing.
    pub mode_look: mode_look::ModeLook,
    /// Whether the agent has a second screen onto a session that runs (`join::Door`, build273): who keeps the session so that the agent's own screen can go to it, or why
    /// no door is there. `Join a session...` lists only what `running` finds and opens a door only where this card has one; it never starts a second agent on a session
    /// that runs, so an agent whose only way back is to start itself again says so in one line.
    pub join: join::Door,
    /// The AIR extensions (`_meta.jetbrains.air`, `acp::air`) that the agent's ACP bridge takes when the client names them in `initialize`: the names of the capabilities that Cursio declares to it,
    /// and exactly the ones that something in the Thread reads (`build317`: `sessionFailure`, `recommendedValue`; b2482: `asyncTasks`, whose frames are rows of the roster; b2200: `diffPatch`, the exact patch of a change, which says where in its file the change is; `backgroundSubagents`: the prompt ends at the turn's result while a helper goes on, and what comes after is a turn of the agent's own, `starts_own_turns`). Empty for an agent with no such bridge: its `initialize` is then byte for byte what it
    /// was before, with no `jetbrains` word in it. A new fact about which extension a bridge takes goes here, in the card of that agent.
    pub air: &'static [&'static str],
    /// How the agent's models are read with no Thread of it (`model_list`, build322): a command of its own program that prints them, a one-shot connection that makes a session
    /// and lets go of it, one that goes no further than the answer to `initialize` where that lists the models (no session at all), or none, with the reason. The first menu's tab of this agent lists them when a Thread of it never did (`models_probe`); a way that would leave a
    /// session in a person's list is never put here.
    pub model_list: model_list::ModelList,
    /// The commands that the agent's own screen has and that a Thread of it does not run, as its screen spells them (lower case, no slash). The Thread's `/` menu offers each one
    /// as a way to that screen once something is typed that it begins with, and a line typed with one of them says where the screen is instead of going to the model, which
    /// would take it for words (some agents end the turn for it with no answer at all). Only names that the window has no command of its own under, and that the common list
    /// of the window (`chat_offer`) does not hold already: every agent's screen has the common ones, and this list is what one agent's screen has besides. A name that the agent
    /// advertises, or that a skill is called, stays the agent's whatever stands here. Empty where nothing is known to be missing.
    pub screen_only: &'static [&'static str],
    /// Where `Sign in` goes in a Thread of this agent (`SignInRoute`), way by way: the agent drives the browser itself (`authenticate`), or the card's own `sign_in` line is run at the
    /// terminal of the pane. An agent whose page ends in a code to paste has no place in a Thread for it, so its card says `AtTerminal`, and for which ways.
    pub sign_in_route: SignInRoute,
    /// How long this agent may take to answer `initialize`, in seconds, where its start is known to take longer than the 30 s that every program on the disk is given (`acp::engine::START_WITHIN`): a
    /// Thread waits that long before it says that the agent did not answer, and says `still starting` after the 30 s (b3472: the launcher of Hermes Agent syncs its dependencies into every new data
    /// root before it answers, 20 to 26 s on a quiet Mac and 59 to 82 s at a load of 20). A number below 30 changes nothing, and a program that a package runner starts keeps the longer wait that it has. It
    /// is a bound that the card chose with room and not a time that was measured, and it only lengthens a wait. The engine names no agent: this is how the card says it. A program that is still running past
    /// the number and said that it is getting itself ready, or printed a line within the last minute, is not given up on there but at a quarter of an hour (`acp::engine::LONG_START_MOST`), and the words of a start that
    /// is given up on say that the agent was slow and not that it may not speak the protocol (`Engine::slow_start_words`). A card that gives a number quotes the longest start that was recorded for the agent next to it.
    pub initialize_within_secs: Option<u64>,
    /// How the briefing (`briefing`: where the agent is and how Cursio works) reaches this agent on each surface, or that it cannot (`delivery`, a slice at the END of the list):
    /// in a Thread, the system prompt or the first message; on its own screen, a start hook, the skill, or nothing, with the reason. The words are the same for every agent; this
    /// is the one place that says how each is reached.
    pub delivery: delivery::Delivery,
    /// What the agent's own screen takes for the things that Settings reaches too (`own_screen`, a slice at the END of the list): how the person is signed out, the word that manages the
    /// servers, plugins, rules and hooks, and the one that shows what was allowed. `own_screen::NOTHING_KNOWN` where no list of the agent's commands was read: no link is offered.
    pub own_screen: own_screen::OwnScreen,
    /// The line that ends the agent's session on its own screen and leaves the shell behind (`exit_line`, a slice at the END of the list): a command of the agent's own documented list, with its slash,
    /// which the window types at the agent's prompt to let an idle agent of a terminal sleep (`workspace::asleep_watch`) and which a restart's resume line brings back. None where no page of the agent
    /// documents a line that ends it (a card never guesses one: a line that is no command is a message to the model), and such an agent is never let go of. Never a key, a signal or a prompt of words.
    pub exit_line: Option<&'static str>,
    /// The oldest and the newest version of the agent's own program that a real recording or a real run was made on (`tested_versions`, a slice at the END of the list): what the facts of this card
    /// were looked at on, and where the version on a person's disk stands against them (`tested_versions::standing_of`). None where nothing real was seen, which no agent that ships has (a test says so).
    pub tested_versions: Option<tested_versions::TestedVersions>,
    /// The profiles that are the two forms of the agent's program (`profile_forms`, a slice at the END of the list), where its Thread and its screen are not two programs or two flags but two profiles of one:
    /// dsh's. None for every other agent, whose screen is its program and whose Thread is the adapter or the flag that its card names.
    pub profile_forms: Option<profile_forms::ProfileForms>,
    /// The flags of the agent's start line and what a restart makes of each (`restart_words`, a slice at the END of the list): which keep the agent as it was and which only widen it, so that the
    /// rule the person chose for the agent (`Rule`) can leave out the ones that widen. Empty where nothing was read of the agent's flags: every flag is then one that nothing can tell.
    pub restart_words: &'static [restart_words::Word],
}

/// Where a Thread sends `Sign in` for an agent (`VendorSpec::sign_in_route`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignInRoute {
    /// The agent signs itself in when it is asked to (`authenticate`) and the page it opens in the browser needs nothing from the person but a press: what a
    /// way is that says no `type`, for every card that has not been seen to end in a code.
    InThread,
    /// For the ways named here (their ids, as the agent's own `initialize` lists them), the card's own `sign_in` line is run at the terminal of the pane: the page that such a way
    /// opens ends in a code that the person has to paste somewhere, and a Thread has no place for it (Grok's, Antigravity's Google code, Devin's one-time code). It is the line that the
    /// first screen and Settings run, so the three say the same. Every other way of the card is gone through as on any card of `InThread`: a key of the person's own has no page,
    /// the real Gemini CLI answered `authenticate` of its key with `{}` and went on in the Thread, and what the card does not name is not taken away from the agent.
    AtTerminal(&'static [&'static str]),
}

impl SignInRoute {
    /// Whether the way with this id is run at the terminal of the pane in place of being given to `authenticate`.
    pub fn at_terminal(&self, way: &str) -> bool {
        matches!(self, SignInRoute::AtTerminal(ways) if ways.contains(&way))
    }

    /// Whether the card sends any way to the terminal: what Welcome, Settings and the Thread say of its `Sign in` that is not about one way.
    pub fn any_at_terminal(&self) -> bool {
        matches!(self, SignInRoute::AtTerminal(_))
    }
}

/// What a card's `typical_start_secs` is when its agent has no start that is known to take long.
pub const DEFAULT_TYPICAL_START_SECS: u64 = 20;

/// How an agent takes the tool servers of a session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolsDoor {
    /// As programs that the agent starts itself and speaks to over their input and output: the protocol's baseline, which every card but one
    /// has. Nothing is changed for these.
    Stdio,
    /// As an address that the agent is told and speaks to over HTTP (`dsh --profile acp` says `mcpCapabilities.http` and refuses a program).
    /// The Thread opens a door of its own for it (`mcp_http`) and names the address and the key in the request.
    Http,
    /// Not through the request at all: the agent starts only the tool servers of its OWN list (a file) and takes the list of `session/new` with no error and no use of it (Devin
    /// 3000.14.30821, SEEN twice: its own `mcp_list_servers` answered `No servers found`, the program of the entry was never started, and its `initialize` names the file in
    /// `_meta.mcpConfigPath`). A Thread gives such an agent no list, says in its footer that it has none of Cursio's tools, and the Tools page tells the way that is left: the
    /// agent's own `mcp add`, which `Give` runs (`mcp_cli_setup`).
    File,
}

/// How a Stop of ONE helper reaches an agent that has a way of its own for it (`VendorAcpQuirks::helper_stop`). The helper is a session of its own on the agent's connection and the agent is asked about
/// THAT session; that the helper has ended is the agent's own word and never the Thread's guess.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelperStop {
    /// ACP's `session/cancel` for the helper's session, which is a notification: the agent answers nothing, and the helper ends by its own notice, or does not.
    Cancel,
}

/// What a person may ask an agent to do about ONE of its helpers, in words (`VendorAcpQuirks::helper_asks`), where the window has no Stop or steer of the agent's own to press for it. The panel of a
/// helper then has a button for each ask that the card allows; a press puts a sentence that names the helper into the Thread as a message of the person's, and what the agent does with it is the agent's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HelperAsks {
    /// `Ask to stop`: the agent has a tool of its own that ends one of its helpers.
    pub stop: bool,
    /// `Ask to steer`: the agent can take a word for one of its helpers, to tell it or to end it and begin it again with the word.
    pub steer: bool,
}

impl HelperAsks {
    /// No ask is offered: the default of a card.
    pub const NONE: HelperAsks = HelperAsks { stop: false, steer: false };
    /// Both asks.
    pub const BOTH: HelperAsks = HelperAsks { stop: true, steer: true };

    /// Whether any ask is offered.
    pub fn any(self) -> bool {
        self.stop || self.steer
    }
}

/// What the ACP engine must do for a vendor-specific incoming JSON-RPC request or notification.
#[derive(Debug, Clone, PartialEq)]
pub enum VendorRpcAction {
    /// `cursor/ask_question`: questions with options to present sequentially, or skip replies when empty / non-interactive.
    AskQuestions {
        call: String,
        queries: Vec<cursor::Query>,
        empty_reply: serde_json::Value,
        nobody_reply: serde_json::Value,
    },
    /// `cursor/create_plan`: a plan to display and ask the user whether to accept.
    CreatePlan {
        call: String,
        name: String,
        overview: Option<String>,
        plan_text: String,
        chat_body: String,
        steps: Vec<crate::acp::Step>,
        offers: Vec<String>,
        nobody_reply: serde_json::Value,
    },
    /// `cursor/update_todos`: updated todo steps (and whether `merge: true` was set on phases), plus optional JSON-RPC reply.
    UpdateTodos {
        merge: bool,
        steps: Vec<crate::acp::Step>,
        reply: Option<serde_json::Value>,
    },
    /// `cursor/task`: a helper subagent task notification or request.
    HelperTask {
        call: String,
        title: String,
        took_ms: Option<u64>,
        subagent: crate::wire::SubagentNote,
        reply: Option<serde_json::Value>,
    },
    /// `cursor/generate_image`: a generated-image notification or request.
    GenerateImage {
        call: String,
        title: String,
        file_path: Option<String>,
        details: Vec<crate::acp::Detail>,
        reply: Option<serde_json::Value>,
    },
    /// The start or the end of a helper that a program says in a notice of its own and not in the update of a call (the unified Cursor Agent's `_x.ai/session_notification`:
    /// `subagent_spawned` and `subagent_finished`): the helper as the roster holds it, and the note that tells a pane how many helpers there are. The call that started the helper
    /// has its own row, so nothing is drawn and no call is ended (the `ToolEnded` of `HelperTask` belongs to a call that has no row of its own). `wakes` is where the notice of an
    /// end says that the program wakes the agent with a turn of its own to read the result; it is false for a start and for an end that says nothing of it.
    HelperNotice { helper: Box<crate::acp::plan::Subagent>, subagent: crate::wire::SubagentNote, wakes: bool },
    /// A request that this card reads as a FORM (Grok's `_x.ai/ask_user_question`): `form` is the `elicitation/create` params that the card made of it, which the engine asks as it asks any form, and
    /// `request` is the request as the agent sent it, kept for the answer, which goes back through the card's own `form_reply`.
    Form { card: VendorId, form: serde_json::Value, request: serde_json::Value },
    /// A fire of the schedule that the agent keeps itself (Grok's `_x.ai/scheduled_task_fired`, a notice): the session it was told on. Nothing is drawn; the engine keeps it until the helper that the
    /// fire spawns begins (`VendorAcpQuirks::is_scheduled_turn`), so that the helper is told from one that the person's own work started.
    TaskFired { session: String },
    /// A command that the agent put in the background, or its end, said in a notice of the agent's own and not in the call that began it (Grok's `_x.ai/task_backgrounded` and `_x.ai/task_completed`): the
    /// id that the agent names the task by, the command where the notice says it, and how it ended where the notice is the end (`None` for the start). The roster holds it as a task of the agent's, with no
    /// card of its own in the Thread.
    BackgroundTask { id: String, command: Option<String>, ended: Option<crate::acp::plan::AgentStatus> },
    /// The program says that a turn of a session is over, in a notice of its own (Grok's and Cursor Agent's `_x.ai/session_notification` with `turn_completed`): the session it is told on and how the turn
    /// ended. It ends a turn that the agent began by itself (`starts_own_turns`) at that moment and not when the agent has been quiet for a while; it does nothing for a turn that a prompt of ours opened,
    /// which the answer to the prompt ends, and nothing for a session that is not this Thread's (a helper's own turn is told the same way).
    OwnTurnOver { session: String, reason: String },
}

/// Outcome of a vendor-specific slash command or local setting change (`omp`'s `/modelpreset`, `/smol`, `/slow`, `/role`, `omp_preset`).
#[derive(Debug, Clone, PartialEq)]
pub struct VendorSlashOutcome {
    /// New model id to apply to the active session (`session/set_model` or `session/set_config_option`) and `settings`.
    pub set_model: Option<String>,
    /// New preset name to record on the `omp_preset` setting in `settings`.
    pub set_preset: Option<String>,
    /// Whether `told_settings` should be emitted unconditionally when `settings` is non-empty (`apply_omp_preset`).
    pub force_tell_settings: bool,
    /// Status or error note to emit to the terminal and window.
    pub note: String,
    /// Whether `note` is an error (`true`) or informational (`false`).
    pub bad: bool,
}

/// What a card may read of the turn that a Stop ended, for the notes that it may say under the Stop (`VendorAcpQuirks::stop_leaves_commands_note`).
/// It is what the engine knew when the Stop came and nothing more: a card never reads the rest of the Thread.
pub struct StoppedTurn<'a> {
    /// Whether a shell command was running (begun and not ended) when the Stop came.
    pub command_ran: bool,
    /// What each shell command of the turn gave back, as the agent told it (the words of its `rawOutput` and the text of its `content`), in no
    /// order: a card that knows the words of its agent's own adapter for a command that a Stop leaves behind looks for them here, and a result
    /// that does not begin with them is not theirs (a command that prints the words, `rg` over a file that holds them, is not a command that was moved).
    pub command_results: Vec<&'a str>,
}

/// One call of the turn that a Stop ended, for a card that is asked whether the Stop left something running that no open call stands for any more
/// (`VendorAcpQuirks::stop_left_jobs`). Like `StoppedTurn` it is what the engine knew when the Stop came and nothing more.
pub struct StoppedCall<'a> {
    /// The title as the turn keeps it. A tool that its agent names by its plain name keeps it (dsh's `job_output`), but a command's title is the first line of the
    /// command (`dialect::normalize_title`), so a card that wants to know what a command was given reads `input`.
    pub title: &'a str,
    /// What the call was given (`rawInput`), where its agent said it.
    pub input: Option<&'a serde_json::Value>,
    /// The words of what the call gave back, read as `StoppedTurn::command_results` reads them (the words of its `rawOutput` first, then the text of each block of its
    /// `content`, each in the order it stands in the call). None for a call that has not come back, and for one that gave back nothing.
    pub results: Vec<&'a str>,
}

/// What a card reads of the words of a command's result (`VendorAcpQuirks::command_result`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CommandResult {
    /// What the command printed, without the marks that the agent writes around it for its model. Empty where the command printed nothing.
    pub printed: String,
    /// The code that the command ended with, where the words say it.
    pub exit: Option<i32>,
}

/// What a failed turn was, where an agent says it in a field or in a sentence of its own, so that the words of its message are not what is
/// guessed at (`fix184`, `VendorAcpQuirks::failure_in_answer` and `failure_cause`). The ones that the Thread tells apart by what it offers a
/// person to do, and the three that decide whether a turn is sent again; every other failure has no cause here and is told in the agent's own
/// words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FailureCause {
    /// Nothing is signed in, or the login is no longer taken: the Thread offers to sign in.
    SignedOut,
    /// A limit that lifts by itself, in a minute or in a few hours.
    RateLimit,
    /// A limit of the plan: credits that are out, a bill that is owed, a plan that does not take the request.
    PlanLimit,
    /// The model that was asked for is not to be had.
    ModelGone,
    /// The service said it cannot take the request now (overloaded, or a server error of its own): a turn that failed so is sent again by itself.
    ServiceBusy,
    /// The connection to the service dropped, or never came: sent again as well.
    ConnectionLost,
    /// The agent did not take the request (invalid, or too long): the same request is the same answer, so it is never sent again. It has no
    /// lead of its own, and is told in the agent's words.
    BadRequest,
}

impl FailureCause {
    /// How a failure of this cause begins in the words that go to the window (`chat_states::plain_error` reads the state of a Thread from
    /// them and says its own line over the agent's): each lead is a phrase that the window already knows by its meaning, and
    /// `acp::tests::failures_told` pins the pair so that a lead cannot be reworded into a failure that reads as any other. A cause that the
    /// window has no state for has none.
    pub fn lead(self, who: &str) -> Option<String> {
        let who = if who.trim().is_empty() { "The agent" } else { who.trim() };
        Some(match self {
            FailureCause::SignedOut => format!("{who} is not signed in"),
            FailureCause::RateLimit => format!("{who} hit a rate limit"),
            FailureCause::PlanLimit => format!("{who} hit its plan limit"),
            FailureCause::ModelGone => format!("{who} says the model is not available"),
            FailureCause::ServiceBusy => format!("{who}'s service is overloaded"),
            FailureCause::ConnectionLost => format!("{who}'s connection failed"),
            FailureCause::BadRequest => return None,
        })
    }
}

/// A failure that an agent said as its answer, and then ended the turn well with (`VendorAcpQuirks::failure_in_answer`): what it said, whole,
/// and the cause where its card knows one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaidFailure {
    pub cause: Option<FailureCause>,
    pub said: String,
}

/// What an adapter says of its own work in the voice of the agent, as a chunk of the answer (`VendorAcpQuirks::adapter_line`): the Thread
/// shows it as a note, and it is no part of what the agent answered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AdapterLine {
    /// A line that is a note of the Thread and says how the adapter is getting on (pi-acp's `Retrying (attempt 1/3, waiting 2s)...`).
    Note(String),
    /// The line that ends the adapter's tries: it is said whether the tries won or not, so a turn that ends well with nothing said after it
    /// is a turn whose answer never came (pi-acp's `Retry finished, resuming.`).
    TriesOver(String),
}

/// Single-agent ACP wire quirks, custom JSON-RPC methods, settings synthesis, and option-label overrides.
pub trait VendorAcpQuirks: Send + Sync {
    /// Another adapter's id for the edit mode chosen by Cursio for a task in its own Worktree. Never a replacement for a person's choice.
    fn task_edit_alias(&self, _mode: &str) -> Option<&'static str> {
        None
    }

    /// Handles a vendor-specific incoming JSON-RPC request (`id.is_some()`) or notification (`id.is_none()`).
    fn handle_custom_rpc(
        &self,
        _method: &str,
        _id: Option<&serde_json::Value>,
        _params: &serde_json::Value,
    ) -> Option<VendorRpcAction> {
        None
    }

    /// Recognizes a vendor-specific `session/request_permission` ask shape (`pi-acp`'s `pi-ui-*` select/confirm/input dialogs).
    fn permission_ask_shape(
        &self,
        _call: &str,
        _offer_names: &[String],
        _allow_once_count: usize,
    ) -> Option<(Vec<String>, crate::chat::Shape)> {
        None
    }

    /// Recognizes a vendor-specific notification that comes as an answer chunk (`pi-acp`'s `_meta.piAcp.notify` on `agent_message_chunk`), before a
    /// turn and in one. Returns `Some(Some((text, bad)))` for a non-empty note, `Some(None)` to swallow an empty notify chunk, or `None` when not a
    /// vendor notify.
    fn pre_turn_notify(&self, _update: &serde_json::Value) -> Option<Option<(String, bool)>> {
        None
    }

    /// Whether an ACP failure indicates that the agent refuses `mcpServers` in `session/new|load|resume` (`pi-acp`).
    fn should_retry_without_mcp_servers(&self, _err_message: &str, _err_data: Option<&serde_json::Value>) -> bool {
        false
    }

    /// Whether an ACP prompt failure indicates that nothing is signed in (`omp`'s internal error `-32603` with `/login` or `No API key found for `).
    fn is_signed_out_error(&self, _code: i64, _data: Option<&serde_json::Value>) -> bool {
        false
    }

    /// Whether the words of a failed prompt are this agent's own sentence for a sign-in that was never made, where it says it in no code and no field (dsh with no key for its model route: `no API key for provider
    /// route "deepseek-official"; store DEEPSEEK_API_KEY ...`). The engine then reads the cause as signed out (`Engine::cause_of`), so the terminal's screen, the rail and the footer say `dsh is not signed in` as the
    /// Thread does. A card says its own agent's whole sentence and no shorter one: the same few words from another agent are another problem, and that agent is not given a sign-in for them.
    fn says_signed_out(&self, _said: &str) -> bool {
        false
    }

    /// Whether the refusal of a NEW session says that the agent was never set up, though the agent words it as a fault of its own (Hermes Agent with no provider: `Internal error` with the details
    /// `storage_unavailable`). `ways` are the ways to sign in that `initialize` listed, each by its id and whether it is one that runs at a terminal: the refusal is read by that pair
    /// of facts and never by the words alone, so the same words beside another way, or at a prompt, are a fault like any other. The engine then asks for the sign-in as it does for the
    /// protocol's own `Authentication required`.
    fn start_means_setup(&self, _code: i64, _data: Option<&serde_json::Value>, _ways: &[(&str, bool)]) -> bool {
        false
    }

    /// Whether the refusal of a NEW session says that the services that the agent starts for a session did not start (Cursor Agent: `Internal error` with the reason `Failed to
    /// initialize session services`). That is the load of the machine and not a fault of the agent, and nothing of the session was made, so the engine asks for it again once, in
    /// silence. `said` is the failure as the Thread words it, the message and the reason together. A card says its own agent's words and no other's: the same few words from another
    /// agent are a failure like any other, and are said at once.
    fn start_failed_for_services(&self, _said: &str) -> bool {
        false
    }

    /// Normalizes a vendor-specific shell command output (`omp`'s `$ cmd` echo, `Wall time:` footer, and `Command exited with code N`),
    /// returning `(kept_content_blocks, exit_code)`.
    fn normalize_shell_output(
        &self,
        _content: &[serde_json::Value],
        _raw: &serde_json::Value,
        _input: Option<&serde_json::Value>,
        _status: &str,
    ) -> Option<(Vec<serde_json::Value>, Option<i32>)> {
        None
    }

    /// Extracts a vendor-specific subagent from a tool update (`opencode`'s `task` tool call with `rawOutput.metadata.sessionId`).
    fn extract_task_subagent(
        &self,
        _update: &serde_json::Value,
        _raw: Option<&serde_json::Value>,
    ) -> Option<Vec<crate::acp::plan::Subagent>> {
        None
    }

    /// The update of a call with the words of its result as a person reads them, where the program writes into them what is for its model, or says them where the engine does not look: the unified Cursor
    /// Agent follows a helper's answer with a `<subagent_meta>` block (its ids and numbers) and a `<subagent_result>` block (how to continue it), Hermes Agent heads a result with the tool's name and the word
    /// `result` and marks it as a bullet, Gemini CLI wraps the error of a tool of a server in the call and the response that it sent the model and ends the words of a command that went to the background with
    /// the key of its own screen, and Grok says the result of a tool of a server in `rawOutput`
    /// and leaves the update's content empty, and begins the message of a call of its `use_tool` that failed with a line that names the call. The card of the call would show those marks as lines, or show nothing. `None` where the update has no such shape, as it is for every card's but those, and for any
    /// shape that a recording did not show: such an update is left as the agent said it. Only what the result says is changed: what the engine reads of the frame besides (`rawOutput`, the helper's roster entry)
    /// is as the agent said it.
    fn result_without_marks(&self, _update: &serde_json::Value) -> Option<serde_json::Value> {
        None
    }

    /// The end of a call that a session which is loaded tells again with words only, given the change that the agent's own record of the session keeps for it (`session` is the session that is
    /// loaded): Hermes Agent's replay of a write says `✅ write_file completed for ...` and none of the text that was written, which its database holds as the call's arguments (`hermes_written`).
    /// `None` where the card has no record to read, the record has nothing of the call, or the update is not the end of such a call: it is then left as the agent told it. Asked only while a session is told again.
    fn replayed_change(&self, _session: &str, _update: &serde_json::Value) -> Option<serde_json::Value> {
        None
    }

    /// The words that a Thread which loads a session says once when the end of a call stays as the agent told it, words with no lines of what the call put in, because the agent's own record of the session cannot be
    /// read on this computer (the program that reads it is not here, or the record is not): Hermes Agent's writes and patches (`hermes_written`) are then rows of a file's name and no more. `None` where the card
    /// reads no record, where the update is no such end, and where the record can be read, for a row that stays bare then is bare for another reason and the words would be false of it. Asked only while a session
    /// is told again, of the ends that `replayed_change` gave nothing for.
    fn replayed_record_missing(&self, _update: &serde_json::Value) -> Option<&'static str> {
        None
    }

    /// The call that a session which is loaded tells again by the name of its tool alone, given what the agent's own record of the session keeps of it (`session` is the session that is loaded, `folder` the folder of
    /// the Thread): Gemini CLI's replay tells each call as ONE `tool_call` that has ended, titled `ReadFile` or `Shell`, with no file, no command and no words of what it printed, which its chat file holds
    /// (`gemini_replayed`). A hook of its own and not `replayed_change`, which is asked of the update that ENDS a call: this replay has none (the call begins and ends in its first frame), and the record is found by the
    /// folder of the Thread (`tmp/<name>/chats/`), which that hook is not given. `None` where the card has no record to read, the record has nothing of the call, or the frame is no such call: it is then left as the agent
    /// told it. Asked only while a session is told again, of the frames that begin a call.
    fn replayed_call(&self, _session: &str, _folder: &Path, _update: &serde_json::Value) -> Option<serde_json::Value> {
        None
    }

    /// The size of the context window of each model that the agent lists when it makes a session (`session/new`), as the model's id and its tokens, for a program that says no
    /// `usage_update` and gives the window of its models instead. Empty where the card reads none, as it is for every card's but one.
    fn model_windows(&self, _said: &serde_json::Value) -> Vec<(String, u64)> {
        Vec::new()
    }

    /// How full the context is after a turn, as a `usage_update` of the shape that `learn_usage` reads (`used` and `size`), for a program that says no such update and puts the number in the
    /// answer that ends the turn. `windows` is what `model_windows` read, and `model` the model that the Thread has chosen, for the answer that does not name the one that ran the turn. Nothing where
    /// the card reads none, where either number is missing, where the window of that model is not known, or where more is said used than the window holds.
    fn context_reading(&self, _answer: &serde_json::Value, _windows: &[(String, u64)], _model: Option<&str>) -> Option<serde_json::Value> {
        None
    }

    /// Loads local conversation history from disk when a resumed or forked session replays nothing over the wire (`dsh --profile acp`).
    fn local_history(&self, _session: &str, _cwd: &Path) -> Option<Vec<serde_json::Value>> {
        None
    }

    /// Whether this card tells the session that a Thread goes back to from its own record on disk (`local_history`) when the agent tells none of it. The preview of the session's last words then
    /// stands until that replay takes its place, even where the agent can only go on from the session (`session/resume`), and is not taken back as it is for an agent that tells nothing at all.
    fn replays_local_history(&self) -> bool {
        false
    }

    /// Whether the agent asks to be let make a change in a call of its own that holds the change (`Approve edit: PATH`, with its diff), and then makes it in another call that
    /// has words only (`write_file`). The row that stays in the Thread is the second, so it is shown the change that the first was asked with, once.
    fn asked_change_is_made_by_another_call(&self) -> bool {
        false
    }

    /// Synthesizes vendor-specific session settings and commands after `learn_settings` (`omp` presets and role commands),
    /// returning `true` when `commands` was modified.
    fn learn_vendor_settings(
        &self,
        _settings: &mut Vec<crate::chat::Setting>,
        _commands: &mut Vec<crate::chat::Command>,
    ) -> bool {
        false
    }

    /// Appends vendor-specific slash commands to the agent's advertised command list (`omp` `/modelpreset`, `/smol`, `/slow`, `/role`).
    fn learn_vendor_commands(&self, _items: &mut Vec<crate::chat::Command>) {}

    /// Intercepts a setting change that is handled locally by the vendor card (`omp_preset`).
    fn change_vendor_setting(&self, _id: &str, _value: &str) -> Option<VendorSlashOutcome> {
        None
    }

    /// Intercepts a vendor-specific slash command typed in the composer (`/modelpreset`, `/smol`, `/slow`, `/role`).
    fn try_slash_command(&self, _line: &str) -> Option<VendorSlashOutcome> {
        None
    }

    /// The words that a typed line says to the model in place of itself: a command of the agent's own screen that its adapter does not answer, which the Thread asks of the model in words
    /// (Codex's `/recap`). `commands` is the list that the Thread has, so that a line the agent has a command of itself is never read as words. What the person typed is what the Thread shows.
    fn typed_as_words(&self, _line: &str, _commands: &[crate::chat::Command]) -> Option<&'static str> {
        None
    }

    /// Whether the adapter cuts `file://` off the address of a `resource_link` and opens what is left as a path, without undoing the `%XX` that `wire::file_uri` writes a space or a letter beyond ASCII
    /// as: it then looks for a file whose name has a `%20` in it, finds none, and goes on without the attachment (Gemini CLI). The address of such an agent is the path as it is (`wire::plain_file_uri`);
    /// every other agent is given the address that `file_uri` writes. A path of Windows that no such address tells as it is (`wire::plain_windows_path`) goes to it in words and not as a link. `false` is the default.
    fn plain_link_address(&self) -> bool {
        false
    }

    /// Returns a JSON-RPC `(method, params)` notice to promote a queued message immediately during an active turn (`omp/promote_queued_message`).
    fn promote_queued_notice(&self, _omp_rpc: bool, _text: &str) -> Option<(&'static str, serde_json::Value)> {
        None
    }

    /// Returns a JSON-RPC `(method, params)` request to steer a queued message into the running turn `(session_id, turn_id)`
    /// without cancelling it (`turn/steer` for Codex).
    fn steer_turn_request(&self, _session_id: &str, _expected_turn_id: &str, _text: &str) -> Option<(&'static str, serde_json::Value)> {
        None
    }

    /// Returns a JSON-RPC `(method, params)` request that puts a message into the turn that is at work, by the steering request that
    /// some agents have for it (`_session/steering` of Claude Code's adapter and of OpenCode 2). `prompt` is the content blocks that a `session/prompt` of
    /// the same message would carry. The engine asks it only of an agent that said in `initialize` that it takes it (`_meta.steering.supported`),
    /// so that an agent that does not say so keeps the stop-and-send way whatever its card says; `None` is the default.
    fn steer_into_turn_request(&self, _session_id: &str, _prompt: &serde_json::Value) -> Option<(&'static str, serde_json::Value)> {
        None
    }

    /// How a Stop of one helper reaches this agent, where it has a way of its own for it (`HelperStop`): the helpers that its notices put in the roster then carry a Stop in the list of the Thread's
    /// helpers, and a press asks the agent about that helper's session alone. `None` is the default: the Stop of a helper is omp's own bridge, or a background task's stop, or there is none.
    fn helper_stop(&self) -> Option<HelperStop> {
        None
    }

    /// What a person may ask this agent about one of its helpers in words (`HelperAsks`), where the window has no Stop or steer of its own for the helper: the agent has a tool of its own for it, and the window
    /// can only say which helper is meant. Nothing is the default, so that an agent that has no such tool, or none that is known to work, is never offered an ask that it can only answer with `I cannot`. A Stop
    /// that the window does have for the helper (`helper_stop`) is shown in place of the ask to stop.
    fn helper_asks(&self) -> HelperAsks {
        HelperAsks::NONE
    }

    /// Whether this agent begins turns by itself: it says and does things with no prompt of the Thread's open (OpenCode 2, when a helper that ended in the background reports to it), and nothing
    /// says that such a turn began or ended. `initialize` is what the agent answered to `initialize`, so that a card can tell one of its lines from another. `false` is the default: every other
    /// agent speaks inside the turn that the Thread asked for.
    fn starts_own_turns(&self, _initialize: &serde_json::Value) -> bool {
        false
    }

    /// Whether this agent asks its own questions in a way that the Thread shows (ACP's `elicitation/create`, or a request of its own that the card reads), so that Cursio's tool that asks the person is not given
    /// to it although its card says it has none (`lacks_question_tool` is the fact of the line that the card was written for). `initialize` is what the agent answered to `initialize`, or the card asks the
    /// program that is on the computer where that answer does not tell the lines apart (Cursor Agent). `false` is the default.
    fn asks_by_itself(&self, _initialize: &serde_json::Value) -> bool {
        false
    }

    /// What an update says of the agent's own wait before it asks its model's provider again (OpenCode 2 says it in `session_info_update`, `_meta["opencode/retry"]`: the attempt that comes, when, and
    /// why the last one failed, and `null` once that wait is over): `Some(Some(wait))` for a wait, `Some(None)` for the end of one and `None` where the update says nothing of the kind, as
    /// every agent's update does but that one's. `now` is the time in Unix seconds, for a card that is told when the next attempt is. The window says it as it says omp's.
    fn provider_retry(&self, _update: &serde_json::Value, _now: i64) -> Option<Option<crate::acp::omp_rpc::RetryNotice>> {
        None
    }

    /// Whether a message taken into the turn that is at work moves the command that the turn waits for to the background and lets it go on, as Claude Code's adapter does
    /// (`steer_into_turn_request`: the result of the command begins `Command was moved to the background`, seen with the real adapter): the Thread then offers `Move to background`
    /// on the row of that command (b1699). `false` is the default: the steer of another agent is a message, and what it does to a command that runs is not said; it is read at the agent's next
    /// step, after the command, so while a shell command runs the engine stops the turn and sends the message instead of steering it (`Engine::steer_in_agent`, OpenCode 2).
    fn steer_moves_command_to_background(&self) -> bool {
        false
    }

    /// The `_meta` that the hidden one-off session of Cursio's own (`acp::write_within`: a subject line, a pull request's text) puts in its
    /// `session/new`, for an agent that has a way to be told to start lighter than a Thread does (Claude Code's adapter: `tools: []`
    /// offers no built-in tool, which is most of the input of a short question there). `None`, the default, is the request as it always
    /// was. The Thread's own `session/new` never asks this: a Thread keeps its tools, and the person's settings, hooks and rules.
    fn one_off_session_meta(&self) -> Option<serde_json::Value> {
        None
    }

    /// The `_meta` that a one-off session puts in its `session/new` when it is asked as text only (`acp::write::Shape::TextOnly`, b1652), for an agent that has a way to be told to start lighter still than
    /// `one_off_session_meta` has it: it takes the place of that one and is never added to it. `keep_settings` says whether the person's own settings of the agent stay, where its sign-in may live. `None`, the
    /// default, is that the card has nothing more to say, and the session is made as `one_off_session_meta` has it. Only a one-off session asks, and only of an agent that said in `initialize` that it takes
    /// a replacement of its system text.
    fn one_off_text_only_meta(&self, _keep_settings: bool) -> Option<serde_json::Value> {
        None
    }

    /// Returns a JSON-RPC `(method, params)` notice when a user message is queued behind an active turn (`omp/follow_up`).
    fn follow_up_notice(&self, _omp_rpc: bool, _text: &str) -> Option<(&'static str, serde_json::Value)> {
        None
    }

    /// Plain-language replacement for an internal mode description (`omp`'s `"Standard ACP headless mode"`).
    fn default_mode_note(&self, _raw_note: &str) -> Option<&'static str> {
        None
    }

    /// Explanatory note for the effort/thinking menu (`omp`'s 2-level non-reasoning model note).
    fn effort_levels_note(&self, _levels_len: usize) -> Option<&'static str> {
        None
    }

    /// Whether a legacy `modes` list merely repeats the values of the agent's own `thought_level` option (`pi-acp`).
    fn modes_repeat_thinking(&self, _modes: &[crate::chat::Choose], _thinking: Option<&crate::chat::Setting>) -> bool {
        false
    }

    /// What to say once under a Stop, for an agent whose Stop ends the turn and leaves a shell command running. Codex's card says it when a
    /// command was running as the Stop came (it goes on as a background terminal of the Thread's own Codex); Claude Code's says it when a
    /// command of the turn ended with the words of its own adapter for a command that it moved to the background, which the turn's Stop does not
    /// end either (`fix143`, b426). `None` for an agent whose Stop ends its commands too, which is what a person takes a Stop to do, and for
    /// a Stop with nothing of the kind to say.
    fn stop_leaves_commands_note(&self, _turn: &StoppedTurn<'_>) -> Option<&'static str> {
        None
    }

    /// One quiet line for a Thread whose agent has said nothing for a while after it was started, when this card knows why it would be
    /// silent and what to do (an old pi that never answers the adapter, OpenCode with no provider). `None` where the card knows nothing:
    /// the Thread then says what is true of every agent, that it has not answered yet. The same words end the wait when it ends in a failure:
    /// the engine's start gives up after its time on an agent that printed nothing and says the card's note, where it has one, in place of a
    /// question about the protocol (`Engine::quiet_start_words`, `fix193`, b819).
    fn silent_start_note(&self) -> Option<&'static str> {
        None
    }

    /// The names (`type`) of the events that the agent sends on its own protocol and that the Thread has no word for: a line that is one of
    /// them is left out of what the engine keeps of what the agent printed, where at the end of a run that went wrong it would stand in a
    /// note as the agent's own words, raw (omp's `advisor_cost_changed`, `fix139`, b412). A NAME LIST of what was seen, never a rule that
    /// leaves out every line that is JSON: a line that is not in the list is shown as it was.
    fn unworded_events(&self) -> &'static [&'static str] {
        &[]
    }

    /// The ONE native program that this agent's adapter package brings for a machine, as a path under the adapter's `node_modules`, given the
    /// machine's `std::env::consts::OS` and `ARCH` (`macos` or `linux`, `aarch64` or `x86_64`). It is the program that the agent really runs
    /// (Codex's `codex`, Claude Code's `claude`), and the first run of a program that npm has just written to the disk costs macOS seconds,
    /// once (fix143 i1, by hand with the real packages: `codex --version` 10.0 s and then 0.05 s, `claude` 7.6 s and then 0.04 s on a Mac at
    /// a load of 30; 1.34 s and 0.01 s on a quiet one). `adapters::warm` runs it once for each new folder, so that a Thread does not pay it.
    /// A fact of this card only: nothing searches a folder for big files, and no other program of the package is ever run (Codex's
    /// `codex-voice-host` and `codex-code-mode-host` are hosts that must not be asked anything). `None` for an agent whose package has no
    /// native program (pi) and for a machine that the package has none for.
    fn native_program(&self, _os: &str, _arch: &str) -> Option<&'static str> {
        None
    }

    /// Where this agent writes the errors of its provider when its protocol does not carry them, and how a line of that file is read
    /// (`own_log`, `fix182`, b721). OpenCode's free model at its usage limit fails its request at once and says nothing on the wire, only to
    /// its own log: the engine looks at the tail of that file while a turn has had no word, and ends the Thread's turn with the agent's own
    /// sentence. `None` for an agent whose errors reach the client (every other card, by what its code and its `--help` say; a card that
    /// finds one that does not gives the facts here and in `doctor::cards::QUIRKS`).
    fn own_log(&self) -> Option<&'static own_log::OwnLog> {
        None
    }

    /// Whether the title of this agent's own thought says that the agent waits for the person to write an answer to a question that it asked in its
    /// own words and not through the protocol's ask. Codex's adapter has no way to carry the question of its `request_user_input` tool: it sends no
    /// ask and no call, only thoughts titled `Waiting for your response`, and the prompt does not end, so the Thread looked like any long think
    /// (`fix183`, b727; the real wire of 2026-11-03). The title is not the same in each run
    /// (`Waiting for async answer` came after the first four: b822), so a card says it by a RULE on the words of the title and not by a list of its
    /// phrases; the phrases that were seen are the pins of the rule. The line at the end of the Thread says it for such an agent
    /// (`live_line::waits_words`). False for an agent that was not seen to do it, and for every title that is not the rule's.
    fn waits_for_person(&self, _title: &str) -> bool {
        false
    }

    /// The question tool that this agent has of its own in ONE of its modes only, for an agent that Cursio gives its own `ask_user_question`
    /// (`lacks_question_tool`): the name its model calls the tool by and the mode that has it (`mcp::ask::OneModeTool`). Codex has `request_user_input`
    /// in its Plan mode and none in its Default mode, and its model, told `use your question tool`, took the words for the tool that is not there
    /// and wrote its question in a paragraph (three real runs of three, `fix193` t1, b817). The words that the Thread's address lists for Cursio's
    /// tool say whose tool is which, by this fact. `None` for an agent that has no such fact (dsh has no question tool of its own in any mode, and
    /// its words stay the ones that were always there) and for every agent that is not given Cursio's tool.
    fn question_tool_in_one_mode(&self) -> Option<crate::mcp::ask::OneModeTool> {
        None
    }

    /// Whether a Thread says in `initialize` that the client takes subagents (`capabilities.subagents` and `_meta.subagents`). Every agent is
    /// told so unless its card says it must not be: an adapter that picks the way it shows a helper from this word, and shows it in a form that
    /// nothing here reads, is kept on the form that is read (Claude Code's, `fix185` t1).
    fn says_subagents(&self) -> bool {
        true
    }

    /// Whether a Thread says in `initialize` that the client takes the output of a command as it is printed (`_meta.terminal_output_delta`). False for every agent but the one whose card says it:
    /// Codex's adapter has no other channel for the output of a command once a client names its extensions and not this key (SEEN on `codex-acp` 2.12.1 and 2.13.0, the adapter alone with the key and without it),
    /// so a row of a command had no output at all. An adapter whose rows carry their output already (Claude Code's) is told nothing more, and the engine reads the key wherever it comes (`acp::wire`).
    fn says_terminal_output_delta(&self) -> bool {
        false
    }

    /// What the agent's own `usage_update` says of the person's allowance, the 5-hour window or the week, for the chip over the field; `None` where
    /// it says none (most do not) and for an agent whose card knows no such word. Claude Code's adapter sends the SDK's rate-limit info with each
    /// turn in `_meta["_claude/rateLimit"]` (`fix185` t3, b742), and what the card reads is the figure that its status line hook would have told.
    /// `now` is Unix seconds.
    fn allowance_of(&self, _update: &serde_json::Value, _now: i64) -> Option<crate::limits::Limits> {
        None
    }

    /// A failure that the agent says AS ITS ANSWER and then ends the turn well with (`end_turn`), given the whole of what it said since its
    /// last step. `None` where the card knows no such sentence, which is every agent but two, and for every answer that is not one of the
    /// sentences whole: an answer that holds the sentence among others is an answer. Cursor Agent's prompt has a `catch` that sends
    /// `Please sign in to continue`, `Upgrade your plan to continue`, `Add a payment method to continue`, `Check your settings to continue`
    /// or `Error: ...` as an agent message and returns `end_turn`, so a turn that failed would end green and Done (b738). Codex's own client words
    /// a refusal of its provider as the one line `unexpected status 403 Forbidden: ..., url: ...` that its adapter sends the same way (b823).
    /// The engine keeps what was said whole and words the failure with the cause's lead (`FailureCause::lead`).
    fn failure_in_answer(&self, _answer: &str) -> Option<SaidFailure> {
        None
    }

    /// A turn that FAILED, in words that name no cause, after the agent had said the cause as its answer in the same turn: the agent's own line, which the engine puts in the place of the failure's words, so that
    /// the card reads the cause from it as it reads any failure's (`says_signed_out`) and the line stays behind the card. `said` is what the failure says (`Failure::said`) and `answer` is the whole of what the
    /// agent said since its last step. `None` where the card knows no such pair, which is every agent but one: Hermes Agent with no provider says `Hermes is not connected to any AI provider yet. ...` as its
    /// answer and then fails the prompt as `Internal error (admitted_turn_failed)`, which the Thread read as a fault with `Try again`, where it is a sign-in that was never made.
    fn failure_named_in_answer(&self, _said: &str, _answer: &str) -> Option<String> {
        None
    }

    /// What a chunk of the answer is when it is the adapter's own line about its work and not the agent's words, given the whole chunk, or
    /// `None` for everything the agent said. A line is the adapter's only when it is the adapter's whole line as it words it: a chunk that
    /// only begins like one is an answer (pi-acp says its retries as plain `agent_message_chunk`s, so that the answer of a turn that the
    /// model failed twice began with `Retrying...`, b739).
    fn adapter_line(&self, _chunk: &str) -> Option<AdapterLine> {
        None
    }

    /// What a failed prompt was, given the `code` and the `data` of the JSON-RPC error that the agent answered it with, where the agent says
    /// it in a field of its own (Claude Code's adapter `data.errorKind`, Codex's `data.codexErrorInfo`, omp's `data.httpStatus`, which Cursio's
    /// own bridge passes). `None` where the card knows no such field and for every kind that it has no cause for: the failure is then read by
    /// its words, as it always was, and a reworded message changes the state only there (b746). ACP's own `Authentication required` is read
    /// before this, for every agent.
    fn failure_cause(&self, _code: i64, _data: &serde_json::Value) -> Option<FailureCause> {
        None
    }

    /// The agent's own sentence, where a failed prompt is the agent's PROVIDER refusing the request and the agent says so in a field of the error (`data`; `said` is the failure's words, `Failure::said`). The
    /// engine then ends the turn as it ends one that the agent's own log gave away (`own_log::told`), so that the Thread says the sentence whole and offers the two ways out of a refusal (another model, another
    /// agent), where the words of a limit would have read as a plan that the person is told to check. `None` where the card knows no such failure, which is every agent but one.
    fn provider_refusal(&self, _data: &serde_json::Value, _said: &str) -> Option<String> {
        None
    }

    /// The lines that the agent's adapter says of its start, in its answer to `session/new` (pi-acp's `_meta.piAcp.startupInfo`: its version, the
    /// context files and the skills it loaded). The adapter says the same lines once more as a plain `agent_message_chunk` a moment after
    /// the answer, so that the first thing the Thread showed as the agent's words was a page of its start (b745): the engine keeps what this
    /// gives and takes that one chunk, whole, as one quiet note. `None` for every agent that says nothing of the kind.
    fn startup_info(&self, _session: &serde_json::Value) -> Option<String> {
        None
    }

    /// The words (lower case) that the agent may put in front of a tool call's title with a colon where it has no kind to name: `unspecified: Count
    /// files in current folder`. Cursor Agent ends a sub-task's call with such a title, the same words that the row began with (`Task: Count files in
    /// current folder`) and a word before them, and the row took the last as the better title (`fix190b`, b782). A title that is the earlier one with
    /// only one of these words put in front of it is the same title, and the row keeps the one it had (`dialect::is_kindless_echo`). Empty for an agent
    /// that was not seen to do it, so another agent's title is always the last that it said.
    fn kindless_title_words(&self) -> &'static [&'static str] {
        &[]
    }

    /// The words (lower case is matched as well) of a failed turn that say THIS MODEL reads text only: a provider's refusal of a picture that
    /// the agent took and passed on. omp takes pictures whatever the model reads (`promptCapabilities.image`), lists the models of every
    /// provider the person has, and ends the turn with the provider's raw 400 when a model of one that takes text only is sent a picture:
    /// `400 messages.content.type is invalid, allowed values: ['text'] (type=1210) raw-http-request=/path` (`b797`, C73, a real omp). A phrase is
    /// listed only where a real failure of that agent was seen with it, and is read only after a send that carried a picture: never a number such
    /// as 400 alone, and empty for an agent that was not seen to do it, so another agent's failure is always the agent's own words.
    fn text_only_failure_words(&self) -> &'static [&'static str] {
        &[]
    }

    /// Whether the client says in `initialize` that it takes the plan as a document (`clientCapabilities.plan`, the unstable `plan_update` and
    /// `plan_removed`; `b747`). An agent that is told so sends its plan in one typed update: Claude Code's adapter (0.99.0, `exit-plan.js`) after an
    /// approved `ExitPlanMode`, as one markdown plan with the id `plan-mode` that each approval replaces; Codex's SDK sends its plan so too, as the study
    /// `research28` read its source (a wire of Codex with `plan` said is not in the tree yet: `features_real.py codex plan` is where it is looked at).
    /// Only the agents whose card says so are told: another agent that is told `plan` may send what nothing here has seen.
    fn wants_plan_document(&self) -> bool {
        false
    }

    /// How long to wait for the agent's own word on a setting that a person changed, when the agent's answer to the change still says the OLD
    /// value (`fix192`, t3, b815). omp answers `session/set_config_option` for a model with the options as they were before it switched, and says
    /// the new value in a `config_option_update` a moment later (the first real sweep of 2026-11-04, row 19). Taken as the truth at once, the answer
    /// made the chip show the new model, the old one and the new one again. The engine (`engine/change_hold.rs`) holds the setting at what the person chose
    /// for this long; the agent's word ends the hold, and a hold that runs out with none believes the answer and takes the change back as a
    /// refused one. `None` for an agent whose answer is what its settings are, which is every card but omp's.
    fn old_value_in_change_answer(&self) -> Option<std::time::Duration> {
        None
    }

    /// Whether this agent's Stop ends the turn and leaves a shell command that was running to go on (`fix192`, t4, b816). Codex's adapter sends
    /// `turn/interrupt`, and Codex's unified exec keeps a command that went past its yield time as a background terminal; dsh was seen to go on with
    /// one too (row 20 of the first real sweep, 2026-11-04: a 30 s loop that was stopped at 15 s ended by itself at 31 s on both, while Claude Code,
    /// OpenCode, omp and Cursor Agent ended it at the Stop). Cursio cannot end the command and ends nothing. For a card that says this, the line of a
    /// Stop that met a running command reads `Stopped, may still be running` (`chat::STOPPED_MAY_RUN`), where it would say `Stopped` for a command that
    /// is over. `stop_leaves_commands_note` is the other half: the words about where to end it, for a card that knows. False for every other agent.
    fn stop_leaves_commands(&self) -> bool {
        false
    }

    /// Whether the turn that a Stop ended had started a job that goes on after the Stop although no call of the turn is open for it: a command that the
    /// agent ran in the background, whose own call was over as the job began, and that it then waits for with another call (`calls`: every call of the turn,
    /// in no order). dsh's model does so now (a `bash` call with `run_in_background` and a `job_output` that waits); the Stop ends the wait and not the job,
    /// and `Transcript::command_runs` knows only a call that is open. `earlier` is what `jobs_kept` said of the turns before this one: the ids of the jobs that
    /// they began and that no call showed over, for the turn that waits for a job that an earlier turn began holds no call that began it. The engine asks it
    /// only of a card that says `stop_leaves_commands`, and a Stop for which it says yes is worded as one that met a running command
    /// (`chat::STOPPED_MAY_RUN`). False for every other agent.
    fn stop_left_jobs(&self, _calls: &[StoppedCall<'_>], _earlier: &[String]) -> bool {
        false
    }

    /// The ids of the jobs that go on from the turn whose `calls` these are into the turns after it: those that it began or that `earlier` already held, and
    /// that none of its calls shows over. The calls of a turn are let go as the next begins (`Transcript::began_turn`), so this is all that a later turn knows
    /// of a job that an earlier one began (`stop_left_jobs`). The engine asks it as a turn begins, of the turn that ended, and only of a card that says
    /// `stop_leaves_commands`. Empty for every other agent.
    fn jobs_kept(&self, _calls: &[StoppedCall<'_>], _earlier: &[String]) -> Vec<String> {
        Vec::new()
    }

    /// Whether Cursio ends the shell commands that a Stop of this agent's turn left (`build230`: a Stop is to end the command too). Codex's own Stop leaves
    /// a command to go on as a background terminal, and Claude Code's leaves one that a Send now moved to the background. For a card that says so the engine
    /// has a look at what runs under the agent made when each turn begins (`engine/tree.rs`), and 1.5 s after a Stop that ended the turn it asks the program
    /// to end every shell that is new since, with what that shell started (`Out::EndCommands`): SIGTERM, and SIGKILL 3 s later. Nothing else is ended: no
    /// process that ran before the turn, none outside the agent's own tree, and no program that is not a shell unless a shell of the turn started it. False
    /// for every other agent, which ends its commands itself or is not known to leave them: nothing is ended for those, and nothing is asked of the system.
    fn stop_ends_commands(&self) -> bool {
        false
    }

    /// Whether the commands that this agent's tools start run where nothing of Cursio's looks (not under the agent in the system's tree), so that the agent's own Stop, `session/cancel`, is the only thing that ends them
    /// (SEEN on 2026-12-09 with Hermes Agent: a Thread closed with a command at work, and the agent killed outright, both left the `sleep` running, and its Stop ended it). For a card that says so, a Thread that is closed
    /// while a turn is at work says that Stop to the agent first and gives it a moment before the agent is ended (`acp::close_cancel`); a Thread with no turn at work is closed as it always was, with no wait.
    /// False for every other agent: their commands are found under them and ended with them (`engine/command_groups.rs`), or their Stop leaves them (`stop_leaves_commands`, `stop_ends_commands`).
    fn commands_end_only_by_cancel(&self) -> bool {
        false
    }

    /// Whether the compaction that this agent does of its own accord while no turn of ours is open is work that the Thread shows, with the Stop that
    /// gives it up (`engine/compaction.rs`, build224). Claude Code's adapter (0.101.0) compacts a session whose prompt cache is about to lapse, 54 minutes
    /// after its last answer and with 200,000 tokens or more in the context, as a turn of its own through its usual prompt path: a `session/cancel` ends it, and
    /// it says its end (`compaction_update` with `completed`, `failed` or `cancelled`), so the live line and the pill can come on and go. What omp and Pi
    /// compact by themselves is not told so: nothing says that a cancel ends it (`hostile.rs`). False for every other agent.
    fn idle_compaction_is_work(&self) -> bool {
        false
    }

    /// How long this agent's adapter takes to answer `initialize` after it is started, where that was measured with the real adapter and is long
    /// enough to be worth paying before a person asks for it (`build226`; `workspace/warm.rs` holds one adapter of the agent while its own screen is
    /// quiet, and the next Thread takes it). Claude Code's adapter answered in 0.53 s and OpenCode in 2.5 s (measured on 2026-11-10), Cursor Agent's in 1.31 s (2026-11-25). `None` is the
    /// default and means never warm: an agent that answers at once (omp, about 0.1 s) or whose time was not written down is never started ahead, and Codex
    /// is never held either whatever its time (its adapter is started with a socket of its own for each start, `codex_bridge`), so a new number comes only
    /// with a measurement.
    fn warm_initialize(&self) -> Option<std::time::Duration> {
        None
    }

    /// Whether the adapter of this agent is started at the moment a pane goes to the agent's own screen and held for as long as the pane is there (at the most
    /// `workspace::warm::SCREEN_HOLD`), and not only after the screen has been quiet for two seconds and for three minutes (fix471, his A986b: a person who types on
    /// OpenCode's screen, reads its answer and goes back to the Thread comes back before any quiet that its screen has, and paid the whole 3.65 s of `initialize` after the
    /// press). The adapter is asked `initialize` and nothing else; the Thread that comes back loads the session on it. It needs a `warm_initialize` time as well, which is
    /// what says that holding one is worth its memory, so a card that says true here and has none holds nothing. False
    /// for every other agent: the others are held after a quiet, as before.
    fn warm_on_screen(&self) -> bool {
        false
    }

    /// Words of the long program that this agent's launcher runs as inline code (`python3 -I -c 'CODE' ARGS`), where the launcher has no script that a list of processes could name.
    /// Hermes Agent's `hermes` has been a shell script that `exec`s such a program since 0.23.6, so the process in front of the pane that ran it was `python3`, no agent's, and the pane
    /// had no way back to the Thread (`named_by_inline_code`). Empty for every other agent: their programs have a name of their own.
    fn inline_launcher_words(&self) -> &'static [&'static str] {
        &[]
    }

    /// Why this agent's start is long, in words that are true of EVERY start of it and not only the first: the line under the count of a Thread that waits for the agent says them, where it would say what a first
    /// start of any agent with a long start takes (`first_start_words`, said once for each run, by the first Thread). Hermes Agent starts a background gateway of its own when none is running, and that is
    /// most of a start after the first (SEEN on 0.23.6: about 34 of the 47 seconds of one). A card that says nothing keeps the words of a first start. The words are plain and short, as the line
    /// under a count is, and are asked through `tr!` where they are said.
    fn slow_start_reason(&self) -> Option<&'static str> {
        None
    }

    /// What a start of this agent that has gone on past a few seconds waits for, in a few words that follow `Starting {name}…` on the line over the rows of a Thread (`live_line::start_facts`): a person who
    /// switched to the agent, with the rows of the Thread before the switch above, sees that line and not the card of an empty Thread, and a count alone does not say what it counts. Hermes Agent's gateway
    /// is most of its cold start (`slow_start_reason`). A card that does not know what its start waits for says nothing here, and the line keeps its count alone. The words are asked through `tr!` where they are said.
    fn start_waits_for(&self) -> Option<&'static str> {
        None
    }

    /// How many seconds an agent of this card at work may say nothing before the Thread says so, with `Stop`, `Keep waiting` and `Open in Terminal` beside the words (`wait_ladder::Silence`,
    /// `engine/waits.rs`): none keeps the two minutes that every card has. A card whose agent thinks for long stretches without a word of any kind says a bigger number here (never below
    /// 30 s or above an hour: `Silence::begins` keeps it between). The engine never counts a silence while a call, a question or a compaction is on, whatever this says.
    fn silent_within_secs(&self) -> Option<u64> {
        None
    }

    /// Whether a line that the agent printed on its error output while it started says that it is getting itself ready, which is a wait of its own and no silence: the Thread says so with the seconds, as it
    /// does for an adapter that Cursio puts on the computer (`adapters::preparing_line`), until the agent answers `initialize`. No agent that says nothing of the kind has to name one.
    fn says_it_is_preparing(&self, _line: &str) -> bool {
        false
    }

    /// Whether the description that this agent gives a model says that the model's row is only another spelling of a row the list has already (dsh's router
    /// words it `Same route as ...; spelling kept for existing configs.`). Such a row stays in the list, since an old config may still name it, and the window
    /// draws what tells it from its twins in the quietest ink (`chat_ui::model_menu::repeats`): nothing is hidden. False for every other agent.
    fn is_spelling_of_another(&self, _description: &str) -> bool {
        false
    }

    /// The names of commands that this agent's adapter advertises (`available_commands_update`) and that the agent's own screen hides from a person, so that the `/` menu
    /// of a Thread does not offer them as rows (`chat_offer::offers`, b2387). Only the menu: a name that is typed by hand is answered as any advertised name is
    /// (`chat_offer::said`), so nothing here forbids a command. Empty for every agent whose screen shows what its adapter lists.
    fn hidden_commands(&self) -> &'static [&'static str] {
        &[]
    }

    /// Whether `text` is the context that this agent writes as the first record of every session of its own and tells again, as a message of the user with no id, when a session is loaded
    /// (Gemini CLI's `<session_context>` block, SEEN on 0.68.0; b4736): nobody typed it, so the load leaves it out and the words of the first message that was typed are not glued to it.
    /// The whole text must be that block: words that only mention its tag, and a cut one, are the person's. False for every agent that writes no such record.
    fn is_replay_preamble(&self, _text: &str) -> bool {
        false
    }

    /// Whether `text` is what this agent writes where it tells a record of the user again whose parts are the answers of tools (Gemini CLI's `[Function Response: NAME]`, one for each part): nobody typed
    /// it, so the load leaves it out and the words before it are whole. The whole text must be such placeholders: words that only mention one, and a cut one, are the person's. False for every agent
    /// that writes no such placeholder.
    fn is_replay_tool_answer(&self, _text: &str) -> bool {
        false
    }

    /// What the read tool of this agent gave back, without the numbers of the lines of the file, or `None` where the words are not of the shape that this agent gives (b4737). Hermes Agent words an answer of a read as
    /// a header that says what was read and how long it is, then the lines of the file in a fence of their own with the number of each in front (`1|one`): the numbers are the agent's way of citing a line and no part of
    /// what a read shows, so the row of the Thread keeps the header and leaves the fence out. OpenCode 2 words it as a header with the path and the lines that were read, then each line of the file after its number
    /// (`1: alpha`): the row has the path already, so it keeps the lines of the file. Asked of the answer of every call of kind `read`, so it must leave alone, and say `None` of, any words that it does not know to the
    /// byte. `None` for every other agent: what they say of a read is shown as it was said.
    fn read_result_without_numbers(&self, _text: &str) -> Option<String> {
        None
    }

    /// What a command printed and the code it ended with, out of the words that this agent's program gives for the result of a command, or `None` where the words are not of the shape that it gives. Droid ends the words
    /// with a line of its own, `[Process exited with code 0]`, and says `Command completed successfully` where the command printed nothing; Hermes Agent heads them with `terminal result` and sets what the command
    /// printed, its code and its own notes as bullets (`- **output:** ...`, `- **exit_code:** 127`, `- **hint:** ...`). Those marks are written for the model: the row of the Thread showed them as lines of what the command
    /// printed, and read no code, so a command that failed looked as one that went well. Asked of each block of text in the result of every call of kind `execute`, for the row only: the words as the agent said them stay
    /// what the engine reads of the call (`background_command`). `None` for every other agent: what they say of a command is shown as it was said.
    fn command_result(&self, _words: &str) -> Option<CommandResult> {
        None
    }

    /// How the Thread says a call that this agent words in a way of its own (`reword`): a call of a tool of a server in the one shape that the window reads, `mcp__server__tool`, so that its row says
    /// `Ran pane_list in cursio` for every agent and not the agent's machine name for the tool; a read whose title names no file, said as `Read` and the file it named. Asked of every update of every call, with
    /// what the agent said in that frame, so it must say `None` of a call it does not know to the byte, and the same words of one it has said already (the engine keeps the first words that a card gave).
    /// `None` for every agent whose words for a call are the ones that the window reads as they are.
    fn reword_call(&self, _call: &CallWords<'_>) -> Option<Reworded> {
        None
    }

    /// How this agent's adapter is pointed at the person's own program instead of fetching a copy of it, for an agent that starts through a package that brings its own program
    /// (`npm_spec::OwnProgram`: Claude Code's `CLAUDE_CODE_EXECUTABLE`, Codex's relay). `None` for every agent whose package brings none (pi) and for every agent that starts its own program.
    fn own_program(&self) -> Option<&'static npm_spec::OwnProgram> {
        None
    }

    /// How the answer of a request goes back to this agent where this card read the request as a form (`VendorRpcAction::Form`): `request` is the request as the agent sent it, which the card made the form
    /// from, and `outcome` what became of the form (filled in, let go of by the person, or never put to anybody). The protocol's own words are the default, and no card is asked for them that read no
    /// request as a form.
    fn form_reply(&self, _request: &serde_json::Value, outcome: crate::elicit::Outcome<'_>) -> serde_json::Value {
        crate::elicit::protocol_reply(outcome)
    }

    /// Where in its answer to `initialize` this agent says, with `true`, that it takes a message that comes while its turn runs into that turn, as a JSON pointer into the whole answer: Droid in
    /// `agentCapabilities._meta.factory.promptWhileRunning`, Devin in `agentCapabilities._meta["cognition.ai/midTurnPrompts"]`. Such an agent reads a second `session/prompt` at its next step and
    /// answers it at the end of the turn together with the first, so a Thread that was told so sends the message at once, as the prompt that it is, and stops nothing. `None` for every other agent,
    /// whose second prompt waits behind the turn, ends it, or is refused: they keep the message until the turn is over.
    fn prompt_in_turn_flag(&self) -> Option<&'static str> {
        None
    }

    /// The mode that this agent names in a message whose words are nothing else: Gemini CLI says `[MODE_UPDATE] plan` as a whole message after `session/set_mode` and sends no `current_mode_update`.
    /// `text` is the whole text of one chunk of the agent's words; `Some(mode)` where it is such a message (the chunk is then no words of the agent's, and the mode is the one it names), `None` for words that
    /// only hold the token among others, and for every agent whose card does not say this.
    fn mode_said_in_words(&self, _text: &str) -> Option<String> {
        None
    }

    /// Whether the words that this agent tells in the voice of the person (`user_message_chunk`) in a LIVE session, not in the replay of one, are the person's only where they are what this window sent. Grok tells its own
    /// prompts in that voice: the plan writer that `/goal` runs (a prompt of some fifteen thousand characters that says the user never sees it), each fire of a task that `/loop` made, and the prompt of a helper it runs. They
    /// are no message of the person's, and a Thread that drew them showed a wall of text that nobody wrote. False for every other agent, whose words in that voice are told as they always were.
    fn live_user_words_are_ours_only(&self) -> bool {
        false
    }

    /// The one quiet note that the fire of a scheduled task is, from the words that the agent told for it in the voice of the person (`live_user_words_are_ours_only`): Grok's `/loop` begins each fire with a
    /// `<system-reminder>` that names the task and how often it runs. `None` for words that are no such fire, which a Thread that asked for this leaves out of its rows altogether.
    fn scheduled_task_note(&self, _text: &str) -> Option<String> {
        None
    }

    /// How this agent says a frame that belongs to a helper, where no other agent says it so (`reword::HelperFrame`): the call that hands work to a helper, worded in the shape that the engine reads of every
    /// agent's, and the words of a helper's own life that no call carries (that it began, that a call is its step, that it is over). The frame is one `tool_call` or `tool_call_update`; `earlier` is what the engine has of
    /// the call of its `toolCallId` where a call was told before it, and `None` for an update that comes with no call before it, which a card can word. Asked of every such frame, so it must say `None` of a frame it does not
    /// know to the byte. `None` for every agent whose helpers are told in the shape that the engine reads.
    fn helper_frame(&self, _update: &serde_json::Value, _earlier: Option<reword::Earlier<'_>>) -> Option<reword::HelperFrame> {
        None
    }

    /// The word that this agent's model is told to end each wakeup of a loop of the agent's own with, as a line of its own (Hermes Agent's `/loop`: `LOOP_COMPLETE`, SEEN on 0.23.6, the real run of
    /// `/loop 1m say ok`). It is the agent's word for itself and no part of what the model has to tell the person, so the turn that the agent begins by itself for the wakeup leaves such a line out of its
    /// words: whole, or in the pieces that the model streams it in. The same letters beside other words in a line are the model's and stay. `None` for every agent whose loops end in no such line.
    fn loop_end_word(&self) -> Option<&'static str> {
        None
    }

    /// Whether `title` is the label that this agent puts on a session while a wakeup of its own runs, before it names the work (Hermes Agent: `[/loop wakeup #1, every 1m]`, SEEN on 0.23.6, and
    /// `Loop wakeup say ok` a moment later), or a placeholder that names no work either (Hermes Agent: `Session title request` after a stopped first turn): the pane keeps the name it had for it, as it does for a
    /// title that is only a command (`is_a_command_title`). `false` for every agent that names a session by its work alone.
    fn is_wakeup_label(&self, _title: &str) -> bool {
        false
    }

    /// Whether this agent takes a tool server at an address in `session/new` although its answer to `initialize` does not say so: Hermes Agent's has no `mcpCapabilities` at all, and a real `session/new`
    /// that named a server at an address was accepted and called, because its adapter reads every entry that is not a program as an address with its headers. Read only where the handshake says nothing of
    /// `http` (what it says, a no too, is believed over the card), and only for a card whose `tools_door` is `Http`. `false` for every agent whose handshake says what it takes.
    fn takes_an_address_unsaid(&self) -> bool {
        false
    }

    /// The name of the tool through which this agent looks up the tools of a tool server, for an agent that keeps them out of its own list: Hermes Agent hides every tool of a server behind `tool_search` (its frames
    /// say it: `tool_search: Searching tools`), reads no `instructions` of a server and takes no `systemPrompt`, so the paragraph that spells out how to hand work to another agent never reaches it. SEEN on 2026-12-09:
    /// asked to start another agent it typed that agent's own command into its terminal tool, and told to go through Cursio it started a shell pane with the same command, so no helper was made. The briefing of its Thread
    /// then says how to find the tools and which of them starts an agent (`briefing::Inputs::search`). `None` for every agent that has a server's tools in front of it, or reads the server's `instructions`.
    fn tool_search(&self) -> Option<&'static str> {
        None
    }

    /// Whether `call`, the `toolCallId` of a `session/request_permission`, is this agent's ask to be let call Cursio's OWN question tool: an agent that puts every call of a tool of a server to the person before
    /// it runs puts that one too, in a card whose title is the whole call and not the question, and the question card follows when the call runs. The Thread then answers the ask itself with the offer that
    /// lets the call go once and draws nothing (the person's step is the question card). Said of the call by its id alone: only that tool of the Cursio server, never another tool of it, and never a tool of
    /// another server that has the same words in its name. `false` for every agent, and for every call of an agent that does not ask so.
    fn is_own_question_call(&self, _call: &str) -> bool {
        false
    }

    /// The plan that this call saves as a FILE, in the words of the plan, for an agent that has no plan update to say it in and asks nothing about it (Antigravity's `plan` mode writes the
    /// plan with `write_file` into its own folder, marked by the agent's own flag that it wants feedback, and ends the turn with «You can hit Proceed on the plan»). `name` is what the agent calls the tool by. The Thread then draws the
    /// words as the plan, leaves out the row of a file that nobody opens, and at the end of the turn asks the person to go on with it. `None` for every call that is not such a plan.
    fn plan_in_file(&self, _call: &CallWords<'_>, _name: Option<&str>) -> Option<String> {
        None
    }

    /// Whether a call is the agent's own review of another of its calls, which it says as a call of its own (Codex's `Auto review` says one for every command: `guardian_assessment:ID`, `Guardian Review`, first in progress and
    /// then with its verdict in `rawOutput.review.status`), and how it stands (`call_review`). A review that approved says nothing that the row of the command it looked at does not, so the Thread draws none for it, and
    /// none while its verdict is awaited; any other verdict, or a review that broke, is drawn as any call is. Asked after every telling of every call, with the call as the engine holds it, so it must say `Review::NotOne` of
    /// a call it does not know to the byte, and say `NotApproved` of a review whose words it has not seen. `Review::NotOne` for every agent whose reviews of its own calls are no calls of their own.
    fn review_of(&self, _call: &CallReview<'_>) -> Review {
        Review::NotOne
    }

    /// The second way in that this agent has besides ACP, as the start line says it (`SdkRoute`: dsh's `--profile sdk` beside its `--profile acp`): the person's setting `[agent_route]` picks the
    /// route of a Thread, and a Thread on the SDK route is run through the bridge of this program (`acp::dsh_sdk`) in place of the agent's own ACP. `None` for every agent but one: they have one way
    /// in, and no word of the setting names them.
    fn sdk_route(&self) -> Option<SdkRoute> {
        None
    }

    /// Whether a helper that began with these words for its `description` is the turn that a fire of the agent's own schedule runs (Grok's `/loop` runs each fire in a helper whose description begins `loop: `)
    /// and no helper of the person's: the engine tells it from a helper of the person's by a fire of the schedule that was told on the same session before it (`TaskFired`), draws no row for it and counts none,
    /// and the turn is followed as the agent's own turn as it was. `false` for every agent but one, and for any words that its recording did not show.
    fn is_scheduled_turn(&self, _description: &str) -> bool {
        false
    }

    /// The command that this telling of a call says went to the background: the agent put it there, and it goes on after its call, after the turn and after a Stop, with no call open that stands for it. `call` is the
    /// call as the engine holds it after the telling (a command's call: its kind is `execute`), `update` the telling itself, whose `_meta` the call does not keep. A card says it only for the words that its agent was seen
    /// to use (`background.rs`: each reader is the recorded wording of one agent), so a result that merely prints some of those words is no command in the background. `None` for every agent whose commands end with
    /// their call, and for one whose way of putting a command in the background has not been seen.
    fn background_command(&self, _call: &StoppedCall<'_>, _update: &serde_json::Value) -> Option<background::BackgroundCommand> {
        None
    }

    /// Whether the helpers that this agent's frames say run apart (`Subagent::detached`) are kept at work by the turn and not by a word of their own: its helper's end is a report that comes as a turn of the agent's
    /// own (`starts_own_turns`) with no frame that names the helper (OpenCode 2). The roster then keeps such a helper at work through the turn that launched it and the turn after it, and closes it at the end of
    /// that one, as stopped (nobody said that it ended), and a Stop or the end of the session closes it at once, a Stop of an agent that leaves its helpers at work excepted (`stop_leaves_helpers`). `false` for every agent whose
    /// helpers say their own end.
    fn holds_helpers_by_turn(&self) -> bool {
        false
    }

    /// Whether this agent's Stop ends its turn and leaves its helpers at work: a helper that runs apart (`holds_helpers_by_turn`) goes on to its own end after the Stop, and its report comes in a turn of the agent's own. SEEN
    /// on dsh over ACP (a real run of 2026-12-09 on the flash route): a Stop seven seconds after a helper began that ran `sleep 70` ended the turn, the next message was answered at once, and the helper's report came 80 seconds
    /// later in the turn of that message, which stayed at work all that time. The roster then keeps such a helper at work through the Stop, and the call that began it with it, and closes it as stopped at the end of the next
    /// turn that ends well (nothing says its end); the Thread says so under the Stop (`stop_leaves_helpers_note`). `false` for every agent whose Stop ends its helpers, and for one whose helper was not seen to outlast a Stop.
    fn stop_leaves_helpers(&self) -> bool {
        false
    }

    /// What the Thread says under a Stop that left `count` helpers at work (`stop_leaves_helpers`, and at least one helper): that they go on, and where the person ends them when the agent has a way. Nothing from a card whose
    /// Stop ends its helpers.
    fn stop_leaves_helpers_note(&self, _count: usize) -> Option<String> {
        None
    }

    /// The names of the programs that this agent starts for its own work and keeps for as long as its session lasts, as the tray calls a program (`running::name_of`). A process by one of these names is the agent's own
    /// machinery wherever it began, even in the call of a command: it is never what that command left (no row in the tray, no Stop, nothing that keeps the Thread awake), and what runs under it is looked at as it is.
    /// SEEN on OpenCode (a real run of 2026-12-09, with a command that went to the background): the first such command makes it start `opencode-pty`, the manager of the terminals of its commands, which began in the
    /// call of that command and stays to the end of the session. Told apart by the time alone it was listed as what the command left, stood for the command under it by a name that nobody knows, was still listed after
    /// the command ended and kept the Thread from sleeping for good. Empty for every agent whose own programs were not seen to begin in a command.
    fn own_programs(&self) -> &'static [&'static str] {
        &[]
    }

    /// What the Thread says when a turn begins and the rows of the commands that this agent put in the background (`background_command`) still stand, though nothing has said their end and no look at the processes lists their
    /// program: `commands` are those rows' words, at least one, and the answer is the note in the card's words, or `None` where the card does not give such rows up (every agent but one). A card that answers gives them up: the rows are
    /// closed as stopped, never as completed, since nobody said that the commands ended. SEEN on Hermes Agent (the real runs of 2026-12-09, a command with `background`): its terminal tool runs the command outside the agent's own tree
    /// (after the turn, what ran under `cursio acp` was the agent's own Python and a shell, no `sleep`), its result says that the process "runs SILENTLY" unless the model asks to be told, and no frame said the end, so the
    /// row stood in the tray for the rest of the session.
    fn background_given_up_note(&self, _commands: &[&str]) -> Option<String> {
        None
    }

    /// The file that holds the plan, for a call that asks to leave the planning mode and names that file in its TITLE instead of carrying the plan: `title` is the call's title as the agent said it, and the answer is the
    /// path and the title with no path in it. The Thread takes the plan from what this session's own last write to that file left (the diff that the engine already holds of the call that wrote it, never the disk), and
    /// draws the ask as the approval of that plan. SEEN on Gemini CLI (the real run of 2026-12-09 in its `plan` mode): the model writes the plan with `write_file` into a `plans` folder of the session, and the call
    /// `exit_plan_mode` asks to leave in a permission titled `Requesting plan approval for: PATH` that has no content and no input, so the card drew a bare Allow and Reject over the path. `None` for every agent
    /// whose call carries its plan (Claude Code, Codex) and for every title that is not this one.
    fn plan_file_of_approval(&self, _title: &str) -> Option<(String, String)> {
        None
    }

    /// The mode that a request to change mode asks to go INTO, for a call whose TITLE says so: `title` is the call's title as the agent said it, and the answer is the id of the mode, the same word as a row of the card's
    /// `mode_power` and as the agent's own list of modes. The Thread may answer such a request for the person, where they said so, if what the card says of that mode lets the agent do no more than it may now
    /// (`acp::mode_switch`); a request to leave a mode is never named here, and a title that is not named is a request that is asked. SEEN on Claude Code (the source of its adapter, 0.113.0): the call `EnterPlanMode`
    /// asks with the kind `switch_mode`, no plan, and two offers, `Yes, enter plan mode` (allow once) and `No, start implementing now`. `None` for every agent whose card names no such call, which is every other agent that
    /// is known: what they ask for a mode is to leave planning.
    fn mode_entered_by(&self, _title: &str) -> Option<&'static str> {
        None
    }

    /// The word of the agent's own command that compacts its context (the person types `/WORD` in the Thread), for an agent that says NOTHING of the compaction while it runs: no status, no frame and, where it
    /// compacts, no word. The Thread then puts the live line `Compacting context…` itself for the turn's length and ends it with ONE calm note, `Context compacted` (and the amount, where `compaction_amount`
    /// reads one from the agent's words), as it does for an agent that says the compaction in frames. SEEN on Hermes Agent (`/compress`: 69 seconds with nothing on the Thread, then three sentences of its own) and
    /// on Antigravity (`/compact`: 13 seconds, no word at all), the real runs of 2026-12-09 after ten turns. `None` for every agent that tells its compaction itself (Codex, OpenCode, omp, pi, Claude Code) and for
    /// every agent that has no such command over its protocol.
    fn compaction_without_frames(&self) -> Option<&'static str> {
        None
    }

    /// The amount that the agent says of a compaction it did, in its own words (`said` is all that it said in the turn of the command), as the Thread adds it to the note that ends the compaction. `None` where the
    /// words say none, and then they are said as they were, so that a refusal or a failure is never taken for a compaction. Read only for an agent whose card names the command (`compaction_without_frames`).
    fn compaction_amount(&self, _said: &str) -> Option<String> {
        None
    }

    /// Whether a call of the agent that ended well says that one of its helpers is over and went well, for an agent whose helper's card is never ended by a frame of its own. SEEN on `codex-acp` 2.13.0 (a helper that
    /// counted the files of a folder, 2026-12-09): `spawnAgent` is told once, `in_progress`, with `receiverThreadIds` empty, and never updated, and no frame says what the helper does; the calls `wait` and `closeAgent` that
    /// come after name the helper in `receiverThreadIds` and, when they end, say in `agentsStates` where it stands (`status`, and `message`, which is its answer), and then the turn ends with the helper's card still at work, which
    /// the Thread stops. `title` is the title of the call and `input` its `rawInput` as the last telling had it. A call that says so ends the oldest card of a helper that was begun in the turn and has not ended
    /// (`Transcript::end_oldest_open_helper`): which helper it is about is not said, so the order in which the helpers began is what there is to go by. The default says nothing, and a card that nothing ended is stopped
    /// when its turn ends, as it always was.
    fn helper_over_by(&self, _title: &str, _input: Option<&serde_json::Value>) -> bool {
        false
    }

    /// The flags of the line that a Thread starts this agent with that a program of an earlier day does not know. A start that ends before the program is up, having printed in a parser's words that it does
    /// not know one of them, is begun once more without that flag (`Engine::unknown_flag_of`), so a person who keeps an older program (an updater that is turned off keeps it) opens the Thread as before.
    /// Only a flag that asks for nothing the Thread needs is named here: one that only keeps the Thread apart from something that the older program does not have. The default names none, and then a
    /// program that does not know a word of the line ends the start, which the window says is too old.
    fn flags_an_older_program_lacks(&self) -> &'static [&'static str] {
        &[]
    }

    /// Whether the end of a task that the roster tells (`async_task_state_update` with `completed` or `failed`) ends the call that the task names (`toolCallId`) when that call is still at work. SEEN on `codex-acp`
    /// 2.13.0 (a shell that a helper put in the background, 2026-12-10): the call is told once by a word of its own with nothing in it but the note that it went to the background, then the task's start and the
    /// task's end, so the end of the job in the roster is the only word that says the command is over, and the call's row stayed at work after the job had ended. The default says no: another agent's call ends by a
    /// frame of its own before the task is told, and a call that has ended is left as it was.
    fn task_end_ends_its_call(&self) -> bool {
        false
    }
}

/// What a card that has nothing to say of its agent's wording starts from. Every real card says something of its own now (the six newer ones reword a call), so the app itself names it
/// nowhere and only the tests do. It is built for the tests alone (`dead_rules` takes no new `allow(dead_code)`), and the next card with nothing to say of its wording takes the
/// `#[cfg(test)]` off these three.
#[cfg(any(test, test_support))]
pub struct NoQuirks;
#[cfg(any(test, test_support))]
pub static NO_QUIRKS: NoQuirks = NoQuirks;
#[cfg(any(test, test_support))]
impl VendorAcpQuirks for NoQuirks {}

impl std::fmt::Debug for &'static dyn VendorAcpQuirks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VendorAcpQuirks")
    }
}

impl PartialEq for &'static dyn VendorAcpQuirks {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(*self, *other)
    }
}

impl Eq for &'static dyn VendorAcpQuirks {}

/// Resolves the [`VendorSpec`] of an ACP engine session from its `omp_rpc` flag, `who` string, or `command` argv.
pub fn acp_vendor(command: &[String], who: &str, omp_rpc: bool) -> Option<&'static VendorSpec> {
    if omp_rpc {
        return Some(VendorId::Omp.spec());
    }
    // A command that is pi's own protocol is the road of pi that Cursio drives itself: the same card, with the words of that road (`pi::Route`).
    if pi::is_rpc_line(command) {
        return Some(&pi_rpc::SPEC);
    }
    if let Some(id) = by_name(who) {
        return Some(id.spec());
    }
    for word in command {
        let base = crate::os_paths::last_part(word);
        if let Some(id) = by_binary(base) {
            return Some(id.spec());
        }
    }
    None
}

pub fn handle_custom_rpc(
    vendor: Option<&'static VendorSpec>,
    method: &str,
    id: Option<&serde_json::Value>,
    params: &serde_json::Value,
) -> Option<VendorRpcAction> {
    if let Some(v) = vendor
        && let Some(action) = v.acp_quirks.handle_custom_rpc(method, id, params)
    {
        return Some(action);
    }
    all().iter().find_map(|&vid| vid.spec().acp_quirks.handle_custom_rpc(method, id, params))
}

pub fn permission_ask_shape(
    call: &str,
    offer_names: &[String],
    allow_once_count: usize,
) -> Option<(Vec<String>, crate::chat::Shape)> {
    all().iter().find_map(|&id| id.spec().acp_quirks.permission_ask_shape(call, offer_names, allow_once_count))
}

pub fn pre_turn_notify(update: &serde_json::Value) -> Option<Option<(String, bool)>> {
    all().iter().find_map(|&id| id.spec().acp_quirks.pre_turn_notify(update))
}

pub fn should_retry_without_mcp_servers(err_message: &str, err_data: Option<&serde_json::Value>) -> bool {
    all().iter().any(|&id| id.spec().acp_quirks.should_retry_without_mcp_servers(err_message, err_data))
}

pub fn is_signed_out_error(code: i64, data: Option<&serde_json::Value>) -> bool {
    all().iter().any(|&id| id.spec().acp_quirks.is_signed_out_error(code, data))
}

pub fn normalize_shell_output(
    content: &[serde_json::Value],
    raw: &serde_json::Value,
    input: Option<&serde_json::Value>,
    status: &str,
) -> Option<(Vec<serde_json::Value>, Option<i32>)> {
    all().iter().find_map(|&id| id.spec().acp_quirks.normalize_shell_output(content, raw, input, status))
}

pub fn extract_task_subagent(
    update: &serde_json::Value,
    raw: Option<&serde_json::Value>,
) -> Option<Vec<crate::acp::plan::Subagent>> {
    all().iter().find_map(|&id| id.spec().acp_quirks.extract_task_subagent(update, raw))
}

/// Whether `vendor` tells a session that is gone back to from its own record on disk (`VendorAcpQuirks::replays_local_history`).
pub fn replays_local_history(vendor: Option<&'static VendorSpec>) -> bool {
    vendor.is_some_and(|card| card.acp_quirks.replays_local_history())
}

pub fn local_history(
    vendor: Option<&'static VendorSpec>,
    session: &str,
    cwd: &Path,
) -> Option<Vec<serde_json::Value>> {
    if let Some(v) = vendor
        && let Some(updates) = v.acp_quirks.local_history(session, cwd)
    {
        return Some(updates);
    }
    all().iter().find_map(|&id| id.spec().acp_quirks.local_history(session, cwd))
}

pub fn default_mode_note(raw_note: &str) -> Option<&'static str> {
    all().iter().find_map(|&id| id.spec().acp_quirks.default_mode_note(raw_note))
}

pub fn modes_repeat_thinking(modes: &[crate::chat::Choose], thinking: Option<&crate::chat::Setting>) -> bool {
    all().iter().any(|&id| id.spec().acp_quirks.modes_repeat_thinking(modes, thinking))
}

/// How a vendor whose sessions are kept by the agent itself (and discovered via ACP `session/list`, stored by `crate::asked`)
/// lists its sessions and checks whether a session has content.
pub trait VendorAskedStore: Send + Sync {
    /// Lists the sessions this vendor said it had in `roots` from the kept `asked` store in `dir`.
    fn sessions(
        &self,
        roots: &[PathBuf],
        dir: &Path,
        reach: crate::sessions::Reach<'_>,
    ) -> Vec<crate::sessions::Past>;

    /// Whether the session `id` in `cwd` was listed by this vendor with a non-empty title in `dir`.
    fn has_content(&self, dir: &Path, who: &str, cwd: &Path, id: &str) -> bool;

    /// Whether `title` is what this agent calls a session that has never had a turn, until its first prompt names it (OpenCode: `New session - <ISO time>`).
    /// Such a session is listed by the agent and has nothing to go back to, so the Sessions panel and the search leave it out and a Thread that goes back to
    /// it is the ordinary empty room. None is known for the other agents, which is what this says.
    fn is_placeholder(&self, _title: &str) -> bool {
        false
    }

    /// Whether the agent answers `session/list` with its sessions when it is asked. One that does not (Gemini CLI answers `Method not found`) is asked all the same and lists what Cursio kept, the Threads
    /// that it began, and the Agents page says that of it and not that it lists them.
    fn lists_when_asked(&self) -> bool {
        true
    }

    /// Whether this card can read the last things said in a session from the agent's own record on THIS computer (OpenCode, Hermes Agent and Devin: their databases, through the `sqlite3` program, which a Mac has and Windows has not, and only where
    /// the agent has made one; Gemini CLI, Grok, Droid and Antigravity: their files of the session; dsh: its log; Cursor Agent and Grok where the unified program has made its folder of transcripts): what
    /// `sessions::tail::has_preview` asks. Cursor Agent's own older program keeps nothing that Cursio reads for this, so for it the Thread shows what it showed before.
    fn reads_tail(&self) -> bool {
        false
    }

    /// The last `exchanges` exchanges of the session `id`, read from the agent's own record the moment a Thread is asked to go back to it (`sessions::tail`): the words of the person and of the agent, as
    /// the replay says them, so that the replay takes their place without a change. Empty where the record is not there, is in a shape that was not seen, or has nothing said in it.
    fn tail(&self, _id: &str, _exchanges: usize) -> Vec<crate::chat::PreviewRow> {
        Vec::new()
    }

    /// The same for an agent that keeps its record folder by folder (Gemini CLI: `<home>/tmp/<name>/chats/`; dsh keeps its sessions by project too), which finds the record of a session only when it is given the folder that the Thread is in.
    /// The default is `tail`, for the agents whose record is found by the id alone.
    fn tail_in(&self, _cwd: &Path, id: &str, exchanges: usize) -> Vec<crate::chat::PreviewRow> {
        self.tail(id, exchanges)
    }
}

impl std::fmt::Debug for &'static dyn VendorAskedStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VendorAskedStore")
    }
}

impl PartialEq for &'static dyn VendorAskedStore {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(*self, *other)
    }
}

impl Eq for &'static dyn VendorAskedStore {}

/// Stateful per-file line folder for [`crate::sessions::Digest`].
pub trait SessionFold: Send {
    /// Folds a single JSONL line into this session's running usage, model tally, and last assistant words.
    fn line(&mut self, text: &str);

    /// Finishes folding the file and returns `(total_usage, per_model_usage, last_assistant_words)`.
    fn done(self: Box<Self>) -> (Option<crate::sessions::Usage>, Vec<crate::sessions::ByModel>, Option<String>);
}

/// How a vendor stores, lists, folds, and hands off its local session files.
pub trait VendorSessionStore: Send + Sync {
    /// Selects this vendor's resolved session home from a [`crate::sessions::Homes`] bundle.
    fn home_in<'a>(&self, homes: &'a crate::sessions::Homes) -> &'a Path;

    /// Subdirectory inside a named account profile directory (`dir`) where this vendor stores its sessions.
    fn profile_sessions_dir(&self, dir: &Path) -> PathBuf;

    /// Whether a named account profile directory (`dir`) contains any session data for this vendor.
    fn profile_has_sessions(&self, dir: &Path) -> bool {
        crate::sessions::profile_subdir_has_sessions(dir, &self.profile_sessions_dir(dir))
    }

    /// Whether `session_id` exists in `home` (returns `true` when the store is absent or empty so fresh setups are not pruned).
    fn session_exists(&self, home: &Path, session_id: &str) -> bool;

    /// The folder that the file of the session `session_id` says it was made in (omp's header: `cwd`), where the card keeps sessions in files that say
    /// so. None where the file is not there or says no folder, and for every agent that files its sessions by folder alone: the answer is for an
    /// agent that is started again for the session and must work where the session was made (`launch_folder`).
    fn made_in(&self, _home: &Path, _session_id: &str) -> Option<PathBuf> {
        None
    }

    /// Whether the agent keeps what each of its helpers said in a file of its own that this program can read (`helper_record`), which is what lets the card of a
    /// helper that is over offer to read it.
    fn keeps_helper_records(&self) -> bool {
        false
    }

    /// The file in which the agent keeps what the helper that the call `launch` began said, for the session `session_id` under `home`. NotFound where there is
    /// none (a session or a call that is not known, or an agent that keeps no such file); any other error is a file that is there and cannot be looked at.
    fn helper_record(&self, _home: &Path, _session_id: &str, _launch: &str) -> std::io::Result<PathBuf> {
        Err(std::io::Error::from(std::io::ErrorKind::NotFound))
    }

    /// Lists the sessions of a project (`roots`) under `home`, newest first.
    fn sessions(
        &self,
        roots: &[PathBuf],
        home: &Path,
        now: std::time::SystemTime,
        going: bool,
        reach: crate::sessions::Reach<'_>,
    ) -> Vec<crate::sessions::Past>;

    /// Session IDs under `home` that are actively running right now (`claude`'s `sessions/*.json` PID files).
    fn live_ids(&self, _home: &Path) -> std::collections::HashSet<String> {
        std::collections::HashSet::new()
    }

    /// The store that the agent may keep its sessions in besides the files that are read, which nothing here reads and the doctor only watches for
    /// (`session_facts::ThreadStore`). None for every agent that has none.
    fn thread_store(&self) -> Option<&'static session_facts::ThreadStore> {
        None
    }

    /// Creates a stateful per-file line folder for [`crate::sessions::Digest`].
    fn new_fold(&self) -> Box<dyn SessionFold>;

    /// Folds one parsed JSONL record into a [`crate::handoff::Builder`] brief.
    fn handoff_line(&self, line: &serde_json::Value, into: &mut crate::handoff::Builder);
}

impl std::fmt::Debug for &'static dyn VendorSessionStore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VendorSessionStore")
    }
}

impl PartialEq for &'static dyn VendorSessionStore {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(*self, *other)
    }
}

impl Eq for &'static dyn VendorSessionStore {}

/// How a vendor reports its state to Cursio and how Cursio's hooks or extensions are installed, checked, and removed.
pub trait VendorHooks: Send + Sync {
    /// Parses a hook report JSON value sent by this agent on `cursio hook <agent>` stdin into a [`crate::hooks::Verdict`].
    fn parse_hook_stdin(&self, report: &serde_json::Value) -> crate::hooks::Verdict;

    /// Resolves the active folder where this vendor keeps its hook/extension files in the current process environment.
    fn folder(&self) -> PathBuf;

    /// Checks whether Cursio's hooks or extension are installed in the vendor's active folder, returning `(Hooked, displayed_place)`.
    fn is_installed(&self) -> (crate::install::Hooked, String) {
        self.is_installed_in(&self.folder())
    }

    /// Checks whether Cursio's hooks or extension are installed inside `folder`, without changing anything.
    fn is_installed_in(&self, folder: &Path) -> (crate::install::Hooked, String);

    /// Runs `install`, `uninstall`, or `status` on the vendor's active folder (`trust` applies to Codex's `config.toml`).
    fn install_or_remove(&self, verb: &str, dry: bool, trust: bool) -> (Vec<String>, Option<String>) {
        self.install_or_remove_in(&self.folder(), verb, dry, trust)
    }

    /// Runs `install`, `uninstall`, or `status` inside `folder` (`trust` applies to Codex's `config.toml`).
    fn install_or_remove_in(&self, folder: &Path, verb: &str, dry: bool, trust: bool) -> (Vec<String>, Option<String>);

    /// Whether the program that is on this computer reads the extension of Cursio's as a folder of files and not as one file (`extension::FolderForm`; OpenCode 2 does, and
    /// OpenCode 1 reads the folder for nothing). It is read from what the program is, as it is known without waiting, and it is false for every card that has one form.
    fn extension_in_a_folder(&self) -> bool {
        false
    }

    /// Why Cursio sets nothing of this agent up on the system it runs on, in the words that the refusal of every verb says (Hermes on Windows); none where it does. What is offered is read from
    /// the same answer as what is refused, so that a head, a page or a list never shows a `Set up` that a press then turns down.
    fn refusal_here(&self) -> Option<&'static str> {
        None
    }

    /// Standard-output reply required by the agent after a hook runs (`Some("{}")` for Gemini, event-specific JSON for Cursor, `None` for the rest).
    fn reply_of(&self, _report: Option<&serde_json::Value>) -> Option<&'static str> {
        None
    }

    /// Standard-output reply printed on `SessionStart` when running inside a Cursio pane with `tell_agents` enabled.
    fn session_start_reply(&self, _report: &serde_json::Value, _hint: &str) -> Option<String> {
        None
    }

    /// What the hook of this agent that ENDS a turn says of the level of effort that turn ran at, as one of the words of the agent's own levels: `Some(Some(level))`, or `Some(None)` where
    /// the turn ended and the hook said no level that is one of them (no field, or another word: never a guess, and so never the level of an earlier turn). None for a hook that does not end
    /// a turn and for an agent whose hooks do not tell (the default). `cursio hook` tells it to the pane as a fact of its own (`Request::Ran`) after the words of the agent's state, for a
    /// report belongs to the turn it was made at.
    fn level_ran(&self, _report: &serde_json::Value) -> Option<Option<String>> {
        None
    }

    /// Whether the hook of this agent is run by a program of its own that is apart from the pane (Hermes's gateway: one process for every screen and every Thread of a home, started by
    /// whichever came first). Nothing a pane gave the agent reaches such a hook, and what it finds in its own environment may be an older pane's, so `cursio hook` does not read
    /// `CURSIO_PANE` for it and never tells the server of an agent outside Cursio: the report finds its pane by `screen_mark`, and says nothing when none does.
    fn runs_apart(&self) -> bool {
        false
    }

    /// What finds the pane that a report of an agent that `runs_apart` belongs to (see `hooks::ScreenMark`); none for a report that is told to no pane.
    fn screen_mark(&self, _report: &serde_json::Value) -> Option<crate::hooks::ScreenMark> {
        None
    }

    /// The variable that names the agent's session in a command that its own tool runs, for an agent that `runs_apart`. Its commands come from one background program that every screen of a home
    /// shares, so the `CURSIO_PANE` they carry is the pane of whichever screen started that program (it may be closed, or another screen's, or another window's), and the session is the one thing
    /// that is each screen's own. `cursio` finds the pane of such a command from it (`control::caller`). None for an agent whose commands are children of its own program, which is every other card.
    fn session_variable(&self) -> Option<&'static str> {
        None
    }

    /// What finds the pane of the session `session` that `session_variable` gave, as `screen_mark` does for a report: none for an agent that has no such variable.
    fn mark_of_session(&self, _session: &str) -> Option<crate::hooks::ScreenMark> {
        None
    }

    /// The keys that a report of THIS agent has and a report of Claude Code's own has none of, for an agent that runs the commands in Claude Code's settings file as well as its own and hands the
    /// command `cursio hook claude` its own report (Cursor Agent and Grok do). A report that has all of them as text is the agent's: `hooks::told_by` reads them from the cards, so that the next
    /// agent of this kind is a line in its card (b4832). Empty for an agent that does not.
    fn report_marks(&self) -> &'static [&'static str] {
        &[]
    }
}

impl std::fmt::Debug for &'static dyn VendorHooks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("VendorHooks")
    }
}

impl PartialEq for &'static dyn VendorHooks {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::addr_eq(*self, *other)
    }
}

impl Eq for &'static dyn VendorHooks {}

impl VendorSpec {
    /// Default configuration/session directory under a given home directory (`default_home_rel` below `home`, a name at a time).
    pub fn default_home_in(&self, home: &Path) -> PathBuf {
        crate::os_paths::below(home, self.default_home_rel)
    }

    /// Resolves the vendor's active configuration/session directory in the current process environment.
    pub fn current_home(&self) -> PathBuf {
        match self.hooks {
            Some(hooks) if self.id != VendorId::Dsh => hooks.folder(),
            _ => match self.id {
                VendorId::Omp => omp::omp_folder(),
                _ => crate::os_paths::below(&crate::procinfo::home().unwrap_or_default(), self.default_home_rel),
            },
        }
    }

    /// When the agent's folder was last written to, as far as the disk says (what an agent keeps there is written as it is used): none where it has no folder. The first look asks the agents that
    /// were used lately first.
    pub fn last_used(&self) -> Option<std::time::SystemTime> {
        std::fs::metadata(self.current_home()).and_then(|folder| folder.modified()).ok()
    }

    /// What the value of this card's variable names (`HomeVariable`). A method and not a field of the card, as `terminal_stop` and `refusal` are, so that the cards that say nothing are not
    /// touched by it: they name the folder itself, and a card whose variable names the home that holds its folder says so in its own file (`droid::HOME_VARIABLE`).
    pub const fn home_variable(&self) -> HomeVariable {
        match self.id {
            VendorId::Droid => droid::HOME_VARIABLE,
            _ => HomeVariable::Folder,
        }
    }

    /// Whether the files of the card's sign-in check that stand in the agent's own folder (`default_home_rel`) are looked for in the folder that the agent READS: the one a variable of the card moved it
    /// to, where the person moved it (`home_given`), and not in the default one below the home folder. A card that says nothing here is looked at below the home folder, as every card was; pi says it so far.
    /// A method and not a field, as `home_variable` is, so that the cards that say nothing are not touched by it.
    pub const fn sign_in_is_in_its_folder(&self) -> bool {
        match self.id {
            VendorId::Pi => pi::SIGN_IN_IN_ITS_FOLDER,
            _ => false,
        }
    }

    /// The agent's folder for an environment that `var` answers for (what a variable of `config_env_vars` says; none, or an empty word, is no word) and for the person's home `home`: the value
    /// of the first of those variables that is set, taken as the folder itself or as the home that holds it (`home_variable`); else `default_home_rel` below `home`.
    pub fn home_given(&self, var: impl Fn(&str) -> Option<std::ffi::OsString>, home: Option<PathBuf>) -> PathBuf {
        let said = self.config_env_vars.iter().find_map(|name| var(name).filter(|value| !value.is_empty()));
        match (said, self.home_variable()) {
            (Some(value), HomeVariable::Folder) => PathBuf::from(value),
            (Some(value), HomeVariable::Parent) => self.default_home_in(Path::new(&value)),
            (None, _) => self.default_home_in(&home.unwrap_or_default()),
        }
    }

    /// Whether a folder that is there is this agent's home: where the card names files of its own in it (`first_screen.home_marks`), one of them is there; where it names none, the
    /// folder is the agent's alone and its being there is enough. Gemini CLI's `~/.gemini` also holds Antigravity's folder, so a person who has only Antigravity has that folder
    /// and no Gemini CLI (b2804). The folder is not asked to be there: this is asked of a folder that was found.
    pub fn folder_is_its_own(&self, folder: &Path) -> bool {
        let marks = self.first_screen.home_marks;
        marks.is_empty() || marks.iter().any(|mark| crate::os_paths::below(folder, mark).exists())
    }

    /// Resolves the vendor's MCP configuration file inside an already-resolved agent folder.
    pub fn mcp_file_in_folder(&self, agent_folder: &Path) -> Option<PathBuf> {
        let rel = self.mcp_config_rel?;
        if !self.mcp_config_alt_rels.is_empty() {
            return Some(
                self.mcp_config_alt_rels
                    .iter()
                    .map(|name| crate::os_paths::below(agent_folder, name))
                    .find(|file| file.exists())
                    .unwrap_or_else(|| crate::os_paths::below(agent_folder, rel)),
            );
        }
        Some(crate::os_paths::below(agent_folder, rel))
    }

    /// Resolves the vendor's MCP configuration file under a given home root (ignoring process environment overrides).
    pub fn mcp_file_under_home(&self, home: &Path) -> Option<PathBuf> {
        if self.mcp_config_in_home_root {
            return self.mcp_config_rel.map(|rel| crate::os_paths::below(home, rel));
        }
        self.mcp_file_in_folder(&self.default_home_in(home))
    }

    /// Resolves the vendor's active MCP configuration file in the current process environment.
    pub fn current_mcp_file(&self) -> Option<PathBuf> {
        if self.mcp_config_in_home_root {
            let rel = self.mcp_config_rel?;
            let base = self
                .config_env_var
                .and_then(crate::moved_homes::var_os)
                .filter(|path| !path.is_empty())
                .map(PathBuf::from)
                .unwrap_or_else(|| crate::procinfo::home().unwrap_or_default());
            return Some(crate::os_paths::below(&base, rel));
        }
        self.mcp_file_in_folder(&self.current_home())
    }

    /// Top-level JSON key or TOML table name for this vendor's MCP server map.
    pub const fn mcp_top_key(&self) -> &'static str {
        match self.mcp_shape {
            Some(shape) => shape.top_key(),
            None => "mcpServers",
        }
    }

    /// The key under which this agent's file lists the headers of a remote server: Codex's TOML calls them `http_headers`, every other list `headers`, and so does the TOML table of an
    /// agent that is not Codex (Grok's `[mcp_servers.NAME.headers]`). It is a fact of the agent and not of the file's shape, and a method and not a field so that no other card is touched.
    pub const fn mcp_headers_key(&self) -> &'static str {
        match self.id {
            VendorId::Codex => "http_headers",
            _ => "headers",
        }
    }

    /// Whether the entry of a server that the Library writes says `enabled = true` where the file's shape does not say it itself (OpenCode's always does): Grok's `grok mcp add` writes the key with every new
    /// server, so the Library's entry is the one that Grok itself would write, and the Library finds a server that a person added by hand to be the one it would give. A fact of the agent and not of the
    /// file's shape, and a method and not a field so that no other card is touched.
    pub const fn mcp_entry_enabled(&self) -> bool {
        matches!(self.id, VendorId::Grok)
    }

    /// The flag by which this agent's own file says that a server is off, where it has one that the agent itself writes or documents: OpenCode and Codex say `enabled`, Antigravity and Droid
    /// `disabled` (what `agy mcp disable` flips and what `droid mcp add` writes), Grok `enabled` and its list of the servers it leaves off. The others keep it somewhere else or not at all (Claude Code
    /// and Cursor Agent in their own screens, Gemini CLI in its own state), and a server of theirs has no switch in Cursio; their screens are the doors (`own_screen::servers`). A fact of the agent and not
    /// of the file's shape, and a method and not a field so that no other card is touched.
    pub const fn mcp_switch(&self) -> McpSwitch {
        match self.id {
            VendorId::OpenCode | VendorId::Codex => McpSwitch::Enabled,
            VendorId::Antigravity | VendorId::Droid => McpSwitch::Disabled,
            VendorId::Grok => McpSwitch::EnabledAndListed,
            _ => McpSwitch::None,
        }
    }

    /// How a Stop is typed into this agent's own screen. An agent that ends its turn on one Escape has `TerminalStop::ONE`; one that needs
    /// more says so in its own file (`opencode::TERMINAL_STOP`) and has its line here. It is a method and not a field of the card so that
    /// no other agent's card is touched by it.
    pub const fn terminal_stop(&self) -> TerminalStop {
        match self.id {
            VendorId::OpenCode => opencode::TERMINAL_STOP,
            _ => TerminalStop::ONE,
        }
    }

    /// How this agent's own permission ask says No (`refusal.rs`): the first word of its refusing offer, kept in the agent's own file where that
    /// agent has been seen draw one (`claude::REFUSAL`), and `NO_REFUSAL` for the others, whose No a plugin is then refused. It is a method and not a
    /// field of the card, as `terminal_stop` is, so that the cards that say nothing are not touched by it.
    pub const fn refusal(&self) -> refusal::Refusal {
        match self.id {
            VendorId::Claude => claude::REFUSAL,
            VendorId::Codex => codex::REFUSAL,
            VendorId::Omp => omp::REFUSAL,
            VendorId::OpenCode => opencode::REFUSAL,
            _ => refusal::NO_REFUSAL,
        }
    }

    /// The release channel of this agent's own update that trails the newest version of its feed, where it has one (`update_feed::Channel`: Claude Code's `stable`). A method and not a field of the
    /// card, as `terminal_stop` and `refusal` are, so that the cards that have none are not touched by it.
    pub const fn update_channel(&self) -> Option<update_feed::Channel> {
        match self.id {
            VendorId::Claude => Some(claude::CHANNEL),
            _ => None,
        }
    }
}

impl VendorId {
    /// Every vendor in the order of the Settings Agents page (`agents::both_ways`).
    pub const ALL: [VendorId; 13] = [
        VendorId::Claude,
        VendorId::Codex,
        VendorId::Omp,
        VendorId::Pi,
        VendorId::Cursor,
        VendorId::OpenCode,
        VendorId::Gemini,
        VendorId::Grok,
        VendorId::Dsh,
        VendorId::Droid,
        VendorId::Hermes,
        VendorId::Antigravity,
        VendorId::Devin,
    ];

    /// The static specification for this vendor.
    pub const fn spec(self) -> &'static VendorSpec {
        match self {
            VendorId::Claude => &claude::SPEC,
            VendorId::Codex => &codex::SPEC,
            VendorId::Omp => &omp::SPEC,
            VendorId::Pi => &pi::SPEC,
            VendorId::Cursor => &cursor::SPEC,
            VendorId::OpenCode => &opencode::SPEC,
            VendorId::Gemini => &gemini::SPEC,
            VendorId::Grok => &grok::SPEC,
            VendorId::Dsh => &dsh::SPEC,
            VendorId::Droid => &droid::SPEC,
            VendorId::Hermes => &hermes::SPEC,
            VendorId::Antigravity => &antigravity::SPEC,
            VendorId::Devin => &devin::SPEC,
            #[cfg(any(test, test_support))]
            VendorId::Tenth => &tenth::SPEC,
        }
    }
}

/// Every vendor in the order of the Settings Agents page.
#[cfg(not(any(test, test_support)))]
pub const fn all() -> &'static [VendorId] {
    &VendorId::ALL
}

/// The same; a test build has a tenth card for the length of `with_tenth` (`tenth.rs`).
#[cfg(any(test, test_support))]
pub fn all() -> &'static [VendorId] {
    if tenth::is_on() { &tenth::ALL_WITH } else { &VendorId::ALL }
}

/// Runs `body` with the tenth card among the cards (`all()`), on this thread only.
#[cfg(any(test, test_support))]
pub fn with_tenth<R>(body: impl FnOnce() -> R) -> R {
    tenth::with_tenth(body)
}

/// The label of the in-window settings door for a Thread of `vendor`, when the vendor has an in-window settings sheet: omp's own
/// (`src/chat_ui/omp_settings/`), and for each agent whose card has a `settings_sheet` slice the sheet that reads the agent's own files
/// (`src/agent_sheet.rs`). The pane head's menu (`header_menu_rows`), the `/settings` row and the palette take it from this one table;
/// the Thread's footer gear is omp's alone.
pub fn settings_door(vendor: VendorId) -> Option<&'static str> {
    match vendor {
        VendorId::Omp => Some(tr!("omp settings")),
        other => other.spec().settings_sheet.map(|sheet| tr!(sheet.door)),
    }
}

/// The card that a DISPLAY name names, the ONE lookup for a name that an agent or a person wrote: a Thread's `who` is what the agent said it
/// is in `initialize` (`omp 18.13.3`, `Claude Agent 0.99.0`) or the `--name` of the line that began the Thread (`Claude Code`), so it is tried
/// whole as a key, then its first word as a key, then its first word as a program. A call of `by_key` is for a word that IS a key (a
/// hook's, a flag's, a config's); a call that is given a `who`, a title or a name takes this, and `by_name_tests` fails for a new one that does
/// not (`chat_options` once asked `by_key` of `omp 18.13.3` and the note of omp's two levels never showed).
pub fn by_name(name: &str) -> Option<VendorId> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    let first_word = lower.split_whitespace().next().unwrap_or(&lower);
    by_key(&lower).or_else(|| by_key(first_word)).or_else(|| by_binary(first_word))
}

/// What `Send now` does with a message that waits, as the card of an agent says (what `Engine::send_now` does with it): the message goes INTO
/// the turn that is at work, or goes into it only when the agent says in `initialize` that it can, or the turn is stopped and the message
/// is sent as a turn of its own. Read from the methods that the card has, so that a card that gains a way gains the word with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SendNow {
    /// Codex and omp: the agent takes it into the turn.
    IntoTurn,
    /// Claude Code and OpenCode 2: the card has the request, and the agent takes it only where it said so (`_meta.steering.supported`). Droid and Devin: the card says where the agent says it takes a
    /// second prompt into the turn (`prompt_in_turn_flag`), and the message goes at once as a `session/prompt` of its own.
    IntoTurnWhenAgentSays,
    /// The others: the turn is stopped and the message is its own turn.
    StopsAndSends,
}

impl SendNow {
    /// The key of this way in the document of `cursio doctor --agents`.
    pub fn key(self) -> &'static str {
        match self {
            SendNow::IntoTurn => "into_turn",
            SendNow::IntoTurnWhenAgentSays => "into_turn_when_agent_says",
            SendNow::StopsAndSends => "stops_and_sends",
        }
    }

    /// The same, in words for a person (the doctor's text and its JSON say these).
    pub fn words(self) -> &'static str {
        match self {
            SendNow::IntoTurn => "takes the message into the turn",
            SendNow::IntoTurnWhenAgentSays => "takes the message into the turn, only when the agent says it can",
            SendNow::StopsAndSends => "stops the turn and sends the message",
        }
    }
}

/// How Cursio reaches an agent whose card has two ways in: ACP, which every card speaks, or the agent's own SDK wire, which a bridge in this program turns into ACP (`acp::dsh_sdk`). The card says
/// which agents have the second (`VendorAcpQuirks::sdk_route`); the person's setting (`[agent_route]`) or the environment picks one for a Thread. Nothing picks the second by itself: ACP is the
/// default, and the way that every agent has always been reached.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentRoute {
    #[default]
    Acp,
    Sdk,
}

impl AgentRoute {
    /// The key it has in the settings file and in the environment word that picks it.
    pub const fn key(self) -> &'static str {
        match self {
            AgentRoute::Acp => "acp",
            AgentRoute::Sdk => "sdk",
        }
    }

    /// The route that a word names (any case, trimmed), none for a word that names neither.
    pub fn from_key(word: &str) -> Option<AgentRoute> {
        match word.trim().to_ascii_lowercase().as_str() {
            "acp" => Some(AgentRoute::Acp),
            "sdk" => Some(AgentRoute::Sdk),
            _ => None,
        }
    }
}

/// The second way in that a card has: the flag of the start line that names the profile of the agent, and the two values of it, one for each route (`dsh --profile acp`, `dsh --profile sdk`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SdkRoute {
    pub flag: &'static str,
    pub acp: &'static str,
    pub sdk: &'static str,
}

impl SdkRoute {
    /// What the flag of this line says, where it says it: the word after the flag, or the part after `=` of the flag joined to its value.
    fn said<'a>(&self, command: &'a [String]) -> Option<&'a str> {
        let joined = format!("{}=", self.flag);
        command.iter().enumerate().find_map(|(at, word)| {
            if word == self.flag { command.get(at + 1).map(String::as_str) } else { word.strip_prefix(joined.as_str()) }
        })
    }

    /// Whether this line is on the SDK route.
    pub fn is_on(&self, command: &[String]) -> bool {
        self.said(command) == Some(self.sdk)
    }

    /// The line, put on this route: the value of the flag is the route's. A line whose flag says another profile (a screen of the agent's own, a profile that the person made) or none is left as it was.
    pub fn put_on(&self, command: &[String], route: AgentRoute) -> Vec<String> {
        let (from, to) = match route {
            AgentRoute::Acp => (self.sdk, self.acp),
            AgentRoute::Sdk => (self.acp, self.sdk),
        };
        if self.said(command) != Some(from) {
            return command.to_vec();
        }
        let joined = format!("{}=", self.flag);
        let mut line = command.to_vec();
        for at in 0..line.len() {
            if line[at] == self.flag && line.get(at + 1).is_some_and(|word| word == from) {
                line[at + 1] = to.to_string();
                break;
            }
            if line[at].strip_prefix(joined.as_str()) == Some(from) {
                line[at] = format!("{joined}{to}");
                break;
            }
        }
        line
    }
}

impl VendorSpec {
    /// What `Send now` does for this agent (`SendNow`), asked of the card's own methods with a message of a few words. It is the way that the agent is reached by ACP, which every start has unless
    /// the person turned another route on (`send_now_on`).
    pub fn send_now(&self) -> SendNow {
        self.send_now_on(AgentRoute::Acp)
    }

    /// `send_now`, for the route that the agent is reached by. A card that has the SDK route says its flag for that route alone (its bridge answers `initialize` itself), and on that route the bridge takes
    /// the message into the turn without asking the agent: `IntoTurn`, with no condition. The same card on ACP says what its methods say.
    pub fn send_now_on(&self, route: AgentRoute) -> SendNow {
        let blocks = serde_json::json!([{"type": "text", "text": "."}]);
        let flag_is_the_bridges = self.acp_quirks.sdk_route().is_some();
        let bridge_takes_it = route == AgentRoute::Sdk && flag_is_the_bridges && self.acp_quirks.prompt_in_turn_flag().is_some();
        if bridge_takes_it || self.acp_quirks.steer_turn_request("s", "t", ".").is_some() || self.acp_quirks.promote_queued_notice(true, ".").is_some() {
            SendNow::IntoTurn
        } else if self.acp_quirks.steer_into_turn_request("s", &blocks).is_some() || (!flag_is_the_bridges && self.acp_quirks.prompt_in_turn_flag().is_some()) {
            SendNow::IntoTurnWhenAgentSays
        } else {
            SendNow::StopsAndSends
        }
    }

    /// Whether the card's `sign_in` line is the agent's own first screen (`gemini`, `agy`, `droid`, where the line is only the program) and not a command that ends
    /// when the person is signed in (`grok login`): the program goes on after the sign-in, so it is the person who ends it, and its end says nothing of whether
    /// they were signed in.
    pub fn sign_in_is_first_screen(&self) -> bool {
        !self.sign_in.is_empty() && self.sign_in == self.tui_binary
    }
}

/// Whether `Send now` on a queued message steers the running turn in place for the agent named `who` in a Thread's `ChatLog`,
/// rather than stopping the turn and starting the message as a new turn. A reading by the NAME, which a Thread read before it was told what its agent can do: a Thread reads the card
/// by the agent's key now (`ChatLog::steering`), and a test holds the two to one answer for a program that tells no more than its name.
#[cfg(any(test, test_support))]
pub fn steers_in_turn(who: &str) -> bool {
    by_name(who).is_some_and(|vendor| vendor.spec().send_now() == SendNow::IntoTurn)
}

/// What the queued strip's `Send now` button says in its tooltip when the agent does not steer a live turn in place.
pub const SEND_NOW_NEW_TURN_TIP: &str = "This agent starts the message as a new turn";

/// The tooltip for `Send now` on a queued message of `who`: `None` when the agent steers the live turn in place, and
/// the honest new-turn line when `Send now` stops the turn and starts the message as a new turn.
#[cfg(any(test, test_support))]
pub fn send_now_tip(who: &str) -> Option<&'static str> {
    (!steers_in_turn(who)).then_some(SEND_NOW_NEW_TURN_TIP)
}

/// Whether the agent named `who` in a Thread's `ChatLog` answers for its helpers in a turn of its own (`VendorAcpQuirks::starts_own_turns`, asked with no `initialize`, so only a card that says it of every
/// line of its agent: Antigravity, Droid, Grok and Hermes): the call that handed work to a helper is not over when the turn that made it ends, for the helper's word comes in the turn that follows.
pub fn helper_answers_in_own_turn(who: &str) -> bool {
    by_name(who).is_some_and(|vendor| vendor.spec().acp_quirks.starts_own_turns(&serde_json::Value::Null))
}

/// How a Stop is typed into the Terminal pane whose foreground program is `process` and whose agent said it is `agent` (its hooks' word):
/// the card of that agent (`VendorSpec::terminal_stop`), and ONE Escape for a program that has no card. The program is looked up first,
/// as it is what is in front of the terminal now; the agent's own word is for a program that is not its name (`node`, `bun`, a script).
/// The window (`Workspace::interrupt_pane`) and the session server (`Server::interrupt`, the road of `cursio agent stop`) both ask here,
/// so that a Stop from the Board and a Stop from a Manager's tool press the same keys.
pub fn terminal_stop_of(process: Option<&str>, agent: Option<&str>) -> TerminalStop {
    process
        .and_then(|program| program.split_whitespace().next())
        .and_then(by_binary)
        .or_else(|| agent.and_then(by_key))
        .map_or(TerminalStop::ONE, |vendor| vendor.spec().terminal_stop())
}

/// Looks up a vendor by its key, TUI binary, display name, chip label, or known alias (case-insensitive, ignoring a trailing `" (ACP)"`).
pub fn by_key(word: &str) -> Option<VendorId> {
    let trimmed = word.trim();
    if trimmed.is_empty() {
        return None;
    }
    let stripped = trimmed
        .strip_suffix(" (ACP)")
        .or_else(|| trimmed.strip_suffix(" (acp)"))
        .unwrap_or(trimmed)
        .trim();
    if stripped.is_empty() {
        return None;
    }
    for &vendor in all() {
        let spec = vendor.spec();
        if stripped.eq_ignore_ascii_case(spec.key)
            || stripped.eq_ignore_ascii_case(spec.tui_binary)
            || stripped.eq_ignore_ascii_case(spec.display_name)
            || stripped.eq_ignore_ascii_case(spec.chip_label)
            || spec.aliases.iter().any(|alias| stripped.eq_ignore_ascii_case(alias))
        {
            return Some(vendor);
        }
    }
    None
}

/// A program's file name without the extension that makes a file a program on Windows (`.exe`, `.cmd`, `.bat`, `.ps1`, in any case), so that
/// `claude.exe` and `codex.CMD` are called `claude` and `codex`. Only for comparing a name with the names that agents go by, and only these
/// four: `claude.py` is no program of an agent's, and a name that is no more than an extension has nothing left to compare. The adapters and the
/// environment of an agent take their programs by the same rule (`npx.cmd`, `codex-acp.cmd`, `opencode.cmd`: what npm makes on Windows, build228 t6).
pub fn without_program_extension(name: &str) -> &str {
    for extension in [".exe", ".cmd", ".bat", ".ps1"] {
        let Some(stem) = name.len().checked_sub(extension.len()).filter(|&at| at > 0 && name.is_char_boundary(at)) else {
            continue;
        };
        if name[stem..].eq_ignore_ascii_case(extension) {
            return &name[..stem];
        }
    }
    name
}

/// What follows `prefix` at the start of the name of a folder, the folder that an agent made for a project (Claude Code's `C--Users-me-app`, omp's and Pi's
/// `--C--Users-me-app--`): the name is made of the place's own letters, and on Windows a letter in the one case is the same in the other, of any alphabet and not of ASCII alone (a folder
/// called `Проект` is the folder `проект`, as `os_fs::same_place` has it). The drive letter of a place is the one the terminal that the agent ran in gave it (`c:` or `C:`), and the
/// disk keeps the folder under the case it was first made with; on a Unix the names are as they are, and this is `strip_prefix`. None where the name does not begin so.
pub fn after_name<'a>(name: &'a str, prefix: &str) -> Option<&'a str> {
    if !cfg!(windows) {
        return name.strip_prefix(prefix);
    }
    let mut rest = name.char_indices();
    for wanted in prefix.chars() {
        let (_, found) = rest.next()?;
        if found != wanted && !found.to_lowercase().eq(wanted.to_lowercase()) {
            return None;
        }
    }
    Some(rest.next().map_or("", |(at, _)| &name[at..]))
}

/// Looks up a vendor by an executable name or path (`"claude"`, `"/usr/local/bin/claude-agent-acp"`, `"cursor-agent"`, `"codex.cmd"`, …).
pub fn by_binary(bin: &str) -> Option<VendorId> {
    let trimmed = bin.trim().trim_matches(|c| c == '"' || c == '\'').trim();
    if trimmed.is_empty() {
        return None;
    }
    let base = Path::new(trimmed)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(trimmed);
    let base = without_program_extension(base);
    // A package that an `npx` line runs carries its version (`claude-agent-acp@0.99.0`, `pi-acp@0.0.35`, fix153 t1): the program is the name before it.
    let base = npm_spec::split(base).0;
    for &vendor in all() {
        let spec = vendor.spec();
        if spec.binaries.iter().any(|b| base.eq_ignore_ascii_case(b)) {
            return Some(vendor);
        }
    }
    None
}

/// The program of the agent whose launcher runs `code`, a program that was given to an interpreter on its command line (`python3 -c CODE`) and so has no name of its own: the card that
/// names a word of it (`inline_launcher_words`) says whose it is, and the name is the one that a person types (`VendorSpec::tui_binary`). None for any other code.
pub fn named_by_inline_code(code: &str) -> Option<&'static str> {
    all().iter().map(|vendor| vendor.spec()).find(|spec| spec.acp_quirks.inline_launcher_words().iter().any(|word| code.contains(word))).map(|spec| spec.tui_binary)
}

/// The vendor whose mark is the picture at `path` (`VendorSpec::logo`): a tile that is handed a logo asks the card of the agent it is the
/// logo of how that agent's mark is coloured.
pub fn by_logo(path: &str) -> Option<VendorId> {
    all().iter().copied().find(|vendor| vendor.spec().logo == path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::Product;
    use std::collections::HashSet;

    #[test]
    fn every_vendor_has_a_spec_and_keys_and_binaries_are_unique() {
        // Mended to the new fact (the card of Droid): ten cards, the test said nine.
        // Mended to the new fact: Hermes Agent is the eleventh card.
        // Mended to the new fact: Antigravity is the twelfth card.
        // Mended to the new fact (the card of Devin CLI): the thirteenth card, and the line says how many there are now.
        assert_eq!(all().len(), 13);
        let mut keys = HashSet::new();
        let mut tui_binaries = HashSet::new();
        let mut display_names = HashSet::new();
        let mut binaries = HashSet::new();

        for &vendor in all() {
            let spec = vendor.spec();
            assert_eq!(spec.id, vendor);
            assert!(!spec.key.is_empty(), "{vendor:?}");
            assert!(!spec.display_name.is_empty(), "{vendor:?}");
            assert!(!spec.chip_label.is_empty(), "{vendor:?}");
            assert!(!spec.tui_binary.is_empty(), "{vendor:?}");
            assert!(!spec.binaries.is_empty(), "{vendor:?}");
            assert!(!spec.default_home_rel.is_empty(), "{vendor:?}");
            assert!(!spec.logo.is_empty(), "{vendor:?}");
            assert!(
                spec.binaries.contains(&spec.tui_binary),
                "{vendor:?} binaries {:?} must include tui_binary {:?}",
                spec.binaries,
                spec.tui_binary
            );

            assert!(keys.insert(spec.key), "duplicate vendor key: {}", spec.key);
            assert!(
                tui_binaries.insert(spec.tui_binary),
                "duplicate vendor tui_binary: {}",
                spec.tui_binary
            );
            assert!(
                display_names.insert(spec.display_name),
                "duplicate vendor display_name: {}",
                spec.display_name
            );

            assert_eq!(by_key(spec.key), Some(vendor));
            assert_eq!(by_key(spec.tui_binary), Some(vendor));
            assert_eq!(by_key(spec.display_name), Some(vendor));
            assert_eq!(by_key(spec.chip_label), Some(vendor));
            assert_eq!(by_key(&format!("{} (ACP)", spec.display_name)), Some(vendor));
            for &alias in spec.aliases {
                assert_eq!(by_key(alias), Some(vendor), "alias {alias} for {vendor:?}");
            }

            for &bin in spec.binaries {
                assert!(
                    binaries.insert(bin),
                    "binary {bin:?} claimed by more than one vendor"
                );
                assert_eq!(by_binary(bin), Some(vendor));
                assert_eq!(by_binary(&format!("/usr/local/bin/{bin}")), Some(vendor));
                assert_eq!(by_binary(&format!("\"/opt/agents/{bin}\"")), Some(vendor));
            }
        }

        assert_eq!(by_key(""), None);
        assert_eq!(by_key("   "), None);
        assert_eq!(by_key("unknown-vendor"), None);
        assert_eq!(by_binary(""), None);
        assert_eq!(by_binary("unknown-bin"), None);
    }

    #[test]
    fn an_agent_that_is_a_program_of_windows_is_the_agent_in_any_case_of_its_extension() {
        for &vendor in all() {
            for &bin in vendor.spec().binaries {
                for extension in ["exe", "cmd", "bat", "ps1", "EXE", "Cmd", "pS1"] {
                    assert_eq!(by_binary(&format!("{bin}.{extension}")), Some(vendor), "{bin}.{extension}");
                    assert_eq!(by_binary(&format!("C:/Users/me/AppData/Roaming/npm/{bin}.{extension}")), Some(vendor), "{bin}.{extension} in a folder");
                    assert_eq!(by_binary(&format!("\"C:/Program Files/agents/{bin}.{extension}\"")), Some(vendor), "{bin}.{extension} in quotes");
                }
                // Only the extension of a program is taken off, and only to compare: any other is part of a name that is no agent's.
                for other in ["py", "txt", "sh", "dll", "exe.bak", "exe.exe.txt"] {
                    assert_eq!(by_binary(&format!("{bin}.{other}")), None, "{bin}.{other}");
                }
            }
        }
        // A name that is only an extension has no name left to be an agent's.
        for nothing in [".exe", ".CMD", "exe", "cmd.bat", "bat.ps1"] {
            assert_eq!(by_binary(nothing), None, "{nothing}");
        }
    }

    #[test]
    fn welcome_order_and_settings_agents_page_order_are_preserved() {
        let welcome_order: Vec<VendorId> = crate::welcome::Agent::all()
            .iter()
            .copied()
            .map(VendorId::from)
            .collect();
        assert_eq!(
            welcome_order,
            vec![
                VendorId::Claude,
                VendorId::Codex,
                VendorId::Gemini,
                VendorId::Cursor,
                VendorId::Grok,
                VendorId::Pi,
                VendorId::OpenCode,
                VendorId::Omp,
                VendorId::Dsh,
                // Mended to the new fact (the card of Droid): a card that no list names comes last.
                VendorId::Droid,
                // Mended to the new fact: a card that no list names comes after the ones that are named (Hermes Agent).
                VendorId::Hermes,
                VendorId::Antigravity,
                VendorId::Devin,
            ]
        );
        let welcome_words: Vec<&str> = crate::welcome::Agent::all()
            .iter()
            .copied()
            .map(crate::welcome::Agent::word)
            .collect();
        assert_eq!(
            welcome_words,
            vec!["claude", "codex", "gemini", "cursor-agent", "grok", "pi", "opencode", "omp", "dsh", "droid", "hermes", "agy", "devin"]
        );

        let vendor_order: Vec<&str> = all().iter().map(|v| v.spec().display_name).collect();
        assert_eq!(
            vendor_order,
            vec![
                "Claude Code",
                "Codex",
                "omp",
                "pi",
                "Cursor Agent",
                "OpenCode",
                "Gemini CLI",
                // Mended to the new fact: the card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`).
                "Grok Build",
                "dsh",
                "Droid",
                "Hermes Agent",
                "Antigravity",
                "Devin",
            ]
        );

        let settings_both_ways_vendors: Vec<&str> = crate::agents::both_ways()
            .into_iter()
            .filter(|name| by_key(name).is_some())
            .collect();
        assert_eq!(
            settings_both_ways_vendors,
            vec![
                "Claude Code",
                "Codex",
                "omp",
                "pi",
                "OpenCode",
                "dsh",
                "Gemini CLI",
                "Cursor Agent",
                "Devin",
                // Mended to the new fact: the card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`).
                "Grok Build",
                // Mended to the new fact (the four cards after the nine): this list is in the order of the ROWS of `agents.rs`, not of the registry. Devin, Droid and Antigravity stand
                // where their rows stood before they were cards (Devin before Grok, Droid after Amp, Antigravity after Kode); Hermes Agent had no row and stands after Grok.
                "Hermes Agent",
                "Droid",
                "Antigravity",
            ]
        );
    }

    #[test]
    fn enum_bridges_and_delegated_lookups_agree_across_modules() {
        for &product in Product::all() {
            let vendor = VendorId::from(product);
            assert_eq!(Product::try_from(vendor), Ok(product));
            assert_eq!(product.name(), vendor.spec().display_name);
            assert_eq!(product.key(), vendor.spec().tui_binary);
            assert_eq!(product.binary(), vendor.spec().tui_binary);
            assert_eq!(product.keeps_files(), vendor.spec().keeps_local_session_files);
            assert_eq!(
                product.adapter(),
                Some((
                    vendor.spec().display_name,
                    vendor.spec().default_acp_command.expect("adapter command")
                ))
            );
            assert_eq!(crate::accounts::product_slug(product), vendor.spec().key);
            assert_eq!(crate::accounts::env_var(product), vendor.spec().config_env_var);
            assert_eq!(crate::accounts::product_named(vendor.spec().key), Some(product));
            assert_eq!(crate::accounts::product_named(vendor.spec().tui_binary), Some(product));
            assert_eq!(crate::accounts::product_named(vendor.spec().display_name), Some(product));
            for &bin in vendor.spec().binaries {
                assert_eq!(crate::accounts::product_named(bin), Some(product));
            }
        }

        for &agent in crate::welcome::Agent::all() {
            let vendor = VendorId::from(agent);
            assert_eq!(crate::welcome::Agent::from(vendor), agent);
            assert_eq!(agent.word(), vendor.spec().tui_binary);
            assert_eq!(agent.title(), vendor.spec().display_name);
        }

        for &agent in crate::mcp_setup::Agent::all() {
            let vendor = VendorId::from(agent);
            assert_eq!(crate::mcp_setup::Agent::try_from(vendor), Ok(agent));
            assert_eq!(agent.word(), vendor.spec().tui_binary);
            assert_eq!(agent.title(), vendor.spec().display_name);
        }

        for &agent in crate::library::Agent::all() {
            let vendor = VendorId::from(agent);
            assert_eq!(crate::library::Agent::try_from(vendor), Ok(agent));
            assert_eq!(agent.word(), vendor.spec().key);
            assert_eq!(agent.title(), vendor.spec().display_name);
        }

        assert_eq!(
            crate::handoff::terminal_with_prompt(Product::Claude, "claude", "fix it"),
            "claude 'fix it'"
        );
        assert_eq!(
            crate::handoff::terminal_with_prompt(Product::OpenCode, "opencode", "fix it"),
            "opencode --prompt 'fix it'"
        );
    }

    #[test]
    fn mcp_and_library_specs_round_trip_per_shape_and_per_agent_in_throwaway_home() {
        use crate::library::{Agent as LibAgent, Folders, Library, Server};
        use serde_json::{Value, json};

        // A vendor without MCP support has no shape or config path. Mended to the new fact (b3781): Grok has them now (`grok_mcp_group_tests.rs` holds its card), so dsh is the one that has none.
        let dsh = VendorId::Dsh.spec();
        assert_eq!(dsh.mcp_shape, None, "dsh");
        assert_eq!(dsh.mcp_config_rel, None, "dsh");
        // dsh reads `~/.dsh/skills` (its own docs; `p3_11_dsh_skills`, this pin said none for both it and Grok, which has no folder of skills that Cursio knows).
        assert_eq!(dsh.skills_subdir, Some("skills"), "dsh");
        assert!(dsh.can_take_session_start_hint, "dsh");
        assert!(dsh.prompt_folders.is_empty(), "dsh");

        let temp = std::env::temp_dir().join(format!("cursio-vendors-mcp-lib-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        std::fs::create_dir_all(&temp).unwrap();
        let home = crate::os_fs::canonical(&temp).unwrap();

        // Seed each agent's folder and a native MCP config file that the agent itself would have written.
        for &agent in LibAgent::all() {
            std::fs::create_dir_all(agent.spec().default_home_in(&home)).unwrap();
        }
        std::fs::write(
            home.join(".claude.json"),
            r#"{"numStartups":2,"mcpServers":{"native-claude":{"type":"stdio","command":"claude-srv","args":["--v"]}}}"#,
        )
        .unwrap();
        std::fs::write(
            home.join(".codex/config.toml"),
            "model = \"o3\"\n\n[mcp_servers.native-codex]\ncommand = \"codex-srv\"\nargs = [\"--c\"]\n",
        )
        .unwrap();
        std::fs::write(
            home.join(".cursor/mcp.json"),
            r#"{"mcpServers":{"native-cursor":{"command":"cursor-srv","args":["--u"]}}}"#,
        )
        .unwrap();
        std::fs::write(
            home.join(".gemini/settings.json"),
            r#"{"theme":"Default","mcpServers":{"native-gemini":{"command":"gemini-srv","args":["--g"]}}}"#,
        )
        .unwrap();
        std::fs::write(
            home.join(".config/opencode/opencode.json"),
            r#"{"$schema":"https://opencode.ai/config.json","mcp":{"native-opencode":{"type":"local","command":["oc-srv","--o"],"enabled":true}}}"#,
        )
        .unwrap();
        std::fs::write(
            home.join(".omp/agent/mcp.json"),
            r#"{"mcpServers":{"native-omp":{"type":"stdio","command":"omp-srv","args":["--m"]}}}"#,
        )
        .unwrap();
        std::fs::write(
            home.join(".pi/agent/mcp.json"),
            r#"{"mcpServers":{"native-pi":{"command":"pi-srv","args":["--p"]}}}"#,
        )
        .unwrap();

        let folders = Folders::under(&home);
        let library = Library::at(home.join("library"));
        let mut stdio = Server::stdio("lib-stdio", "npx", &["-y", "srv-pkg"]);
        stdio.env.insert("API_TOKEN".into(), "tok-1".into());
        library.add_server(stdio, false).unwrap();
        let mut remote = Server::remote("lib-http", "https://mcp.example.com/v1");
        remote.headers.insert("Authorization".into(), "Bearer b-1".into());
        library.add_server(remote, false).unwrap();

        for (agent, expected_native, expected_shape) in [
            (LibAgent::Claude, "native-claude", McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
            (LibAgent::Codex, "native-codex", McpConfigShape::CodexToml),
            (LibAgent::Cursor, "native-cursor", McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
            (LibAgent::Gemini, "native-gemini", McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
            (LibAgent::OpenCode, "native-opencode", McpConfigShape::OpenCodeMcp),
            (LibAgent::Omp, "native-omp", McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
            (LibAgent::Pi, "native-pi", McpConfigShape::StandardMcpServers { top_key: "mcpServers" }),
        ] {
            assert_eq!(agent.spec().mcp_shape, Some(expected_shape), "{agent:?}");
            assert_eq!(crate::library_mcp::list_key(agent), expected_shape.top_key(), "{agent:?}");

            // 1. Read the native config via library_import::scan.
            let offer = crate::library_import::scan(agent, &folders, &library);
            assert_eq!(
                offer.servers.iter().map(|s| s.server.name.as_str()).collect::<Vec<_>>(),
                vec![expected_native],
                "import scan for {agent:?}"
            );

            // 2. Write both library servers into the agent's config and verify the resulting file & entries.
            let names = vec!["lib-stdio".to_string(), "lib-http".to_string()];
            let plan = crate::library_mcp::servers_plan(&library, &folders, agent, &names, false).unwrap();
            assert!(plan.changes(), "plan must change for {agent:?}");
            let lines = crate::library_mcp::apply(&library, &plan);
            assert!(lines.iter().all(|l| !l.bad), "apply failed for {agent:?}: {lines:?}");

            let mcp_path = folders.mcp_file(agent);
            let raw = std::fs::read_to_string(&mcp_path).unwrap();
            let entries: std::collections::BTreeMap<String, Value> =
                crate::library_mcp::read_entries(agent, Some(&raw)).unwrap().into_iter().collect();
            assert!(entries.contains_key(expected_native), "{agent:?} lost native entry");
            assert_eq!(
                entries.get("lib-stdio"),
                Some(&crate::library_mcp::entry_for(agent, &library.server("lib-stdio").unwrap())),
                "{agent:?} stdio entry mismatch"
            );
            assert_eq!(
                entries.get("lib-http"),
                Some(&crate::library_mcp::entry_for(agent, &library.server("lib-http").unwrap())),
                "{agent:?} remote entry mismatch"
            );

            match expected_shape {
                McpConfigShape::CodexToml => {
                    assert!(raw.starts_with("model = \"o3\"\n\n[mcp_servers.native-codex]\n"));
                    assert!(raw.contains("[mcp_servers.lib-stdio]\n"));
                    assert!(raw.contains("[mcp_servers.lib-http]\n"));
                    assert!(raw.contains("http_headers = { Authorization = \"Bearer b-1\" }"));
                }
                McpConfigShape::YamlMcpServers => unreachable!("a card that the library gives servers to has a file of JSON or TOML: {agent:?}"),
                McpConfigShape::OpenCodeMcp => {
                    let parsed: Value = serde_json::from_str(&raw).unwrap();
                    assert_eq!(
                        parsed["mcp"]["lib-stdio"],
                        json!({"type":"local","command":["npx","-y","srv-pkg"],"enabled":true,"environment":{"API_TOKEN":"tok-1"}})
                    );
                    assert_eq!(
                        parsed["mcp"]["lib-http"],
                        json!({"type":"remote","url":"https://mcp.example.com/v1","enabled":true,"headers":{"Authorization":"Bearer b-1"}})
                    );
                }
                McpConfigShape::StandardMcpServers { top_key } => {
                    let parsed: Value = serde_json::from_str(&raw).unwrap();
                    let url_key = agent.spec().mcp_remote_url_key;
                    assert_eq!(parsed[top_key]["lib-http"][url_key], json!("https://mcp.example.com/v1"));
                    if agent.spec().mcp_entry_has_type {
                        assert_eq!(parsed[top_key]["lib-stdio"]["type"], json!("stdio"));
                        assert_eq!(parsed[top_key]["lib-http"]["type"], json!("http"));
                    } else {
                        assert!(parsed[top_key]["lib-stdio"].get("type").is_none());
                        assert!(parsed[top_key]["lib-http"].get("type").is_none());
                    }
                }
            }
        }

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn hooks_install_in_temp_home_matches_captured_pre_change_output_for_every_agent() {
        assert!(VendorId::Omp.spec().hooks.is_none());

        let temp = std::env::temp_dir().join(format!("cursio-vendors-hooks-install-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&temp);
        std::fs::create_dir_all(&temp).unwrap();
        let home = crate::os_fs::canonical(&temp).unwrap();

        for &vendor in &[
            VendorId::Claude,
            VendorId::Codex,
            VendorId::Gemini,
            VendorId::Cursor,
            VendorId::Grok,
            VendorId::Dsh,
            VendorId::Pi,
            VendorId::OpenCode,
        ] {
            let hooks = vendor.spec().hooks.unwrap_or_else(|| panic!("{vendor:?} must have hooks"));
            let agent_dir = match vendor {
                VendorId::Pi => home.join(".pi/agent"),
                VendorId::OpenCode => home.join(".config/opencode"),
                _ => home.join(format!(".{}", vendor.spec().key)),
            };
            assert_eq!(
                hooks.is_installed_in(&agent_dir).0,
                crate::install::Hooked::NotHere,
                "{vendor:?} before folder exists"
            );
            let (notes, err) = hooks.install_or_remove_in(&agent_dir, "install", false, true);
            assert!(err.is_none(), "install {vendor:?}: {err:?}");
            assert!(!notes.is_empty(), "{vendor:?} install notes");
            assert_eq!(
                hooks.is_installed_in(&agent_dir).0,
                crate::install::Hooked::Yes,
                "{vendor:?} after install"
            );
        }

        // Exact file contents captured from the pre-change code before moving anything into src/vendors/*.
        let run_claude = crate::hooks::run_for("claude");
        let expected_claude = format!(
            "{{\n  \"hooks\": {{\n    \"UserPromptSubmit\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\"\n          }}\n        ]\n      }}\n    ],\n    \"PostToolUse\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\"\n          }}\n        ]\n      }}\n    ],\n    \"PermissionRequest\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\"\n          }}\n        ]\n      }}\n    ],\n    \"Notification\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\"\n          }}\n        ]\n      }}\n    ],\n    \"Stop\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\"\n          }}\n        ]\n      }}\n    ],\n    \"SessionEnd\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\"\n          }}\n        ]\n      }}\n    ],\n    \"SubagentStart\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\"\n          }}\n        ]\n      }}\n    ],\n    \"SubagentStop\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\"\n          }}\n        ]\n      }}\n    ],\n    \"SessionStart\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\"\n          }}\n        ]\n      }}\n    ],\n    \"PreCompact\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\"\n          }}\n        ]\n      }}\n    ]\n  }}\n}}\n",
            cmd = run_claude.replace('\\', "\\\\").replace('"', "\\\"")
        );
        assert_eq!(
            std::fs::read_to_string(home.join(".claude/settings.json")).unwrap(),
            expected_claude
        );

        let run_codex = crate::hooks::run_for("codex");
        let expected_codex_json = format!(
            "{{\n  \"hooks\": {{\n    \"SessionStart\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 3\n          }}\n        ]\n      }}\n    ],\n    \"UserPromptSubmit\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 3\n          }}\n        ]\n      }}\n    ],\n    \"PermissionRequest\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 3\n          }}\n        ]\n      }}\n    ],\n    \"PostToolUse\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 3\n          }}\n        ]\n      }}\n    ],\n    \"Stop\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 3\n          }}\n        ]\n      }}\n    ],\n    \"Interrupt\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 3\n          }}\n        ]\n      }}\n    ],\n    \"SessionEnd\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 3\n          }}\n        ]\n      }}\n    ]\n  }}\n}}\n",
            cmd = run_codex.replace('\\', "\\\\").replace('"', "\\\"")
        );
        assert_eq!(
            std::fs::read_to_string(home.join(".codex/hooks.json")).unwrap(),
            expected_codex_json
        );
        let codex_toml = std::fs::read_to_string(home.join(".codex/config.toml")).unwrap();
        for event in [
            "session_start",
            "user_prompt_submit",
            "permission_request",
            "post_tool_use",
            "stop",
            "interrupt",
            "session_end",
        ] {
            // The key is a TOML string, so the `\` between the folders of a Windows path is written `\\` there, as the hook's `cmd` is above.
            let key = format!(
                "[hooks.state.\"{}:{event}:0:0\"]\ntrusted_hash = \"sha256:",
                home.join(".codex").join("hooks.json").display().to_string().replace('\\', "\\\\")
            );
            assert!(codex_toml.contains(&key), "missing {key} in {codex_toml}");
        }

        let run_gemini = crate::hooks::run_for("gemini");
        let expected_gemini = format!(
            "{{\n  \"hooks\": {{\n    \"SessionStart\": [\n      {{\n        \"matcher\": \"*\",\n        \"hooks\": [\n          {{\n            \"name\": \"cursio\",\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 5000\n          }}\n        ]\n      }}\n    ],\n    \"BeforeAgent\": [\n      {{\n        \"matcher\": \"*\",\n        \"hooks\": [\n          {{\n            \"name\": \"cursio\",\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 5000\n          }}\n        ]\n      }}\n    ],\n    \"AfterTool\": [\n      {{\n        \"matcher\": \"*\",\n        \"hooks\": [\n          {{\n            \"name\": \"cursio\",\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 5000\n          }}\n        ]\n      }}\n    ],\n    \"Notification\": [\n      {{\n        \"matcher\": \"*\",\n        \"hooks\": [\n          {{\n            \"name\": \"cursio\",\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 5000\n          }}\n        ]\n      }}\n    ],\n    \"AfterAgent\": [\n      {{\n        \"matcher\": \"*\",\n        \"hooks\": [\n          {{\n            \"name\": \"cursio\",\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 5000\n          }}\n        ]\n      }}\n    ],\n    \"SessionEnd\": [\n      {{\n        \"matcher\": \"*\",\n        \"hooks\": [\n          {{\n            \"name\": \"cursio\",\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 5000\n          }}\n        ]\n      }}\n    ]\n  }}\n}}\n",
            cmd = run_gemini.replace('\\', "\\\\").replace('"', "\\\"")
        );
        assert_eq!(
            std::fs::read_to_string(home.join(".gemini/settings.json")).unwrap(),
            expected_gemini
        );

        let run_cursor = crate::hooks::run_for("cursor");
        let expected_cursor = format!(
            "{{\n  \"version\": 1,\n  \"hooks\": {{\n    \"sessionStart\": [\n      {{\n        \"command\": \"{cmd}\",\n        \"timeout\": 5\n      }}\n    ],\n    \"beforeSubmitPrompt\": [\n      {{\n        \"command\": \"{cmd}\",\n        \"timeout\": 5\n      }}\n    ],\n    \"postToolUse\": [\n      {{\n        \"command\": \"{cmd}\",\n        \"timeout\": 5\n      }}\n    ],\n    \"afterShellExecution\": [\n      {{\n        \"command\": \"{cmd}\",\n        \"timeout\": 5\n      }}\n    ],\n    \"afterFileEdit\": [\n      {{\n        \"command\": \"{cmd}\",\n        \"timeout\": 5\n      }}\n    ],\n    \"subagentStart\": [\n      {{\n        \"command\": \"{cmd}\",\n        \"timeout\": 5\n      }}\n    ],\n    \"subagentStop\": [\n      {{\n        \"command\": \"{cmd}\",\n        \"timeout\": 5\n      }}\n    ],\n    \"stop\": [\n      {{\n        \"command\": \"{cmd}\",\n        \"timeout\": 5\n      }}\n    ],\n    \"sessionEnd\": [\n      {{\n        \"command\": \"{cmd}\",\n        \"timeout\": 5\n      }}\n    ],\n    \"postToolUseFailure\": [\n      {{\n        \"command\": \"{cmd}\",\n        \"timeout\": 5\n      }}\n    ],\n    \"preCompact\": [\n      {{\n        \"command\": \"{cmd}\",\n        \"timeout\": 5\n      }}\n    ]\n  }}\n}}\n",
            cmd = run_cursor.replace('\\', "\\\\").replace('"', "\\\"")
        );
        assert_eq!(
            std::fs::read_to_string(home.join(".cursor/hooks.json")).unwrap(),
            expected_cursor
        );

        let run_grok = crate::hooks::run_for("grok");
        let expected_grok = format!(
            "{{\n  \"hooks\": {{\n    \"SessionStart\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 5\n          }}\n        ]\n      }}\n    ],\n    \"UserPromptSubmit\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 5\n          }}\n        ]\n      }}\n    ],\n    \"PostToolUse\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 5\n          }}\n        ]\n      }}\n    ],\n    \"Notification\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 5\n          }}\n        ]\n      }}\n    ],\n    \"Stop\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 5\n          }}\n        ]\n      }}\n    ],\n    \"StopFailure\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 5\n          }}\n        ]\n      }}\n    ],\n    \"StopCancelled\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 5\n          }}\n        ]\n      }}\n    ],\n    \"SubagentStart\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 5\n          }}\n        ]\n      }}\n    ],\n    \"SubagentStop\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 5\n          }}\n        ]\n      }}\n    ],\n    \"SessionEnd\": [\n      {{\n        \"hooks\": [\n          {{\n            \"type\": \"command\",\n            \"command\": \"{cmd}\",\n            \"timeout\": 5\n          }}\n        ]\n      }}\n    ]\n  }}\n}}\n",
            cmd = run_grok.replace('\\', "\\\\").replace('"', "\\\"")
        );
        assert_eq!(
            std::fs::read_to_string(home.join(".grok/hooks/cursio.json")).unwrap(),
            expected_grok
        );

        assert_eq!(
            std::fs::read_to_string(home.join(".dsh/cordis.patch.yml")).unwrap(),
            "# cursio-dsh begin: what tells Cursio how dsh is; `cursio hooks uninstall dsh` takes this block out\n- insert:\n    - id: cursio-status\n      name: ./cursio-status.mjs\n# cursio-dsh end\n"
        );
        assert_eq!(
            std::fs::read_to_string(home.join(".dsh/cursio-status.mjs")).unwrap(),
            include_str!("../../../extensions/dsh.mjs")
        );
        assert_eq!(
            std::fs::read_to_string(home.join(".pi/agent/extensions/cursio.ts")).unwrap(),
            include_str!("../../../extensions/pi.ts")
        );
        assert_eq!(
            std::fs::read_to_string(home.join(".config/opencode/plugins/cursio.js")).unwrap(),
            include_str!("../../../extensions/opencode.js")
        );

        // And uninstalling removes all of them cleanly.
        for &vendor in &[
            VendorId::Claude,
            VendorId::Codex,
            VendorId::Gemini,
            VendorId::Cursor,
            VendorId::Grok,
            VendorId::Dsh,
            VendorId::Pi,
            VendorId::OpenCode,
        ] {
            let hooks = vendor.spec().hooks.unwrap();
            let agent_dir = match vendor {
                VendorId::Pi => home.join(".pi/agent"),
                VendorId::OpenCode => home.join(".config/opencode"),
                _ => home.join(format!(".{}", vendor.spec().key)),
            };
            let (_, err) = hooks.install_or_remove_in(&agent_dir, "uninstall", false, true);
            assert!(err.is_none(), "uninstall {vendor:?}: {err:?}");
            assert_eq!(
                hooks.is_installed_in(&agent_dir).0,
                crate::install::Hooked::No,
                "{vendor:?} after uninstall"
            );
        }

        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn vendor_session_stores_match_keeps_local_session_files_and_homes() {
        let homes = crate::sessions::Homes {
            claude: std::path::PathBuf::from("/tmp/h-claude"),
            codex: std::path::PathBuf::from("/tmp/h-codex"),
            omp: std::path::PathBuf::from("/tmp/h-omp"),
            pi: std::path::PathBuf::from("/tmp/h-pi"),
        };
        for vendor in VendorId::ALL {
            let spec = vendor.spec();
            assert_eq!(
                spec.sessions.is_some(),
                spec.keeps_local_session_files,
                "{vendor:?} sessions store presence must match keeps_local_session_files"
            );
            if let Some(store) = spec.sessions {
                let home = store.home_in(&homes);
                let expected_sub = match vendor {
                    VendorId::Claude => home.join("projects"),
                    VendorId::Codex | VendorId::Omp | VendorId::Pi => home.join("sessions"),
                    _ => unreachable!(),
                };
                assert_eq!(store.profile_sessions_dir(home), expected_sub, "{vendor:?}");
                let (usage, models, recap) = store.new_fold().done();
                assert!(usage.is_none() || usage.unwrap().total() == 0, "{vendor:?}");
                assert!(models.is_empty(), "{vendor:?}");
                assert!(recap.is_none(), "{vendor:?}");
            }
            // Mended to the new fact (the door of Droid between its Thread and its own screen): Droid says what it has when it is asked, so its card has `asked_sessions`
            // beside Cursor Agent, OpenCode, Gemini CLI and dsh. The pin named four.
            // Mended to the new fact (the door of Devin): Devin says what it has when it is asked, and its card has `asked_sessions` too.
            // Mended to the new fact (the door of Grok): so does Grok.
            // Mended to the new fact (the door of Antigravity): and so does Antigravity.
            // Mended to the new fact (the door of Hermes Agent): and so does Hermes Agent, whose `initialize` has `list` in `sessionCapabilities`.
            assert_eq!(
                spec.asked_sessions.is_some(),
                matches!(
                    vendor,
                    VendorId::Cursor
                        | VendorId::OpenCode
                        | VendorId::Gemini
                        | VendorId::Dsh
                        | VendorId::Droid
                        | VendorId::Devin
                        | VendorId::Grok
                        | VendorId::Antigravity
                        | VendorId::Hermes
                ),
                "{vendor:?} asked_sessions presence"
            );
        }
        for &product in Product::all() {
            let spec = product.spec();
            assert_ne!(
                spec.sessions.is_some(),
                spec.asked_sessions.is_some(),
                "{product:?} must have exactly one of sessions or asked_sessions"
            );
        }
    }

    #[test]
    fn acp_quirks_dispatch_identifies_owning_vendors_across_all_nine_specs() {
        // The name says nine and the loop reads every card, Droid's too: it overrides none of the three quirks looked at.
        for vendor in VendorId::ALL {
            let spec = vendor.spec();
            let has_cursor_rpc = spec
                .acp_quirks
                .handle_custom_rpc(
                    "cursor/ask_question",
                    Some(&serde_json::json!(1)),
                    &serde_json::json!({}),
                )
                .is_some();
            assert_eq!(has_cursor_rpc, spec.id == VendorId::Cursor, "{}", spec.key);

            let has_omp_mode_note = spec.acp_quirks.default_mode_note("Standard ACP headless mode").is_some();
            assert_eq!(has_omp_mode_note, spec.id == VendorId::Omp, "{}", spec.key);

            let has_pi_retry = spec
                .acp_quirks
                .should_retry_without_mcp_servers("pi-acp does not support mcpServers", None);
            assert_eq!(has_pi_retry, spec.id == VendorId::Pi, "{}", spec.key);
        }
        assert_eq!(acp_vendor(&["omp".into()], "agent", false).map(|s| s.id), Some(VendorId::Omp));
        assert_eq!(acp_vendor(&["custom".into()], "omp 1.0", false).map(|s| s.id), Some(VendorId::Omp));
        assert_eq!(acp_vendor(&["custom".into()], "agent", true).map(|s| s.id), Some(VendorId::Omp));
        assert_eq!(acp_vendor(&["cursor-agent".into(), "acp".into()], "agent", false).map(|s| s.id), Some(VendorId::Cursor));
    }

}
