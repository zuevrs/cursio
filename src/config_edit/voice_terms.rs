//! The corrected words in the settings file (`[[voice_term]]`, `config::voice_terms`): one is added, changed or taken away, the way the other lists of the file are
//! (`Change::VoiceTerm`). What is written is held to the rule that the reader holds (`admit`, against the entries the reader keeps and the send words of the file),
//! so that what a window saves is what the next start reads, and one that would not be kept is refused whole, with the reason, before the file is touched.
//!
//! Built for tests until the Dictation page of Settings and the offer that follows a correction take it: `Change::VoiceTerm` stands behind `cfg(test)` with it.

use super::*;
use crate::config::voice_terms::{Admitted, VoiceTerm, admit, same_place, same_words};

/// One change of the list of corrected words.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TermEdit {
    /// A new entry, as the last of the list. The same words for the same place that are there already are no change; other words for them are a refusal.
    Add(VoiceTerm),
    /// The entry that says `was` (its words and its place, as `admit` tells them apart) says `now`: other words to type, or another place (one project, or all
    /// of them), where it stands, with what is said around it. It is the same refusal as an add, held against the other entries and not against itself.
    Replace { was: VoiceTerm, now: VoiceTerm },
    /// The entry that says this (its words and its place) is taken away; the last one takes the list with it. One that is not there is no change.
    Remove(VoiceTerm),
}

/// The keys that an entry is written with: the words, and the place when there is one.
fn fields(term: &VoiceTerm) -> Vec<(&'static str, String)> {
    let mut fields = vec![("heard", term.heard.clone()), ("text", term.text.clone())];
    if let Some(project) = &term.project {
        fields.push(("project", project.clone()));
        if let Some(machine) = &term.machine {
            fields.push(("machine", machine.clone()));
        }
    }
    fields
}

/// What a table of the list says, as it is written (a blank key is no key); the reader's rule is not applied.
fn written(table: &dyn toml_edit::TableLike) -> VoiceTerm {
    let word = |key: &str| table.get(key).and_then(Item::as_str).map(str::trim).filter(|word| !word.is_empty()).map(str::to_string);
    VoiceTerm { heard: word("heard").unwrap_or_default(), text: word("text").unwrap_or_default(), project: word("project"), machine: word("machine") }
}

fn is_the_one(table: &dyn toml_edit::TableLike, wanted: &VoiceTerm) -> bool {
    let one = written(table);
    same_words(&one, wanted) && same_place(&one, wanted)
}

fn not_a_list_of_tables() -> String {
    tr_f!("`{array}` is not a list of tables, so an entry cannot be changed in it", array = "voice_term")
}

/// Takes the entries that say `wanted` out, however many the file has of them. Whether there were any.
fn take_out(doc: &mut DocumentMut, wanted: &VoiceTerm) -> Result<bool, String> {
    let root = doc.as_table_mut();
    let (found, emptied) = match root.get_mut("voice_term") {
        None => return Ok(false),
        Some(Item::ArrayOfTables(tables)) => {
            let before = tables.len();
            let mut at = 0;
            while at < tables.len() {
                if tables.get(at).is_some_and(|table| is_the_one(table, wanted)) {
                    tables.remove(at);
                } else {
                    at += 1;
                }
            }
            (tables.len() < before, tables.is_empty())
        }
        Some(_) => return Err(not_a_list_of_tables()),
    };
    if emptied {
        root.remove("voice_term");
    }
    Ok(found)
}

/// Writes `now` over the first entry that says `wanted`, key by key, so that what stands around it stays; the others that say it are taken out.
fn write_over(doc: &mut DocumentMut, wanted: &VoiceTerm, now: &VoiceTerm) -> Result<bool, String> {
    let Some(Item::ArrayOfTables(tables)) = doc.as_table_mut().get_mut("voice_term") else {
        return Ok(false);
    };
    let Some(first) = (0..tables.len()).find(|at| tables.get(*at).is_some_and(|table| is_the_one(table, wanted))) else { return Ok(false) };
    if let Some(table) = tables.get_mut(first) {
        put_value(table, "heard", Value::from(now.heard.as_str()));
        put_value(table, "text", Value::from(now.text.as_str()));
        for (key, value) in [("project", &now.project), ("machine", &now.machine)] {
            match value {
                Some(value) => put_value(table, key, Value::from(value.as_str())),
                None => {
                    table.remove(key);
                }
            }
        }
    }
    // A second entry for the same words in the same place is the entry that was written over: the reader would hold the first of them.
    let mut at = first + 1;
    while at < tables.len() {
        if tables.get(at).is_some_and(|table| is_the_one(table, wanted)) {
            tables.remove(at);
        } else {
            at += 1;
        }
    }
    Ok(true)
}

/// Makes the change in `doc`. The entries and the send words that the rule is held against are the ones the reader would keep of the file as it stands.
pub(super) fn edit(doc: &mut DocumentMut, change: &TermEdit) -> Result<(), String> {
    let (read, _) = Config::parse_keeping_the_good_keys(&doc.to_string()).map_err(|error| error.to_string())?;
    let (held, send_words) = (read.voice_terms, read.voice.send_words);
    let refused = |why: crate::config::voice_terms::Refusal| why.log_words().to_string();
    match change {
        TermEdit::Add(term) => match admit(&held, term.clone(), &send_words).map_err(refused)? {
            Admitted::New(term) => add_entry(doc, "voice_term", &fields(&term)),
            Admitted::Held => Ok(()),
        },
        TermEdit::Remove(term) => take_out(doc, term).map(|_| ()),
        TermEdit::Replace { was, now } => {
            let others: Vec<VoiceTerm> = held.into_iter().filter(|one| !(same_place(one, was) && same_words(one, was))).collect();
            let present = match admit(&others, now.clone(), &send_words).map_err(refused)? {
                Admitted::New(now) => write_over(doc, was, &now)?,
                // What it becomes is an entry that is there already: the entry that was changed is the same, and goes.
                Admitted::Held => take_out(doc, was)?,
            };
            if present { Ok(()) } else { Err(tr!("that entry is not in the settings file any more").to_string()) }
        }
    }
}
