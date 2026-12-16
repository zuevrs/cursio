//! Why a control is not drawn (fix117, h5): the words that `ctl` and its kin, `ctlinto` and `waitctl` add to "there is no control called ..." where the
//! harness KNOWS the reason, so that the person who reads a log does not have to guess it.
//!
//! The registry of drawn controls (`probe`) says only what was drawn. Three things that a script meets again and again are known beside it:
//! a control that is behind a fold of a Settings page that is shut (`history-file-field` is behind `settings-advanced-terminal-history`: the line of the fold is drawn and
//! what is in it is not), a control of a card that is not open (a row of the model menu, of the palette, of the Settings window), and a holder that does not
//! scroll (`ctlinto` turned its wheel and the control stayed where it was, outside the holder). Anything else keeps the old words and nothing is guessed:
//! a table below says a thing only for a name it lists, and a test reads the code to see that each name in it is still there.

/// A fold of a Settings page (the `History` line of Terminal, the `More` line of Agents and of Tools) and the names that are drawn only while it is open.
/// A name that ends in `-` stands for every name that begins so (`forget-agent-0`, `forget-agent-1`).
struct Fold {
    /// The line of the fold: `settings-advanced-{id}`, drawn when the page is, open or shut.
    line: &'static str,
    page: &'static str,
    /// The tab of the page that holds the fold, as the control of its strip is named (`terminal-tab-display`), where the page has tabs: the line of the fold is drawn only while that tab is open.
    tab: Option<&'static str>,
    behind: &'static [&'static str],
}

const FOLDS: &[Fold] = &[
    Fold { line: "settings-advanced-terminal-history", page: "Terminal", tab: Some("terminal-tab-display"), behind: &["history-file-field", "history-file-use", "history-file-clear"] },
    Fold { line: "settings-advanced-agents", page: "Agents", tab: None, behind: &["add-program", "add-agent", "forget-agent-"] },
    Fold { line: "settings-advanced-tools", page: "Tools", tab: None, behind: &["link-point-at-the-screen", "region-now"] },
];

/// A card, a menu or a window that is drawn only while it is open: the control that is drawn whenever it is, the names that begin as these do, and what opens it
/// in a script. Only names that belong to the card alone are listed: `chat-model-picker` is the chip, drawn while there is a Thread, and is not in the menu.
struct Card {
    name: &'static str,
    marker: &'static str,
    members: &'static [&'static str],
    opener: &'static str,
}

const SETTINGS: Card = Card { name: "Settings window", marker: "settings-body", members: &["settings-"], opener: "key cmd-," };

const CARDS: &[Card] = &[
    Card {
        name: "model menu",
        marker: "chat-model-menu",
        members: &[
            "chat-model-row-",
            "chat-model-group-",
            "chat-model-side",
            "chat-model-search",
            "chat-model-block",
            "chat-model-items",
            "chat-model-nothing",
            "chat-effort-",
        ],
        opener: "ctl chat-setting-model",
    },
    Card {
        name: "palette",
        marker: "palette-list",
        members: &["palette-row", "palette-prefix-", "palette-more-", "palette-family-", "palette-plugin-", "palette-thread-"],
        opener: "key cmd-p",
    },
    SETTINGS,
];

