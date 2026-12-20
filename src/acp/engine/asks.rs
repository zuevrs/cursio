use super::*;
use crate::answer_files;

/// How many asks of the agent may wait for the person at once. A runaway agent that asks in each round of a loop would fill the queue with a
/// card for each, and a person who is shown a hundred has been shown more than they will answer. A request past it is answered `cancelled` at
/// once, with a line that says why, as one that offers nothing to choose from is; a place that is freed is given to the next that comes.
pub(crate) const MOST_WAITING_ASKS: usize = 100;

/// How many letters of what the agent said a question that could not be read begins with are quoted in the line that tells of it.
const MOST_UNREAD_QUOTE: usize = 120;

/// What a link is asked as: where it leads, which is what the person decides by, and that it is their browser.
fn link_title(link: &elicit::Link) -> String {
    format!("Open {} in your browser?", link.domain)
}

/// What a field of a form that is paged through (`Shape::paged`) was given, read back from what the form holds: the rows of its list that
/// were picked, and the words that went with them (words of its own where it has the row for them; the line itself for a text or a number).
/// `None` where it has not been answered, and `Some` with nothing in it where it was answered with nothing ticked.
fn held_of(field: &elicit::Field, content: &serde_json::Map<String, Value>) -> Option<(Vec<usize>, Option<String>)> {
    let own = field.other.as_ref().and_then(|(key, _)| content.get(key)).and_then(Value::as_str).map(str::to_string).filter(|words| !words.is_empty());
    match (&field.kind, content.get(&field.key)) {
        // Words of its own stand in the place of the row (Codex has the agent's own spare row beside them, which is no pick).
        (Kind::One { .. }, _) if own.is_some() => Some((Vec::new(), own)),
        (Kind::One { options, .. }, Some(Value::String(value))) => options.iter().position(|(v, _)| v == value).map(|row| (vec![row], None)),
        (Kind::Yes { .. }, Some(Value::Bool(yes))) => Some((vec![usize::from(!*yes)], None)),
        (Kind::Many { options, .. }, Some(Value::Array(values))) => {
            let mut rows: Vec<usize> = values.iter().filter_map(Value::as_str).filter_map(|value| options.iter().position(|(v, _)| v == value)).collect();
            rows.sort_unstable();
            rows.dedup();
            Some((rows, own))
        }
        (Kind::Text { .. }, Some(Value::String(words))) => Some((Vec::new(), Some(words.clone()))),
        (Kind::Number { .. }, Some(Value::Number(number))) => Some((Vec::new(), number.as_f64().map(elicit::number_words))),
        _ => None,
    }
}

/// Takes what a field was given out of what the form holds, so that what comes next is all it has (a field that is answered again).
fn forget(field: &elicit::Field, content: &mut serde_json::Map<String, Value>) {
    content.remove(&field.key);
    if let Some((key, _)) = &field.other {
        content.remove(key);
    }
}

/// What a field of a form that is paged through was answered with, in words: its rows and what was written with them, `nothing` where nothing
/// was ticked. `None` where it has not been answered.
fn said_of(field: &elicit::Field, content: &serde_json::Map<String, Value>) -> Option<String> {
    let (rows, words) = held_of(field, content)?;
    let mut said: Vec<String> = match &field.kind {
        Kind::One { options, .. } | Kind::Many { options, .. } => rows.iter().filter_map(|row| options.get(*row)).map(|(_, words)| words.clone()).collect(),
        Kind::Yes { .. } => rows.iter().map(|row| if *row == 0 { elicit::YES } else { elicit::NO }.to_string()).collect(),
        Kind::Text { .. } | Kind::Number { .. } => Vec::new(),
    };
    said.extend(words);
    Some(if said.is_empty() { "nothing".to_string() } else { said.join(", ") })
}

impl Engine {
    // ---- permissions

    /// Whether so many asks wait that one more is not put to the person (`MOST_WAITING_ASKS`): the request is answered `cancelled` at once, as one
    /// with nothing to choose from is, and the screen says why. It is asked after what answers a request without a person (nobody to ask,
    /// `--approve`), which takes no place in the queue, and before what puts a request in it.
    fn too_many_waiting(&mut self, id: &Value, title: &str, cancelled: Value, out: &mut Vec<Out>) -> bool {
        if self.asks.len() + self.later.len() < MOST_WAITING_ASKS {
            return false;
        }
        out.push(Out::Agent(reply(id, cancelled)));
        let shown = self.look.dim(&format!("  \u{b7} not asked: {} (too many are waiting)", cut(title, self.room().saturating_sub(40))));
        self.line(out, Block::Tool, &shown);
        true
    }

    /// The questions that the agent asked and does not wait for are of the turn that asked them: when it ends, or is stopped, they are released, answered as given up for an agent that
    /// may be waiting still, and taken out of the window (b2831). They were kept until the agent took them back, and each one that stayed counted against `MOST_WAITING_ASKS`, so an agent
    /// that took none back left no place for the asks of the turns after it.
    pub(super) fn later_released(&mut self, out: &mut Vec<Out>) {
        for pending in std::mem::take(&mut self.later) {
            out.push(Out::Agent(reply(&pending.id, pending.given_up())));
            self.window(out, chat::Event::LaterGone { id: pending.chat_id });
        }
    }

    pub(super) fn permission(&mut self, id: Value, params: &Value, out: &mut Vec<Out>) {
        let (ask, draws) = Ask::of(params, &mut self.transcript);
        for draw in draws {
            self.show(draw, out);
        }
        // Nothing to choose from is nothing to ask (Enter on a list with no row picked a row that was not there), and a request
        // that comes while the turn is being cancelled is for a turn that is over (Ctrl-C at its list would leave the chat).
        // `cancelled` is what the protocol has as the answer to both.
        if ask.offers.is_empty() || self.cancelling.is_some() {
            out.push(Out::Agent(reply(&id, cancelled())));
            // What the agent says after it was answered so is no answer, as for the requests that waited when the Stop was pressed (`cancel_turn`).
            self.stop_cancelled_ask |= self.cancelling.is_some();
            let why = if ask.offers.is_empty() { "it offered no answer to choose" } else { "the turn was stopped" };
            let shown = self.look.dim(&format!("  \u{b7} not asked: {} ({why})", cut(&ask.title, self.room().saturating_sub(40))));
            self.line(out, Block::Tool, &shown);
            return;
        }
        if let Some(at) = self.opts.approve.allows(&ask) {
            out.push(Out::Agent(reply(&id, selected(&ask, at))));
            let shown = format!(
                "  {} {}",
                self.look.green("\u{2713}"),
                self.look.dim(&format!("{} (--approve)", ask.offers[at].name))
            );
            self.line(out, Block::Tool, &shown);
            return;
        }
        // A read of the file that Cursio kept for the person's message is what sending the message asked for: allowed once, at once, with no
        // card (`own_files`). It takes no place in the queue, as what `--approve` allows takes none.
        if let Some((at, words)) = self.own_file_read(&ask) {
            self.allow_own_file_read(&id, &ask, at, words, out);
            return;
        }
        if !self.opts.interactive {
            // Nobody is there to ask. Saying no is the safe answer.
            let answer = match ask.rejecting() {
                Some(at) => selected(&ask, at),
                None => cancelled(),
            };
            out.push(Out::Agent(reply(&id, answer)));
            let shown = format!(
                "  {} {}",
                self.look.red("\u{2717}"),
                self.look.dim(&format!("not allowed: {} (nobody to ask; see --approve)", ask.title))
            );
            self.line(out, Block::Tool, &shown);
            return;
        }
        // An agent that puts every call of a tool of a server to the person asks to be let call Cursio's own question tool too, and the card that the question is follows when the call runs: the call
        // is let go once, with no card of its own and no place in the queue (`own_question_leave`).
        if let Some(at) = self.own_question_leave(&ask, params) {
            out.push(Out::Agent(reply(&id, selected(&ask, at))));
            return;
        }
        // A request to go into a mode that lets the agent do no more than it may now is answered for the person where they said so (`mode_switch.rs`): once, with a quiet line in the Thread
        // where the card would have stood. It takes no place in the queue, as what `--approve` allows takes none.
        if self.answer_mode_switch(&id, &ask, out) {
            return;
        }
        if self.too_many_waiting(&id, &ask.title, cancelled(), out) {
            return;
        }
        let offer_names: Vec<String> = ask.offers.iter().map(|offer| offer.name.clone()).collect();
        let allow_once_count = ask.offers.iter().filter(|offer| offer.way == Way::AllowOnce).count();
        if let Some((names, shape)) = crate::vendors::permission_ask_shape(&ask.call, &offer_names, allow_once_count) {
            let question = cut(&ask.title, self.room().saturating_sub(4));
            let chat_id = self.next_ask();
            self.asks.push_back(Pending {
                id,
                ask,
                choice: Choice::new(question, names.clone()),
                what: What::Permission,
                chat_id,
                window: Some((names, shape)),
            });
            self.queued(out);
            return;
        }
        let question = format!("Allow \u{201c}{}\u{201d}?", cut(&ask.title, self.room().saturating_sub(10)));
        let chat_id = self.next_ask();
        self.asks.push_back(Pending { id, ask, choice: Choice::new(question, offer_names), what: What::Permission, chat_id, window: None });
        self.queued(out);
    }

