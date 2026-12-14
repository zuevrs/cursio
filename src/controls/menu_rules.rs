//! The line between two groups of a menu of the library (`PopupMenu`), drawn in the ONE place that every such menu passes through (`PopupCorner`).
//!
//! The library's own separator takes room (`rule_block`) and draws a stroke in `Theme::border`, which the window sets to nothing (`paint_component_theme`): a group was a gap of
//! ten points with no line in it, and nowhere in the window did a menu show where one group ends and the next begins. The library has no way to restyle its separator from
//! outside and its rows cannot be shorter than `KIT_ITEM_MIN`, so the room is the library's and the line is ours: every row that is a custom element (`menu_item`) says where it
//! stands as the menu is laid out, and where two of them are a separator apart, `PopupCorner` draws one point in the quiet tone, from the left of the rows' words to the right of
//! them, half way between the two. A menu builds a group break with `.separator()` as it always did; the library already refuses one at the top, at the foot and two in a row, so
//! the line is never there either.

use super::*;
use gpui_kit::component::menu::PopupMenuItem;
use gpui_kit::{ContentMask, Corners, Element, GlobalElementId, InspectorElementId, LayoutId, PathBuilder};
use std::cell::RefCell;

/// How tall a row of the library's menu is at the least: a row is boxed in this much whatever its words are (`item_height` of a medium menu). A custom row that is shorter stands in the
/// middle of the box.
pub const KIT_ITEM_MIN: f32 = 26.0;

/// How far the boxes of two rows that stand one after the other are from each other, where the window's rems are `scale` times the usual: the library's gap is a rem and a quarter of
/// an eighth.
pub fn row_gap(scale: f32) -> f32 {
    KIT_MENU_GAP * scale
}

/// How much room the library's separator takes between the boxes of the two rows it parts: the gap on each side of it (`row_gap`) and its own margins of the same size, with its
/// stroke of two points (which is not a rem) between them.
pub fn rule_block(scale: f32) -> f32 {
    4.0 * row_gap(scale) + 2.0
}

/// How far the room between two rows may be from `rule_block` and still be a separator's: the half points that the rows' own sizes are rounded to.
const BLOCK_SLACK: f32 = 1.5;

/// The box of a row, in points: its left, top, right and bottom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box4 {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Box4 {
    pub fn of(bounds: Bounds<Pixels>) -> Self {
        Box4 { left: f32::from(bounds.origin.x), top: f32::from(bounds.origin.y), right: f32::from(bounds.origin.x + bounds.size.width), bottom: f32::from(bounds.origin.y + bounds.size.height) }
    }

    /// The box the library gives this row: at least `KIT_ITEM_MIN` high, the row in the middle of it.
    fn boxed(self) -> Self {
        let short = (KIT_ITEM_MIN - (self.bottom - self.top)).max(0.0) / 2.0;
        Box4 { top: self.top - short, bottom: self.bottom + short, ..self }
    }

    fn within(self, menu: Box4) -> bool {
        self.left >= menu.left - 0.5 && self.right <= menu.right + 0.5 && self.top >= menu.top - 0.5 && self.bottom <= menu.bottom + 0.5
    }
}

/// One line to draw: from `left` to `right`, its top at `y`, one point thick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub left: f32,
    pub right: f32,
    pub y: f32,
}

/// Where the lines of a menu go, from where its rows stand: between two rows whose boxes are a separator apart (`rule_block`), half way, from the left of the words of the
/// one that sticks out the more to the right of the one that reaches the farthest. A row that stands outside the menu (a submenu beside it) is no part of it, a row of the
/// library's own between two of ours parts them by more than a separator does, and the order the rows were told in does not matter.
pub fn rule_spans(rows: &[Box4], menu: Box4, scale: f32) -> Vec<Span> {
    let mut boxes: Vec<Box4> = rows.iter().copied().filter(|row| row.within(menu)).map(Box4::boxed).collect();
    boxes.sort_by(|a, b| a.top.total_cmp(&b.top));
    let wanted = rule_block(scale);
    boxes
        .windows(2)
        .filter_map(|pair| {
            let (above, below) = (pair[0], pair[1]);
            let block = below.top - above.bottom;
            ((block - wanted).abs() <= BLOCK_SLACK).then(|| Span {
                left: above.left.min(below.left),
                right: above.right.max(below.right),
                y: above.bottom + (block - 1.0) / 2.0,
            })
        })
        .collect()
}

