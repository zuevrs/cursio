//! What another agent would receive, shown before the switch to it is made. A press on a row of the list of agents with Shift held (`agent_list`) does not switch: the window makes
//! what the switch would send (`handoff::payload::prepare`, the very function that the switch itself asks) and this card shows it over the field, one row for each part of it: what is whole,
//! what is cut and by how much, which part is the names of files and which is the contents themselves, what could not be read and what the person left out. A part can be pinned (it is
//! made whole and never cut) or left out; the window makes the payload again from what is chosen, here and now, and a pin that does not fit blocks the switch and says so.
//!
//! The card writes nothing and asks no model. `Switch to ...` tells the window which payload the person saw (its fingerprint); the window makes the payload again at the moment of the
//! switch and goes on only if it is the same one, and otherwise shows the card again with what changed (`Workspace::handoff_preview_ask`). Escape puts the card away with nothing
//! changed, and what is in the field is never touched.

use super::foot_card::{FootCard, Sign, Way};
use super::handoff_request::Request;
use super::thread_card::{self, Row, Seat};
use super::*;
use crate::controls;
use crate::handoff::payload::{self, Blocked, Choices, Gives, Part, Payload, Route, Standing, Unit};
use crate::handoff::recall::{self, Kind, Link};
use gpui_kit::RenderOnce;
use std::collections::BTreeSet;

/// How wide the excerpt of a part may be in its row before it is cut with an ellipsis.
const EXCERPT_MOST: f32 = 240.0;

/// How many lines of what a part carries are shown under its row where the row is open.
const OPEN_LINES: usize = 3;

/// The agent that a card is for, and how the switch to it was asked for, so that it can be asked again as it was.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Switch {
    /// The agent's name, as the list of agents says it.
    pub to: String,
    /// Its id in the catalogue.
    pub id: String,
    /// The model of the row where there was one, and whether the row was one of another agent's tab of the first menu.
    pub model: Option<String>,
    pub from_tabs: bool,
}

impl Switch {
    /// The switch that a row of the list asked for: the window fills in the name from its catalogue.
    pub fn asked(id: &str) -> Self {
        Self { to: String::new(), id: id.to_string(), model: None, from_tabs: false }
    }
}

/// What a press on the card, or on the agent's row with Shift held, asks of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PreviewAsk {
    /// Shift was held on the agent's row: make what it would receive and show it. Nothing is switched.
    Open,
    /// What the person chose changed (a pin, a part left out), or the Thread changed under the card: make it again.
    Again,
    /// `Switch to ...` on the payload with this fingerprint: switch, with exactly that and nothing else.
    Go(u64),
}

/// What the person approved by pressing `Switch to ...`: the switch, which payload they saw and what they had chosen. The window holds the switch it makes against it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Approved {
    pub switch: Switch,
    pub fingerprint: u64,
    pub choices: Choices,
}

/// What the card holds.
#[derive(Clone)]
enum What {
    Brief(Box<Payload>),
    /// Nothing was asked in the Thread that a brief could carry.
    Nothing,
}

/// The card that stands over the field: for which switch, with what, and which of its parts are open.
pub(super) struct Preview {
    switch: Switch,
    what: What,
    open: BTreeSet<Part>,
    /// The records that are open under their rows, by the name that their keeper gives them (`handoff::recall`).
    open_records: BTreeSet<String>,
    /// Why the card says other things than it did when `Switch to ...` was pressed: something changed in between.
    notice: Option<SharedString>,
    /// What the card says of itself once the window has made it again, where the Thread changed under it: the notice of the card that comes next.
    hold: Option<SharedString>,
    /// How many rows the Thread had when the card was made: a Thread that has more or fewer now has changed under the card.
    rows_at: usize,
}

/// The words of how a part stands, and whether they are the warning's.
fn standing_words(row: &payload::Row) -> (String, bool) {
    match row.standing {
        Standing::Whole => match row.gives {
            Gives::Names => (tr!("names only").to_string(), false),
            Gives::Contents => (tr!("contents, in full").to_string(), false),
            Gives::Words => (tr!("in full").to_string(), false),
        },
        Standing::Cut { kept, of, unit } => {
            let words = match unit {
                Unit::Letters => tr_f!("cut: {kept} of {of} letters", kept = kept, of = of),
                Unit::Items => tr_f!("cut: {kept} of {of} items", kept = kept, of = of),
                Unit::Lines => tr_f!("cut: {kept} of {of} lines", kept = kept, of = of),
            };
            (words, true)
        }
        Standing::Removed => (tr!("left out").to_string(), false),
        Standing::Unavailable => (tr!("not available").to_string(), true),
        Standing::Nothing => (tr!("nothing to send").to_string(), false),
        Standing::NotCarried => (tr!("not at this level").to_string(), false),
    }
}

