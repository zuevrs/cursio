//! What the AIR extensions add to what an agent says while a session runs (`acp::air`): the goal of the session, what the person writes next, the agent's own record of a
//! failure, the value it recommends for a setting, the levels of effort that each of its models has. Each is read by its exact key and is heard only where the agent said it; an agent with none of them goes the way it always went.

use super::*;

impl Engine {
    /// What a `session_info_update` says besides its title and its usage.
    pub(super) fn air_updated(&mut self, update: &Value, out: &mut Vec<Out>) {
        if let Some(news) = air::goal_of(update) {
            self.air_goal_news(news, out);
        }
        if let Some(said) = air::suggestion_of(update) {
            self.air_suggestion(said, out);
        }
        if let Some(failure) = air::failure_of(update.get("_meta")) {
            // A record with an id of its own is a row of the Thread, and an agent that writes one for each round of a loop would give the Thread a row for each, as a notice would: the records of
            // a turn count with its red notes, and the ones past the bound are left out under one line that says so (`agent_note`). The record that comes with the answer to a prompt is one for
            // the turn and is not counted.
            match self.transcript.count_note(true) {
                Counted::Row => self.window(out, chat::Event::Failure { failure }),
                Counted::LeftOutLine => self.window(out, chat::Event::Note { text: notes_left_out_words(), bad: false }),
                Counted::Nothing => {}
            }
        }
    }

    /// What the answer to a prompt says besides how it ended: a record of a failure (`PromptResponse._meta`).
    pub(super) fn air_answered(&mut self, answer: &Value, out: &mut Vec<Out>) {
        if let Some(failure) = air::failure_of(answer.get("_meta")) {
            self.window(out, chat::Event::Failure { failure });
        }
    }

    // ---- the goal of the session

    /// The goal as the agent says it now. It is the state of the session and no work that goes on between turns: the actions that the agent listed in its
    /// `initialize` answer stand with it, and the window draws a button only for one of them (`chat::Goal::actions`).
    fn air_goal_news(&mut self, news: air::GoalNews, out: &mut Vec<Out>) {
        let event = match news {
            air::GoalNews::Cleared => chat::Event::Goal { goal: None },
            air::GoalNews::Is(mut goal) => {
                goal.actions = Some(self.air.goal_actions.clone().unwrap_or_default());
                chat::Event::Goal { goal: Some(goal) }
            }
        };
        self.window(out, event);
    }

    /// Whether the goal that the window holds is a goal of the session that the agent keeps (AIR), which Pause, Resume and Clear act on by the agent's own request.
    pub(super) fn air_goal_is_session_state(&self) -> bool {
        matches!(&self.chat.goal, Some(chat::Event::Goal { goal: Some(goal) }) if goal.is_session_state())
    }

    /// Pause, resume or clear of the goal of the session: the request that the agent advertised (`_session/goal`, `sessionId` and `action`), and only for an action that
    /// it listed: a press of a button that is not drawn (a script, a key) sends nothing. Nothing is changed here before the agent says it: the new state comes as its
    /// own `session_info_update`.
    pub(super) fn air_goal_op(&mut self, op: &str, out: &mut Vec<Out>) {
        let action = match op {
            "pause" => "pause",
            "resume" => "resume",
            "drop" | "clear" | "stop" => "clear",
            _ => return,
        };
        let Some(session) = self.session.clone() else {
            return;
        };
        if !self.air.takes_goal(action) {
            return;
        }
        let id = self.next_id();
        self.air_goal_calls.push((id, action.to_string()));
        out.push(Out::Agent(request(id, air::GOAL_METHOD, json!({"sessionId": session, "action": action}))));
    }

    /// The agent answered a request for an action on the goal. Its refusal is said once, in a red note, with its own words; the new state of a goal that it did take comes as an update.
    pub(super) fn air_goal_answered(&mut self, action: &str, result: Result<Value, Failure>, out: &mut Vec<Out>) {
        let Err(failure) = result else {
            return;
        };
        let who = if self.who.trim().is_empty() { "The agent".to_string() } else { self.who.trim().to_string() };
        let verb = match action {
            "pause" => "pause",
            "resume" => "resume",
            _ => "clear",
        };
        let why = failure.said();
        let why = why.trim();
        let words = if why.is_empty() { format!("{who} did not {verb} the goal.") } else { format!("{who} did not {verb} the goal: {why}") };
        self.agent_note(words, true, out);
    }

    // ---- what the agent runs in the background

