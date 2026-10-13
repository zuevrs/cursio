//! The frame's one design system: the title bar, its tabs and buttons, the palette, the settings and the menus are all
//! made of what is here, so that a control is the same thing wherever it is.
//!
//! The scale. Spacing is 4, 8, 12, 16 and 24 points (`XS` to `XL`), and nothing in the frame is spaced by another number;
//! the one exception is `HAIR`, the 2 points a raised choice is inset in its track. Corners are 6 for what is clicked or
//! typed in (`RADIUS`), 10 for a card, a menu or a row that is lit in a list (`RADIUS_CARD`), 12 for the sheet that comes
//! down over the window (`RADIUS_SHEET`, the palette's, as Rex has it), 14 for the biggest thing there is (`RADIUS_BIG`,
//! the settings card, which `widgets::card` draws), and full for a pill. A key cap is a control scaled to its height (`RADIUS_CAP`). An icon button is
//! 24 points with its picture 14; a control in a form is 28; a row of a list is 32 and a row of a menu 28.
//!
//! The states. One fill for what is pointed at (`hover_fill`), one for what is pressed (`pressed_fill`, the same colour
//! twice as strong), one for what is picked or open (`active_fill`), one ring for where the keyboard is (`focus_ring`) and
//! one look for what cannot be used (`DISABLED`). All of them are made of the colours `Theme` has.
//!
//! Where motion is wanted (`widgets::moves`) the fill of what is pointed at fades in and out over `FADE_HOVER` (`lit`), and
//! a sheet or a menu fades in over `FADE_SHEET` and moves `RISE_SHEET` points (none: it does not move, `arrive`). Where it is not, the fill is the
//! plain hover style of the element, and nothing here asks for a frame of its own.

use crate::theme::Theme;
use crate::widgets::{self, MenuDismiss};
use crate::workspace::{glyph, soft_shadow};
use gpui_kit::component::menu::PopupMenu;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    Animation, AnimationExt as _, AnyElement, App, BoxShadow, Div, ElementId, Entity, FontWeight, Hsla, InteractiveElement,
    Interactivity, IntoElement, MouseButton, ParentElement, RenderOnce, SharedString, Stateful, StatefulInteractiveElement,
    StyleRefinement, Styled, Window, anchored, div, point, px,
};
use std::sync::Arc;
use std::time::{Duration, Instant};

// ---- the scale --------------------------------------------------------------------------------------------------------

/// The spacing, from the tightest to the widest. Gaps, paddings and margins of the frame are these.
pub const XS: f32 = 4.0;
pub const SM: f32 = 8.0;
pub const MD: f32 = 12.0;
pub const LG: f32 = 16.0;
pub const XL: f32 = 24.0;
/// All of them, to check a number against.
/// How far a raised choice is inset in the track it is raised in.
pub const HAIR: f32 = 2.0;

/// The corners of what is clicked or typed in: an icon button, a chip, a tab, a field, a choice.
pub const RADIUS: f32 = 6.0;
/// The corners of a choice inside its track: the track's, less what it is inset by, so that the two are concentric.
pub const RADIUS_INNER: f32 = RADIUS - HAIR;
/// The corners of a key cap.
pub const RADIUS_CAP: f32 = 4.0;
/// The corners of a card, a menu, a popover, and of a row that is lit in a list.
pub const RADIUS_CARD: f32 = 10.0;
/// The corners of the sheet that comes down over the window: the palette.
pub const RADIUS_SHEET: f32 = 12.0;
/// The corners of the biggest thing: the settings card.
pub const RADIUS_BIG: f32 = 14.0;