/// What a part says of itself under its row: why it stands as it does, where that is not plain.
fn explain(row: &payload::Row) -> Option<String> {
    let words = match (row.gives, row.standing) {
        (_, Standing::Removed) => tr!("You left this out. It is not in what goes along, and the brief says so."),
        (_, Standing::Unavailable) => tr!("It could not be read, so nothing of it goes along."),
        (_, Standing::Nothing) => tr!("There is nothing of it to send."),
        (_, Standing::NotCarried) => tr!("What goes along at this level does not have it."),
        (Gives::Names, _) => tr!("Only the names go along. The agent has to open the files itself."),
        (Gives::Contents, _) => tr!("The changes themselves go along, not only their names."),
        (_, Standing::Cut { .. }) => tr!("It does not all fit in the room the brief has, so the rest is left out."),
        _ => return None,
    };
    Some(words.to_string())
}

/// How the next agent is begun, in a sentence: a new session that is given the brief, or the agent's own earlier session opened again, which is told only what it has not seen.
fn route_words(payload: &Payload) -> String {
    match &payload.route {
        Route::Brief => tr_f!("A new session of {to} starts from this brief. Nothing is sent until you switch.", to = payload.to),
        Route::BriefInstead(why) => {
            let why = match why {
                crate::handoff::back::Why::CannotLoad => tr!("it cannot open an old one"),
                _ => tr!("the old one could not be opened"),
            };
            tr_f!("{to} was in this Thread before, but a new session starts from this brief, because {why}. Nothing is sent until you switch.", to = payload.to, why = why)
        }
        Route::Resume { .. } => tr_f!(
            "{to} opens its own earlier session in this Thread again, as the agent itself resumes it, and is told only what it has not seen: {letters} letters. The brief below is kept in case that session does not open.",
            to = payload.to,
            letters = payload.estimate.letters
        ),
    }
}

/// Why a payload is not to be sent, in a sentence. A hand-off that shows no card says it the same way where it is held back (`payload::brief_without_a_card`).
pub(crate) fn blocked_words(blocked: &Blocked) -> String {
    match blocked {
        Blocked::PinsTooBig { need, room, .. } => tr_f!(
            "What you pinned needs {need} letters and the brief has room for {room}. Nothing is dropped in its place: unpin something or leave something else out.",
            need = need,
            room = room
        ),
        Blocked::NothingLeft => tr!("Everything that this level carries is left out, so there is nothing to send. Put something back.").to_string(),
        // The reason is the keeper's own: a file that cannot be read, or work that is not the work of just one of the assistants that a Project has of its own, so that whose words they are cannot be told.
        Blocked::RecordsUnread { why } => tr_f!("What was written down for this work cannot be used ({why}), so nothing is sent: it is not known what must be kept.", why = why),
        Blocked::RecordsCut => tr!("What was written down for this work does not fit whole in the brief, so nothing is sent. A rule is never cut.").to_string(),
    }
}

/// Where no rule and no note goes along, the card says so, as the brief does by carrying none (`recall::Picked::absent`): nothing was written down for this work, or what was written down is notes and the
/// person left out every one of them. A card with nothing under the parts would not say whether the records were looked at. Nothing is said where a rule or a note goes along, where the keeper could not
/// be read (the card says why it holds the switch back) and where `whose_words` already says it for the assistant that the records are for.
fn none_words(payload: &Payload) -> Option<String> {
    match payload.recall.absent()? {
        recall::Absent::NotWritten if payload.recall.helper().is_some() => None,
        recall::Absent::NotWritten => Some(tr!("Nothing was written down for this work, so no rule or note goes along.").to_string()),
        recall::Absent::LeftOut => Some(tr!("Every note written down for this work is left out of this switch, and there is no rule, so nothing goes along.").to_string()),
    }
}

/// Whose the rules and notes under the parts are, where the keeper bound them to one of the assistants that the Project has of its own (the Thread is that one's): its name and what it is for, and, where no
/// record stands, that none is written down for it, for a card with nothing under the parts would not say whether the notes were looked at. What another assistant kept is never among them, and the card says
/// so. None where they were not bound to one (a Project with one assistant of its own, or none): the card says nothing of whose they are then, as it never did.
fn whose_words(payload: &Payload) -> Option<String> {
    let helper = payload.recall.helper()?;
    let who = if helper.role.is_empty() { helper.name.clone() } else { format!("{} ({})", helper.name, helper.role) };
    Some(if payload.recall.rows().is_empty() {
        tr_f!("Nothing was written down for {who} in this Project, so no rule or note goes along. What another assistant kept is not told in its place.", who = who)
    } else {
        tr_f!("The rules and notes listed here were written down for {who} in this Project. What another assistant kept is not told in its place.", who = who)
    })
}

impl ChatView {
    /// The window made what `switch.to` would receive (none where nothing was asked that a brief could carry): the card stands with it over the field. A card that stood is made again where it
    /// stood, with the parts that were open still open; `notice` says why it is not what the person last saw. The keyboard goes to the first part of a card that was not up before.
    pub(crate) fn show_handoff_preview(&mut self, switch: Switch, payload: Option<Payload>, notice: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        let rows_at = self.terminal.read(cx).chat().map_or(0, |log| log.items.len());
        let before = self.handoff.preview.take();
        let new = before.is_none();
        let (open, open_records, hold) = before.map(|before| (before.open, before.open_records, before.hold)).unwrap_or_default();
        let what = payload.map_or(What::Nothing, |payload| What::Brief(Box::new(payload)));
        let first = matches!(what, What::Brief(_));
        let notice = notice.map(SharedString::from).or(hold);
        self.handoff.preview = Some(Preview { switch, what, open, open_records, notice, hold: None, rows_at });
        if new && first {
            let stop = self.stop_handle(&format!("chat-handoff-part-{}", Part::ALL[0].key()), cx);
            window.focus(&stop, cx);
        }
        cx.notify();
    }

