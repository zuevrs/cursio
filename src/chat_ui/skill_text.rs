//! «Insert text» of a skill in the `/` list: the skill's instructions go into the field as words that can be changed, and the skill is not used.
//!
//! The row that is chosen names a file, and that file is the skill's identity (two projects may both keep a `release`): this reads it and nothing else. What it reads is what stands after
//! the header of the file (the lines between `---` are the skill's facts and not its words), as the plain text it is: no command in it is run, no `$ARGUMENTS` or `{{name}}` is filled in, no
//! file that it names is opened, no address is fetched, and the file is opened for reading only, so what is on the disk stays as it was. The text replaces the word that was typed
//! (`/rel`) through the field's own edit, so one Undo gives that word back; nothing is sent, nothing is attached, and the skill is not named in the message. A refusal changes nothing in the
//! field and says why in one line of the Thread.
//!
//! The keyboard reaches it as it reaches the other parts of a row (`offer_aside_right`): the arrow to the right, where the field would not move, goes onto the action at the end of the
//! chosen row, Return takes it and the arrow to the left, Escape and the arrows that choose give the row back. The menu key (`ContextMenu`) is the same step for a field whose caret is not at the end.

use super::paste_chip::FIELD_FOLD_BYTES;
use super::*;
use crate::design::Lit;
use crate::widgets::TipBeside as _;
use std::io::Read as _;

/// The most bytes of a skill's file that are read: what the list read it up to when it listed it (`library::discover_native`), so that a file that listed well reads well, and one that has
/// grown past it since is refused and never cut.
const MOST_FILE: u64 = crate::library::MAX_NATIVE_FILE;

/// Why the words of a skill did not go into the field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Refusal {
    /// The file could not be opened or read: the system's cause, in the window's words (`io_words::why`).
    Unreadable(String),
    /// What is at the path is not a plain file (a folder, a device, a pipe).
    NotPlain,
    /// The file is bigger than `MOST_FILE`, or grew past it while it was read.
    TooBig,
    /// The file is not text that can be read (not UTF-8, or it holds a NUL).
    NotText,
    /// The text holds characters that draw nothing and that a model reads (`graphemes::without_tags`): the person could not see what they were putting in.
    Hidden,
    /// The file changed while it was read: its size or its time moved, or another file came to its place.
    Changed,
    /// The file now says that it is another skill (its header names this one).
    Another(String),
    /// The file begins a header (`---`) that nothing closes, so where the instructions begin cannot be told.
    OpenHeader,
    /// Nothing stands after the header.
    Empty,
    /// With the words of the field and these, the field would reach the size at which it folds its words over a chip (`paste_chip::FIELD_FOLD_BYTES`): they would not be words to change.
    TooLong,
    /// The skill is not in the list of this Thread any more (another folder, another agent, a list read again without it).
    Gone,
    /// The field or the Thread is not as it was when the action was pressed.
    Moved,
}

impl Refusal {
    /// The cause, in words that go after a colon (lower case, no full stop).
    pub(super) fn why(&self) -> String {
        match self {
            Refusal::Unreadable(why) => why.clone(),
            Refusal::NotPlain => tr!("it is not a plain file").to_string(),
            Refusal::TooBig => tr_f!("it is bigger than {kb} KB", kb = MOST_FILE / 1024),
            Refusal::NotText => tr!(crate::io_words::NOT_TEXT_WORDS).to_string(),
            Refusal::Hidden => tr!("its text holds hidden characters").to_string(),
            Refusal::Changed => tr!("the file changed while it was read").to_string(),
            Refusal::Another(name) => tr_f!("the file now holds another skill: /{name}", name = name),
            Refusal::OpenHeader => tr!("its header is not closed").to_string(),
            Refusal::Empty => tr!("it has no instructions").to_string(),
            Refusal::TooLong => tr_f!("the message would be longer than {kb} KB", kb = FIELD_FOLD_BYTES / 1024),
            Refusal::Gone => tr!("it is no longer in the list of skills").to_string(),
            Refusal::Moved => tr!("the message or the Thread changed while it was read").to_string(),
        }
    }
}

