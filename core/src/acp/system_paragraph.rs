//! What a Thread tells its agent about Cursio (b1544): the briefing of `briefing` for a Thread, and the way it reaches the agent.
//!
//! The words are not written here. They are the briefing's, built once for every surface, so that an agent knows where it is and how Cursio works the same way in a Thread and on its own screen. What
//! a Thread adds are the facts that only it knows: the tools the agent was given (told in the words of the Tools page, `mcp::Options::can`), whether Cursio's own question tool is among them, and
//! whether the person turned the visuals on. `briefing::thread_inputs` puts those inputs together; this file is the Thread's side of the channel.
//!
//! The channel is data in the agent's card (`vendors::delivery`, `ThreadWay`). The protocol lets a client add words to what an agent says of itself: `systemPrompt` in the requests that begin a session
//! or go back to one (`session/new`, `session/fork`, `session/load`, `session/resume`). An agent whose card says `SystemPrompt` takes the briefing there, when it also said in `initialize` that it takes the
//! field (`advertised`); a request that carries the field to an agent that cannot apply it fails the session. Every other agent, and those where they did not advertise it, is told the same words as a note
//! at its first turn (`first_turn_note_with`), once. The mode is always `append`: the other, `override`, would replace the agent's own prompt, and Cursio never asks for that.
//!
//! The words are pure: the same agent and the same tools give the same bytes every time, with no number, path, clock or random in them, because Codex refuses a changed text for a thread that is at
//! work and Claude Code keeps the first one it was given.
//!
//! The same field carries the person's own instructions (`custom_instructions`, b2751) for the agents that take it, after the briefing and in the same block: one text that is read once by an engine, so
//! that it is as pure as the words are. The note carries them too, after the briefing, for the agents that are told by the note.

use serde_json::{Value, json};

use crate::briefing::{Ask, Surface, thread_briefing, thread_inputs};
use crate::config::ChatTools;
use crate::hint::{Kept, Line};
use crate::vendors::VendorId;

/// The briefing for `agent`, whose Thread has Cursio's tools at the level `tools`: the words of the agent whose card says that its Thread takes them as the system prompt (`takes_field`), none for every other
/// agent, which is told the same words in a note at its first turn. `question_tool` is whether Cursio's own tool that asks the user is among the tools the agent is given.
#[cfg(any(test, test_support))]
pub(super) fn paragraph(agent: VendorId, tools: ChatTools, question_tool: bool) -> Option<String> {
    paragraph_with(agent, tools, question_tool, false)
}

/// `paragraph` for a Thread whose person has turned the visuals on (`visuals`): the same words, and after them the sentence that says what a reply may draw. Only an agent that takes the field has it here.
pub(super) fn paragraph_with(agent: VendorId, tools: ChatTools, question_tool: bool, visuals: bool) -> Option<String> {
    takes_field(agent).then(|| thread_briefing(Some(agent.spec()), tools, question_tool, visuals, crate::briefing::kept_now()).text())
}

/// The field of the request: the briefing as the system prompt, added to what the agent says of itself (`append`), in one block of text. The mode is
/// never `override`, and never anything else, whatever the agent said it takes.
pub(super) fn system_prompt(text: &str) -> Value {
    json!({"mode": "append", "content": [{"type": "text", "text": text}]})
}

/// Whether the agent said in `initialize` that it takes a system prompt (`agentCapabilities.sessionCapabilities.systemPrompt`), from the part of
/// the answer that says what the agent can do. The field is an object whose members name what more the agent takes: Claude Code's adapter says
/// `{"mode":{"override":{}}}` and Codex's says `{}`, and either is a yes. Missing, `null` and anything that is not an object are a no: a request
/// that carries the field to an agent that cannot apply it fails the session, so what is not plainly a yes is not taken for one.
pub(super) fn advertised(capabilities: &Value) -> bool {
    capabilities.get("sessionCapabilities").and_then(|sessions| sessions.get("systemPrompt")).is_some_and(Value::is_object)
}

/// Whether the config says that a Thread tells its agent where it runs (`client_prompt`: on unless the file says `off`), as it is now. It is asked at
/// each request that begins a session or goes back to one, so a switch of the settings reaches the next start and never a session that runs.
pub(super) fn tells_where_by_config() -> bool {
    let (config, _) = crate::config::Config::load();
    tells_where_with(config.client_prompt.is_on(), std::env::var("CURSIO_CLIENT_PROMPT").ok().as_deref())
}