    /// The window begins to make what the card asks for (a look at an agent, a pin, a part left out, `Switch to ...`): `request` is the newest ask, and what was on its way before it is not wanted any more, for the
    /// person asked for something else since. Where the ask is a look, what it begins with is taken now (`handoff_look_begins`), and not before: a press that the window refused never gets here, and the card that
    /// stands keeps what was chosen on it.
    pub(crate) fn handoff_asked(&mut self, request: Request) {
        self.handoff.requests.begin(request);
        if let Some(look) = self.handoff.look.take() {
            self.handoff.choices = look;
        }
    }

    /// An answer came for `request`. Whether it is still wanted: it is not where the card was put away, or `Switch to ...` was pressed on it, or the person asked for something newer, since it was asked. The answers of two asks come
    /// back in either order, and only the newest ask's is the card's.
    pub(crate) fn handoff_answer_wanted(&mut self, request: Request) -> bool {
        self.handoff.requests.take(request)
    }

    /// Shift was held on a row of the list of agents: a card that is asked for anew begins with nothing pinned and nothing left out, and a card that stands, pointed at another agent or model, keeps what was chosen on
    /// it, the parts and the notes (`handoff_choices_for_a_look`). That is held until the window begins to make the card (`handoff_asked`), and let go of when the press is over (`handoff_look_over`).
    pub(crate) fn handoff_look_begins(&mut self) {
        self.handoff.look = Some(self.handoff_choices_for_a_look());
    }

    /// The press of a look is over. Where the window refused it, nothing was taken and what is chosen on the card that stands is as it was; where it did not, the ask has taken what it began with already.
    pub(crate) fn handoff_look_over(&mut self) {
        self.handoff.look = None;
    }

    /// What the person approved and the window has not yet switched by: taken by the window as it makes the switch to `id`. An approval that was for another agent is gone.
    pub(crate) fn take_handoff_approval(&mut self, id: &str) -> Option<Approved> {
        let approved = self.handoff.approved.take()?;
        (approved.switch.id == id).then_some(approved)
    }

    /// What the card says, for a script (`chat`): a line each for whom it is, how the next agent is begun, what stands how, what is pinned and the words that would be sent, quoted as JSON so that a script can compare them with the
    /// file that the switch wrote, character for character.
    pub fn handoff_describe(&self) -> Vec<String> {
        let Some(preview) = self.handoff.preview.as_ref() else { return Vec::new() };
        let mut out = Vec::new();
        match &preview.what {
            What::Nothing => out.push(format!("handoff card: to={} nothing goes along\n", preview.switch.to)),
            What::Brief(payload) => {
                let route = match payload.route {
                    Route::Brief => "brief",
                    Route::BriefInstead(_) => "brief-instead",
                    Route::Resume { .. } => "resume",
                };
                out.push(format!(
                    "handoff card: to={} route={route} mode={} fingerprint={:016x} blocked={} letters={} tokens~{}\n",
                    preview.switch.to,
                    payload.mode.key(),
                    payload.fingerprint,
                    payload.blocked.is_some(),
                    payload.estimate.letters,
                    payload.estimate.tokens
                ));
                let parts: Vec<String> = payload.rows.iter().map(|row| format!("{}={}", row.part.key(), standing_words(row).0)).collect();
                let pins: Vec<&str> = payload.rows.iter().filter(|row| row.pinned).map(|row| row.part.key()).collect();
                out.push(format!("handoff parts: {}\n", parts.join("; ")));
                out.push(format!("handoff pins: {}\n", pins.join(",")));
                let records = record_lines(payload);
                out.push(format!("handoff records: {}\n", records.join("; ")));
                if let Some(unread) = payload.recall.unread() {
                    out.push(format!("handoff records unread: {}\n", unread.why));
                }
                out.push(format!("handoff words: {}\n", serde_json::to_string(&payload.markdown).unwrap_or_default()));
            }
        }
        if let Some(notice) = &preview.notice {
            out.push(format!("handoff notice: {notice}\n"));
        }
        out
    }

    /// What was approved is dropped where no switch was begun with it and none waits on the card that asks about the programs that the old agent left running.
    pub(crate) fn drop_unused_handoff_approval(&mut self) {
        if !self.handoff.switching && self.leaving.is_none() {
            self.handoff.approved = None;
            self.handoff.choices = Choices::default();
        }
    }

    /// What the person had chosen on the card, given back when the window shows the card again after it changed.
    pub(crate) fn restore_handoff_choices(&mut self, choices: Choices) {
        self.handoff.choices = choices;
    }

