//! Test utilities shared by the engine and desktop. This crate has no dependency on either.

pub mod agent_program;
pub mod alloc;
/// A program that says what it was started with, for the tests of how the words of a command become the line that Windows gives a program (a Windows only).
#[cfg(windows)]
pub mod argv_echo;
pub mod child_runs;
/// What happens to a program's file after a version was kept for it, as a table of cases that each reader of a kept version is tried against (a Unix only: the programs are shell scripts).
#[cfg(unix)]
pub mod file_changes;
pub mod mac_words;
pub mod os_lines;
pub mod picture_heads;
/// How many files and threads the program holds, for the tests that open and close a thing many times (the consoles of a pane on Windows, a thousand sessions of a window).
#[cfg(any(windows, unix))]
pub mod process_counts;
pub mod quiet_child;
#[cfg(unix)]
pub mod relative_way;
pub mod release_server;
pub mod rs_files;
pub mod shapes;
pub mod term;
