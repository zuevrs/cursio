//! The citations of the Thread that is open: the words that were selected in it, kept as a chip of their own in the field with the place they stand in and a comment of the person's own.
//!
//! The bar over a selection (`cursor.rs`) turns what is selected into a chip (`cite_selection`) where the words stand whole in one message; the chip is a file of the same kind as any other that a
//! message carries (`context::Kind::Citation`), so what keeps chips together keeps these: the draft saved and restored, the queue, the box that edits a message, the stash, an agent that is
//! switched. One chip has one passage and one comment and no other; the chips go to the agent, in the order they were put in, as ONE block of words after the person's own (`crate::cited`), and no
//! more than that: a plan that waits is not approved by them (`plan_door::plan_waits_in_field`).
//!
//! A press on the chip, or Return where the keyboard has it, takes the list to the passage and lights it (`ChatView::show_passage`: where the passage is not found, nothing is shown in its place and a
//! note says so); Back (`cite_back`) puts the list and the keyboard where they were, once. The pencil is a stop of its own: it opens a field under the chips for the comment (Return keeps it, Escape
//! puts it away as it was), and the comment is part of the chip's file, so a chip with another comment is another file (`recomment`) and the old file is left alone, for the undo that puts a chip back.

use super::thread_refs::cite;
use super::thread_refs::passages::{self, Place};
use super::thread_refs::quote::Record;
use super::*;
use crate::whole_letters::WholeLetters as _;
use gpui_kit::component::attachment::AttachmentActions;

/// How tall the field of a comment grows, in lines, before it scrolls.
const COMMENT_LINES: usize = 4;

/// The comment of a citation that is being written: the file of its chip, and the field that holds the words.
pub(super) struct CiteEdit {
    path: String,
    field: Entity<TextareaState>,
    _listening: Subscription,
}

/// Where the list and the keyboard were before a citation, or a row of the line under the last row (`work_block`), took the list away: Back puts them there, once.
pub(super) struct CiteFrom {
    /// The first item in sight, where the list was not at its end.
    first: Option<usize>,
    /// Whether the list was at its end, where the Thread's new words come in.
    end: bool,
    /// The file of the chip that had the keyboard, where one did.
    chip: Option<String>,
    /// The place of the Thread that had the keyboard, where it was one that Back can give it back to: Back gives it back there while that place is still there. Anywhere else it was, the field has it.
    keyboard: Option<Kept>,
}

/// Where the keyboard was, among the places that are drawn whether or not the list is at its end, when the list was taken away from where it was read (`ChatView::remember_place`).
#[derive(Clone)]
pub(crate) enum Kept {
    /// The card that asks, or its line for words (the handle of the one that had it): back there while the question still waits and the card is open.
    Card(FocusHandle),
    /// The field of the bar of the find: back there while the bar is open.
    Find,
}

/// What a person needs to know of a selection that is quoted as it always was: it holds more than a citation takes.
fn too_long_words(most: usize) -> String {
    tr_f!("That passage is longer than a citation takes ({most} letters), so it is quoted in the message", most = crate::diff::thousands(most))
}

/// Whether the file at `path` is the chip of a citation.
pub(super) fn is_citation(path: &str) -> bool {
    context::kind_of_file(path, &context_dir()) == Some(context::Kind::Citation)
}

impl ChatView {
    /// What each citation under the field says, in order, for a script (`chat`): a line each, with its name, its passage and its comment, quoted as JSON so that the words can be compared with what was sent exactly.
    pub fn cited_describe(&self) -> Vec<String> {
        let quoted = |text: &str| serde_json::to_string(text).unwrap_or_default();
        self.files
            .iter()
            .enumerate()
            .filter_map(|(at, file)| {
                let made = cite::read(&file.path)?;
                Some(format!("cited[{at}]: {} | excerpt {} | comment {}\n", made.record.label, quoted(&made.cited.text), quoted(&made.cited.comment)))
            })
            .collect()
    }

