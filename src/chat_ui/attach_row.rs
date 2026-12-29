//! The files that go along with a message, in ONE row, wherever the message is: the field that is being written, the message that was sent and the box that edits it. The
//! pictures are small squares and the other files are cards (`media_row`, `cards::file_card`), in the order that they went along in. What the row has no room for is not drawn: the
//! row ends in `More 4` (how many were left out, exactly), and a press or Enter on it opens the complete list, one line for each file in the same order, with the folder where two
//! files have one name. The list of the field and of the box that edits can look at a picture, draw on it and take a file off, each on the file of its own line; the list of a
//! message that was sent only looks, for what was sent is not changed.
//!
//! What is decided is plain functions with tests (`plan`, `more_width`, `labels`, `guess_of`); the drawing is `line`, `more_chip` and `ChatView::attach_list_layer`. Only the files
//! that stand in the row are built, so that a frame never asks the disk about one that is left out. The room that a row has is what the last frame measured of it (`measure`),
//! or, before any frame has, what the width of the Thread says (`guess_of`).

use super::*;
use crate::design::{Form, Lit, Shaped};
use crate::widgets::TipBeside as _;
use gpui_kit::{Anchor, Bounds, Pixels, ScrollHandle, anchored, deferred, point};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};

/// The room between two files of the row, across.
pub(super) const GAP: f32 = media_row::GAP;

/// What the chip `More N` is at the least, in points: its words and the room round them, for a count of two figures.
pub(super) const MORE_LEAST: f32 = 72.0;

/// What each figure of a count past the second adds to the chip.
const MORE_FIGURE: f32 = 7.0;

/// What the files and the chip of a row are kept clear of the room by, as the one line of the row over the field is (`narrow::ONE_LINE_SAFETY`): the layout rounds a width up to a whole
/// point, so that a part that fits by less than this is left out and never has its edge cut.
const SAFETY: f32 = 1.0;

/// The least that the one card of a row is squeezed to, where the pane is narrower than the card and the chip together.
const SQUEEZE_LEAST: f32 = 96.0;

/// How wide a card is, in rems (the library's `Size::XSmall` attachment), and how far the x of a card that can be taken off rides past its corner (`REMOVE_OVERHANG`).
const CARD_REMS: f32 = 11.0;
const CARD_HANG: f32 = 6.0;

/// The width of the panel of the list, in points, the most that it is high before it scrolls, and the room that its rows and its head have.
const LIST_WIDTH: f32 = 340.0;
const LIST_MOST_HIGH: f32 = 300.0;
const LIST_HEAD: f32 = 22.0;

/// How many characters of a name a line of the list shows: a longer name is cut in its middle (`facts::cut_middle`), since the end of a name is as telling as its start.
const NAME_MOST: usize = 44;

/// Where a row of files stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Kind {
    /// The field that is being written.
    Draft,
    /// The pictures of a message that was sent: one row at the top of its box.
    SentPictures,
    /// The other files of a message that was sent: one row over its box.
    SentCards,
    /// The box that edits a message.
    Edit,
}

impl Kind {
    /// Whether what stands in the row can be taken off, and drawn on: the field's and the box's. What was sent is not changed.
    pub(super) fn changes(self) -> bool {
        matches!(self, Kind::Draft | Kind::Edit)
    }
}

/// One row of files: its kind, and the message that it belongs to where it belongs to one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Strip {
    pub kind: Kind,
    pub ix: usize,
}

impl Strip {
    pub(super) fn draft() -> Strip {
        Strip { kind: Kind::Draft, ix: 0 }
    }

    /// What a script calls the chip `More`.
    pub(super) fn chip_name(self) -> String {
        match self.kind {
            Kind::Draft => "chat-file-more".to_string(),
            Kind::SentPictures => format!("user-file-more-{}", self.ix),
            Kind::SentCards => format!("user-card-more-{}", self.ix),
            Kind::Edit => format!("msg-edit-file-more-{}", self.ix),
        }
    }

    /// What the lines of its list are called, `{prefix}-{place}`, and the buttons of a line `-mark` and `-remove`. The two rows of a message that was sent open one list.
    pub(super) fn list_prefix(self) -> String {
        match self.kind {
            Kind::Draft => "chat-file-list".to_string(),
            Kind::SentPictures | Kind::SentCards => format!("user-file-list-{}", self.ix),
            Kind::Edit => format!("msg-edit-file-list-{}", self.ix),
        }
    }

    /// The row that the stop called `name` is in, where the stop is one that a row can stop drawing: the chip `More`, and the x and the pencil of a thumbnail. The stops of the list that the chip
    /// opens are the list's own, and the line to write in is no stop of a row.
    pub(super) fn of_stop(name: &str) -> Option<Strip> {
        let place = |text: &str| text.parse::<usize>().ok();
        let (kind, ix) = if name == "chat-file-more" {
            (Kind::Draft, 0)
        } else if let Some(rest) = name.strip_prefix("user-file-more-") {
            (Kind::SentPictures, place(rest)?)
        } else if let Some(rest) = name.strip_prefix("user-card-more-") {
            (Kind::SentCards, place(rest)?)
        } else if let Some(rest) = name.strip_prefix("msg-edit-file-more-") {
            (Kind::Edit, place(rest)?)
        } else if let Some(rest) = name.strip_prefix("msg-edit-file-") {
            // The x of a thumbnail in the box that edits a message: `msg-edit-file-{ix}-{at}-remove`.
            let mut parts = rest.split('-');
            let ix = place(parts.next()?)?;
            place(parts.next()?)?;
            (parts.next() == Some("remove") && parts.next().is_none()).then_some(())?;
            (Kind::Edit, ix)
        } else if let Some(rest) = name.strip_prefix("chat-file-") {
            // The x and the pencil of a thumbnail in the field: `chat-file-{at}-remove` and `chat-file-{at}-mark`.
            let (at, button) = rest.split_once('-')?;
            place(at)?;
            matches!(button, "remove" | "mark").then_some(())?;
            (Kind::Draft, 0)
        } else {
            return None;
        };
        Some(Strip { kind, ix })
    }
}

