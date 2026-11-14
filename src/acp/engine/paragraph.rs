//! The engine's side of the paragraph that tells an agent where it runs (`system_paragraph`, b1544): whether this Thread tells, and the field that is
//! added to the request that begins a session or goes back to one. It is a file of its own so that `session.rs`, which makes those requests, has only
//! the call (`with_extra_dirs`, where the four of them are alike).

use serde_json::Value;

use super::Engine;

impl Engine {
    /// Adds the paragraph that tells the agent where it runs (`system_paragraph`) to a request that begins a session or goes back to one, as the
    /// session's system prompt in the mode `append`: it is added to what the agent says of itself and replaces nothing. Only an agent that said in
    /// `initialize` that it takes the field, only an agent that the paragraph has words for, and only while the config's `client_prompt` is on. What it
    /// says of Cursio's tools is what the request itself carries, so a Thread whose agent refused the tools, or could not be given the address of
    /// them, is told it has none; the same Thread says the same words in each of its four requests.
    pub(super) fn with_system_paragraph(&self, params: &mut Value) {
        if !self.can_system_prompt || !(self.tells_where)() {
            return;
        }
        let own = params["mcpServers"].as_array().and_then(|servers| servers.iter().find(|server| server["name"] == crate::mcp_setup::NAME));
        let tools = if own.is_some() { self.opts.tools } else { crate::config::ChatTools::None };
        // The tool that asks the user is given by the address of the Thread (a `http` entry) and never by the program, which has no one to ask.
        let question_tool = own.is_some_and(|server| server["type"] == "http");
        let Some(card) = self.vendor() else { return };
        if let Some(text) = crate::acp::system_paragraph::paragraph(card.id, tools, question_tool) {
            params["systemPrompt"] = crate::acp::system_paragraph::system_prompt(&text);
        }
    }

    /// Makes this engine tell its agent where it runs (`system_paragraph`) when `by` says it is on, asked at each request that begins a session or
    /// goes back to one (the config's `client_prompt`).
    pub(crate) fn tells_where_by(&mut self, by: fn() -> bool) {
        self.tells_where = by;
    }
}
