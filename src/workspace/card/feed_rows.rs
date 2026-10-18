//! The feed of a manager in the Sessions panel: under the row of the agent that was marked (`managers`), before the panes it started, a
//! line that says how they stand (`2 working, 1 needs you`) and a line for each of the last things they did, newest first, each with the
//! way to its pane. What the lines are, and their words, is `manager::lines`; here is how they stand in the list.

use super::*;

/// How many lines stand under a manager's row before the rest is said in one line (a window shows 50 lines of what a pane did, a run of one
/// thing folded into one; the strip over the manager's chat scrolls through all of them).
const SHOWN: usize = 5;
/// How tall a line of the feed is.
const LINE: f32 = 20.0;

impl Workspace {
    /// What the section under the row of `manager` says, in words, for a script: the words of its head, a row for each line it shows and
    /// how many more there are. Nothing when the pane is no manager or has nothing to show.
    pub(super) fn feed_describe(&self, manager: PaneId, out: &mut String, cx: &gpui_kit::App) {
        for line in self.manager_feed(manager, cx).describe(&format!("sessions feed pane {manager}"), SHOWN) {
            out.push_str(&line);
            out.push('\n');
        }
    }

    /// The feed that stands under the row of `line`, when its agent is a manager that has something to show.
    pub(super) fn feed_section(&self, ix: usize, line: &family_rows::Line, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let agent = &line.agent;
        if agent.key.0 != self.machine {
            return None;
        }
        let feed = self.manager_feed(agent.key.1, cx);
        if feed.is_empty() {
            return None;
        }
        let theme = self.theme;
        let ink = if feed.count.asking > 0 {
            theme.waiting
        } else if feed.count.failed > 0 {
            theme.danger
        } else {
            theme.text_faint
        };
        let head = div()
            .w_full()
            .h(px(18.0))
            .flex()
            .items_center()
            .gap(px(4.0))
            .text_size(px(10.5))
            .text_color(ink)
            .child(glyph(assets::CROWN, crate::controls::ICON_SMALL, ink))
            .child(div().min_w_0().truncate().child(SharedString::from(feed.count.words())));
        let more = feed.lines.len().saturating_sub(SHOWN);
        let section = div()
            .id(("session-feed", ix))
            .w_full()
            .flex_none()
            // In line with the words of the row, past its tile; the corners of the list are the row's own.
            .pl(px(design::SM + calm::TILE + design::SM))
            .pr(px(design::SM))
            .pb(px(design::XS))
            .flex()
            .flex_col()
            .child(probe::named(head, move || format!("session-feed-head-{ix}")))
            .children(feed.lines.iter().take(SHOWN).enumerate().map(|(at, shown)| self.feed_line(ix, at, shown, cx)))
            .when(more > 0, |section| {
                section.child(div().w_full().h(px(LINE)).flex().items_center().text_size(px(10.5)).text_color(theme.text_faint).child(SharedString::from(format!("and {more} more"))))
            });
        Some(probe::named(section, move || format!("session-feed-{ix}")).into_any_element())
    }

    /// One line of the feed: a dot in the colour of what the pane became, its name, what happened, how many times when it did it again and
    /// again, how long ago, and the way to the pane (a line of a pane that is gone has none). What the pane asked or why it failed is what the line says when it is rested on.
    fn feed_line(&self, ix: usize, at: usize, line: &crate::manager::Line, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let pane = line.pane;
        let tone = crate::rail_ui::tone(family::feed_look(line.kind), &theme);
        // What a pane that is gone once asked or failed is history: nothing in the colour of what wants the person.
        let words_ink = match line.kind {
            crate::wire::FeedKind::Waiting if line.there => theme.waiting,
            crate::wire::FeedKind::Failed if line.there => theme.danger,
            _ => theme.text_faint,
        };
        let name_ink = if line.there { theme.text } else { theme.text_faint };
        let key = ix * 100 + at;
        let open = line.there.then(|| {
            probe::named(
                controls::small_button(("session-feed-open", key), assets::OPEN, theme).tip("Open", None).on_click(cx.listener(
                    move |this, _: &ClickEvent, window, cx| {
                        cx.stop_propagation();
                        this.reveal(pane, window, cx);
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
                    this.reveal(pane, window, cx);
                }))
            })
            .when_some(line.said.clone(), |row, said| row.tooltip(widgets::tip_with(line.words.clone(), said, theme)))
            .child(widgets::dot(tone, 5.0))
            .child(
                div()
                    .flex_none()
                    .max_w(px(92.0))
                    .truncate()
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(name_ink)
                    .child(SharedString::from(line.name.clone())),
            )
            .child(div().flex_1().min_w_0().truncate().text_color(words_ink).child(SharedString::from(line.words.clone())))
            // A run that was folded says how many it was, and the how-long-ago after it is the newest of them.
            .children(crate::manager::times_words(line.times).map(|times| div().flex_none().text_color(theme.text_faint).child(SharedString::from(times))))
            .child(div().flex_none().text_color(theme.text_faint).child(SharedString::from(line.ago.clone())))
            // A cell as wide as the button, empty for a pane that is gone: the how-long-ago of every line then ends at the same place.
            .child(div().flex_none().w(px(controls::ICON_BUTTON_SMALL)).flex().justify_end().children(open));
        probe::named(row, move || format!("session-feed-line-{ix}-{at}")).into_any_element()
    }
}
