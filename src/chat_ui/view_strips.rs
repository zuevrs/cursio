use super::*;
use super::door::{Door, FirstLine};
use crate::design::{Form, Shaped};
use crate::reasons::{Reason, Spot};

/// The lines that wait, taken by hand (b2065): the grip, the blue line of the landing, the move.
pub(in crate::chat_ui) mod queue_drag;
/// The keyboard among the lines that wait: Up from the field, the arrows, and the keys that act on the line that is lit.
pub(in crate::chat_ui) mod queue_walk;
/// The lines that wait, combined into one before they are sent and split apart again.
pub(in crate::chat_ui) mod queue_join;

/// What the pill over the field says of a link that is made again (`reconnecting`, with the second line of its wait once it is old enough) and of a server that is gone for good, which is no link that is
/// picked up again: it says the one thing that brings the Thread back, where a pill that only said `Disconnected` left the person to guess it.
pub(super) fn link_words(reconnecting: bool, still: Option<crate::wait_ladder::Still>) -> String {
    match (reconnecting, still) {
        (true, Some(still)) => tr_f!("Reconnecting\u{2026} {took}", took = crate::elapsed::took_secs(still.secs)),
        (true, None) => tr!("Reconnecting\u{2026}").to_string(),
        (false, _) => tr!(crate::chat_states::LOST_WAY_BACK).to_string(),
    }
}

impl ChatView {
    // ---- the line under the messages

    /// Where the agent's list of to-dos is drawn: once (`strip::todos_at`). It is the plan's steps said again, or it says more; and the plan is
    /// pinned over the field or not. What is read is the log's, not what is on screen, so the decision does not move as the thread scrolls. The
    /// plan that the list is compared with is the one of the turn that told it (`ChatLog::plan_of_todos`), not the last of the whole Thread, and
    /// a list of an older turn is not said while the plan of the turn that goes on is at work.
    pub(super) fn todos_at(&self, cx: &App) -> strip::TodosAt {
        let Some(log) = self.terminal.read(cx).chat().filter(|log| !log.todos.is_empty()) else {
            return strip::TodosAt::Nowhere;
        };
        let live = log.todos_from == log.run_start();
        let plan_at_work = chat_tools::strip(&log.items, log.history, log.working.is_some()).is_some();
        let at = strip::todos_at(log.plan_of_todos(), &log.todos, live, plan_at_work);
        // The settings may leave the drawer out (`sticky_todos`): the list is then drawn nowhere, as it is where the agent has told none.
        if at == strip::TodosAt::Drawer && !self.sticky_todos { strip::TodosAt::Nowhere } else { at }
    }

    /// The two cards that stick to the top of a Thread, as the settings tell a Thread that is open (`sticky_prompt`: the card of the message that the answer is for; `sticky_todos`: the drawer of the
    /// agent's to-dos): what is drawn changes at once, with no restart.
    pub fn set_sticky_cards(&mut self, prompt: bool, todos: bool, cx: &mut Context<Self>) {
        if (self.sticky_prompt, self.sticky_todos) == (prompt, todos) {
            return;
        }
        (self.sticky_prompt, self.sticky_todos) = (prompt, todos);
        cx.notify();
    }

    /// Whether the two cards stick to the top of this Thread, as the window last told it: what the tests of the window around it read. Only those tests ask: a method that nobody calls
    /// in a build without them is a fault of `clippy -D warnings`.
    #[cfg(all(test, feature = "offscreen"))]
    pub fn sticks(&self) -> (bool, bool) {
        (self.sticky_prompt, self.sticky_todos)
    }

    /// Whether the first row in sight is of the turn that told the list of to-dos, so that the drawer is where that turn is and under the message
    /// that sticks for it, and not under the message of an older turn that the list was scrolled to (`ChatLog::todos_from`). Where no row has been
    /// drawn yet it is taken as so, as the drawer was always there.
    fn todos_are_in_sight(&self, cx: &App) -> bool {
        let Some(log) = self.terminal.read(cx).chat() else { return false };
        let Some(first) = self.spans.borrow().first_in_sight() else { return true };
        log.run_of(first).is_some_and(|run| run.start == log.todos_from)
    }

    /// Whether a row that is in sight is the agent at work and says so itself, by its own shimmer (say it once): the last word of the conversation is a thought that has a
    /// row, or a call goes on and its row is drawn, as a row of its own or inside a run that is open. The line under the rows then keeps quiet (`Facts::carried`), because
    /// the eye is already on the row that moves. A call inside a run that a person shut has no row in sight (the fold line says how many, not which), and a thought that
    /// the Thread is set not to show has none either, so for those the line says what the agent does, as it always did.
    pub(super) fn row_tells_the_work(&self, log: &crate::chat::ChatLog) -> bool {
        let items = &log.items;
        let at = match items.last() {
            Some(Item::Thought(_)) => items.len() - 1,
            _ => match live_line::running_call_at(items) {
                Some(at) => at,
                None => return false,
            },
        };
        let Some(slot) = self.slots.get(at) else { return false };
        match slot.shown {
            Shown::Plain => true,
            Shown::Run(_) => self.run_open(at, slot.shut),
            Shown::Inside(first) => self.run_open(first, slot.shut),
            Shown::Hidden => false,
        }
    }

    /// Whether the agent takes the steering and the cancelling of its subagents that this window sends (`Event::Steerable`).
    pub(super) fn can_steer_subagents(&self, cx: &App) -> bool {
        self.terminal.read(cx).chat().is_some_and(|log| log.can_steer_subagents)
    }

    /// Whether the agent keeps what its helpers said in a file that its program reads (`Event::ReadsHelpers`): the card of a helper that is over has the chip
    /// `Transcript` for it, with no Steer or Cancel, which only omp takes.
    pub(super) fn reads_helpers(&self, cx: &App) -> bool {
        self.terminal.read(cx).chat().is_some_and(|log| log.reads_helpers)
    }

