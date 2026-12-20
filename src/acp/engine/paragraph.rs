//! The engine's side of the briefing that tells an agent where it runs and how Cursio works (`system_paragraph`, `briefing`, b1544) and of the person's own instructions (b2751): whether this
//! Thread tells, the field that is added to the request that begins a session or goes back to one, and the note that carries the briefing and the instructions to an agent whose
//! field cannot. It is a file of its own so that `session.rs`, which makes those requests, has only the call (`with_extra_dirs`, where the four of them are alike).

use serde_json::Value;

use super::{Engine, Saying};
use crate::acp::system_paragraph::{first_turn_note_with, paragraph_with, system_prompt, takes_field};
use crate::briefing::thread_briefing;

impl Engine {
    /// Adds the paragraph that tells the agent where it runs (`system_paragraph`) and the person's own instructions to a request that begins a session or goes
    /// back to one, as the session's system prompt in the mode `append`: they are added to what the agent says of itself and replace nothing. Only an agent that
    /// said in `initialize` that it takes the field gets any of it. The paragraph only for an agent that it has words for and only while the config's
    /// `client_prompt` is on; what it says of Cursio's tools is what the request itself carries, so a Thread whose agent refused the tools, or could not be given
    /// the address of them, is told it has none. The person's text only for an agent that `takes_field` and only where there is one (a text of nothing but
    /// spaces is none), and after the paragraph with a blank line between: with `client_prompt` off the text goes alone, and with no text the paragraph goes
    /// alone, to the byte as it was. The same Thread says the same words in each of its four requests.
    pub(super) fn with_system_paragraph(&self, params: &mut Value) {
        if !self.can_system_prompt {
            return;
        }
        let where_words = self.where_paragraph(params);
        let own = self.custom_for_field();
        let words: Vec<&str> = [where_words.as_deref(), own].into_iter().flatten().collect();
        if !words.is_empty() {
            params["systemPrompt"] = system_prompt(&words.join("\n\n"));
        }
    }

    fn only_lent_window(&self) -> bool {
        self.opts.mcp_servers.iter().any(|server| server.name == crate::mcp_setup::NAME && server.args.iter().any(|arg| arg == "--attended"))
    }

    /// The paragraph that says where the agent runs, for the request `params`: none where the Thread does not tell (`client_prompt`), where the agent is not
    /// known, or where the paragraph has no words for it.
    fn where_paragraph(&self, params: &Value) -> Option<String> {
        if !(self.tells_where)() {
            return None;
        }
        let own = params["mcpServers"].as_array().and_then(|servers| servers.iter().find(|server| server["name"] == crate::mcp_setup::NAME));
        let tools = if own.is_some() { self.opts.tools } else { crate::config::ChatTools::None };
        // The tool that asks the user is given by the address of the Thread (a `http` entry) and never by the program, which has no one to ask.
        let question_tool = own.is_some_and(|server| server["type"] == "http") && !self.asks_itself;
        let card = self.vendor()?;
        if own.is_some() && self.only_lent_window() {
            return takes_field(card.id).then(|| crate::briefing::attended_briefing((self.tells_visuals)(), crate::briefing::kept_now()).text());
        }
        paragraph_with(card.id, tools, question_tool, (self.tells_visuals)())
    }

    /// The person's own instructions as this engine says them, asked of the config ONCE (at the first request or turn that needs them) and kept: Codex refuses
    /// a changed text for a thread that is at work and Claude Code keeps the first one, so a person who changes the setting while a Thread runs changes the next
    /// Thread and never this one. Trimmed; empty where there are none.
    fn custom_text(&self) -> &str {
        self.custom.get_or_init(|| (self.custom_by)().trim().to_string())
    }

    /// The person's text, for the field of the request: only where the agent is one that takes it (`takes_field`) and there is a text.
    fn custom_for_field(&self) -> Option<&str> {
        self.vendor().filter(|card| takes_field(card.id))?;
        Some(self.custom_text()).filter(|text| !text.is_empty())
    }

