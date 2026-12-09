//! The keys that the palette and the menus say beside a command: what they said before they were read from the table of keys (k2), and what they say
//! when a person has changed the keys.

use super::live::{hint, remember, shown};
use crate::config::KeysConfig;
use crate::palette::Command;

/// What `Command::shortcut` said before k2, from the hand-written table it had: one line for each command that had keys. The last five are the
/// commands that were given keys after build83's base (Float pane and Dock pane share one), written in the same hand-written way, and
/// the two that move a tab a row up and down in the list at the side (build96, t5) and Back and Forward (build99, t1) and F6 and Shift-F6 (build99, t2), whose keys were new then,
/// and the last two, Go to your previous message and Go to your next message (the walk between a person's messages in a Thread): the Terminal's two prompt keys in the Thread's
/// own context. The last two of all, Enter full screen and Insert recent path, had no key when this list was written and the table has given each one since: mended to the new fact,
/// they were in the list of the commands with none (`a_command_that_had_no_keys_still_has_none` reads this list). The one more of b3544, Quick Look the links on the screen, is
/// the same: it had no key and the table gives it Command-Y, so the pin is mended to that new fact and the command stands in this list now.
/// The very last, Open diagnostics, was no command at all then and has a key
/// from the day it was added (Shift-Command-comma): mended to the new fact in the same way, since the list of the commands with none must not name it.
/// The last four, Search in files, the next and the previous line that it found, and the pictures of a Thread, are commands that came
/// with their keys (the search of the text of the files and Shift-Command-apostrophe), put here for the same reason: they are no commands that had none.
/// Split pane left (Command-Shift-Left) came with its key too (the pane that has the keyboard is split to the other side), and stands in this list for the same reason.
/// Zen mode, the very last of the stack, is new with its key Control-Command-Z (b3644) and is here for the same reason.
/// Copy mode (b3462) came with its key, `⇧⌘E`, and stands with the other keys of the Terminal group.
/// Archive session (b3700) came with its key, `⇧⌘E`, in the Workspace (Copy mode has the same key in the Terminal group only), and stands in this list for the same reason.
/// Close window (b3536) had no key either, and has Shift-Command-W now; Fill the window with the files panel (b3556) has Shift-Command-M and Copy link to this Thread (b3588) Shift-Command-C: the three are the
/// last lines here, mended to the new fact in the same way.
/// Next agent and Previous agent (b3590) are new with their keys, Option-Down and Option-Up, and stand last here for the same reason.
/// The two keys that show for a few seconds what the window keeps away at rest (b3546 the top bar's, Option-Command-B, and b3547 the pane heads', Option-Command-Shift-T) came with their keys too
/// and stand last here for the same reason: 78 + 2 = 80.
/// Install update when idle (b3538) came with its key, Option-Shift-Command-U, and stands last here for the same reason: 80 + 1 = 81.
/// The one more, Open the branch picker (Option-Command-period, the list of branches of the Changes panel), came with its key the same way, so the pin is mended to that new fact.
/// And Go to line (Control-G, the bar that asks for a line of the file in the viewer) came with its key too.
/// The four ways back to a pane that had the keyboard (Go to recent pane and Focus back, in the window and in the tab) came with their keys too and are the last four of all: 83 + 4 = 87.
/// Go to recent folder came with Command-G where a shell waits for a command: the same.
/// Show keyboard shortcuts (b3579) came with its key, Control-Shift-/, and stands last here for the same reason: 88 + 1 = 89.
/// New Thread on computer (Option-Shift-Command-N, b3539) came with its key, so it is no command that had none: 89 + 1 = 90.
/// Hard reload (b3811) is a command of its own with the key that Rename tab's handler used to answer with in a Browser pane, Shift-Command-R, and is the last of all: 90 + 1 = 91.
/// Open a link on the screen (b3628) came with its key, `⇧⌘H`, and stands in this list for the same reason (its place is beside Quick Look, whose key is in the list too): 91 + 1 = 92.
/// Show only what the agents do in the tab list (b2515) came with its key, `⌥⌘I`, and is the last of all for the same reason.
/// Rename tab, Open settings and New Thread had their keys all along (the rows `rename-tab`, `open-settings` and `new-thread` of the table) but the palette did not name those rows, so it said none:
/// it names them now and says the keys, so the pin is mended to that new fact and the three stand last here, the list of the commands with none must not name them.
const OLD: &[(Command, &str)] = &[
    (Command::NewTab, "⌘T"),
    (Command::SplitRight, "⌘D"),
    (Command::SplitDown, "⇧⌘D"),
    (Command::ClosePane, "⌘W"),
    (Command::CloseTab, "⌥⌘W"),
    (Command::PinTab, "⌥⌘P"),
    (Command::UnpinTab, "⌥⌘P"),
    (Command::ReopenClosedTab, "⇧⌘T"),
    (Command::NextTab, "⇧⌘]"),
    (Command::PreviousTab, "⇧⌘["),
    (Command::NextPane, "⌘]"),
    (Command::PreviousPane, "⌘["),
    (Command::NextAttention, "⌘J"),
    (Command::EqualizePanes, "⌃⌘="),
    (Command::ToggleAppearance, "⇧⌘L"),
    (Command::Bigger, "⌘+"),
    (Command::Smaller, "⌘−"),
    (Command::ActualSize, "⌘0"),
    (Command::ClearScreen, "⌘K"),
    (Command::Find, "⌘F"),
    (Command::FindNext, "⌘G"),
    (Command::FindPrevious, "⇧⌘G"),
    (Command::AskAgent, "⇧⌘A"),
    (Command::History, "⌘R"),
    (Command::Files, "⌘B"),
    (Command::FindFile, "⇧⌘B"),
    (Command::Projects, "⌘O"),
    (Command::ShowAllTabs, "⇧⌘\\"),
    (Command::GoToTab, "⇧⌘O"),
    (Command::GoToSession, "⇧⌘S"),
    (Command::PreviousPrompt, "⌘↑"),
    (Command::NextPrompt, "⌘↓"),
    (Command::SelectLastOutput, "⇧⌘↑"),
    (Command::CopyLastOutput, "⇧⌘C"),
    (Command::SelectBlockOutput, "⇧⌘↓"),
    (Command::CopyMode, "⇧⌘E"),
    (Command::ParkPane, "⌃⇧↓"),
    (Command::ParkedPanes, "⌃⇧↑"),
    (Command::MoveTabLeft, "⌃⇧,"),
    (Command::MoveTabRight, "⌃⇧."),
    (Command::Sessions, "⌥⌘S"),
    (Command::Changes, "⌥⌘C"),
    (Command::ZoomPane, "⇧⌘↩"),
    (Command::UnzoomPane, "⇧⌘↩"),
    (Command::Quit, "⌘Q"),
    (Command::QuitAndEnd, "⌥⌘Q"),
    (Command::ZoomInterfaceIn, "⌥⌘+"),
    (Command::ZoomInterfaceOut, "⌥⌘−"),
    (Command::ZoomInterfaceReset, "⌥⌘0"),
    (Command::NewTerminal, "⌥⌘T"),
    (Command::PopOutPane, "⌃⌘P"),
    (Command::ReturnPaneToSplit, "⌃⌘P"),
    (Command::AskOnTheSide, "⌘;"),
    (Command::NextUnviewed, "⌥⌘V"),
    (Command::MoveTabUp, "⌃⌥↑"),
    (Command::MoveTabDown, "⌃⌥↓"),
    (Command::GoBack, "⌥⌘["),
    (Command::GoForward, "⌥⌘]"),
    (Command::NextArea, "F6"),
    (Command::PreviousArea, "⇧F6"),
    (Command::ThreadPreviousPrompt, "⌘↑"),
    (Command::ThreadNextPrompt, "⌘↓"),
    (Command::ToggleFullScreen, "⌃⌘F"),
    (Command::InsertRecentPath, "⌃⌘I"),
    (Command::GoToRecentDirectory, "⌘G"),
    (Command::QuickLook, "⌘Y"),
    (Command::OpenScreenLink, "⇧⌘H"),
    (Command::OpenDiagnostics, "⇧⌘,"),
    (Command::SearchInFiles, "⇧⌘F"),
    (Command::NextSearchResult, "F4"),
    (Command::PreviousSearchResult, "⇧F4"),
    (Command::OpenGallery, "⇧⌘'"),
    (Command::OpenBranchPicker, "⌥⌘."),
    (Command::GoToLine, "⌃G"),
    (Command::SplitLeft, "⇧⌘←"),
    (Command::ZenMode, "⌃⌘Z"),
    (Command::ArchiveSession, "⇧⌘E"),
    (Command::CloseWindow, "⇧⌘W"),
    (Command::FilesFill, "⇧⌘M"),
    (Command::CopyThreadLink, "⇧⌘C"),
    (Command::NextAgent, "⌥↓"),
    (Command::PreviousAgent, "⌥↑"),
    (Command::GlanceAtBar, "⌥⌘B"),
    (Command::GlanceAtHeads, "⌥⇧⌘T"),
    (Command::InstallUpdateWhenIdle, "⌥⇧⌘U"),
    (Command::GoToRecentPane, "⌃⌘R"),
    (Command::GoToRecentPaneInTab, "⌃⇧⌘R"),
    (Command::FocusBackInWindow, "⌃⌘B"),
    (Command::FocusBackInTab, "⌃⇧⌘B"),
    (Command::ShowKeyboardShortcuts, "⌃⇧/"),
    (Command::NewThreadOnComputer, "⌥⇧⌘N"),
    (Command::HardReload, "⇧⌘R"),
    (Command::Redo, "⇧⌘Z"),
    (Command::ToggleActivity, "⌥⌘I"),
    (Command::MarkAsUnread, "⌥⌘U"),
    (Command::RenameTab, "⇧⌘R"),
    (Command::OpenSettings, "⌘,"),
    (Command::NewChat, "⌥⌘N"),
];

