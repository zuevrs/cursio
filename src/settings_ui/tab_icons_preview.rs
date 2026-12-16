//! The strip over the rows of the tab switches (b4156; Rex Beta begins its page of tabs with a small strip that draws the tab icons and follows the switches under it). It began as one stack of
//! three cards (b3327) and is three sample tabs now, an agent at work, a Terminal and a Browser, so that every switch of the group has something to move: the icons (`Agent icons`, `Tab icon colour`,
//! `Shell icons`, `Tab icon tint`, `Tab icon count`), the mark of how a tab stands (`Activity in tabs`), the word after the title (`Words on tabs`), the strip that shares its room (`Fill the strip`)
//! and where the tabs stand (chips in a row along the top or the foot, rows in a column at an edge).
//!
//! The tab bar draws a chip inside the window's own list of tabs, which a settings window has none of, so the chip is put together here from the places the bar takes its pieces from: the heights are
//! `design::top_row` and `scale::row_height`, the stack of cards is `mark::stack` with `mark::tile_at`, the rule of the colour is `mark::colour_shows` and the mark is what `notify::marks` leaves of it.
//! The paint of a card (`widgets::agent_icons`, `mark::shell_icons`, `mark::tab_icon_tint`) is the window's own, which the shell keeps in step with the file for the tabs and for this strip alike.
//!
//! What the strip shows is read from the settings by `Look::of`, a plain value made from the one `Config` that the tab bar reads (the same fields, and `tab_words` through the accessor the bar asks), so
//! that a switch that is flipped changes the value and the strip with it, and a test can say so without drawing anything. It takes no press and says no word, so a search has nothing to find in it.

use super::*;
use crate::config::{TabIconColour, TabsPlace};
use crate::mark::{self, Status, stack};
use crate::design::{Form, Shaped};

/// The probe name of the strip. Each of its tabs is this and `-tab-N`, and each card of the stack of the first tab is this and `-N`, N the number of cards in front of it (`-0` is the front one).
pub(super) const NAME: &str = "tab-icons-preview";

/// The probe name of a part of the strip: the strip's own name, a dash and the part. The name is a variable here, so that the text of the format stays a name that no person reads.
fn part(of: impl std::fmt::Display) -> String {
    let name = NAME;
    format!("{name}-{of}")
}

/// What a card of a sample tab shows: an agent by the name that the marks know it by, a program that is no agent by the name it is run by, or the globe of the Browser.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Card {
    Agent(&'static str),
    Program(&'static str),
    Browser,
}

/// One sample tab: its title, its panes (the card of the pane in front first), whether its agent is at work and whether it is the tab in front.
struct Sample {
    title: &'static str,
    cards: &'static [Card],
    working: bool,
    front: bool,
}

/// The three tabs. The first is an agent at work with a pane that has no agent in it and another agent behind that, three cards, so that `Tab icon count` has something to cut and `Shell icons` a card to
/// change. The program of the second is one that has a picture of its own, so that `Shell icons` has a drawn card, a plain prompt and a themed card to tell apart.
const SAMPLES: [Sample; 3] = [
    Sample {
        title: tr_const!("Fix the build"),
        cards: &[Card::Agent(crate::vendors::claude::SPEC.key), Card::Program("node"), Card::Agent(crate::vendors::codex::SPEC.key)],
        working: true,
        front: true,
    },
    Sample { title: tr_const!("Terminal"), cards: &[Card::Program("git")], working: false, front: false },
    Sample { title: tr_const!("Browser"), cards: &[Card::Browser], working: false, front: false },
];

/// The size of the title of a tab, as the bar sets it (medium weight).
const TITLE_SIZE: f32 = 13.0;
/// The room from the end of the title to the word before the x and to the x, and from the x to the edge of its tab; and the room that a tab with no x keeps at its end, so that the tab does not grow for one.
const CLOSE_GAP: f32 = 1.0;
const CLOSE_AFTER: f32 = 3.0;
const NO_CLOSE_AFTER: f32 = 20.0;
/// The capsule that says how the tab stands, as the bar draws it: how high it is, how big its words are, the room at its sides and how much of the state's colour is behind them.
const CAPSULE_HEIGHT: f32 = 14.0;
const CAPSULE_SIZE: f32 = 10.5;
const CAPSULE_SIDE: f32 = 6.0;
const CAPSULE_FILL: f32 = 0.16;
/// The size of the quiet `+N` that says how many panes more than the cards a tab has.
const MORE_SIZE: f32 = 11.0;

/// What the strip is drawn from: the part of the settings that the tab bar reads to draw a tab, taken from the one `Config` that the bar reads. A switch of the group that is flipped changes it, and so the strip.
/// What the tab bar does not draw (the numbers that Cmd brings, the hop of a tab that waits) is not in it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Look {
    /// Where the tabs stand: chips in a row along the top or the foot, rows in a column at the left or the right edge (`tabs`, `strip_at`, `tabs_side`).
    pub(super) place: TabsPlace,
    /// Whether a tab draws the mark of how its agent stands (`tab_status`).
    pub(super) status: bool,
    /// Whether the tabs of the strip say it in a word after the title (`tab_words`).
    pub(super) words: bool,
    /// Whether the tabs of the strip share its room (`tabs_fill`).
    pub(super) fill: bool,
    /// How many cards a tab stacks at the most (`tab_icon_count`).
    pub(super) cards: usize,
    /// When an icon shows its colour (`tab_icon_colour`).
    pub(super) colour: TabIconColour,
}

