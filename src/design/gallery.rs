//! The design gallery: a designer's sheet of the parts of the frame in the states they have, so that one picture says whether the
//! frame is calm. It is made of the primitives (`controls`, `widgets`) and of recipes, and of nothing else: a part that has no
//! primitive yet (a tab, a row of the sidebar, an item of the rail, a row of a list, a card of the board) is a function here that
//! takes tones, corners and spaces from `design` and writes no stroke and no alpha. The next change that needs a recipe copies it from here.
//!
//! It is not part of the product. The palette lists "Design gallery" only while a script runs or `CURSIO_DESIGN` is set, and the
//! harness step `gallery` opens it over the window.

use crate::assets;
use crate::controls::{self, FieldState, MenuLook, Phase, Room, State};
use crate::design::{self, LG, MD, R_CONTROL, R_PANEL, R_SMALL, SM, Surface as _, Tone, XL, XS};
use crate::keymap::live::{keys_or, tip_keys};
use crate::probe;
use crate::scale::px;
use crate::sessions::Product;
use crate::theme::Theme;
use crate::widgets::{self, Face, Kind, Tint};
use crate::workspace::glyph;
use gpui_kit::component::switch::Switch;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    AnyElement, Div, FontWeight, Hsla, InteractiveElement as _, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement as _, Styled, div, transparent_black,
};

/// Whether the gallery is to be offered: while a script runs, or when `CURSIO_DESIGN` says so.
pub fn available() -> bool {
    std::env::var_os("CURSIO_SCRIPT").is_some() || std::env::var_os("CURSIO_DESIGN").is_some_and(|value| !value.is_empty())
}

/// The sheet: the whole window, in the ground, with the tab bar over four columns of the other parts.
pub fn sheet(theme: &Theme) -> AnyElement {
    if let Some(icons) = crate::assets::sheet::asked_for(theme) {
        return icons;
    }
    let theme = *theme;
    let ground = Hsla { a: 1.0, ..design::fill(&theme, Tone::Ground) };
    div()
        .id("design-gallery")
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .bg(ground)
        .text_color(theme.text)
        .text_size(px(13.0))
        .overflow_y_scroll()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(XL))
                .p(px(XL))
                .child(header(&theme))
                .child(tab_bar(&theme))
                .child(
                    div()
                        .flex()
                        .items_start()
                        .gap(px(40.0))
                        .child(column(440.0, [vertical_tabs(&theme), list_rows(&theme), choices(&theme)]))
                        .child(column(TRAY, [board_needs(&theme), rail(&theme)]))
                        .child(column(TRAY, [board_running(&theme), states(&theme), products(&theme)]))
                        .child(column(500.0, [buttons(&theme), menus(&theme), tooltips(&theme)])),
                )
                .child(marks(&theme)),
        )
        .into_any_element()
}

// ---- the page ---------------------------------------------------------------------------------------------------------

/// How wide a column of the board is.
const TRAY: f32 = 316.0;

fn column<const N: usize>(width: f32, sections: [Div; N]) -> Div {
    div().flex().flex_col().flex_none().w(px(width)).gap(px(XL)).children(sections)
}

/// A part of the sheet: what it is called, in the faintest words, over what it looks like.
fn section(theme: &Theme, title: &'static str, body: impl IntoElement) -> Div {
    div().flex().flex_col().gap(px(MD)).child(small(theme, title).font_weight(FontWeight::MEDIUM)).child(body)
}

/// A control of the sheet, known to a script by its name (`ctl gallery-approve`).
fn named<E: ParentElement>(element: E, name: &'static str) -> E {
    probe::named(element, || name.to_string())
}

/// A line of the faintest words: a caption.
fn small(theme: &Theme, text: impl Into<SharedString>) -> Div {
    div().text_size(px(11.0)).line_height(px(14.0)).text_color(theme.text_faint).child(text.into())
}

fn header(theme: &Theme) -> Div {
    let scheme = crate::theme::schemes::find(theme.scheme).map_or(theme.scheme, |scheme| scheme.name);
    div()
        .flex()
        .items_end()
        .justify_between()
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(XS))
                .child(div().text_size(px(20.0)).line_height(px(24.0)).font_weight(FontWeight::SEMIBOLD).child("Calm"))
                .child(
                    div()
                        .text_color(theme.text_dim)
                        .child("Tone, not lines. Two layers. One accent, for what you can act on now."),
                ),
        )
        .child(small(theme, scheme))
}