// ---- the plan -----------------------------------------------------------------------------------------------------------

/// How wide a card stands in a row, in points: eleven rems (the rem follows the scale of the interface), and the room that the x takes past its corner where the card can be taken off.
pub(super) fn card_width(removable: bool) -> f32 {
    CARD_REMS * 16.0 * crate::scale::factor() + if removable { CARD_HANG } else { 0.0 }
}

/// How wide each of the files stands in a row: a picture is a square, a card is `card_width`.
pub(super) fn widths(shapes: &[media_row::Shape], removable: bool) -> Vec<f32> {
    shapes
        .iter()
        .map(|shape| match shape {
            media_row::Shape::Thumb => media_row::THUMB,
            media_row::Shape::Card => card_width(removable),
        })
        .collect()
}

/// How wide the chip `More N` is, in points, for `hidden` files left out: `MORE_LEAST` for a count of one or two figures, and a figure more for each that the count has past them.
pub(super) fn more_width(hidden: usize) -> f32 {
    let figures = hidden.max(1).to_string().len();
    MORE_LEAST + MORE_FIGURE * figures.saturating_sub(2) as f32
}

/// What the chip says: `More 4`, the count exactly (`Ещё 4`).
pub(super) fn more_words(hidden: usize) -> String {
    tr_f!("More {n}", n = hidden)
}

/// What a row draws of the files it was given.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Plan {
    /// How many of the files stand in the row, from the first.
    pub shown: usize,
    /// How many are left out: the count that the chip says.
    pub hidden: usize,
    /// Where the pane is narrower than the first card and the chip together, the width that the card is squeezed to (its name is cut); none otherwise.
    pub squeeze: Option<f32>,
}

/// How wide `widths` stand side by side with the gap between each two.
fn row_width(widths: &[f32]) -> f32 {
    widths.iter().sum::<f32>() + GAP * widths.len().saturating_sub(1) as f32
}

/// Which of the files stand in a row `room` points wide, and how many the chip counts. All of them where they fit; else as many from the first as stand beside the chip of the rest, and
/// a wider row never holds fewer than a narrower one (a file is wider than a figure of the count, so one more file never makes room). The first file always stands: where even it does not
/// stand whole beside the chip, a card is squeezed (`Plan::squeeze`) and the chip keeps its place, so that the list can always be opened.
pub(super) fn plan(widths: &[f32], room: f32) -> Plan {
    let total = widths.len();
    if total == 0 {
        return Plan { shown: 0, hidden: 0, squeeze: None };
    }
    if row_width(widths) + SAFETY <= room {
        return Plan { shown: total, hidden: 0, squeeze: None };
    }
    let mut shown = 0;
    let mut used = 0.0;
    for (at, wide) in widths.iter().enumerate().take(total - 1) {
        used += if at == 0 { *wide } else { GAP + *wide };
        if used + GAP + more_width(total - at - 1) + SAFETY <= room {
            shown = at + 1;
        }
    }
    if shown == 0 {
        let least = (room - GAP - more_width(total - 1)).max(SQUEEZE_LEAST);
        return Plan { shown: 1, hidden: total - 1, squeeze: (least + SAFETY < widths[0]).then_some(least) };
    }
    Plan { shown, hidden: total - shown, squeeze: None }
}

/// How wide a row of this kind is before any frame has measured it, in points, in a Thread whose column is `column` points wide: the room that the box it stands in leaves it.
pub(super) fn guess_of(kind: Kind, column: f32) -> f32 {
    match kind {
        // The field's side at each end of the card, and the room that the row keeps at its right for the x of its last file.
        Kind::Draft => column - 2.0 * field::SIDE - DRAFT_RIGHT,
        // The box of a message, which has the padding of its words at each side; the box that edits is the same box.
        Kind::SentPictures | Kind::Edit => column - 2.0 * user_box::TEXT_IN,
        Kind::SentCards => column,
    }
}

/// What the row of the field keeps clear at its right, for the x that hangs past the corner of its last file (`view_offers::files_row`).
pub(super) const DRAFT_RIGHT: f32 = 6.0;

// ---- the names of the list ----------------------------------------------------------------------------------------------

/// What a line of the list calls a file: its name, and the folder that tells it from another of the same name (none where its name is its own).
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Label {
    pub name: String,
    pub folder: Option<String>,
}

/// The last two folders of a path, as one short place: where a file of a name that another has too is told apart when the tails of the paths do not (the same file twice).
fn near_folder(path: &str) -> Option<String> {
    let parent = Path::new(path).parent()?;
    let parts: Vec<String> = parent.components().filter_map(|part| part.as_os_str().to_str().filter(|name| *name != "/" && !name.is_empty()).map(str::to_string)).collect();
    let from = parts.len().saturating_sub(2);
    let near = parts[from..].join("/");
    (!near.is_empty()).then_some(near)
}