impl Look {
    /// The look of the settings as they are.
    pub(super) fn of(config: &Config) -> Look {
        Look {
            place: TabsPlace::of(config),
            status: config.tab_status,
            words: config.tab_words(),
            fill: config.tabs_fill,
            cards: config.tab_icon_count.cards(),
            colour: config.tab_icon_colour,
        }
    }

    /// Whether the tabs stand as a list at an edge, and not as a strip.
    fn is_list(self) -> bool {
        self.place.layout() == config::TabsLayout::Vertical
    }
}

/// How many cards of a sample the stack draws: the panes it has, as many as `Tab icon count` lets a tab show.
fn drawn(look: Look, sample: &Sample) -> usize {
    sample.cards.len().min(look.cards)
}

/// The mark at the corner of the card in front, as a tab draws it: the sign of work for the agent at work where `Activity in tabs` is on and the grid of notifications keeps that mark.
fn mark_of(look: Look, sample: &Sample) -> Option<Status> {
    sample.working.then_some(Status::Working).filter(|_| look.status).and_then(|status| crate::notify::marks::keep(Some(status)))
}

/// Whether the tab says how it stands in a word after its title: only the strip has the word (a row of the list does not), and the bar draws it whatever `tab_status` says of the mark.
fn says_word(look: Look, sample: &Sample) -> bool {
    sample.working && look.words && !look.is_list() && crate::notify::marks::keep(Some(Status::Working)).is_some()
}

/// The face and the tint of a card: an agent by its mark, a program by its picture, the Browser by its globe.
fn face_of(card: Card) -> (widgets::Face, widgets::Tint) {
    match card {
        Card::Agent(name) => (crate::chat_ui::agent_list::face_of(name), widgets::Tint::from(mark::auto_rgb(name))),
        Card::Program(program) => {
            let tile = mark::head_tile(None, Some(program));
            (tile.face, tile.tint)
        }
        Card::Browser => {
            let tile = mark::browser_tile();
            (tile.face, tile.tint)
        }
    }
}

/// The word that says how the tab stands, in the colour of that state on a fill of it: the one state that the samples are in.
fn capsule_of(theme: Theme) -> AnyElement {
    let pill = div()
        .flex_none()
        .flex()
        .items_center()
        .h(px(CAPSULE_HEIGHT))
        .px(px(CAPSULE_SIDE))
        .whitespace_nowrap()
        .shaped(Form::Press)
        .bg(Status::Working.colour(theme).opacity(CAPSULE_FILL))
        .text_size(px(CAPSULE_SIZE))
        .font_weight(crate::theme::medium())
        .text_color(Status::Working.word_colour(theme))
        .child(SharedString::from(tr!("Working")));
    named(pill, || part("words")).into_any_element()
}

