//! The rows of the Appearance page that stand behind its first card, in folds that each have a name and a count (`Icons (6)`), as the Terminal page has them (`terminal_folds.rs`), where there was
//! one `Advanced` of thirty-four rows with the names of the groups inside it. A row is in the fold that its name says (`Fold::rows`); a row that no list names (the rows that a plugin's scene adds) stays
//! with the group it is drawn in (`Fold::groups`, the heads of `appearance_items`). Nothing was taken away: a row is where it was in the order of the page, and only the line over it is another.
//!
//! Three things know the folds: the page (`calm_appearance_page`), the table that a search reads (`plan`: a row is in the fold its name says, and one that no list names is in the fold of the row
//! before it) and the rule of which of them open by themselves (`folds_set`).

use super::*;
use crate::config::Config;

/// The folds of the page, by the names that the scripts and the search know them by (`settings-advanced-ID`).
pub(super) const ICONS_ID: &str = "appearance-icons";
pub(super) const TABS_ID: &str = "appearance-tabs";
pub(super) const SIDEBAR_ID: &str = "appearance-sidebar";
pub(super) const WINDOW_ID: &str = "appearance-window";
pub(super) const TEXT_ID: &str = "appearance-text";
pub(super) const SCHEMES_ID: &str = "appearance-schemes";
pub(super) const IMPORT_ID: &str = "appearance-import";

/// One fold of the page: what its line says, the heads of the groups of rows that stand in it, the rows that stand in it wherever the page draws them, and what of the file its rows hold.
#[derive(Clone, Copy)]
pub(super) struct Fold {
    pub(super) id: &'static str,
    pub(super) title: &'static str,
    /// The heads of `appearance_items` (in English: they are told in the window's language where they are compared) whose rows stand in this fold, in the order that the page draws them.
    pub(super) groups: &'static [&'static str],
    /// The rows and blocks that stand in this fold, by their names (in English), whatever head the page draws them under (the looks of the colour schemes stand under the head of the toolbar).
    pub(super) rows: &'static [&'static str],
    /// Whether anything that the rows of this fold hold was set to something else than the usual one, as the file says it.
    is_set: fn(&Config) -> bool,
}

/// The folds, in the order that their lines stand on the page: what a person looks for most (the pictures of the tabs, how the tabs and the list behave, the window and its text), then the looks and
/// the import. Every row behind the first card is in one of them, and none holds more than eight (`settings_kit_rules::CARD_ROWS`): the groups that the page had are one fold each, but for the
/// window's, which is two.
pub(super) static FOLDS: [Fold; 7] = [
    Fold {
        id: ICONS_ID,
        title: tr_const!("Icons"),
        groups: &[tr_const!("Icons")],
        rows: &[tr_const!("Agent icons"), tr_const!("Tab icon color"), tr_const!("Shell icons"), tr_const!("File icons"), tr_const!("Bot avatars"), tr_const!("Tab icon tint"), tr_const!("Tab icon count")],
        is_set: icons_are_set,
    },
    Fold {
        id: TABS_ID,
        title: tr_const!("Tabs"),
        groups: &[tr_const!("Tab behavior")],
        rows: &[tr_const!("Programs in list"), tr_const!("Busy pane lines"), tr_const!("Stretch tabs"), tr_const!("Tab numbers"), tr_const!("Tab icon bounce")],
        is_set: tabs_are_set,
    },
    Fold {
        id: SIDEBAR_ID,
        title: tr_const!("Sidebar"),
        groups: &[tr_const!("Tab list")],
        rows: &[
            tr_const!("Tab details"),
            tr_const!("Resize with list"),
            tr_const!("Wheel switches tabs"),
            tr_const!("Back and forward"),
            tr_const!("Model under Threads"),
            tr_const!("Project order"),
            tr_const!("Button order"),
            tr_const!("Sidebar text size"),
        ],
        is_set: sidebar_is_set,
    },
    Fold {
        id: WINDOW_ID,
        title: tr_const!("Window"),
        groups: &[tr_const!("Window style"), tr_const!("Toolbar and pane heads")],
        rows: &[
            tr_const!("Glass amount"),
            tr_const!("Buttons"),
            tr_const!("Thread background"),
            tr_const!("Pane glass"),
            tr_const!("Tint bars"),
            tr_const!("Animation style"),
            tr_const!("Toolbar"),
            tr_const!("Pane head"),
        ],
        is_set: window_is_set,
    },
    Fold {
        id: TEXT_ID,
        title: tr_const!("Text"),
        groups: &[tr_const!("Size and text")],
        rows: &[tr_const!("Interface font"), tr_const!("Text contrast"), tr_const!("Text smoothing"), tr_const!("Diff colors")],
        is_set: text_is_set,
    },
    Fold {
        id: SCHEMES_ID,
        title: tr_const!("Color schemes"),
        groups: &[],
        rows: &[tr_const!("Scheme editor"), tr_const!("Color schemes"), tr_const!("Extended palette"), tr_const!("Your schemes")],
        is_set: schemes_are_set,
    },
    Fold { id: IMPORT_ID, title: tr_const!("Import"), groups: &[tr_const!("Import")], rows: &[tr_const!("Import theme"), tr_const!("Import settings")], is_set: imports_are_set },
];

