//! The helpers of a Manager in the vertical list, as the list draws them (`design38_helpers_fold`, Form B): each helper is a row of its own, 16 points in,
//! under the row of its Manager, joined to it by ONE connector that hangs from the Manager's mark; the Manager's row ends with how many helpers it
//! has and how many of them ask, and, under the pointer, the chevron that folds them. Which row stands under which is the model's (`sidebar_nest`); this
//! is what the window draws for it. A helper has no branch sign before its name, under its Manager or not (it is no git branch): who began it is what its mark says
//! when it is rested on.
//!
//! The connector is the same in every place that lists a family (the vertical list, the card of the eye along the top, the card that a Manager's row opens): a stem
//! under the middle of the Manager's mark, and for each helper an elbow that turns into its row and stops short of its mark. Its ink is a share of the text's colour mixed into the
//! surface that the row is drawn on (the ground of the list, the card that floats), never a colour of another surface, which is what made it a dark crack across a band
//! that was lit. And it is never drawn over a band: a row that is lit (picked, chosen or pointed at) has its piece left out, so the line goes behind the fill and comes out
//! under it, as the guides of an outline do.

use super::*;
use crate::controls::card_kit;
use crate::design::{self, Tone};
use crate::rail::Look;
use crate::sidebar::Row;
use crate::sidebar_nest::{Family, Nest};

/// How far in a helper's row stands from its Manager's: the mark and the name move, and the fill of a row that is picked or pointed at is as wide as
/// every row's.
pub(super) const NEST_IN: f32 = 16.0;

/// How far under the Manager's mark the stem begins, and how far short of the helper's mark an elbow stops: three points, the stand-off that Rex Beta's hover card keeps.
const STAND_OFF: f32 = 3.0;

/// The radius of the elbow where the stem turns into a helper's row.
const ELBOW: f32 = 3.0;

/// How much of the text's colour the connector is, mixed into the surface it stands on: a share the eye finds on the card and on the ground and takes for a line of the
/// outline, not for an edge (Rex draws its guides in the text's colour at 20 per cent of an alpha, and an edge of ours is 7 to 12).
const CONNECTOR_STEP: f32 = 0.16;

/// The colour of the connector on a surface: the text's colour taken `CONNECTOR_STEP` of the way into the surface's own solid fill, one opaque colour (law 3).
pub(super) fn connector_ink(theme: &Theme, on: Tone) -> gpui_kit::Hsla {
    let solid = |colour: gpui_kit::Hsla| gpui_kit::Hsla { a: 1.0, ..colour };
    crate::theme::mix(solid(design::fill(theme, on)), solid(theme.text), CONNECTOR_STEP)
}

/// Which piece of the connector a row draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// A Manager's row, while a helper is listed under it: the stem from under its mark to its foot.
    Under,
    /// A helper's row with another helper after it: the stem through all of it, and the branch into the row.
    Through,
    /// The last helper's row: the stem down to its middle, where it turns into the row.
    Last,
}

impl Part {
    /// The piece that a row draws for how it stands in its family (`sidebar_nest`): none for a row that has no helper under it and is none's.
    pub(super) fn of(nest: &Nest) -> Option<Part> {
        match nest {
            Nest::Head(family) if family.kids > family.hidden => Some(Part::Under),
            Nest::Kid { last: false } => Some(Part::Through),
            Nest::Kid { last: true } => Some(Part::Last),
            _ => None,
        }
    }
}

/// Where the connector stands in a row, in points from the row's left edge: the same for every place that lists a family, whose rows differ in the size of their marks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Lane {
    /// The stem: the middle of the Manager's mark.
    pub(super) stem: f32,
    /// How large that mark is: the stem hangs from under it.
    pub(super) mark: f32,
    /// Where a helper's mark begins: the elbow stops `STAND_OFF` short of it.
    pub(super) reach: f32,
    /// The room between one row and the next, which the stem runs on over so that the pieces of two rows are one line.
    pub(super) gap: f32,
    /// Where the stem begins in the box of what it hangs from, in points from that box's top, when that is not a row whose mark sits in the middle of it (the head of a card).
    pub(super) top: Option<f32>,
}

/// How far in a helper's row stands from its Manager's in a card: the stem is the middle of the head's tile, which is wider than a row's mark, so the helper stands four points
/// further in than it does in the list for the elbow to have the same run.
pub(super) const CARD_IN: f32 = NEST_IN + 4.0;

/// Where the stem begins in the head of a card, from the top of the head: under the tile that the head wears (the head's padding, half of the line the tile stands by, half of the
/// tile) and `STAND_OFF` below it. A head of two lines and a head of one have the tile at the same place.
pub(super) const HEAD_STEM_TOP: f32 = card_kit::PAD_Y + card_kit::TITLE_LINE / 2.0 + card_kit::TILE / 2.0 + STAND_OFF;

