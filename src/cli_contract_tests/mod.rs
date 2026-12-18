//! The command line against its own words (the audit `night_cli_contract`, 2026-10-28): each file holds what one finding of the audit's table
//! needs to stay true, by topic. A defect of the audit has its test here, which fails
//! without its mend; `shapes/` has one file for each command that says `--json`, which `shapes_tests` compares with what the command
//! builds, so that a later change of a key fails a test and says so.

mod argv_tests;
#[cfg(windows)]
mod argv_windows_tests;
mod closed_pipe_tests;
mod flags_tests;
mod help_tests;
mod hooks_help_tests;
mod keys_tests;
mod leaf_help_tests;
mod open_usage_tests;
mod os_error_tests;
mod own_leaf_help_tests;
mod piped_fragments_tests;
mod piped_text_tests;
mod server_words_tests;
mod windows_help_tests;
#[cfg(windows)]
mod windows_program_words_tests;
pub(crate) mod shapes_tests;
mod sessions_find_tests;
