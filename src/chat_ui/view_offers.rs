use super::field::offers_at;
use super::*;
use crate::reasons::{Reason, Spot};
use crate::widgets::TipBeside as _;
use gpui_kit::{Bounds, Edges, Element, ElementId, GlobalElementId, InspectorElementId, LayoutId, MouseMoveEvent, Pixels, anchored, deferred, point};
use crate::design::{Form, Lit, Shaped};

/// How many chips the row of suggestions has at the most: three files, or two files and the command that failed (`active_suggestions`).
const CHIPS_MOST: usize = 3;

/// How many files that were refused one drop or pick is told by name in the Thread; the rest of them are told as one count (`attach`).
pub(super) const REFUSALS_SAID: usize = 3;

/// Whether the skills are to be looked for (again): none were read, or they were read for another folder or agent than the ones asked for now (a Thread that went on with another agent, or
/// in another folder, has other skills). Skills that were put in by hand have no key and are kept.
pub(super) fn skills_to_read(have: bool, read_for: Option<&(Option<PathBuf>, String)>, now: &(Option<PathBuf>, String)) -> bool {
    !have || read_for.is_some_and(|was| was != now)
}

/// The rows that `/model` lists, each model that shares its name with another model of the agent with where it comes from (`Pick::route`), as the chip and the list of its menu say it, so that
/// two rows of one name are two rows and the one that is picked is the one that is chosen. The route is read over all the agent's rows and not over the ones that the typed words leave.
fn routed_picks(talk: &chat_offer::Talk, mut picks: Vec<chat_offer::Pick>) -> Vec<chat_offer::Pick> {
    if !picks.iter().any(|pick| pick.what == crate::chat::setting_notes::WHAT_MODEL) {
        return picks;
    }
    let Some(control) = talk.footer().model else { return picks };
    for pick in picks.iter_mut().filter(|pick| pick.what == crate::chat::setting_notes::WHAT_MODEL && pick.id == control.id) {
        if let Some(route) = model_menu::chip_route_for(&control.rows, &pick.value) {
            pick.route = route.short;
        }
    }
    picks
}

/// The key of the stop of the Tab key that the chip at `place` of the row stands on. A stop belongs to a place and not to a chip: when the
/// chip that has the keyboard is taken, the one after it moves up into its place and the ring goes on with it.
fn chip_place(place: usize) -> String {
    format!("chat-suggest-place-{place}")
}

/// How long the earlier Threads that were read stay as they are, before the next `@` reads them again.
const THREADS_FRESH: Duration = Duration::from_secs(30);

/// How long the files of the folder that were read stay as they are, at the least, before the next `@` reads the folder again: an agent makes files all the time, and a list that was read at the first `@` of a
/// Thread never had the ones that came after it. A read that took long waits longer (`ChatView::index_took`).
pub(super) const INDEX_FRESH: Duration = Duration::from_secs(15);

/// How long the commits and the branches that were read stay as they are, before the next `@git:` reads them again.
const HISTORY_FRESH: Duration = Duration::from_secs(10);

/// How much harder than the name of a Thread the agent's word shrinks when the row is too narrow: flex shrinks the parts in proportion to
/// `shrink * width`, so a factor this large leaves the name of the row less than a thousandth of a point of what the word gives up, and the
/// word is gone (it has no width left to give) before the name is cut at all.
const AGENT_GIVES_WAY: f32 = 1.0e6;

/// The same for the arrow that opens the passages of a Thread on the row that is chosen: it gives way after the agent's word and long before the name, which keeps all of its width where the
/// arrow can be spared.
const DOOR_GIVES_WAY: f32 = 1.0e3;

/// The gap between the parts of a row of the `@` list (the mark, the name, the note); the two parts of a Thread's note take it back between
/// themselves (`thread_tail`), so the one number is named here for both.
const ROW_GAP: f32 = S3;

/// How wide the tag that says whose an assistant is may grow, in points: the folder of a Project has the name that a person gave it, and the name of the row gives way to the tag, so the tag
/// is cut at its end past this and never takes the row.
const WHOSE_MOST: f32 = 96.0;

/// The note of the row of an earlier Thread as two parts, named `offer-N-agent` and `offer-N-ago` (`Offer::note` says it as one line, for
/// everything that is not this row): the agent's word, which takes the room that is left and gives way first, and how long ago, which keeps
/// its width. The pair stands at the row's right edge, the word first. The two stand against each other, as the one line `Claude Code ·
/// yesterday` that the note was: the word ends in the space that line had, and the row's own gap (it is between every two of the row's
/// parts) is taken back from `ago`, so that the pair is not a gap wider than the line was, and so that when the word is gone there is one
/// gap between the name and `ago`, not two.
fn thread_tail(earlier: &chat_offer::Earlier, at: usize, theme: Theme) -> [AnyElement; 2] {
    let mut agent = div()
        .ml_auto()
        .min_w_0()
        .truncate()
        .text_size(px(META))
        .text_color(dim(theme))
        .child(SharedString::from(format!("{} \u{b7} ", earlier.product.name())));
    agent.style().flex_shrink = Some(AGENT_GIVES_WAY);
    let ago = div().flex_none().ml(px(-ROW_GAP)).text_size(px(META)).text_color(dim(theme)).child(SharedString::from(earlier.ago.clone()));
    [named(agent, move || format!("offer-{at}-agent")).into_any_element(), named(ago, move || format!("offer-{at}-ago")).into_any_element()]
}

/// How wide the list of offers is: Cursor's slash list is 300 wide (`ComposerSlashMenu`, `contentWidth`) and its mention list 240 to 250 (`.mentions-menu`); one width for both, and
/// never wider than the card it stands on. It is a small popover at the field and not a panel as wide as the card (his A1146).
pub(super) const POPOVER_WIDTH: f32 = 300.0;

/// How tall a head over a part of the list is: its small line and the room above it.
const HEAD_ROW: f32 = S1 + 1.0 + super::newroom::SMALL_LINE;

/// What the list of offers is made of: a list of step 1 with the corner of a popup (`design::POP.list()`: a `Popup`, 16, the rung that his A1065a-b gave to the list of offers over a
/// Thread's field, where Cursor's typeahead has 12 and the ladder has no rung there), 4 round its rows, the tight shadow and the one ring, its rows in a column 1 point apart. It floats:
/// nothing under it moves when it comes or goes.
fn list_body(theme: &Theme) -> gpui_kit::Div {
    named(div(), || "chat-offers".to_string()).flex().flex_col().gap(px(1.0)).elevated(theme, design::POP.list())
}

/// The list where the field has not drawn the word that is completed yet (the first frame of a word that was typed in it): `POPOVER_WIDTH` wide at the field's left edge, `S2` over the card
/// and its `lift`. The frame after has the word's place and the list stands there (`field::offers_at`).
pub(super) fn list_frame(theme: &Theme, lift: f32) -> gpui_kit::Div {
    list_body(theme).absolute().left(px(0.0)).w(px(POPOVER_WIDTH)).max_w_full().bottom(relative(1.0)).mb(px(S2 + lift))
}

/// The list of a word on the first line, drawn with its left edge at `left`, a place in the window's points that `offers_at::place` gives. The list is laid out over the card, at the card's own
/// left edge, so that it goes with a field that glides; this puts it across to where the rule says, in the frame that it is laid out in. A place in the card's frame was once worked out from
/// where the field says its text is, less the room of the card of two rows round it, but the text of the card of one row stands after the `+`, thirty points further in: the list stood that
/// much short of the word, and at the narrowest pane it stood past the window's left edge. The card's edge is never asked, so no card can be taken for another.
///
/// The move is made as the model menu's is (`model_menu::inside`): an offset of everything that is drawn and placed from the list's root, so its rows, their boxes and their hitboxes ride with it
/// and it lags no frame behind the layout.
struct AtLeft {
    left: f32,
    child: Option<AnyElement>,
}

impl AtLeft {
    fn new(left: f32, child: impl IntoElement) -> Self {
        AtLeft { left, child: Some(child.into_any_element()) }
    }
}

impl IntoElement for AtLeft {
    type Element = AtLeft;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for AtLeft {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, _id: Option<&GlobalElementId>, _inspector_id: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, Self::RequestLayoutState) {
        let mut child = self.child.take().expect("the list is laid out once in a frame");
        (child.request_layout(window, cx), child)
    }

    fn prepaint(&mut self, _id: Option<&GlobalElementId>, _inspector_id: Option<&InspectorElementId>, bounds: Bounds<Pixels>, child: &mut Self::RequestLayoutState, window: &mut Window, cx: &mut App) {
        // `bounds` is where the layout put the list, at the card's left edge; the move is what takes it from there to `left`, in the same real points of the window.
        let moved = self.left - f32::from(bounds.origin.x);
        window.with_element_offset(point(crate::scale::raw(moved), gpui_kit::px(0.0)), |window| {
            child.prepaint(window, cx);
        });
    }

    fn paint(&mut self, _id: Option<&GlobalElementId>, _inspector_id: Option<&InspectorElementId>, _bounds: Bounds<Pixels>, child: &mut Self::RequestLayoutState, _prepaint: &mut Self::PrepaintState, window: &mut Window, cx: &mut App) {
        child.paint(window, cx);
    }
}

/// How tall the list of offers is, in design points, for the rows it shows, the heads over parts of them and the row of `Manage skills` that the `/` list ends in: the panel's room round
/// it, a row each and a head each, with one point between all of them. Said from the rows, because the field has to know before the frame is drawn whether the list will reach over the
/// head of the pane (`newroom::list_height`): a list that is measured is a frame late.
pub(super) fn popover_height(rows: usize, heads: usize, manage: bool) -> f32 {
    let parts = rows + heads + usize::from(manage);
    2.0 * S1 + (rows + usize::from(manage)) as f32 * OFFER_ROW + heads as f32 * HEAD_ROW + parts.saturating_sub(1) as f32
}

/// A row of the card of the chip `Files`: what is offered, drawn as a row of the `@` list is and not as a file that goes with the message: its picture (`parts` begin with it: a `+`
/// where an attached file has the glyph of its type), its words, and at its end a cross to turn it away. Two parts side by side and not one in the other, so that a click on the
/// cross is not also a click on the row: the body takes the suggestion (`id`, which is the id a script clicks; `stop` is its place in the walk of the Tab key, with the grey ring
/// of the keyboard, and Enter and Space take it as a click does) and the cross turns it away (`dismiss`, known as `{name}-dismiss`). The whole row is known as `name`.
#[allow(clippy::too_many_arguments)]
fn suggestion_row(
    id: impl Into<gpui_kit::ElementId>,
    name: String,
    parts: Vec<AnyElement>,
    title: &str,
    tip: String,
    stop: gpui_kit::FocusHandle,
    accept: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    dismiss: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    theme: Theme,
) -> AnyElement {
    let id: gpui_kit::ElementId = id.into();
    let body = div()
        .id(id.clone())
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .items_center()
        .gap(px(S2))
        .pl(px(S2))
        .shaped(Form::Chip)
        .cursor_pointer()
        .tooltip(widgets::tip_with(title.to_string(), tip, theme))
        .on_click(accept)
        .children(parts);
    let body = crate::controls::key_stop(body, &stop, name.clone(), &theme);
    let cross = named(
        div()
            .id((id.clone(), "dismiss"))
            .flex_none()
            .size(px(OFFER_ROW))
            .flex()
            .items_center()
            .justify_center()
            .cursor_pointer()
            .lit(&theme, Lit::IconButton)
            .on_click(dismiss)
            .tip_beside(widgets::tip(tr!("Dismiss"), None, None, theme))
            .child(glyph(assets::CLOSE, crate::controls::ICON_SMALL, theme.text_faint)),
        {
            let name = name.clone();
            move || format!("{name}-dismiss")
        },
    );
    named(
        div().id((id, "row")).min_w_0().h(px(OFFER_ROW)).flex().items_center().shaped(Form::Chip).lit_shaped(&theme, Lit::Menu).child(body).child(cross),
        move || name.clone(),
    )
    .into_any_element()
}

/// How long the words of the field must have been left alone before a Backspace on the empty field is a press of its own and not the repeat of the held key that emptied it.
const CHIPS_AFTER_TYPING: Duration = Duration::from_millis(300);

impl ChatView {
    /// ⌘V with a picture on the clipboard (a screenshot) and no words: the picture goes along with the next message, as a
    /// file that is written for it, as a dropped picture does. Whether the key was the picture's; with words on the
    /// clipboard it is the field's, unless they are long: a paste of more than `paste_chip::MOST_CHARS` characters is a chip over the field
    /// (`paste_chip`), except where ⇧⌘V asked for the words as they are, and even then a paste that is too big for the field (a megabyte, or ten thousand lines) is a chip the first time
    /// (`paste_big_as_file`). Only where the files are the agent's too.
    ///
    /// Files that were copied in the Finder (and folders) paste as their paths, where the person would otherwise get their names alone, except the pictures
    /// among them, which go along with the message as a dropped one does (`paste_files`): where the agent takes none, or the picture is too large, `attach` says
    /// so and the path is not pasted in its place. So are words that are the path of one picture and nothing else, with the picture's bytes beside them or not.
    /// ⇧⌘V asks for the words as they are: the paths of all the files, and any words. A web address or a mail address that is all there is on the clipboard, pasted over
    /// words that are selected, makes them a link to it (`paste_link`), unless ⇧⌘V asked for the words as they are. Words that carry hidden characters (the tag block, which no person sees
    /// and a model reads) go on without them, whichever of these they are, and a line says how many went (`paste_cleaned`).
    pub(super) fn paste_picture(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        // Read first and at once, so that the flag of ⇧⌘V never waits for a paste that is not this one.
        let as_text = paste_chip::taken_as_text();
        // The words that it brings are the person's to keep in the field, whatever their number (`fold_big_field`).
        self.field_as_text |= as_text;
        // A pasted address over selected words is a link, here and on another computer alike.
        if !as_text && self.paste_link(window, cx) {
            return true;
        }
        if !self.local {
            let item = cx.read_from_clipboard();
            if self.paste_cleaned(item.as_ref(), as_text, window, cx) {
                return true;
            }
            // Words paste as words (the field's own paste); a picture or files with no words have no road to an agent on another Computer, and the key says so where it would do nothing.
            let alone = item.is_some_and(|item| item.text().is_none() && (paths_on(&item).is_some() || picture_on(&item).is_some()));
            if alone {
                self.quiet_once(Reason::NoFilesToAnotherComputer.at(Spot::Note), cx);
            }
            return alone;
        }
        let item = cx.read_from_clipboard();
        if let Some(paths) = item.as_ref().and_then(paths_on) {
            let (pictures, others) = if as_text { (Vec::new(), paths) } else { paste_files::sort(paths) };
            if !others.is_empty() {
                let words = path_words(&others);
                self.composer.update(cx, |input, cx| input.insert(words, window, cx));
            }
            if !pictures.is_empty() {
                self.attach_in_words(&pictures, window, cx);
            }
            return true;
        }
        if !as_text && let Some(path) = item.as_ref().and_then(paste_files::picture_in) {
            self.attach_in_words(&[path], window, cx);
            return true;
        }
        // Words that carry hidden characters go on as the words without them (`paste_cleaned`), a chip or the field's, with a line that says how many went.
        if self.paste_cleaned(item.as_ref(), as_text, window, cx) {
            return true;
        }
        if !as_text && self.paste_chip(item.as_ref(), window, cx) {
            return true;
        }
        // Words that are too big for the field are a file even where ⇧⌘V asked for words, once; the same key again forces them (`paste_big_as_file`).
        if as_text && self.paste_big_as_file(item.as_ref(), window, cx) {
            return true;
        }
        // A picture over the most that goes with a message is weighed before anything is made of it: it is not copied, hashed and written to the disk to be refused after.
        if let Some(size) = item.as_ref().and_then(picture_size_on)
            && let Some(said) = refusal_words(tr!("Pasted image"), size, false, "")
        {
            self.terminal.update(cx, |terminal, cx| terminal.note(&said, cx));
            return true;
        }
        let Some(picture) = item.as_ref().and_then(picture_on) else { return false };
        let path = match keep_picture(&picture, &pasted_dir()) {
            Ok(path) => path,
            Err(why) => {
                // A picture that could not be kept is told, as a text that could not be is (`paste_chip`): the key was the picture's, and nothing would otherwise show that it did anything.
                let lead = tr!("Pasted image");
                self.terminal.update(cx, |terminal, cx| terminal.note(&tr_f!("{lead}: it could not be kept for the message: {}", crate::io_words::why(&why), lead = lead), cx));
                return true;
            }
        };
        self.attach_in_words(&[path], window, cx);
        true
    }