    /// What stays chosen when the window is asked for a card: nothing where none stands, and where one does (it is pointed at another agent or model, or at the same one again) all that was chosen on it, the parts
    /// that were pinned or left out and the notes that were left out, for that is still the one request (`Choices::for_another_switch`). A card that was put away has ended the request, and the next begins with
    /// nothing pinned and nothing left out.
    pub(crate) fn handoff_choices_for_a_look(&self) -> Choices {
        if self.handoff.preview.is_some() { self.handoff.choices.for_another_switch() } else { Choices::default() }
    }

    /// Whether this Thread may begin a switch now: not while one that was begun has not ended. A second press on the same row, or a second `Switch to ...`, finds it begun.
    pub(crate) fn begin_handoff_switch(&mut self) -> bool {
        if self.handoff.switching {
            return false;
        }
        self.handoff.switching = true;
        true
    }

    /// The switch that was begun ended without replacing this Thread (it was refused where the window checks again): the next may begin.
    pub(crate) fn end_handoff_switch(&mut self) {
        self.handoff.switching = false;
    }

    /// Put the card away, with what was chosen on it and what was approved: nothing is switched, nothing was written, and the field and the draft are as they were.
    fn close_handoff_preview(&mut self, cx: &mut Context<Self>) {
        self.handoff.preview = None;
        self.handoff.requests.put_away();
        self.handoff.approved = None;
        self.handoff.choices = Choices::default();
        cx.notify();
    }

