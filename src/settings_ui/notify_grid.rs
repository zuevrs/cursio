//! The grid of the Notifications page (`build106`): the four states of an agent down the side, the four ways of being told across the
//! top, one switch in each of the sixteen cells. The cells are `config::grid`'s; this file draws them and says nothing of what they do.
//!
//! Banners and Dock badge, the two switches that stood on the page before the grid, are the masters of their columns and stay above it as
//! they were: a banner cell speaks only while Banners is on, a badge cell only while Dock badge is on, and a column whose master is off
//! is drawn faded (the switches in it still work, and keep what they say for when the master comes back).

use super::*;
use crate::config::grid::{STATES, State, WAYS, Way};
use crate::design::{Form, Shaped};

/// The word over the first card of the page: the two switches of the banners and of the badge and the choice of what the badge counts, which
/// stand over the grid (`design51`, his A835). It names what the card holds without a word that is a Mac's alone.
pub(super) const FIRST_CARD: &str = tr_const!("Banners and badge");
/// What the grid is called, over it, and in a search.
pub(super) const GRID_TITLE: &str = tr_const!("How each state is told");
/// The line under that, which names the four ways. ONE line where the page is 624 points wide, which leaves 552 for it (build170 p3): it was two,
/// and nothing else moved. What Badge counts is said by the rows under the grid (`dock-badge`), so this line does not.
pub(super) const GRID_ABOUT: &str = tr_const!("Mark is the dot on a tab. Banner, Badge and Sound reach you elsewhere");
/// The words that find the grid besides its name.
pub(super) const GRID_WORDS: &str = "notifications grid states ways working needs you waiting error failed done finished mark tab dot ring banner dock badge number sound tone chime beep quiet";

/// What the row `Sound volume` says under its title (`notifications.sound_volume`, b2025), and the words that find it: the page's row and the search's table share them.
pub(super) fn sound_volume_about() -> &'static str {
    tr!("How loud the tones are; the system\u{2019}s volume still applies")
}
pub(super) const SOUND_VOLUME_WORDS: &str = "sound volume loud louder quiet quieter softer tone tones chime beep signal level notifications";

/// What the row `Test notification` says under its title: what the press will do, which is not the same while the banners are off. The page's row and the search's table share it.
pub(super) fn test_notification_about(banners: bool) -> &'static str {
    if banners {
        tr!("Shows one banner and plays one tone, as set above")
    } else {
        tr!("Banners are off, so only the tone plays")
    }
}
pub(super) const TEST_NOTIFICATION_WORDS: &str = "test notification banner tone sound try send preview check hear see alert chime permission volume";

impl SettingsView {
    /// The row `Test notification`: one button that asks the window for a notification of its own, so that the banner and the tone can be seen and heard as they are set. It stands
    /// in the first card, under the volume that it tries, whether the banners are on or not (the tone plays with them off as well), and writes nothing.
    pub(super) fn test_notification_row(&self, cx: &mut Context<Self>) -> Item {
        let send = named(
            widgets::button("notify-test", tr!("Send a test"), Kind::Secondary, self.theme)
                .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(SettingsEvent::TestNotification))),
            || "notify-test".to_string(),
        );
        self.row(tr!("Test notification"), test_notification_about(self.config.notifications.enabled), TEST_NOTIFICATION_WORDS, send)
    }
}

/// What the row `Notification position` says under its title (`notifications.position`, b3506), and the words that find it: the page's row and the search's table share them.
pub(super) fn notice_position_about() -> &'static str {
    tr!("Where the line that says what the window did stands over the panes")
}
pub(super) const NOTICE_POSITION_WORDS: &str = "notice position where notices appear toast toasts corner banner position top bottom left right middle center centre line message notifications";

/// The six places the line that says what the window did can stand in, in the order the picker lays them (the top row from the left, then the bottom row), each with the
/// word that names it: the word is also what a place says when it is rested on and what a screen reader says of it.
const PLACES: [(config::NoticePosition, &str); 6] = [
    (config::NoticePosition::TopLeft, tr_const!("Top left")),
    (config::NoticePosition::TopCenter, tr_const!("Top center")),
    (config::NoticePosition::TopRight, tr_const!("Top right")),
    (config::NoticePosition::BottomLeft, tr_const!("Bottom left")),
    (config::NoticePosition::BottomCenter, tr_const!("Bottom center")),
    (config::NoticePosition::BottomRight, tr_const!("Bottom right")),
];
/// The small screen of the picker and the places in it, in points: Rex Beta's In-App position is a window 112 points wide with the places 28 wide inside it, and a screen is
/// wider than it is tall, so the height is ours.
const SCREEN: (f32, f32) = (112.0, 72.0);
const PLACE: (f32, f32) = (28.0, 16.0);
/// How far a place stands from the edge of the screen it is nearest.
const SCREEN_PAD: f32 = 8.0;

