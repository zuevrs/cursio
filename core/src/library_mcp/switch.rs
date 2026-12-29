//! A switch for each server of an agent's own list: the flag that the agent's file has for it, turned on or off in place, whoever put the server there (`VendorSpec::mcp_switch` says which flag, if
//! the agent has one). Customize draws it on the line of the agent; the writer is the library's own (the same turns for the file, one copy kept beside it the first time, the file replaced whole or
//! not at all), and what it changes is that one flag and nothing else: the entry keeps its other keys, JSON keeps the order of its keys, and TOML is edited in place, comments and all.
//!
//! A file that cannot be written without losing something (JSON with comments in it) is not written, and its servers show why there is no switch (`NoSwitch::Comments`). YAML is not written
//! either (`shape_of`). A server of the project's file belongs to the project and is not switched from here.

use super::*;

/// What an agent's file says of one of its servers being on, and whether Cursio may turn it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ServerSwitch {
    /// Nothing to switch: the agent has no flag in its file that Cursio writes (`VendorSpec::mcp_switch`), or the server is Cursio's own tools.
    #[default]
    None,
    On,
    Off,
    /// The agent has a flag and this server's cannot be turned from here.
    Cannot(NoSwitch),
}

/// Why a server whose agent has a flag has no switch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoSwitch {
    /// The list is YAML, which Cursio does not write.
    Yaml,
    /// The file has comments in it, or a comma after its last item, which writing it again would lose.
    Comments,
    /// The server is in the project's file, which the project owns.
    Project,
}

impl ServerSwitch {
    /// What the entry of `name` says, for an agent whose card has a flag: `entry` is the object or table of the server and `listed` the names that the file lists among the servers the agent leaves off
    /// (`off_list`). An entry that does not say is on.
    pub fn of(spec: &VendorSpec, entry: &Value, name: &str, listed: &[String]) -> ServerSwitch {
        let says = |key: &str| entry.get(key).and_then(Value::as_bool);
        let off = match spec.mcp_switch() {
            McpSwitch::None => return ServerSwitch::None,
            McpSwitch::Enabled => says("enabled") == Some(false),
            McpSwitch::Disabled => says("disabled") == Some(true),
            McpSwitch::EnabledAndListed => says("enabled") == Some(false) || listed.iter().any(|one| one == name),
        };
        if off { ServerSwitch::Off } else { ServerSwitch::On }
    }

    /// Where there is a switch to draw: whether it is on.
    pub fn state(self) -> Option<bool> {
        match self {
            ServerSwitch::On => Some(true),
            ServerSwitch::Off => Some(false),
            ServerSwitch::None | ServerSwitch::Cannot(_) => None,
        }
    }
}

/// Turns the server `name` of the agent's own list `file` on or off by its own flag. The file is read again under the turns that every write of it takes (`install::hold`), the flag is set (`Change::Flag`) and
/// the file goes back whole or not at all; the first change to a file that is there keeps it beside itself (`put_text`). A server that Cursio put there stays Cursio's: the ledger's fingerprint of
/// its entry follows the flag, so that taking it out or giving it again still finds it as Cursio left it, and a server of the person's is not made Cursio's. Nothing is written for an agent with no flag, for
/// a file that would lose its comments, or for a server that is not in it. The agent is named by its card and not by `Agent`: the library gives things to some agents only, and a switch is for every agent that has a flag.
pub fn switch_server(library: &Library, spec: &VendorSpec, file: &Path, name: &str, on: bool) -> Result<(), String> {
    if spec.mcp_switch() == McpSwitch::None {
        return Err(format!("{} keeps no flag for a server that Cursio writes", spec.display_name));
    }
    let target = resolved(file);
    let key = file.display().to_string();
    let here = |why: String| format!("{} {why}", shown(file));
    let _held = crate::install::hold(&target);
    let _ledger_turn = crate::install::hold(&library.ledger_file());
    let Some(text) = read_agent_file(&target).map_err(here)? else { return Err(here("is not there".to_string())) };
    let entries = read_entries_of(spec, Some(&text)).map_err(here)?;
    let Some((_, entry)) = entries.iter().find(|(listed, _)| listed == name) else { return Err(here(format!("has no server called \"{name}\""))) };
    let wrote = edit_text(spec, Some(&text), &[Change::Flag(name.to_string(), on)]).map_err(here)?;
    if wrote == text {
        return Ok(());
    }
    // Cursio's own entry follows the flag: it is still the entry that Cursio put, as the person has switched it.
    let old = load_ledger(library)?;
    let mut ledger = old.clone();
    let after = read_entries_of(spec, Some(&wrote)).map_err(here)?;
    if let (Some(rec), Some((_, now))) = (ledger.entries.iter_mut().find(|rec| rec.file == key && rec.server == name), after.iter().find(|(listed, _)| listed == name))
        && digest_of(entry) == rec.digest
    {
        rec.digest = digest_of(now);
    }
    let changed = ledger.entries.iter().zip(&old.entries).any(|(new, was)| new.digest != was.digest);
    let backup = backup_path(&target);
    let first = !old.files.iter().any(|rec| rec.path == key) && !backup.exists();
    let as_saved = bytes_as_saved(&target, &text);
    if changed {
        save_ledger(library, &ledger)?;
    }
    let as_read = || matches!(read_agent_file_once(&target), Ok(Some(now)) if now == text);
    if let Err(why) = put_text(&target, &wrote, &backup, first.then_some(as_saved.as_slice()), &as_read) {
        if changed {
            let _ = save_ledger(library, &old);
        }
        return Err(why);
    }
    Ok(())
}