/// The instructions of the skill named `name` that `text` (the whole of its file) holds: what stands after the header, with the line breaks of the field, and none of the blank lines that
/// frame it. A header that names another skill, an unclosed one, a text with a NUL or hidden characters, and a body with nothing in it are refused.
pub(super) fn instructions(text: &str, name: &str) -> Result<String, Refusal> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    if text.contains('\0') {
        return Err(Refusal::NotText);
    }
    let body = match crate::library::split_matter(text) {
        Some((head, rest)) => {
            // The file is the skill that the row named only while its header still says so: a header with no name is the file's own name, which the path keeps.
            let named = crate::library::matter_fields(head).into_iter().find(|(key, value)| key == "name" && !value.trim().is_empty());
            if let Some((_, raw)) = named {
                let now = crate::library::sanitize_name(&raw);
                if !now.is_empty() && now != name {
                    return Err(Refusal::Another(now));
                }
            }
            rest
        }
        None if text.starts_with("---\n") || text.starts_with("---\r\n") => return Err(Refusal::OpenHeader),
        None => text,
    };
    let body = body.trim_matches(['\n', '\r']);
    if body.trim().is_empty() {
        return Err(Refusal::Empty);
    }
    if crate::graphemes::without_tags(body).1 > 0 {
        return Err(Refusal::Hidden);
    }
    Ok(body.replace("\r\n", "\n").replace('\r', "\n"))
}

/// The instructions of the skill whose file is at `path` and whose name is `name`, read now and in one go (`read_with`).
pub(super) fn read(path: &Path, name: &str) -> Result<String, Refusal> {
    read_with(path, name, || {})
}

/// `read`, with `between` run once the bytes are in and before they are judged: where a test changes the file under the read, as a person or a program would.
pub(super) fn read_with(path: &Path, name: &str, between: impl FnOnce()) -> Result<String, Refusal> {
    let unreadable = |error: std::io::Error| Refusal::Unreadable(crate::io_words::why(&error));
    // What is at the path is asked before it is opened: a pipe would hold the read for ever.
    let at_first = std::fs::metadata(path).map_err(unreadable)?;
    if !at_first.is_file() {
        return Err(Refusal::NotPlain);
    }
    let mut file = std::fs::File::open(path).map_err(unreadable)?;
    let before = file.metadata().map_err(unreadable)?;
    if !before.is_file() {
        return Err(Refusal::NotPlain);
    }
    if before.len() > MOST_FILE {
        return Err(Refusal::TooBig);
    }
    // One byte past the most, so that a file that grows while it is read is seen to be too big and is never cut.
    let mut bytes = Vec::with_capacity(usize::try_from(before.len()).unwrap_or(0));
    (&mut file).take(MOST_FILE + 1).read_to_end(&mut bytes).map_err(unreadable)?;
    between();
    if bytes.len() as u64 > MOST_FILE {
        return Err(Refusal::TooBig);
    }
    // A replacement may keep both the length and the time of the old file. Compare the open file to the one at the name, as a save does.
    let held = crate::quick_edit::held_identity_of(&file, &before);
    let unmoved = |now: &std::fs::Metadata| now.len() == before.len() && now.modified().ok() == before.modified().ok();
    let after = file.metadata().map_err(unreadable)?;
    let at_path = std::fs::metadata(path).ok();
    if bytes.len() as u64 != before.len() || !unmoved(&after)
        || !at_path.as_ref().is_some_and(|meta| unmoved(meta) && crate::quick_edit::identity_of(meta, path) == held)
    {
        return Err(Refusal::Changed);
    }
    let text = String::from_utf8(bytes).map_err(|_| Refusal::NotText)?;
    instructions(&text, name)
}

/// What a press on the action waits for while the file is read: the skill, and the field and the Thread as they stood, which the answer is put into only where they stand so still.
struct Ticket {
    id: u64,
    skill: chat_offer::Skill,
    /// The words of the field, and the byte range of the typed word in them, and the selection, when the action was pressed.
    text: String,
    word: std::ops::Range<usize>,
    selected: std::ops::Range<usize>,
    /// The Thread's terminal, and the folder and agent the skills were listed for: a Thread that went on in another folder or with another agent is another Thread.
    terminal: gpui_kit::EntityId,
    listed_for: Option<(Option<PathBuf>, String)>,
}

/// The one read that waits, if one does: a press while another waits takes its place, and any change of the field or the Thread lets the answer go.
#[derive(Default)]
pub(super) struct Pending {
    seq: u64,
    ticket: Option<Ticket>,
}

impl Pending {
    /// Whether a read waits, for a test.
    #[cfg(test)]
    pub(super) fn waiting(&self) -> bool {
        self.ticket.is_some()
    }
}

