//! The one bar over a chat's field for the panes that the chat started (`cursio agent start` from its agent): a head that says how many were
//! started and how they stand (`3 agents started · 1 working, 1 needs you`), and a row for each pane with its name, its latest event in words
//! (`reviewer · Needs you`, `fixer · Failed: Build failed`, `builder · Done`, what a working one is at), the way to it (Open) and the
//! way to stop it (Stop). A pane that asks has its question under its row and, under that, what the person does about it where it stands: the
//! offers of the ask itself as buttons when it has some (`Allow once`, `Always allow`, `Reject`: the Board's card for the same ask has the
//! same buttons, and a press is the Board's press), else a place to write the answer (`Answer...`, Send), which is typed into that pane, as an
//! answer in the rail is. A set of questions has neither: no press answers it, so it has one door, `Open all questions`, which opens its Thread
//! and sends nothing. A start that the caps refused is one row over the others.
//!
//! The bar took over what the feed over the field said (a second card with a line for each thing the panes did, newest first, and an Open on
//! each line: every pane twice, and a pane that did five things five times). What happened over time is in the Sessions panel, which keeps the
//! feed; here each pane is one row that says its latest event. With many panes the list has a most height and scrolls inside itself.
//!
//! What the panes are, who started them and what they did last is the window's to say (`family::Source`, `family::FeedSource`): the chat knows
//! no panes. It draws what it is told and tells the window what the person pressed (`ChatEvent::FamilyOpen|FamilyStop|FamilyAnswer|FamilyChoose`).

use super::*;
use crate::agent_row;
use crate::controls::{self, FieldState};
use crate::design::card as anatomy;
use crate::design;
use crate::family::{self, Bar, Event, FeedSource, Kin, Offers};
use crate::mark::Status;
use crate::rail::Look;
use crate::wire::WorkflowRun;
use crate::workflow_run::{State as RunState, Step};
use crate::design::{Form, Lit, Shaped};

/// How tall the list is at most before it scrolls inside itself: six rows fit when one of them asks (a head over it of one line makes the
/// bar about 270 points). Twelve panes, which were two lists of 230 and 168 points under two heads, are this one.
pub(super) const MOST_HEIGHT: f32 = 230.0;

/// How many lines of what a helper asks its row shows. The question is the agent's own words and may hold line breaks, which `line_clamp` does not
/// count (gpui counts only the lines that a wrap makes), so the words are cut at this many lines by `graphemes::clamp_lines` before they are laid out.
pub(super) const QUESTION_LINES: usize = 3;

/// The word of the door that a set of questions has in the place of buttons of answers (`questions_door`).
const OPEN_QUESTIONS: &str = tr_const!("Open all questions");
/// What the door says when it is pointed at: that it only opens, as the Open of a row does.
const OPEN_QUESTIONS_TIP: &str = tr_const!("Opens its Thread. Nothing is sent.");

/// What the chip `Agents` counts of the panes that a chat started (`ChatView::family_counts`).
pub(super) struct FamilyCounts {
    /// How many are at work or ask the person something (a helper that is on its way up is at work, as its row says).
    pub running: usize,
    /// The panes that ask the person something, each the pane and the words of its question: what the row opens the card for (`Hold::ask`).
    pub asking: Vec<(u32, String)>,
    /// Whether one of the panes failed.
    pub failed: bool,
    /// Whether the last start of an agent was refused by the caps.
    pub refused: bool,
    /// How many panes are open at all, done or not: the number that the chip says (`Agents 3`).
    pub open: usize,
    /// Whether the agent of this chat keeps a workflow run that is not over (`cursio workflow`): at work, or cut by a restart.
    pub run: bool,
    /// Whether that run is cut by a restart and waits for the agent to take it up again, which the person asks for with `Continue`: the chip's dot waits with it.
    pub run_waits: bool,
    /// The panes that are over and came out well (`Look::Done`): the ones whose end the Thread says in a row of its own (`Item::Report`), where there is one, which is what lets the chip leave.
    pub done: Vec<u32>,
}

/// What the window gives a chat to ask whether a pane is in the window still, and so can be opened (`Workspace::pane_can_be_shown`): the chat knows no panes.
pub(crate) type PaneSource = std::rc::Rc<dyn Fn(&App, u32) -> bool>;

/// What the chat keeps of the bar between frames.
#[derive(Default)]
pub(super) struct Roster {
    /// What the window tells of the panes that the chat started.
    source: Option<family::Source>,
    /// Whether a pane that the window is asked about is in it still: what a name of a lead in a Thread (`rows::sender_head`) asks before it is a button
    /// that opens the pane. None until the window has said how to ask: no pane is there, and a name is words.
    pane: Option<PaneSource>,
    /// What the window tells of what those panes did last, when the chat is a manager's: the newest line of the feed of each pane says it
    /// when it began or ended and its row has nothing else to say.
    feed: Option<FeedSource>,
    /// Whether the person shut the list under the head. It stands open until then.
    shut: bool,
    /// The field of the answer to each pane that asks: made when the pane begins to ask, let go of when it does not.
    fields: HashMap<u32, Entity<Field>>,
    /// The panes whose rows were drawn the last time, to forget the names of the rows that went.
    shown: Vec<u32>,
    /// How wide the list was drawn the last time, in points of the design (`agent_row::width_mark`): what each row decides by whether it says its
    /// state word and its age beside the name. None before the first frame.
    room: std::rc::Rc<std::cell::Cell<f32>>,
    /// The panes that `Stop all` asked about, from its first press until the person confirms or the panes that are live are not those any more: the head says
    /// `Confirm` in its place meanwhile (`stop_all_press`).
    asked: Option<Vec<u32>>,
}

/// The names of the controls of one row, which a script clicks.
fn names(pane: u32) -> [String; 8] {
    ["row", "open", "stop", "answer", "field", "beside", "to-tab", "questions"].map(|what| format!("chat-family-{what}-{pane}"))
}

/// What the names of the buttons of the offers of one row begin with (`chat-family-choose-4-0`, `-1`, ...): the dash at the end keeps pane 4
/// from taking the buttons of pane 41 with it.
fn choose_names(pane: u32) -> String {
    format!("chat-family-choose-{pane}-")
}

impl ChatView {
    /// What the bar lists is given by the window, which knows the panes and who started them.
    pub fn set_family_source(&mut self, source: family::Source) {
        self.family.source = Some(source);
    }

    /// The window tells how to ask whether a pane is in it still (the lead that sent a prompt, whose name is a button while it is).
    pub fn set_pane_source(&mut self, source: PaneSource) {
        self.family.pane = Some(source);
    }

    /// Whether the window has pane `pane` still, so that opening it does something. False where the window has not said how to ask.
    pub(super) fn pane_is_there(&self, pane: u32, cx: &App) -> bool {
        self.family.pane.as_ref().is_some_and(|there| there(cx, pane))
    }

    /// What the panes did last is given by the window, which keeps the feed of a manager (nothing for a pane that is none).
    pub fn set_feed_source(&mut self, source: FeedSource) {
        self.family.feed = Some(source);
    }

    /// The place to answer a pane that has the keyboard, if one has it: what is typed is for it, and not for the message.
    pub(super) fn family_field_in_use(&self, window: &Window, cx: &App) -> Option<Entity<Field>> {
        self.family.fields.values().find(|field| field.read(cx).focus.is_focused(window)).cloned()
    }