#[test]
fn the_palette_says_the_keys_it_said_before() {
    for &(command, keys) in OLD {
        assert_eq!(command.shortcut(), Some(keys), "{}", command.title());
    }
}

/// The commands that came after the list above, each with the key of a row that was in the table already: the twelve arrows of the pane that has the keyboard, which the keys ran
/// before the palette had a line for each of them.
const SINCE: [(Command, &str); 12] = [
    (Command::FocusPaneLeft, "⌥⌘←"),
    (Command::FocusPaneRight, "⌥⌘→"),
    (Command::FocusPaneUp, "⌥⌘↑"),
    (Command::FocusPaneDown, "⌥⌘↓"),
    (Command::ResizePaneLeft, "⌃⌘←"),
    (Command::ResizePaneRight, "⌃⌘→"),
    (Command::ResizePaneUp, "⌃⌘↑"),
    (Command::ResizePaneDown, "⌃⌘↓"),
    (Command::MovePaneLeft, "⌥⇧⌘←"),
    (Command::MovePaneRight, "⌥⇧⌘→"),
    (Command::MovePaneUp, "⌥⇧⌘↑"),
    (Command::MovePaneDown, "⌥⇧⌘↓"),
];

// MENDED to the new fact (b5152): the twelve of `SINCE` have keys, so they are not among the commands that had none.
#[test]
fn a_command_that_had_no_keys_still_has_none() {
    let said: Vec<Command> = OLD.iter().map(|(command, _)| *command).chain(SINCE.iter().map(|(command, _)| *command)).collect();
    for command in Command::ALL.iter().filter(|command| !said.contains(command)) {
        assert_eq!(command.shortcut(), None, "{}", command.title());
    }
}