/// The names of all the folds, in the order of the page: a test that goes to a row behind a fold opens them all.
#[cfg(test)]
pub(super) fn ids() -> Vec<&'static str> {
    FOLDS.iter().map(|fold| fold.id).collect()
}

fn icons_are_set(config: &Config) -> bool {
    let start = Config::default();
    config.agent_icons != start.agent_icons
        || config.bot_icons != start.bot_icons
        || config.tab_icon_colour != start.tab_icon_colour
        || config.shell_icons != start.shell_icons
        || config.file_icons != start.file_icons
        || config.tab_icon_tint != start.tab_icon_tint
        || config.tab_icon_count != start.tab_icon_count
}

fn tabs_are_set(config: &Config) -> bool {
    let start = Config::default();
    config.activity_idle != start.activity_idle
        || config.activity_each_process != start.activity_each_process
        || config.tabs_fill != start.tabs_fill
        || config.tab_numbers != start.tab_numbers
        || config.tab_bounce != start.tab_bounce
}

fn sidebar_is_set(config: &Config) -> bool {
    let start = Config::default();
    config.tab_facts != start.tab_facts
        || config.window_follows_list != start.window_follows_list
        || config.tabs_wheel != start.tabs_wheel
        || config.nav_buttons != start.nav_buttons
        || config.list_rows != start.list_rows
        || config.project_order != start.project_order
        || config.list_buttons != start.list_buttons
        || config.sidebar_text_size != start.sidebar_text_size
}

fn window_is_set(config: &Config) -> bool {
    let start = Config::default();
    config.glass_amount != start.glass_amount
        || config.pane_glass != start.pane_glass
        || config.tint_with_theme != start.tint_with_theme
        || config.animation_style != start.animation_style
        || config.chrome_shows() != start.chrome_shows()
        || config.pane_head != start.pane_head
        || config.thread_background != start.thread_background
}

fn text_is_set(config: &Config) -> bool {
    let start = Config::default();
    config.ui_font != start.ui_font || config.text_contrast != start.text_contrast || config.font_smoothing != start.font_smoothing || config.diff_colours != start.diff_colours
}

/// The looks themselves (the schemes of each mode, the person's own) are blocks that say what is chosen in their own words and are not read here, as they never were: nothing in the file is
/// kept by a row of this fold that is not already said by its blocks.
fn schemes_are_set(_config: &Config) -> bool {
    false
}

/// The import is an act and holds no setting.
fn imports_are_set(_config: &Config) -> bool {
    false
}

/// The folds that hold something that was set, as the file says it, in the order of the page: they are open when the page is, so that what a person chose is not behind a line.
pub(super) fn folds_set(config: &Config) -> Vec<&'static str> {
    FOLDS.iter().filter(|fold| (fold.is_set)(config)).map(|fold| fold.id).collect()
}

