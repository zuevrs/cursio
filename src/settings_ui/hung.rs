//! The rows that hang on another setting, and the one rule for them.
//!
//! A row that does nothing while another setting stands the other way (the overscroll while the scrolling is not smooth, the lines of a sheet while the panes are cards) is not drawn then: the
//! page folds it away, as it folds the rows under `Banners` and under `Look for updates` (`calm::dependents`). It used to be drawn dimmed with a line that said it did nothing, which is a control
//! that does nothing and a word that says so. What a person chose in it stays in the file, and the row is back as soon as what it hangs on stands.
//!
//! This table is the one place that says which rows those are and what each hangs on, and every reader goes by it, so that they cannot differ: the page (`left_in`, run before a long page is
//! folded behind `More`, so that the number on the fold counts the rows that are there), the search (`SettingsView::searchable_of`), the doors of the palette (`rows::listed_for`), and, for a row that is
//! a switch, the palette's `Enable` and `Disable` (`switches::Needs`, which the switch and this table share): they say what is off and change nothing. `rows.tsv` and the plan of the search stay
//! whole, for they are the rows as a Mac that has every one of them draws them.
//!
//! The cursor trail's look (`Trail style`) is not in the table on purpose: its row shows the look in the sample at the top of the page while the trail is off, so it does something there.

use super::switches::Needs;
use super::{Item, Page};
use crate::config::{AgentIcons, Config, CursorBlink, FadeInactive, PaneHeadShows, TabsLayout};

/// A row of a page that hangs on settings that must stand a certain way for it to do anything.
pub(super) struct Hung {
    pub(super) page: Page,
    /// The title as the page asks for it, in English: the window's own words for it are found through `i18n::text`.
    pub(super) title: &'static str,
    /// Whether the settings that the row hangs on stand as it needs them; the row is drawn only while they do.
    pub(super) stands: fn(&Config) -> bool,
}

/// The text of a pane is held to a floor of contrast by the forced palette already, whatever the switch of its own says.
fn palette_is_not_forced(config: &Config) -> bool {
    !config.terminal.force_palette
}

/// A pane that moves by whole rows is never pulled past its end.
fn scrolling_is_smooth(config: &Config) -> bool {
    config.terminal.smooth_scroll
}

/// A cursor that never blinks has nothing to fade in and out.
fn cursor_blinks(config: &Config) -> bool {
    config.terminal.cursor_blink != CursorBlink::Off
}

/// The marks of commands, and the prompts that fold once a command has run, come from the shell telling the pane where its commands begin and end.
fn shell_says_where_commands_are(config: &Config) -> bool {
    config.terminal.shell_integration
}

/// The head has nothing to wear while the pane does not follow its program at all.
fn pane_follows_its_program(config: &Config) -> bool {
    config.terminal.match_program_background
}

/// The buttons of a head rest in sight only where the head is drawn and waits for the pointer: `Always` draws them whole, and `Hidden` draws no head.
fn head_waits_for_the_pointer(config: &Config) -> bool {
    config.pane_head == PaneHeadShows::Hover
}

/// Nothing is made less clear while the panes are set to `None` and the window's fade is off.
pub(super) fn something_fades(config: &Config) -> bool {
    config.fade_inactive != FadeInactive::None || config.fade_window_inactive
}

/// The lines of a sheet are drawn only where the panes stand on one.
fn panes_stand_on_a_sheet(config: &Config) -> bool {
    config.pane_surface.is_sheet()
}

/// The Classic look has no glass to let the desktop through.
fn look_is_glass(config: &Config) -> bool {
    config.interface_style.is_glass()
}

/// A tab icon has a colour to choose only where the agent icons are in colour: the plain ones have none to show.
fn agent_icons_are_colour(config: &Config) -> bool {
    config.agent_icons == AgentIcons::Colour
}

/// Tabs share the room of a strip only where they stand in a strip: the list at the side is as wide as the list is.
fn tabs_stand_in_a_strip(config: &Config) -> bool {
    config.tabs == TabsLayout::Horizontal
}

/// The width of the list that makes the window follow it, the wheel over it and the order of its buttons are of the list at the side: with the tabs along the top there is no list to act on.
fn tabs_stand_in_a_list(config: &Config) -> bool {
    config.tabs == TabsLayout::Vertical
}

/// What the palette says when it will not turn a switch that hangs on a setting that stands the other way: the setting, as the page names it.
pub(super) const PALETTE_IS_FORCED: Needs = Needs { on: palette_is_not_forced, words: tr_const!("Force theme palette is on") };
pub(super) const SCROLLING_IS_NOT_SMOOTH: Needs = Needs { on: scrolling_is_smooth, words: tr_const!("Smooth scrolling is off") };
pub(super) const CURSOR_DOES_NOT_BLINK: Needs = Needs { on: cursor_blinks, words: tr_const!("Blink is off") };
pub(super) const SHELL_SAYS_NOTHING: Needs = Needs { on: shell_says_where_commands_are, words: tr_const!("Shell integration is off") };
pub(super) const PANE_KEEPS_ITS_COLORS: Needs = Needs { on: pane_follows_its_program, words: tr_const!("Match program background is off") };
pub(super) const HEAD_IS_NOT_ON_HOVER: Needs = Needs { on: head_waits_for_the_pointer, words: tr_const!("Pane head is not set to On hover") };