    /// Escape, with a card up: it is put away and the keyboard goes back to the field. False where there is none.
    pub(crate) fn cancel_handoff_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.handoff.preview.is_none() {
            return false;
        }
        self.close_handoff_preview(cx);
        window.focus(&self.focus, cx);
        true
    }

    /// A pin or a leave-out was pressed on a part: what is chosen changes and the window makes the payload again.
    fn handoff_preview_choose(&mut self, part: Part, pin: bool, cx: &mut Context<Self>) {
        let Some(switch) = self.handoff.preview.as_ref().map(|preview| preview.switch.clone()) else { return };
        if pin {
            self.handoff.choices.toggle_pin(part);
        } else {
            self.handoff.choices.toggle_removal(part);
        }
        cx.emit(ChatEvent::HandoffPreview { switch, ask: PreviewAsk::Again });
        cx.notify();
    }

    /// A press on a part opens what it carries under its row, or shuts it.
    fn handoff_preview_toggle_open(&mut self, part: Part, cx: &mut Context<Self>) {
        if let Some(preview) = self.handoff.preview.as_mut() {
            if !preview.open.remove(&part) {
                preview.open.insert(part);
            }
            cx.notify();
        }
    }

    /// `Switch to ...`: the card goes, what was approved is kept for the window to hold the switch against, and the window is told which payload the person saw. A payload that is blocked is not sent.
    fn handoff_preview_go(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = self.handoff.preview.as_ref() else { return };
        let fingerprint = match &preview.what {
            What::Brief(payload) if payload.is_sendable() => payload.fingerprint,
            What::Brief(_) => return,
            What::Nothing => 0,
        };
        let switch = preview.switch.clone();
        self.handoff.approved = Some(Approved { switch: switch.clone(), fingerprint, choices: self.handoff.choices.clone() });
        self.handoff.preview = None;
        // What was on its way was for the card that the person pressed on, and that card is gone: a late answer must not bring another one up.
        self.handoff.requests.put_away();
        cx.emit(ChatEvent::HandoffPreview { switch, ask: PreviewAsk::Go(fingerprint) });
        cx.notify();
    }

    /// The card goes where it has no ground: a turn began, or the Thread is over. A Thread that has changed under it (more or fewer rows) has the payload made again. Asked from `sync`.
    pub(super) fn settle_handoff_preview(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = self.handoff.preview.as_mut() else { return };
        // At work in the sense of a choice of another agent (`workspace::agent_switch::is_at_work`): a turn that goes on, or a question that waits for its answer.
        let (rows, busy) = self.terminal.read(cx).chat().map_or((0, true), |log| {
            (log.items.len(), !log.over && (log.working.is_some() || log.asked().is_some_and(|ask| !ask.shape.sign_in)))
        });
        if busy {
            self.close_handoff_preview(cx);
        } else if rows != preview.rows_at {
            preview.rows_at = rows;
            preview.hold = Some(SharedString::from(tr!("The Thread changed, so this is what it would receive now.")));
            let switch = preview.switch.clone();
            cx.emit(ChatEvent::HandoffPreview { switch, ask: PreviewAsk::Again });
        }
    }

    /// The card over the field, or none where none stands (a question of the agent's has the place, or one of the kinds that come first in `over_order` does).
    pub(super) fn handoff_preview_strip(&mut self, asking: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        forget_named("chat-handoff-preview");
        if asking {
            return None;
        }
        let theme = self.theme;
        let (switch, what, open, open_records, notice) = {
            let preview = self.handoff.preview.as_ref()?;
            (preview.switch.clone(), preview.what.clone(), preview.open.clone(), preview.open_records.clone(), preview.notice.clone())
        };
        let to = switch.to.clone();
        let cancel = Way::new("chat-handoff-cancel", tr!("Cancel"), cx.listener(|this, _: &ClickEvent, window, cx| {
            this.cancel_handoff_preview(window, cx);
        }));
        let go = Way::new("chat-handoff-go", tr_f!("Switch to {to}", to = to), cx.listener(|this, _: &ClickEvent, _, cx| this.handoff_preview_go(cx))).main();
        let card = match what {
            What::Nothing => {
                let said = tr_f!("Nothing was asked in this Thread that a brief could carry, so {to} starts with nothing to read. The old messages stay above.", to = to);
                FootCard::new(theme, "chat-handoff-preview", Sign::Info, tr_f!("What {to} will receive", to = to)).note(tr!("nothing")).said(said).ways([cancel, go])
            }
            What::Brief(payload) => {
                let mut rows: Vec<Row> = payload.rows.iter().enumerate().map(|(n, row)| self.preview_row(n, row, open.contains(&row.part), theme, cx)).collect();
                // What was written down for this work stands under the parts, a rule apart from a note, as the brief says them.
                rows.extend(payload.recall.rows().iter().enumerate().map(|(n, row)| self.record_row(n, row, open_records.contains(&row.record.id), theme, cx)));
                let note = tr_f!(
                    "{mode} \u{b7} {letters} letters, about {tokens} tokens (an estimate)",
                    mode = payload.mode.word(),
                    letters = payload.estimate.letters,
                    tokens = payload.estimate.tokens
                );
                let mut said = Vec::new();
                if let Some(notice) = &notice {
                    said.push(notice.to_string());
                }
                said.push(route_words(&payload));
                said.extend(whose_words(&payload));
                said.extend(none_words(&payload));
                if payload.cut || payload.rows.iter().any(|row| matches!(row.standing, Standing::Cut { .. })) {
                    said.push(tr_f!("The brief is kept to {limit} letters, so what does not fit is cut, the least important first.", limit = payload.limit));
                }
                if let Some(blocked) = &payload.blocked {
                    said.push(blocked_words(blocked));
                }
                let sign = if payload.blocked.is_some() || notice.is_some() { Sign::Warn } else { Sign::Info };
                let ways: Vec<Way> = if payload.is_sendable() { vec![cancel, go] } else { vec![cancel] };
                FootCard::new(theme, "chat-handoff-preview", sign, tr_f!("What {to} will receive", to = to)).note(note).said(said.join(" ")).rows(rows).ways(ways)
            }
        };
        Some(card.width(self.foot_width()).element())
    }

    /// One part of the payload as a row: its name, a piece of what it says and how it stands, with the pin and the leave-out that come with the pointer or the keyboard, and what it carries
    /// under it where it is open.
    fn preview_row(&self, n: usize, row: &payload::Row, open: bool, theme: Theme, cx: &mut Context<Self>) -> Row {
        let part = row.part;
        let key = part.key();
        let carried = row.standing != Standing::NotCarried;
        let (words, warns) = standing_words(row);
        let quiet = matches!(row.standing, Standing::Removed | Standing::Nothing | Standing::NotCarried);
        let ink = if warns { legible(theme.warn, theme) } else { dim(theme) };
        let excerpt = row.lines.first().cloned().unwrap_or_default();
        let figures = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(S2))
            .child(div().min_w_0().max_w(px(EXCERPT_MOST)).truncate().text_size(px(thread_card::FIGURE)).text_color(theme.text_faint).child(SharedString::from(excerpt)))
            .child(div().flex_none().text_size(px(thread_card::FIGURE)).text_color(ink).child(SharedString::from(words)));
        let stop_name = format!("chat-handoff-part-{key}");
        let row_stop = self.stop_handle(&stop_name, cx);
        let sign = if row.pinned { glyph(assets::PINNED, controls::ICON_SMALL, theme.text_dim).into_any_element() } else { div().into_any_element() };
        let mut line = Row::new(("handoff-part", n))
            .sign(sign)
            .name(tr!(part.label()))
            .figures(figures)
            .lit(open)
            .press(cx.listener(move |this, _: &ClickEvent, _, cx| this.handoff_preview_toggle_open(part, cx)))
            .stop(row_stop.clone(), stop_name.clone())
            .name_mark(format!("chat-handoff-name-{key}"))
            .mark(stop_name);
        if quiet {
            line = line.quiet();
        }
        if carried {
            let ways = PartWays {
                n,
                part,
                group: SharedString::from(format!("handoff-part-{n}-row")),
                row_stop,
                pinned: row.pinned,
                removed: row.standing == Standing::Removed,
                theme,
                view: cx.entity().downgrade(),
            };
            line = line.over([ways.into_any_element()]);
        }
        if open {
            let mut body = div().w_full().min_w_0().flex().flex_col().gap(px(2.0)).pl(px(thread_card::SIDE + thread_card::SIGN + thread_card::GAP)).pr(px(thread_card::SIDE)).pb(px(S1));
            for text in row.lines.iter().take(OPEN_LINES) {
                body = body.child(div().w_full().min_w_0().text_size(px(thread_card::FIGURE)).text_color(theme.text_dim).child(SharedString::from(text.clone())));
            }
            if let Some(why) = explain(row) {
                body = body.child(div().w_full().min_w_0().text_size(px(thread_card::FIGURE)).text_color(theme.text_faint).child(SharedString::from(why)));
            }
            line = line.under(named(body, move || format!("chat-handoff-lines-{key}")));
        }
        line
    }

    /// One record that was written down for this work, as a row under the parts: whether it is a rule or a note, a piece of what it says and how it stands. A rule has the lock and no button to leave it out;
    /// a note has one. Both have, with the pointer or the keyboard, the way to where they were said when that can still be found. All of its words and where it came from are under it where it is open.
    fn record_row(&self, n: usize, row: &recall::Row, open: bool, theme: Theme, cx: &mut Context<Self>) -> Row {
        let record = &row.record;
        let rule = record.kind == Kind::Constraint;
        let key = crate::probe::slug(&record.id, || "record".to_string());
        let words = match (rule, row.carried) {
            (true, _) => tr!("always goes along"),
            (false, true) => tr!("goes along"),
            (false, false) => tr!("left out"),
        };
        let figures = div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(S2))
            .child(div().min_w_0().max_w(px(EXCERPT_MOST)).truncate().text_size(px(thread_card::FIGURE)).text_color(theme.text_faint).child(SharedString::from(record.text.clone())))
            .child(div().flex_none().text_size(px(thread_card::FIGURE)).text_color(dim(theme)).child(SharedString::from(words.to_string())));
        let stop_name = format!("chat-handoff-record-{key}");
        let row_stop = self.stop_handle(&stop_name, cx);
        let sign = if rule { glyph(assets::LOCK, controls::ICON_SMALL, theme.text_dim).into_any_element() } else { div().into_any_element() };
        let id = record.id.clone();
        let mut line = Row::new(("handoff-record", n))
            .sign(sign)
            .name(if rule { tr!("Rule to keep") } else { tr!("Remembered") })
            .figures(figures)
            .lit(open)
            .press(cx.listener(move |this, _: &ClickEvent, _, cx| this.handoff_preview_toggle_record_open(&id, cx)))
            .stop(row_stop.clone(), stop_name.clone())
            .name_mark(format!("chat-handoff-name-record-{key}"))
            .mark(stop_name);
        if !row.carried {
            line = line.quiet();
        }
        let source = record.origin.as_ref().filter(|origin| origin.link == Link::Exact).cloned();
        if source.is_some() || !rule {
            let ways = RecordWays {
                n,
                id: record.id.clone(),
                key: key.clone(),
                group: SharedString::from(format!("handoff-record-{n}-row")),
                row_stop,
                left: !row.carried,
                may_leave: !rule,
                source,
                theme,
                view: cx.entity().downgrade(),
            };
            line = line.over([ways.into_any_element()]);
        }
        if open {
            let mut body = div().w_full().min_w_0().flex().flex_col().gap(px(2.0)).pl(px(thread_card::SIDE + thread_card::SIGN + thread_card::GAP)).pr(px(thread_card::SIDE)).pb(px(S1));
            body = body.child(div().w_full().min_w_0().text_size(px(thread_card::FIGURE)).text_color(theme.text_dim).child(SharedString::from(record.text.clone())));
            if let Some(origin) = &record.origin {
                let (said, ink) = match origin.link {
                    Link::Exact => (tr_f!("From {title}", title = origin.title), theme.text_faint),
                    Link::Stale => (tr_f!("Where it was said is not there any more: {title}. The words still go along as they were written.", title = origin.title), legible(theme.warn, theme)),
                };
                body = body.child(div().w_full().min_w_0().text_size(px(thread_card::FIGURE)).text_color(ink).child(SharedString::from(said)));
            }
            let why = match (rule, row.carried) {
                (true, _) => tr!("A rule: it goes with every switch here, and it cannot be left out of one."),
                (false, true) => tr!("You can leave it out of this switch only. It stays kept."),
                (false, false) => tr!("Left out of this switch only. It stays kept."),
            };
            body = body.child(div().w_full().min_w_0().text_size(px(thread_card::FIGURE)).text_color(theme.text_faint).child(SharedString::from(why.to_string())));
            line = line.under(named(body, move || format!("chat-handoff-record-lines-{key}")));
        }
        line
    }

    /// A press on the leave-out of a note: it is left out of this switch, or put back, and the window makes the payload again. Only this card knows it: it goes with the rest of what was chosen here.
    fn handoff_preview_choose_record(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(switch) = self.handoff.preview.as_ref().map(|preview| preview.switch.clone()) else { return };
        self.handoff.choices.toggle_record(id);
        cx.emit(ChatEvent::HandoffPreview { switch, ask: PreviewAsk::Again });
        cx.notify();
    }

    /// A press on a record opens its words and where it came from under its row, or shuts them.
    fn handoff_preview_toggle_record_open(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(preview) = self.handoff.preview.as_mut() {
            if !preview.open_records.remove(id) {
                preview.open_records.insert(id.to_string());
            }
            cx.notify();
        }
    }

    /// The way to where a record was said: the window opens that Thread at that passage as the chip of a quote does, by the agent and the session and never by the name, and says so where it is not there.
    fn handoff_preview_open_source(&mut self, origin: &recall::Origin, cx: &mut Context<Self>) {
        let spot = &origin.spot;
        let anchor = super::thread_refs::passages::Anchor { marks: spot.marks.clone(), nth: spot.nth, of: spot.of, before: spot.before };
        cx.emit(ChatEvent::QuoteSource { agent: origin.agent.clone(), session: origin.session.clone(), name: origin.title.clone(), anchor: Box::new(anchor) });
    }
}

