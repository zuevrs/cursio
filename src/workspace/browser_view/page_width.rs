//! The width the page in front is laid out at (`crate::browser::native::width`): the lines of the head's `...` that choose it, the card that takes a width that is typed, and what the window does with a
//! choice. The person's own pages keep a width for each tab (`NativeTab::width`) and the system's view is put in a narrower rectangle of the page's place (`native_page`); the agent's pictures keep one
//! for the view, and the browser is asked for a window of that width (`browser_size`). It is a resize: no user agent, pixel density or touch is set, so no word here says a device.

use super::*;
use crate::browser::native::width::{self, PageWidth, Typed};

/// The card that takes a typed width, while it is open.
#[derive(Default)]
pub(super) struct Sizing {
    pub(super) open: bool,
    pub(super) field: Option<Entity<Field>>,
}

/// How far the card stands in from the top and the left edge of the page's place, and its size.
const CARD_INSET: f32 = 12.0;
const CARD_WIDTH: f32 = 220.0;
const CARD_HEIGHT: f32 = 34.0;

/// What the foot says of a width that was typed and not taken.
fn typed_words(why: Typed) -> String {
    match why {
        Typed::Empty | Typed::NotANumber => tr!("Type a width in pixels, like 412").to_string(),
        Typed::TooNarrow | Typed::TooWide => tr_f!("A width from {least} to {most} px", least = width::LEAST, most = width::MOST),
    }
}

/// The first line of the group, and what the foot says after a choice: the width the page has, which is the panel's where none was chosen and is narrower than the one chosen where the panel
/// has not the room for it.
fn width_words(css: u32, fits: bool) -> String {
    if fits { tr_f!("Width {px} px", px = css) } else { tr_f!("Width {px} px (the panel is narrower)", px = css) }
}

impl Workspace {
    /// The width chosen for what the pane shows: the tab's, for the person's pages, and the view's, for the agent's pictures.
    pub(super) fn browser_width(&self) -> PageWidth {
        if self.native_person() { self.native_tab().map_or_else(PageWidth::default, |tab| tab.width) } else { self.browser.width }
    }

    /// The width the page has now in CSS pixels, and whether it is the one that was chosen (it is not where the panel is narrower than that). On the person's pages it is the width as the frame tells it
    /// (`width::Frame::css`: the one asked where the panel has it), not a reading: a page can read a pixel off it at some zooms, and what a note says is the page's reading. None before the page has a size.
    pub(super) fn browser_width_now(&self) -> Option<(u32, bool)> {
        if self.native_person() {
            let tab = self.native_tab()?;
            let frame = width::frame(self.browser.area.get().2, tab.width, tab.page.zoom);
            return (frame.css > 0).then_some((frame.css, frame.fits));
        }
        self.browser_viewport().map(|(wide, _)| (wide, true))
    }

    /// The window that the picture on show is of, as the picture says it, and the narrowing that goes with it (`width::narrowing_told`): what a note of a part of the picture tells an agent of the layout the
    /// part was cut from. None where no picture has come. The choice that stands now is not the picture's: it is told only where the picture is of a window of that width.
    pub(super) fn browser_viewed(&self) -> Option<area::Viewed> {
        let picture = self.browser.picture.as_ref()?;
        let size = (picture.vw, picture.vh);
        Some(area::Viewed { size, narrowed_to: width::narrowing_told(size, self.browser.width) })
    }

    /// The rectangle of the person's page in the window (left, top, wide, tall), which is the page's place with the ground left at the sides of a page of a chosen width.
    pub(super) fn native_page_place(&self) -> (f32, f32, f32, f32) {
        let (left, top, wide, tall) = self.browser.area.get();
        match self.native_tab() {
            Some(tab) => {
                let frame = width::frame(wide, tab.width, tab.page.zoom);
                (left + frame.left, top, frame.points, tall)
            }
            None => (left, top, wide, tall),
        }
    }

    /// The lines of the head's `...` that choose the width, the first of them the heading that says what it is now (no line to press). The person's pages can be given a width at any time; the
    /// agent's pictures only where there is a page, for the browser has no window to give a width to before.
    pub(in crate::workspace) fn width_lines(&self) -> Vec<MenuLine> {
        let chosen = self.browser_width();
        let ready = if self.native_person() { self.native_tab().is_some() } else { self.browser_page_ready() };
        let heading = match self.browser_width_now() {
            Some((css, fits)) => width_words(css, fits),
            None => tr!("Page width").to_string(),
        };
        // A line that is to be pressed waits for a page where the pictures have none; the heading is no line to press and never says why.
        let line = |what: PageDo, key: &str, label: &str, pressable: bool, on: bool| MenuLine {
            enabled: pressable && ready,
            checked: on,
            why_not: (pressable && !ready).then_some(tr!("Open a page first")),
            ..MenuLine::new(label, key, "", LineDo::Page(what))
        };
        vec![
            line(PageDo::WidthCustom, "page-width-head", &heading, false, false),
            line(PageDo::Width(PageWidth::Panel), "page-width-panel", tr!("Panel width"), true, chosen == PageWidth::Panel),
            line(PageDo::Width(PageWidth::Phone), "page-width-phone", &tr_f!("Phone width ({px} px)", px = width::PHONE), true, chosen == PageWidth::Phone),
            line(PageDo::Width(PageWidth::Tablet), "page-width-tablet", &tr_f!("Tablet width ({px} px)", px = width::TABLET), true, chosen == PageWidth::Tablet),
            line(PageDo::WidthCustom, "page-width-custom", tr!("Custom width…"), true, matches!(chosen, PageWidth::Custom(_))),
        ]
    }

