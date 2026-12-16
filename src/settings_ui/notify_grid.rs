//! The events card of the Notifications page: one line for each of the four states of an agent, with the four ways of being told across the top (one switch in each of the sixteen cells)
//! and the tone of the event at the end of its line, with the button that plays it (`tone_rows.rs`). The cells are `config::grid`'s; this file draws them and says nothing of what they do.
//!
//! Banners and Dock badge, the two switches over the card, are the masters of their columns and stay above it. A column whose master is off is not taken away: its cells stay where they
//! are, faded, and the line of each event that has such a cell on says why it is quiet (`notify_events.rs` holds the rules), so that a switch that is on and does nothing is never left unexplained.

use super::notify_events::{self, Masters, Standing};
use super::*;
use crate::config::grid::{STATES, State, WAYS, Way};
use crate::design::{Form, Lit, Shaped};

/// What the grid is called, over it, and in a search.
pub(super) const GRID_TITLE: &str = tr_const!("Events");
/// The line under that, which names the four ways. ONE line where the page is 624 points wide, which leaves 552 for it (build170 p3): it was two,
/// and nothing else moved. What Badge counts is said by the rows under the grid (`dock-badge`), so this line does not.
pub(super) const GRID_ABOUT: &str = tr_const!("Dot is the status dot on a tab");
/// The words that find the grid besides its name.
pub(super) const GRID_WORDS: &str = "notifications grid events states ways working busy needs you asks waiting blocked permission question error failed failure stopped done finished complete ready mark tab dot ring banner \
    dock badge number sound tone tones chime beep quiet play preview listen hear muted focus tick rise fall bell drop knock trill completion ding";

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
            widgets::button("notify-test", tr!("Send a test"), Kind::Secondary, self.theme).on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                // The test plays a tone of its own, one at a time with the Play buttons of the events card: a press while a tone of this page still sounds is let go of, so that two tones
                // never sound over one another and a hand that presses twice is not told twice.
                if this.events.hold.press(std::time::Instant::now(), None) == notify_events::Press::Plays {
                    cx.emit(SettingsEvent::TestNotification);
                }
            })),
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
/// The small screen of the picker and the places in it, in points: Rex Beta's In-App position is a window 112 wide and 64 high with places of 28 by 14 that stand 5 from its edge.
const SCREEN: (f32, f32) = (112.0, 64.0);
const PLACE: (f32, f32) = (28.0, 14.0);
/// How far a place stands from the edge of the screen it is nearest.
const SCREEN_PAD: f32 = 5.0;

/// Where the box that place number `at` is pressed in stands on the screen, as `(left, top, across, down)`. The place is drawn `PLACE` big and is found in a box of at least `controls::HIT`
/// each way with the place in the middle of it, as every small control of the page is (`controls::hit_box`): a place 14 high is pressed in 24, the boxes of the two rows stand apart, and no
/// box leaves the screen.
fn place_box(at: usize) -> (f32, f32, f32, f32) {
    let (column, row) = (at % 3, at / 3);
    let left = match column {
        0 => SCREEN_PAD,
        1 => (SCREEN.0 - PLACE.0) / 2.0,
        _ => SCREEN.0 - SCREEN_PAD - PLACE.0,
    };
    let top = if row == 0 { SCREEN_PAD } else { SCREEN.1 - SCREEN_PAD - PLACE.1 };
    let (across, down) = (PLACE.0.max(controls::HIT), PLACE.1.max(controls::HIT));
    (left - (across - PLACE.0) / 2.0, top - (down - PLACE.1) / 2.0, across, down)
}