    /// The places to answer a pane that asks in words are told of a new scheme, as the other fields of the Thread are (`set_theme`).
    pub(super) fn family_dress(&self, theme: Theme, cx: &mut Context<Self>) {
        for field in self.family.fields.values() {
            field.update(cx, |field, cx| field.set_theme(theme, cx));
        }
    }

    /// The places to answer, one for each pane that asks in words, for a test that asks whether they follow the scheme (b304).
    #[cfg(test)]
    pub(super) fn family_fields(&self) -> Vec<Entity<Field>> {
        self.family.fields.values().cloned().collect()
    }

    /// How many of the panes that this chat started are at work or ask the person something now, which of them ask and what, whether one failed, whether the
    /// last start was refused by the caps, and how many of its panes are open at all: what the chip `Agents` of the row over the field says of them. The chip
    /// counts every pane that is open, done or not (`Agents 3`), for the card behind it is where each one's Open and Stop buttons, its answer and the sum of what
    /// it cost are, and a Manager whose helpers have all finished still has to reach them; its dot is the state of the one that most wants a look. A refusal has a
    /// chip too, for it is the head of the card.
    pub(super) fn family_counts(&self, cx: &App) -> FamilyCounts {
        let bar = self.family.source.as_ref().map(|source| source(cx)).unwrap_or_default();
        // A pane whose Thread is still on its way up stands as nothing and is at work all the same, as its row says (`Bar::standing`).
        let looks = bar.standing();
        let running = looks.iter().filter(|look| matches!(look, Look::Working | Look::Waiting)).count();
        let asking = bar.kids.iter().filter(|kin| kin.look == Look::Waiting).map(|kin| (kin.pane, kin.said.clone().unwrap_or_default())).collect();
        let run = bar.open_run();
        FamilyCounts {
            running,
            asking,
            failed: looks.contains(&Look::Error),
            refused: bar.refused.is_some(),
            open: bar.kids.len(),
            run: run.is_some(),
            run_waits: run.is_some_and(|run| run.state == RunState::Interrupted),
            done: bar.kids.iter().zip(&looks).filter(|(_, look)| **look == Look::Done).map(|(kin, _)| kin.pane).collect(),
        }
    }

    /// What each of the panes that this chat started is called while it is at work, in the words of its row (`Kin::name`: the name of its tab, else what the agent is): what the
    /// line of the Thread names where it would only say `Working` (`live_line::helper_words`). A pane that asks the person something is not at work, and no pane is named where
    /// the window has said nothing of its panes.
    pub(super) fn family_working(&self, cx: &App) -> Vec<String> {
        let bar = self.family.source.as_ref().map(|source| source(cx)).unwrap_or_default();
        bar.kids.iter().filter(|kin| kin.look == Look::Working).map(|kin| kin.name.clone()).collect()
    }

    /// The pane `pane` as the roster has it, while this chat still has it among the panes that it started: what a report of that helper in the Thread
    /// (`Item::Report`) asks before its name is a button that opens the pane (the roster's own `Open` is the same door) and before it wears the pane's mark.
    /// None for a helper whose pane was closed, and for a chat that is given no roster.
    pub(super) fn family_member(&self, pane: u32, cx: &App) -> Option<Kin> {
        let source = self.family.source.as_ref()?;
        source(cx).kids.into_iter().find(|kin| kin.pane == pane)
    }

    /// The list under the head of the bar is opened, where the person had shut it: a helper's ask that the row has just opened its card for is in that list, and
    /// what needs the person is not left in a card that shows none of it.
    pub(super) fn family_list_open(&mut self) {
        self.family.shut = false;
    }

    fn toggle_family(&mut self, cx: &mut Context<Self>) {
        self.family.shut = !self.family.shut;
        self.family.asked = None;
        cx.notify();
    }

    /// The press on `Stop all` asks, and stops nothing: the word is `Confirm` from then on. The press on `Confirm` stops every pane that was live when the
    /// asking was done, each once, as the Stop of its row does (`ChatEvent::FamilyStop`), and the next press asks again. What was asked about is what is
    /// live now (`family_bar` drops the asking when it is not): a press never stops a pane that it was not about.
    fn stop_all_press(&mut self, live: Vec<u32>, cx: &mut Context<Self>) {
        if self.family.asked.take().is_some_and(|asked| asked == live) {
            for pane in live {
                cx.emit(ChatEvent::FamilyStop(pane));
            }
        } else {
            self.family.asked = Some(live);
        }
        cx.notify();
    }

    /// `Continue` on the row of a run that a restart cut: the agent of this Thread is told, as the person's own message, to take the run up again with `cursio workflow resume` and go on
    /// from the phase that was at work. A run is a record that the agent keeps and Cursio runs nothing of it, so what happens next is the agent's: it reads the record and says what is left.
    /// A run that is not cut any more (the agent took it up already) is told to nobody.
    pub(super) fn workflow_continue(&mut self, id: u64, cx: &mut Context<Self>) {
        let bar = self.family.source.as_ref().map(|source| source(cx)).unwrap_or_default();
        let Some(run) = bar.runs.iter().find(|run| run.id == id && run.state == RunState::Interrupted) else { return };
        let text = tr_f!(
            "Go on with the workflow run {id}, {title}: run `cursio workflow resume {id}` to take it up again, then continue from the phase that was at work.",
            id = id,
            title = run.title
        );
        self.tell(&chat::Input::Say { text, files: Vec::new() }, cx);
        cx.notify();
    }

    /// What was written in the answer to a pane goes to the window to be typed into that pane, and the field is empty again.
    fn family_answer(&mut self, pane: u32, window: &mut Window, cx: &mut Context<Self>) {
        let Some(field) = self.family.fields.get(&pane).cloned() else {
            return;
        };
        let words = field.read(cx).text().trim().to_string();
        if words.is_empty() {
            return;
        }
        field.update(cx, |field, cx| field.clear(window, cx));
        cx.emit(ChatEvent::FamilyAnswer(pane, words));
        cx.notify();
    }

    /// The latest event of each pane that the window has a line of in its feed (see `family::latest_events`).
    fn family_latest(&self, cx: &App) -> HashMap<u32, crate::wire::FeedKind> {
        let feed = self.family.feed.as_ref().map(|source| source(cx)).unwrap_or_default();
        family::latest_events(&feed.lines)
    }