pub(super) type Rows = Rc<RefCell<Vec<Box4>>>;

thread_local! {
    /// Where the rows of the menu that is being laid out say they stand (`menu_item`), if one is.
    static ROWS: RefCell<Option<Rows>> = const { RefCell::new(None) };
}

/// A menu begins to be laid out: its rows are told to say where they stand to this list, until `lay_out_end` gives back what was there before (a menu can be laid out inside another).
pub(super) fn lay_out_begin() -> (Rows, Option<Rows>) {
    let rows: Rows = Rc::default();
    let before = ROWS.with(|slot| slot.replace(Some(rows.clone())));
    (rows, before)
}

/// The layout of the menu is over.
pub(super) fn lay_out_end(before: Option<Rows>) {
    ROWS.with(|slot| *slot.borrow_mut() = before);
}

/// A row of a menu of the library that is a custom element: the library's `PopupMenuItem::element`, with the row saying where it stands so that the line between two groups can be
/// drawn (`PopupCorner`). Every menu builds its rows with this, never with the library's own, or the group break next to it has no line.
pub fn menu_item<F, E>(builder: F) -> PopupMenuItem
where
    F: Fn(&mut Window, &mut App) -> E + 'static,
    E: IntoElement,
{
    PopupMenuItem::element(move |window, cx| Placed { row: Some(builder(window, cx).into_any_element()), rows: ROWS.with(|slot| slot.borrow().clone()) })
}

/// A row that tells where it was put and is, in every other way, the row it holds.
struct Placed {
    row: Option<AnyElement>,
    rows: Option<Rows>,
}

impl IntoElement for Placed {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for Placed {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, AnyElement) {
        let mut row = self.row.take().unwrap_or_else(|| div().into_any_element());
        let layout = row.request_layout(window, cx);
        (layout, row)
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, bounds: Bounds<Pixels>, row: &mut AnyElement, window: &mut Window, cx: &mut App) {
        if let Some(rows) = &self.rows {
            rows.borrow_mut().push(Box4::of(bounds));
        }
        row.prepaint(window, cx);
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, row: &mut AnyElement, _: &mut (), window: &mut Window, cx: &mut App) {
        row.paint(window, cx);
    }
}

/// Draws the lines between the groups of a menu over the menu, which has just been painted in `bounds`: one point, snapped to a pixel of the screen so that it is as sharp on a
/// screen of one pixel to a point as on one of two.
pub(super) fn paint_rules(rows: &Rows, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    let spans = {
        let rows = rows.borrow();
        if rows.is_empty() {
            return;
        }
        rule_spans(&rows, Box4::of(bounds), f32::from(window.rem_size()) / 16.0)
    };
    if spans.is_empty() {
        return;
    }
    let library = gpui_kit::component::Theme::global(cx);
    let ink = design::menu_rule(library.popover, library.popover_foreground);
    let pixel = window.scale_factor().max(1.0);
    let snap = |y: f32| (y * pixel).round() / pixel;
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        for span in spans {
            let line = Bounds::new(point(gpui_kit::px(span.left), gpui_kit::px(snap(span.y))), gpui_kit::size(gpui_kit::px(span.right - span.left), gpui_kit::px(1.0)));
            window.paint_quad(gpui_kit::fill(line, ink));
        }
    });
}

/// Which edges of a menu have rows beyond them: the list is cut at the top, at the foot, or both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cuts {
    pub above: bool,
    pub below: bool,
}

/// How far a row's box may stand off the edge of the room it has and still count as shown whole: the half points that the sizes are rounded to.
const CUT_SLACK: f32 = 1.5;

