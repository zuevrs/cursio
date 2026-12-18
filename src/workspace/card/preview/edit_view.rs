//! What is drawn while the text of a file is being changed in the panel (`edit.rs` is what it does): in the place of the lines, the field in the file's own mono font with a foot under it; over
//! the field a bar that says what is wrong with the disk when something is, with the choices; and, once the person has asked to compare, the list of their changes with what the disk has
//! beside the ones that clash. The buttons are the pills of the head (`pill`, `lit_pill`), each a stop of the Tab key, and nothing new is permanent: the foot and the bar are there while the
//! text is being changed and gone when it is not.

use super::edit::{Apart, Compare, Edit, Mood, Stage, Sure};
use super::*;
use crate::diff::{Line, Side as DiffSide};
use crate::whole_letters::WholeLetters as _;
use gpui_kit::component::input::Textarea;
use gpui_kit::Hsla;

/// The height of the foot, a little under the head's: it holds a line of words and the pills.
const FOOT: f32 = 36.0;

/// How many lines of one change are drawn in the comparison before the rest is counted.
const MOST_SHOWN: usize = 24;

/// A button of the foot or of the bar that has words and no picture: the quiet tone of `pill`, in the same box.
fn quiet_pill(id: &'static str, label: impl Into<SharedString>, theme: Theme) -> Stateful<gpui_kit::Div> {
    let quiet = design::quiet(&theme);
    div()
        .id(id)
        .h(px(controls::HIT))
        .px(px(10.0))
        .flex_none()
        .flex()
        .items_center()
        .shaped(crate::design::Form::Chip)
        .cursor_pointer()
        .bg(quiet.fill)
        .text_size(px(12.0))
        .font_weight(crate::theme::medium())
        .text_color(quiet.ink)
        .lit_shaped(&theme, Lit::Button)
        .child(label.into())
}

/// A line of a change in the comparison: its sign, and its text in the mono font, filled as the lines of a change are elsewhere.
fn hunk_row(line: &Line, size: f32, mono: &SharedString, theme: &Theme, ground: Hsla, text: Hsla) -> gpui_kit::Div {
    let (sign, ink, fill) = match line.side {
        DiffSide::Added => ("+", theme.diff_add(), Some(theme.diff_fill(ground, true, theme.line_wash().0))),
        DiffSide::Removed => ("-", theme.diff_del(), Some(theme.diff_fill(ground, false, theme.line_wash().0))),
        _ => (" ", theme.text_faint, None),
    };
    plain_row(sign, &line.text, size, mono, ink, text, fill)
}

/// A row of the comparison: a sign, then a line of text, no longer than the room (it is cut at the edge, not wrapped).
fn plain_row(sign: &str, text: &str, size: f32, mono: &SharedString, sign_ink: Hsla, ink: Hsla, fill: Option<Hsla>) -> gpui_kit::Div {
    div()
        .w_full()
        .h(px((size * 1.5).round()))
        .px(px(14.0))
        .flex()
        .items_center()
        .gap(px(8.0))
        .font_family(mono.clone())
        .text_size(px(size))
        .when_some(fill, |row, fill| row.bg(fill))
        .child(div().flex_none().w(px(size * 0.62)).text_color(sign_ink).child(SharedString::from(sign.to_string())))
        .child(div().flex_1().min_w_0().overflow_hidden().whitespace_nowrap().text_color(ink).child(SharedString::from(text.to_string())))
}

impl Workspace {
    /// The body of a file whose text is being changed: the bar over the field when the disk is not what the text was made from, the field (or the comparison) and the foot.
    pub(super) fn preview_edit_body(&self, preview: &Preview, size: f32, mono: &SharedString, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Some(edit) = preview.edit.as_ref() else { return div().into_any_element() };
        let banner = self.edit_banner(edit, window, cx);
        let main = match &edit.stage {
            Stage::Reading => div().p(px(8.0)).child(said(tr!("Reading\u{2026}"), theme)).into_any_element(),
            Stage::Apart(Apart::Changed { compare, .. }) if !matches!(compare, Compare::Closed) => self.edit_compare_list(compare, size, mono, cx),
            _ => self.edit_field(edit, size, mono),
        };
        let foot = self.edit_foot(edit, window, cx);
        probe::named(
            div().id("preview-edit").flex_1().min_h_0().flex().flex_col().children(banner).child(main).children(foot),
            || "preview-edit".to_string(),
        )
        .into_any_element()
    }

