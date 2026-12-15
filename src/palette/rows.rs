//! The rows of the one search as it draws them, on a virtual list of its own. The list of the component library measures ONE row and gives that height to all of them, and the palette has two heights (a
//! row, and a row with a subtitle under its title) with a heading between its groups, so the palette keeps the sizes itself: `layout` says what the list is made of and how tall each part is, the
//! virtual list draws the parts that are in sight, and `row_view` is what one row looks like. The numbers are `design::palette`.

use super::*;
use crate::design::palette as measure;
use gpui_kit::component::scroll::Scrollbar;
use gpui_kit::component::{VirtualListScrollHandle, v_virtual_list};
use gpui_kit::{AnyElement, Pixels, ScrollStrategy, Size, size};
use std::rc::Rc;
use crate::design::Lit;

/// One part of the list, from the top down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Place {
    /// The heading of a group of rows.
    Head(&'static str),
    /// The row of the line with this number.
    Row(usize),
}

/// What the list is made of and how tall each part is, in points of the design.
pub(super) struct Layout {
    pub(super) places: Vec<Place>,
    /// How tall each place is.
    pub(super) heights: Vec<f32>,
    /// Where in `places` the row of each line is.
    pub(super) row_place: Vec<usize>,
}

/// A second line this short is a label (`Projects settings`, `@ for agents and sessions only`) and not a sentence.
const LABEL_MOST: usize = 32;

/// How much further in a row of a tree stands for each level it is under, in points, and how wide the box of the fold sign is: one width, so that the sign of a row stands under the one of the row it hangs from,
/// and the line that runs down from that sign is the line of all the rows under it.
const LEVEL: f32 = 16.0;
/// Where a line that goes into a row ends, from the left edge of the box of the row's own sign: before the sign of a row that has rows under it, and short of the icon of one that has none.
const ARM_TO_SIGN: f32 = 2.0;
const ARM_TO_ICON: f32 = 14.0;
/// The corner where the line of a tree turns into its last row: 4 points, a point more than the corner of the sidebar's families.
const CORNER: f32 = 4.0;

/// How far the strokes of a heading's plus stand inside the edge of the button that holds it (the 2 points that the button's face leaves round its 12-point picture, and the 2 that the picture leaves round
/// its strokes): the heading takes them back, so that the plus ends where the keys of the rows below it end.
const PLUS_OUTSET: f32 = 4.0;

/// Whether the second line of a row of this kind is a label of where the row lives, which stands at the end of the title's line: the page that a setting is on, and the key that narrows
/// the search to the rest of a group. A line that says what a command is for, whose folder a file is in, or why a switch does nothing is a sentence, and goes under the title.
pub(super) fn is_label(choice: &Choice, detail: Option<&SharedString>) -> bool {
    matches!(choice, Choice::Setting { .. } | Choice::SettingRow { .. } | Choice::More { .. })
        && detail.is_some_and(|detail| detail.chars().count() <= LABEL_MOST)
}

/// Whether the second line of a row of this kind is the folders that hold a file or a folder. A long one is cut in the middle and not at its end: the folder nearest the name is what tells two of
/// one name apart, and the end is where it is.
pub(super) fn is_path(choice: &Choice) -> bool {
    matches!(
        choice,
        Choice::File(_)
            | Choice::Text { head: true, .. }
            | Choice::RecentDirectory(_)
            | Choice::GoToFolder(_)
            | Choice::OpenFolder(_)
            | Choice::RecentPath(_)
    )
}

impl Line {
    /// A second line that is a subtitle: it stands under the title and makes the row taller. What says how a row of an agent, a session or a tab stands (`standing`) is a word that stays on the title's
    /// line, at the end of it, as a line of a file's text is, and so is a label (`is_label`).
    pub(super) fn subtitled(&self) -> bool {
        self.detail.is_some() && !self.standing && !self.text && !self.label
    }

    /// How tall its row is.
    pub(super) fn height(&self) -> f32 {
        measure::row(self.subtitled())
    }
}

/// A heading where a group has one, and then each of its rows, in the order the lines are in.
pub(super) fn layout(lines: &[Line]) -> Layout {
    let mut made = Layout { places: Vec::new(), heights: Vec::new(), row_place: Vec::with_capacity(lines.len()) };
    for (at, line) in lines.iter().enumerate() {
        if let Some(head) = line.group.filter(|head| !head.is_empty()) {
            made.places.push(Place::Head(head));
            made.heights.push(measure::HEAD);
        }
        made.row_place.push(made.places.len());
        made.places.push(Place::Row(at));
        made.heights.push(line.height());
    }
    made
}