/// What the harness knows about a control that is not drawn.
#[derive(Debug, PartialEq)]
pub(super) enum Why {
    /// The page is shown and the line of the fold is drawn, and the name is one that is drawn only while the fold is open.
    ShutFold { fold: &'static str },
    /// The name is on a page of Settings that is not the one shown (the line of its fold is not drawn, the window is).
    PageNotShown { page: &'static str, fold: &'static str },
    /// The page is shown and the name is in a fold of a tab of it that is not the open one: the strip of the tabs is drawn and the line of the fold is not.
    TabNotOpen { tab: &'static str, fold: &'static str },
    /// The name belongs to a card that is not open: its marker is not drawn.
    CardNotOpen { card: &'static str, marker: &'static str, opener: &'static str },
    /// `ctlinto`: a turn of the holder's wheel left the control where it was, and it is outside the holder by this many points.
    HolderDoesNotScroll { gap: i32 },
}

impl Why {
    /// The reason in a few plain words, with what a script says to put it right where there is a way.
    pub(super) fn words(&self) -> String {
        match self {
            Why::ShutFold { fold } => format!("it is behind the fold {fold}, which is shut: its line is drawn and what is in it is not (ctl {fold} opens it)"),
            Why::PageNotShown { page, fold } => {
                format!("it is on the {page} page of Settings, which is not the page shown: the line of its fold, {fold}, is not drawn")
            }
            Why::TabNotOpen { tab, fold } => format!("it is in a tab of the page that is not the open one: the line of its fold, {fold}, is not drawn (ctl {tab} opens the tab)"),
            Why::CardNotOpen { card, marker, opener } => format!("it belongs to the {card}, which is not open: {marker} is not drawn ({opener} opens it)"),
            Why::HolderDoesNotScroll { gap } => format!(
                "the holder does not scroll: a turn of its wheel left the control where it was, {gap} points outside the holder (is it in that holder, and is the holder the one that scrolls?)"
            ),
        }
    }
}

/// Whether `name` is the entry of a table, or begins with it when the entry ends in `-`.
fn is_listed(name: &str, entry: &str) -> bool {
    if entry.ends_with('-') {
        name.starts_with(entry)
    } else {
        name == entry
    }
}

/// Why `name` is not drawn, where a table says so. `is_drawn` says whether a control of a given name is drawn now. Nothing for a name that no table lists, and
/// nothing for a card that is open (its row is missing for some other reason: a name that is a little wrong, a row that the list does not have).
pub(super) fn why(name: &str, is_drawn: &dyn Fn(&str) -> bool) -> Option<Why> {
    for fold in FOLDS {
        if fold.behind.iter().any(|entry| is_listed(name, entry)) {
            return Some(if is_drawn(fold.line) {
                Why::ShutFold { fold: fold.line }
            } else if let Some(tab) = fold.tab.filter(|tab| is_drawn(tab)) {
                Why::TabNotOpen { tab, fold: fold.line }
            } else if is_drawn(SETTINGS.marker) {
                Why::PageNotShown { page: fold.page, fold: fold.line }
            } else {
                Why::CardNotOpen { card: SETTINGS.name, marker: SETTINGS.marker, opener: SETTINGS.opener }
            });
        }
    }
    CARDS
        .iter()
        .find(|card| (name == card.marker || card.members.iter().any(|member| name.starts_with(member))) && !is_drawn(card.marker))
        .map(|card| Why::CardNotOpen { card: card.name, marker: card.marker, opener: card.opener })
}

/// What `ctl` and the steps like it say for a name that is not in the registry: the old line, and the reason after it where there is one.
pub(super) fn no_control(name: &str, is_drawn: &dyn Fn(&str) -> bool) -> String {
    let line = format!("cursio: there is no control called {name:?}");
    match why(name, is_drawn) {
        Some(why) => format!("{line}: {}", why.words()),
        None => line,
    }
}

/// `ctlinto`: the wheel was turned over the holder and the control's distance from the middle of it did not change (`before` and `lacking`, in points, before the turn
/// and after it). A page that stops at its end leaves the control inside the holder, where it is in view and can be pressed, and that is no fault; a control that is
/// outside the holder after a turn that moved nothing means the holder does not scroll (or the control is not in it). `holder` is x, y, width and height.
pub(super) fn holder_still(holder: (f32, f32, f32, f32), control_y: f32, before: f32, lacking: f32) -> Option<Why> {
    let (_, top, _, height) = holder;
    if (before - lacking).abs() >= 1.0 {
        return None;
    }
    let bottom = top + height;
    let gap = if control_y < top {
        top - control_y
    } else if control_y > bottom {
        control_y - bottom
    } else {
        return None;
    };
    Some(Why::HolderDoesNotScroll { gap: gap.round() as i32 })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The test of "is it drawn" for a list of names.
    fn drawn<'a>(names: &'a [&'a str]) -> impl Fn(&str) -> bool + 'a {
        move |name| names.contains(&name)
    }

    #[test]
    fn a_control_behind_a_shut_fold_says_which_fold_and_how_to_open_it() {
        let page = ["settings-body", "settings-advanced-terminal-history", "settings-search"];
        let found = why("history-file-field", &drawn(&page));
        assert_eq!(found, Some(Why::ShutFold { fold: "settings-advanced-terminal-history" }));
        let words = found.unwrap().words();
        assert!(words.contains("settings-advanced-terminal-history") && words.contains("shut") && words.contains("ctl settings-advanced-terminal-history"), "{words}");
        // Every name that is behind each fold is told so, and a name that begins as a listed one does (forget-agent-3).
        for fold in FOLDS {
            let page = ["settings-body", fold.line];
            for entry in fold.behind {
                let name = if entry.ends_with('-') { format!("{entry}3") } else { entry.to_string() };
                assert_eq!(why(&name, &drawn(&page)), Some(Why::ShutFold { fold: fold.line }), "{name}");
            }
        }
    }

    #[test]
    fn a_control_in_a_tab_that_is_not_open_says_which_tab_opens_it() {
        // The Terminal page is shown (its strip is drawn) and the tab that holds the History fold is not the open one.
        let page = ["settings-body", "terminal-tab-text", "terminal-tab-display"];
        let found = why("history-file-field", &drawn(&page));
        assert_eq!(found, Some(Why::TabNotOpen { tab: "terminal-tab-display", fold: "settings-advanced-terminal-history" }));
        let words = found.unwrap().words();
        assert!(words.contains("ctl terminal-tab-display") && words.contains("settings-advanced-terminal-history"), "{words}");
        // The fold's line drawn is a fold that is shut, as before; no strip drawn is a page that is not the one shown.
        assert_eq!(why("history-file-field", &drawn(&["settings-body", "settings-advanced-terminal-history", "terminal-tab-display"])), Some(Why::ShutFold { fold: "settings-advanced-terminal-history" }));
    }

    #[test]
    fn a_control_of_a_fold_whose_page_is_not_shown_says_so_and_with_no_settings_window_says_that() {
        let other_page = ["settings-body", "settings-advanced-agents"];
        assert_eq!(why("history-file-field", &drawn(&other_page)), Some(Why::PageNotShown { page: "Terminal", fold: "settings-advanced-terminal-history" }));
        let words = why("history-file-field", &drawn(&other_page)).unwrap().words();
        assert!(words.contains("Terminal page") && words.contains("not the page shown"), "{words}");
        let window = ["chat-field"];
        assert_eq!(
            why("history-file-field", &drawn(&window)),
            Some(Why::CardNotOpen { card: "Settings window", marker: "settings-body", opener: "key cmd-," }),
            "the Settings window is not open at all"
        );
    }

    #[test]
    fn a_control_of_a_card_that_is_not_open_says_which_card_and_what_opens_it() {
        let nothing = ["chat-field", "chat-model-picker", "palette-open-folder"];
        for (name, card, opener) in [
            ("chat-model-row-opus", "model menu", "ctl chat-setting-model"),
            ("chat-model-group-claude", "model menu", "ctl chat-setting-model"),
            ("chat-model-search", "model menu", "ctl chat-setting-model"),
            ("chat-effort-stop-2", "model menu", "ctl chat-setting-model"),
            ("chat-model-menu", "model menu", "ctl chat-setting-model"),
            ("palette-plugin-panel-open-prs-prs", "palette", "key cmd-p"),
            ("palette-row", "palette", "key cmd-p"),
            ("settings-search", "Settings window", "key cmd-,"),
            ("settings-header-general", "Settings window", "key cmd-,"),
        ] {
            let found = why(name, &drawn(&nothing));
            assert!(matches!(&found, Some(Why::CardNotOpen { card: c, opener: o, .. }) if *c == card && *o == opener), "{name}: {found:?}");
            let words = found.unwrap().words();
            assert!(words.contains(card) && words.contains("not open") && words.contains(opener), "{words}");
        }
    }

    #[test]
    fn a_card_that_is_open_is_not_blamed_and_neither_is_a_name_that_no_table_lists() {
        let open = ["chat-model-menu", "chat-model-row-sonnet", "palette-list", "settings-body"];
        assert_eq!(why("chat-model-row-opus", &drawn(&open)), None, "the menu is open: the row is missing for another reason");
        assert_eq!(why("palette-row", &drawn(&open)), None);
        assert_eq!(why("settings-no-such-row", &drawn(&open)), None);
        // The chip of the model is drawn while there is a Thread and is no part of the menu; a button of the window that begins `palette-` is not the palette's.
        assert_eq!(why("chat-model-picker", &drawn(&[])), None);
        assert_eq!(why("palette-open-folder", &drawn(&[])), None);
        assert_eq!(why("no-such-control", &drawn(&[])), None);
    }

    #[test]
    fn the_line_of_a_control_that_is_not_there_keeps_its_old_words_and_adds_the_reason_after_them() {
        let page = ["settings-body", "settings-advanced-terminal-history"];
        let line = no_control("history-file-field", &drawn(&page));
        assert!(line.starts_with("cursio: there is no control called \"history-file-field\": it is behind the fold settings-advanced-terminal-history"), "{line}");
        // What a script greps for, and the line as it was where nothing is known.
        assert_eq!(no_control("no-such-control", &drawn(&page)), "cursio: there is no control called \"no-such-control\"");
    }

    #[test]
    fn a_holder_that_does_not_scroll_is_told_and_a_page_that_stopped_at_its_end_is_not() {
        let holder = (0.0, 100.0, 400.0, 300.0);
        // The control is 450 points below the middle of the holder (y 700; the holder spans 100 to 400) and a turn of the wheel changed nothing.
        let found = holder_still(holder, 700.0, -450.0, -450.0);
        assert_eq!(found, Some(Why::HolderDoesNotScroll { gap: 300 }));
        let words = found.unwrap().words();
        assert!(words.contains("holder does not scroll") && words.contains("300 points"), "{words}");
        assert_eq!(holder_still(holder, 20.0, 230.0, 230.0), Some(Why::HolderDoesNotScroll { gap: 80 }), "above the holder is the same");
        // The page moved: nothing to say. The first look has no turn before it (`f32::MAX`).
        assert_eq!(holder_still(holder, 700.0, -450.0, -300.0), None);
        assert_eq!(holder_still(holder, 700.0, f32::MAX, -450.0), None);
        // The page is at its end: the control is inside the holder and in view, a little below the middle where the wheel cannot take it.
        assert_eq!(holder_still(holder, 380.0, -130.0, -130.0), None);
    }

    /// The tables are facts about the code, and a name that the code no longer makes would send a person to a control that is not there: each name is looked for in
    /// the files that make it.
    #[test]
    fn every_name_in_the_tables_is_still_made_by_the_code() {
        let code = [
            include_str!("../settings_ui.rs"),
            include_str!("../settings_ui/terminal_page.rs"),
            include_str!("../settings_ui/terminal_folds.rs"),
            include_str!("../settings_ui/terminal_tabs.rs"),
            include_str!("../settings_ui/tools_page.rs"),
            include_str!("../settings_ui/browser_card.rs"),
            include_str!("../controls.rs"),
            include_str!("../chat_ui/model_menu.rs"),
            include_str!("../chat_ui/model_search.rs"),
            include_str!("../chat_ui/effort_card/card.rs"),
            include_str!("../palette.rs"),
            include_str!("../palette/rows.rs"),
        ]
        .join("\n");
        // A name that ends in `-` is a beginning: the code makes the rest of it (`forget-agent-{ix}`, a row's `-auto` and `-manual`).
        let made = |name: &str| code.contains(&format!("\"{}", name.trim_end_matches('-')));
        let mut lost = Vec::new();
        for fold in FOLDS {
            // The line is `settings-advanced-{id}`, where the id is the name of the group in the code. MENDED to the new fact: the folds of the Terminal page are named in `terminal_folds.rs`
            // (`HISTORY_ID: &str = "terminal-history"`), not by an `ADVANCED_` constant, so a constant of either kind that holds the id is what is read.
            let id = fold.line.trim_start_matches("settings-advanced-");
            if !code.contains(&format!("ADVANCED_{}: &str = \"{id}\"", id.to_uppercase())) && !code.contains(&format!("_ID: &str = \"{id}\"")) {
                lost.push(format!("the group {id} of {}", fold.line));
            }
            lost.extend(fold.behind.iter().filter(|name| !made(name)).map(|name| format!("{name} (behind {})", fold.line)));
            // The tab of a page that has tabs: the strip names each by its word (`TabInfo::word`), and the control is `terminal-tab-{word}`.
            if let Some(tab) = fold.tab {
                let word = tab.trim_start_matches("terminal-tab-");
                if !code.contains(&format!("word: \"{word}\"")) {
                    lost.push(format!("the tab {word} (of {})", fold.line));
                }
            }
        }
        for card in CARDS {
            if !made(card.marker) {
                lost.push(format!("{} (marker of the {})", card.marker, card.name));
            }
            lost.extend(card.members.iter().filter(|name| !made(name)).map(|name| format!("{name} (of the {})", card.name)));
        }
        assert!(lost.is_empty(), "the code no longer makes: {lost:?}");
    }

    #[test]
    fn the_give_up_line_of_waitctl_carries_the_reason_too() {
        let drawn_now: Vec<String> = ["settings-body", "settings-advanced-terminal-history"].iter().map(|name| name.to_string()).collect();
        let said = super::super::waitctl::gave_up("history-file-field", std::time::Duration::from_millis(3000), &drawn_now);
        assert!(said.starts_with("cursio: gave up waiting for the control history-file-field after 3000 ms: no frame drew it"), "{said}");
        assert!(said.contains("behind the fold settings-advanced-terminal-history"), "{said}");
        let plain = super::super::waitctl::gave_up("no-such-control", std::time::Duration::from_millis(3000), &drawn_now);
        assert!(!plain.contains("behind the fold") && !plain.contains("not open"), "{plain}");
    }
}