// ---- the tiles --------------------------------------------------------------------------------------------------------

/// How an agent stands, as the one mark at the corner of its tile: a dot in the colour of waiting when it wants the user, a third
/// of a ring in the accent when it is at work (it turns where motion is wanted; the sheet is still, so it is drawn still).
#[derive(Clone, Copy)]
enum Mark {
    None,
    Dot(Hsla),
    Spin(Hsla),
}

/// An agent's tile: its colour and its logo, in the one shape everywhere (6 points of corner up to 24, 10 above).
fn tile(theme: &Theme, product: Product, size: f32, mark: Mark) -> Div {
    let key = product.key();
    let face = match crate::mark::auto_logo(key) {
        Some(path) => Face::Logo(path),
        None => Face::Glyph(assets::BOT),
    };
    let radius = if size <= 24.0 { R_SMALL } else { R_CONTROL };
    let ring = match mark {
        Mark::Dot(colour) => Some(colour),
        Mark::Spin(_) | Mark::None => None,
    };
    let tile = widgets::brand_tile(size, radius, Tint::from(crate::mark::auto_rgb(key)), face, ring, *theme);
    match mark {
        Mark::Spin(colour) => tile.child(div().absolute().top(px(-5.0)).right(px(-5.0)).child(widgets::ring(33, 12.0, colour))),
        _ => tile,
    }
}

// ---- tabs -------------------------------------------------------------------------------------------------------------

/// A tab of the bar: 32 high, a rounded rectangle (10, as the bar's own) when it is the one in front, flat on the bar when it is not, the close in the room its
/// padding leaves when it is pointed at.
fn tab(theme: &Theme, id: usize, product: Product, title: &'static str, state: State, mark: Mark) -> Div {
    let front = state == State::Active;
    div()
        .relative()
        .h(px(32.0))
        .pl(px(MD))
        .pr(px(20.0))
        .flex()
        .flex_none()
        .items_center()
        .gap(px(SM))
        .rounded(px(R_CONTROL))
        .when(front, |tab| tab.tone(theme, Tone::Raised))
        .when(state == State::Hover, |tab| tab.bg(design::hover(theme, Tone::Ground)))
        .child(tile(theme, product, 20.0, mark))
        .child(
            div()
                .whitespace_nowrap()
                .font_weight(if front { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                .text_color(if front { theme.text } else { theme.text_dim })
                .child(title),
        )
        .when(front || state == State::Hover, |tab| {
            let on = if front { Tone::Raised } else { Tone::Ground };
            tab.child(
                div().absolute().top(px(8.0)).right(px(4.0)).child(controls::small_button(("gallery-close", id), assets::CLOSE, *theme).on(on)),
            )
        })
}

fn tab_bar(theme: &Theme) -> Div {
    let tabs = [
        ("rest", Product::Claude, "Refactor the parser", State::Rest, Mark::None),
        ("hover", Product::Codex, "Fix the build on CI", State::Hover, Mark::None),
        ("in front", Product::Claude, "Add tests for empty input", State::Active, Mark::None),
        ("needs you", Product::Cursor, "Migrate users table", State::Rest, Mark::Dot(theme.waiting)),
        ("at work", Product::Omp, "Weekly metrics digest", State::Rest, Mark::Spin(theme.working())),
    ];
    section(
        theme,
        "Tab bar",
        div().flex().items_start().gap(px(SM)).children(tabs.into_iter().enumerate().map(|(id, (said, product, title, state, mark))| {
            div().flex().flex_col().gap(px(SM)).child(tab(theme, id, product, title, state, mark)).child(small(theme, said).pl(px(MD)))
        })),
    )
}

/// A row of the sidebar's tabs: 36 high, the corners of a row, the meta at the right giving way to the close.
fn vertical_row(theme: &Theme, id: usize, product: Product, title: &'static str, meta: &'static str, state: State, mark: Mark) -> Div {
    let front = state == State::Active;
    div()
        .h(px(36.0))
        .px(px(MD))
        .flex()
        .items_center()
        .gap(px(10.0))
        .rounded(px(R_CONTROL))
        .when(front, |row| row.tone(theme, Tone::Raised))
        .when(state == State::Hover, |row| row.bg(design::hover(theme, Tone::Ground)))
        .child(tile(theme, product, 20.0, mark))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .font_weight(if front { FontWeight::MEDIUM } else { FontWeight::NORMAL })
                .text_color(if front { theme.text } else { theme.text_dim })
                .child(title),
        )
        .child(div().w(px(32.0)).flex().flex_none().justify_end().child(if state == State::Hover {
            controls::small_button(("gallery-vclose", id), assets::CLOSE, *theme).on(Tone::Ground).into_any_element()
        } else {
            div().text_size(px(12.0)).text_color(theme.text_faint).child(meta).into_any_element()
        }))
}

fn vertical_tabs(theme: &Theme) -> Div {
    let rows = [
        ("Refactor the parser", "2m", State::Rest, Product::Claude, Mark::None),
        ("Fix the build on CI", "9m", State::Hover, Product::Codex, Mark::None),
        ("Add tests for empty input", "now", State::Active, Product::Claude, Mark::None),
        ("Migrate users table", "4m", State::Rest, Product::Cursor, Mark::Dot(theme.waiting)),
        ("Weekly metrics digest", "1h", State::Rest, Product::Omp, Mark::Spin(theme.working())),
    ];
    section(
        theme,
        "Vertical tabs",
        div().flex().flex_col().gap(px(2.0)).w(px(280.0)).children(
            rows.into_iter().enumerate().map(|(id, (title, meta, state, product, mark))| vertical_row(theme, id, product, title, meta, state, mark)),
        ),
    )
}

// ---- the rail ---------------------------------------------------------------------------------------------------------

/// An item of the rail: a 36 square with the tile at its middle. Pointed at or picked, the square takes the tone and the tile
/// takes the same one, so that it is one soft shape that grows out of the tile and not a box inside a box.
fn rail_item(theme: &Theme, product: Product, state: State, mark: Mark) -> Div {
    let lit = match state {
        State::Hover => Some(design::hover(theme, Tone::Floating)),
        State::Active => Some(design::selected(theme, Tone::Floating)),
        _ => None,
    };
    div()
        .size(px(36.0))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(R_CONTROL))
        .when_some(lit, |item, fill| item.bg(fill))
        .child(tile(theme, product, 24.0, mark).when_some(lit, |tile, fill| tile.bg(fill)))
}

