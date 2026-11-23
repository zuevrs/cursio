//! The rows of the settings as doors of the palette (b3180): a row typed by its name in the palette opens Settings at its page and lights it.
//!
//! The list is `rows.tsv`: a line for each row of a page that holds settings, with the page, the group of advanced settings that the row sits behind (a dash when it is on the
//! page itself) and the row's title. Nobody writes it: `window_tests/setting_doors.rs` makes it from the rows that the pages list (`SettingsView::searchable_plan`, the list that the
//! search of the window is made from) and turns red when the file is not what the pages say, so a row that a page gains has its door as soon as the file is made again
//! (`CURSIO_BLESS=1`, which the test says), and a row that a page loses loses its door the same way. A door is found by the NAME of the row; what a row is found by in Settings
//! (its words) is what the search of that window is for.
//!
//! The pages whose rows are a person's own things (projects, automations, plugins) or only say how things stand (Diagnostics, macOS permissions, Places, Usage and limits) have no
//! doors: what they list has its words in the palette, or is no setting. The keys of the commands, which the Keyboard page lists one by one, are reached by the name of each command.

use super::{Page, mac_only, switches};
use std::sync::OnceLock;

/// One row of a page, as the palette goes to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Door {
    pub(crate) page: Page,
    /// The group of advanced settings that the row is behind, which opens with it (`SettingsView::expanded_advanced`).
    pub(crate) group: Option<&'static str>,
    /// The title, in English: the language layer says it in the window's words (`tr!`).
    pub(crate) title: &'static str,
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
    TEXT.get_or_init(|| std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/src/settings_ui/rows.tsv")).expect("the table of doors is in the source tree"))
}

/// Every row of the table, in its order: the pages as the list of the settings shows them, and the rows as each page draws them.
pub(crate) fn doors() -> &'static [Door] {
    static ALL: OnceLock<Vec<Door>> = OnceLock::new();
    ALL.get_or_init(|| parse(table()))
}

/// The lines of a table: `page`, `group` and `title`, with a tab between them; a line that starts with `#` is a remark, and a line that names no page of the settings is no door.
pub(super) fn parse(table: &'static str) -> Vec<Door> {
    table
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| {
            let mut cells = line.split('\t');
            let (page, group, title) = (cells.next()?, cells.next()?, cells.next()?);
            let page = Page::ALL.iter().copied().find(|known| known.name() == page)?;
            Some(Door { page, group: (group != "-").then_some(group), title })
        })
        .collect()
}

/// The rows that a command written by hand is the door to already (`Change cursor style`, `Change cursor blink interval`, `Change option key behavior`): a second line for the same
/// row would be two lines for one thing.
pub(super) const HAS_ITS_OWN: [(Page, &str); 3] = [(Page::Terminal, "Shape"), (Page::Terminal, "Blink interval"), (Page::Terminal, "Option as Meta")];

/// Whether a switch of the palette (`set bell`) is this row already: the command acts on the row at once, so a line that only opened the page at it would be two lines for one thing. The
/// names that the table of switches gives are the words of the row's own title, with some left out or put around (`generated titles` for `Prefer generated titles`), so the row is
/// covered when all the words of the shorter of the two are among the words of the longer; one word alone covers only a row of that one word (`Show` is not `show thinking`).
pub(super) fn covered_by_a_switch(title: &str) -> bool {
    let words = |text: &str| text.to_lowercase().split_whitespace().map(str::to_string).collect::<Vec<String>>();
    let row = words(title);
    switches::SWITCHES.iter().any(|switch| {
        let named = words(switch.named);
        let (short, long) = if named.len() <= row.len() { (&named, &row) } else { (&row, &named) };
        (short.len() >= 2 || short == long) && short.iter().all(|word| long.contains(word))
    })
}

/// The doors that no command is the door to already, for a window of this system: a row that only a Mac's page draws has none where the page is a Windows one.
pub(crate) fn listed() -> Vec<&'static Door> {
    static OPEN: OnceLock<Vec<Door>> = OnceLock::new();
    let open = OPEN.get_or_init(|| {
        doors().iter().copied().filter(|door| !HAS_ITS_OWN.contains(&(door.page, door.title)) && !covered_by_a_switch(door.title)).collect()
    });
    let windows = mac_only::hides_rows();
    open.iter().filter(|door| !mac_only::absent_on(windows, door.page, door.title)).collect()
}
