//! The list of `Review with…`, in the shape of the library's menu as the list of agents of a Thread is (`agent_list`): a quiet heading, then a row for each agent
//! that is ready, its mark and its name at the left, and at the right, quiet, `same agent` on the Thread's own. An agent that cannot be offered is a row that cannot
//! be chosen, and the pointer resting on it says why (the tip).

use super::offer::{Candidate, SAME_AGENT};
use super::*;
use std::rc::Rc;

/// How wide the list is.
const WIDTH: f32 = 264.0;
/// How wide what is in a row is: the menu pads its rows by 4 pt and a row pads what is in it by 8 pt, each side, and the menu keeps a column of 18 pt on the left in
/// front of every row (as the list of agents has it).
const INNER: f32 = WIDTH - 24.0 - 18.0;
/// What the heading says.
pub(super) const HEADING: &str = "Review with";
/// What the list says where no agent is ready.
pub(super) const NONE_READY: &str = "No agent is ready to review.";

/// What a choice does: which agent was picked. The menu is put away first.
pub(super) type Pick = Rc<dyn Fn(Candidate, &mut Window, &mut App)>;

/// The heading of the list, a few words in the faintest ink. It is the part of the list that a script knows it by (`chat-review-menu`).
fn heading(words: &'static str, theme: Theme) -> AnyElement {
    named(div().w_full().h(px(24.0)).flex().items_center().text_size(px(11.0)).text_color(theme.text_faint).child(words), || "chat-review-menu".to_string()).into_any_element()
}

/// One agent: its mark and its name, and at the right `same agent` where it is the Thread's own. A refused agent is dim and has its reason in its tip.
fn row(ix: usize, candidate: &Candidate, theme: Theme) -> AnyElement {
    let slug = crate::probe::slug(&candidate.name, || "agent".to_string());
    let refused = candidate.refused.is_some();
    let ink = if refused { theme.text_faint } else { theme.text };
    let same = candidate.same.then(|| div().flex_none().text_size(px(11.0)).text_color(theme.text_faint).child(SAME_AGENT));
    let tip = candidate.refused.clone().map(|why| widgets::tip_of(why, None, theme));
    named(
        div()
            .id(("chat-review-row", ix))
            .w(px(INNER))
            .h(px(MENU_ROW))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .child(crate::mark::tile(20.0, crate::mark::auto_rgb(&candidate.name), agent_list::face_of(&candidate.name), None, theme, ("chat-review-mark", ix)))
            .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(ink).child(SharedString::from(candidate.name.clone())))
            .children(same)
            .when_some(tip, |this, tip| this.tooltip(tip)),
        move || format!("chat-review-agent-{slug}"),
    )
    .into_any_element()
}

/// The list as the items of a menu of the library: the heading, and a row for each agent. A row that is refused is not to be chosen. Where no agent is ready the
/// list says so in one line.
pub(super) fn fill(menu: PopupMenu, list: Vec<Candidate>, pick: Pick, theme: Theme) -> PopupMenu {
    let mut menu = menu.min_w(px(WIDTH)).max_w(px(WIDTH)).item(PopupMenuItem::element(move |_, _| heading(HEADING, theme)).disabled(true));
    if list.is_empty() {
        return menu.item(
            PopupMenuItem::element(move |_, _| {
                named(div().w(px(INNER)).pb(px(design::XS)).text_size(px(11.5)).line_height(relative(1.4)).text_color(theme.text_dim).child(NONE_READY), || "chat-review-none".to_string())
                    .into_any_element()
            })
            .disabled(true),
        );
    }
    for (ix, candidate) in list.into_iter().enumerate() {
        let shown = candidate.clone();
        let pick = pick.clone();
        let item = PopupMenuItem::element(move |_, _| row(ix, &shown, theme));
        menu = menu.item(if candidate.refused.is_some() {
            item.disabled(true)
        } else {
            item.on_click(move |_, window, cx| pick(candidate.clone(), window, cx))
        });
    }
    menu
}
