//! A table of an answer as large as the Thread lets it (b3264; Cursor's `Expand` under a table): a sheet laid over the Thread that holds a copy of the
//! table. The sheet scrolls up and down, the table in it scrolls sideways where it is wider than the sheet (the library's own scroll area for a table), and
//! Escape or `Close` puts it away. The sheet takes the keyboard while it is up, so that Escape is its own wherever the keyboard was (a button that was pressed
//! to open it keeps no key of its own), and gives it back to the field when it goes. The copy is drawn by the same view of Markdown that draws a table in a
//! row, so it has the same two copies under it, and no second `Expand`.

use super::*;

/// The id that the table of the sheet is drawn under, and what `prose_view_with` reads to leave `Expand` out of the buttons of that very table.
pub(super) const LAYER: &str = "chat-table-big";

/// The table that the sheet holds: the Markdown of it, which the sheet draws again where it is, and the handle that holds the keyboard while the sheet is up.
pub(super) struct TableBig {
    markdown: SharedString,
    focus: FocusHandle,
}

/// `Expand`, the item under a table that opens it large (b3264): a quiet word at the left of `Copy as cells`, as the library lets the Thread add items under its tables. It is `chat-table-expand-N-AT`
/// to a script (among the names that the list forgets at each frame, so a table that has scrolled away leaves none behind). The table of the sheet has none: it is large already.
pub(super) fn expand_button(door: &WeakEntity<ChatView>, ix: usize, at: usize, markdown: SharedString, theme: Theme) -> AnyElement {
    let door = door.clone();
    let button = super::undo::quiet(("chat-table-expand", at), tr!("Expand"), dim(theme)).on_click(move |_: &ClickEvent, window, cx| {
        let markdown = markdown.clone();
        door.update(cx, |this, cx| this.open_table(markdown, window, cx)).ok();
    });
    named(button, move || format!("chat-table-expand-{ix}-{at}")).into_any_element()
}

impl ChatView {
    /// Puts a copy of the table that `markdown` writes in the sheet over the Thread. The rows of a side are drawn by a view of their own that has no sheet: the Thread
    /// that the side is beside shows it (`open_link` asks the same of it).
    pub(super) fn open_table(&mut self, markdown: SharedString, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(thread) = self.thread_beside()
            && thread.update(cx, |thread, cx| thread.open_table(markdown.clone(), window, cx)).is_ok()
        {
            return;
        }
        let focus = cx.focus_handle();
        self.table_big = Some(TableBig { markdown, focus: focus.clone() });
        // The keyboard goes to the sheet when the press that opened it is over: the button that was pressed has taken it for itself as the press began.
        cx.defer_in(window, move |_, window, cx| window.focus(&focus, cx));
        cx.notify();
    }

    /// Puts the sheet away, and says whether there was one: Escape that closed it is taken, and goes no further. The keyboard goes back to the field where the sheet had it.
    pub(super) fn close_table_big(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(big) = self.table_big.take() else { return false };
        if big.focus.contains_focused(window, cx) {
            window.focus(&self.focus, cx);
        }
        cx.notify();
        true
    }

    /// Puts away the sheet that is up over the Thread, when one is: what Escape does before it does anything else. Says whether there was one.
    pub(super) fn close_layer(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.close_peek(cx) || self.close_context_report(window, cx) || self.close_table_big(window, cx) || self.close_subagent_view(window, cx) || self.close_link_ask(window, cx) || self.close_attach_list(window, cx)
    }

    /// The sheet over the Thread while a table is open in it: a scrim that holds the pointer and puts the sheet away when it is pressed, and a card with the way to
    /// close it and the table under that.
    pub(super) fn table_layer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let big = self.table_big.as_ref()?;
        let theme = self.theme;
        let door = cx.entity().downgrade();
        let close = named(
            crate::controls::icon_button("chat-table-big-close", assets::CLOSE, theme)
                .on(Tone::Floating)
                .tip(tr!("Close"), Some(tr!("Esc")))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.close_table_big(window, cx);
                })),
            || "chat-table-big-close".to_string(),
        );
        let header = div().flex_none().flex().items_center().justify_end().px(px(S2)).pt(px(S2)).child(close);
        let body = named(
            div()
                .id("chat-table-big-body")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .px(px(S4))
                .pb(px(S4))
                .child(prose_view_shared((LAYER, usize::MAX), big.markdown.clone(), theme, &door)),
            || "chat-table-big-body".to_string(),
        );
        let card = div()
            .size_full()
            .flex()
            .flex_col()
            .overflow_hidden()
            .elevated(&theme, design::SHEET)
            .p_0()
            .track_focus(&big.focus)
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" && this.close_table_big(window, cx) {
                    cx.stop_propagation();
                }
            }))
            // A press inside the card is not a press on the scrim.
            .on_mouse_down(gpui_kit::MouseButton::Left, |_: &gpui_kit::MouseDownEvent, _, cx| cx.stop_propagation())
            .child(header)
            .child(body);
        Some(
            named(
                div()
                    .id("chat-table-big")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .occlude()
                    .p(px(S5))
                    .flex()
                    .bg(theme.scrim)
                    .on_mouse_down(
                        gpui_kit::MouseButton::Left,
                        cx.listener(|this, _: &gpui_kit::MouseDownEvent, window, cx| {
                            this.close_table_big(window, cx);
                        }),
                    )
                    .child(crate::controls::arrive(card, "chat-table-big-arrive")),
                || LAYER.to_string(),
            )
            .into_any_element(),
        )
    }
}