/// Where the list of a menu is cut: a row whose box (`boxed`, the library's own) does not lie wholly between the menu's top and foot, each less `pad`, which is the room the library leaves round
/// its rows, says there is more on that side. A menu in a window that is too short for it scrolls (`max_h`) and shows no scrollbar until it is scrolled, so the cut is told by what stands on it, and
/// not by a bar. A row that stands beside the menu (a submenu) is no part of it.
pub fn cuts_of(rows: &[Box4], menu: Box4, pad: f32) -> Cuts {
    let mut cuts = Cuts::default();
    for row in rows.iter().copied().filter(|row| row.left >= menu.left - 0.5 && row.right <= menu.right + 0.5).map(Box4::boxed) {
        cuts.above |= row.top < menu.top + pad - CUT_SLACK;
        cuts.below |= row.bottom > menu.bottom - pad + CUT_SLACK;
    }
    cuts
}

/// How tall the fade is that tells a cut edge, and the chevron on it: its width, its depth and the distance of its tip from the menu's edge.
const CUT_FADE: f32 = 16.0;
const CHEVRON: (f32, f32, f32) = (8.0, 4.0, 7.0);

/// Draws what tells that the list goes on, over the menu that has just been painted in `bounds`: at each edge where rows are cut off (`cuts_of`) the menu's own ground fades in over the rows that
/// are cut, and a chevron stands in the fade, pointing the way the list goes. Nothing takes a press: the rows under it are pressed as they were.
pub(super) fn paint_cuts(rows: &Rows, bounds: Bounds<Pixels>, window: &mut Window, cx: &mut App) {
    let pad = f32::from(window.rem_size()) / 4.0;
    let cuts = {
        let rows = rows.borrow();
        if rows.is_empty() {
            return;
        }
        cuts_of(&rows, Box4::of(bounds), pad)
    };
    if !cuts.above && !cuts.below {
        return;
    }
    let library = gpui_kit::component::Theme::global(cx);
    let ground = library.popover;
    let ink = gpui_kit::Hsla { a: library.popover_foreground.a * 0.6, ..library.popover_foreground };
    let corner = popup_radius();
    let middle = bounds.origin.x + bounds.size.width / 2.0;
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        for (above, cut) in [(true, cuts.above), (false, cuts.below)] {
            if !cut {
                continue;
            }
            let fade = Bounds::new(
                point(bounds.origin.x, if above { bounds.origin.y } else { bounds.bottom() - gpui_kit::px(CUT_FADE) }),
                gpui_kit::size(bounds.size.width, gpui_kit::px(CUT_FADE)),
            );
            let (from, to) = if above { (ground, design::fade(ground, 0.0)) } else { (design::fade(ground, 0.0), ground) };
            let ramp = gpui_kit::linear_gradient(180.0, gpui_kit::linear_color_stop(from, 0.0), gpui_kit::linear_color_stop(to, 1.0));
            let (round, square) = (corner, gpui_kit::px(0.0));
            let corners = if above {
                Corners { top_left: round, top_right: round, bottom_left: square, bottom_right: square }
            } else {
                Corners { top_left: square, top_right: square, bottom_left: round, bottom_right: round }
            };
            window.paint_quad(gpui_kit::fill(fade, ramp).corner_radii(corners));
            let (across, deep, from_edge) = (gpui_kit::px(CHEVRON.0 / 2.0), gpui_kit::px(CHEVRON.1), gpui_kit::px(CHEVRON.2));
            let (tip, base) = if above { (bounds.origin.y + from_edge, bounds.origin.y + from_edge + deep) } else { (bounds.bottom() - from_edge, bounds.bottom() - from_edge - deep) };
            let mut chevron = PathBuilder::stroke(gpui_kit::px(1.5));
            chevron.move_to(point(middle - across, base));
            chevron.line_to(point(middle, tip));
            chevron.line_to(point(middle + across, base));
            if let Ok(chevron) = chevron.build() {
                window.paint_path(chevron, ink);
            }
        }
    });
}