/// The width of a column of the grid: the switch (36 points) with room on each side, so that four of them and a name fit the card of a
/// window of 350 points, which is 280 wide.
const CELL: f32 = 44.0;
/// The least the name of a state is given before the columns would take it.
const NAME_LEAST: f32 = 72.0;
/// How tall a row of a state is: a line of its name and a switch, not the two lines of a row that has words under its title.
const ROW: f32 = 40.0;
/// How tall the line of the names of the ways is.
const HEAD: f32 = 26.0;
/// The size of the dot that tells which state a row is.
const DOT: f32 = 7.0;

/// The picture that stands beside the dot of a state: Rex Beta's four symbols for the same four states (an ellipsis, a raised hand, a triangle with a mark in it, a tick), so that a
/// state is told by its shape as well as by its colour. It is drawn in the colour of the dot.
fn state_glyph(state: State) -> &'static str {
    match state {
        State::Working => assets::MORE,
        State::Needs => assets::HAND,
        State::Error => assets::ALERT,
        State::Done => assets::CHECK,
    }
}
/// How big the picture of a state is drawn inside its square: the tick takes less of its own square than the other three, so at the same size it reads smaller than they do and is
/// drawn a quarter larger. The square (`ICON_SMALL`) is the same for the four, so that the names after them stand in one line.
fn glyph_size(state: State) -> f32 {
    if matches!(state, State::Done) { controls::ICON_SMALL * 1.25 } else { controls::ICON_SMALL }
}
/// How much of its ink a column keeps while the old switch that is its master is off.
const IDLE: f32 = 0.5;

/// What a second quiet line under the grid says while a column of it is faded: which switch of the page brings the column back, and that it
/// stands above the grid (`Banners` and `Dock badge`, the masters of the two columns, are the rows over it; Mark and Sound have no master).
/// None while no column is faded, so that the page is as quiet as it was. Rex says the same of its own grid: "Turn on Show system notifications
/// under Program Activity to get notifications."
pub(super) fn faded_columns_words(banner_faded: bool, badge_faded: bool) -> Option<&'static str> {
    match (banner_faded, badge_faded) {
        (false, false) => None,
        (true, false) => Some(tr!("Turn on Banners above to use the Banner column")),
        (false, true) => Some(tr!("Turn on Dock badge above to use the Badge column")),
        (true, true) => Some(tr!("Turn on Banners and Dock badge above to use the Banner and Badge columns")),
    }
}

impl SettingsView {
    /// The heading, the line under it and the card of the grid, for the Notifications page.
    pub(super) fn notify_grid_items(&self, told: &config::NotificationConfig, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items = vec![Item::Heading(tr!(GRID_TITLE)), Item::About(tr!(GRID_ABOUT))];
        if let Some(words) = faded_columns_words(self.grid_idle(Way::Banner, told), self.grid_idle(Way::Badge, told)) {
            items.push(Item::About(words));
        }
        items.push(Item::Card { label: tr!(GRID_TITLE), words: GRID_WORDS, body: self.notify_grid(told, cx).into_any_element() });
        items
    }

    /// What the grid says, for tests and scripts: a state, and the words of the ways whose switch is on in its row.
    pub(super) fn describe_grid(&self) -> String {
        let told = &self.config.notifications;
        let counts = self.config.dock_badge_counts();
        let rows: Vec<String> = STATES
            .iter()
            .map(|state| {
                let ways: Vec<&str> = WAYS.iter().filter(|way| told.cell(*state, **way, counts)).map(|way| way.word()).collect();
                format!("{} [{}]", state.word(), ways.join(" "))
            })
            .collect();
        format!("  notify grid: {}\n", rows.join(" | "))
    }

    /// Whether a column is faded: its master is off, so no cell in it speaks now.
    fn grid_idle(&self, way: Way, told: &config::NotificationConfig) -> bool {
        match way {
            Way::Banner => !told.enabled,
            Way::Badge => !self.config.dock_badge(),
            Way::Mark | Way::Sound => false,
        }
    }