/// How big an icon button is, and its picture.
pub const ICON_BUTTON: f32 = 24.0;
pub const ICON: f32 = 14.0;
/// The small one, for a button that sits inside something else (the close of a tab, the clear of a field), and its picture.
pub const ICON_BUTTON_SMALL: f32 = 16.0;
pub const ICON_SMALL: f32 = 10.0;
/// How tall a control in a form is: a choice of a few, a stepper, a button, a field.
pub const CONTROL: f32 = 28.0;
/// How tall a row of the palette is, and a row of a menu. The palette's is the lower of what a 24 point tile and a
/// line of words fit in with a point of air above and below: the rows are a list to run the eye down, not buttons.
pub const ROW: f32 = 30.0;
pub const MENU_ROW: f32 = 28.0;
/// How tall a key cap is.
pub const CAP: f32 = 18.0;

/// How long the fill of what is pointed at takes to come and to go.
pub const FADE_HOVER: Duration = Duration::from_millis(100);
/// How long a sheet or a menu takes to come up, and how far below its place it starts: it only fades, it does not move
/// (a sheet that slides is seen as it goes, a fade is not).
pub const FADE_SHEET: Duration = Duration::from_millis(120);
pub const RISE_SHEET: f32 = 0.0;

/// How clear what cannot be used is.
pub const DISABLED: f32 = 0.45;

// ---- the states -------------------------------------------------------------------------------------------------------

/// What an element is doing, as far as its fill goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Rest,
    /// The pointer is on it.
    Hover,
    /// The button is down on it.
    Pressed,
    /// It is the one that is picked, or what it opens is open.
    Active,
    Disabled,
}

/// The fill of what is pointed at.
pub fn hover_fill(theme: &Theme) -> Hsla {
    theme.pill_hover
}

/// The fill of what is pressed: the hover fill, twice as strong.
pub fn pressed_fill(theme: &Theme) -> Hsla {
    let hover = hover_fill(theme);
    Hsla { a: (hover.a * 2.0).min(1.0), ..hover }
}

/// The fill of what is picked.
pub fn active_fill(theme: &Theme) -> Hsla {
    theme.pill_active
}

/// What an element is filled with in a state: nothing at rest and when it cannot be used.
pub fn fill(state: State, theme: &Theme) -> Hsla {
    match state {
        State::Rest | State::Disabled => gpui_kit::transparent_black(),
        State::Hover => hover_fill(theme),
        State::Pressed => pressed_fill(theme),
        State::Active => active_fill(theme),
    }
}

/// What is drawn on an element (its picture, its words) in a state.
pub fn ink(state: State, theme: &Theme) -> Hsla {
    match state {
        State::Rest => theme.text_dim,
        State::Hover | State::Pressed | State::Active => theme.text,
        State::Disabled => theme.text_faint,
    }
}

/// The ring that says where the keyboard is: the accent, not quite whole.
pub fn ring(theme: &Theme) -> Hsla {
    theme.accent.opacity(0.55)
}

/// The ring as a shadow, which takes no room: two points round the element.
pub fn focus_ring(theme: &Theme) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color: ring(theme),
        offset: point(px(0.0), px(0.0)),
        blur_radius: px(0.0),
        spread_radius: px(2.0),
        inset: false,
    }]
}

// ---- the fade of what is pointed at ------------------------------------------------------------------------------------

/// Whether the pointer is on an element, and since when: what the fade of its fill is drawn from.
#[derive(Default)]
struct Hover {
    on: bool,
    /// How many times it changed, to tell one fade from the one before.
    serial: u64,
    since: Option<Instant>,
}

impl Hover {
    /// Takes what the pointer does. Whether it was news.
    fn set(&mut self, on: bool) -> bool {
        if self.on == on {
            return false;
        }
        self.on = on;
        self.serial += 1;
        self.since = Some(Instant::now());
        true
    }

    /// Whether the fade that began at the last change is still going.
    fn fading(&self) -> bool {
        self.since.is_some_and(|since| since.elapsed() < FADE_HOVER)
    }
}

/// How clear the fill is when `done` of its fade is done: it comes (`on`) or it goes.
pub fn fade_opacity(on: bool, done: f32) -> f32 {
    let done = done.clamp(0.0, 1.0);
    if on { done } else { 1.0 - done }
}

