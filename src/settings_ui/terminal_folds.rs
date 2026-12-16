//! The rows of the Terminal page, in folds that each have a name and a count (`Pasting and links (6)`), as the Notifications page has them, where there was one `More` of eighty rows with the names
//! of the groups inside it. A fold holds whole groups of rows, in the order the page draws them (`terminal_items`): where it holds more than one group the names of the groups stay inside it, quiet,
//! over their rows. Nothing was moved from one group to another, so a row is where it was and only the line over it is another. The folds stand in five tabs (`terminal_tabs`), each tab with the
//! folds that its name says; the first of them are open when the page is entered and the others are shut.
//!
//! Three things know the folds: the page (`calm_folded_page`), the table that a search reads (`plan`: a mark of each group's name stands in it where the page's head does, so a row of the table is
//! in the fold of the last mark before it) and the rule of which of them open by themselves (`folds_set`).

use super::*;

/// The folds of the page, by the names that the scripts and the search know them by (`settings-advanced-ID`).
pub(super) const PASTING_ID: &str = "terminal-pasting";
pub(super) const KEYS_ID: &str = "terminal-keys";
pub(super) const DISPLAY_ID: &str = "terminal-display";
pub(super) const SCROLLING_ID: &str = "terminal-scrolling";
pub(super) const COMMANDS_ID: &str = "terminal-commands";
pub(super) const FONT_ID: &str = "terminal-font";
pub(super) const CODE_ID: &str = "terminal-code";
pub(super) const CURSOR_ID: &str = "terminal-cursor";
pub(super) const COLORS_ID: &str = "terminal-colors";
pub(super) const PANES_ID: &str = "terminal-panes";
pub(super) const HISTORY_ID: &str = "terminal-history";

/// One fold of the page: what its line says, the heads of the groups of rows that stand in it, and which settings of the file its rows hold.
#[derive(Clone, Copy)]
pub(super) struct Fold {
    pub(super) id: &'static str,
    pub(super) title: &'static str,
    /// The heads of `terminal_items` (in English: they are told in the window's language where they are compared) whose rows stand in this fold, in the order that the page draws them.
    pub(super) groups: &'static [&'static str],
    /// Copies into the first config the settings of the second that the rows of this fold hold (a row of a pane's own, which is another table of the file, is not among them: it is read where the
    /// page asks what is set, `advanced_set`, as far as the page has always read it).
    own: fn(&mut Config, &Config),
}

/// The folds, in the order that their lines stand on the page: tab by tab (`terminal_tabs::TABS` says which tab holds which), the order of use inside a tab. Every group is in one of them. A group's name stays over its rows only
/// where a fold holds more than one group (`Terminal font` and `Spacing and weight` in `Font`, `Copy and paste` and `Trusted links` in `Pasting and links`).
pub(super) static FOLDS: [Fold; 11] = [
    Fold { id: FONT_ID, title: tr_const!("Font"), groups: &[tr_const!("Terminal font"), tr_const!("Spacing and weight")], own: font },
    Fold { id: CODE_ID, title: tr_const!("Code"), groups: &[tr_const!("Code")], own: code },
    Fold { id: CURSOR_ID, title: tr_const!("Cursor"), groups: &[tr_const!("Cursor")], own: cursor },
    Fold { id: PASTING_ID, title: tr_const!("Pasting and links"), groups: &[tr_const!("Copy and paste"), tr_const!("Trusted links")], own: pasting },
    Fold { id: KEYS_ID, title: tr_const!("Keys"), groups: &[tr_const!("Keyboard")], own: keys },
    Fold { id: SCROLLING_ID, title: tr_const!("Scrolling"), groups: &[tr_const!("Scrolling")], own: scrolling },
    Fold { id: COMMANDS_ID, title: tr_const!("Commands"), groups: &[tr_const!("Commands")], own: commands },
    Fold { id: COLORS_ID, title: tr_const!("Colors"), groups: &[tr_const!("Pane colors"), tr_const!("Selection")], own: colors },
    Fold { id: DISPLAY_ID, title: tr_const!("Display"), groups: &[tr_const!("Display")], own: display },
    Fold { id: PANES_ID, title: tr_const!("Panes"), groups: &[tr_const!("Panes"), tr_const!("Active pane"), tr_const!("Pane surface")], own: panes },
    Fold { id: HISTORY_ID, title: tr_const!("History"), groups: &[tr_const!("History")], own: history },
];

/// The names of all the folds, in the order of the page.
pub(super) fn ids() -> Vec<&'static str> {
    FOLDS.iter().map(|fold| fold.id).collect()
}