    /// The offer of `ask` that lets the call go once, when the ask is the agent's leave to call Cursio's own question tool: the card of the agent says so of the id of the call
    /// (`is_own_question_call`), the Thread gave the agent that tool (its card has no question tool of its own and the address of the Thread's tools is open) and the agent offers to allow
    /// the call ONCE. None for any other ask, which goes on to the person: another tool, a call that only offers to allow it always (more than was asked for), an agent whose card says no, and
    /// a Thread that was not given the tool. The person is asked the question, by the card of the tool, and not whether the call that puts it may be made.
    fn own_question_leave(&self, ask: &Ask, params: &Value) -> Option<usize> {
        let card = self.vendor().filter(|card| card.lacks_question_tool && !self.asks_itself)?;
        if !self.doorway_is_open() || !card.acp_quirks.is_own_question_call(text(params.get("toolCall")?, "toolCallId")?) {
            return None;
        }
        ask.offers.iter().position(|offer| offer.way == Way::AllowOnce)
    }

    /// The ask of question `at` of a set, with what was given to the questions of it so far (`kept`, one place for each).
    pub(super) fn question_pending(
        &mut self,
        id: Value,
        call: &str,
        queries: Vec<Query>,
        at: usize,
        kept: Vec<Option<Kept>>,
        chat_id: u64,
    ) -> Pending {
        let query = &queries[at];
        let (prompt, mut pictures) = transcript::extract_pictures(&query.prompt, &self.opts.cwd);
        let head = query
            .title
            .as_deref()
            .map(|title| {
                let (cleaned, more) = transcript::extract_pictures(title, &self.opts.cwd);
                for pic in more {
                    if pictures.len() < 4 {
                        pictures.push(pic);
                    }
                }
                cleaned
            })
            .filter(|s| !s.is_empty());
        let (offers, shape) =
            crate::vendors::cursor::question_window_shape(&queries, at, &kept, head, pictures);
        let ask = standing_in(call, &prompt);
        let choice = Choice::new(prompt, offers.clone());
        Pending {
            id,
            ask,
            choice,
            what: What::Questions { queries, at, kept },
            chat_id,
            window: Some((offers, shape)),
        }
    }

    pub(super) fn handle_vendor_rpc_action(
        &mut self,
        id: Option<Value>,
        params: &Value,
        action: crate::vendors::VendorRpcAction,
        out: &mut Vec<Out>,
    ) {
        match action {
            crate::vendors::VendorRpcAction::AskQuestions {
                call,
                queries,
                empty_reply,
                nobody_reply,
            } => {
                let Some(id) = id else { return };
                let Some(first) = queries.first() else {
                    out.push(Out::Agent(reply(&id, empty_reply)));
                    return;
                };
                if !self.opts.interactive {
                    out.push(Out::Agent(reply(&id, nobody_reply)));
                    let shown = format!(
                        "  {}",
                        self.look.dim(&format!("not answered: {} (nobody to ask)", cut(&first.prompt, self.room())))
                    );
                    self.line(out, Block::Tool, &shown);
                    return;
                }
                // Questions that come while the turn is being stopped are for a turn that is over (`ask_form`, `permission`): given up, and put to nobody.
                if self.cancelling.is_some() {
                    out.push(Out::Agent(reply(&id, cancelled())));
                    self.stop_cancelled_ask = true;
                    let shown = self.look.dim(&format!("  \u{b7} not asked: {} (the turn was stopped)", cut(&first.prompt, self.room().saturating_sub(40))));
                    self.line(out, Block::Tool, &shown);
                    return;
                }
                if self.too_many_waiting(&id, &first.prompt, cancelled(), out) {
                    return;
                }
                let (chat_id, kept) = (self.next_ask(), vec![None; queries.len()]);
                let pending = self.question_pending(id, &call, queries, 0, kept, chat_id);
                self.asks.push_back(pending);
                self.queued(out);
            }
            crate::vendors::VendorRpcAction::CreatePlan {
                call,
                name,
                overview,
                plan_text,
                chat_body,
                steps,
                offers,
                nobody_reply,
            } => {
                let Some(id) = id else { return };
                if self.chat.on {
                    self.window(out, chat::Event::Said { text: chat_body, fresh: true });
                }
                self.begin(out, Block::Plan, true);
                let heading = self.look.bold(&format!("Plan: {}", cut(&name, self.room())));
                self.put(out, &format!("{heading}\n"));
                if let Some(overview) = overview {
                    let shown = self.look.dim(&cut(&overview, self.room()));
                    self.put(out, &format!("{shown}\n"));
                }
                let room = self.room();
                let lines: Vec<&str> = plan_text.lines().collect();
                let mut fenced = false;
                for line in lines.iter().take(MOST_PLAN) {
                    let shown = if line.trim_start().starts_with("```") {
                        fenced = !fenced;
                        self.look.dim(&cut(line, room))
                    } else if fenced {
                        self.look.dim(&cut(line, room))
                    } else {
                        self.look.markdown(&cut(line, room))
                    };
                    self.put(out, &format!("  {shown}\n"));
                }
                if lines.len() > MOST_PLAN {
                    let more = self.look.dim(&format!("  \u{2026} {}", crate::figures::counted_en(lines.len() - MOST_PLAN, "more line", "more lines")));
                    self.put(out, &format!("{more}\n"));
                }
                if !steps.is_empty() {
                    self.show(Draw::Plan(steps), out);
                }
                if self.chat.on
                    && let Some(phases) = dialect::phases_of(params)
                {
                    self.tell_todos(phases, out);
                }
                if !self.opts.interactive {
                    out.push(Out::Agent(reply(&id, nobody_reply)));
                    return;
                }
                // A plan that comes while the turn is being stopped is shown as the agent wrote it, and is not put to the person: the turn is over (`permission`).
                if self.cancelling.is_some() {
                    out.push(Out::Agent(reply(&id, cancelled())));
                    self.stop_cancelled_ask = true;
                    return;
                }
                if self.too_many_waiting(&id, &name, cancelled(), out) {
                    return;
                }
                let mut ask = standing_in(&call, &name);
                // The plan as the agent wrote it goes to the window with the ask, as the plan of a permission does, so that its card is the card of every plan (`ask_event`).
                ask.plan = Some(plan_text.trim_end().to_string()).filter(|plan| !plan.trim().is_empty());
                let choice = Choice::new(
                    format!("Accept \u{201c}{}\u{201d}?", cut(&name, self.room().saturating_sub(12))),
                    offers,
                );
                let chat_id = self.next_ask();
                self.asks.push_back(Pending { id, ask, choice, what: What::Plan, chat_id, window: None });
                self.queued(out);
            }
            crate::vendors::VendorRpcAction::UpdateTodos { merge, steps, reply: rpc_reply } => {
                if let (Some(id), Some(ans)) = (id.as_ref(), rpc_reply) {
                    out.push(Out::Agent(reply(id, ans)));
                }
                if self.chat.on
                    && let Some(phases) = dialect::phases_of(params)
                {
                    let phases = if merge {
                        let current: &[plan::Phase] = match &self.chat.todos {
                            Some(chat::Event::Todos { phases }) => phases,
                            _ => &[],
                        };
                        crate::vendors::cursor::merge_todo_phases(current, phases)
                    } else {
                        phases
                    };
                    let steps = crate::vendors::cursor::steps_from_phases(&phases);
                    if !steps.is_empty() {
                        self.show(Draw::Plan(steps), out);
                    }
                    self.tell_todos(phases, out);
                    return;
                }
                if !steps.is_empty() {
                    self.show(Draw::Plan(steps), out);
                }
            }
            crate::vendors::VendorRpcAction::HelperTask {
                call,
                title,
                took_ms,
                subagent,
                reply: rpc_reply,
            } => {
                if let (Some(id), Some(ans)) = (id.as_ref(), rpc_reply) {
                    out.push(Out::Agent(reply(id, ans)));
                }
                let mut shown = format!("{} {}", self.look.cyan("\u{25b8}"), cut(&title, self.room()));
                self.window(
                    out,
                    chat::Event::ToolEnded {
                        id: call,
                        title,
                        ok: true,
                        details: Vec::new(),
                        stopped: false,
                    },
                );
                if let Some(took) = took_ms {
                    shown.push_str(&self.look.dim(&format!("  {}", crate::elapsed::took(Duration::from_millis(took)))));
                }
                self.line(out, Block::Tool, &shown);
                self.tell(Told { subagent: Some(subagent), ..Told::default() }, out);
            }
            crate::vendors::VendorRpcAction::GenerateImage {
                call,
                title,
                file_path,
                details,
                reply: rpc_reply,
            } => {
                if let (Some(id), Some(ans)) = (id.as_ref(), rpc_reply) {
                    out.push(Out::Agent(reply(id, ans)));
                }
                let mut shown = format!("{} {}", self.look.cyan("\u{25b8}"), cut(&title, self.room()));
                if let Some(path) = file_path {
                    shown.push_str(&self.look.dim(&format!("  {path}")));
                }
                self.window(
                    out,
                    chat::Event::ToolEnded {
                        id: call,
                        title,
                        ok: true,
                        details,
                        stopped: false,
                    },
                );
                self.line(out, Block::Tool, &shown);
            }
            // The call that started the helper has its own row, so only the roster and the note that tells a pane how many helpers there are are told: no row begins and no call is ended. A
            // notice that would change nothing is not told: the end of a helper that was never seen to begin comes to nothing (`wire::note_subagent` and `Roster::lifecycle` hold the same
            // rule), and a start that comes after the end does not bring the helper back.
            crate::vendors::VendorRpcAction::HelperNotice { helper, subagent, wakes } => {
                // A helper that is the turn of a fire of the agent's own schedule is no helper of the person's (`is_scheduled_turn`, `wakeups.rs`): it has no row and no count, and the end that
                // comes for it is the end of a helper that was never seen to begin, which comes to nothing below.
                if self.is_scheduled_turn(&helper, params) {
                    return;
                }
                // A helper that the card knows the way to stop carries the Stop (`helper_stop.rs`).
                let mut helper = helper;
                helper.can_stop |= !helper.status.is_over() && self.vendor().is_some_and(|card| card.acp_quirks.helper_stop().is_some());
                let was = self.chat.roster.agents().iter().find(|known| known.id == helper.id).map(|known| known.status);
                let moves = match was {
                    None => !helper.status.is_over(),
                    Some(was) => !was.is_over() || helper.status.is_over(),
                };
                if !moves {
                    return;
                }
                // The helper's own words are rows of its card (`helper_chunks.rs`): what it was saying is said when it ends.
                if helper.status.is_over() {
                    let session = helper.id.clone();
                    self.helper_said(&session, out);
                    self.helper_stop_over(&session);
                }
                // No call is named: the helper's card is the one of the call that comes to name it (`unified_helper`), and a name that was no call's would stay.
                let over = helper.status.is_over();
                if self.chat.roster.told_by_task("", vec![*helper]) {
                    let items = self.chat.roster.agents().to_vec();
                    self.window(out, chat::Event::Subagents { items });
                }
                // The end of a helper that wakes nobody, said while the agent stands idle after a turn that was done for now because the helper still worked: the Manager is told the Done again with what
                // is left, so that it does not wait for a report that will not come. An end that wakes the agent is followed by the turn that it begins, which says its own end. The note of the helper
                // is told first and that Done stays the last thing told, for the end of the next helper to say again.
                let done = (over && !wakes && self.phase == Phase::Idle).then(|| self.told.clone()).flatten();
                self.tell(Told { subagent: Some(subagent), ..Told::default() }, out);
                if let Some(done) = done {
                    self.told = Some(done);
                    self.retell_background(out);
                }
            }
            // A request that is a question of the agent's own kind (Grok's `ask_user_question`): asked as a form is, answered as the card words the answer.
            crate::vendors::VendorRpcAction::Form { card, form, request } => {
                let Some(id) = id else { return };
                self.ask_by_card(id, card, &form, request, out);
            }
            // The program says that a turn is over: a turn that the agent began by itself ends now, where it was ended when the agent had been quiet for a while (`own_turn.rs`).
            crate::vendors::VendorRpcAction::OwnTurnOver { session, reason } => self.own_turn_over(&session, &reason, out),
            // A fire of the agent's own schedule is a notice that nothing is drawn for: it is held until the helper that it runs begins (`HelperNotice`, above).
            crate::vendors::VendorRpcAction::TaskFired { session } => self.wakeups.note_fire(&session),
            // A command in the background, or its end, told in a notice of the agent's own: a row of the roster that the tray lists (`background.rs`).
            crate::vendors::VendorRpcAction::BackgroundTask { id, command, ended } => self.background_told(&id, command.as_deref(), ended, out),
        }
    }