/// The least a column of the grid takes: the switch (36 points) with room on each side, so that four of them and a name fit the card of a
/// window of 350 points, which is 280 wide.
const CELL: f32 = 44.0;
/// The most a column takes where the card has room to spare. The names of two ways that stand side by side are 42 points wide each in Russian, and in a column of the least they
/// stood four points apart and read as one phrase.
const CELL_MOST: f32 = 56.0;
/// The least the name of a state is given before the columns would take it.
const NAME_LEAST: f32 = 72.0;
/// How tall a row of a state is at the least: a line of its name and a switch. A row grows by the lines of its reasons and, where the tone does not fit on its line, by the line of the tone.
const ROW: f32 = 40.0;
/// How tall the line of the names of the ways is.
const HEAD: f32 = 26.0;
/// How wide the tone of an event is where it stands on the line of its event: the Reset that is before the list while the tone is not the one the app starts with, the list (a chip of 96 to
/// 160, which the names of the eight tones keep at the least in both languages) and the button that plays it. It is the same for every row, so that the switches stand over one another in each.
const TONE_WIDTH: f32 = 164.0;
/// The room the button that plays a tone takes at the end of the line, its gap included: the name of the column over the tones stands over the list and not over this.
const PLAY_ROOM: f32 = controls::ICON_BUTTON + controls::SM;
/// How wide the card has to be for the tone to stand on the line of its event: the name of the event with room for a reason of a few words, the four columns of ways, the tone and the room
/// between them. Under it the tone stands on a line of its own under the ways of its event.
const TONE_INLINE_FROM: f32 = 120.0 + 4.0 * CELL + TONE_WIDTH + 3.0 * controls::SM;
/// How much is left of a switch that is on and says nothing now, because the switch over the card that is its master is off: the same fade as a control in `This project`.
const HELD: f32 = 0.55;
/// How tall the line of an event is, where its name, its switches and its tone stand: the row less the room over and under it. The reasons of an event stand under its name, and the row is as much
/// taller as they are.
const LINE: f32 = ROW - 2.0 * controls::XS;
/// The size of the words that say why a way is quiet, and the height of each of their lines: as the words under the title of a row say what it does.
const REASON_SIZE: f32 = 11.5;
const REASON_LINE: f32 = 15.0;

