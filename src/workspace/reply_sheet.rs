//! The sheet that writes ONE reply and sends it to several Threads that stay apart. Its rule is `reply_group` (who is listed, how each Thread stands, what became of each message) and the way a
//! Thread takes it is `chat_ui::reply_say`; this file draws the sheet, takes its keys and asks each Thread, one after the other, the one thing it asks of them.
//!
//! WHERE IT OPENS FROM: the menu of two or more chosen tabs (`Reply to 3 Threads...`, `tab_group.rs`) and the menu of a Manager's pane (`Reply to its helpers...`, `managers.rs`), and the palette
//! has both. Nothing else opens it, and nothing of a Thread changes when it opens: no draft, queue, file, selection, scroll position, mark of what was read, model, effort or permission is
//! read for the words or touched.
//!
//! WORKERS ON OTHER COMPUTERS: the sheet of a Manager also lists the workers that it started on other Computers and that its ledger holds (`reply_far`), where this window's world can type words into
//! a pane there (`Computers::can_reply`); where it cannot, none is listed. Such a row is never ticked for the person. While the words are written, the line under the list says where they go exactly
//! (each ticked row by its Computer and pane) and which ticked row cannot take it now, and why. When Send is pressed each ticked worker is looked at once more, and told only if that look confirms the pane to be
//! the one that was listed (its Computer, its pane, the run of its session server and the process of the pane: a number alone is nobody's); a worker that cannot take it is refused alone, with its
//! reason, and the words go into no other pane or Computer instead. What the person ticked stays as it was while the rows are read again.
//!
//! WHAT IT SHOWS BEFORE ANYTHING IS SAID: a text area of its own (the kit's, as every field of the window is), the files that were added HERE and only those, and one row for each CONVERSATION that
//! the chosen tabs or helpers hold (two tabs that show one conversation are one row, and two tabs that carry one name are two, told apart by their folders): its name, its agent, folder,
//! computer, the model and effort it runs on, and how it stands (free, at work and what the reply would do beside the turn, or why it cannot take a reply now). Each row can be left out; a Thread that
//! cannot take a reply is listed with its reason and cannot be ticked.
//!
//! WHAT SENDING DOES: the words are read once, and each ticked Thread is asked in its own turn to take them (`ChatView::say_in_reply`), which checks again, at that moment, that it is the Thread that
//! was listed and that it can take them. A refusal of one never stops the others. The reply never goes twice: a second press (a key held, a double click) finds it sent. The words go as every other way of saying
//! words sends them (`reply_as_said`): less the blank lines and the spaces round them, with the indent of the first line kept, so an example that was pasted in from the middle of a file reaches each Thread with its
//! lines in line. A try again and the words that come back for the Threads that did not get them are these same words.
//!
//! WHAT IT SAYS AFTERWARDS, for each row on its own: `Sending`, `Queued` (the Thread has it behind the turn that is at work), `Received`, `Not sent` (known not to have arrived, and why), `May not have
//! arrived` (the line broke before it was known), and `Left out`. It follows the Thread's own book of what it said (`terminal::sends`), so what the Thread's card over its field says and what the sheet says
//! are one fact; and once the Thread shows the message as a row, that row (found once, then kept by its name) says whether the message waits for its turn (`Queued`) or has had it (`Received`), whatever the
//! person does to the queue around it, and a message that waits in a program that ended, or in a pane that holds another Thread now, is said to be one that may not have arrived. A row that is known not to have
//! arrived can be picked, by the person, for another try; a row that may have arrived never can: it says to look in its Thread, and a press on it goes there.
//!
//! WHAT IS KEPT WHEN IT IS LEFT: nothing that was written, but for a reply that was sent and that some Thread of this window was refused before the line was asked (it asked a question, was not ready, its agent had
//! ended, a file was wrong for it): the words of that try are nowhere else, so the window keeps them and the files, in memory and no Thread's own, for the Threads that were not reached (`Group::unreached`, `Kept`). The next
//! sheet that lists one of them, from either door, opens with the words and files back and ticks those Threads alone (the Threads that have the reply are not ticked, so none is told twice), and says so under
//! the list. Nothing goes by itself: the press is the person's, through the road of any reply, so every check at the last moment is made again, and no draft, queue, model, effort or permission of any Thread is read or
//! touched. A Thread whose try the line took has the words in its own book, and the card over its field is the way back for it. A newer such reply takes the place of the one kept. A sheet that lists Threads
//! that the kept reply did not reach is left, sent or not (`Group::still_unreached`): the Threads that could take it and were not sent it are let go with the words, as any words that are not sent are, so an old
//! reply does not come back over and over, and the Threads that still could not take it, and the ones that were not listed, keep waiting.

use super::*;
use crate::chat::filed_rows::RowId;
use crate::chat_ui::{reply_as_said, reply_file, ReplyHandover};
use crate::controls::{self, FieldState};
use crate::design::{self, card as anatomy, Tone};
use crate::dispatch::drive::Computers;
use crate::dispatch::shown;
use crate::keymap::modes;
use crate::reply_far;
use crate::reply_group::{self, Added, Block, Candidate, Declined, Delivery, FarEnd, Group, Ink, Phase, Row, Seat, Way, Why};
use crate::send_policy::{KeptFile, Standing};
use crate::session::Attempt;
use crate::whole_letters::WholeLetters as _;
use gpui_kit::component::input::{Escape, InputEvent, Paste, Textarea, TextareaState};
use gpui_kit::component::Sizable as _;

/// How wide the sheet is: kept inside the window by the room of its margins.
const CARD_WIDTH: f32 = 480.0;

/// The room that the sheet leaves at the sides and at the foot of the window.
const INSET: f32 = 12.0;

/// How many rows the list shows before it scrolls.
const LIST_ROWS: f32 = 6.0;

/// How many files the sheet lists before they scroll.
const FILE_ROWS: f32 = 3.0;

/// How many lines the text area has at rest, and how many it grows to before its words scroll.
const LINES: (usize, usize) = (3, 8);

/// Where the keys are in the sheet. The first has the text area, which has the keyboard; the others are stops of the sheet's own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stop {
    Words,
    Add,
    Row(usize),
    Cancel,
    Go,
}

/// A file that was added to the reply, as it was when it was added.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Held {
    file: KeptFile,
    picture: bool,
}

impl Held {
    fn name(&self) -> String {
        std::path::Path::new(&self.file.path).file_name().map_or_else(|| self.file.path.clone(), |name| name.to_string_lossy().into_owned())
    }

    fn added(&self) -> Added {
        Added { name: self.name(), picture: self.picture }
    }
}

/// What a reply that did not reach some Threads leaves for the next sheet that lists them: the words and the files as they went, and the Threads of this window that they did not reach and of which no
/// book holds a try (`Group::unreached`). Nothing of it is sent by itself: the next sheet shows the words, ticks those Threads alone, and waits for the person's press.
#[derive(Clone)]
pub(super) struct Kept {
    words: String,
    files: Vec<Held>,
    unreached: Vec<Candidate>,
}