    // ---- what agents ask by elicitation

    /// `elicitation/create`: a form for the user to fill in, a field after the other (a choice, some choices, a
    /// yes or no, a line of text). What was filled in is sent back when all of it is. Where nobody is, the agent
    /// is told that it was declined.
    ///
    /// How a SET of questions reaches Cursio decides whether the person can go back to one that was answered. Claude Code's
    /// `AskUserQuestion`, Codex's `request_user_input` in its Plan mode and omp's `ask` each come as ONE form with a field for each question,
    /// and the agent takes the answers together: until the last field is answered nothing has gone to it, and every earlier answer is still
    /// Cursio's to change. Cursor Agent's `cursor/ask_question` is a set of its own that is kept the same way (`What::Questions`), and so is
    /// the set that Cursio's own `ask_user_question` takes for dsh and for Codex's Default mode. An agent that asks one question at a time
    /// has the earlier answer already when the next comes, and there is nothing left to go back to: pi asks each dialog of an extension as a
    /// `session/request_permission` of its own (`pi-ui-select-N`), and OpenCode's question tool reaches a client of `opencode acp` as a form (recorded with one question).
    pub(super) fn elicit(&mut self, id: Value, params: &Value, out: &mut Vec<Out>) {
        if text(params, "mode") == Some("url") {
            return self.elicit_link(id, params, out);
        }
        let Some((form, left_out)) = elicit::form_cut(params) else {
            out.push(Out::Agent(reply(&id, elicit::declined())));
            self.say_unread_ask(params, "", out);
            return;
        };
        self.ask_form(id, form, left_out, air_later::is_async(params), out);
    }

    /// A request that a card read as a form (`VendorRpcAction::Form`): asked as any form is, with the answer worded as the card words it (`Form::asked_as`). A request that has nothing in it to ask is
    /// answered, in the card's words, as one that nobody was there to be put to.
    fn ask_by_card(&mut self, id: Value, card: crate::vendors::VendorId, params: &Value, request: Value, out: &mut Vec<Out>) {
        let asked = elicit::Asked { card, request };
        let Some((mut form, left_out)) = elicit::form_cut(params) else {
            out.push(Out::Agent(reply(&id, asked.reply(elicit::Outcome::NotShown))));
            self.say_unread_ask(&asked.request, "", out);
            return;
        };
        form.asked_as = Some(Box::new(asked));
        self.ask_form(id, form, left_out, false, out);
    }

    /// A form that was read (`elicit`, `ask_by_card`) put to the person: its pictures taken out, answered at once where nobody is there to ask or too many asks wait, and queued where not. `async_ask` is
    /// that the agent does not wait for the answer (Codex's `request_user_input_async`): a capsule in the Thread where there is a window to show one, and asked as any form where there is none (`air_later`).
    fn ask_form(&mut self, id: Value, mut form: elicit::Form, left_out: usize, async_ask: bool, out: &mut Vec<Out>) {
        // A form that comes while the turn is being stopped is for a turn that is over, as a permission that comes then is (`permission`): the agent is told that it was let go of
        // and nobody is asked.
        if self.cancelling.is_some() {
            out.push(Out::Agent(reply(&id, form.let_go())));
            self.stop_cancelled_ask = true;
            let what = first_line(&elicit::title_of(&form)).unwrap_or_default();
            let shown = self.look.dim(&format!("  \u{b7} not asked: {} (the turn was stopped)", cut(&what, self.room().saturating_sub(40))));
            self.line(out, Block::Tool, &shown);
            return;
        }
        form.take_pictures(|text| transcript::extract_pictures(text, &self.opts.cwd));
        if !(self.opts.interactive || self.opts.chat && self.opts.omp_rpc) {
            out.push(Out::Agent(reply(&id, form.not_shown())));
            let what = first_line(&elicit::title_of(&form)).unwrap_or_default();
            let shown = format!("  {}", self.look.dim(&format!("not answered: {} (nobody to ask)", cut(&what, self.room()))));
            self.line(out, Block::Tool, &shown);
            return;
        }
        let what = first_line(&elicit::title_of(&form)).unwrap_or_default();
        if self.too_many_waiting(&id, &what, form.let_go(), out) {
            return;
        }
        if left_out > 0 {
            self.say_fields_left_out(left_out, out);
        }
        form.later = self.chat.on && async_ask;
        let later = form.later;
        let chat_id = self.next_ask();
        let pending = self.field_pending(id, form, 0, serde_json::Map::new(), Stage::Field, chat_id);
        if later {
            return self.later_ask(pending, out);
        }
        self.asks.push_back(pending);
        self.queued(out);
    }

    /// The form that the agent asked for has more fields than are asked (`elicit::MOST_FIELDS`): one line says how many were left out (b2831).
    fn say_fields_left_out(&mut self, left_out: usize, out: &mut Vec<Out>) {
        let kept = elicit::MOST_FIELDS;
        let words = tr_f!("The agent asked {all} questions at once. The first {kept} are asked and {left} are left out.", all = kept + left_out, kept = kept, left = left_out);
        self.window(out, chat::Event::Note { text: words.clone(), bad: false });
        let shown = format!("  {}", self.look.dim(&cut(&words, self.room())));
        self.line(out, Block::Tool, &shown);
    }

    /// What the Thread says of a form or a link that the agent asked for and Cursio could not read (build88 h5): that it was asked, how it
    /// began, and that it was declined. The agent got `decline` in any case, and a person who sees nothing is left to wonder why it went on
    /// without an answer. The words are the agent's own (already made inert on the way in), as one line, and cut whole at 120 letters.
    /// `why` says, in brackets, what was wrong where that is known.
    fn say_unread_ask(&mut self, params: &Value, why: &str, out: &mut Vec<Out>) {
        let said = text(params, "message").unwrap_or_default().split_whitespace().collect::<Vec<_>>().join(" ");
        let head = crate::graphemes::head(&said, MOST_UNREAD_QUOTE);
        let mut words = format!("the agent asked a question that Cursio could not read{why}");
        if !head.is_empty() {
            let more = if head.len() < said.len() { "\u{2026}" } else { "" };
            words.push_str(&format!(": \u{201c}{head}{more}\u{201d}"));
        }
        self.window(out, chat::Event::Note { text: words.clone(), bad: false });
        let shown = format!("  {}", self.look.dim(&format!("not answered: {}", cut(&words, self.room()))));
        self.line(out, Block::Tool, &shown);
    }

