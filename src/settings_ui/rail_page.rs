//! The Rail page of the settings, the first page built on the calm shape (`calm.rs`): three rows and the fold `Advanced` with five. The rail that shows the agents at an edge of the window, and the eight things to say about it
//! (when it shows, which edge, where along the edge, how long an answer can be taken back, whether the agents that were not
//! started in Cursio are on it, whether Ctrl-Opt-1 to 9 open the cards of the tiles, whether the trackpad taps for a pull of the rail,
//! and whether a small plate peeks out of the rail when an agent finishes or asks). They were the first section of the Agents page; that page is for the agents themselves, and the
//! rail has a page of its own. The six rows about what a TAB shows (what counts as activity, a line for each process, the strip that fills, the numbers, the hop of the icon, the words) were
//! here too until his A1163d ("the same thing twice"): they are in the card `Tab behaviour` of the Appearance page, with the rest of the rows about tabs. Their words stay here, beside
//! the ones of the icons (`COLOUR_ROW`, `SHELL_ROW`), which the Appearance page draws as well.

use super::miniature::{self, Edge, Facts, Scene};
use super::*;

// What the rows of the pack "the rail and the tabs" (`build117`) say: the title, the line under it, and the words that find it. The rows and the
// index that a search looks through (`searchable_of`) both read these, so that a row cannot be listed with one set of words and found by another.
/// The row of the agents that run outside Cursio (`[rail] outside`, which is off until it is turned on: his A1107a). Its title, the words that find it and the line under it are said by the row and
/// by the search from here, so that a row cannot be listed with one set of words and found by another.
pub(super) const OUTSIDE_TITLE: &str = tr_const!("Outside agents");
pub(super) const OUTSIDE_WORDS: &str = "show agents that run outside cursio elsewhere iterm cursor vscode ssh under the others with the app they run in";

/// The fold of the page: what is set once and not looked at again. Its name to the scripts is `settings-advanced-rail-more`, and the settings keep it open from one opening to the next.
pub(super) const MORE_ID: &str = "rail-more";

/// The rows that the first card of the page has before the fold, and the two that a hand on the rail itself does better (`POSITION_ROW`, `UNDO_ROW`: the rail is dragged along its edge, and a
/// picked answer is taken back by Esc), which are behind the fold with the rest.
pub(super) const SHOW_ROW: (&str, &str, &str) = (
    tr_const!("Show"),
    tr_const!("When behind: only while another app is in front"),
    "rail edge pill strip notch smart auto when behind always never off point at it to open it in front too",
);
pub(super) const SIDE_ROW: (&str, &str, &str) = (tr_const!("Side"), "", "rail left right edge drag move across which edge of the window the rail sits on");
pub(super) const POSITION_ROW: (&str, &str, &str) = (
    tr_const!("Position"),
    tr_const!("Drag the rail along its edge, or put it back in the middle"),
    "rail middle center drag move reset along the edge to the other one",
);
pub(super) const UNDO_ROW: (&str, &str, &str) = (
    tr_const!("Undo an answer"),
    tr_const!("How long Esc takes a picked answer back"),
    "undo esc take an answer back for seconds",
);

/// The line under the title of that row. It names a terminal that only a Mac has, so it goes through `system_words` (`os_words::SETTINGS_LINES` holds the pair), and it is written once
/// for the row and the search.
pub(super) fn outside_about() -> &'static str {
    // words-allow: `Chats` is the word of Cursor's own product for the conversations it shows, and the owner's own word for this row (his A1107a); the line names the agents that report from there.
    tr!(crate::os_words::system_words(tr_const!("Chats of Cursor, iTerm and ssh sessions that report through hooks")))
}

