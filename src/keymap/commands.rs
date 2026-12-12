//! A row of the table of keys for every command of the palette that the table has none written for (b3549).
//!
//! The table (`table.rs`) is written by hand, and about two thirds of the palette's commands (Pin the tab list, Check for updates, Notices ...) have no row there,
//! so a person could not give them a key from the Keyboard page or the `[keys]` table: the page lists the rows of the table and nothing else. Every command that the
//! palette lists on this system now has a row: the one that is written, or one made here. A made row has no chord until a person gives it one, works in the window as the
//! palette's commands do, sends `RunCommand`, and the window runs the command as the palette's row would. Its id is the command's name in the code, as words joined by hyphens
//! (`Command::HideTabList` is `hide-tab-list`), so that it does not change when the palette's wording does and a file that names it keeps working.
//!
//! A command that has a row written by hand, whether or not `Command::key_id` says so, gets none: two rows of one command would be two places to change one key. Nor does one that a key of the whole
//! system runs and that has a row of its own under the same name on the page (`has_a_system_key_row`).

use super::table::{GENERIC_BINDS, Group, ROWS, Row};
use crate::palette::Command;
use gpui_kit::{Action, NoAction};

/// What a made row's `make` gives: nothing, because the row carries its command (`Row::action`).
fn nothing() -> Box<dyn Action> {
    Box::new(NoAction)
}

/// The words of a command's name in the code as an id: `SplitBestFit` is `split-best-fit`. An id that would be read as one of the entries that are no command's (an entry
/// that types a key, `send-ctrl-u`, or the one that leaves a key mode) is put behind `palette-`, so that the two are never taken for each other.
pub(crate) fn id_in_words(name: &str) -> String {
    let mut id = String::new();
    for (at, letter) in name.chars().enumerate() {
        if letter.is_ascii_uppercase() && at > 0 {
            id.push('-');
        }
        id.push(letter.to_ascii_lowercase());
    }
    if id.starts_with(super::send::PREFIX) || id == super::modes::LEAVE { format!("palette-{id}") } else { id }
}

/// The id that a command's made row has, whether or not the row is made.
fn id_of_command(command: Command) -> String {
    let name = format!("{command:?}");
    id_in_words(name.split(|letter: char| !letter.is_ascii_alphanumeric()).next().unwrap_or_default())
}

/// The commands that have a row written by hand while `Command::key_id` says none: one under the id of their name, which is a choice of the palette (the row of Split pane best
/// fit shows no key there, because Command-Return splits the row that is lit), or one under the same words (the action of such a row runs the palette's command of that
/// name; `New Thread`, Rename tab and Open settings were of them until the palette named their rows in `key_id`). A row made for one of them would be a second row for the same command,
/// and two rows of one name on the page.
pub(crate) fn has_a_row_written(command: Command) -> bool {
    let id = id_of_command(command);
    ROWS.iter().any(|row| row.id == id || row.words == command.title())
}

/// The four commands that a key of the whole system runs as well (`Answer the waiting agent`, `Point at the screen`, `Show Quick Terminal` and `Quick entry`): Settings, Keyboard has a row of the same name for
/// each, whose key works from any app. A row made for one would be a second row of one name on the page, and a search or a link that goes to the name would light both (`Quick entry` was
/// spelled `Quick Entry` by the palette until the one case of a name, and the two rows differed by a capital only).
pub(crate) fn has_a_system_key_row(command: Command) -> bool {
    matches!(command, Command::AnswerAgents | Command::PointAtScreen | Command::ShowQuickTerminal | Command::QuickEntry)
}

/// The command of a switch whose row stands on a page of Settings (`Activity in tabs`, b3179, and `Back and forward`, b4145: the palette says `Show activity in tabs` and `Show back and
/// forward buttons`, as Rex Beta does, and the row has the short name of the same setting). A row made for it would be a second row for one setting, on the Keyboard page, and a setting has one control
/// (`settings_ui::window_tests::one_place`, which the two packs met at in the stack of 2026-11-24, rule 8): the palette still runs the command, and it has no key.
pub(crate) fn has_a_row_in_settings(command: Command) -> bool {
    matches!(command, Command::ToggleTabStatus | Command::NavButtons)
}

/// The rows made for the commands that the palette lists on this system and that have no row written, in the palette's order. `table::all` joins them to the written ones.
pub(super) fn rows() -> Vec<Row> {
    let windows = crate::os_words::windows_words();
    Command::ALL
        .iter()
        .copied()
        .filter(|command| {
            command.key_id().is_none()
                && command.listed_when(windows)
                && !has_a_row_written(*command)
                && !has_a_system_key_row(*command)
                && !has_a_row_in_settings(*command)
        })
        .map(|command| Row {
            id: Box::leak(id_of_command(command).into_boxed_str()),
            words: command.title(),
            group: Group::More,
            make: nothing,
            binds: GENERIC_BINDS,
            rebindable: true,
            quiet: true,
            hint: 0,
            command: Some(command),
        })
        .collect()
}

/// The id of the row that was made for this command: none for a command that has a row written, and for one that the palette does not list here.
pub(crate) fn id_of(command: Command) -> Option<&'static str> {
    super::table::all().iter().find(|row| row.command == Some(command)).map(|row| row.id)
}
