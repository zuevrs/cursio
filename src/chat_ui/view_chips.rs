//! The chips inside the words of the field, on the window's side: a mention that was chosen from the list of an `@` is written as one piece of the field (`write_chip`), and the
//! field draws that piece as a chip (`chip_drawer`): the picture of what it is and its name on a quiet fill, an x in the place of the picture while the pointer is on it, and a
//! tip with the words that it stands for. What a chip is, and how it is told again from its token, is `prompt_chips.rs`.
//!
//! The file card or the pill that a mention puts over the field (what goes along with the message) is its own thing and stays as it was: the chip is the mention's place in the
//! words, so taking the chip out takes the words out and leaves what goes along, as taking out the words of a mention always did.

use super::prompt_chips::{self, Chip, Kind};
use super::*;
use gpui_kit::component::input::InlineTokenContext;
use gpui_kit::svg;
use std::ops::Range;
use crate::design::{Form, Shaped};

/// How big a chip is, in design points: the room round its words, the room between its picture and its name, the size of its words, and the most that its name is wide. Its corner
/// is a chip's (`design::Form::Chip`) and its picture the small icon (`controls::ICON_SMALL`).
const CHIP_PAD: f32 = 4.0;
const CHIP_PAD_Y: f32 = 1.0;
const CHIP_GAP: f32 = 3.0;
const CHIP_TEXT: f32 = 12.0;
const CHIP_MOST: f32 = 200.0;
/// The room that a chip leaves before the words that follow it (the words that it stands for end in a space, which a chip does not draw).
const CHIP_AFTER: f32 = 3.0;
/// The room after a command or a skill, which is the room of the badge of Cursor's own command chip.
const COMMAND_AFTER: f32 = 4.0;
/// The room before a picture that stands in the words, unless it is the first of them: a mention's words begin after a space that the person typed, while a picture goes where the caret
/// was, which is often right after a letter or a full stop.
const PICTURE_BEFORE: f32 = 3.0;
/// How much of the text's ink a chip is filled with at rest; its other states are this and a step of the kit over it.
const CHIP_REST: f32 = 0.10;

/// The lines that a chip says when it is rested on, by the id of its token (the token holds the name that is shown and the words that it stands for, and not what the row of the
/// list said of it).
pub(super) type Tips = std::rc::Rc<RefCell<HashMap<String, Vec<String>>>>;

/// What the chips of the field keep from one frame to the next.
#[derive(Default)]
pub(super) struct FieldChips {
    tips: Tips,
}

impl FieldChips {
    pub(super) fn tips(&self) -> Tips {
        self.tips.clone()
    }
}

impl ChatView {
    /// A chosen offer that stands as a chip is written in place of the word that was begun, as one piece of the field. Whether it was: a field that cannot hold the piece says so, and
    /// then the words are written as they always were.
    pub(super) fn write_chip(&mut self, offer: &Offer, word: Range<usize>, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(chip) = prompt_chips::chip_of(offer) else { return false };
        let token = chip.token();
        let written = self.composer.update(cx, |composer, cx| composer.replace_range_with_token(word, token.clone(), window, cx));
        if written.is_err() {
            return false;
        }
        self.field_chips.tips.borrow_mut().insert(token.id().to_string(), prompt_chips::tip_of(offer));
        true
    }

    /// The x of a chip: the chip is taken out of the words as a Backspace after it would take it, and the keyboard is the field's.
    pub(super) fn chip_take_out(&mut self, start: usize, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.composer.read(cx);
        let Some(range) = field.tokens().iter().find(|span| span.range().start == start).map(|span| span.range()) else { return };
        // The editor counts in UTF-16 units.
        let text = field.value().to_string();
        let units = |upto: usize| text.get(..upto).map_or(0, |head| head.encode_utf16().count());
        let range = units(range.start)..units(range.end);
        self.composer.update(cx, |composer, cx| composer.replace_text_in_range(Some(range), "", window, cx));
        window.focus(&self.focus, cx);
        cx.notify();
    }
}

/// The picture of what a chip stands for: the one that the row of its list wore.
fn chip_icon(chip: &Chip) -> &'static str {
    match chip.kind {
        Kind::File => crate::files_list::icon_small_of(chip.key(), false),
        Kind::Folder => crate::files_list::icon_small_of(chip.key(), true),
        Kind::Diff | Kind::Commit | Kind::Branch => assets::GIT_BRANCH,
        Kind::Terminal => assets::PROMPT,
        Kind::Url => assets::GLOBE,
        Kind::Symbol => assets::FILE_CODE,
        Kind::Skill => assets::ZAP,
        Kind::Command => assets::COMMAND,
    }
}

