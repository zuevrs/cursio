//! The ONE fixed row above the levels of the first menu: Fast mode, how freely the agent acts in words, and the door to the agent's settings, side by side between two
//! hairlines, as the agreed prototype of the model menu has them. The list of models over it scrolls and a search narrows it; the row stays where it is and is whole in
//! both, and the words of the access are never cut: where the three buttons do not fit on one line the access stands on a line of its own under the other two, with its
//! picture and its chevron at either end of it.
//!
//! What the row is made of and how tall it is are data (`parts_of`, `lay`, `fixed_height`), counted high as every plan of this menu is, so that the plan of the menu
//! (`newroom::menus::first_plan`) and the menu that is drawn come to the same lines; `ModelMenu::render` draws what `lay` says and nothing else.

use super::*;
use crate::chat_ui::newroom::menus::cells;
use gpui_kit::Stateful;

/// Which button of the row a row below the second hairline is. The order is the order of the row, from the left, and of the arrows that walk it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::chat_ui) enum Foot {
    /// A switch, with the agent's own name for Fast mode before it.
    Fast,
    /// How freely the agent acts: a shield, the level in words, and a chevron that says a list opens.
    Access,
    /// The door to the agent's settings: the settings picture alone.
    Gear,
}

/// How a letter of the words of a button is counted wide, in the size of the words of a row: a little over the average of the faces the window has, so that a line is never said to
/// hold what it cannot.
const LETTER: f32 = 0.56;
/// What a button keeps free of its words at each side, and the gap between two buttons (the prototype's `gap: 4`).
const SIDE: f32 = 8.0;
const GAP: f32 = 4.0;
/// What the panel keeps round its rows, at both sides: its padding (4) and its edge (1) at each.
const AROUND: f32 = 10.0;
/// What the access button is made of besides its words: the room at each side, the shield, the chevron and the gap that each has to the words.
const ACCESS_CHROME: f32 = 2.0 * SIDE + crate::controls::ICON + crate::controls::ICON_SMALL + 2.0 * GAP;
/// How far apart the two lines of the row stand where the access has one of its own (the first menu's own gap between rows).
const BETWEEN: f32 = 2.0;

/// What the row has to say, from the rows below the second hairline: the name of Fast mode, the words of the access and whether the door is there.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::chat_ui) struct Parts<'a> {
    pub fast: Option<&'a str>,
    pub access: Option<&'a str>,
    pub gear: bool,
}

/// How many of `extras` are ordinary rows: the ones that stand above the fixed row, one line each.
pub(in crate::chat_ui) fn ordinary(extras: &[Extra]) -> usize {
    extras.iter().filter(|extra| extra.foot.is_none()).count()
}

/// The three buttons of the row that `extras` have.
pub(in crate::chat_ui) fn parts_of(extras: &[Extra]) -> Parts<'_> {
    let find = |part: Foot| extras.iter().find(|extra| extra.foot == Some(part));
    Parts {
        fast: find(Foot::Fast).map(|extra| extra.words.label.as_str()),
        access: find(Foot::Access).map(|extra| extra.words.value.as_str()),
        gear: find(Foot::Gear).is_some(),
    }
}

/// What the rows below the second hairline of a menu that stays open say once the Thread says them otherwise: `fresh` where they are the very rows that `held` are (the same places, each the same
/// button or row by the name that a script knows it by) and one of them has other words, else none. The menu is made once, and a level of the access that was chosen with Shift held, or a mode that the
/// agent moved itself, leaves it open over words and a list that were true when it was made: the list would check the old level and the plan would give back the wrong mode. Rows that are other
/// than the menu was made for (one came or went) are left to the next menu, as the parts above them are shut for and made again (`ModelMenu::read_values`).
fn brought_up(held: &Rc<Vec<Extra>>, fresh: &Rc<Vec<Extra>>) -> Option<Rc<Vec<Extra>>> {
    let same_places = held.len() == fresh.len() && held.iter().zip(fresh.iter()).all(|(was, now)| was.words.key == now.words.key && was.foot == now.foot);
    let said_otherwise = held.iter().zip(fresh.iter()).any(|(was, now)| was.words != now.words);
    (same_places && said_otherwise).then(|| fresh.clone())
}