#[test]
fn the_commands_that_came_with_the_key_of_a_row_that_was_there_say_it() {
    for &(command, keys) in &SINCE {
        assert_eq!(command.shortcut(), Some(keys), "{}", command.title());
    }
}

#[test]
fn the_lines_of_the_menus_say_the_keys_they_said_before() {
    assert_eq!(shown("ask-agent"), "\u{21e7}\u{2318}A");
    assert_eq!(shown("copy"), "\u{2318}C");
    assert_eq!(shown("paste"), "\u{2318}V");
    assert_eq!(shown("select-all"), "\u{2318}A");
    assert_eq!(shown("clear-screen"), "\u{2318}K");
    assert_eq!(shown("find"), "\u{2318}F");
    assert_eq!(shown("zoom-pane"), "\u{21e7}\u{2318}\u{21a9}");
    assert_eq!(shown("open-settings"), "\u{2318},");
    // The lines that the pane's menu got after build83's base: the split pair, Close pane, Float pane and Ask on the side.
    assert_eq!(shown("split-right"), "\u{2318}D");
    assert_eq!(shown("split-down"), "\u{21e7}\u{2318}D");
    assert_eq!(shown("close-pane"), "\u{2318}W");
    assert_eq!(shown("pop-out-pane"), "\u{2303}\u{2318}P");
    assert_eq!(shown("ask-on-the-side"), "\u{2318};");
    assert_eq!(shown("no-such-command"), "");
    assert_eq!(hint("no-such-command"), None);
}

fn own(rows: &[(&str, &[&str])]) -> KeysConfig {
    KeysConfig { rows: rows.iter().map(|(id, chords)| (id.to_string(), chords.iter().map(|chord| chord.to_string()).collect())).collect(), ..KeysConfig::default() }
}

#[test]
fn a_key_that_a_person_gave_is_the_one_shown_and_a_command_with_none_shows_none() {
    remember(&own(&[("new-tab", &["cmd-alt-t", "cmd-t"]), ("split-right", &[]), ("find", &["ctrl-shift-f"])]));
    assert_eq!(Command::NewTab.shortcut(), Some("\u{2325}\u{2318}T"), "the first of the chords, in a Mac's order of signs");
    assert_eq!(Command::SplitRight.shortcut(), None);
    assert_eq!(Command::Find.shortcut(), Some("\u{2303}\u{21e7}F"));
    assert_eq!(shown("split-right"), "");
    assert_eq!(Command::SplitDown.shortcut(), Some("\u{21e7}\u{2318}D"), "what the file does not name is as it was");
    remember(&KeysConfig::default());
    assert_eq!(Command::NewTab.shortcut(), Some("\u{2318}T"));
}

#[test]
fn a_command_that_cannot_be_rebound_shows_its_own_key_whatever_the_file_says() {
    remember(&own(&[("context-menu", &["cmd-e"])]));
    assert_eq!(shown("context-menu"), "\u{21e7}F10");
    remember(&KeysConfig::default());
}