/// The cards of a sample row of the list as the fan of a real row lies at rest (`sidebar::fan`): a square for each pane, each one after the one before it with the rest overlapping it, the card
/// in front on top, and the quiet `+N` after them for the panes that have no card. The cards of the first tab keep the names that the stack had (`tab-icons-preview-N`, N the number of cards
/// in front of it).
fn fan_of(look: Look, sample: &Sample, at: usize, theme: Theme) -> Div {
    use crate::sidebar::fan;
    let panes = drawn(look, sample);
    let count = fan::cards(panes);
    let status = mark_of(look, sample);
    let place = fan::card_place();
    let cards: Vec<AnyElement> = (0..count)
        .rev()
        .map(|depth| {
            let (face, tint) = face_of(sample.cards[depth]);
            let colour = mark::colour_shows(look.colour, sample.front, depth == 0);
            let card = if depth == 0 {
                // The sign is asked as the bar asks for it: a tab in front keeps its sign still, so this page does not ask for a frame after frame while it is open.
                let in_front = sample.front;
                mark::tile_at(place, tint, face, status, theme, colour, move |sign| {
                    crate::work_motion::mark(crate::work_motion::Place::Tab, sign, in_front, theme.working(), crate::work_motion::Beat::Own(("tab-icons-preview-mark", at).into()))
                })
            } else {
                widgets::brand_card_in(place, tint, face, None, colour, theme)
            };
            let card = match at {
                0 => named(card, move || part(depth)).into_any_element(),
                _ => card.into_any_element(),
            };
            div().absolute().top(px(0.0)).left(px(fan::left(depth, 0.0))).w(px(fan::MARK)).h(px(fan::MARK)).child(card).into_any_element()
        })
        .collect();
    let more = sample.cards.len() - count;
    let held = div().relative().flex_none().w(px(fan::width(count, 0.0))).h(px(fan::MARK)).children(cards);
    div().flex_none().flex().items_center().gap(px(controls::XS)).child(held).when(more > 0, |this| {
        let words = div().flex_none().text_size(px(MORE_SIZE)).text_color(theme.text_faint).child(SharedString::from(format!("+{more}")));
        this.child(named(words, || part("more")))
    })
}

/// The stack of cards of a sample, with the mark at the corner of the card in front and the quiet `+N` after it for the panes that have no card.
fn stack_of(look: Look, sample: &Sample, at: usize, theme: Theme) -> Div {
    if look.is_list() {
        return fan_of(look, sample, at, theme);
    }
    let shape = stack::STRIP;
    let panes = drawn(look, sample);
    let status = mark_of(look, sample);
    let cards = stack::stack(shape, panes, |slot| {
        let (face, tint) = face_of(sample.cards[slot.depth]);
        let colour = mark::colour_shows(look.colour, sample.front, slot.depth == 0);
        let card = if slot.depth == 0 {
            // The sign is asked as the bar asks for it: a tab in front keeps its sign still, so this page does not ask for a frame after frame while it is open.
            let in_front = sample.front;
            mark::tile_at(slot.place, tint, face, status, theme, colour, move |sign| {
                crate::work_motion::mark(crate::work_motion::Place::Tab, sign, in_front, theme.working(), crate::work_motion::Beat::Own(("tab-icons-preview-mark", at).into()))
            })
        } else {
            widgets::brand_card_in(slot.place, tint, face, None, colour, theme)
        };
        // The cards of the first tab keep the names that the stack had when it was the whole picture, so that what reads them reads the same cards.
        match at {
            0 => named(card, move || part(slot.depth)).into_any_element(),
            _ => card.into_any_element(),
        }
    });
    let more = sample.cards.len() - stack::shown(shape, panes);
    div().flex_none().flex().items_center().gap(px(controls::XS)).child(cards).when(more > 0, |this| {
        let words = div().flex_none().text_size(px(MORE_SIZE)).text_color(theme.text_faint).child(SharedString::from(format!("+{more}")));
        this.child(named(words, || part("more")))
    })
}