fn rail(theme: &Theme) -> Div {
    let items = [
        ("rest", Product::Claude, State::Rest, Mark::None),
        ("hover", Product::Codex, State::Hover, Mark::None),
        ("picked", Product::Cursor, State::Active, Mark::None),
        ("needs you", Product::OpenCode, State::Rest, Mark::Dot(theme.waiting)),
        ("at work", Product::Omp, State::Rest, Mark::Spin(theme.working())),
    ];
    section(
        theme,
        "Rail",
        div()
            .flex()
            .gap(px(LG))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_none()
                    .gap(px(XS))
                    .p(px(6.0))
                    .rounded(px(R_PANEL))
                    .tone(theme, Tone::Floating)
                    .children(items.into_iter().map(|(_, product, state, mark)| rail_item(theme, product, state, mark))),
            )
            .child(
                div().flex().flex_col().gap(px(XS)).py(px(6.0)).children(
                    items.into_iter().map(|(said, ..)| div().h(px(36.0)).flex().items_center().child(small(theme, said))),
                ),
            ),
    )
}

// ---- lists ------------------------------------------------------------------------------------------------------------

/// A row of a list: 36 high, nothing under it at rest; pointed at it takes a tone and, in the place of its meta (so that nothing
/// moves), up to two icon buttons.
fn list_row(theme: &Theme, id: usize, product: Product, title: &'static str, meta: &'static str, state: State) -> Div {
    let picked = state == State::Active;
    div()
        .h(px(36.0))
        .pl(px(10.0))
        .pr(px(SM))
        .flex()
        .items_center()
        .gap(px(10.0))
        .rounded(px(R_CONTROL))
        .when(state == State::Hover, |row| row.bg(design::hover(theme, Tone::Raised)))
        .when(picked, |row| row.bg(design::selected(theme, Tone::Raised)))
        .child(tile(theme, product, 20.0, Mark::None))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(if state == State::Rest { theme.text_dim } else { theme.text })
                .child(title),
        )
        .child(div().w(px(56.0)).flex().flex_none().items_center().justify_end().gap(px(2.0)).map(|slot| {
            if state == State::Hover {
                slot.child(controls::icon_button(("gallery-pin", id), assets::PIN, *theme).lifted())
                    .child(controls::icon_button(("gallery-more", id), assets::MORE, *theme).lifted())
            } else {
                slot.child(div().text_size(px(12.0)).text_color(theme.text_faint).child(meta))
            }
        }))
}