/// The fold of a row or a block by its name, as the page says it (in the window's language), if a fold holds it wherever it is drawn.
fn fold_named(title: &str) -> Option<usize> {
    FOLDS.iter().position(|fold| fold.rows.iter().any(|name| tr!(*name) == title))
}

/// The fold that holds the group with this head (the head as the page says it, in the window's language), if a fold does.
fn fold_of(head: &str) -> Option<usize> {
    FOLDS.iter().position(|fold| fold.groups.iter().any(|name| tr!(*name) == head))
}

/// One line of the table that a search reads: its name, what it says, the words that find it and the fold it is in.
type Plan = (&'static str, String, &'static str, Option<&'static str>);

/// The table of the page for the search, in the order the page draws it: the entries called `first`, in that order, outside the folds, then the others fold by fold in the order of `FOLDS`, each in the
/// fold that its name says, or in the fold of the entry before it where no list names it (the rows that a plugin's scene adds stand right after the row of the background).
pub(super) fn plan(entries: Vec<Plan>, first: &[&'static str]) -> Vec<Plan> {
    let mut rest = entries;
    let mut page = Vec::new();
    for title in first {
        let title = tr!(*title);
        if let Some(at) = rest.iter().position(|(entry, ..)| *entry == title) {
            page.push(rest.remove(at));
        }
    }
    let mut at = 0;
    let mut folded = Vec::new();
    for (title, detail, words, _) in rest {
        at = fold_named(title).unwrap_or(at);
        folded.push((title, detail, words, Some(FOLDS[at].id)));
    }
    folded.sort_by_key(|(.., fold)| fold.and_then(|id| FOLDS.iter().position(|one| one.id == id)).unwrap_or(0));
    page.extend(folded);
    page
}

impl SettingsView {
    /// The page as `items` has it, with the rows called `first` taken out of where they stand and put in one card at the top, in that order, and every other row in the fold of its group (`FOLDS`),
    /// in the order and under the heads it had: where a fold holds more than one group the head of each stays over its rows, as the quiet name of them. A head that has no row left under it goes, and
    /// so does a fold that has none. A row that no fold names stays with the group before it.
    pub(super) fn calm_appearance_page(&self, items: Vec<Item>, first: &[&'static str], cx: &mut Context<Self>) -> Vec<Item> {
        let mut rest = items;
        let mut top = Vec::new();
        for title in first {
            let title = tr!(*title);
            if let Some(at) = rest.iter().position(|item| long_pages::called(item, title)) {
                top.push(rest.remove(at));
            }
        }
        let mut inside: Vec<Vec<Item>> = FOLDS.iter().map(|_| Vec::new()).collect();
        let mut at = 0;
        let mut waiting: Option<&'static str> = None;
        for item in rest {
            if let Item::Heading(head) = item {
                at = fold_of(head).unwrap_or(at);
                waiting = Some(head);
                continue;
            }
            if matches!(item, Item::Row(_) | Item::Pointer(_) | Item::Block { .. }) {
                let named = long_pages::title_of(&item).and_then(fold_named);
                let place = named.unwrap_or(at);
                let head = waiting.take();
                // A group that has the name of its fold is the fold: its head over the first rows would say the name twice. A row that stands in a fold by its name has no head over it.
                if let Some(head) = head.filter(|head| named.is_none() && FOLDS[place].groups.len() > 1 && *head != tr!(FOLDS[place].title)) {
                    inside[place].push(long_pages::section(head, &self.theme));
                }
                inside[place].push(item);
                continue;
            }
            inside[at].push(item);
        }
        // The miniature of the window stands over the first card: what its rows choose is drawn on it as it is chosen (`miniature.rs`).
        let mut page = vec![self.appearance_scene()];
        page.extend(long_pages::lined(top));
        for (fold, rows) in FOLDS.iter().zip(inside) {
            let rows = long_pages::lined(rows);
            if calm::rows_in(&rows) > 0 {
                page.push(self.calm_fold(calm::MoreFold { id: fold.id }, fold.title, rows, cx));
            }
        }
        page
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn one(change: impl Fn(&mut Config)) -> Vec<&'static str> {
        let mut config = Config::default();
        change(&mut config);
        folds_set(&config)
    }

    /// A setting of the rows of a fold opens that fold and no other, and the usual settings open none.
    #[test]
    fn a_setting_opens_the_fold_that_its_row_stands_in_and_no_other() {
        assert!(folds_set(&Config::default()).is_empty(), "nothing is set");
        assert_eq!(one(|c| c.agent_icons = crate::config::AgentIcons::Colour), [ICONS_ID]);
        assert_eq!(one(|c| c.bot_icons = crate::config::AgentIcons::Colour), [ICONS_ID]);
        assert_eq!(one(|c| c.tabs_fill = !c.tabs_fill), [TABS_ID]);
        assert_eq!(one(|c| c.sidebar_text_size = Some(15)), [SIDEBAR_ID]);
        assert_eq!(one(|c| c.pane_head = crate::config::PaneHeadShows::Hidden), [WINDOW_ID]);
        assert_eq!(one(|c| c.text_contrast = crate::config::TextContrast::Higher), [TEXT_ID]);
        assert_eq!(one(|c| c.diff_colours = crate::config::DiffColours::ColourBlind), [TEXT_ID]);
    }

    /// Two folds that hold something that was set are both open, in the order of the page.
    #[test]
    fn folds_that_hold_something_set_open_together_in_the_order_of_the_page() {
        let both = one(|c| {
            c.text_contrast = crate::config::TextContrast::Higher;
            c.tab_numbers = !c.tab_numbers;
            c.file_icons = crate::config::FileIcons::Colour;
        });
        assert_eq!(both, [ICONS_ID, TABS_ID, TEXT_ID]);
    }

    /// The table that a search reads puts each row in the fold its name says, a row that no list names in the fold of the row before it, and leaves the rows of the first card outside the folds.
    #[test]
    fn the_table_of_a_search_puts_a_row_in_the_fold_of_its_name_or_of_the_row_before_it() {
        let row = |title: &'static str| (title, String::new(), "words", None);
        let table = plan(
            vec![row(tr!("Agent icons")), row(tr!("Pane head")), row(tr!("Scene parallax")), row(tr!("Color schemes")), row(tr!("Import theme")), row(tr!("Theme"))],
            &[tr_const!("Theme")],
        );
        let folds: Vec<(&str, Option<&str>)> = table.iter().map(|(title, _, _, fold)| (*title, *fold)).collect();
        assert_eq!(
            folds,
            [
                (tr!("Theme"), None),
                (tr!("Agent icons"), Some(ICONS_ID)),
                (tr!("Pane head"), Some(WINDOW_ID)),
                (tr!("Scene parallax"), Some(WINDOW_ID)),
                (tr!("Color schemes"), Some(SCHEMES_ID)),
                (tr!("Import theme"), Some(IMPORT_ID)),
            ]
        );
    }

    /// Every fold has a name of its own and something to hold, and no group is in two folds: a row is behind one line only.
    #[test]
    fn every_fold_has_a_name_and_no_group_or_row_is_in_two_folds() {
        let mut seen: Vec<&str> = Vec::new();
        let mut names: Vec<&str> = Vec::new();
        for fold in &FOLDS {
            assert!(!fold.title.is_empty() && !(fold.groups.is_empty() && fold.rows.is_empty()), "{}", fold.id);
            assert!(!names.contains(&fold.id), "{} is the name of two folds", fold.id);
            names.push(fold.id);
            for name in fold.groups.iter().chain(fold.rows) {
                assert!(!seen.contains(name), "{name} is in two folds");
                seen.push(name);
            }
        }
        assert_eq!(ids().len(), FOLDS.len());
    }
}
