//! One pane of a tab made as large as the tab, and put back. Only what is drawn changes: the tree of the tab is not touched (see
//! `layout::Node::layout_zoomed`), and the panes that are not drawn are still there and still run: their output is read, what their
//! agents say of themselves reaches the rail, and `cursio read` reaches their screens. What a program is told of its size follows
//! what is drawn (a view reports its bounds), so the zoomed pane grows and the others keep the size they last had. Nothing here
//! moves: the pane is as large as the tab on the frame after the key, and `widgets::moves()` has nothing to ask.

use super::*;

impl Workspace {
    /// What the zoom button of a pane shows: nothing when the pane is alone in its tab (it has all of it), else whether it
    /// is the one that is zoomed.
    pub(super) fn zoom_state(&self, id: PaneId) -> Option<bool> {
        let tab = self.tabs.get(self.active)?;
        tab.root.zoomable(id).then(|| tab.zoomed == Some(id))
    }

    /// Zooms the pane `id`, or puts the zoomed one back: the key, the button on the pane, the chip and the palette all come
    /// here. A pane that is alone in its tab has all of it already, and says so.
    pub(super) fn toggle_zoom(&mut self, id: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let Some(tab) = self.tabs.get_mut(self.active) else {
            return;
        };
        if layout::keep_zoom(tab.zoomed, &tab.root).is_some() {
            tab.zoomed = None;
        } else if tab.root.zoomable(id) {
            tab.zoomed = Some(id);
            tab.focused = id;
        } else {
            self.say_here("This tab has one pane: it has all of it already".to_string(), false, cx);
            return;
        }
        self.focus_current(window, cx);
        self.touch(cx);
        cx.notify();
    }

    pub(super) fn on_zoom_pane(&mut self, _: &ZoomPane, window: &mut Window, cx: &mut Context<Self>) {
        self.run_command(Command::ZoomPane, window, cx);
    }

    /// The button on a pane's header that zooms it, or puts it back when it is the zoomed one.
    pub(super) fn zoom_button(&self, id: PaneId, zoomed: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        probe::named(
            controls::icon_button(("pane-zoom", id), if zoomed { assets::MINIMIZE } else { assets::MAXIMIZE }, theme)
                .tooltip(widgets::tip(if zoomed { "Unzoom" } else { "Zoom" }, None, Some("\u{21e7}\u{2318}\u{21a9}".to_string()), theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.toggle_zoom(id, window, cx);
                })),
            move || format!("pane-zoom-{id}"),
        )
    }

    /// What the header of the zoomed pane says, quietly: that it is, and a click on it puts the panes back.
    pub(super) fn zoomed_chip(&self, id: PaneId, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        probe::named(
            div()
                .id(("pane-zoomed", id))
                .flex_none()
                .h(px(18.0))
                .px(px(7.0))
                .flex()
                .items_center()
                .rounded_full()
                .cursor_pointer()
                .bg(theme.chip)
                .hover(|style| style.bg(theme.pill_hover))
                .text_size(px(11.0))
                .text_color(theme.text_dim)
                .tooltip(widgets::tip("Put the panes back", None, Some("\u{21e7}\u{2318}\u{21a9}".to_string()), theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.toggle_zoom(id, window, cx);
                }))
                .child("Zoomed"),
            move || format!("pane-zoomed-{id}"),
        )
    }

    /// The mark of a tab that has a pane zoomed: a small dot at the corner of its chip, or of its row.
    pub(super) fn zoom_dot(&self, ix: usize) -> impl IntoElement {
        probe::named(
            div().absolute().top(px(3.0)).right(px(4.0)).size(px(5.0)).rounded_full().bg(self.theme.accent),
            move || format!("tab-zoom-{ix}"),
        )
    }

    /// What the harness is told of how the tab in front is drawn: the rectangle of each pane that is drawn, and while a pane
    /// is zoomed, the rectangles the tree gives all of them (they are what the panes get back when it is put back).
    pub(super) fn zoom_report(&self) -> String {
        let Some(tab) = self.tabs.get(self.active) else {
            return String::new();
        };
        let rects = |layout: &Layout| -> String {
            layout
                .panes
                .iter()
                .map(|(id, rect)| format!("{id}=({:.0},{:.0},{:.0}x{:.0})", rect.x, rect.y, rect.w, rect.h))
                .collect::<Vec<_>>()
                .join(" ")
        };
        let mut out = format!("drawn: {}\n", rects(&self.layout));
        // The zoomed pane has all the room there is, so that is the area the tree divides.
        if let Some(zoomed) = layout::keep_zoom(tab.zoomed, &tab.root)
            && let Some(area) = self.layout.rect_of(zoomed)
        {
            out.push_str(&format!("tree: {}\n", rects(&tab.root.layout(area, GAP))));
        }
        out
    }
}