fn list_rows(theme: &Theme) -> Div {
    section(
        theme,
        "List rows",
        div()
            .w(px(380.0))
            .p(px(6.0))
            .flex()
            .flex_col()
            .rounded(px(R_PANEL))
            .tone(theme, Tone::Raised)
            .child(list_row(theme, 0, Product::Claude, "Refactor the parser so it keeps going", "2m", State::Rest))
            .child(list_row(theme, 1, Product::Codex, "Add tests for the empty input", "9m", State::Hover))
            .child(list_row(theme, 2, Product::Claude, "Rename parse to read_rows", "now", State::Active))
            .child(list_row(theme, 3, Product::Pi, "Why is the build slow on CI", "1h", State::Rest)),
    )
}

// ---- the board --------------------------------------------------------------------------------------------------------

/// The small line of what is counted in a card or a column: a number in a tone of its own.
fn count(theme: &Theme, number: &'static str) -> Div {
    div()
        .h(px(18.0))
        .min_w(px(18.0))
        .px(px(5.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(R_SMALL))
        .bg(design::hover(theme, Tone::Sunken))
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.text_dim)
        .child(number)
}

/// A card of the board: raised on the tray, 14 of corner, the title on one line, the summary on two, and one line of how it stands.
fn card(theme: &Theme, product: Product, title: &'static str, summary: &'static str, foot: Foot, open: bool) -> Div {
    let (mark, said, colour) = match foot {
        Foot::Waiting => (Mark::None, "Waiting for you", theme.waiting),
        Foot::Working => (Mark::None, "3m 41s", theme.working()),
    };
    let steps = [("Read the schema", "6m ago"), ("Wrote migration 0042", "4m ago"), ("Dry run on staging", "2m ago"), ("Wants to run it", "1m ago")];
    div()
        .flex()
        .flex_col()
        .gap(px(SM))
        .p(px(14.0))
        .rounded(px(R_PANEL))
        .tone(theme, Tone::Raised)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(10.0))
                .child(tile(theme, product, 20.0, mark))
                .child(div().flex_1().min_w_0().truncate().font_weight(FontWeight::MEDIUM).child(title)),
        )
        .child(div().text_color(theme.text_dim).line_clamp(2).child(summary))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(SM))
                .text_size(px(12.0))
                .child(match foot {
                    Foot::Working => widgets::spinner(12.0, colour, "gallery-working"),
                    Foot::Waiting => glyph(assets::ALERT, 12.0, colour).into_any_element(),
                })
                .child(div().flex_1().text_color(theme.text_dim).child(said))
                .child(glyph(assets::SEARCH, 12.0, theme.text_faint))
                .child(div().text_color(theme.text_faint).child("9"))
                .child(glyph(assets::WRENCH, 12.0, theme.text_faint))
                .child(div().text_color(theme.text_faint).child("14")),
        )
        .when(open, |card| {
            card.child(design::divider(theme, Tone::Raised))
                .child(small(theme, "Opus 5.5"))
                .child(
                    div()
                        .relative()
                        .flex()
                        .flex_col()
                        .gap(px(SM))
                        .child(div().absolute().top(px(10.0)).bottom(px(10.0)).left(px(2.0)).w(px(1.0)).bg(design::line(theme, Tone::Raised)))
                        .children(steps.into_iter().enumerate().map(|(ix, (what, when))| {
                            div()
                                .flex()
                                .items_center()
                                .gap(px(10.0))
                                .child(widgets::dot(if ix == 3 { theme.text } else { theme.text_faint }, 5.0))
                                .child(div().flex_1().min_w_0().truncate().text_color(theme.text_dim).child(what))
                                .child(div().w(px(52.0)).flex_none().text_size(px(12.0)).text_color(theme.text_faint).child(when))
                        })),
                )
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(px(SM))
                        .pt(px(XS))
                        .child(named(widgets::button("gallery-reject", "Reject", Kind::Secondary, *theme), "gallery-reject"))
                        .child(named(widgets::button("gallery-approve", "Approve", Kind::Primary, *theme), "gallery-approve")),
                )
        })
}

