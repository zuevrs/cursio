//! The keys of the window on Windows: for each command of the table (`table.rs`) the chords it has there, or the reason that it has none.
//!
//! The table's chords are a Mac's, with Command as the main modifier. GPUI reads `cmd` on Windows as the Windows key, which the system keeps for itself, so
//! no chord with `cmd` in it can be pressed there; and Control with a letter is what a shell or an editor in a pane is given (`ctrl-c` interrupts,
//! `ctrl-r` searches the history, `ctrl-t` swaps two letters). This file is the table's twin for Windows, and it follows these rules:
//!
//! 1. The commands take Control with Shift, as Windows Terminal's do: Command-T is `ctrl-shift-t`. A command takes Control and a letter alone nowhere,
//!    so a program in a pane keeps all of them. (`ctrl-c` is a copy only while something is selected and `ctrl-v` is a paste where no program reads the
//!    keys itself; that is decided where the key is read, not here.)
//! 2. Where the Mac has a second command on the same letter, with Shift or with Option, it takes Alt with Shift on that letter where it is free: Command-D
//!    splits to the right with `ctrl-shift-d`, Shift-Command-D splits down with `alt-shift-d`. Where it is not (Reopen Closed Tab has `alt-shift-t`), it
//!    takes a letter beside its pair's: New Terminal is `alt-shift-n`, beside New Thread's `ctrl-shift-n`.
//! 3. Arrows: Alt with an arrow moves the keyboard to the pane on that side, Alt and Shift resize it (both Windows Terminal's), and Control, Alt and Shift
//!    move the pane. An arrow is no character, so a keyboard with an AltGr key cannot type one of these by mistake.
//! 4. Control and Alt together with a letter or a digit is never used: on a keyboard with an AltGr key it is the same press, and it types a character.
//! 5. A tab: `ctrl-pagedown` and `ctrl-pageup` as a browser has them (`ctrl-tab` and `ctrl-shift-tab` are the list of recent agents), and `ctrl-1` to `ctrl-9`, which no
//!    program in a pane can be sent. The agents one by one are `alt-pagedown` and `alt-pageup`: the Mac has Option with the arrows, which rule 3 keeps for
//!    the panes. The size of the text is Windows Terminal's too: `ctrl-=`, `ctrl--`, `ctrl-0`; the interface's are the same with Alt and Shift in place of
//!    Control.
//! 6. A key that has no Command in it (`shift-f10`, `f6`) is the same on both, except Alt with a letter alone, which a program in a pane is given as it is given Control with a letter (rule 1): a Mac key like that has no key here, with its reason.
//! 7. A chord with a sign or a digit is met on a layout through its twins (`Layout::windows_twins_of`: the key that types the sign, and the key at its place on a US keyboard). On a layout that puts a sign on another key, the twin of one
//!    chord can be the chord that another command has as it is written, or the twin of another chord: on Dvorak the key at the place of the US `]` types `=`, so Next pane (`ctrl-shift-]`) has the twins `ctrl-}` and `ctrl-+`, and `ctrl-+` is
//!    the chord of Text size: bigger as it is written, whose own twin `ctrl-}` is the first twin of Next pane. The command that has the chord keeps it, the first twins are bound before any second one, each in the order of the table, and the other
//!    command has no twin on that key (Text size: bigger keeps its chord, and Next pane its `ctrl-}`).
//!    `REFUSED` in `app/win_layout_keys_tests.rs` lists every twin that is left out this way, layout by layout, and its test fails for a twin that is left out and not listed, so a chord that is added to this table and meets
//!    another is told there at once and never left to the order of the table alone.
//! 8. A key that is a dead key on the layout in use is called text by the system with every press, whatever is held with it, and a window that takes text in its focus does not read the keymap for such a press. Alt with a dead
//!    key is a chord all the same (on a German keyboard the twin of `alt-shift-=` is Alt and the grave accent, on a French one the twin of `alt-shift-[` is Alt and the diaeresis, and Close tab's `alt-shift-w` is on a key that
//!    a Greek keyboard makes an accent with), so the window's root runs it itself (`alt_text.rs`). Control with Alt is AltGr, which is text and no chord of the table (rule 4).
//!
//! A command that has no sane key here says so, with the reason, and the audit (`windows_audit.txt`, read by `windows_tests`) lists every command of the
//! table with one or the other. A command that the table gains has to be decided here before that test passes again.

use super::bindings as table_bindings;
use super::chord::{Chord, Mods};
use super::layout::Layout;
use super::table::{BROWSER_CONTEXT, Bind, CHAT, PEEK_CONTEXT, PROMPT, Row};
use crate::config::KeysConfig;
use gpui_kit::{App, KeyBinding, Modifiers};

