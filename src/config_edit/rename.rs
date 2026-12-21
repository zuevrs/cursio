//! Calling a computer of the list by another name (`Change::RenameMachine`): the entry `[[machine]]` that has the name, and every place of the file that names it, so that the file does not name a computer
//! that is not there any more. The words of a name are compared as the rest of this file compares them (`set_in_entry`: a space and a dash are one, and letters are not told by their case).

use super::*;

/// A name as the file reads it: its words joined by a dash, in lower case and in the one form of the letters (`fold::lower`, which a letter written as itself and as a letter and its mark apart,
/// and `İ` and `i`, are one letter to). Only what is compared: the name that the file keeps is the one that was typed.
pub(super) fn word(text: &str) -> String {
    crate::fold::held(text)
}

/// Renames the computer `from` to `to` in `doc`: its `[[machine]]` entry, the `machine` and the name (`box:3000`) of its `[[forward]]`s, the `machine` of the `[[schedule]]`s that run on it and of the `[[voice_term]]`s that are kept for its projects, and its
/// place in `machine_order` and in `computers_disconnected`, and what a Manager may put on it (`[[orchestration.computer]]`). What is written after a value on its line stays. The name of another computer, in whatever letters, is not taken, and a computer that is not in the file is an error.
pub(super) fn machine(doc: &mut DocumentMut, from: &str, to: &str) -> Result<(), String> {
    let (wanted, to) = (word(from), to.trim());
    let fresh = word(to);
    let root = doc.as_table_mut();
    let Some(Item::ArrayOfTables(machines)) = root.get_mut("machine") else {
        return Err(tr_f!("no [[{array}]] in the settings file is called {name}", array = "machine", name = from));
    };
    let names: Vec<String> = machines.iter().map(|table| table.get("name").and_then(Item::as_str).unwrap_or_default().to_string()).collect();
    let Some(at) = names.iter().position(|name| word(name) == wanted) else {
        return Err(tr_f!("no [[{array}]] in the settings file is called {name}", array = "machine", name = from));
    };
    if fresh.is_empty() {
        return Err(tr!("a computer needs a name").to_string());
    }
    if names.iter().enumerate().any(|(other, name)| other != at && word(name) == fresh) {
        return Err(tr_f!("a [[machine]] called {name} is in the settings file already", name = to));
    }
    if names[at] == to {
        return Ok(());
    }
    if let Some(table) = machines.get_mut(at) {
        put_value(table, "name", Value::from(to));
    }
    if let Some(Item::ArrayOfTables(forwards)) = root.get_mut("forward") {
        for table in forwards.iter_mut() {
            if table.get("machine").and_then(Item::as_str).is_some_and(|named| word(named) == wanted) {
                put_value(table, "machine", Value::from(to));
                // A forward is named for its computer and its port (`box:3000`): the name follows the computer.
                let name = table.get("name").and_then(Item::as_str).map(str::to_string);
                if let Some(name) = name
                    && let Some((head, port)) = name.rsplit_once(':')
                    && word(head) == wanted
                {
                    put_value(table, "name", Value::from(format!("{to}:{port}")));
                }
            }
        }
    }
    // The corrected words of dictation are kept for a project's folder on a computer, so they follow it.
    for array in ["schedule", "voice_term"] {
        if let Some(Item::ArrayOfTables(entries)) = root.get_mut(array) {
            for table in entries.iter_mut() {
                if table.get("machine").and_then(Item::as_str).is_some_and(|named| word(named) == wanted) {
                    put_value(table, "machine", Value::from(to));
                }
            }
        }
    }
    for key in ["machine_order", "computers_disconnected"] {
        if let Some(Item::Value(Value::Array(order))) = root.get_mut(key) {
            for value in order.iter_mut() {
                if value.as_str().is_some_and(|named| word(named) == wanted) {
                    let decor = value.decor().clone();
                    let mut renamed = Value::from(to);
                    *renamed.decor_mut() = decor;
                    *value = renamed;
                }
            }
        }
    }
    // What a Manager may put on the computer is kept for it under its new name, and no entry is left for another computer that is given the old one later.
    super::computer_work::renamed(doc, from, to);
    Ok(())
}