    /// What the plan over the field says, and its card. The plan of the turn is pinned while the agent is at it and it has steps to take
    /// (`chat_tools::strip`), and only while the card of the plan in the thread is out of sight (`strip_wants`; an open card stays while the bar of the find lights its steps); a goal stays for as long as the agent has
    /// one, so with no plan it is the goal alone. Since build125 the plan is a chip of the row over the field (`Plan 3/7`, or `Goal`) and this is its
    /// card, which holds what the strip held: the goal first, and under it the plan with how far it has come and which step is at work, open to all of it
    /// (`rich::plan_strip`). The card is made only when it is `open`; what the chip says is always asked, as the strip was. While the tray of the to-dos is up (a list that says more
    /// than the steps) the plan has no chip: the tray says how far the work has come, and the plan is said once.
    pub(super) fn plan_strip(&mut self, open: bool, cx: &mut Context<Self>) -> foot_chips::PlanLook {
        let at = self.todos_at(cx);
        let (found, goal) = self.terminal.read(cx).chat().map_or((None, None), |log| {
            let found = chat_tools::strip(&log.items, log.history, log.working.is_some()).and_then(|strip| match log.items.get(strip.item) {
                Some(Item::Plan(steps)) => Some((strip, steps.clone())),
                _ => None,
            });
            (found, log.goal.clone())
        });
        // The steps that say what the find looks for, by their place: the card lights them (the bar shut, or asking nothing, lights none), and the find is told which they are at every frame, so that its
        // walk goes on to them after the last row (Enter, F3, Command-G) and a step that is not drawn is no stop of it.
        let lit: Vec<usize> = found
            .as_ref()
            .filter(|_| open)
            .map_or_else(Vec::new, |(_, steps)| steps.iter().enumerate().filter(|(_, step)| self.find.lights(&step.what)).map(|(at, _)| at).collect());
        // A list that says more than the plan's steps has the tray at the top of the thread while the plan is at work (`todos_drawer`), and it says how far the work has come: the plan's
        // chip is not drawn beside it. A card that is open stays while the bar lights its steps, with the plan's own row in sight too: the walk goes on through
        // those steps, and the card that left with its chip as the walk passed that row would have taken them away (a card that is shut is not brought back by this).
        let tray_up = at == strip::TodosAt::Drawer;
        let wanted = found.as_ref().is_some_and(|(strip, _)| {
            let card_in_view = self.spans.borrow_mut().watch(strip.item);
            strip::strip_wants(card_in_view && lit.is_empty(), true, false).plan && !tray_up
        });
        let found = found.filter(|_| wanted);
        let facts = found.as_ref().and_then(|(strip, _)| foot_row::PlanFacts::at(strip.done, strip.of));
        let has_goal = goal.is_some();
        let goal = goal.map(|goal| strip::GoalWords::of(&goal));
        self.find.plan_lights(lit.clone());
        let walk = self.find.on_plan();
        if found.is_none() || !open {
            forget_named("plan-toggle");
            forget_named("plan-steps");
            forget_named("plan-reveal");
            forget_named("plan-step-lit-");
            forget_named("plan-step-hit-");
        }
        if (found.is_none() && goal.is_none()) || !open {
            forget_named("plan-strip");
            forget_named("chat-goal-");
        }
        let card = (open && (found.is_some() || goal.is_some())).then(|| {
            let view = cx.entity().downgrade();
            let goal = goal.map(|words| rich::goal_row(&words, self.theme, &self.mono, &view));
            let plan = found.as_ref().map(|(strip, steps)| rich::PlanParts { strip, steps, open: true, lit: &lit, walk });
            rich::plan_strip(goal, plan, self.theme, &view)
        });
        foot_chips::PlanLook { facts, goal: has_goal, card }
    }

    /// A press on the head of the plan in its card shuts the card, and so does its key (`⌥⌘L`): it opens the card where the row has the plan's chip.
    /// What was chosen is not kept: a card that is shut is shut.
    pub(super) fn toggle_strip(&mut self, cx: &mut Context<Self>) {
        // Where the to-dos have the tray at the top the plan has no chip, and the key that was the plan's opens and shuts that tray.
        if self.todos_at(cx) == strip::TodosAt::Drawer {
            self.toggle_todos(cx);
            return;
        }
        // With neither a plan nor a goal there is no chip and no card to open: the key says so, and what it leaves is a card that is shut, so that the next plan does not come up open on it.
        if !self.has_plan_or_goal(cx) {
            if self.pills.foot.hold.is_open(foot_row::Kind::Plan) {
                self.pills.foot.hold.close();
                cx.notify();
            }
            self.quiet_once(Reason::NoPlanToShow.at(Spot::Note), cx);
            return;
        }
        self.foot_toggle(foot_row::Slot::Chip(foot_row::Kind::Plan), cx);
    }

    /// Whether the Thread has a plan that is at work or a goal: what the chip of the plan over the field, and the card behind it, are made of (`plan_strip`).
    fn has_plan_or_goal(&self, cx: &App) -> bool {
        self.terminal.read(cx).chat().is_some_and(|log| {
            log.goal.is_some()
                || chat_tools::strip(&log.items, log.history, log.working.is_some()).is_some_and(|strip| matches!(log.items.get(strip.item), Some(Item::Plan(_))))
        })
    }

    /// Toggles the Phases & Todos drawer (`chat-todos-drawer`) between expanded and collapsed.
    pub(crate) fn toggle_todos(&mut self, cx: &mut Context<Self>) {
        self.set_todos_open(!self.todos_open);
        cx.notify();
    }

    /// Opens or shuts the drawer of to-dos. Where motion is wanted a drawer that shuts keeps its body for as long as the move takes, so
    /// that the body can go the way it came (the drawer is looked at as a disclosure, see `todos_drawer`).
    pub(super) fn set_todos_open(&mut self, open: bool) {
        self.moves.get_mut().touched("todos", widgets::now());
        self.todos_open = open;
    }

    /// Steers a subagent from its row of the roster (`chat-subagent-steer-{id}`), for an agent that takes it (`Event::Steerable`). With nothing
    /// written the field is given the start of the words (`Steer explore#a-1: `) and the caret goes to its end: nothing is sent, and no
    /// note says that something was. With words written, they are sent to the subagent, once, as the steering of that subagent: they are
    /// not also said to the agent, whose turn they are not.
    pub(crate) fn steer_subagent(&mut self, id: String, agent: String, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_steer_subagents(cx) {
            return;
        }
        let draft = self.composer.read(cx).value().to_string();
        match strip::steering(&draft, &agent, &id) {
            strip::Steering::Ask(start) => {
                self.composer.update(cx, |input, cx| {
                    input.set_value(start.clone(), window, cx);
                    input.set_cursor_position(end_of(&start), window, cx);
                    input.focus(window, cx);
                });
                self.empty = false;
                self.draft_edited = true;
                self.draft_save_now(cx);
            }
            strip::Steering::Send(message) => {
                if self.tell(&chat::Input::SteerSubagent { id, message }, cx) {
                    self.clear_field(window, cx);
                }
            }
        }
        cx.notify();
    }