/// How the buttons stand in a panel `panel` wide.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct Lay {
    /// The access has a line of its own under Fast mode and the door (the three do not fit on one line).
    pub apart: bool,
    /// How many lines the words of the access are counted to come to where they are given the room that there is; one where they fit.
    pub words: usize,
}

/// How wide `words` are counted to be at the size of the words of a row, high.
fn wide(words: &str) -> f32 {
    words.chars().map(cells).sum::<f32>() * MENU_WORDS * LETTER
}

/// How wide the button of Fast mode is counted: its name, a gap and the switch.
fn fast_wide(name: &str) -> f32 {
    2.0 * SIDE + wide(name) + S2 + SWITCH_W
}

/// How many lines `words` come to in `room` points, counted high; one where there is no room to speak of (a button is a line tall at the least).
fn lines_in(words: &str, room: f32) -> usize {
    if room < MENU_WORDS * LETTER {
        return words.chars().count().max(1);
    }
    ((wide(words) / room).ceil() as usize).max(1)
}

/// How the buttons of `parts` stand in a panel `panel` wide. Fast mode and the door keep their line; the access is the one that is moved, so that its words are never the thing that gives.
pub(in crate::chat_ui) fn lay(parts: &Parts<'_>, panel: f32) -> Lay {
    let inner = panel - AROUND;
    let gear = if parts.gear { GAP + MENU_ROW } else { 0.0 };
    match (parts.fast, parts.access) {
        (Some(fast), Some(access)) => {
            // Two gaps between Fast mode and the access: the room that pushes the access to the door stands between them as a box of its own, and a box has a gap at each side.
            let one = fast_wide(fast) + 2.0 * GAP + ACCESS_CHROME + wide(access) + gear;
            if one <= inner { Lay { apart: false, words: 1 } } else { Lay { apart: true, words: lines_in(access, inner - ACCESS_CHROME) } }
        }
        (None, Some(access)) => Lay { apart: false, words: lines_in(access, inner - ACCESS_CHROME - gear) },
        _ => Lay { apart: false, words: 1 },
    }
}

/// How tall a line of the row is where the words of the access come to `words` lines: a row tall at the least.
fn line_of(words: usize) -> f32 {
    MENU_ROW.max(words as f32 * MENU_WORDS_LINE + 2.0 * S1)
}

/// How tall the row is in a panel `panel` wide, none where `extras` have no button of it.
pub(in crate::chat_ui) fn fixed_height(extras: &[Extra], panel: f32) -> f32 {
    let parts = parts_of(extras);
    if parts == Parts::default() {
        return 0.0;
    }
    let lay = lay(&parts, panel);
    if lay.apart { MENU_ROW + BETWEEN + line_of(lay.words) } else { line_of(lay.words) }
}

/// A button of the row, as `ModelMenu::render` hands it over.
pub(super) struct FootButton {
    /// The place that the arrows and the pointer know the button by: its place among the rows of the menu (`ModelMenu::lit`, `Side::at`).
    pub at: usize,
    pub part: Foot,
    /// What a script knows the button by (`chat-model-row-{key}`), and the name of the control that stood in its place before (`also`).
    pub key: String,
    pub also: Option<String>,
    /// The words that stand in it: the level of the access.
    pub words: SharedString,
}