/// What Windows does with one command of the table.
pub enum Plan {
    /// The chords it has there, in the same contexts as the Mac's and in the Mac's order, so that the hint a row names is the same place in both.
    Keys(&'static [Bind]),
    /// It has no key on Windows, and the sentence says why. A person can still give it one in the file. Only the audit reads the sentence, so a build of
    /// the program does not carry it (`dead_rules`: what only a test reads stands behind `cfg(test)`, and is not left to `allow(dead_code)`).
    NoKey(#[cfg(test)] &'static str),
}

/// A command of the table and what Windows does with it.
pub struct Entry {
    pub id: &'static str,
    pub plan: Plan,
}

const ANY: &str = "";
const WORKSPACE: &str = "Workspace";
const TERMINAL: &str = "Terminal";

const fn at(context: &'static str, chords: &'static [&'static str]) -> Bind {
    Bind { context, chords }
}

const fn keys(id: &'static str, binds: &'static [Bind]) -> Entry {
    Entry { id, plan: Plan::Keys(binds) }
}

const fn no_key(id: &'static str, #[cfg(test)] why: &'static str) -> Entry {
    Entry { id, plan: Plan::NoKey(#[cfg(test)] why) }
}

/// The commands, in the order of the table. The reason that a command has no key is read by the audit alone, in a test: it stands behind `cfg(test)`, so a build of the program carries
/// none and the count of the window's English (`words_test`) owes nothing for it.
pub static ENTRIES: &[Entry] = &[
    keys("quit", &[at(ANY, &["ctrl-shift-q"])]),
    keys("quit-and-end-sessions", &[at(ANY, &["alt-shift-q"])]),
    no_key(
        "hide",
        #[cfg(test)]
        "Windows has no Hide for an app; Minimize is the nearest thing, and it has a key",
    ),
    no_key(
        "hide-others",
        #[cfg(test)]
        "Windows has nothing that hides the windows of the other apps",
    ),
    // Control-C and Control-V are the terminal's own and are decided where the key is read; these two always copy and always paste. Control-Insert and Shift-Insert are the pair that
    // every Windows program had before them, and Windows Terminal takes both: they come second, so that the hint of the command stays the first chord.
    keys("copy", &[at(TERMINAL, &["ctrl-shift-c", "ctrl-insert"])]),
    keys("paste", &[at(TERMINAL, &["ctrl-shift-v", "shift-insert"])]),
    keys("select-all", &[at(TERMINAL, &["ctrl-shift-a"]), at(PEEK_CONTEXT, &["ctrl-shift-a"])]),
    keys("clear-screen", &[at(TERMINAL, &["ctrl-shift-k"])]),
    // Between the prompts, and the output of a command: no arrow with Control and Shift (they are the parked panes' and the park's), so these take
    // Control and the arrow, and Control and Alt with the arrow, which a shell does not read.
    keys("previous-prompt", &[at(TERMINAL, &["ctrl-up"])]),
    keys("next-prompt", &[at(TERMINAL, &["ctrl-down"])]),
    // The same two between the person's own messages in a Thread. On Windows the field of the Thread has no Control and an arrow of its own (its start and its end are
    // Control and Home and End), so these two work there from the field as well.
    keys("thread-prev-prompt", &[at("Chat", &["ctrl-up"])]),
    keys("thread-next-prompt", &[at("Chat", &["ctrl-down"])]),
    // The page keys of a Thread have no Command in them, so they are the same on both (rule 6).
    keys("thread-page-up", &[at(CHAT, &["pageup"])]),
    keys("thread-page-down", &[at(CHAT, &["pagedown"])]),
    keys("thread-start", &[at(CHAT, &["home"])]),
    keys("thread-end", &[at(CHAT, &["end"])]),
    // The Mac's Option-Shift-Tab has no Command in it, so rule 6 would keep it, but Alt-Shift-Tab is the switcher that Windows keeps for itself (`SYSTEM` in `windows_tests`) and Control-Shift-Tab is the list of the least
    // recent agents (rule 5). So a PC takes Alt-Shift-K, one of the three letters that are still free (I, K and Y): the field is under the chips and the strip of messages, and K is `up` in the editors that move by letters.
    keys("chat-field-back", &[at(CHAT, &["alt-shift-k"])]),
    // Option with a letter alone has no Command in it, so rule 6 would keep it, but Alt with a letter alone is what a program in a pane uses on a PC (the audit refuses it) and Alt with Shift has one letter left
    // (Y), not three: the chips in the footer of the Thread are the way in, and a person can give each a key in the file.
    no_key(
        "thread-next-model",
        #[cfg(test)]
        "alt with a letter alone is a key that a program in a pane uses on a pc and alt with shift has no three letters left so the model chip in the footer of the thread is the way in",
    ),
    no_key(
        "thread-next-thinking",
        #[cfg(test)]
        "alt with a letter alone is a key that a program in a pane uses on a pc and alt with shift has no three letters left so the thinking chip in the footer of the thread is the way in",
    ),
    no_key(
        "thread-switch-fast",
        #[cfg(test)]
        "alt with a letter alone is a key that a program in a pane uses on a pc and alt with shift has no three letters left so the switch in the menu of the model is the way in",
    ),
    keys("select-last-output", &[at(TERMINAL, &["ctrl-alt-up"])]),
    keys("copy-last-output", &[at(TERMINAL, &["ctrl-shift-u"])]),
    keys("select-block-output", &[at(TERMINAL, &["ctrl-alt-down"])]),
    // Control-Shift-E is Equalize panes' (and both would reach a pane in front), so Copy mode keeps the letter and takes Alt with Shift.
    keys("copy-mode", &[at(TERMINAL, &["alt-shift-e"])]),
    no_key(
        "emoji-and-symbols",
        #[cfg(test)]
        "Windows opens its own emoji panel with the Windows key and a full stop, which the system keeps for itself",
    ),
    // Tabs and panes.
    keys("new-tab", &[at(WORKSPACE, &["ctrl-shift-t"])]),
    keys("new-thread", &[at(WORKSPACE, &["ctrl-shift-n"])]),
    keys("new-terminal", &[at(WORKSPACE, &["alt-shift-n"])]),
    no_key(
        "new-thread-on-computer",
        #[cfg(test)]
        "its mac chord has command in it and a chord that cursio took by itself on windows could be one that a program in a pane wants so the palette row and the shell menu are the way in",
    ),
    keys(
        "close-pane",
        &[
            at(WORKSPACE, &["ctrl-shift-w"]),
            at("Settings", &["ctrl-shift-w"]),
            at("Welcome", &["ctrl-shift-w"]),
            at("Import", &["ctrl-shift-w"]),
            at("QuickEntry", &["ctrl-shift-w"]),
        ],
    ),
    // Control-F4 is the close of a tab that a Windows program has (a browser, an editor); Control-W cannot be it, a shell reads it as the deletion of a word.
    keys("close-tab", &[at(WORKSPACE, &["alt-shift-w", "ctrl-f4"])]),
    keys("reopen-closed-tab", &[at(WORKSPACE, &["alt-shift-t"])]),
    keys("pin-tab", &[at(WORKSPACE, &["alt-shift-p"])]),
    keys("split-right", &[at(WORKSPACE, &["ctrl-shift-d"])]),
    keys("split-down", &[at(WORKSPACE, &["alt-shift-d"])]),
    keys("split-best-fit", &[at(TERMINAL, &["alt-shift-enter"])]),
    no_key(
        "split-left",
        #[cfg(test)]
        "its mac chord has command in it and a chord that cursio took by itself on windows could be one that a program in a pane wants",
    ),
    no_key(
        "split-up",
        #[cfg(test)]
        "it has no chord on a mac either and a person who wants one gives it on the keyboard page",
    ),
    // Alt with an arrow is the pane on that side here (rule 3), so the two walks of the agents take Alt with Page Down and Page Up, which no program in a pane reads as a character.
    keys("next-agent", &[at(WORKSPACE, &["alt-pagedown"])]),
    keys("previous-agent", &[at(WORKSPACE, &["alt-pageup"])]),
    keys("next-tab", &[at(WORKSPACE, &["ctrl-pagedown"])]),
    keys("previous-tab", &[at(WORKSPACE, &["ctrl-pageup"])]),
    keys("recent-agents", &[at(WORKSPACE, &["ctrl-tab"])]),
    keys("least-recent-agents", &[at(WORKSPACE, &["ctrl-shift-tab"])]),
    no_key(
        "recent-tabs",
        #[cfg(test)]
        "control-tab is the agents' list on windows too and a person who wants it for the recently used tabs takes it from there on the keyboard page",
    ),
    no_key(
        "recent-tabs-oldest",
        #[cfg(test)]
        "control-shift-tab is the agents' list from its other end on windows too and a person who wants it for the recently used tabs takes it from there on the keyboard page",
    ),
    no_key(
        "go-to-recent-tab",
        #[cfg(test)]
        "the apostrophe is the key of the 4 on a french keyboard which goes to tab 4 there so a person on another keyboard gives it one on the keyboard page",
    ),
    keys("show-all-tabs", &[at(WORKSPACE, &["ctrl-shift-\\"])]),
    // Rex Beta's Control-I for the funnel of the tab list is a Tab character in a pane (rule 1), so it takes the Shift that every command here takes; Control-Shift-I was free.
    keys("toggle-activity", &[at(WORKSPACE, &["ctrl-shift-i"])]),
    keys("next-pane", &[at(WORKSPACE, &["ctrl-shift-]"])]),
    keys("previous-pane", &[at(WORKSPACE, &["ctrl-shift-["])]),
    keys("focus-pane-left", &[at(WORKSPACE, &["alt-left"])]),
    keys("focus-pane-right", &[at(WORKSPACE, &["alt-right"])]),
    keys("focus-pane-up", &[at(WORKSPACE, &["alt-up"])]),
    keys("focus-pane-down", &[at(WORKSPACE, &["alt-down"])]),
    keys("equalize-panes", &[at(WORKSPACE, &["ctrl-shift-e"])]),
    keys("rename-tab", &[at(WORKSPACE, &["alt-shift-r"])]),
    // A browser's own key for the page again from the server: Control-Shift-R, which is Command history's in the Workspace and is taken from it only where a Browser pane has the keyboard.
    keys("hard-reload", &[at(BROWSER_CONTEXT, &["ctrl-shift-r"])]),
    // Control, Shift and an arrow, and Control, Shift and a comma or a full stop, have no Command in them: they are the table's own.
    keys("park-pane", &[at(WORKSPACE, &["ctrl-shift-down"])]),
    keys("parked-panes", &[at(WORKSPACE, &["ctrl-shift-up"])]),
    keys("move-tab-left", &[at(WORKSPACE, &["ctrl-shift-,"])]),
    keys("move-tab-right", &[at(WORKSPACE, &["ctrl-shift-."])]),
    // Along the list at the side a tab moves up and down by the keys that a browser moves its tab by.
    keys("move-tab-up", &[at(WORKSPACE, &["ctrl-shift-pageup"])]),
    keys("move-tab-down", &[at(WORKSPACE, &["ctrl-shift-pagedown"])]),
    keys("resize-pane-left", &[at(WORKSPACE, &["alt-shift-left"])]),
    keys("resize-pane-right", &[at(WORKSPACE, &["alt-shift-right"])]),
    keys("resize-pane-up", &[at(WORKSPACE, &["alt-shift-up"])]),
    keys("resize-pane-down", &[at(WORKSPACE, &["alt-shift-down"])]),
    keys("move-pane-left", &[at(WORKSPACE, &["ctrl-alt-shift-left"])]),
    keys("move-pane-right", &[at(WORKSPACE, &["ctrl-alt-shift-right"])]),
    keys("move-pane-up", &[at(WORKSPACE, &["ctrl-alt-shift-up"])]),
    keys("move-pane-down", &[at(WORKSPACE, &["ctrl-alt-shift-down"])]),
    keys("zoom-pane", &[at(WORKSPACE, &["ctrl-shift-enter"])]),
    no_key(
        "glance-at-heads",
        #[cfg(test)]
        "its mac chord has command in it and a chord that cursio took by itself on windows could be one that a program in a pane wants so the palette row is the way in",
    ),
    keys("next-attention", &[at(WORKSPACE, &["ctrl-shift-j"])]),
    keys("next-computer", &[at(WORKSPACE, &["alt-shift-]"])]),
    keys("previous-computer", &[at(WORKSPACE, &["alt-shift-["])]),
    // Looks. The second chord of the two that make the text bigger is the one that the palette and the menus show, as it is on the Mac.
    keys("bigger-text", &[at(WORKSPACE, &["ctrl-=", "ctrl-+"])]),
    keys("smaller-text", &[at(WORKSPACE, &["ctrl--"])]),
    keys("actual-text-size", &[at(WORKSPACE, &["ctrl-0"])]),
    keys("bigger-interface", &[at(WORKSPACE, &["alt-shift-=", "alt-shift-+"])]),
    keys("smaller-interface", &[at(WORKSPACE, &["alt-shift--"])]),
    keys("reset-interface", &[at(WORKSPACE, &["alt-shift-0"])]),
    keys("toggle-appearance", &[at(WORKSPACE, &["alt-shift-l"])]),
    keys("zen-mode", &[at(WORKSPACE, &["alt-shift-z"])]),
    keys("minimize", &[at(ANY, &["ctrl-shift-m"])]),
    no_key(
        "toggle-full-screen",
        #[cfg(test)]
        "f11 is a key that a program in a pane is given and alt-enter is windows terminal's own so the palette row is the way in",
    ),
    // Alt and F4 is the system's own key for the window and the window's own closing runs for it, as for the red button: no chord of ours is needed, and none that a program in a pane could want is taken.
    no_key(
        "close-window",
        #[cfg(test)]
        "alt-f4 is the key that windows gives every window and it closes this one the way the red button does so the palette row is the other way in",
    ),
    no_key(
        "glance-at-bar",
        #[cfg(test)]
        "its mac chord has command in it and alt-shift-b is the key of find-file and a chord that cursio took by itself on windows could be one that a program in a pane wants so the palette row is the way in",
    ),
    // The Mac's second key for the palette, Command-P, would be Control-P here, which a shell uses to go back in its history: it is left out.
    keys("command-palette", &[at(WORKSPACE, &["ctrl-shift-p"]), at("Chat", &["ctrl-shift-k"]), at("Palette", &["ctrl-shift-k"])]),
    keys("quote-selection", &[at(crate::chat_ui::BAR_CONTEXT, &["ctrl-shift-l"])]),
    keys("add-to-prompt", &[at(PEEK_CONTEXT, &["ctrl-shift-l"])]),
    // Control with Shift and C is the copy of Windows Terminal, which the Terminal's own row has: a Thread's key is left to it, and the palette's row is the way in.
    no_key(
        "copy-thread-link",
        #[cfg(test)]
        "ctrl-shift-c is the copy that windows terminal has and a person's hand expects it to copy so the palette row is the way in",
    ),
    keys("open-settings", &[at(WORKSPACE, &["ctrl-,"]), at("Settings", &["ctrl-,"])]),
    // The Mac's second command on the comma takes Alt with Shift (rule 2): Control with Shift on the comma is Move tab left's.
    keys("open-diagnostics", &[at(WORKSPACE, &["alt-shift-,"]), at("Settings", &["alt-shift-,"])]),
    // The same chord as on the Mac: nothing else of the table has it, and a PC has no system key on it.
    keys("show-keyboard-shortcuts", &[at(ANY, &["ctrl-shift-/"])]),
    keys("find", &[at(WORKSPACE, &["ctrl-shift-f"])]),
    keys("find-next", &[at(WORKSPACE, &["ctrl-shift-g"])]),
    keys("find-previous", &[at(WORKSPACE, &["alt-shift-g"])]),
    keys("command-history", &[at(WORKSPACE, &["ctrl-shift-r"])]),
    // The Mac's row has Control-Command-I, which has no twin here (a chord with Command in it has none, and Control with a letter is a program's), so this row is a place
    // for a key and no key: `chords_in` reads the file's chords first, whatever the plan says, so a person gives it one on the Keyboard page or in the file, and
    // `Plan::Keys` is a list of chords that are there.
    no_key(
        "insert-recent-path",
        #[cfg(test)]
        "its Mac chord has Command in it, and a chord that Cursio took by itself on Windows could be one that a program in a pane wants",
    ),
    // The Mac's chord is Command-G in the pane's shell-at-its-prompt context, where Find next's is not; the same split holds here, with Find next's own chord.
    keys("go-to-recent-directory", &[at(PROMPT, &["ctrl-shift-g"])]),
    keys("toggle-files", &[at(WORKSPACE, &["ctrl-shift-b"])]),
    // Control with Shift and M is Minimize's here: the second command on the letter takes Alt with Shift (rule 2).
    keys("toggle-files-fill", &[at(WORKSPACE, &["alt-shift-m"])]),
    keys("find-file", &[at(WORKSPACE, &["alt-shift-b"])]),
    // The letter F has both of the chords that the rules above would give this command (Control and Shift is Find's, Alt and Shift is the Files panel's), so the row is a place for a key
    // and no key: the palette's row and the prefix of the one search are the way in, and a person may give it a chord in the file.
    no_key(
        "search-in-files",
        #[cfg(test)]
        "both chords that its letter would take are find's and the files panel's so the palette row and the prefix of the one search are the way in",
    ),
    keys("next-search-result", &[at(WORKSPACE, &["f4"])]),
    keys("previous-search-result", &[at(WORKSPACE, &["shift-f4"])]),
    keys("go-to-project", &[at(WORKSPACE, &["ctrl-shift-o"])]),
    keys("go-to-tab", &[at(WORKSPACE, &["alt-shift-o"])]),
    keys("go-to-session", &[at(WORKSPACE, &["ctrl-shift-s"])]),
    keys("ask-agent", &[at(WORKSPACE, &["alt-shift-a"])]),
    // The three panels keep their letters, S, F and C, with Alt and Shift.
    keys("focus-sessions", &[at(WORKSPACE, &["alt-shift-s"])]),
    keys("focus-files", &[at(WORKSPACE, &["alt-shift-f"])]),
    keys("focus-changes", &[at(WORKSPACE, &["alt-shift-c"])]),
    // The Mac's chord stands on a mark, and on a keyboard with an AltGr key Control with Alt and a mark is a press that types a character (rule 4), so there is no twin: the palette's
    // row is the way in, and a person may give it a chord in the file.
    no_key(
        "open-branch-picker",
        #[cfg(test)]
        "a chord of control with alt and a mark is the altgr press of some keyboards so the palette row is the way in",
    ),
    // The Mac's Control and a letter alone is one that a program in a pane keeps on Windows (rule 1), and Control-Shift-G and Alt-Shift-G are Find Next and Find Previous here, which the viewer
    // of a file hears as well (the viewer's context is the nearer one, so a chord of its own that was the same would take them): J is for jump, and is free with Alt and Shift.
    keys("go-to-line", &[at(PEEK_CONTEXT, &["alt-shift-j"])]),
    // The menu key and Shift-F10 are Windows' own keys for it.
    keys("context-menu", &[at(WORKSPACE, &["shift-f10", "menu"])]),
    // The Windows table keeps only chords that every layout it knows can type, and a Hebrew keyboard has no key that types an apostrophe (the key of the US apostrophe types the comma), so the
    // Mac chord has no twin here: the palette's row and the View menu are the way in, and a person may give it a chord in the file.
    no_key(
        "open-gallery",
        #[cfg(test)]
        "a hebrew keyboard has no key that types an apostrophe so the palette row and the view menu are the way in",
    ),
    keys("pop-out-pane", &[at(WORKSPACE, &["alt-shift-x"])]),
    keys("switch-form", &[at(WORKSPACE, &["ctrl-shift-x"])]),
    keys("ask-on-the-side", &[at(WORKSPACE, &["ctrl-;"])]),
    keys("next-unviewed-file", &[at(WORKSPACE, &["alt-shift-v"])]),
    keys("tab-1", &[at(WORKSPACE, &["ctrl-1"])]),
    keys("tab-2", &[at(WORKSPACE, &["ctrl-2"])]),
    keys("tab-3", &[at(WORKSPACE, &["ctrl-3"])]),
    keys("tab-4", &[at(WORKSPACE, &["ctrl-4"])]),
    keys("tab-5", &[at(WORKSPACE, &["ctrl-5"])]),
    keys("tab-6", &[at(WORKSPACE, &["ctrl-6"])]),
    keys("tab-7", &[at(WORKSPACE, &["ctrl-7"])]),
    keys("tab-8", &[at(WORKSPACE, &["ctrl-8"])]),
    keys("tab-9", &[at(WORKSPACE, &["ctrl-9"])]),
    // Back and Forward cannot take Alt and the arrow (the pane on that side has it) and a browser's Alt and Left would be that: Control and Alt with the arrow.
    keys("go-back", &[at(WORKSPACE, &["ctrl-alt-left"])]),
    keys("go-forward", &[at(WORKSPACE, &["ctrl-alt-right"])]),
    // F6 is the same key on both, and a program in a terminal owns it there (`F6_STAYS_IN`).
    keys("focus-next-area", &[at(WORKSPACE, &["f6"]), at(TERMINAL, &["alt-f6"])]),
    keys("focus-previous-area", &[at(WORKSPACE, &["shift-f6"]), at(TERMINAL, &["alt-shift-f6"])]),
    // The Mac's Command-Z would be Control-Z here, which a shell or an editor in a pane is given: the Undo on the line after Archive is the way back on Windows, and a person may give the row a key.
    no_key(
        "undo-archive",
        #[cfg(test)]
        "control and a letter alone is what a program in a pane is given, so the Undo on the line after Archive is the way back here",
    ),
    // Its pair has no key here, so a key that puts an archive away again would follow no key: the row `Redo` of the palette, which is listed straight after an Undo, is the way, and a person may give the row a key.
    no_key(
        "redo-archive",
        #[cfg(test)]
        "its pair, the Undo of an archive, has no key here, so the row Redo of the palette is the way to put an archive away again after the Undo on the line",
    ),
    no_key(
        "quick-look",
        #[cfg(test)]
        "Quick Look is the Mac's own panel, so there is nothing to start on Windows",
    ),
    // The Mac has `Hide` on Command-H, so the list on Shift-Command-H is the second command of that letter and takes Alt with Shift (rule 2).
    keys("open-screen-link", &[at(WORKSPACE, &["alt-shift-h"])]),
    // Control-Shift-E is the equalizing of the panes, so Alt-Shift-E; in the Thread's context, where Copy mode's Alt-Shift-E of the Terminal cannot meet it (`table.rs`).
    keys("archive-session", &[at(CHAT, &["alt-shift-e"])]),
    // Control-Shift-U is the Terminal's copy of the last output, so Alt-Shift-U (no Control with Alt and a letter).
    keys("install-update-when-idle", &[at(WORKSPACE, &["alt-shift-u"])]),
    // The four ways back to a pane that had the keyboard: each Mac chord has Command in it, and the letters R and B with Control are a program's in a pane.
    no_key(
        "go-to-recent-pane",
        #[cfg(test)]
        "its Mac chord has Command in it, and a chord that Cursio took by itself on Windows could be one that a program in a pane wants",
    ),
    no_key(
        "go-to-recent-pane-in-tab",
        #[cfg(test)]
        "its Mac chord has Command in it, and a chord that Cursio took by itself on Windows could be one that a program in a pane wants",
    ),
    no_key(
        "focus-back-in-window",
        #[cfg(test)]
        "its Mac chord has Command in it, and a chord that Cursio took by itself on Windows could be one that a program in a pane wants",
    ),
    no_key(
        "focus-back-in-tab",
        #[cfg(test)]
        "its Mac chord has Command in it, and a chord that Cursio took by itself on Windows could be one that a program in a pane wants",
    ),
    // Alt with Shift and U is Update when idle's and Control with Shift and U is the copy of the last output, so the letter beside it, I (rule 2); never Control with Alt (rule 4).
    keys("mark-as-unread", &[at(WORKSPACE, &["alt-shift-i"])]),
];

/// What Windows does with the command that has this id.
pub fn plan_of(id: &str) -> Option<&'static Plan> {
    ENTRIES.iter().find(|entry| entry.id == id).map(|entry| &entry.plan)
}

/// The chords a command has on Windows in one context, before a person says otherwise: none for a command with no key there, or with no key in that context.
pub fn defaults(row: &Row, context: &str) -> Vec<String> {
    match plan_of(row.id) {
        Some(Plan::Keys(binds)) => binds.iter().filter(|bind| bind.context == context).flat_map(|bind| bind.chords.iter().map(|chord| chord.to_string())).collect(),
        _ => Vec::new(),
    }
}

/// The chords that work in one context of a row on Windows: the file's when it has them (as on the Mac), else this file's.
pub fn chords_in(row: &Row, context: &str, keys: &KeysConfig) -> Vec<String> {
    if table_bindings::given(row, keys).is_some() { table_bindings::chords_in(row, context, keys) } else { defaults(row, context) }
}

/// What the window binds: the table's own on a Mac and on Linux, and on Windows the same steps over the chords of this file (`bindings::assemble`), so that
/// a step that `bindings` gains is taken here without a second copy of it. Both ways are compiled on every system.
pub fn bindings(keys: &KeysConfig, cx: &App) -> Vec<KeyBinding> {
    if windows_keys() { table_bindings::assemble(keys, chords_in, cx) } else { table_bindings::bindings(keys, cx) }
}

/// `windows_keys` and `as_a_pc` are the engine's and the test kit's (`os_words::windows_keys`, `testkit::pc_keys`): the words of a system ask the same question as the keys do,
/// and what they say is one answer. They are named here, where every caller of the window's keys has always found them.
pub(crate) use crate::os_words::windows_keys;
#[cfg(test)]
pub(crate) use crate::testkit::pc_keys::as_a_pc;

/// Whether the key that arrived (`key`, with `held`) is the key that the table writes as `sign` (`.` for `ctrl-.`), held as it is. On a PC a sign is on another key of another
/// keyboard: the key at the place of the full stop on a Russian one types `ю` and arrives as `ctrl-ю`, which a handler that compares the key with a `.` never meets. The
/// layout in use knows the keys that stand for the chord there (`Layout::twins_of`, the chords that the keymap binds beside it), and this asks it, so a key that a handler reads by
/// hand is as reachable as one that is bound. A Mac, and a window with no layout told, ask nothing of the layout: the key is the sign, or it is not.
pub fn arrives_as(pc: bool, layout: Option<&Layout>, sign: &str, key: &str, held: &Modifiers) -> bool {
    if key == sign {
        return true;
    }
    let mods = Mods { ctrl: held.control, alt: held.alt, shift: held.shift, cmd: held.platform };
    let (want, got) = (Chord::new(mods, sign), Chord::new(mods, key));
    pc && layout.is_some_and(|layout| layout.twins_of(&want).contains(&got))
}

/// Whether the secondary modifier of the system is held: the one that a Mac calls Command and a PC calls Control. A handler that is given a key by hand, where the table
/// binds none, asks this and never reads `modifiers.platform` for it: that is the Windows key on a PC, which the system keeps for itself and no person holds to ask for a
/// copy. It follows `windows_keys`, so it is a Mac's Command on Linux (where the table binds `cmd`) and in the window's own tests.
pub fn secondary(held: &Modifiers) -> bool {
    secondary_as(windows_keys(), held)
}

/// `secondary` for a window of a PC (`pc`) or not, so that one test says both.
pub fn secondary_as(pc: bool, held: &Modifiers) -> bool {
    if pc { held.control } else { held.platform }
}

/// Whether the modifier that is the other system's secondary is held: Control on a Mac (the shell's, which a window of Cursio passes on), the Windows key on a PC (the
/// system's). A handler that lets such a press go on to its program or its field asks this beside `secondary`.
pub fn other_than_secondary(held: &Modifiers) -> bool {
    other_than_secondary_as(windows_keys(), held)
}

/// `other_than_secondary` for a window of a PC (`pc`) or not.
pub fn other_than_secondary_as(pc: bool, held: &Modifiers) -> bool {
    if pc { held.platform } else { held.control }
}

/// Whether the secondary modifier is held and no other of the four is: not Shift, not Alt or Option, and not the modifier that is the other system's secondary (Control on a
/// Mac, the Windows key on a PC). The handlers that mean one chord of a key and let the others go on read this.
pub fn secondary_alone(held: &Modifiers) -> bool {
    secondary_alone_as(windows_keys(), held)
}

/// `secondary_alone` for a window of a PC (`pc`) or not.
pub fn secondary_alone_as(pc: bool, held: &Modifiers) -> bool {
    secondary_as(pc, held) && !other_than_secondary_as(pc, held) && !held.shift && !held.alt
}

/// The chords that a command has on a PC in its home context, which is what the table's `default_chords` is on a Mac: the first group of this file's list for
/// the command, and none for a command that has no key there. The hint of a command is the same place of this list as of the Mac's (`Row::hint`).
pub fn home_chords(id: &str) -> &'static [&'static str] {
    match plan_of(id) {
        Some(Plan::Keys(binds)) => binds.first().map(|bind| bind.chords).unwrap_or_default(),
        _ => &[],
    }
}

/// A Control chord that a pane takes for itself on Windows, where no command of the window is Control with a letter alone (rule 1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Control {
    /// Control-C: the copy that Windows has, and the interrupt that every shell has.
    C,
    /// Control-V: the paste that Windows has, and the key that a program which reads its keys itself is typed.
    V,
}

/// What a press of Control-C or Control-V comes to in a pane.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneDo {
    /// What is selected goes to the clipboard.
    Copy,
    /// What is on the clipboard goes in as a paste.
    Paste,
    /// The key is typed to the program as it is: the byte 3 for C, the byte 22 for V.
    Send,
}

/// What Control-C and Control-V do in a pane, from the two things that tell: whether anything is selected, and whether a program has the screen to itself
/// (the alt screen: an editor, a pager, a monitor, which read the keys as they come and have a use of their own for each).
///
/// - Control-C copies what is selected, and only then. With nothing selected it is the interrupt (the byte 3) that a shell and all that runs under it
///   wait for, on the program's own screen as on the shell's. A selection was made on purpose, so it wins over the program's screen as well.
/// - Control-V pastes, except where a program has the screen to itself: there it is typed to the program (the byte 22), which may have a use for it
///   (an editor's block mode), and what is selected does not change that.
///
/// Control-Shift-C and Control-Shift-V are not asked here. They are commands of the table (`copy`, `paste`) and work in every state.
pub fn press(control: Control, selection: bool, alt_screen: bool) -> PaneDo {
    match control {
        Control::C if selection => PaneDo::Copy,
        Control::V if !alt_screen => PaneDo::Paste,
        Control::C | Control::V => PaneDo::Send,
    }
}

/// What a click of the right button comes to in a pane that no program has taken the mouse in (a program that did is given the click, unless Shift is held, as on every system).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RightClick {
    /// The menu of the pane (Copy, Paste, Select all, Find, Close pane and the rest), where the pointer is.
    Menu,
    /// What is selected goes to the clipboard.
    Copy,
    /// What is on the clipboard goes in as a paste.
    Paste,
}