    /// Cancels a running subagent from its row (`chat-subagent-cancel-{id}`, or the Stop of its card in the thread), for an agent that takes
    /// it (`Event::Steerable`). The row shows it stopped, and the note says so, once the cancel was sent: a link that is down sends nothing, and
    /// then the chat says that, and the subagent is still at work.
    pub(crate) fn cancel_subagent(&mut self, id: String, agent: String, cx: &mut Context<Self>) {
        if !self.can_steer_subagents(cx) {
            // An agent that stops one helper by the helper's own session (`Subagent::can_stop`) is asked, and the row says `Stopping` until the agent says the end: nothing is shown stopped before that.
            let stoppable = self.terminal.read(cx).chat().is_some_and(|log| log.subagents.iter().any(|row| row.id == id && row.can_stop && row.task_type.is_none() && !row.stopping));
            if stoppable {
                self.tell(&chat::Input::StopTask { id }, cx);
                cx.notify();
            }
            return;
        }
        if self.tell(&chat::Input::CancelSubagent { id: id.clone() }, cx) {
            self.cancelled_subagents.insert(id.clone());
            // That it was stopped is what the person asked for, not a failure: a plain note.
            self.terminal.update(cx, |terminal, cx| terminal.note_plainly(&tr_f!("Stopped subagent {agent}#{id}", agent = agent, id = id), cx));
        }
        cx.notify();
    }

    /// Reads the words of a helper that is over out of the file of it, from the chip `Transcript` of its card (`chat-subagent-transcript-{id}`), for an
    /// agent that has such a file (`Event::Steerable`: omp's bridge; `Event::ReadsHelpers`: Claude Code's). It only asks: the words come as rows of the card, and
    /// a link that is down sends nothing, and then the chat says that and the chip stays.
    pub(crate) fn read_helper(&mut self, id: String, card: String, cx: &mut Context<Self>) {
        if !self.can_steer_subagents(cx) && !self.reads_helpers(cx) {
            return;
        }
        self.tell(&chat::Input::ReadHelper { id, card }, cx);
        cx.notify();
    }

    /// Sends a goal lifecycle command (`pause`, `resume`, `drop`, `create`) to the agent (`chat-goal-pause`, `chat-goal-resume`, `chat-goal-clear`).
    pub(crate) fn goal_op(&mut self, op: &str, objective: Option<String>, cx: &mut Context<Self>) {
        // A command that did not go says so, as anything said to the agent does (`tell`): the line of the goal does not look as if it had.
        self.tell(&chat::Input::Goal { op: op.to_string(), objective }, cx);
        cx.notify();
    }

    /// How much room the list keeps at its top for the tray of to-dos (`chat-todos-drawer`): the room of its head, and the room of its rows as far as it is open, going out and in with the
    /// move that opens and shuts it (`motion::Disclosures::way`), so that what is under the tray is moved down by it as it opens, and moves back up as it shuts, and no line of it is
    /// ever under the tray. None where there is no tray.
    pub(super) fn todos_room(&self, cx: &App) -> f32 {
        if self.todos_at(cx) != strip::TodosAt::Drawer {
            return 0.0;
        }
        // The change is looked at here as well as where the tray is drawn: the room needs the move before the list is built, and a second look at the same instant changes nothing.
        let _ = self.looked("todos", self.todos_open, widgets::Tempo::DRAWER);
        let rows = self.terminal.read(cx).chat().map(|log| rich::todo_tray::rows(&log.todos)).unwrap_or_default();
        let way = self.moves.borrow().way("todos", self.todos_open, widgets::Tempo::DRAWER, widgets::now());
        TODOS_ROOM + way * rich::todo_tray::body_height(&rows)
    }

    /// The tray of the agent's to-dos at the top of the thread (`chat-todos-drawer`), where `ChatLog.todos` is not said by the plan (`todos_at`): the list is drawn once.
    pub(super) fn todos_drawer(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        if self.todos_at(cx) != strip::TodosAt::Drawer || !self.todos_are_in_sight(cx) {
            forget_named("chat-todos-");
            forget_named("chat-todo-");
            return None;
        }
        let phases = self
            .terminal
            .read(cx)
            .chat()
            .map(|log| log.todos.clone())
            .unwrap_or_default();
        let moving = self.looked("todos", self.todos_open, widgets::Tempo::DRAWER);
        if !self.todos_open && moving.is_none() {
            forget_named("chat-todo-");
        }
        let roomy = self.thread_width().is_none_or(|width| width >= rich::todo_tray::WORDS_FROM);
        Some(rich::todo_tray::drawer(&phases, self.todos_open, moving, roomy, self.theme, &self.mono, &cx.entity().downgrade()))
    }

    /// The lines that wait for their turn: those of the Thread, and after them what waits for the agent to come up (`held`); how many are the
    /// Thread's own, whose lines have `Send now`.
    pub(super) fn queued_lines(&self, cx: &App) -> (Vec<(usize, String, Vec<String>)>, usize) {
        let mut rows: Vec<(usize, String, Vec<String>)> = self
            .terminal
            .read(cx)
            .chat()
            .map(|log| {
                if self.render_summary.told == log.told && self.render_summary.len == log.items.len() {
                    self.render_summary.queued_rows.clone()
                } else {
                    log.items
                        .iter()
                        .enumerate()
                        .filter_map(|(ix, item)| match item {
                            Item::User { text, queued: true, files } => Some((log.queue_place(ix), text.clone(), files.clone())),
                            _ => None,
                        })
                        .collect()
                }
            })
            .unwrap_or_default();
        // What waits for the agent to come up stands after what the engine holds, in the same look (`held`): its rows have no `Send now`, for
        // there is no turn to be put before.
        let first_held = rows.len();
        rows.extend(self.held_rows(first_held, cx));
        (rows, first_held)
    }

    /// Whether the line with these words still waits at `place`, as the strip lists the lines now. A menu that was opened, or a hand that took a line, names the place that the line had
    /// then, and the queue goes on under it (the agent takes its first line to run it, or the program moves two of them): the place is another line's by then, or nobody's, and what is
    /// done from it is done to the wrong line.
    pub(super) fn still_waits_at(&self, place: usize, text: &str, files: &[String], cx: &App) -> bool {
        self.queued_lines(cx).0.get(place).is_some_and(|(_, words, paths)| words == text && paths == files)
    }

    /// What the message that waits for room waits for, in words: how many Threads work and how many the limit lets (`ChatLog::work_wait`, told by the program of the
    /// pane while the Thread is held back by the limit on how many work at once). None where nothing waits for room.
    pub(super) fn room_words(&self, cx: &App) -> Option<String> {
        let wait = self.terminal.read(cx).chat().and_then(|log| log.work_wait)?;
        Some(tr_f!("Waiting for room \u{b7} {working} of {limit} working", working = wait.working, limit = wait.limit))
    }