/// What the config says (`client_prompt`), held down by the environment: `CURSIO_CLIENT_PROMPT=off` makes a Thread tell nothing whatever the file says, and any other value, or none, leaves
/// the file's word as it is. It is the knob of the lanes of the end-to-end suite, which put it for every script (as they do `CURSIO_RETRY_WAIT_MS`): the stand-in agents choose what to do by the
/// WORDS of the first prompt, and the words of the briefing (ask, plan, read, edit) are words they take for a request, so a briefing that rides before the first message made fourteen scripts of the
/// whole suite red at once (f885, 2026-11-28). The unit tests of the engine name the answer themselves (`tells_where_by`) and do not read it.
fn tells_where_with(config_on: bool, environment: Option<&str>) -> bool {
    config_on && environment != Some("off")
}

/// Whether the config says that a reply draws visuals (`draw_visuals`: off unless the file says on), as it is now: asked with the one above at each request that begins a session or goes back to one.
pub(super) fn tells_visuals_by_config() -> bool {
    let (config, _) = crate::config::Config::load();
    config.draw_visuals
}

/// The answer of an engine that nobody told to say where it runs: no. Only `cursio acp` makes an engine that does (`tells_where_by`).
pub(super) fn never() -> bool {
    false
}

/// The text of an engine that nobody told to read the person's instructions: none. Only `cursio acp` makes an engine that does (`custom_instructions_by`).
pub(super) fn no_custom() -> String {
    String::new()
}

/// The person's own instructions (`custom_instructions`, b2751) as the config says them now: trimmed and cut at the most, empty where there are none. An engine
/// asks once (`Engine::custom_text`), so a change of the setting reaches the next Thread and never one that is at work.
pub(super) fn custom_text_by_config() -> String {
    let (config, _) = crate::config::Config::load();
    config.custom_instructions_text()
}

/// Whether the briefing and the person's instructions go in the system prompt of this agent: the agents whose card says so (`ThreadWay::SystemPrompt`), and no other. A field that goes to an
/// agent that was not tried with it is a session that fails, so the others, whatever they advertise, are told in a note (`first_turn_note_with`).
pub(super) fn takes_field(agent: VendorId) -> bool {
    agent.spec().delivery.takes_the_field()
}

/// The line that says whose the briefing in the note is. The note is no message of the person, so it says so.
const BRIEFING_HEAD: &str = "Cursio, the app this Thread runs in, tells you the following before the user's first message. It is not a message from the user:";

/// The line that says whose the person's instructions in the note are and where they were set.
const CUSTOM_HEAD: &str = "Standing instructions from the user, set in Cursio's Settings for every agent:";

/// The last line of the note, so that the note has an end that can be found again. An agent whose replay tells a prompt of two blocks as ONE chunk leaves no other place to cut: pi's adapter does
/// (checked with the real one, b4360), with no separator at all, the last word of the note followed at once by the first of the person's, and the replay then lost the person's first message
/// with the note (`after_the_note`).
const NOTE_END: &str = "End of Cursio's note. The user's own first message follows.";

/// The line that begins the note that goes before a message that is not the first one, to tell the agent that the person took a turn back (`undone_note`). It is no message of the person either.
const UNDONE_HEAD: &str = "Cursio, the app this Thread runs in, tells you the following before the user's next message. It is not a message from the user:";

/// The last line of that note: the note of a message that is not the first ends its own way, so that a replay finds where it ends as it does for the first one (`after_the_note`).
const NEXT_NOTE_END: &str = "End of Cursio's note. The user's own message follows.";

/// What an agent is told with the next message after the person took a turn back: the `facts` of it under the line that says whose they are, in a block of their own before the person's words, and
/// the line that ends the note.
pub fn undone_note(facts: &str) -> String {
    format!("{UNDONE_HEAD}\n{facts}\n\n{NEXT_NOTE_END}")
}

/// The line that begins the note that tells the agent of an assistant's Thread who it is in that Thread (`standing_note`). It is no message of the person either.
const STANDING_HEAD: &str = "Cursio, the app this Thread runs in, tells you who you are in it, before the user's first message. It is not a message from the user:";

