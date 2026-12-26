//! What a Thread holds of its side: how its window starts the side's pane, and the card while one is open. The Thread's own state is not
//! touched by a side: the rows, the log, the field, the draft and the checkpoints are the Thread's alone, and the card is one more child of
//! its pane's drawing that is not in the list.

use super::*;
use crate::config::SideCardState;
use crate::terminal::Terminal;
use std::cell::Cell;
use std::rc::Rc;

/// What the pane of a side is called on the session server once its program has spoken, so that a window that starts later and finds the pane
/// still there (the window that asked for it went away with the card open) knows it is no one's tab and closes it (`workspace/panes`).
pub(crate) const PANE_NAME: &str = "Side question";

/// What the window is asked to start: the line that runs the side's program and the folder it runs in.
pub(crate) struct Start {
    pub line: String,
    pub cwd: Option<PathBuf>,
}

/// What the window made: the terminal that the side's program runs in, which the card holds and no tab shows, and what puts `PANE_NAME` on
/// the pane at the server (asked once the pane is known to be there).
pub(crate) struct Made {
    pub terminal: Entity<Terminal>,
    pub mark: Rc<dyn Fn()>,
}

/// The window's way to start a side's pane. The Thread has no session of its own to do it with, and the window is busy while it asks, so
/// this holds what the window knew when it made the Thread (its session, its colours) and nothing that is the window's to borrow.
pub(crate) type Maker = Rc<dyn Fn(&mut App, Start) -> Option<Made>>;

/// What the person's hand made of the card (carried it, made it wider or taller), kept for the whole window: every Thread of the window holds the same cell, a
/// card begins with what is in it and puts in it what the hand makes, and the window writes it to its layout (`State::side_card`) when it is told that it
/// changed (`ChatEvent::SideCard`). A Thread that the window gave none has a cell of its own, so a card that was closed and is asked for again is where the
/// hand left it. Nothing in it is the Thread's own: it is the person's way of having the card.
pub(crate) type SideMemory = Rc<Cell<Option<SideCardState>>>;

/// What the card says under a failure that `Try again` could not mend: the window could not start the pane of another side.
const NOT_OPENED: &str = tr_const!("The side could not be opened. Try again in a moment.");

/// What a Thread has of a side.
#[derive(Default)]
pub(in crate::chat_ui) struct Slot {
    /// How the window starts the pane; none for a Thread that the window gave no way (it has no side).
    maker: Option<Maker>,
    /// The card, while a side is open: one for each Thread.
    open: Option<Open>,
    /// How big the pane was when the last frame measured it, shared with the card.
    room: Rc<Cell<(f32, f32)>>,
    /// What the hand made of the card, which the window shares between its Threads (`SideMemory`).
    memory: SideMemory,
    /// The newest questions that were asked on the side and answered, kept for the card that is asked for again; they go with the Thread (`earlier`).
    earlier: earlier::Earlier,
    /// Only for the view that draws the rows of a side, never a Thread's own: the Thread that the side is beside, for `Add to the Thread`.
    pub(super) beside: Option<add_to_thread::Beside>,
}

struct Open {
    card: Entity<SideCard>,
    /// The card is out of sight with its answer still on its way (`Hidden`): the side runs on, and `Ask on the side` brings the card back as it was.
    hidden: bool,
    /// The Thread watches the card while it is out of sight (b2677): the answer that comes, or the side that fails, is told by the chip that brings the card back, and it is
    /// the Thread that draws the chip. While the card is in sight it draws itself, and the Thread is not drawn again for each word of the answer.
    _watch: Option<Subscription>,
    _closed: Subscription,
    /// The card was closed while an answer was on its way (`hide_side`).
    _hides: Subscription,
    /// The card's `Try again` (`side_again`).
    _again: Subscription,
    /// The hand moved or sized the card: the window is told, to write it down.
    _kept: Subscription,
}

impl ChatView {
    /// The window's way to start the pane of a side (see `Maker`).
    pub(crate) fn set_side_source(&mut self, maker: Maker) {
        self.side.maker = Some(maker);
    }

    /// The window's memory of what the person's hand made of the card, one for all its Threads (see `SideMemory`).
    pub(crate) fn set_side_memory(&mut self, memory: SideMemory) {
        self.side.memory = memory;
    }

    /// The window's memory of what the person's hand made of the card, for the panel of a side question that the agent answers itself (`btw_panel`): the one card of a side that
    /// a Thread has is where the hand put it, whichever program answers it.
    pub(in crate::chat_ui) fn side_memory(&self) -> SideMemory {
        self.side.memory.clone()
    }