    /// What Quote does with the words that the bar holds: a chip of a citation, which is put among the files of the message with the words as they were seen, where they stand, and no comment yet. True
    /// where one was made or was there already. False where the selection is not a passage that a citation can stand for (it is in no message of this Thread, it takes two of them, it holds no
    /// letter, or it is longer than a chip takes), and the caller quotes the words as it always did.
    pub(super) fn cite_selection(&mut self, selected: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((release, at)) = self.picked.as_ref().and_then(|picked| picked.row.map(|(ix, _)| (ix, picked.at))) else {
            return false;
        };
        let estimate = self.spans.borrow().fraction_of(release, f32::from(at.y));
        let made = {
            let terminal = self.terminal.read(cx);
            let Some(log) = terminal.chat() else { return false };
            let Some(located) = cite::locate(&log.items, release, selected, estimate) else { return false };
            let product = crate::sessions::Product::named(&log.who);
            let who = cite::Who {
                agent: product.map(|product| product.key().to_string()).unwrap_or_default(),
                session: log.session.clone().unwrap_or_default(),
                name: cite::name_of(&log.items),
                by: product.map_or_else(|| log.who.clone(), |product| product.name().to_string()),
            };
            cite::made(&log.items, &located, &who, SystemTime::now())
        };
        let Some(made) = made else { return false };
        if made.cited.text.chars().count() > crate::cited::MOST_EXCERPT {
            self.terminal.update(cx, |terminal, cx| terminal.note(&too_long_words(crate::cited::MOST_EXCERPT), cx));
            return false;
        }
        let words = made.words();
        let snapshot = context::Snapshot { kind: context::Kind::Citation, label: words.label, text: made.file_text() };
        let kept = self.keep_context_as(snapshot, None, cx);
        if kept {
            window.focus(&self.focus, cx);
        }
        kept
    }

    /// The chip of the citation at `at` among the files, in the field: its first words and, under them, the first of its comment. A press on it, or Return where the keyboard has it, shows the passage
    /// where it was said; Backspace or Delete where the keyboard has it takes it off. The pencil is a stop of its own and writes the comment, and the x takes the chip off. `remove` is the x's.
    pub(super) fn cite_chip(
        &self,
        at: usize,
        squeeze: Option<f32>,
        remove: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
        view: &WeakEntity<ChatView>,
        cx: &App,
    ) -> AnyElement {
        let theme = self.theme;
        let file = &self.files[at];
        // A draft that came back from the disk has its chips as files and no more: what they say is read from them, as a chip that was sent says it.
        let pill = match cite::sent_words(&file.path) {
            Some(words) => context::Pill { kind: context::Kind::Citation, label: words.label, tip: Some(words.tip) },
            None => file.pill.clone().unwrap_or(context::Pill { kind: context::Kind::Citation, label: context::Kind::Citation.title().to_string(), tip: None }),
        };
        let (name, edit_name) = (format!("chat-cite-{at}"), format!("chat-cite-edit-{at}"));
        let (stop, edit_stop) = (self.stop_handle(&name, cx), self.stop_handle(&edit_name, cx));
        let editing = self.cite_edit.as_ref().is_some_and(|edit| edit.path == file.path);
        let pencil = {
            let (on, path) = (view.clone(), file.path.clone());
            crate::controls::small_button(("chat-cite-edit", at), assets::PENCIL, theme)
                .selected(editing)
                .tip(tr!("Comment on this passage"), None)
                .track_focus(&edit_stop)
                .tab_stop(true)
                .key_context(crate::controls::stop_context(edit_name.clone()))
                .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(move |_: &ClickEvent, window, cx| {
                    // The press is the pencil's own: it does not show the passage as well.
                    cx.stop_propagation();
                    on.update(cx, |this, cx| this.open_cite_edit(&path, window, cx)).ok();
                })
        };
        let card = context_card(&pill, &file.path, Some(file.size), file.lines, ("chat-cite", at), theme)
            .on_remove(remove)
            .actions(AttachmentActions::new().child(named(pencil, move || edit_name.clone())))
            .when_some(squeeze, |card, width| card.w(px(width)));
        let (on_press, on_key, path) = (view.clone(), view.clone(), file.path.clone());
        let chip = div()
            .id(("chat-cite-chip", at))
            .flex_none()
            .cursor_pointer()
            .on_click(move |_: &ClickEvent, _, cx| {
                on_press.update(cx, |this, cx| this.jump_to_cite(&path, cx)).ok();
            })
            .on_key_down(move |event: &gpui_kit::KeyDownEvent, window, cx| {
                // Backspace or Delete on the chip that has the keyboard takes it off, and the keyboard goes back to the field of the message.
                if matches!(event.keystroke.key.as_str(), "backspace" | "delete") && !event.keystroke.modifiers.modified() {
                    cx.stop_propagation();
                    on_key
                        .update(cx, |this, cx| {
                            this.detach(at, cx);
                            window.focus(&this.focus, cx);
                        })
                        .ok();
                }
            })
            .child(card);
        let chip = crate::controls::key_stop(chip, &stop, name.clone(), &theme);
        named(chip, move || name.clone()).into_any_element()
    }