    /// A pill of the bar or of the foot: the primary one is filled, the rest are quiet. It is a stop of the Tab key and is pressed as the buttons of the head are.
    fn edit_act<F>(&self, id: &'static str, label: impl Into<SharedString>, primary: bool, window: &Window, cx: &mut Context<Self>, act: F) -> gpui_kit::AnyElement
    where
        F: Fn(&mut Self, &mut Window, &mut Context<Self>) + Clone + 'static,
    {
        let theme = self.theme;
        let click = {
            let act = act.clone();
            cx.listener(move |this, _: &ClickEvent, window, cx| act(this, window, cx))
        };
        let button = if primary {
            probe::named(lit_pill(id, label, theme).on_click(click), move || id.to_string()).into_any_element()
        } else {
            probe::named(quiet_pill(id, label, theme).on_click(click), move || id.to_string()).into_any_element()
        };
        self.card_stop_over(id, button, crate::design::Form::Chip.corner(), window, cx, move |this, window, cx| act(this, window, cx)).flex_none().into_any_element()
    }

    /// A pill that cannot be pressed now (a save that is going on, a carry of no change): the same box, dimmer, and no stop.
    fn edit_dim(&self, id: &'static str, label: impl Into<SharedString>) -> gpui_kit::AnyElement {
        probe::named(lit_pill(id, label, self.theme).opacity(0.5).cursor_default(), move || id.to_string()).into_any_element()
    }

    /// The words of the pill that lets the person's own text go, which ask for a second press first.
    fn edit_discard_act(&self, edit: &Edit, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let label = if edit.sure == Some(Sure::Discard) { tr!("Discard changes?") } else { tr!("Discard") };
        self.edit_act("preview-edit-discard", label, false, window, cx, |this, window, cx| this.preview_edit_discard(window, cx))
    }

    /// The bar over the text when the disk is not what it was made from: what is wrong, that the text is kept, and what can be done. The comparison has its own head and no bar.
    fn edit_banner(&self, edit: &Edit, window: &Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let theme = self.theme;
        let Stage::Apart(apart) = &edit.stage else { return None };
        if edit.comparing() {
            return None;
        }
        let check = |this: &Self, window: &Window, cx: &mut Context<Self>| this.edit_act("preview-edit-check", tr!("Check again"), false, window, cx, |this, _, cx| this.preview_edit_look(cx));
        let (words, acts) = match apart {
            Apart::Changed { theirs: Some(_), .. } => {
                let reload = if edit.sure == Some(Sure::Reload) { tr!("Reload and lose my changes?") } else { tr!("Reload") };
                (
                    tr!("This file changed on the disk after you began.").to_string(),
                    vec![
                        self.edit_act("preview-edit-compare", tr!("Compare"), true, window, cx, |this, window, cx| this.preview_edit_compare(window, cx)),
                        self.edit_act("preview-edit-overwrite", tr!("Overwrite"), false, window, cx, |this, _, cx| this.preview_edit_overwrite(cx)),
                        self.edit_act("preview-edit-reload", reload, false, window, cx, |this, window, cx| this.preview_edit_reload(window, cx)),
                    ],
                )
            }
            Apart::Changed { theirs: None, disk, .. } => {
                let why = match &disk.now {
                    Err(why) => why.words(),
                    Ok(_) => tr!("The file on the disk is not text that can be changed here now.").to_string(),
                };
                (why, vec![check(self, window, cx), self.edit_discard_act(edit, window, cx)])
            }
            Apart::Gone(gone) => (
                gone.words(),
                vec![
                    self.edit_act("preview-edit-again", tr!("Write it again"), true, window, cx, |this, _, cx| this.preview_edit_write_again(cx)),
                    self.edit_discard_act(edit, window, cx),
                ],
            ),
            Apart::Refused(why) => (why.words(), vec![check(self, window, cx), self.edit_discard_act(edit, window, cx)]),
        };
        Some(
            probe::named(
                div()
                    .id("preview-edit-banner")
                    .flex_none()
                    .px(px(14.0))
                    .py(px(8.0))
                    .flex()
                    .flex_col()
                    .gap(px(6.0))
                    .border_b_1()
                    .border_color(theme.overlay_border)
                    .child(div().text_size(px(12.0)).text_color(theme.warn).child(SharedString::from(words)))
                    .child(div().text_size(px(11.5)).text_color(theme.text_faint).child(tr!("Your text is kept.")))
                    .child(div().flex().flex_wrap().items_center().gap(px(8.0)).children(acts)),
                || "preview-edit-banner".to_string(),
            )
            .into_any_element(),
        )
    }

    /// The field with the text: the file's own mono font, in the size of the lines that it takes the place of, over the room that the lines had, scrolled inside.
    fn edit_field(&self, edit: &Edit, size: f32, mono: &SharedString) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let palette = highlight::palette_on(&theme, design::fill(&theme, Tone::Panel));
        let line = (size * 1.5).round();
        probe::named(
            div()
                .id("preview-edit-field")
                .flex_1()
                .min_h_0()
                .w_full()
                .px(px(14.0))
                .py(px(6.0))
                .font_family(mono.clone())
                .text_color(palette.text)
                .whole_letters_of(&edit.field)
                .child(Textarea::new(&edit.field).appearance(false).bordered(false).h_full().text_size(px(size)).line_height(px(line))),
            || "preview-edit-field".to_string(),
        )
        .into_any_element()
    }