    /// Whether this Thread may be asked something on the side now, and how it would be answered (what would start a fork, or that the agent answers itself), or why not. The
    /// palette, the pane's menu and the key all ask this, so that each shows, hides and refuses for the same reasons.
    pub(crate) fn side_offer(&self, cx: &App) -> Result<Way, Why> {
        let terminal = self.terminal.read(cx);
        // The Thread's folder is looked at here, where the disk is (`Thread::folder` is data): what the agent said is words (`~/proj`), `ChatLog::folder` makes the
        // folder of them, and a folder that is not there is none. A Thread of a Computer says a folder of another disk, which is not looked for here.
        // Asked on a thread of its own and waited for a blink (`stuck_disk`), since this is asked at each frame that draws the strip: a folder that does not answer is none for now.
        let folder = terminal.chat().and_then(crate::chat::ChatLog::folder).filter(|folder| self.local && crate::stuck_disk::is_dir_in("side", folder).unwrap_or(false));
        offer_way(&Thread {
            log: terminal.chat(),
            command: terminal.chat_command(),
            session: terminal.session(),
            folder: folder.as_deref(),
            local: self.local,
            pane: self.side.maker.is_some(),
        })
    }

    /// Whether a side can be asked of this Thread now, or one is open: what the `/` menu lists `/btw` for. The facts are those of the doors of the palette and the pane's menu
    /// (`side_offer`), asked for the menu.
    pub(crate) fn side_in_reach(&self, cx: &App) -> bool {
        self.side_is_open() || self.side_offer(cx).is_ok()
    }

    /// `/btw question` and `/side question` (b2426): the card of the side opens, or the one that is open is used, and it is asked the words as Return in its own field asks them
    /// (`SideCard::ask_with`: at once where the side is up, when it is up where it opens); with none the card only opens and has the keyboard. Where this Thread may not have a
    /// side now (`side_offer`), or the window could not start the pane, nothing is asked and the line that says why is the answer, for the Thread's own quiet line. A Thread of an agent
    /// that answers a side question itself (`Way::Own`, omp's `btw`) is asked in the panel of that question (`ask_btw`) and no fork is made.
    pub(crate) fn ask_beside(&mut self, question: &str, window: &mut Window, cx: &mut Context<Self>) -> Result<(), String> {
        // A live refusal from the adapter wins over launch hints. Leave the
        // draft in the composer. Opening an empty card still reads history.
        if question.trim().len() > crate::chat::btw::MOST_QUESTION
            && (self.btw_is_open() || matches!(self.side_offer(cx), Ok(Way::Own)))
        {
            return Err(tr!("Shorten the side question and try again.").to_string());
        }
        if !question.trim().is_empty()
            && self.side.open.is_none()
            && let Some(log) = self.terminal.read(cx).chat()
            && let Some(reason) = log.btw.unavailable()
        {
            return Err(reason.to_owned());
        }
        if !self.side_is_open()
            && let Some(why) = self.side_refusal(cx)
        {
            return Err(tr_f!("Ask on the side: {why}.", why = why));
        }
        if self.btw_is_open() || matches!(self.side_offer(cx), Ok(Way::Own)) {
            return self.ask_btw(question, window, cx);
        }
        if !self.ask_on_the_side(window, cx) {
            return Err(tr!(NOT_OPENED).to_string());
        }
        if !question.is_empty()
            && let Some(open) = &self.side.open
        {
            open.card.update(cx, |card, cx| card.ask_with(question, window, cx));
        }
        Ok(())
    }

    /// Why this Thread may not be asked something on the side now, in the words of `Why` (the key says it in the window's own line: the palette
    /// and the menu of the pane do not show the door at all). None where it may.
    pub(crate) fn side_refusal(&self, cx: &App) -> Option<String> {
        let why = self.side_offer(cx).err()?;
        let who = self.terminal.read(cx).chat().map(|log| log.who.clone()).unwrap_or_default();
        // The reasons of `Why` are plain already; a failure that a program worded is said in the sentence of `words` (`fix174`, t5).
        Some(super::words::in_a_toast(&who, &why.words(&who)))
    }

    /// The window's way to start a side's pane, for the review that is a side with a session of its own (`chat_ui::reviewer`): the same way, so that a reviewer's pane is
    /// made as a side's is and the window needs one way only.
    pub(in crate::chat_ui) fn side_maker(&self) -> Option<Maker> {
        self.side.maker.clone()
    }

