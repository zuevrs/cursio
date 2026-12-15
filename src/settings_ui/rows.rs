//! The rows of the settings as doors of the palette (b3180): a row typed by its name in the palette opens Settings at its page and lights it.
//!
//! The list is `rows.tsv`: a line for each row of a page that holds settings, with the page, the group of advanced settings that the row sits behind (a dash when it is on the
//! page itself), the row's title and, in a fourth column that is written by hand, the short words a person may look for the row by besides its name (`synonyms`: at most six, separated
//! by commas, `calm::SYNONYMS_MOST`). The first three columns are not written by anybody: `window_tests/setting_doors.rs` makes it from the rows that the pages list (`SettingsView::searchable_plan`, the list that the
//! search of the window is made from) and turns red when the file is not what the pages say, so a row that a page gains has its door as soon as the file is made again
//! (`CURSIO_BLESS=1`, which the test says), and a row that a page loses loses its door the same way. A door is found by the NAME of the row; what a row is found by in Settings
//! (its words) is what the search of that window is for.
//!
//! The pages whose rows are a person's own things (projects, automations, plugins) or only say how things stand (Diagnostics, macOS permissions, Usage and limits) have no
//! doors: what they list has its words in the palette, or is no setting. The keys of the commands, which the Keyboard page lists one by one, are reached by the name of each command.

use super::{Page, mac_only, switches};
use crate::config::Config;
use std::sync::OnceLock;

/// One row of a page, as the palette goes to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Door {
    pub(crate) page: Page,
    /// The group of advanced settings that the row is behind, which opens with it (`SettingsView::expanded_advanced`).
    pub(crate) group: Option<&'static str>,
    /// The title, in English: the language layer says it in the window's words (`tr!`).
    pub(crate) title: &'static str,
    /// What else a person types for the row, as the table has it: words separated by commas (none for a row that its name finds well enough).
    pub(crate) synonyms: &'static str,
}

impl Door {
    /// The title of the page, in the window's words: what the line under the row says.
    pub(crate) fn page_title(&self) -> &'static str {
        self.page.title()
    }
}

/// The file, as the program has it.
#[cfg(not(test))]
fn table() -> &'static str {
    include_str!("rows.tsv")
}

/// The file, as a test has it: read from the source tree, so that the test that makes it again (`CURSIO_BLESS=1`) is seen by the next run without a build.
#[cfg(test)]
pub(super) fn table() -> &'static str {
    static TEXT: OnceLock<String> = OnceLock::new();
    TEXT.get_or_init(|| std::fs::read_to_string(crate::testkit::tree::root().join("src/settings_ui/rows.tsv")).expect("the table of doors is in the source tree"))
}

/// Every row of the table, in its order: the pages as the list of the settings shows them, and the rows as each page draws them.
pub(crate) fn doors() -> &'static [Door] {
    static ALL: OnceLock<Vec<Door>> = OnceLock::new();
    ALL.get_or_init(|| parse(table()))
}

/// What a person may type for the row of `page` called `title` besides its name, with the commas taken out (the search reads words): none where the table has no door for it
/// or no synonyms. The title is the one that the window says (a door keeps the English one), so a window in another language asks for the row by its English. One Russian text may be told by two English
/// texts that differ in their capitals only (the row `Interface style` and the View menu's `Interface Style`), and `i18n::source` gives the first of them: the capitals do not tell the door.
pub(super) fn synonyms_of(page: Page, title: &str) -> String {
    let english = crate::i18n::source(title);
    doors().iter().find(|door| door.page == page && door.title.eq_ignore_ascii_case(english)).map_or_else(String::new, |door| door.synonyms.replace(',', " "))
}

/// The lines of a table: `page`, `group`, `title` and the synonyms (the last may be left out), with a tab between them; a line that starts with `#` is a remark, and a line that names no page of the settings is no door.
pub(super) fn parse(table: &'static str) -> Vec<Door> {
    table
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| {
            let mut cells = line.split('\t');
            let (page, group, title) = (cells.next()?, cells.next()?, cells.next()?);
            let synonyms = cells.next().unwrap_or("");
            let page = Page::ALL.iter().copied().find(|known| known.name() == page)?;
            Some(Door { page, group: (group != "-").then_some(group), title, synonyms })
        })
        .collect()
}

