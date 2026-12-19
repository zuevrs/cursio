//! Files that go with the answer to an agent's question: the card of a question that keeps its answer has a button `Attach` by its row for
//! words, takes a picture that is pasted in it and files that are dropped on it, and shows each as the card of the composer does. What is
//! attached is the window's until the answer is given: it goes to the program just before the answer (`Input::Attach`), which puts the paths
//! in the words that the agent gets ONCE (`answer_files`), and it is let go of with the ask.
//!
//! A question of a set that is paged through takes files as one asked alone does, and they belong to THAT question (fix120, d3): they are said
//! just before the step that leaves it (`ask_page`), the program keeps them with what was picked and written, and says them back with the
//! question when it is come back to (`Shape::files`, `AskFiles::seeded`), so that going back and on loses none.

use super::*;
use crate::answer_files::{self, Look};
use crate::design::Lit;

/// What the disk says of a path that is offered or kept for the card: how many bytes lie there, and whether it is a file. It is asked on a thread of the disk's own (`answer_files::look`), never on the window's.
fn stat(path: &Path) -> std::io::Result<(u64, bool)> {
    std::fs::metadata(path).map(|meta| (meta.len(), meta.is_file()))
}

/// What the window keeps of the files of the card that asks.
#[derive(Default)]
pub(super) struct AskFiles {
    /// The files, in the order they were attached.
    held: Vec<Held>,
    /// What was said of the files that were refused the last time some were offered: shown next to the field until a file is taken or put
    /// back.
    said: Option<String>,
}

/// One file of the answer.
struct Held {
    path: String,
    size: u64,
    /// How many lines it has, when it is a small text (said on its card).
    lines: Option<usize>,
}

impl AskFiles {
    /// The files of a question of a set that is come back to: the ones that the program kept for it (`Shape::files`), each as it is on the
    /// disk now. The program looks at them again when it is said them (`Input::Attach`), and refuses in a note one that has gone since. A key or a
    /// frame comes here, so the disk is waited for a blink (`answer_files::look_in_passing`): a file in a folder that does not answer is held with
    /// no size and no lines, which is no reason to let go of it, and the card is drawn without waiting.
    pub(super) fn seeded(paths: &[String]) -> AskFiles {
        let held = paths
            .iter()
            .map(|path| {
                let size = match answer_files::look_in_passing(Path::new(path), stat) {
                    Look::There { size, .. } => size,
                    Look::Gone | Look::Silent => 0,
                };
                Held { path: path.clone(), size, lines: count_lines(Path::new(path), size) }
            })
            .collect();
        AskFiles { held, said: None }
    }

    /// Where the files are, in the order they were attached.
    pub(super) fn paths(&self) -> Vec<String> {
        self.held.iter().map(|file| file.path.clone()).collect()
    }

    /// What was said of the files that were refused the last time some were offered, as the card shows it.
    #[cfg(test)]
    pub(super) fn said(&self) -> Option<&str> {
        self.said.as_deref()
    }
}

impl ChatView {
    /// Whether the card that asks takes files: the question is one that keeps its answer and has its row for words (`Spec::takes_files`), and
    /// the agent is on this computer (its files are, too).
    fn ask_takes_files(&self, cx: &App) -> bool {
        self.local && self.ask_now(cx).is_some_and(|(ask, ix)| self.ask_spec(&ask, ix, cx).takes_files())
    }

    /// Whether files may be put on the card or taken off it now: not once the answer has gone and waits for the agent to take it (the card
    /// still shows what went with it until it folds).
    fn ask_files_open(&self, cx: &App) -> bool {
        !self.ask.draft.sent && self.ask_takes_files(cx)
    }

    /// Which question the card is of: the ask, and the place of the question in its set.
    fn asking_now(&self, cx: &App) -> Option<(u64, usize)> {
        self.ask_now(cx).map(|(ask, _)| (ask.id, ask.shape.step.map_or(0, |(at, _)| at)))
    }

