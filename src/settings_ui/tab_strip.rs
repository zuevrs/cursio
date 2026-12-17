//! The strip of underlined tabs that Settings draws wherever a page is split into a few parts (Terminal, Tools, Agents): the words in a line, the open one dark and underlined, and a hairline under
//! them all. It is one control with one look. The pages differ only in which tab is open, what a press on a tab does and which keys the strip answers while it has the keyboard, and each page says
//! those itself; nothing else about the strip is a page's to change.
//!
//! The strip is ONE stop of the Tab key (a press on a tab gives the keyboard to it), the line of tabs is a tab list to a screen reader and each tab says whether it is the one that is selected. Where
//! the window is too narrow for the words they go on to a second line.

use super::*;
use crate::design::{Form, Shaped as _};
use std::rc::Rc;

/// How tall a tab of the strip is, and the room at each side of its word, in points.
const TAB_HEIGHT: f32 = 34.0;
const TAB_SIDE: f32 = 12.0;

/// One tab of a strip: the word on it, and the name that a script presses it by.
pub(super) struct StripTab {
    pub(super) title: SharedString,
    pub(super) probe: String,
}

/// What a page asks of the strip: the name of its line of tabs, the name of the stop of the Tab key that holds it, the tabs in order and the place of the one that is open.
pub(super) struct Strip {
    pub(super) list: &'static str,
    pub(super) stop: &'static str,
    pub(super) tabs: Vec<StripTab>,
    pub(super) open: usize,
}

impl SettingsView {
    /// The strip of `strip`, as one stop of the Tab key. `press` is told the place of the tab that was pressed (the strip has put the keyboard on itself by then), `on_key` is given the keys while the
    /// strip has the keyboard and says whether it took one, and `beside` is what stands at the end of the row of tabs (a choice that goes with them), which goes under the tabs, outside their hairline,
    /// where the row is too narrow for both.
    pub(super) fn tab_strip(
        &self,
        strip: Strip,
        beside: Option<AnyElement>,
        press: impl Fn(&mut Self, usize, &mut Window, &mut Context<Self>) + 'static,
        on_key: impl Fn(&mut Self, &KeyDownEvent, &mut Window, &mut Context<Self>) -> bool + 'static,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = self.theme;
        let Strip { list, stop, tabs, open } = strip;
        let count = tabs.len();
        let press: Rc<dyn Fn(&mut Self, usize, &mut Window, &mut Context<Self>)> = Rc::new(press);
        let tabs = tabs.into_iter().enumerate().map(|(place, tab)| {
            let chosen = place == open;
            let StripTab { title, probe } = tab;
            let press = press.clone();
            let el = div()
                .id(SharedString::from(probe.clone()))
                .relative()
                .flex_none()
                .h(px(TAB_HEIGHT))
                .px(px(TAB_SIDE))
                .flex()
                .items_center()
                .cursor_pointer()
                .shaped(Form::Control)
                .when(!chosen, |el| el.lit_shaped(&theme, Lit::Tab))
                .text_size(px(13.0))
                .font_weight(if chosen { crate::theme::medium() } else { gpui_kit::FontWeight::NORMAL })
                .text_color(controls::ink(if chosen { controls::State::Active } else { controls::State::Rest }, &theme))
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    let held = this.stop(stop, cx);
                    window.focus(&held, cx);
                    press(this, place, window, cx);
                }))
                .child(title.clone())
                .when(chosen, |el| el.child(div().absolute().left(px(TAB_SIDE)).right(px(TAB_SIDE)).bottom_0().h(px(2.0)).rounded_t(px(1.0)).bg(theme.text)));
            let el = el.role(gpui_kit::Role::Tab).aria_label(title).aria_selected(chosen).aria_position_in_set(place + 1).aria_size_of_set(count);
            probe::named(el, move || probe)
        });
        let tablist = div().id(list).flex().flex_wrap().items_center().gap_x(px(controls::XS)).min_w_0().children(tabs).role(gpui_kit::Role::TabList);
        let line = div().absolute().left_0().right_0().bottom_0().h(px(1.0)).bg(design::line(&theme, Tone::Card));
        // The hairline is the tabs' own: it runs under the tabs and the room that is left up to `beside`, or under the tabs alone where `beside` has gone to a line of its own, so the open tab's underline
        // always stands on it.
        let under = div().relative().flex_auto().min_w_0().pb(px(1.0)).child(tablist).child(line);
        let row = div().w_full().flex().flex_wrap().items_center().gap_x(px(controls::MD)).gap_y(px(controls::SM)).child(under).children(beside);
        self.stop_of(stop, Form::Control.corner(), on_key, row, cx)
    }
}
