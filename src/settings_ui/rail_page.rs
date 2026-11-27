//! The Rail page of the settings: the rail that shows the agents at an edge of the window, and the eight things to say about it
//! (when it shows, which edge, where along the edge, how long an answer can be taken back, whether the agents that were not
//! started in Cursio are on it, whether Ctrl-Opt-1 to 9 open the cards of the tiles, whether the trackpad taps for a pull of the rail,
//! and whether a small plate peeks out of the rail when an agent finishes or asks). They were the first section of the Agents page; that page is for the agents themselves, and the
//! rail has a page of its own.

use super::*;

// What the rows of the pack "the rail and the tabs" (`build117`) say: the title, the line under it, and the words that find it. The rows and the
// index that a search looks through (`searchable_of`) both read these, so that a row cannot be listed with one set of words and found by another.
/// The row of the agents that run outside Cursio (`[rail] outside`, which is off until it is turned on: his A1107a). Its title, the words that find it and the line under it are said by the row and
/// by the search from here, so that a row cannot be listed with one set of words and found by another.
pub(super) const OUTSIDE_TITLE: &str = tr_const!("Show agents that run outside Cursio");
pub(super) const OUTSIDE_WORDS: &str = "outside elsewhere iterm cursor vscode terminal ssh under the others with the app they run in";

/// The line under the title of that row. It names a terminal that only a Mac has, so it goes through `system_words` (`os_words::SETTINGS_LINES` holds the pair), and it is written once
/// for the row and the search.
pub(super) fn outside_about() -> &'static str {
    // words-allow: `Chats` is the word of Cursor's own product for the conversations it shows, and the owner's own word for this row (his A1107a); the line names the agents that report from there.
    tr!(crate::os_words::system_words(tr_const!("Chats of Cursor, sessions in iTerm or over ssh: they tell Cursio about themselves through hooks")))
}

/// The row of the keys of the tiles (`Ctrl-Opt-1` to `9`): a Mac's alone, as the keys that work from any app are, so a Windows page does not draw it (`mac_only::ABSENT`).
pub(super) const TILE_KEYS_ROW: (&str, &str, &str) = (
    tr_const!("Keys for the tiles"),
    tr_const!("Ctrl-Opt-1 to 9 open the card of the first nine tiles, from any app"),
    "keys for the tiles tile shortcut ctrl control opt option number card rail open one two three nine first nine from any app global key",
);
/// The row of the taps for the pull of the rail (`rail::pull`), which is also the one switch of the tap that a pane divider gives when a drag takes it to the middle (b3438, `pane_divider.rs`): a Mac's alone, as the trackpad that taps is (`NSHapticFeedbackManager`), so a Windows page does not draw it (`mac_only::ABSENT`).
pub(super) const HAPTICS_ROW: (&str, &str, &str) = (
    tr_const!("Taps for the pull"),
    tr_const!("A soft tap on the trackpad when you pull the rail out far enough for it to stay, when it is pinned or given back, and when a divider that you drag takes the middle of its panes"),
    "taps haptic haptics feedback trackpad force touch feel vibrate pull pin pinned unpin keep stays out rail plate bell divider dividers drag dragged middle half snap panes pane",
);
/// The row of the peeks (`rail::peek`): the small plate that comes out of the rail's rest for a few seconds when an agent finishes or asks.
pub(super) const PEEKS_ROW: (&str, &str, &str) = (
    tr_const!("Peeks"),
    tr_const!("A small plate with the agent\u{2019}s tile and name comes out of the rail for a few seconds when it finishes or asks"),
    "peeks peek plate pop out finished finishes asks asked question needs you briefly glance tile name rail rest sliver dot",
);
pub(super) const IDLE_ROW: (&str, &str, &str) = (
    tr_const!("Idle processes in activity"),
    tr_const!("Also a tab with a program running, and one whose program ended until you see it; what you have seen is forgotten when the window closes"),
    "activity idle processes eye only what the agents do vertical tabs list program running ended finished quiet seen shell cargo make npm build server",
);
pub(super) const EACH_ROW: (&str, &str, &str) = (
    tr_const!("Each process in a tab"),
    tr_const!("A tab with several busy panes has a line for each of them under its name"),
    "each process tab panes busy line under the name vertical tabs list activity eye agent program running one row for each pane several",
);
pub(super) const FILL_ROW: (&str, &str, &str) = (
    tr_const!("Fill the strip"),
    tr_const!("Tabs along the top share its room; the list at the side is not changed"),
    "fill strip tabs stretch equal same width wide share room along the top horizontal vertical list no strip",
);
/// The row of the tab numbers: the key that is held is the one that goes to the tabs with a number (`⌘`, and on a PC `Ctrl`), so the line says the system's own
/// (`keymap::live::secondary_name`).
pub(super) fn numbers_row() -> (&'static str, &'static str, &'static str) {
    (
        tr!("Tab numbers"),
        crate::keymap::live::kept(tr_f!("Hold {} for a moment and the first nine tabs show the number of the key that goes to them", crate::keymap::live::secondary_name())),
        "tab numbers command cmd hold held shortcut key jump go to tab one two three nine first nine strip list peek show",
    )
}
pub(super) const BOUNCE_ROW: (&str, &str, &str) = (
    tr_const!("Tab icon bounce"),
    tr_const!("A tab that is not in front hops again and again when its agent finishes or asks, until you look at it"),
    "tab icon bounce hop jump move agent finished done asks waiting turn ends not in front again repeat three seconds motion calm attention",
);
/// The row of the words on tabs (`tab_words`, b3317 and b3318): a capsule after a tab's name says how its agent stands, and a tab that is not in front says what its agent asks, in place of its
/// name, for a few seconds. The title and the line under it are asked for through `tr!` where the row and the search use them.
pub(super) const WORDS_TITLE: &str = tr_const!("Words on tabs");
pub(super) const WORDS_ABOUT: &str = tr_const!("Tabs say in words how their agents stand, and what one that waits asks");
pub(super) const WORDS_WORDS: &str = "tab words announce announcement capsule says line agent asks waiting working needs you done state attention title name seconds strip not in front";
pub(super) const COLOUR_ROW: (&str, &str, &str) = (
    tr_const!("Tab icon colour"),
    tr_const!("Plain icons have no colour to take away"),
    "tab icon colour always active panes tabs never grey gray quiet muted when the icon shows its colour agent icons plain brand strip list overview",
);
pub(super) const SHELL_ROW: (&str, &str, &str) = (
    tr_const!("Shell icons"),
    tr_const!("Plain is one prompt for every tab with no agent"),
    "shell icons drawn plain themed ink use theme accent text colour terminal program picture cargo node git editor tmux prompt quiet tab no agent strip list pane head",
);