    /// Paths that were dropped on the field: files go along with the message, a folder is its path in the words, as a paste of one is.
    pub(super) fn drop_paths(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        if !self.local {
            self.quiet_once(Reason::NoFilesToAnotherComputer.at(Spot::Note), cx);
            return;
        }
        let (folders, files): (Vec<PathBuf>, Vec<PathBuf>) = paths.iter().cloned().partition(|path| path.is_dir());
        if !folders.is_empty() {
            let words = path_words(&folders);
            self.composer.update(cx, |input, cx| input.insert(words, window, cx));
        }
        self.attach_in_words(&files, window, cx);
    }

    /// A picture that was not attached is offered as its path, in the words of the message.
    pub(super) fn use_path_offer(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix < self.path_offers.len() {
            let path = self.path_offers.remove(ix);
            let words = path_words(&[PathBuf::from(path)]);
            self.composer.update(cx, |input, cx| input.insert(words, window, cx));
            cx.notify();
        }
    }

    /// The folders that the agent has besides the one it works in, as its engine told them (`project_folders`): the files that its answers name in them are chips too (`file_chip`).
    pub(super) fn also_roots(&self, cx: &App) -> Vec<PathBuf> {
        crate::project_folders::words::head_places(self.terminal.read(cx).project_folders_told())
    }

    /// Where the agent works is where the pane is; what the conversation says of it is for reading, and is the way to it when the
    /// pane does not know.
    pub(super) fn agent_root(&self, cx: &App) -> Option<PathBuf> {
        self.terminal
            .read(cx)
            .cwd
            .clone()
            .or_else(|| self.terminal.read(cx).chat().and_then(chat::ChatLog::folder))
    }

    /// The texts that name the Thread's folder are made again when the folder is not the one they were made for (`chat::folder_forms`, b777): what
    /// the engine said for it and the folder of the pane are what they stand on. The disk is asked here, once for a folder (the real text of a folder
    /// reached through a link is what an agent that says where it is says), and never by a row or a frame; where the agent is on another computer
    /// the folder is of that disk and only the engine's words are a form.
    pub(super) fn folder_forms_sync(&mut self, cx: &App) {
        let term = self.terminal.read(cx);
        // Asked at each word the agent says: nothing is copied while the folder is the same.
        let words = term.chat().map_or("", |log| log.cwd.as_str());
        if self.folder_forms_for.0 == words && self.folder_forms_for.1 == term.cwd {
            return;
        }
        let (words, pane) = (words.to_string(), term.cwd.clone());
        // The real form of a folder is asked of the disk on a thread of its own and waited for a blink (`stuck_disk`): a Thread in a folder on a mount that does not answer is made, and shown, with the forms it
        // has, and they are made again at the next word of the agent's, when the folder has answered.
        let answered = std::cell::Cell::new(true);
        let forms = if self.local {
            let said = term.chat().and_then(chat::ChatLog::folder);
            let folders: Vec<&Path> = said.iter().chain(pane.iter()).map(PathBuf::as_path).collect();
            chat::folder_forms::Forms::build(&words, &folders, |folder| {
                let asked = folder.to_path_buf();
                match crate::stuck_disk::looked("real", folder, move || crate::os_fs::canonical(&asked).ok()) {
                    Some(real) => real,
                    None => {
                        answered.set(false);
                        None
                    }
                }
            })
        } else {
            chat::folder_forms::Forms::build(&words, &[], |_| None)
        };
        self.folder_forms = std::rc::Rc::new(forms);
        if answered.get() {
            self.folder_forms_for = (words, pane);
        }
    }

    /// The folder of the conversation (`ChatLog.cwd`, with a leading `~` expanded), falling back to the pane's folder.
    pub(super) fn suggestion_base(&self, cx: &App) -> Option<PathBuf> {
        let term = self.terminal.read(cx);
        term.chat()
            .and_then(chat::ChatLog::folder)
            .or_else(|| term.cwd.clone())
    }

    /// A path that a row of a tool said is pressed: the window is asked to show that file (`turn::open_target` says which, from where
    /// the agent works). Where the agent is on another computer the file is not on this one, and nothing is asked.
    pub(super) fn open_said_path(&mut self, said: &str, cx: &mut Context<Self>) {
        if !self.local {
            return;
        }
        let root = self.agent_root(cx).unwrap_or_default();
        if let Some((path, line)) = turn::open_target(&root, said) {
            Self::show_file(path, line, cx);
        }
    }

    /// The window is asked to show a file: at the line the words named, when they named one (line 0 is none), and as it opens otherwise.
    fn show_file(path: PathBuf, line: Option<usize>, cx: &mut Context<Self>) {
        match line.filter(|line| *line > 0) {
            Some(line) => cx.emit(ChatEvent::OpenFileAt(path, line)),
            None => cx.emit(ChatEvent::OpenFile(path)),
        }
    }

    /// A link of the words whose destination is a path (`file_chip::file_of_link`) is pressed: where that is a file of this computer, under the folder the agent works in, the window is asked to show it, as it is for
    /// a chip of the same words. Says whether it was one; a path to nothing, or a Thread of another computer, is left to what a press on a link does.
    pub(super) fn open_linked_file(&mut self, said: &str, cx: &mut Context<Self>) -> bool {
        if !self.local {
            return false;
        }
        let root = self.agent_root(cx).unwrap_or_default();
        // Whether it is a file is what the chip of the same words says (`file_chip::is_there`: the folder is asked on a thread of its own and waited for one moment, and what it said last is told while it does
        // not answer), so that a press on a folder that is stuck does not hold the window, and a link is a file where a chip of the same words is one.
        let Some((path, line)) = turn::open_target(&root, said).filter(|(path, _)| file_chip::is_there(&root, path)) else { return false };
        Self::show_file(path, line, cx);
        true
    }

    /// The rows of the `/` menu for what was typed after the slash, and which of them is which of the commands that only the window has (`slash_doors::woven`): what `chat_offer::offers` lists, with the
    /// window's own `/settings` in a Thread of an agent that has a sheet, in the place of the agent's command of that name. The card of `/help` is made of the same rows, so that it says what the menu says.
    pub(super) fn command_rows(&self, talk: &chat_offer::Talk, skills: &[chat_offer::Skill], typed: &str, most: usize, cx: &App) -> (Vec<Offer>, Vec<Option<slash_doors::Door>>) {
        let rows = chat_offer::offers(talk, skills, typed, most);
        let rows = match self.settings_agent(cx) {
            Some(vendor) => chat_offer::with_settings(rows, typed, most, vendor.spec().display_name),
            None => rows,
        };
        slash_doors::woven(rows, talk, skills, typed, most)
    }

    /// What is written is read again: what is offered goes with the word that the caret is at the end of. At a `/` that begins the
    /// message: what the window does for the thread itself, the commands of the agent, and the skills and commands that the agents keep
    /// in their folders on this computer, each with whose it is, and, once something is typed, the commands that only the agent's own
    /// screen has (`chat_offer::offers`). After the name of a command of the window's own that lists values (`/model `): the values.
    /// At an `@` (where the agent is on this computer): the files and folders of the project, and the changes, the nearest terminal, a
    /// page and a symbol, which go along as pills.
    pub(super) fn offer(&mut self, cx: &mut Context<Self>) {
        // The texts that name the Thread's folder are the ones that the files it worked on are cut by (`recent_files`): made again where the folder is not the one they were made for.
        self.folder_forms_sync(cx);
        let (text, cursor) = {
            let composer = self.composer.read(cx);
            (composer.value().to_string(), composer.cursor())
        };
        // A question that waits is answered in the field, and the message is not what is written.
        let restarting = self.restarting;
        let (talk, usable) = match self.terminal.read(cx).chat() {
            Some(log) if (log.ready || restarting) && !log.over && log.asked().is_none() => (chat_offer::Talk { git: self.git_view_now(cx).known, side: text.starts_with('/') && self.side_in_reach(cx), ..chat_offer::Talk::of(log, self.local) }, true),
            _ => (chat_offer::Talk::default(), false),
        };
        // An agent that is on its way has told no commands yet: the `/` list waits for it, but the files of the folder are the window's own and
        // `@` offers them from the first frame, so that a message that waits can name them.
        let starting = !usable && self.takes_words(cx) && self.terminal.read(cx).chat().is_some_and(|log| log.asked().is_none());
        let who = talk.who.clone();
        let root = self.agent_root(cx);
        let word = if usable {
            chat_offer::word_at(&text, cursor)
        } else if starting {
            chat_offer::word_at(&text, cursor).filter(|word| word.kind != OfferKind::Command)
        } else {
            None
        };
        let argument = if usable && word.is_none() { chat_offer::argument_in(&talk, &text, cursor) } else { None };
        // The passages of a Thread are listed while the word that opened them is the one that is written (`view_passages`): another word, or none, ends them.
        if self.passaging.is_some() && !word.as_ref().is_some_and(|word| word.kind == OfferKind::File && self.passaging_holds(word)) {
            self.passaging = None;
        }
        let mut doors = Vec::new();
        let rows = match &word {
            Some(word) if self.passaging.is_some() => self.passage_rows(&word.typed),
            Some(word) if word.kind == OfferKind::Command => {
                self.want_skills(root.as_deref(), &who, cx);
                let skills = self.mentions.skills.clone().unwrap_or_default();
                let (rows, door_rows) = self.command_rows(&talk, &skills, &word.typed, OFFERS_MOST, cx);
                // What is typed is all of the one command that goes with it: Enter is for sending it.
                if text.get(word.range.clone()).is_some_and(|typed| chat_offer::is_all_typed(&rows, typed)) {
                    Vec::new()
                } else {
                    doors = door_rows;
                    rows
                }
            }
            Some(word) if self.local && root.is_some() => {
                let root = root.unwrap_or_default();
                self.want_index(&root, cx);
                // The folders that the agent has besides its own (`more_files`) are read as the Thread's own is, away from the keys, and only the ones that its engine said it has.
                let others = if more_files::names_a_file(&word.typed) { self.also_roots(cx) } else { Vec::new() };
                self.want_more_files(&root, &others, cx);
                let lowered = word.typed.to_ascii_lowercase();
                if lowered.starts_with("sym") {
                    self.want_symbols(&root, cx);
                }
                let git = self.is_repo(&root);
                // The commits and the branches are read once, when the first `@git:` is typed, as the symbols are.
                if git && chat_offer::git_asked(&word.typed) {
                    self.want_history(&root, cx);
                }
                // Claude Code's own subagents (`@agent-`) are read once for the folder, when an `@` is typed in its Thread.
                self.want_agents(&root, &who, cx);
                let terminal = (lowered.is_empty() || "terminal".starts_with(&lowered)) && self.mentions.terminal.as_ref().is_some_and(|source| source(cx, 1).is_some());
                let ready = self.indexed_for.as_ref() == Some(&root) || self.indexed_near_for.as_ref() == Some(&root);
                // A root that is too wide to be walked (`disk::too_wide_to_index`) offers the entries of the one folder that the typed path has reached, in the place of the files of a walk.
                let wide = crate::disk::too_wide_to_index(&root, &crate::os_paths::home_dir()).then(|| self.wide_entries(&root, &word.typed));
                let files: &[String] = match (&wide, &self.index) {
                    (Some((files, _)), _) => files.as_slice(),
                    (None, Some(index)) if ready => index.as_slice(),
                    _ => &[],
                };
                let folders: &[String] = match (&wide, &self.mentions.folders) {
                    (Some((_, folders)), _) => folders.as_slice(),
                    (None, Some(list)) if ready => list.as_slice(),
                    _ => &[],
                };
                let symbols: &[chat_offer::Symbol] = match &self.mentions.symbols {
                    Some(list) if self.mentions.symbols_for.as_ref() == Some(&root) => list.as_slice(),
                    _ => &[],
                };
                let history: &[chat_offer::GitRef] = match &self.mentions.history {
                    Some((was, list)) if was == &root => list.as_slice(),
                    _ => &[],
                };
                let agents: &[chat_offer::Skill] = match &self.mentions.agents {
                    Some(((was, by), list)) if was == &root && by == &who => list.as_slice(),
                    _ => &[],
                };
                // `@thread:` asks for the earlier Threads alone, as `folder:` does for the folders.
                let alone = thread_refs::named_alone(&word.typed).is_some();
                // The files that the Thread worked on last stand before the others that go with what is typed (`recent_files`).
                let recent = self.recent_files(&root, cx);
                // What the last key's words went with is kept for this key's (`file_find::Narrowing`), for these lists and no others.
                if let Some((files, folders)) = &wide {
                    self.found_files.borrow_mut().is_for(files);
                    self.found_folders.borrow_mut().is_for(folders);
                } else if ready {
                    if let Some(list) = &self.index {
                        self.found_files.borrow_mut().is_for(list);
                    }
                    if let Some(list) = &self.mentions.folders {
                        self.found_folders.borrow_mut().is_for(list);
                    }
                }
                let mut rows = if alone {
                    Vec::new()
                } else {
                    let keep = chat_offer::Keep { files: Some(&self.found_files), folders: Some(&self.found_folders) };
                    chat_offer::mentions_kept(&chat_offer::Sources { files, folders, symbols, git, terminal, history, agents, recent: &recent }, &word.typed, OFFERS_MOST, keep)
                };
                // The best files of the other folders stand after the Thread's own, each by its place; nothing typed yet is the Thread's own folder's to offer.
                if !alone && !others.is_empty() && !word.typed.trim().is_empty() {
                    rows = more_files::merged(rows, more_files::rows(&self.mentions.elsewhere.read, &word.typed), OFFERS_MOST);
                }
                // Nothing typed at such a root offers its folders as well, after its files: the entries of one folder are all that there is, and a folder is the way to what is in it.
                if !alone && word.typed.trim().is_empty() && wide.is_some() {
                    rows.extend(chat_offer::wide_root_folders(folders, OFFERS_MOST.saturating_sub(rows.len())));
                }
                // The earlier Threads of the project stand under the files, read once as the files are (see `thread_rows`). Eight rows are
                // shown, so an empty `@` would show files only: where the project has Threads a row among the hints says they are there.
                self.want_threads(&root, cx);
                if !alone && !self.earlier_threads(&root, cx).is_empty() && chat_offer::THREAD_HINT.word.starts_with(&lowered) {
                    let at = rows.iter().rposition(|row| matches!(row, Offer::Hint(_) | Offer::Context(_))).map_or(0, |at| at + 1);
                    rows.insert(at, Offer::Hint(chat_offer::THREAD_HINT));
                }
                // The assistants that a message can be handed to from here stand after the hints and before the files, as a name that is typed is a name that the person knows: a word that asks for
                // another kind of mention (`folder:`, `git:`) or for the Threads alone names none.
                if !alone && !chat_offer::git_asked(&word.typed) && !word.typed.contains(':')
                    && hand_over::chosen_word(&text, &word.range)
                {
                    let at = rows.iter().rposition(|row| matches!(row, Offer::Hint(_) | Offer::Context(_))).map_or(0, |at| at + 1);
                    // Return on an exact name reviews it even when a file or a longer name also matches.
                    let mut assistants = self.assistant_rows(&word.typed, cx);
                    let key = crate::assistants::names::typed_key(&word.typed);
                    assistants.sort_by_key(|row| crate::assistants::names::key(&row.name) != key);
                    rows.splice(at..at, assistants.into_iter().map(Offer::Assistant));
                }
                // What `@git:` asks for is the commits and the branches: no Thread is named by the word of it.
                if !chat_offer::git_asked(&word.typed) {
                    rows.extend(self.thread_rows(&root, &word.typed, cx));
                }
                rows
            }
            _ => Vec::new(),
        };
        // What follows `/model ` is not a word of its own: the values of the command are what is offered, and the one it fits is chosen.
        let (word, rows) = match argument {
            Some((which, argument)) => {
                let picks = routed_picks(&talk, chat_offer::picks(&talk, which, &argument.typed));
                (Some(argument), picks.into_iter().take(OFFERS_MOST).map(Offer::Pick).collect())
            }
            None => (word, rows),
        };
        // The arrow stays where the person put it when what is offered is read again for the same word and the row that it is on is still offered: a late answer of the disk (the files, the
        // symbols, the earlier Threads, the commits, the skills) adds rows, and does not take the choice back to the first (b4844). What is typed next is another word, and begins at the first.
        let before = self.offering.take();
        self.offering = match word {
            // The passages of a Thread: the chosen passage stays chosen when a mark is put on it or taken off (the rows change as the row that adds comes and goes), and the list is kept where it was.
            Some(word) if !rows.is_empty() && self.passaging.is_some() => {
                let at = self.passage_pick(before.as_ref(), &rows);
                let top = before.as_ref().map(|was| was.top);
                Some(Offering::new(word, rows, doors, at, top))
            }
            Some(word) if !rows.is_empty() => {
                let was = before.as_ref().filter(|was| was.word == word);
                let at = was.and_then(|was| was.rows.get(was.at)).and_then(|chosen| rows.iter().position(|row| row == chosen)).unwrap_or(0);
                let top = was.map(|was| was.top);
                let mut offering = Offering::new(word, rows, doors, at, top);
                // The keyboard stays on the action of the chosen row while the list is read again for the same word and that row is still chosen (a late answer of the disk adds rows).
                offering.aside = was.is_some_and(|was| was.aside && was.rows.get(was.at) == offering.rows.get(offering.at));
                Some(offering)
            }
            _ => None,
        };
        cx.notify();
    }