/// One column of the grid, for the name of a way and for its switches alike, so that they stand over one another: `CELL` at the least, and what the card has to spare is shared
/// between the columns up to `CELL_MOST`.
fn column() -> Div {
    div().flex_1().min_w(px(CELL)).max_w(px(CELL_MOST)).flex().justify_center()
}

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
impl SettingsView {
    /// The heading, the line under it and the card of the events, for the Notifications page. The tone of each event is on the line of its event in the card, and a search for a tone
    /// or a state finds the card by the words it has (`GRID_WORDS`): the card is one thing of the page, as the calm shape counts the things of a page.
    pub(super) fn notify_grid_items(&self, told: &config::NotificationConfig, cx: &mut Context<Self>) -> Vec<Item> {
        let mut items = vec![Item::Heading(tr!(GRID_TITLE)), Item::About(tr!(GRID_ABOUT))];
        items.push(Item::Card { label: tr!(GRID_TITLE), #[cfg(test)] words: GRID_WORDS, body: self.notify_grid(told, cx).into_any_element() });
        items
    }

    /// What the events card says, for tests and scripts: a state, and the words of the ways whose switch is on in its row; then, where a way that is on says nothing, the states that have one and why,
    /// what the page knows of a Focus, and the event whose Play was pressed while it was quiet.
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
        let masters = self.masters();
        let held: Vec<String> = STATES
            .iter()
            .filter_map(|state| {
                let why: Vec<&str> = notify_events::held(self.ways_of(*state, told), masters).into_iter().map(notify_events::Why::word).collect();
                (!why.is_empty()).then(|| format!("{} [{}]", state.word(), why.join(" ")))
            })
            .collect();
        let focus = match masters.focus_on {
            Some(true) => "on",
            Some(false) => "off",
            None => "unknown",
        };
        let mut lines = format!("  notify grid: {}\n", rows.join(" | "));
        if !held.is_empty() {
            lines.push_str(&format!("  notify held: {}\n", held.join(" | ")));
        }
        lines.push_str(&format!("  notify focus: {focus}\n"));
        if let Some(state) = self.events.told {
            lines.push_str(&format!("  notify play muted: {}\n", state.word()));
        }
        lines
    }

    /// What the switches over the card say and what the Mac says of a Focus: the facts that each way of each event is asked against (`notify_events::standing`).
    pub(super) fn masters(&self) -> Masters {
        let told = &self.config.notifications;
        Masters { banners: told.enabled, badge: self.config.dock_badge(), focus_mutes: told.focus_mute, focus_on: self.events.focus }
    }

    /// The four ways of one event with the switch of each as the file has it.
    fn ways_of(&self, state: State, told: &config::NotificationConfig) -> [(Way, bool); 4] {
        let counts = self.config.dock_badge_counts();
        WAYS.map(|way| (way, told.cell(state, way, counts)))
    }

    /// The card: a line of the names of the ways (and of the tone, where the tone stands on the line of its event), and a row for each state.
    fn notify_grid(&self, told: &config::NotificationConfig, cx: &mut Context<Self>) -> Div {
        let theme = self.theme;
        let masters = self.masters();
        let inline = self.page_line.get() >= TONE_INLINE_FROM;
        // Where `This project` is chosen the cells are the same for every project (a project may say five of the notification keys, and none
        // of these): the card is dimmed as a row of such a setting is, and says so once.
        let look = self.in_project().then(|| project_scope::dimmed(&theme, theme.text_dim));
        let tone_name = inline.then(|| {
            named(
                div()
                    .w(px(TONE_WIDTH))
                    .flex_none()
                    .ml(px(controls::SM))
                    .flex()
                    .justify_end()
                    .text_size(px(11.0))
                    .text_color(theme.text_dim)
                    .child(div().w(px(controls::SELECT_LEAST)).flex().justify_center().child(tr!("Tone")))
                    .child(div().flex_none().w(px(PLAY_ROOM))),
                || "notify-grid-way-tone".to_string(),
            )
        });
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
            .children(WAYS.into_iter().map(|way| {
                named(
                    column()
                        .text_size(px(11.0))
                        .text_color(theme.text_dim)
                        .child(tr!(way.title())),
                    move || format!("notify-grid-way-{}", way.word()),
                )
            }))
            .children(tone_name);
        let mut card = controls::settings_card(&theme).child(named_ways);
        for (at, state) in STATES.into_iter().enumerate() {
            card = card.child(self.notify_grid_row(at, state, told, masters, look, inline, cx));
        }
        named(card, || "notify-grid".to_string())
    }

    /// The row of one state: its dot (the bead of its mark, as the tab draws it) with the symbol of the state beside it, its name and, under the name, why a way of it that is on says nothing now; a
    /// switch for each way, faded where it is held back; and its tone with the button that plays it, on the line of the event where the card is wide enough for it and on a line of its own where it
    /// is not.
    #[allow(clippy::too_many_arguments)]
    fn notify_grid_row(
        &self,
        at: usize,
        state: State,
        told: &config::NotificationConfig,
        masters: Masters,
        look: Option<project_scope::Dimmed>,
        inline: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let theme = self.theme;
        // The colour of the mark that the row stands for, so that the legend is the dot of the tab and not a likeness of it (the red of a failure is the vivid one of a dot, not the pale one of words).
        let dot = crate::notify::marks::status_for(state).colour(theme);
        let ink = look.map_or((theme.text, 1.0), |look| look.title);
        let control = look.map_or(1.0, |look| look.control);
        let note_ink = look.map_or(theme.text_dim, |look| look.detail.0);
        let ways = self.ways_of(state, told);
        // The place of a way in the four keeps the id of its switch. A way that is on and held back by the switch over the card stays where it is, faded.
        let cells: Vec<Div> = ways
            .into_iter()
            .enumerate()
            .map(|(way_at, (way, on))| {
                let held = matches!(notify_events::standing(way, on, masters), Standing::Held(_));
                let switch = self.switch_for(
                    ("notify-grid", at * WAYS.len() + way_at),
                    format!("notify-grid-{}-{}", state.word(), way.word()),
                    on,
                    move |on| Pick::NotifyCell(state, way, on),
                    cx,
                );
                column().h(px(LINE)).items_center().opacity(if held { control.min(HELD) } else { control }).child(switch)
            })
            .collect();
        // What keeps the tone of the event quiet, if anything does: the tone and the button that plays it are faded then, and the button says why when it is pressed.
        let sound_on = ways.iter().any(|(way, on)| *way == Way::Sound && *on);
        let mute = notify_events::sound_mute(sound_on, masters);
        let tone = self.tone_block(at, state, mute, cx).opacity(if mute.is_some() { control.min(HELD) } else { control });
        let reasons = notify_events::lines(ways, masters, self.events.told == Some(state)).into_iter().map(|line| {
            let why = line.why;
            named(
                div()
                    .text_size(px(REASON_SIZE))
                    .line_height(px(REASON_LINE))
                    .text_color(if line.pressed { theme.warn } else { note_ink })
                    .child(why.words()),
                move || format!("notify-grid-why-{}-{}", state.word(), why.word()),
            )
        });
        let marker = div()
            .flex_none()
            .h(px(LINE))
            .flex()
            .items_center()
            .gap(px(controls::XS))
            .child(widgets::glossy_dot(dot, theme.appearance == crate::theme::Appearance::Dark))
            .child(
                div()
                    .flex_none()
                    .size(px(controls::ICON_SMALL))
                    .flex()
                    .items_center()
                    .justify_center()
                    // The tick and the ellipsis take less of their own square than the hand and the triangle, so at the same size they read smaller than those do: they are drawn one
                    // step up the ladder of sizes, and the square (`ICON_SMALL`) is the same for the four, so that the names after them stand in one line.
                    .child(match state {
                        State::Done | State::Working => glyph(state_glyph(state), controls::ICON, dot),
                        State::Needs | State::Error => glyph(state_glyph(state), controls::ICON_SMALL, dot),
                    }),
            );
        let title = div().h(px(LINE)).flex().items_center().child(
            div()
                .text_size(px(controls::SETTING_TITLE))
                .line_height(px(TITLE_LINE))
                .font_weight(crate::theme::medium())
                .text_color(ink.0)
                .opacity(ink.1)
                .child(tr!(state.title())),
        );
        let name = div()
            .flex_1()
            .min_w(px(NAME_LEAST))
            .flex()
            .items_start()
            .gap(px(controls::SM))
            .child(marker)
            .child(div().flex_1().min_w_0().flex().flex_col().child(title).children(reasons));
        let top = div().w_full().flex().items_start().py(px(controls::XS)).child(name).children(cells);
        let row = div().w_full().flex_none().relative().flex().flex_col().px(px(controls::SM));
        let row = if inline {
            row.child(top.child(div().flex_none().ml(px(controls::SM)).w(px(TONE_WIDTH)).h(px(LINE)).flex().items_center().justify_end().child(tone)))
        } else {
            // The tone under the ways: its name at the left, as the column that names it is not over it, and the list and the button at the right.
            row.child(top).child(
                div()
                    .w_full()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(controls::SM))
                    .pb(px(controls::SM))
                    .child(div().flex_none().text_size(px(12.0)).text_color(note_ink).child(tr!("Tone")))
                    .child(tone),
            )
        };
        named(row, move || format!("notify-grid-row-{}", state.word()))
    }
}

