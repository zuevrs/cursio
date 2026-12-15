//! The review's list as it is drawn: the bar over it, the card of each file with its head, and the head that stays at the top while the lines of its card scroll under it.
//!
//! The list element asks for a card by its place and builds only the ones that are in sight and a little beside them (`Pile`'s overdraw), so a review of three hundred files builds a few cards.
//! A card that is not the current one is drawn with its own `Peek` put in `Card::peek` for the length of the call (`peek_card`), which is why every drawing method that was written for one change
//! at a time still works for each of the cards.

use super::pile::{Entry, Pile, View};
use super::*;
use gpui_kit::component::scroll::ScrollableElement as _;
use gpui_kit::list;

/// How tall the gap between two cards is, in design points.
const BETWEEN: f32 = 10.0;
/// How wide the place of the fold's arrow is in a card's head.
const FOLD: f32 = 22.0;
/// How much more of the head the words of a change that was read in part take than the two counts that they stand in for (`path_room` leaves room for the counts).
const CUT_ROOM: f32 = 170.0;

/// What the head of a change that was read in part says in place of its counts: how many of the changed lines are shown, of how many there are in the file.
fn cut_words(shown: usize, all: usize) -> String {
    tr_n!(
        all,
        "The first {shown} of {n} changed line is shown",
        "The first {shown} of {n} changed lines are shown",
        shown = diff::thousands(shown),
        n = diff::thousands(all)
    )
}

#[cfg(test)]
mod cut_words_tests {
    use super::*;

    #[test]
    fn the_changed_lines_of_a_cut_change_take_their_noun_from_the_total_in_each_language() {
        crate::testkit::small::the_noun_follows_the_count(|all| cut_words(1, all), &[2, 5, 11, 21, 22, 31]);
    }
}

