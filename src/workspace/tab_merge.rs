//! A whole tab put into the tab in front (b3319). A pane could always be sent to another tab (`move_pane`), but a tab with several panes went one pane at a time. Rex Beta
//! offers a tab that is being carried to the panes and has `Move into Current Tab` in the menu of a tab: the two tabs become one, and the panes of the tab that was
//! carried stand beside the ones that were in front, each tab's arrangement as it was.

use super::*;
use crate::design;
use crate::design::{Form, Shaped};

/// The least and the most of the room that the panes that were in front keep when another tab joins them: the share goes by how many panes each side has, and neither side is left a sliver.
const LEAST_SHARE: f32 = 0.34;
const MOST_SHARE: f32 = 0.66;

/// How the arrangement of the tab in front and that of the tab that joins it become one: side by side, the panes that were in front first, each arrangement as it was. One pane that joins
/// a tab of four is not given half the room.
pub(super) fn merged(front: &Node, joining: &Node) -> Node {
    let (mine, theirs) = (front.leaves().len() as f32, joining.leaves().len() as f32);
    Node::Split { axis: Axis::Columns, ratio: (mine / (mine + theirs)).clamp(LEAST_SHARE, MOST_SHARE), first: Box::new(front.clone()), second: Box::new(joining.clone()), placed: false }
}

impl Workspace {
    /// The tab that is carried now, by the strip or by the list (its id).
    pub(super) fn carried_tab(&self) -> Option<u64> {
        self.tab_gap.as_ref().filter(|gap| !gap.closing).map(|gap| gap.carried).or_else(|| self.sidebar.carry.as_ref().map(|carry| carry.tab))
    }

    /// Whether the tab at `ix` can go into the tab in front: it is another tab than the one in front.
    pub(super) fn can_merge_into_front(&self, ix: usize) -> bool {
        ix != self.active && ix < self.tabs.len() && self.active < self.tabs.len()
    }

    /// The tab with this id goes into the tab in front, and the window stays on that tab. What floated in the tab that goes joins its arrangement first, so that no pane is lost with the tab; the pane
    /// that had the keyboard in front keeps it. Where nothing would change (the tab is the one in front, or is not there) nothing happens.
    pub(super) fn merge_tab_into_front(&mut self, tab: u64, window: &mut Window, cx: &mut Context<Self>) {
        let Some(from) = self.tabs.iter().position(|candidate| candidate.id == tab) else {
            return;
        };
        if !self.can_merge_into_front(from) {
            return;
        }
        let front = self.tabs[self.active].id;
        let floats: Vec<PaneId> = self.float.of(tab).iter().map(|float| float.pane).collect();
        for pane in floats {
            self.dock_float(from, pane);
        }
        let root = merged(&self.tabs[self.active].root, &self.tabs[from].root);
        // The tab ends with nothing in it to lose: every pane of it is in the tab in front now (so it is not "closed", as the tab that a moved pane leaves is not).
        let ended = self.tabs.remove(from);
        self.float.forget_tab(ended.id);
        let Some(ix) = self.tabs.iter().position(|candidate| candidate.id == front) else {
            return;
        };
        let joined = &mut self.tabs[ix];
        joined.root = root;
        // A tab that had a pane zoomed shows all of its panes again, the ones that came among them.
        joined.zoomed = None;
        self.active = ix;
        self.scroll_to_tab(ix);
        self.after_move(window, cx);
    }

    /// While a tab is carried: the whole room of the panes offers to take it in, and says so (`Move into current tab`) while the pointer is over it. The strip's own drop is where the tab goes in the row; this is
    /// the other thing a person may do with it. Nothing for the tab in front (it is in the tab already) or when no tab is carried.
    pub(super) fn render_tab_offer(&self, area: Rect, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let carried = self.carried_tab()?;
        let from = self.tabs.iter().position(|tab| tab.id == carried)?;
        if !self.can_merge_into_front(from) {
            return None;
        }
        let theme = self.theme;
        // The words are in the same box as the drop boxes of a pane (`drop_preview`), and are there only while the offer is lit.
        let words = div()
            .flex_none()
            .h(px(24.0))
            .px(px(10.0))
            .flex()
            .items_center()
            .shaped(Form::Chip)
            .bg(design::drop_fill(&theme))
            .text_color(theme.on_fill)
            .text_size(px(12.0))
            .font_weight(gpui_kit::FontWeight::SEMIBOLD)
            .opacity(0.0)
            .group_drag_over::<DraggedTab>("tab-offer", |style| style.opacity(1.0))
            .child(tr!("Move into current tab"));
        Some(
            probe::named(
                div()
                    .id("tab-offer")
                    .group("tab-offer")
                    .absolute()
                    .left(px(area.x))
                    .top(px(area.y))
                    .w(px(area.w))
                    .h(px(area.h))
                    .flex()
                    .items_center()
                    .justify_center()
                    .shaped(Form::Panel)
                    .drag_over::<DraggedTab>(move |style, _, _, _| tab_drop::lit_for_carried(style, &theme))
                    .on_drop(cx.listener(move |this, dropped: &DraggedTab, window, cx| {
                        cx.stop_propagation();
                        this.merge_tab_into_front(dropped.id, window, cx);
                    }))
                    .child(words),
                || "tab-offer".to_string(),
            )
            .into_any_element(),
        )
    }
}
