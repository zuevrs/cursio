//! The rows of a change as a card of the review draws them: a line of it, or a pair of lines side by side, and the body that holds them.
//!
//! A line that is wider than the body goes on in the rows under its first (`wrap`, b5173), so a long line is read to its end; the lines that are far from what is seen are stood for by a gap
//! of their height (`near`), which is the sum of the rows that they take. A change of more than `MOST_DRAWN` lines is drawn to there, with a row that says how many are not and the button
//! that draws the rest (b5170). The numbers of a line pick it, and Shift picks the lines between two (b5175: `pick`); a click on its text still opens the place for a comment.

use super::*;

/// How wide the two numbers of a line and its sign are in the unified view, and how much room the text has to the right of its end: the width of what is not the text.
const NUMBER: f32 = 40.0;
const SIGN: f32 = 16.0;
const TEXT_RIGHT: f32 = 12.0;
/// The same in the split view, for one half of a row (a half also has the line between the halves, a point wide).
const HALF_NUMBER: f32 = 38.0;
const HALF_SIGN: f32 = 14.0;
const HALF_RIGHT: f32 = 8.0;
/// What the card of the change takes of its width with its two borders.
const CARD_EDGES: f32 = 2.0;
/// How wide the stripe is that stands on the left of a line that is picked.
const RAIL: f32 = 2.0;

/// What the usual view keeps of how it is drawn while the change is looked at, for the three things that a long change needs: the rest of it past the first `MOST_DRAWN` lines (b5170),
/// the rows that each line takes at the width of the body (b5173) and the lines that were picked by their numbers (b5175). A change that is read again and is not the same lets go of
/// what was picked and counted (`forget`).
#[derive(Default)]
pub(super) struct Draw {
    /// `Show the rest` was pressed: the lines past the first `MOST_DRAWN` are drawn too.
    pub(super) rest: bool,
    /// How many rows each line takes, for the width of the body that was last drawn.
    pub(super) wraps: std::cell::RefCell<wrap::Memo>,
    /// The lines that were picked by the numbers of a line, and whether the press that began the pick is still down: moving over other lines then goes on with it.
    pub(super) pick: Option<pick::Pick>,
    pub(super) dragging: bool,
    /// Where the block of each piece began in the window when the card was last painted (`top_mark`), for `n`, `p` and `z`: a block that was not painted has none (NaN).
    pub(super) tops: std::rc::Rc<std::cell::RefCell<Vec<f32>>>,
    /// How long what was drawn is, in design points, as far as the heights are known: a card whose change is taller than the list has the track of marks along its edge.
    pub(super) length: std::cell::Cell<f32>,
}

impl Draw {
    /// What was counted and picked is of lines that are not those that are shown now. The rest that was asked for stays: it is a word about the file, not about its lines.
    pub(super) fn forget(&mut self) {
        self.pick = None;
        self.dragging = false;
        self.wraps.get_mut().forget();
    }

    /// The most lines that the body draws now.
    pub(super) fn most(&self) -> usize {
        if self.rest { usize::MAX } else { MOST_DRAWN }
    }
}

/// What a row of a line is drawn in: the font of the code and its size, and the columns that the text of a line is broken at (`wrap`; 0 is no breaking).
#[derive(Clone, Copy)]
pub(super) struct Face<'a> {
    pub(super) mono: &'a SharedString,
    pub(super) size: f32,
    pub(super) columns: usize,
}

/// How tall a line of a change is, by the size of its text, and how large its numbers are: 20 points and 11 at the 12 of the usual size, the line and the numbers of the diff of the
/// editor that Cursor carries.
const ROW_OF_SIZE: f32 = 20.0 / 12.0;
const NUMBERS_OF_SIZE: f32 = 11.0 / 12.0;

/// A length kept to the half point, as every edge of the window is, so that the rows of a long change stand on whole pixels one after the other.
fn on_half_points(points: f32) -> f32 {
    (points * 2.0).round() / 2.0
}