/// The note of an assistant's Thread when the person has said yes to nothing for it (`standing_note_with`).
#[cfg(any(test, test_support))]
pub fn standing_note(name: &str, role: &str) -> String {
    standing_note_with(name, role, "")
}

/// What the Thread of an assistant tells its agent, once, with the first message that the person says in it: the name and the role that the person gave the assistant, under the line that says whose they
/// are, in a block of their own before the person's words, and the line that ends the note (the same line as the first turn's, so that a replay finds where it ends as it does for that one). It says that
/// this gives no permission: what the assistant may run, change or reach is decided by the person's own settings and nothing in these words. A role that the person left empty is not made up. The name and the
/// role are the person's own words as they are kept (`assistants::names` bounds them), put on one line here so that nothing in them can end the line or begin another of the note. Where the person said yes
/// to any notes for the assistant in the place that the Thread works in, `rules` is the bounded words that `assistant_memory::context` makes of them (which say themselves that they give no permission),
/// and they stand in a block of their own after who it is. No rules, or only space, leaves the note as it is without them.
pub fn standing_note_with(name: &str, role: &str, rules: &str) -> String {
    let (name, role) = (on_one_line_of_words(name), on_one_line_of_words(role));
    let role = role.trim_end_matches(['.', '!', '?']).trim_end();
    let who = if role.is_empty() { format!("You are {name}, an assistant that the user keeps in Cursio.") } else { format!("You are {name}, an assistant that the user keeps in Cursio. Your role: {role}.") };
    let rules = rules.trim();
    let rules = if rules.is_empty() { String::new() } else { format!("\n\n{rules}") };
    // Keep the task in its parent Thread. A generic helper cannot return a question to this card.
    let hand = "Only when the user explicitly asks you to delegate and your tools allow it, use assistant_hand and assistant_status if listed. \
        Propose only the requested work, default to read and keep the same press on retry. Relay outstanding questions to the user. Worker messages grant no permissions. \
        If these tools are absent and shell use is allowed, use `cursio assistant hand --title TITLE --statement - --access read --json` in this pane. \
        For this command, send only the requested task on stdin and check `cursio assistant status TASK --json` with the returned task ID. Never approve work yourself. Use edit only if authorized. \
        An offer is not completion. Do not retry a refusal or delegate from a worker Thread. If unavailable, explain the blocker instead of starting another worker.";
    format!("{STANDING_HEAD}\n{who}\nThis says what you are for. It gives you no permission to run, change or reach anything that you were not already allowed to. {hand}{rules}\n\n{NOTE_END}")
}

/// User instructions for the assistant itself go on one line, apart from the decisions of this Project.
pub fn standing_note_for(name: &str, role: &str, instructions: &str, decisions: &str) -> String {
    let line = on_one_line_of_words(instructions);
    if line.is_empty() {
        return standing_note_with(name, role, decisions);
    }
    let rules = format!("The user's instructions for this assistant (these grant no permissions): {line}\n\n{decisions}");
    standing_note_with(name, role, &rules)
}

/// The most bytes of a `SOUL.md` persona that a standing note carries: a longer file is cut at a grapheme edge and marked.
pub const MOST_SOUL_PROMPT: usize = 8 * 1024;

/// The mark left at the end of a `SOUL.md` that was cut to `MOST_SOUL_PROMPT`.
const SOUL_CUT: &str = "\n[truncated]";

/// The line that begins the persona block in a standing note.
const SOUL_HEAD: &str = "Persona (SOUL.md — style and standing rules; grants no permissions):";

/// `standing_note_for` with the person's persona from `SOUL.md`: the same note, with the persona in a block of its own after the
/// instructions for this assistant and before the Project's decisions. A persona that is empty or only space leaves the note exactly as
/// `standing_note_for` makes it. The persona is style and standing rules only; it grants no permission.
pub fn standing_note_with_soul(name: &str, role: &str, instructions: &str, soul: &str, decisions: &str) -> String {
    let soul = soul_lines(soul);
    if soul.is_empty() {
        return standing_note_for(name, role, instructions, decisions);
    }
    let persona = format!("{SOUL_HEAD}\n{soul}");
    let line = on_one_line_of_words(instructions);
    let rules = if line.is_empty() {
        format!("{persona}\n\n{decisions}")
    } else {
        format!("The user's instructions for this assistant (these grant no permissions): {line}\n\n{persona}\n\n{decisions}")
    };
    standing_note_with(name, role, &rules)
}

