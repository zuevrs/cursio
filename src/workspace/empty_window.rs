//! The window with no tab (t4, `build65_tabs_park_splits_dnd`). Closing the last tab used to end the app. Now the window stays and says so:
//! a ring with the terminal in it, `No terminals open`, one line, and one button that opens a tab (Cmd-T does the same, and so does the
//! palette). Where motion is wanted the card rises into place when the window comes to this, and two faint rings go out of the one about the
//! mark, slowly, one half of a cycle after the other. Nothing is kept for it: a window that is quit empty opens with a fresh shell next time
//! (`restore` makes one when no tab was saved).

use super::*;

/// The ring about the terminal mark, the mark in it, and how far a ripple goes beyond the ring before it is gone.
const RING: f32 = 56.0;
const MARK: f32 = controls::ICON_LARGE;
const RIPPLE_REACH: f32 = 28.0;
/// A ripple takes this long to leave the ring.
const RIPPLE: Duration = Duration::from_millis(3000);
/// What the card does when the window comes to be empty: it rises this far in this long.
const RISE: Duration = Duration::from_millis(400);
const RISE_FROM: f32 = 12.0;

/// How far a ripple has gone (0 at the ring, 1 where it is gone) and how strong it still is, `at` this moment of the cycle (0 to 1) for the
/// ripple that starts `late` of a cycle after the first. It fades as it goes, and by the end there is nothing left of it to see.
pub(super) fn ripple(at: f32, late: f32) -> (f32, f32) {
    let way = (at + late).fract();
    (way, (1.0 - way).powi(2) * 0.5)
}

impl Workspace {
    /// Whether no tab is open: the window shows `render_empty` and nothing else.
    pub fn is_empty_window(&self) -> bool {
        self.tabs.is_empty()
    }

    /// The last tab was closed and the window stays. Nothing is in front now, so the keyboard goes to the window's own handle (it is where
    /// Cmd-T and the palette's key are heard), and the title is the app's.
    pub(crate) fn rest_empty(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.active = 0;
        self.sidebar.menu = None;
        window.focus(&self.empty_focus, cx);
        self.sync_window_title(window, cx);
        self.touch(cx);
        cx.notify();
    }

    /// What the window looks like with no tab: the mark, what happened, one thing to do.
    pub(super) fn render_empty(&mut self, cx: &mut Context<Self>) -> gpui_kit::Div {
        let theme = self.theme;
        let animated = widgets::moves() && !widgets::step_mode();
        // The ripples go out of the ring and fade: two of them, the second half a cycle after the first.
        let ripples = div().absolute().top_0().left_0().size_full();
        let ripples = if animated {
            ripples
                .with_animation("empty-ripple", Animation::new(RIPPLE).repeat(), move |holder, at| {
                    holder.children([0.0, 0.5].map(|late| {
                        let (way, strength) = ripple(at, late);
                        let reach = way * RIPPLE_REACH;
                        div()
                            .absolute()
                            .left(px(-reach))
                            .top(px(-reach))
                            .size(px(RING + 2.0 * reach))
                            .rounded_full()
                            .border_1()
                            .border_color(theme.text_faint.opacity(strength))
                    }))
                })
                .into_any_element()
        } else {
            ripples.into_any_element()
        };
        let mark = div()
            .relative()
            .size(px(RING))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .child(ripples)
            .child(div().absolute().top_0().left_0().size_full().rounded_full().border_1().border_color(theme.text_faint))
            .child(glyph(assets::TERMINAL, MARK, theme.text_dim));
        let button = probe::named(
            widgets::button("empty-new-tab", "New tab", widgets::Kind::Primary, theme)
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.run_command(Command::NewTab, window, cx)))
                .child(div().ml(px(6.0)).opacity(0.7).child("\u{2318}T")),
            || "empty-new-tab".into(),
        );
        let card = probe::named(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap(px(10.0))
                .child(mark)
                .child(
                    div()
                        .mt(px(6.0))
                        .text_size(px(15.0))
                        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                        .text_color(theme.text)
                        .child("No terminals open"),
                )
                .child(div().text_size(px(12.5)).text_color(theme.text_dim).child("Open a tab to start a terminal"))
                .child(div().mt(px(8.0)).child(button)),
            || "empty-window".into(),
        );
        let card = widgets::eased(widgets::moves(), card, "empty-rise", RISE, |card: gpui_kit::Div, done| {
            let way = widgets::settle(done);
            card.opacity(way).mt(px((1.0 - way) * RISE_FROM))
        });
        let bar_h = self.bar_height();
        div()
            .size_full()
            .relative()
            .key_context("Workspace")
            .track_focus(&self.empty_focus)
            .on_action(cx.listener(Self::on_new_tab))
            .on_action(cx.listener(Self::on_toggle_palette))
            // The bar is only a place to take the window by.
            .child(div().absolute().top_0().left_0().w_full().h(px(bar_h)).on_mouse_down(MouseButton::Left, drag_window))
            .child(
                div()
                    .absolute()
                    .top(px(bar_h))
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .pb(px(bar_h / 2.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(card),
            )
            .children(self.palette.clone())
    }
}