/// What a right click does in a pane, as Windows Terminal does it with its settings as they come (`copyOnSelect` and `rightClickContextMenu` both off): it copies what is
/// selected and pastes when nothing is, and the menu is for Shift with the click, and for the menu key and Shift-F10 (`context-menu`, which Windows Terminal has no menu for).
/// A Mac has the menu on the right click as it always had.
///
/// Windows Terminal clears the selection when a right click has copied it, so that the next click pastes; here the selection stays for the flash of the copy (`copy_flash`
/// lights the cells while they are selected), and a click of the left button or a key ends it, as after Control-Shift-C.
pub fn right_click(selection: bool, shift: bool) -> RightClick {
    right_click_as(windows_keys(), selection, shift)
}

/// `right_click` for a window of a PC (`pc`) or not, so that one test says both.
pub fn right_click_as(pc: bool, selection: bool, shift: bool) -> RightClick {
    match (pc, shift, selection) {
        (false, _, _) | (true, true, _) => RightClick::Menu,
        (true, false, true) => RightClick::Copy,
        (true, false, false) => RightClick::Paste,
    }
}

/// Whether a press is one that Windows answers itself when a window leaves it alone: Alt-F4 closes the window, Alt-Space opens its system menu, Alt-Escape goes on to the next window and
/// Control-Escape opens the Start menu. A key that no listener took is handed to the system, so a pane that wrote one of these to its program as bytes (`ESC [ 1 ; 3 S` for Alt-F4, which no
/// program reads) would eat it, and a window with the keyboard in a pane could not be closed by the system's own key. Windows Terminal leaves all four to the system as well. The table binds
/// none of them (`SYSTEM` in `windows_tests`), and the pane lets them go. A Mac has none of the four: its Command-Q and Command-W are the window's, and Command-Space is Spotlight's.
pub fn left_to_the_system(key: &str, held: &Modifiers) -> bool {
    left_to_the_system_as(windows_keys(), key, held)
}

/// `left_to_the_system` for a window of a PC (`pc`) or not, so that one test says both.
pub fn left_to_the_system_as(pc: bool, key: &str, held: &Modifiers) -> bool {
    let only = |alt: bool, control: bool| held.alt == alt && held.control == control && !held.shift && !held.platform;
    pc && match key {
        "f4" | "space" => only(true, false),
        "escape" => only(true, false) || only(false, true),
        _ => false,
    }
}