/// What the field draws for each chip that it holds (the library gives the chip's token and says whether it is selected): the picture and the name on a quiet fill, with the x in
/// the place of the picture while the pointer is on the chip, and the tip that the chip has. It holds nothing of the view but a weak handle, so the field can keep it.
pub(super) fn chip_drawer(theme: Theme, view: WeakEntity<ChatView>, tips: Tips) -> impl Fn(&InlineTokenContext, &mut Window, &mut App) -> AnyElement + 'static {
    move |token, _, cx| {
        // A picture that stands in the words is a thumbnail, not a chip of a mention (`placing.rs`).
        if let Some(path) = crate::inline_media::path_of(token.token().id()) {
            return placed_picture(path, token, theme, &view, cx);
        }
        let Some(chip) = Chip::of_token(token.token()) else {
            return div().child(token.token().label().clone()).into_any_element();
        };
        let start = token.range().start;
        let group = SharedString::from(format!("chat-chip-{start}"));
        // The chip's own rest fill, and the steps of the kit over it (`HOVER_STEP`, `selected_step`): what the pointer is on is a step more than at rest, what the keys hold is a pick's step more.
        let held = token.is_selected();
        let fill = crate::theme::wash_of(theme.text, CHIP_REST + if held { crate::theme::selected_step(theme.appearance) } else { 0.0 });
        let pointed = crate::theme::wash_of(theme.text, CHIP_REST + crate::theme::HOVER_STEP);
        let id: &str = token.token().id();
        let rows: Option<Vec<widgets::TipRow>> = tips
            .borrow()
            .get(id)
            .filter(|lines| !lines.is_empty())
            .map(|lines| lines.iter().map(|line| (SharedString::from(line.clone()), None)).collect());
        let on = view.clone();
        // The picture and the x are one box: the picture goes and the x comes while the pointer is on the chip.
        let mark = div()
            .id(("chat-chip-x", start))
            .relative()
            .flex_none()
            .size(px(crate::controls::ICON_SMALL))
            .child(svg().path(chip_icon(&chip)).size(px(crate::controls::ICON_SMALL)).flex_none().text_color(dim(theme)).group_hover(group.clone(), |style| style.opacity(0.0)))
            .child(svg().path(assets::CLOSE).size(px(crate::controls::ICON_SMALL)).flex_none().absolute().top_0().left_0().text_color(theme.text).opacity(0.0).group_hover(group.clone(), |style| style.opacity(1.0)))
            // A press on the x is the x's: it does not select the chip, and the field keeps the keyboard.
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_click(move |_: &ClickEvent, window, cx| {
                cx.stop_propagation();
                on.update(cx, |this, cx| this.chip_take_out(start, window, cx)).ok();
            });
        let shown = div()
            .id(("chat-chip", start))
            .group(group)
            .flex()
            .items_center()
            .gap(px(CHIP_GAP))
            .px(px(CHIP_PAD))
            .py(px(CHIP_PAD_Y))
            .mr(px(if matches!(chip.kind, Kind::Command | Kind::Skill) { COMMAND_AFTER } else { CHIP_AFTER }))
            .shaped(Form::Chip)
            .bg(fill)
            // A chip that the keys hold keeps its fill under the pointer (a picked thing that is pointed at is the picked thing, `Lit::has_pick`); any other fades to the pointed one.
            .map(|chip| if held { chip } else { crate::controls::fade_fill_over(chip, fill, pointed) })
            .text_size(px(CHIP_TEXT))
            .text_color(theme.text)
            .child(named(mark, move || format!("chat-chip-{start}-x")))
            .child(div().min_w_0().max_w(px(CHIP_MOST)).overflow_hidden().whitespace_nowrap().text_ellipsis().child(token.token().label().clone()))
            .when_some(rows, |this, rows| this.tooltip(widgets::tip_rows_of(rows, None, theme)));
        named(shown, move || format!("chat-chip-{start}")).into_any_element()
    }
}

/// What the field draws for a picture that stands in its words (`placing.rs`): the thumbnail of the row (`media_row::thumbnail_of`) at the size of `media_row::PLACED`, with the x on its
/// corner that takes the picture off, the pencil that draws on it, and the larger picture where the pointer rests. It is one piece of the words: a press selects it, and Backspace takes it
/// out of the words and leaves the file in the row over the field. A chip whose file is not there any more (it was taken off) is only a word, until the words drop it.
fn placed_picture(path: &str, token: &InlineTokenContext, theme: Theme, view: &WeakEntity<ChatView>, cx: &mut App) -> AnyElement {
    let start = token.range().start;
    let name = format!("chat-picture-{start}");
    let found = view
        .read_with(&*cx, |this, cx| {
            let paths: Vec<&str> = this.files.iter().map(|file| file.path.as_str()).collect();
            let at = paths.iter().position(|one| *one == path)?;
            let called = pasted_names(&paths, &pasted_dir()).swap_remove(at);
            Some((called, this.files[at].size, this.stop_handle(&format!("{name}-remove"), cx), this.stop_handle(&format!("{name}-mark"), cx)))
        })
        .ok()
        .flatten();
    let Some((called, size, remove_stop, mark_stop)) = found else {
        return div().child(token.token().label().clone()).into_any_element();
    };
    let (on, mark_on, owned, marked) = (view.clone(), view.clone(), path.to_string(), path.to_string());
    let removal = media_row::Removal::new(remove_stop, move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
        on.update(cx, |this, cx| this.detach_placed(&owned, window, cx)).ok();
    })
    .in_words();
    let pencil = media_row::Removal::new(mark_stop, move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
        mark_on.update(cx, |this, cx| this.mark_up(&marked, cx)).ok();
    });
    let held = token.is_selected();
    let thumb = media_row::thumbnail_of(media_row::PLACED, path, called.as_deref(), Some(size), ("chat-picture-chip", start), &name, Some(removal), Some(pencil), theme)
        // The words after it are a step away from it, as after a chip, and so are the words before it.
        .mr(px(CHIP_AFTER))
        .when(start > 0, |thumb| thumb.ml(px(PICTURE_BEFORE)))
        // What the keys hold is drawn as the field draws a held chip: a ring in the text's own colour.
        .when(held, |thumb| thumb.border_1().border_color(theme.text));
    named(thumb, move || name).into_any_element()
}
