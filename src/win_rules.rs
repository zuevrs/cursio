//! What the compiler cannot say about Windows. `release/windows/check.sh` counts what does not build there (the numbers in
//! `.github/windows-errors.txt`, which only go down); this module counts what builds and is then wrong without a word. Fourteen kinds of
//! place in the program (not in the tests), each a table of files, how many places, and a few words on what the place does:
//! - `HOME`: a read of the variable. A Mac has it for every program; Windows has `USERPROFILE`, and `HOME` only under Git Bash.
//! - `Command::new(`: a child program. From a program with no console of its own (a window on Windows) every child opens a console
//!   window unless it is started with `CREATE_NO_WINDOW`, and a program named `npx` is `npx.cmd` there.
//! - `"/tmp"`: a literal folder. Windows has no such folder; `std::env::temp_dir()` is the one answer on both.
//! - a name with a `/` in it given to `join(`, and the last name of a path cut at a `/` alone: a place has `\` between its names on
//!   Windows, so the text of one that is made or cut so has two kinds of separator, or none.
//! - `SHELL`: a read of the variable. Windows has none (Git Bash sets one) and no login shell to ask for a PATH.
//! - `.join(":")`: a list joined with a colon. A PATH is cut and joined with a semicolon on Windows, where a colon ends a drive.
//! - `fs::rename(`: a file or a folder put over another. Windows refuses it for a moment while another program holds the file, so
//!   Cursio's own places ask `os_fs::rename_over`, which tries again.
//! - `cfg(not(unix))`: the stand-in that a Windows is given for what a Unix does. It builds, and where it leaves out what the Unix side
//!   does it is wrong without a word (the store of the accounts had one that took no lock, and an update was lost): each place says in
//!   its row what it leaves out, or is mended with a Windows side of its own.
//! - a path compared with `Path::new("/")`. The root of a disk on Windows is `C:\`, which is not equal to it, so a folder that is the
//!   root of a disk and is told so by that comparison is let through (the saved list of projects and the open of a project each
//!   kept `C:\` for a project): ask `has_root() && parent().is_none()`.
//! - a Mac's key glyphs (the marks of Command, Option, Shift and Control) written in a string. A Windows window binds Ctrl and Alt keys
//!   and has no such marks, so the text of a command's keys asks the key map (`keymap::live::keys_or`, `tip_keys`), which says the Mac's
//!   words on a Mac and the window's own keys on a PC. This kind and the next three are read in the strings, which no other kind is: a run of
//!   the marks inside a string is one place, and the Mac's words that are given to those two calls (and to `chord_or`, for a key that is no
//!   command of the table) are not.
//! - the words of a Mac's file manager and bin (Finder, Reveal, Trash) written in a string. A Windows window says Explorer and the Recycle
//!   Bin, so a line that names them goes through `os_words::file_words`, and the line that is given to it is not a place.
//! - the words of a Mac's modifier keys (Cmd, Option, Command-, Command key) written in a string to a person. A Windows window says Ctrl
//!   and Alt, so a line that names them goes through `os_words::system_words` (or says the key with `alt_key`, `held_with`, `prompt_keys`
//!   or `example_chord`), and the line that is given to those is not a place; a string that is no words for a person (a setting of another
//!   program, named as that program names it) is a place that says so in its row.
//! - the words of a Mac's own computer and settings (this Mac, your Mac, System Settings, Terminal.app) written in a string to a person. A
//!   Windows window says this PC and Settings, so a sentence with no hole goes through `os_words::system_words`, and one that has a hole is
//!   written once for each system and given, on one line, to `os_words::by_system`; those lines are not places, and a string that is no
//!   words for a person, or that only a Mac reaches, is a place that says so in its row.
//!
//! A table only shrinks. A file that has MORE places than its row, or has a place and no row, fails the test and names the file and the
//! line, so that a new place is mended (the helpers of the Windows work, `docs/WINDOWS.md` says which) or, if it has to stay, given a
//! row that says why. A file that has FEWER than its row still passes, and the test says `lower the row` on the real stderr when its process
//! ends (not through the harness's capture, so a green run says it too, and not while the test runs: a note said then cuts the line
//! `test NAME ... ok` that a harness reads when it runs the test alone): the work that takes places away is the one that lowers the rows, and a
//! count that is lowered is what stops a place from coming back in the same file.
//!
//! How a file is read, because a grep cannot: a small lexer blanks out comments, strings and characters first (a brace in a raw
//! string at the start of a line, a quote in `'"'` or a `Command::new(` in a doc comment are not code), and an item behind a gate
//! that keeps it out of a Windows program is skipped by its own braces, wherever it stands (a test function in the middle of a
//! file, a test module that is followed by more program, a field that is only there for a test). The gates are `test`, `unix`,
//! `not(windows)` and a `target_os` or `target_family` that is not windows, alone or in an `all(..)`: a place that Windows does not
//! compile cannot be wrong there, and a table that has them could never reach the empty table that says the work is done. A file that is a test
//! (`words_test::is_test_file`) or that such a gate holds whole (`#[cfg(test)] mod kit;`, so `kit.rs` and what is under it) is not read.
//! A line can say two things, so places are counted, not lines. Cutting a file at its first `#[cfg(test)]` would lose the program
//! after it (`src/main.rs` has one at line 60), and cutting at the first test module would lose what follows it (`src/rail.rs` has
//! `letters` after one): a test reads every file of the program to see that the lexer ends in code and the braces balance.
//!
//! The tables, the reader and the tests are in `tests.rs`, a file with that name on purpose. The tests that read every file of `src/`
//! for a word, a call or a string (`program_table_tests`, `words_test`, `look_rules`, `accent_rules`) take a file by its name, and one with
//! `tests` in it is a test for all of them. This module is built for tests only, but they cannot know that, and its tables hold the very
//! text they look for (`Command::new(` is in them many times), so under another name they would count it as a program that starts programs.
//!
//! `mac_words_tests.rs` is a lint of another kind: not a count of places in the program, but a reading of three screens as Windows says them (the help text, the palette,
//! the rows of the Settings), each from the table it is made from and not from a picture. A row that names a Mac (Dock, menu bar, Finder, Spotlight, System Settings, macOS) is
//! a mistake unless a table there gives its reason, and those tables only shrink too. The words of the keys (Option, Command) are `MAC_KEYS`' above and are not read there.

mod tests;

// What a Windows window says of a Mac on the screens that are made from a table: the help, the palette, the rows of the Settings (`build208_win_words_and_dead_rows`, w6).
pub(crate) mod mac_words_tests;