    /// Whether a side is open beside this Thread: the card of a fork, or the panel of the side question that the agent answers itself.
    pub(crate) fn side_is_open(&self) -> bool {
        self.side.open.is_some() || self.btw_is_open()
    }

    /// The questions that this Thread remembers of its side, oldest first, for the tests.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn side_remembers(&self) -> Vec<String> {
        self.side.earlier.questions()
    }

    /// Types, as the input method would, into the field of the card when the keyboard is there: what a script's `type` step has for the card,
    /// which is no field of the window's own list. Whether the card took the words (the Thread's field is then not touched).
    pub(crate) fn side_type_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(card) = self.side.open.as_ref().map(|open| open.card.clone()) else { return false };
        card.update(cx, |card, cx| card.type_text(text, window, cx))
    }

    /// `Ask on the side`: a side is started in a fork of this Thread's session, which only reads, and its card is over the right of the pane
    /// with the keyboard in its field. A side that is open already has the keyboard brought to it, for there is one side for each Thread. A Thread of an agent that answers
    /// a side question itself (`Way::Own`) has the panel of that question open with the keyboard in its field, and nothing is forked.
    /// Whether anything was done: not where the Thread may not have a side (`side_offer`) or the window could not start the pane.
    pub(crate) fn ask_on_the_side(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if let Some(open) = &mut self.side.open {
            // A card that was put out of sight with its answer on its way comes back as it was, with the answer in it.
            let was_hidden = std::mem::take(&mut open.hidden);
            open._watch = None;
            let card = open.card.clone();
            card.update(cx, |card, cx| card.take_keyboard(window, cx));
            if was_hidden {
                cx.notify();
            }
            // The card of a side question of omp stands in the same place (`btw_panel`): the one that is asked for puts the other away.
            self.end_btw(cx);
            return true;
        }
        let plan = match self.side_offer(cx) {
            Ok(Way::Fork(plan)) => *plan,
            Ok(Way::Own) => return self.ask_btw("", window, cx).is_ok(),
            Err(_) => return false,
        };
        let Some(maker) = self.side.maker.clone() else { return false };
        // The side's program runs in the Thread's own folder as a path of the disk: the words the agent said it with (`~/proj`) are no path, and the server starts a pane
        // whose folder is not one in its own, `/` (b713).
        let Some(made) = maker(cx, Start { line: plan.line.clone(), cwd: Some(plan.folder.clone()) }) else { return false };
        let (theme, mono, parent, room, memory) = (self.theme, self.mono.clone(), self.terminal.clone(), self.side.room.clone(), self.side.memory.clone());
        let thread = cx.entity().downgrade();
        let earlier = self.side.earlier.list();
        let brief = if plan.seeded { self.side_brief(&plan, cx) } else { None };
        let card = cx.new(|cx| SideCard::new(made, &plan, parent, thread, theme, mono, room, memory, window, cx).with_earlier(earlier).with_brief(brief));
        // The keyboard was in the card (its field, or its close button), and the card goes: the Thread's own field takes it back, or the next Return and the
        // window's keys reach nothing until the person clicks.
        let closed = cx.subscribe_in(&card, window, |this, _, _: &Closed, window, cx| {
            this.end_side(cx);
            window.focus(&this.focus, cx);
        });
        let hidden = cx.subscribe_in(&card, window, |this, _, _: &Hidden, window, cx| this.hide_side(window, cx));
        let again = cx.subscribe_in(&card, window, |this, _, again: &Again, window, cx| this.side_again(&again.0, window, cx));
        // The person's hand moved or sized the card: the window is told, and it writes down what is in the shared memory.
        let kept = cx.subscribe(&card, |_, _, _: &Kept, cx| cx.emit(ChatEvent::SideCard));
        self.end_btw(cx);
        self.side.open = Some(Open { card: card.clone(), hidden: false, _watch: None, _closed: closed, _hides: hidden, _again: again, _kept: kept });
        card.update(cx, |card, cx| card.take_keyboard(window, cx));
        cx.notify();
        true
    }

    /// What a side that has no fork knows of this Thread: the brief of its rows as they stand now, with the words that say what it is for, which goes with the first question (`Plan::seeded`,
    /// `chat_restart::side_prelude`). None where the Thread has no log.
    fn side_brief(&self, plan: &Plan, cx: &App) -> Option<String> {
        let terminal = self.terminal.read(cx);
        let log = terminal.chat()?;
        let origin = crate::handoff::Origin { product: plan.who.clone(), session: log.session.clone(), folder: plan.folder.to_string_lossy().into_owned(), branch: None };
        let brief = crate::handoff::Brief::from(&crate::handoff::View { origin, items: &log.items, changed: &[] });
        let markdown = brief.to_markdown_for(crate::handoff::HandoffMode::Full, &crate::handoff::Extras::default(), crate::handoff::DEFAULT_LIMIT);
        Some(crate::chat_restart::side_prelude(&markdown))
    }

    /// `Try again` on the card of a side that failed: a new side is begun in its place (a side only reads and ends whole, so nothing of the failed one is carried
    /// but the question) and the question that was asked last goes to it when it is up. A Thread that may not have a side now (`side_offer`), or whose window could not
    /// start the pane, keeps the card that failed, and the card says so under its sentence.
    fn side_again(&mut self, question: &str, window: &mut Window, cx: &mut Context<Self>) {
        let refused = self.side_refusal(cx).or_else(|| self.side.maker.is_none().then(|| tr!(NOT_OPENED).to_string()));
        if let Some(why) = refused {
            if let Some(open) = &self.side.open {
                open.card.update(cx, |card, cx| card.say(why, cx));
            }
            return;
        }
        // The new side is made before the old one goes, so that a side that cannot be started leaves the card that says why the last one failed. What the old one
        // had answered is remembered first, for the card of the new one lists it; where the new one cannot be made the old card is still the side's and remembers it
        // when it ends, so the memory is put back as it was.
        let old = self.side.open.take();
        let kept = self.side.earlier.clone();
        if let Some(old) = &old {
            let done = old.card.read(cx).answered(cx);
            self.side.earlier.remember(done);
        }
        if !self.ask_on_the_side(window, cx) {
            self.side.earlier = kept;
            self.side.open = old;
            if let Some(open) = &self.side.open {
                open.card.update(cx, |card, cx| card.say(tr!(NOT_OPENED).to_string(), cx));
            }
            return;
        }
        if let Some(old) = old {
            old.card.update(cx, |card, cx| card.end(cx));
        }
        if !question.is_empty()
            && let Some(open) = &self.side.open
        {
            open.card.update(cx, |card, cx| card.hold(question, window, cx));
        }
        cx.notify();
    }

    /// `Move to side` in the menu of a line that waits for its turn (`cards::queue_menu`, b2065): the line's words are asked on the side instead, in a card that
    /// opens with them in its field and sends them by itself when the side is up (`SideCard::hold`), and the line leaves the queue. The line leaves only where the side
    /// opened, so that a Thread that may not have one (`side_offer`), or a side that is open already (there is one for each Thread), loses nothing. Where the agent answers a
    /// side question itself (`Way::Own`) the words are asked in its panel at once.
    pub(crate) fn queue_to_side(&mut self, place: usize, text: String, window: &mut Window, cx: &mut Context<Self>) {
        if self.side_is_open() {
            return;
        }
        if matches!(self.side_offer(cx), Ok(Way::Own)) {
            if self.ask_btw(&text, window, cx).is_err() {
                return;
            }
        } else {
            if !self.ask_on_the_side(window, cx) {
                return;
            }
            if let Some(open) = &self.side.open {
                open.card.update(cx, |card, cx| card.hold(&text, window, cx));
            }
        }
        self.unqueue(place, text, cx);
    }

    /// The side ends: its program is told to stop, its card goes, and nothing of it is left in this Thread (it never put a row in it) but what the Thread remembers
    /// of the questions that were answered (`earlier`), for the card that is asked for next.
    pub(crate) fn end_side(&mut self, cx: &mut Context<Self>) {
        if let Some(open) = self.side.open.take() {
            let done = open.card.read(cx).answered(cx);
            self.side.earlier.remember(done);
            open.card.update(cx, |card, cx| card.end(cx));
            cx.notify();
        }
    }

    /// The card was closed while an answer was on its way: it goes out of sight and the side is not ended, so the answer finishes and is there when the card is
    /// asked for again (`ask_on_the_side`). The keyboard goes back to the Thread's own field, as it does when the card ends.
    pub(in crate::chat_ui) fn hide_side(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = &mut self.side.open {
            open.hidden = true;
            // The answer comes, or the side fails, while the card is away: the chip that brings it back says so (`side_standing`).
            open._watch = Some(cx.observe(&open.card, |_, _, cx| cx.notify()));
            window.focus(&self.focus, cx);
            cx.notify();
        }
    }

    /// How the side stands while its card is out of sight, for the chip over the field that brings it back (b2677): its answer is on its way, it has come, or the side
    /// failed. None while the card is in sight (it says so itself) and where no side is open.
    pub(in crate::chat_ui) fn side_standing(&self, cx: &App) -> Option<crate::chat_ui::foot_row::Dot> {
        use crate::chat_ui::foot_row::Dot;
        let open = self.side.open.as_ref().filter(|open| open.hidden)?;
        Some(match &open.card.read(cx).phase {
            Phase::Failed(_) => Dot::Danger,
            Phase::Ready => Dot::Done,
            Phase::Starting | Phase::Asking => Dot::Working,
        })
    }

    /// The card, over the pane, when a side is open and in sight. `edges` are how far the Thread's column stands from its left and its right edge in this frame (`margin`,
    /// `margin`): the sheet of a narrow pane stands on them, so that it is over the edges of the field and not four points past them (b4647).
    pub(in crate::chat_ui) fn side_card(&self, edges: (f32, f32), cx: &App) -> Option<AnyElement> {
        self.side.open.as_ref().filter(|open| !open.hidden).map(|open| {
            open.card.read(cx).edges.set(edges);
            open.card.clone().into_any_element()
        })
    }

    /// The Thread is given other colours: the card and the view of the side's rows follow.
    pub(in crate::chat_ui) fn side_retheme(&mut self, theme: Theme, cx: &mut Context<Self>) {
        if let Some(open) = &self.side.open {
            open.card.update(cx, |card, cx| card.set_theme(theme, cx));
        }
    }

    /// The card told that `waited` has gone by since it opened, as its own timer does a minute after.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn side_hear_after(&mut self, waited: std::time::Duration, cx: &mut Context<Self>) {
        if let Some(open) = &self.side.open {
            open.card.update(cx, |card, cx| card.hear_after(waited, cx));
        }
    }

    /// The card's field, for the tests that type in it.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn side_field(&self, cx: &App) -> Option<Entity<TextareaState>> {
        Some(self.side.open.as_ref()?.card.read(cx).field.clone())
    }

    /// What a card that failed says, for the tests: its one sentence, and the agent's own words that are behind `Details` (empty where there are none).
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn side_failure(&self, cx: &App) -> Option<(String, String)> {
        let card = self.side.open.as_ref()?.card.read(cx);
        let Phase::Failed(why) = &card.phase else { return None };
        let said = super::words::said(&card.who, why);
        Some((said.line, said.details))
    }

    /// What the card's field says while it waits or works (its placeholder), for the tests.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn side_says(&self, cx: &App) -> Option<&'static str> {
        Some(self.side.open.as_ref()?.card.read(cx).placeholder)
    }

    /// Whether the memory of what the hand made is the window's own one (the cell that the window gave this Thread), for the tests.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn side_memory_is(&self, memory: &SideMemory) -> bool {
        Rc::ptr_eq(&self.side.memory, memory)
    }

    /// What the person's hand has made of the card that is open, for the tests.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn side_made(&self, cx: &App) -> Option<SideCardState> {
        self.side.open.as_ref()?.card.read(cx).made_by_hand()
    }

    /// Whether the card is out of sight with its side still there, for the tests.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn side_is_hidden(&self) -> bool {
        self.side.open.as_ref().is_some_and(|open| open.hidden)
    }

    /// The view that draws the rows of the card: the window gives it the settings that every Thread has (`Workspace::thread_views`), and the tests press what is in it (the menu of an answer).
    pub(crate) fn side_rows_view(&self, cx: &App) -> Option<Entity<ChatView>> {
        Some(self.side.open.as_ref()?.card.read(cx).rows_view())
    }

    /// Whether the side's pane was closed on the server, for the tests: none where no side is open.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn side_pane_ended(&self, cx: &App) -> Option<bool> {
        Some(self.side.open.as_ref()?.card.read(cx).pane_is_ended())
    }

    /// What the card says of itself, for the tests: the phase's word and the reason when it failed.
    #[cfg(all(test, feature = "offscreen"))]
    pub(crate) fn side_phase(&self, cx: &App) -> Option<(&'static str, Option<String>)> {
        let card = self.side.open.as_ref()?.card.read(cx);
        let why = match &card.phase {
            Phase::Failed(why) => Some(why.clone()),
            _ => None,
        };
        Some((card.phase.word(), why))
    }
}