impl Workspace {
    /// The review in the room that the Changes tab gives it, `room` as (width, tall) (`card::diff_columns`: at the right of the list, under it, or in all of the tab): its bar (how many files, what
    /// they put in and took out, the buttons that go from card to card), and the list of the cards under it. It has no card of its own: the panel is the card, and the review stands on its fill.
    pub(in crate::workspace) fn render_peek(&self, room: (f32, f32), window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let (width, tall) = room;
        let theme = self.theme;
        let (Some(peek), Some(pile)) = (self.files.card.peek.as_ref(), self.files.card.pile.as_ref()) else {
            return div().into_any_element();
        };
        // The findings of the reviews of the Threads, each on the card of its file; a card that gained or lost one is measured again before the list is laid out.
        self.pile_findings_sync(pile, cx);
        let mono = SharedString::from(self.config.font.code_mono().to_string());
        let target = self.hunk_target(cx);
        let label = target.label();
        let review_tally = match self.files.card.review.as_ref().filter(|review| review.root == peek.root && !peek.past()) {
            Some(review) => diff::tally(&review.comments),
            None => diff::Tally::default(),
        };
        let fits = head_room(width);
        let words = send_words(target, label, fits);
        let mut near: Vec<usize> = pile.visible().collect();
        near.push(pile.at);
        let updated = near.iter().any(|ix| self.card_peek_ref(*ix).and_then(|peek| peek.updated).is_some_and(|at| at.elapsed() < UPDATED_FOR));
        let hint = matches!(peek.state, Looked::Shown(_)) && review_tally.total == 0 && fits.hint && !peek.past();
        let parts = Parts::of(width, true, updated, hint);
        let header = self.review_head(pile, peek, (width, parts), window, cx);
        // The find's bar, when it is open (b3573): a row of its own under the head, over the review's.
        let find_bar = self.peek_find_bar(peek, width, cx);
        let bar = (review_tally.total > 0).then(|| self.review_bar(review_tally, target, &words, cx));
        let picked = if peek.all || peek.draw.pick.is_some() { self.kit_selection() } else { Vec::new() };
        let picking = (!picked.is_empty()).then(|| self.selection_bar(picked.len(), target, &words, cx));

        // How the list stands now, which the cards that this frame draws are told (`View`): they cannot ask the list, which is held while they are built.
        let top = pile.list.logical_scroll_top();
        let viewport = pile.list.viewport_bounds();
        let seen = crate::scale::design(f32::from(viewport.size.height));
        let view = View {
            top: top.item_ix.min(pile.entries.len().saturating_sub(1)),
            offset: crate::scale::design(f32::from(top.offset_in_item)).max(0.0),
            height: if seen > 0.0 { seen } else { (tall - HEAD).max(0.0) },
            next: pile.list.bounds_for_item(top.item_ix + 1).map(|bounds| crate::scale::design(f32::from(bounds.top() - viewport.top()))),
        };
        pile.view.set(view);
        if self.pile_has_cold_near() {
            let weak = cx.weak_entity();
            cx.defer(move |cx| {
                let _ = weak.update(cx, |this, cx| this.pile_warm_near(cx));
            });
        }

        // The head of the card at the top stays there while its lines scroll under it; the card after it pushes it up as its own head arrives.
        let sticky = pile.entries.get(view.top).filter(|_| view.offset > 0.5).map(|entry| {
            let height = Self::card_head_height(entry);
            let push = view.next.filter(|next| *next < height).map_or(0.0, |next| next - height);
            div()
                .absolute()
                .left_0()
                .top(px(push))
                .w_full()
                .flex()
                .flex_col()
                .child(self.card_head(view.top, entry, self.card_peek_ref(view.top), width, &mono, true, cx))
                // The row that says where a renamed file came from is a faint tint in the list; over the lines that scroll under it, it stands on a fill of the card, or they show through.
                .children(
                    self.peek_renamed_strip(&entry.path, entry.from.as_deref(), &mono)
                        .map(|strip| div().flex_none().w_full().bg(crate::design::fill(&theme, crate::design::Tone::Raised)).child(strip)),
                )
        });

        let weak = cx.weak_entity();
        let cards = list(pile.list.clone(), move |ix, window, cx| {
            weak.update(cx, |this, cx| this.peek_card(ix, width, window, cx)).unwrap_or_else(|_| div().into_any_element())
        })
        .size_full();
        let lines = probe::named(div().id("peek-body").size_full().child(cards), || "peek-body".to_string());

        div()
            .id("peek")
            .size_full()
            .flex()
            .flex_col()
            .track_focus(&self.peek_focus)
            .key_context(crate::keymap::table::PEEK_CONTEXT)
            .on_action(cx.listener(|this, _: &crate::actions::AddToPrompt, window, cx| this.peek_add_key(window, cx)))
            .on_action(cx.listener(|this, _: &crate::actions::SelectAllText, _, cx| this.peek_select_all(cx)))
            // Command-C (and Copy of the Edit menu) copies the lines that are picked; with none picked the key is left to what is behind.
            .on_action(cx.listener(|this, _: &gpui_kit::component::input::Copy, _, cx| {
                if !this.peek_copy(cx) {
                    cx.propagate();
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _: &gpui_kit::MouseUpEvent, _, _| this.peek_pick_up()))
            .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.peek_key(event, window, cx)))
            .child(header)
            .children(find_bar)
            .children(bar)
            .children(picking)
            .child(
                // The scrollbar lies over the list, and the head that stays at the top over both of them but the bar; what is pushed above the room (the head, as the next one arrives) goes under the bar.
                div().relative().flex_1().min_h_0().overflow_hidden().flex().flex_col().child(lines).children(sticky).vertical_scrollbar(&pile.list),
            )
            .into_any_element()
    }