    /// The card: a line of the names of the ways, and a row for each state.
    fn notify_grid(&self, told: &config::NotificationConfig, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        // Where `This project` is chosen the cells are the same for every project (a project may say five of the notification keys, and none
        // of these): the card is dimmed as a row of such a setting is, and says so once.
        let look = self.in_project().then(|| project_scope::dimmed(&theme, theme.text_dim));
        let fade = |way: Way| if self.grid_idle(way, told) { IDLE } else { 1.0 };
        let named_ways = div()
            .w_full()
            .flex_none()
            .flex()
            .items_center()
            .px(px(controls::SM))
            .h(px(HEAD))
            .child(div().flex_1().min_w(px(NAME_LEAST)).when_some(look, |side, look| {
                side.child(named(
                    div().text_size(px(11.5)).text_color(look.note.0).child(tr!(project_scope::SAME_FOR_EVERY_PROJECT)),
                    || "settings-same-notification-grid".to_string(),
                ))
            }))
            .children(WAYS.map(|way| {
                named(
                    div()
                        .w(px(CELL))
                        .flex_none()
                        .flex()
                        .justify_center()
                        .text_size(px(11.0))
                        .text_color(theme.text_dim)
                        .opacity(fade(way))
                        .child(tr!(way.title())),
                    move || format!("notify-grid-way-{}", way.word()),
                )
            }));
        let mut card = controls::settings_card(&theme).child(named_ways);
        for (at, state) in STATES.into_iter().enumerate() {
            card = card.child(self.notify_grid_row(at, state, told, look, cx));
        }
        named(card, || "notify-grid".to_string())
    }

    /// The row of one state: its dot (in the colour of its mark) with the symbol of the state beside it, its name, and a switch for each way.
    fn notify_grid_row(
        &self,
        at: usize,
        state: State,
        told: &config::NotificationConfig,
        look: Option<project_scope::Dimmed>,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = self.theme;
        let dot = match state {
            State::Working => theme.working(),
            State::Needs => theme.waiting,
            State::Error => theme.danger,
            State::Done => theme.done,
        };
        let ink = look.map_or((theme.text, 1.0), |look| look.title);
        let control = look.map_or(1.0, |look| look.control);
        let cells = WAYS.into_iter().enumerate().map(|(way_at, way)| {
            let switch = self.switch_for(
                ("notify-grid", at * WAYS.len() + way_at),
                format!("notify-grid-{}-{}", state.word(), way.word()),
                told.cell(state, way, self.config.dock_badge_counts()),
                move |on| Pick::NotifyCell(state, way, on),
                cx,
            );
            div()
                .w(px(CELL))
                .flex_none()
                .flex()
                .justify_center()
                .opacity(control * if self.grid_idle(way, told) { IDLE } else { 1.0 })
                .child(switch)
        });
        named(
            div()
                .w_full()
                .flex_none()
                .flex()
                .items_center()
                .h(px(ROW))
                .px(px(controls::SM))
                .child(
                    div()
                        .flex_1()
                        .min_w(px(NAME_LEAST))
                        .flex()
                        .items_center()
                        .gap(px(controls::SM))
                        .child(
                            div()
                                .flex_none()
                                .flex()
                                .items_center()
                                .gap(px(controls::XS))
                                .child(div().flex_none().size(px(DOT)).shaped(Form::Round).bg(dot))
                                .child(
                                    div()
                                        .flex_none()
                                        .size(px(controls::ICON_SMALL))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(glyph(state_glyph(state), glyph_size(state), dot)),
                                ),
                        )
                        .child(
                            div()
                                .text_size(px(controls::SETTING_TITLE))
                                .line_height(px(TITLE_LINE))
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                                .text_color(ink.0)
                                .opacity(ink.1)
                                .child(tr!(state.title())),
                        ),
                )
                .children(cells),
            move || format!("notify-grid-row-{}", state.word()),
        )
    }
}