/// `el` with the fill of what is pointed at, and the fill of what is pressed. Where motion is wanted the first fades; an element
/// that is `still` (picked, or not to be used) takes neither. `key` is what tells its fade from every other.
pub fn lit(el: Stateful<Div>, key: ElementId, still: bool, radius: f32, theme: &Theme, window: &mut Window, cx: &mut App) -> Stateful<Div> {
    if still {
        return el;
    }
    let (hovered, pressed) = (fill(State::Hover, theme), fill(State::Pressed, theme));
    if !widgets::moves() {
        return el.hover(move |style| style.bg(hovered)).active(move |style| style.bg(pressed));
    }
    let hover = window.use_keyed_state(ElementId::NamedChild(Arc::new(key.clone()), "lit".into()), cx, |_, _| Hover::default());
    let (on, serial, fading) = {
        let hover = hover.read(cx);
        (hover.on, hover.serial, hover.fading())
    };
    let wash = div().absolute().top_0().left_0().size_full().rounded(px(radius)).bg(hovered);
    let el = el.active(move |style| style.bg(pressed)).on_hover(move |now, _, cx| {
        hover.update(cx, |hover, cx| {
            if hover.set(*now) {
                cx.notify();
            }
        });
    });
    if fading {
        let id = ElementId::NamedInteger(SharedString::from(format!("{key}-lit")), serial);
        el.child(wash.with_animation(id, Animation::new(FADE_HOVER), move |wash, done| wash.opacity(fade_opacity(on, done))))
    } else if on {
        el.child(wash)
    } else {
        el
    }
}

// ---- the icon button ---------------------------------------------------------------------------------------------------

/// A button with a picture on it: 24 points, the picture 14, a fill when it is pointed at, a stronger one when it is pressed
/// and the picked look while what it opens is open. It is not reached with the Tab key: Tab belongs to the terminal. What it
/// does is for the caller to add (`on_click`), and so is what it says when it is rested on (`tooltip`).
#[derive(IntoElement)]
pub struct IconButton {
    el: Stateful<Div>,
    id: ElementId,
    icon: &'static str,
    theme: Theme,
    selected: bool,
    disabled: bool,
    size: f32,
    radius: f32,
}

/// An icon button with this picture (a path of the assets).
pub fn icon_button(id: impl Into<ElementId>, icon: &'static str, theme: Theme) -> IconButton {
    let id = id.into();
    let el = div()
        .id(id.clone())
        .size(px(ICON_BUTTON))
        .flex_none()
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS))
        .cursor_pointer();
    IconButton { el, id, icon, theme, selected: false, disabled: false, size: ICON, radius: RADIUS }
}

/// The small icon button: 16 points, the picture 10, the corners of a key cap. For what sits inside something else.
pub fn small_button(id: impl Into<ElementId>, icon: &'static str, theme: Theme) -> IconButton {
    let mut button = icon_button(id, icon, theme).icon_size(ICON_SMALL);
    button.radius = RADIUS_CAP;
    button.el = button.el.size(px(ICON_BUTTON_SMALL)).rounded(px(RADIUS_CAP));
    button
}

impl IconButton {
    /// Whether what it opens is open: it stays lit, as when it is picked.
    pub fn selected(mut self, open: bool) -> Self {
        self.selected = open;
        self
    }

    /// Whether it cannot be used now.
    pub fn disabled(mut self, off: bool) -> Self {
        self.disabled = off;
        self
    }

    /// A picture of another size than the usual 14 (a button that is not of the bar's size).
    pub fn icon_size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }
}

impl Styled for IconButton {
    fn style(&mut self) -> &mut StyleRefinement {
        self.el.style()
    }
}

impl InteractiveElement for IconButton {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.el.interactivity()
    }
}

impl StatefulInteractiveElement for IconButton {}

impl ParentElement for IconButton {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.el.extend(elements)
    }
}