/// The sheet while it is open.
pub(super) struct Sheet {
    group: Group,
    /// The text area: the words of the reply, nobody's draft.
    editor: Entity<TextareaState>,
    /// Where the keyboard is while it is not in the text area.
    focus: FocusHandle,
    stop: Stop,
    files: Vec<Held>,
    /// What the last press that did nothing said, and whether it is a fault.
    note: Option<(String, bool)>,
    /// How many of the chosen tabs or helpers are no Thread, and so are not listed.
    skipped: usize,
    /// The words and the files as they were handed over, which another try says again as they were.
    words_sent: String,
    files_sent: Vec<KeptFile>,
    /// What follows the Threads that were asked, and the keys of the text area.
    _watching: Vec<Subscription>,
    _typing: Subscription,
    /// The ear for Tab, which is asked before the window's own keys (`open_reply`).
    _tab: Subscription,
}

impl Sheet {
    fn writing(&self) -> bool {
        self.group.phase() == Phase::Writing
    }

    fn added(&self) -> Vec<Added> {
        self.files.iter().map(Held::added).collect()
    }

    /// The stops that Tab walks, in the order they stand: the words, the files, the rows, and the two buttons. Once the reply is sent the words and the files are no stops.
    fn ring(&self) -> Vec<Stop> {
        let mut ring = Vec::new();
        if self.writing() {
            ring.push(Stop::Words);
            ring.push(Stop::Add);
        }
        ring.extend((0..self.group.rows().len()).map(Stop::Row));
        ring.push(Stop::Cancel);
        if self.writing() || self.group.has_refused() {
            ring.push(Stop::Go);
        }
        ring
    }
}

/// The colour of a word of the sheet.
fn ink_of(theme: &Theme, ink: Ink) -> Hsla {
    match ink {
        Ink::Dim => theme.text_dim,
        Ink::Good => theme.ok,
        Ink::Warn => theme.warn,
        Ink::Faint => theme.text_faint,
    }
}

/// The line under a row's name before the reply is sent: its agent, folder and computer, and how it is set. A part that is not known is not said.
fn about_of(cand: &Candidate) -> String {
    [cand.agent.as_str(), cand.folder.as_str(), cand.computer.as_str(), cand.how.as_str()].iter().filter(|part| !part.is_empty()).copied().collect::<Vec<_>>().join(" \u{b7} ")
}

/// The words of the button that sends, for how many Threads it is for.
fn go_words(writing: bool, count: usize) -> String {
    match (writing, count) {
        (true, 0) => tr!("Send").to_string(),
        (true, n) => tr_n!(n, "Send to {n} Thread", "Send to {n} Threads"),
        (false, 0) => tr!("Send again").to_string(),
        (false, n) => tr_n!(n, "Send again to {n} Thread", "Send again to {n} Threads"),
    }
}

/// What one look at a Thread found (`Workspace::reply_refresh`).
struct Look {
    /// How the Thread stands as one to write to.
    stand: reply_group::Stand,
    /// What its book says of the message that was handed to it; none where the book has let go of it.
    standing: Option<Standing>,
    /// Where its rows seat that message and the name of the row (`ChatView::reply_seat`); none where the book still holds the message or the rows cannot be read.
    seen: Option<(Seat, Option<RowId>)>,
    /// The pane holds another Thread than the one that was listed.
    moved: bool,
}

impl Workspace {
    /// The Thread in `pane` if it is one that a reply can be about: it holds the conversation of an agent, and it is no new tab's page and no Browser. A Thread that is shown as the screen of its
    /// agent is still that Thread: what it takes is asked of it when the reply is handed over.
    fn reply_thread_of(&self, pane: PaneId, cx: &gpui_kit::App) -> Option<Entity<ChatView>> {
        let found = self.panes.get(&pane)?;
        let chat = found.chat.clone().filter(|_| !found.page && found.browser.is_none())?;
        found.terminal.read(cx).chat().filter(|log| !log.agentless)?;
        Some(chat)
    }

    /// The Threads that the tabs `ids` hold (a tab that shows two of them lists both) and how many of the tabs hold none.
    fn reply_panes_of_tabs(&self, ids: &[u64], cx: &gpui_kit::App) -> (Vec<PaneId>, usize) {
        let (mut panes, mut skipped) = (Vec::new(), 0);
        for tab in self.tabs.iter().filter(|tab| ids.contains(&tab.id)) {
            let threads: Vec<PaneId> = self.float.panes(tab).into_iter().filter(|pane| self.reply_thread_of(*pane, cx).is_some()).collect();
            if threads.is_empty() {
                skipped += 1;
            } else {
                panes.extend(threads);
            }
        }
        (panes, skipped)
    }

    /// The Threads that the Manager in `manager` started, in the order the server numbers them, and how many of its helpers are no Thread of this window.
    fn reply_panes_of_helpers(&self, manager: PaneId, cx: &gpui_kit::App) -> (Vec<PaneId>, usize) {
        let (mut panes, mut skipped) = (Vec::new(), 0);
        for helper in self.session.children_of(manager) {
            if self.reply_thread_of(helper, cx).is_some() {
                panes.push(helper);
            } else {
                skipped += 1;
            }
        }
        (panes, skipped)
    }

    /// Whether a reply may go to a worker on another Computer from this window: only in a window of this Computer (the ledger of another Computer is its own window's), and only where its world can type
    /// words into a pane there (`Computers::can_reply`). Where it cannot, such a worker is not listed at all: a row that nothing could tell would promise what the sheet cannot do.
    fn reply_far_ready(&self) -> bool {
        self.machine.is_none() && self.dispatch.world.as_ref().is_some_and(|world| world.can_reply())
    }

    /// The workers of the Manager in `manager` that run on other Computers, as rows to reply to: the ones that the ledger holds as that Manager's, of the run of the session server that it is a pane of now
    /// (`shown::helpers_for`). None where a reply cannot go to one (`reply_far_ready`). They are never ticked for the person (`Group::gather`).
    fn reply_far_of_helpers(&self, manager: PaneId) -> Vec<Candidate> {
        if !self.reply_far_ready() {
            return Vec::new();
        }
        let run = Some(self.session.server_id()).filter(|run| *run != 0);
        shown::helpers_for(&self.dispatch.helpers, manager, run).map(reply_far::candidate_of).collect()
    }

    /// How many Threads a reply to the helpers of `manager` would be for, the workers on other Computers among them: none for a pane that is no Manager.
    pub(super) fn reply_helper_count(&self, manager: PaneId, cx: &gpui_kit::App) -> usize {
        if !self.session.is_manager(manager) {
            return 0;
        }
        self.reply_panes_of_helpers(manager, cx).0.len() + self.reply_far_of_helpers(manager).len()
    }

    /// How many Threads a reply to the tabs `ids` would be for.
    pub(super) fn reply_thread_count(&self, ids: &[u64], cx: &gpui_kit::App) -> usize {
        self.reply_panes_of_tabs(ids, cx).0.len()
    }

    /// The Thread in `pane` as a row of the list: who it is, where it works, what it runs on and how it stands, all read from the Thread itself. None for a pane that is no Thread.
    fn reply_candidate(&self, pane: PaneId, with_files: bool, titles: &[(String, Option<String>)], cx: &gpui_kit::App) -> Option<Candidate> {
        let chat = self.reply_thread_of(pane, cx)?;
        let found = self.panes.get(&pane)?;
        let view = chat.read(cx);
        let terminal = found.terminal.read(cx);
        let first_choice = view.first_choice_of(self.isolation_for(pane), cx);
        let tab = self.tab_of_pane(pane).and_then(|ix| titles.get(ix)).map(|(name, _)| name.clone()).unwrap_or_default();
        Some(Candidate {
            pane,
            who: view.reply_who(cx),
            tab,
            folder: self.folder_word_of(terminal).unwrap_or_default(),
            computer: self.machine.clone().unwrap_or_else(|| self.this_mac_label()),
            agent: view.reply_agent(cx),
            how: view.reply_settings(self.config.hide_private, cx),
            stand: view.reply_stand(first_choice, with_files, cx),
            takes: view.reply_takes(cx),
            far: None,
        })
    }