fn pasting(to: &mut Config, from: &Config) {
    let (to, from) = (&mut to.terminal, &from.terminal);
    to.copy_on_select = from.copy_on_select;
    to.copy_flash = from.copy_flash;
    to.paste_confirm = from.paste_confirm;
    to.app_links = from.app_links;
    to.web_links = from.web_links;
}

fn keys(to: &mut Config, from: &Config) {
    let (to, from) = (&mut to.terminal, &from.terminal);
    to.option_as_meta = from.option_as_meta;
    to.option_key = from.option_key;
    to.alt_click_moves_cursor = from.alt_click_moves_cursor;
}

fn display(to: &mut Config, from: &Config) {
    let (to, from) = (&mut to.terminal, &from.terminal);
    to.terminal_min_contrast = from.terminal_min_contrast;
    to.tab_title = from.tab_title;
    to.force_palette = from.force_palette;
    to.padding = from.padding;
    to.padding_x = from.padding_x;
    to.padding_y = from.padding_y;
}

fn scrolling(to: &mut Config, from: &Config) {
    let (to, from) = (&mut to.terminal, &from.terminal);
    to.scrollback = from.scrollback;
    to.scroll_speed = from.scroll_speed;
    to.smooth_scroll = from.smooth_scroll;
    to.overscroll = from.overscroll;
    to.scrollbar = from.scrollbar;
}

fn commands(to: &mut Config, from: &Config) {
    let (to, from) = (&mut to.terminal, &from.terminal);
    to.suggest = from.suggest;
    to.tab_menu = from.tab_menu;
    to.shell_integration = from.shell_integration;
    to.command_blocks = from.command_blocks;
    to.transient_prompts = from.transient_prompts;
    to.remote_echo = from.remote_echo;
}

fn font(to: &mut Config, from: &Config) {
    let (to, from) = (&mut to.font, &from.font);
    to.family = from.family.clone();
    to.family_named = from.family_named;
    to.size = from.size;
    to.fallback = from.fallback.clone();
    to.ligatures = from.ligatures;
    to.line_height = from.line_height;
    to.weight = from.weight;
    to.style = from.style.clone();
    to.cell_width = from.cell_width;
    to.thicken = from.thicken;
    to.thin = from.thin;
    to.stroke_weight = from.stroke_weight;
    to.force_styles = from.force_styles;
    to.bold_italic = from.bold_italic;
}

fn code(to: &mut Config, from: &Config) {
    let (to, from) = (&mut to.font, &from.font);
    to.code_family = from.code_family.clone();
    to.code_size = from.code_size;
}

fn cursor(to: &mut Config, from: &Config) {
    let (to, from) = (&mut to.terminal, &from.terminal);
    to.cursor_shape = from.cursor_shape;
    to.cursor_blink = from.cursor_blink;
    to.cursor_blink_speed = from.cursor_blink_speed;
    to.cursor_blink_interval = from.cursor_blink_interval;
    to.cursor_fade = from.cursor_fade;
    to.cursor_trail = from.cursor_trail;
    to.cursor_trail_style = from.cursor_trail_style;
    to.cursor_glow = from.cursor_glow;
    to.cursor_glide = from.cursor_glide;
}

fn colors(to: &mut Config, from: &Config) {
    let (to, from) = (&mut to.terminal, &from.terminal);
    to.match_program_background = from.match_program_background;
    to.match_program_head = from.match_program_head;
    to.padding_colour = from.padding_colour;
    to.display_p3 = from.display_p3;
    to.selection_round = from.selection_round;
    to.selection_bg = from.selection_bg;
    to.selection_fg = from.selection_fg;
    to.selection_reverse = from.selection_reverse;
}

/// The settings of the panes that the fold holds are not in `[terminal]` (a pane's own are another table of the file, and are read where the page asks what is set, `advanced_set`).
fn panes(_to: &mut Config, _from: &Config) {}

fn history(to: &mut Config, from: &Config) {
    let (to, from) = (&mut to.terminal, &from.terminal);
    to.history_file = from.history_file.clone();
    to.scrollback_saved = from.scrollback_saved;
    to.pane_tape = from.pane_tape;
    to.recent_paths = from.recent_paths;
}

/// The folds that hold something that was set, as the file says it, in the order of the page: they are open when the page is, so that what a person chose is not behind a line. What counts is
/// what has always counted for the Terminal page (`long_pages::terminal_more_is_set`: what another page shows is left out); here it is told fold by fold, by
/// the defaults with only the settings of that fold put in. A setting that no fold names (a key that was added to the file and to no fold) opens them all, as the one `More` it was in did.
pub(super) fn folds_set(config: &Config) -> Vec<&'static str> {
    if !long_pages::terminal_more_is_set(config) {
        return Vec::new();
    }
    let start = Config::default();
    let mut open = Vec::new();
    for fold in &FOLDS {
        let mut only = start.clone();
        (fold.own)(&mut only, config);
        if long_pages::terminal_more_is_set(&only) {
            open.push(fold.id);
        }
    }
    let mut left = config.clone();
    for fold in &FOLDS {
        (fold.own)(&mut left, &start);
    }
    if long_pages::terminal_more_is_set(&left) { ids() } else { open }
}