    /// `elicitation/create` of `mode: "url"`: the agent asks to have a link opened, to sign in to a service, say. The person is asked, with
    /// where it leads and the whole address in front of them, and nothing is opened that they did not say yes to. An address that is no
    /// plain web link, and a place where nobody is to ask, are declined.
    fn elicit_link(&mut self, id: Value, params: &Value, out: &mut Vec<Out>) {
        let Some(link) = elicit::link_of(params) else {
            out.push(Out::Agent(reply(&id, elicit::declined())));
            self.say_unread_ask(params, " (an address that is not a plain web link)", out);
            return;
        };
        if !(self.opts.interactive || self.opts.chat && self.opts.omp_rpc) {
            out.push(Out::Agent(reply(&id, elicit::declined())));
            let shown = format!("  {}", self.look.dim(&format!("not answered: {} (nobody to ask)", cut(&link_title(&link), self.room()))));
            self.line(out, Block::Tool, &shown);
            return;
        }
        if self.too_many_waiting(&id, &link_title(&link), elicit::cancelled(), out) {
            return;
        }
        let chat_id = self.next_ask();
        let pending = self.link_pending(id, link, chat_id);
        self.asks.push_back(pending);
        self.queued(out);
    }

    /// A link as it is put to the person: where it leads in the question, the agent's own words with it, and the whole address under it, a
    /// line of it at a time so that none of it is cut off. The row that does not open it is the one that Enter is on, and none is
    /// recommended: opening it is theirs to say.
    fn link_pending(&self, id: Value, link: elicit::Link, chat_id: u64) -> Pending {
        let room = self.room();
        let title = link_title(&link);
        let details = link
            .url
            .as_bytes()
            .chunks(room.saturating_sub(8).max(12))
            .map(|piece| Detail::Output(String::from_utf8_lossy(piece).into_owned()))
            .collect();
        let ask = Ask { details, ..standing_in("", &title) };
        let mut lines = vec![cut(&title, room.saturating_sub(4))];
        if !link.message.is_empty() {
            lines.push(self.look.dim(&cut(&link.message, room.saturating_sub(4))));
        }
        let offers = vec![elicit::OPEN.to_string(), elicit::CANCEL.to_string()];
        let mut choice = Choice::new(lines.join("\n"), offers.clone());
        choice.cursor = 1;
        let shape = chat::Shape { head: Some(link.message.clone()).filter(|message| !message.is_empty()), ..chat::Shape::default() };
        Pending { id, ask, choice, what: What::Link { url: link.url }, chat_id, window: Some((offers, shape)) }
    }

    /// Whether the fields of a form are paged through (`Shape::paged`): a window is there to hold the card, the form is one that the agent waits
    /// for and has more than one field, and none of its fields is a secret (what is typed for a secret is kept nowhere, so it could not be held to
    /// be gone back to). Any other form is asked a field after the other, each with an id of its own.
    fn pages(&self, form: &elicit::Form) -> bool {
        let secret = |field: &elicit::Field| field.secret && matches!(field.kind, Kind::Text { .. });
        self.chat.on && !form.later && form.fields.len() > 1 && !form.fields.iter().any(secret)
    }

    /// A field of a form as it is asked: the list or the line that the user answers, and what a window is told. Where the fields are paged
    /// through (`pages`) what the form holds of this field is what the card comes with, and the id is the one of the whole form.
    pub(super) fn field_pending(
        &self,
        id: Value,
        form: elicit::Form,
        at: usize,
        content: serde_json::Map<String, Value>,
        stage: Stage,
        chat_id: u64,
    ) -> Pending {
        let room = self.room();
        let field = form.fields[at].clone();
        let asking = elicit::asking(&form, at);
        let ask = standing_in("", &asking);
        // What it asks, a line of it each; and what the field says of itself, dimmed, after.
        let mut lines: Vec<String> = asking.lines().map(|line| cut(line, room.saturating_sub(4))).collect();
        if form.fields.len() > 1
            && let Some(first) = lines.first_mut()
        {
            // Which of how many, for a form of more than one field.
            first.push_str(&format!(" ({}/{})", at + 1, form.fields.len()));
        }
        if let Some(note) = field.note.as_deref().and_then(|note| note.lines().find(|line| !line.trim().is_empty())) {
            lines.push(self.look.dim(&cut(note.trim(), room.saturating_sub(4))));
        }
        // A secret that Cursio writes itself says where it goes, in the pane as the window's card says it: the agent is not shown it.
        if let Some(file) = form.secret_to.as_deref().filter(|_| field.secret) {
            lines.push(self.look.dim(&cut(&format!("goes to {file} in this folder, and the agent is not shown it"), room.saturating_sub(4))));
        }
        let question = lines.join("\n");
        let rows = |options: &[(String, String)]| -> Vec<String> {
            options
                .iter()
                .enumerate()
                .map(|(at, (_, words))| {
                    let note = field.notes.get(at).map(String::as_str).unwrap_or_default();
                    cut(&elicit::worded(words, note), room.saturating_sub(12))
                })
                .collect()
        };
        let own = field.other.as_ref().map(|(_, words)| words.clone());
        let mut pictures = form.pictures.clone();
        for pic in &field.pictures {
            if pictures.len() >= 4 {
                break;
            }
            pictures.push(pic.clone());
        }
        // A line of text that asks for a secret says so to the window, which hides what is typed and keeps the answer out of every row.
        let secret = field.secret && matches!(field.kind, Kind::Text { .. });
        let paged = self.pages(&form);
        // What the person gave to this field before, when they come back to it: its rows are picked and its words written again.
        let held = if paged { held_of(&field, &content) } else { None };
        let (held_rows, held_words) = match held {
            Some((rows, words)) => (Some(rows), words),
            None => (None, None),
        };
        let base = chat::Shape {
            head: elicit::heading(&form, at),
            step: (form.fields.len() > 1).then_some((at, form.fields.len())),
            pictures,
            secret,
            path: form.secret_to.clone().filter(|_| secret),
            later: form.later,
            paged,
            typed: held_words,
            ..chat::Shape::default()
        };
        let line_of = |words: Option<String>| chat::Shape {
            free: Some(words.unwrap_or_else(|| "Type the answer\u{2026}".to_string())),
            ..base.clone()
        };
        let (mut choice, window) = match &field.kind {
            Kind::One { options, default } => {
                let mut shown = rows(options);
                if let Some(own) = &own {
                    shown.push(format!("{own}\u{2026}"));
                }
                let mut choice = Choice::new(question.clone(), shown);
                choice.cursor = default.unwrap_or(0);
                let offers = options.iter().map(|(_, words)| words.clone()).collect();
                let shape = chat::Shape {
                    notes: field.notes.clone(),
                    pick: *default,
                    picked: held_rows.clone().unwrap_or_default(),
                    free: own.clone(),
                    ..base.clone()
                };
                (choice, (offers, shape))
            }
            Kind::Many { options, default, fewest } => {
                let mut shown = rows(options);
                if let Some(own) = &own {
                    shown.push(format!("{own}\u{2026}"));
                }
                // The boxes that the agent ticked beforehand are ticked in both cards, and sending the card as it stands sends them.
                let choice = Choice::some(question.clone(), shown, "Send".to_string()).marked_at(default);
                let offers = options.iter().map(|(_, words)| words.clone()).collect();
                // What was given to the field before is what stands ticked when it is come back to, and not the agent's ticks.
                let picked = held_rows.clone().unwrap_or_else(|| default.clone());
                // The window keeps `Continue` off until that many are ticked, where the agent says how many it must have (`minItems`).
                let fewest = fewest.map_or(0, |count| u16::try_from(count).unwrap_or(u16::MAX));
                let shape = chat::Shape { notes: field.notes.clone(), multi: true, picked, free: own.clone(), fewest, ..base.clone() };
                (choice, (offers, shape))
            }
            Kind::Yes { default } => {
                let mut choice = Choice::new(question.clone(), vec![elicit::YES.to_string(), elicit::NO.to_string()]);
                // The list begins on the answer that the agent recommends: a Return on it is what the agent would have.
                choice.cursor = usize::from(*default == Some(false));
                let shape = chat::Shape { pick: Some(choice.cursor), picked: held_rows.clone().unwrap_or_default(), ..base.clone() };
                (choice, (vec![elicit::YES.to_string(), elicit::NO.to_string()], shape))
            }
            Kind::Text { default, .. } => {
                let mut choice = if secret { Choice::secret(question.clone()) } else { Choice::text(question.clone()) };
                // The agent's default for a secret is not put in the line: it would be drawn, and sent, as if the person had typed it.
                if let Some(default) = default.as_ref().filter(|_| !secret) {
                    choice.apply(&Key::Paste(default.clone()));
                    choice.take_changed();
                }
                (choice, (Vec::new(), line_of(None)))
            }
            Kind::Number { whole, default, .. } => {
                let mut choice = Choice::text(question.clone());
                // The agent's default is on the line as it is for a line of text, to be taken as it is or mended.
                if let Some(default) = default.filter(|default| !*whole || default.fract() == 0.0) {
                    choice.apply(&Key::Paste(elicit::number_words(default)));
                    choice.take_changed();
                }
                let words = if *whole { "Type a whole number\u{2026}" } else { "Type a number\u{2026}" };
                (choice, (Vec::new(), line_of(Some(words.to_string()))))
            }
        };
        if stage == Stage::Own {
            // Words of their own are asked in the place of the list.
            let words = own.clone().unwrap_or_else(|| "Other".to_string());
            choice = Choice::text(format!("{question}\n{}", self.look.dim(&cut(&words, room.saturating_sub(4)))));
        }
        Pending { id, ask, choice, what: What::Form { form, at, content, stage }, chat_id, window: Some(window) }
    }

