//! The keys of the window: which chord does what, and which key a person presses for it on the keyboard layout in use.
//!
//! `table` is the one table of commands and the chords they have by default; `bindings` makes the keymap's bindings from it and from what a person
//! changed (`config::KeysConfig`); `live` remembers what the keymap was made from, and says the keys of a command to the menus and the palette.
//! `edit` is what an edit of a command's keys is (hearing a press, a clash, a warning); `presets` are the keys of other terminals as data, and what
//! applying one would change. `chains` is a prefix and the key after it (tmux's way), as data and arithmetic, and `listen` is the one place that hears
//! presses for it, before the keymap does; `taps` is a modifier tapped twice (`double-cmd`), which `listen` hears the same way. `chord` is a chord as data (modifiers and key, read and written as GPUI writes them, drawn as a Mac draws them).
//! `layout` is what a keyboard layout types and the rule for the key that stands for a chord on it (`system` reads the layout in use from the
//! system). The window binds the result beside the chords themselves (`app/layout_keys.rs`), so a shortcut works on a French, German, Turkish,
//! Russian, Dvorak or Colemak keyboard as it does on a US one. What the terminal receives is `keys.rs` and is not here.
//! `modes` are the key modes of the file (`[[key_mode]]`, k2 of `build184`): sets of keys that are on for a while, which `listen` hears before all the rest.
//! `scripts` are the keys of the file that run a program of the person's own (`[[key_run]]`, k3 of `build184`), and `scripts_run` is the run.
//! `run_commands` are the keys of the file that run several commands one after another (`[[key_commands]]`, b3659): each is sent as its own key would send it.
//! `windows` is the table's twin for Windows: the chords each command has there, or the reason that it has none, and the bindings the window makes from them.
//! `reserved` is the list of the chords that macOS keeps for itself (b3550), which the Keyboard page says to a person who records one.
//! `commands` makes a row for every command of the palette that the table has none written for, so that each command can be given a key.
//! `conflict` says which other commands a key that is about to be given to a command meets, with the passes of `edit` that the whole file is told by.
//! `remap` is a key put on a command where the command is (the palette's `Set shortcut`, the Keyboard page): what the file keeps, what it kept before (the way back, Undo) and the words of the line that says it.

// Alt with a key that is a dead key on the layout in use is a chord, and the window runs it where the focus takes text (rule 8 of `windows.rs`).
pub mod alt_text;
pub mod bindings;
pub mod chains;
pub mod chord;
pub mod commands;
// The other commands that a key about to be given to a command meets: the Keyboard page asks it before a key is saved.
pub mod conflict;
pub mod edit;
// One press said in words, run by nobody: the palette's `Explain a shortcut`.
pub mod explain;
pub mod keys_apply;
pub mod layout;
pub mod listen;
pub mod live;
pub mod modes;
pub mod moved;
pub mod presets;
pub mod remap;
pub mod reserved;
pub mod run_commands;
pub mod scripts;
pub mod scripts_run;
pub mod send;
pub mod shipped;
pub mod system;
pub mod table;
pub mod taps;
pub mod typeahead_keys;
pub mod windows;
pub mod windows_keeps;

pub use windows::bindings;