/// One sample tab, as a chip of the strip, or as a row of the list where the tabs stand at an edge.
fn tab_of(look: Look, sample: &Sample, at: usize, theme: Theme) -> AnyElement {
    let list = look.is_list();
    let rows = design::top_row();
    let height = if list { crate::scale::row_height(crate::scale::Row::Tab) } else { rows.strip.capsule };
    // A chip of the strip is a pill, half its height; a row of the list has the corners of a control.
    let form = if list { Form::Control } else { Form::Press };
    let ink = if sample.front { theme.text } else { theme.text_dim };
    // The tab in front has its x drawn at rest, as the bar draws it (`close_at_rest`); the others have it only under the pointer, which a picture has none of.
    let close = sample.front.then(|| {
        let face = div().flex_none().flex().items_center().justify_center().size(px(controls::ICON)).child(glyph(assets::CLOSE, controls::ICON_SMALL, theme.text_dim));
        named(face, || part("close"))
    });
    let title = div()
        .min_w_0()
        .flex_shrink(1.0)
        .overflow_hidden()
        .whitespace_nowrap()
        .text_size(px(TITLE_SIZE))
        .font_weight(crate::theme::medium())
        .text_color(ink)
        .child(SharedString::from(tr!(sample.title)));
    let end = div().flex_none().flex().items_center().gap(px(CLOSE_GAP)).children(says_word(look, sample).then(|| capsule_of(theme))).children(close);
    let line = div()
        .min_w_0()
        .flex_shrink(1.0)
        .flex()
        .items_center()
        .gap(px(CLOSE_GAP))
        .when(list || look.fill, |this| this.flex_1().justify_between())
        .child(title)
        .child(end);
    let chip = div()
        .flex()
        .items_center()
        .h(px(height))
        .pl(px(if list { controls::SM } else { (height - crate::tabs::DISC) / 2.0 }))
        .pr(px(if sample.front { CLOSE_AFTER } else { NO_CLOSE_AFTER }))
        // The cards of a row of the list stand in a column of their own, and its title begins the room of `fan::GAP` after them, as it does in the window's own list.
        .gap(px(if list { crate::sidebar::fan::GAP } else { controls::SM }))
        .shaped(form);
    // A row of the list is as wide as the list; a chip of a strip that shares its room is one of equal parts, and one that does not is as wide as its words need, at least `tabs::MIN_WIDTH`, with
    // what is in it standing together in the middle.
    let chip = match (list, look.fill) {
        (true, _) => chip.w_full().flex_none(),
        (false, true) => chip.flex_1().min_w_0().max_w(px(crate::tabs::FILL_MOST)),
        (false, false) => chip.flex_none().min_w(px(crate::tabs::MIN_WIDTH)).justify_center(),
    };
    let chip = chip.when(sample.front, |this| this.picked_pill(&theme)).child(stack_of(look, sample, at, theme)).child(line);
    named(chip, move || part(format!("tab-{at}"))).into_any_element()
}