/// What the lines of the list call the files at `paths`: each by its name (`called` is the name that the window gave a file that it made, a picture or a text that was pasted), and where
/// two have one name each of them has the folder that tells it from the others, as little of the path as does that (`cards::chip_labels`).
pub(super) fn labels(paths: &[&str], called: &[Option<String>]) -> Vec<Label> {
    let names: Vec<String> = paths.iter().enumerate().map(|(at, path)| media_row::name_on_chip(path, called.get(at).and_then(|name| name.as_deref()))).collect();
    let owned: Vec<String> = paths.iter().map(|path| path.to_string()).collect();
    let tails = cards::chip_labels(&owned);
    (0..paths.len())
        .map(|at| {
            let twin = names.iter().enumerate().any(|(other, name)| other != at && *name == names[at]);
            let named_by_window = called.get(at).is_some_and(|name| name.is_some());
            // The one file twice has one tail whole, which is its whole path: it says its last folders instead.
            let again = paths.iter().enumerate().any(|(other, path)| other != at && *path == paths[at]);
            let folder = (twin && !named_by_window)
                .then(|| {
                    let by_tail = tails[at].strip_suffix(names[at].as_str()).map(|folder| folder.trim_end_matches('/').to_string()).filter(|folder| !folder.is_empty());
                    if again { near_folder(paths[at]) } else { by_tail.or_else(|| near_folder(paths[at])) }
                })
                .flatten();
            Label { name: names[at].clone(), folder }
        })
        .collect()
}

// ---- what the Thread keeps ----------------------------------------------------------------------------------------------

/// The list that is open: whose it is, the handle that the keyboard is given to while it is up, what had the keyboard before it (it goes back there), whether the keyboard has been in the list
/// yet (a list that has lost it after that is left), and what scrolls its lines.
pub(super) struct Open {
    pub strip: Strip,
    focus: FocusHandle,
    from: Option<FocusHandle>,
    seen: Cell<bool>,
    scroll: ScrollHandle,
}

/// What the Thread keeps for the rows of files: the room that each kind of row measured in the last frame, where the chip `More` of each stood, which chips the last frame painted, and the list that
/// is open.
#[derive(Default)]
pub(super) struct Kept {
    pub(super) audio: Option<super::call_field::AudioDraft>,
    rooms: RefCell<HashMap<Kind, f32>>,
    chips: RefCell<HashMap<Strip, Bounds<Pixels>>>,
    /// The rows whose chip the last frame that built the Thread painted. `chips` keeps where a chip last stood, a chip that no frame draws any more as well (a pane that was made wide has room for
    /// every file); this is what says whether the chip is there now.
    drawn: RefCell<HashSet<Strip>>,
    pub(super) open: Option<Open>,
}

impl Kept {
    /// Notes the width that a row of this kind is, as the frame drew it; true where that is not what was noted (the next frame plans by it).
    pub(super) fn note_room(&self, kind: Kind, width: f32) -> bool {
        if !width.is_finite() || width <= 0.0 {
            return false;
        }
        let mut rooms = self.rooms.borrow_mut();
        if rooms.get(&kind).is_some_and(|seen| (seen - width).abs() < 0.5) {
            return false;
        }
        rooms.insert(kind, width);
        true
    }

    /// Notes where the chip `More` of a row stood in this frame, and that this frame drew it.
    pub(super) fn note_chip(&self, strip: Strip, bounds: Bounds<Pixels>) {
        self.chips.borrow_mut().insert(strip, bounds);
        self.drawn.borrow_mut().insert(strip);
    }

    /// The Thread is built again: no chip has been painted in the new frame yet. The chips say so as they paint (`note_chip`), after the Thread has built its rows.
    fn begin_frame(&self) {
        self.drawn.borrow_mut().clear();
    }

    /// Whether the last frame that built the Thread painted the chip of this row, once that frame is done: not a row that has room for all its files, which has no chip, nor one that no frame draws.
    fn chip_drawn(&self, strip: Strip) -> bool {
        self.drawn.borrow().contains(&strip)
    }

    #[cfg(test)]
    pub(super) fn room(&self, kind: Kind) -> Option<f32> {
        self.rooms.borrow().get(&kind).copied()
    }
}

impl ChatView {
    /// How much room a row of this kind has, in points: what the last frame measured of it, and before any frame has what the width of the Thread says.
    pub(super) fn attach_room(&self, kind: Kind) -> f32 {
        if let Some(seen) = self.attach.rooms.borrow().get(&kind) {
            return *seen;
        }
        let column = self.thread_width().map_or(column_guess(), |thread| (thread - 2.0 * self.column_margin()).min(column_cap()));
        guess_of(kind, column)
    }
}

// ---- the row -------------------------------------------------------------------------------------------------------------