impl Lane {
    /// The rows of the vertical list, and of the card of the eye that holds the same rows: a row's mark begins `calm::ROW_INSET` in, and a helper's `NEST_IN` after it.
    pub(super) fn list() -> Lane {
        let inset = super::card::calm::ROW_INSET;
        Lane { stem: inset + tabs::DISC / 2.0, mark: tabs::DISC, reach: inset + NEST_IN, gap: 0.0, top: None }
    }

    /// The rows of the card of a tab (`tab_facts`) when a row of the list is the one that the others hang from: the mark is the row's own first thing.
    pub(super) fn card(mark: f32, gap: f32) -> Lane {
        Lane { stem: mark / 2.0, mark, reach: CARD_IN, gap, top: None }
    }

    /// The rows of the card of a tab when they hang from its head (the head says the Manager once and its row is not repeated): the stem is the middle of the head's tile.
    pub(super) fn head(gap: f32) -> Lane {
        Lane { stem: card_kit::TILE / 2.0, mark: card_kit::TILE, reach: CARD_IN, gap, top: Some(HEAD_STEM_TOP) }
    }

    /// The same lane with the rows `gap` apart.
    pub(super) fn apart(self, gap: f32) -> Lane {
        Lane { gap, ..self }
    }
}

/// What a row draws of the connector, as elements laid on the row (absolute, in its own box): nothing for a row that has no piece, and nothing while the row is `lit`, the
/// fill of a band being what the line goes behind. `on` is the tone of the surface the row stands on, which the ink comes from.
pub(super) fn connector(part: Option<Part>, lane: Lane, on: Tone, lit: bool, theme: Theme) -> Vec<gpui_kit::AnyElement> {
    let Some(part) = part.filter(|_| !lit) else { return Vec::new() };
    let ink = connector_ink(&theme, on);
    // From the right edge of the stem to where the helper's mark is `STAND_OFF` away.
    let reach = (lane.reach - STAND_OFF - lane.stem - 1.0).max(0.0);
    let stem = || div().absolute().left(px(lane.stem)).w(px(1.0)).bg(ink);
    match part {
        Part::Under => match lane.top {
            Some(top) => vec![stem().top(px(top)).bottom(px(-lane.gap)).into_any_element()],
            None => vec![stem().top(gpui_kit::relative(0.5)).mt(px(lane.mark / 2.0 + STAND_OFF)).bottom(px(-lane.gap)).into_any_element()],
        },
        Part::Through => vec![
            stem().top_0().bottom(px(-lane.gap)).into_any_element(),
            div().absolute().top(gpui_kit::relative(0.5)).left(px(lane.stem + 1.0)).w(px(reach)).h(px(1.0)).bg(ink).into_any_element(),
        ],
        // One box with two of its edges drawn: the stem down its left, and the elbow along its foot, which is the middle of the row, turned by the corner between them.
        Part::Last => vec![
            div()
                .absolute()
                .top_0()
                .bottom(gpui_kit::relative(0.5))
                .mb(px(-1.0))
                .left(px(lane.stem))
                .w(px(reach + 1.0))
                .border_l_1()
                .border_b_1()
                .border_color(ink)
                .rounded_bl(px(ELBOW))
                .into_any_element(),
        ],
    }
}

/// How wide the end of a Manager's row is at the least, the width that the chevron and the close take together (the chevron, the gap, the box of the close), so that the row ends in
/// the same place whether the pointer is on it or not.
const SLOT: f32 = controls::ICON + controls::SM + 32.0;

/// The ink of a helper's name: a helper that is done or at rest goes dim, so that the list reads the ones that work and ask first. A row that is picked
/// is read in the ink of every picked row, and a row that is not a helper's keeps its own.
pub(super) fn helper_ink(nest: &Nest, row: &Row, ink: gpui_kit::Hsla, lit: bool, theme: Theme) -> gpui_kit::Hsla {
    if matches!(nest, Nest::Kid { .. }) && !lit && matches!(row.look, Look::Done | Look::Idle) { theme.text_faint } else { ink }
}

/// What the line of a Manager's row says. A Manager that waits because a helper asked keeps the helper's note as its own words (`reviewer needs you: Run the tests?`, or
/// `Subagent pane 1048577 (reviewer): Run the tests?`), which after `Needs you: ` says the verb twice, and which the line of a row (cut to `activity::LINE`) leaves as
/// `Needs you: Subagent pane 1048577 (revie…`, a name cut in half. The question stands on the helper's own row under it, so the Manager's line says WHICH helper asks and says it
/// once (`Needs you: reviewer`), made from the whole note before the line is cut. The line of any other row, and of a Manager that asks something of its own, is as it came.
pub(super) fn manager_second(line: String, look: Look, message: Option<&str>) -> String {
    if look != Look::Waiting {
        return line;
    }
    match message.and_then(crate::facts::helper_ask) {
        Some(note) => format!("{}: {}", look.word(), note.who),
        None => line,
    }
}

