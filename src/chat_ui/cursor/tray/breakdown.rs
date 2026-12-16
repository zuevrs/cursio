//! What the tray says of the parts of the context: the legs of its legend and the pieces of its bar, made of a snapshot (`chat::parts`) and of nothing else.
//!
//! A part is listed only where the agent said it (or where the total it said leaves a remainder, which is `Other` and says that it was made here), in the order of the legend that every agent has
//! (`figures::Shape`), with the window's own words for the eight that every agent has and the agent's for the rest. Each carries what its tip says: the count, the share and of what the share is, and who
//! counted it. Nothing here is drawn; `legend.rs` draws it, and a test reads it with no window.

use crate::chat::parts::{Known, Measure, Source, figures::Shape};
use crate::chat;

/// A part of the context, as a row of the legend and a piece of the bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct Leg {
    /// Stable: it names the part to a script, to the report that a press opens, and to the hue.
    pub id: String,
    pub name: String,
    /// Its count, as the one writer of tokens spells it.
    pub value: String,
    pub tokens: u64,
    /// What its tip says under its name, a line each.
    pub facts: Vec<String>,
    /// The part of the total that no category covers: made here.
    pub residual: bool,
}

/// The parts that the tray draws, with the scale they are drawn in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct Breakdown {
    pub legs: Vec<Leg>,
    /// What the pieces of the bar come to, and how much the bar is: the room that is left of it is the track that no piece covers.
    pub used: u64,
    pub track: u64,
    /// The window, where it is known; how much of it is used in whole percent (cut down); and what is left of it.
    pub window: Option<u64>,
    pub percent: Option<u64>,
    pub free: Option<u64>,
    /// Where the figures are from, in one line.
    pub caption: String,
    /// Some of the figures are an estimate: the readout says `~` before them.
    pub estimated: bool,
}

/// The window's own words for a part: the eight that every agent has, and `Other`; the agent's own for any other.
pub(in crate::chat_ui) fn words_of(id: &str, said: &str) -> String {
    let words: &str = match id {
        Known::SYSTEM_PROMPT => tr!("System prompt"),
        Known::TOOLS => tr!("Tool definitions"),
        Known::RULES => tr!("Rules"),
        Known::SKILLS => tr!("Skills"),
        Known::MCP => tr!("MCP & dynamic tools"),
        Known::SUBAGENTS => tr!("Subagent definitions"),
        Known::SUMMARIZED => tr!("Summarized messages"),
        Known::CONVERSATION => tr!("Messages"),
        Known::OTHER => tr!("Other"),
        _ => said,
    };
    words.to_string()
}

/// A share in tenths of a percent, as it is written: `84.4%`, and `<0.1%` for a count that is something and less than that.
pub(in crate::chat_ui) fn tenths_words(tenths: u64) -> String {
    if tenths == 0 { "<0.1%".to_string() } else { format!("{}.{}%", tenths / 10, tenths % 10) }
}

/// What a share is a share OF, in words: the window where it is the whole of the bar, else what was counted.
pub(in crate::chat_ui) fn of_words(shape: &Shape) -> String {
    match shape.window {
        Some(window) if shape.denominator() == window => tr_f!("of the {window} window", window = chat::compact(window)),
        _ => tr_f!("of the {total} counted", total = chat::compact(shape.total)),
    }
}

/// Where the figures of a snapshot are from, in one line, for the agent called `who`.
pub(in crate::chat_ui) fn caption_of(source: Source, estimated: bool, who: &str) -> String {
    match source {
        Source::ClaudeContext | Source::OmpContext => tr_f!("Estimated by {agent} from /context", agent = who),
        Source::Local => tr!("Estimated by Cursio from this Thread").to_string(),
        Source::Agent | Source::Unknown => {
            if estimated {
                tr_f!("Estimated by {agent}", agent = who)
            } else {
                tr_f!("Counted by {agent}", agent = who)
            }
        }
    }
}

/// The line of a tip that says who counted a part.
pub(in crate::chat_ui) fn counted_by(measure: Measure, who: &str) -> String {
    match measure {
        Measure::Reported => tr_f!("Counted by {agent}", agent = who),
        Measure::Estimated => tr_f!("Estimated by {agent}", agent = who),
        Measure::Local => tr!("Estimated by Cursio from this Thread").to_string(),
    }
}

/// The breakdown that `shape` makes for the tray, where it has a part to list. `who` is the agent, `source` where the snapshot came from.
pub(in crate::chat_ui) fn breakdown_of(shape: &Shape, source: Source, who: &str) -> Option<Breakdown> {
    if shape.slices.is_empty() {
        return None;
    }
    let of = of_words(shape);
    let legs = shape
        .slices
        .iter()
        .map(|slice| {
            let mut facts = vec![tr_f!("{tokens} tokens \u{b7} {share} {of}", tokens = chat::compact(slice.tokens), share = tenths_words(shape.share_tenths(slice.tokens)), of = of)];
            if slice.residual {
                facts.push(tr!("What the total holds that no part names").to_string());
            } else {
                facts.push(counted_by(slice.measure, who));
            }
            if slice.items > 0 {
                facts.push(tr_n!(slice.items, "{n} item listed", "{n} items listed"));
            }
            Leg { id: slice.id.clone(), name: words_of(&slice.id, &slice.name), value: chat::compact(slice.tokens), tokens: slice.tokens, facts, residual: slice.residual }
        })
        .collect();
    Some(Breakdown {
        legs,
        used: shape.total,
        track: shape.denominator().max(shape.total),
        window: shape.window,
        percent: shape.percent(),
        free: shape.free,
        caption: caption_of(source, shape.estimated, who),
        estimated: shape.estimated,
    })
}

#[cfg(test)]
mod tests;