    /// What a window is told of an ask that waits for the user: what it asks, what it offers, what each offer of a permission does, which
    /// of how many questions of a set it is, and how many more asks wait behind it.
    pub(super) fn ask_event(&self, pending: &Pending) -> chat::Event {
        let (offers, mut shape) = match &pending.window {
            Some((offers, shape)) => (offers.clone(), shape.clone()),
            None => (pending.choice.options.clone(), chat::Shape::default()),
        };
        // What each offer of a permission does is what a window makes its buttons of (the step of a set of questions, its head and
        // whether it takes several answers were told by whoever asked: `question_pending`, `field_pending`).
        if matches!(pending.what, What::Permission) {
            shape.ways = pending.ask.offers.iter().map(|offer| offer.way.word().to_string()).collect();
            if shape.call.is_none() && !pending.ask.call.is_empty() {
                shape.call = Some(pending.ask.call.clone());
            }
            if shape.path.is_none() {
                shape.path = pending.ask.path.clone();
            }
            if shape.plan.is_none() {
                shape.plan = pending.ask.plan.clone();
            }
        }
        // A plan that is asked about by the agent's own call (Cursor Agent's `create_plan`) or that was written as a file is told as the plan of a permission is: the card has the one shape.
        if matches!(pending.what, What::Plan) && shape.plan.is_none() {
            shape.plan = pending.ask.plan.clone();
        }
        if shape.pictures.is_empty() {
            shape.pictures = pending.ask.pictures.clone();
        }
        shape.behind = self.asks.len().saturating_sub(1);
        // What a window takes is bounded (`ask_fit`): the answer of a row that is told is still the answer of the same place in the whole of the offers.
        ask_fit::fit(chat::Event::Ask {
            id: pending.chat_id,
            what: match pending.what {
                What::Permission => AskKind::Permission,
                What::Questions { .. } | What::Form { .. } | What::SignIn { .. } | What::Link { .. } => AskKind::Question,
                What::Plan => AskKind::Plan,
            },
            title: pending.ask.title.clone(),
            details: pending.ask.details.clone(),
            offers,
            shape,
        })
    }

    /// An ask was put in the queue: drawn when it is the only one, and else the one that is drawn is told that one more waits behind it
    /// (a window says `N pending` once; asks that come at once, from tools that run side by side, are all counted).
    pub(crate) fn queued(&mut self, out: &mut Vec<Out>) {
        if self.asks.len() == 1 {
            return self.draw_ask(out);
        }
        if let Some(front) = self.asks.front() {
            let told = self.ask_event(front);
            self.window(out, told);
        }
    }

    /// Shows the permission that is asked first, and says the agent waits.
    pub(super) fn draw_ask(&mut self, out: &mut Vec<Out>) {
        let Some(pending) = self.asks.front() else {
            return;
        };
        let later = Self::is_later(pending);
        let title = pending.ask.title.clone();
        let call = pending.ask.call.clone();
        let details: Vec<String> = glance(&pending.ask.details).iter().map(|detail| self.detail(detail)).collect();
        let lines = pending.choice.lines();
        // A sign-in's question says a fact and has no question mark, so what reads the screen (`menu::find`) takes for its words the top of the lines that stand together right
        // over the list: the details, the note of a way that failed, the echo of the line that began this program. It stands apart from them by an empty line.
        let apart = matches!(pending.what, What::SignIn { .. });
        let asked = self.ask_event(pending);
        // What the card was not told of the ask is said once, where the card is first drawn.
        let whole = (pending.window.as_ref().map_or(pending.choice.options.len(), |(offers, _)| offers.len()), pending.ask.title.chars().count());
        let cut = ask_fit::said(whole, &asked);
        let writes = pending.choice.is_text();
        let room = self.room();
        let writing = pending.choice.redraw(room);
        self.window(out, asked);
        if let Some(text) = cut {
            self.window(out, chat::Event::Note { text, bad: false });
        }
        self.transcript.shown_diff_of(&call);
        self.begin(out, Block::Tool, false);
        for line in details {
            self.put(out, &format!("{line}\n"));
        }
        if apart {
            self.put(out, "\n");
        }
        // The question stands out; the hint after the list is not to.
        let last = lines.len() - 1;
        for (at, line) in lines.iter().enumerate() {
            let shown = match at {
                0 => self.look.bold(line),
                at if at == last => self.look.dim(line),
                _ => line.clone(),
            };
            self.put(out, &format!("{shown}\n"));
        }
        if writes {
            // The line to write on, under the hint.
            self.put(out, &writing);
        }
        let what = first_line(&title).unwrap_or_default();
        let message = match self.asks.front().map(|pending| &pending.what) {
            Some(What::Questions { .. } | What::Form { .. } | What::SignIn { .. } | What::Link { .. }) => format!("Question: {what}"),
            Some(What::Plan) => format!("Plan: {what}"),
            _ => format!("Permission: {what}"),
        };
        // The agent does not wait for a question that it did not wait for, so the rail does not say that it does.
        if later {
            return;
        }
        self.tell(Told { state: Some(AgentState::Waiting), message: Some(message), ..Told::default() }, out);
    }

    pub(super) fn key_in_ask(&mut self, key: Key, out: &mut Vec<Out>) {
        let writes = self.asks.front().is_some_and(|pending| pending.choice.is_text());
        match key {
            Key::Ctrl('c') => return self.cancel(out),
            // A paste that matched no option is given as free-form words when the ask takes them (`Questions` with `other`, or a `Form`
            // field with `other`), and dropped otherwise; a text `Form` is settled directly so it does not depend on a later Return.
            Key::Paste(ref text) if !writes => {
                self.no_return_until = Some(self.now + PASTE_THEN_RETURN);
                let takes_words = self
                    .asks
                    .front()
                    .and_then(|pending| pending.window.as_ref())
                    .is_some_and(|(_, shape)| shape.free.is_some());
                let trimmed = text.trim();
                if takes_words && !trimmed.is_empty() {
                    self.settle(Picked::Text(trimmed.to_string()), out);
                }
                return;
            }
            Key::Paste(ref text) if writes && !text.trim().is_empty() => {
                self.no_return_until = Some(self.now + PASTE_THEN_RETURN);
                self.settle(Picked::Text(text.trim().to_string()), out);
                return;
            }
            Key::Enter if self.no_return_until.is_some_and(|until| self.now < until) => return,
            _ => {}
        }
        let room = self.room();
        let Some(pending) = self.asks.front_mut() else {
            return;
        };
        match pending.choice.apply(&key) {
            Some(picked) => self.settle(picked, out),
            None if pending.choice.take_changed() => {
                let redraw = pending.choice.redraw(room);
                self.put(out, &redraw);
            }
            None => {}
        }
    }

    /// The user chose.
    pub(super) fn settle(&mut self, picked: Picked, out: &mut Vec<Out>) {
        let Some(pending) = self.asks.pop_front() else {
            return;
        };
        if matches!(pending.what, What::Form { .. }) {
            return self.settle_form(pending, picked.into(), out);
        }
        if matches!(pending.what, What::SignIn { .. }) {
            return self.settle_sign_in(pending, picked, out);
        }
        if matches!(pending.what, What::Link { .. }) {
            return self.settle_link(pending, picked, out);
        }
        // A choice among the rows of a question is kept, and the next of the set is asked, or all of them are sent: as a pick from a window.
        if let (What::Questions { .. }, Picked::Option(chosen)) = (&pending.what, &picked) {
            let chosen = *chosen;
            return self.settle_questions_pick(pending, &[chosen], None, out);
        }
        if let (What::Questions { .. }, Picked::Text(words)) = (&pending.what, &picked) {
            let words = words.clone();
            return self.settle_questions_pick(pending, &[], Some(&words), out);
        }
        let erase = pending.choice.erase();
        self.put(out, &erase);
        self.page.fresh = true;
        let Pending { id, ask, choice, what, chat_id, window: _ } = pending;
        // What a window is told of how it was answered.
        let answered = match (&what, &picked) {
            (What::Permission, Picked::Option(at)) => (
                Some(ask.offers[*at].name.clone()),
                matches!(ask.offers[*at].way, Way::AllowOnce | Way::AllowAlways),
            ),
            (What::Permission, Picked::Dismissed) => (Some(ask.rejecting().map_or_else(|| chat::SKIPPED.to_string(), |at| ask.offers[at].name.clone())), false),
            (What::Questions { .. }, Picked::Dismissed) => (Some(chat::SKIPPED.to_string()), false),
            (What::Plan, Picked::Option(0)) => (Some("Plan accepted".to_string()), true),
            (What::Plan, Picked::Option(_)) => (Some("Plan not accepted".to_string()), false),
            (What::Plan, Picked::Dismissed) => (Some(chat::SKIPPED.to_string()), false),
            (What::Form { .. } | What::SignIn { .. } | What::Link { .. }, _) => (None, false),
            (What::Permission, _) | (What::Questions { .. }, _) | (What::Plan, _) => (None, false),
        };
        self.window(out, chat::Event::Answered { id: chat_id, label: answered.0, ok: answered.1 });
        let (answer, shown) = match what {
            What::Permission => match picked {
                Picked::Option(at) => {
                    let offer = &ask.offers[at];
                    let allowed = matches!(offer.way, Way::AllowOnce | Way::AllowAlways);
                    if matches!(offer.way, Way::RejectOnce | Way::RejectAlways) {
                        self.turned_down.push(ask.call.clone());
                    }
                    let mark = if allowed { self.look.green("\u{2713}") } else { self.look.red("\u{2717}") };
                    (selected(&ask, at), format!("  {mark} {}", offer.name))
                }
                Picked::Dismissed | Picked::Text(_) => match ask.rejecting() {
                    Some(at) => {
                        self.turned_down.push(ask.call.clone());
                        (selected(&ask, at), format!("  {} {}", self.look.red("\u{2717}"), ask.offers[at].name))
                    }
                    None => (cancelled(), format!("  {}", self.look.dim("\u{b7} not answered"))),
                },
            },
            // What is not a choice (the set is let go of) skips it all; a choice was settled above (`settle_questions_pick`).
            What::Questions { .. } => (
                json!({"outcome": {"outcome": "skipped", "reason": "the user did not answer"}}),
                format!("  {}", self.look.dim("\u{b7} not answered")),
            ),
            What::Plan => match picked {
                Picked::Option(0) => (
                    json!({"outcome": {"outcome": "accepted"}}),
                    format!("  {} {}", self.look.green("\u{2713}"), "Plan accepted"),
                ),
                Picked::Option(_) => (
                    json!({"outcome": {"outcome": "rejected", "reason": "the user did not accept it"}}),
                    format!("  {} {}", self.look.red("\u{2717}"), "Plan not accepted"),
                ),
                Picked::Dismissed | Picked::Text(_) => (cancelled(), format!("  {}", self.look.dim("\u{b7} not answered"))),
            },
            // A form is settled where it is (`settle_form`), a way to sign in (`settle_sign_in`), and a link (`settle_link`).
            What::Form { form, .. } => (form.let_go(), String::new()),
            What::SignIn { .. } | What::Link { .. } => (elicit::cancelled(), String::new()),
        };
        let _ = choice;
        out.push(Out::Agent(reply(&id, answer)));
        self.line(out, Block::Tool, &shown);
        self.on_to_the_next_ask(out);
    }