/// The most commands a group of a menu has: one to four, as Cursor's menus have them. A group that has more is cut into groups of about the same size (`balanced`).
pub const MOST_IN_A_GROUP: usize = 4;

/// What stands in each group when `items` are put in groups: by the number each was given (the order inside a group is kept), a number that has no item is no group, and a line that
/// would stand alone between two hairlines joins a neighbour that has room (`stand_together`).
pub fn in_groups<T>(mut items: Vec<(u8, T)>) -> Vec<Vec<T>> {
    items.sort_by_key(|(group, _)| *group);
    let mut groups: Vec<Vec<T>> = Vec::new();
    let mut last = None;
    for (group, item) in items {
        if last != Some(group) {
            groups.push(Vec::new());
            last = Some(group);
        }
        if let Some(open) = groups.last_mut() {
            open.push(item);
        }
    }
    stand_together(groups)
}

/// A group of one line that is not the last stands in the group before it, or else in the one after it, where that one has room: three lines of a menu with a lone one between two hairlines
/// read as stripes, and Cursor's menus have no lone line but the one that ends the menu. The last group is neither joined nor joined to: it is where the lines that close stand, alone.
fn stand_together<T>(mut groups: Vec<Vec<T>>) -> Vec<Vec<T>> {
    let mut at = 0;
    while at + 1 < groups.len() {
        if groups[at].len() != 1 {
            at += 1;
            continue;
        }
        let before = at.checked_sub(1).filter(|before| groups[*before].len() < MOST_IN_A_GROUP);
        let after = (at + 2 < groups.len()).then_some(at + 1).filter(|after| groups[*after].len() < MOST_IN_A_GROUP);
        match (before, after) {
            (Some(before), _) => {
                let lone = groups.remove(at);
                groups[before].extend(lone);
            }
            (None, Some(_)) => {
                let lone = groups.remove(at);
                groups[at].splice(0..0, lone);
            }
            (None, None) => at += 1,
        }
    }
    groups
}

/// Groups of `most` or fewer for a group of `count` things, the first ones taking the extra when it does not come out even: 5 is 3 and 2, 7 is 4 and 3, 9 is 3, 3 and 3.
pub fn balanced(count: usize, most: usize) -> Vec<usize> {
    let most = most.max(1);
    let parts = count.div_ceil(most).max(1);
    (0..parts).map(|part| count / parts + usize::from(part < count % parts)).filter(|size| *size > 0).collect()
}

/// A menu with its lines put in groups: `items` by the number of the group each stands in (see `in_groups`), with `.separator()` between two groups, which is where the
/// line is drawn (`paint_rules`). A menu that takes its lines from several places puts each with the number of its group, and the lines stand together whichever place they came
/// from; the destructive group is the last number.
pub fn grouped(mut menu: PopupMenu, items: Vec<(u8, PopupMenuItem)>) -> PopupMenu {
    for (at, group) in in_groups(items).into_iter().enumerate() {
        if at > 0 {
            menu = menu.separator();
        }
        for item in group {
            menu = menu.item(item);
        }
    }
    menu
}