#[derive(Clone, Copy)]
enum Foot {
    Waiting,
    Working,
}

/// A column of the board: a tray one step under what it is on, its name and its count over the cards.
fn tray(theme: &Theme, name: &'static str, number: &'static str, cards: Vec<Div>) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .w(px(TRAY))
        .gap(px(SM))
        .p(px(SM))
        .rounded(px(R_PANEL))
        .tone(theme, Tone::Sunken)
        .child(
            div()
                .h(px(28.0))
                .px(px(SM))
                .flex()
                .items_center()
                .justify_between()
                .child(div().text_size(px(12.0)).font_weight(FontWeight::MEDIUM).text_color(theme.text_dim).child(name))
                .child(count(theme, number)),
        )
        .children(cards)
}

fn board_needs(theme: &Theme) -> Div {
    let summary = "Split users into accounts and profiles on Postgres 17. The dry run passed; a yes starts it.";
    section(
        theme,
        "Board",
        tray(
            theme,
            "Needs you",
            "2",
            vec![
                card(theme, Product::Cursor, "Migrate users table", summary, Foot::Waiting, true),
                card(theme, Product::Codex, "Clean up CRM contacts", "Matched 1,312 likely duplicates, then the merge hit the API rate limit.", Foot::Waiting, false),
            ],
        ),
    )
}

fn board_running(theme: &Theme) -> Div {
    let summary = "Grouping 23 merged pull requests into features and fixes for the release notes.";
    // The caption of the other tray is not here: a blank line of its height keeps the two trays level.
    section(
        theme,
        "",
        tray(theme, "Working", "1", vec![card(theme, Product::Claude, "Release notes v2.4", summary, Foot::Working, false)]),
    )
}

// ---- buttons ----------------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, PartialEq)]
enum Look {
    Primary,
    Quiet,
    Ghost,
    /// The quiet one that ends or throws away something.
    Danger,
}

/// A button in a state, drawn from the fills of `design`: the library's button is this at rest, and takes the others when it is
/// pointed at, pressed, focused or cannot be used.
fn button_in(theme: &Theme, look: Look, state: State, label: &'static str, small: bool, ring: bool) -> Div {
    let fills = match look {
        Look::Primary => design::primary(theme),
        _ => design::quiet(theme),
    };
    let (fill, ink) = match (look, state) {
        (_, State::Disabled) => (if look == Look::Ghost { transparent_black() } else { design::hover(theme, Tone::Ground) }, theme.text_faint),
        (Look::Ghost, State::Rest) => (transparent_black(), theme.text),
        (Look::Ghost, State::Hover) => (design::hover(theme, Tone::Raised), theme.text),
        (Look::Ghost, _) => (design::pressed(theme, Tone::Raised), theme.text),
        (Look::Danger, State::Rest) => (fills.fill, theme.danger),
        (Look::Danger, State::Hover) => (fills.hover, theme.danger),
        (Look::Danger, _) => (fills.pressed, theme.danger),
        (_, State::Hover) => (fills.hover, fills.ink),
        (_, State::Pressed) => (fills.pressed, fills.ink),
        _ => (fills.fill, fills.ink),
    };
    div()
        .h(px(if small { 24.0 } else { 28.0 }))
        .px(px(if small { 10.0 } else { 14.0 }))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(R_CONTROL))
        .bg(fill)
        .text_color(ink)
        .text_size(px(if small { 12.0 } else { 12.5 }))
        .font_weight(FontWeight::MEDIUM)
        .when(ring, |button| button.shadow(design::focus_ring(theme)))
        .child(label)
}

/// The width of the names of the rows of the buttons, and of a column of their states.
const LABEL: f32 = 84.0;
const CELL: f32 = 76.0;