impl Face<'_> {
    /// How tall one line of text is, with its air.
    pub(super) fn row(&self) -> f32 {
        on_half_points(self.size * ROW_OF_SIZE)
    }

    /// How large the numbers of a line are: a point under its text at the usual size.
    pub(super) fn numbers(&self) -> f32 {
        on_half_points(self.size * NUMBERS_OF_SIZE)
    }
}

/// What the body of the usual view is made from.
pub(super) struct Plain<'a> {
    pub(super) shown: &'a diff::Diff,
    /// The comments of this file, with their places in the list of the review.
    pub(super) here: &'a [(usize, &'a diff::Comment)],
    /// The findings of the reviews that stand under a line of this change: the piece, the line of it and the finding (`finding_view`).
    pub(super) finds: &'a [(usize, usize, super::finding_view::Placed)],
    pub(super) target: Target,
    pub(super) words: &'a str,
    pub(super) mono: &'a SharedString,
    pub(super) size: f32,
    /// How wide the overlay is, and how tall the list that holds the cards.
    pub(super) area: (f32, f32),
    /// Where the eye is in this card's body: how far down the top of the list is, and how tall the list is (`pile_view_of`), in design points.
    pub(super) seen: (f32, f32),
}

/// The colour of a line's side as a sign, its ground, and the ground while it is pointed at.
fn tones(line: &diff::Line, theme: Theme) -> (&'static str, Option<gpui_kit::Hsla>, Option<gpui_kit::Hsla>, gpui_kit::Hsla) {
    let (rest, under) = theme.line_wash();
    match line.side {
        diff::Side::Added => ("+", Some(theme.diff_add()), Some(theme.diff_tint(true).opacity(theme.diff_wash(rest))), theme.diff_tint(true).opacity(theme.diff_wash(under))),
        diff::Side::Removed => ("\u{2212}", Some(theme.diff_del()), Some(theme.diff_tint(false).opacity(theme.diff_wash(rest))), theme.diff_tint(false).opacity(theme.diff_wash(under))),
        diff::Side::Context | diff::Side::Note => (" ", None, None, theme.pill_hover),
    }
}

impl Workspace {
    /// How many columns of the code font go along the text of a line in the usual view at this width of the overlay: what is left of a row when its numbers, its sign and
    /// the edge of the card are taken (a half of the width for the split view), by the width of one letter.
    fn peek_columns(&self, window: &Window, mono: &SharedString, size: f32, width: f32, split: bool) -> usize {
        let room = if split {
            (width - CARD_EDGES) / 2.0 - (HALF_NUMBER + HALF_SIGN + HALF_RIGHT + 1.0)
        } else {
            width - CARD_EDGES - (2.0 * NUMBER + SIGN + TEXT_RIGHT)
        };
        wrap::columns_along(room, wrap::letter(window, mono, size))
    }

    /// The card that the row now being built is for.
    fn peek_card_drawn(&self) -> usize {
        self.files.card.pile.as_ref().map_or(0, |pile| pile.drawing.get())
    }

    /// Whether the card that a row was built for is the current one. A press that picks lines goes on only over the rows of the card it began in: the numbers it holds are that card's, and a
    /// row of another card has numbers of its own.
    fn peek_card_is_current(&self, card: usize) -> bool {
        self.files.card.pile.as_ref().is_none_or(|pile| pile.at == card)
    }

    /// Whether the line `at` is picked out: by its numbers, or by Command-A (the lines that are no lines of a file, the notes, are neither).
    fn peek_picked(&self, at: (usize, usize)) -> bool {
        self.files.card.peek.as_ref().is_some_and(|peek| peek.all || peek.draw.pick.is_some_and(|pick| pick.has(at)))
    }