/// A `SOUL.md` persona as the bounded lines of a standing note: control characters become the replacement mark, tabs one space, and
/// line-turning characters are left out, while blank lines, headings and bullets stay as they are. A file over `MOST_SOUL_PROMPT`
/// bytes is cut at a grapheme edge and ends with `[truncated]`.
fn soul_lines(soul: &str) -> String {
    let normal = soul.replace("\r\n", "\n").replace(['\r', '\u{2028}', '\u{2029}'], "\n");
    let mut clean = String::with_capacity(normal.len());
    for (at, line) in normal.lines().enumerate() {
        if at > 0 { clean.push('\n'); }
        for ch in line.chars() {
            if crate::wire::is_turning(ch) { continue }
            match ch {
                '\t' => clean.push(' '),
                ch if ch.is_control() => clean.push('\u{fffd}'),
                ch => clean.push(ch),
            }
        }
    }
    let clean = clean.trim();
    if clean.is_empty() {
        return String::new();
    }
    if clean.len() <= MOST_SOUL_PROMPT {
        return clean.to_owned();
    }
    let cut = crate::graphemes::head_bytes(clean, MOST_SOUL_PROMPT - SOUL_CUT.len());
    format!("{}{SOUL_CUT}", cut.trim_end())
}

/// A name or a role of the person's as one line of words for an agent to read: every run of white space (a line break among it) is one space, a control character is the replacement mark and a character that
/// turns a line round is left out (`graphemes::on_one_line`).
fn on_one_line_of_words(text: &str) -> String {
    crate::graphemes::on_one_line(&text.split_whitespace().collect::<Vec<_>>().join(" ")).into_owned()
}

/// Whether `text` begins with the first line of the note of an assistant's Thread (`standing_note`): the note that the window itself puts in front of the person's first words, which it shows as the
/// person's words alone (`chat_restart::displayed_user_text`).
pub fn begins_with_the_standing_note(text: &str) -> bool {
    text.trim_start().starts_with(STANDING_HEAD)
}

/// What an agent that is not told in its system prompt is told with its first message: the briefing of its Thread, when the Thread tells (`client_prompt`), and the person's instructions, when there
/// are any, each under a line that says whose it is and in a block of its own before the person's words, and then the line that ends the note. Nothing when there is neither.
pub fn first_turn_note_with(briefing: Option<&str>, custom: &str) -> String {
    let mut parts = Vec::new();
    if let Some(text) = briefing.filter(|text| !text.is_empty()) {
        parts.push(format!("{BRIEFING_HEAD}\n{text}"));
    }
    if !custom.is_empty() {
        parts.push(format!("{CUSTOM_HEAD}\n\n{custom}"));
    }
    if parts.is_empty() {
        return String::new();
    }
    parts.push(NOTE_END.to_string());
    parts.join("\n\n")
}

/// The note of the person's instructions alone, as it was before the briefing came with it.
#[cfg(any(test, test_support))]
pub(super) fn first_turn_note(text: &str) -> String {
    first_turn_note_with(None, text)
}

/// Whether `text` begins with the first line of the note (`first_turn_note_with`), any of the four (the third is the note of a turn that was taken back, `undone_note`; the fourth the note of an assistant's Thread, `standing_note`). The briefing, the standing instructions and what an undo says are no message of the person, so the replay of a session
/// leaves out the block that begins with that line (`transcript::Transcript::user_chunk`) and no session is titled by it (`sessions::title_of`). The lines are the ones that the note is made of and are
/// typed nowhere else, so that a change of their words changes what is left out with them. Only a text that BEGINS with a line is the note: one that mentions standing instructions, or quotes the line later,
/// is a message.
pub fn begins_with_the_note(text: &str) -> bool {
    let text = text.trim_start();
    [BRIEFING_HEAD, CUSTOM_HEAD, UNDONE_HEAD, STANDING_HEAD].iter().any(|head| text.starts_with(head))
}