fn buttons(theme: &Theme) -> Div {
    let states: [(&str, State, bool); 5] = [
        ("rest", State::Rest, false),
        ("hover", State::Hover, false),
        ("pressed", State::Pressed, false),
        ("keyboard", State::Rest, true),
        ("cannot", State::Disabled, false),
    ];
    let kinds = [(Look::Primary, "Primary", "Approve"), (Look::Quiet, "Quiet", "Reject"), (Look::Ghost, "Ghost", "Details"), (Look::Danger, "Danger", "Delete")];
    let grid = div()
        .flex()
        .flex_col()
        .gap(px(MD))
        .child(
            div()
                .flex()
                .gap(px(XS))
                .child(div().w(px(LABEL)).flex_none())
                .children(states.iter().map(|(said, ..)| div().w(px(CELL)).flex_none().child(small(theme, *said)))),
        )
        .children(kinds.into_iter().map(|(look, name, label)| {
            div()
                .flex()
                .items_center()
                .gap(px(XS))
                .child(div().w(px(LABEL)).flex_none().child(small(theme, name)))
                .children(states.iter().map(|(_, state, ring)| div().w(px(CELL)).flex_none().child(button_in(theme, look, *state, label, false, *ring))))
        }))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(SM))
                .child(div().w(px(LABEL)).flex_none().child(small(theme, "Small")))
                .child(div().w(px(CELL)).flex_none().child(button_in(theme, Look::Primary, State::Rest, "Open", true, false)))
                .child(div().w(px(CELL)).flex_none().child(button_in(theme, Look::Quiet, State::Rest, "Cancel", true, false)))
                .child(div().w(px(CELL)).flex_none().child(button_in(theme, Look::Ghost, State::Rest, "Skip", true, false))),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(SM))
                .child(div().w(px(LABEL)).flex_none().child(small(theme, "In the app")))
                .child(named(widgets::button("gallery-lib-primary", "Primary", Kind::Primary, *theme), "gallery-lib-primary"))
                .child(named(widgets::button("gallery-lib-quiet", "Quiet", Kind::Secondary, *theme), "gallery-lib-quiet"))
                .child(named(widgets::button("gallery-lib-ghost", "Ghost", Kind::Quiet, *theme), "gallery-lib-ghost")),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(SM))
                .child(div().w(px(LABEL)).flex_none().child(small(theme, "Icon buttons")))
                .child(named(controls::icon_button("gallery-icon-rest", assets::SPLIT_RIGHT, *theme), "gallery-icon-rest"))
                .child(div().rounded(px(R_SMALL)).bg(design::hover(theme, Tone::Ground)).child(controls::icon_button("gallery-icon-hover", assets::SEARCH, *theme)))
                .child(named(controls::icon_button("gallery-icon-picked", assets::PANEL_LEFT, *theme).selected(true), "gallery-icon-picked"))
                .child(controls::icon_button("gallery-icon-off", assets::PLUS, *theme).disabled(true))
                .child(controls::small_button("gallery-icon-small", assets::CLOSE, *theme)),
        );
    section(theme, "Buttons", grid)
}

// ---- choices, switches, fields ----------------------------------------------------------------------------------------

fn choices(theme: &Theme) -> Div {
    let segmented = controls::segmented(*theme)
        .child(named(controls::segment("gallery-seg-chat", "Thread", true, *theme), "gallery-seg-chat"))
        .child(controls::segment("gallery-seg-terminal", "Terminal", false, *theme))
        .child(controls::segment("gallery-seg-split", "Split", false, *theme));
    let switches = div()
        .flex()
        .items_center()
        .gap(px(MD))
        .child(Switch::new("gallery-switch-off").checked(false))
        .child(Switch::new("gallery-switch-on").checked(true))
        .child(small(theme, "off, on"));
    let field = |state: FieldState, picture: &'static str, text: &'static str, placeholder: bool| {
        controls::field_well(theme, state)
            .w(px(220.0))
            .child(glyph(picture, crate::controls::ICON, theme.text_faint))
            .child(div().text_color(if placeholder { theme.text_faint } else { theme.text }).child(text))
            .when(state == FieldState::Focused, |well| well.child(div().w(px(1.0)).h(px(14.0)).bg(theme.text)))
    };
    let fields = div()
        .flex()
        .flex_col()
        .gap(px(SM))
        .child(field(FieldState::Rest, assets::SEARCH, "Search sessions", true))
        .child(field(FieldState::Focused, assets::SEARCH, "parser", false))
        .child(field(FieldState::Refused, assets::FOLDER, "~/projects/missing", false))
        .child(div().text_size(px(12.0)).text_color(theme.danger).child("That folder does not exist."));
    let chips = div()
        .flex()
        .items_center()
        .gap(px(SM))
        .child(named(widgets::chip("gallery-chip-all", "All", true, *theme), "gallery-chip-all"))
        .child(widgets::chip("gallery-chip-here", "This project", false, *theme))
        .child(widgets::chip("gallery-chip-week", "This week", false, *theme))
        .child(controls::chip("gallery-chip-branch", "main", *theme).icon(assets::GIT_BRANCH).chevron().on(Tone::Ground))
        .child(count(theme, "12").bg(design::hover(theme, Tone::Ground)));
    section(
        theme,
        "Choices, switches, fields",
        div()
            .flex()
            .flex_col()
            .gap(px(LG))
            .child(div().flex().items_center().gap(px(XL)).child(segmented).child(switches))
            .child(fields)
            .child(chips),
    )
}