impl ChatView {
    /// The skill that a row of the list can give its text: one of the folders of this computer, which the list read as a file (a Computer that is another lists none).
    pub(super) fn skill_text_for<'a>(&self, offer: &'a Offer) -> Option<&'a chat_offer::Skill> {
        match offer {
            Offer::Skill(skill) if self.local && skill.path.is_absolute() => Some(skill),
            _ => None,
        }
    }

    /// Whether the keyboard is on the action of the chosen row (`Offering::aside`).
    fn aside_is_on(&self) -> bool {
        self.offering.as_ref().is_some_and(|offering| offering.aside)
    }

    /// Whether the chosen row of the list has the action.
    fn chosen_has_text(&self) -> bool {
        self.offering.as_ref().and_then(|offering| offering.rows.get(offering.at)).and_then(|row| self.skill_text_for(row)).is_some()
    }

    /// The arrow to the right while a list is open on a skill that has the action: where the field would not move (the caret stands at the end of its words, with nothing selected), the
    /// keyboard goes onto the action at the end of the row. Whether the key was this one's: with the keyboard already there it is let be, with the caret anywhere else it is the field's.
    pub(super) fn offer_aside_right(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        if !self.focus.is_focused(window) || !self.chosen_has_text() {
            return false;
        }
        if self.aside_is_on() {
            return true;
        }
        if !self.caret_at_the_end(cx) {
            return false;
        }
        self.set_aside(true, cx);
        true
    }

    /// Whether the caret stands after the last of the field's words with nothing selected: where the arrow to the right would not move it, and so goes onto the action.
    fn caret_at_the_end(&self, cx: &App) -> bool {
        let field = self.composer.read(cx);
        field.selected_range().is_empty() && field.cursor() >= field.value().len()
    }

    /// The arrow to the left with the keyboard on the action: it goes back to the row. Whether the key was this one's.
    pub(super) fn offer_aside_left(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.aside_is_on() {
            return false;
        }
        self.set_aside(false, cx);
        true
    }

    /// The menu key (`ContextMenu`) while a list is open on a skill that has the action: the keyboard goes onto it, or back to the row if it is on it, wherever the caret stands. Whether the key was this one's.
    pub(super) fn offer_aside_menu_key(&mut self, window: &Window, cx: &mut Context<Self>) -> bool {
        if !self.focus.is_focused(window) || !self.chosen_has_text() {
            return false;
        }
        let on = !self.aside_is_on();
        self.set_aside(on, cx);
        true
    }

    fn set_aside(&mut self, on: bool, cx: &mut Context<Self>) {
        if let Some(offering) = self.offering.as_mut()
            && offering.aside != on
        {
            offering.aside = on;
            cx.notify();
        }
    }

    /// The action at the end of the chosen row: a small button of the picture of a text, known to a script as `offer-text-{at}`. The pointer presses it as it presses a row, without taking the
    /// keyboard from the field; `keyed` is the keyboard being on it, which draws the ring that every stop of the keyboard has.
    pub(super) fn skill_text_button(&self, at: usize, skill: &chat_offer::Skill, keyed: bool, cx: &mut Context<Self>) -> AnyElement {
        let theme = self.theme;
        let skill = skill.clone();
        // The tip names the arrow only where the arrow reaches the action; with the caret anywhere else it moves the caret, and the menu key is the way.
        let arrow = self.caret_at_the_end(cx).then(|| "\u{2192}".to_string());
        named(
            div()
                .id(("offer-text", at))
                .flex_none()
                .size(px(OFFER_ROW))
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .lit(&theme, Lit::IconButton)
                .when(keyed, |this| this.shadow(crate::controls::focus_ring(&theme)))
                // A press on it is its own: it neither takes the row nor takes the keyboard from the field.
                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                    window.prevent_default();
                    gpui_kit::component::global_state::GlobalState::suppress_text_selection(cx);
                    cx.stop_propagation();
                })
                .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.offer_text_press(at, &skill, window, cx);
                }))
                .tip_beside(widgets::tip(tr!("Insert text"), Some(tr!("Puts its instructions in the message, ready to edit")), arrow, theme))
                .child(glyph(assets::PASTE, crate::controls::ICON_SMALL, if keyed { theme.text } else { dim(theme) })),
            move || format!("offer-text-{at}"),
        )
        .into_any_element()
    }

    /// A press on the action of the row at `at` of the list as it was drawn: the row that was pressed is the one that is read, wherever the list has put it since.
    pub(super) fn offer_text_press(&mut self, at: usize, pressed: &chat_offer::Skill, window: &mut Window, cx: &mut Context<Self>) {
        let Some(offering) = self.offering.as_ref() else { return };
        let row = Offer::Skill(pressed.clone());
        let place = if offering.rows.get(at) == Some(&row) { Some(at) } else { offering.rows.iter().position(|offer| *offer == row) };
        if let Some(place) = place {
            self.offer_text(Some(place), window, cx);
        }
    }

    /// The action on the chosen skill (`at` is None) or on the row at `at`: the list is let go of, with what is written left as it is, and the file is read where the disk is read from,
    /// off the window's thread. Where the answer comes (`skill_text_landed`) the words go in.
    pub(super) fn offer_text(&mut self, at: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(offering) = self.offering.as_ref() else { return };
        let Some(skill) = offering.rows.get(at.unwrap_or(offering.at)).and_then(|row| self.skill_text_for(row)).cloned() else { return };
        if self.blocked_command(&format!("/{}", skill.name), cx) {
            self.terminal.update(cx, |terminal, cx| terminal.note(tr!("Blocked in assistant settings"), cx));
            return;
        }
        let word = offering.word.range.clone();
        self.offering = None;
        let (text, selected) = {
            let field = self.composer.read(cx);
            (field.value().to_string(), field.selected_range())
        };
        // Only a skill that the list of this Thread has is read: the list is what the window found in the folders of the agents and of the project.
        let listed = self.mentions.skills.as_ref().is_some_and(|list| list.iter().any(|item| item.path == skill.path && item.name == skill.name));
        if !listed {
            self.skill_text_refused(&skill.name, Refusal::Gone, cx);
            return;
        }
        if text.get(word.clone()).is_none() {
            self.skill_text_refused(&skill.name, Refusal::Moved, cx);
            return;
        }
        self.skill_text.seq = self.skill_text.seq.wrapping_add(1);
        let id = self.skill_text.seq;
        let (path, name) = (skill.path.clone(), skill.name.clone());
        self.skill_text.ticket = Some(Ticket { id, skill, text, word, selected, terminal: self.terminal.entity_id(), listed_for: self.mentions.skills_for.clone() });
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let found = cx.background_executor().spawn(async move { read(&path, &name) }).await;
            this.update_in(cx, |this, window, cx| this.skill_text_landed(id, found, window, cx)).ok();
        })
        .detach();
    }

    /// What the read of the file found, once it is in: the words go where the typed word stood if the field and the Thread are as they were, and nothing is changed if they are not or if the
    /// file was refused. One Undo takes the words back out and gives the typed word back.
    pub(super) fn skill_text_landed(&mut self, id: u64, read: Result<String, Refusal>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ticket) = self.skill_text.ticket.take_if(|ticket| ticket.id == id) else { return };
        let name = ticket.skill.name.clone();
        if self.blocked_command(&format!("/{name}"), cx) {
            self.terminal.update(cx, |terminal, cx| terminal.note(tr!("Blocked in assistant settings"), cx));
            return;
        }
        let words = match read {
            Ok(words) => words,
            Err(refusal) => return self.skill_text_refused(&name, refusal, cx),
        };
        let moved = {
            let field = self.composer.read(cx);
            self.terminal.entity_id() != ticket.terminal
                || self.mentions.skills_for != ticket.listed_for
                || !self.local
                || *field.value() != *ticket.text
                || field.selected_range() != ticket.selected
        };
        if moved {
            return self.skill_text_refused(&name, Refusal::Moved, cx);
        }
        if ticket.text.len() - ticket.word.len() + words.len() >= FIELD_FOLD_BYTES {
            return self.skill_text_refused(&name, Refusal::TooLong, cx);
        }
        // The editor counts in UTF-16 units.
        let units = |upto: usize| ticket.text.get(..upto).map_or(0, |head| head.encode_utf16().count());
        let range = units(ticket.word.start)..units(ticket.word.end);
        self.composer.update(cx, |composer, cx| composer.replace_text_in_range(Some(range), &words, window, cx));
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// One line of the Thread that says that nothing was put in the message, and why (not twice in a row), and the list is offered again for the word.
    fn skill_text_refused(&mut self, name: &str, refusal: Refusal, cx: &mut Context<Self>) {
        let words = tr_f!("Nothing was put in the message from /{name}: {why}", name = name, why = refusal.why());
        self.quiet_once(&words, cx);
        // The list the person pressed in is open again for the word that is still there, so that another row can be taken without typing it afresh.
        self.offer(cx);
        cx.notify();
    }
}
