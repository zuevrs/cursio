//! What a Sessions row asks of the agent that keeps the session: the agent's own `session/delete` (the line `Delete…`, asked once) and the agent's own `session/set_title` (a rename
//! that goes where the agent lists a title). Cursio's own record of the session (its name, its pin, its group, its note, its place in the fold) is changed with them, and is the whole
//! of the answer where the agent lists neither: the row then says `Cursio's record only` and nothing pretends.
//!
//! The agent is asked the way its sessions are listed (`asked`): its own program, started for this one request (`acp::keep_within`), and only after it said in `initialize` that it has
//! the method. The table that says which agents do (`vendors::session_reach`) decides what a menu offers before anything is started; the agent's own word at the moment of the press
//! decides what is asked, and an older agent that lacks what its card lists is told so (`NotOffered`), with the session left as it was.
//!
//! The question is a small card over the panes, as the one that closing a busy tab asks is (`close_ask`): its head names the session as its row does, the card names the agent's own list, and
//! `Cancel` is Escape. A second press of the same line while it is up, or while the agent is asked, is not a second question.

use super::session_marks::Edit;
use super::session_rows::Item;
use super::*;
use crate::acp::{Chore, Kept};
use crate::design::{Tone, card as anatomy};
use crate::keymap::modes;
use crate::vendors::session_reach::SessionReach;

/// How wide the card is, in points, and how near the window's edge it may come.
const CARD_WIDTH: f32 = 320.0;
const MARGIN: f32 = 8.0;

/// What the menu's lines say where the agent has no method for them: the one place that says it.
pub(super) const RECORD_ONLY: &str = tr_const!("Cursio's record only");

/// The most chars of a session's name that the head of the card carries: the head is one line, and the closing quote and the question mark must stay on it.
const NAME_MOST: usize = 32;

/// A session's name for the head of the card: on one line (a first message may have several), cut at a whole cluster with an ellipsis where it is longer than the head can hold.
pub(super) fn name_for_head(shown: &str) -> String {
    let flat = shown.split_whitespace().collect::<Vec<_>>().join(" ");
    let kept = crate::graphemes::head(&flat, NAME_MOST);
    if kept.len() < flat.len() { format!("{}\u{2026}", kept.trim_end()) } else { flat }
}

/// The question that is open: which session, whose it is and where it is asked of.
struct Ask {
    key: String,
    /// What the agent is called ("Claude Code").
    agent: String,
    /// What the row calls the session (the name the person gave it, else the agent's title), on one line and short enough for the head of the card: the card sits over the list, and
    /// without it a person who pressed `Delete…` on the wrong row could not tell.
    name: String,
    id: String,
    cwd: PathBuf,
    /// The agent's own program and arguments, as its Thread runs them (`asked::Asker::argv`).
    argv: Vec<String>,
    /// The row was an agent's word and not a file of its own (`Seen::Said`): what Cursio kept of that word goes too.
    said: bool,
    /// Where the card hangs from, in the window's points.
    at: (f32, f32),
    when: Instant,
    /// What has the keyboard while the question is open, so that a key that comes is not typed into the pane under it.
    focus: FocusHandle,
}

/// What the window keeps of the questions and of the requests that are on their way.
#[derive(Default)]
pub(super) struct State {
    open: Option<Ask>,
    /// The sessions (by key) that an agent is being asked to delete: a second `Delete` of one of them waits for the first.
    working: std::collections::HashSet<String>,
}

impl State {
    /// The key of the session that the question is about, while it is open.
    #[cfg(test)]
    pub(super) fn asking_about(&self) -> Option<&str> {
        self.open.as_ref().map(|ask| ask.key.as_str())
    }

    /// The name that the question's head carries, while it is open.
    #[cfg(test)]
    pub(super) fn asking_name(&self) -> Option<&str> {
        self.open.as_ref().map(|ask| ask.name.as_str())
    }

    /// Whether an agent is being asked to delete the session kept under `key`.
    #[cfg(test)]
    pub(super) fn is_deleting(&self, key: &str) -> bool {
        self.working.contains(key)
    }
}

#[cfg(test)]
thread_local! {
    /// What a test says the agent answered: no test starts a real agent, so the window's ask finds its answer here, on the window's own thread, before the background work is made.
    pub(super) static ANSWER: std::cell::RefCell<Option<Kept>> = const { std::cell::RefCell::new(None) };
}

/// What the agent answers in a test (`ANSWER`), and nothing in the app, which asks the agent.
fn said_for_a_test() -> Option<Kept> {
    #[cfg(test)]
    {
        ANSWER.with(|slot| slot.borrow().clone())
    }
    #[cfg(not(test))]
    {
        None
    }
}