#[cfg(test)]
pub(crate) mod layout_fixtures_tests;
#[cfg(test)]
mod layout_tests;
// The language that a layout speaks for, which `Automatic` dictation goes by.
#[cfg(test)]
mod typing_language_tests;
// The layouts of Windows (k3 of `build205`): what a key types there, and the twins of a chord on each.
#[cfg(test)]
pub(crate) mod win_layout_fixtures_tests;
#[cfg(test)]
mod win_layout_tests;
// The nine layouts of the golden audit, asked of Windows itself (b4128).
#[cfg(all(test, windows))]
mod windows_layout_audit_tests;
// The presses that Windows calls text on the layouts of the fixtures: the dead keys, as a table that the session's own answer is held to.
#[cfg(test)]
pub(crate) mod win_press_fixtures_tests;
// The layouts that a Windows session already has, asked what they translate for the presses of AltGr, Alt, Control and Shift, with no layout loaded, unloaded or switched to.
#[cfg(all(test, windows))]
pub(crate) mod windows_session_presses_tests;
// What reads a press that is text as the chord of Alt with a dead key: only a PC does, and only for Alt.
#[cfg(test)]
mod alt_text_tests;
#[cfg(test)]
mod hints_tests;
#[cfg(all(test, feature = "offscreen"))]
mod table_tests;
#[cfg(test)]
mod edit_tests;
#[cfg(test)]
mod conflict_tests;
// A key put on a command where the command is, and the way back (b2510): what the file keeps, what it kept, and the words.
#[cfg(test)]
mod remap_tests;
#[cfg(test)]
mod presets_tests;
#[cfg(test)]
mod chains_tests;
#[cfg(test)]
mod taps_tests;
#[cfg(all(test, feature = "offscreen"))]
mod add_to_prompt_tests;
#[cfg(all(test, feature = "offscreen"))]
mod send_tests;
#[cfg(all(test, feature = "offscreen"))]
mod switch_key_tests;
#[cfg(test)]
mod sequences_tests;
#[cfg(all(test, feature = "offscreen"))]
mod modes_tests;
#[cfg(all(test, feature = "offscreen"))]
mod scripts_tests;
#[cfg(test)]
mod scripts_run_tests;
// The run of the program of a key where it is a batch file in a folder with a space in its name (a system that has no script for a program).
#[cfg(test)]
mod scripts_run_shim_tests;
#[cfg(test)]
mod waits_tests;
// The key of `Insert recent path...` (`build186`, l2): its row, which had a place for a key and no chord at first and has Control-Command-I now.
#[cfg(all(test, feature = "offscreen"))]
mod insert_path_key_tests;
// The chords of the two references for commands that the window had with no key or with another: full screen, a new Thread, what changed, a floating pane, a recent path, the split along the longer side.
#[cfg(all(test, feature = "offscreen"))]
mod reference_chords_tests;
#[cfg(test)]
mod windows_tests;
// The keys that run several commands one after another (`[[key_commands]]`, b3659): what is read, bound, told and sent.
#[cfg(all(test, feature = "offscreen"))]
mod run_commands_tests;
// The chords that the system keeps for itself, said to a person who records one for a command (b3550).
#[cfg(test)]
mod reserved_tests;
// What the system says of those shortcuts now: the ones the person switched off or moved (b3789).
#[cfg(test)]
mod reserved_switches_tests;
// The second chords of four commands of the table (b3527 to b3531).
#[cfg(test)]
mod second_chords_tests;
// The keys of Close window (b3536) and Close tab (b3822): Shift-Command-W for the window, in no context, and Option-Command-W for the tab.
#[cfg(test)]
mod close_window_key_tests;
// The row that each command of the palette has (b3549): the ids, and that a key given to one runs it.
#[cfg(all(test, feature = "offscreen"))]
mod commands_tests;
// The key of `Go to recent folder...`: Command-G in the context `Prompt`, and Find next keeping the chord everywhere else.
#[cfg(all(test, feature = "offscreen"))]
mod go_to_directory_key_tests;
// The pairs of commands on one key: the same list as the plain reading of the table gives, with the keys of a row read once for the pass.
#[cfg(test)]
mod clash_reads_tests;
// The keys of the recently used tabs (b3647, b3648) and of Go to recent tab (b3540): places for a key and a chord that a person gives, and the chord that is taken for the one that was free.
#[cfg(all(test, feature = "offscreen"))]
mod recent_keys_tests;
// A key that runs several commands waits for the pane that has the keyboard to be ready before the next one goes (b3790).
#[cfg(all(test, feature = "offscreen"))]
mod run_commands_late_pane_tests;
// The row of the Browser's hard reload (b3811): its words, its key in a key context of its own, and no chord bound twice in one context.
#[cfg(test)]
mod hard_reload_row_tests;
// The three keys of the field of a Thread that switch the model, how much it thinks and fast mode: rows of the Thread that a person can move, none on a PC until then.
#[cfg(test)]
mod thread_switch_keys_tests;
// A key as it is typed into the filter of the Keyboard page: `Cmd+K`, `ctrl-shift-p`, `⇧⌘P`, and what is left to the words.
#[cfg(test)]
mod typed_chord_tests;
// The default keys that moved since the last release and the one question about each: the table, when a move is due, what `Keep` writes (his b4153).
#[cfg(test)]
mod moved_tests;
// The keys that change the window are quiet behind an open menu as behind the palette, and the keys of the menu itself are not (b4778).
#[cfg(all(test, feature = "offscreen"))]
mod menu_quiet_tests;
// What the words and the files of the engine say of keys, asked of the table (they were asked in the tests of `os_words` and `config`).
#[cfg(test)]
mod engine_words_tests;
// The record of the default keys that the last version run shipped, what an update changed of them, and what the two answers write.
#[cfg(test)]
mod shipped_tests;
// The keys that Windows keeps for itself, refused with their reason when a person records one for a command (the Keyboard page and the palette's `Set shortcut`).
#[cfg(test)]
mod windows_keeps_tests;
// A key put on a command that another command has: taken from it, both lines written together, and both given back by the way back.
#[cfg(test)]
mod remap_take_tests;
// Four more Cyrillic layouts read the way the nine are, and the laws of the keys that need no window: what a place says of a command's keys, the groups of the page, the study of the layouts.
#[cfg(test)]
pub(crate) mod cyrillic_fixtures_tests;
#[cfg(test)]
mod key_laws_tests;
