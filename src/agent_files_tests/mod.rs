//! Tests only (the night audit `night_agent_files_matrix`, 2026-10-29): the files of the person's own agents that Cursio writes into
//! (`settings.json`, `hooks.json`, `config.toml`, an extension, a patch file, a shell's rc, the list of an agent's tool servers) against
//! the states that such a file is found in. `states` makes each state by hand in a temporary home that is the test's own; the other
//! files run each writer against the states, and ask the same of every cell: no panic, a second `install` that changes nothing, the
//! way back that gives the file back, what is not Cursio's left where it was, a link that stays a link, a file that cannot be read
//! left alone with one line of words, an older entry told as older, nothing left beside the file, and the person's content never
//! printed. A cell that fails prints `MATRIX ... FAILED` with the asks that broke; a deviation that is known and decided (the report of
//! the audit says each, and where it waits for the owner) is a NOTE of the cell, `n-...` in its line
//! of the log (`Broken::note`): it never fails a cell, and only for the states that it is known for (`expected`), so that the same
//! deviation anywhere else is a fault, and a mend of one is a change to the line of its note and not a surprise.

// The attribute is redundant for the compiler (this whole folder is behind `#[cfg(test)]` in `main.rs`) and is what the lints that read the
// code of the crate (`outbound_tests::programs::sources`) look for to know that `states.rs` is a stand-in of tests and not a part of the program.
#[cfg(test)]
pub(crate) mod states;

mod codex_config_tests;
mod completions_rc_tests;
#[cfg(unix)]
mod completions_uninstall_tests;
mod concurrent_tests;
mod dry_run_tests;
mod dsh_patch_tests;
mod env_folders_tests;
mod exit_codes_tests;
mod extension_files_tests;
mod json_hooks_tests;
#[cfg(windows)]
mod junction_tests;
mod mcp_list_tests;
mod mcp_stand_in_tests;
#[cfg(windows)]
mod mcp_stand_in_windows_tests;
mod odd_places_tests;
#[cfg(target_os = "macos")]
mod removal_leaves_tests;
mod statusline_tests;
mod cursor_hooks_folder_tests;
mod two_agents_tests;
#[cfg(windows)]
mod panes_only_tests;
