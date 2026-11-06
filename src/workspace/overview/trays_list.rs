//! The List: the cards of the Board laid wide, one row for each agent, under the Board's three heads (Needs you, Working, Done). A row says
//! what its card says (the title, the sentence under it, how it stands and what its turn counted) and a row that asks has the offers of the
//! ask as buttons at its end, built and pressed by the same functions as the card's (`ask_buttons`, `board_choose`), so that a decision is
//! one press from the List as it is from the Board. Where every head and every row lies is said in one place (`ListLayout`): the length of
//! the page, the rows that are built and the spacers round them, and the keys that bring a row into sight all read it.

use super::ask::{OPTION_MOST, button_w_of};
use super::*;

/// A row of the List: the card of the Board laid wide (64 points) and the air under it (8).
pub(super) const LIST_ROW: f32 = 72.0;
/// The room a head has over its rows, and the room between one section and the next.
pub(super) const LIST_HEAD: f32 = 36.0;
const LIST_GAP: f32 = design::SM;
/// The widest the rows are: the cards of the Board in a row, with the room to say their sentence.
const LIST_MAX_W: f32 = 880.0;
/// The card of a row: as high as the row less the air under it.
pub(super) const LIST_CARD: f32 = LIST_ROW - design::SM;
/// The room a section that has no row has for the one line it says.
const LIST_EMPTY_H: f32 = 24.0;
/// The most room that the name of a row keeps for itself, the most that `under <name>` takes beside it (a long name of a head is cut with an
/// ellipsis) and the most the project's name takes where the List shows more than one.
const LIST_NAME_MOST: f32 = 200.0;
const LIST_UNDER_MOST: f32 = 150.0;
const LIST_PROJECT_MOST: f32 = 120.0;
/// How much of a row its foot may take at the most (a share of the card) and what it keeps at the least, in points.
const FOOT_SHARE: f32 = 0.4;
const FOOT_LEAST: f32 = 96.0;
/// How many offers of an ask a row has buttons for, and how many letters of an offer its button says at the least.
const LIST_OFFERS: usize = 3;
const OFFER_LEAST: usize = 6;
/// What a row's words keep at the least when buttons stand beside them (a title and a sentence cut to a few letters say nothing), and what
/// the rest of the row takes: the card's padding, the tile and the room between the tile, the words and the buttons.
const LIST_WORDS_LEAST: f32 = 200.0;
const LIST_FIXED_W: f32 = 2.0 * CARD_PAD + 20.0 + 2.0 * design::MD;

/// Where the heads and the rows of the List lie, from how many rows each of its sections has. The page, the slice of rows that are built, the
/// spacers over and under them and the keys that scroll a row into sight are all made from this, so that a row is where it was said to be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct ListLayout {
    /// For each section, where its head begins and how many rows it has.
    sections: [(f32, usize); LANES],
    /// The length of the page: the sections, the room between them and the air under the last.
    total: f32,
}

impl ListLayout {
    /// The layout of sections that have `counts` rows.
    pub(super) fn of(counts: [usize; LANES]) -> Self {
        let mut sections = [(0.0, 0); LANES];
        let mut y = 0.0;
        for (lane, &rows) in counts.iter().enumerate() {
            if lane > 0 {
                y += LIST_GAP;
            }
            sections[lane] = (y, rows);
            y += LIST_HEAD + if rows == 0 { LIST_EMPTY_H } else { rows as f32 * LIST_ROW };
        }
        Self { sections, total: y + PANEL_PAD }
    }

    /// The layout of the sections that the tabs of `laid` stand in: one for each lane, the rows of a state each under its own.
    pub(super) fn of_laid(laid: &Laid) -> Self {
        let lanes = lanes_of(&laid.by_state);
        Self::of([lanes[0].len(), lanes[1].len(), lanes[2].len()])
    }

    /// Where the first row of a section lies.
    pub(super) fn rows_top(&self, lane: usize) -> f32 {
        self.sections[lane].0 + LIST_HEAD
    }

    /// Where row `at` of a section lies.
    pub(super) fn row_top(&self, lane: usize, at: usize) -> f32 {
        self.rows_top(lane) + at as f32 * LIST_ROW
    }