/// The rows that a command written by hand is the door to already (`Change cursor style`, `Change cursor blink interval`, `Change option key behavior`): a second line for the same
/// row would be two lines for one thing.
pub(super) const HAS_ITS_OWN: [(Page, &str); 3] = [(Page::Terminal, "Cursor"), (Page::Terminal, "Blink interval"), (Page::Terminal, "Option as Meta")];

/// The row that each switch of the table (`switches::SWITCHES`) is drawn on: the id of the switch, and the title of its row on the switch's own page, as `rows.tsv` has it (a Mac's words). The
/// list is `rows_of_switches.tsv`. A switch is bound to its row by this and not by the words that the two share: the palette names a switch as it names a command (`Enable minimum contrast`)
/// and the page names its row as it reads to a person (`Make hard-to-read colours readable`), and words that two names share do not make them one thing: the row `Bold and italic` (the weights of
/// the font) has every word of `forcing of bold and italic styles` that it shares with it, and is not the row of that switch, while `Ligatures` has one word of `font ligatures` and is. A switch
/// that the file does not have a line for is told by `tests/switch_rows.rs`, which says the row that the page draws it on.
pub(super) fn its_rows() -> &'static [(&'static str, &'static str)] {
    static ALL: OnceLock<Vec<(&'static str, &'static str)>> = OnceLock::new();
    ALL.get_or_init(|| include_str!("rows_of_switches.tsv").lines().filter(|line| !line.is_empty() && !line.starts_with('#')).filter_map(|line| line.split_once('\t')).collect())
}

/// The rows that hold two switches of the table on purpose: the two keys of Secure Keyboard Entry are one choice on the page (`terminal_page.rs`), and each keeps its command in the palette.
#[cfg(test)]
pub(super) const TWO_SWITCHES: [(Page, &str); 1] = [(Page::Terminal, "Secure Keyboard Entry")];

/// The switches whose row keeps its own door although the switch is drawn on it: the switch is one of several controls of the row and not the row's own, so its command is no door to the
/// row. The fade of the panes has the switch of the window's fade beside its choices (`pane_rows.rs`), and `Enable fade inactive window` does not open the row.
pub(super) const STAYS_LISTED: [&str; 1] = ["fade-window-inactive"];

/// The row of the page that `switch` is drawn on, in the table of doors: none for a switch that `its_rows` has no line for, or whose row the table of doors does not have.
pub(crate) fn row_of(switch: &switches::Switch) -> Option<&'static Door> {
    let (_, title) = its_rows().iter().find(|(id, _)| *id == switch.id)?;
    doors().iter().find(|door| door.page == switch.page && door.title == *title)
}

/// Whether a switch of the palette (`Enable bell`) is drawn on this row of `page` already: the command acts on the row at once, so a line that only opened the page at it would be two lines
/// for one thing (two ways in to one command). Only the row that a switch is bound to (`row_of`) is covered, and only on the page that the switch is on.
pub(super) fn covered_by_a_switch(page: Page, title: &str) -> bool {
    switches::SWITCHES.iter().filter(|switch| !STAYS_LISTED.contains(&switch.id)).any(|switch| row_of(switch).is_some_and(|door| door.page == page && door.title == title))
}

/// The doors that no command is the door to already, for a window of this system: a row that only a Mac's page draws has none where the page is a Windows one.
pub(crate) fn listed() -> Vec<&'static Door> {
    static OPEN: OnceLock<Vec<Door>> = OnceLock::new();
    let open = OPEN.get_or_init(|| {
        doors().iter().copied().filter(|door| !HAS_ITS_OWN.contains(&(door.page, door.title)) && !covered_by_a_switch(door.page, door.title)).collect()
    });
    let windows = mac_only::hides_rows();
    open.iter().filter(|door| !mac_only::absent_on(windows, door.page, door.title)).collect()
}