    /// What the bar says, in words, for the `chat` step of a script: its head, whether the list stands open, the refusal when there is one, and
    /// a row for each pane (its name and its latest event; what it asks, for a pane that does). Nothing when the bar is not drawn.
    pub fn family_describe(&self, cx: &App) -> Vec<String> {
        let bar = self.family.source.as_ref().map(|source| source(cx)).unwrap_or_default();
        if bar.is_empty() {
            return Vec::new();
        }
        // A question that the thread asks is the one card over the field: the bar gives way to it (see `calm` where the field is built).
        if self.terminal.read(cx).chat().is_some_and(|log| log.asked().is_some()) {
            // words-allow: The dump of the family bar that scripts read (chat): not shown in the window
            return vec!["family bar: put away while the thread asks".to_string()];
        }
        let latest = self.family_latest(cx);
        let mut out = vec![format!("family bar: {}", if self.family.shut || bar.kids.is_empty() { bar.folded_head() } else { bar.head() })];
        // What the family cost, as the head says it at its right end and as the tip of it lists who told what (nothing when there is no sum).
        if let Some(words) = bar.cost.words().filter(|_| !bar.kids.is_empty()) {
            out.push(format!("family bar cost: {words}"));
            if let Some((title, hint)) = bar.cost.tip() {
                out.push(format!("family bar cost tip: {title} | {hint}"));
            }
        }
        out.push(format!("family bar list: {}", if !self.family.shut && (!bar.kids.is_empty() || bar.shown_run().is_some() || !bar.waiting.is_empty()) { "open" } else { "shut" }));
        if let Some(run) = bar.shown_run() {
            out.push(run_line(run));
        }
        if let Some(note) = bar.refused.as_ref().filter(|_| !bar.kids.is_empty()) {
            out.push(format!("family bar row: {}", Event::Refused(note.clone()).words()));
        }
        // A pane's row and the row of a start that is no pane yet are said alike: the name, how it stands, and what more it says.
        let said = |name: &str, standing: &str, more: String| format!("family bar row: {name} | {standing}{more}");
        for kin in &bar.kids {
            let event = bar.event_of(kin, latest.get(&kin.pane).copied());
            let asks = kin.said.as_deref().filter(|_| event == Event::Asking).map(|said| format!(" | asks: {said}")).unwrap_or_default();
            let offers = kin.offers.as_ref().filter(|_| event == Event::Asking).map(|offers| {
                // A set of questions offers no answer, only the door to its Thread.
                if let Some(questions) = offers.questions() {
                    return format!(" | offers: {} ({questions})", tr!(OPEN_QUESTIONS));
                }
                let labels: Vec<&str> = offers.options().iter().map(|choice| choice.label.as_str()).collect();
                format!(" | offers: {}", labels.join(" / "))
            });
            out.push(said(&kin.name, &event.words(), format!("{asks}{}", offers.unwrap_or_default())));
        }
        out.extend(bar.waiting.iter().map(|item| said(&item.name, &item.word, item.says.as_deref().map(|says| format!(" | {says}")).unwrap_or_default())));
        out
    }

    /// The bar over the field: the panes that this chat started, when it started any (or a start was refused).
    pub(super) fn family_bar(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let bar = self.family.source.as_ref().map(|source| source(cx)).unwrap_or_default();
        let latest = self.family_latest(cx);
        let shown: Vec<u32> = bar.kids.iter().map(|kin| kin.pane).collect();
        for gone in self.family.shown.iter().filter(|pane| !shown.contains(pane)) {
            names(*gone).iter().for_each(|name| forget_named(name));
            forget_named(&choose_names(*gone));
        }
        self.family.shown = shown;
        if bar.is_empty() {
            self.family.fields.clear();
            self.family.asked = None;
            forget_named("chat-family-");
            return None;
        }
        let theme = self.theme;
        // The sum is not there while the family has none to say: a script's `ctl` must not find it where it was.
        if bar.cost.words().is_none() || bar.kids.is_empty() {
            crate::probe::forget_exact("chat-family-cost");
        }
        // A place to answer for each pane that asks and has no offers to press, and none for a pane that does not ask or has some.
        self.family.fields.retain(|pane, _| bar.kids.iter().any(|kin| kin.pane == *pane && kin.look == Look::Waiting && kin.offers.is_none()));
        for kin in bar.kids.iter().filter(|kin| kin.look == Look::Waiting && kin.offers.is_none()) {
            self.family.fields.entry(kin.pane).or_insert_with(|| cx.new(|cx| Field::new(tr!("Answer\u{2026}"), theme, 12.5, window, cx)));
        }
        // The list is there for the panes and for the run that the agent keeps; the buttons of the run's row are drawn again as the run has them now (`Continue` only while it is cut,
        // `Stop` only while it is not over), so the names of the last frame go before it, and a list that is shut draws none.
        forget_named("chat-family-run");
        let open = !self.family.shut && (!bar.kids.is_empty() || bar.shown_run().is_some() || !bar.waiting.is_empty());
        // The rows of the starts that are no pane yet are drawn again as they stand now, so the names of the last frame go before it.
        forget_named("chat-family-waiting");
        if !open {
            for kin in &bar.kids {
                names(kin.pane).iter().for_each(|name| forget_named(name));
                forget_named(&choose_names(kin.pane));
            }
        }
        // A chip that a row no longer has (Stop of a pane that is no longer at work, the place to answer of a pane that no longer asks) is
        // forgotten at once: a script's `ctl` clicks the middle of a control's last drawn box, and that box would be where nothing is.
        for kin in bar.kids.iter().filter(|kin| open && !matches!(kin.look, Look::Working | Look::Waiting)) {
            forget_named(&format!("chat-family-stop-{}", kin.pane));
        }
        for kin in bar.kids.iter().filter(|kin| open && (kin.look != Look::Waiting || kin.offers.is_some())) {
            forget_named(&format!("chat-family-answer-{}", kin.pane));
            forget_named(&format!("chat-family-field-{}", kin.pane));
        }
        // The door of a set of questions is there only while the pane asks one.
        for kin in bar.kids.iter().filter(|kin| open && !(kin.look == Look::Waiting && kin.offers.as_ref().is_some_and(|offers| offers.questions().is_some()))) {
            crate::probe::forget_exact(&names(kin.pane)[7]);
        }
        // The same for the door of a row that has none now, or whose room for the word is gone (the list says how wide it is).
        let door_room = self.family.room.get() == 0.0 || self.family.room.get() - 2.0 * anatomy::PAD >= DOOR_AT;
        for kin in bar.kids.iter().filter(|_| open) {
            let door = bar.door_of(kin.pane).filter(|_| door_room);
            if door != Some(family::Door::Beside) {
                forget_named(&format!("chat-family-beside-{}", kin.pane));
            }
            if door != Some(family::Door::ToTab) {
                forget_named(&format!("chat-family-to-tab-{}", kin.pane));
            }
        }
        // The buttons of the offers are drawn again as the pane has them now, as many as it has: the names of the last frame go before it.
        if open {
            for kin in &bar.kids {
                forget_named(&choose_names(kin.pane));
            }
        }
        let view = cx.entity().downgrade();
        let rows = open.then(|| {
            let answers: Vec<(u32, Entity<Field>, bool)> = self
                .family
                .fields
                .iter()
                .map(|(pane, field)| (*pane, field.clone(), field.read(cx).focus.is_focused(window)))
                .collect();
            let refusal = bar.refused.as_ref().filter(|_| !bar.kids.is_empty()).map(|note| refusal_line(&Event::Refused(note.clone()), theme));
            // The rows come straight under the head, which has its own room under its words, and a row is as high as every row of a list in a
            // card (`anatomy::ROW`), so the list needs the room of the card at its sides and its foot only.
            // A row says its state word and its age beside the name only where the list has the room for them: the list says how wide it is.
            let (seen, again) = (self.family.room.clone(), view.clone());
            let room = match seen.get() {
                wide if wide > 0.0 => wide - 2.0 * anatomy::PAD,
                _ => f32::MAX,
            };
            let measure = agent_row::width_mark(&seen, move |cx| {
                again.update(cx, |_, cx| cx.notify()).ok();
            });
            let run = bar.shown_run().map(|run| run_block(run, room, theme, &view));
            let list = div()
                .id("chat-family-list")
                .relative()
                .w_full()
                .max_h(px(MOST_HEIGHT))
                .overflow_y_scroll()
                .flex()
                .flex_col()
                .gap(px(anatomy::ROW_GAP))
                .px(px(anatomy::PAD))
                .pb(px(anatomy::GAP))
                .child(measure)
                .children(run)
                .children(refusal)
                .children(bar.kids.iter().map(|kin| {
                    let answer = answers.iter().find(|(pane, ..)| *pane == kin.pane).map(|(_, field, focused)| (field.clone(), *focused));
                    let door = bar.door_of(kin.pane).filter(|_| door_room);
                    kin_row(kin, bar.event_of(kin, latest.get(&kin.pane).copied()), answer, door, theme, &view, room)
                }))
                .children(bar.waiting.iter().enumerate().map(|(ix, item)| waiting_row(ix, item, theme, &view, room)));
            named(list, || "chat-family-list".to_string())
        });
        // `Stop all` is for two panes or more that are live, and for a card that has the room for it beside the words of the head. What it asked about is what
        // is live now, or it asks again. The name of the word that is not drawn goes: a script's `ctl` clicks the middle of a control's last drawn box.
        let live: Vec<u32> = bar.kids.iter().filter(|kin| matches!(kin.look, Look::Working | Look::Waiting)).map(|kin| kin.pane).collect();
        if live.len() < 2 || self.family.asked.as_ref().is_some_and(|asked| *asked != live) {
            self.family.asked = None;
        }
        let wide = self.family.room.get();
        let confirming = self.family.asked.is_some();
        let stop_all = (live.len() >= 2 && (wide == 0.0 || wide >= STOP_ALL_AT)).then(|| stop_all_button(confirming, live, theme, &view));
        match (&stop_all, confirming) {
            (None, _) => {
                crate::probe::forget_exact("chat-family-stop-all");
                crate::probe::forget_exact("chat-family-stop-confirm");
            }
            (Some(_), true) => crate::probe::forget_exact("chat-family-stop-all"),
            (Some(_), false) => crate::probe::forget_exact("chat-family-stop-confirm"),
        }
        // `Review` once every helper has ended and `Close done` for two that are done: each is drawn only where the head has room for its word, and the name of
        // one that is not drawn goes (a script's `ctl` clicks the middle of the last drawn box).
        let done = bar.done_panes();
        let review = (bar.over_words().is_some() && (wide == 0.0 || wide >= REVIEW_AT)).then(|| review_button(theme, &view));
        let close_done = (done.len() >= 2 && (wide == 0.0 || wide >= CLOSE_DONE_AT)).then(|| close_done_button(done, theme, &view));
        if review.is_none() {
            crate::probe::forget_exact("chat-family-review");
        }
        if close_done.is_none() {
            crate::probe::forget_exact("chat-family-close-done");
        }
        let head = head_of(&bar, open, theme, &view, stop_all.into_iter().chain(review).chain(close_done).collect());
        // What the card holds, with no frame of its own: the tray of the pill `Agents N` carries the ground of the field, the corner of a panel and its ring (`ChatView::chrome`).
        // The head and the list are of one tone and no line stands between them: the head's own room says where one ends.
        Some(named(div(), || "chat-family-card".to_string()).w_full().min_w_0().flex().flex_col().overflow_hidden().child(head).children(rows).into_any_element())
    }
}