    /// Whether the folder is in a clone, which is when its changes can be named; asked of the disk once for each folder.
    pub(super) fn is_repo(&mut self, root: &Path) -> bool {
        if let Some((was, yes)) = &self.mentions.repo
            && was == root
        {
            return *yes;
        }
        // Asked on a thread of its own and waited for a blink (`stuck_disk`): a folder that does not answer is not known to be no clone, so it is no clone for now and is asked again at the next `@`.
        let asked = root.to_path_buf();
        let Some(yes) = crate::stuck_disk::looked("repo", root, move || crate::disk::root_of(&asked).join(".git").exists()) else { return false };
        self.mentions.repo = Some((root.to_path_buf(), yes));
        yes
    }

    /// The files of where the agent works are looked for, away from the keys, when the first `@` is typed, and the folders that they are in; and again at the first `@` after `INDEX_FRESH`, for the
    /// files that were made since (the list that stands is used until the new one is there, and nothing is asked twice at once).
    pub(super) fn want_index(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.indexing_for.as_deref() == Some(root) {
            return;
        }
        if self.indexed_for.as_deref() == Some(root) && self.indexed_at.is_some_and(|at| at.elapsed() < INDEX_FRESH.max(self.index_took * 8)) {
            return;
        }
        // The home, or a folder that holds it, is no project: a walk of it reads all that the person keeps and asks leave for their Documents, Desktop and Downloads, so it is not walked. What
        // is offered there is what one folder has (`wide_entries`), and the person goes one folder deeper by typing its name and a `/`.
        if crate::disk::too_wide_to_index(root, &crate::os_paths::home_dir()) {
            self.index = Some(Arc::new(Vec::new()));
            self.mentions.folders = Some(Arc::new(Vec::new()));
            self.indexed_for = Some(root.to_path_buf());
            return;
        }
        // The files of a folder are read once for all the Threads that work in it (`shared_index`): a list that another Thread read lately is this one's too, a walk that another has begun is waited for, and
        // only a Thread that finds neither walks the folder. The list that this Thread has of it is not one to take again: it asks because that one is old.
        let mine = self.index.as_ref().filter(|_| self.indexed_for.as_deref() == Some(root));
        let walker = match shared_index::claim(root, cx.entity().downgrade(), mine, |at, took| at.elapsed() < INDEX_FRESH.max(took * 8)) {
            shared_index::Claim::Take(read) => {
                self.take_index(root, &read);
                return;
            }
            shared_index::Claim::Wait => false,
            shared_index::Claim::Walk => true,
        };
        // The first levels of a folder that was not read before are read first and offered while the rest is read: in a project of hundreds of thousands of files the whole walk takes
        // seconds, and the first `@` names what is near the root at once. A list that stands already is kept in use until the new one is there.
        let first = self.indexed_for.as_deref() != Some(root);
        self.indexing_for = Some(root.to_path_buf());
        let root = root.to_path_buf();
        let looked_in = root.clone();
        cx.spawn(async move |this, cx| {
            if first {
                let near_of = root.clone();
                let (near, folders) = cx
                    .background_executor()
                    .spawn(async move {
                        let near = chat_offer::walk::index_near(&near_of);
                        let folders = chat_offer::folders_of(&near);
                        (near, folders)
                    })
                    .await;
                let wanted = this
                    .update(cx, |this, cx| {
                        if this.indexing_for.as_deref() != Some(looked_in.as_path()) {
                            return false;
                        }
                        this.index = Some(Arc::new(near));
                        this.mentions.folders = Some(Arc::new(folders));
                        this.indexed_near_for = Some(looked_in.clone());
                        this.offer(cx);
                        true
                    })
                    .unwrap_or(false);
                // A Thread that waits for another's walk has no more to do here; one that was to walk does, whether or not it is still in the folder: the Threads that wait for it are waiting for that walk.
                if !wanted && !walker {
                    return;
                }
            }
            if !walker {
                return;
            }
            let walked = Instant::now();
            let (index, folders) = cx
                .background_executor()
                .spawn(async move {
                    let index = chat_offer::walk::index_for_mentions(&root);
                    let folders = chat_offer::folders_of(&index);
                    (index, folders)
                })
                .await;
            let read = shared_index::Read { files: Arc::new(index), folders: Arc::new(folders), at: Instant::now(), took: walked.elapsed() };
            // The Threads that waited for this walk are told first, and the list is what Threads take from now on.
            for waiting in shared_index::published(&looked_in, &read) {
                waiting.update(cx, |waiting, cx| waiting.adopt_walked(&looked_in, &read, cx)).ok();
            }
            this.update(cx, |this, cx| {
                // The folder was left while its files were looked for (the agent said where it works, or the Thread moved): they are not the files of the folder that is wanted now, whose own look is the one waited for.
                if this.indexing_for.as_deref() != Some(looked_in.as_path()) {
                    return;
                }
                this.take_index(&looked_in, &read);
                this.offer(cx);
            })
            .ok();
        })
        .detach();
    }

    /// The files of the folders that the agent has besides its own are read, each on its own and away from the keys, when an `@` that can name a file is typed, and again at the first `@` after `INDEX_FRESH`
    /// (`more_files`). A folder that the agent does not have now, and a list that was told from another folder than the one the agent works in, are let go; a folder that holds more than a project is not read.
    fn want_more_files(&mut self, root: &Path, folders: &[PathBuf], cx: &mut Context<Self>) {
        let elsewhere = &mut self.mentions.elsewhere;
        elsewhere.read.retain(|read| read.from == root && folders.contains(&read.place));
        elsewhere.walking.retain(|(place, from)| from == root && folders.contains(place));
        let home = crate::os_paths::home_dir();
        for place in folders {
            let fresh = elsewhere.read.iter().any(|read| &read.place == place && read.read_at.elapsed() < INDEX_FRESH);
            let walking = elsewhere.walking.iter().any(|(walking, _)| walking == place);
            if fresh || walking || crate::disk::too_wide_to_index(place, &home) {
                continue;
            }
            elsewhere.walking.push((place.clone(), root.to_path_buf()));
            let (place, from) = (place.clone(), root.to_path_buf());
            cx.spawn(async move |this, cx| {
                let (walked, told) = (place.clone(), more_files::told_from(&place, &from));
                let files = cx.background_executor().spawn(async move { more_files::read(&walked, &told) }).await;
                this.update(cx, |this, cx| {
                    // The order of the folders is the one that the engine told them in, whichever walk ended first.
                    let order = this.also_roots(cx);
                    let elsewhere = &mut this.mentions.elsewhere;
                    // The Thread went on while the folder was read (to another folder, or the agent does not have this one any more): what was read is not wanted.
                    let Some(at) = elsewhere.walking.iter().position(|(walking, was)| walking == &place && was == &from) else { return };
                    elsewhere.walking.remove(at);
                    elsewhere.read.retain(|read| read.place != place);
                    elsewhere.read.push(more_files::Folder { place, from, files: Arc::new(files), found: Default::default(), read_at: Instant::now() });
                    elsewhere.read.sort_by_key(|read| order.iter().position(|told| told == &read.place).unwrap_or(usize::MAX));
                    this.offer(cx);
                })
                .ok();
            })
            .detach();
        }
    }

    /// The files and folders that an `@` names at a root that is too wide to be walked (`want_index`): those of the one folder that the typed path has reached (`chat_offer::folder_reached`), by
    /// their paths from the root. They are read within a blink (`stuck_disk`) and kept for the next key while the folder is the same and the read is not older than `INDEX_FRESH` (as a walk is, a
    /// file that is made meanwhile is offered after that), so that typing on in a folder asks the disk nothing; a folder that does not answer offers nothing for now, and is asked again at the next key.
    fn wide_entries(&mut self, root: &Path, typed: &str) -> (Arc<Vec<String>>, Arc<Vec<String>>) {
        let folder = chat_offer::folder_reached(typed);
        if let Some(kept) = self.mentions.wide.as_ref().filter(|kept| kept.root == root && kept.folder == folder && kept.read_at.elapsed() < INDEX_FRESH) {
            return (kept.files.clone(), kept.folders.clone());
        }
        let (asked_root, asked) = (root.to_path_buf(), folder.to_string());
        let Some(read) = crate::stuck_disk::looked("mentions-one-level", &root.join(folder), move || crate::disk::entries_one_level(&asked_root, &asked)) else {
            return (Arc::default(), Arc::default());
        };
        let (files, folders) = read.map_or_else(|| (Arc::default(), Arc::default()), |(files, folders)| (Arc::new(files), Arc::new(folders)));
        self.mentions.wide = Some(context::WideEntries { root: root.to_path_buf(), folder: folder.to_string(), files: files.clone(), folders: folders.clone(), read_at: Instant::now() });
        (files, folders)
    }

    /// The files and folders of a whole walk of `root` are the ones that this Thread offers from now on.
    fn take_index(&mut self, root: &Path, read: &shared_index::Read) {
        self.index = Some(read.files.clone());
        self.mentions.folders = Some(read.folders.clone());
        self.indexed_for = Some(root.to_path_buf());
        self.indexing_for = None;
        self.indexed_near_for = None;
        self.indexed_at = Some(read.at);
        self.index_took = read.took;
    }

    /// The walk of `root` that this Thread waited for has ended in another Thread: its list is the one that is offered, where the Thread still wants that folder's files.
    fn adopt_walked(&mut self, root: &Path, read: &shared_index::Read, cx: &mut Context<Self>) {
        if self.indexing_for.as_deref() != Some(root) {
            return;
        }
        self.take_index(root, read);
        self.offer(cx);
    }

    /// The functions and types of the source are read, once, when the first `@symbol:` is typed, from the files that the index has.
    pub(super) fn want_symbols(&mut self, root: &Path, cx: &mut Context<Self>) {
        if self.mentions.symbols_for.as_deref() == Some(root) || self.mentions.symbolling.as_deref() == Some(root) {
            return;
        }
        // The index is read first; the offers are made again when it is there, and this is asked again then.
        let Some(index) = self.index.clone().filter(|_| self.indexed_for.as_deref() == Some(root)) else { return };
        self.mentions.symbolling = Some(root.to_path_buf());
        let root = root.to_path_buf();
        let looked_in = root.clone();
        cx.spawn(async move |this, cx| {
            let found = cx.background_executor().spawn(async move { context::scan_symbols(&root, &index) }).await;
            this.update(cx, |this, cx| {
                // As for the files: what was read in a folder that was left is not the symbols of the one wanted now.
                if this.mentions.symbolling.as_deref() != Some(looked_in.as_path()) {
                    return;
                }
                this.mentions.symbols = Some(Arc::new(found));
                this.mentions.symbols_for = this.mentions.symbolling.take();
                this.offer(cx);
            })
            .ok();
        })
        .detach();
    }