    /// What the person gave to a question of a set (`cursor/ask_question`): rows, and words of their own with them. It is kept, and the
    /// next question is asked; when it was the last, all of the set is answered once, to the window and to the agent. Nothing given is
    /// letting the set go, except on a question of several rows, where it is the answer that none of them fits (`Query::nothing`: the empty list).
    pub(super) fn settle_questions_pick(&mut self, pending: Pending, chosen: &[usize], free_text: Option<&str>, out: &mut Vec<Out>) {
        let erase = pending.choice.erase();
        self.put(out, &erase);
        self.page.fresh = true;
        let Pending { id, ask, choice: _, what, chat_id, window: _ } = pending;
        let What::Questions { queries, at, mut kept } = what else {
            return;
        };
        let query = &queries[at];
        // The files that were attached to this question go in its answer, once, whatever the answer is: what the window said last is what
        // this question has (a question that is come back to is said its files again, and says them again).
        let files = self.take_answer_files(chat_id);
        let Some(given) = query.given(chosen, free_text).or_else(|| query.nothing()) else {
            self.window(out, chat::Event::Answered { id: chat_id, label: None, ok: false });
            out.push(Out::Agent(reply(&id, json!({"outcome": {"outcome": "skipped", "reason": "the user did not answer"}}))));
            let shown = format!("  {}", self.look.dim("\u{b7} not answered"));
            self.line(out, Block::Tool, &shown);
            self.on_to_the_next_ask(out);
            return;
        };
        // The label says how many files and not where (the paths are for the agent), and the words that the agent gets end with them.
        let given = Kept { files, ..given };
        let joined = query.said(&given);
        let shown = format!(
            "  {} {}",
            self.look.green("\u{2713}"),
            self.look.dim(&format!("{}: {}", cut(&query.prompt, self.room() / 2), joined))
        );
        kept[at] = Some(given);
        // The next question is asked, and the agent waits for all of them. At the last, a question that was never given anything (the
        // person went by it) is asked first.
        // Files that were left on a question with no answer do not answer it.
        let next = if at + 1 < queries.len() { Some(at + 1) } else { kept.iter().position(|given| !given.as_ref().is_some_and(Kept::is_answer)) };
        if let Some(next) = next {
            self.line(out, Block::Tool, &shown);
            let next_pending = self.question_pending(id, &ask.call, queries, next, kept, chat_id);
            self.asks.push_front(next_pending);
            self.draw_ask(out);
            return;
        }
        // The window is told once for the whole set: what a question was answered with, or all of them, one after the other.
        // Every question of the set has an answer by now (`next` above is the first that has none), each with its own files.
        let said = if queries.len() > 1 {
            queries.iter().zip(&kept).filter_map(|(query, given)| given.as_ref().map(|given| query.said(given))).collect::<Vec<_>>().join(" \u{b7} ")
        } else {
            joined
        };
        self.window(out, chat::Event::Answered { id: chat_id, label: Some(said), ok: true });
        let answers: Vec<Value> = queries.iter().zip(&kept).filter_map(|(query, given)| given.as_ref().map(|given| query.answer(given))).collect();
        out.push(Out::Agent(reply(&id, json!({"outcome": {"outcome": "answered", "answers": answers}}))));
        self.line(out, Block::Tool, &shown);
        self.on_to_the_next_ask(out);
    }

    /// Keeps the files that the person attached to the answer of the question that waits (`Input::Attach`), all of them each time: what was
    /// kept before is replaced. Only the question at the front takes any, one that is asked alone and each of a set that is paged through
    /// (fix120, d3: the window says them just before the answer or the step that leaves the question, and `step_questions` and
    /// `settle_questions_pick` take them into what the question keeps); a window that says them for another ask is told why, once. Each file
    /// is looked at again here (it may be gone, or may have grown since it was picked) and one that is not taken is said in a note, as the
    /// window says it next to its field.
    pub(super) fn keep_answer_files(&mut self, ask: u64, files: &[String], out: &mut Vec<Out>) {
        let a_question = self.asks.front().is_some_and(|front| front.chat_id == ask && matches!(&front.what, What::Questions { .. }));
        if !a_question {
            if self.asks.iter().any(|waiting| waiting.chat_id == ask) {
                self.window(out, chat::Event::Note { text: "files go only with the answer to a question".to_string(), bad: true });
            }
            return;
        }
        let metas: Vec<Option<std::fs::Metadata>> = files.iter().map(|path| std::fs::metadata(path).ok()).collect();
        let offers: Vec<answer_files::Offer<'_>> = files
            .iter()
            .zip(&metas)
            .map(|(path, meta)| answer_files::Offer { path, size: meta.as_ref().map(|meta| meta.len()), is_file: meta.as_ref().is_some_and(|meta| meta.is_file()) })
            .collect();
        let (kept, refused) = answer_files::admit(&[], &offers);
        if let Some(words) = answer_files::refusal_line(&refused) {
            self.window(out, chat::Event::Note { text: words, bad: true });
        }
        self.answer_files = (!kept.is_empty()).then_some((ask, kept));
    }

    /// The files that were kept for the answer of this ask, once: what is taken is gone. The files of another ask are not given.
    pub(super) fn take_answer_files(&mut self, ask: u64) -> Vec<String> {
        match self.answer_files.take() {
            Some((of, files)) if of == ask => files,
            _ => Vec::new(),
        }
    }

    /// The person goes to another question of the set that is asked (`Input::Step`): what they picked and wrote in the one they leave is
    /// kept as it is now (nothing picked puts back to nothing what was kept), and the set is asked again at `to`, with what was kept of it.
    /// Nothing goes to the agent. A step to where the set is, or for what is not asked now, keeps nothing. A step to a place that the set does not
    /// have (past its last question: the one step that the program refuses for how far it goes) is refused in a note of its own, and the files that
    /// were said just before it stay for the question that waits (fix127, r4, b377): a person who sees the note and tries again says them again, as
    /// the window does before every step and answer, and the answer that comes next takes them if nobody does, as it would have.
    pub(super) fn step_questions(&mut self, ask: u64, to: usize, chosen: &[usize], text: Option<&str>, out: &mut Vec<Out>) {
        // What the window said of files just before is for this step alone: it is taken here, so that a way out below never leaves it to be
        // given to another question (a window whose idea of the place is old says a step to where the set is, with the files of the place that it
        // thinks it is at, and they are not this question's).
        let files = self.take_answer_files(ask);
        let Some(front) = self.asks.front() else {
            return;
        };
        // The fields of a form that is paged through are stepped to as the questions of a set are, with no files (`step_form`).
        if matches!(front.what, What::Form { .. }) {
            return self.step_form(ask, to, chosen, text, out);
        }
        let What::Questions { queries, at, .. } = &front.what else {
            return;
        };
        if front.chat_id != ask {
            return;
        }
        if to >= queries.len() {
            let words = format!("the step goes past the last question: this set has {}", queries.len());
            self.answer_files = (!files.is_empty()).then_some((ask, files));
            self.window(out, chat::Event::Note { text: words, bad: true });
            return;
        }
        if to == *at {
            let told = self.ask_event(front);
            self.window(out, told);
            return;
        }
        let Some(pending) = self.asks.pop_front() else {
            return;
        };
        let erase = pending.choice.erase();
        self.put(out, &erase);
        self.page.fresh = true;
        let Pending { id, ask: standing, choice: _, what, chat_id, window: _ } = pending;
        let What::Questions { queries, at, mut kept } = what else {
            return;
        };
        // The files that were attached to the question that is left stay with it, as its rows and words do: what the window said last is
        // what it has, and the window is told them again when the question is come back to (`Shape::files`).
        kept[at] = queries[at].held(chosen, text, files);
        // Going on with an answer is answering, and the screen says so as it does for an answer; going back says nothing.
        if to > at
            && let Some(given) = kept[at].as_ref().filter(|given| given.is_answer())
        {
            let shown = format!(
                "  {} {}",
                self.look.green("\u{2713}"),
                self.look.dim(&format!("{}: {}", cut(&queries[at].prompt, self.room() / 2), queries[at].said(given)))
            );
            self.line(out, Block::Tool, &shown);
        }
        let pending = self.question_pending(id, &standing.call, queries, to, kept, chat_id);
        self.asks.push_front(pending);
        self.draw_ask(out);
    }