/// The head: how many panes the chat started and how they stand, and the chevron that folds the list under it or opens it again. It has no sign before its words: the card
/// is the open state of the tab `Agents N` and the tab stands aside while the card is up (`ChatView::foot`), so the head is the card's name, and a press on it shuts the card, as the
/// head of the roster does. A helper is no git branch. With no pane started and a start refused, it is the refusal.
fn head_of(bar: &Bar, open: bool, theme: Theme, view: &WeakEntity<ChatView>, buttons: Vec<AnyElement>) -> AnyElement {
    let shut = view.clone();
    let dim = dim(theme);
    // With no pane started the head is the refusal, or, where a run stands and nothing was refused, the run; it has no list to shut only where it is the refusal alone.
    let refused_only = bar.kids.is_empty() && bar.shown_run().is_none() && bar.waiting.is_empty();
    let refusal_head = bar.kids.is_empty() && bar.refused.is_some();
    let failed = bar.kids.iter().any(|kin| kin.look == Look::Error);
    // The words of the head say that someone waits: they take the colour of words (`warn`), as the words of the rows under them do, and not `waiting`, the colour of
    // a dot, which `legible` turned into plain text in a Light look, so that the one line that calls the person was the quietest of the card.
    let ink = if refusal_head || (failed && bar.asking() == 0) {
        legible(theme.danger, theme)
    } else if bar.asking() > 0 {
        theme.warn
    } else {
        theme.text
    };
    // The head of a card: the card's padding at its sides and `GAP` over and under its line, which is the size of the name of a card (14,
    // medium; it was 11).
    let head = controls::fade_fill(
        div()
            .id("chat-family-pill")
            .w_full()
            .flex()
            .items_center()
            // The corners of the card at its top, so that the head's ground under the pointer does not reach out of them.
            .shaped_top(Form::Card)
            .gap(px(anatomy::GAP))
            .px(px(anatomy::PAD))
            .py(px(anatomy::GAP))
            .when_some(bar.refused.as_ref().filter(|_| refusal_head).and_then(|note| Some((note.clone(), family::refusal_hint(note)?))), |this, (note, means)| {
                this.tooltip(widgets::tip_with(note, means, theme))
            })
            .cursor_pointer(),
        theme.pill_hover,
    )
    .on_click(move |_: &ClickEvent, _, cx| {
            shut.update(cx, |this, cx| {
                this.foot_close(cx);
            })
            .ok();
        })
        .child(named(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(anatomy::HEAD))
                .line_height(px(anatomy::HEAD_LINE))
                .font_weight(crate::theme::medium())
                .text_color(ink)
                .child(SharedString::from(if open { bar.head() } else { bar.folded_head() })),
            || "chat-family-words".to_string(),
        ))
        .child(div().flex_1())
        .children(buttons)
        .children(bar.cost.words().filter(|_| !refused_only).map(|words| cost_chip(&bar.cost, words, dim, theme)))
        .when(!refused_only, |this| this.child(fold_of(open, theme, view)));
    named(head, || "chat-family-pill".to_string()).into_any_element()
}

/// The chevron at the head's right end: it folds the list to the head alone and opens it again. A press on it is not one on the head, which shuts the card; its box is 20 points
/// across (the glyph is 12) and takes no more room than the glyph did.
fn fold_of(open: bool, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let fold = view.clone();
    let chevron = div()
        .id("chat-family-fold")
        .flex_none()
        .p(px(4.0))
        .m(px(-4.0))
        .shaped(Form::Chip)
        .cursor_pointer()
        .child(glyph(if open { assets::CHEVRON_DOWN } else { assets::CHEVRON_UP }, 12.0, theme.text_faint))
        .on_click(move |_: &ClickEvent, _, cx| {
            cx.stop_propagation();
            fold.update(cx, |this, cx| this.toggle_family(cx)).ok();
        });
    named(chevron, || "chat-family-fold".to_string()).into_any_element()
}