/// The records of a payload as a script and a test read them: kind, name, whether it goes along, and whether the place it was said can be followed.
fn record_lines(payload: &Payload) -> Vec<String> {
    payload
        .recall
        .rows()
        .iter()
        .map(|row| {
            let link = match row.record.origin.as_ref().map(|origin| origin.link) {
                None => "none",
                Some(Link::Exact) => "exact",
                Some(Link::Stale) => "stale",
            };
            format!("{}:{}={}/{link}", row.record.kind.key(), row.record.id, if row.carried { "in" } else { "out" })
        })
        .collect()
}

/// The two buttons of a part that come over the end of its name with the pointer on its row or the keyboard on it: pin it (it is made whole and never cut), and leave it out (or put it back).
/// They keep their boxes and their places in the Tab order all the time and only their pictures wait (`code_blocks::come_with`), as the buttons of a changed file do.
#[derive(IntoElement)]
struct PartWays {
    n: usize,
    part: Part,
    group: SharedString,
    row_stop: FocusHandle,
    pinned: bool,
    removed: bool,
    theme: Theme,
    view: WeakEntity<ChatView>,
}

impl RenderOnce for PartWays {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let PartWays { n, part, group, row_stop, pinned, removed, theme, view } = self;
        let key = part.key();
        let (pin_name, out_name) = (format!("chat-handoff-pin-{key}"), format!("chat-handoff-leave-{key}"));
        let stop_of = |name: &str, cx: &App| view.read_with(cx, |this, cx| this.stop_handle(name, cx)).unwrap_or_else(|_| cx.focus_handle());
        let (pin_stop, out_stop) = (stop_of(&pin_name, cx), stop_of(&out_name, cx));
        // The pictures stay in sight where the choice is made (a pin, a part left out), and otherwise wait for the pointer or the keyboard.
        let shown = code_blocks::come_with(&group, &[&row_stop, &pin_stop, &out_stop], pinned || removed, window);
        let pin = {
            let (asked, name) = (view.clone(), pin_name.clone());
            controls::icon_button(("chat-handoff-pin", n), if pinned { assets::PINNED } else { assets::PIN }, theme)
                .tip(if pinned { tr!("Unpin") } else { tr!("Pin: keep it whole") }, None)
                .shown_with(shown.clone())
                .track_focus(&pin_stop)
                .tab_stop(true)
                .key_context(controls::stop_context(name))
                .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(move |_: &ClickEvent, _, cx| {
                    // The press is the button's own: it does not open or shut the part under the row.
                    cx.stop_propagation();
                    asked.update(cx, |this, cx| this.handoff_preview_choose(part, true, cx)).ok();
                })
        };
        let leave = {
            let (asked, name) = (view.clone(), out_name.clone());
            controls::icon_button(("chat-handoff-leave", n), if removed { assets::EYE } else { assets::CLOSE }, theme)
                .tip(if removed { tr!("Put back") } else { tr!("Leave out") }, None)
                .shown_with(shown.clone())
                .track_focus(&out_stop)
                .tab_stop(true)
                .key_context(controls::stop_context(name))
                .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(move |_: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    asked.update(cx, |this, cx| this.handoff_preview_choose(part, false, cx)).ok();
                })
        };
        // The row's own wash stands under the buttons, so that the end of the name is not read through them.
        let wash = design::hover_over(&theme, Seat::Field.ground(theme));
        let wash_now = shown.as_ref() == controls::NO_GROUP;
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(S1))
            .pl(px(S1))
            .shaped(Form::Chip)
            .when(wash_now, move |this| this.bg(wash))
            .when(!wash_now, move |this| this.group_hover(group, move |style| style.bg(wash)))
            .child(named(div().flex_none().child(pin), move || pin_name))
            .child(named(div().flex_none().child(leave), move || out_name))
    }
}