/// The row of the keys of the tiles (`Ctrl-Opt-1` to `9`): a Mac's alone, as the keys that work from any app are, so a Windows page does not draw it (`mac_only::ABSENT`).
pub(super) const TILE_KEYS_ROW: (&str, &str, &str) = (
    tr_const!("Tile keys"),
    tr_const!("Ctrl-Opt-1 to 9 open the first nine tiles from any app"),
    "keys for the tiles tile shortcut ctrl control opt option number card rail open one two three nine first nine from any app global key",
);
/// The row of the taps for the pull of the rail (`rail::pull`), which is also the one switch of the tap that a pane divider gives when a drag takes it to the middle (b3438, `pane_divider.rs`): a Mac's alone, as the trackpad that taps is (`NSHapticFeedbackManager`), so a Windows page does not draw it (`mac_only::ABSENT`).
pub(super) const HAPTICS_ROW: (&str, &str, &str) = (
    tr_const!("Trackpad taps"),
    tr_const!("A soft tap when the rail stays out, and when a dragged divider reaches the middle"),
    "taps for the pull haptic haptics feedback trackpad force touch feel vibrate pull pin pinned unpin keep stays out rail plate bell divider dividers drag dragged middle half snap panes pane",
);
/// The row of the peeks (`rail::peek`): the small plate that comes out of the rail's rest for a few seconds when an agent finishes or asks.
pub(super) const PEEKS_ROW: (&str, &str, &str) = (
    tr_const!("Peeks"),
    tr_const!("A small plate slides out for a moment when an agent finishes or asks"),
    "peeks peek plate pop out finished finishes asks asked question needs you briefly glance tile name rail rest sliver dot",
);
pub(super) const IDLE_ROW: (&str, &str, &str) = (
    tr_const!("Programs in list"),
    tr_const!("Also a tab with a program running, or one whose program ended until you see it"),
    "programs in activity activity idle processes eye only what the agents do vertical tabs list program running ended finished quiet seen shell cargo make npm build server",
);
pub(super) const EACH_ROW: (&str, &str, &str) = (
    tr_const!("Busy pane lines"),
    tr_const!("A tab with several busy panes has a line for each of them under its name"),
    "line per pane each process tab panes busy line under the name vertical tabs list activity eye agent program running one row for each pane several",
);
pub(super) const FILL_ROW: (&str, &str, &str) = (
    tr_const!("Stretch tabs"),
    tr_const!("Tabs along the top share its room"),
    "fill the strip fill strip tabs stretch equal same width wide share room along the top horizontal",
);
/// The row of the tab numbers: the key that is held is the one that goes to the tabs with a number (`⌘`, and on a PC `Ctrl`), so the line says the system's own
/// (`keymap::live::secondary_name`).
pub(super) fn numbers_row() -> (&'static str, &'static str, &'static str) {
    (
        tr!("Tab numbers"),
        crate::keymap::live::kept(tr_f!("Hold {} for a moment and the first nine tabs show their numbers", crate::keymap::live::secondary_name())),
        "tab numbers command cmd hold held shortcut key jump go to tab one two three nine first nine strip list peek show",
    )
}
pub(super) const BOUNCE_ROW: (&str, &str, &str) = (
    tr_const!("Tab icon bounce"),
    tr_const!("A tab not in front keeps hopping when its agent finishes or asks, until you look"),
    "tab icon bounce hop jump move agent finished done asks waiting turn ends not in front again repeat three seconds motion calm attention",
);
pub(super) const COLOUR_ROW: (&str, &str, &str) = (
    tr_const!("Tab icon color"),
    tr_const!("When a tab icon shows its color; Plain agent icons have none to show"),
    "tab icon colour color always active panes tabs never grey gray quiet muted when the icon shows its colour agent icons plain brand strip list overview",
);
pub(super) const SHELL_ROW: (&str, &str, &str) = (
    tr_const!("Shell icons"),
    tr_const!("Plain is one prompt for every tab with no agent"),
    "shell icons drawn plain themed ink use theme accent text colour color terminal program picture cargo node git editor tmux prompt quiet tab no agent strip list pane head",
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
        said += &format!("  rail miniature: {}\n", self.rail_miniature().said());
        said
    }

    /// The miniature of the window with the rail on it: in the look the window wears, the rail where the window says it stands now (`set_rail_place`), and where the window has not said, on the edge the file
    /// names, half way down it.
    fn rail_miniature(&self) -> Scene {
        Scene::of(&self.config, &self.theme, Facts::here()).with_rail(Edge::of(&self.config, self.rail_place))
    }

    /// The miniature as a card of the page, over the rows that say where the rail is and when it shows. It is drawn from what the page already holds, and it draws the rail dimmed where it is off, so the edge
    /// and the height that the rail would have are seen where the real one is not.
    pub(super) fn rail_scene(&self) -> Item {
        let body = div().w_full().child(miniature::picture(&self.rail_miniature()));
        Item::Card { label: "", #[cfg(test)] words: "", body: body.into_any_element() }
    }

    /// The window tells the page where its rail stands now: the edge it is on and how far down it (0 at the top, 1 at the foot), which are the window's own and no setting. A place that is told again replaces the
    /// one before, and a page that is open draws the rail there from the next frame.
    pub fn set_rail_place(&mut self, side: RailSide, at: f64, cx: &mut Context<Self>) {
        if self.rail_place != Some((side, at)) {
            self.rail_place = Some((side, at));
            cx.notify();
        }
    }

    /// The rows of the rail, in the calm shape: three before the fold `Advanced`, and behind it the five that are set once. Their controls and the words that find them are what the Agents page had.
    pub(super) fn rail_items(&self, cx: &mut Context<Self>) -> Vec<Item> {
        let config = &self.config;
        let undo = config.rail.undo;
        // Named by their English, as every control is, so that a script presses the same one in either language.
        // The first word is `When behind`; a script still presses it as `rail-show-smart` (`probe_names.tsv`).
        let show = self.segments_said(
            "rail-show",
            &[(tr_const!("When behind"), RailShow::Auto), (tr_const!("Always"), RailShow::Always), (tr_const!("Off"), RailShow::Never)],
            config.rail.show,
            Pick::RailShow,
            cx,
        );
        let side = self.segments_said(
            "rail-side",
            &[(tr_const!("Left"), RailSide::Left), (tr_const!("Right"), RailSide::Right)],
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
        let peeks = self.segments_said(
            "rail-peeks",
            &[(tr_const!("Briefly"), RailPeeks::Briefly), (tr_const!("Never"), RailPeeks::Never)],
            config.rail.peeks,
            Pick::RailPeeks,
            cx,
        );
        let middle = named(
            widgets::button("rail-position-middle", tr!("Middle"), Kind::Secondary, self.theme)
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::RailMiddle))),
            || "rail-position-middle".to_string(),
        );
        let said = |(name, hint, words): (&'static str, &'static str, &'static str)| calm::Row::new(name).hint(hint).words(words);
        let more = vec![
            self.calm_row(said(POSITION_ROW), middle),
            self.calm_row(said(UNDO_ROW), undo_stepper),
            self.calm_row(said(TILE_KEYS_ROW), tile_keys),
            self.calm_row(said(HAPTICS_ROW), haptics),
            self.calm_row(said(PEEKS_ROW), peeks),
        ];
        let card = vec![
            self.calm_row(said(SHOW_ROW), show),
            self.calm_row(said(SIDE_ROW), side),
            self.calm_row(calm::Row::new(tr!(OUTSIDE_TITLE)).hint(outside_about()).words(OUTSIDE_WORDS), outside),
        ];
        // The miniature stands over the three rows: where the rail is and when it shows are seen on it as they are chosen.
        let mut items = vec![self.rail_scene()];
        items.extend(self.calm_group(calm::Group::untitled(), card));
        items.push(self.calm_more(calm::MoreFold { id: MORE_ID }, more, cx));
        items
    }
}