    /// The person's changes against the disk's: each as the lines that were taken out and the lines that were put, with a press to carry it or leave it out, and where the disk has changed
    /// the same lines its own, under them.
    fn edit_compare_list(&self, compare: &Compare, size: f32, mono: &SharedString, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let (carry, picked) = match compare {
            Compare::Ready { carry, picked } => (carry, picked),
            Compare::Cannot(why) => return div().p(px(8.0)).child(said(why.clone(), theme)).into_any_element(),
            Compare::Working | Compare::Closed => return div().p(px(8.0)).child(said(tr!("Comparing\u{2026}"), theme)).into_any_element(),
        };
        let ground = design::fill(&theme, Tone::Panel);
        let ink = highlight::palette_on(&theme, ground).text;
        let blocks = (0..carry.shares.len()).map(|ix| {
            let clash = carry.shares[ix].clash;
            let on = picked.get(ix).copied().unwrap_or(false);
            let lines = carry.hunk(ix).map(|hunk| hunk.lines).unwrap_or_default();
            let hidden = lines.len().saturating_sub(MOST_SHOWN);
            let mut rows: Vec<gpui_kit::AnyElement> = lines.iter().take(MOST_SHOWN).map(|line| hunk_row(line, size, mono, &theme, ground, ink).into_any_element()).collect();
            if hidden > 0 {
                let more = tr_n!(hidden, "{n} more line", "{n} more lines");
                rows.push(div().px(px(14.0)).text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(more)).into_any_element());
            }
            // What the disk has where it changed the same lines: said in the ink of a fault's words, so that it is not taken for a line of the person's.
            if clash {
                let disk = carry.disk_lines(ix);
                rows.push(div().px(px(14.0)).pt(px(4.0)).text_size(px(11.5)).text_color(theme.warn).child(tr!("On the disk:")).into_any_element());
                if disk.is_empty() {
                    rows.push(div().px(px(14.0)).text_size(px(11.5)).text_color(theme.text_faint).child(tr!("Nothing: the disk took these lines out.")).into_any_element());
                }
                rows.extend(disk.iter().take(MOST_SHOWN).map(|line| plain_row(" ", line, size, mono, theme.warn, theme.warn, None).into_any_element()));
            }
            let choice = if clash {
                div().text_size(px(11.5)).text_color(theme.warn).child(tr!("Clashes with a change on the disk")).into_any_element()
            } else {
                let chip = widgets::chip(("preview-edit-share", ix), SharedString::from(if on { tr!("Carry") } else { tr!("Left out") }), on, theme)
                    .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| this.preview_edit_pick(ix, cx)));
                probe::named(div().child(chip), move || format!("preview-edit-share-{ix}")).into_any_element()
            };
            div()
                .flex_none()
                .flex()
                .flex_col()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(8.0))
                        .px(px(14.0))
                        .pb(px(4.0))
                        .child(div().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(tr_f!("Line {line}", line = carry.line_on_disk(ix)))))
                        .child(div().flex_1())
                        .child(choice),
                )
                .children(rows)
        });
        probe::named(
            div()
                .id("preview-edit-compare")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .py(px(8.0))
                .flex()
                .flex_col()
                .gap(px(12.0))
                .child(div().px(px(14.0)).text_size(px(12.0)).text_color(theme.text_dim).child(tr!("Choose what to carry onto the file on the disk")))
                .children(blocks),
            || "preview-edit-compare".to_string(),
        )
        .into_any_element()
    }

    /// The foot: what the last act came to (or that there is a change that is not saved), and the pills of the stage. The bar over the text has the pills of a file that is not what it was.
    fn edit_foot(&self, edit: &Edit, window: &Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let theme = self.theme;
        let acts: Vec<gpui_kit::AnyElement> = match &edit.stage {
            Stage::Reading => return None,
            Stage::Saving => vec![self.edit_dim("preview-edit-save", tr!("Save"))],
            Stage::Editing if edit.dirty => vec![
                self.edit_discard_act(edit, window, cx),
                self.edit_act("preview-edit-save", tr!("Save"), true, window, cx, |this, _, cx| this.preview_edit_save(cx)),
            ],
            Stage::Editing => vec![self.edit_act("preview-edit-done", tr!("Done"), false, window, cx, |this, window, cx| this.preview_edit_done(window, cx))],
            Stage::Apart(Apart::Changed { compare: Compare::Ready { carry, picked }, theirs: Some(_), .. }) => {
                let count = Self::carried_now(carry, picked);
                let words = tr_n!(count, "Carry {n} change", "Carry {n} changes");
                vec![
                    self.edit_act("preview-edit-back", tr!("Back"), false, window, cx, |this, window, cx| this.preview_edit_back(window, cx)),
                    if count == 0 {
                        self.edit_dim("preview-edit-carry", words)
                    } else {
                        self.edit_act("preview-edit-carry", words, true, window, cx, |this, window, cx| this.preview_edit_carry(window, cx))
                    },
                ]
            }
            Stage::Apart(Apart::Changed { compare, .. }) if !matches!(compare, Compare::Closed) => {
                vec![self.edit_act("preview-edit-back", tr!("Back"), false, window, cx, |this, window, cx| this.preview_edit_back(window, cx))]
            }
            Stage::Apart(_) => return None,
        };
        let note = edit.foot_words().map(|(words, mood)| {
            let ink = match mood {
                Mood::Plain => theme.text_faint,
                Mood::Good => theme.ok,
                Mood::Bad => theme.warn,
            };
            probe::named(div().flex_1().min_w_0().truncate().text_size(px(11.5)).text_color(ink).child(SharedString::from(words)), || "preview-edit-note".to_string())
        });
        Some(
            probe::named(
                div()
                    .id("preview-edit-foot")
                    .flex_none()
                    .h(px(FOOT))
                    .px(px(14.0))
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .border_t_1()
                    .border_color(theme.overlay_border)
                    .child(note.map(|note| note.into_any_element()).unwrap_or_else(|| div().flex_1().into_any_element()))
                    .children(acts),
                || "preview-edit-foot".to_string(),
            )
            .into_any_element(),
        )
    }
}