// ---- what floats ------------------------------------------------------------------------------------------------------

/// A row of a menu: 28 high, the corners of a small thing (6 in from the menu's edge), the keys at the end.
fn menu_row(theme: &Theme, label: &'static str, look: MenuLook, hover: bool) -> Div {
    div()
        .px(px(SM))
        .rounded(px(R_SMALL))
        .when(hover, |row| row.bg(design::hover(theme, Tone::Floating)))
        .child(controls::menu_line(label, look, true, *theme))
}

fn menus(theme: &Theme) -> Div {
    let menu = div()
        .w(px(240.0))
        .flex_none()
        .flex()
        .flex_col()
        .p(px(6.0))
        .rounded(px(R_CONTROL))
        .tone(theme, Tone::Floating)
        .child(menu_row(theme, "New Thread", MenuLook { icon: Some(assets::CHAT), keys: tip_keys("new-thread", "\u{2318}N").map(Into::into), ..Default::default() }, false))
        .child(menu_row(theme, "Split right", MenuLook { icon: Some(assets::SPLIT_RIGHT), keys: tip_keys("split-right", "\u{2318}D").map(Into::into), ..Default::default() }, true))
        .child(menu_row(theme, "Rename", MenuLook { icon: Some(assets::PENCIL), keys: None, ..Default::default() }, false))
        .child(menu_row(theme, "Close tab", MenuLook { icon: Some(assets::CLOSE), keys: tip_keys("close-pane", "\u{2318}W").map(Into::into), destructive: true, ..Default::default() }, false));
    let popover = div()
        .w(px(220.0))
        .flex_none()
        .flex()
        .flex_col()
        .gap(px(SM))
        .p(px(MD))
        .rounded(px(R_CONTROL))
        .tone(theme, Tone::Floating)
        .child(div().font_weight(FontWeight::MEDIUM).child("Archive this task?"))
        .child(div().text_size(px(12.0)).text_color(theme.text_dim).child("Its worktree goes; the branch stays."))
        .child(
            div()
                .flex()
                .justify_end()
                .gap(px(SM))
                .pt(px(XS))
                .child(button_in(theme, Look::Ghost, State::Rest, "Cancel", false, false))
                .child(button_in(theme, Look::Primary, State::Rest, "Archive", false, false)),
        );
    section(theme, "Menu and popover", div().flex().items_start().gap(px(LG)).child(menu).child(popover))
}

fn tooltips(theme: &Theme) -> Div {
    let tip = |label: &'static str, key: Option<&'static str>| widgets::tip_box(*theme, label.into(), None, key.map(Into::into), false, 320.0);
    section(
        theme,
        "Tooltip",
        div()
            .flex()
            .flex_col()
            .gap(px(MD))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::LG))
                    .child(div().rounded(px(R_SMALL)).bg(design::hover(theme, Tone::Ground)).child(named(controls::icon_button("gallery-tip-icon", assets::SPLIT_RIGHT, *theme).tip("Split right", keys_or("split-right", "\u{2318}D")), "gallery-tip-icon")))
                    .child(tip("Split right", keys_or("split-right", "\u{2318}D"))),
            )
            .child(small(theme, "For an icon with no words, or a cut title. 600 ms; beside it, 12 points away.")),
    )
}

// ---- nothing to show --------------------------------------------------------------------------------------------------

fn states(theme: &Theme) -> Div {
    section(
        theme,
        "Empty and failed",
        div()
            .flex()
            .flex_col()
            .gap(px(LG))
            .child(controls::state_block(Phase::Empty, Room::Page, "No sessions yet", theme).icon(assets::CHAT).hint("Start one with a new Thread"))
            .child(
                controls::StateBlock::failed(
                    Room::Page,
                    "The session did not load",
                    controls::Why::said("connection reset by peer", "Menlo"),
                    controls::Way::retry("gallery-retry", |_, _, _| {}),
                    theme,
                ),
            ),
    )
}