/// Every row that hangs on another setting, in the order its page draws it.
pub(super) const HUNG: &[Hung] = &[
    Hung { page: Page::Terminal, title: tr_const!("Fix low contrast"), stands: palette_is_not_forced },
    Hung { page: Page::Terminal, title: tr_const!("Overscroll"), stands: scrolling_is_smooth },
    Hung { page: Page::Terminal, title: tr_const!("Mark each command"), stands: shell_says_where_commands_are },
    Hung { page: Page::Terminal, title: tr_const!("Fold old prompts"), stands: shell_says_where_commands_are },
    Hung { page: Page::Terminal, title: tr_const!("Blink interval"), stands: cursor_blinks },
    Hung { page: Page::Terminal, title: tr_const!("Fade"), stands: cursor_blinks },
    Hung { page: Page::Terminal, title: tr_const!("Match the head"), stands: pane_follows_its_program },
    Hung { page: Page::Terminal, title: tr_const!("Buttons at rest"), stands: head_waits_for_the_pointer },
    Hung { page: Page::Terminal, title: tr_const!("Sheet lines"), stands: panes_stand_on_a_sheet },
    Hung { page: Page::Appearance, title: tr_const!("Tab icon color"), stands: agent_icons_are_colour },
    Hung { page: Page::Appearance, title: tr_const!("Stretch tabs"), stands: tabs_stand_in_a_strip },
    Hung { page: Page::Appearance, title: tr_const!("Resize with list"), stands: tabs_stand_in_a_list },
    Hung { page: Page::Appearance, title: tr_const!("Wheel switches tabs"), stands: tabs_stand_in_a_list },
    Hung { page: Page::Appearance, title: tr_const!("Button order"), stands: tabs_stand_in_a_list },
    Hung { page: Page::Appearance, title: tr_const!("Glass amount"), stands: look_is_glass },
    Hung { page: Page::Appearance, title: tr_const!("Pane glass"), stands: look_is_glass },
];

/// Whether the row called `title` on `page` is drawn for these settings: every row is, but one that hangs on a setting that stands the other way. A title that the page asks for through `tr!`
/// is the one of the window's language, so it is told by its English and by its words in that language.
pub(super) fn drawn(config: &Config, page: Page, title: &str) -> bool {
    !HUNG.iter().any(|hung| hung.page == page && (hung.title == title || crate::i18n::text(hung.title) == title) && !(hung.stands)(config))
}

/// `items` of a page without the rows that are not drawn for these settings. A page that folds the rest behind named folds (`calm_appearance_page`, `calm_folded_page`) asks it first, so that the number on the fold is the
/// number of the rows that are there.
pub(super) fn left_in(config: &Config, page: Page, items: Vec<Item>) -> Vec<Item> {
    items.into_iter().filter(|item| !matches!(item, Item::Row(row) | Item::Pointer(row) if !drawn(config, page, row.title))).collect()
}

/// The masters that stand the wrong way at the start put right, with the tabs where `tabs` says: the rest are as they come.
#[cfg(test)]
fn masters_right(tabs: &str) -> Config {
    Config::parse(&format!(
        "pane_surface = \"sheet\"\ninterface_style = \"glass\"\ntabs = \"{tabs}\"\nagent_icons = \"colour\"\n[terminal]\nsmooth_scroll = true\ncursor_blink = \"on\"\nmatch_program_background = true\n"
    ))
    .expect("a valid file")
}

/// The settings that make every row of the table drawn but three (the tests of the pages ask for it): the masters that stand the wrong way at the start are put right, and the rest are as they come. The tabs
/// stand in a strip, which the row that stretches them needs, so the three rows of the list at the side are the ones left out: no layout of the tabs draws both kinds.
#[cfg(test)]
pub(super) fn every_row_drawn() -> Config {
    masters_right("horizontal")
}

/// The same with the tabs in a list at the side: every row is drawn but the one that stretches the tabs of a strip.
#[cfg(test)]
pub(super) fn every_row_drawn_in_a_list() -> Config {
    masters_right("vertical")
}

/// The settings that leave out every row of the table at once, but the three of the list at the side: each master of a row stands the other way, and the tabs stand in a list, which is what leaves
/// out the row that stretches the tabs of a strip and draws the three that are of the list.
#[cfg(test)]
pub(super) fn every_row_left_out() -> Config {
    Config::parse(
        "pane_surface = \"cards\"\nfade_inactive = \"none\"\nfade_window_inactive = false\nfocus_border = false\npane_head = \"always\"\ninterface_style = \"classic\"\ntabs = \"vertical\"\nagent_icons = \"plain\"\n\
         [terminal]\nforce_palette = true\nsmooth_scroll = false\ncursor_blink = \"off\"\nmatch_program_background = false\nshell_integration = false\n",
    )
    .expect("a valid file")
}