/// The list's width, in points, from which the head has room for `Stop all` beside the words that say how many panes were started and how they stand: in
/// a narrower pane the head keeps its words, and each row has its own Stop.
const STOP_ALL_AT: f32 = 300.0;

/// The width of the list, in points, from which the head has room for `Review` as well as its words, and the one from which it has room for `Close done` too
/// (two words of a button each, and the head's words cut short for them): a narrower card has each row's own buttons, and the Board.
const REVIEW_AT: f32 = STOP_ALL_AT;
const CLOSE_DONE_AT: f32 = 380.0;

/// `Close done` in the head of the card, for two helpers or more that are done: one press closes all of them, by the door of each one's own close, and the Board
/// keeps each with Bring back (so it asks nothing: what it does can be taken back). A quiet word of the head's ink, as `Stop all` is one of the colour of what it
/// does; pointed at, it says how many and that they are kept. A press on it is not a press on the head, which would shut the list.
fn close_done_button(done: Vec<u32>, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let press = view.clone();
    let tip = tr_n!(done.len(), "Close {n} done. It stays on the Board, with Bring back.", "Close {n} done. They stay on the Board, with Bring back.");
    let word = widgets::button("chat-family-close-done", tr!("Close done"), widgets::Kind::Quiet, theme)
        .px(px(anatomy::GAP))
        .text_size(px(anatomy::SUB))
        .text_color(dim(theme))
        .tab_stop(false)
        .my(px(-(anatomy::ROW - anatomy::HEAD_LINE) / 2.0))
        .tooltip(tip)
        .on_click(move |_: &ClickEvent, _, cx| {
            cx.stop_propagation();
            press.update(cx, |_, cx| cx.emit(ChatEvent::FamilyCloseDone(done.clone()))).ok();
        });
    named(word, || "chat-family-close-done".to_string()).into_any_element()
}

/// `Review` in the head of the card once every helper has ended (`Bar::over_words`): the Board opens over the window with the family's own card in front, where each
/// helper's work can be looked at and shipped (nothing new is drawn: it is the door the bar's button of the window has). Same recipe as the other words of the head.
fn review_button(theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let press = view.clone();
    let word = widgets::button("chat-family-review", tr!("Review"), widgets::Kind::Quiet, theme)
        .px(px(anatomy::GAP))
        .text_size(px(anatomy::SUB))
        .text_color(theme.text)
        .tab_stop(false)
        .my(px(-(anatomy::ROW - anatomy::HEAD_LINE) / 2.0))
        .tooltip(tr!("Review the work. Opens the Board with these workers in front."))
        .on_click(move |_: &ClickEvent, _, cx| {
            cx.stop_propagation();
            press.update(cx, |_, cx| cx.emit(ChatEvent::FamilyReview)).ok();
        });
    named(word, || "chat-family-review".to_string()).into_any_element()
}

/// `Stop all` in the head of the card, and `Confirm` in its place after the first press (Cursor's tray says it so): one word for all the panes that are live. It is a word
/// of a row's height, as every word of the card is, and the head is no taller for it: the room of the head over and under its line is what the word's press area is made of.
/// It is quiet, the ink of the cost beside it (`dim`), and takes the ink of what it does (`danger`) only while the pointer is on it, with the ground of a sunken thing under
/// it, as the pictures of the rows below do (`agent_row::action_button`). A press on it is not a press on the head, which would shut the list.
fn stop_all_button(confirming: bool, live: Vec<u32>, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let press = view.clone();
    let (label, name) = if confirming { (tr!("Confirm"), "chat-family-stop-confirm") } else { (tr!("Stop all"), "chat-family-stop-all") };
    let (rest, harm) = (dim(theme), legible(theme.danger, theme));
    agent_row::note_inks(name, rest, Some(harm));
    let group = SharedString::from(format!("{name}-pointed"));
    let word = div()
        .id(name)
        .group(group.clone())
        .min_h(px(anatomy::ROW))
        .px(px(anatomy::GAP))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .lit(&theme, Lit::Chip)
        .tab_stop(false)
        .my(px(-(anatomy::ROW - anatomy::HEAD_LINE) / 2.0))
        .child(
            div()
                .whitespace_nowrap()
                .text_size(px(anatomy::SUB))
                .font_weight(crate::theme::medium())
                .text_color(rest)
                .group_hover(group, move |style| style.text_color(harm))
                .child(label),
        )
        .on_click(move |_: &ClickEvent, _, cx| {
            cx.stop_propagation();
            press.update(cx, |this, cx| this.stop_all_press(live.clone(), cx)).ok();
        });
    named(word, move || name.to_string()).into_any_element()
}

/// What the family cost, at the right end of the head before the chevron: `$1.20`, or `at least $0.54` when an agent of it does not tell. Quiet
/// words (`dim`, the legible grey: the theme's faint text is for marks) that keep their place whole where the words of the head are cut
/// (`flex_none`), and say whom they are of, in the order they started, when pointed at.
fn cost_chip(cost: &family::Cost, words: String, ink: gpui_kit::Hsla, theme: Theme) -> AnyElement {
    agent_row::note_inks("chat-family-cost", ink, None);
    let chip = div().id("chat-family-cost").flex_none().text_size(px(anatomy::SUB)).line_height(px(anatomy::SUB_LINE)).text_color(ink).child(SharedString::from(words));
    let chip = match cost.tip() {
        Some((title, hint)) => chip.tooltip(widgets::tip_with(title, hint, theme)),
        None => chip,
    };
    named(chip, || "chat-family-cost".to_string()).into_any_element()
}

/// The row of a start that was refused, over the others, in the colour of what went wrong; pointed at, it says what the note means.
fn refusal_line(refusal: &Event, theme: Theme) -> AnyElement {
    let words = refusal.words();
    div()
        .id("chat-family-refused")
        .w_full()
        .min_w_0()
        .truncate()
        .text_size(px(anatomy::SUB))
        .line_height(px(anatomy::SUB_LINE))
        .text_color(legible(theme.danger, theme))
        .when_some(family::refusal_hint(&words), |this, means| this.tooltip(widgets::tip_with(words.clone(), means, theme)))
        .child(SharedString::from(words))
        .into_any_element()
}

/// What the word `Continue` takes of the room at the end of the run's row, for the words of the row to be fitted to what is left: about three buttons of a row.
const CONTINUE_ROOM: f32 = 3.0 * agent_row::BUTTON;

/// The line of the dump that a script reads for the run (English on purpose, as the lines of the dump beside it): its number, its name, how it stands, its phases each with how it
/// stands, and how many helpers it started.
fn run_line(run: &WorkflowRun) -> String {
    let phases: Vec<String> = run.phases.iter().map(|phase| format!("{} {}", phase.title, phase.step.word())).collect();
    format!("family bar run: {} | {} | {} | phases: {} | helpers: {}", run.id, run.title, run.state.word(), phases.join(", "), run.calls.len())
}