impl ModelMenu {
    /// The shell of a button: as high as a row of a list, the wash of a row where the pointer or the arrows are on it, a press that is a press on the row at its place.
    fn button(&self, button: &FootButton, theme: &Theme, wash: gpui_kit::Hsla, cx: &mut Context<Self>) -> Stateful<Div> {
        let at = button.at;
        div()
            .id(SharedString::from(format!("chat-model-row-{}", button.key)))
            .min_h(px(MENU_ROW))
            .px(px(SIDE))
            .shaped(Form::of_height(MENU_ROW))
            .flex()
            .items_center()
            .gap(px(GAP))
            .cursor_pointer()
            .text_size(px(MENU_WORDS))
            .line_height(px(MENU_WORDS_LINE))
            .text_color(theme.text)
            .hover(move |this| this.bg(wash))
            .when(self.lit == Some(at), |this| this.bg(wash))
            .on_hover(cx.listener(move |this, hovered: &bool, window, cx| {
                if *hovered {
                    this.point_at(at, window, cx);
                }
            }))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.press(at, false, window, cx)))
    }

    /// The names that a script knows a button by: its own, the one of the control that stood in its place, and the lit one while the arrows or the pointer are on it.
    fn known_as(&self, button: &FootButton, element: Stateful<Div>) -> AnyElement {
        let key = format!("chat-model-row-{}", button.key);
        let element = named(element, {
            let key = key.clone();
            move || key
        });
        let element = match button.also.clone() {
            Some(also) => named(element, move || also),
            None => element,
        };
        if self.lit == Some(button.at) { named(element, move || format!("{key}-lit")).into_any_element() } else { element.into_any_element() }
    }

    /// The switch of Fast mode: the agent's name for it and the switch, as it is now (`ModelControl::fast` is read at each draw, so a press that left the menu open shows its result).
    fn fast_button(&self, button: &FootButton, theme: &Theme, wash: gpui_kit::Hsla, cx: &mut Context<Self>) -> Option<AnyElement> {
        let fast = self.control.fast.as_ref()?;
        let chat_options::OtherKind::Switch { on, .. } = &fast.kind else { return None };
        let stem = format!("chat-menu-{}-switch", fast.id);
        let title = named(div().min_w_0().truncate().child(SharedString::from(fast.name.clone())), {
            let stem = stem.clone();
            move || format!("{stem}-title")
        });
        let track = named(crate::chat_ui::cards::switch_look(*on, *theme), move || format!("{stem}-track"));
        let element = self.button(button, theme, wash, cx).child(title).child(track).gap(px(S2));
        Some(self.known_as(button, element))
    }

    /// The access: a shield, the level in words that wrap and are never cut, and a chevron that says a list opens beside it.
    fn access_button(&self, button: &FootButton, grow: bool, theme: &Theme, wash: gpui_kit::Hsla, cx: &mut Context<Self>) -> AnyElement {
        // On a line of its own the words take what the shield and the chevron leave and wrap in it; beside the others they are as wide as they are, which `lay` has counted room for.
        let words = div().min_w_0().when(grow, |this| this.flex_1()).child(button.words.clone());
        let element = self
            .button(button, theme, wash, cx)
            .py(px(S1))
            .when(grow, |this| this.flex_1().min_w_0())
            .when(!grow, |this| this.flex_none())
            .child(div().flex_none().child(glyph(assets::SHIELD, crate::controls::ICON, theme.text_dim)))
            .child(words)
            .child(div().flex_none().child(glyph(assets::CHEVRON_DOWN, crate::controls::ICON_SMALL, theme.text_faint)));
        self.known_as(button, element)
    }

    /// The door to the agent's settings: its picture alone, as wide as it is high.
    fn gear_button(&self, button: &FootButton, theme: &Theme, wash: gpui_kit::Hsla, cx: &mut Context<Self>) -> AnyElement {
        let element = self
            .button(button, theme, wash, cx)
            .w(px(MENU_ROW))
            .flex_none()
            .px_0()
            .justify_center()
            .child(glyph(assets::SETTINGS, crate::controls::ICON, theme.text_dim));
        self.known_as(button, element)
    }

    /// Takes in what the rows below the second hairline say at this draw (`brought_up`), so that the words of the access and the list that it opens are the agent's now and not those of the draw that
    /// made the menu. They are the Thread's own agent's rows: while the tab of another agent is lit they stand aside (`Parked`), and they are the ones that are brought up, to come back with their tab.
    pub(super) fn take_extras(&mut self, fresh: &Rc<Vec<Extra>>, cx: &mut Context<Self>) {
        let held = match self.parked.as_mut() {
            Some(parked) => &mut parked.extras,
            None => &mut self.extras,
        };
        if let Some(now) = brought_up(held, fresh) {
            *held = now;
            cx.notify();
        }
    }

    /// The row: `buttons` laid as `lay` says for a panel `panel` wide. `side` is the list that the access opens, a box with no size that stands where the list is to be (`side_anchor`) and is a child
    /// of the line that the access is on, whose left edge is the menu's.
    pub(super) fn foot_row(&self, buttons: &[FootButton], panel: f32, theme: &Theme, wash: gpui_kit::Hsla, side: Option<Div>, cx: &mut Context<Self>) -> AnyElement {
        let find = |part: Foot| buttons.iter().find(|button| button.part == part);
        let parts = Parts {
            fast: find(Foot::Fast).map(|_| self.control.fast.as_ref().map_or("", |fast| fast.name.as_str())),
            access: find(Foot::Access).map(|button| button.words.as_ref()),
            gear: find(Foot::Gear).is_some(),
        };
        let lay = lay(&parts, panel);
        // The access is as wide as the room it has where it stands on a line of its own or where it has the room of Fast mode's place, and as wide as its words and no more beside Fast mode.
        let grow = lay.apart || parts.fast.is_none();
        let fast = find(Foot::Fast).and_then(|button| self.fast_button(button, theme, wash, cx));
        let access = find(Foot::Access).map(|button| self.access_button(button, grow, theme, wash, cx));
        let gear = find(Foot::Gear).map(|button| self.gear_button(button, theme, wash, cx));
        let row = div().id("chat-model-foot").w_full().flex().flex_col().gap(px(BETWEEN));
        let row = if lay.apart {
            // Fast mode and the door on the first line, the access whole on the second.
            let first = div().w_full().flex().items_center().gap(px(GAP)).children(fast).child(div().flex_1()).children(gear);
            let second = div().w_full().relative().flex().children(access).children(side);
            row.child(first).child(second)
        } else {
            // One line: Fast mode at the left, then the room, then the access next to the door. Where there is no Fast mode the access takes the room.
            let line = div().w_full().relative().flex().items_center().gap(px(GAP)).children(fast);
            let line = if grow { line } else { line.child(div().flex_1()) };
            row.child(line.children(access).children(gear).children(side))
        };
        named(row, || "chat-model-foot".to_string()).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extra(foot: Option<Foot>, label: &str, value: &str) -> Extra {
        let how = if foot == Some(Foot::Fast) { How::Fast } else { How::Press(Rc::new(|_, _| {})) };
        Extra { words: calm::RowWords { key: label.to_lowercase(), also: None, label: label.into(), value: value.into() }, how, foot }
    }

    /// The busiest first menu: an ordinary row, Fast mode, the access in `access` and the door to the settings.
    fn busy(access: &str) -> Vec<Extra> {
        vec![extra(None, "Plan", ""), extra(Some(Foot::Fast), "Fast mode", "Off"), extra(Some(Foot::Access), "Mode", access), extra(Some(Foot::Gear), "Settings", "")]
    }

    #[test]
    fn the_buttons_of_the_row_are_read_from_the_extras_and_the_ordinary_rows_are_what_is_left() {
        let extras = busy("Full access");
        assert_eq!(ordinary(&extras), 1);
        assert_eq!(parts_of(&extras), Parts { fast: Some("Fast mode"), access: Some("Full access"), gear: true });
        assert_eq!(parts_of(&extras[..1]), Parts::default(), "an ordinary row is no button");
        assert_eq!(parts_of(&[]), Parts::default());
        assert!(Foot::Fast < Foot::Access && Foot::Access < Foot::Gear, "the order of the row is the order of the arrows");
    }

    #[test]
    fn a_menu_that_stays_open_takes_in_the_other_words_of_the_same_rows() {
        let held = Rc::new(busy("Supervised"));
        let fresh = Rc::new(busy("Auto-accept edits"));
        let now = brought_up(&held, &fresh).expect("the access says another level");
        assert_eq!(parts_of(&now).access, Some("Auto-accept edits"), "the words of the access are the agent's now");
        assert_eq!(parts_of(&now), Parts { access: Some("Auto-accept edits"), ..parts_of(&held) }, "and nothing else of the row moved");
    }

    #[test]
    fn a_menu_that_stays_open_takes_in_nothing_where_the_words_are_the_same() {
        let held = Rc::new(busy("Full access"));
        assert!(brought_up(&held, &Rc::new(busy("Full access"))).is_none(), "no news is no draw of the menu");
    }

    #[test]
    fn a_menu_that_stays_open_is_not_made_of_other_rows_under_the_hand_that_is_on_it() {
        let held = Rc::new(busy("Supervised"));
        // The access went: the next menu has no button for it, and this one keeps the rows it has.
        let mut fewer = busy("Full access");
        fewer.remove(2);
        assert!(brought_up(&held, &Rc::new(fewer)).is_none(), "a row that went");
        // A row came.
        let mut more = busy("Full access");
        more.push(extra(None, "Context", "70%"));
        assert!(brought_up(&held, &Rc::new(more)).is_none(), "a row that came");
        // A place that is no longer the same button, with the same name.
        let mut other = busy("Full access");
        other[2] = extra(None, "Mode", "Full access");
        assert!(brought_up(&held, &Rc::new(other)).is_none(), "a row that is another kind of row");
    }

    #[test]
    fn a_menu_with_no_button_of_the_row_has_no_row_and_no_height_for_it() {
        assert_eq!(fixed_height(&[], 300.0), 0.0);
        assert_eq!(fixed_height(&busy("Full access")[..1], 300.0), 0.0);
        assert!(fixed_height(&busy("Full access")[1..2], 300.0) > 0.0, "Fast mode alone is a row");
    }

    #[test]
    fn the_access_goes_to_a_line_of_its_own_where_the_three_do_not_fit_and_stays_where_they_do() {
        let extras = busy("Full access");
        let parts = parts_of(&extras);
        assert!(!lay(&parts, 900.0).apart, "all three on one line where the room is wide");
        assert!(lay(&parts, 200.0).apart, "the access moves where it is tight");
        // With no Fast mode there is no line to move it to: it is given the room that Fast mode would have had.
        let alone = Parts { fast: None, ..parts };
        for panel in [120.0, 200.0, 300.0, 900.0] {
            assert!(!lay(&alone, panel).apart, "{panel}");
        }
    }

    #[test]
    fn a_narrower_panel_never_makes_the_row_shorter_and_longer_words_never_make_it_shorter() {
        for access in ["Full access", "Auto-accept edits", "Ask before every change that is to be made to a file of this project"] {
            let extras = busy(access);
            let mut last = 0.0_f32;
            for panel in (100..=700).rev().step_by(12) {
                let tall = fixed_height(&extras, panel as f32);
                assert!(tall >= last, "{access:?} in {panel}: {tall} after {last}");
                last = tall;
            }
        }
        for panel in [200.0, 264.0, 296.0, 420.0, 700.0] {
            let long = fixed_height(&busy("Ask before every change that is to be made to a file of this project"), panel);
            let short = fixed_height(&busy("Full access"), panel);
            assert!(long >= short, "{panel}: {long} against {short}");
        }
    }

    #[test]
    fn the_words_of_the_access_are_given_the_lines_they_need_and_never_cut() {
        let words = "Ask before every change that is to be made to a file of this project";
        let extras = busy(words);
        let parts = parts_of(&extras);
        let narrow = lay(&parts, 200.0);
        assert!(narrow.apart && narrow.words > 1, "{narrow:?}");
        assert!(lay(&parts, 200.0).words >= lay(&parts, 400.0).words, "less room never means fewer lines");
        assert_eq!(lay(&parts_of(&busy("Full access")), 900.0).words, 1);
        // A line is as tall as a row at the least, and taller by the lines that the words come to.
        assert!(fixed_height(&busy(words), 200.0) > fixed_height(&busy("Full access"), 200.0));
    }
}