    /// The briefing of this Thread as the note of the first turn carries it: the same words as the field, for the same tools, worked out from what the session was made with
    /// (the engine has no request in hand at the first turn): Cursio's own tool server is among the tools unless the agent refused them (`servers_refused`), and its question tool unless the
    /// tools came as a program and not as the address of the Thread's door. None where the Thread does not tell (`client_prompt`).
    fn first_turn_briefing(&self) -> Option<String> {
        if !(self.tells_where)() {
            return None;
        }
        let own = !self.servers_refused && !self.tools_from_own_list_only() && self.opts.mcp_servers.iter().any(|server| server.name == crate::mcp_setup::NAME);
        if own && self.only_lent_window() {
            return Some(crate::briefing::attended_briefing((self.tells_visuals)(), crate::briefing::kept_now()).text());
        }
        let tools = if own { self.opts.tools } else { crate::config::ChatTools::None };
        let question_tool = own && self.tools_by_door() && self.doorway_is_open() && !self.asks_itself;
        Some(thread_briefing(self.vendor(), tools, question_tool, (self.tells_visuals)(), crate::briefing::kept_now()).text())
    }

    /// Puts the briefing and the person's own instructions before the words of the FIRST turn, as a note of their own, for an agent that was not told them in its system
    /// prompt: every agent whose card does not say it takes the field, and the others where they did not advertise it. The briefing only while the config's `client_prompt` is
    /// on, as it is in the field; the instructions only where there are some. Said once, so a turn that is sent again carries the
    /// note it was sent with and no second one. A Thread that goes back to a session or forks one is not told again: that session has had its first turn. The one
    /// exception is a session that was gone back to by a load that told no message of the person, or that the Thread's own record says was never spoken in (`resumed_unprompted`,
    /// `Options::unspoken`: an agent that only resumes tells nothing of what was said): it was made and never spoken to, so it was never given the note, and the note goes with the first words that the person says in it. A
    /// first turn that is a command of the agent (`/review`; `!ls` of omp) goes as it is, since a command is read from the first character of what is sent,
    /// and the note goes with the next turn. What a window shows of the turn is the person's words, with no note in them.
    pub(super) fn with_instructions_note(&mut self, mut prompt: Saying) -> Saying {
        if self.note_spent {
            return prompt;
        }
        let carried_by_the_field = self.can_system_prompt && self.vendor().is_some_and(|card| takes_field(card.id));
        let briefing = self.first_turn_briefing();
        let had_its_first_turn = self.opts.fork.is_some() || (self.opts.resume.is_some() && !self.resumed_unprompted);
        if had_its_first_turn || carried_by_the_field || (briefing.is_none() && self.custom_text().is_empty()) {
            self.note_spent = true;
            return prompt;
        }
        let first = prompt.text.trim_start();
        if first.starts_with('/') || first.starts_with('!') {
            return prompt;
        }
        prompt.note = first_turn_note_with(briefing.as_deref(), self.custom_text());
        self.note_spent = true;
        prompt
    }

    /// Makes this engine tell its agent where it runs (`system_paragraph`) when `by` says it is on, asked at each request that begins a session or
    /// goes back to one (the config's `client_prompt`).
    pub(crate) fn tells_where_by(&mut self, by: fn() -> bool) {
        self.tells_where = by;
    }

    /// Makes this engine tell its agent the person's own instructions (`custom_instructions`, b2751) as `by` gives them, read once.
    pub(crate) fn custom_instructions_by(&mut self, by: fn() -> String) {
        self.custom_by = by;
    }

    /// Makes the paragraph of this engine say what a reply may draw when `by` says the switch is on, asked at the same requests (the config's `draw_visuals`).
    pub(crate) fn tells_visuals_by(&mut self, by: fn() -> bool) {
        self.tells_visuals = by;
    }
}