impl SettingsView {
    /// The rows of this pack that a page has, as the index of a search lists them.
    pub(super) fn pack_searchable(rows: &[(&'static str, &'static str, &'static str)]) -> Vec<(&'static str, String, &'static str, Option<&'static str>)> {
        rows.iter().map(|(title, detail, words)| (tr!(*title), tr!(*detail).to_string(), *words, None)).collect()
    }

    /// What the switches of this pack say, for tests and scripts (`describe`): one line for each, as the file has it.
    pub(super) fn describe_rail_and_tabs(&self) -> String {
        let config = &self.config;
        let word = |on: bool| if on { "on" } else { "off" };
        let mut said = String::new();
        said += &format!("  activity idle: {}\n", word(config.activity_idle));
        said += &format!("  activity each process: {}\n", word(config.activity_each_process));
        said += &format!("  tab icon colour: {}\n", config.tab_icon_colour.word());
        said += &format!("  tab icon tint: {}\n", config.tab_icon_tint.word());
        said += &format!("  tab icon count: {}\n", config.tab_icon_count.shown());
        said += &format!("  tabs fill: {}\n", word(config.tabs_fill));
        said += &format!("  shell icons: {}\n", config.shell_icons.word());
        said += &format!("  tab numbers: {}\n", word(config.tab_numbers));
        said += &format!("  tab bounce: {}\n", word(config.tab_bounce));
        said += &format!("  tab status: {}\n", word(config.tab_status));
        said += &format!("  tab words: {}\n", word(config.tab_words()));
        said
    }

    /// The eight rows of the rail, in one card. Their titles, controls and the words that find them are what the Agents page had.
    pub(super) fn rail_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let config = &self.config;
        let undo = config.rail.undo;
        let show = self.segments(
            "rail-show",
            &[(tr!("Smart"), RailShow::Auto), (tr!("Always"), RailShow::Always), (tr!("Off"), RailShow::Never)],
            config.rail.show,
            Pick::RailShow,
            cx,
        );
        let side = self.segments(
            "rail-side",
            &[(tr!("Left"), RailSide::Left), (tr!("Right"), RailSide::Right)],
            config.rail.side,
            Pick::RailSide,
            cx,
        );
        let undo_stepper = self.stepper_walk(
            "undo",
            if undo <= 0.0 { tr!("Off").to_string() } else { crate::elapsed::took(std::time::Duration::from_secs_f32(undo)) },
            Some(Pick::RailUndo(undo)),
            (undo - UNDO_STEP >= UNDO_SECONDS.0).then_some(Pick::RailUndo(undo - UNDO_STEP)),
            (undo + UNDO_STEP <= UNDO_SECONDS.1).then_some(Pick::RailUndo(undo + UNDO_STEP)),
            Some(number_drag::Walk::new(f64::from(undo), number_drag::Step::whole(f64::from(UNDO_STEP)), (f64::from(UNDO_SECONDS.0), f64::from(UNDO_SECONDS.1)), |seconds| Pick::RailUndo(seconds as f32))),
            cx,
        );
        let outside = self.switch("rail-outside", config.rail.outside, Pick::RailOutside, cx);
        let tile_keys = self.switch("rail-tile-keys", config.rail.tile_keys, Pick::RailTileKeys, cx);
        let haptics = self.switch("rail-haptics", config.rail.haptics, Pick::RailHaptics, cx);
        let peeks = self.segments(
            "rail-peeks",
            &[(tr!("Briefly"), RailPeeks::Briefly), (tr!("Never"), RailPeeks::Never)],
            config.rail.peeks,
            Pick::RailPeeks,
            cx,
        );
        let activity_idle = self.switch("activity-idle", config.activity_idle, Pick::ActivityIdle, cx);
        let activity_each = self.switch("activity-each-process", config.activity_each_process, Pick::ActivityEachProcess, cx);
        let tabs_fill = self.switch("tabs-fill", config.tabs_fill, Pick::TabsFill, cx);
        let tab_numbers = self.switch("tab-numbers", config.tab_numbers, Pick::TabNumbers, cx);
        let tab_bounce = self.switch("tab-bounce", config.tab_bounce, Pick::TabBounce, cx);
        let tab_words = self.switch("tab-words", config.tab_words(), Pick::TabWords, cx);
        let numbers = numbers_row();
        let middle = named(
            widgets::button("rail-position-middle", tr!("Middle"), Kind::Secondary, self.theme)
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::RailMiddle))),
            || "rail-position-middle".to_string(),
        );
        vec![
            self.row(
                tr!("Show"),
                tr!("Smart shows it only while Cursio is behind"),
                "rail edge pill strip notch smart auto always never off point at it to open it in front too",
                show,
            ),
            self.row(tr!("Side"), tr!("Which edge of the window the rail sits on"), "rail left right edge drag move across", side),
            self.row(
                tr!("Position"),
                tr!("Drag the rail along its edge, or put it back in the middle"),
                "rail middle center drag move reset along the edge to the other one",
                middle,
            ),
            self.row(tr!("Take an answer back for"), tr!("Esc takes a picked answer back"), "undo esc", undo_stepper),
            self.row(
                tr!(OUTSIDE_TITLE),
                outside_about(),
                OUTSIDE_WORDS,
                outside,
            ),
            self.row(tr!(TILE_KEYS_ROW.0), tr!(TILE_KEYS_ROW.1), TILE_KEYS_ROW.2, tile_keys),
            self.row(tr!(HAPTICS_ROW.0), tr!(HAPTICS_ROW.1), HAPTICS_ROW.2, haptics),
            self.row(tr!(PEEKS_ROW.0), tr!(PEEKS_ROW.1), PEEKS_ROW.2, peeks),
            Item::Heading(tr!("Vertical tabs")),
            Item::About(tr!("The funnel at the foot of the list shows only the tabs where something goes on. These say what counts as that, and how a tab shows it.")),
            self.row(tr!(IDLE_ROW.0), tr!(IDLE_ROW.1), IDLE_ROW.2, activity_idle),
            self.row(tr!(EACH_ROW.0), tr!(EACH_ROW.1), EACH_ROW.2, activity_each),
            Item::Heading(tr!("Tabs")),
            // The strip of three sample tabs that follows these switches and the ones of the Appearance page (b4156): between the head and the rows, as it stands under `Icons`.
            Item::Block { label: "", words: "", body: self.tab_icons_preview() },
            self.row(tr!(FILL_ROW.0), tr!(FILL_ROW.1), FILL_ROW.2, tabs_fill),
            self.row(numbers.0, numbers.1, numbers.2, tab_numbers),
            self.row(tr!(BOUNCE_ROW.0), tr!(BOUNCE_ROW.1), BOUNCE_ROW.2, tab_bounce),
            self.row(tr!(WORDS_TITLE), tr!(WORDS_ABOUT), WORDS_WORDS, tab_words),
        ]
    }
}