/// One line of the table that a search reads: its name, what it says, the words that find it and the fold it is in.
type Plan = (&'static str, String, &'static str, Option<&'static str>);

/// What the words of a mark have (a character that no row's words hold): it is no row, it says that the group named so begins here.
const GROUP_MARK: &str = "\u{1}";

/// The mark of a group in the table of the page, where the page has its head: the rows that follow it, up to the next mark, are the rows of that group.
pub(super) fn group(title: &'static str) -> Plan {
    (title, String::new(), GROUP_MARK, None)
}

/// The fold that holds the group with this head (the head as the page says it, in the window's language), if a fold does.
fn fold_of(head: &str) -> Option<&'static Fold> {
    FOLDS.iter().find(|fold| fold.groups.iter().any(|name| tr!(*name) == head))
}

/// The table of the page for the search, in the order the page draws it: the entries that stand in no group (the sample at the head of the page) first, then the others fold by fold in the order of `FOLDS`
/// (the order of the lines on the page, which is not the order of the groups in the table), the rows of one fold in the order they had, each in the fold of the group that it stands in. The marks of the
/// groups are taken out.
pub(super) fn plan(entries: Vec<Plan>) -> Vec<Plan> {
    let mut page = Vec::new();
    let mut at: Option<&'static Fold> = None;
    for (title, detail, words, _) in entries {
        if words == GROUP_MARK {
            at = fold_of(title).or(at);
            continue;
        }
        page.push((title, detail, words, at.map(|fold| fold.id)));
    }
    // The sort is stable, so the rows of a fold keep the order that the table had them in. A row that no group holds is the page's own and stands first.
    page.sort_by_key(|(.., fold)| fold.map_or(0, |id| 1 + FOLDS.iter().position(|one| one.id == id).unwrap_or(0)));
    page
}