    /// Follow-up messages that wait for their turn while the agent works: the card of the chip `Queue`, the Thread's one card (`thread_card`) on the field's seat: its
    /// head says that they wait (`Queued`, the count is the chip's) and a row for each message says it in one cut line, with a mark, the number of files it carries, and at its right `Steer` (or
    /// `Send now` where the agent starts it as a new turn) in the quiet words; while the pointer or the keyboard is on the row, the menu of the row and the quiet `×` that takes it
    /// back show too. The lines that left (`motion::Queue`) are kept for the time of their going.
    pub(super) fn queued_strip(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        use super::thread_card::{self, Head, Row, Seat, ThreadCard};
        let theme = self.theme;
        let view = cx.entity().downgrade();
        let (rows, first_held) = self.queued_lines(cx);
        // The line that the keyboard is on, where it walks them (`queue_walk`).
        let lit = self.queue_lit(&rows);
        // What the program told of each line it holds, and which of them are picked to be combined (`queue_join`).
        let names = self.queue_names(cx);
        let picked_ids = self.queue_picked(cx);
        let picked_rows: Vec<usize> = (0..first_held).filter(|n| names.get(*n).cloned().flatten().is_some_and(|fact| picked_ids.contains(&fact.id))).collect();
        let pick_card = self.queue_pick_card(&rows, &picked_rows, cx);
        // Where the Thread is narrow a combination says only how many messages it holds, and leaves the room to its words.
        let roomy = self.narrow_class() >= narrow::Class::Wide;
        let summaries: Vec<String> = rows.iter().map(|(_, text, files)| queued_summary(text, files.len())).collect();
        let mut gone = self.queue_moves.borrow_mut().look(&summaries, widgets::now(), widgets::moves()).to_vec();
        if rows.is_empty() && gone.is_empty() {
            forget_named("chat-queued-strip");
            return None;
        }
        let total = rows.len();
        let all_gone = rows.is_empty();
        // `Move to side` is in the menu of a line where this Thread may be asked something on the side and none is open (`queue_to_side`).
        let side_ok = !self.side_is_open() && self.side_offer(cx).is_ok();
        let send_now_tip = send_ways::queue_send_tip(self.queue_send, self.terminal.read(cx).chat().and_then(|log| log.send_now_tip()));
        // A steer that came back says so over the line it is about, in the words of the note that the Thread has of it (`ChatLog::steer_back_for`).
        let back = rows.first().and_then(|(_, text, _)| self.terminal.read(cx).chat().and_then(|log| log.steer_back_for(text).map(str::to_string)));
        let mut entries: Vec<AnyElement> = rows
            .into_iter()
            .enumerate()
            .map(|(n, (place, text, files))| {
                // Its name, if the program gave it one, and how it stands in the pick: a line that waits for the agent to come up is the window's own and is combined with none.
                let fact = names.get(n).cloned().flatten().filter(|_| place < first_held);
                // A combination says each of its messages in its line, and not the first alone.
                let summary = match fact.as_ref().is_some_and(|fact| fact.parts >= 2) {
                    true => queue_join::combined_summary(&text, files.len()),
                    false => queued_summary(&text, files.len()),
                };
                let carried = queued_files(&text, files.len());
                let picked = fact.as_ref().is_some_and(|fact| picked_ids.contains(&fact.id));
                let join = fact.as_ref().map(|fact| queue_join::MenuJoin { id: fact.id, parts: fact.parts, edited: fact.edited, picked });
                let combined = fact.as_ref().filter(|fact| fact.parts >= 2).map(|fact| queue_join::combined_figure(fact.parts, roomy));
                let target = std::rc::Rc::new(super::cards::QueueTarget {
                    owner: self.who_now(cx),
                    id: fact.as_ref().map(|fact| fact.id),
                    local: place >= first_held,
                    files: files.clone(),
                });
                let menu = queue_menu(n, place, total, first_held, text.clone(), target.clone(), side_ok, join, &view);
                // What the hand takes: the line as the Thread has it, and the words that the card at the pointer says.
                let (drag_text, drag_words) = (text.clone(), summary.clone());
                // The one next thing is said at rest, in the quiet words; a menu for the rest and the way back show when the pointer is on the row or the keyboard is among them.
                let shown: Vec<AnyElement> = (place < first_held).then(|| send_now_button(("queue-send-now", n), place, text.clone(), target.clone(), send_now_tip, theme, &view)).into_iter().collect();
                let ways: Vec<AnyElement> = [
                    Some(
                        named(
                            div().flex_none().child(widgets::list_button(
                                ("queue-more-list", n),
                                icon_button(("queue-more", n), assets::MORE, theme, cx),
                                Anchor::BottomRight,
                                menu,
                                widgets::tip(tr!("More"), None, None, theme),
                            )),
                            move || format!("queue-more-{n}"),
                        )
                        .into_any_element(),
                    ),
                    Some(take_back_button(n, place, text, target, theme, &view, cx)),
                ]
                .into_iter()
                .flatten()
                .collect();
                let sign = if picked { queue_join::picked_sign(n, theme) } else { queue_drag::sign(n, theme) };
                let row = Row::new(("queued-row", n)).sign(sign).quiet().name(summary).mark(format!("chat-queued-row-{n}"));
                // It is lit as a line under the pointer is, with its menu and its cross showing.
                let row = if lit == Some(n) { row.lit(true).mark("chat-queue-lit") } else { row };
                let row = if picked { row.medium().mark(format!("chat-queue-picked-{n}")) } else { row };
                // What it carries besides its words, where it carries something: how many messages it was made of and the files, in the figures' place at the right.
                let carries: Vec<String> = combined.into_iter().chain(carried).collect();
                let row = match carries.is_empty() {
                    false => row.figures(div().flex_none().text_size(px(thread_card::FIGURE)).text_color(dim(theme)).child(SharedString::from(carries.join(" \u{b7} ")))),
                    true => row,
                };
                let row = row.shown(shown).ways(ways, self.group_handle(&format!("queued-ways-{n}"), cx)).element(Seat::Field, theme, false);
                self.queue_line(n, place, queue_drag::group(place, first_held, total), &drag_text, files, &drag_words, fact.map(|fact| fact.id), picked, row, cx)
            })
            .collect();
        // A line that left is put back where it stood, to shrink and clear away there while the lines under it come up.
        gone.sort_by_key(|line| line.at);
        for line in &gone {
            let row = motion::gone_row(line, theme);
            entries.insert(line.at.min(entries.len()), row);
        }
        // The head names what the card holds; the count is the chip's under it (`Queue 2`), said once.
        let head = Head::new(("queued", 0), tr!("Queued")).mark("chat-queued-head");
        let note = back.map(|words| {
            let (first, rest) = words.split_once('\n').map_or((words.as_str(), ""), |(first, rest)| (first, rest));
            let lines = div().w_full().px(px(thread_card::SIDE)).pb(px(S1)).text_size(px(thread_card::FIGURE)).line_height(px(thread_card::LINE));
            named(
                lines.child(div().text_color(red(theme)).child(SharedString::from(first.to_string()))).children((!rest.is_empty()).then(|| div().text_color(dim(theme)).child(SharedString::from(rest.to_string())))),
                || "chat-queue-steer-back".to_string(),
            )
        });
        // A message that waits for room says what it waits for, in the quiet words over the first line (`room_words`).
        let room = self.held.first().and_then(|row| held::queue_change(&row.owner, &self.who_now(cx))).map(str::to_string).or_else(|| self.room_words(cx)).map(|words| {
            let line = div().w_full().px(px(thread_card::SIDE)).pb(px(S1)).text_size(px(thread_card::FIGURE)).line_height(px(thread_card::LINE)).text_color(dim(theme));
            named(line.child(SharedString::from(words)), || "chat-queue-room".to_string())
        });
        let card = ThreadCard::new(Seat::Field, theme).named("chat-queued-strip").head(head).parts(note).parts(room).parts(pick_card).parts(entries).frame();
        // When the last line has left there is nothing for the card to hold: it clears with it.
        let card = widgets::eased(all_gone, card, "chat-queued-strip-gone", widgets::Tempo::LEAVE.time, |card, done| {
            card.opacity(1.0 - widgets::Tempo::LEAVE.curve.at(done))
        });
        // The keys of the lines are the card's, through the handle that the keyboard is held with while they are walked (`queue_walk`).
        Some(self.queue_keyed(card.into_any_element(), cx))
    }