/// The run that the agent of this Thread keeps (`cursio workflow`), the first thing in the list: a row like a helper's in all but its mark (a list of steps, for it is a record
/// of work and no agent), with the run's name, how it stands in a word after its dot, the phase it is at and how many helpers it started under the name, and the buttons that fit:
/// `Continue` where a restart cut it, `Stop` while it is not over. Under the row the phases stand in a line, each with the dot of how it stands. Cursio runs nothing of a run: `Stop`
/// says in the record that the person stopped it, and the helpers it started go on until each is stopped by its own row.
fn run_block(run: &WorkflowRun, room: f32, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let id = run.id;
    let look = family::run_look(run.state);
    let (go, stop) = (view.clone(), view.clone());
    let go_on = (run.state == RunState::Interrupted).then(|| {
        word_button("chat-family-run-continue", id as u32, tr!("Continue"), theme.text, theme, move |_, cx| {
            go.update(cx, |this, cx| this.workflow_continue(id, cx)).ok();
        })
    });
    let stop = run.state.is_open().then(|| {
        named(
            agent_row::action_button(("chat-family-run-stop", id as usize), crate::controls::stop_mark, tr!("Stop"), Some(legible(theme.danger, theme)), theme).on_click(
                move |_: &ClickEvent, _, cx| {
                    stop.update(cx, |_, cx| cx.emit(ChatEvent::WorkflowStop(id))).ok();
                },
            ),
            move || format!("chat-family-run-stop-{id}"),
        )
        .into_any_element()
    });
    let mut row = agent_row::Row::standing(run.title.clone(), look, false);
    row.word = Some(family::run_state_words(run.state));
    row.says = family::run_says(run);
    // What the dot and the word say is how the run stands in full, as a helper's row has it: one that is done is `done`, in the ink that reads as text.
    row.status = Status::of(look, look == Look::Done);
    row.dot = true;
    let buttons = agent_row::BUTTON * usize::from(stop.is_some()) as f32 + if go_on.is_some() { CONTINUE_ROOM } else { 0.0 };
    let words_room = room - agent_row::MARK - 2.0 * anatomy::GAP - buttons - agent_row::DOT_ROOM;
    let mark = div().w(px(agent_row::MARK)).flex_none().flex().items_center().justify_center().child(glyph(assets::LIST_ORDERED, controls::ICON, dim(theme)));
    let line = agent_row::draw(
        &row,
        words_room,
        theme,
        agent_row::Parts {
            mark: mark.into_any_element(),
            tail: None,
            actions: go_on.into_iter().chain(stop).collect(),
            names: agent_row::Names { word: Some(format!("chat-family-run-word-{id}")), age: None, says: Some(format!("chat-family-run-says-{id}")), place: None },
        },
    )
    .id(("chat-family-run-line", id as usize))
    .w_full();
    let phases = (!run.phases.is_empty()).then(|| phase_strip(run, theme));
    named(div().w_full().flex().flex_col().gap(px(anatomy::ROW_GAP)).child(line).children(phases), move || format!("chat-family-run-{id}")).into_any_element()
}

/// The phases of a run in one line, each with the dot of how it stands and its name: what is done in the quiet ink with the dot of done, the phase at work (or the one that a restart
/// cut) in the plain ink with the dot of how the run stands, and what is to come quiet with the faint dot. Under the name of the run, past the mark of its row, and it wraps where
/// the card is narrow.
fn phase_strip(run: &WorkflowRun, theme: Theme) -> AnyElement {
    let (quiet, at_work) = (dim(theme), crate::rail_ui::tone(family::run_look(run.state), &theme));
    let steps = run.phases.iter().map(|phase| {
        let (dot, ink, weight) = match phase.step {
            Step::Done => (crate::rail_ui::tone(Look::Done, &theme), quiet, FontWeight::NORMAL),
            Step::Running => (at_work, theme.text, crate::theme::medium()),
            Step::Waiting => (theme.text_faint, quiet, FontWeight::NORMAL),
        };
        div()
            .flex()
            .items_center()
            .gap(px(agent_row::DOT_ROOM - agent_row::STATE_DOT))
            .child(widgets::dot(dot, agent_row::STATE_DOT))
            .child(div().text_size(px(anatomy::SUB)).line_height(px(anatomy::SUB_LINE)).font_weight(weight).text_color(ink).child(SharedString::from(phase.title.clone())))
    });
    let id = run.id;
    named(
        div().w_full().min_w_0().pl(px(agent_row::MARK + anatomy::GAP)).flex().flex_wrap().items_center().gap_x(px(anatomy::GAP)).gap_y(px(anatomy::ROW_GAP)).children(steps),
        move || format!("chat-family-run-phases-{id}"),
    )
    .into_any_element()
}

/// A word with no box: Send, in the one recipe that a card has for what is quiet, which is the library's ghost button
/// (`widgets::Kind::Quiet`: nothing round it until it is pointed at, 28 points high so that it is pressed without aim) in the ink of what it
/// means. The Board's foot has the same words in the same recipe. Here the room at its sides is `GAP` and not the button's 14, and it is no stop of the Tab key, as the
/// boxed words were not. (Open and Stop of a row are no words: they are the pictures of `agent_row::action_button`.)
pub(super) fn word_button(
    what: &'static str,
    pane: u32,
    label: &'static str,
    ink: gpui_kit::Hsla,
    theme: Theme,
    on: impl Fn(&mut Window, &mut App) + 'static,
) -> AnyElement {
    let word = widgets::button((what, pane as usize), label, widgets::Kind::Quiet, theme)
        .px(px(anatomy::GAP))
        .text_size(px(anatomy::SUB))
        .text_color(ink)
        .tab_stop(false)
        .on_click(move |_: &ClickEvent, window, cx| on(window, cx));
    named(word, move || format!("{what}-{pane}")).into_any_element()
}

/// The list's width, in points, from which a row has room for the word of its door (`Beside`, `To tab`) beside its name and its buttons: in a narrower card the door is
/// a line of the family's menu and of the tab's menu.
const DOOR_AT: f32 = 340.0;
/// What the word of a door takes in a row: its letters at the size of the sub line and the room at its sides.
const DOOR_WIDTH: f32 = 56.0;

/// The word of a row's door, before its Open: `Beside` brings the helper into this Thread's tab, `To tab` takes it out into a tab of its own. It is a word of the head's recipe (`word_button`), quiet,
/// and what it does is its tip's.
fn door_button(door: family::Door, pane: u32, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let press = view.clone();
    let what = match door {
        family::Door::Beside => "chat-family-beside",
        family::Door::ToTab => "chat-family-to-tab",
    };
    let word = widgets::button((what, pane as usize), door.word(), widgets::Kind::Quiet, theme)
        .px(px(anatomy::GAP))
        .text_size(px(anatomy::SUB))
        .text_color(dim(theme))
        .tab_stop(false)
        .tooltip(door.tip())
        .on_click(move |_: &ClickEvent, _, cx| {
            cx.stop_propagation();
            let event = match door {
                family::Door::Beside => ChatEvent::FamilyBeside(pane),
                family::Door::ToTab => ChatEvent::FamilyToTab(pane),
            };
            press.update(cx, |_, cx| cx.emit(event)).ok();
        });
    named(word, move || format!("{what}-{pane}")).into_any_element()
}