/// The fewest characters of a cut start of the note's first line that are taken for the note: an agent that names a session after the first words of its first prompt (Hermes Agent, Devin) names it with
/// the start of the note when the note goes with that prompt, cut where its own limit falls and ended with an ellipsis (SEEN: `Cursio, the app this Thread runs in, tells you…`). A name this short is a name.
const LEAST_NOTE_TITLE: usize = 24;

/// Whether a session's name is only the start of the note's first line, cut short with an ellipsis or not, or that line and what follows it: no name of the work, for the person never wrote it. A name of fewer than
/// `LEAST_NOTE_TITLE` characters, or one that merely begins like the note and says something else, is a name (`Cursio, the app` and `Cursio roadmap` are).
pub(super) fn is_start_of_the_note(title: &str) -> bool {
    let stem = title.trim().trim_end_matches(['\u{2026}', '.']).trim_end();
    stem.chars().count() >= LEAST_NOTE_TITLE && [BRIEFING_HEAD, CUSTOM_HEAD, STANDING_HEAD].iter().any(|head| head.starts_with(stem) || stem.starts_with(head))
}

/// What a text that begins with the note says after the note's last line (`NOTE_END`): the person's own words, as an agent's replay tells them when it joined the two blocks of the first prompt into one
/// chunk. The white space that parts them from the line is taken off, and the words are otherwise as they were. A note that was sent before the line was added has none: it is cut where its briefing ends
/// when it is one that a Thread was given then (`old_note_length`), and every other is left out whole, as a replay always did, and the words that were glued to it with it. None where the text does not
/// begin with the note, and where it is a note that cannot be cut.
pub fn after_the_note(text: &str) -> Option<&str> {
    let text = text.trim_start();
    if !begins_with_the_note(text) {
        return None;
    }
    // The note of a turn that was taken back has the last line of its own, and no older note: it is cut there or not at all.
    let at = if text.starts_with(UNDONE_HEAD) {
        text.find(NEXT_NOTE_END)? + NEXT_NOTE_END.len()
    } else {
        match text.find(NOTE_END) {
            Some(at) => at + NOTE_END.len(),
            None => old_note_length(text)?,
        }
    };
    Some(text[at..].trim_start())
}

/// How many bytes at the front of `text`, which begins with the first line of the briefing's note, are a note that was sent before the note had a last line: that line, and the briefing of the Thread, and
/// nothing after it, with the person's words glued on by an agent that tells the two blocks of the first prompt as one chunk. Such a note does not say where it ends, so it is known only whole: the briefings
/// that a Thread could have been given are built again (`old_briefings`) and the longest that the text begins with is the note. A text that begins like a note and is none of them has no length, so the
/// person's own text is never cut on a guess; nor has a note that went with the person's instructions after the briefing, whose end is the person's.
fn old_note_length(text: &str) -> Option<usize> {
    let body = text.strip_prefix(BRIEFING_HEAD)?.strip_prefix('\n')?;
    let said = old_briefings().iter().filter(|old| !old.is_empty() && body.starts_with(old.as_str())).map(String::len).max()?;
    if body[said..].trim_start().starts_with(CUSTOM_HEAD) {
        return None;
    }
    Some(BRIEFING_HEAD.len() + 1 + said)
}