    /// The length of the page.
    pub(super) fn total(&self) -> f32 {
        self.total
    }

    /// How far the page can be taken down in a room `view_h` high.
    pub(super) fn max_scroll(&self, view_h: f32) -> f32 {
        (self.total() - view_h).max(0.0)
    }

    /// The rows of a section that are built when the page is `view_top` down in a room `view_h` high, and the spacers over and under them
    /// (`slice_spans`): `first..last` and the heights before and after.
    pub(super) fn slice(&self, lane: usize, view_top: f32, view_h: f32) -> (usize, usize, f32, f32) {
        let heights = vec![LIST_ROW; self.sections[lane].1];
        slice_spans(&heights, self.rows_top(lane), 0.0, view_top, view_h)
    }
}

/// How high the room is that the List scrolls in, in a window whose overview is `room` high (the bar is not in it): what is under the line
/// over the rows.
pub(in crate::workspace::overview) fn list_view_h(room: f32) -> f32 {
    (room - HEADER_H).max(160.0)
}

/// Where the page is to be taken to, `view_top` down now in a room `view_h` high, for the row of tab `ix` to be wholly in sight (with its
/// head, when it is the first of its section); none when it is in sight already or is not a row of the List. The keys call this after each
/// step, since a row is twice as high as it was and a few steps leave the window.
pub(in crate::workspace::overview) fn list_reveal(laid: &Laid, ix: usize, view_top: f32, view_h: f32) -> Option<f32> {
    let lanes = lanes_of(&laid.by_state);
    let (lane, at) = lanes.iter().enumerate().find_map(|(lane, members)| members.iter().position(|&member| member == ix).map(|at| (lane, at)))?;
    let layout = ListLayout::of_laid(laid);
    let row = layout.row_top(lane, at);
    let (top, bottom) = (if at == 0 { row - LIST_HEAD } else { row }, row + LIST_CARD);
    let to = if top < view_top {
        top
    } else if bottom > view_top + view_h {
        bottom - view_h
    } else {
        return None;
    };
    Some(to.clamp(0.0, layout.max_scroll(view_h)))
}

/// Which offers of an ask a row has buttons for. Up to three it has them all. A longer list is a permission with a way to say no at its
/// end (the first offers let the agent go on, the last refuses): the row has the first two and the last, so that it never loses the way to
/// refuse. Any other long list (a question with many answers) is not cut to three that were chosen for no reason: its row has none, and the
/// click on it takes the person to the tab where all of them are.
pub(super) fn list_offers(options: &[crate::waiting::Choice]) -> Option<Vec<usize>> {
    use crate::waiting::Risk;
    let n = options.len();
    match n {
        0 => None,
        1..=LIST_OFFERS => Some((0..n).collect()),
        _ if options[n - 1].risk == Risk::Deny && options[0].risk != Risk::Deny => Some(vec![0, 1, n - 1]),
        _ => None,
    }
}

/// How many letters of its offer each button of a row says, for buttons whose offers have `counts` letters, in a room `room` wide: all that
/// `OPTION_MOST` allows when the buttons fit, else the most that lets them all fit side by side, and never fewer than `OFFER_LEAST`.
pub(super) fn offer_letters(counts: &[usize], room: f32) -> usize {
    let gaps = counts.len().saturating_sub(1) as f32 * design::SM;
    let wide = |letters: usize| counts.iter().map(|&n| button_w_of(n.min(letters))).sum::<f32>() + gaps;
    (OFFER_LEAST..=OPTION_MOST).rev().find(|&letters| wide(letters) <= room).unwrap_or(OFFER_LEAST)
}

/// Whether a row `card_w` wide has the room for `Open` and a button that says `Stopping...`, with the words of the row keeping their least
/// (`LIST_WORDS_LEAST`). A row that has not keeps `Stop` on the button, dimmed (`Act::said`): the sentence of the row says `Stopping...` too.
pub(super) fn stopping_fits(card_w: f32) -> bool {
    let buttons = button_w_of(Act::Resume.label().chars().count()) + design::SM + button_w_of(stop::STOPPING.chars().count());
    card_w - LIST_FIXED_W - LIST_WORDS_LEAST >= buttons
}

