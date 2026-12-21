//! The Computers that a Manager may put new work on, as the file lists them (`[[orchestration.computer]]`, read by `dispatch::real::allowances`): one entry for each, in the order the person wrote them,
//! which is the order a start goes down to find the first one that fits. A change here finds an entry the way that reader does (the name without the blanks round it, in any case of its letters),
//! writes only the keys it is given, and leaves the rest of the entry, what is written beside it and every other entry where they stand. A Computer with no entry is never put in one that allows
//! it unless the change says how many workers it may have: a missing `workers` reads as one, so a new entry always says it.

use super::*;

/// Whether `entry`, a name as the file writes it, is the Computer called `name`: the way `dispatch::real::allowances` holds names up.
fn same(entry: &str, name: &str) -> bool {
    entry.trim().eq_ignore_ascii_case(name.trim())
}

/// The list of entries, made where `create` says so. `None` is a file that has none (and was not asked to make one); a file that has `orchestration` or `orchestration.computer` as something else is refused,
/// and left as it is, since what a person wrote there is not ours to rewrite.
fn entries(doc: &mut DocumentMut, create: bool) -> Result<Option<&mut ArrayOfTables>, String> {
    let root = doc.as_table_mut();
    if !root.contains_key("orchestration") {
        if !create {
            return Ok(None);
        }
        // It has no header of its own until it holds a key of its own: the entries stand under `[[orchestration.computer]]` and nothing says `[orchestration]` for them.
        let mut fresh = Table::new();
        fresh.set_implicit(true);
        root.insert("orchestration", Item::Table(fresh));
    }
    let Some(Item::Table(orchestration)) = root.get_mut("orchestration") else {
        return Err(tr!("`orchestration` is not a table, so a Computer cannot be listed in it").to_string());
    };
    // A table that is written as dotted keys has no place for a list of tables under it: it would be dropped when the file is written, and the change with it.
    if orchestration.is_dotted() {
        return Err(tr!("`orchestration` is written as dotted keys, so a Computer cannot be listed in it").to_string());
    }
    if !orchestration.contains_key("computer") {
        if !create {
            return Ok(None);
        }
        orchestration.insert("computer", Item::ArrayOfTables(ArrayOfTables::new()));
    }
    match orchestration.get_mut("computer") {
        Some(Item::ArrayOfTables(listed)) => Ok(Some(listed)),
        _ => Err(tr!("`orchestration.computer` is not a list of tables, so a Computer cannot be listed in it").to_string()),
    }
}

/// Where the first entry of `name` stands: the one that is read, and so the one that is written (a second entry of the name is not read at all).
fn first_of(listed: &ArrayOfTables, name: &str) -> Option<usize> {
    (0..listed.len()).find(|&at| listed.get(at).and_then(|table| table.get("name")).and_then(Item::as_str).is_some_and(|one| same(one, name)))
}

/// Sets what is given of the Computer `name`: how many workers (`0` takes it back and leaves it written down) and the folders on it that hold clones of projects. A Computer that has no entry gets one,
/// as the last, with no workers when `workers` is none. What is not given is not touched.
pub(super) fn set(doc: &mut DocumentMut, name: &str, workers: Option<u32>, folders: Option<&[String]>) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() || name.contains(char::is_control) {
        return Err(tr!("a computer needs a name").to_string());
    }
    let had_content = doc.iter().next().is_some();
    let Some(listed) = entries(doc, true)? else { return Ok(()) };
    match first_of(listed, name) {
        Some(at) => {
            if let Some(table) = listed.get_mut(at) {
                if let Some(workers) = workers {
                    put_value(table, "workers", Value::from(i64::from(workers)));
                }
                if let Some(folders) = folders {
                    put_value(table, "folders", Setting::List(folders.to_vec()).value());
                }
            }
        }
        None => {
            let mut table = Table::new();
            // A blank line apart from what stands above it, as a person would set a new block.
            table.decor_mut().set_prefix(if had_content || !listed.is_empty() { "\n" } else { "" });
            put_value(&mut table, "name", Value::from(name));
            put_value(&mut table, "workers", Value::from(i64::from(workers.unwrap_or(0))));
            if let Some(folders) = folders {
                put_value(&mut table, "folders", Setting::List(folders.to_vec()).value());
            }
            listed.push(table);
        }
    }
    Ok(())
}

/// Takes out every entry of the Computer `name`, which is what leaves with the Computer: an entry that stayed would allow whatever is put under that name later without anyone saying so. The list that is
/// left empty, and the table that only held it, go with it; a table the person wrote with keys of its own stays.
pub(super) fn drop_entries(doc: &mut DocumentMut, name: &str) {
    let Ok(Some(listed)) = entries(doc, false) else { return };
    while let Some(at) = first_of(listed, name) {
        listed.remove(at);
    }
    if !listed.is_empty() {
        return;
    }
    let root = doc.as_table_mut();
    let bare = match root.get_mut("orchestration") {
        Some(Item::Table(orchestration)) => {
            orchestration.remove("computer");
            orchestration.is_empty() && orchestration.is_implicit()
        }
        _ => false,
    };
    if bare {
        root.remove("orchestration");
    }
}

/// Puts the entries of the Computer that was called `from` under `to`, in the place where they stand. A Computer that is called by another name still has what it was allowed, and no other Computer
/// is allowed by the move.
pub(super) fn renamed(doc: &mut DocumentMut, from: &str, to: &str) {
    let Ok(Some(listed)) = entries(doc, false) else { return };
    for table in listed.iter_mut() {
        if table.get("name").and_then(Item::as_str).is_some_and(|one| same(one, from)) {
            put_value(table, "name", Value::from(to));
        }
    }
}