    /// The way out of the newest turn that failed, as a card over the field (his A942, as Cursor and T3 Code have it), the Thread's one card (`thread_card`) on the
    /// field's seat, which follows the width of the pane as the card of the queue does. The head is the mark of the failure (the amber of waiting where it is a limit),
    /// the sentence, how long the turn ran in the quiet words, and the cross that puts the card away. Under it is what the program said, three lines of it in the quiet
    /// ink and `more` where it runs on. The foot is the way out as the line of the turn used to draw it (`failure_ways`): the first button raised, the second where the
    /// failure has one, and `Copy request ID` as a quiet word at the left where the service gave an id. The line of the turn has no button, and says none of this while the card
    /// stands (b3988): the failure is said once, by the card.
    /// It is there for the newest failed turn only (`ChatLog::retry`: a message sent takes it away), is put away by its cross until the next failure
    /// (`error_dismissed`), and gives way to a card that a chip opens (`foot`).
    pub(super) fn error_card(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        use super::thread_card::{self, Foot, Head, Seat, ThreadCard};
        let theme = self.theme;
        let (row, words, secs, who, model_setting) = {
            let log = self.terminal.read(cx).chat()?;
            let row = log.retry()?.row;
            // A press on its way out (`Try again`, `Switch account` that carries on) has said the question, and the card has done what it was for until the agent takes it up.
            if self.retry_said == Some((row, log.items.len())) {
                return None;
            }
            let Some(Item::Footer { how: How::Failed, words, secs }) = log.items.get(row) else { return None };
            let model_setting = log.settings.iter().find(|s| s.category == "model" || s.id == "model").cloned();
            (row, words.clone(), *secs, log.author_of(row).to_string(), model_setting)
        };
        if self.error_dismissed.as_ref().is_some_and(|(at, said)| *at == row && *said == words) {
            return None;
        }
        let view = cx.entity().downgrade();
        let ways = failure_ways(self, row, &words, &who, model_setting, theme, &view, cx);
        let (icon, danger) = failure_mark(&words, theme);
        let expanded = self.is_open(&format!("err-{row}"), false);
        let mut head = Head::new(("chat-error-card", row), ways.plain.line.clone())
            .sign(glyph(icon, 12.0, danger))
            .title_ink(theme.text)
            .actions([dismiss_error_button(row, theme, &view, cx)]);
        if let Some(after) = chat_states::after_words(secs) {
            head = head.note(after);
        }
        // What the program said, as it said it: the room of its words is the card's, less what the card and its parts keep at each side.
        let details = &ways.plain.details;
        let said = (!details.is_empty()).then(|| {
            let pane = self.rail.read(cx).room().map_or(column_guess(), |(pane, _)| pane).min(column_cap());
            let width = pane - 2.0 * self.column_margin() - 2.0 * (thread_card::ROOM + thread_card::SIDE);
            // What a service said in a sentence is read in the window's own face, as the plain second line of Cursor's card is (b2587); what is a dump of it (a trace, a
            // record, a path) stays in the mono one.
            let sentence = chat_states::reads_as_a_sentence(details);
            // A cause that the title names is said once, by the title, and what the program said of it stands behind `more` as the line of the turn has it; where the title
            // can only say that the agent stopped, the program's words are all there is and stay on show.
            let named_cause = crate::thread_states::known_failure_line(&words).is_some();
            let long = named_cause || if sentence { sentence_needs_more(details, width) } else { details_need_more(details, width) };
            let text = div()
                .id(("chat-error-card-text", row))
                .w_full()
                .min_w_0()
                .text_size(px(THREAD_META - 0.5))
                .line_height(px(ERROR_TEXT_LINE))
                .when(!sentence, |this| this.font_family(self.mono.clone()))
                .text_color(dim(theme))
                .when(long && !expanded, |this| this.line_clamp(ERROR_TEXT_LINES).text_ellipsis())
                .when(long && expanded, |this| this.max_h(px(ERROR_TEXT_MOST)).overflow_y_scroll())
                .child(SharedString::from(details.clone()));
            let more = long.then(|| failure_more(row, "chat-error-card-more", self.stop_handle(&format!("chat-error-card-more-{row}"), cx), expanded, theme, &view));
            let shown = !named_cause || expanded;
            div().w_full().min_w_0().px(px(thread_card::SIDE)).pb(px(S1)).flex().flex_col().items_start().children(shown.then_some(text)).children(more)
        });
        // What Cursio itself adds to the sentence (why there is no `Sign in` where the agent has no screen for it) is a line of its own under the head, in the same quiet ink as what the program said and wrapping as it does,
        // never the end of the title, which is one line (b4743).
        let note = ways.plain.note.as_ref().map(|note| {
            div()
                .id(("chat-error-card-note", row))
                .w_full()
                .min_w_0()
                .px(px(thread_card::SIDE))
                .pb(px(S1))
                .text_size(px(THREAD_META - 0.5))
                .line_height(px(ERROR_TEXT_LINE))
                .text_color(dim(theme))
                .child(SharedString::from(note.clone()))
        });
        let mut card = ThreadCard::new(Seat::Field, theme).named("chat-error-card").head(head).parts(note).parts(said);
        if !ways.buttons.is_empty() || ways.copy_id.is_some() {
            card = card.foot(Foot::new().lead(ways.copy_id).actions(ways.buttons));
        }
        // What went wrong keeps its colours whatever the look is: the sheet that edits a look says so where the card is pressed (`window_spots`).
        Some(card.frame().children(crate::window_spots::mark(crate::theme::custom::spots::Owner::Kept)).into_any_element())
    }