    /// The skills and commands that the agents keep in their folders are looked for, once, when the first `/` is typed. Where the agent
    /// is on another computer they are not the ones that it has: none are offered.
    pub(super) fn want_skills(&mut self, root: Option<&Path>, who: &str, cx: &mut Context<Self>) {
        let key = (root.map(Path::to_path_buf), who.to_string());
        if self.mentions.skilling || !skills_to_read(self.mentions.skills.is_some(), self.mentions.skills_for.as_ref(), &key) {
            return;
        }
        if !self.local {
            self.mentions.skills = Some(Arc::default());
            self.mentions.skills_for = Some(key);
            return;
        }
        self.mentions.skilling = true;
        let root = root.map(crate::disk::root_of);
        let who = who.to_string();
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move {
                    let home = crate::os_paths::home_var().map(PathBuf::from)?;
                    Some(chat_offer::skills(&crate::library::discover_native(root.as_deref(), &home), &who))
                })
                .await
                .unwrap_or_default();
            this.update(cx, |this, cx| {
                this.mentions.skills = Some(Arc::new(found));
                this.mentions.skills_for = Some(key);
                this.mentions.skilling = false;
                this.offer(cx);
            })
            .ok();
        })
        .detach();
    }

    /// What `@terminal` reads is given by the window, which knows the panes that are beside this one.
    pub fn set_terminal_source(&mut self, source: context::TerminalSource) {
        self.mentions.terminal = Some(source);
    }

    /// Where the earlier Threads are read from, in place of the agents' own folders: a test gives it, and the window leaves it.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn set_threads_source(&mut self, source: context::ThreadsSource) {
        self.mentions.threads_source = Some(source);
    }

    /// The earlier Threads of the project are looked for away from the keys when an `@` is typed: once, and again when what was found is
    /// older than `THREADS_FRESH` (a Thread that was begun since is then in the list). Where the agent is on another computer they are
    /// not this one's: none are offered. The offers are made again when they are read.
    pub(super) fn want_threads(&mut self, root: &Path, cx: &mut Context<Self>) {
        if !self.local || self.mentions.threading {
            return;
        }
        let fresh = self.mentions.threads.as_ref().is_some_and(|(was, _)| was == root) && self.mentions.threads_at.is_some_and(|at| at.elapsed() < THREADS_FRESH);
        if fresh {
            return;
        }
        self.mentions.threading = true;
        let (root, source) = (root.to_path_buf(), self.mentions.threads_source.clone());
        // A window test never reads the agents' own folders of the computer it runs on: it is given the sessions, or has none.
        #[cfg(test)]
        let source = source.or_else(|| Some(Arc::new(|_: &Path| Vec::new())));
        cx.spawn(async move |this, cx| {
            let looked = root.clone();
            let found = cx
                .background_executor()
                .spawn(async move {
                    match source {
                        Some(source) => thread_refs::threads(source(&looked), &looked, None),
                        None => thread_refs::gather(&looked, None),
                    }
                })
                .await;
            this.update(cx, |this, cx| {
                this.mentions.threads = Some((root, Arc::new(found)));
                this.mentions.threads_at = Some(Instant::now());
                this.mentions.threading = false;
                this.offer(cx);
            })
            .ok();
        })
        .detach();
    }

    /// Where the subagents are read from, in place of the agent's folders: a test gives it, and the window leaves it.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn set_subagents_source(&mut self, source: context::SubagentsSource) {
        self.mentions.subagents_source = Some(source);
    }

    /// The subagents that Claude Code keeps as files (`.claude/agents`, and `agents` in its own folder) are looked for away from the keys when an `@` is typed in its Thread: once for each
    /// folder, since a file that is made later is read when the Thread is opened again. Where the agent is on another computer they are not this one's: none are offered, and no other agent
    /// has an `@agent-NAME` of this kind. The offers are made again when they are read.
    pub(super) fn want_agents(&mut self, root: &Path, who: &str, cx: &mut Context<Self>) {
        let key = (root.to_path_buf(), who.to_string());
        if !self.local || self.mentions.agenting || crate::sessions::Product::named(who) != Some(crate::sessions::Product::Claude) || self.mentions.agents.as_ref().is_some_and(|(was, _)| was == &key) {
            return;
        }
        self.mentions.agenting = true;
        let source = self.mentions.subagents_source.clone();
        // A window test never reads the agents' own folders of the computer it runs on: it is given the subagents, or has none.
        #[cfg(test)]
        let source = source.or_else(|| Some(Arc::new(|_: &Path| Vec::new())));
        let looked = crate::disk::root_of(root);
        let who = who.to_string();
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move {
                    match source {
                        Some(source) => source(&looked),
                        None => {
                            let Some(home) = crate::os_paths::home_var().map(PathBuf::from) else { return Vec::new() };
                            chat_offer::skills(&crate::library::discover_agents(crate::vendors::VendorId::Claude, Some(looked.as_path()), &home), &who)
                        }
                    }
                })
                .await;
            this.update(cx, |this, cx| {
                this.mentions.agents = Some((key, Arc::new(found)));
                this.mentions.agenting = false;
                this.offer(cx);
            })
            .ok();
        })
        .detach();
    }

    /// Where the commits and the branches are read from, in place of git: a test gives it, and the window leaves it.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn set_history_source(&mut self, source: context::HistorySource) {
        self.mentions.history_source = Some(source);
    }

    /// The commits and the branches of the clone are read away from the keys when `@git:` is typed: once, and again when what was read is older than `HISTORY_FRESH` (a commit that was made
    /// since is then in the list). Where the agent is on another computer they are not this one's: none are offered. The offers are made again when they are read.
    pub(super) fn want_history(&mut self, root: &Path, cx: &mut Context<Self>) {
        if !self.local || self.mentions.historying {
            return;
        }
        let fresh = self.mentions.history.as_ref().is_some_and(|(was, _)| was == root) && self.mentions.history_at.is_some_and(|at| at.elapsed() < HISTORY_FRESH);
        if fresh {
            return;
        }
        self.mentions.historying = true;
        let (root, source) = (root.to_path_buf(), self.mentions.history_source.clone());
        cx.spawn(async move |this, cx| {
            let looked = root.clone();
            let found = cx
                .background_executor()
                .spawn(async move {
                    match source {
                        Some(source) => source(&looked),
                        None => context::history_of(&looked, std::time::SystemTime::now()),
                    }
                })
                .await;
            this.update(cx, |this, cx| {
                this.mentions.history = Some((root, Arc::new(found)));
                this.mentions.history_at = Some(Instant::now());
                this.mentions.historying = false;
                this.offer(cx);
            })
            .ok();
        })
        .detach();
    }

    /// The earlier Threads that were read for `root`, newest first, without the one this Thread is in (the session of its own pane): none
    /// before they are read or for another folder than the one they were read for.
    fn earlier_threads(&self, root: &Path, cx: &App) -> Vec<thread_refs::Thread> {
        let Some((_, list)) = self.mentions.threads.as_ref().filter(|(was, _)| was == root) else { return Vec::new() };
        let own = self.terminal.read(cx).session().filter(|session| !session.is_empty()).map(str::to_string);
        list.iter().filter(|thread| own.as_deref() != Some(thread.id.as_str())).cloned().collect()
    }

    /// The rows of the earlier Threads that go with what was typed after the `@`, under the files.
    pub(super) fn thread_rows(&self, root: &Path, typed: &str, cx: &App) -> Vec<Offer> {
        let now = crate::sessions::wall_now();
        thread_refs::offers(&self.earlier_threads(root, cx), typed, thread_refs::OFFERED_MOST).iter().map(|thread| Offer::Thread(thread.earlier(now))).collect()
    }

    /// An earlier Thread that was chosen is read, away from the keys, and goes along with the message as a chip and a block. The block
    /// names `thread_read` only when this Thread has Cursio's tools, for the tool would not be there to call otherwise.
    pub(super) fn read_thread(&mut self, earlier: &chat_offer::Earlier, cx: &mut Context<Self>) {
        let found = self.mentions.threads.as_ref().and_then(|(_, list)| list.iter().find(|thread| thread.product == earlier.product && thread.id == earlier.id).cloned());
        let Some(thread) = found else { return };
        let tools = self.tools.is_some();
        self.read_context(context::Want::Thread(Box::new(thread), tools), cx);
    }

    /// Backspace at the very start of the field, with nothing selected, takes back a chip of the row over the field: with the field EMPTY the last one, whatever it is (a file, a
    /// pill of what a mention read, a Thread), and with words in it the last chip of an earlier Thread, which is the one that stands before the words. A chip is not a letter,
    /// and this is the way to take it back with the keyboard. Anywhere else Backspace is the field's own, and so is the key that empties the field when it is held: the repeat of
    /// it, a moment after the last letter went, takes nothing (`CHIPS_AFTER_TYPING`). Whether the key was this one's.
    pub(super) fn take_back_chip(&mut self, cx: &mut Context<Self>) -> bool {
        let composer = self.composer.read(cx);
        if composer.cursor() != 0 || !composer.selected_range().is_empty() {
            return false;
        }
        let settled = self.last_typed.is_none_or(|at| widgets::now().saturating_duration_since(at) >= CHIPS_AFTER_TYPING);
        let at = if composer.value().is_empty() && settled {
            self.files.len().checked_sub(1)
        } else {
            self.files.iter().rposition(|file| file.pill.as_ref().is_some_and(|pill| matches!(pill.kind, context::Kind::Thread | context::Kind::Quote)))
        };
        let Some(at) = at else { return false };
        self.detach(at, cx);
        true
    }

    /// The last lines of the nearest terminal go along with the message, as a pill.
    pub(super) fn read_terminal(&mut self, cx: &mut Context<Self>) {
        let made = match self.mentions.terminal.as_ref().and_then(|source| source(cx, context::TERMINAL_LINES)) {
            Some((title, tail)) => context::terminal_snapshot(&title, &tail),
            None => Err(tr!("there is no terminal beside this Thread").to_string()),
        };
        self.context_made(context::Kind::Terminal, made, cx);
    }

    /// What a mention names is read, away from the keys (a program may be waited for), and goes along with the message as a pill. While
    /// it is read the pill says so, and the message is held back: it is not sent without what it names.
    pub(super) fn read_context(&mut self, want: context::Want, cx: &mut Context<Self>) {
        let Some(root) = self.agent_root(cx).filter(|_| self.local) else { return };
        let (kind, words) = (want.kind(), want.words());
        if self.mentions.reading.iter().any(|(was, same)| *was == kind && *same == words) {
            return;
        }
        self.mentions.reading.push((kind, words.clone()));
        let files = self.index.clone();
        cx.spawn(async move |this, cx| {
            let made = cx.background_executor().spawn(async move { context::read(&root, &want, files.as_deref().map_or(&[][..], |list| list.as_slice())) }).await;
            this.update(cx, |this, cx| {
                if let Some(at) = this.mentions.reading.iter().position(|(was, same)| *was == kind && *same == words) {
                    this.mentions.reading.remove(at);
                }
                this.context_made(kind, made, cx);
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// What was read for a mention goes along as a pill, or the conversation says why it could not.
    pub(super) fn context_made(&mut self, kind: context::Kind, made: Result<context::Snapshot, String>, cx: &mut Context<Self>) {
        match made {
            Ok(snapshot) => {
                self.keep_context(snapshot, cx);
            }
            Err(why) => self.terminal.update(cx, |terminal, cx| terminal.note(&format!("@{}: {why}", kind.word()), cx)),
        }
        cx.notify();
    }

    /// What a mention read is written to a private file, which is what goes along with the message, under a pill with its name. True
    /// when it is among the files of the message afterwards (it was put there, or it was already: the same words are the one file), false
    /// when it could not be kept or the message has all the files it takes, and a line says so.
    pub(super) fn keep_context(&mut self, snapshot: context::Snapshot, cx: &mut Context<Self>) -> bool {
        self.keep_context_as(snapshot, None, cx)
    }

    /// `keep_context` for what has a record of where it came from kept beside its file (`Beside`: a quote of an earlier Thread), which is its own file by the name the record gives it and is
    /// called by what the record says when it is rested on.
    pub(super) fn keep_context_as(&mut self, snapshot: context::Snapshot, beside: Option<view_passages::Beside>, cx: &mut Context<Self>) -> bool {
        let (word, lead) = (snapshot.kind.word(), snapshot.kind.lead());
        let tip = beside.as_ref().map(|beside| beside.tip.clone()).or_else(|| snapshot.kind.tip(&snapshot.text));
        let bytes = snapshot.text.into_bytes();
        let stem = beside.as_ref().map_or(word, |beside| beside.stem.as_str());
        let path = match keep_context_file(&bytes, stem, snapshot.kind.extension(), &context_dir()) {
            Ok(path) => path,
            Err(why) => {
                self.terminal.update(cx, |terminal, cx| terminal.note(&tr_f!("{lead}: it could not be kept for the message: {}", crate::io_words::why(&why), lead = lead), cx));
                return false;
            }
        };
        if let Some(beside) = &beside
            && let Err(why) = beside.keep(&path)
        {
            self.terminal.update(cx, |terminal, cx| terminal.note(&tr_f!("{lead}: it could not be kept for the message: {}", crate::io_words::why(&why), lead = lead), cx));
            return false;
        }
        let Some(text) = path.to_str().map(str::to_string) else { return false };
        // A card that says its file is not there does not hold the place of that file against it (`draft_missing`): the same words kept again are that file, and take the card's place below.
        let standing = self.files.iter().any(|file| file.path == text);
        if standing && !self.is_missing(&text) {
            return true;
        }
        if !self.room_for(&text) {
            let most = if snapshot.kind == context::Kind::Annotation { crate::browser::annotate::full_words() } else { tr_f!("a message can carry up to {most} files", most = MOST_FILES) };
            self.terminal.update(cx, |terminal, cx| terminal.note(&format!("{lead}: {most}"), cx));
            return false;
        }
        let lines = lines_in(&bytes);
        let pill = context::Pill { kind: snapshot.kind, label: snapshot.label, tip };
        if standing {
            // The card is the chip again where it stood, with what the file weighs now and the pill that a draft that came back from the disk never had.
            self.replace_missing(&text, bytes.len() as u64, lines);
            if let Some(file) = self.files.iter_mut().find(|file| file.path == text) {
                file.pill = Some(pill);
            }
        } else {
            self.files.push(Attached { path: text, size: bytes.len() as u64, lines, pill: Some(pill) });
        }
        self.draft_edited = true;
        self.draft_save_now(cx);
        self.settle_refusals(cx);
        true
    }

    /// The arrows choose among the offers, and go round at the ends.
    pub(super) fn offer_step(&mut self, by: isize, cx: &mut Context<Self>) {
        if let Some(offering) = self.offering.as_mut() {
            let count = offering.rows.len() as isize;
            offering.at = (offering.at as isize + by).rem_euclid(count.max(1)) as usize;
            offering.aside = false;
            offering.keep_in_sight();
            cx.notify();
        }
    }

    /// The pointer is on the row at `at` of the list as it was drawn: that row is the chosen one, so the list has one lit row and the Return that follows takes the row that is lit. The list
    /// does not scroll for it (the row is in sight).
    pub(super) fn offer_point(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some(offering) = self.offering.as_mut()
            && offering.at != at
            && at < offering.rows.len()
        {
            offering.at = at;
            offering.aside = false;
            cx.notify();
        }
    }

    /// A press on the row at `at` of the list as it was drawn: the row that was pressed is the one that is taken, wherever the list has put it since (a late answer of the disk adds rows
    /// before it), and nothing is taken where it is not offered any more (b4844).
    pub(super) fn offer_press(&mut self, at: usize, pressed: &Offer, window: &mut Window, cx: &mut Context<Self>) {
        let Some(offering) = self.offering.as_ref() else { return };
        let place = if offering.rows.get(at) == Some(pressed) { Some(at) } else { offering.rows.iter().position(|row| row == pressed) };
        if let Some(place) = place {
            self.offer_accept(Some(place), window, cx);
        }
    }

    /// The chosen offer is put in place of the word that was being written. A file is its chip in the words and nothing else: no card of it
    /// stands over the field, so it is one thing and not two, and taking the chip out leaves nothing of it behind (the agent opens the file by the
    /// words). What a mention names goes along with the message as a pill, once it is read; so does a skill of another agent, as its file.
    pub(super) fn offer_accept(&mut self, at: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        // While the passages of a Thread are listed, Return marks, adds or goes back (`view_passages`): the word is not written over until they are added.
        if self.passage_accept(at, window, cx) {
            return;
        }
        // Return, with the keyboard on the action at the end of the chosen skill, takes the action and not the skill (`skill_text`).
        if at.is_none() && self.offering.as_ref().is_some_and(|offering| offering.aside) {
            self.offer_text(None, window, cx);
            return;
        }
        let Some(Offering { word, rows, doors, at: chosen, .. }) = self.offering.take() else {
            return;
        };
        let Some(offer) = rows.get(at.unwrap_or(chosen)).cloned() else {
            return;
        };
        // An assistant is not written into the field: the window shows what would be handed over, and the words, the caret and the keyboard stay as they are (`hand_over`).
        if let Offer::Skill(skill) = &offer
            && self.blocked_command(&format!("/{}", skill.name), cx) {
            self.terminal.update(cx, |terminal, cx| terminal.note(tr!("Blocked in assistant settings"), cx));
            return;
        }
        if let Offer::Assistant(row) = &offer {
            self.hand_over(row, word.range.clone(), window, cx);
            return;
        }
        // A command that only the window has is run, as the window's own are (`slash_doors`).
        if let Some(door) = doors.get(at.unwrap_or(chosen)).copied().flatten() {
            self.accept_door(door, window, cx);
            return;
        }
        // What the window runs (a command of its own, a value of one, a screen of the agent's) is run and not written into the field, unless it only goes with the word by letters that stand apart in
        // its name and the pick never moved to it: that is a guess, so its name is put in the field to be seen, and the Return after it runs it.
        let guess = at.is_none() && chosen == 0 && chat_offer::only_apart(&offer, &word.typed);
        if !guess && self.accept_slash(&offer, window, cx) {
            return;
        }
        let text = self.composer.read(cx).value().to_string();
        // The editor counts in UTF-16 units.
        let units = |upto: usize| text.get(..upto).map_or(0, |head| head.encode_utf16().count());
        let range = units(word.range.start)..units(word.range.end);
        // omp's settings are not put in the field: the word that was begun is taken away and the sheet opens (see `omp_settings`). An earlier
        // Thread is a chip and a block: no word of it stays in the field either.
        let said = if matches!(offer, Offer::Settings(_) | Offer::Thread(_)) { String::new() } else { offer.text() };
        // A mention that was chosen stands in the words as one chip that holds the same words (`write_chip`); what is no mention is written as it always was.
        if !self.write_chip(&offer, word.range.clone(), window, cx) {
            self.composer.update(cx, |composer, cx| composer.replace_text_in_range(Some(range), &said, window, cx));
        }
        window.focus(&self.focus, cx);
        match &offer {
            Offer::Folder(path) => self.read_context(context::Want::Folder(path.clone()), cx),
            Offer::Context(chat_offer::Context::Diff) => self.read_context(context::Want::Diff { branch: false }, cx),
            Offer::Context(chat_offer::Context::BranchDiff) => {
                let want = self.picked_base(cx).map_or(context::Want::Diff { branch: true }, context::Want::DiffAgainst);
                self.read_context(want, cx)
            }
            Offer::Context(chat_offer::Context::Terminal) => self.read_terminal(cx),
            Offer::Url(url) => self.read_context(context::Want::Url(url.clone()), cx),
            Offer::Symbol(symbol) => self.read_context(context::Want::Symbol(symbol.clone()), cx),
            Offer::Git(git) => self.read_context(context::Want::Git(git.clone()), cx),
            Offer::Skill(skill) if skill.foreign => self.attach(std::slice::from_ref(&skill.path), cx),
            Offer::File(_) | Offer::Skill(_) | Offer::Command(_) | Offer::Hint(_) | Offer::Builtin(_) | Offer::Pick(_) | Offer::TerminalOnly(_) | Offer::Window(_) | Offer::Agent(_) | Offer::Cannot(_) => {}
            // Taken above, before the word is written over.
            Offer::Assistant(_) => {}
            // The rows of the passages are taken by `passage_accept` while they are listed, and are not offered otherwise.
            Offer::Quoting(_) | Offer::Passage(_) | Offer::QuoteAdd(_) | Offer::PassageNote(_) => {}
            Offer::Settings(_) => self.open_settings(window, cx),
            Offer::Thread(earlier) => self.read_thread(earlier, cx),
        }
        cx.notify();
    }

    /// The offers are let go, with what is written left as it is.
    pub(super) fn offer_close(&mut self, cx: &mut Context<Self>) {
        // Escape in the passages of a Thread is one step back, to the Threads; the next one lets the list go.
        if self.passaging.is_some() {
            self.passages_back(cx);
            return;
        }
        // With the keyboard on the action of a row, Escape gives the row back first, and the list is let go of by the next.
        if self.offer_aside_left(cx) {
            return;
        }
        if self.offering.take().is_some() {
            cx.notify();
        }
    }

    /// What is offered, for a test to read: what the rows say, and which is chosen.
    pub fn offers(&self) -> Option<(Vec<String>, usize)> {
        self.offering.as_ref().map(|offering| (offering.rows.iter().map(Offer::title).collect(), offering.at))
    }

    /// The list of offers: a small popover at the word that is being completed (`field::offers_at`) and not a panel as wide as the card, its rows the height of Cursor's typeahead, the kind of a row
    /// told by its picture and the sentence of what it does by the picked row alone (`Offer::note_shown`), no line of keys under them, the first row picked. It floats, 8 points
    /// over what is highest of what stands on the card; `lift` is how high the row of pills stands over the card's top edge (none where there is no row), which the list clears.
    pub(super) fn offers_list(&self, lift: f32, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(offering) = self.offering.as_ref() else {
            forget_named("chat-offers");
            self.offers_read.set(None);
            return None;
        };
        let theme = self.theme;
        // The `/` menu names what the agent can be told by name; where those skills are seen, and handed from one agent to another, is the
        // sheet of Customize, the last row of the menu (`build172`, C6; Cursor's `Add Skills` is its last row too). It is a row for the pointer and not a stop of the arrows.
        // The Thread's agent narrows it when it is one the card knows.
        let manage = (offering.word.kind == chat_offer::Kind::Command).then(|| {
            named(
                div()
                    .id("chat-offers-manage")
                    .h(px(OFFER_ROW))
                    .px(px(S2))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(S2))
                    .shaped(Form::Chip)
                    .cursor_pointer()
                    .text_size(px(ROW))
                    .text_color(dim(theme))
                    .lit_shaped(&theme, Lit::Menu)
                    // The field keeps the keyboard, as it does for a row of the list.
                    .on_mouse_down(MouseButton::Left, |_, window, cx| {
                        window.prevent_default();
                        gpui_kit::component::global_state::GlobalState::suppress_text_selection(cx);
                    })
                    // The same sheet that `/skills` opens (`open_skills`).
                    .on_click(cx.listener(|this, _: &ClickEvent, _, cx| this.open_skills(cx)))
                    .child(div().flex_none().child(glyph(assets::PLUS, crate::controls::ICON_SMALL, dim(theme))))
                    .child(tr!("Manage skills\u{2026}")),
                || "chat-offers-manage".to_string(),
            )
        });
        if manage.is_none() {
            forget_named("chat-offers-manage");
        }
        // A quiet head over each part of the list, where it has more than one, and over the earlier Threads under the files (see `Section::parted`).
        let sections = slash_doors::sections(&offering.rows, &offering.doors);
        let parted = slash_doors::parted(&sections);
        let mut under = None;
        let mut rows: Vec<AnyElement> = Vec::new();
        for (at, offer) in offering.in_sight().map(|at| (at, &offering.rows[at])) {
            if let Some(section) = sections[at].filter(|section| parted && under != Some(*section)) {
                rows.push(self.offer_head(section));
            }
            under = sections[at];
            let chosen = at == offering.at;
            // The facts of a row stand on every row; a sentence about what the row does is said by the picked row alone (`Offer::note_shown`).
            let (title, note) = (offer.title(), offer.note_shown(chosen));
            // A skill of this computer's folders has «Insert text» at the end of its row while it is the chosen one (`skill_text`); the keyboard on it says its name where the sentence stood.
            let text_of = if chosen { self.skill_text_for(offer) } else { None };
            let keyed = text_of.is_some() && offering.aside;
            let note = if keyed { tr!("Insert text").to_string() } else { note };
            // An earlier Thread has a name that can be long and a note that is the point of the row (whose it is, and when). The note of every
            // other row gives way to the words before it; that of a Thread is two parts, and the agent's word gives way first, then the name
            // (`thread_tail`), so that the name is as wide as its words up to where the pane is too narrow for them without the word.
            let thread = matches!(offer, Offer::Thread(_));
            // A name is as long as a person made it (a file, a commit, a Thread): in the small popover it gives way to the row's width, cut at its end, and the note after it gets only what is
            // left (`flex_1` on a basis of nothing), so a long name is never pushed out of the frame.
            let name_box = div()
                .min_w_0()
                .truncate()
                .text_size(px(ROW))
                .when(
                    matches!(offer, Offer::Command(_) | Offer::Skill(_) | Offer::Symbol(_) | Offer::Settings(_) | Offer::Builtin(_) | Offer::TerminalOnly(_) | Offer::Cannot(_)),
                    |this| this.font_family(self.mono.clone()),
                )
                // A command that this Thread cannot run is greyed, as its reason is, and so is an assistant that cannot be handed anything from here.
                .text_color(if matches!(offer, Offer::Cannot(_)) || matches!(offer, Offer::Assistant(row) if row.cannot.is_some()) { dim(theme) } else { theme.text })
                .child(SharedString::from(title));
            let name_box = if thread { named(name_box, move || format!("offer-{at}-name")).into_any_element() } else { name_box.into_any_element() };
            let tail = match offer {
                Offer::Thread(earlier) => thread_tail(earlier, at, theme).into_iter().collect(),
                _ => Vec::new(),
            };
            // A skill of the Library and a command of the agent have a tip that says where each came from on its last line, under the name and the note; a row of the window's own has none
            // (`doors` says which rows are the window's, as the part that a row stands in does).
            let mut tip = offer.tip_lines(offering.doors.get(at).copied().flatten().is_some());
            let tip_hint = tip.pop().map(SharedString::from);
            let tip_rows: Vec<widgets::TipRow> = tip.into_iter().map(|line| (SharedString::from(line), None)).collect();
            rows.push(named(
                div()
                    .id(("offer", at))
                    .h(px(OFFER_ROW))
                    .px(px(S2))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(ROW_GAP))
                    .shaped(Form::Chip)
                    .cursor_pointer()
                    // The pick is the wash, the one fill of a row that is lit in any list (the model menu's rows have no other), and not the heavier fill of a thing that is picked for good: the pointer and the
                    // arrows move it, and it is gone when they go. Said before the kind so that the pointer lays nothing over it (`Lit::has_pick`).
                    .when(chosen, |this| this.bg(design::wash(&theme)))
                    .lit_shaped(&theme, Lit::Menu)
                    .on_mouse_down(MouseButton::Left, |_, window, cx| {
                        window.prevent_default();
                        gpui_kit::component::global_state::GlobalState::suppress_text_selection(cx);
                    })
                    // The pointer takes the choice with it: the list has ONE lit row, the one that the arrows and the pointer last chose, and the Return that follows takes it.
                    .on_mouse_move(cx.listener(move |this, _: &MouseMoveEvent, _, cx| this.offer_point(at, cx)))
                    .on_click({
                        // The row that is drawn is the row that is taken, wherever the list has put it by the time the press is heard (b4844).
                        let pressed = offer.clone();
                        cx.listener(move |this, _: &ClickEvent, window, cx| this.offer_press(at, &pressed, window, cx))
                    })
                    .when(tip_hint.is_some(), move |this| this.tooltip(widgets::tip_rows_of(tip_rows, tip_hint, theme)))
                    // What kind of thing it is, as the pill of a mention shows it: the kind is told by the picture and not by a word.
                    // A value of a setting (a model, a mode, a level of thinking) is no command: the picture of one on every row says nothing, so the row begins with its name.
                    .when(!matches!(offer, Offer::Pick(_)), |this| this.child(div().flex_none().child(glyph(offer_icon(offer), crate::controls::ICON_SMALL, dim(theme)))))
                    .child(name_box)
                    // Whose a skill is: Claude, Cursor, Codex, omp or the project's: a small word, as the folder of a file is, and no pill of its own. A command of the agent's own screen says what
                    // choosing it does on the chosen row only: the heading of its group says the rest, and six rows that say it each would be a column of the same words.
                    .children(
                        offer
                            .badge_shown(chosen)
                            .filter(|_| !matches!(offer, Offer::Pick(_)) && (chosen || !matches!(offer, Offer::TerminalOnly(_))))
                            .map(|badge| {
                                let tag = div().flex_none().text_size(px(META)).text_color(dim(theme));
                                // Where two assistants have one name the tag says whose each is: it keeps its width, up to a limit, and the name of the row is what is cut.
                                let tag = if matches!(offer, Offer::Assistant(_)) { tag.max_w(px(WHOSE_MOST)).truncate() } else { tag };
                                tag.child(SharedString::from(badge.to_string()))
                            }),
                    )
                    .children(tail)
                    // The arrow that opens the passages of a Thread in this list: where the pointer or the arrows rest on a Thread that can be read (`passage_door`).
                    .children(self.passage_door(offer, at, chosen, cx))
                    .when(!thread, |this| {
                        this.child(div().flex_1().min_w_0().truncate().text_size(px(META)).text_color(dim(theme)).child(SharedString::from(note)))
                    })
                    // What is in use now is a check at the end of the row, as it is in the menu of the model chip, and never a word beside the name. A passage that is marked has it too.
                    .children((matches!(offer, Offer::Pick(pick) if pick.current) || matches!(offer, Offer::Passage(row) if row.marked)).then(|| div().flex_none().child(glyph(assets::CHECK, crate::controls::ICON_SMALL, theme.text))))
                    .children(text_of.map(|skill| self.skill_text_button(at, skill, keyed, cx))),
                move || format!("offer-{at}"),
            )
            .into_any_element());
        }
        // No line of keys at the foot: Cursor's list has none, and the keys (the arrows, Return and Tab, Escape) do what they always did.
        // It comes up two points from below in 100 ms (`design::motion::POP_IN`), as what pops up beside the thing that asked for it does.
        let reach_top = self.spans.borrow().top();
        let pane = self.spans.borrow().sides().or_else(|| self.field_sides(cx));
        // The field draws a word in the frame after it was typed, so what it says in this frame is what the frame before drew: where it is not what the last frame read, the list is drawn again
        // (the first frames of a list are clear still, as it comes, and the place is right by the second).
        let read = self.typed_word(offering, cx);
        if self.offers_read.replace(Some(read)) != Some(read) {
            cx.notify();
        }
        let Some(((typed, pane), height)) = read.zip(pane).zip(self.open_list_height()) else {
            // The box stands on its foot, so it is lowered by taking from its margin.
            let list = list_frame(&theme, lift).children(rows).children(manage);
            return Some(super::motion::pop_in(super::motion::tray_moves(), list, "chat-offers-in", move |list, below| list.mb(px(S2 + lift - below))));
        };
        // At the word that is being completed, as Cursor's typeahead stands at the box of the typed `@` (`field::offers_at`): its left edge is the word's, it stands over the line where the room
        // over it allows and under it where not, and it keeps inside the pane and the window.
        let place = offers_at::place(
            typed,
            (crate::scale::lens(POPOVER_WIDTH), crate::scale::lens(height)),
            pane,
            (reach_top, f32::from(window.viewport_size().height)),
            crate::scale::lens(S2),
            crate::scale::lens(S2),
        );
        let list = list_body(&theme).w(crate::scale::raw(place.width)).children(rows).children(manage);
        // A word on the first line: the list stands over the card where it always stood, in the frame of the card's own layout, and not at the place where the field drew the letter in the frame
        // before, so that it goes with a field that glides (`newroom`: forty points in one frame at the start of it); across, its left edge is the word's, said in the window's points (`AtLeft`).
        if typed.first_line {
            let list = list.absolute().left(px(0.0)).bottom(relative(1.0)).mb(px(S2 + lift));
            let list = super::motion::pop_in(super::motion::tray_moves(), list, "chat-offers-in", move |list, below| list.mb(px(S2 + lift - below)));
            return Some(AtLeft::new(place.left, list).into_any_element());
        }
        // It is lowered (raised, where it stands under the line) by `below` points as it comes, and is drawn over the cards of the foot.
        let rise = if place.below { -1.0 } else { 1.0 };
        let list = super::motion::pop_in(super::motion::tray_moves(), list, "chat-offers-in", move |list, below| list.relative().top(px(rise * below)));
        let corner = if place.below { Anchor::TopLeft } else { Anchor::BottomLeft };
        // The window's margin is kept at the sides and the foot; at the top the list may end at the head of the pane, which is where the rule that brings a field of an empty Thread down
        // (`newroom`) lets a list reach, and a margin there would push the list onto the card that it stands over.
        let margins = Edges { top: px(0.0), right: px(S2), bottom: px(S2), left: px(S2) };
        Some(
            deferred(anchored().position(point(crate::scale::raw(place.left), crate::scale::raw(place.edge))).anchor(corner).snap_to_window_with_margin(margins).child(list))
                .with_priority(crate::layers::Layer::Card.level())
                .into_any_element(),
        )
    }

    /// The arrow at the end of the row of an earlier Thread that is chosen, which opens what was said in it as a list of passages to quote (the arrow to the right does the same). A Thread that
    /// only its name is known of has none: there is nothing in it to choose from, and the row says so when it is entered. It takes room from nobody: where the row is too narrow it is clipped
    /// away (after the agent's word, before the name is cut at all), and the row's gap before it goes with it (`thread_tail` does the same for the word of when).
    fn passage_door(&self, offer: &Offer, at: usize, chosen: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Offer::Thread(earlier) = offer else { return None };
        if !chosen || earlier.said_only || self.passaging.is_some() {
            return None;
        }
        let (earlier, theme) = (earlier.clone(), self.theme);
        let chip = named(
            div()
                .id(("offer-passages", at))
                .flex_none()
                .h(px(OFFER_ROW - 4.0))
                .px(px(S1))
                .flex()
                .items_center()
                .shaped(Form::Chip)
                .cursor_pointer()
                .lit_shaped(&theme, Lit::Menu)
                // The field keeps the keyboard, as it does for a row of the list.
                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                    window.prevent_default();
                    cx.stop_propagation();
                    gpui_kit::component::global_state::GlobalState::suppress_text_selection(cx);
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    let typed = this.offering.as_ref().map(|offering| offering.word.typed.clone()).unwrap_or_default();
                    this.enter_passages(&earlier, typed, cx);
                }))
                .tooltip(widgets::tip_with(tr!("Quote passages").to_string(), tr!("Pick passages of this Thread to quote. The \u{2192} key does the same").to_string(), theme))
                .child(glyph(assets::CHEVRON_RIGHT, crate::controls::ICON_SMALL, dim(theme))),
            move || format!("offer-{at}-passages"),
        );
        let mut door = div().flex().items_center().min_w_0().overflow_hidden().ml(px(-ROW_GAP)).child(div().flex_none().ml(px(ROW_GAP)).child(chip));
        door.style().flex_shrink = Some(DOOR_GIVES_WAY);
        Some(door.into_any_element())
    }

    /// Where the left and the right of the field's text are, with the room of the card round it, in the window's points: the pane that the list of offers keeps inside of where the Thread has
    /// no list of rows that says it (a Thread that has not begun).
    fn field_sides(&self, cx: &App) -> Option<(f32, f32)> {
        let text = self.composer.read(cx).text_bounds()?;
        let around = crate::scale::lens(S3);
        Some((f32::from(text.left()) - around, f32::from(text.right()) + around))
    }

    /// Where the field drew the first letter of the word that is completed (the `@` or the `/`) and the line it stands on, in the window's points, or none while the field has not drawn it
    /// (a word typed in this frame is drawn in the next).
    fn typed_word(&self, offering: &Offering, cx: &App) -> Option<offers_at::Typed> {
        let field = self.composer.read(cx);
        let start = offering.word.range.start;
        let letter = field.range_to_bounds(&(start..start + 1))?;
        let text = field.text_bounds()?;
        let (top, bottom) = (f32::from(letter.origin.y), f32::from(letter.origin.y + letter.size.height));
        Some(offers_at::Typed { left: f32::from(letter.origin.x), top, bottom, first_line: top - f32::from(text.origin.y) < bottom - top })
    }

    /// Asks which files are to go along with the next message. The pictures among them stand in the words where the caret was when this was asked, whatever is done to the words while the list
    /// of files is open (`begin_pick`).
    pub(super) fn pick_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let held = self.begin_pick(cx);
        let asked = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some(tr!("Attach").into()),
        });
        cx.spawn_in(window, async move |this, cx| {
            match asked.await {
                Ok(Ok(Some(paths))) => {
                    this.update_in(cx, |this, window, cx| this.attach_picked(&paths, held, window, cx)).ok();
                }
                // A pick that gave nothing lets go of the place that it held.
                _ => {
                    this.update(cx, |this, _| {
                        if let Some(id) = held {
                            this.picture_places.give_up(id);
                        }
                    })
                    .ok();
                }
            }
        })
        .detach();
    }

    /// Files that go along with the next message: only files, each once, and not so many.
    ///
    /// What the agent cannot be given is not attached, and a line says so: a file over the most that goes with a message (`chat::MOST_FILE`),
    /// and a picture where the agent takes none, which is offered as its path instead (`path_offers`). A file is a picture by what is in it as well as by its ending, and one that no agent
    /// takes as it is (a TIFF, a BMP, a HEIC, a JPEG that is called `.png`) is made one that it takes, apart from the window, and goes along in its place (`make_pictures`).
    pub fn attach(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        self.attach_judged(paths, true, cx);
    }

    /// `attach`, where `by_bytes` says whether what is in a file is looked at to tell it is a picture (`picture_files::sniff`). It is not for a TIFF that holds several pictures and was made none of them
    /// (`attach_made`): that goes along as the file that it is, and looked at again it would be put aside to be made again, for ever.
    pub(super) fn attach_judged(&mut self, paths: &[PathBuf], by_bytes: bool, cx: &mut Context<Self>) -> Taken {
        let mut taken = Taken::default();
        if !self.local {
            return taken;
        }
        let (who, no_images) = self.terminal.read(cx).chat().map_or((String::new(), false), |log| (log.who.clone(), log.no_images));
        // What one drop or pick leaves out is said in a few lines and not in one for each file (b4924): the first refusals are said by name, the rest are counted, and so are the files that
        // had no room.
        let (mut said, mut more, mut no_room, mut no_room_elements) = (0, 0, 0, 0);
        let mut to_make: Vec<(PathBuf, picture_files::Kind)> = Vec::new();
        for path in paths {
            let name = called_in_words(path);
            // A path that cannot be read goes with nothing and says why: a file that is gone since the person picked it, a name that is not text. A folder is no file and is for the words
            // of the message (`path_words`), and loses nothing.
            let Some(text) = path.to_str() else {
                self.terminal.update(cx, |terminal, cx| terminal.note(&not_attached_words(&name, tr!("its name is not text")), cx));
                continue;
            };
            // The disk is asked on a thread of its own and waited for a moment (`metadata_in_time`): a path in a folder that does not answer is one that `took too long`, and the files after it go on.
            let meta = match metadata_in_time(path) {
                Ok(meta) => meta,
                Err(error) => {
                    let words = not_attached_words(&name, &crate::io_words::why_at(path, &error));
                    self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
                    continue;
                }
            };
            if !meta.is_file() {
                // A socket, a pipe or a device is none of a file and a folder: it goes with nothing, and says what it is.
                if let Some(what) = crate::io_words::kind_words(&meta.file_type()) {
                    if said < REFUSALS_SAID {
                        said += 1;
                        let words = not_attached_words(&name, what);
                        self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
                    } else {
                        more += 1;
                    }
                }
                continue;
            }
            // What is in the file says what it is, as its ending does: a photo that has the ending of another kind, or none, is a picture all the same.
            let kind = if by_bytes { picture_files::sniff(path) } else { None };
            let picture = is_picture(path) || kind.is_some();
            if let Some(words) = refusal_words(&name, meta.len(), no_images && picture, &who) {
                // A picture offered as its path is a pill of the tray: no more of them than a message has files.
                if no_images && picture && meta.len() <= chat::MOST_FILE && self.path_offers.len() < MOST_FILES && !self.path_offers.iter().any(|offered| offered == text) {
                    self.path_offers.push(text.to_string());
                }
                if said < REFUSALS_SAID {
                    said += 1;
                    self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
                } else {
                    more += 1;
                }
                continue;
            }
            // A card that says its file is not there does not hold the place of that file against it: the file is attached over the card below (`draft_missing`).
            if self.goes_along(text) && !self.is_missing(text) {
                taken.already += 1;
                continue;
            }
            // A file that is there and cannot be opened (no leave to read it) is told as one that is gone is: the agent would be sent a path that it cannot read either, and the message would
            // go with a file that is not in it.
            if let Err(error) = std::fs::File::open(path) {
                if said < REFUSALS_SAID {
                    said += 1;
                    let words = not_attached_words(&name, &crate::io_words::why_at(path, &error));
                    self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
                } else {
                    more += 1;
                }
                continue;
            }
            // The file of a card that says it is not there is back (or another file stands at its place): it is attached over the card, where the card stood, with what it weighs now.
            if self.replace_missing(text, meta.len(), count_lines(path, meta.len())) {
                self.draft_edited = true;
                taken.now += 1;
                continue;
            }
            // A picture that no agent takes as it is goes along as what is made of it, which is told of when it is done: what is here is only kept apart for that. No more are made than a message has room
            // for, so that a folder of photos dropped at once is not read, one after the other, for the files that would have no room in any case.
            if let Some(kind) = kind.filter(|kind| picture_files::must_be_made(path, *kind)) {
                if to_make.iter().any(|(held, _)| held == path || crate::os_fs::same_place(held, path)) {
                    taken.already += 1;
                    continue;
                }
                if self.plain_files() + to_make.len() >= MOST_FILES {
                    no_room += 1;
                } else {
                    to_make.push((path.clone(), kind));
                }
                continue;
            }
            if self.room_for(text) {
                // A file that is there is no file that is not (a card of that kind that went aside with a draft and was let go of there leaves its mark behind).
                self.missing.forget(text);
                self.files.push(Attached { path: text.to_string(), size: meta.len(), lines: count_lines(path, meta.len()), pill: None });
                self.draft_edited = true;
                taken.now += 1;
            } else if crate::browser::annotate::is_file(text, &context_dir()) {
                no_room_elements += 1;
            } else {
                no_room += 1;
            }
        }
        let mut said_after = Vec::new();
        if more > 0 {
            said_after.push(tr_n!(more, "{shown} more file was not attached", "{shown} more files were not attached", shown = crate::diff::thousands(more)));
        }
        if no_room > 0 {
            said_after.push(tr_n!(
                no_room,
                "{shown} file was not attached: a message can carry up to {most} files",
                "{shown} files were not attached: a message can carry up to {most} files",
                shown = crate::diff::thousands(no_room),
                most = MOST_FILES
            ));
        }
        if no_room_elements > 0 {
            said_after.push(crate::browser::annotate::full_words());
        }
        for words in said_after {
            self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
        }
        taken.later = to_make.len();
        if !to_make.is_empty() {
            // The place that this gesture holds for a picture that has to be made goes with it, to be taken when it is done (`attach_made`).
            let held: Vec<(PathBuf, u64)> = to_make.iter().filter_map(|(path, _)| self.picture_places.take_held(path).map(|id| (path.clone(), id))).collect();
            self.make_pictures(to_make, held, cx);
        }
        self.draft_save_now(cx);
        // A file that came back over its card is no file that is not there: what a press on Send said of it goes (`draft_missing`).
        self.settle_refusals(cx);
        cx.notify();
        taken
    }

    /// Makes the pictures that were put aside by `attach` (`picture_files::make`), on a thread of the window's own: a HEIC is read by a program of the system, which takes time, and a large TIFF is
    /// decoded. What is made goes along as any file does (`attach`), and what cannot be made says why in a line of the Thread, and nothing of it goes along.
    ///
    /// `held` is the places in the words (`placing.rs`) that the pictures were asked for, by the file that each was made of: a picture takes its place when it is made.
    fn make_pictures(&mut self, files: Vec<(PathBuf, picture_files::Kind)>, held: Vec<(PathBuf, u64)>, cx: &mut Context<Self>) {
        let dir = pasted_dir();
        // The draft that these are made for: once it has gone from the field (sent, put aside, taken for another), what is made is not put on the one that is there instead (`attach_made`).
        let draft = self.picture_places.drafts_gone();
        cx.spawn(async move |this, cx| {
            let made = cx
                .background_executor()
                .spawn(async move { files.into_iter().map(|(path, kind)| (picture_files::make(&path, kind, &dir), path)).collect::<Vec<_>>() })
                .await;
            this.update(cx, |this, cx| this.attach_made(made, held, draft, cx)).ok();
        })
        .detach();
    }

    /// The pictures that `make_pictures` made, back on the window's thread, each with the file it was made of and the place that it was asked for in the words, where it had one. `draft` is the
    /// count of drafts that had gone from the field when they were asked for: if another has gone since, they were for a message that is not there any more, and none of them is put on the
    /// field's now (it is another message), but each is told as a file that is not attached is, so that nothing goes missing without a word.
    fn attach_made(&mut self, made: Vec<(Result<PathBuf, picture_files::Why>, PathBuf)>, held: Vec<(PathBuf, u64)>, draft: u64, cx: &mut Context<Self>) {
        let who = self.terminal.read(cx).chat().map(|log| log.who.clone()).unwrap_or_default();
        let gone = self.picture_places.drafts_gone() != draft;
        let (mut said, mut more) = (0, 0);
        for (result, path) in made {
            if gone {
                if said < REFUSALS_SAID {
                    said += 1;
                    let words = not_attached_words(&called_in_words(&path), tr!("the message it was for has gone"));
                    self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
                } else {
                    more += 1;
                }
                continue;
            }
            let place = held.iter().find(|(source, _)| *source == path).map(|(_, id)| *id);
            match result {
                Ok(file) => {
                    self.attach(std::slice::from_ref(&file), cx);
                    self.place_when_ready(place, &file, cx);
                }
                // A TIFF of several pictures is made none of them and is no refusal: it goes along as the file that it is, with no line.
                Err(picture_files::Why::Several) => {
                    self.attach_judged(std::slice::from_ref(&path), false, cx);
                    self.place_when_ready(place, &path, cx);
                }
                // As the refusals of `attach` are said: the first by name, the rest counted.
                Err(why) if said < REFUSALS_SAID => {
                    said += 1;
                    let words = not_attached_words(&called_in_words(&path), &picture_files::why_words(why, &who));
                    self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
                    if let Some(id) = place {
                        self.picture_places.give_up(id);
                    }
                }
                Err(_) => {
                    more += 1;
                    if let Some(id) = place {
                        self.picture_places.give_up(id);
                    }
                }
            }
        }
        if more > 0 {
            let words = tr_n!(more, "{shown} more file was not attached", "{shown} more files were not attached", shown = crate::diff::thousands(more));
            self.terminal.update(cx, |terminal, cx| terminal.note(&words, cx));
        }
    }

    /// A file is not to go along after all.
    pub(super) fn detach(&mut self, at: usize, cx: &mut Context<Self>) {
        if at < self.files.len() {
            let file = self.files.remove(at);
            if self.files.is_empty() {
                self.handover_check = None;
            }
            // The card of a file that was not there is taken off with it: the message may go again (`draft_missing`).
            self.missing.forget(&file.path);
            let left = self.files.iter().map(|left| left.path.clone()).collect();
            if self.detached.len() >= MOST_FILES {
                self.detached.remove(0);
            }
            // A picture that stood in the words takes its chip out of them with it (`placing.rs`).
            self.unplace_chip_of(&file.path, cx);
            self.detached.push((at, file, left));
            self.draft_edited = true;
            self.draft_save_now(cx);
            // What a press on Send said of that file is no longer said of anything in the field.
            self.settle_refusals(cx);
            cx.notify();
        }
    }

    /// Undo, when a chip was taken off the field and nothing else of the draft has changed since (no letter typed, no other chip put on, no message sent): the chip that was taken off last
    /// stands where it stood, and so, at the next Undo, the one before it, each in the place it had when it went. A chip is not a letter, so the field's own Undo does not know it, and a
    /// pasted text that was taken off by a stray Backspace would be gone for good. Whether the key was this one's: with nothing to put back, or a file that is not there any more, Undo is the
    /// field's own, and what was taken off before that chip is let go of with it. The disk is asked on a thread of its own and waited for a blink (`stuck_disk::is_file_in`): a file that the disk says is not there is
    /// not put back, and one in a folder that does not answer is: it is not known to be gone, and the chips of that folder that were never taken off stand in the row as well.
    pub(super) fn put_back_chip(&mut self, cx: &mut Context<Self>) -> bool {
        let Some((at, file, left)) = self.detached.pop() else { return false };
        let now: Vec<&str> = self.files.iter().map(|file| file.path.as_str()).collect();
        if now != left || crate::stuck_disk::is_file_in("undo", Path::new(&file.path)) == Some(false) {
            self.detached.clear();
            return false;
        }
        let path = file.path.clone();
        self.files.insert(at.min(self.files.len()), file);
        // Redo, straight after this, takes it off again (`take_off_again`).
        self.row_picture_back(&path, cx);
        self.draft_edited = true;
        self.draft_save_now(cx);
        cx.notify();
        true
    }

    /// The pencil on the thumbnail of the picture at `path`: the window is asked to open the sheet of the picture for drawing on it (`ChatEvent::MarkUp`).
    pub(super) fn mark_up(&mut self, path: &str, cx: &mut Context<Self>) {
        if self.files.iter().any(|file| file.path == path) {
            cx.emit(ChatEvent::MarkUp(PathBuf::from(path)));
        }
    }

    /// The picture at `was`, which goes along, was drawn on, and `now` is the copy with the marks in it (`Marked`): the copy takes the place of the picture where it stood
    /// among the files, and the picture's own file is not touched. A picture that was taken off while it was being drawn on is not put back, and a copy that is
    /// among the files already (the same marks drawn twice make the one file) leaves the files with one of it.
    pub fn replace_attached(&mut self, was: &str, now: &Path, cx: &mut Context<Self>) {
        let Some(at) = self.files.iter().position(|file| file.path == was) else { return };
        let (Some(text), Ok(meta)) = (now.to_str(), std::fs::metadata(now)) else { return };
        if !meta.is_file() {
            return;
        }
        if self.files.iter().any(|file| file.path == text) {
            self.files.remove(at);
            self.unplace_chip_of(was, cx);
        } else {
            self.files[at] = Attached { path: text.to_string(), size: meta.len(), lines: count_lines(now, meta.len()), pill: None };
            // The chip that stood for the picture stands for the copy with the marks, in the same place of the words.
            self.swap_place(was, text, cx);
        }
        self.draft_edited = true;
        self.draft_save_now(cx);
        cx.notify();
    }

    /// Whether the file at `path` goes along already. A file is one file by where it is, as the system tells places apart (`os_fs::same_place`): on Windows the case of its letters, a `/` for a `\` between its folders
    /// and the `\\?\` that a program puts in front of a path that it made whole name no other file, so a file dropped twice, or dropped and then offered as a chip, goes along once.
    fn goes_along(&self, path: &str) -> bool {
        self.files.iter().any(|file| file.path == path || crate::os_fs::same_place(Path::new(&file.path), Path::new(path)))
    }

    /// What goes along, for a test to read.
    pub fn attached(&self) -> Vec<String> {
        self.files.iter().map(|file| file.path.clone()).collect()
    }

    /// What the cards of the pictures that were pasted say, for a test to read: a line for the field and one for each message that has
    /// some (`field: ["Pasted image"]`, `message 3: ["Pasted image", "Pasted image 2"]`). A file that is no pasted picture is not told.
    /// The cards of the texts that were pasted are told the same way after them, under `text` (`text field: ["Pasted text"]`).
    pub fn pasted_lines(&self, cx: &App) -> Vec<String> {
        let dir = pasted_dir();
        let called = |paths: Vec<&str>| pasted_names(&paths, &dir).into_iter().flatten().collect::<Vec<_>>();
        let said = |paths: Vec<&str>| paste_chip::names(&paths).into_iter().flatten().collect::<Vec<_>>();
        let mut lines = Vec::new();
        let in_field: Vec<&str> = self.files.iter().map(|file| file.path.as_str()).collect();
        let (field, texts) = (called(in_field.clone()), said(in_field));
        if !field.is_empty() {
            lines.push(format!("field: {field:?}"));
        }
        if !texts.is_empty() {
            lines.push(format!("text field: {texts:?}"));
        }
        if let Some(log) = self.terminal.read(cx).chat() {
            for (ix, item) in log.items.iter().enumerate() {
                if let Item::User { files, .. } = item {
                    let (sent, texts) = (called(files.iter().map(String::as_str).collect()), said(files.iter().map(String::as_str).collect()));
                    if !sent.is_empty() {
                        lines.push(format!("message {ix}: {sent:?}"));
                    }
                    if !texts.is_empty() {
                        lines.push(format!("text message {ix}: {texts:?}"));
                    }
                }
            }
        }
        lines
    }

    /// Sets explicit context file paths to suggest as dashed pills above the composer.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn set_suggested_files(&mut self, files: Vec<String>, cx: &mut Context<Self>) {
        self.suggested_files = files;
        self.dismissed_suggestions.clear();
        cx.notify();
    }

    /// Computes up to 3 active context suggestions (files not yet attached, and optional recent failed command).
    pub fn active_suggestions(&self, cx: &App) -> (Vec<String>, Option<FailedRun>) {
        let (derived_files, derived_err) = self
            .terminal
            .read(cx)
            .chat()
            .map(|log| {
                if self.render_summary.told == log.told && self.render_summary.len == log.items.len() {
                    self.render_summary.derived_suggestions.clone()
                } else {
                    derive_suggestions(log)
                }
            })
            .unwrap_or_default();

        let error = self
            .suggested_error
            .clone()
            .or(derived_err)
            .filter(|(cmd, code)| !self.dismissed_suggestions.contains(&error_key(cmd, *code)));

        // A Thread on another computer offers no file (b4839): the path that its agent named is a path of that disk, and a file of this one that has the same path is not the file, so a press
        // on a chip would attach nothing (`attach`) and say nothing. There is no chip to press.
        if !self.local {
            return (Vec::new(), error);
        }
        let max_files = if error.is_some() { 2 } else { 3 };
        let base = self.suggestion_base(cx);
        // Which of the files are there is asked of the disk once for all of them, on threads of its own and waited for one moment (`stuck_disk::files_among`), at each frame that draws the chips: a file of a
        // folder that does not answer is not known to be there, so it is not offered. A path that is not whole is read against the folder of the Thread and no other, as the press on the chip reads it
        // (`accept_suggested_file`).
        let listed: Vec<&str> = self
            .suggested_files
            .iter()
            .chain(derived_files.iter())
            .map(|candidate| candidate.trim())
            .filter(|trimmed| !trimmed.is_empty() && !self.dismissed_suggestions.contains(*trimmed))
            .collect();
        let there = cards::files_there(&listed, base.as_deref());
        let mut files = Vec::new();
        for (trimmed, exists) in listed.into_iter().zip(there) {
            if !exists {
                continue;
            }
            // The chip is no offer where pressing it would attach nothing new: the file that it names, read as the press reads it (`accept_suggested_file`), is among the files already, whichever way the
            // agent and the system write its path.
            let already_attached = self.files.iter().any(|f| {
                f.path == trimmed
                    || Path::new(&f.path).file_name() == Path::new(trimmed).file_name() && f.path.ends_with(trimmed)
            }) || cards::file_named(trimmed, base.as_deref()).is_some_and(|whole| whole.to_str().is_some_and(|whole| self.goes_along(whole)));
            if already_attached || files.iter().any(|existing: &String| existing == trimmed) {
                continue;
            }
            files.push(trimmed.to_string());
            if files.len() >= max_files {
                break;
            }
        }
        (files, error)
    }

    /// Accepts a suggested file chip (`chat-suggest-file-{ix}`), promoting it into an attached file pill. It is attached as a file that is dropped on the field is (`attach`), so what
    /// the agent cannot be given is refused there, and said: a file over the most that goes with a message, a picture for an agent that takes none. And a Thread on another computer
    /// attaches nothing from here: the path that its agent named is a path of that disk, and a file of this one that has the same path is not the file.
    pub(crate) fn accept_suggested_file(&mut self, path: String, cx: &mut Context<Self>) {
        self.dismissed_suggestions.insert(path.clone());
        self.suggested_files.retain(|item| item != &path);
        // The file that the chip showed is the file that is attached: the one rule (`cards::file_named`) says which, from the folder of the Thread and from no other. Where the folder is gone, the path is
        // read against it all the same, and `attach` says that the file is not there: it is never read against the folder that Cursio was started in.
        if let Some(file) = cards::file_named(&path, self.suggestion_base(cx).as_deref()) {
            self.attach(&[file], cx);
        }
        cx.notify();
    }

    /// Accepts the failed-command chip (`chat-suggest-error`), inserting its context into the composer draft.
    pub(crate) fn accept_suggested_error(&mut self, cmd: String, code: Option<i32>, window: &mut Window, cx: &mut Context<Self>) {
        self.dismissed_suggestions.insert(error_key(&cmd, code));
        self.suggested_error = None;
        let words = match code {
            Some(code) => tr_f!("Fix `{cmd}` (exit {code})", cmd = cmd, code = code),
            None => tr_f!("Fix `{cmd}`", cmd = cmd),
        };
        self.add_text(&words, window, cx);
    }

    /// Turns a suggestion away without taking it (the cross of its chip): `key` is the path of a file, or `err:{command}:{exit}` for the
    /// failed command. It stays away as one that was taken does, until the files that are suggested are set again.
    pub(crate) fn dismiss_suggestion(&mut self, key: String, cx: &mut Context<Self>) {
        if key.starts_with("err:") {
            self.suggested_error = None;
        } else {
            self.suggested_files.retain(|item| item != &key);
        }
        self.dismissed_suggestions.insert(key);
        cx.notify();
    }

    /// What the field offers to add, which is not in the field and so cannot be taken for a file that goes with the message: the files that the agent
    /// read or changed (up to three) and the command that failed last. They are the chip `Files` of the row over the field (`foot_chips`) and, where it is
    /// pressed, the card over it (`suggestions_card`); a Thread that ended (`field_is_there` is false: a band stands in the field's place) has
    /// nothing to add to, and one that only asks something offers nothing. `card_is_up` is whether the card is drawn: a place that has no chip now
    /// (the one that stood there was taken or turned away, and those after it moved up, or the card was shut) must not keep the keyboard, for a window
    /// that has it on nothing hears no key, so it goes back to the field.
    pub(super) fn offered(&mut self, field_is_there: bool, card_is_up: bool, window: &mut Window, cx: &mut Context<Self>) -> (Vec<String>, Option<FailedRun>) {
        let asked_only = self.terminal.read(cx).chat().and_then(|log| log.asked()).is_some_and(|ask| ask.shape.free.is_none());
        let (files, error) = if asked_only || !field_is_there { (Vec::new(), None) } else { self.active_suggestions(cx) };
        let count = if card_is_up { files.len() + usize::from(error.is_some()) } else { 0 };
        if (count..CHIPS_MOST).any(|place| self.stop_handle(&chip_place(place), cx).is_focused(window)) {
            window.focus(&self.focus, cx);
        }
        (files, error)
    }

    /// Takes every file that is offered into the message at once (`Add all`, the card of the chip `Files`): each as a press on its own chip would, in
    /// the order that they stand.
    pub(crate) fn accept_all_suggested(&mut self, cx: &mut Context<Self>) {
        let (files, _) = self.active_suggestions(cx);
        for path in files {
            self.accept_suggested_file(path, cx);
        }
    }

    /// The card of the chip `Files`: what is offered as a row of a list for each, one under the other, in the shape of the `@` list (a popover at the field's left edge, its rows the
    /// height of the list's), each putting a card or words in the field when it is pressed and saying nothing to the agent, with a cross to turn it away (`chat-suggest-file-{ix}`,
    /// `chat-suggest-error`, and `-dismiss` for each), and under them `Add all` where more than one file is offered. A file or a command that was turned away stays away for as
    /// long as the Thread lives (`dismissed_suggestions`).
    pub(super) fn suggestions_card(&mut self, files: Vec<String>, error: Option<FailedRun>, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (places, count) = (files.len(), files.len() + usize::from(error.is_some()));
        if count == 0 {
            return None;
        }
        let theme = self.theme;
        let dim = dim(theme);
        let view = cx.entity().downgrade();
        let add_all = (files.len() > 1).then(|| {
            let all = view.clone();
            named(
                div()
                    .id("chat-suggest-add-all")
                    .flex_none()
                    .h(px(OFFER_ROW))
                    .px(px(S2))
                    .flex()
                    .items_center()
                    .gap(px(S2))
                    .shaped(Form::Chip)
                    .text_size(px(ROW))
                    .text_color(dim)
                    .cursor_pointer()
                    .lit_shaped(&theme, Lit::Menu)
                    .tooltip(widgets::tip_with(tr!("Add all").to_string(), tr!("Add the files to your message \u{b7} not sent until you press Send").to_string(), theme))
                    .on_click(move |_: &ClickEvent, _, cx| {
                        all.update(cx, |this, cx| this.accept_all_suggested(cx)).ok();
                    })
                    .child(div().flex_none().child(glyph(assets::PLUS, crate::controls::ICON_SMALL, dim)))
                    .child(tr!("Add all")),
                || "chat-suggest-add-all".to_string(),
            )
        });
        let labels = chip_labels(&files);
        let file_rows = files.into_iter().zip(labels).enumerate().map(|(ix, (path, label))| {
            let (accept_view, dismiss_view) = (view.clone(), view.clone());
            let (tip_path, click_path, key) = (path.clone(), path.clone(), path);
            let name = format!("chat-suggest-file-{ix}");
            // The element is the file's and not its place in the column: when a chip is taken the one after it moves up into its place, and an
            // element that kept its id would carry the taken chip's tip (one that was waiting to show) over to it.
            let id = SharedString::from(format!("chat-suggest-file:{tip_path}"));
            let parts = vec![
                glyph(assets::PLUS, crate::controls::ICON_SMALL, dim).flex_none().into_any_element(),
                div().min_w_0().truncate().text_size(px(ROW)).text_color(theme.text).child(SharedString::from(suggestion_name(&label))).into_any_element(),
            ];
            let (title, tip) = file_chip_tip(&tip_path);
            suggestion_row(
                id,
                name,
                parts,
                title,
                tip,
                self.stop_handle(&chip_place(ix), cx),
                move |_: &ClickEvent, _, cx| {
                    accept_view.update(cx, |this, cx| this.accept_suggested_file(click_path.clone(), cx)).ok();
                },
                move |_: &ClickEvent, _, cx| {
                    dismiss_view.update(cx, |this, cx| this.dismiss_suggestion(key.clone(), cx)).ok();
                },
                theme,
            )
        });
        // A command that failed: what it adds in short words, the command cut to the one line that it begins with (a heredoc is many) in
        // mono, and the exit code as a faint suffix. The command is all of it in the tip and in what a press adds.
        let error_row = error.map(|(cmd, code)| {
            let (accept_view, dismiss_view) = (view.clone(), view.clone());
            let (accept_cmd, key) = (cmd.clone(), error_key(&cmd, code));
            let line = suggestion_command(&cmd);
            let command = div().min_w_0().truncate().font_family(self.mono.clone()).text_size(px(ROW)).text_color(theme.text).child(SharedString::from(line));
            let mut parts = vec![
                glyph(assets::PLUS, crate::controls::ICON_SMALL, dim).flex_none().into_any_element(),
                div().flex_none().text_size(px(ROW)).text_color(dim).child(tr!("Add the error of")).into_any_element(),
                named(command, || "chat-suggest-error-command".to_string()).into_any_element(),
            ];
            // The code is said where the tool gave one: a code that was made up would be a fact that nobody told.
            parts.extend(code.map(|code| div().flex_none().text_size(px(META)).text_color(theme.text_faint).child(SharedString::from(tr_f!("exit {code}", code = code))).into_any_element()));
            let (title, tip) = error_chip_tip(&cmd, code);
            suggestion_row(
                "chat-suggest-error",
                "chat-suggest-error".to_string(),
                parts,
                title,
                tip,
                self.stop_handle(&chip_place(places), cx),
                move |_: &ClickEvent, window, cx| {
                    accept_view.update(cx, |this, cx| this.accept_suggested_error(accept_cmd.clone(), code, window, cx)).ok();
                },
                move |_: &ClickEvent, _, cx| {
                    dismiss_view.update(cx, |this, cx| this.dismiss_suggestion(key.clone(), cx)).ok();
                },
                theme,
            )
        });
        // The rows stand in the frame of the `@` list, at the field's left edge and as wide as it: a name that is longer than its room is cut with an ellipsis, and the cross at the
        // row's end keeps its place.
        Some(
            div()
                .w(px(POPOVER_WIDTH))
                .max_w_full()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(1.0))
                .elevated(&theme, design::POP.list())
                .children(file_rows)
                .children(error_row)
                .children(add_all)
                .into_any_element(),
        )
    }

    /// Which of the files that go along are arriving: the chip of one that was first drawn a moment ago (as long as the Pop spring runs, `design::springs::POP`) comes
    /// in (`motion::chip_in`), where motion is wanted and never in a test (`motion::tray_moves`). The first frame of the Thread only learns which files there are: a
    /// draft that is restored with its files does not bring them in. A file is known by its path while it is in the field.
    fn arriving(&self) -> Vec<bool> {
        let paths: Vec<&str> = self.files.iter().map(|file| file.path.as_str()).collect();
        let mut seen = self.file_seen.borrow_mut();
        let first = seen.is_none();
        let came = super::motion::arriving_files(seen.get_or_insert_with(Vec::new), first, &paths, widgets::now(), crate::design::springs::POP.ease_run());
        if super::motion::tray_moves() { came } else { vec![false; came.len()] }
    }

    /// What goes along with what is being written, as cards in the field, each with a way to take it back: the files, and what a mention is
    /// still reading. The path that is offered for a picture that was not attached stands among them, as a pill that puts its words in the
    /// field when it is pressed. What is only offered (`suggestions_row`) is not here: it is over the frame, and not in it.
    pub(super) fn files_row(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        // A picture that stands in the words is drawn there and not here (`placing.rs`): the row holds the files that no chip of the words names.
        let kept = self.unplaced(cx);
        if kept.is_empty() && self.mentions.reading.is_empty() && self.path_offers.is_empty() {
            self.file_seen.borrow_mut().get_or_insert_with(Vec::new).clear();
            return None;
        }
        let arriving = self.arriving();
        let theme = self.theme;
        let dim = dim(theme);
        let view = cx.entity().downgrade();
        let paths: Vec<&str> = self.files.iter().map(|file| file.path.as_str()).collect();
        let called = pasted_names(&paths, &pasted_dir());
        let pastes = paste_chip::names(&paths);
        // A file that is not there is a card whatever its ending says: there is no picture of it to show (`draft_missing`).
        let looks: Vec<media_row::Shape> = self
            .files
            .iter()
            .map(|file| if self.is_missing(&file.path) { media_row::Shape::Card } else { media_row::look_of(&file.path, file.pill.is_some()) })
            .collect();
        // The files go along in ONE row, in the order that they were put in: what the row has no room for is not drawn, and the chip at its end says how many (`attach_row`).
        let kept_looks: Vec<media_row::Shape> = kept.iter().map(|&at| looks[at]).collect();
        let plan = attach_row::plan(&attach_row::widths(&kept_looks, true), self.attach_room(attach_row::Kind::Draft));
        // A picture is a thumbnail, and the x on its corner takes it back: a press on the picture takes
        // nothing back, for it may be meant to look at it. The place of a thumbnail is its place among all the files, so that its x takes off
        // the file that is under it whatever stands before it in the row.
        let thumb = |at: usize| -> AnyElement {
            let file = &self.files[at];
            let (on, name) = (view.clone(), format!("chat-file-{at}"));
            let removal = media_row::Removal::new(self.stop_handle(&format!("{name}-remove"), cx), move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                on.update(cx, |this, cx| this.detach(at, cx)).ok();
            });
            // The pencil on the corner draws on the picture before it goes: the sheet of the picture opens for that, and what is drawn takes its place here.
            let pencil = {
                let (on, path) = (view.clone(), file.path.clone());
                media_row::Removal::new(self.stop_handle(&format!("{name}-mark"), cx), move |_: &ClickEvent, _: &mut Window, cx: &mut App| {
                    on.update(cx, |this, cx| this.mark_up(&path, cx)).ok();
                })
            };
            let thumb = media_row::thumbnail(&file.path, called[at].as_deref(), Some(file.size), ("chat-file-chip", at), &name, Some(removal), Some(pencil), theme);
            super::motion::chip_in(arriving[at], named(thumb, move || name).into_any_element(), ("chat-file-in", at))
        };
        // Every file that is no picture is a card, and so is what a mention read: a press on a card takes it back, and so does its x.
        let card = |at: usize, squeeze: Option<f32>| -> AnyElement {
            let file = &self.files[at];
            let (view, show) = (view.clone(), view.clone());
            // Takes the file of this card off, once: the second press of a double click lands on the card that has come into the place of the
            // one that went, and it was never meant for that one.
            let remove = move |event: &ClickEvent, _: &mut Window, cx: &mut App| {
                if event.click_count() > 1 {
                    return;
                }
                view.update(cx, |this, cx| this.detach(at, cx)).ok();
            };
            // The x of all three cards. It lies over the corner of the card's own press, and a press that is the x's is not the card's too: it
            // would take the card away and then press the one that stands in its place.
            let x = {
                let remove = remove.clone();
                move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
                    cx.stop_propagation();
                    remove(event, window, cx);
                }
            };
            // What a mention read is a pill with its name; a file is a card.
            match &file.pill {
                // A file that the draft named and that was not there when it came back: a card that says so, whatever the file was. A press on it and its x take it off, as they do every card.
                _ if self.is_missing(&file.path) => {
                    let card = draft_missing::missing_card(&file.path, ("chat-file", at), theme).on_click(remove).on_remove(x).when_some(squeeze, |card, width| card.w(px(width)));
                    super::motion::chip_in(arriving[at], named(file_chip(card, ("chat-file-chip", at)), move || format!("chat-file-{at}")).into_any_element(), ("chat-file-in", at))
                }
                // A passage of the Thread that was cited: a press shows where it was said, the pencil writes its comment (`view_cite`). A draft that came back from the disk has these as files
                // with no pill, and they are known by their names.
                _ if view_cite::is_citation(&file.path) => {
                    let chip = self.cite_chip(at, squeeze, x, &show, cx);
                    super::motion::chip_in(arriving[at], chip, ("chat-file-in", at))
                }
                // Words that were selected in a Terminal: a press shows the lines where they were taken from, and the x takes the chip off (`view_excerpt`). A draft that came back from the disk has these as
                // files with no pill, and they are known by their names too.
                _ if view_excerpt::is_excerpt(&file.path) => {
                    let chip = self.excerpt_chip(at, squeeze, x, &show, cx);
                    super::motion::chip_in(arriving[at], chip, ("chat-file-in", at))
                }
                Some(pill) => {
                    let card = context_card(pill, &file.path, Some(file.size), file.lines, ("chat-context", at), theme)
                        .on_click(remove)
                        .on_remove(x)
                        .when_some(squeeze, |card, width| card.w(px(width)));
                    super::motion::chip_in(arriving[at], named(div().flex_none().child(card), move || format!("chat-context-{at}")).into_any_element(), ("chat-file-in", at))
                }
                None => {
                    let id = ("chat-file", at);
                    let card = match pastes[at].as_deref() {
                        // A text that was pasted: a press shows it in the field again (and the chip goes), and the x takes it away for good.
                        Some(name) => paste_chip::paste_card(name, paste_chip::tip_in_field(&file.path), Some(file.size), file.lines, id, theme)
                            .on_click(move |_: &ClickEvent, window: &mut Window, cx: &mut App| {
                                show.update(cx, |this, cx| this.show_paste(at, window, cx)).ok();
                            })
                            .on_remove(x),
                        None => file_card(&file.path, None, Some(file.size), file.lines, id, theme).on_click(remove).on_remove(x),
                    };
                    let card = card.when_some(squeeze, |card, width| card.w(px(width)));
                    super::motion::chip_in(arriving[at], named(file_chip(card, ("chat-file-chip", at)), move || format!("chat-file-{at}")).into_any_element(), ("chat-file-in", at))
                }
            }
        };
        // What a mention names is being read: its pill is there as a dashed outline until it is.
        let reading = self.mentions.reading.iter().enumerate().map(|(at, (kind, words))| {
            let label = tr_f!("Reading @{}\u{2026}", kind.word());
            let tip = words.clone();
            named(
                div()
                    .id(("chat-context-reading", at))
                    .flex_none()
                    .h(px(PILL))
                    .px(px(S2))
                    .max_w(px(260.0))
                    .flex()
                    .items_center()
                    .gap(px(S1))
                    .shaped(Form::Chip)
                    .border_1()
                    .border_dashed()
                    .border_color(theme.card_border)
                    .tooltip(widgets::tip_with(label.clone(), tip, theme))
                    .child(glyph(kind.icon(), 12.0, dim))
                    .child(div().min_w_0().truncate().text_size(px(META)).text_color(dim).child(SharedString::from(label))),
                move || format!("chat-context-reading-{at}"),
            )
            .into_any_element()
        });
        // A picture that was not attached, offered as its path: a pill with no fill at rest and a tone under the pointer, which puts the path in the words.
        let path_offers = self.path_offers.iter().enumerate().map(|(ix, path)| {
            let view = view.clone();
            let label = tr_f!("Add the path of {name}", name = called_in_words(Path::new(path)));
            named(
                div()
                    .id(("chat-path-offer", ix))
                    .flex_none()
                    .h(px(PILL))
                    .px(px(S2))
                    .max_w(px(260.0))
                    .flex()
                    .items_center()
                    .gap(px(S1))
                    .cursor_pointer()
                    .lit(&theme, Lit::Chip)
                    .on_click(move |_: &ClickEvent, window, cx| {
                        view.update(cx, |this, cx| this.use_path_offer(ix, window, cx)).ok();
                    })
                    .child(glyph(assets::FILE, 12.0, dim))
                    .child(div().min_w_0().truncate().text_size(px(META)).text_color(dim).child(SharedString::from(label))),
                move || format!("chat-path-offer-{ix}"),
            )
            .into_any_element()
        });
        let shown: Vec<AnyElement> = (0..plan.shown)
            .map(|nth| {
                let at = kept[nth];
                match looks[at] {
                    media_row::Shape::Thumb => thumb(at),
                    media_row::Shape::Card => card(at, plan.squeeze.filter(|_| nth == 0)),
                }
            })
            .collect();
        // Where the row had no room for all of them: the count of those left out, which opens the complete list.
        let more = (plan.hidden > 0).then(|| attach_row::more_chip(attach_row::Strip::draft(), plan.hidden, self.stop_handle("chat-file-more", cx), theme, &view));
        // What goes along stands in ONE row (`chat-file-row`); what is being read and what is offered stand in the row under it, which is not drawn where it has nothing in it.
        let rest: Vec<AnyElement> = reading.chain(path_offers).collect();
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(8.0))
                .pt(px(4.0))
                .pb(px(8.0))
                .pr(px(attach_row::DRAFT_RIGHT))
                .when(!shown.is_empty(), |this| this.child(named(attach_row::line(attach_row::Kind::Draft, shown, more, false, &view), || "chat-file-row".to_string())))
                .when(!rest.is_empty(), |this| this.child(div().flex().flex_wrap().items_center().gap(px(8.0)).children(rest)))
                .children(self.cite_editor())
                .into_any_element(),
        )
    }
}