impl RenderOnce for IconButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = self.theme;
        let state = if self.disabled {
            State::Disabled
        } else if self.selected {
            State::Active
        } else {
            State::Rest
        };
        let colour = ink(state, &theme);
        let el = lit(self.el, self.id, self.selected || self.disabled, self.radius, &theme, window, cx);
        el.when(self.selected, |el| el.bg(fill(State::Active, &theme)).border_1().border_color(theme.pill_active_border))
            .when(self.disabled, |el| el.opacity(DISABLED))
            .child(glyph(self.icon, self.size, colour))
    }
}

/// A hairline, as tall as an icon, between groups of a row.
pub fn separator(theme: &Theme) -> Div {
    div().w(px(1.0)).h(px(LG)).flex_none().bg(theme.card_border)
}

// ---- the chip ----------------------------------------------------------------------------------------------------------

/// A small control with words on it: a picture before them when it has one, a chevron after them when it opens a list, and the
/// same states as an icon button. It is 24 points tall, as a tab is, and so stands in a row with them.
#[derive(IntoElement)]
pub struct Chip {
    el: Stateful<Div>,
    id: ElementId,
    theme: Theme,
    label: SharedString,
    icon: Option<&'static str>,
    chevron: bool,
    selected: bool,
    bright: bool,
    tint: Option<Hsla>,
    after: Vec<AnyElement>,
}

/// A chip with these words on it.
pub fn chip(id: impl Into<ElementId>, label: impl Into<SharedString>, theme: Theme) -> Chip {
    let id = id.into();
    let el = div()
        .id(id.clone())
        .h(px(crate::tabs::HEIGHT))
        .px(px(SM))
        .flex_none()
        .relative()
        .flex()
        .items_center()
        .gap(px(XS))
        .rounded(px(RADIUS))
        .cursor_pointer();
    Chip {
        el,
        id,
        theme,
        label: label.into(),
        icon: None,
        chevron: false,
        selected: false,
        bright: false,
        tint: None,
        after: Vec::new(),
    }
}

impl Chip {
    /// A picture before the words.
    pub fn icon(mut self, path: &'static str) -> Self {
        self.icon = Some(path);
        self
    }

    /// A chevron after them: it opens a list.
    pub fn chevron(mut self) -> Self {
        self.chevron = true;
        self
    }

    /// Whether what it opens is open.
    pub fn selected(mut self, open: bool) -> Self {
        self.selected = open;
        self
    }

    /// The words in the text's own colour and not the quieter one: what the chip says matters (a project that is known).
    pub fn bright(mut self, bright: bool) -> Self {
        self.bright = bright;
        self
    }

    /// A colour for the picture and the words (a project's).
    pub fn tint(mut self, colour: Hsla) -> Self {
        self.tint = Some(colour);
        self
    }
}

impl Styled for Chip {
    fn style(&mut self) -> &mut StyleRefinement {
        self.el.style()
    }
}

impl InteractiveElement for Chip {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.el.interactivity()
    }
}

impl StatefulInteractiveElement for Chip {}

impl ParentElement for Chip {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.after.extend(elements)
    }
}

impl RenderOnce for Chip {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = self.theme;
        let state = if self.selected { State::Active } else { State::Rest };
        let colour = self.tint.unwrap_or_else(|| ink(state, &theme));
        let words = self.tint.unwrap_or(if self.selected || self.bright { theme.text } else { theme.text_dim });
        let el = lit(self.el, self.id, self.selected, RADIUS, &theme, window, cx);
        el.when(self.selected, |el| el.bg(fill(State::Active, &theme)).border_1().border_color(theme.pill_active_border))
            .children(self.icon.map(|icon| glyph(icon, ICON, colour)))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(px(12.5))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(words)
                    .child(self.label),
            )
            .children(self.after)
            .when(self.chevron, |el| el.child(glyph(crate::assets::CHEVRON_DOWN, 10.0, theme.text_faint)))
    }
}

// ---- the choice of a few -----------------------------------------------------------------------------------------------