    /// A width was chosen in the menu, or typed: the page in front is laid out at it from the next frame, and the foot says what it has.
    pub(super) fn browser_choose_width(&mut self, chosen: PageWidth, cx: &mut Context<Self>) {
        if self.native_person() {
            if !self.native_set_width(chosen) {
                return;
            }
            // The width is the tab's look, which the layout keeps with its address (`browser_pages_saved`).
            self.touch(cx);
        } else {
            self.browser.width = chosen;
        }
        // The streamed page resizes on the next frame. Its current picture still belongs to the previous choice.
        // Only a native tab can clamp the chosen width to the panel.
        let measured = self.native_person().then(|| self.browser_width_now()).flatten();
        let words = match (chosen.css(), measured) {
            (None, _) => tr!("Panel width").to_string(),
            (Some(_), Some((css, fits))) => width_words(css, fits),
            (Some(css), None) => width_words(css, true),
        };
        self.browser_say(words, Notice::Info, cx);
        cx.notify();
    }

    // ---- the card of a typed width -----------------------------------------------------------------------------------------------

    /// The card opens with the width that the page has now in its field, chosen so that typing replaces it, and the keyboard goes to it.
    pub(super) fn width_open_card(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let theme = self.theme;
        let now = self.browser_width().css().or_else(|| self.browser_width_now().map(|(css, _)| css)).map(|css| css.to_string()).unwrap_or_default();
        let field = match self.browser.sizing.field.clone() {
            Some(field) => field,
            None => {
                let field = cx.new(|cx| Field::new(tr!("Width in px"), theme, 12.5, window, cx));
                self.browser.sizing.field = Some(field.clone());
                field
            }
        };
        self.browser.sizing.open = true;
        field.update(cx, |field, cx| {
            field.clear(window, cx);
            field.type_text(&now, window, cx);
            field.select_all(window, cx);
        });
        let focus = field.read(cx).focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// The card closes and the keyboard goes back to the page.
    pub(super) fn width_close_card(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.browser.sizing.open) {
            return;
        }
        let focus = self.browser.focus.clone();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// What is typed in the card is taken as the width; a width that cannot be asked for is told in the foot and the card stays, for the person to mend it.
    pub(super) fn width_apply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.browser.sizing.field.clone() else { return };
        let typed = field.read(cx).text().to_string();
        match PageWidth::parse(&typed) {
            Ok(chosen) => {
                self.width_close_card(window, cx);
                self.browser_choose_width(chosen, cx);
            }
            Err(why) => self.browser_say(typed_words(why), Notice::Trouble, cx),
        }
    }

    /// Words typed as an input method types them while the card's field has the keyboard (a scripted run's `type`): true when the field took them.
    pub(super) fn width_type(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(field) = self.browser.sizing.field.clone().filter(|_| self.browser.sizing.open) else { return false };
        if !field.read(cx).focus.is_focused(window) {
            return false;
        }
        field.update(cx, |field, cx| field.type_text(text, window, cx));
        true
    }

    /// A key in the card: Enter takes the width, Escape closes the card.
    fn width_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match event.keystroke.key.as_str() {
            "enter" => self.width_apply(window, cx),
            "escape" => self.width_close_card(window, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    /// The card that takes a typed width, while it is open: at the top left of the page's place, so that it stands where the ground of a narrow page is and the find card (at the right) is not
    /// covered. Drawn with what the window lays over its panes (`native_menu_layer`) so that it is over the system's view. None while it is closed and while no pane of the Browser is in front.
    pub(in crate::workspace) fn width_card_layer(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let field = self.browser.sizing.field.clone().filter(|_| self.browser.sizing.open)?;
        let (left, top, wide, _) = self.browser.area.get();
        if !self.browser_shown() || wide < 1.0 {
            return None;
        }
        let theme = self.theme;
        let card_width = (wide - 2.0 * CARD_INSET).min(CARD_WIDTH);
        let card = div()
            .w(px(card_width))
            .h(px(CARD_HEIGHT))
            .pl(px(10.0))
            .pr(px(4.0))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .shaped(Form::Control)
            .tone(&theme, Tone::Floating)
            .edge(&theme, Tone::Floating)
            // What is inside is not "anywhere else", and the page under the card is not pressed through it.
            .occlude()
            .child(probe::named(
                div()
                    .id("page-width-field")
                    .flex_1()
                    .min_w_0()
                    .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.width_key(event, window, cx)))
                    .child(field),
                || "page-width-field".to_string(),
            ))
            .child(probe::named(
                controls::icon_button("page-width-apply", assets::CHECK, theme)
                    .tooltip(widgets::tip(tr!("Apply"), None, None, theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.width_apply(window, cx))),
                || "page-width-apply".to_string(),
            ))
            .child(probe::named(
                controls::icon_button("page-width-close", assets::CLOSE, theme)
                    .tooltip(widgets::tip(tr!("Close"), None, None, theme))
                    .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.width_close_card(window, cx))),
                || "page-width-close".to_string(),
            ));
        Some(div().absolute().top(px(top + CARD_INSET)).left(px(left + CARD_INSET)).child(popover_kit::arrive(card, "page-width-card")).into_any_element())
    }

    /// What the page's description for a scripted run says of the width: what was chosen and what the page has.
    pub(super) fn width_describe(&self, out: &mut String) {
        let chosen = self.browser_width();
        let now = self.browser_width_now();
        out.push_str(&format!(
            "  page width: chosen {:?} has {} fits {} asking {}\n",
            chosen,
            now.map_or(0, |(css, _)| css),
            now.is_none_or(|(_, fits)| fits),
            self.browser.sizing.open,
        ));
    }
}