/// How wide the card of a row is in a window `width` wide: the column of the List less its margins.
fn list_card_w(width: f32) -> f32 {
    width.min(LIST_MAX_W) - 2.0 * PANEL_PAD
}

impl Workspace {
    /// The same cards as wide rows under the Board's three heads: the tile, the title, the sentence, how it stands, and for a card that asks
    /// the decision itself. A row is under the head of the lane its state is in, the rows of a family where they share one and not together
    /// (`Laid::by_state`), and a child says whose it is beside its name.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn render_list(
        &self,
        viewport: (f32, f32),
        laid: &Laid,
        open: Option<u64>,
        overview: &Overview,
        agents: &[rail::Agent],
        titles: &[String],
        many: bool,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let view_h = list_view_h(viewport.1 - self.bar_height());
        let card_w = list_card_w(viewport.0);
        let lanes = lanes_of(&laid.by_state);
        let layout = ListLayout::of_laid(laid);
        let view_top = (-crate::scale::design(f32::from(overview.scroll.offset().y))).clamp(0.0, layout.max_scroll(view_h));
        let mut drawn = 0;
        let sections: Vec<gpui_kit::AnyElement> = lanes
            .iter()
            .enumerate()
            .map(|(slot, members)| {
                let column = lane_column(slot);
                let (first, last, before, after) = layout.slice(slot, view_top, view_h);
                let mut rows: Vec<gpui_kit::AnyElement> = Vec::new();
                if before > 0.0 {
                    rows.push(div().w_full().h(px(before)).flex_none().into_any_element());
                }
                for &ix in &members[first..last] {
                    drawn += 1;
                    let face = self.inbox_face(ix, laid, agents, titles, overview, many, cx);
                    let hot = open == Some(face.id);
                    rows.push(self.inbox_row(face, hot, card_w, overview, cx));
                }
                if after > 0.0 {
                    rows.push(div().w_full().h(px(after)).flex_none().into_any_element());
                }
                // The number in the pill of the first head is the cards that call for the person (`Laid::list_head`); the others say all of theirs.
                let count = if slot == 0 { laid.list_head(0) } else { members.len() };
                div()
                    .id(column.probe_name())
                    .flex()
                    .flex_col()
                    .child(div().h(px(LIST_HEAD)).flex_none().px(px(design::MD)).flex().items_center().child(self.tray_heading(column, count, members.len())))
                    .when(members.is_empty(), |section| {
                        section.child(
                            div().h(px(LIST_EMPTY_H)).flex_none().px(px(design::MD)).text_size(px(12.0)).text_color(theme.text_faint).child(empty_line(column)),
                        )
                    })
                    .children(rows)
                    .into_any_element()
            })
            .collect();
        overview.drawn.set(drawn);
        div()
            .w_full()
            .flex()
            .justify_center()
            .pb(px(PANEL_PAD))
            .child(div().w_full().max_w(px(LIST_MAX_W)).px(px(PANEL_PAD)).flex().flex_col().gap(px(LIST_GAP)).children(sections))
            .into_any_element()
    }

    /// The buttons at the end of a row that asks: the offers that the row has room for (`list_offers`), each as the card's button for it
    /// (`ask_buttons`), saying as many letters of its offer as the row's room lets them all say side by side.
    fn list_decision(&self, ix: usize, pane: Option<PaneId>, asked: &Asked, shown: &[usize], card_w: f32, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let room = (card_w - LIST_FIXED_W - LIST_WORDS_LEAST).max(0.0);
        let counts: Vec<usize> = shown.iter().map(|&at| asked.options[at].label.chars().count()).collect();
        let letters = offer_letters(&counts, room);
        let buttons = self.ask_buttons(ix, pane, asked, card_w, letters, cx);
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(design::SM))
            .children(buttons.into_iter().enumerate().filter(|(at, _)| shown.contains(at)).map(|(_, button)| button))
            .into_any_element()
    }

    /// One row of the List: the card of the Board laid wide, so that it has the same words (the title, the sentence, how it stands) and the
    /// decision of a card that asks stands in the row itself, one row for the ask. `card_w` is how wide the card is.
    fn inbox_row(&self, face: Face, hot: bool, card_w: f32, overview: &Overview, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Face { ix, id, column, .. } = face;
        let picked = overview.cursor == ix;
        let kid = face.kin == Kin::Kid;
        let ink = FootInk::of_card(face.asks, face.failed, face.quiet).colour(&theme);
        let picture_ink = FootInk::of_card(face.asks, face.failed, false).colour(&theme);
        let counts = card_counts(face.counts, column, face.glance.delta);
        let decision = face.asked.as_ref().and_then(|asked| list_offers(&asked.options).map(|shown| (asked, shown)));
        let right = match decision {
            Some((asked, shown)) => self.list_decision(ix, face.pane, asked, &shown, card_w, cx),
            None if hot => self.inbox_buttons(&face, !stopping_fits(card_w), cx).into_any_element(),
            None => div()
                .flex_none()
                .flex()
                .flex_col()
                .items_end()
                .gap(px(2.0))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.0))
                        // A long foot (`Same file as NAME`) is cut before it takes the title's room: who the row is comes first.
                        .max_w(px((card_w * FOOT_SHARE).max(FOOT_LEAST)))
                        .text_size(px(12.0))
                        .text_color(ink)
                        .child(glyph(foot_picture(column, face.asks, face.failed, face.state, face.family), controls::ICON_SMALL, picture_ink))
                        .child(div().min_w_0().truncate().child(SharedString::from(face.foot.clone()))),
                )
                .children(counts.map(|counts| div().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(counts))))
                .into_any_element(),
        };
        let under = face.under.clone().map(|head| format!("under {head}"));
        let line = div()
            .h(px(TITLE_H))
            .flex_none()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(design::SM))
            .overflow_hidden()
            .when(kid, |row| row.child(glyph(assets::GIT_BRANCH, controls::ICON_SMALL, theme.text_faint)))
            .child(
                div()
                    .min_w_0()
                    .max_w(px(LIST_NAME_MOST))
                    .truncate()
                    .text_size(px(14.0))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(theme.text)
                    .child(SharedString::from(face.title.clone())),
            )
            .when(face.manager, |row| row.child(glyph(assets::CROWN, controls::ICON_SMALL, theme.text_faint)))
            .children(
                under.map(|under| div().min_w_0().max_w(px(LIST_UNDER_MOST)).truncate().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(under))),
            )
            .children(
                face.project
                    .clone()
                    .map(|name| div().min_w_0().max_w(px(LIST_PROJECT_MOST)).truncate().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(name))),
            )
            // The Computer that the tab runs on, in the same quiet words as the project and after it (`card_host`): a tab of this Mac says none.
            .children(face.host.clone().map(|name| {
                probe::named(
                    div().min_w_0().max_w(px(LIST_PROJECT_MOST)).truncate().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(name)),
                    move || format!("overview-host-{ix}"),
                )
            }))
            .when(face.asks, |row| row.child(widgets::dot(ink, 6.0)));
        let sentence = div()
            .h(px(20.0))
            .flex_none()
            .truncate()
            .text_size(px(13.0))
            .text_color(if face.glance.noted { theme.warn } else { theme.text_dim })
            .child(SharedString::from(face.glance.said.clone()));
        let card = div()
            .id(("overview-card", ix))
            .w_full()
            .h(px(LIST_CARD))
            .flex_none()
            .px(px(CARD_PAD))
            .flex()
            .items_center()
            .gap(px(design::MD))
            .overflow_hidden()
            .rounded(px(CARD_CORNER))
            .tone(&theme, Tone::Raised)
            .edge(&theme, Tone::Raised)
            .hover_tone(&theme, Tone::Raised)
            .when(picked && overview.inbox.keyed.get(), |row| row.selected_tone(&theme, Tone::Raised))
            .children(face.tile)
            .child(div().flex_1().min_w_0().flex().flex_col().child(line).child(sentence))
            .child(right);
        let card = self.inbox_reach(card, ix, id, cx);
        let card = probe::named(card, move || format!("overview-card-{ix}"));
        let card = probe::named(card, move || format!("overview-tab-{ix}")).into_any_element();
        div().w_full().h(px(LIST_ROW)).flex_none().pb(px(LIST_ROW - LIST_CARD)).child(card).into_any_element()
    }
}