/// The row of a start that is no pane yet (`family::Waiting`): its name, how it stands in a word (`Waiting` for a Computer that fits, `Starting` while a start is being made, `Not sure` where
/// a start may have been made and cannot be told) and, quiet under the name, which Computer it waits for and why, or where it is being started; and `Stop` at the end, which takes it back
/// (`ChatEvent::DispatchCancel`). It is the one row of an agent's panel as a pane's row is, with no `Open`: there is no pane to go to yet. `ix` numbers the rows for their names.
fn waiting_row(ix: usize, item: &family::Waiting, theme: Theme, view: &WeakEntity<ChatView>, room: f32) -> AnyElement {
    let id = item.id.clone();
    let stop = view.clone();
    let stop = named(
        agent_row::action_button(("chat-family-waiting-stop", ix), crate::controls::stop_mark, tr!("Stop"), Some(legible(theme.danger, theme)), theme).on_click(move |_: &ClickEvent, _, cx| {
            stop.update(cx, |_, cx| cx.emit(ChatEvent::DispatchCancel(id.clone()))).ok();
        }),
        move || format!("chat-family-waiting-stop-{ix}"),
    )
    .into_any_element();
    let mut row = agent_row::Row::standing(item.name.clone(), Look::Idle, false);
    row.word = Some(item.word.clone());
    row.says = item.says.clone();
    row.dot = true;
    // The room the words have: the row less its mark, the gaps, the dot before the word and its one button; where there is none the word gives way to the name, as in a pane's row.
    let words_room = room - agent_row::MARK - 2.0 * anatomy::GAP - agent_row::BUTTON - agent_row::DOT_ROOM;
    let word_shown = agent_row::lines(&row, words_room).word.is_some();
    let tone = crate::rail_ui::tone(Look::Idle, &theme);
    let mark = div()
        .w(px(agent_row::MARK))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .when(!word_shown, |this| this.child(widgets::dot(tone, 6.0)))
        .into_any_element();
    let buttons = div().flex().flex_none().items_center().child(stop).into_any_element();
    let line = agent_row::draw(
        &row,
        words_room,
        theme,
        agent_row::Parts {
            mark,
            tail: None,
            actions: vec![buttons],
            names: agent_row::Names {
                word: Some(format!("chat-family-waiting-word-{ix}")),
                age: None,
                says: Some(format!("chat-family-waiting-says-{ix}")),
                place: None,
            },
        },
    )
    .id(("chat-family-waiting-line", ix))
    .w_full();
    named(div().w_full().flex().flex_col().child(line), move || format!("chat-family-waiting-{ix}")).into_any_element()
}

/// The row of a pane, the one row of an agent's panel (`agent_row`): its tile (the dot where the window knows no tile), its name, how it stands
/// in a word and, from a minute, for how long, what it does under its name, and Open and Stop at the end; under it, quiet, what it runs on, and for
/// a pane that asks the question and the place to answer it (`answer` is the field, and whether the keyboard is in it). What the pane said when
/// it finished or why it failed is the whole of its words when the row is rested on, for a row that cuts them short. `room` is how wide the row is.
fn kin_row(kin: &Kin, event: Event, answer: Option<(Entity<Field>, bool)>, door: Option<family::Door>, theme: Theme, view: &WeakEntity<ChatView>, room: f32) -> AnyElement {
    let pane = kin.pane;
    let tone = crate::rail_ui::tone(event.look(), &theme);
    let asking = event == Event::Asking;
    let live = matches!(kin.look, Look::Working | Look::Waiting);
    let hover = family::row_tip(&event, kin.said.as_deref());
    let (go, stop) = (view.clone(), view.clone());
    // Open and Stop are the one look of a row's buttons (`agent_row::action_button`): two pictures, quiet at rest, with the ground of a sunken thing under the one that
    // the pointer is on, and Stop takes the ink of what it does (`danger`) only then. A press does what the word says at once, and Stop asks nothing more.
    let open = named(
        agent_row::action_button(("chat-family-open", pane as usize), agent_row::open_mark, tr!("Open"), None, theme).on_click(move |_: &ClickEvent, _, cx| {
            go.update(cx, |_, cx| cx.emit(ChatEvent::FamilyOpen(pane))).ok();
        }),
        move || format!("chat-family-open-{pane}"),
    )
    .into_any_element();
    let stop = live.then(|| {
        named(
            agent_row::action_button(("chat-family-stop", pane as usize), crate::controls::stop_mark, tr!("Stop"), Some(legible(theme.danger, theme)), theme).on_click(
                move |_: &ClickEvent, _, cx| {
                    stop.update(cx, |_, cx| cx.emit(ChatEvent::FamilyStop(pane))).ok();
                },
            ),
            move || format!("chat-family-stop-{pane}"),
        )
        .into_any_element()
    });
    // The words of the row, and the room they have: the row less its mark, the gaps, the dot before its word and its buttons. The state word and the age give way
    // to the name where there is none, and then the tile says how the pane stands in its own colour.
    let (word, says) = event.row_words(kin.said.as_deref());
    let mut row = agent_row::Row::standing(kin.name.clone(), event.look(), false);
    row.word = Some(word);
    // How long it has been quiet is what the word says; a second span beside it would be two numbers for one wait.
    row.held = kin.held.filter(|_| !matches!(event, Event::Quiet(..)));
    row.says = says;
    // What the mark says where the word gives way is what it always said. What the dot and the word say is how the helper stands in full: one that is done is `done`,
    // in the ink that reads as text, and not a plain word.
    let for_the_mark = row.status;
    row.status = Status::of(event.look(), event.look() == Look::Done);
    row.dot = true;
    let door_button = door.map(|door| door_button(door, pane, theme, view));
    // Where a row has a door, Stop keeps its room when the helper is not at work, so that the doors and the Opens of the rows stand in columns.
    let stop_room = door_button.is_some() && stop.is_none();
    let words_room = room
        - agent_row::MARK
        - 2.0 * anatomy::GAP
        - agent_row::BUTTON * (1 + usize::from(stop.is_some() || stop_room)) as f32
        - agent_row::DOT_ROOM
        - if door_button.is_some() { DOOR_WIDTH } else { 0.0 };
    let word_shown = agent_row::lines(&row, words_room).word.is_some();
    let status = (!word_shown).then_some(for_the_mark).flatten();
    let mark = match &kin.mark {
        Some((tint, face)) => named(
            crate::mark::tile(agent_row::MARK, *tint, face.clone(), status, theme, ("chat-family-mark", pane as usize)),
            move || format!("chat-family-mark-{pane}"),
        )
        .into_any_element(),
        // No tile: the dot that stood here tells how it stands where the row has no room for the word, and the dot before the word does where it has.
        None => div()
            .w(px(agent_row::MARK))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .when(!word_shown, |this| this.child(widgets::dot(tone, 6.0)))
            .into_any_element(),
    };
    // The two pictures stand against each other: each is its own 24 points, the picture in the middle of it.
    let buttons = div().flex().flex_none().items_center().children(door_button).child(open).children(stop).children(stop_room.then(|| div().w(px(agent_row::BUTTON)).flex_none())).into_any_element();
    let line = agent_row::draw(
        &row,
        words_room,
        theme,
        agent_row::Parts {
            mark,
            tail: None,
            actions: vec![buttons],
            names: agent_row::Names {
                word: Some(format!("chat-family-word-{pane}")),
                age: Some(format!("chat-family-age-{pane}")),
                says: Some(format!("chat-family-says-{pane}")),
                place: None,
            },
        },
    )
    .id(("chat-family-line", pane as usize))
    .w_full()
    .when_some(hover, |line, (title, said)| match said {
        Some(said) => line.tooltip(widgets::tip_with(title, said, theme)),
        None => line.tooltip(widgets::tip_of(title, None, theme)),
    });
    // What it runs on, in the agent's own words, quiet under its name: the mark's room and the gap of the row before it, so that it stands under the name.
    let how = kin.how.as_deref().map(|how| {
        div().w_full().min_w_0().pl(px(agent_row::MARK + anatomy::GAP)).child(named(
            div()
                .w_full()
                .min_w_0()
                .truncate()
                .text_size(px(anatomy::SUB))
                .line_height(px(anatomy::SUB_LINE))
                .text_color(theme.text_faint)
                .child(SharedString::from(how.to_string())),
            move || format!("chat-family-how-{pane}"),
        ))
    });
    let under = asking.then(|| ask_under(kin, answer, theme, view));
    // A row that asks is one group with its question and its field, and the row after it stands a gap of its own further off than the parts of the group stand from each other:
    // with the same few points under the field as between its parts, the next row was taken for a line of the answer.
    named(div().w_full().flex().flex_col().gap(px(anatomy::ROW_GAP)).when(asking, |row| row.pb(px(anatomy::GAP))).child(line).children(how).children(under), move || names(pane)[0].clone())
        .into_any_element()
}

