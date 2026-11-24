//! The feed of a manager in the Sessions panel: under the row of the agent that was marked (`managers`), before the panes it started, a
//! line that says how they stand (`2 working, 1 needs you`) and a line for each of the last things they did, newest first, each with the
//! way to its pane. What the lines are, and their words, is `manager::lines`; here is how they stand in the list.

use super::*;

/// How many lines stand under a manager's row before the rest is said in one line (a window shows 50 lines of what a pane did, a run of one
/// thing folded into one; the strip over the manager's chat scrolls through all of them).
const SHOWN: usize = 5;
/// How tall a line of the feed is: a row of the list (`controls::ROW`, 32), so that the lines stand on the list's pitch and the button that
/// opens the pane, 24 points, has 4 over it and 4 under it and never reaches into the line beside it.
const LINE: f32 = crate::controls::ROW;
/// The room the feed has beside the rows of the list: the list's edge at each side, and the section's own, which stands in line with the
/// words of the row above, past its tile (`card_sessions`, `feed_section`).
fn room_of_a_line(panel: f32) -> f32 {
    panel - 2.0 * calm::LIST_EDGE - (design::SM + calm::TILE + calm::ROW_GAP) - design::SM
}

/// How wide the parts of a line of the feed are when they are set on one line, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Widths {
    pub(super) name: f32,
    pub(super) words: f32,
    /// How many times, when the line is a run that was folded into one (`×30`); nothing for a line that is one thing.
    pub(super) times: f32,
    pub(super) age: f32,
}

/// What a line has beside its parts: the dot, the most that a name takes before it is cut, the cell of the open button, and the gap
/// between one part and the next.
const DOT: f32 = 5.0;
const NAME_MOST: f32 = 92.0;
const GAP: f32 = 6.0;

/// The room a line needs to say all of it: the dot, the name, what happened, how many times, the age and the open button.
pub(super) fn line_needs(widths: Widths, with_age: bool) -> f32 {
    let mut parts = vec![DOT, widths.name.min(NAME_MOST), widths.words];
    if widths.times > 0.0 {
        parts.push(widths.times);
    }
    if with_age {
        parts.push(widths.age);
    }
    parts.push(controls::ICON_BUTTON_SMALL);
    parts.iter().sum::<f32>() + GAP * (parts.len() - 1) as f32
}

/// Whether ` age ` of a line is drawn, in a line `room` points wide: when it stands whole beside the rest. What happened (`Needs you`)
/// is what the line is for and is never cut; the age gives way, and it goes whole or not at all (`just now` cut to `just n` is no age).
pub(super) fn age_has_room(room: f32, widths: Widths) -> bool {
    line_needs(widths, true) <= room
}

/// Whether the name of a line is cut short, in a line `room` points wide: it is longer than the most a name takes, or the line has no
/// room for it whole beside what happened and the button (the name is what gives way first). A cut name is said whole when the line is rested on.
pub(super) fn name_is_cut(room: f32, widths: Widths) -> bool {
    widths.name > NAME_MOST || line_needs(widths, false) > room
}

/// Whether `line` in the Sessions feed only repeats what a live child row shown below the manager already says:
/// the child is listed below with `live_look`, the line is not a folded run (`times == 1`), and the line is either
/// `Started` or the same state (`feed_look(line.kind) == look`) that the live row already shows.
pub(super) fn said_by_live_row(line: &crate::manager::Line, live_look: Option<rail::Look>) -> bool {
    let Some(look) = live_look else {
        return false;
    };
    line.there
        && line.times == 1
        && (line.kind == crate::wire::FeedKind::Started || family::feed_look(line.kind) == look)
}

#[cfg(test)]
#[path = "feed_tests.rs"]
mod feed_tests;

impl Workspace {
    /// What the section under the row of `manager` says, in words, for a script: the words of its head, a row for each line it shows and
    /// how many more there are. Nothing when the pane is no manager or has nothing to show.
    pub(super) fn feed_describe(&self, manager: PaneId, out: &mut String, cx: &gpui_kit::App) {
        let shown_kids = self.shown_kids_of(manager, cx);
        for line in self.sessions_feed(manager, &shown_kids, cx).describe(&format!("sessions feed pane {manager}"), SHOWN) {
            out.push_str(&line);
            out.push('\n');
        }
    }