/// The words of the menu's lines that this file adds, and the looks that it gives the lines it did not add.
pub(super) fn delete_words() -> &'static str {
    tr!("Delete\u{2026}")
}

/// How the menu draws the line `what` of a row whose agent lists `reach`: `Delete…` is the red of a line that throws something away, and the two lines that only change Cursio's
/// record say so, in the faint words at the end of the row. `Rename…` says it where the agent lists no title of its own; `Archive` says it on every row, since no agent lists an
/// archive (beside a `Delete…` it is what tells the two apart: one puts the session out of the list here, the other out of the agent's own).
pub(super) fn line_look(what: super::session_rows::SessionDo, reach: SessionReach) -> controls::MenuLook {
    use super::session_rows::SessionDo;
    let mut look = controls::MenuLook::default();
    match what {
        SessionDo::Delete => look.destructive = true,
        SessionDo::Rename if !reach.title => look.note = Some(tr!(RECORD_ONLY).into()),
        SessionDo::Archive => look.note = Some(tr!(RECORD_ONLY).into()),
        _ => {}
    }
    look
}

/// The picture of a line of the menu of a session, from what it does. There is no `_` arm, so a line that is added does not build until it has one: no line of the menu is bare. `pinned` and
/// `archived` say what the row is now, so that the line that undoes it has the picture of undoing it. A fork is a branch and a hand-off goes on, as in the pane's menu; the lines that copy
/// each have the picture of what they copy, and no two lines of one menu share one.
pub(super) fn session_icon(what: super::session_rows::SessionDo, pinned: bool, archived: bool) -> &'static str {
    use super::session_rows::SessionDo;
    match what {
        SessionDo::Chat => assets::CHAT,
        SessionDo::Resume => assets::TERMINAL,
        SessionDo::Rename => assets::PENCIL,
        SessionDo::Pin if pinned => assets::PINNED,
        SessionDo::Pin => assets::PIN,
        SessionDo::Archive if archived => assets::UNARCHIVE,
        SessionDo::Archive => assets::ARCHIVE,
        SessionDo::CopyId => assets::LINK,
        SessionDo::CopyCommand => assets::PROMPT,
        SessionDo::Reveal => assets::FOLDER_OPEN,
        SessionDo::Carry(what) => crate::workspace::menus::carry_icon(what),
        SessionDo::Note => assets::SQUARE_PEN,
        SessionDo::RemoveNote => assets::ERASER,
        SessionDo::ArchiveOlder => assets::HISTORY,
        SessionDo::CopyMarkdown => assets::CODE_BLOCK,
        SessionDo::Move(_) => assets::FOLDER,
        SessionDo::MoveNew => assets::FOLDER_PLUS,
        SessionDo::MoveOut => assets::MINUS,
        SessionDo::CopyBranch => assets::COPY,
        SessionDo::CopyPull => assets::GLOBE,
        SessionDo::Delete => assets::TRASH,
        SessionDo::Snooze => assets::MOON,
        SessionDo::Unsnooze => assets::BELL,
    }
}

/// What the person's record of a session is left as once the session is gone from its agent: nothing. Each of these changes takes its own mark away, and a session left with no
/// mark is forgotten (`Marks::apply`).
pub(super) fn forgetting(key: &str) -> Vec<(String, Edit)> {
    vec![
        (key.to_string(), Edit::Name(None)),
        (key.to_string(), Edit::Pin(false)),
        (key.to_string(), Edit::Archive(false)),
        (key.to_string(), Edit::Group(None)),
    ]
}

impl Workspace {
    /// What the agent of a row lists of the sessions it keeps: only an agent that runs on this computer and that the cards know; every other row is Cursio's record only.
    pub(super) fn row_reach(&self, product: Option<sessions::Product>) -> SessionReach {
        if self.machine.is_some() {
            return SessionReach::NONE;
        }
        product.map_or(SessionReach::NONE, |product| crate::vendors::session_reach::of(product.id()))
    }

    /// Whether the agent of a row can be started from here to be asked (its program is there): where it cannot, a line that asks it is not offered.
    pub(super) fn session_can_be_asked(&self, product: Option<sessions::Product>) -> bool {
        product.is_some_and(|product| self.session_argv(product).is_some())
    }

    /// The program that asks the agent of `product`, as its Thread runs it: none where the agent cannot be started from here.
    fn session_argv(&self, product: sessions::Product) -> Option<Vec<String>> {
        let chat = self.chat_command_for(product, None, None)?;
        crate::asked::asker_of(product.name(), &chat).map(|asker| asker.argv)
    }