    /// Asks which files are to go with the answer. The picker stays open as long as the person takes, and the card may be another question when it answers (the agent withdrew it, or the set was paged
    /// on from another window): what it brings is for the question that asked, and is not put on a stranger's card.
    pub(super) fn ask_pick_files(&mut self, cx: &mut Context<Self>) {
        if !self.ask_files_open(cx) {
            return;
        }
        let asking = self.asking_now(cx);
        let asked = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some(tr!("Attach").into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await {
                this.update(cx, |this, cx| {
                    if this.asking_now(cx) == asking {
                        this.ask_attach(&paths, cx);
                    }
                })
                .ok();
            }
        })
        .detach();
    }

    /// Files for the answer: only files, each once, at most `answer_files::MOST_FILES`, each at most `MOST_BYTES`. A file that is not taken
    /// says why next to the field.
    pub(super) fn ask_attach(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        if !self.ask_files_open(cx) {
            return;
        }
        // The disk is asked once for each path, on a thread of its own and waited for a moment (`answer_files::look`): a file in a folder that does not answer is told from one that is not there, is refused in its own
        // words and may be offered again, and the files after it in the same drop go on. What the disk said of a file is what it is judged by and what its card shows: it is not asked a second time.
        let looked: Vec<(&str, Look)> = paths.iter().filter_map(|path| Some((path.to_str()?, answer_files::look(path, stat)))).collect();
        let (kept, refused) = answer_files::admit_looked(&self.ask.files.paths(), &looked);
        for path in kept {
            if self.ask.files.held.iter().any(|file| file.path == path) {
                continue;
            }
            let size = looked
                .iter()
                .find_map(|&(offered, look)| match look {
                    Look::There { size, .. } if offered == path => Some(size),
                    _ => None,
                })
                .unwrap_or(0);
            let lines = count_lines(Path::new(&path), size);
            self.ask.files.held.push(Held { path, size, lines });
        }
        self.ask.files.said = answer_files::refusal_line(&refused);
        cx.notify();
    }

    /// A file is not to go with the answer after all.
    pub(super) fn ask_detach(&mut self, at: usize, cx: &mut Context<Self>) {
        if at < self.ask.files.held.len() && self.ask_files_open(cx) {
            self.ask.files.held.remove(at);
            self.ask.files.said = None;
            cx.notify();
        }
    }

    /// ⌘V with a picture on the clipboard (a screenshot) and no words, while the card has the keyboard: the picture goes with the answer as a
    /// file that is written for it, as the composer does it. Whether the key was the picture's; with words on the clipboard it is the field's.
    pub(super) fn ask_paste_picture(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.ask_files_open(cx) || !self.ask.focus.contains_focused(window, cx) {
            return false;
        }
        let item = cx.read_from_clipboard();
        // Weighed before anything is made of it, as the field of a message weighs a picture (`paste_picture`): one over the most that an answer takes is refused in the card's own line, and is not copied,
        // hashed and written to the disk to be refused after.
        if item.as_ref().and_then(picture_size_on).is_some_and(|size| size > answer_files::MOST_BYTES) {
            self.ask.files.said = answer_files::refusal_line(&[answer_files::Refused::TooLarge { name: tr!("Pasted image").to_string() }]);
            cx.notify();
            return true;
        }
        let Some(picture) = item.as_ref().and_then(picture_on) else { return false };
        let Ok(path) = keep_picture(&picture, &pasted_dir()) else { return false };
        self.ask_attach(&[path], cx);
        true
    }

    /// ⌘V with words on the clipboard while the line for a secret has the keyboard: the line breaks of a copy are not part of the secret (`AskField::paste_secret`). Whether the key was this one's.
    pub(super) fn ask_paste_secret(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.ask.draft.sent || self.ask_now(cx).is_none() || !self.ask.field.read(cx).focus.is_focused(window) {
            return false;
        }
        let Some(words) = cx.read_from_clipboard().and_then(|item| item.text()) else { return false };
        self.ask.field.update(cx, |field, cx| field.paste_secret(&words, window, cx))
    }

    /// ⌘V with words on the clipboard that carry hidden characters (`graphemes::without_tags`) while the card's field has the keyboard: the words are typed into the field without them, and ONE
    /// quiet line says how many went. Whether the key was this one's: words with none of them are the field's own paste, and so is any paste once the answer has gone. Every card has a field,
    /// so unlike the picture this does not ask whether the card takes files.
    pub(super) fn ask_paste_cleaned(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.ask.draft.sent || self.ask_now(cx).is_none() || !self.ask.field.read(cx).focus.is_focused(window) {
            return false;
        }
        let Some(words) = cx.read_from_clipboard().and_then(|item| item.text()) else { return false };
        let (clean, gone) = crate::graphemes::without_tags(&words);
        if gone == 0 {
            return false;
        }
        let clean = clean.into_owned();
        self.ask.field.update(cx, |field, cx| field.type_text(&clean, window, cx));
        self.quiet_once(&super::paste_chip::hidden_words(gone), cx);
        true
    }

    /// What the card is given of the files, as elements: the button `Attach` for the end of its row for words, and the cards of the files
    /// that are attached with what was refused, for under the field. Neither for a card that takes no files, and no button once the answer
    /// has gone.
    pub(super) fn ask_files_look(&self, cx: &mut Context<Self>) -> (Option<AnyElement>, Option<AnyElement>) {
        if !self.ask_takes_files(cx) {
            return (None, None);
        }
        let theme = self.theme;
        let dim = dim(theme);
        let button = self.ask_files_open(cx).then(|| named(
            div()
                .id("chat-ask-attach")
                .flex_none()
                .h(px(22.0))
                .px(px(S2))
                .flex()
                .items_center()
                .gap(px(S1))
                .cursor_pointer()
                .lit(&theme, Lit::Chip)
                .tooltip(widgets::tip(tr!("Attach files"), Some(tr!("A picture or a file goes to the agent with your answer")), None, theme))
                .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                    // The button is in the row for words, and a press that is the button's is not the row's.
                    cx.stop_propagation();
                    this.ask_pick_files(cx);
                }))
                .child(glyph(assets::FILE_PLUS, 12.0, dim))
                .child(div().text_size(px(META)).text_color(dim).child(tr!("Attach"))),
            || "chat-ask-attach".to_string(),
        )
        .into_any_element());
        let held = &self.ask.files.held;
        if held.is_empty() && self.ask.files.said.is_none() {
            return (button, None);
        }
        let paths: Vec<&str> = held.iter().map(|file| file.path.as_str()).collect();
        let called = pasted_names(&paths, &pasted_dir());
        let view = cx.entity().downgrade();
        let cards: Vec<AnyElement> = held
            .iter()
            .enumerate()
            .map(|(at, file)| {
                let (take, off) = (view.clone(), view.clone());
                // Takes the file off, once: the second press of a double click lands on the card that has come into the place of the one that
                // went, and was never meant for that one. The card is in the row for words, and a press that is the card's is not the row's.
                let remove = move |event: &ClickEvent, _: &mut Window, cx: &mut App| {
                    cx.stop_propagation();
                    if event.click_count() > 1 {
                        return;
                    }
                    take.update(cx, |this, cx| this.ask_detach(at, cx)).ok();
                };
                // The x lies over the corner of the card's own press, and a press that is the x's is not the card's too.
                let x = move |event: &ClickEvent, _: &mut Window, cx: &mut App| {
                    cx.stop_propagation();
                    if event.click_count() > 1 {
                        return;
                    }
                    off.update(cx, |this, cx| this.ask_detach(at, cx)).ok();
                };
                let card = file_card(&file.path, called[at].as_deref(), Some(file.size), file.lines, ("ask-file", at), theme).on_click(remove).on_remove(x);
                named(file_chip(card, ("ask-file-chip", at)), move || format!("chat-ask-file-{at}")).into_any_element()
            })
            .collect();
        let said = self.ask.files.said.clone().map(|words| {
            named(div().text_size(px(META)).text_color(theme.danger).child(SharedString::from(words)), || "chat-ask-attach-said".to_string()).into_any_element()
        });
        let files = div()
            .flex()
            .flex_col()
            .gap(px(S1))
            .pt(px(S1))
            .when(!cards.is_empty(), |this| this.child(div().flex().flex_wrap().items_center().gap(px(8.0)).children(cards)))
            .children(said)
            .into_any_element();
        (button, Some(files))
    }

    /// Says the files of the card to the program, just before the answer, so that it has them when it takes the answer. Whether the answer
    /// may go on: false when the files could not be said, and the card says so (an answer that goes without its files is not what was meant).
    pub(super) fn ask_files_told(&mut self, ask: &Ask, spec: &super::ask_card::Spec, cx: &mut Context<Self>) -> bool {
        let files = self.ask.files.paths();
        if files.is_empty() || !spec.takes_files() {
            return true;
        }
        let input = chat::Input::Attach { ask: ask.id, files };
        if self.tell(&input, cx) {
            return true;
        }
        self.ask.draft.failed = Some(self.ask_not_sent_why(&input, cx));
        false
    }
}