    /// The feed that stands under the row of `line`, when its agent is a manager that has something to show.
    pub(super) fn feed_section(&self, ix: usize, line: &family_rows::Line, panel: f32, window: &Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let agent = &line.agent;
        if agent.key.0 != self.machine {
            return None;
        }
        let shown_kids: &[rail::Agent] = match &line.role {
            family_rows::Role::Head { kids, folded: false } => kids,
            _ => &[],
        };
        let feed = self.sessions_feed(agent.key.1, shown_kids, cx);
        if feed.is_empty() {
            return None;
        }
        let theme = self.theme;
        let ink = if feed.count.asking > 0 {
            theme.warn
        } else if feed.count.failed > 0 {
            theme.danger
        } else {
            theme.text_faint
        };
        // Where the manager's row has panes under it, the head of the feed is what folds them and what says how they stand: one line, which
        // is a control. Where it has none in this list, the head only says how they stand.
        let head = match &line.role {
            family_rows::Role::Head { folded, kids } => self.fold_toggle(ix, agent, *folded, feed.count.words(), Some(kids.len()), ink, cx),
            _ => probe::named(
                div()
                    .w_full()
                    .h(px(18.0))
                    .flex()
                    .items_center()
                    .gap(px(4.0))
                    .text_size(px(10.5))
                    .text_color(ink)
                    .child(glyph(assets::CROWN, crate::controls::ICON_SMALL, ink))
                    .child(div().min_w_0().truncate().child(SharedString::from(feed.count.words()))),
                move || format!("session-feed-head-{ix}"),
            )
            .into_any_element(),
        };
        let room = room_of_a_line(panel);
        let more = feed.lines.len().saturating_sub(SHOWN);
        let section = div()
            .id(("session-feed", ix))
            .w_full()
            .flex_none()
            // In line with the words of the row, past its tile; the corners of the list are the row's own.
            .pl(px(design::SM + calm::TILE + calm::ROW_GAP))
            .pr(px(design::SM))
            .pb(px(design::XS))
            .flex()
            .flex_col()
            .child(head)
            .children(feed.lines.iter().take(SHOWN).enumerate().map(|(at, shown)| self.feed_line(ix, at, shown, room, window, cx)))
            .when(more > 0, |section| {
                section.child(div().w_full().h(px(LINE)).flex().items_center().text_size(px(10.5)).text_color(theme.text_faint).child(SharedString::from(format!("and {more} more"))))
            });
        Some(probe::named(section, move || format!("session-feed-{ix}")).into_any_element())
    }

    /// One line of the feed: a dot in the colour of what the pane became, its name, what happened, how many times when it did it again and
    /// again, how long ago, and the way to the pane (a line of a pane that is gone has none). What the pane asked or why it failed is what the line says when it is rested on.
    fn feed_line(&self, ix: usize, at: usize, line: &crate::manager::Line, room: f32, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let times = crate::manager::times_words(line.times);
        let (small, medium) = (gpui_kit::FontWeight::NORMAL, gpui_kit::FontWeight::MEDIUM);
        let widths = Widths {
            name: calm::text_width(window, &line.name, 10.5, medium),
            words: calm::text_width(window, &line.words, 10.5, small),
            times: times.as_deref().map_or(0.0, |times| calm::text_width(window, times, 10.5, small)),
            age: calm::text_width(window, &line.ago, 10.5, small),
        };
        let with_age = age_has_room(room, widths);
        let hover = line.hover(name_is_cut(room, widths), !with_age);
        let pane = line.pane;
        let tone = crate::rail_ui::tone(family::feed_look(line.kind), &theme);
        // What a pane that is gone once asked or failed is history: nothing in the colour of what wants the person.
        let words_ink = match line.kind {
            crate::wire::FeedKind::Waiting if line.there => theme.warn,
            crate::wire::FeedKind::Failed if line.there => theme.danger,
            _ => theme.text_faint,
        };
        let name_ink = if line.there { theme.text } else { theme.text_faint };
        let key = ix * 100 + at;
        let asks = line.kind == crate::wire::FeedKind::Waiting;
        let open = line.there.then(|| {
            probe::named(
                controls::small_button(("session-feed-open", key), assets::OPEN, theme).tip("Open", None).on_click(cx.listener(
                    move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        if asks {
                            this.reveal_to_answer(pane, window, cx);
                        } else {
                            this.reveal(pane, window, cx);
                        }
                    },
                )),
                move || format!("session-feed-open-{ix}-{at}"),
            )
        });
        let row = div()
            .id(("session-feed-line", key))
            .w_full()
            .h(px(LINE))
            .flex()
            .items_center()
            .gap(px(6.0))
            .text_size(px(10.5))
            .when(line.there, |row| {
                row.cursor_pointer().on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    if asks {
                        this.reveal_to_answer(pane, window, cx);
                    } else {
                        this.reveal(pane, window, cx);
                    }
                }))
            })
            // What a line leaves out is said when it is rested on: a name that was cut, an age that did not fit, `×30` as `30 times`, and what
            // the pane asked or why it failed under what happened.
            .when_some(hover, |row, (title, said)| match said {
                Some(said) => row.tooltip(widgets::tip_with(title, said, theme)),
                None => row.tooltip(widgets::tip_of(title, None, theme)),
            })
            .child(widgets::dot(tone, 5.0))
            .child(
                div()
                    .min_w_0()
                    .max_w(px(NAME_MOST))
                    .truncate()
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(name_ink)
                    .child(SharedString::from(line.name.clone())),
            )
            // What happened is never cut: the name is what gives way first, and the age, which goes whole or not at all.
            .child(probe::named(
                div().flex_none().text_color(words_ink).child(SharedString::from(line.words.clone())),
                move || format!("session-feed-words-{ix}-{at}"),
            ))
            .child(div().flex_1().min_w_0())
            // A run that was folded says how many it was, and the how-long-ago after it is the newest of them.
            .children(times.map(|times| div().flex_none().text_color(theme.text_faint).child(SharedString::from(times))))
            .when(with_age, |row| row.child(div().flex_none().text_color(theme.text_faint).child(SharedString::from(line.ago.clone()))))
            // A cell as wide as the button, empty for a pane that is gone: the how-long-ago of every line then ends at the same place.
            .child(div().flex_none().w(px(controls::ICON_BUTTON_SMALL)).flex().justify_end().children(open));
        probe::named(row, move || format!("session-feed-line-{ix}-{at}")).into_any_element()
    }
}