    /// The person goes to another field of a form that is paged through (`Input::Step`, `Shape::paged`): what the card holds of the field
    /// they leave is given to it as an answer is (a row, rows, words, or nothing when the card has nothing), and the field `to` is asked
    /// again, with what the form holds of it. Nothing goes to the agent. A step for what is not asked now, or to where the form is, keeps
    /// nothing (the field is told again); one past the last field is refused in a note, as the questions of a set are.
    fn step_form(&mut self, ask: u64, to: usize, chosen: &[usize], text: Option<&str>, out: &mut Vec<Out>) {
        let Some(front) = self.asks.front() else {
            return;
        };
        let What::Form { form, at, stage, .. } = &front.what else {
            return;
        };
        if front.chat_id != ask || !front.window.as_ref().is_some_and(|(_, shape)| shape.paged) {
            return;
        }
        if to >= form.fields.len() {
            let words = format!("the step goes past the last question: this set has {}", form.fields.len());
            self.window(out, chat::Event::Note { text: words, bad: true });
            return;
        }
        if to == *at || *stage != Stage::Field {
            let told = self.ask_event(front);
            self.window(out, told);
            return;
        }
        let first = chosen.first().copied();
        let words = text.map(str::trim).filter(|words| !words.is_empty()).map(str::to_string);
        let given = match (&form.fields[*at].kind, first, words) {
            (Kind::Text { .. } | Kind::Number { .. }, _, Some(words)) => Given::Words(words),
            (Kind::Many { .. }, _, words) if first.is_some() || words.is_some() => Given::Several { rows: chosen.to_vec(), words },
            (Kind::One { .. } | Kind::Yes { .. }, Some(row), _) => Given::Row(row),
            (Kind::One { .. }, None, Some(words)) => Given::Words(words),
            _ => Given::Nothing,
        };
        let Some(pending) = self.asks.pop_front() else {
            return;
        };
        self.settle_form_to(pending, given, Some(to), out);
    }

    /// The user said whether a link is opened. Yes is the only way that it is: the window is told to open it (where there is one), the
    /// agent is told that the person agreed, and the address stays on the screen for a terminal to follow. A no is a decline, and a question
    /// that was let go of is a cancel, as the protocol has them.
    pub(super) fn settle_link(&mut self, pending: Pending, picked: Picked, out: &mut Vec<Out>) {
        let erase = pending.choice.erase();
        self.put(out, &erase);
        self.page.fresh = true;
        let Pending { id, what, chat_id, .. } = pending;
        let What::Link { url } = what else {
            return;
        };
        let opens = matches!(picked, Picked::Option(0));
        let (answer, label, shown) = match picked {
            Picked::Option(0) => (
                elicit::agreed(),
                Some(elicit::OPEN.to_string()),
                format!("  {} {}: {url}", self.look.green("\u{2713}"), elicit::OPEN),
            ),
            Picked::Option(_) => (
                elicit::declined(),
                Some(elicit::CANCEL.to_string()),
                format!("  {} Link not opened", self.look.red("\u{2717}")),
            ),
            _ => (elicit::cancelled(), None, format!("  {}", self.look.dim("\u{b7} not answered"))),
        };
        self.window(out, chat::Event::Answered { id: chat_id, label, ok: opens });
        if opens {
            self.window(out, chat::Event::OpenUrl { url });
        }
        out.push(Out::Agent(reply(&id, answer)));
        self.line(out, Block::Tool, &shown);
        self.on_to_the_next_ask(out);
    }

    /// What is done when a question is answered: the next that waits is asked, or the work goes on.
    pub(super) fn on_to_the_next_ask(&mut self, out: &mut Vec<Out>) {
        if self.asks.is_empty() {
            // An ask that comes when no turn is open (a late one, or one that a report held back is let go after) leaves nothing at work: once it
            // is answered the rail goes back to Done, for no end of a turn would take Working away. Inside a turn, or while omp's goal goes on,
            // the agent is at work again, and is told so. A report that is let go begins a turn, and then the turn tells Working.
            let idle = self.phase == Phase::Idle && self.queue.is_empty() && !self.at_work();
            if !idle {
                let doing = self.doing.clone();
                self.tell(Told { state: Some(AgentState::Working), activity: doing, ..Told::default() }, out);
            }
            self.flush_held_wakes(out);
            if idle && self.phase == Phase::Idle {
                self.tell(Told { state: Some(AgentState::Done), ..Told::default() }, out);
            }
        } else {
            self.draw_ask(out);
        }
    }

    /// The user gave something to the field of a form that was asked: the next field is asked, or all of it is
    /// sent, or it is asked again when what was given does not do.
    pub(super) fn settle_form(&mut self, pending: Pending, given: Given, out: &mut Vec<Out>) {
        self.settle_form_to(pending, given, None, out);
    }