    /// A press on the Stop of a background task in the tray: the request that the agent has for it (`_session/async_task/stop`, `sessionId` and `asyncTaskId`), and only for a task
    /// that the agent said in its frame it can end (`canStop`) and that still runs, once at a time: a press for any other task (a script, a key) sends nothing. Nothing is
    /// changed here before the agent says it but the word `Stopping` of the row: the task ends by the agent's own `async_task_state_update`. An agent that does not answer the request
    /// in `STOP_WITHIN` has the Stop given back, as a helper's agent has (`helper_stops_due`), so that the row never says `Stopping` for good.
    pub(super) fn air_task_stop(&mut self, task: &str, out: &mut Vec<Out>) {
        let Some(session) = self.session.clone() else {
            return;
        };
        let takes = self.chat.roster.agents().iter().any(|row| row.id == task && row.detached && row.can_stop && !row.stopping && !row.status.is_over());
        if !takes || self.air_stop_calls.iter().any(|(_, held)| held == task) {
            return;
        }
        let id = self.next_id();
        self.air_stop_calls.push((id, task.to_string()));
        out.push(Out::Agent(request(id, air::ASYNC_STOP_METHOD, json!({"sessionId": session, "asyncTaskId": task}))));
        self.helper_stops.push((task.to_string(), self.now + super::helper_stop::STOP_WITHIN));
        if self.chat.roster.stopping(task, true) {
            let items = self.chat.roster.agents().to_vec();
            self.window(out, chat::Event::Subagents { items });
        }
    }

    /// The agent answered a request to stop a background task. `stopped: true` is all there is to do: the row ends by its own word. A task that it did not stop (it had ended, or was
    /// being stopped already, or the request failed) gets its Stop back and one line in the agent's name, so that a press never goes without a word.
    pub(super) fn air_task_stop_answered(&mut self, task: &str, result: Result<Value, Failure>, out: &mut Vec<Out>) {
        self.helper_stop_over(task);
        let who = if self.who.trim().is_empty() { tr!("The agent").to_string() } else { self.who.trim().to_string() };
        let name = self.chat.roster.agents().iter().find(|row| row.id == task).map(|row| row.description.clone()).unwrap_or_default();
        let name = if name.trim().is_empty() { tr!("the task").to_string() } else { name };
        let words = match result {
            Ok(done) if done.get("stopped").and_then(Value::as_bool) != Some(false) => return,
            Ok(_) => tr_f!("{who} did not stop {name}: it had ended or was already stopping", who = who, name = name),
            Err(failure) => {
                let why = failure.said();
                let why = why.trim();
                if why.is_empty() { tr_f!("{who} did not stop {name}", who = who, name = name) } else { tr_f!("{who} did not stop {name}: {why}", who = who, name = name, why = why) }
            }
        };
        if self.chat.roster.stopping(task, false) {
            let items = self.chat.roster.agents().to_vec();
            self.window(out, chat::Event::Subagents { items });
        }
        self.agent_note(words, true, out);
    }

    // ---- what the person writes next

    /// What the agent says the person writes next, or that it takes the prediction back (`suggestions: []`). A window is told only what changed.
    fn air_suggestion(&mut self, said: Option<String>, out: &mut Vec<Out>) {
        let held = match &self.chat.suggestion {
            Some(chat::Event::Suggestion { text }) => text.clone(),
            _ => None,
        };
        if held != said {
            self.window(out, chat::Event::Suggestion { text: said });
        }
    }

    /// A message is sent: the prediction of the one before it is spent.
    pub(super) fn air_prompt_sent(&mut self, out: &mut Vec<Out>) {
        self.air_suggestion(None, out);
    }

    // ---- the values that the agent recommends

    /// The value that each of the agent's options recommends (`_meta.jetbrains.air.recommendedValue`), told to the window when it is not what it was told last.
    pub(super) fn air_recommended(&mut self, said: &Value, out: &mut Vec<Out>) {
        let Some(options) = said.get("configOptions").and_then(Value::as_array) else {
            return;
        };
        let values: Vec<(String, String)> = options.iter().filter_map(|option| Some((text(option, "id")?.to_string(), air::recommended_of(option)?))).collect();
        let held = match &self.chat.recommended {
            Some(chat::Event::Recommended { values: held }) => held.as_slice(),
            _ => &[],
        };
        if held != values.as_slice() {
            self.window(out, chat::Event::Recommended { values });
        }
    }

    // ---- the levels of effort that each model has

    /// The levels of effort that each model of the agent says it has (`_meta.jetbrains.air.reasoningEfforts` on the entries of the model option), told to the window when they are not what it
    /// was told last. The model option is the one that the footer takes for it, the first that is of the category `model` or is called `model` (`chat_options::footer`), and an answer that has
    /// no list of options says nothing of it. No capability is named for this to be heard: an agent that says none gives an empty table, which is what a window holds before it hears.
    pub(super) fn air_efforts(&mut self, said: &Value, out: &mut Vec<Out>) {
        let Some(options) = said.get("configOptions").and_then(Value::as_array) else {
            return;
        };
        let table = options.iter().find(|option| text(option, "category") == Some("model") || text(option, "id") == Some("model")).map_or_else(Vec::new, air::efforts_in);
        let held = match &self.chat.efforts {
            Some(chat::Event::Efforts { table: held }) => held.as_slice(),
            _ => &[],
        };
        if held != table.as_slice() {
            self.window(out, chat::Event::Efforts { table });
        }
    }
}