impl SettingsView {
    /// The strip, for the settings as they stand now and in the look that the window wears now.
    pub(super) fn tab_icons_preview(&self) -> AnyElement {
        let theme = self.theme;
        let look = Look::of(&self.config);
        let tabs = SAMPLES.iter().enumerate().map(|(at, sample)| tab_of(look, sample, at, theme)).collect::<Vec<_>>();
        let body = if look.is_list() {
            // A list at an edge is as wide as a list is when nobody has dragged its edge, and its rows are the width of it.
            div().flex().flex_col().flex_none().w(px(crate::sidebar::WIDTH)).gap(px(controls::XS)).children(tabs)
        } else {
            div().flex().items_center().gap(px(controls::XS)).when(look.fill, |this| this.w_full()).children(tabs)
        };
        let room = div().flex().w_full().px(px(controls::LG)).when(look.place == TabsPlace::Right, |this| this.justify_end()).child(body);
        named(controls::settings_card(&theme).py(px(controls::LG)).child(room), || NAME.to_string()).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::{StripAt, TabIconCount, TabsLayout, TabsSide};

    /// The look of the settings that `change` makes of the defaults, and the look of the defaults.
    fn changed(change: impl FnOnce(&mut Config)) -> (Look, Look) {
        let base = Config::default();
        let mut other = base.clone();
        change(&mut other);
        (Look::of(&base), Look::of(&other))
    }

    #[test]
    fn a_switch_of_the_group_that_is_flipped_changes_what_the_strip_is_made_from() {
        type Change = Box<dyn FnOnce(&mut Config)>;
        let each: [(&str, Change); 8] = [
            ("tab_status", Box::new(|config| config.tab_status = !config.tab_status)),
            ("tab_words", Box::new(|config| config.tab_words = Some(!config.tab_words()))),
            ("tabs_fill", Box::new(|config| config.tabs_fill = !config.tabs_fill)),
            ("tab_icon_count", Box::new(|config| config.tab_icon_count = TabIconCount(1))),
            ("tab_icon_colour", Box::new(|config| config.tab_icon_colour = TabIconColour::Never)),
            ("tabs", Box::new(|config| config.tabs = if config.tabs == TabsLayout::Vertical { TabsLayout::Horizontal } else { TabsLayout::Vertical })),
            ("strip_at", Box::new(|config| {
                config.tabs = TabsLayout::Horizontal;
                config.strip_at = StripAt::Bottom;
            })),
            ("tabs_side", Box::new(|config| {
                config.tabs = TabsLayout::Vertical;
                config.tabs_side = TabsSide::Right;
            })),
        ];
        for (key, change) in each {
            let (before, after) = changed(change);
            assert_ne!(before, after, "`{key}` is read by the tab bar and by the strip: flipping it changes what the strip is made from");
        }
    }

    #[test]
    fn what_the_tab_bar_does_not_draw_is_not_what_the_strip_is_made_from() {
        // The numbers that Cmd brings onto the tabs and the hop of a tab that waits are for the bar's own moments: a picture has neither.
        let (before, after) = changed(|config| config.tab_numbers = !config.tab_numbers);
        assert_eq!(before, after);
        let (before, after) = changed(|config| config.tab_bounce = !config.tab_bounce);
        assert_eq!(before, after);
    }

    #[test]
    fn the_places_that_a_config_puts_the_tabs_at_are_a_row_of_chips_or_a_column_of_rows() {
        for place in TabsPlace::ALL {
            let look = Look { place, ..Look::of(&Config::default()) };
            assert_eq!(look.is_list(), matches!(place, TabsPlace::Left | TabsPlace::Right), "{place:?}");
        }
    }

    #[test]
    fn the_stack_draws_as_many_cards_as_the_count_lets_a_tab_show_and_a_tab_of_one_pane_one_card() {
        let look = |cards| Look { cards, ..Look::of(&Config::default()) };
        let [agent, terminal, browser] = &SAMPLES;
        assert_eq!([1, 2, 3, 3, 3].map(|cards| drawn(look(cards), agent)), [1, 2, 3, 3, 3]);
        assert_eq!([1, 5].map(|cards| drawn(look(cards), terminal)), [1, 1]);
        assert_eq!([1, 5].map(|cards| drawn(look(cards), browser)), [1, 1]);
    }

    #[test]
    fn the_mark_and_the_word_are_the_agents_at_work_and_each_follows_its_own_switch() {
        let base = Look::of(&Config::default());
        let [agent, terminal, browser] = &SAMPLES;
        let with = |status, words, place| Look { status, words, place, ..base };
        let strip = TabsPlace::Top;
        assert_eq!(mark_of(with(true, true, strip), agent), Some(Status::Working));
        assert_eq!(mark_of(with(false, true, strip), agent), None, "`Activity in tabs` off: no mark on any tab");
        assert!(says_word(with(false, true, strip), agent), "the word is the bar's whatever `tab_status` says of the mark");
        assert!(!says_word(with(true, false, strip), agent), "`Words on tabs` off: no word");
        assert!(!says_word(with(true, true, TabsPlace::Left), agent), "a row of the list has no word after its title");
        for quiet in [terminal, browser] {
            assert_eq!(mark_of(with(true, true, strip), quiet), None);
            assert!(!says_word(with(true, true, strip), quiet));
        }
    }

    #[test]
    fn the_samples_are_an_agent_at_work_in_front_a_terminal_and_a_browser_whose_marks_are_known() {
        assert_eq!(SAMPLES.iter().filter(|sample| sample.front).count(), 1, "one tab is in front");
        assert!(SAMPLES[0].front && SAMPLES[0].working, "the first is the agent at work, in front");
        assert_eq!(SAMPLES.iter().filter(|sample| sample.working).count(), 1, "only the agent works");
        for sample in &SAMPLES {
            assert!(!sample.title.is_empty() && !sample.cards.is_empty());
            for card in sample.cards {
                match card {
                    Card::Agent(name) => assert!(mark::auto_logo(name).is_some(), "{name} has a logo of its own"),
                    Card::Program(program) => assert_ne!(mark::program_glyph(Some(program)).path(), crate::assets::PROMPT, "{program} has a picture that is not the prompt"),
                    Card::Browser => assert!(matches!(mark::browser_tile().face, widgets::Face::Glyph(path) if path == crate::assets::GLOBE)),
                }
            }
        }
        assert_eq!(SAMPLES[1].cards, [Card::Program("git")]);
        assert_eq!(SAMPLES[2].cards, [Card::Browser]);
    }
}