/// How tall the foot of `count` pinned rows is: the hairline above them, the room round them, and the rows (a pinned row has no second line).
pub(super) fn pinned_height(count: usize) -> f32 {
    if count == 0 { 0.0 } else { 1.0 + controls::XS + count as f32 * measure::ROW + controls::SM }
}

/// The rows, for the virtual list to draw. Which row is chosen, and what the rows are, the palette says.
pub(super) struct Rows {
    lines: Vec<Line>,
    places: Vec<Place>,
    heights: Vec<f32>,
    row_place: Vec<usize>,
    selected: usize,
    theme: Theme,
    /// How wide the card is, to tell how much of it a title may have.
    width: f32,
    /// The font the commands are written in, when the commands that were run before are listed.
    pub(super) mono: Option<SharedString>,
    /// The command a key is being recorded for, and why the last press was refused.
    recording: Option<(Command, Option<String>)>,
    /// Where each row stands when the page is a tree (`Palette::treed`): the room before its icon, the sign that folds it and the lines that join it to what it hangs from. None where the page is a plain list.
    treed: Vec<super::tree::Treed>,
    palette: WeakEntity<Palette>,
    scroll: VirtualListScrollHandle,
}

impl Rows {
    pub(super) fn new(theme: Theme, mono: Option<SharedString>, palette: WeakEntity<Palette>) -> Rows {
        Rows {
            lines: Vec::new(),
            places: Vec::new(),
            heights: Vec::new(),
            row_place: Vec::new(),
            selected: 0,
            theme,
            width: MIN_WIDTH,
            mono,
            recording: None,
            treed: Vec::new(),
            palette,
            scroll: VirtualListScrollHandle::new(),
        }
    }

    /// The rows stand as a tree, as these say (or as a plain list, when there are none).
    pub(super) fn set_tree(&mut self, treed: Vec<super::tree::Treed>) {
        self.treed = treed;
    }

    /// The rows are these now: those that scroll are laid out in the list, and the lines pinned at the foot, which come last, stand under it (`pinned_view`).
    pub(super) fn set_lines(&mut self, lines: Vec<Line>) {
        let scrolled = lines.iter().take_while(|line| !line.pinned).count();
        let Layout { places, heights, row_place } = layout(&lines[..scrolled]);
        (self.lines, self.places, self.heights, self.row_place) = (lines, places, heights, row_place);
    }

    /// What the rows are drawn with, and which of them is chosen. Whether any of it was not so already: only then is there something to draw again.
    pub(super) fn set_look(&mut self, theme: Theme, selected: usize, width: f32, recording: Option<(Command, Option<String>)>) -> bool {
        let changed = self.theme != theme || self.selected != selected || self.width != width || self.recording != recording;
        (self.theme, self.selected, self.width, self.recording) = (theme, selected, width, recording);
        changed
    }

    /// Brings the row of line `flat` into sight, the least way: and, when it is the first of a group that it is reached from above, with its heading.
    pub(super) fn reveal(&mut self, flat: usize) {
        let Some(&place) = self.row_place.get(flat) else {
            return;
        };
        let heading = place.checked_sub(1).filter(|before| matches!(self.places[*before], Place::Head(_)));
        let top: f32 = self.heights[..place].iter().sum();
        let seen_from = -f32::from(self.scroll.base_handle().offset().y);
        let from_above = crate::scale::lens(top) <= seen_from + 1.0;
        self.scroll.scroll_to_item(heading.filter(|_| from_above).unwrap_or(place), ScrollStrategy::Nearest);
    }

    /// What the part at `at` of the list draws.
    fn place_view(&self, at: usize) -> AnyElement {
        match self.places.get(at) {
            Some(Place::Head(head)) => self.head_view(head),
            Some(Place::Row(row)) => self.row_view(*row),
            None => div().into_any_element(),
        }
    }