    /// `Delete…` on a row: the question opens, over the panes, at the menu that asked it. Nothing is asked of the agent yet.
    pub(super) fn ask_to_delete_session(&mut self, item: &Item, seen: &Seen, at: (f32, f32), window: &mut Window, cx: &mut Context<Self>) {
        let (product, id, cwd, said) = match seen {
            Seen::File(past) => (Some(past.product), past.id.clone(), past.cwd.clone(), false),
            Seen::Said(told) => (sessions::Product::named(&told.agent), told.id.clone(), PathBuf::from(&told.cwd), true),
        };
        let Some(product) = product.filter(|product| self.row_reach(Some(*product)).delete) else { return };
        if self.files.card.agent_ask.working.contains(&item.key) {
            cx.emit(WorkspaceEvent::Tell(tr_f!("{agent} is deleting it", agent = item.agent.clone())));
            return;
        }
        let Some(argv) = self.session_argv(product) else {
            cx.emit(WorkspaceEvent::Tell(tr_f!("{agent} cannot be started from here, so it cannot delete the session", agent = item.agent.clone())));
            return;
        };
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let at = (crate::scale::design(at.0), crate::scale::design(at.1));
        // The name is the one the row shows (`session_rows`: the person's own name, else the agent's title, else the agent).
        let name = name_for_head(&crate::tabs::first_non_empty([self.session_given(&item.key).as_deref(), Some(item.title.as_str())], &item.agent));
        self.files.card.agent_ask.open =
            Some(Ask { key: item.key.clone(), agent: item.agent.clone(), name, id, cwd, argv, said, at, when: Instant::now(), focus });
        cx.notify();
    }

