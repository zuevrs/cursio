//! Where an MCP server is signed in to, said when a Thread was asked to do it and cannot.
//!
//! The screens of Claude Code and Codex sign in to a server that needs it from their own `/mcp`; a Thread does not, and what its agent answers does not say where to go. Codex's adapter
//! takes only `reconnect` after `/mcp` and answers `/mcp login NAME` with a sentence about its arguments (the real run of 2026-12-05: `Command "/mcp" accepts no arguments, or
//! `reconnect`.`), which says what the line accepts and not where the sign-in is. Claude Code's answer for a server that needs one is its failure (`scratch: Dynamic Client Registration
//! rejected (HTTP 401): {"error":"unauthorized"}`, then `Run /mcp reconnect <server>`), and the sign-in is in the menu of the screen's `/mcp`. omp's `/mcp reauth NAME` runs in the Thread
//! and opens its own browser, so it needs nothing said.
//!
//! The answer is left as the agent gave it, and one line follows it when the turn ends: the agent's own screen is where it is done. A new wording of an answer says nothing rather than
//! something wrong, because the line is only said for the words that were recorded.

use super::*;

/// The command whose answer is read.
const COMMAND: &str = "mcp";

/// The words of Codex's adapter when it is given an argument it does not take.
const CODEX_REFUSES: &str = "accepts no arguments";

/// The words that the answer of Claude Code's `/mcp` has for a server that wants a sign-in: the end of its failure code (`(HTTP 401)`) and the words for it, compared in lower case.
const CLAUDE_WANTS: &[&str] = &["401)", "unauthorized", "needs authentication", "oauth"];

/// The name of the server that a typed `login` was for: one word of letters, digits and `-_.:`; none where no name was typed or the word is anything else.
fn server_of(args: &str) -> Option<&str> {
    let mut words = args.split_whitespace();
    if !words.next()?.eq_ignore_ascii_case("login") {
        return None;
    }
    words.next().filter(|name| name.len() <= 64 && name.chars().all(|ch| ch.is_alphanumeric() || matches!(ch, '-' | '_' | ':' | '.')))
}

/// Whether the arguments of a typed `/mcp` begin with `login`.
fn asks_to_log_in(args: &str) -> bool {
    args.split_whitespace().next().is_some_and(|word| word.eq_ignore_ascii_case("login"))
}

/// The line to say for an answer of `/mcp` that the agent gave to a turn that began with `/mcp` and these arguments, none where it was not a refusal to sign in.
fn line_for(vendor: crate::vendors::VendorId, args: &str, answer: &str) -> Option<String> {
    match vendor {
        crate::vendors::VendorId::Codex if asks_to_log_in(args) && answer.contains(CODEX_REFUSES) => {
            let name = server_of(args).unwrap_or("NAME");
            Some(format!("to sign in to an MCP server, use Codex's own screen: Show Terminal, then /mcp login {name}"))
        }
        crate::vendors::VendorId::Claude => {
            let answer = answer.to_lowercase();
            CLAUDE_WANTS
                .iter()
                .any(|wants| answer.contains(wants))
                .then(|| "to sign in to an MCP server, use Claude Code's own screen: Show Terminal, then /mcp".to_string())
        }
        _ => None,
    }
}

impl Engine {
    /// The answer of `/mcp` that Codex or Claude Code gave to the turn that began with it: when it is the one that has no sign-in in it, the line is kept for the turn's end.
    pub(super) fn learn_mcp_sign_in(&mut self, update: &Value) {
        if self.turn_command.as_deref() != Some(COMMAND) || text(update, "sessionUpdate") != Some("agent_message_chunk") {
            return;
        }
        let Some(card) = self.vendor() else {
            return;
        };
        let Some(answer) = update.get("content").and_then(|content| text(content, "text")) else {
            return;
        };
        if let Some(line) = line_for(card.id, &self.turn_args, answer) {
            self.sign_in_line = Some(line);
        }
    }

    /// The line that was kept, said as a note: once, at the end of the turn that earned it.
    pub(super) fn say_mcp_sign_in(&mut self, out: &mut Vec<Out>) {
        if let Some(text) = self.sign_in_line.take() {
            self.window(out, chat::Event::Note { text, bad: false });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vendors::VendorId;

    #[test]
    fn the_name_of_the_server_is_the_word_after_login_and_none_when_it_is_missing_or_is_not_a_name() {
        assert_eq!(server_of("login scratch"), Some("scratch"));
        assert_eq!(server_of("LOGIN my-server.v2:x extra"), Some("my-server.v2:x"));
        for args in ["", "login", "reconnect scratch", "login $(echo hi)", "login \u{1b}[31mred"] {
            assert_eq!(server_of(args), None, "{args:?}");
        }
    }

    #[test]
    fn codex_is_told_where_the_sign_in_is_only_after_it_refused_a_login() {
        let refusal = "Command \"/mcp\" accepts no arguments, or `reconnect`.";
        assert_eq!(
            line_for(VendorId::Codex, "login scratch", refusal).as_deref(),
            Some("to sign in to an MCP server, use Codex's own screen: Show Terminal, then /mcp login scratch")
        );
        assert!(line_for(VendorId::Codex, "login", refusal).is_some_and(|line| line.ends_with("/mcp login NAME")));
        assert_eq!(line_for(VendorId::Codex, "reconnect", refusal), None, "a reconnect is not a sign-in");
        assert_eq!(line_for(VendorId::Codex, "login scratch", "**MCP servers:** 1 (1 connected)"), None, "no refusal, no line");
    }

    #[test]
    fn claude_is_told_where_the_sign_in_is_only_when_its_answer_has_a_server_that_wants_one() {
        let failed = "MCP servers: 1 (1 failed)\nscratch: Dynamic Client Registration rejected (HTTP 401): {\"error\":\"unauthorized\"}";
        assert_eq!(
            line_for(VendorId::Claude, "", failed).as_deref(),
            Some("to sign in to an MCP server, use Claude Code's own screen: Show Terminal, then /mcp")
        );
        assert_eq!(line_for(VendorId::Claude, "", "MCP servers: 2 (2 connected)"), None);
        assert_eq!(line_for(VendorId::Claude, "", "MCP servers: 1 (1 failed)\nscratch: spawn node ENOENT"), None, "a server that did not start is not one that wants a sign-in");
    }

    #[test]
    fn omp_and_the_others_are_told_nothing() {
        for vendor in [VendorId::Omp, VendorId::Pi, VendorId::OpenCode] {
            assert_eq!(line_for(vendor, "login scratch", "Command \"/mcp\" accepts no arguments (HTTP 401) unauthorized"), None, "{vendor:?}");
        }
    }
}
