//! What a parent's row says when the server refused to start an agent for it, and what that note means: the words of the caps (`refused: one level only; Settings, Agents`) put short, and
//! read back as a sentence for a tooltip. Plain text work with no window in it: the server's own refusals are worded for the command line and the window reads them from here.

/// The number that follows `label` in a refusal of the server (`max_depth = 1`, `already started 6 agents`), if any.
fn number_after(message: &str, label: &str) -> Option<u32> {
    let rest = message.split(label).nth(1)?;
    let digits: String = rest.trim_start().chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

/// The one line that a parent's row says when the server refused to start an agent for it (`refused: 6 agents already; Settings,
/// Agents`): what the server said for the command line's sake, put short and with where to change it. A refusal that is not one of the
/// caps is said as the server said it, cut to a line.
pub fn refusal_note(message: &str) -> String {
    // The words of the note are the key that `refusal_hint` reads its cap back by (and the person's window shows them as they are), so they are not asked
    // of the language: a note in other words would find no hint. A hint is said in the window's language.
    let message = message.trim();
    if message.contains("orchestration.enabled") || message.contains("orchestration is disabled") {
        return "refused: agents may not start agents; Settings, Agents".to_string();
    }
    if message.contains("max_depth") {
        return match number_after(message, "max_depth =") {
            Some(1) => "refused: one level only; Settings, Agents".to_string(),
            Some(levels) => format!("refused: {levels} levels only; Settings, Agents"),
            None => "refused: too deep; Settings, Agents".to_string(),
        };
    }
    if message.contains("max_children") {
        return match number_after(message, "already started") {
            Some(1) => "refused: 1 agent already; Settings, Agents".to_string(),
            Some(count) => format!("refused: {count} agents already; Settings, Agents"),
            None => "refused: too many agents; Settings, Agents".to_string(),
        };
    }
    let line = message.lines().next().unwrap_or_default();
    let line = line.strip_prefix("refused:").map_or(line, str::trim);
    let mut cut = crate::graphemes::head(line, 90).to_string();
    if line.chars().count() > 90 {
        cut.push('\u{2026}');
    }
    format!("refused: {cut}")
}

/// What the note of a refusal of the caps (`refused: one level only; Settings, Agents`) means, as a sentence for its tooltip: the note is short
/// enough for a line and says the cap by its number, which a person who never set it cannot read. None for a note that is not one of the caps.
/// The number of a full cap counts the helpers the agent has at work, or, where the ceiling on those it keeps open is what refused, the ones
/// still open, finished or idle too (the server's `at_work_refusal` and `kept_open_refusal`): it is never the number it has started, which only
/// grows. The sentence says "at work or still open" so that it is true of both.
pub fn refusal_hint(note: &str) -> Option<String> {
    let cap = note.strip_prefix("refused: ")?.strip_suffix("; Settings, Agents")?;
    Some(match cap {
        "agents may not start agents" => tr!("Starting agents from an agent is turned off.").to_string(),
        "one level only" => tr!("An agent that another agent started may not start agents of its own.").to_string(),
        "too deep" => tr!("This agent is too far down a chain of agents to start another.").to_string(),
        "too many agents" => tr!("This agent has as many helpers at work or still open as it may.").to_string(),
        "1 agent already" => tr!("This agent has 1 helper at work or still open, as many as it may.").to_string(),
        cap => match (cap.strip_suffix(" levels only"), cap.strip_suffix(" agents already")) {
            (Some(levels), _) => tr_f!("Agents may start agents {levels} levels down, no further.", levels = levels),
            (_, Some(count)) => tr_f!("This agent has {count} helpers at work or still open, as many as it may.", count = count),
            _ => return None,
        },
    })
}