    /// The field of a comment, in the row under the chips while one is written: the quote's mark and the words, which grow to a few lines. Return keeps them (Shift and Return begin another line),
    /// Escape puts them away as they were.
    pub(super) fn cite_editor(&self) -> Option<AnyElement> {
        let edit = self.cite_edit.as_ref()?;
        let theme = self.theme;
        let text = div()
            .flex_1()
            .min_w_0()
            .py(px((field::CONTROLS - field::LINE) / 2.0))
            .whole_letters_of(&edit.field)
            .child(Textarea::new(&edit.field).xsmall().appearance(false).bordered(false).text_size(px(PROSE)).line_height(px(field::LINE)));
        let row = div()
            .id("chat-cite-editor")
            .w_full()
            .min_w_0()
            .flex()
            .items_start()
            .gap(px(S2))
            .shaped(Form::Control)
            .pocket(&theme, true)
            .pl(px(field::TEXT_INSET))
            .pr(px(field::SIDE_CONTROLS))
            .child(div().flex_none().h(px(field::CONTROLS)).flex().items_center().child(glyph(assets::QUOTE, crate::controls::ICON_SMALL, theme.text_dim)))
            .child(text);
        Some(named(row, || "chat-cite-editor".to_string()).into_any_element())
    }

    /// The pencil of the chip whose file is `path` was pressed: the field of its comment opens under the chips with the keyboard in it. One at a time: a comment that was being written is kept first.
    pub(super) fn open_cite_edit(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.cite_edit.as_ref().is_some_and(|edit| edit.path == path) {
            if let Some(edit) = &self.cite_edit {
                edit.field.update(cx, |input, cx| input.focus(window, cx));
            }
            return;
        }
        self.finish_cite_edit(true, window, cx);
        let Some(made) = cite::read(path) else { return };
        let comment = made.cited.comment.clone();
        let field = cx.new(|cx| {
            TextareaState::new(window, cx).scroll_bounce(false).auto_grow(1, COMMENT_LINES).submit_on_enter(true).placeholder(tr!("Comment on this passage"))
        });
        field.update(cx, |input, cx| {
            input.set_value(comment.clone(), window, cx);
            input.set_cursor_position(end_of(&comment), window, cx);
        });
        let listening = cx.subscribe_in(&field, window, |this, _, event: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { shift: false, .. } = event {
                this.finish_cite_edit(true, window, cx);
            }
        });
        field.update(cx, |input, cx| input.focus(window, cx));
        self.cite_edit = Some(CiteEdit { path: path.to_string(), field, _listening: listening });
        cx.notify();
    }

    /// The comment that was being written is done with: kept as it stands (`keep`), or put away as it was. The keyboard goes back to the pencil of the chip where a key brought it to the field, and
    /// to the field of the message else. Nothing was being written: nothing is done.
    pub(super) fn finish_cite_edit(&mut self, keep: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(edit) = self.cite_edit.take() else { return };
        let path = if keep {
            let words = edit.field.read(cx).value().to_string();
            self.recomment(&edit.path, &words, cx).unwrap_or(edit.path.clone())
        } else {
            edit.path.clone()
        };
        let at = self.files.iter().position(|file| file.path == path);
        match at {
            Some(at) => window.focus(&self.stop_handle(&format!("chat-cite-edit-{at}"), cx), cx),
            None => window.focus(&self.focus, cx),
        }
        cx.notify();
    }

    /// Escape, while a comment is written: the words go as they were, and it is not the stop of the agent. Whether one was.
    pub(super) fn cancel_cite_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.cite_edit.is_none() {
            return false;
        }
        self.finish_cite_edit(false, window, cx);
        true
    }

    /// The chip at `path` says `words` as its comment: its file is made again with them (a file is what its words are; the old one is left alone), and the chip stands in its place with the new
    /// one. The path of the new file where the chip has it now: none where the file could not be made, and a line says so. A chip that comes to be the same as another (the same passage with the same
    /// comment) goes into that one.
    fn recomment(&mut self, path: &str, words: &str, cx: &mut Context<Self>) -> Option<String> {
        let at = self.files.iter().position(|file| file.path == path)?;
        let made = cite::read(path)?;
        let with = made.commented(words);
        if with.cited.comment == made.cited.comment {
            return Some(path.to_string());
        }
        let bytes = with.file_text().into_bytes();
        let kept = match keep_context_file(&bytes, context::Kind::Citation.word(), context::Kind::Citation.extension(), &context_dir()) {
            Ok(kept) => kept,
            Err(why) => {
                self.terminal.update(cx, |terminal, cx| terminal.note(&tr_f!("The comment could not be kept for the message: {}", crate::io_words::why(&why)), cx));
                return None;
            }
        };
        let text = kept.to_str()?.to_string();
        if let Some(twin) = self.files.iter().position(|file| file.path == text).filter(|twin| *twin != at) {
            self.files.remove(at);
            self.draft_edited = true;
            self.draft_save_now(cx);
            let merged = self.files[if twin > at { twin - 1 } else { twin }].path.clone();
            self.cite_from_follows(path, &merged);
            return Some(merged);
        }
        let tip = with.words().tip;
        let file = &mut self.files[at];
        file.path = text.clone();
        file.size = bytes.len() as u64;
        file.lines = lines_in(&bytes);
        if let Some(pill) = file.pill.as_mut() {
            pill.tip = Some(tip);
        }
        self.cite_from_follows(path, &text);
        self.draft_edited = true;
        self.draft_save_now(cx);
        Some(text)
    }

    /// The chip that Back gives the keyboard to is the chip that was pressed, and a comment written while the list is away from the field makes that chip another file: Back goes to the chip as it
    /// stands now (`from` is the file that it was, `to` the one it is).
    fn cite_from_follows(&mut self, from: &str, to: &str) {
        if let Some(back) = self.cite_from.as_mut()
            && back.chip.as_deref() == Some(from)
        {
            back.chip = Some(to.to_string());
        }
    }

    /// A press on a chip of a citation, in the field or in a message that was sent: the passage is shown where it was said. In this Thread the list goes to it and it is lit, and where the list stood
    /// is kept for Back; in another Thread the window opens that one at the passage (`ChatEvent::QuoteSource`), as a quote's chip does. A chip with no record has nowhere to go, and says so.
    pub(super) fn jump_to_cite(&mut self, path: &str, cx: &mut Context<Self>) {
        let Some(made) = cite::read(path) else {
            let said = tr!("This citation has no record of where it came from, so there is nowhere to go").to_string();
            self.terminal.update(cx, |terminal, cx| terminal.note(&said, cx));
            return;
        };
        let record: Record = made.record;
        let here = self.terminal.read(cx).chat().is_some_and(|log| record.session.is_empty() || log.session.as_deref() == Some(record.session.as_str()));
        if !here {
            cx.emit(ChatEvent::QuoteSource { agent: record.agent, session: record.session, name: record.name, anchor: Box::new(record.anchor) });
            return;
        }
        // The paragraph that it was picked in is there, and says something else now (the selection went over two): the chip keeps the words that were picked, and the person is told.
        let changed = self.terminal.read(cx).chat().filter(|log| !log.previewing()).is_some_and(|log| matches!(cite::standing(&log.items, &record, &made.cited), cite::Standing::Changed { .. }));
        if changed {
            let said = tr!("The cited paragraph says something else now. The citation keeps the words as they were picked").to_string();
            self.terminal.update(cx, |terminal, cx| terminal.note(&said, cx));
        }
        // Back is kept only for a list that is taken somewhere. A passage that is not in the Thread any more, or not where it was, shows nothing and a note says so (`show_passage`): the next Back is then
        // the window's own, and not a press that puts the list where it already stands. A Thread that is still being read may yet have it, so it keeps Back.
        let goes = self.states.read(cx).hides_the_list(cx)
            || self.terminal.read(cx).chat().is_none_or(|log| log.previewing() || matches!(passages::place_in(&log.items, &record.anchor), Place::At { .. }));
        if goes && self.cite_from.is_none() {
            let in_field = self.files.iter().any(|file| file.path == path).then(|| path.to_string());
            self.cite_from = Some(CiteFrom { first: self.spans.borrow().first_in_sight(), end: !self.list.read(cx).is_scrolled_up(), chip: in_field, keyboard: None });
        }
        self.show_passage(Box::new(record.anchor), String::new(), cx);
    }

    /// Keeps where the list stands, and the place that has the keyboard (`keyboard`), for Back, as a citation does: once, and not again while Back has not been used.
    pub(crate) fn remember_place(&mut self, keyboard: Option<Kept>, cx: &App) {
        if self.cite_from.is_none() {
            self.cite_from = Some(CiteFrom { first: self.spans.borrow().first_in_sight(), end: !self.list.read(cx).is_scrolled_up(), chip: None, keyboard });
        }
    }

    /// Whether Back has somewhere to put the list: a citation took it to its source and it has not come back.
    pub(crate) fn cite_returns(&self) -> bool {
        self.cite_from.is_some()
    }

    /// Back, after a citation or a row of the line under the last row took the list away: the list stands where it stood and the keyboard is on the chip that was pressed (the field of the message
    /// where it is not there any more), or in the card that asks or its line for words where it was there and the question still waits, or in the bar of the find where it was there and the bar is open.
    /// Once: the next Back is the window's own. Whether it was this one's.
    pub(crate) fn cite_back(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(from) = self.cite_from.take() else { return false };
        if from.end {
            self.list.update(cx, |list, cx| list.scroll_to_end(cx));
        } else if let Some(first) = from.first {
            self.reveal(first, cx);
        }
        let chip = from.chip.and_then(|path| self.files.iter().position(|file| file.path == path));
        match (chip, from.keyboard.and_then(|kept| self.kept_keyboard(&kept, cx))) {
            (Some(at), _) => window.focus(&self.stop_handle(&format!("chat-cite-{at}"), cx), cx),
            (None, Some(place)) => window.focus(&place, cx),
            (None, None) => window.focus(&self.focus, cx),
        }
        cx.notify();
        true
    }

    /// The handle that Back gives the keyboard to, where the place that had it is still there: the card that asks while its question waits and the card is open, the bar of the find while it is open.
    /// Where it is not, the field has the keyboard (a card that went, a bar that was shut meanwhile, has nothing to give it back to).
    fn kept_keyboard(&self, kept: &Kept, cx: &App) -> Option<FocusHandle> {
        match kept {
            Kept::Card(card) => (self.ask_now(cx).is_some() && !self.ask.draft.shut).then(|| card.clone()),
            Kept::Find => self.find.is_open().then(|| self.find_field.read(cx).focus.clone()),
        }
    }
}

/// The chip of a citation that was sent, in the message that carries it (`rows.rs`): pressed, or taken by Tab and pressed by Return, it shows the passage where it was said. Any other chip is returned as it was.
pub(super) fn sent_door(chip: gpui_kit::Stateful<Div>, path: &str, id: usize, view: &WeakEntity<ChatView>, cx: &App, theme: Theme) -> gpui_kit::Stateful<Div> {
    if !is_citation(path) {
        return chip;
    }
    let name = format!("user-cite-{id}");
    let (on, path) = (view.clone(), path.to_string());
    let chip = chip.cursor_pointer().on_click(move |_: &ClickEvent, _, cx| {
        on.update(cx, |this, cx| this.jump_to_cite(&path, cx)).ok();
    });
    match view.read_with(cx, |this, cx| this.stop_handle(&name, cx)).ok() {
        Some(stop) => crate::controls::key_stop(chip, &stop, name, &theme),
        None => chip,
    }
}