    /// The heading of a group: its name, small, at the foot of its cell; and, where the group is of things that can be made, the plus at its end that makes one (`heading_adds`).
    fn head_view(&self, head: &'static str) -> AnyElement {
        let theme = self.theme;
        div()
            .w_full()
            .h(px(measure::HEAD))
            .px(px(controls::LG))
            .pb(px(controls::XS))
            .flex()
            .items_end()
            .justify_between()
            .text_size(px(measure::VALUE))
            .font_weight(gpui_kit::FontWeight::MEDIUM)
            .text_color(theme.text_faint)
            .child(head)
            .when_some(heading_adds(head), |row, command| {
                let palette = self.palette.clone();
                let slug = probe::slug(head, || "group".to_string());
                // The button is the window's small one, in a box as tall as what is left of the cell under the name's padding, so that it is level with the name.
                row.child(div().flex_none().h(px(controls::HIT)).mr(px(-PLUS_OUTSET)).flex().items_center().child(probe::named(
                    controls::small_button(SharedString::from(format!("palette-add-{slug}")), assets::PLUS, theme).tip(command.label(), None).on_click(move |_, _, cx| {
                        palette.update(cx, |palette, cx| palette.add_for(command, cx)).ok();
                    }),
                    move || format!("palette-add-{slug}"),
                )))
            })
            .into_any_element()
    }

    /// The rows pinned at the foot of the page, under the list, with a hairline between: rows like the others to the keys and the pointer, numbered on from the rows of the list.
    fn pinned_view(&self, from: usize) -> AnyElement {
        div()
            .w_full()
            .flex_none()
            .child(design::divider(&self.theme, Tone::Floating))
            .child(div().w_full().pt(px(controls::XS)).pb(px(controls::SM)).children((from..self.lines.len()).map(|row| self.row_view(row))))
            .into_any_element()
    }

    /// The end of the row of a tab or a pane whose agent stands in some way: the mark of its state, the one the tab list at the side wears (`mark::Status`), and how long it has stood so, a minute at
    /// a time as that list says it (`sidebar::age`). What works is the sign of three dots, which moves where motion is wanted; every other mark is one dot, and a Thread that finished and was seen has
    /// its age alone. A tab that sleeps has the crescent that every list of tabs has for it before them, quiet (`mark::Sleep::ink`), so that a Thread that finished and was let go of is not read as one that
    /// is done. On the lit row the mark is written in the pick's light ink, as its words are: a colour of its own would be a colour on the accent.
    fn state_view(&self, standing: Standing, row: usize, quiet: Hsla) -> Option<AnyElement> {
        let theme = self.theme;
        let chosen = row == self.selected;
        let status = crate::mark::Status::of_stop(standing.look, standing.unseen, standing.limit);
        let age = standing.held.filter(|_| standing.look != crate::rail::Look::Idle).map(crate::sidebar::age);
        if status.is_none() && age.is_none() && standing.sleep.is_none() {
            return None;
        }
        let moon = standing.sleep.map(|sleep| {
            let colour = if chosen { quiet } else { sleep.ink(theme) };
            svg().path(assets::MOON).size(px(controls::ICON_SMALL)).flex_none().text_color(colour)
        });
        let sign = status.map(|status| {
            let colour = if chosen { theme.on_pick } else { status.colour(theme) };
            let id = ("palette-work", row);
            use crate::work_motion::{Beat, Place, Size};
            match status {
                // The lit row keeps the one sign too, in the pick's light ink: where motion is not wanted it stands still in the same box.
                crate::mark::Status::Working => crate::work_motion::mark(Place::Tab, Size::Tile, false, colour, Beat::Own(id.into())),
                _ => div()
                    .flex_none()
                    .size(px(Size::Tile.across()))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(crate::widgets::dot(colour, crate::widgets::STATUS_DOT))
                    .into_any_element(),
            }
        });
        Some(
            div()
                .flex()
                .items_center()
                .gap(px(controls::SM))
                // Set off from the line before it by a gap of its own: an age with no sign in front of it ran on from a folder (`~/projects/alpha <1m`) and was read as the last word of it.
                .ml(px(controls::SM))
                .children(moon)
                .children(sign)
                // The age counts on in place, a minute at a time: its digits are one width (`controls::card_kit::tabular`), so that 2m turning to 3m moves nothing beside it.
                .children(age.map(|age| div().flex_none().font_features(controls::card_kit::tabular()).text_size(px(measure::VALUE)).text_color(quiet).child(age)))
                .into_any_element(),
        )
    }

