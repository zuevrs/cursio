//! A link to ONE setting (b3477, after Rex Beta: the menu of a search result has `Copy link`, and what a link points at is the id of the setting). The link is `cursio://settings/PAGE/ROW`: PAGE
//! is the name that scripts know a page by (`Page::name`, the same in every language) and ROW is the English title of the row, its letters and digits in lower case with one dash between the
//! words, so a link that was made in one language opens in another. What it opens is the page with the row lit as a found row is; a row that is no longer called that (a link of another
//! Cursio) opens the page alone. The system hands such a link to the app when it is pressed in another program (`CFBundleURLTypes` of the bundle, `open_paths::hand_over_urls`).

use super::*;
use crate::design::Lit;

/// What every link of the settings begins with.
pub(super) const SCHEME: &str = "cursio://settings/";

/// The name of a row in a link: the letters and digits of its English title, one dash for each run of the rest.
pub(super) fn anchor(title: &str) -> String {
    let words = crate::probe::slug(crate::i18n::source(title), String::new);
    words.split('-').filter(|word| !word.is_empty()).collect::<Vec<_>>().join("-")
}

/// The link to the row that is called `title` on `page`.
pub(super) fn link_of(page: Page, title: &str) -> String {
    format!("{SCHEME}{}/{}", page.name(), anchor(title))
}

/// What a link points at: a page, and a row of it when the link names one.
#[derive(Debug, PartialEq)]
pub(super) struct Link {
    pub(super) page: Page,
    pub(super) row: Option<String>,
}

/// The link that `text` is, if it is one of the settings'; anything else, or a page that is not one, is none.
pub(super) fn parse(text: &str) -> Option<Link> {
    let rest = text.trim().strip_prefix(SCHEME)?;
    let mut parts = rest.trim_end_matches('/').split('/');
    let name = parts.next()?;
    let page = Page::ALL.into_iter().find(|page| page.name() == name)?;
    let row = parts.next().filter(|row| !row.is_empty()).map(str::to_string);
    parts.next().is_none().then_some(Link { page, row })
}

impl SettingsView {
    /// Whether `text` is a link to the settings (the shell asks it before it opens them for one).
    pub fn is_link(text: &str) -> bool {
        parse(text).is_some()
    }

    /// Whether `text` is the link to the settings as a whole, `cursio://settings`, which names no page: the shell opens the settings where they stand, as the menu's Settings does.
    pub fn is_bare_link(text: &str) -> bool {
        text.trim().trim_end_matches('/').eq_ignore_ascii_case(SCHEME.trim_end_matches('/'))
    }

    /// Goes where a link points: the page opens, and the row it names is lit for a moment where it stands, as a row that a search found is. The group of advanced settings that holds the row is
    /// open. Whether `text` was a link.
    pub fn show_link(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(link) = parse(text) else { return false };
        let row = link.row.and_then(|row| self.searchable_of(link.page).into_iter().find(|(title, ..)| anchor(title) == row));
        match row {
            // The way that a search and a door of the palette take too: the page, the part of it that holds the row, the group, the light.
            Some((title, _, _, group)) => self.go_to_row(link.page, title, group, "", window, cx),
            None => self.go(link.page, window, cx),
        }
        cx.notify();
        true
    }

    /// One line of the card of the found row `n`: a glyph and its words, and what a press does, which then puts the card away.
    pub(super) fn result_menu_line(
        &self,
        id: &'static str,
        n: usize,
        icon: &'static str,
        words: String,
        press: impl Fn(&mut Self, &mut Context<Self>) + 'static,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = self.theme;
        named(
            div()
                .id((id, n))
                .w_full()
                .h(px(controls::MENU_ROW))
                .px(px(controls::SM))
                .flex()
                .items_center()
                .gap(px(controls::SM))
                .text_size(px(12.5))
                .text_color(theme.text)
                .cursor_pointer()
                .lit(&theme, Lit::Menu)
                .child(glyph(icon, controls::ICON, theme.text_dim))
                .child(SharedString::from(words))
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    press(this, cx);
                    this.result_menu = None;
                    cx.stop_propagation();
                    cx.notify();
                })),
            move || id.to_string(),
        )
        .into_any_element()
    }

    /// The offer of the link of the found row `n`: `Copy link`, and the Reset of the row where the row is a line of a filter of the search that has one, in a card where the right button was pressed.
    /// A press on a line does it and puts the card away; a press anywhere else on the row, a second press of the right button and the Escape key put it away too.
    pub(super) fn result_menu_layer(&self, n: usize, at: gpui_kit::Point<gpui_kit::Pixels>, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let Some(&(page, title, _)) = self.results_shown.get(n) else { return div().into_any_element() };
        let link = link_of(page, title);
        let copy = self.result_menu_line(
            "settings-result-copy-link",
            n,
            assets::LINK,
            tr!("Copy link").to_string(),
            move |_, cx| cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(link.clone())),
            cx,
        );
        let reset = self.result_reset_line(n, cx);
        let card = widgets::card_of(theme, design::POP)
            .w(px(if reset.is_some() { search_filters::MENU_WIDE } else { 168.0 }))
            .p(px(design::HALF))
            .flex()
            .flex_col()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(MouseButton::Right, |_, _, cx| cx.stop_propagation())
            .child(copy)
            .children(reset);
        gpui_kit::deferred(
            div()
                .id(("settings-result-menu-scrim", n))
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.result_menu = None;
                        cx.notify();
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _: &MouseDownEvent, _, cx| {
                        this.result_menu = None;
                        cx.notify();
                    }),
                )
                .child(
                    gpui_kit::anchored()
                        .position(gpui_kit::point(at.x, at.y + px(6.0)))
                        .snap_to_window_with_margin(px(controls::SM))
                        .child(controls::mount(named(card, || "settings-result-menu".to_string()), "settings-result-menu")),
                ),
        )
        .with_priority(crate::layers::Layer::Menu.level())
        .into_any_element()
    }
}