    /// The cross of the card of a failed turn: the card is put away for this failure (its row and the words it ended with), and the line of the turn, which says nothing
    /// of the failure while the card carries it, takes it back: its sentence, how long the turn ran and what the program said behind its `more`.
    pub(super) fn dismiss_error(&mut self, row: usize, cx: &mut Context<Self>) {
        let words = match self.terminal.read(cx).chat().and_then(|log| log.items.get(row)) {
            Some(Item::Footer { words, .. }) => words.clone(),
            _ => return,
        };
        let near = self.near_the_end(cx);
        self.error_dismissed = Some((row, words));
        if let Some(rows) = self.list_rows_of(row) {
            self.list.update(cx, |list, cx| {
                list.remeasure_items(rows, cx);
            });
        }
        self.keep_the_end(near, cx);
        cx.notify();
    }

    /// What is going on, as a pill on the top edge of the field: it is starting, it is at work (and for how long) where the live line under the last row does not say it, it waits
    /// to be answered, it is over. Nothing when nothing is. `covered` and `wants_middle` are what the room asked for in this frame (see
    /// `chat_states::pill_says_start`), and `line_up` is whether the quiet line of the start has come (`live_line::start_facts`): the pill is
    /// where that line stands in a Thread that has no row to hang it under and whose field is at the foot, and where an agent is brought back from
    /// sleep (`waking`), as it always was, and in no other.
    pub(super) fn edge(&self, covered: bool, wants_middle: bool, line_up: bool, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = self.theme;
        let log = self.terminal.read(cx).chat()?;
        // The pill shrinks, and what does not fit is cut, where the pane is narrow: what is at work gives way to how many agents run and to
        // how long (a pill that cannot shrink ran out of the pane's edge). It is the card's own tone, with no stroke: over the pane it
        // stands off it as the card does, and in the row of pills over the field it is the row's first thing, `STRIP_SIDE` in from the field's left side (`foot_chips::pill_slot`).
        let pill = named(div().id("chat-edge"), || "chat-edge".to_string())
            .min_w_0()
            .overflow_hidden()
            .h(px(CHIP))
            .px(px(S3))
            .flex()
            .items_center()
            .gap(px(S2))
            .shaped(Form::Round)
            .bg(field_ground(theme))
            .text_size(px(META))
            .text_color(dim(theme));
        // A conversation that is over has no field: a band stands in its place and says it (see `chat_states::ended`), and no pill says it twice.
        if log.over {
            return None;
        }
        let term = self.terminal.read(cx);
        // The word of a link that is picked up again comes at `WORD_AT` and stays a moment after the link is back (`Terminal::link_says`): a link that is back at once is no flash of it.
        if let Some(link) = term.link_says() {
            let mending = link == crate::terminal::LinkWord::Mending;
            // A link that is picked up again says how long it has been, from ten seconds, and from thirty the pill is the way to try it now (`wait_ladder`).
            let rung = crate::wait_ladder::wait_ladder(crate::wait_ladder::Wait::Reconnecting, term.reconnecting_for().unwrap_or_default());
            let text = SharedString::from(link_words(mending, rung.still));
            let now_or_later = term.reconnecting && rung.ways.contains(&crate::wait_ladder::Way::ReconnectNow);
            let dot = if mending {
                widgets::spinner(12.0, theme.warn, "chat-reconnect-spin")
            } else {
                widgets::dot(theme.failed_mark(), 6.0).into_any_element()
            };
            let pill = pill.child(dot).child(div().min_w_0().truncate().font_features(motion::tabular()).child(text));
            let pill = if now_or_later {
                pill.child(div().flex_none().text_color(theme.text).child(tr!("Reconnect now")))
                    .cursor_pointer()
                    .on_click(cx.listener(|_, _: &ClickEvent, _, cx| cx.emit(ChatEvent::ReconnectNow)))
            } else if term.lost && !term.reconnecting {
                // A server that is gone for good does not come back by itself: the door is the one way back, a new server and the same conversation (`ChatView::restart_agent`).
                pill.child(self.pill_restart("chat-restart-agent", cx))
            } else {
                pill
            };
            return Some(named(pill, || "chat-reconnecting-line".to_string()).into_any_element());
        }
        // Starting, unless it is the user who is waited for (the way to sign in to the agent is asked before it is up). Where nothing is
        // said yet the conversation itself says it (see `starting_view`), but for a Thread that began anew, which has no such line.
        let open_ask = if self.render_summary.told == log.told && self.render_summary.len == log.items.len() {
            self.render_summary.open_ask.clone()
        } else {
            log.items.iter().enumerate().rev().find_map(|(ix, item)| match item {
                Item::Ask(ask) if ask.answer.is_none() => Some((ix, Ask::clone(ask))),
                _ => None,
            })
        };
        // The agent signs itself in, in the browser (`Event::SignInByAgent`): the pill says so from the first frame, and offers this pane's terminal for a page that asks for a code where
        // the card of the agent has a line to sign in by (`sign_in_way`). No card asks while it goes on. The field still takes words for the agent, as it does while it starts.
        if let Some(escape) = log.agent_signing.filter(|_| !log.ready && open_ask.is_none()) {
            let who = log.who.clone();
            return Some(pill.children(self.signing_parts(&who, escape, cx)).into_any_element());
        }
        if !log.ready && open_ask.is_none() {
            // The rows of a preview stand in the place of the card of the start: the field says who it connects to (`connecting_words`), and the
            // pill is not said twice. The seconds of a first install of the agent are still its own (`Preparing`).
            if log.previewing() && log.preparing.is_none() {
                // What stands on the card's top edge is the way back alone, in the pill of the start: the field's own words say the rest.
                return self.way_back(cx).map(|button| pill.px(px(S1)).child(button).into_any_element());
            }
            // Over a conversation the line under its last row says that the agent starts, and in the empty room the room does (`Starting`): the
            // pill says it only where neither can, and only once the line has come, so that it is said once and not before `COME_AFTER`.
            // The agent that is brought back from sleep (`waking`) keeps the pill it always had, over its messages, which stay on screen while it comes up
            // (`thread_states::wakes_over_its_rows`), or over the card of the load where it has none: the line of the start does not stand there
            // (`Standing::starts`), and the pill is the one sign that the agent is on its way (build81 b7).
            let waking_pill = log.waking && (!log.items.is_empty() || chat_states::pill_says_start(covered, wants_middle));
            if !waking_pill && (!log.items.is_empty() || !chat_states::pill_says_start(covered, wants_middle) || !line_up) {
                return None;
            }
            // The pill is the line of the start where that line cannot stand, so it says what the line says on the same clock: the seconds from the second where the count of this agent's start
            // begins, and `Stop waiting` where the line offers it (`offers_stop_waiting`). The words are cut where the pane is narrow, and the door is not: it is what the wait needs.
            let (age, up, from, screen) = {
                let term = self.terminal.read(cx);
                (term.start_age(), term.program_is_up(), count_from_for(&log.who, term.chat_command()), has_screen(&log.who, term.chat_command(), self.local))
            };
            let preparing = log.preparing.as_ref().map(|(_, secs)| *secs);
            let words = div().min_w_0().truncate().child(SharedString::from(starting_words_from(&log.who, preparing, age, from)));
            let pill = pill.child(widgets::spinner(12.0, theme.working(), "chat-start")).child(words);
            let first_line = FirstLine::default();
            let mut doors = Vec::new();
            if offers_stop_waiting(age, preparing.is_some(), up) {
                doors.push(Door::new(&first_line, self.pill_door("chat-start-pill-stop", chat::Input::StopWaiting, cx)));
            }
            if offers_terminal(age, preparing.is_some(), screen) {
                doors.push(Door::new(&first_line, self.pill_terminal("chat-start-pill-terminal", cx)));
            }
            // The doors are one box that gives way with the words and wraps: the one that does not fit whole beside the first falls to a line that the box has no height for, and is left out (a
            // pane of 400 points had the words gone and the second door cut by the pill's edge); `Door` draws none of what is left out, so a door that is not seen takes no key either.
            let pill = if doors.is_empty() {
                pill
            } else {
                pill.child(div().child(div().h(px(CHIP)).flex().flex_wrap().items_center().gap_x(px(S2)).overflow_hidden().children(doors)))
            };
            return Some(pill.into_any_element());
        }
        // What waits for the user is said by the card over the field and by the dot of the tab, and by nothing else (see `ask_dock`).
        if log.asked().is_some() {
            forget_named("chat-subagents");
            return None;
        }
        if log.working.is_none() && self.login_pending(cx) {
            let label = if self.login_recovery.checking() { tr!("Reconnecting…") } else { tr!("Sign-in recovery pending") };
            return Some(named(pill.child(div().min_w_0().truncate().child(label))
                .children(self.reconnect_button(cx)), || "chat-login-pending".to_string()).into_any_element());
        }
        let Some(working) = log.working.as_ref() else {
            forget_named("chat-subagents");
            return None;
        };
        #[cfg(feature = "offscreen")]
        let secs = if widgets::deterministic_clock() { 0 } else { working.for_how_long().as_secs() };
        #[cfg(not(feature = "offscreen"))]
        let secs = working.for_how_long().as_secs();
        // The window tells one Thread's work by ONE moving thing (A829, `work_motion`): while the live line stands under the last row of the Thread, the line moves and says what
        // the agent does and for how long. The pill over the field then said the same word and the same seconds a second time, as a still dot (the owner's A933a, «нужен ли этот чип
        // над чатом»), so it is not drawn: a Thread scrolled off its end has the `Latest` pill, and a turn that is done before the line comes (`live_line::COME_AFTER`) shows nothing,
        // as the line already does. The pill stays for what the line does not say: the provider that is
        // asked again (omp waits, `retry_line`), where nothing else tells the work, so the dots turn and the pill is as it was, and the capsule of a question that the agent does not
        // wait for (`later_ask`, N12): it stands at the end of this pill and has no other home, so a Thread that has one keeps the pill.
        let told = live_line::Standing::of(log, false).stands();
        let turns = widgets::moves() && crate::work_motion::moves_for(crate::work_motion::Place::Pill, told);
        let retry = log.retry.as_ref();
        let subagents = chat_tools::running_words(if self.render_summary.told == log.told && self.render_summary.len == log.items.len() {
            self.render_summary.running_subagents
        } else {
            self.tree.running(&log.items)
        })
        // Where the live words of the pill already count the helpers (`Running 2 subagents`) the strip does not count them again (b3983), nor where the chip of the agents does (`2 working`,
        // `subagent_list`: it counts the helpers of every agent, with a roster told or not).
        .filter(|_| log.subagents.is_empty() && !live_line::pill_counts_helpers(log) && self.sub_listing(cx).working() == 0);
        if told && retry.is_none() && subagents.is_none() && log.later.is_empty() && super::list_slots::last_drawn(&self.slots).is_some() {
            forget_named("chat-subagents");
            return None;
        }
        let said = live_line::pill_words(log);
        let verb = said.as_deref().map(doing_parts).filter(|(verb, _)| !verb.is_empty() && retry.is_none());
        let label = if let Some(notice) = retry {
            retry_line(notice, theme)
        } else if turns && verb.is_none() {
            widgets::Shimmer::new(tr!("Working")).id("chat-working").font_weight(crate::theme::medium()).into_any_element()
        } else {
            div().font_weight(crate::theme::medium()).text_color(theme.text).child(tr!("Working")).into_any_element()
        };
        Some(
            pill.child(crate::work_motion::mark(crate::work_motion::Place::Pill, crate::work_motion::Size::Tile, told, theme.working(), crate::work_motion::Beat::own("chat-working-spin")))
                .child(label)
                .when_some(verb, |this, (verb, rest)| {
                    let verb: AnyElement = if turns {
                        widgets::Shimmer::new(verb.to_string()).id("chat-doing").into_any_element()
                    } else {
                        SharedString::from(verb.to_string()).into_any_element()
                    };
                    this.child(
                        div()
                            .min_w_0()
                            .max_w(px(280.0))
                            .flex()
                            .gap(px(S1))
                            .child("\u{b7}")
                            .child(div().flex_none().child(verb))
                            .when(!rest.is_empty(), |this| this.child(div().min_w_0().truncate().child(SharedString::from(rest.to_string())))),
                    )
                })
                // How many subagents are at work is said once (`build16_form_calm`): by the head of the roster over the field, which says
                // `Agents 1 of 2 working` and what the first is doing, where the agent has told its roster; here only where it has not.
                .children(subagents.map(|words| named(div().flex_none().child(SharedString::from(format!("\u{b7} {words}"))), || "chat-subagents".to_string())))
                // What is going on and for how long, and nothing else: how to stop it is said by the Stop at the right end of the bar (`stop_button`). The
                // seconds change in place, so their digits are set in one width (`motion::tabular`) and the edge of the pill does not step as they count.
                .child(named(
                    div().flex_none().font_features(motion::tabular()).child(SharedString::from(format!("\u{b7} {}", crate::elapsed::took_secs(secs.max(1))))),
                    || "chat-edge-time".to_string(),
                ))
                // The questions that the agent asked and does not wait for stand here as one quiet capsule, which opens them (`later_ask`).
                .children(self.later_capsule(log, cx.entity().downgrade()))
                .into_any_element(),
        )
    }
}

