//! The helpers of a Manager in the vertical list, as the list draws them (`design38_helpers_fold`, Form B): each helper is a row of its own, 16 points in,
//! under the row of its Manager, with a hairline hanging from the Manager's mark down to the last of them; the Manager's row ends with how many helpers it
//! has and how many of them ask, and, under the pointer, the chevron that folds them. Which row stands under which is the model's (`sidebar_nest`); this
//! is what the window draws for it. A helper has no branch sign before its name, under its Manager or not (it is no git branch): who began it is what its mark says
//! when it is rested on.

use super::*;
use crate::design::{self, Tone};
use crate::rail::Look;
use crate::sidebar::Row;
use crate::sidebar_nest::{Family, Nest};

/// How far in a helper's row stands from its Manager's: the mark and the name move, and the fill of a row that is picked or pointed at is as wide as
/// every row's.
pub(super) const NEST_IN: f32 = 16.0;

/// How far from the left of a row the hairline stands: the middle of the row's mark, which is what the helpers of a Manager hang from.
pub(super) fn guide_x() -> f32 {
    controls::MD + tabs::DISC / 2.0
}

/// The colour of the hairline and of its elbows: the edge of the ground the rows stand on.
fn guide_ink(theme: &Theme) -> gpui_kit::Hsla {
    design::edge(theme, Tone::Ground)
}

/// How long the elbow is where the hairline turns into a row, in points: the card of a tab draws one into each row that another began (`tab_facts`); the list, which has the row's own
/// mark right beside the line, has none.
pub(super) const ELBOW: f32 = 3.0;

/// The elbow of the hairline into a row: `ELBOW` long, one point high, at the middle of the row's height, in the hairline's own ink. `from` is where the hairline stands from the left of
/// the row, which the elbow starts after.
pub(super) fn elbow(from: f32, theme: Theme) -> gpui_kit::AnyElement {
    div().absolute().top(gpui_kit::relative(0.5)).left(px(from + 1.0)).w(px(ELBOW)).h(px(1.0)).bg(guide_ink(&theme)).into_any_element()
}

/// The piece of the hairline that a row draws, `height` tall: a Manager's row draws it from under its mark to its foot, and only while a helper is listed
/// under it; a helper's row draws all of its height, and the last helper's down to its middle. The pieces of the rows are one line.
pub(super) fn guide(nest: &Nest, height: f32, theme: Theme) -> Option<gpui_kit::AnyElement> {
    let (top, length) = match nest {
        Nest::Head(family) if family.kids > family.hidden => {
            let from = (height + tabs::DISC) / 2.0;
            (from, height - from)
        }
        Nest::Kid { last: false } => (0.0, height),
        Nest::Kid { last: true } => (0.0, height / 2.0),
        _ => return None,
    };
    Some(div().absolute().top(px(top)).left(px(guide_x())).w(px(1.0)).h(px(length)).bg(guide_ink(&theme)).into_any_element())
}

/// The ink of a helper's name: a helper that is done or at rest goes dim, so that the list reads the ones that work and ask first. A row that is picked
/// is read in the ink of every picked row, and a row that is not a helper's keeps its own.
pub(super) fn helper_ink(nest: &Nest, row: &Row, ink: gpui_kit::Hsla, lit: bool, theme: Theme) -> gpui_kit::Hsla {
    if matches!(nest, Nest::Kid { .. }) && !lit && matches!(row.look, Look::Done | Look::Idle) { theme.text_faint } else { ink }
}

/// How the row of a Manager says how many helpers it has: in words, as the card of the agents does (`1 helper`, `3 helpers`), where a branch and a number stood.
pub(super) fn helpers_words(count: usize) -> String {
    tr_n!(count, "{n} helper", "{n} helpers")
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
    /// The end of a Manager's row, after its name: `8 helpers` for how many it has, and, when some of them ask, a dot and the number in the words of a
    /// state that needs a person. The count stays while the helpers are folded: it says who is there and who asks. Under the pointer (`pointed`) the chevron
    /// comes after it, and a press on it folds the helpers to the ones that wait or opens them again, which is the Sessions panel's own fold (`toggle_family`).
    pub(super) fn family_end(&self, row: &Row, family: &Family, pointed: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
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
        let chevron = pointed.then(|| {
            let (key, folded) = (family.key.clone(), family.folded);
            probe::named(
                div()
                    .id(("side-nest-toggle", row.tab))
                    .flex_none()
                    .size(px(controls::ICON))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .child(glyph(if folded { assets::CHEVRON_RIGHT } else { assets::CHEVRON_DOWN }, controls::ICON_SMALL, theme.text_faint))
                    // The press is the chevron's: the row under it is not pressed as well.
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.toggle_family(key.clone(), folded, cx);
                    })),
                move || format!("side-nest-chevron-{ix}"),
            )
        });
        div().flex_none().flex().items_center().gap(px(controls::SM)).child(count).children(asking).children(chevron).into_any_element()
    }
}