    /// The numbers of a line, as the place that picks it: a press picks the line, and with Shift the lines from the one that was picked to it, and moving over the lines with the
    /// press down goes on with it. The press is the numbers' and not the row's, so the row's click (a comment on the line) does not follow it.
    fn peek_gutter(&self, id: (&'static str, usize), gutter: gpui_kit::Div, at: Option<(usize, usize)>, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Some(at) = at else { return gutter.into_any_element() };
        let name = format!("{}-{}-{}", id.0, at.0, at.1);
        let numbers = gutter
            .id(id)
            .cursor_pointer()
            .map(|numbers| crate::controls::fade_fill(numbers, theme.pill_hover))
            // The line under the label is made as it is drawn: the key that copies is Command-C on a Mac and Ctrl+C on a PC (`pick::copy_keys`).
            .tooltip(widgets::tip_rows_of(
                vec![(SharedString::from(tr!("Pick this line")), None)],
                Some(SharedString::from(tr_f!("Shift-click picks the lines between, {keys} copies them", keys = pick::copy_keys()))),
                theme,
            ))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    this.peek_pick(at, event.modifiers.shift, cx);
                }),
            );
        probe::named(numbers, move || name).into_any_element()
    }

    /// One line of a change: where it was, where it is, and what it says; in as many rows as its text takes. A click on its text opens the place for a comment, a press on its
    /// numbers picks it. `click` is the piece and the line that these are about: a line that was opened around the pieces (see `more`) is no line of a piece and has none.
    pub(super) fn line_row(
        &self,
        id: (&'static str, usize),
        click: Option<(usize, usize)>,
        line: &diff::Line,
        face: Face<'_>,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let theme = self.theme;
        let card = self.peek_card_drawn();
        let (sign, tint, ground, hovered) = tones(line, theme);
        let at = click.filter(|_| line.side != diff::Side::Note);
        let picked = at.is_some_and(|at| self.peek_picked(at));
        let ground = if picked { Some(picked_ground(ground, theme)) } else { ground };
        let row = face.row();
        let number = |at: Option<usize>| {
            div()
                .w(px(NUMBER))
                .flex_none()
                .pr(px(8.0))
                .flex()
                .justify_end()
                .text_size(px(face.numbers()))
                .text_color(theme.text_faint)
                .child(at.map(|at| at.to_string()).unwrap_or_default())
        };
        let gutter = self.peek_gutter(
            ("peek-gutter", id.1),
            div()
                .flex_none()
                .h(px(row))
                .flex()
                .items_center()
                .child(number(line.old))
                .child(number(line.new))
                .child(div().w(px(SIGN)).flex_none().text_color(tint.unwrap_or(theme.text_faint)).child(sign)),
            at,
            cx,
        );
        div()
            .id(id)
            .flex_none()
            .w_full()
            .relative()
            .flex()
            .items_start()
            .font_family(face.mono.clone())
            .text_size(px(face.size))
            .when_some(ground, |row, ground| row.bg(ground))
            .when_some(at, |row, (hunk_ix, line_ix)| {
                row.cursor_pointer()
                    .when(!picked, |row| crate::controls::fade_fill_over(row, ground.unwrap_or_else(gpui_kit::transparent_black), hovered))
                    .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.comment_on(hunk_ix, line_ix, window, cx)))
                    .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                        if event.dragging() && this.peek_card_is_current(card) {
                            this.peek_pick_over((hunk_ix, line_ix), cx);
                        }
                    }))
            })
            .when(picked, |row| row.child(rail(theme)))
            .child(gutter)
            .child(find::in_cell(
                div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().pr(px(TEXT_RIGHT)).text_color(if tint.is_some() { theme.text } else { theme.text_dim }),
                &line.text,
                (face.columns, row),
                // The words of the find that stand in this line (b3573); a line that was opened around the pieces has no place in a piece and none.
                click.map(|at| (at, self.peek_find_row(at, &line.text))),
                theme,
            ))
    }

    /// `line_row` with the name that the scripts click it by.
    fn diff_line(&self, (hunk_ix, line_ix, flat): (usize, usize, usize), line: &diff::Line, face: Face<'_>, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let row = self.line_row(("peek-line", flat), Some((hunk_ix, line_ix)), line, face, cx);
        probe::named(row, move || format!("peek-line-{hunk_ix}-{line_ix}")).into_any_element()
    }

    /// Side-by-side row for a pair of lines when `diff_view == DiffView::Split`. `opened`: it is a line that was opened around the pieces (see `more`), which is
    /// no line of a piece: it takes no click, `hunk_ix` is not a piece, and the number that stands for its place in the piece is its line in the file. A half whose line goes on in
    /// more rows than the other's is as tall as the row, and the other half's ground goes down to its foot.
    pub(super) fn split_diff_line(
        &self,
        (hunk_ix, opened): (usize, bool),
        flat: usize,
        left_side: Option<(usize, &diff::Line)>,
        right_side: Option<(usize, &diff::Line)>,
        face: Face<'_>,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let card = self.peek_card_drawn();
        let row = face.row();
        let ids = if opened { ("peek-ctx-l", "peek-ctx-r", "peek-ctx-row") } else { ("peek-split-l", "peek-split-r", "peek-split-row") };
        let mut cell = |side: Option<(usize, &diff::Line)>, is_right: bool| {
            let Some((line_ix, line)) = side else {
                return div().flex_1().min_w_0().min_h(px(row)).when(is_right, |d| d.border_l_1().border_color(theme.overlay_border)).into_any_element();
            };
            let (sign, tint, ground, hovered) = tones(line, theme);
            let at = (!opened && line.side != diff::Side::Note).then_some((hunk_ix, line_ix));
            let picked = at.is_some_and(|at| self.peek_picked(at));
            let ground = if picked { Some(picked_ground(ground, theme)) } else { ground };
            let num = if is_right { line.new } else { line.old };
            let gutter = self.peek_gutter(
                (if is_right { "peek-gutter-r" } else { "peek-gutter-l" }, flat),
                div()
                    .flex_none()
                    .h(px(row))
                    .flex()
                    .items_center()
                    .child(
                        div()
                            .w(px(HALF_NUMBER))
                            .flex_none()
                            .pr(px(6.0))
                            .flex()
                            .justify_end()
                            .text_size(px(face.numbers()))
                            .text_color(theme.text_faint)
                            .child(num.map(|n| n.to_string()).unwrap_or_default()),
                    )
                    .child(div().w(px(HALF_SIGN)).flex_none().text_color(tint.unwrap_or(theme.text_faint)).child(sign)),
                at,
                cx,
            );
            let half = div()
                .id((if is_right { ids.1 } else { ids.0 }, flat))
                .flex_1()
                .min_w_0()
                .relative()
                .flex()
                .items_start()
                .font_family(face.mono.clone())
                .text_size(px(face.size))
                .when(is_right, |d| d.border_l_1().border_color(theme.overlay_border))
                .when_some(ground, |d, g| d.bg(g))
                .when_some(at, |d, (hunk_ix, line_ix)| {
                    d.cursor_pointer()
                        .when(!picked, |d| crate::controls::fade_fill_over(d, ground.unwrap_or_else(gpui_kit::transparent_black), hovered))
                        .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| this.comment_on(hunk_ix, line_ix, window, cx)))
                        .on_mouse_move(cx.listener(move |this, event: &MouseMoveEvent, _, cx| {
                            if event.dragging() && this.peek_card_is_current(card) {
                                this.peek_pick_over((hunk_ix, line_ix), cx);
                            }
                        }))
                })
                .when(picked, |d| d.child(rail(theme)))
                .child(gutter)
                .child(find::in_cell(
                    div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().pr(px(HALF_RIGHT)).text_color(if tint.is_some() { theme.text } else { theme.text_dim }),
                    &line.text,
                    (face.columns, row),
                    // The words of the find that stand in this line (b3573); a line that was opened around the pieces is no line of the change and has none.
                    (!opened).then(|| ((hunk_ix, line_ix), self.peek_find_row((hunk_ix, line_ix), &line.text))),
                    theme,
                ));
            if !is_right || left_side.is_none() {
                probe::named(half, move || if opened { format!("peek-context-{line_ix}") } else { format!("peek-line-{hunk_ix}-{line_ix}") }).into_any_element()
            } else {
                half.into_any_element()
            }
        };
        div().id((ids.2, flat)).flex_none().w_full().flex().child(cell(left_side, false)).child(cell(right_side, true)).into_any_element()
    }

    /// The row under the lines that are drawn when more are not: how many, and the button that draws them (b5170).
    fn rest_row(&self, not_drawn: usize, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        // The count is told as the head tells its own (`+1,800`), with the commas, so that two numbers of one change are written one way.
        let said = tr_n!(not_drawn, "{shown} more line is not drawn.", "{shown} more lines are not drawn.", shown = crate::import::grouped(not_drawn));
        probe::named(
            div()
                .flex_none()
                .w_full()
                .h(px(controls::ROW))
                .mt(px(10.0))
                .px(px(controls::MD))
                .flex()
                .items_center()
                .gap(px(controls::SM))
                .bg(theme.chip)
                .child(div().min_w_0().truncate().text_size(px(SECOND)).text_color(theme.text_dim).child(SharedString::from(said)))
                .child(div().flex_1())
                .child(probe::named(
                    small_button("peek-show-rest", tr!("Show the rest"), true, theme)
                        .tooltip(widgets::tip(tr!("Show the rest"), Some(tr!("A long change takes longer to draw and to scroll")), None, theme))
                        .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.peek_show_rest(cx))),
                    || "peek-show-rest".to_string(),
                )),
            || "peek-rest".to_string(),
        )
        .into_any_element()
    }

    /// The row under the head of a file that was renamed (b5168): `Renamed from` and the path it had, whole, told as the Changes list tells a path (the name, and quietly its folders).
    /// The head holds both paths in what room it has and cuts each of them (`fit_rename`), so a person who wants to know what the file was called, and in which folder, reads it here
    /// and not from a tip. None for a file that was not renamed.
    pub(super) fn peek_renamed_strip(&self, path: &str, from: Option<&str>, mono: &SharedString) -> Option<gpui_kit::AnyElement> {
        let old = from.filter(|old| *old != path)?;
        let theme = self.theme;
        let (folders, name) = fit_path(old, usize::MAX);
        Some(
            probe::named(
                div()
                    .flex_none()
                    .w_full()
                    .h(px(controls::ROW))
                    .px(px(controls::MD))
                    .flex()
                    .items_center()
                    .gap(px(controls::SM))
                    .bg(theme.chip)
                    .child(div().flex_none().text_size(px(SECOND)).text_color(theme.text_dim).child(tr!("Renamed from")))
                    .child(
                        super::super::name_and_rest::name_and_rest(
                            SECOND,
                            6.0,
                            (SharedString::from(name), theme.text, gpui_kit::FontWeight::NORMAL),
                            Some(folders).filter(|folders| !folders.is_empty()).map(|folders| (SharedString::from(folders), theme.text_faint)),
                            ("peek-renamed-strip-from", 0),
                        )
                        .font_family(mono.clone()),
                    ),
                || "peek-renamed-strip".to_string(),
            )
            .into_any_element(),
        )
    }

    /// `Show the rest`: every line of the change is drawn, and the find looks in all of them.
    pub(super) fn peek_show_rest(&mut self, cx: &mut Context<Self>) {
        let Some(peek) = self.files.card.peek.as_mut() else { return };
        if peek.draw.rest {
            return;
        }
        peek.draw.rest = true;
        peek.find.draws_all(&peek.state);
        cx.notify();
    }

    /// The rows of the usual view of a change that is shown: for each piece its head and its lines (a pair of lines in the split view), what was opened around it and the comments on its
    /// lines; the track of marks along the edge; and, where the change was cut, the row that says so. The rows far from what is seen are stood for by a gap (`near`).
    pub(super) fn peek_plain_body(&self, peek: &Peek, plain: Plain<'_>, window: &Window, cx: &mut Context<Self>) -> (Vec<gpui_kit::AnyElement>, Option<gpui_kit::Div>) {
        let theme = self.theme;
        let Plain { shown, here, finds, target, words, mono, size, area: (area_w, _), seen } = plain;
        let split = self.config.diff_view == crate::config::DiffView::Split;
        let face = Face { mono, size, columns: self.peek_columns(window, mono, size, area_w, split) };
        let row = face.row();
        let mut wraps = peek.draw.wraps.borrow_mut();
        peek.draw.tops.borrow_mut().clear();
        let tall = wraps.tall(face.columns, shown);
        let opened = peek.more.plan(shown);
        let extra: Vec<usize> = opened.as_ref().map(more::Plan::rows).unwrap_or_default();
        let most = peek.draw.most();
        // Where along the change the lines that were put in and taken out are: a track at its edge shows it at a glance.
        let marks = Some(ticks(&row_marks_tall(&shown.hunks, split, most, &extra, tall))).filter(|along| !along.is_empty()).map(|along| probe::named(marker_track(&along, theme), || "peek-diff-markers".to_string()));
        let total: usize = shown.hunks.iter().map(|hunk| hunk.lines.len()).sum();
        let (mut left, mut drawn) = (most, 0);
        let mut flat = 0;
        let mut put = vec![false; here.len()];
        // Which findings were drawn under their line: a line that is not drawn (cut off, or hidden as whitespace) leaves its finding to the end.
        let mut stood = vec![false; finds.len()];
        let mut blocks: Vec<gpui_kit::AnyElement> = Vec::new();
        let block = || div().flex_none().w_full().flex().flex_col();
        let mut column = block();
        // Where the next row stands in the body, as far as the heights are known (`near`).
        let mut y = 0.0_f32;
        // A change that is no more than whitespace says so before its first piece, inside the first block, so that the blocks stay the pieces one for one.
        if only_whitespace(shown) {
            column = column.child(probe::named(said(tr!(ONLY_WHITESPACE), theme), || "peek-only-whitespace".to_string()));
            y += near::SAID;
        }
        // With the differences of whitespace at the edges of a line hidden (`W`), how each line of each piece is drawn, and a line under the first that says how many are not.
        let kinds: Vec<Vec<trim::Drawn>> = if self.files.card.ignore_trim { shown.hunks.iter().map(|hunk| trim::drawn(&hunk.lines)).collect() } else { Vec::new() };
        let not_drawn: usize = kinds.iter().map(|kinds| trim::hidden(kinds)).sum();
        if not_drawn > 0 {
            let said_of = tr_n!(not_drawn, "{n} line that differs in whitespace only is hidden: W shows it", "{n} lines that differ in whitespace only are hidden: W shows them");
            column = column.child(probe::named(said(said_of, theme), || "peek-trim-hidden".to_string()));
        }
        // The rows are of the height of the lines that they hold, so the ones that are far from what is seen are not built: a gap of their height stands for them (`near`).
        let nearby = self.peek_near(peek, seen, !kinds.is_empty() || !here.is_empty() || !finds.is_empty());
        let mut cut = false;
        for (hunk_ix, hunk) in shown.hunks.iter().enumerate() {
            if let Some(plan) = opened.as_ref() {
                let (stretch, lines) = self.peek_stretch(plan, hunk_ix, split, face, cx);
                y += lines as f32 * row;
                if hunk_ix == 0 && !stretch.is_empty() {
                    // The first piece has nothing over it to be set apart from but what was opened over it.
                    column = column.child(block().pb(px(10.0)).children(stretch));
                } else {
                    column = column.children(stretch);
                }
            }
            column = column.child(self.hunk_head(hunk_ix, hunk, mono, (target, words), window, cx));
            y += controls::ROW + if hunk_ix == 0 { 0.0 } else { 10.0 };
            // How this piece's lines are drawn with the differences of whitespace hidden: empty where nothing is, and the lines are as git gave them.
            let hidden_here = kinds.get(hunk_ix).map(Vec::as_slice).unwrap_or_default();
            let copies = trim::copies(&hunk.lines, hidden_here);
            let (taken, whole) = if split {
                let pairs = split_pairs(&hunk.lines);
                let (rows, held) = pairs_within(&pairs, left);
                let all = pairs.len();
                let heights: Vec<usize> = pairs
                    .iter()
                    .take(rows)
                    .map(|(old, new)| [old, new].into_iter().flatten().map(|(ix, _)| wrap::rows_of(tall, hunk_ix, *ix)).max().unwrap_or(1))
                    .collect();
                let built = nearby.map_or(0..rows, |view| near::rows_near(view, y, &heights, row));
                if built.start > 0 {
                    column = column.child(near::stand_in(heights[..built.start].iter().sum(), row));
                    flat += built.start;
                }
                for (left_side, right_side) in pairs.into_iter().take(built.end).skip(built.start) {
                    let (drawn_left, drawn_right) = (trim::cell(hidden_here, &copies, left_side), trim::cell(hidden_here, &copies, right_side));
                    if drawn_left.is_none() && drawn_right.is_none() {
                        continue;
                    }
                    column = column.child(self.split_diff_line((hunk_ix, false), flat, drawn_left, drawn_right, face, cx));
                    flat += 1;
                    for (line_at, line) in [left_side, right_side].into_iter().flatten() {
                        if peek.writing.as_ref().is_some_and(|anchor| anchor.is_on(&peek.path, line)) {
                            column = column.child(self.comment_composer(cx));
                        }
                        for (at, (ix, comment)) in here.iter().enumerate() {
                            if !put[at] && comment.is_on(&peek.path, line) {
                                put[at] = true;
                                column = column.child(self.comment_row(*ix, comment, cx));
                            }
                        }
                        for (at, (_, _, one)) in finds.iter().enumerate().filter(|(_, (hunk, at, _))| *hunk == hunk_ix && *at == line_at) {
                            if !stood[at] {
                                stood[at] = true;
                                column = column.child(self.finding_row(one, cx));
                            }
                        }
                    }
                }
                if built.end < rows {
                    column = column.child(near::stand_in(heights[built.end..].iter().sum(), row));
                    flat += rows - built.end;
                }
                y += heights.iter().sum::<usize>() as f32 * row;
                (held, rows == all)
            } else {
                let rows = hunk.lines.len().min(left);
                let heights: Vec<usize> = (0..rows).map(|ix| wrap::rows_of(tall, hunk_ix, ix)).collect();
                let built = nearby.map_or(0..rows, |view| near::rows_near(view, y, &heights, row));
                if built.start > 0 {
                    column = column.child(near::stand_in(heights[..built.start].iter().sum(), row));
                    flat += built.start;
                }
                for (line_ix, line) in hunk.lines.iter().enumerate().take(built.end).skip(built.start) {
                    if hidden_here.get(line_ix) == Some(&trim::Drawn::Hidden) {
                        continue;
                    }
                    column = column.child(self.diff_line((hunk_ix, line_ix, flat), trim::pick(&copies, line_ix, line), face, cx));
                    flat += 1;
                    if peek.writing.as_ref().is_some_and(|anchor| anchor.is_on(&peek.path, line)) {
                        column = column.child(self.comment_composer(cx));
                    }
                    for (at, (ix, comment)) in here.iter().enumerate() {
                        if comment.is_on(&peek.path, line) {
                            put[at] = true;
                            column = column.child(self.comment_row(*ix, comment, cx));
                        }
                    }
                    for (at, (_, _, one)) in finds.iter().enumerate().filter(|(_, (hunk, at, _))| *hunk == hunk_ix && *at == line_ix) {
                        stood[at] = true;
                        column = column.child(self.finding_row(one, cx));
                    }
                }
                if built.end < rows {
                    column = column.child(near::stand_in(heights[built.end..].iter().sum(), row));
                    flat += rows - built.end;
                }
                y += heights.iter().sum::<usize>() as f32 * row;
                (rows, rows == hunk.lines.len())
            };
            drawn += taken;
            left = left.saturating_sub(taken);
            // The lines that are drawn are all that the change is allowed (`MOST_DRAWN`) and there are more, in this piece or in those after it: the row that says how many, and the
            // button that draws them, stands where the drawing stops, as the last of what is drawn.
            if drawn < total && (!whole || left == 0) {
                column = column.child(self.rest_row(total - drawn, cx));
                blocks.push(std::mem::replace(&mut column, block()).child(top_mark(&peek.draw.tops, blocks.len())).into_any_element());
                cut = true;
                break;
            }
            blocks.push(std::mem::replace(&mut column, block()).child(top_mark(&peek.draw.tops, blocks.len())).into_any_element());
        }
        // Under the last piece: what was opened there, the row that opens more, and why no row is there when none can be.
        if !cut && let Some(plan) = opened.as_ref() {
            column = column.children(self.peek_stretch(plan, shown.hunks.len(), split, face, cx).0);
        }
        if let Some(reason) = opened.as_ref().and_then(|opened| opened.said.clone()) {
            column = column.child(said(reason, theme));
        }
        // What was written about lines that the change has not got now.
        if put.contains(&false) {
            column = column.child(heading(tr!("Comments on lines that are not shown now"), theme));
            for (at, (ix, comment)) in here.iter().enumerate() {
                if !put[at] {
                    column = column.child(self.comment_row(*ix, comment, cx));
                }
            }
        }
        // What the reviews found about lines that are not drawn now: under their own heading, as the comments are.
        if stood.contains(&false) {
            column = column.child(heading(tr!("Findings on lines that are not shown now"), theme));
            for (at, (_, _, one)) in finds.iter().enumerate() {
                if !stood[at] {
                    column = column.child(self.finding_row(one, cx));
                }
            }
        }
        peek.draw.length.set(y);
        blocks.push(column.pb(px(12.0)).child(top_mark(&peek.draw.tops, blocks.len())).into_any_element());
        (blocks, marks)
    }
}

