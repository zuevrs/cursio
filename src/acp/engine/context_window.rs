//! The size of the window that the usage ring of a Claude Code Thread says, and the size that Claude Code itself says in its answer to `/context`.
//!
//! The ring reads the adapter's `usage_update`, whose `size` Claude Code works out from the name of the model: a model named with `[1m]` is a window of 1,000,000. On a route that is not
//! Anthropic's the two disagree: a real run of 2026-12-05, on a model named `deepseek-flash[1m]`, had the ring say `29,149 of 1,000,000` one turn after `/context` had said `Tokens: 21.6k /
//! 270k (8%)`, with the free space and the buffer for compaction in its table adding up to the 270k, so that 270k is the room that Claude Code works in and compacts by. A person who has
//! asked `/context` has been told the window by the agent itself, so the ring takes that size from then on, for the model that answered, and says what the agent's answer says
//! until the model is changed. Where the adapter and `/context` agree (every Anthropic model) nothing changes, and a Thread whose person never asks keeps the adapter's size.

use super::*;

/// The command whose answer is read.
const COMMAND: &str = "context";

/// The window that the answer of `/context` says, in tokens: the second number of its line `**Tokens:** 21.6k / 270k (8%)`; none where there is no such line, or its number is not a
/// plausible window (under a thousand tokens, or over a hundred million).
fn window_of(answer: &str) -> Option<u64> {
    let line = answer.lines().map(|line| line.replace('*', "")).find(|line| line.trim_start().starts_with("Tokens:"))?;
    let figures = line.trim_start().strip_prefix("Tokens:")?;
    let window = figures.split_once('/')?.1.trim().split(|ch: char| ch.is_whitespace() || ch == '(').next()?;
    count_of(window)
}

/// A count of tokens as Claude Code writes it: `270k`, `1M`, `1,000k`, `200000`.
fn count_of(words: &str) -> Option<u64> {
    let (number, scale) = match words.chars().last()? {
        'k' | 'K' => (&words[..words.len() - 1], 1_000.0),
        'm' | 'M' => (&words[..words.len() - 1], 1_000_000.0),
        _ => (words, 1.0),
    };
    let size = (number.replace(',', "").parse::<f64>().ok()? * scale).round();
    (1_000.0..=100_000_000.0).contains(&size).then_some(size as u64)
}

impl Engine {
    /// The name of the model that the Thread uses now, as the agent said it; none where it has said none.
    fn model_in_use(&self) -> Option<String> {
        self.settings.iter().find(|s| s.id == "model" || s.category == "model").map(|s| s.current.clone()).filter(|model| !model.is_empty())
    }

    /// The answer of `/context` that Claude Code gave to the turn that began with it: its window is kept, and the ring is told again with it where it was told another.
    pub(super) fn learn_context_window(&mut self, update: &Value, out: &mut Vec<Out>) {
        if self.turn_command.as_deref() != Some(COMMAND) || text(update, "sessionUpdate") != Some("agent_message_chunk") {
            return;
        }
        if !self.vendor().is_some_and(|card| card.id == crate::vendors::VendorId::Claude) {
            return;
        }
        let Some(window) = update.get("content").and_then(|content| text(content, "text")).and_then(window_of) else {
            return;
        };
        let kept = (self.model_in_use(), window);
        if self.own_window.as_ref() == Some(&kept) {
            return;
        }
        self.own_window = Some(kept);
        if let Some(chat::Event::Usage { used, cost, .. }) = self.chat.usage.clone() {
            self.window(out, chat::Event::Usage { used, size: window, cost });
        }
    }

    /// The usage that the adapter told, with the window that Claude Code said in its own answer to `/context` where the person asked for it and the model is the one that answered.
    pub(super) fn with_own_window(&self, usage: chat::Event) -> chat::Event {
        match (usage, &self.own_window) {
            (chat::Event::Usage { used, cost, .. }, Some((model, size))) if *model == self.model_in_use() => chat::Event::Usage { used, size: *size, cost },
            (usage, _) => usage,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_window_is_the_second_number_of_the_tokens_line_as_claude_code_wrote_it() {
        let answer = "## Context Usage\n\n**Model:** deepseek-official  \n**Tokens:** 21.6k / 270k (8%)\n\n### Estimated usage by category\n\n| Category | Tokens | Percentage |\n|---|---|---|\n| Free space | 215.4k | 79.8% |";
        assert_eq!(window_of(answer), Some(270_000));
        for (words, size) in [
            ("Tokens: 35k/1000k (3.5%)", Some(1_000_000)),
            ("  **Tokens:** 12,345 / 200,000 (6%)", Some(200_000)),
            ("Tokens: 3M / 1M", Some(1_000_000)),
            ("Tokens: 1.2k / 0.5k (x)", None),
            ("Tokens: 5 / 10 (50%)", None),
            ("Tokens: 5 / 99999M (0%)", None),
            ("Tokens: 5 / inf", None),
            ("Tokens: 5 / NaNk", None),
            ("Tokens: 5", None),
            ("Model: x\nTokens used: 5 / 270k", None),
            ("", None),
        ] {
            assert_eq!(window_of(words), size, "{words}");
        }
    }
}