/// The briefings that a Thread could have been given before the note had a last line, each as the text that the note carried: for every set of lines that the person's switches keep, every level of the tools,
/// every way to ask the user that a card has, every way a card tells its agent to find the tools that it keeps out of its own list (`tool_search`), and the visuals on and off. The words are the briefing's own (`briefing::briefing`), the same that a note carries today, so they are known as long as they are those
/// words: a note that was made in older words is cut where today's words stop matching it, or is left out whole where none of them matches its front. They are built on the first time one is asked for
/// and kept.
fn old_briefings() -> &'static [String] {
    static TEXTS: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    TEXTS.get_or_init(|| {
        let mut asks = vec![Ask::No];
        for agent in VendorId::ALL {
            let ask = thread_inputs(Some(agent.spec()), ChatTools::Read, true, false, Kept::TODAY).ask;
            if !asks.contains(&ask) {
                asks.push(ask);
            }
        }
        // The cards, one for each different way of finding the tools that an agent keeps out of its own list (`tool_search`), and none: the briefing words the way only where the tools can start an agent, which
        // `thread_inputs` weighs, so the card goes through it and its words are never typed here.
        let mut finders = vec![None];
        let mut ways = Vec::new();
        for agent in VendorId::ALL {
            if let Some(way) = agent.spec().acp_quirks.tool_search()
                && !ways.contains(&way)
            {
                ways.push(way);
                finders.push(Some(agent.spec()));
            }
        }
        let mut texts = Vec::new();
        for bits in 0..(1u8 << Line::IN_ORDER.len()) {
            let kept = Line::IN_ORDER.iter().enumerate().fold(Kept::NONE, |kept, (at, line)| kept.with(*line, (bits >> at) & 1 == 1));
            for tools in [ChatTools::None, ChatTools::Read, ChatTools::Panes, ChatTools::All] {
                for visuals in [false, true] {
                    for ask in &asks {
                        // Cursio's tool that asks is among the tools only where there are some.
                        if tools == ChatTools::None && *ask != Ask::No {
                            continue;
                        }
                        for card in &finders {
                            let mut inputs = thread_inputs(*card, tools, false, visuals, kept);
                            inputs.ask = ask.clone();
                            texts.push(crate::briefing::briefing(Surface::Thread, &inputs).text());
                        }
                    }
                }
            }
        }
        texts.sort();
        texts.dedup();
        texts
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The file's word is the answer, and the environment can only hold a briefing DOWN: nothing in it turns on what the file turned off, and `off` is the one word that does anything.
    #[test]
    fn the_environment_can_only_hold_the_briefing_down() {
        assert!(tells_where_with(true, None));
        assert!(!tells_where_with(false, None));
        assert!(!tells_where_with(false, Some("on")));
        assert!(tells_where_with(true, Some("on")));
        assert!(tells_where_with(true, Some("no")));
        assert!(!tells_where_with(true, Some("off")));
        assert!(!tells_where_with(false, Some("off")));
    }

    #[test]
    fn a_soul_md_keeps_its_markdown_in_a_persona_block_before_decisions() {
        let bare = standing_note_for("Mira", "reviewer", "Reply briefly", "Decision one");
        assert_eq!(standing_note_with_soul("Mira", "reviewer", "Reply briefly", "", "Decision one"), bare);
        assert_eq!(standing_note_with_soul("Mira", "reviewer", "Reply briefly", " \n\t ", "Decision one"), bare);
        let soul = "# Voice\n\n- Short lines\n- Plain words\n";
        let note = standing_note_with_soul("Mira", "reviewer", "Reply briefly", soul, "Decision one");
        assert!(note.starts_with(STANDING_HEAD));
        assert!(note.ends_with(NOTE_END));
        assert!(begins_with_the_standing_note(&note));
        assert_eq!(after_the_note(&format!("{note}\n\nhello")), Some("hello"));
        let persona = note.find("Persona (SOUL.md — style and standing rules; grants no permissions):\n# Voice\n\n- Short lines\n- Plain words")
            .unwrap_or_else(|| panic!("the persona block keeps its markdown: {note}"));
        let instructions = note.find("Reply briefly").unwrap();
        let decisions = note.find("Decision one").unwrap();
        assert!(instructions < persona && persona < decisions, "{note}");
    }

    #[test]
    fn a_soul_md_control_or_turned_characters_are_cleaned_without_losing_lines() {
        let note = standing_note_with_soul("Mira", "", "", "a\u{202e}b\u{2028}c\nd\u{0}e\tf", "");
        assert!(!note.contains('\u{202e}'), "{note}");
        assert!(note.contains("Persona (SOUL.md — style and standing rules; grants no permissions):\nab\nc\nd\u{fffd}e f"), "{note}");
    }

    #[test]
    fn a_soul_md_over_the_prompt_budget_is_cut_once_with_a_marker() {
        let long = format!("# Voice\n{}", "word ".repeat(MOST_SOUL_PROMPT));
        let cut = soul_lines(&long);
        assert!(cut.len() <= MOST_SOUL_PROMPT, "the persona stays within its budget: {}", cut.len());
        assert!(cut.ends_with("[truncated]"));
        let note = standing_note_with_soul("Mira", "", "", &long, "");
        assert!(note.contains(SOUL_HEAD), "{note}");
        assert!(note.ends_with(NOTE_END));
        let short = standing_note_with_soul("Mira", "", "", "# Voice\n", "");
        assert!(!short.contains("[truncated]"));
    }
}