/// What the working pill says in the place of its word while omp waits to ask the provider again (`ChatLog::retry`): one sentence in the
/// pill's own colour, no warning and no count down, that is cut with an ellipsis where the pane is narrow. The provider's first line of
/// reason is its tooltip. The dots beside it go on turning: the turn is alive, and waiting.
fn retry_line(notice: &crate::acp::omp_rpc::RetryNotice, theme: Theme) -> AnyElement {
    let line = named(div().id("chat-retry-line"), || "chat-retry-line".to_string()).min_w_0().truncate().child(SharedString::from(notice.line()));
    match notice.why() {
        Some(why) => line.tooltip(widgets::tip_of(why, None, theme)).into_any_element(),
        None => line.into_any_element(),
    }
}

// ---- the quiet words of the footer

/// The width of the card that a quiet word opens: a sentence or two of plain words, set in a column that reads.
const QUIET_CARD: f32 = 300.0;

/// How the quiet word of `key` is named in a probe name (`chat-footer-no-tools`), and in the ids of its control.
fn quiet_slug(key: chat::QuietKey) -> &'static str {
    match key {
        chat::QuietKey::Undo => "undo",
        chat::QuietKey::Tools => "no-tools",
        chat::QuietKey::ToolsHttp => "door",
    }
}

/// The probe name of the quiet word of `key`; the parts of its card begin with it too (`chat-footer-no-tools-reason`).
pub(super) fn quiet_name(key: chat::QuietKey) -> String {
    format!("chat-footer-{}", quiet_slug(key))
}