/// The track that holds a row of choices (see `segment`): 28 points tall with its choices, in the chip's fill.
pub fn segmented(theme: Theme) -> Div {
    div().flex_none().flex().items_center().gap(px(HAIR)).p(px(HAIR)).rounded(px(RADIUS)).bg(theme.chip)
}

/// One choice in the row: the one that is chosen is raised. What a click does is for the caller to add.
pub fn segment(id: impl Into<ElementId>, label: impl Into<SharedString>, active: bool, theme: Theme) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(ICON_BUTTON))
        .px(px(MD))
        .flex()
        .items_center()
        .rounded(px(RADIUS_INNER))
        .cursor_pointer()
        .text_size(px(12.5))
        .font_weight(FontWeight::MEDIUM)
        .border_1()
        .when(active, |segment| {
            segment
                .bg(fill(State::Active, &theme))
                .border_color(theme.pill_active_border)
                .text_color(ink(State::Active, &theme))
                .shadow(soft_shadow(theme.card_shadow, 4.0))
        })
        .when(!active, |segment| {
            segment
                .border_color(gpui_kit::transparent_black())
                .text_color(ink(State::Rest, &theme))
                .hover(move |style| style.bg(hover_fill(&theme)))
                .active(move |style| style.bg(pressed_fill(&theme)))
        })
        .child(label.into())
}

// ---- keys --------------------------------------------------------------------------------------------------------------

/// What a shortcut is made of, cap by cap: each modifier (`⌃ ⌥ ⇧ ⌘`) is a cap, and what is left is the key, one cap, whether it
/// is a letter, a symbol or a name (`Esc`, `F12`). Nothing is nothing.
pub fn key_caps(keys: &str) -> Vec<String> {
    let mut caps = Vec::new();
    let mut rest = String::new();
    for ch in keys.chars() {
        if matches!(ch, '\u{2303}' | '\u{2325}' | '\u{21e7}' | '\u{2318}') {
            if !rest.is_empty() {
                caps.push(std::mem::take(&mut rest));
            }
            caps.push(ch.to_string());
        } else if !ch.is_whitespace() {
            rest.push(ch);
        }
    }
    if !rest.is_empty() {
        caps.push(rest);
    }
    caps
}

/// A key cap: what one key is written as, in a small chip.
pub fn key_cap(text: impl Into<SharedString>, theme: &Theme) -> Div {
    key_cap_over(text, theme.text_dim, theme.chip)
}

/// A key cap in the colours it is given, for where it stands on a fill of its own (the chosen row of the palette).
pub fn key_cap_over(text: impl Into<SharedString>, ink: Hsla, fill: Hsla) -> Div {
    div()
        .h(px(CAP))
        .min_w(px(CAP))
        .px(px(XS))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(RADIUS_CAP))
        .bg(fill)
        .text_size(px(11.0))
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .child(text.into())
}

/// The keys of a shortcut as key caps, side by side.
pub fn keys(shortcut: &str, theme: &Theme) -> Div {
    keys_over(shortcut, theme.text_dim, theme.chip)
}

/// The keys of a shortcut as key caps in the colours they are given.
pub fn keys_over(shortcut: &str, ink: Hsla, fill: Hsla) -> Div {
    div().flex_none().flex().items_center().gap(px(2.0)).children(key_caps(shortcut).into_iter().map(|cap| key_cap_over(cap, ink, fill)))
}

// ---- the menu ----------------------------------------------------------------------------------------------------------

/// What a row of a menu has besides its words.
#[derive(Clone, Default)]
pub struct MenuLook {
    /// A picture before the words (a path of the assets).
    pub icon: Option<&'static str>,
    /// The keys that do the same, at the end of the row.
    pub keys: Option<SharedString>,
    /// It ends or throws away something: the red of the theme.
    pub destructive: bool,
}