impl SettingsView {
    /// The page as `items` has it: every row in the fold of its group (`FOLDS`), in the order and under the heads it had, where a fold holds more than one group the head of each stays over its rows,
    /// as the quiet name of them. A head that has no row left under it goes, and so does a fold that has none. A row of a group that no fold names stays with the group before it.
    pub(super) fn calm_folded_page(&self, items: Vec<Item>, cx: &mut Context<Self>) -> Vec<Item> {
        let mut inside: Vec<Vec<Item>> = FOLDS.iter().map(|_| Vec::new()).collect();
        let mut at = 0;
        let mut waiting: Option<&'static str> = None;
        for item in items {
            if let Item::Heading(head) = item {
                if let Some(found) = FOLDS.iter().position(|fold| fold.groups.iter().any(|name| tr!(*name) == head)) {
                    at = found;
                }
                waiting = Some(head);
                continue;
            }
            if matches!(item, Item::Row(_) | Item::Pointer(_) | Item::Block { .. }) {
                let head = waiting.take();
                // A group that has the name of its fold is the fold: its head over the first rows would say the name twice.
                if let Some(head) = head.filter(|head| FOLDS[at].groups.len() > 1 && *head != tr!(FOLDS[at].title)) {
                    inside[at].push(long_pages::section(head, &self.theme));
                }
            }
            inside[at].push(item);
        }
        let mut page = Vec::new();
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

    /// A setting of the rows of a fold opens that fold and no other.
    #[test]
    fn a_setting_opens_the_fold_that_its_row_stands_in_and_no_other() {
        assert!(folds_set(&Config::default()).is_empty(), "nothing is set");
        assert_eq!(one(|c| c.terminal.paste_confirm = !c.terminal.paste_confirm), [PASTING_ID]);
        assert_eq!(one(|c| c.terminal.alt_click_moves_cursor = !c.terminal.alt_click_moves_cursor), [KEYS_ID]);
        assert_eq!(one(|c| c.terminal.padding_x = Some(9.0)), [DISPLAY_ID]);
        assert_eq!(one(|c| c.terminal.smooth_scroll = !c.terminal.smooth_scroll), [SCROLLING_ID]);
        assert_eq!(one(|c| c.terminal.suggest = !c.terminal.suggest), [COMMANDS_ID]);
        assert_eq!(one(|c| c.font.line_height = 1.4), [FONT_ID]);
        // Mended to the NEW fact: the code font and size have a fold of their own (`Code`), as the second group of the Text tab, and no longer open the fold of the face.
        assert_eq!(one(|c| c.font.code_size = 120.0), [CODE_ID]);
        assert_eq!(one(|c| c.terminal.cursor_trail = !c.terminal.cursor_trail), [CURSOR_ID]);
        assert_eq!(one(|c| c.terminal.selection_reverse = !c.terminal.selection_reverse), [COLORS_ID]);
        assert_eq!(one(|c| c.terminal.display_p3 = !c.terminal.display_p3), [COLORS_ID]);
        // A setting that no row shows any more still works from the file, and opens no fold.
        assert!(folds_set(&Config::parse("[terminal]\ngrid_anchor = \"bottom\"\nlens_json = false\nsmooth_resize = true\nhistory_at_once = false\nresize_rewrap = \"off\"\n").unwrap()).is_empty());
        assert_eq!(one(|c| c.terminal.history_file = "~/.cache/zsh/history".into()), [HISTORY_ID]);
        assert_eq!(one(|c| c.terminal.pane_tape = !c.terminal.pane_tape), [HISTORY_ID]);
        // Mended to the NEW fact: the six rows that stood in a first card of their own (the face and its size, the shape of the cursor, the lines kept, copy on select) are rows of the
        // folds of their groups now, so a value that was set opens the fold that holds it; a path of spaces is still no path.
        assert_eq!(one(|c| c.font.size += 2.0), [FONT_ID]);
        assert_eq!(one(|c| c.terminal.copy_on_select = !c.terminal.copy_on_select), [PASTING_ID]);
        assert_eq!(one(|c| c.terminal.scrollback += 1), [SCROLLING_ID]);
        assert_eq!(one(|c| c.terminal.cursor_shape = crate::config::CursorShapeSetting::Bar), [CURSOR_ID]);
        assert!(one(|c| c.terminal.history_file = "  ".into()).is_empty());
    }

    /// Two folds that hold something that was set are both open, in the order of the page.
    #[test]
    fn folds_that_hold_something_set_open_together_in_the_order_of_the_page() {
        let both = one(|c| {
            c.font.line_height = 1.4;
            c.terminal.smooth_scroll = !c.terminal.smooth_scroll;
            c.terminal.recent_paths = !c.terminal.recent_paths;
        });
        // Mended to the NEW fact: the folds stand in the order of use, the font first, so the open ones are listed in that order.
        assert_eq!(both, [FONT_ID, SCROLLING_ID, HISTORY_ID]);
    }

    /// The table that a search reads puts each row in the fold of the group it stands in, takes the marks out, and leaves an entry that stands in no group (the sample) outside the folds and first.
    #[test]
    fn the_table_of_a_search_puts_a_row_in_the_fold_of_its_group() {
        let row = |title: &'static str| (title, String::new(), "words", None);
        let table = plan(vec![
            row(tr!("Terminal sample")),
            group(tr!("Copy and paste")),
            row(tr!("Copy on select")),
            row(tr!("Flash copied text")),
            group(tr!("Scrolling")),
            row(tr!("Smooth scrolling")),
            row(tr!("Scrollback lines")),
            group(tr!("Commands")),
            row(tr!("Terminal command")),
        ]);
        let folds: Vec<(&str, Option<&str>)> = table.iter().map(|(title, _, _, fold)| (*title, *fold)).collect();
        // The rows come fold by fold in the order of the page (`FOLDS`, which is the order of the tabs), each fold's rows in the order the table had them.
        assert_eq!(
            folds,
            [
                (tr!("Terminal sample"), None),
                (tr!("Copy on select"), Some(PASTING_ID)),
                (tr!("Flash copied text"), Some(PASTING_ID)),
                (tr!("Smooth scrolling"), Some(SCROLLING_ID)),
                (tr!("Scrollback lines"), Some(SCROLLING_ID)),
                (tr!("Terminal command"), Some(COMMANDS_ID)),
            ]
        );
    }

    /// Every fold has a name of its own and a group, and no group is in two folds: a row is behind one line only.
    #[test]
    fn every_fold_has_a_name_and_no_group_is_in_two_folds() {
        let mut seen: Vec<&str> = Vec::new();
        let mut names: Vec<&str> = Vec::new();
        for fold in &FOLDS {
            assert!(!fold.title.is_empty() && !fold.groups.is_empty(), "{}", fold.id);
            assert!(!names.contains(&fold.id), "{} is the name of two folds", fold.id);
            names.push(fold.id);
            for group in fold.groups {
                assert!(!seen.contains(group), "{group} is in two folds");
                seen.push(group);
            }
        }
        assert_eq!(ids().len(), FOLDS.len());
    }
}
