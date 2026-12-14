//! The rows under the address field of the person's pages: where Enter could go while an address is being typed. Which rows there are is `crate::browser::native::suggest`'s; this is the
//! window's side of it: the listening to the field, the keys that are the rows' while they stand (Up, Down, Escape, and Enter on a page that was seen before), the pointer, and the card
//! that is drawn over the page. Nothing here leaves the Mac: the rows are made of the pages this browser has seen (`Native::visited`) and of the words themselves.

use super::*;
use crate::browser::native::suggest::{self, Row};
use crate::design::{Form, Shaped};

/// The rows that stand under the field, and the one that is lit.
struct Open {
    rows: Vec<Row>,
    /// The row that Enter takes. The first row is what the field does with the line by itself (a page, or a search), so Enter is the field's until a key has moved off it.
    lit: usize,
}

/// What the window keeps for the rows: the rows while there are any, the listening to the field, and where the card hangs from.
pub(super) struct Suggest {
    open: Option<Open>,
    /// The field that is listened to, and the listening. The field is made when the pane is first drawn, so it is found when it is there and not given.
    heard: Option<(gpui_kit::EntityId, Subscription)>,
    /// The bottom edge of the address field's box as the last frame drew it, in the window's points: the card hangs from there, as wide as the field.
    from: Rc<Cell<Option<gpui_kit::Bounds<gpui_kit::Pixels>>>>,
    _keys: Subscription,
}

impl Suggest {
    /// The rows are put away: a page was opened, or the keyboard has left the field.
    pub(super) fn put_away(&mut self) {
        self.open = None;
    }
}