#[cfg(test)]
mod tests {
    use super::super::rows::its_rows;
    use super::super::switches::SWITCHES;
    use super::*;

    fn titles_left_out(config: &Config) -> Vec<&'static str> {
        HUNG.iter().filter(|hung| !drawn(config, hung.page, hung.title)).map(|hung| hung.title).collect()
    }

    /// The rows that belong to the list at the side.
    const OF_THE_LIST: [&str; 3] = ["Resize with list", "Wheel switches tabs", "Button order"];

    #[test]
    fn at_the_start_the_rows_whose_master_is_off_are_left_out_and_each_layout_of_the_tabs_leaves_out_only_the_rows_of_the_other() {
        // Mended to the NEW fact: the two rows of a sheet are called `Sheet lines` and `Sheet line tone` now (names of three words at most, `calm.rs`). Mended again: the two rows of the glass on the
        // Appearance page (`Glass amount`, `Pane glass`) hang on the style of the interface, which is Classic in a file that says nothing, so they are left out at the start as well, and
        // `every_row_drawn` sets the style to Glass. Mended once more: the cursor's `Blink interval` waits for the blink like `Fade` does, so it is left out too (the marks and the folded prompts wait
        // on the shell's integration, which is on). And once more: the colour of a tab icon waits for the agent icons to be in colour, and they start plain. The tabs of a window that a test opens
        // stand in a strip, so the row that stretches them is drawn. Mended to the NEW fact once more: the tone of a sheet's lines is a control of the one row `Sheet lines` now, and the amount of
        // the fade and the four settings of the line round the pane are controls of their rows, which stay drawn to say they are off; eight rows are left out, not nine. Mended to the NEW fact once more:
        // the width that the window follows, the wheel over the list and the order of the list's buttons are of the list at the side, so they wait on the tabs standing in a list and are left out
        // at the start as well; eleven rows, and `every_row_drawn` (a strip) leaves out those three while `every_row_drawn_in_a_list` leaves out the row that stretches the tabs of a strip.
        assert_eq!(
            titles_left_out(&Config::default()),
            ["Overscroll", "Blink interval", "Fade", "Match the head", "Sheet lines", "Tab icon color", "Resize with list", "Wheel switches tabs", "Button order", "Glass amount", "Pane glass"],
            "the rows whose master is off at the start; the fold of the Terminal page counts the others (`settings_kit_rules::LATER_CARDS`)"
        );
        assert_eq!(titles_left_out(&every_row_drawn()), OF_THE_LIST, "the tabs in a strip leave out the rows of the list and nothing else");
        assert_eq!(titles_left_out(&every_row_drawn_in_a_list()), ["Stretch tabs"], "the tabs in a list leave out the row of the strip and nothing else");
    }

    #[test]
    fn with_every_setting_the_other_way_every_row_of_the_table_but_those_of_the_list_is_left_out_and_no_other_row_is() {
        let config = every_row_left_out();
        assert!(drawn(&config, Page::Appearance, "Bot avatars"), "bot avatars are independent of agent icons");
        assert_eq!(titles_left_out(&config).len(), HUNG.len() - OF_THE_LIST.len(), "{:?}", titles_left_out(&config));
        // The tabs of that file stand in a list, which is what the three rows of the list wait on.
        for title in OF_THE_LIST {
            assert!(drawn(&config, Page::Appearance, title), "{title} is of the list at the side and the tabs stand in a list");
        }
        // The masters are drawn whatever they are set to, and so is a row of the same title on another page.
        for title in ["Copy on select", "Scroll speed", "Smooth scrolling", "Blink", "Force theme palette", "Panes stand on", "Highlight active pane", "Pane head", "Interface style", "Agent icons", "Tab position"] {
            for page in [Page::Terminal, Page::Appearance] {
                assert!(drawn(&config, page, title), "{title} is the master of a row and hangs on nothing");
            }
        }
        assert!(drawn(&config, Page::Agents, "Overscroll"), "a row of another page that has the same title is another row");
    }

    #[test]
    fn a_switch_that_is_drawn_on_a_hung_row_hangs_on_what_the_row_does_so_the_palette_refuses_it_where_the_page_leaves_it_out() {
        let (left_out, drawn_all, start) = (every_row_left_out(), every_row_drawn(), Config::default());
        let mut judged = 0;
        for hung in HUNG {
            let Some(switch) = SWITCHES.iter().find(|switch| switch.page == hung.page && its_rows().iter().any(|(id, title)| *id == switch.id && *title == hung.title)) else { continue };
            judged += 1;
            let needs = switch.needs.as_ref().unwrap_or_else(|| panic!("{}: the row `{}` hangs on a setting, so its switch does", switch.id, hung.title));
            for config in [&left_out, &drawn_all, &start] {
                assert_eq!((needs.on)(config), (hung.stands)(config), "{}: the switch and its row hang on the same setting", switch.id);
            }
        }
        assert_eq!(judged, 7, "the contrast, the overscroll, the marks, the folded prompts, the fade, the head and the buttons at rest are the rows of the table that a switch is drawn on");
    }
}