/// The buttons of a record that come over the end of its name with the pointer on its row or the keyboard on it: the way to where it was said (where that can be found), and to leave it out or put it back
/// (a note only: a rule has no such button). They keep their boxes and their places in the Tab order all the time and only their pictures wait, as those of a part do.
#[derive(IntoElement)]
struct RecordWays {
    n: usize,
    id: String,
    key: String,
    group: SharedString,
    row_stop: FocusHandle,
    left: bool,
    may_leave: bool,
    source: Option<recall::Origin>,
    theme: Theme,
    view: WeakEntity<ChatView>,
}

impl RenderOnce for RecordWays {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let RecordWays { n, id, key, group, row_stop, left, may_leave, source, theme, view } = self;
        let (go_name, out_name) = (format!("chat-handoff-source-{key}"), format!("chat-handoff-leave-record-{key}"));
        let stop_of = |name: &str, cx: &App| view.read_with(cx, |this, cx| this.stop_handle(name, cx)).unwrap_or_else(|_| cx.focus_handle());
        let (go_stop, out_stop) = (stop_of(&go_name, cx), stop_of(&out_name, cx));
        let shown = code_blocks::come_with(&group, &[&row_stop, &go_stop, &out_stop], left, window);
        let go = source.map(|origin| {
            let (asked, name) = (view.clone(), go_name.clone());
            let button = controls::icon_button(("chat-handoff-source", n), assets::LINK, theme)
                .tip(tr!("Open where it was said"), None)
                .shown_with(shown.clone())
                .track_focus(&go_stop)
                .tab_stop(true)
                .key_context(controls::stop_context(name))
                .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(move |_: &ClickEvent, _, cx| {
                    // The press is the button's own: it does not open or shut the record under the row.
                    cx.stop_propagation();
                    asked.update(cx, |this, cx| this.handoff_preview_open_source(&origin, cx)).ok();
                });
            named(div().flex_none().child(button), move || go_name)
        });
        let leave = may_leave.then(|| {
            let (asked, name) = (view.clone(), out_name.clone());
            let button = controls::icon_button(("chat-handoff-leave-record", n), if left { assets::EYE } else { assets::CLOSE }, theme)
                .tip(if left { tr!("Put back") } else { tr!("Leave out") }, None)
                .shown_with(shown.clone())
                .track_focus(&out_stop)
                .tab_stop(true)
                .key_context(controls::stop_context(name))
                .focus_visible(move |style| style.shadow(design::focus_ring(&theme)))
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_click(move |_: &ClickEvent, _, cx| {
                    cx.stop_propagation();
                    asked.update(cx, |this, cx| this.handoff_preview_choose_record(&id, cx)).ok();
                });
            named(div().flex_none().child(button), move || out_name)
        });
        // The row's own wash stands under the buttons, so that the end of the name is not read through them.
        let wash = design::hover_over(&theme, Seat::Field.ground(theme));
        let wash_now = shown.as_ref() == controls::NO_GROUP;
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(S1))
            .pl(px(S1))
            .shaped(Form::Chip)
            .when(wash_now, move |this| this.bg(wash))
            .when(!wash_now, move |this| this.group_hover(group, move |style| style.bg(wash)))
            .children(go)
            .children(leave)
    }
}