impl SettingsView {
    /// The control of the row `Notification position`: a small screen with the six places that the line can stand in, the one that stands now lit in the accent with a tick and the others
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
            let (left, top, across, down) = place_box(at);
            let (on, pick) = (chosen == Some(at), Pick::NoticePosition(*place));
            let name = format!("notice-position-{}", probe::slug(words, || at.to_string()));
            let said = tr!(*words);
            // The place is drawn `PLACE` big and is found in the box of `place_box`, which is what is pressed, rested on and named; the drawn place is the fill inside it. The place that is
            // chosen carries a tick, as Rex Beta's does, so that it is told by its shape as well as by its fill. The tick takes little of its own square, so it is drawn one step up the ladder of
            // sizes in a box of the small one (as the tick of the grid is), which keeps it in the place and gives it the weight of Rex Beta's bold one.
            let drawn = div()
                .id(("notice-place-drawn", at))
                .flex_none()
                .w(px(PLACE.0))
                .h(px(PLACE.1))
                .flex()
                .items_center()
                .justify_center()
                .shaped(Form::Chip)
                .when(on, |place| {
                    // accent: press — the place that is chosen is what is on, filled as a switch that is on is
                    place.bg(theme.accent).child(
                        div().flex_none().size(px(controls::ICON_SMALL)).flex().items_center().justify_center().child(glyph(assets::CHECK, controls::ICON, theme.on_fill)),
                    )
                })
                .when(!on, |place| place.bg(quiet).lit_shaped(&theme, Lit::Chip));
            let place = div()
                .id(("notice-place", at))
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(across))
                .h(px(down))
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
        // A little air above and below the picture, so that its ring and its foot do not touch the edges of the row it stands in.
        self.with_reset("notice-position", div().flex_none().py(px(controls::XS)).child(stop), reset, cx)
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
    fn each_place_is_pressed_in_a_box_of_its_own_that_stays_on_the_screen() {
        let boxes: Vec<(f32, f32, f32, f32)> = (0..PLACES.len()).map(place_box).collect();
        for (at, (left, top, across, down)) in boxes.iter().enumerate() {
            assert!(*across >= controls::HIT && *down >= controls::HIT, "place {at} is found in {across} by {down}, under the {} that every control is found in", controls::HIT);
            assert!(*left >= 0.0 && *top >= 0.0 && left + across <= SCREEN.0 && top + down <= SCREEN.1, "place {at} is pressed outside the screen: {:?}", boxes[at]);
        }
        for (at, one) in boxes.iter().enumerate() {
            for (to, other) in boxes.iter().enumerate().skip(at + 1) {
                let apart = one.0 + one.2 <= other.0 || other.0 + other.2 <= one.0 || one.1 + one.3 <= other.1 || other.1 + other.3 <= one.1;
                assert!(apart, "the boxes of places {at} and {to} meet: {one:?} and {other:?}");
            }
        }
    }

    #[test]
    fn the_picture_and_the_setting_say_the_same_place_for_every_value() {
        use config::NoticePosition::{BottomCenter, BottomLeft, BottomRight, TopCenter, TopLeft, TopRight};
        let all = [TopLeft, TopCenter, TopRight, BottomLeft, BottomCenter, BottomRight];
        // A match with no wildcard: a value that is added to the setting stops this test from compiling until it is listed above, and so until the picture is asked for a place for it.
        for value in all {
            match value {
                TopLeft | TopCenter | TopRight | BottomLeft | BottomCenter | BottomRight => {}
            }
        }
        assert_eq!(PLACES.len(), all.len(), "the picture has a place for each value and no more");
        for value in all {
            let at = PLACES.iter().position(|(place, _)| *place == value).unwrap_or_else(|| panic!("{value:?} has no place in the picture"));
            assert_eq!(PLACES.iter().filter(|(place, _)| *place == value).count(), 1, "{value:?} has more than one place in the picture");
            // Where the place stands on the small screen is where the value says the line stands: the row, and the column.
            let (left, top, across, down) = place_box(at);
            let (x, y) = (left + across / 2.0, top + down / 2.0);
            assert_eq!(y < SCREEN.1 / 2.0, value.at_top(), "{value:?} stands in the {} half of the picture", if value.at_top() { "upper" } else { "lower" });
            assert_eq!(x < SCREEN.0 / 3.0, value.at_left(), "{value:?} stands in the {} third of the picture", if value.at_left() { "left" } else { "other" });
            assert_eq!(x > SCREEN.0 * 2.0 / 3.0, value.at_right(), "{value:?} stands in the {} third of the picture", if value.at_right() { "right" } else { "other" });
            if !value.at_left() && !value.at_right() {
                assert!((x - SCREEN.0 / 2.0).abs() < 1.0, "{value:?} stands in the middle column of the picture, and its box is at {x}");
            }
            // The word that names the place, which the probe of its press is made of, is the word the file has for the value.
            let named = probe::slug(PLACES[at].1, String::new);
            assert_eq!(named, value.word().replace('_', "-"), "{value:?} is named {named:?} in the picture");
        }
    }

    #[test]
    fn the_columns_fit_the_narrowest_card() {
        // A window of 350 points gives a card of 280 (seen in the picture of 2026-10-31); the name and four columns must fit it.
        let least = NAME_LEAST + CELL * WAYS.len() as f32 + controls::SM * 2.0;
        assert!(least <= 280.0, "the grid wants {least} points");
    }
}