impl ChatView {
    /// The word that the card's row says of something the thread has off (`chat::Quiet`): a chip like the others of the row, saying why when it is rested on, and a small card when it is pressed,
    /// which says it again, what a person can do, and under `Details` what the program said, where it said something. It is a chip of what the Thread was given (`strip::stands`), after what was
    /// allowed, and the same card is what the overflow's list has for it, under the word, where the row has no room for the chip. `Undo off` is not one of them: it is said nowhere in the footer
    /// (fix227, the owner's A612), because `strip::strip_items` leaves its key out although the Thread still holds it, so the words that come here are the tools' (`Tools`, `ToolsHttp`).
    pub(super) fn quiet_entry(&self, place: usize, key: chat::QuietKey, cx: &mut Context<Self>) -> Option<slots::Entry> {
        let quiet = self.terminal.read(cx).chat().and_then(|log| log.quiet_of(key).cloned())?;
        let theme = self.theme;
        let name = quiet_name(key);
        let parts = vec![chip_words(SharedString::from(quiet.word.clone())).text_color(dim(theme)).into_any_element()];
        let button = self.given_button(SharedString::from(format!("{name}-pill")), name.clone(), parts, cx);
        let tip = widgets::tip_with(quiet.word.clone(), quiet.reason.clone(), theme);
        let shown = name.clone();
        let live = self.card_theme.clone();
        let chip = named(
            widgets::list_button(SharedString::from(name.clone()), button, Anchor::BottomLeft, quiet_card(quiet.clone(), name.clone(), live.clone()), tip).gap(self.above_card_gap()),
            move || shown.clone(),
        );
        let (card, word) = (quiet_card(quiet.clone(), name, live), SharedString::from(quiet.word));
        let listing = move |menu: PopupMenu, window: &mut Window, cx: &mut Context<PopupMenu>| card(menu.item(PopupMenuItem::label(word.clone())), window, cx);
        Some(slots::Entry::new(slots::Slot::Given(place), chip.into_any_element()).listed(listing))
    }
}

/// The card of a quiet word: why, in the words of the tooltip, then what a person can do, then the program's own words under a line that
/// says `Details`. Plain text on the menu's ground, no buttons: it is a thing to read, and a press anywhere else shuts it.
fn quiet_card(quiet: chat::Quiet, name: String, live: LiveTheme) -> impl Fn(PopupMenu, &mut Window, &mut Context<PopupMenu>) -> PopupMenu + 'static {
    move |menu, _, _| menu.min_w(px(QUIET_CARD)).max_w(px(QUIET_CARD)).item(crate::controls::menu_item(quiet_row(quiet.clone(), name.clone(), live.clone())))
}

/// The one row of the card of a quiet word, as the menu draws it on every frame that the card is open. It takes its colours from the look as it
/// is at that frame (`live`) and not from the look the card was opened in: the menu's ground follows the window at once, and words that kept the
/// old look were white on white when it changed with the card open.
pub(super) fn quiet_row(quiet: chat::Quiet, name: String, live: LiveTheme) -> impl Fn(&mut Window, &mut App) -> Div + 'static {
    move |_, _| quiet_body(&quiet, &name, live.get(), QUIET_CARD - 2.0 * S2)
}

/// What the card of a quiet word says, set in `theme`; its own ink is the plain one, and each line of it names its own. `width` is the column of a menu, which does
/// not narrow what is in it (`quiet_row` gives it the card's inside).
pub(super) fn quiet_body(quiet: &chat::Quiet, name: &str, theme: Theme, width: f32) -> Div {
    let line = |text: &str, ink: gpui::Hsla, size: f32, weight: FontWeight| {
        div().w_full().text_size(px(size)).font_weight(weight).text_color(ink).line_height(relative(1.4)).child(SharedString::from(text.to_string()))
    };
    // A menu does not narrow what is in it to its own widest (`max_w` is its frame's), so the column is given the width that it reads at.
    let mut card = div().flex().flex_col().gap(px(S2)).py(px(S1)).text_color(theme.text).w(px(width));
    let reason = name.to_string();
    card = card.child(named(line(&quiet.reason, theme.text, 12.5, FontWeight::NORMAL), move || format!("{reason}-reason")));
    if !quiet.what_to_do.is_empty() {
        let todo = name.to_string();
        card = card.child(named(line(&quiet.what_to_do, dim(theme), 12.0, FontWeight::NORMAL), move || format!("{todo}-todo")));
    }
    if !quiet.details.is_empty() {
        let details = name.to_string();
        card = card.child(named(
            div()
                .w_full()
                .flex()
                .flex_col()
                .gap(px(2.0))
                .child(line(tr!("Details"), theme.text_faint, META, crate::theme::medium()))
                .child(line(&quiet.details, theme.text_faint, META, FontWeight::NORMAL)),
            move || format!("{details}-details"),
        ));
    }
    card
}

#[cfg(all(test, feature = "offscreen"))]
#[path = "view_strips_tips_tests.rs"]
mod tips_tests;
