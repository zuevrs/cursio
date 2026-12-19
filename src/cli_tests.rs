//! The tests of the command line that name what the root (`main.rs`) holds: `help`, `usage_of`, `verb_help`, `far_verb`, `windows_refusal` and the tables
//! behind them. The engine does not name the root, so these cannot be built with the engine alone and live beside it, one file for each topic; each
//! test keeps the name it had where it came from.

mod action_list_tests;
mod action_windows_tests;
mod hooks_tests;
mod plugin_teaching_tests;
mod server_words_tests;
mod windows_words_tests;