/// The line between two parts of a popup that is not a menu of the library (the model menu has its own surface): the same one point in the same quiet tone as the menus' lines,
/// from side to side of what it is laid in. The caller keeps the room round it.
pub fn menu_rule_line(theme: &Theme) -> Div {
    div().w_full().h(gpui_kit::px(1.0)).bg(design::menu_rule(design::fill(theme, Tone::Floating), theme.text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(top: f32, height: f32) -> Box4 {
        Box4 { left: 12.0, top, right: 224.0, bottom: top + height }
    }

    const MENU: Box4 = Box4 { left: 0.0, top: 0.0, right: 236.0, bottom: 400.0 };

    #[test]
    fn a_line_stands_half_way_between_two_rows_a_separator_apart() {
        // Rows of 30 with the library's gap of 2 between them, and a separator (10) between the second and the third.
        let rows = [row(4.0, 30.0), row(36.0, 30.0), row(76.0, 30.0), row(108.0, 30.0)];
        let spans = rule_spans(&rows, MENU, 1.0);
        assert_eq!(spans, vec![Span { left: 12.0, right: 224.0, y: 70.5 }]);
    }

    #[test]
    fn rows_one_gap_apart_have_no_line_between_them() {
        let rows = [row(4.0, 30.0), row(36.0, 30.0), row(68.0, 30.0)];
        assert!(rule_spans(&rows, MENU, 1.0).is_empty());
    }

    #[test]
    fn a_row_of_the_library_between_two_of_ours_is_no_separator() {
        // A row of its own is 26 high with a gap of 2 on each side: thirty between the boxes.
        let rows = [row(4.0, 30.0), row(66.0, 30.0)];
        assert!(rule_spans(&rows, MENU, 1.0).is_empty());
    }

    #[test]
    fn the_order_the_rows_were_told_in_does_not_matter() {
        let told = [row(76.0, 30.0), row(4.0, 30.0), row(36.0, 30.0)];
        assert_eq!(rule_spans(&told, MENU, 1.0).len(), 1);
    }

    #[test]
    fn a_row_that_is_shorter_than_the_librarys_stands_in_the_middle_of_its_box() {
        // Rows of 20 are boxed in 26, three points more on each side: the boxes of the first two are 4 to 30 and 32 to 58, the third's is 68 to 94, a separator after the second.
        let rows = [row(7.0, 20.0), row(35.0, 20.0), row(71.0, 20.0)];
        let spans = rule_spans(&rows, MENU, 1.0);
        assert_eq!(spans, vec![Span { left: 12.0, right: 224.0, y: 62.5 }], "the pair that is a separator apart has its line, half way between the two boxes, and the pair that is a gap apart has none");
    }

    #[test]
    fn a_menu_that_shows_every_row_whole_has_no_cut_and_a_cut_edge_is_told_by_the_rows_beyond_it() {
        let menu = Box4 { left: 0.0, top: 0.0, right: 200.0, bottom: 100.0 };
        let row = |top: f32| Box4 { left: 8.0, top, right: 192.0, bottom: top + 26.0 };
        // Rows that stand between the room the library leaves at the top and at the foot: no cut.
        assert_eq!(cuts_of(&[row(4.0), row(32.0), row(70.0)], menu, 4.0), Cuts { above: false, below: false });
        // A row whose foot is under the menu's: the list goes on below. One whose top is over it: it goes on above.
        assert_eq!(cuts_of(&[row(4.0), row(60.0), row(88.0)], menu, 4.0), Cuts { above: false, below: true });
        assert_eq!(cuts_of(&[row(-30.0), row(-2.0), row(40.0)], menu, 4.0), Cuts { above: true, below: false });
        assert_eq!(cuts_of(&[row(-14.0), row(40.0), row(88.0)], menu, 4.0), Cuts { above: true, below: true });
    }

    #[test]
    fn a_row_of_a_submenu_beside_the_menu_is_no_cut_of_it() {
        let menu = Box4 { left: 0.0, top: 0.0, right: 200.0, bottom: 100.0 };
        let beside = Box4 { left: 204.0, top: 90.0, right: 400.0, bottom: 116.0 };
        assert_eq!(cuts_of(&[beside], menu, 4.0), Cuts::default());
    }

    #[test]
    fn rows_beside_the_menu_are_not_part_of_it() {
        // A submenu's rows stand to the right of the menu with a separator of their own: no line is drawn in this menu for them.
        let beside = Box4 { left: 260.0, top: 76.0, right: 460.0, bottom: 106.0 };
        let rows = [row(4.0, 30.0), row(36.0, 30.0), beside];
        assert!(rule_spans(&rows, MENU, 1.0).is_empty());
    }

    #[test]
    fn the_room_of_a_separator_grows_with_the_rems_of_the_window() {
        // At 125 per cent the gaps and margins are a quarter more, the stroke is the same two points: 4 * 2.5 + 2.
        assert_eq!(rule_block(1.0), 10.0);
        assert_eq!(rule_block(1.25), 12.0);
        let rows = [row(4.0, 30.0), row(46.0, 30.0)];
        assert_eq!(rule_spans(&rows, MENU, 1.25).len(), 1);
        assert!(rule_spans(&rows, MENU, 1.0).is_empty(), "the same rows are too far apart for a window at 100 per cent");
    }

    #[test]
    fn lines_are_sorted_into_groups_by_their_number_and_keep_their_order_within_one() {
        let groups = in_groups(vec![(2, "copy id"), (0, "open"), (1, "rename"), (2, "copy command"), (0, "open in terminal"), (4, "archive")]);
        assert_eq!(groups, [vec!["open", "open in terminal", "rename"], vec!["copy id", "copy command"], vec!["archive"]], "a number that nobody uses is no empty group");
        assert!(in_groups(Vec::<(u8, &str)>::new()).is_empty());
    }

    #[test]
    fn a_lone_line_joins_the_group_before_it_or_after_it_where_there_is_room_and_the_last_group_stays_alone() {
        // Before it, when that has room.
        assert_eq!(in_groups(vec![(0, "a"), (0, "b"), (0, "c"), (1, "new section"), (2, "close")]), [vec!["a", "b", "c", "new section"], vec!["close"]]);
        // After it, when the one before is full: two lone lines in a row make one group of two.
        assert_eq!(in_groups(vec![(0, "a"), (0, "b"), (0, "c"), (0, "d"), (1, "to project"), (2, "new section"), (3, "close")]), [vec!["a", "b", "c", "d"], vec!["to project", "new section"], vec!["close"]]);
        // The first group, when it is one line, joins the next.
        assert_eq!(in_groups(vec![(0, "open"), (1, "x"), (1, "y"), (2, "close")]), [vec!["open", "x", "y"], vec!["close"]]);
        // A lone line with no room on either side stays where it is.
        assert_eq!(
            in_groups(vec![(0, "a"), (0, "b"), (0, "c"), (0, "d"), (1, "e"), (2, "f"), (2, "g"), (2, "h"), (2, "i"), (3, "close")]),
            [vec!["a", "b", "c", "d"], vec!["e"], vec!["f", "g", "h", "i"], vec!["close"]]
        );
        // The last group is never joined, however small, and nothing joins it: the lines that close stand apart.
        assert_eq!(in_groups(vec![(0, "a"), (0, "b"), (1, "close")]), [vec!["a", "b"], vec!["close"]]);
        assert_eq!(in_groups(vec![(0, "only")]), [vec!["only"]]);
        // A row of lone lines gathers in twos and threes, and no group is more than the most.
        let lone: Vec<(u8, u8)> = (0..9).map(|at| (at, at)).collect();
        let groups = in_groups(lone);
        assert_eq!(groups.iter().map(Vec::len).sum::<usize>(), 9);
        assert!(groups.iter().all(|group| group.len() <= MOST_IN_A_GROUP), "{groups:?}");
        assert_eq!(groups.last().map(Vec::len), Some(1), "the last stays alone: {groups:?}");
    }

    #[test]
    fn a_long_group_is_cut_into_groups_of_about_the_same_size_and_none_is_longer_than_the_most() {
        assert_eq!(balanced(0, 4), Vec::<usize>::new());
        assert_eq!(balanced(1, 4), [1]);
        assert_eq!(balanced(4, 4), [4]);
        assert_eq!(balanced(5, 4), [3, 2], "five lines are not four and one");
        assert_eq!(balanced(9, 4), [3, 3, 3]);
        assert_eq!(balanced(13, 4), [4, 3, 3, 3]);
        for count in 1..60 {
            let sizes = balanced(count, MOST_IN_A_GROUP);
            assert_eq!(sizes.iter().sum::<usize>(), count);
            assert!(sizes.iter().all(|size| (1..=MOST_IN_A_GROUP).contains(size)), "{count}: {sizes:?}");
            assert!(sizes.iter().max().unwrap() - sizes.iter().min().unwrap() <= 1, "{count}: {sizes:?}");
        }
        assert_eq!(balanced(7, 0), [1; 7], "a most of none is one");
    }
}
