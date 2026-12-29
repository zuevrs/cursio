//! The plan as a document (`plan_update`, b747): what the Thread does with the typed update that an agent sends its plan in once the client has said that
//! it takes `plan` (`VendorAcpQuirks::wants_plan_document`; `session/update` `plan_update` and `plan_removed`, which the ACP schema has had in its stable copy since SDK 2.12.0).
//!
//! The update has a kind. `items` is a list of steps, which `plan` always was, and the same lines read it (`Transcript::steps_update`). A kind that nothing here knows is
//! the agent's own and draws nothing and breaks nothing (the draft had a `file` kind, a URI, which SDK 2.12.0 took away: a `markdown` plan has the `path` of its file now,
//! and nothing here opens it). A plan with an id replaces the plan that had it, even if its kind is another (the card of steps of a list that comes again as a document is
//! gone), and the removal of an id that the Thread has no list of is ignored (`replaced_list`, `is_unknown_plan`). `markdown` is the plan itself, and the
//! Thread draws it as what the agent says: a message, set as every answer is (the Thread's prose, a heading a heading, a list a list), so that the card of
//! a permission that comes after it (Codex asks `Implement this plan?` about the plan it has just said) does not set the words a second time (the window
//! reads the message above the card: `ask_card::said_above`), and the plan that Claude Code's adapter publishes after the person approved it (its
//! `ExitPlanMode` card has the plan in the well of the card, b723, and the update comes behind the answer: `exit-plan.js` of 0.99.0) stays in the Thread as
//! the record of what was approved, with the person's own edits in it.
//!
//! A plan is a document that the agent may send again: each update of an id replaces the plan before it. The Thread is a record and has no row to replace, so
//! the rule is this. The same words again are not drawn again. Words that go on from the last ones, with nothing drawn after them, go on in the same message,
//! as words that stream do. Anything else is a message of its own and whole, so that a few lines alone never stand under a call that came between. What the
//! agent just said as its own message (Codex says its plan so, and the update may repeat it) is not drawn twice, but a plan that is all that is left of the one
//! drawn before it, once its first lines were taken out, is no message of the agent's and is drawn. A plan longer than `MOST_CHARS` is cut at the end of a
//! line, as the plan in a card is, and the cut is said, once: a plan over the cap that goes on growing is not drawn again for the count in the words that say the cut.
//! What the agent says next is a message of its own whether or not it names the message.

use super::*;

/// The most characters of a plan that the Thread is told: some 1,500 lines of a plan that is written for a person to read, and no more than the
/// answer of an agent that is not asked for one. The cut is said (`ask::cut_plan`, the same as the card's).
const MOST_CHARS: usize = 60_000;

/// What a transcript keeps of the plans that it drew: the last one, and where it stands in the Thread.
#[derive(Default)]
pub(super) struct Held {
    /// The id of the plan and its words as they were drawn.
    last: Option<(String, String)>,
    /// Whether those words are the last thing the Thread was told: nothing else was drawn after them, so words that go on from them go on in their row.
    open: bool,
    /// Whether the next words of the agent begin a message of their own.
    apart: bool,
    /// Whether what the transcript keeps as the agent's last words is the plan as it was drawn, and not a message that the agent said first.
    own: bool,
    /// Whether the last words were cut at `MOST_CHARS`, with the cut said at their end.
    cut: bool,
    /// The plan that a call of this turn saved as a file (`plan_written`): the call and the plan's words, until the end of the turn asks what to do with it (`take_plan_file`).
    file: Option<(String, String)>,
}

impl Held {
    /// What a `session/update` of this kind is, as the words of a plan see it: a thing that draws something ends their row, and what only says how
    /// things are (a count of tokens, a setting, the commands the agent has) draws nothing and leaves it. A removal is one of those until it is known
    /// whether it is ignored (`Transcript::document_removed`).
    pub(super) fn after(&mut self, kind: Option<&str>) {
        let quiet = matches!(
            kind,
            Some("plan_update" | "plan_removed" | "usage_update" | "config_option_update" | "current_mode_update" | "available_commands_update" | "session_info_update")
        );
        if !quiet {
            self.open = false;
        }
    }

    /// Something was drawn that is not the words of the plan: a call, a step, a question.
    pub(super) fn close(&mut self) {
        self.open = false;
    }

    /// The words of the agent that come now: whether they begin a message, as they do after a plan. Asked once for each; the answer is given once.
    pub(super) fn begin_apart(&mut self) -> bool {
        // What the agent says now is no part of the plan, whether or not it begins a message of its own.
        self.own = false;
        std::mem::take(&mut self.apart)
    }

    /// The plan with this id is removed: its words, when they are the last that were drawn, so that they may be told again as a new plan.
    pub(super) fn forget(&mut self, id: Option<&str>) -> Option<String> {
        let id = id?;
        match self.last.take() {
            Some((was, words)) if was == id => {
                self.open = false;
                Some(words)
            }
            other => {
                self.last = other;
                None
            }
        }
    }
}