/// The doors of `listed` for a window that has this config: a row that its page leaves out for the settings the window has has no door either, so that a row typed by its name never takes Settings to a
/// row that is not there (the row `Menu bar click` is drawn only while Cursio has an icon in the menu bar, and a row that hangs on another setting is drawn only while that stands: `hung::HUNG`).
pub(crate) fn listed_for(config: &Config) -> Vec<&'static Door> {
    let no_icon_to_click = !super::general_page::menu_bar_click_applies(config);
    listed()
        .into_iter()
        .filter(|door| !(no_icon_to_click && door.page == Page::Shortcuts && door.title == MENU_CLICK_ROW))
        .filter(|door| super::hung::drawn(config, door.page, door.title))
        .collect()
}

/// The rows of the settings that were renamed or joined, as `(the older title, the title of the row now)`: a person who knows the older name types it whole in the search of the settings and in the
/// palette, and each of them finds the row (`window_tests/older_titles_found.rs`, `palette/renamed_doors_tests.rs`). A row that is renamed again gains a line here, and where its door is not found
/// by the older name, the name goes among its synonyms in `rows.tsv`.
#[cfg(test)]
pub(crate) const RENAMED: &[(&str, &str)] = &[
    ("Reduce motion", "Animation style"),
    ("Weight", "Stroke weight"),
    ("Thicker text", "Stroke weight"),
    ("Thinner text", "Stroke weight"),
    ("Force bold and italic styles", "Bold and italic"),
    ("Density", "Compact layout"),
    ("Pane style", "Compact layout"),
    ("Bar when the list is away", "Tab list"),
    ("Show thinking", "Thread detail"),
    ("Calls in a Thread", "Thread detail"),
    ("Hide calls", "Thread detail"),
    ("Window log", "Logs"),
    ("New scheme", "Scheme editor"),
    // Mended to the new fact: the lines of the note are drawn only while the note is on, so a person who types the old title of one comes to the switch that holds them all.
    ("Tell it where it is", "Start note"),
    ("Tell the agent where it runs", "Thread briefing"),
    ("Tell a Thread\u{2019}s agent where it runs", "Thread briefing"),
    // The helpers are workers, and the two caps are named for them.
    ("Helpers", "Workers"),
    ("Levels down", "Worker depth"),
    ("Agents each", "Workers per agent"),
    // The rows of the Appearance page that were joined or given a shorter name (the quiet pages): each older title, typed whole, finds the row that has its words now.
    ("Activity in tabs", "Tab status"),
    ("Words on tabs", "Tab status"),
    ("Programs in Activity", "Programs in list"),
    ("Line per pane", "Busy pane lines"),
    ("Fill the strip", "Stretch tabs"),
    ("Window follows list", "Resize with list"),
    ("Tint with theme", "Tint bars"),
    ("Extended light palette", "Extended palette"),
    ("Extended dark palette", "Extended palette"),
    ("Bell", "Bell banner"),
    ("Visual bell", "Bell flash"),
    ("Exit code", "Exit code banner"),
    ("Limit resets", "Limit reset banner"),
    ("Build", "Version"),
    // The row that puts Cursio into the agents said Bring in; the palette and the first screen say Set up. Mended to the new fact: it is the first line of the card of the list of agents now, a line of
    // the list and no row of the page, so the older title finds the list that holds it.
    ("Bring in agents", "Agents on this computer"),
    // The Terminal and Keyboard pages: the menu of completions, the key that answers the agents that wait, and the keys of the panes, which one voice now names.
    ("Tab menu", "Completion menu"),
    ("Answer agents", "Answer waiting agents"),
    // The rows at the foot of Agents and About say how far they go in three words (`calm.rs`), and the sheets that they open say it in full: every older name of a row is found by the synonyms of `rows.tsv`.
    ("Take Cursio out", "Remove from agents"),
    ("Take Cursio out of agents", "Remove from agents"),
    ("Remove Cursio", "Remove from Mac"),
    ("Remove Cursio from this Mac", "Remove from Mac"),
];

/// The title of the row of the Keyboard page that is drawn only while Cursio has an icon in the menu bar (`general_page::menu_bar_click_applies`), in English as the table has it.
const MENU_CLICK_ROW: &str = tr_const!("Menu bar click");