    /// The sheet for the chosen tabs `ids`.
    pub(super) fn open_reply_for_tabs(&mut self, ids: &[u64], window: &mut Window, cx: &mut Context<Self>) {
        let (panes, skipped) = self.reply_panes_of_tabs(ids, cx);
        self.open_reply(panes, skipped, Vec::new(), window, cx);
    }

    /// The sheet for the helpers that the Manager in `manager` started: its Threads in this window, and the workers on other Computers that its ledger holds (listed, and ticked only by the person).
    pub(super) fn open_reply_for_helpers(&mut self, manager: PaneId, window: &mut Window, cx: &mut Context<Self>) {
        let (panes, skipped) = self.reply_panes_of_helpers(manager, cx);
        let far = self.reply_far_of_helpers(manager);
        self.open_reply(panes, skipped, far, window, cx);
    }

    /// Opens the sheet over `panes`, which are all Threads, and `far`, the workers on other Computers. One that is open already keeps the window: a second door finds it there.
    fn open_reply(&mut self, panes: Vec<PaneId>, skipped: usize, far: Vec<Candidate>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(sheet) = self.reply.as_ref() {
            window.focus(&sheet.focus, cx);
            return;
        }
        // Use the same names as the strip and Board once, before the person chooses. A later title change must not change who a row is for.
        let titles = self.strip_tab_words(&self.agents(cx), cx).1;
        let mut candidates: Vec<Candidate> = panes.iter().filter_map(|pane| self.reply_candidate(*pane, false, &titles, cx)).collect();
        // The strip numbers even tabs that a person named alike in different projects. Let the list tell those apart by folder first.
        for at in 0..candidates.len() {
            let one = &candidates[at];
            if candidates.iter().any(|other| other.tab == one.tab && other.folder != one.folder) {
                continue;
            }
            if let Some(words) = self.tab_of_pane(one.pane).and_then(|ix| titles.get(ix)) {
                candidates[at].tab = tabs::title_for_card(words.clone());
            }
        }
        candidates.extend(far);
        // Only mask the display names. Delivery and retry still use the original computer, folder and conversation in who.
        if self.config.hide_private {
            for cand in &mut candidates {
                for part in [&mut cand.tab, &mut cand.folder, &mut cand.computer, &mut cand.agent, &mut cand.how] {
                    if let std::borrow::Cow::Owned(masked) = crate::privacy::hide_emails(part) {
                        *part = masked;
                    }
                }
            }
        }
        if candidates.is_empty() {
            self.say_here(tr!("There is no Thread there to write to").to_string(), true, cx);
            return;
        }
        let mut group = Group::gather(candidates);
        // A reply that did not reach some of these Threads comes back for them alone, with its words and files, and is sent only by the person's press (`reply_keep`).
        let kept = self.reply_kept.as_ref().filter(|kept| group.back_to(&kept.unreached) > 0).cloned();
        let editor = cx.new(|cx| TextareaState::new(window, cx).scroll_bounce(false).auto_grow(LINES.0, LINES.1).submit_on_enter(true).placeholder(tr!("Write a reply for these Threads\u{2026}")));
        if let Some(kept) = &kept {
            // The caret stands after the words, where a person who goes on with them is. Setting them says no change, so no note is cleared.
            let end = kept.words.len();
            editor.update(cx, |state, cx| {
                state.set_value(kept.words.clone(), window, cx);
                state.set_selected_range(end..end, cx);
            });
        }
        let typing = cx.subscribe_in(&editor, window, |this: &mut Workspace, state, event: &InputEvent, window, cx| match event {
            // What was said to a press that did nothing is not said over new words.
            InputEvent::Change => {
                if this.reply.as_mut().is_some_and(|sheet| sheet.note.take().is_some()) {
                    cx.notify();
                }
            }
            // Return sends; Shift and Return begin another line. Where the settings send with Command and Return, Return begins a line and Command and Return sends, as in the Thread's field.
            InputEvent::PressEnter { shift: false, secondary } => {
                if !*secondary && this.config.send_with() == crate::config::SendWith::CommandReturn {
                    state.update(cx, |input, cx| input.replace("\n", window, cx));
                } else {
                    this.reply_send(window, cx);
                }
            }
            _ => {}
        });
        let mut watching = Vec::new();
        for row in group.rows() {
            // A worker on another Computer is no pane of this window, whatever number it has there: no pane here is watched for it.
            if row.cand.far.is_some() {
                continue;
            }
            if let Some(found) = self.panes.get(&row.cand.pane) {
                watching.push(cx.observe(&found.terminal, |this, _, cx| this.reply_refresh(cx)));
                if let Some(chat) = &found.chat {
                    watching.push(cx.observe(chat, |this, _, cx| this.reply_refresh(cx)));
                }
            }
        }
        // Tab and Shift-Tab walk the stops of the sheet. The window root binds them to move the keyboard on, and a binding is used before a listener of keys is asked, so the key is asked for
        // first, as the palette's Tab is. Only the sheet of this window hears it, and only while the keyboard is in the sheet.
        let (mine, this) = (window.window_handle(), cx.weak_entity());
        let tab = cx.intercept_keystrokes(move |event, window, cx| {
            let key = &event.keystroke;
            if key.key != "tab" || key.modifiers.control || key.modifiers.platform || key.modifiers.alt || window.window_handle() != mine {
                return;
            }
            let backwards = key.modifiers.shift;
            if this.update(cx, |workspace, cx| workspace.reply_tab(backwards, window, cx)).unwrap_or(false) {
                cx.stop_propagation();
            }
        });
        let words_focus = gpui_kit::Focusable::focus_handle(&editor, cx);
        self.reply = Some(Sheet {
            group,
            editor,
            focus: cx.focus_handle(),
            stop: Stop::Words,
            files: kept.as_ref().map(|kept| kept.files.clone()).unwrap_or_default(),
            note: None,
            skipped,
            words_sent: String::new(),
            files_sent: Vec::new(),
            _watching: watching,
            _typing: typing,
            _tab: tab,
        });
        window.focus(&words_focus, cx);
        // The files that came back are read again with the Threads: what a Thread takes beside them is not what it takes beside words alone.
        if kept.is_some() {
            self.reply_refresh(cx);
        }
        cx.notify();
    }