/// A clear layer over a row that tells the Thread, at each frame that draws it, how wide the row is: the room that the next frame plans by (`ChatView::attach_room`). It takes no room
/// and no press. A row that is a different width from the one that was noted wakes the Thread, so that the plan is made again at once.
fn measure(kind: Kind, view: WeakEntity<ChatView>) -> impl IntoElement {
    gpui_kit::canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, _, window, cx| {
            let moved = view.read_with(&*cx, |this, _| this.attach.note_room(kind, f32::from(bounds.size.width))).unwrap_or(false);
            if moved {
                let view = view.clone();
                window.defer(cx, move |_, cx| {
                    view.update(cx, |_, cx| cx.notify()).ok();
                });
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// A clear layer inside the open list that asks, once each frame that draws it has been painted, whether the chip that the list hangs from was painted in that frame. A row that has room for all
/// its files has no chip (a pane that was made wide), and a list that hung from one is put away at once: left, it would stay where the chip last stood, over what is there now, with the keyboard
/// in it. The ask comes after the frame and not in the paint, so that it does not matter in which order the layers of the window were painted. It takes no room and no press.
fn anchor_watch(strip: Strip, view: WeakEntity<ChatView>) -> impl IntoElement {
    gpui_kit::canvas(
        |_, _, _| (),
        move |_, _, window, cx| {
            window.defer(cx, move |window, cx| {
                view.update(cx, |this, cx| {
                    // Not a list that has been put away, or opened from another row, since.
                    let hangs = this.attach.open.as_ref().is_some_and(|open| open.strip == strip);
                    if hangs && !this.attach.chip_drawn(strip) {
                        this.close_attach_list(window, cx);
                    }
                })
                .ok();
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The row of files: `items` side by side, then the chip `More` where some were left out. `toward_end` stands them at the right end of the row (the cards over a message that was sent are
/// there). A file that can be taken off has its x hanging past its top, so the row is as high as the highest and the files stand on its foot, and the chip is in the middle of a file's height.
pub(super) fn line(kind: Kind, items: Vec<AnyElement>, more: Option<AnyElement>, toward_end: bool, view: &WeakEntity<ChatView>) -> Div {
    div()
        .relative()
        .w_full()
        .flex()
        .items_end()
        .gap(px(GAP))
        .when(toward_end, |this| this.justify_end())
        .children(items)
        .children(more)
        .child(measure(kind, view.clone()))
}

/// The chip `More N` at the end of a row that left files out: the count of them, exactly, and the way to the complete list (a press, Enter or Space; `chat-file-more` and its likes to a
/// script). It is a stop of the Tab key, and says where it stood to the Thread, which hangs the list from it.
pub(super) fn more_chip(strip: Strip, hidden: usize, stop: FocusHandle, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let name = strip.chip_name();
    let open = view.clone();
    let here = view.clone();
    let place = gpui_kit::canvas(
        |_, _, _| (),
        move |bounds: Bounds<Pixels>, _, _, cx| {
            here.read_with(&*cx, |this, _| this.attach.note_chip(strip, bounds)).ok();
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full();
    // The words are known to a script by what they say, as the words of a card are (`More 4` is `-words-more-4`).
    let words = more_words(hidden);
    let said = named(div().flex_none().text_size(px(META)).text_color(dim(theme)).child(SharedString::from(words.clone())), {
        let name = name.clone();
        move || format!("{name}-words-{}", crate::probe::slug(&words, || "more".to_string()))
    });
    let chip = div()
        .id(SharedString::from(name.clone()))
        .relative()
        .flex_none()
        .h(px(PILL))
        .min_w(px(MORE_LEAST))
        .px(px(S2))
        .mb(px((media_row::THUMB - PILL) / 2.0))
        .flex()
        .items_center()
        .justify_center()
        .shaped(Form::Chip)
        // A surface at rest, the badge's own (`cards::attachment_card`), so that the count reads as something to press and not as a loose word at the end of the row.
        .bg(theme.pill_active)
        .cursor_pointer()
        .lit(&theme, Lit::Chip)
        .tooltip(widgets::tip_of(tr!("All attachments").to_string(), None, theme))
        // A press on the chip is its own: the box of a message that was sent that it stands in would open the box that edits it.
        .on_click(move |_: &ClickEvent, window, cx| {
            cx.stop_propagation();
            open.update(cx, |this, cx| this.open_attach_list(strip, window, cx)).ok();
        })
        .child(said)
        .child(place);
    named(crate::controls::key_stop(chip, &stop, name.clone(), &theme), move || name).into_any_element()
}

// ---- the list ------------------------------------------------------------------------------------------------------------

/// One line of the list.
pub(super) struct Entry {
    /// Its place among the lines of the list, from 0: what the keys that walk the list and the names of its stops count by.
    pub at: usize,
    /// Its place among the files of the message, from 0: what a press on its buttons acts on. It is the line's own place where every file has a line, and is not where a picture stands in the
    /// words of the field (`ChatView::unplaced`) and so has none.
    pub file: usize,
    pub path: String,
    pub label: Label,
    /// What it weighs, where that is known (a message that was sent does not look at its files again).
    pub weight: Option<String>,
    pub picture: bool,
    /// A text that was pasted: a press on its line shows it in the field again, as a press on its card does.
    pub pasted: bool,
}

impl ChatView {
    /// The files of a row, in the order that they went along in: the field's, the box that edits a message, or the message that was sent.
    pub(super) fn attach_paths(&self, strip: Strip, cx: &App) -> Vec<String> {
        match strip.kind {
            Kind::Draft => self.files.iter().map(|file| file.path.clone()).collect(),
            Kind::Edit => self.editing.as_ref().filter(|edit| edit.ix == strip.ix).map(|edit| edit.files.clone()).unwrap_or_default(),
            Kind::SentPictures | Kind::SentCards => self
                .terminal
                .read(cx)
                .chat()
                .and_then(|log| match log.items.get(strip.ix) {
                    Some(Item::User { files, .. }) => Some(files.clone()),
                    _ => None,
                })
                .unwrap_or_default(),
        }
    }

    /// The places, among the files of a row, of the ones that the list has a line for: every file but the pictures of the field that stand in its words (`ChatView::unplaced`), which are drawn
    /// there and not twice.
    pub(super) fn attach_shown(&self, strip: Strip, cx: &App) -> Vec<usize> {
        match strip.kind {
            Kind::Draft => self.unplaced(cx),
            _ => (0..self.attach_paths(strip, cx).len()).collect(),
        }
    }

    /// The list tests inspect a draft without opening its popover.
    #[cfg(all(test, feature = "offscreen"))]
    pub(super) fn attach_entries(&self, strip: Strip, cx: &App) -> Vec<Entry> {
        self.list_entries(strip, cx, cards::loaded_info)
    }

    /// The lines of the list of a row: each file, as it is told in the list.
    fn list_entries(&self, strip: Strip, cx: &App, info: impl Fn(&str) -> Option<Arc<cards::KeptInfo>>) -> Vec<Entry> {
        let every = self.attach_paths(strip, cx);
        let all: Vec<&str> = every.iter().map(String::as_str).collect();
        // What the window calls a pasted file counts the ones before it, so it is told over all of them and not over the ones that have a line.
        let all_pastes = paste_chip::names(&all);
        let all_pictures = pasted_names(&all, &pasted_dir());
        let places = self.attach_shown(strip, cx);
        let refs: Vec<&str> = places.iter().map(|&place| all[place]).collect();
        let drafted = |place: usize| if strip.kind == Kind::Draft { self.files.get(place) } else { None };
        // What the window calls a file that it made, or what a mention read, instead of the name its file has.
        let called: Vec<Option<String>> = places
            .iter()
            .map(|&place| {
                all_pictures[place].clone().or_else(|| all_pastes[place].clone()).or_else(|| match drafted(place) {
                    // A card of a file that is not there is called by what it was where its name is a number (`draft_missing`).
                    Some(file) if self.is_missing(&file.path) => context::kind_of_file(&file.path, &context_dir()).map(|kind| kind.title().to_string()),
                    // A quote that came back from the disk has no pill: it is called by what its chip says of it, and not by the name of its file.
                    Some(file) => file.pill.as_ref().map(|pill| pill.label.clone()).or_else(|| view_excerpt::is_excerpt(&file.path).then(|| info(&file.path)?.excerpt_label()).flatten()),
                    None => context::kind_of_file(all[place], &context_dir()).map(|kind| kind.title().to_string()),
                })
            })
            .collect();
        let labels = labels(&refs, &called);
        places
            .iter()
            .enumerate()
            .zip(labels)
            .map(|((at, &file), label)| {
                let path = all[file];
                // A file that is not there weighs nothing and shows no picture: what stands at the end of its line says that it is not there (`draft_missing`).
                let gone = drafted(file).is_some_and(|held| self.is_missing(&held.path));
                let (size, lines) = match drafted(file) {
                    Some(held) => (Some(held.size), held.lines),
                    None => info(path).map_or((None, None), |info| info.weight),
                };
                let mention = drafted(file).is_some_and(|held| held.pill.is_some());
                Entry {
                    at,
                    file,
                    path: path.to_string(),
                    label,
                    weight: if gone { Some(tr!("Not found").to_string()) } else { cards::weight_words(size, lines) },
                    picture: !gone && media_row::look_of(path, mention) == media_row::Shape::Thumb,
                    pasted: all_pastes[file].is_some(),
                }
            })
            .collect()
    }

    /// Opens the list of a row, hung from its chip. The keyboard goes to the list once the press that opened it is over (what was pressed takes it for itself as the press ends).
    pub(super) fn open_attach_list(&mut self, strip: Strip, window: &mut Window, cx: &mut Context<Self>) {
        let focus = cx.focus_handle();
        // The keyboard goes back to what had it, where that is in this Thread. A press on the chip leaves the keyboard where it was (`key_stop`), and in a tab of two Threads that is the
        // line to write in of the one beside: putting the list away would then carry the keyboard to a pane that the person did not press.
        let from = window.focused(cx).filter(|_| self.keyboard_in_the_thread(window, cx));
        self.attach.open = Some(Open { strip, focus: focus.clone(), from, seen: Cell::new(false), scroll: ScrollHandle::new() });
        cx.defer_in(window, move |_, window, cx| window.focus(&focus, cx));
        cx.notify();
    }

    /// Puts the list away, and says whether there was one. The keyboard goes back to what had it where the list had it: a stop that is not drawn any more (the chip of a row that has
    /// room for all its files after some were taken off) is no place to give it, and it goes to the place of the row's own (`attach_home`).
    pub(super) fn close_attach_list(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(open) = self.attach.open.take() else { return false };
        if open.focus.contains_focused(window, cx) {
            let home = self.attach_home(open.strip, cx);
            match open.from {
                Some(from) => {
                    window.focus(&from, cx);
                    // A window whose focus is on a handle that no frame draws sends every key to its root, and the pane would not hear its person (`close_msg_menu`).
                    if self.is_a_stop(&from) && crate::controls::stop_here(window).is_none() {
                        window.focus(&home, cx);
                    }
                }
                None => window.focus(&home, cx),
            }
        }
        cx.notify();
        true
    }

    /// Whether the keyboard is in the complete list of a row's files, on the list, one of its lines or one of their buttons. The list has a handle of its own and hangs over the Thread from
    /// the chip, outside the line to write in, so the window asks it (`keyboard_in_a_field`) to know which pane has the keyboard. A line and a button are stops of the Thread, and a frame
    /// that does not draw the list (a pane with no room, `give_up`) does not say that they are in it: they are known by the names that the list gives them.
    pub(super) fn keyboard_in_attach_list(&self, window: &Window, cx: &App) -> bool {
        let Some(open) = self.attach.open.as_ref() else { return false };
        if open.focus.contains_focused(window, cx) {
            return true;
        }
        let lines = format!("{}-", open.strip.list_prefix());
        self.stops.borrow().iter().any(|(name, stop)| name.starts_with(&lines) && stop.is_focused(window))
    }

    /// Whether the keyboard is in this Thread: in its line to write in, in a field that it draws beside it, or on a stop of its own.
    fn keyboard_in_the_thread(&self, window: &Window, cx: &App) -> bool {
        self.focus.contains_focused(window, cx) || self.keyboard_in_a_field(window, cx) || self.stops.borrow().values().any(|stop| stop.contains_focused(window, cx))
    }

    /// Where the keyboard goes when the list of `strip` is put away and what had it is not to be had: the box that edits the message for the row of that box, else the line to write in.
    fn attach_home(&self, strip: Strip, cx: &App) -> FocusHandle {
        match &self.editing {
            Some(edit) if strip.kind == Kind::Edit && edit.ix == strip.ix => gpui_kit::Focusable::focus_handle(&edit.field, cx),
            _ => self.focus.clone(),
        }
    }

    /// The keyboard was on a stop of a row of files and the frame that was just drawn has none of it: a pane that was made wide has room for every file and no chip `More`, a narrower one leaves a
    /// thumbnail out of its row, and one under 200 points draws no row at all. A window whose focus is in no frame sends every key to its root, and what is typed goes nowhere, so the keyboard goes
    /// to the place of the row's own (`attach_home`), where it can be heard. GPUI says it once, at the end of the frame that has not the stop (`Context::on_focus_lost`).
    pub(super) fn keyboard_lost_in_a_row(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let lost = self.stops.borrow().iter().find(|(_, stop)| stop.is_focused(window)).and_then(|(name, _)| Strip::of_stop(name));
        let Some(strip) = lost else { return };
        let home = self.attach_home(strip, cx);
        window.focus(&home, cx);
        cx.notify();
    }

    /// Takes the file of a line off, where the row can: the file that is at `at` and is called `path` (a place that names another file is not the one that was meant, and the file is
    /// looked for by its path instead). What was sent is not changed.
    fn attach_list_drop(&mut self, strip: Strip, at: usize, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        match strip.kind {
            Kind::Draft => {
                let place = if self.files.get(at).is_some_and(|file| file.path == path) { Some(at) } else { self.files.iter().position(|file| file.path == path) };
                if let Some(place) = place {
                    self.detach(place, cx);
                }
            }
            Kind::Edit => {
                let place = self.editing.as_ref().filter(|edit| edit.ix == strip.ix).and_then(|edit| if edit.files.get(at).is_some_and(|file| file == path) { Some(at) } else { edit.files.iter().position(|file| file == path) });
                if let Some(place) = place {
                    self.edit_drop(place, cx);
                }
            }
            Kind::SentPictures | Kind::SentCards => return,
        }
        // The line that had the keyboard is gone: the list keeps it, and the arrows go on from there.
        if let Some(open) = &self.attach.open {
            window.focus(&open.focus, cx);
        }
        cx.notify();
    }

    /// The keyboard moves up or down the lines of the open list, from the line it is on (or from either end where it is on none), and the list scrolls to the line.
    fn step_in_attach_list(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(strip) = self.attach.open.as_ref().map(|open| open.strip) else { return };
        let count = self.attach_shown(strip, cx).len();
        if count == 0 {
            return;
        }
        let prefix = format!("{}-", strip.list_prefix());
        let here = crate::controls::stop_here(window).and_then(|name| name.strip_prefix(&prefix).and_then(|rest| rest.split('-').next()).and_then(|place| place.parse::<usize>().ok()));
        let next = match here {
            Some(at) if forward => (at + 1).min(count - 1),
            Some(at) => at.saturating_sub(1),
            None if forward => 0,
            None => count - 1,
        };
        let stop = self.stop_handle(&format!("{prefix}{next}"), cx);
        window.focus(&stop, cx);
        if let Some(open) = &self.attach.open {
            open.scroll.scroll_to_item(next);
        }
        cx.notify();
    }

    /// One line of the list: the glyph of the file, its name and the folder that tells it from another of the same name, what it weighs, and at its end the buttons of the row's kind: for the
    /// field and the box that edits, a pencil on a picture and an x on each file; none for a message that was sent. The line is a stop of the Tab key, and a picture's line (and a pasted
    /// text's) is a press: it shows the picture in the viewer, as a double press on a thumbnail does, and a text in the field again. The line of a quote of a Terminal is a press as its chip
    /// is: the window is asked for the lines it was taken from, so a quote that the row had no room for is no further away than one that it drew.
    fn attach_list_row(&self, strip: Strip, entry: Entry, view: &WeakEntity<ChatView>, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let dim = dim(theme);
        let prefix = strip.list_prefix();
        let name = format!("{prefix}-{}", entry.at);
        // What a press acts on is the file's own place, which is not the line's where a picture of the field stands in its words.
        let at = entry.file;
        // The box that edits a message has no press on the chip of a quote, so its list has none on the line.
        let quote = strip.kind != Kind::Edit && view_excerpt::is_excerpt(&entry.path);
        let tip = match (entry.picture, entry.pasted) {
            (true, _) => tr!("Look at the picture").to_string(),
            (false, true) => tr!("Show the text in the field again").to_string(),
            // What the chip says of it: where the words were taken from, and what a press does.
            _ if quote => cards::kept_info(&entry.path, view, cx).and_then(|info| info.excerpt_tip(&entry.path)).unwrap_or_else(|| entry.path.clone()),
            _ => entry.path.clone(),
        };
        let icon = if entry.picture { assets::FILE_IMAGE } else { crate::files_list::icon_of(&entry.path, false, false) };
        let words = div()
            .min_w_0()
            .flex_1()
            .flex()
            .items_center()
            .gap(px(S2))
            .child(div().min_w_0().truncate().text_size(px(ROW)).text_color(theme.text).child(SharedString::from(crate::facts::cut_middle(&entry.label.name, NAME_MOST))))
            .children(entry.label.folder.clone().map(|folder| div().min_w_0().truncate().text_size(px(META)).text_color(theme.text_faint).child(SharedString::from(folder))));
        let weight = entry.weight.clone().map(|weight| div().flex_none().text_size(px(META)).text_color(theme.text_faint).child(SharedString::from(weight)));
        let press = view.clone();
        let (press_path, press_label) = (entry.path.clone(), entry.label.name.clone());
        let (picture, pasted, changes) = (entry.picture, entry.pasted, strip.kind.changes());
        let body = div()
            .id(SharedString::from(name.clone()))
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .gap(px(S2))
            .pl(px(S2))
            .pr(px(S1))
            .shaped(Form::Chip)
            .when(picture || pasted || quote, |this| this.cursor_pointer())
            .tooltip(widgets::tip_of(tip, None, theme))
            .on_click(move |_: &ClickEvent, window, cx| {
                press
                    .update(cx, |this, cx| {
                        if picture {
                            this.close_attach_list(window, cx);
                            this.view_picture(ThreadPicture::file(PathBuf::from(&press_path), &press_label), cx);
                        } else if pasted && strip.kind == Kind::Draft {
                            this.close_attach_list(window, cx);
                            this.show_paste(at, window, cx);
                        } else if quote {
                            // The list goes first, so that the keyboard is where it was when the window comes back from the Terminal.
                            this.close_attach_list(window, cx);
                            this.jump_to_excerpt(&press_path, cx);
                        }
                    })
                    .ok();
            })
            .child(div().flex_none().child(glyph(icon, crate::controls::ICON_SMALL, dim)))
            .child(words)
            .children(weight);
        let body = crate::controls::key_stop(body, &self.stop_handle(&name, cx), name.clone(), &theme);
        let pencil = (changes && strip.kind == Kind::Draft && entry.picture).then(|| {
            let (on, path) = (view.clone(), entry.path.clone());
            self.list_button(&format!("{name}-mark"), assets::PENCIL, tr!("Draw on the picture"), cx, move |window, cx| {
                on.update(cx, |this, cx| {
                    this.close_attach_list(window, cx);
                    this.mark_up(&path, cx);
                })
                .ok();
            })
        });
        let remove = changes.then(|| {
            let (on, path) = (view.clone(), entry.path.clone());
            self.list_button(&format!("{name}-remove"), assets::CLOSE, tr!("Remove"), cx, move |window, cx| {
                on.update(cx, |this, cx| this.attach_list_drop(strip, at, &path, window, cx)).ok();
            })
        });
        // Delete and Backspace on a line take its file off, where the row can.
        let drop = view.clone();
        let drop_path = entry.path.clone();
        named(
            div()
                .id(SharedString::from(format!("{name}-row")))
                .min_w_0()
                .h(px(OFFER_ROW + 4.0))
                .flex()
                .items_center()
                .shaped(Form::Chip)
                .lit_shaped(&theme, Lit::Menu)
                .on_key_down(move |event: &KeyDownEvent, window, cx| {
                    if changes && matches!(event.keystroke.key.as_str(), "delete" | "backspace") {
                        cx.stop_propagation();
                        drop.update(cx, |this, cx| this.attach_list_drop(strip, at, &drop_path, window, cx)).ok();
                    }
                })
                .child(body)
                .children(pencil)
                .children(remove),
            move || name,
        )
        .into_any_element()
    }

    /// A button at the end of a line of the list: its glyph, a tip, a place in the walk of the Tab key (`name`), and what a press does (Enter and Space press it too).
    fn list_button(&self, name: &str, icon: &'static str, tip: &'static str, cx: &App, press: impl Fn(&mut Window, &mut App) + 'static) -> AnyElement {
        let theme = self.theme;
        let button = div()
            .id(SharedString::from(name.to_string()))
            .flex_none()
            .size(px(OFFER_ROW + 4.0))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .lit(&theme, Lit::IconButton)
            .on_click(move |_: &ClickEvent, window, cx| {
                cx.stop_propagation();
                press(window, cx);
            })
            .tip_beside(widgets::tip(tip, None, None, theme))
            .child(glyph(icon, crate::controls::ICON_SMALL, theme.text_faint));
        let (stop, label) = (self.stop_handle(name, cx), name.to_string());
        named(crate::controls::key_stop(button, &stop, label.clone(), &theme), move || label).into_any_element()
    }

    /// The list over the Thread while one is open: a layer that holds the pointer and lets the list go where it is pressed, and the panel hung from the chip that opened it, over it where
    /// there is room over the chip and under it where there is not. A list whose files are gone, or whose chip is not drawn, goes (a chip that was never drawn at once, one that a frame stops
    /// drawing when that frame is done, `anchor_watch`); so does one that has lost the keyboard that it had.
    pub(super) fn attach_list_layer(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        // The frame that this builds has painted no chip yet; each chip says so as it paints, and the list asks after the frame.
        self.attach.begin_frame();
        let open = self.attach.open.as_ref()?;
        let strip = open.strip;
        if open.focus.contains_focused(window, cx) {
            open.seen.set(true);
        }
        let gone = open.seen.get() && !open.focus.contains_focused(window, cx);
        let view = cx.weak_entity();
        let entries = if gone { Vec::new() } else { self.list_entries(strip, cx, |path| cards::kept_info(path, &view, cx)) };
        let chip = self.attach.chips.borrow().get(&strip).copied();
        let Some(chip) = chip.filter(|_| !entries.is_empty()) else {
            window.defer(cx, move |window, cx| {
                view.update(cx, |this, cx| {
                    this.close_attach_list(window, cx);
                })
                .ok();
            });
            return None;
        };
        let theme = self.theme;
        let count = entries.len();
        let prefix = strip.list_prefix();
        let rows: Vec<AnyElement> = entries.into_iter().map(|entry| self.attach_list_row(strip, entry, &view, cx)).collect();
        let head = named(
            div()
                .h(px(LIST_HEAD))
                .px(px(S2))
                .flex()
                .items_center()
                .text_size(px(META))
                .text_color(theme.text_faint)
                .child(SharedString::from(tr_n!(count, "{n} attachment", "{n} attachments"))),
            {
                let prefix = prefix.clone();
                move || format!("{prefix}-head")
            },
        );
        let lines = named(
            div().id("chat-file-list-lines").flex().flex_col().gap(px(1.0)).max_h(px(LIST_MOST_HIGH)).overflow_y_scroll().track_scroll(&open.scroll).children(rows),
            {
                let prefix = prefix.clone();
                move || format!("{prefix}-lines")
            },
        );
        // Anchoring moves the panel but cannot shrink it. Keep the trailing actions reachable in a narrow window.
        let room = (f32::from(window.viewport_size().width) - 2.0 * design::SM).max(0.0);
        let panel = div()
            .w(px(LIST_WIDTH.min(room)))
            .max_w_full()
            .flex()
            .flex_col()
            .gap(px(1.0))
            .p(px(S1))
            .elevated(&theme, design::POP.list())
            .track_focus(&open.focus)
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, window, cx| {
                let done = match event.keystroke.key.as_str() {
                    "escape" => this.close_attach_list(window, cx),
                    "down" => {
                        this.step_in_attach_list(true, window, cx);
                        true
                    }
                    "up" => {
                        this.step_in_attach_list(false, window, cx);
                        true
                    }
                    _ => false,
                };
                if done {
                    cx.stop_propagation();
                }
            }))
            // A press inside the panel is not a press away from it.
            .on_mouse_down(MouseButton::Left, |_: &gpui_kit::MouseDownEvent, _, cx| cx.stop_propagation())
            .child(head)
            .child(lines);
        let panel = crate::controls::mount(named(panel, move || prefix), "chat-file-list-mount");
        // Over the chip where the window has the room for the panel over it (the field is at the foot of the window), else under it.
        let high = f32::from(window.viewport_size().height);
        let up = f32::from(chip.top()) > (LIST_MOST_HIGH + LIST_HEAD + 2.0 * S1).min(high / 2.0);
        let (corner, at) = if up {
            (Anchor::BottomLeft, point(chip.left(), chip.top() - px(S1)))
        } else {
            (Anchor::TopLeft, point(chip.left(), chip.bottom() + px(S1)))
        };
        let away = cx.weak_entity();
        let away_right = away.clone();
        let watch = anchor_watch(strip, view.clone());
        Some(
            deferred(
                div()
                    .id("chat-file-list-layer")
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .occlude()
                    .on_mouse_down(MouseButton::Left, move |_, window, cx| {
                        away.update(cx, |this, cx| {
                            this.close_attach_list(window, cx);
                        })
                        .ok();
                    })
                    .on_mouse_down(MouseButton::Right, move |_, window, cx| {
                        away_right
                            .update(cx, |this, cx| {
                                this.close_attach_list(window, cx);
                            })
                            .ok();
                    })
                    .child(anchored().anchor(corner).position(at).snap_to_window_with_margin(px(crate::design::SM)).child(panel))
                    .child(watch),
            )
            .with_priority(crate::layers::Layer::Menu.level())
            .into_any_element(),
        )
    }
}

/// What the tests of a window with two Threads read of the field's row of files in each: the controls are known by the same names in both Threads, so they cannot say which is which.
#[cfg(all(test, feature = "offscreen"))]
impl ChatView {
    /// The middle of the chip `More` of the field's row in the last frame that drew it, in points of the window.
    pub(crate) fn field_chip_middle(&self) -> Option<(f32, f32)> {
        let chip = self.attach.chips.borrow().get(&Strip::draft()).copied()?;
        let middle = chip.center();
        Some((f32::from(middle.x), f32::from(middle.y)))
    }

    /// Whether the complete list of the field's row is open.
    pub(crate) fn field_list_is_open(&self) -> bool {
        self.attach.open.as_ref().is_some_and(|open| open.strip == Strip::draft())
    }
}

#[cfg(test)]
mod tests;

impl ChatView {
    pub(super) fn audio_chip(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        use super::{call_field::AudioState, foot_card::{FootCard, Sign, Way}};
        let draft = self.attach.audio.as_ref()?;
        let mut ways = vec![Way::icon("chat-audio-remove", assets::CLOSE, tr!("Remove"),
            cx.listener(|this, _: &ClickEvent, _, cx| this.remove_audio(cx)))];
        let title = match &draft.state {
            AudioState::Capturing { stopping, .. } => {
                if !stopping {
                    ways.push(Way::new("chat-audio-stop", tr!("Stop recording"),
                        cx.listener(|this, _: &ClickEvent, _, cx| { this.stop_audio(false, cx); })));
                }
                tr!("Recording…").to_string()
            }
            AudioState::Review(recording) => {
                let seconds = recording.seconds();
                format!("{} · {}:{:02}", tr!("Voice recording"), seconds / 60, seconds % 60)
            }
        };
        Some(FootCard::new(self.theme, "chat-audio-draft", Sign::Mic, title).one_line().ways(ways).width(self.foot_width()).element())
    }
}