/// What a line of a menu of the library holds: a picture when there is one, the words, and the keys as key caps at the end.
/// The menu lights the line when it is pointed at or reached by the keys, and takes the click.
pub fn menu_line(label: impl Into<SharedString>, look: MenuLook, enabled: bool, theme: Theme) -> Div {
    let words = if !enabled {
        theme.text_faint
    } else if look.destructive {
        theme.danger
    } else {
        theme.text
    };
    div()
        .w_full()
        .h(px(MENU_ROW))
        .flex()
        .items_center()
        .gap(px(SM))
        .text_size(px(12.5))
        .text_color(words)
        .children(look.icon.map(|icon| glyph(icon, ICON, if look.destructive && enabled { theme.danger } else { theme.text_dim })))
        .child(div().flex_1().min_w_0().truncate().child(label.into()))
        .children(look.keys.map(|shortcut| keys(&shortcut, &theme)))
}

/// How far into its way a sheet or a menu is, and how far below its place, when `done` of its arrival is done.
pub fn rising(done: f32) -> (f32, f32) {
    let way = widgets::settle(done);
    (way, (1.0 - way) * RISE_SHEET)
}

/// What comes up over the window (the palette, a menu) arrives: it fades in, in a moment, in its place. `id` tells it
/// from the other things that arrive. Where motion is not wanted it is the card as it is.
pub fn arrive(card: Div, id: &'static str) -> AnyElement {
    if !widgets::moves() {
        return card.into_any_element();
    }
    card.with_animation(id, Animation::new(FADE_SHEET), |card, done| {
        let (clear, below) = rising(done);
        card.opacity(clear).mt(px(below))
    })
    .into_any_element()
}

/// A menu of the library where it was asked for, over the whole window: what is behind it takes no clicks, and a click on the
/// layer is a click "anywhere else" (`away`). It floats as a card does (10 points of corner, a soft shadow), arrives as a sheet
/// does, and is kept inside the window.
pub fn popup_layer(id: &'static str, menu: &Entity<PopupMenu>, at: (f32, f32), away: MenuDismiss) -> AnyElement {
    let (away_left, away_right) = (away.clone(), away);
    div()
        .id(id)
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .occlude()
        .on_mouse_down(MouseButton::Left, move |_, window, cx| away_left(window, cx))
        .on_mouse_down(MouseButton::Right, move |_, window, cx| away_right(window, cx))
        .child(arrive(
            div().child(
                anchored().position(point(px(at.0), px(at.1))).snap_to_window_with_margin(px(SM)).child(
                    // The library draws its menu flat (see `theme::apply_component_theme`): this one floats like the rest.
                    div().rounded(px(RADIUS_CARD)).shadow(soft_shadow(gpui_kit::black().opacity(0.2), 24.0)).child(menu.clone()),
                ),
            ),
            id,
        ))
        .into_any_element()
}

