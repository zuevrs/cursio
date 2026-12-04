//! What the tests of the helper cards of Devin, Antigravity, Hermes Agent, Gemini CLI and Grok share: a Thread of one agent at work on a message, and the reading of what the window was told of the rows, the words
//! under them and the roster. The frames themselves stand in the test of each agent, as the program sent them (a stand-in: no real agent is run).

use super::dialect_helpers::thread_of;
use super::*;
use crate::vendors::VendorId;

/// A Thread of `vendor`, up, and at work on one message.
pub(super) fn at_work(vendor: VendorId) -> Talk {
    let mut talk = Talk::new(thread_of(vendor));
    talk.up();
    talk.heard();
    talk.says(chat::Input::Say { text: "hand a piece of this to a helper".into(), files: vec![] });
    talk.heard();
    talk
}

/// A row as the window was told it began (`chat::Event::ToolBegan`).
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Row {
    pub id: String,
    pub title: String,
    pub kind: String,
    pub parent: Option<String>,
    pub agent: Option<String>,
    pub args: Option<String>,
}

/// The rows that began, as each was told LAST (a row is told again when more is known of it), in the order that each was first told.
pub(super) fn rows(told: &[chat::Event]) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    for event in told {
        if let chat::Event::ToolBegan { id, title, kind, parent, agent, args } = event {
            let row = Row { id: id.clone(), title: title.clone(), kind: kind.clone(), parent: parent.clone(), agent: agent.clone(), args: args.clone() };
            match rows.iter_mut().find(|known| known.id == *id) {
                Some(known) => *known = row,
                None => rows.push(row),
            }
        }
    }
    rows
}

/// The row `id`, as it was told last.
pub(super) fn row(told: &[chat::Event], id: &str) -> Option<Row> {
    rows(told).into_iter().find(|row| row.id == id)
}

/// The words of the lines under a row, one to a line.
pub(super) fn words(details: &[Detail]) -> String {
    details
        .iter()
        .map(|detail| match detail {
            Detail::Output(line) => line.clone(),
            other => format!("{other:?}"),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Each time the window was told that the row `id` ended: whether it went well and what stood under it, in order.
pub(super) fn endings(told: &[chat::Event], id: &str) -> Vec<(bool, String)> {
    told.iter()
        .filter_map(|event| match event {
            chat::Event::ToolEnded { id: said, ok, details, .. } if said == id => Some((*ok, words(details))),
            _ => None,
        })
        .collect()
}

/// What the card that rests on the row `id` was told it holds.
pub(super) fn assigned(told: &[chat::Event], id: &str) -> Option<String> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Assigned { id: said, text } if said == id => Some(text.clone()),
        _ => None,
    })
}

/// The helpers that the roster was told, in the last list that it was told.
pub(super) fn roster(told: &[chat::Event]) -> Vec<plan::Subagent> {
    told.iter().rev().find_map(|event| if let chat::Event::Subagents { items } = event { Some(items.clone()) } else { None }).unwrap_or_default()
}

/// The rows of the kind that says a helper (`subagent`): the cards.
pub(super) fn cards(told: &[chat::Event]) -> Vec<Row> {
    rows(told).into_iter().filter(|row| row.kind == "subagent").collect()
}

/// Whether any row that the window was told began is titled with the Thread's own word for a call that said nothing of itself.
pub(super) fn has_nameless_row(told: &[chat::Event]) -> bool {
    rows(told).iter().any(|row| row.title == "tool call")
}