    /// The question was answered. `Cancel` leaves everything as it was; `Delete` asks the agent, in the background, and the row goes when the agent says it is done.
    pub(super) fn answer_session_delete(&mut self, yes: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ask) = self.files.card.agent_ask.open.take() else { return };
        probe::forget_named("session-delete-ask");
        self.focus_current(window, cx);
        if yes {
            self.delete_session_now(ask, cx);
        }
        cx.notify();
    }

    fn delete_session_now(&mut self, ask: Ask, cx: &mut Context<Self>) {
        self.files.card.agent_ask.working.insert(ask.key.clone());
        cx.emit(WorkspaceEvent::Tell(tr_f!("Deleting from {agent}\u{2026}", agent = ask.agent.clone())));
        let (argv, cwd, id, agent, said) = (ask.argv.clone(), ask.cwd.clone(), ask.id.clone(), ask.agent.clone(), ask.said);
        let dir = crate::config::data_dir();
        let said_for_a_test = said_for_a_test();
        cx.spawn(async move |this, cx| {
            let kept = cx
                .background_executor()
                .spawn(async move {
                    let kept = said_for_a_test.unwrap_or_else(|| crate::acp::keep_within(&argv, &cwd, &id, &Chore::Delete, crate::acp::KEEPING_WITHIN));
                    // What was kept of the agent's list must not bring the row back before the agent is asked again; it waits for the disk, so it is here and not on the window's thread.
                    if kept == Kept::Done && said {
                        crate::asked::forget(&dir, &agent, &id);
                    }
                    kept
                })
                .await;
            let _ = this.update(cx, |this, cx| this.session_deleted(&ask, kept, cx));
        })
        .detach();
    }

    /// The agent has answered: where it deleted the session, Cursio's record of it goes too and the list is read again, so the row goes; where it would not, nothing is changed and the
    /// words say why.
    fn session_deleted(&mut self, ask: &Ask, kept: Kept, cx: &mut Context<Self>) {
        self.files.card.agent_ask.working.remove(&ask.key);
        match kept {
            Kept::Done => {
                self.mark_sessions(forgetting(&ask.key), cx);
                self.write_session_note(&ask.key, None, cx);
                self.snooze_over(&ask.key, cx);
                // What was read of the agent's own files is read again: the row is not there if the agent took the file away, and is there still if it kept it.
                self.files.card.earlier = None;
                cx.emit(WorkspaceEvent::Tell(tr_f!("Deleted from {agent}", agent = ask.agent.clone())));
            }
            Kept::NotOffered => {
                cx.emit(WorkspaceEvent::Tell(tr_f!("{agent} does not offer to delete a session, so it stays in its list", agent = ask.agent.clone())));
            }
            Kept::Failed(why) => {
                cx.emit(WorkspaceEvent::Tell(tr_f!("{agent} could not delete it: {why}", agent = ask.agent.clone(), why = why)));
            }
        }
        cx.notify();
    }

    /// The row of the list that is kept under `key`, with what the agent said of it: the one a rename or a delete is for.
    fn row_of(&self, key: &str, cx: &gpui_kit::App) -> Option<(Item, Seen)> {
        let cached = self.cached_sessions(&self.sessions_root()?, cx)?;
        let at = cached.items.iter().position(|item| item.key == key)?;
        Some((cached.items.get(at)?.clone(), cached.rows.get(at)?.clone()))
    }

    /// A name that was typed for a session, asked of the agent as its title where the agent lists one (`SessionReach::title`): Cursio's own name is already kept, so the row has it at once,
    /// and the agent's word follows. An agent that would not says so in a line, and the name stays Cursio's.
    pub(super) fn retitle_in_agent(&mut self, key: &str, title: String, cx: &mut Context<Self>) {
        let Some((item, seen)) = self.row_of(key, cx) else { return };
        let (product, id, cwd) = match &seen {
            Seen::File(past) => (Some(past.product), past.id.clone(), past.cwd.clone()),
            Seen::Said(told) => (sessions::Product::named(&told.agent), told.id.clone(), PathBuf::from(&told.cwd)),
        };
        let Some(product) = product.filter(|product| self.row_reach(Some(*product)).title) else { return };
        let Some(argv) = self.session_argv(product) else { return };
        let agent = item.agent;
        let said_for_a_test = said_for_a_test();
        cx.spawn(async move |this, cx| {
            let chore = Chore::Title(title);
            let kept = cx
                .background_executor()
                .spawn(async move { said_for_a_test.unwrap_or_else(|| crate::acp::keep_within(&argv, &cwd, &id, &chore, crate::acp::KEEPING_WITHIN)) })
                .await;
            let _ = this.update(cx, |_, cx| match kept {
                Kept::Done => {}
                Kept::NotOffered => cx.emit(WorkspaceEvent::Tell(tr_f!("{agent} does not rename a session: the name is Cursio's record only", agent = agent))),
                Kept::Failed(why) => cx.emit(WorkspaceEvent::Tell(tr_f!("{agent} kept its own title: {why}", agent = agent, why = why))),
            });
        })
        .detach();
    }

    /// The question, or nothing while none is open.
    pub(in crate::workspace) fn render_session_delete_ask(&self, size: (f32, f32), cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let Some(ask) = self.files.card.agent_ask.open.as_ref() else {
            probe::forget_named("session-delete-ask");
            return None;
        };
        let theme = self.theme;
        let (width, height) = size;
        let wide = CARD_WIDTH.min((width - 2.0 * MARGIN).max(0.0));
        let left = (ask.at.0 - wide / 2.0).clamp(MARGIN, (width - wide - MARGIN).max(MARGIN));
        let top = ask.at.1.clamp(MARGIN, (height - 150.0).max(MARGIN));
        let answer = |name: &'static str, label: &'static str, kind: widgets::Kind, yes: bool| {
            probe::named(
                widgets::button(name, label, kind, theme).on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.answer_session_delete(yes, window, cx);
                })),
                move || name.to_string(),
            )
            .into_any_element()
        };
        let actions = vec![
            answer("session-delete-cancel", tr!("Cancel"), widgets::Kind::Quiet, false),
            answer("session-delete-yes", tr!("Delete"), widgets::Kind::Primary, true),
        ];
        let note = tr_f!("{agent} deletes it from its own list, and from here. This cannot be undone.", agent = ask.agent.clone());
        let card = anatomy::frame(&theme, Tone::Floating)
            .absolute()
            .top(px(top))
            .left(px(left))
            .w(px(wide))
            .p(px(anatomy::PAD))
            .gap(px(anatomy::GAP))
            // A press on the card is not a press on the pane under it, nor the click away that says `Cancel`.
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(anatomy::head(&theme, tr_f!("Delete \u{201c}{name}\u{201d}?", name = ask.name.clone()), [anatomy::sub(theme.text_dim).child(SharedString::from(note))]))
            .child(anatomy::foot(actions));
        Some(
            div()
                .id("session-delete-ask-layer")
                // Where the keyboard is, a mode's keys are never heard (`keymap::modes::TEXT_PLACES`): the question is the close ask's kind of card.
                .key_context(modes::CLOSE_ASK)
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .track_focus(&ask.focus)
                // Esc and a click away are `Cancel`; Return is the yes once the question could be read, and never from a key that is held.
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| match event.keystroke.key.as_str() {
                    "escape" => {
                        cx.stop_propagation();
                        this.answer_session_delete(false, window, cx);
                    }
                    "enter" => {
                        cx.stop_propagation();
                        let read = this.files.card.agent_ask.open.as_ref().is_some_and(|ask| ask.when.elapsed() >= super::super::confirm::READ_FOR);
                        if read && !event.is_held {
                            this.answer_session_delete(true, window, cx);
                        }
                    }
                    _ => {}
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, event: &MouseDownEvent, window, cx| {
                        if event.click_count < 2 {
                            this.answer_session_delete(false, window, cx);
                        }
                    }),
                )
                .child(controls::mount(probe::named(card, || "session-delete-ask".to_string()), "session-delete-ask"))
                .into_any_element(),
        )
    }
}