    /// The room before the icon of a row of a tree: a level's width for each level the row is under, and the box of its own fold sign, which holds the sign when the row has rows under it. A press on the sign
    /// folds or unfolds the row and does not run it; where nothing is folded by it (words are typed: the list is what they found) the sign is only a picture, and a press on it is a press on the row.
    fn fold_view(&self, row: usize, place: &super::tree::Place, ink: Hsla) -> AnyElement {
        use super::tree::Fold;
        let lead = div().flex_none().flex().items_center().justify_end().w(px(place.depth as f32 * LEVEL + LEVEL));
        let path = match place.fold {
            Fold::Leaf => return lead.into_any_element(),
            Fold::Open => assets::CHEVRON_DOWN,
            Fold::Folded => assets::CHEVRON_RIGHT,
        };
        let sign = div().size(px(LEVEL)).flex_none().flex().items_center().justify_center().child(svg().path(path).size(px(controls::ICON_SMALL)).flex_none().text_color(ink));
        if !place.live && place.fold == Fold::Open {
            return lead.child(sign).into_any_element();
        }
        let palette = self.palette.clone();
        lead.child(probe::named(
            sign.id(("palette-fold", row)).on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| cx.stop_propagation()).on_click(move |_, _, cx| {
                cx.stop_propagation();
                palette.update(cx, |palette, cx| palette.fold_row(row, cx)).ok();
            }),
            move || format!("palette-fold-{row}"),
        ))
        .into_any_element()
    }

    /// What a row of a tree draws of the lines that join the rows: on the column of each level the row is under, the line of that level where it goes on through the row (its last row is further down), and the
    /// row's own, which comes down the column of the row it hangs from and turns into it at the middle of its height, or goes on past that when another row hangs from the same one after it. They are
    /// elements laid on the row's box (absolute), one point wide, in the quiet text a little over half strong, and on the lit row in the lit row's own ink a little more (Rex's palette draws its tree at 0.55 and 0.6).
    fn tree_lines(&self, place: &super::tree::Place, chosen: bool) -> Vec<AnyElement> {
        use super::tree::Fold;
        let theme = self.theme;
        let ink = if chosen { theme.on_pick.opacity(0.6) } else { theme.text_faint.opacity(0.55) };
        // The row's box is the card's inside, which the row's own padding then keeps from its edge.
        let column = |level: usize| controls::SM + level as f32 * LEVEL + LEVEL / 2.0;
        let mut parts: Vec<AnyElement> = Vec::new();
        for (level, goes_on) in place.continuing.iter().enumerate() {
            if *goes_on {
                parts.push(div().absolute().top_0().bottom_0().left(px(column(level))).w(px(1.0)).bg(ink).into_any_element());
            }
        }
        if place.depth == 0 {
            return parts;
        }
        let from = column(place.depth - 1);
        let to = controls::SM + place.depth as f32 * LEVEL + if place.fold == Fold::Leaf { ARM_TO_ICON } else { ARM_TO_SIGN };
        let reach = (to - from).max(0.0);
        if place.has_next {
            parts.push(div().absolute().top_0().bottom_0().left(px(from)).w(px(1.0)).bg(ink).into_any_element());
            parts.push(div().absolute().top(gpui_kit::relative(0.5)).left(px(from + 1.0)).w(px(reach)).h(px(1.0)).bg(ink).into_any_element());
        } else {
            // One box with two of its edges drawn: the line down its left, and the arm along its foot, which is the middle of the row, turned by the corner between them.
            parts.push(
                div()
                    .absolute()
                    .top_0()
                    .bottom(gpui_kit::relative(0.5))
                    .mb(px(-1.0))
                    .left(px(from))
                    .w(px(reach + 1.0))
                    .border_l_1()
                    .border_b_1()
                    .border_color(ink)
                    .rounded_bl(px(CORNER))
                    .into_any_element(),
            );
        }
        parts
    }

    /// One row: its icon, bare; its title, and under it the subtitle when it has one; and at the end what stands there (the keys of a command, a tick, a chevron).
    fn row_view(&self, row: usize) -> AnyElement {
        let Some(line) = self.lines.get(row) else {
            return div().into_any_element();
        };
        let theme = self.theme;
        let chosen = row == self.selected;
        // The chosen row is filled with the theme's pick and written in its light words (`on_pick`), as Rex's palette picks its row in the accent: the grey one tone up from the sheet that it had was
        // read at 1.33 to 1. Every word on it is the one colour, which is held to 4.5 to 1 on the pick (`theme` tests), and what stands on it (its key caps, the tile of its icon) is a wash of it.
        let (ink, quiet, cap_ink, cap_fill) = if chosen {
            (theme.on_pick, theme.on_pick, theme.on_pick, theme.on_pick.opacity(0.2))
        } else {
            (theme.text, theme.text_faint, theme.text_dim, design::hover(&theme, Tone::Floating))
        };
        let bold = |ranges: &[Range<usize>]| -> Vec<(Range<usize>, HighlightStyle)> {
            ranges
                .iter()
                .cloned()
                .map(|range| (range, HighlightStyle { font_weight: Some(gpui_kit::FontWeight::BOLD), ..Default::default() }))
                .collect()
        };
        let (highlights, detail_highlights) = (bold(&line.ranges), bold(&line.detail_ranges));
        // Where the row stands in the tree, when the page is one.
        let place = self.treed.get(row).map(|treed| &treed.place);
        // Only a command line, and a line of a file's text, are written in the font of the terminal.
        let mono = if line.mono || line.text { self.mono.clone() } else { None };
        // The row of an agent, a session or a tab says a name and, after it, how it stands (`Needs you`): a long name is what gives way,
        // with an ellipsis, and the standing is never cut and keeps the right edge of the row, as the label of a setting's page does. A row of anything else has its
        // second line under the title (`subtitled`) and keeps the title whole, up to most of the row. A line of a file has no second line: it has the room.
        let standing = line.standing || line.text || line.label;
        let subtitled = line.subtitled();
        let trailing = match &line.trailing {
            Trailing::Command { show, keys, chevron } => Some(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .when(*show == Show::On, |cell| {
                        cell.child(svg().path(assets::CHECK).size(px(controls::ICON)).flex_none().text_color(ink))
                    })
                    .when_some(
                        match show {
                            Show::Value(value) => Some(SharedString::from(value.clone())),
                            _ => None,
                        },
                        |cell, value| cell.child(div().text_size(px(measure::VALUE)).text_color(quiet).child(value)),
                    )
                    .when_some(keys.clone(), |cell, keys| cell.child(controls::aside_over(controls::menu_keys(&keys), quiet)))
                    .when(*chevron, |cell| {
                        cell.child(svg().path(assets::CHEVRON_RIGHT).size(px(controls::ICON_SMALL)).flex_none().text_color(quiet))
                    })
                    .into_any_element(),
            ),
            Trailing::Prefix(prefix) => Some(controls::key_cap_over(prefix.to_string(), cap_ink, cap_fill).into_any_element()),
            Trailing::Tab(index) => {
                // The key of Go to tab N: Command and the number on a Mac, and what the window binds there on a PC (which may be none).
                let keys = crate::keymap::live::tab_keys(index + 1);
                // The digits are one width, so that the sign and the age before the key stand in a column whatever the number is (a 1 is narrower than a 2 in the face, and the row of tab 1 stood two points off).
                keys.map(|keys| controls::aside_over(controls::menu_keys(&keys), quiet).font_features(controls::card_kit::tabular()).into_any_element())
            }
            Trailing::Scheme { family, current, custom } => Some(
                div()
                    .flex()
                    .items_center()
                    .gap(px(controls::MD))
                    .text_size(px(measure::VALUE))
                    .text_color(quiet)
                    // A look of the folder of looks (made in the scheme editor, written by hand or imported) is the person's own, and says so (build185, e3).
                    .when_some(*custom, |cell, id| {
                        cell.child(probe::named(
                            div()
                                .h(px(18.0))
                                .px(px(6.0))
                                .flex()
                                .items_center()
                                .shaped(crate::design::Form::Chip)
                                .bg(cap_fill)
                                .text_size(px(measure::SUBTITLE))
                                .child(tr!("Yours")),
                            move || format!("theme-yours-{id}"),
                        ))
                    })
                    .child(*family)
                    // The tick has its place whether it is shown or not, so that the family words line up.
                    .child(div().size(px(controls::ICON)).flex().items_center().justify_center().when(*current, |tick| {
                        tick.child(svg().path(assets::CHECK).size(px(controls::ICON)).text_color(ink))
                    }))
                    // A look of the folder of looks has a bin at the end of its row (build118 t1); a look of Cursio's own has none.
                    .when_some(*custom, |cell, id| {
                        let palette = self.palette.clone();
                        cell.child(probe::named(
                            div()
                                .id(SharedString::from(format!("theme-delete-{id}")))
                                .size(px(controls::ICON + 8.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .shaped(crate::design::Form::Chip)
                                .cursor_pointer()
                                .lit_shaped(&theme, Lit::IconButton)
                                .tooltip(crate::widgets::tip_of(tr!("Delete this look").to_string(), None, theme))
                                // The colour is the svg's own: an svg takes no colour from its parent, and one with none draws nothing (the bin was not seen in r146's picture).
                                .child(svg().path(assets::TRASH).size(px(controls::ICON)).flex_none().text_color(if chosen { quiet } else { theme.text_faint }))
                                // The press is the bin's and not the row's: the row would keep the look.
                                .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(move |_, _, cx| {
                                    cx.stop_propagation();
                                    palette.update(cx, |palette, cx| palette.delete_look(id, cx)).ok();
                                }),
                            move || format!("theme-delete-{id}"),
                        ))
                    })
                    .into_any_element(),
            ),
            _ => None,
        };
        // A key that is being recorded for this row's command is a well that asks for the press, where the keys are; the lit row of a command that can be given a key has a quiet chip that begins it (b2510).
        let recording = self.recording.as_ref().filter(|(command, _)| line.command == Some(*command));
        let settable = chosen && self.recording.is_none() && line.command.is_some_and(|command| command.has_rebindable_key());
        let trailing = match (recording, line.command) {
            (Some((_, refused)), _) => Some(key_recorder::well(refused.as_deref(), &theme)),
            (None, Some(command)) if settable => {
                let chip = key_recorder::chip(row, command, cap_fill, quiet, self.palette.clone());
                Some(match trailing {
                    Some(shown) => div().flex().items_center().gap(px(controls::MD)).child(shown).child(chip).into_any_element(),
                    None => chip,
                })
            }
            _ => trailing,
        };
        // How the agent of a tab or a pane stands: the sign of its state and how long it has been so, before whatever else the row ends in.
        let trailing = match (line.state.and_then(|standing| self.state_view(standing, row, quiet)), trailing) {
            (Some(state), Some(shown)) => Some(div().flex().items_center().gap(px(controls::MD)).child(state).child(shown).into_any_element()),
            (Some(state), None) => Some(state),
            (None, shown) => shown,
        };
        // What it asks of the user, or the colour of its project, tints its icon; on the picked row it does not, as a tint would be a colour on the pick.
        let hue: Option<Hsla> = if chosen {
            None
        } else if line.urgent {
            Some(theme.waiting)
        } else {
            line.tint
        };
        // A title keeps its room before the second line gets any.
        let title_most = (self.width * 0.62).max(160.0);
        // A tab's row that has a line after its name: the name keeps what it needs up to a share of the row, and the line has all the rest.
        let tab_row = line.state.is_some() && line.detail.is_some();
        // The icon is bare: no tile under it. A scheme wears its swatch where an icon would be.
        let icon = match line.swatch {
            Some(swatch) => swatch.sized(measure::SWATCH).into_any_element(),
            // A line of a file stands under the name of its file: the place of the icon is kept and nothing is drawn in it.
            None if line.text => div().size(px(controls::ICON)).flex_none().into_any_element(),
            None => svg()
                .path(line.icon)
                .size(px(controls::ICON))
                .flex_none()
                .text_color(hue.unwrap_or(if chosen { ink } else { theme.text_dim }))
                .into_any_element(),
        };
        let title = div()
            .whitespace_nowrap()
            .overflow_hidden()
            .text_ellipsis()
            // The end of a file's name is what says what it is (`.rs`, `.test.tsx`), so a long name gives way in its middle, as the folders under it do.
            .when(line.path, |title| title.text_ellipsis_middle())
            .text_size(px(measure::TITLE))
            .when_some(mono, |title, mono| title.font_family(mono))
            .text_color(if (line.dim || place.is_some_and(|place| place.context)) && !chosen { theme.text_dim } else { ink })
            .child(StyledText::new(line.title.clone()).with_highlights(highlights));
        let words = if subtitled {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .justify_center()
                .overflow_hidden()
                .child(title)
                .children(line.detail.clone().map(|detail| {
                    div()
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .text_ellipsis()
                        .when(line.path, |detail| detail.text_ellipsis_middle())
                        .text_size(px(measure::SUBTITLE))
                        .text_color(quiet)
                        .child(StyledText::new(detail).with_highlights(detail_highlights))
                }))
        } else {
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(controls::SM))
                .overflow_hidden()
                .child(
                    title
                        .when(standing && !tab_row, |title| title.flex_1().min_w_0())
                        .when(standing && tab_row, |title| title.flex_none().max_w(gpui_kit::relative(TAB_TITLE_SHARE)))
                        .when(!standing, |title| title.flex_none().max_w(px(title_most))),
                )
                .when_some(line.detail.clone(), |words, detail| {
                    words.child(
                        div()
                            .when(!line.words && !tab_row, |detail| detail.flex_none().max_w(px((self.width * 0.45).max(120.0))))
                            // The line of a tab gives way when the row is tight, and stands at the right of the row when it is not.
                            .when(!line.words && tab_row, |detail| detail.flex_initial().min_w_0().ml_auto().max_w(px((self.width * 0.45).max(120.0))))
                            // A message's line is a share of the ROW, as the pane is narrow and `self.width` is the card's nominal width.
                            .when(line.words, |detail| detail.flex_none().max_w(gpui_kit::relative(WORDS_DETAIL_SHARE)))
                            .whitespace_nowrap()
                            .overflow_hidden()
                            .text_ellipsis()
                            .text_size(px(measure::VALUE))
                            .text_color(quiet)
                            .child(StyledText::new(detail).with_highlights(detail_highlights)),
                    )
                })
        };
        let height = line.height();
        let content = div()
            .relative()
            .w_full()
            .h(px(height))
            .px(px(controls::SM))
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .text_color(ink)
            .shaped(crate::design::Form::Chip)
            .when(chosen, |content| content.bg(theme.pick))
            // A row of a tree stands in by the levels it is under, with its fold sign in the last of them, and the lines that join it to the rows round it are laid over the whole of it.
            .when_some(place, |content, place| content.child(self.fold_view(row, place, quiet)))
            .child(icon)
            .child(words)
            .when_some(trailing, |content, trailing| content.child(div().flex_none().child(trailing)))
            .children(place.map(|place| self.tree_lines(place, chosen)).unwrap_or_default());
        let content = probe::named(content, || line.probe.clone());
        // An agent that has told how much of its plan is left says so, in the tip, when the pointer rests on its row.
        let content = match line.tip.clone() {
            Some((label, body)) => {
                content.id(("palette-row-tip", row)).tooltip(crate::widgets::tip_with(label.to_string(), body.to_string(), theme)).into_any_element()
            }
            None => content.into_any_element(),
        };
        let (pointed, clicked) = (self.palette.clone(), self.palette.clone());
        div()
            .id(("palette-row", row))
            .w_full()
            .h(px(height))
            .px(px(controls::SM))
            .cursor_pointer()
            // Pointing at a row chooses it, as the keys do.
            .on_mouse_move(move |_, _, cx| {
                pointed.update(cx, |palette, cx| palette.point_at(row, cx)).ok();
            })
            // A click runs it, the second way when the second key was down.
            .on_click(move |event: &ClickEvent, window, cx| {
                let secondary = event.modifiers().secondary(cx);
                clicked.update(cx, |palette, cx| palette.run(row, secondary, false, window, cx)).ok();
            })
            .child(content)
            .into_any_element()
    }
}

impl Render for Rows {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let sizes: Rc<Vec<Size<Pixels>>> = Rc::new(self.heights.iter().map(|height| size(px(self.width), px(*height))).collect());
        let scrolled = self.row_place.len();
        let list = div()
            .size_full()
            .relative()
            .overflow_hidden()
            .child(
                v_virtual_list(cx.entity(), "palette-rows", sizes, |rows, range, _, _| range.map(|at| rows.place_view(at)).collect::<Vec<_>>())
                    .py(px(controls::SM))
                    .track_scroll(&self.scroll),
            )
            .child(Scrollbar::vertical(&self.scroll).viewport_from_layout());
        if scrolled == self.lines.len() {
            return list.into_any_element();
        }
        // Rows pinned at the foot stand under the list, which has the room that they leave; with no row that scrolls they are all there is.
        div()
            .size_full()
            .flex()
            .flex_col()
            .when(scrolled > 0, |column| column.child(div().flex_1().min_h_0().child(list)))
            .child(self.pinned_view(scrolled))
            .into_any_element()
    }
}