// ---- the agents -------------------------------------------------------------------------------------------------------

fn products(theme: &Theme) -> Div {
    let all = [Product::Claude, Product::Codex, Product::Omp, Product::Pi, Product::Cursor, Product::OpenCode];
    let names = ["claude", "codex", "omp", "pi", "cursor", "opencode"];
    let cell = |product: Product, size: f32, said: Option<&'static str>| {
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(SM))
            .w(px(50.0))
            .child(tile(theme, product, size, Mark::None))
            .children(said.map(|name| small(theme, name).whitespace_nowrap()))
    };
    section(
        theme,
        "Agent tiles",
        div()
            .flex()
            .flex_col()
            .gap(px(MD))
            .child(div().flex().gap(px(2.0)).children(all.into_iter().zip(names).map(|(product, name)| cell(product, 36.0, Some(name)))))
            .child(div().flex().gap(px(2.0)).children(all.into_iter().map(|product| cell(product, 20.0, None)))),
    )
}

// ---- the marks of the agents ------------------------------------------------------------------------------------------

/// The sizes an agent's mark is drawn at in the window: a chip's and a row's, the tab strip's, a card's and the rail's.
const MARK_SIZES: [f32; 5] = [12.0, 14.0, 16.0, 20.0, 24.0];

/// The four ways a mark's plate can be chosen, which the sheet of marks draws side by side.
#[derive(Clone, Copy)]
enum Plate {
    /// As `widgets::painted` chooses it, for the config's `agent_icons`.
    AsDrawn,
    /// The original on the theme's quiet tile whether or not it is seen on a tinted one (`widgets::painted_quiet`).
    Quiet,
    /// The original on a plate with its own colour in it whether or not it is seen there (`widgets::painted_tinted`).
    Tinted,
    /// The raised card of the `tile` look, whatever the config's look is (`widgets::painted` for `AgentIcons::Tile`; build147).
    Raised,
}

/// Every agent that has a card, a row each, with its mark at each of those sizes three times, once for each way to plate it. One
/// picture says what every agent's mark looks like in this theme and what the other plates would be, and the next change of a colour
/// is seen here before it is seen in the tabs.
fn marks(theme: &Theme) -> Div {
    let cell = |spec: &crate::vendors::VendorSpec, size: f32, plate: Plate| {
        let radius = widgets::tile_corner(size);
        let tint = Tint::from(crate::mark::auto_rgb(spec.key));
        let ink = crate::mark::ink_of(&Face::Logo(spec.logo), tint);
        match plate {
            Plate::AsDrawn => widgets::brand_tile(size, radius, tint, Face::Logo(spec.logo), None, *theme),
            Plate::Quiet => widgets::tile_painted(size, radius, widgets::painted_quiet(ink, *theme), Face::Logo(spec.logo), None),
            Plate::Tinted => widgets::tile_painted(size, radius, widgets::painted_tinted(ink, *theme), Face::Logo(spec.logo), None),
            Plate::Raised => widgets::tile_painted(size, radius, widgets::painted(crate::config::AgentIcons::Tile, ink, *theme), Face::Logo(spec.logo), None),
        }
    };
    let sizes = |spec: &crate::vendors::VendorSpec, plate: Plate| {
        div().flex().items_center().gap(px(LG)).children(MARK_SIZES.map(|size| cell(spec, size, plate)))
    };
    let row = |spec: &crate::vendors::VendorSpec| {
        div()
            .flex()
            .items_center()
            .gap(px(XL))
            .child(small(theme, spec.chip_label).w(px(70.0)))
            .child(sizes(spec, Plate::AsDrawn))
            .child(sizes(spec, Plate::Quiet))
            .child(sizes(spec, Plate::Tinted))
            .child(sizes(spec, Plate::Raised))
    };
    section(
        theme,
        "Marks of the agents at 12, 14, 16, 20 and 24: as drawn, on the quiet tile, on a tile with the original's colour in it, on the raised card",
        div().flex().flex_col().gap(px(SM)).children(crate::vendors::all().iter().map(|vendor| row(vendor.spec()))),
    )
}
