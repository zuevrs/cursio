//! What an agent says its context is made of when it is asked: the words of the answer to `/context`, read into a snapshot (`chat::parts`).
//!
//! Two agents answer `/context` in a form that is read here, and only in that form: Claude Code with the markdown tables of its own `Context Usage` (`claude`), omp with the lines of its report
//! (`omp`). An answer that is not that form is not read: what the model says about its own context in its own words is no count, an answer that does not add up to its window is no snapshot, and a
//! line that names a category this reader does not know is left out and its tokens are `Other` in the shape (`chat::parts::figures`). Nothing is asked for here: the answer is of a command that a
//! person gave (typed, or pressed in the tray), and it comes into the Thread as the card of the command or as the agent's message, as it did before the tray read it.
//!
//! One more way is read, for omp only, and it is data and no words: the status line that an extension the person gave omp writes for this window (`omp_status`). It is read where the extension is there
//! and says nothing else; no agent is asked for it. Claude Code's adapter has no such channel (`claude`).
//!
//! The names of the categories that the two agents have are mapped to the ones that every agent's slices fall under (`id_of`); a name that is not among them is the agent's own (`own_id`) and
//! keeps its name, so a snapshot says what the agent called a thing and never what Cursio would have called it.

use crate::chat::parts::{Known, own_id};

pub(super) mod claude;
pub(super) mod omp;
pub(super) mod omp_status;

/// The id of the category that an agent's name for a slice falls under: one of the nine that every agent's slices have, where the agent's name says the same thing, and its own where it does not.
pub(super) fn id_of(name: &str) -> String {
    let known = match name.trim().to_lowercase().as_str() {
        "system prompt" => Known::SYSTEM_PROMPT,
        "system tools" | "tools" | "tool definitions" => Known::TOOLS,
        "mcp tools" | "mcp & dynamic tools" => Known::MCP,
        "custom agents" | "subagent definitions" => Known::SUBAGENTS,
        "memory files" | "instruction files" | "rules" => Known::RULES,
        "skills" => Known::SKILLS,
        "messages" | "conversation" => Known::CONVERSATION,
        "summarized conversation" => Known::SUMMARIZED,
        "other" => Known::OTHER,
        _ => return own_id(name),
    };
    known.to_string()
}

/// A count of tokens as an agent writes it: `270k`, `1M`, `1,000k`, `200000`, `850`; none for what is not a count (a negative, `NaN`, `inf`, or more than a hundred million).
pub(super) fn amount_of(words: &str) -> Option<u64> {
    let words = words.trim();
    let (number, scale) = match words.chars().last()? {
        'k' | 'K' => (&words[..words.len() - 1], 1_000.0),
        'm' | 'M' => (&words[..words.len() - 1], 1_000_000.0),
        _ => (words, 1.0),
    };
    let size = (number.replace(',', "").parse::<f64>().ok()? * scale).round();
    (0.0..=100_000_000.0).contains(&size).then_some(size as u64)
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod supplied_tests;