/// Whether an update tells a plan in the typed form of the unstable ACP: a `plan_update` whose `plan` is an object that has a `type`. The Thread reads it by
/// itself (`Transcript::plan_update`), and the engine asks before it reads an update for tasks: a document that has a list in it is no list of tasks (the Todos
/// would be made of its headings and its lines), and a kind that nothing here knows is not one either. The older shapes, omp's `plan` that is a string of
/// markdown or a list of tasks, are no typed plan and are read for tasks as they always were.
pub(in crate::acp) fn is_typed_plan(update: &Value) -> bool {
    text(update, "sessionUpdate") == Some("plan_update") && update.get("plan").is_some_and(|plan| text(plan, "type").is_some())
}

/// Whether a plan id is a helper's: from 0.103.0 Claude's adapter sends the checklist of a subagent as a typed `plan_update` of the kind `items` with the id
/// `plan:<toolUseId>`, and takes it away with `plan_removed` for that id. The Thread has ONE list of steps, the agent's own, which keeps the id `plan` (and the
/// plan that a person approved keeps `plan-mode`), so a helper's list is neither drawn in its place nor allowed to clear it. Only the word `plan` and a colon
/// make an id a helper's: another id that looks like one (`plans:x`, `Plan:x`) is a list as it always was. Up to 0.102.0 every checklist shares the id `plan`.
pub(in crate::acp) fn is_helpers_plan(id: Option<&str>) -> bool {
    id.is_some_and(|id| id.starts_with("plan:"))
}

/// Whether a telling is about the call `id`: its row, or what hangs on its row. Every kind of telling is named, so that one that is added is looked at here.
pub(super) fn is_of_call(draw: &Draw, id: &str) -> bool {
    match draw {
        Draw::Began { id: of, .. }
        | Draw::Info { id: of, .. }
        | Draw::Ended { id: of, .. }
        | Draw::Output { id: of, .. }
        | Draw::Assigned { id: of, .. }
        | Draw::Made { id: of, .. }
        | Draw::Ink { id: of, .. }
        | Draw::Filed { id: of, .. } => of == id,
        Draw::Said { .. } | Draw::Thought(_) | Draw::Plan(_) | Draw::Asked(..) => false,
    }
}

/// Whether what the agent said as its message ends with the words of the plan, whatever the blank lines and the spaces between them are: Codex says
/// its plan as a message and may send it again as the document, set a little otherwise. Where what was said is the plan itself as it was drawn (`own`),
/// no message of the agent's is before it, and a plan that is only the end of it is another plan: only the same words are the same.
fn same_words(said: &str, plan: &str, own: bool) -> bool {
    fn squeeze(text: &str) -> String {
        text.split_whitespace().collect::<Vec<_>>().join(" ")
    }
    let (said, plan) = (squeeze(said), squeeze(plan));
    !said.is_empty() && !plan.is_empty() && if own { said == plan } else { said.ends_with(plan.as_str()) }
}

/// What a plan that was cut at `MOST_CHARS` shows before the words that say the cut (`ask::cut_plan`): what two cuts of one plan have in common, whatever else
/// the plan has after it now.
fn head_of_cut(cut: &str) -> &str {
    match cut.rsplit_once("\n\n\u{2026} ") {
        Some((head, note)) if note.ends_with(" more line") || note.ends_with(" more lines") => head,
        _ => cut.strip_suffix('\u{2026}').unwrap_or(cut),
    }
}

impl Transcript {
    /// Whether the plan with this id is the one that was drawn last as a document (a removal of it is no removal of steps).
    pub(in crate::acp) fn holds_document(&self, id: Option<&str>) -> bool {
        id.is_some_and(|id| self.document.last.as_ref().is_some_and(|(was, _)| was == id))
    }

    /// A `plan_update`: what it draws, by the kind of plan it carries.
    pub(super) fn plan_update(&mut self, update: &Value) -> Vec<Draw> {
        let Some(plan) = update.get("plan").filter(|plan| plan.is_object()) else {
            // The older shape (omp's): the entries beside the kind of the update, if it has any. One that has neither is no plan, and says nothing of
            // the steps that the Thread has.
            return if update.get("entries").is_some() || dialect::steps_of(update).is_some() {
                let steps = self.steps_update(update);
                self.drawn(steps)
            } else {
                Vec::new()
            };
        };
        match text(plan, "type") {
            // A document REPLACES the plan that has its id, even though its kind is not the kind of the plan before it (ACP, SDK 2.12.0): a checklist that comes again as
            // a document loses its card of steps, whether or not the document has words to draw.
            Some("markdown") => {
                let replaced = self.replaced_list(text(plan, "planId"));
                let mut draws = self.drawn(replaced);
                draws.extend(self.document(plan));
                draws
            }
            // A helper's checklist is not the Thread's list (`is_helpers_plan`): it draws nothing, and the list that the Thread has stays as it is.
            Some("items") if is_helpers_plan(text(plan, "planId")) => Vec::new(),
            Some("items") => {
                self.list_id = text(plan, "planId").map(str::to_string);
                let steps = self.steps_update(plan);
                self.drawn(steps)
            }
            // A plan of a kind that is not read (one that nobody here knows yet) replaces the plan that has its id all the same.
            Some(_) => {
                let replaced = self.replaced_list(text(plan, "planId"));
                self.drawn(replaced)
            }
            _ => Vec::new(),
        }
    }