    /// The sheet is left: nothing of any Thread was touched, and the keyboard goes back to where it was. What was written is not kept, but for a reply that was sent and left some Thread without any
    /// try of it (`reply_keep`).
    pub(super) fn leave_reply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.reply.take() else { return };
        self.reply_keep(&sheet);
        self.focus_current(window, cx);
        cx.notify();
    }

    /// What a sheet that is left leaves for the next one. A reply that was sent and did not reach some Threads, of which no book holds a try (`Group::unreached`: they were refused before the line was
    /// asked, so nothing of the words is anywhere else), keeps its words and files for them, and the next sheet that lists any of them gives them back (`open_reply`); a newer such reply takes the place of
    /// an older one. A reply that reached everyone it was tried on keeps nothing. A sheet that listed Threads that the kept reply did not reach, and is left, sent or not, lets go of the ones that could take it
    /// and were not sent it (`Group::still_unreached`), so that words the person did not send are not put in front of them again and again; the others wait. Where the Thread's own book holds a try, its
    /// card over the field is the way back, and the words are kept there and not here.
    fn reply_keep(&mut self, sheet: &Sheet) {
        let unreached = sheet.group.unreached();
        if !unreached.is_empty() {
            self.reply_kept = Some(Kept { words: sheet.words_sent.clone(), files: sheet.files.clone(), unreached });
        } else if sheet.group.restored() > 0 {
            if let Some(kept) = self.reply_kept.as_mut() {
                kept.unreached = sheet.group.still_unreached(&kept.unreached);
            }
            if self.reply_kept.as_ref().is_some_and(|kept| kept.unreached.is_empty()) {
                self.reply_kept = None;
            }
        }
    }

    /// Whether the keyboard is in the sheet's text area.
    fn reply_in_words(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.reply.as_ref().is_some_and(|sheet| gpui_kit::Focusable::focus_handle(&sheet.editor, cx).is_focused(window))
    }

    /// Types as the input method would into the text area of the sheet, as the `type` step of a script does: false where the sheet is shut or the keyboard is not in it.
    pub(super) fn reply_type(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.reply_in_words(window, cx) {
            return false;
        }
        let Some(sheet) = self.reply.as_ref() else { return false };
        sheet.editor.update(cx, |state, cx| state.replace(text.to_string(), window, cx));
        true
    }

    /// What the text area holds, for a test to read; none while the sheet is shut.
    #[cfg(test)]
    pub(super) fn reply_words(&self, cx: &gpui_kit::App) -> Option<String> {
        self.reply.as_ref().map(|sheet| sheet.editor.read(cx).value().to_string())
    }

    /// Looks at the Threads again: how each stands as one to write to, and what each Thread's book says of the message that was handed to it. Whether the sheet is drawn again is whether
    /// anything changed. A Thread that was closed is told of too: what was not yet heard of there is not known now, and is never taken for received. A worker on another Computer is read from the
    /// ledger of its Manager (`Group::far_refresh`), by its assignment, and never from a pane of this window that has its number; what the person ticked is left as it is.
    pub(super) fn reply_refresh(&mut self, cx: &mut Context<Self>) {
        let Some(sheet) = self.reply.as_ref() else { return };
        let with_files = !sheet.files.is_empty();
        let sent = !sheet.writing();
        let mut looks: Vec<(usize, Option<Look>)> = Vec::new();
        for (at, row) in sheet.group.rows().iter().enumerate() {
            if row.cand.far.is_some() {
                continue;
            }
            let pane = row.cand.pane;
            let Some(found) = self.panes.get(&pane) else {
                looks.push((at, None));
                continue;
            };
            let candidate = self.reply_candidate(pane, with_files, &[], cx);
            let stand = candidate.as_ref().map_or(reply_group::Stand::Blocked(Block::NotThread), |cand| cand.stand);
            // The pane holds another conversation, agent, folder or computer than the one that was listed: what waited in that one is not asked of this one's rows.
            let moved = candidate.as_ref().is_some_and(|cand| row.cand.who.moved_to(&cand.who).is_some());
            let standing = match (sent, row.attempt) {
                (true, Some(attempt)) => found.terminal.read(cx).sends().standing_of(attempt).map(|(standing, _)| standing),
                _ => None,
            };
            // The book lets go of a message once the Thread shows it as a row of the person's, and a message that waits for its turn is shown as one: the Thread's rows say which it is, by the name of the
            // row that is this message's (found by its place the first time). What the person does to the queue meanwhile (takes a message out of it, moves one, sends one now) is no word of it.
            let seen = (sent && !moved && row.attempt.is_some() && standing.is_none())
                .then(|| self.reply_thread_of(pane, cx).and_then(|chat| chat.read(cx).reply_seat(row.place, row.pin, cx)))
                .flatten();
            looks.push((at, Some(Look { stand, standing, seen, moved })));
        }
        let far: Vec<Candidate> = if sheet.group.has_far() { self.dispatch.helpers.iter().map(reply_far::candidate_of).collect() } else { Vec::new() };
        let mut changed = false;
        let Some(sheet) = self.reply.as_mut() else { return };
        changed |= sheet.group.far_refresh(&far);
        for (at, look) in looks {
            match look {
                None => changed |= sheet.group.closed(at),
                Some(look) => {
                    changed |= sheet.group.stands(at, look.stand);
                    if sent && sheet.group.row(at).is_some_and(|row| row.attempt.is_some()) {
                        if let Some(name) = look.seen.and_then(|(_, name)| name) {
                            sheet.group.pinned(at, name);
                        }
                        changed |= sheet.group.observe(at, look.standing, look.seen.map(|(seat, _)| seat));
                        // A message that waits in a program that ended, or in a Thread that is another one now, is not said to wait, whatever the rows or the book still show of it.
                        if look.moved || look.stand == reply_group::Stand::Blocked(Block::Ended) {
                            changed |= sheet.group.ended(at);
                        }
                    }
                }
            }
        }
        if changed {
            cx.notify();
        }
    }

    /// Adds the files at `paths` to the reply, each once, as a Thread's own field takes a file (`reply_file`): a file that cannot go with any message says why in the line of the sheet, and the
    /// rest are added. Only while the reply is being written.
    fn reply_add_files(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        let Some(sheet) = self.reply.as_mut() else { return };
        if !sheet.writing() {
            return;
        }
        let mut said: Vec<String> = Vec::new();
        for path in paths {
            let Some(text) = path.to_str() else {
                said.extend(reply_file(path).err());
                continue;
            };
            if sheet.files.iter().any(|held| held.file.path == text) {
                continue;
            }
            if sheet.files.len() >= crate::chat::MOST_FILES_WITH_A_MESSAGE {
                said.push(tr_f!("{most} files are the most that go with one message", most = crate::chat::MOST_FILES_WITH_A_MESSAGE));
                break;
            }
            match reply_file(path) {
                Ok((file, picture)) => sheet.files.push(Held { file, picture }),
                Err(words) => said.push(words),
            }
        }
        sheet.note = said.split_first().map(|(first, rest)| {
            let words = match rest.len() {
                0 => first.clone(),
                1 => tr_f!("{first}; and one more was not added", first = first),
                more => tr_f!("{first}; and {more} more were not added", first = first, more = more),
            };
            (words, true)
        });
        self.reply_refresh(cx);
        cx.notify();
    }

    /// `Add files...`: asks which files go with the reply.
    fn reply_pick_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.reply.as_ref().filter(|sheet| sheet.writing()) else { return };
        let number = sheet.group.number();
        self.reply_go_to(Stop::Add, window, cx);
        let asked = cx.prompt_for_paths(gpui_kit::PathPromptOptions { files: true, directories: false, multiple: true, prompt: Some(tr!("Add").into()) });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = asked.await {
                // The chooser can finish after this sheet was closed and another group opened.
                this.update(cx, |this, cx| {
                    if this.reply.as_ref().is_some_and(|sheet| sheet.group.number() == number) {
                        this.reply_add_files(&paths, cx);
                    }
                })
                .ok();
            }
        })
        .detach();
    }

    /// A paste into the text area: files that were copied go with the reply, as files, and words that carry hidden characters go in without them. Whether the key was this one's; the
    /// words that are plain are the text area's own.
    fn reply_pastes(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(sheet) = self.reply.as_ref().filter(|sheet| sheet.writing()) else { return false };
        let state = sheet.editor.clone();
        let Some(item) = cx.read_from_clipboard() else { return false };
        let paths: Vec<PathBuf> = item
            .entries()
            .iter()
            .flat_map(|entry| match entry {
                gpui_kit::ClipboardEntry::ExternalPaths(paths) => paths.paths().to_vec(),
                _ => Vec::new(),
            })
            .collect();
        if !paths.is_empty() {
            self.reply_add_files(&paths, cx);
            return true;
        }
        let Some(copied) = item.text() else { return false };
        let (clean, gone) = crate::graphemes::without_tags(&copied);
        if gone == 0 {
            return false;
        }
        state.update(cx, |input, cx| input.replace(clean.into_owned(), window, cx));
        true
    }

    /// A file is not to go with the reply after all.
    fn reply_remove_file(&mut self, at: usize, cx: &mut Context<Self>) {
        if let Some(sheet) = self.reply.as_mut().filter(|sheet| sheet.writing())
            && at < sheet.files.len()
        {
            sheet.files.remove(at);
            sheet.note = None;
        }
        self.reply_refresh(cx);
        cx.notify();
    }

    /// A press on the row `at`. Before the reply is sent it ticks the Thread or leaves it out (a Thread that cannot take a reply is not ticked, and the line says why). Once it is sent, a row that
    /// is known not to have arrived is picked for another try, or let go of; any other row goes to its Thread, where what happened to the message is.
    fn reply_row_pressed(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.reply_go_to(Stop::Row(at), window, cx);
        let Some(sheet) = self.reply.as_mut() else { return };
        if sheet.writing() {
            if !sheet.group.toggle(at) {
                let why = sheet.group.row(at).map(|row| match row.cand.stand {
                    reply_group::Stand::Blocked(block) => block.words().to_string(),
                    _ => String::new(),
                });
                sheet.note = why.filter(|words| !words.is_empty()).map(|words| (words, false));
            } else {
                sheet.note = None;
            }
            cx.notify();
            return;
        }
        let Some(row) = sheet.group.row(at).cloned() else { return };
        if row.may_try_again() {
            sheet.group.pick_again(at, !row.again);
            cx.notify();
            return;
        }
        match &row.delivery {
            Delivery::Waiting | Delivery::Refused(_) => {}
            _ => {
                // A worker on another Computer has no Thread here to go to: a pane of this window that has its number is another Thread.
                let pane = row.cand.pane;
                if row.cand.far.is_none() && self.panes.contains_key(&pane) {
                    self.leave_reply(window, cx);
                    self.reveal(pane, window, cx);
                }
            }
        }
    }

    /// The press that sends: Return in the text area where Return sends, Command and Return, and the button. Everything that can be said before anything is sent is said first, and nothing is sent
    /// until all of it is right (no Thread is sent the words without the files that were meant to go with them); a press of a reply that was sent finds it sent and does nothing.
    pub(super) fn reply_send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.reply.as_mut() else { return };
        if !sheet.writing() {
            return;
        }
        let typed = sheet.editor.read(cx).value().to_string();
        // Hidden characters never travel: the words come back without them and are looked at once more.
        let (clean, gone) = crate::graphemes::without_tags(&typed);
        if gone > 0 {
            let clean = clean.into_owned();
            sheet.editor.update(cx, |input, cx| input.set_value(clean, window, cx));
            sheet.note = Some((tr!("Hidden characters were taken out of the words: look at them, then send").to_string(), false));
            cx.notify();
            return;
        }
        if let Some(problem) = reply_group::problem(&typed) {
            sheet.note = Some((problem.words().to_string(), true));
            cx.notify();
            return;
        }
        let added = sheet.added();
        if sheet.group.rows().iter().any(|row| row.ticked && reply_group::trouble(row.cand.takes, &added).is_some()) {
            sheet.note = Some((tr!("Some of these Threads cannot take the files: take the files off, or leave those Threads out").to_string(), true));
            cx.notify();
            return;
        }
        let rows = match sheet.group.begin() {
            Ok(rows) => rows,
            Err(Declined::Sent) => return,
            Err(declined) => {
                sheet.note = Some((declined.words().to_string(), false));
                cx.notify();
                return;
            }
        };
        // The words are kept as the Threads are told them (`reply_as_said`: the indent of the first line stays), for another try and for the sheet that comes back for the Threads that did not get them.
        sheet.words_sent = reply_as_said(&typed);
        sheet.files_sent = sheet.files.iter().map(|held| held.file.clone()).collect();
        sheet.note = None;
        self.reply_hand_all(rows, cx);
        self.reply_go_to(Stop::Cancel, window, cx);
        self.reply_refresh(cx);
        cx.notify();
    }

    /// Hands the reply to each of the rows `rows`, in the order of the list: a Thread of this window is asked at once (`reply_hand`), and a worker on another Computer is told away from the window
    /// (`reply_hand_far`), after the Threads. Neither is held up by the other, and a refusal of one never stops the rest.
    fn reply_hand_all(&mut self, rows: Vec<usize>, cx: &mut Context<Self>) {
        let far: Vec<usize> = match self.reply.as_ref() {
            Some(sheet) => rows.iter().copied().filter(|at| sheet.group.row(*at).is_some_and(|row| row.cand.far.is_some())).collect(),
            None => Vec::new(),
        };
        for at in rows.iter().copied().filter(|at| !far.contains(at)) {
            self.reply_hand(at, cx);
        }
        self.reply_hand_far(far, cx);
    }

    /// Tells the workers of the rows `rows` that run on other Computers: each row is `Sending` at once, and one pass away from the window's thread (`reply_far::pass`) looks at each worker's Computer just
    /// before its words go, and says what became of each (`reply_far_ended`). The words go into the pane that look confirmed and into no other; a window whose world cannot type into a pane there
    /// (`reply_far_ready`) refuses them all, with nothing typed anywhere.
    fn reply_hand_far(&mut self, rows: Vec<usize>, cx: &mut Context<Self>) {
        if rows.is_empty() {
            return;
        }
        let world = if self.reply_far_ready() { self.dispatch.world.clone() } else { None };
        let Some(sheet) = self.reply.as_mut() else { return };
        let Some(world) = world else {
            for at in rows {
                sheet.group.refused(at, Why::Block(Block::Offline));
            }
            return;
        };
        // A worker on another Computer is told the words as it always was, with the blank lines and spaces round them gone: the indent that a Thread of this window keeps on the first line is not carried there.
        let words = sheet.words_sent.trim().to_string();
        // The answers come back by place in this list, and a sheet that is left and opened again has the same places: they come back with the number of the list that was told.
        let number = sheet.group.number();
        let mut jobs: Vec<reply_far::Job> = Vec::new();
        for at in rows {
            let Some(row) = sheet.group.row(at) else { continue };
            match reply_far::Job::of(at, row) {
                Ok(job) => {
                    sheet.group.far_sending(at);
                    jobs.push(job);
                }
                Err(why) => sheet.group.refused(at, why),
            }
        }
        if jobs.is_empty() {
            return;
        }
        cx.spawn(async move |this, cx| {
            let ended = cx.background_executor().spawn(async move { reply_far::pass(world.as_ref(), &jobs, &words) }).await;
            this.update(cx, |this, cx| this.reply_far_ended(number, ended, cx)).ok();
        })
        .detach();
    }

    /// What became of the words that were told to workers on other Computers, row by row, for the list that told them (`number`). A sheet that was left says nothing, and one that was opened again says nothing
    /// of a pass that was not its own: it may have its own words on their way to the worker that has the same place there (`Group::far_answers`).
    fn reply_far_ended(&mut self, number: u64, ended: Vec<(usize, FarEnd)>, cx: &mut Context<Self>) {
        let Some(sheet) = self.reply.as_mut() else { return };
        if sheet.group.far_answers(number, ended) {
            cx.notify();
        }
    }

    /// `Send again`: the rows that the person picked, each known not to have arrived, are asked once more with the words and files as they were sent. Nothing else is: a row that may have arrived is
    /// never in it, and a press while an earlier try is on its way finds that and waits.
    fn reply_send_again(&mut self, cx: &mut Context<Self>) {
        let Some(sheet) = self.reply.as_mut() else { return };
        if sheet.writing() {
            return;
        }
        let rows = match sheet.group.again() {
            Ok(rows) => rows,
            Err(declined) => {
                sheet.note = Some(match declined {
                    Declined::Nobody => (tr!("Pick the Threads to send it to again").to_string(), false),
                    other => (other.words().to_string(), false),
                });
                cx.notify();
                return;
            }
        };
        sheet.note = None;
        self.reply_hand_all(rows, cx);
        self.reply_refresh(cx);
        cx.notify();
    }

    /// Hands the reply to the Thread of row `at`, and writes down what came of the asking: it was handed to the line (and from then on the Thread's book says what became of it), or the Thread
    /// refused it and said why. Nothing here is told twice: a refused row has nothing in any book.
    fn reply_hand(&mut self, at: usize, cx: &mut Context<Self>) {
        let Some(sheet) = self.reply.as_ref() else { return };
        let Some(row) = sheet.group.row(at).cloned() else { return };
        let (words, files) = (sheet.words_sent.clone(), sheet.files_sent.clone());
        // An earlier try that the line never took gives way to this one, once the line takes it.
        let replaces = row
            .attempt
            .and_then(|old| self.panes.get(&row.cand.pane).and_then(|found| found.terminal.read(cx).sends().standing_of(old)))
            .filter(|(standing, _)| *standing == Standing::NotSent)
            .map(|(_, id)| id);
        let outcome = self.reply_hand_over(&row, &words, &files, replaces.as_deref(), cx);
        // Where the Thread will show the message, asked while its book still holds it as open: it tells a message that waits for its turn from one that has had it, once the book lets go.
        let place = match &outcome {
            Ok((attempt, _)) => self.reply_thread_of(row.cand.pane, cx).and_then(|chat| chat.read(cx).reply_place(*attempt, cx)),
            Err(_) => None,
        };
        if let Some(sheet) = self.reply.as_mut() {
            match outcome {
                Ok((attempt, way)) => {
                    sheet.group.handed(at, attempt, way);
                    sheet.group.placed(at, place);
                }
                Err(why) => sheet.group.refused(at, why),
            }
        }
    }

    /// The Thread of `row` is asked to take the words, with what the window knows of it that the Thread cannot read from inside the window's own update.
    fn reply_hand_over(&mut self, row: &Row, words: &str, files: &[KeptFile], replaces: Option<&str>, cx: &mut Context<Self>) -> Result<(Attempt, Way), Why> {
        let pane = row.cand.pane;
        let Some(chat) = self.reply_thread_of(pane, cx) else {
            return Err(Why::Block(if self.panes.contains_key(&pane) { Block::NotThread } else { Block::Gone }));
        };
        let first_choice = chat.read(cx).first_choice_of(self.isolation_for(pane), cx);
        let account_moved = self.account_moved(pane, cx);
        let hand = ReplyHandover { who: &row.cand.who, words, files, first_choice, account_moved, tries: row.tries, replaces };
        chat.update(cx, |view, cx| view.say_in_reply(&hand, cx))
    }

    /// Where the keys are now: the text area has the keyboard when it is the stop, and the sheet's own handle has it at the others.
    fn reply_go_to(&mut self, stop: Stop, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.reply.as_mut() else { return };
        sheet.stop = stop;
        let focus = if stop == Stop::Words { gpui_kit::Focusable::focus_handle(&sheet.editor, cx) } else { sheet.focus.clone() };
        window.focus(&focus, cx);
        cx.notify();
    }

    /// Tab and Shift-Tab as the window hears them first (`open_reply`): whether the sheet took the key, which it does where the keyboard is in the sheet.
    fn reply_tab(&mut self, backwards: bool, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.reply.as_ref().is_some_and(|sheet| sheet.focus.contains_focused(window, cx)) {
            return false;
        }
        self.reply_step(backwards, window, cx);
        true
    }

    /// Tab and Shift-Tab: the next stop or the one before.
    fn reply_step(&mut self, backwards: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(sheet) = self.reply.as_ref() else { return };
        let ring = sheet.ring();
        let at = ring.iter().position(|stop| *stop == sheet.stop).unwrap_or(0);
        let to = if backwards { (at + ring.len() - 1) % ring.len() } else { (at + 1) % ring.len() };
        self.reply_go_to(ring[to], window, cx);
    }

    /// The press that a button or Return on a stop makes.
    fn reply_press_go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.reply.as_ref().is_some_and(Sheet::writing) {
            self.reply_send(window, cx);
        } else {
            self.reply_send_again(cx);
        }
    }

    /// The keys of the sheet that the text area does not take: Escape leaves, Tab steps, Return presses the stop that the keyboard is on (not while a key is held down, so that the Return that opened
    /// the sheet, if it is held, sends nothing), the arrows walk the rows and Space ticks or picks one.
    fn reply_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(stop) = self.reply.as_ref().map(|sheet| sheet.stop) else { return };
        let typing = self.reply_in_words(window, cx);
        match event.keystroke.key.as_str() {
            "escape" => {
                cx.stop_propagation();
                self.leave_reply(window, cx);
            }
            "tab" => {
                cx.stop_propagation();
                self.reply_step(event.keystroke.modifiers.shift, window, cx);
            }
            "enter" if !typing => {
                cx.stop_propagation();
                if event.is_held {
                    return;
                }
                match stop {
                    Stop::Cancel => self.leave_reply(window, cx),
                    Stop::Go => self.reply_press_go(window, cx),
                    Stop::Add => self.reply_pick_files(window, cx),
                    Stop::Row(at) => self.reply_row_pressed(at, window, cx),
                    Stop::Words => {}
                }
            }
            "space" if !typing => {
                cx.stop_propagation();
                match stop {
                    Stop::Row(at) => self.reply_row_pressed(at, window, cx),
                    Stop::Add => self.reply_pick_files(window, cx),
                    _ => {}
                }
            }
            key @ ("up" | "down") if !typing => {
                cx.stop_propagation();
                let Some(sheet) = self.reply.as_ref() else { return };
                let last = sheet.group.rows().len().saturating_sub(1);
                let to = match (stop, key) {
                    (Stop::Row(at), "up") => at.saturating_sub(1),
                    (Stop::Row(at), _) => (at + 1).min(last),
                    (_, "up") => last,
                    _ => 0,
                };
                self.reply_go_to(Stop::Row(to), window, cx);
            }
            _ => {}
        }
    }

    /// One row of the list.
    fn reply_row(&self, at: usize, row: &Row, phase: Phase, added: &[Added], on_it: bool, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let says = row.says(phase, added);
        let id = format!("reply-row-{at}");
        let marked = if phase == Phase::Writing { row.ticked } else { row.again };
        // Before the reply is sent a Thread that cannot take one is dim: the row says why, and a press tells it again.
        let dim = phase == Phase::Writing && !row.cand.stand.is_open();
        let (under, under_ink) = match &says.detail {
            Some((words, ink)) => (words.clone(), *ink),
            None => (about_of(&row.cand), Ink::Faint),
        };
        let first = div()
            .flex()
            .items_center()
            .gap(px(design::SM))
            .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(if dim { theme.text_dim } else { theme.text }).child(SharedString::from(row.label.clone())))
            .child(div().flex_none().max_w(px(220.0)).truncate().text_size(px(11.5)).text_color(ink_of(&theme, says.ink)).child(SharedString::from(says.word)));
        let second = div().min_w_0().truncate().text_size(px(11.5)).text_color(ink_of(&theme, under_ink)).child(SharedString::from(under));
        let tick = div().flex_none().w(px(controls::ICON_SMALL)).h(px(controls::ICON_SMALL)).children(marked.then(|| glyph(assets::CHECK, controls::ICON_SMALL, theme.text)));
        let row = div()
            .id(SharedString::from(id.clone()))
            .w_full()
            .h(px(controls::ROW_TWO))
            .px(px(design::SM))
            .flex()
            .items_center()
            .gap(px(design::SM))
            .shaped(design::Form::Control)
            .cursor_pointer()
            .map(|row| controls::fade_fill(row, design::hover(&theme, Tone::Floating)))
            .when(on_it, |row| row.bg(design::hover(&theme, Tone::Floating)))
            .child(tick)
            .child(div().flex_1().min_w_0().flex().flex_col().child(first).child(second))
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.reply_row_pressed(at, window, cx);
            }));
        probe::named(row, move || id).into_any_element()
    }

    /// The sheet, or nothing while none is open.
    pub(super) fn render_reply_sheet(&self, size: (f32, f32), window: &mut Window, cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        let Some(sheet) = &self.reply else {
            probe::forget_named("reply-sheet");
            return None;
        };
        let theme = self.theme;
        let (width, height) = size;
        let wide = (width - 2.0 * INSET).clamp(0.0, CARD_WIDTH);
        let top = self.bar_height() + design::LG;
        let room = (height - top - INSET).max(180.0);
        let phase = sheet.group.phase();
        let writing = phase == Phase::Writing;
        let added = sheet.added();
        let label = |text: &'static str| anatomy::label(&theme, text);
        let section = |label: gpui_kit::Div, body: gpui_kit::AnyElement| anatomy::fact(label, body).into_any_element();
        let note = |words: String, ink: Hsla| anatomy::sub(ink).child(SharedString::from(words)).into_any_element();

        // The words, in the well that every text of the window is written in.
        let words_focus = gpui_kit::Focusable::focus_handle(&sheet.editor, cx);
        let well = controls::field_well(&theme, if words_focus.is_focused(window) { FieldState::Focused } else { FieldState::Rest })
            .id("reply-sheet-words")
            .h_auto()
            .items_start()
            .py(px(design::SM))
            .min_w_0()
            .cursor_text()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, window, cx| {
                    this.reply_go_to(Stop::Words, window, cx);
                    cx.stop_propagation();
                }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .relative()
                    .whole_letters_of(&sheet.editor)
                    // Files that were copied go with the reply as files; words with hidden characters go in without them.
                    .capture_action(cx.listener(|this, _: &Paste, window, cx| {
                        if this.reply_pastes(window, cx) {
                            cx.stop_propagation();
                        }
                    }))
                    // Escape leaves the sheet from the text area as it does from any other stop.
                    .capture_action(cx.listener(|this, _: &Escape, window, cx| {
                        this.leave_reply(window, cx);
                        cx.stop_propagation();
                    }))
                    .child(Textarea::new(&sheet.editor).xsmall().appearance(false).bordered(false).readonly(!writing).text_size(px(12.5)).line_height(px(18.0))),
            );
        let words = probe::named(well, || "reply-sheet-words".to_string()).into_any_element();

        // The files that go with it, which are the ones that were added here: nothing else of any Thread goes along.
        let add = widgets::button("reply-sheet-add", tr!("Add files\u{2026}"), widgets::Kind::Quiet, theme)
            .when(sheet.stop == Stop::Add, |button| button.shadow(design::focus_ring(&theme)))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.reply_pick_files(window, cx);
            }));
        let add = probe::named(add, || "reply-sheet-add".to_string()).into_any_element();
        let file_rows: Vec<gpui_kit::AnyElement> = sheet
            .files
            .iter()
            .enumerate()
            .map(|(at, held)| {
                let id = format!("reply-file-{at}");
                let row = div()
                    .flex()
                    .items_center()
                    .gap(px(design::SM))
                    .h(px(controls::ROW))
                    .child(div().flex_1().min_w_0().truncate().text_size(px(12.5)).text_color(theme.text).child(SharedString::from(held.name())))
                    .child(div().flex_none().text_size(px(11.5)).text_color(theme.text_faint).child(SharedString::from(crate::figures::size_words(held.file.size))))
                    .when(writing, |row| {
                        let remove = format!("reply-file-remove-{at}");
                        row.child(probe::named(
                            div().id(SharedString::from(remove.clone())).flex_none().cursor_pointer().child(glyph(assets::CLOSE, controls::ICON_SMALL, theme.text_dim)).on_click(cx.listener(
                                move |this, _: &ClickEvent, _, cx| {
                                    cx.stop_propagation();
                                    this.reply_remove_file(at, cx);
                                },
                            )),
                            move || remove,
                        ))
                    });
                probe::named(row, move || id).into_any_element()
            })
            .collect();
        let files = div()
            .flex()
            .flex_col()
            .gap(px(design::XS))
            .when(writing, |files| files.child(div().flex().child(add)))
            .when(!file_rows.is_empty(), |files| {
                files.child(div().id("reply-sheet-files").flex().flex_col().max_h(px(controls::ROW * FILE_ROWS)).overflow_y_scroll().children(file_rows))
            })
            .into_any_element();

        // Who gets it.
        let rows: Vec<gpui_kit::AnyElement> = sheet
            .group
            .rows()
            .iter()
            .enumerate()
            .map(|(at, row)| self.reply_row(at, row, phase, &added, sheet.stop == Stop::Row(at), cx))
            .collect();
        let list = div().id("reply-sheet-rows").flex().flex_col().max_h(px(controls::ROW_TWO * LIST_ROWS)).overflow_y_scroll().children(rows);
        let mut after: Vec<gpui_kit::AnyElement> = Vec::new();
        if sheet.group.merged() > 0 {
            after.push(note(tr_n!(sheet.group.merged(), "{n} chosen tab shows a Thread that is listed already", "{n} chosen tabs show Threads that are listed already"), theme.text_dim));
        }
        if sheet.skipped > 0 {
            after.push(note(tr_n!(sheet.skipped, "{n} more is no Thread here and is left out", "{n} more are no Threads here and are left out"), theme.text_dim));
        }
        // A reply that did not reach some of these Threads is back for them alone: the words are in the text area, and the other Threads are not ticked.
        if writing && sheet.group.restored() > 0 {
            let words = tr_n!(
                sheet.group.restored(),
                "Your last reply did not reach {n} Thread here. Its words are back; the other Threads are not ticked.",
                "Your last reply did not reach {n} Threads here. Its words are back; the other Threads are not ticked."
            );
            after.push(note(words, theme.text_dim));
        }
        // Where the words go exactly, said before anything is sent, wherever a worker on another Computer is among the rows: its Computer and its pane, and which ticked row cannot take it now, with why.
        if writing && sheet.group.has_far() {
            let preview = sheet.group.preview();
            after.extend(preview.goes_words().map(|words| note(words, theme.text_dim)));
            after.extend(preview.left_words().map(|words| note(words, theme.warn)));
        }
        if let Some((words, fault)) = &sheet.note {
            after.push(note(words.clone(), if *fault { theme.warn } else { theme.text_dim }));
        }
        let to = div().flex().flex_col().gap(px(design::XS)).child(list).children(after).into_any_element();

        let ticked = sheet.group.ticked();
        let title = if writing { tr_n!(ticked, "Reply to {n} Thread", "Reply to {n} Threads") } else { tr!("Reply sent").to_string() };
        let under = if writing {
            tr!("Each Thread gets only these words and files, as a message of its own. Nothing else of any Thread goes with them.").to_string()
        } else {
            sheet.group.counts().words()
        };
        let head = anatomy::head(&theme, title, [anatomy::sub(theme.text_dim).child(SharedString::from(under))]);
        let body = div()
            .id("reply-sheet-body")
            .flex()
            .flex_col()
            .gap(px(controls::MD))
            .overflow_y_scroll()
            .max_h(px((room - 2.0 * anatomy::SHEET_PAD - 96.0).max(120.0)))
            .child(words)
            .child(files)
            .child(section(label(tr!("To")), to));

        let cancel = widgets::button("reply-sheet-cancel", if writing { tr!("Cancel") } else { tr!("Close") }, widgets::Kind::Quiet, theme)
            .when(sheet.stop == Stop::Cancel, |button| button.shadow(design::focus_ring(&theme)))
            .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                cx.stop_propagation();
                this.leave_reply(window, cx);
            }));
        let cancel = probe::named(cancel, || "reply-sheet-cancel".to_string());
        let mut foot = vec![cancel.into_any_element()];
        if writing || sheet.group.has_refused() {
            let count = if writing { ticked } else { sheet.group.picked() };
            let go = widgets::button("reply-sheet-send", go_words(writing, count), widgets::Kind::Primary, theme)
                .when(sheet.stop == Stop::Go, |button| button.shadow(design::focus_ring(&theme)))
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    cx.stop_propagation();
                    this.reply_press_go(window, cx);
                }));
            foot.push(probe::named(go, || "reply-sheet-send".to_string()).into_any_element());
        }
        let frame = anatomy::sheet_frame(&theme)
            .absolute()
            .top(px(top))
            .left(px(((width - wide) / 2.0).max(0.0)))
            .w(px(wide))
            .p(px(anatomy::SHEET_PAD))
            .gap(px(controls::MD))
            // A press on the sheet is not a press on the pane under it, nor the click away that leaves.
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(head)
            .child(body)
            .child(anatomy::foot(foot));
        let empty_words = sheet.editor.read(cx).value().trim().is_empty();
        Some(
            div()
                .id("reply-sheet-layer")
                // Where the keyboard is, a mode's keys are never heard (`keymap::modes::TEXT_PLACES`).
                .key_context(modes::REPLY_SHEET)
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .occlude()
                .track_focus(&sheet.focus)
                .on_key_down(cx.listener(|this, event: &KeyDownEvent, window, cx| this.reply_key(event, window, cx)))
                // A click away leaves a sheet that holds no words, or one whose reply was sent; words that were written are not lost to a click that missed.
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _: &MouseDownEvent, window, cx| {
                        if empty_words || this.reply.as_ref().is_some_and(|sheet| !sheet.writing()) {
                            this.leave_reply(window, cx);
                        }
                    }),
                )
                .child(controls::mount(probe::named(frame, || "reply-sheet".to_string()), "reply-sheet"))
                .into_any_element(),
        )
    }
}