    /// The bar over the list: how many files the review has and what they put in and took out together, and at the right what the head of a change had (the switch between unified and split, the
    /// buttons to the card before and the card after, the menu of the file, the way to close). Nothing of it is about one file's path: that is in the head of each card.
    fn review_head(&self, pile: &Pile, peek: &Peek, (width, parts): (f32, Parts), window: &Window, cx: &mut Context<Self>) -> gpui_kit::Div {
        let theme = self.theme;
        let (before, after) = (pile.at > 0, pile.at + 1 < pile.entries.len());
        let (mut added, mut removed, mut known) = (0, 0, true);
        for (ix, entry) in pile.entries.iter().enumerate() {
            match self.card_peek_ref(ix).map(|peek| &peek.state) {
                Some(Looked::Shown(shown)) if submodule::told_of(shown).is_none() => {
                    let (a, r) = shown.counts();
                    added += a;
                    removed += r;
                }
                Some(Looked::Shown(_)) => {}
                _ => match entry.count.as_ref() {
                    Some(count) => {
                        added += count.added;
                        removed += count.removed;
                    }
                    None => known = false,
                },
            }
        }
        let total = diff::Count { added, removed, binary: false };
        // Files, not cards: a file that is staged in part and changed again in part has two cards and is one file here, as it is in the Changes list.
        let files = tr_n!(pile.files(), "{n} file", "{n} files");
        div()
            .flex_none()
            .h(px(HEAD))
            .overflow_hidden()
            .pl(px(controls::MD))
            .pr(px(controls::SM))
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .border_b_1()
            .border_color(theme.overlay_border)
            .when(!peek.way.outer.is_empty(), |head| head.child(self.peek_submodule_exit_button(cx)))
            .child(probe::named(
                div().flex_none().text_size(px(TITLE)).font_weight(gpui_kit::FontWeight::SEMIBOLD).text_color(theme.text).child(files),
                || "peek-files".to_string(),
            ))
            .children(
                (known && width >= WORDS_FROM)
                    .then_some(total)
                    .and_then(|count| counts_text(Some(&count), theme))
                    .map(|counts| counts.font_family(SharedString::from(self.config.font.code_mono().to_string())).text_size(px(SECOND))),
            )
            .child(div().flex_1())
            .when(parts.updated, |head| head.child(div().flex_none().text_size(px(SECOND)).text_color(theme.text_dim).child(tr!("Updated"))))
            .when(parts.hint, |head| {
                head.child(div().flex_none().text_size(px(SECOND)).text_color(theme.text_faint).child(tr!("Click a line to comment")))
            })
            .when(parts.toggle, |head| head.child(self.view_toggle(window, cx)))
            .when(parts.steps, |head| {
                head.child(self.step_button("peek-prev-file", assets::CHEVRON_UP, tr!("Previous file"), "[", before, false, window, cx))
                    .child(self.step_button("peek-next-file", assets::CHEVRON_DOWN, tr!("Next file"), "]", after, true, window, cx))
            })
            .when(parts.menu, |head| head.child(self.menu_button(window, cx)))
            .child(
                self.card_stop(
                    "peek-close",
                    probe::named(
                        round_button("peek-close", assets::CLOSE, theme, 22.0)
                            .tooltip(widgets::tip(tr!("Close"), None, Some(tr!("Esc").to_string()), theme))
                            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| this.close_peek(window, cx))),
                        || "peek-close".to_string(),
                    ),
                    crate::design::Corner::CAPSULE,
                    window,
                    cx,
                    |this, window, cx| this.close_peek(window, cx),
                )
                .flex_none(),
            )
    }

    /// The head of a card: the arrow that folds it, its mark, its path and what it put in and took out. It is one drawing in the list and in the head that stays at the top, so that one takes the
    /// place of the other without a jump. One size for the title (the name of the file) and one for all the rest; mono for the path and the numbers only. The path gives way before the numbers do.
    #[allow(clippy::too_many_arguments)]
    fn card_head(&self, ix: usize, entry: &Entry, peek: Option<&Peek>, width: f32, mono: &SharedString, stays: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let counts = match peek.map(|peek| &peek.state) {
            // The two lines of a submodule's change, the commit it was at and the one it is at, are no lines to count (`+1 -1` says nothing of it): its card says what happened.
            Some(Looked::Shown(shown)) => submodule::told_of(shown).is_none().then(|| {
                let (added, removed) = shown.counts();
                diff::Count { added, removed, binary: false }
            }),
            Some(_) => None,
            None => entry.count,
        };
        // A change that was read in part says so in its head, in one line, in place of the counts of what is shown: those would be one number here and another, for the same file, in the list of changes.
        let cut = match peek.map(|peek| &peek.state) {
            Some(Looked::Shown(shown)) => shown.cut_at(entry.count.as_ref()),
            _ => None,
        };
        let room = path_room(width - if cut.is_some() { CUT_ROOM } else { 0.0 }, counts.as_ref(), Parts::default());
        // A file that was renamed is told "old to new": the name it had, quietly, an arrow, and the path it has; the tip says both whole.
        let renamed = entry.from.as_deref().filter(|old| *old != entry.path).map(|old| (old, fit_rename(old, &entry.path, room)));
        let ((folders, name), whole_path) = match &renamed {
            Some((old, told)) => (told.new.clone(), Some(format!("{} \u{2192} {}", old.trim_end_matches('/'), entry.path.trim_end_matches('/')))),
            None => {
                let shown = fit_path(&entry.path, room);
                let whole = head_path_tip(&entry.path, (shown.0.as_str(), shown.1.as_str()));
                (shown, whole)
            }
        };
        let tint = mark_tint(entry.mark, theme);
        let (arrow, tip) = if entry.folded { (assets::CHEVRON_RIGHT, tr!("Show this file")) } else { (assets::CHEVRON_DOWN, tr!("Fold this file")) };
        let id = if stays { ElementId::from("peek-sticky") } else { ElementId::from(("peek-head", ix)) };
        let head = div()
            .id(id)
            .flex_none()
            .w_full()
            .h(px(HEAD))
            .overflow_hidden()
            .pl(px(controls::SM))
            .pr(px(controls::MD))
            .flex()
            .items_center()
            .gap(px(controls::SM))
            .border_b_1()
            .when(ix > 0 && !stays, |head| head.border_t_1())
            .border_color(theme.overlay_border)
            .cursor_pointer()
            // A band a step lighter than the lines under it, so that a card begins where its head is; the same one in the list and in the head that stays at the top, which has to hide what scrolls under it.
            .bg(crate::design::fill(&theme, crate::design::Tone::Card))
            .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.pile_fold(ix, cx)))
            .child(
                div()
                    .id("peek-fold")
                    .tooltip(widgets::tip(tip, None, None, theme))
                    .flex_none()
                    .w(px(FOLD))
                    .h(px(FOLD))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(glyph(arrow, controls::ICON, theme.text_dim)),
            )
            .child(
                div()
                    .size(px(16.0))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .shaped(Form::Mark)
                    .bg(tint.opacity(0.16))
                    .text_size(px(10.0))
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(tint)
                    .child(entry.mark.letter()),
            )
            // The file and the folders before it are one line in one size (`name_and_rest`). The whole path is its tip where the line shows less of it.
            .child(
                div()
                    .id("peek-path-line")
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(px(6.0))
                    .when_some(whole_path, |line, whole| line.tooltip(widgets::tip_of(whole, None, theme)))
                    .when_some(renamed.as_ref(), |line, (_, told)| {
                        line.child(
                            super::super::name_and_rest::name_and_rest(
                                TITLE,
                                6.0,
                                (SharedString::from(told.old.0.clone()), theme.text_dim, gpui_kit::FontWeight::NORMAL),
                                told.old.1.clone().map(|folders| (SharedString::from(folders), theme.text_faint)),
                                ("peek-renamed-from", 0),
                            )
                            .font_family(mono.clone()),
                        )
                        .child(probe::named(
                            div().flex_none().text_size(px(TITLE)).text_color(theme.text_faint).font_family(mono.clone()).child("\u{2192}"),
                            || "peek-renamed-arrow".to_string(),
                        ))
                    })
                    .child(
                        super::super::name_and_rest::name_and_rest(
                            TITLE,
                            6.0,
                            (SharedString::from(name), theme.text, gpui_kit::FontWeight::SEMIBOLD),
                            Some(folders).filter(|folders| !folders.is_empty()).map(|folders| (SharedString::from(folders), theme.text_faint)),
                            ("peek-title", 0),
                        )
                        .font_family(mono.clone()),
                    ),
            )
            .children(match cut {
                Some((shown, all)) => {
                    Some(div().min_w_0().overflow_hidden().whitespace_nowrap().text_ellipsis().text_size(px(SECOND)).text_color(theme.text_dim).child(cut_words(shown, all)))
                }
                None => counts.and_then(|count| counts_text(Some(&count), theme)).map(|counts| counts.font_family(mono.clone()).text_size(px(SECOND))),
            });
        let named = if stays { "peek-path".to_string() } else { format!("peek-card-{ix}") };
        probe::named(head, move || named).into_any_element()
    }

    /// The list element asks for the card at `ix`: it is drawn with its own `Peek` where the one that is the current one is kept, and put back after.
    pub(in crate::workspace) fn peek_card(&mut self, ix: usize, width: f32, window: &mut Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let swapped = match self.files.card.pile.as_mut() {
            Some(pile) if ix < pile.entries.len() => {
                let aside = ix != pile.at && pile.entries[ix].peek.is_some();
                if aside {
                    std::mem::swap(&mut self.files.card.peek, &mut pile.entries[ix].peek);
                }
                aside
            }
            _ => return div().into_any_element(),
        };
        let drawn = swapped || self.files.card.pile.as_ref().is_some_and(|pile| pile.at == ix);
        if let Some(pile) = self.files.card.pile.as_ref() {
            pile.drawing.set(ix);
        }
        let card = self.render_card(ix, drawn, width, window, cx);
        if swapped && let Some(pile) = self.files.card.pile.as_mut() {
            std::mem::swap(&mut self.files.card.peek, &mut pile.entries[ix].peek);
        }
        card
    }

    /// One card: its head, the row that tells a file that was renamed, and under them the change itself, or what stands in its place while it is read, while it is folded away, or when there is
    /// nothing to show. The card after it is a gap away.
    fn render_card(&self, ix: usize, drawn: bool, width: f32, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Some(pile) = self.files.card.pile.as_ref() else { return div().into_any_element() };
        let entry = &pile.entries[ix];
        let peek = self.files.card.peek.as_ref().filter(|_| drawn);
        let view = pile.view.get();
        let mono = SharedString::from(self.config.font.code_mono().to_string());
        let head = self.card_head(ix, entry, peek, width, &mono, false, cx);
        let strip = self.peek_renamed_strip(&entry.path, entry.from.as_deref(), &mono);
        let body = match (peek, entry.folded) {
            (_, true) => None,
            (None, false) => Some(div().p(px(8.0)).child(said(tr!("Reading\u{2026}"), theme)).into_any_element()),
            (Some(peek), false) => Some(self.card_body(ix, peek, width, view, &mono, window, cx)),
        };
        div()
            .id(("peek-card", ix))
            .w_full()
            .flex_none()
            .flex()
            .flex_col()
            // A press anywhere in a card makes it the current one, before the press does what it is for.
            .capture_any_mouse_down(cx.listener(move |this, _: &gpui_kit::MouseDownEvent, _, cx| this.pile_choose(ix, cx)))
            .child(head)
            .children(strip)
            .children(body)
            .child(div().flex_none().w_full().h(px(BETWEEN)))
            .into_any_element()
    }

    /// What a card shows under its head: the words for a change that is being read or has nothing to show, the one line of a file that was viewed, the card of a submodule, or the rows of the change
    /// with the track of marks along its edge. The card whose `Peek` is in `Card::peek` is the one that this draws.
    #[allow(clippy::too_many_arguments)]
    fn card_body(&self, ix: usize, peek: &Peek, width: f32, view: View, mono: &SharedString, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let size = self.code_size();
        let target = self.hunk_target(cx);
        let words = send_words(target, target.label(), head_room(width));
        let here: Vec<(usize, &diff::Comment)> = match self.files.card.review.as_ref().filter(|review| review.root == peek.root && !peek.past()) {
            Some(review) => review.comments.iter().enumerate().filter(|(_, comment)| comment.path == peek.path).collect(),
            None => Vec::new(),
        };
        // A viewed file's change stands as one line, with the press that shows it (`card::viewed`).
        let folded = match &peek.state {
            Looked::Shown(shown) => self.viewed_fold(peek, shown),
            _ => None,
        };
        // The findings of the reviews that are about this file: under their lines where the change is drawn as lines, at the head of the card where it is not (a file that only moved, one that is
        // said in words, a viewed file's one line, a submodule). A change that is still being read has none yet, so that they do not move when it arrives.
        let lined = match &peek.state {
            Looked::Shown(shown) if folded.is_none() && submodule::told_of(shown).is_none() => Some(shown),
            _ => None,
        };
        let found = if matches!(peek.state, Looked::Reading) { finding_view::stands(Vec::new(), None) } else { finding_view::stands(self.card_findings(ix), lined) };
        let mut marks: Option<gpui_kit::Div> = None;
        let mut blocks: Vec<gpui_kit::AnyElement> = match &peek.state {
            Looked::Reading => vec![div().p(px(8.0)).child(said(tr!("Reading\u{2026}"), theme)).into_any_element()],
            Looked::Said(text) => vec![div().p(px(8.0)).child(said(text.clone(), theme)).into_any_element()],
            Looked::Shown(_) if folded.is_some() => {
                vec![self.viewed_fold_line(folded.unwrap_or_default(), &peek.path, peek.print.unwrap_or_default(), cx)]
            }
            // A submodule's change is a card and not two lines of hashes (b5171).
            Looked::Shown(shown) if submodule::told_of(shown).is_some() => match submodule::told_of(shown) {
                Some(told) => vec![self.peek_submodule_card(peek, &told, mono, cx)],
                None => Vec::new(),
            },
            Looked::Shown(shown) => {
                let (blocks, along) = self.peek_plain_body(
                    peek,
                    rows::Plain { shown, here: &here, finds: &found.lines, target, words: &words, mono, size, area: (width, view.height), seen: self.pile_view_of(ix, view) },
                    window,
                    cx,
                );
                marks = along;
                blocks
            }
        };
        if !found.head.is_empty() {
            blocks.insert(0, self.finding_head_block(&found.head, cx));
        }
        // The track of marks is for a change that is taller than the list: a short one is seen whole at a glance.
        div().relative().w_full().flex().flex_col().children(blocks).children(marks.filter(|_| peek.draw.length.get() > view.height)).into_any_element()
    }

    /// Where the list's view is, for the rows of card `ix`: how far down into this card's body the top of the list is, and how tall the list is, in design points. A card above the top has no row near the eye, and
    /// one below it has the first screenful.
    fn pile_view_of(&self, ix: usize, view: View) -> (f32, f32) {
        let head = self.files.card.pile.as_ref().and_then(|pile| pile.entries.get(ix)).map_or(HEAD, Self::card_head_height);
        match ix.cmp(&view.top) {
            std::cmp::Ordering::Equal => (view.offset - head, view.height),
            std::cmp::Ordering::Greater => (-head, view.height),
            std::cmp::Ordering::Less => (f32::MAX / 4.0, 0.0),
        }
    }
}