impl SettingsView {
    /// The control of the row `Notification position`: a small screen with the six places that the line can stand in, the one that stands now lit in the accent and the others
    /// quiet until the pointer is on them (Rex Beta's In-App position is the same small window of places). One stop of the Tab key for the whole screen, as a row of words is:
    /// Left and Right go from place to place, Up and Down to the other row, and each goes to a place and chooses it. It writes the one key of the place and nothing else.
    pub(super) fn notice_places(&self, current: config::NoticePosition, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let values: Vec<config::NoticePosition> = PLACES.iter().map(|(place, _)| *place).collect();
        let reset = row_reset::of_choice(&values, &current, Pick::NoticePosition);
        #[cfg(all(test, feature = "offscreen"))]
        values.iter().for_each(|place| built(Pick::NoticePosition(*place)));
        let chosen = values.iter().position(|place| *place == current);
        // Rex lifts a place that is not chosen with white: a twentieth of it on a dark window, half of it on a light one.
        let quiet = if theme.appearance == crate::theme::Appearance::Dark { gpui_kit::hsla(0.0, 0.0, 1.0, 0.05) } else { gpui_kit::hsla(0.0, 0.0, 1.0, 0.5) };
        let places = PLACES.iter().enumerate().map(|(at, (place, words))| {
            let (column, row) = (at % 3, at / 3);
            let left = match column {
                0 => SCREEN_PAD,
                1 => (SCREEN.0 - PLACE.0) / 2.0,
                _ => SCREEN.0 - SCREEN_PAD - PLACE.0,
            };
            let top = if row == 0 { SCREEN_PAD } else { SCREEN.1 - SCREEN_PAD - PLACE.1 };
            let (on, pick) = (chosen == Some(at), Pick::NoticePosition(*place));
            let name = format!("notice-position-{}", probe::slug(words, || at.to_string()));
            let said = tr!(*words);
            // The place is drawn 16 points high and is found in a box of `HIT` points at the least that stands on it, as every small control of the page is (`controls::hit_box`): the box is
            // what is pressed, rested on and named, and the drawn place is the fill inside it.
            let drawn = div()
                .id(("notice-place-drawn", at))
                .flex_none()
                .w(px(PLACE.0))
                .h(px(PLACE.1))
                .shaped(Form::Chip)
                .when(on, |place| place.bg(theme.accent))
                .when(!on, |place| place.bg(quiet).eased_hover_press_tone(&theme, Tone::Floating));
            let (found_across, found_down) = (PLACE.0.max(controls::HIT), PLACE.1.max(controls::HIT));
            let place = div()
                .id(("notice-place", at))
                .absolute()
                .left(px(left - (found_across - PLACE.0) / 2.0))
                .top(px(top - (found_down - PLACE.1) / 2.0))
                .w(px(found_across))
                .h(px(found_down))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .tooltip(widgets::tip(said, None, None, theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pick(pick.clone(), cx)))
                .child(drawn);
            named(controls::announce_choice(place, said, on), move || name.clone())
        });
        let screen = div().relative().flex_none().w(px(SCREEN.0)).h(px(SCREEN.1)).shaped(Form::Card).tone(&theme, Tone::Well).edge(&theme, Tone::Well).children(places);
        let keyed = values.clone();
        let stop = self.stop_of(
            "notice-position",
            Form::Card.corner(),
            move |this, event, _, cx| {
                let key = event.keystroke.key.as_str();
                let from = chosen.unwrap_or(0);
                let to = match key {
                    // The other row, in the same column; a key that is held stays where it is, so that it does not go back and forth.
                    "up" | "down" => Some(if event.is_held { from } else { (from + 3) % PLACES.len() }),
                    _ => keys::choice_key(key, from, keyed.len(), event.is_held),
                };
                let Some(to) = to else { return false };
                if let Some(place) = keyed.get(to).filter(|_| Some(to) != chosen) {
                    this.pick(Pick::NoticePosition(*place), cx);
                }
                true
            },
            screen,
            cx,
        );
        self.with_reset("notice-position", div().flex_none().child(stop), reset, cx)
    }
}

/// What the search is given of the grid: its name, nothing under it, and the words that find it.
pub(super) fn searchable() -> (&'static str, String, &'static str, Option<&'static str>) {
    (tr!(GRID_TITLE), String::new(), GRID_WORDS, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::grid;

    #[test]
    fn the_card_has_a_column_for_each_way_and_a_row_for_each_state() {
        assert_eq!((STATES.len(), WAYS.len()), (4, 4));
        // The names that a script clicks are the keys of the file: the grid is one table, read two ways.
        for state in STATES {
            for way in WAYS {
                assert_eq!(format!("{}_{}", state.word(), way.word()), grid::key(state, way));
            }
        }
    }

    #[test]
    fn every_row_and_every_column_of_the_card_has_a_title_in_the_language_of_the_window() {
        // The titles are English keys that the card looks up as it draws (`tr!`): a title with no row in the Russian table would stand in English in the middle of a Russian card (b4919).
        let _speaking = crate::testkit::i18n::forced::speak(crate::i18n::Lang::Ru);
        let is_russian = |text: &str| text.chars().any(|letter| ('\u{400}'..='\u{4ff}').contains(&letter));
        for state in STATES {
            let said = tr!(state.title());
            assert!(is_russian(said), "the row {} is said as {said:?}", state.word());
        }
        for way in WAYS {
            let said = tr!(way.title());
            assert!(is_russian(said), "the column {} is said as {said:?}", way.word());
        }
    }

    #[test]
    fn the_columns_fit_the_narrowest_card() {
        // A window of 350 points gives a card of 280 (seen in the picture of 2026-10-31); the name and four columns must fit it.
        let least = NAME_LEAST + CELL * WAYS.len() as f32 + controls::SM * 2.0;
        assert!(least <= 280.0, "the grid wants {least} points");
    }
}