impl Workspace {
    /// What a window of native pages starts with. The keys are listened to for the life of the pages: the listener sees every key of this window before anything else does, and takes
    /// only the ones that the rows use, and only while there are rows.
    pub(super) fn native_suggest_new(window: &Window, cx: &mut Context<Self>) -> Suggest {
        let mine = window.window_handle();
        let this = cx.entity().downgrade();
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != mine {
                return;
            }
            if this.update(cx, |this, cx| this.native_suggest_key(&event.keystroke, window, cx)).unwrap_or(false) {
                cx.stop_propagation();
            }
        });
        Suggest { open: None, heard: None, from: Rc::default(), _keys: keys }
    }

    /// With every frame: the address field is listened to once it is there (and again if it is made anew), and the rows go when the keyboard has left the field, a card or a menu is
    /// over the page, or the person's pages are not the ones in front.
    pub(super) fn native_suggest_follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.browser.field.clone();
        let held = field.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window)) && self.browser_shown();
        // The head's `...` is the pane's menu (`pane_menu`): the rows go while it is open, as they went for the page's own menu.
        let menu_open = self.pane_menu.is_some();
        let Some(native) = self.browser.native.as_mut() else { return };
        if let Some(field) = field
            && native.suggest.heard.as_ref().map(|(id, _)| *id) != Some(field.entity_id())
        {
            let heard = cx.subscribe_in(&field, window, |this, _, _: &FieldEvent, window, cx| this.native_suggest_typed(window, cx));
            native.suggest.heard = Some((field.entity_id(), heard));
        }
        if native.suggest.open.is_some() && !(held && native.source == Source::Person && !menu_open && native.sheet.is_none()) {
            native.suggest.open = None;
        }
    }

    /// The words in the address field changed: the rows are made again from what it says now. Nothing is offered where the person is not the one typing (the keyboard is not in the
    /// field).
    fn native_suggest_typed(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(field) = self.browser.field.clone() else { return };
        let typed = field.read(cx).text().to_string();
        let held = field.read(cx).focus.is_focused(window);
        let Some(native) = self.browser.native.as_mut() else { return };
        let rows = if held && native.source == Source::Person { suggest::rows(&typed, &native.visited) } else { Vec::new() };
        native.suggest.open = (!rows.is_empty()).then_some(Open { rows, lit: 0 });
        cx.notify();
    }

    /// A key of the window, before anything else has it. True when the rows used it up: Down and Up move the light and come round at the ends as the arrows of every list do (a key that is
    /// held stops at the end, `controls::walk`), Escape puts the rows away (the next Escape is the field's), and Enter opens the page that the light is on. Enter on the row that says what the line comes to (`Row::is_enter`, the first) is the field's own: it opens the line as it stands, and it knows what the computer the window is on forwards.
    fn native_suggest_key(&mut self, keystroke: &gpui_kit::Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if keystroke.modifiers.modified() {
            return false;
        }
        let Some((rows, lit, on_enter)) = self.browser.native.as_ref().and_then(|native| native.suggest.open.as_ref()).map(|open| (open.rows.len(), open.lit, open.rows.get(open.lit).is_some_and(Row::is_enter))) else { return false };
        let held = self.browser.field.as_ref().is_some_and(|field| field.read(cx).focus.is_focused(window));
        if !held {
            self.native_suggest_close(cx);
            return false;
        }
        match keystroke.key.as_str() {
            "down" | "up" => {
                let repeat = crate::key_repeat::repeats(window, keystroke);
                if let Some(to) = crate::controls::walk(&keystroke.key, lit, rows, repeat) {
                    self.native_suggest_light(to, cx);
                }
            }
            "escape" => self.native_suggest_close(cx),
            "enter" if !on_enter => self.native_suggest_take(lit, window, cx),
            _ => return false,
        }
        true
    }

    fn native_suggest_light(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some(open) = self.browser.native.as_mut().and_then(|native| native.suggest.open.as_mut())
            && open.lit != at
        {
            open.lit = at;
            cx.notify();
        }
    }

    fn native_suggest_close(&mut self, cx: &mut Context<Self>) {
        if let Some(native) = self.browser.native.as_mut()
            && native.suggest.open.take().is_some()
        {
            cx.notify();
        }
    }

    /// The row is opened: a page that was seen goes where it was; the line as it stands is the field's to open, as Enter in it does.
    fn native_suggest_take(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(row) = self.browser.native.as_ref().and_then(|native| native.suggest.open.as_ref()).and_then(|open| open.rows.get(index)).cloned() else { return };
        self.native_suggest_close(cx);
        match row {
            Row::Visit { url, .. } => self.native_navigate(url, window, cx),
            Row::Go(_) | Row::Search(_) => {
                let typed = self.browser.field.as_ref().map(|field| field.read(cx).text().to_string()).unwrap_or_default();
                self.browser_go(&typed, By::Typing, window, cx);
            }
        }
    }

    /// A line that takes no room along the bottom of the address field's box, where the card hangs from: it says where it stood, in the window's points, as it is drawn. It is a child of the
    /// field's box (`browser_address`) and not of the pane's body, so the card stands under the field and not at the left edge of the pane (his A1062).
    pub(in crate::workspace::browser_view) fn native_suggest_anchor(&self) -> impl IntoElement {
        let from = self.browser.native.as_ref().map(|native| native.suggest.from.clone());
        canvas(
            move |bounds, _, _| {
                if let Some(from) = &from {
                    from.set(Some(bounds));
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .bottom_0()
        .left_0()
        .w_full()
        .h(gpui_kit::px(0.0))
    }

    /// The card of rows, drawn with what the window lays over its panes so that it stands over the page and not under it. None while there are no rows.
    pub(super) fn native_suggest_layer(&self, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let native = self.browser.native.as_ref()?;
        let open = native.suggest.open.as_ref()?;
        let from = native.suggest.from.get()?;
        let theme = self.theme;
        let rows: Vec<gpui_kit::AnyElement> = open.rows.iter().enumerate().map(|(index, row)| self.native_suggest_row(index, row, index == open.lit, cx)).collect();
        let width = from.size.width.max(px(160.0)).min(px(640.0));
        let card = popover_kit::surface(theme)
            .w(width)
            .flex()
            .flex_col()
            // What is inside is not "anywhere else", and the page under the card is not pressed through it.
            .occlude()
            .children(rows);
        Some(div().absolute().top(from.origin.y + px(4.0)).left(from.origin.x).child(popover_kit::arrive(card, "native-suggest")).into_any_element())
    }

    /// One row of the card, as a row of the palette looks: the picture of what Enter does there, its words, and what is said quietly after them. Pointing at it lights it, as the keys
    /// do, and a press opens it.
    fn native_suggest_row(&self, index: usize, row: &Row, lit: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (ink, quiet, cap_ink, cap_fill) = if lit {
            (theme.text, theme.text_dim, theme.text, crate::design::pressed(&theme, crate::design::Tone::Floating))
        } else {
            (theme.text, theme.text_faint, theme.text_dim, crate::design::hover(&theme, crate::design::Tone::Floating))
        };
        let icon = match row {
            Row::Go(_) => assets::ARROW_RIGHT,
            Row::Search(_) => assets::SEARCH,
            Row::Visit { .. } => assets::GLOBE,
        };
        let detail = row.detail();
        let tile = div()
            .size(px(24.0))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .shaped(Form::Chip)
            .bg(cap_fill)
            .child(svg().path(icon).size(px(controls::ICON)).flex_none().text_color(cap_ink));
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .overflow_hidden()
            .child(
                div()
                    .flex_none()
                    .max_w(px(320.0))
                    .whitespace_nowrap()
                    .overflow_hidden()
                    .text_ellipsis()
                    .text_size(px(13.5))
                    .font_weight(gpui_kit::FontWeight::MEDIUM)
                    .text_color(ink)
                    .child(SharedString::from(row.title())),
            )
            .when(!detail.is_empty(), |words| {
                words.child(div().flex_1().min_w_0().whitespace_nowrap().overflow_hidden().text_ellipsis().text_size(px(12.0)).text_color(quiet).child(SharedString::from(detail)))
            });
        let line = div()
            .id(("native-suggest-row", index))
            .w_full()
            .h(px(crate::scale::row_height(crate::scale::Row::Palette)))
            .px(px(controls::MD))
            .flex()
            .items_center()
            .gap(px(controls::MD))
            .shaped(Form::Chip)
            .cursor_pointer()
            .when(lit, |line| line.bg(crate::design::selected(&theme, crate::design::Tone::Floating)))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                if *hovered {
                    this.native_suggest_light(index, cx);
                }
            }))
            .on_mouse_down(
                gpui_kit::MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    this.native_suggest_take(index, window, cx);
                    cx.stop_propagation();
                }),
            )
            .child(tile)
            .child(words);
        probe::named(line, move || format!("native-suggest-row-{index}")).into_any_element()
    }

    /// A window test's way to give the history a page.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn native_remember(&mut self, url: &str, title: &str) {
        if let Some(native) = self.browser.native.as_mut() {
            native.visited.visit(url, title, now_seconds());
        }
    }

    /// How many rows stand under the field and which one is lit, while there is a card: what the description of a scripted run says of it.
    pub(super) fn native_card(&self) -> Option<(usize, usize)> {
        let open = self.browser.native.as_ref()?.suggest.open.as_ref()?;
        Some((open.rows.len(), open.lit))
    }

    /// The rows that stand under the field and the one that is lit: what a window test looks at.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn native_suggested(&self) -> Option<(Vec<Row>, usize)> {
        let open = self.browser.native.as_ref()?.suggest.open.as_ref()?;
        Some((open.rows.clone(), open.lit))
    }
}