/// What a test reads of the sheet while it is open.
#[cfg(test)]
pub(super) struct Seen {
    pub phase: Phase,
    /// Each row: its name, whether it is ticked, how it stands and what became of its message.
    pub rows: Vec<(String, bool, reply_group::Stand, Delivery)>,
    pub note: Option<String>,
    pub files: Vec<String>,
    pub merged: usize,
    pub skipped: usize,
    /// How many rows came back for a reply that did not reach them (`Group::restored`).
    pub restored: usize,
    /// The pane of each row, in the order of the rows: which Thread a row is, whatever the names of the rows say.
    pub panes: Vec<PaneId>,
    /// What the line that sums the sheet up counts.
    pub counts: reply_group::Counts,
    /// Where the reply would go as the sheet stands, and who is ticked and left out (`Group::preview`).
    pub preview: reply_group::Preview,
}

#[cfg(test)]
impl Workspace {
    /// The sheet as it stands, or none while it is shut.
    pub(super) fn reply_seen(&self) -> Option<Seen> {
        let sheet = self.reply.as_ref()?;
        Some(Seen {
            phase: sheet.group.phase(),
            rows: sheet.group.rows().iter().map(|row| (row.label.clone(), row.ticked, row.cand.stand, row.delivery.clone())).collect(),
            note: sheet.note.as_ref().map(|(words, _)| words.clone()),
            files: sheet.files.iter().map(Held::name).collect(),
            merged: sheet.group.merged(),
            skipped: sheet.skipped,
            restored: sheet.group.restored(),
            panes: sheet.group.rows().iter().map(|row| row.cand.pane).collect(),
            counts: sheet.group.counts(),
            preview: sheet.group.preview(),
        })
    }

    /// A press on the row `at`, as a click or the space bar makes it.
    pub(super) fn reply_press_row_for_test(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.reply_row_pressed(at, window, cx);
    }

    /// A press on `Send again`.
    pub(super) fn reply_press_again_for_test(&mut self, cx: &mut Context<Self>) {
        self.reply_send_again(cx);
    }

    /// Adds files as the chooser, a drop or a paste would.
    pub(super) fn reply_add_for_test(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        self.reply_add_files(paths, cx);
    }

    /// A key of the sheet, named as a script names it (`tab`, `shift-tab`, `space`).
    pub(super) fn reply_key_for_test(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let event = KeyDownEvent { keystroke: crate::testkit::keys::parse(key).expect("a key"), is_held: false, prefer_character_input: false };
        self.reply_key(&event, window, cx);
    }

    /// Where the keys are.
    pub(super) fn reply_stop_for_test(&self) -> Option<Stop> {
        self.reply.as_ref().map(|sheet| sheet.stop)
    }
}