/// A mark at the top of a block of the change that says, once the frame is laid out, where the block begins in the window: `n`, `p` and `z` go by what it tells (`Draw::tops`). It takes no room and draws nothing.
fn top_mark(tops: &std::rc::Rc<std::cell::RefCell<Vec<f32>>>, ix: usize) -> gpui_kit::AnyElement {
    let tops = tops.clone();
    gpui_kit::canvas(
        move |bounds, _, _| {
            let mut tops = tops.borrow_mut();
            if tops.len() <= ix {
                tops.resize(ix + 1, f32::NAN);
            }
            tops[ix] = f32::from(bounds.origin.y);
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .w_full()
    .h(px(1.0))
    .into_any_element()
}

/// What a line that is picked is filled with: the fill that the design gives the one that is picked among the rows of a card (`design::selected`: state is told by a lit fill and not by the
/// accent), with the ground that the line has laid over it, so that a line put in or taken out is still green or red.
fn picked_ground(ground: Option<gpui_kit::Hsla>, theme: Theme) -> gpui_kit::Hsla {
    let lit = crate::design::selected(&theme, crate::design::Tone::Floating);
    ground.map_or(lit, |ground| lit.blend(ground))
}

/// The stripe on the left of a line that is picked.
fn rail(theme: Theme) -> gpui_kit::Div {
    div().absolute().left_0().top_0().bottom_0().w(px(RAIL)).bg(theme.text_dim)
}