/// How the row of a Manager says how many workers it has: in words, as the card of the agents does (`1 worker`, `3 workers`), where a branch and a number stood.
pub(super) fn helpers_words(count: usize) -> String {
    crate::worker_word::counted(count as u64)
}

/// What the line of a script says of a row that has helpers or is one: how many a Manager has (`3 helpers`) and how many ask, and that it is folded and how many
/// are put away; a helper says `helper`. A row that is neither says nothing.
pub(super) fn nest_words(nest: &Nest) -> String {
    match nest {
        Nest::Alone => String::new(),
        Nest::Kid { .. } => " | helper".to_string(),
        Nest::Head(family) => {
            let asking = if family.asking > 0 { format!(", {} ask", family.asking) } else { String::new() };
            let folded = match (family.folded, family.hidden) {
                (false, _) => String::new(),
                (true, 0) => " [folded]".to_string(),
                (true, away) => format!(" [folded, {away} away]"),
            };
            // The words of the dump are English whatever the window speaks, as the rest of the line is: a script reads them.
            format!(" | {} helper{}{asking}{folded}", family.kids, if family.kids == 1 { "" } else { "s" })
        }
    }
}

impl Workspace {
    /// The end of a Manager's row, at the end of its name's line: `8 helpers` for how many it has, and, when some of them ask, a dot and the number in the words of a
    /// state that needs a person. The count stays while the helpers are folded: it says who is there and who asks. Under the pointer (`pointed`) the chevron and the close
    /// (`close`, which the row built) stand in its place, and a press on the chevron folds the whole line of helpers (all but the tab in front) or, where none is listed to put away, opens it again,
    /// which is the Sessions panel's own fold (`toggle_family`); with no helper to put away or bring back (`Family::foldable`, `Family::hidden`) there is no chevron, only the close.
    pub(super) fn family_end(&self, row: &Row, family: &Family, pointed: bool, close: Option<gpui_kit::Div>, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let ix = row.place;
        let number = |words: String, ink: gpui_kit::Hsla| div().whitespace_nowrap().text_size(px(11.5)).line_height(px(15.0)).text_color(ink).child(SharedString::from(words));
        let count = probe::named(div().flex_none().child(number(helpers_words(family.kids), theme.text_dim)), move || format!("side-nest-count-{ix}"));
        let asking = (family.asking > 0).then(|| {
            probe::named(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(controls::XS))
                    .child(widgets::dot(theme.waiting, 7.0))
                    .child(number(family.asking.to_string(), mark::Status::Needs.word_colour(theme))),
                move || format!("side-nest-asking-{ix}"),
            )
        });
        // Only where a press changes the list: it puts away every helper that is listed but the one in front, or brings back the ones that are away. What it does is what the arrow says: down while
        // there is a line to fold, to the right when only an opening is left.
        let puts_away = family.foldable > 0;
        let chevron = (pointed && (puts_away || family.hidden > 0)).then(|| {
            let key = family.key.clone();
            probe::named(
                div()
                    .id(("side-nest-toggle", row.tab))
                    .flex_none()
                    .size(px(controls::ICON))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .child(glyph(if puts_away { assets::CHEVRON_DOWN } else { assets::CHEVRON_RIGHT }, controls::ICON_SMALL, theme.text_faint))
                    // The press is the chevron's: the row under it is not pressed as well.
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.toggle_family(key.clone(), !puts_away, cx);
                    })),
                move || format!("side-nest-chevron-{ix}"),
            )
        });
        // The count stands in the slot while the pointer is away. Under the pointer the chevron and the close stand where it stood, and the count is only held in its place (hidden, still
        // there for the width): the slot is as wide for the one as for the other, so the name keeps the room it had and the line under it its right edge, where every row's time ends.
        let at_rest = div().flex().items_center().justify_end().gap(px(controls::SM)).child(count).children(asking);
        let at_rest = if pointed { at_rest.invisible() } else { at_rest };
        let under_the_pointer =
            pointed.then(|| div().absolute().inset_0().flex().items_center().justify_end().gap(px(controls::SM)).children(chevron).children(close));
        div().relative().flex_none().min_w(px(SLOT)).flex().items_center().justify_end().child(at_rest).children(under_the_pointer).into_any_element()
    }
}