    /// What an update drew, handed on: a card of steps that was drawn or taken away is a thing drawn after the words of a plan, and ends their row.
    fn drawn(&mut self, draws: Vec<Draw>) -> Vec<Draw> {
        if !draws.is_empty() {
            self.document.close();
        }
        draws
    }

    /// The steps that were drawn for the plan with this id are not the plan any more: another kind of plan replaced it (ACP: the plan of an update replaces the whole plan with
    /// its id, even if the `type` changes). They go, as they do when the plan is removed. Another id is another plan, and no id is none: nothing is drawn for them.
    fn replaced_list(&mut self, id: Option<&str>) -> Vec<Draw> {
        if !id.is_some_and(|id| self.list_id.as_deref() == Some(id)) {
            return Vec::new();
        }
        self.list_id = None;
        if self.plan.is_empty() {
            return Vec::new();
        }
        self.plan.clear();
        vec![Draw::Plan(Vec::new())]
    }

    /// Whether the plan with this id is one that the Thread does not have: it has a checklist, and that has another id (ACP: a removal for an unknown id is ignored). A
    /// checklist with no id of its own, which is what the older `plan` update tells, answers to any removal, as it always did.
    pub(in crate::acp) fn is_unknown_plan(&self, id: Option<&str>) -> bool {
        self.list_id.as_deref().is_some_and(|own| Some(own) != id)
    }

    /// A plan of markdown: drawn as the agent's words (see the head of this file for when it is not, and for how it goes on).
    fn document(&mut self, plan: &Value) -> Vec<Draw> {
        let Some(content) = text(plan, "content") else {
            return Vec::new();
        };
        // The plan as the agent wrote it, without the blank lines round it.
        let words = content.trim_start_matches(['\n', '\r']).trim_end();
        if words.trim().is_empty() {
            return Vec::new();
        }
        let id = text(plan, "planId").unwrap_or_default().to_string();
        let cut_words = super::super::ask::cut_plan(words, MOST_CHARS);
        let cut = cut_words != words;
        let words = cut_words;
        let by_message = same_words(&self.said, &words, self.document.own);
        // A plan over the cap that still grows shows the same head each time, and only the count in the words that say the cut changes: that is not drawn again.
        let same = self.document.last.as_ref().is_some_and(|(was, before)| {
            *was == id && (*before == words || (cut && self.document.cut && head_of_cut(before) == head_of_cut(&words)))
        });
        if same || by_message {
            self.document.last = Some((id, words));
            return Vec::new();
        }
        let draw = match &self.document.last {
            Some((was, before)) if self.document.open && *was == id && words.starts_with(before.as_str()) => {
                let more = words[before.len()..].to_string();
                self.said.push_str(&more);
                self.trim_said();
                Draw::Said { text: more, fresh: false }
            }
            _ => {
                self.said.clear();
                self.said.push_str(&words);
                self.trim_said();
                self.message = Some(format!("plan:{id}"));
                Draw::Said { text: words.clone(), fresh: true }
            }
        };
        self.document = Held { last: Some((id, words)), open: true, apart: true, own: true, cut, file: self.document.file.take() };
        vec![draw]
    }

    /// The plan that a call saved as a FILE (`VendorAcpQuirks::plan_in_file`), for an agent that sends no plan update and asks nothing about it: it is drawn as a plan of markdown is, the agent's words
    /// in the Thread's prose, and kept with the call that wrote it for the end of the turn, which asks the person to go on with it. The plan that the agent saves again is the plan of the call that saved it.
    pub(super) fn plan_written(&mut self, call: &str, words: String) -> Vec<Draw> {
        let draws = self.document(&json!({"type": "markdown", "planId": format!("file:{call}"), "content": words}));
        self.document.file = Some((call.to_string(), super::super::ask::cut_plan(words.trim(), MOST_CHARS)));
        draws
    }

    /// The plan that a call of this turn saved as a file, once: what the end of the turn asks about. A turn that begins forgets what the one before it did not take (`began_turn`).
    pub(in crate::acp) fn take_plan_file(&mut self) -> Option<(String, String)> {
        self.document.file.take()
    }

    /// A plan is removed (`plan_removed`): when it is the plan that was drawn as a document, nothing of the Thread is taken back (it is a record) and the
    /// same words may be told again as a new plan. Returns whether it was.
    pub(super) fn document_removed(&mut self, id: Option<&str>) -> bool {
        let Some(words) = self.document.forget(id) else {
            // A removal that is not ignored tells the window an empty list, which is a row of its own after the words of a plan, whether or not the Thread had a
            // card of steps to take away. One that is ignored (a helper's list, or a plan that the Thread has no list of) tells it nothing, and their row stands.
            if !(is_helpers_plan(id) || self.is_unknown_plan(id)) {
                self.document.close();
            }
            return false;
        };
        // What the agent said as its plan is not its answer any more.
        if self.said.trim() == words {
            self.said.clear();
        }
        true
    }
}