/// What a window test reads of the card.
#[cfg(test)]
impl ChatView {
    /// The brief that the card shows, word for word: none where no card stands or nothing goes along.
    pub(crate) fn handoff_card_markdown(&self) -> Option<String> {
        match &self.handoff.preview.as_ref()?.what {
            What::Brief(payload) => Some(payload.markdown.clone()),
            What::Nothing => None,
        }
    }

    /// Whether a card stands.
    pub(crate) fn handoff_card_stands(&self) -> bool {
        self.handoff.preview.is_some()
    }

    /// What the card says of why it is not what was last looked at.
    pub(crate) fn handoff_card_notice(&self) -> Option<String> {
        self.handoff.preview.as_ref()?.notice.as_ref().map(|notice| notice.to_string())
    }

    /// How the part with this key stands, in the words of its row.
    pub(crate) fn handoff_card_standing(&self, key: &str) -> Option<String> {
        match &self.handoff.preview.as_ref()?.what {
            What::Brief(payload) => payload.rows.iter().find(|row| row.part.key() == key).map(|row| standing_words(row).0),
            What::Nothing => None,
        }
    }

    /// The records that the card lists, as `kind:name=in|out/exact|stale|none`.
    pub(crate) fn handoff_card_records(&self) -> Vec<String> {
        match self.handoff.preview.as_ref().map(|preview| &preview.what) {
            Some(What::Brief(payload)) => record_lines(payload),
            _ => Vec::new(),
        }
    }

    /// What the card says of whose the rules and notes under the parts are: none where they were not bound to one of a Project's assistants.
    pub(crate) fn handoff_card_whose(&self) -> Option<String> {
        match &self.handoff.preview.as_ref()?.what {
            What::Brief(payload) => whose_words(payload),
            What::Nothing => None,
        }
    }

    /// What the card says where no rule and no note goes along: none where something does, where the records could not be read and where `handoff_card_whose` says it.
    pub(crate) fn handoff_card_none(&self) -> Option<String> {
        match &self.handoff.preview.as_ref()?.what {
            What::Brief(payload) => none_words(payload),
            What::Nothing => None,
        }
    }

    /// Whether what the card shows may not be sent.
    pub(crate) fn handoff_card_blocked(&self) -> bool {
        matches!(&self.handoff.preview.as_ref().map(|preview| &preview.what), Some(What::Brief(payload)) if !payload.is_sendable())
    }
}