/// Has the component library draw to the scale: its controls take the corners of a control and its menus and cards those of a
/// card. Called after the library's colours are painted (`theme::apply_component_theme`), which sets its own corners.
pub fn tune(cx: &mut App) {
    gpui_kit::component::Theme::update(cx, |theme| {
        theme.radius = px(RADIUS);
        theme.radius_lg = px(RADIUS_CARD);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Appearance, Theme, schemes};

    fn themes() -> Vec<Theme> {
        schemes::all().iter().map(Theme::from_scheme).collect()
    }

    #[test]
    fn the_spacing_is_a_scale_of_fours_that_only_goes_up() {
        const SCALE: [f32; 5] = [XS, SM, MD, LG, XL];
        assert_eq!(SCALE, [4.0, 8.0, 12.0, 16.0, 24.0]);
        assert!(SCALE.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(SCALE.iter().all(|step| step % 4.0 == 0.0));
        // The one thing that is not on it is the inset of a raised choice.
        assert!(!SCALE.contains(&HAIR));
    }

    #[test]
    fn the_corners_grow_with_the_thing_they_are_on() {
        assert_eq!((RADIUS, RADIUS_CARD, RADIUS_BIG), (6.0, 10.0, 14.0));
        assert_eq!(RADIUS_BIG, widgets::CARD_RADIUS, "the biggest corner is the one the cards of the window have");
        const { assert!(RADIUS_CAP < RADIUS && RADIUS < RADIUS_CARD && RADIUS_CARD < RADIUS_SHEET && RADIUS_SHEET <= RADIUS_BIG) };
        // A choice in its track is concentric with it.
        assert_eq!(RADIUS_INNER + HAIR, RADIUS);
    }

    #[test]
    fn a_button_is_24_points_with_a_picture_of_14_that_sits_on_the_grid() {
        assert_eq!((ICON_BUTTON, ICON), (24.0, 14.0));
        assert_eq!((ICON_BUTTON - ICON) / 2.0, 5.0);
        // The small one sits on the grid too, and is smaller than the one it is inside of.
        assert_eq!((ICON_BUTTON_SMALL, ICON_SMALL), (16.0, 10.0));
        assert_eq!((ICON_BUTTON_SMALL - ICON_SMALL) / 2.0, 3.0);
        const { assert!(ICON_BUTTON_SMALL < ICON_BUTTON) };
        // The title bar's row is as tall as a tab (and so as a button), and a form's control is a button and its track.
        assert_eq!(crate::tabs::HEIGHT, ICON_BUTTON);
        assert_eq!(ICON_BUTTON + 2.0 * HAIR, CONTROL);
        const { assert!(MENU_ROW < ROW && CAP < ICON_BUTTON) };
    }

    #[test]
    fn what_is_pointed_at_is_lit_less_than_what_is_pressed_and_what_is_picked_stands_apart() {
        for theme in themes() {
            let (rest, hover, pressed, active) =
                (fill(State::Rest, &theme), fill(State::Hover, &theme), fill(State::Pressed, &theme), fill(State::Active, &theme));
            assert_eq!(rest.a, 0.0, "{}: nothing at rest", theme.scheme);
            assert_eq!(fill(State::Disabled, &theme).a, 0.0, "{}: nothing when it cannot be used", theme.scheme);
            assert_eq!(hover, theme.pill_hover, "{}: the one hover fill", theme.scheme);
            assert_eq!(active, theme.pill_active, "{}: the picked fill", theme.scheme);
            assert!(pressed.a > hover.a && hover.a > 0.04, "{}: {} then {}", theme.scheme, hover.a, pressed.a);
            // The same colour, only more of it.
            assert_eq!((pressed.h, pressed.s, pressed.l), (hover.h, hover.s, hover.l), "{}", theme.scheme);
        }
    }

    #[test]
    fn a_pressed_fill_never_goes_past_whole() {
        let mut theme = Theme::from_scheme(schemes::default_for(Appearance::Dark));
        theme.pill_hover = gpui_kit::white().opacity(0.8);
        assert_eq!(pressed_fill(&theme).a, 1.0);
    }

    #[test]
    fn what_is_drawn_is_brighter_as_the_element_wakes_and_dimmer_when_it_cannot_be_used() {
        for theme in themes() {
            assert_eq!(ink(State::Rest, &theme), theme.text_dim);
            assert_eq!(ink(State::Active, &theme), theme.text);
            assert_eq!(ink(State::Hover, &theme), ink(State::Pressed, &theme));
            assert_eq!(ink(State::Disabled, &theme), theme.text_faint);
        }
        // Dimmed enough to see, and not so much that it cannot be read.
        const { assert!(DISABLED < 1.0 && DISABLED > 0.3) };
    }

    #[test]
    fn the_ring_is_the_accent_and_takes_no_room() {
        for theme in themes() {
            let shadow = focus_ring(&theme);
            assert_eq!(shadow.len(), 1);
            let ring_shadow = &shadow[0];
            assert!(!ring_shadow.inset && ring_shadow.blur_radius == px(0.0) && ring_shadow.spread_radius == px(2.0));
            assert_eq!((ring_shadow.color.h, ring_shadow.color.s, ring_shadow.color.l), (theme.accent.h, theme.accent.s, theme.accent.l));
            assert!(ring_shadow.color.a > 0.3 && ring_shadow.color.a < 1.0);
        }
    }

    #[test]
    fn a_fill_fades_in_when_the_pointer_comes_and_out_when_it_goes() {
        assert_eq!((fade_opacity(true, 0.0), fade_opacity(true, 1.0)), (0.0, 1.0));
        assert_eq!((fade_opacity(false, 0.0), fade_opacity(false, 1.0)), (1.0, 0.0));
        // Past its time it is at an end; and in and out are one way, seen from the two ends.
        assert_eq!((fade_opacity(true, 9.0), fade_opacity(false, 9.0)), (1.0, 0.0));
        for step in 0..=10 {
            let done = step as f32 / 10.0;
            assert!((fade_opacity(true, done) + fade_opacity(false, done) - 1.0).abs() < 1e-6);
        }
        assert_eq!(FADE_HOVER, Duration::from_millis(100));
        assert_eq!(FADE_SHEET, Duration::from_millis(120));
    }

    #[test]
    fn a_hover_that_does_not_change_is_not_news_and_does_not_start_a_fade() {
        let mut hover = Hover::default();
        assert!(!hover.set(false) && !hover.fading());
        assert!(hover.set(true) && hover.fading() && hover.serial == 1);
        assert!(!hover.set(true) && hover.serial == 1);
        assert!(hover.set(false) && hover.serial == 2);
    }

    #[test]
    fn a_sheet_fades_in_without_moving_and_ends_in_its_place() {
        assert_eq!(RISE_SHEET, 0.0);
        assert_eq!(rising(0.0), (0.0, 0.0));
        assert_eq!(rising(1.0), (1.0, 0.0));
        let mut last = 0.0;
        for step in 0..=20 {
            let (way, below) = rising(step as f32 / 20.0);
            assert!(way >= last && (way * RISE_SHEET + below - RISE_SHEET).abs() < 1e-4);
            last = way;
        }
    }

    #[test]
    fn a_shortcut_is_a_cap_for_each_modifier_and_one_for_the_key() {
        assert_eq!(key_caps("\u{2318}T"), ["\u{2318}", "T"]);
        assert_eq!(key_caps("\u{21e7}\u{2318}D"), ["\u{21e7}", "\u{2318}", "D"]);
        assert_eq!(key_caps("\u{2303}\u{2325}\u{21e7}\u{2318}K"), ["\u{2303}", "\u{2325}", "\u{21e7}", "\u{2318}", "K"]);
        // A key that is a name stays one cap, and so does a symbol.
        assert_eq!(key_caps("\u{2318}Esc"), ["\u{2318}", "Esc"]);
        assert_eq!(key_caps("\u{2318}F12"), ["\u{2318}", "F12"]);
        assert_eq!(key_caps("\u{21e7}\u{2318}\\"), ["\u{21e7}", "\u{2318}", "\\"]);
        assert_eq!(key_caps("\u{2318}\u{2212}"), ["\u{2318}", "\u{2212}"]);
        // A key alone, spaces, and nothing.
        assert_eq!(key_caps("\u{21b5}"), ["\u{21b5}"]);
        assert_eq!(key_caps("\u{2318} T"), ["\u{2318}", "T"]);
        assert!(key_caps("").is_empty() && key_caps("  ").is_empty());
        // Only modifiers: each is a cap.
        assert_eq!(key_caps("\u{2318}\u{21e7}"), ["\u{2318}", "\u{21e7}"]);
    }

    #[test]
    fn every_shortcut_the_palette_knows_splits_into_caps_that_say_it_whole() {
        for command in crate::palette::Command::ALL {
            let Some(shortcut) = command.shortcut() else { continue };
            let caps = key_caps(shortcut);
            assert!(!caps.is_empty(), "{command:?}");
            assert_eq!(caps.concat(), shortcut, "{command:?}");
        }
    }
}