    /// `settle_form`, and where the card goes after it. `to` is the field that the person stepped to with the pager of a form that is paged
    /// through (`step_form`); `None` is an answer, which goes on to the next field, or at the last to the first that was left with no answer.
    /// In a form that is paged through nothing goes to the agent, and the window is not told that the form was answered, before the last field
    /// is: what was given to each field is held in what the form holds (`held_of`), and a field that is come back to is given again.
    fn settle_form_to(&mut self, pending: Pending, given: Given, to: Option<usize>, out: &mut Vec<Out>) {
        let erase = pending.choice.erase();
        self.put(out, &erase);
        self.page.fresh = true;
        let Pending { id, ask, choice, what, chat_id, window } = pending;
        let What::Form { form, at, mut content, stage } = what else {
            return;
        };
        let field = form.fields[at].clone();
        let other = field.other.as_ref().map(|(key, _)| key.clone());
        let paged = window.as_ref().is_some_and(|(_, shape)| shape.paged);
        if paged && stage == Stage::Field {
            // What the field was given before goes: what comes now is all that it has (the marks of a list that words of its own are asked
            // for next, which are in already, are what `Stage::Own` is for).
            forget(&field, &mut content);
        }
        /// What came of what was given.
        enum Step {
            /// The pager was pressed on a card with nothing picked or written: the field stays with no answer, and the card goes where it was told to.
            Empty,
            /// The field is filled in, and this is how it is told.
            Filled(String),
            /// It is asked as it was: nothing that was given fits it.
            Same,
            /// It is asked again, with this typed in, and with the reason that it did not do where the agent's bounds say it (`Field::refused`).
            Retry(String, Option<String>),
            /// It is asked again, in this stage.
            Again(Stage),
            /// A field that the agent does not require was let go of (`Skip`, Escape): it is left with no answer, and the form goes on without it.
            Skipped,
            /// The form is let go of.
            GiveUp,
        }
        // What is chosen of a list that has any number of rows, put as the words that were chosen.
        let chosen = |options: &[(String, String)], rows: &[usize]| -> (Vec<Value>, Vec<String>) {
            let mut seen = Vec::new();
            let (mut values, mut words) = (Vec::new(), Vec::new());
            for &row in rows {
                if row < options.len() && !seen.contains(&row) {
                    seen.push(row);
                    values.push(json!(options[row].0));
                    words.push(options[row].1.clone());
                }
            }
            (values, words)
        };
        let step = match (&field.kind, given, stage) {
            // A step of the pager (`to`) from a card with nothing on it is not letting go of the form.
            (_, Given::Nothing, Stage::Field) if to.is_some() => Step::Empty,
            // A field that the agent does not require, let go of, is skipped and the form goes on; one that it requires lets go of the whole form, as it did. (A Stop never comes
            // here: it ends every question that waits.)
            (_, Given::Nothing, Stage::Field) if field.optional => Step::Skipped,
            (Kind::Text { .. } | Kind::Number { .. }, Given::Nothing, _) => Step::GiveUp,
            (_, Given::Nothing, Stage::Own) => Step::Again(Stage::Field),
            (_, Given::Nothing, _) => Step::GiveUp,
            (Kind::One { options, .. }, Given::Row(row), _) if row < options.len() => {
                content.insert(field.key.clone(), json!(options[row].0));
                Step::Filled(options[row].1.clone())
            }
            // The row that is for words of their own: they are asked for.
            (Kind::One { options, .. }, Given::Row(row), Stage::Field) if field.other.is_some() && row == options.len() => {
                Step::Again(Stage::Own)
            }
            (Kind::One { .. }, Given::Words(words), _) if other.is_some() && !words.trim().is_empty() => {
                if let Some(key) = &other {
                    if key.ends_with("_note") {
                        // The row that the adapter made for it, taken out of the choices (`elicit::form_of`): `Other` or `None of the above`.
                        content.insert(field.key.clone(), json!(field.spare.as_deref().unwrap_or("Other")));
                    }
                    content.insert(key.clone(), json!(words.trim()));
                }
                Step::Filled(words.trim().to_string())
            }
            (Kind::Yes { .. }, Given::Row(row), _) if row < 2 => {
                content.insert(field.key.clone(), json!(row == 0));
                Step::Filled(if row == 0 { elicit::YES } else { elicit::NO }.to_string())
            }
            (Kind::Many { options, .. }, Given::Row(row), Stage::Field) if row == options.len() + usize::from(other.is_some()) => {
                // The row that sends what is marked.
                let marks = choice.marked().unwrap_or(&[]).to_vec();
                let rows: Vec<usize> = (0..options.len()).filter(|row| marks.get(*row) == Some(&true)).collect();
                let (values, words) = chosen(options, &rows);
                content.insert(field.key.clone(), Value::Array(values));
                if other.is_some() && marks.get(options.len()) == Some(&true) {
                    Step::Again(Stage::Own)
                } else if words.is_empty() {
                    Step::Filled("nothing".to_string())
                } else {
                    Step::Filled(words.join(", "))
                }
            }
            (Kind::Many { options, .. }, Given::Several { rows, words }, _) => {
                let (values, mut said) = chosen(options, &rows);
                content.insert(field.key.clone(), Value::Array(values));
                if let (Some(key), Some(words)) = (&other, words.as_deref().map(str::trim).filter(|words| !words.is_empty())) {
                    content.insert(key.clone(), json!(words));
                    said.push(words.to_string());
                }
                Step::Filled(if said.is_empty() { "nothing".to_string() } else { said.join(", ") })
            }
            (Kind::Many { options, .. }, Given::Words(words), Stage::Own) if other.is_some() && !words.trim().is_empty() => {
                // What was marked is in, already; words of their own are with it.
                if let Some(key) = &other {
                    content.insert(key.clone(), json!(words.trim()));
                }
                let marked: Vec<String> = match content.get(&field.key) {
                    Some(Value::Array(values)) => values
                        .iter()
                        .filter_map(Value::as_str)
                        .map(|value| options.iter().find(|(v, _)| v == value).map(|(_, words)| words.clone()).unwrap_or_else(|| value.to_string()))
                        .collect(),
                    _ => Vec::new(),
                };
                let mut said = marked;
                said.push(words.trim().to_string());
                Step::Filled(said.join(", "))
            }
            (Kind::Many { .. }, Given::Words(words), Stage::Field) if other.is_some() && !words.trim().is_empty() => {
                if let Some(key) = &other {
                    content.insert(key.clone(), json!(words.trim()));
                    content.entry(field.key.clone()).or_insert_with(|| json!([]));
                }
                Step::Filled(words.trim().to_string())
            }
            (Kind::Text { .. }, Given::Words(words), _) if !words.trim().is_empty() => match field.refused(&words) {
                Some(why) => Step::Retry(words, Some(why)),
                None => {
                    content.insert(field.key.clone(), json!(words));
                    Step::Filled(words)
                }
            },
            (Kind::Number { whole, .. }, Given::Words(words), _) => match elicit::number_of(&words, *whole) {
                Some(number) => match field.refused(&words) {
                    Some(why) => Step::Retry(words, Some(why)),
                    None => {
                        content.insert(field.key.clone(), number);
                        Step::Filled(words.trim().to_string())
                    }
                },
                None => Step::Retry(words, None),
            },
            _ => Step::Same,
        };
        let in_form = |content, stage| What::Form { form: form.clone(), at, content, stage };
        match step {
            Step::Same => {
                self.asks.push_front(Pending { id, ask, choice, what: in_form(content, stage), chat_id, window });
                self.draw_ask(out);
            }
            Step::Retry(words, why) => {
                if let Some(why) = why {
                    // As an error, which stays in the Thread; it says how many letters or which numbers, never what was typed (it may be a secret).
                    self.window(out, chat::Event::Note { text: why.clone(), bad: true });
                    let shown = format!("  {}", self.look.dim(&format!("not taken: {}", cut(&why, self.room()))));
                    self.line(out, Block::Tool, &shown);
                }
                let mut again = self.field_pending(id, form.clone(), at, content, stage, chat_id);
                again.choice.apply(&Key::Paste(words));
                again.choice.take_changed();
                self.asks.push_front(again);
                self.draw_ask(out);
            }
            Step::Again(stage) => {
                let again = self.field_pending(id, form.clone(), at, content, stage, chat_id);
                self.asks.push_front(again);
                self.draw_ask(out);
            }
            Step::GiveUp => {
                self.window(out, chat::Event::Answered { id: chat_id, label: Some(chat::SKIPPED.to_string()), ok: false });
                out.push(Out::Agent(reply(&id, form.let_go())));
                let shown = format!("  {}", self.look.dim("\u{b7} not answered"));
                self.line(out, Block::Tool, &shown);
                self.on_to_the_next_ask(out);
            }
            Step::Skipped => {
                let what = first_line(&ask.title).unwrap_or_default();
                let shown = format!("  {}", self.look.dim(&format!("\u{b7} skipped: {}", cut(&what, self.room().saturating_sub(12)))));
                // Where it goes on to: the next field, or, at the last of a form that is paged through, the first that the agent requires and that has no answer.
                let next = if at + 1 < form.fields.len() {
                    Some(at + 1)
                } else if paged {
                    form.fields.iter().position(|each| !each.optional && held_of(each, &content).is_none())
                } else {
                    None
                };
                // A field that has its own card is shut with the word that it was skipped; the one card of a form that is paged through goes on to the next field.
                if !paged {
                    self.window(out, chat::Event::Answered { id: chat_id, label: Some(chat::SKIPPED.to_string()), ok: false });
                }
                if let Some(next) = next {
                    self.line(out, Block::Tool, &shown);
                    let chat_id = if paged { chat_id } else { self.next_ask() };
                    let next = self.field_pending(id, form, next, content, Stage::Field, chat_id);
                    self.asks.push_front(next);
                    self.draw_ask(out);
                    return;
                }
                // The last field: what was given to the others is the answer, and a form that was given nothing at all is let go of, as one that is dismissed is.
                if content.is_empty() {
                    if paged {
                        self.window(out, chat::Event::Answered { id: chat_id, label: Some(chat::SKIPPED.to_string()), ok: false });
                    }
                    out.push(Out::Agent(reply(&id, form.let_go())));
                    let shown = format!("  {}", self.look.dim("\u{b7} not answered"));
                    self.line(out, Block::Tool, &shown);
                    self.on_to_the_next_ask(out);
                    return;
                }
                if paged {
                    let said: Vec<String> = form.fields.iter().filter_map(|each| said_of(each, &content)).collect();
                    self.window(out, chat::Event::Answered { id: chat_id, label: Some(said.join(" \u{b7} ")), ok: true });
                }
                out.push(Out::Agent(reply(&id, form.filled(content))));
                self.line(out, Block::Tool, &shown);
                self.on_to_the_next_ask(out);
            }
            Step::Empty => {
                let next = self.field_pending(id, form, to.unwrap_or(at), content, Stage::Field, chat_id);
                self.asks.push_front(next);
                self.draw_ask(out);
            }
            Step::Filled(words) => {
                // A secret goes to the agent, in the reply below, and nowhere else: the window's line, the screen and all that is kept of the Thread
                // say that it was given and never what it was (`chat::KEPT_PRIVATE`).
                let words = if field.secret && matches!(field.kind, Kind::Text { .. }) { chat::KEPT_PRIVATE.to_string() } else { words };
                if !paged {
                    self.window(out, chat::Event::Answered { id: chat_id, label: Some(words.clone()), ok: true });
                }
                let what = first_line(&ask.title).unwrap_or_default();
                let shown = format!(
                    "  {} {}",
                    self.look.green("\u{2713}"),
                    self.look.dim(&format!("{}: {}", cut(&what, self.room() / 2), cut(&words, self.room() / 2)))
                );
                if paged {
                    // The card goes where the pager said, or to the next field, or at the last to the first that was left with no answer.
                    let next = to.or_else(|| {
                        if at + 1 < form.fields.len() { Some(at + 1) } else { form.fields.iter().position(|each| !each.optional && held_of(each, &content).is_none()) }
                    });
                    if let Some(next) = next {
                        // Going on with an answer is answering, and the screen says so as it does for an answer; going back says nothing.
                        if to.is_none_or(|to| to > at) {
                            self.line(out, Block::Tool, &shown);
                        }
                        let next = self.field_pending(id, form, next, content, Stage::Field, chat_id);
                        self.asks.push_front(next);
                        self.draw_ask(out);
                        return;
                    }
                    // The window is told once for the whole form: what each field was answered with, one after the other.
                    let said: Vec<String> = form.fields.iter().filter_map(|each| said_of(each, &content)).collect();
                    self.window(out, chat::Event::Answered { id: chat_id, label: Some(said.join(" \u{b7} ")), ok: true });
                    out.push(Out::Agent(reply(&id, form.filled(content))));
                    self.line(out, Block::Tool, &shown);
                    self.on_to_the_next_ask(out);
                    return;
                }
                if at + 1 < form.fields.len() {
                    // The next field is asked, and the agent waits for all of them.
                    self.line(out, Block::Tool, &shown);
                    let chat_id = self.next_ask();
                    let next = self.field_pending(id, form, at + 1, content, Stage::Field, chat_id);
                    self.asks.push_front(next);
                    self.draw_ask(out);
                    return;
                }
                out.push(Out::Agent(reply(&id, form.filled(content))));
                self.line(out, Block::Tool, &shown);
                self.on_to_the_next_ask(out);
            }
        }
    }
}