/// What stands under the row of a pane that asks: its question, and what the person does about it. An ask that offers things to press has
/// them as buttons (`offer_buttons`) and no well: the answer is one of them. An ask that has none needs words, and has the well to write
/// them in with the button that sends them. Enter sends them as well, and Escape gives the keyboard back to the field of the chat.
fn ask_under(kin: &Kin, answer: Option<(Entity<Field>, bool)>, theme: Theme, view: &WeakEntity<ChatView>) -> AnyElement {
    let pane = kin.pane;
    let question = kin.said.as_deref().map(str::trim).filter(|said| !said.is_empty()).map(|said| {
        // The question is the agent's own words: it is cut at its lines before it is laid out (`line_clamp` does not count the lines that a `\n` ends, so a
        // question that is a list of forty lines was forty lines in a row of the bar), and its box is as high as those lines and no higher.
        let (said, _) = crate::graphemes::clamp_lines(said, QUESTION_LINES);
        named(
            div()
                .w_full()
                .min_w_0()
                .max_h(px(QUESTION_LINES as f32 * anatomy::SUB_LINE))
                .line_clamp(QUESTION_LINES)
                .text_size(px(anatomy::SUB))
                .line_height(px(anatomy::SUB_LINE))
                .text_color(theme.text)
                .child(SharedString::from(said.to_string())),
            move || format!("chat-family-question-{pane}"),
        )
    });
    let place = kin.offers.as_ref().map(|offers| offer_buttons(pane, offers, theme, view)).or_else(|| answer.map(|(field, focused)| {
        let (send, keyed, shut) = (view.clone(), view.clone(), view.clone());
        let state = if focused { FieldState::Focused } else { FieldState::Rest };
        let well = div()
            .flex_1()
            .min_w_0()
            .on_key_down(move |event: &KeyDownEvent, window, cx| match event.keystroke.key.as_str() {
                "enter" => {
                    cx.stop_propagation();
                    keyed.update(cx, |this, cx| this.family_answer(pane, window, cx)).ok();
                }
                "escape" => {
                    cx.stop_propagation();
                    shut.update(cx, |this, cx| window.focus(&this.focus, cx)).ok();
                }
                _ => {}
            })
            .child(controls::field_well(&theme, state).child(div().flex_1().min_w_0().child(field)));
        let well = named(well, move || names(pane)[4].clone());
        // accent: press — the Send word button of the bar of the panes a thread started
        let button = word_button("chat-family-answer", pane, tr!("Send"), legible(theme.accent, theme), theme, move |window, cx| {
            send.update(cx, |this, cx| this.family_answer(pane, window, cx)).ok();
        });
        div().w_full().flex().items_center().gap(px(anatomy::GAP)).child(well).child(button)
    }));
    // In line with the name, past the mark of the row.
    div().w_full().flex().flex_col().gap(px(anatomy::ROW_GAP)).pl(px(agent_row::MARK + anatomy::GAP)).children(question).children(place).into_any_element()
}

/// The offers of the ask of a pane as buttons, the Board's way (`ask_buttons`): in the agent's order, the first that does not refuse filled
/// and the others a quiet tone, each cut to the letters the Board's card gives it (`family::OFFER_LETTERS`) and no wider than the row. They
/// stand side by side and wrap where the pane is narrow, or one under the other where the Board's card would put them so
/// (`Offers::in_column`). A press says which offer it was (`ChatEvent::FamilyChoose`); the window presses it as it presses the card's. They
/// are no stops of the Tab key, as the words of the row are not: Tab belongs to the pane.
fn offer_buttons(pane: u32, offers: &Offers, theme: Theme, view: &WeakEntity<ChatView>) -> Div {
    if offers.questions().is_some() {
        return questions_door(pane, theme, view);
    }
    let primary = offers.primary();
    let column = offers.in_column();
    let buttons = offers.options().iter().enumerate().filter_map(|(at, choice)| {
        let press = offers.press(at)?;
        let kind = if Some(at) == primary { widgets::Kind::Primary } else { widgets::Kind::Secondary };
        let label = SharedString::from(widgets::tip_words(&choice.label, family::OFFER_LETTERS));
        let chosen = view.clone();
        let button = widgets::button(SharedString::from(format!("chat-family-choose-{pane}-{at}")), label, kind, theme)
            .max_w_full()
            .tab_stop(false)
            .on_click(move |_: &ClickEvent, _, cx| {
                let press = press.clone();
                chosen.update(cx, |_, cx| cx.emit(ChatEvent::FamilyChoose(pane, press))).ok();
            });
        Some(named(button, move || format!("chat-family-choose-{pane}-{at}")).into_any_element())
    });
    div()
        .w_full()
        .min_w_0()
        .flex()
        .gap(px(design::SM))
        .when(column, |this| this.flex_col().items_start())
        .when(!column, |this| this.flex_row().flex_wrap())
        .children(buttons)
}

/// What a set of questions has in the place of buttons of answers: no press answers the set, which the Thread's card pages through and sends together, and a button for an
/// answer of its first question would look like the answer and only open the Thread. The one door is quiet, says what it does, and opens the Thread as the Open of the row does
/// (`ChatEvent::FamilyOpen`): nothing is sent, and nothing that was begun in the Thread's card or in this Thread's field is touched. It is no stop of the Tab key.
fn questions_door(pane: u32, theme: Theme, view: &WeakEntity<ChatView>) -> Div {
    let open = view.clone();
    let name = names(pane)[7].clone();
    let door = widgets::button(SharedString::from(name.clone()), tr!(OPEN_QUESTIONS), widgets::Kind::Secondary, theme)
        .max_w_full()
        .tab_stop(false)
        .tooltip(tr!(OPEN_QUESTIONS_TIP))
        .on_click(move |_: &ClickEvent, _, cx| {
            open.update(cx, |_, cx| cx.emit(ChatEvent::FamilyOpen(pane))).ok();
        });
    div().w_full().min_w_0().flex().flex_row().child(named(door, move || name.clone()).into_any_element())
}
