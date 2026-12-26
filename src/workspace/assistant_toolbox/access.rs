//! Subtractive policy for the two operations the window actually mediates.
//! A missing denial never substitutes for the agent's own permission check.
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

pub(crate) fn command(text: &str) -> Option<String> {
    let name = text.split_whitespace().next()?.strip_prefix('/')?;
    super::names::identifier(name).filter(|id| id == name).map(|id| format!("/{id}"))
}

pub(crate) fn tool(title: &str) -> Option<String> {
    // A mount report guesses the split at underscores. Keep the full wire name
    // for single-separator calls so a different inventory cannot move a block.
    let title = title.trim();
    if let Some(raw) = title.strip_prefix("mcp__").filter(|raw| !raw.contains("__")) {
        let (prefix, rest) = raw.split_once('_')?;
        return (!prefix.is_empty() && !rest.is_empty() && super::names::identifier(raw).as_deref() == Some(raw))
            .then(|| title.to_owned());
    }
    let (server, name) = crate::chat_tools::server_and_tool(title)?;
    let clean = |part: &str| super::names::identifier(part).filter(|id| id == part);
    Some(format!("{} · {}", clean(server)?, clean(name)?))
}

fn valid(key: &str) -> bool {
    if key.starts_with("mcp__") && !key.contains(" · ") {
        return tool(key).as_deref() == Some(key);
    }
    if key.starts_with('/') {
        return command(key).as_deref() == Some(key);
    }
    key.split_once(" · ").is_some_and(|(server, name)| {
        [server, name].iter().all(|part| super::names::identifier(part).as_deref() == Some(*part))
    })
}

fn folder() -> std::path::PathBuf {
    crate::config::data_dir().join("assistant-toolbox")
}

fn load(root: &Path, id: &str) -> Result<BTreeSet<String>, ()> {
    if id.is_empty() || !id.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_')) {
        return Err(());
    }
    if root.is_symlink() {
        return Err(());
    }
    let file = root.join(format!("{id}.blocked"));
    if file.is_symlink() {
        return Err(());
    }
    let text = match fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(BTreeSet::new()),
        Err(_) => return Err(()),
    };
    if !text.starts_with("v1\n") || !text.ends_with('\n') {
        return Err(());
    }
    text.lines().skip(1).map(|key| valid(key).then(|| key.to_owned()).ok_or(())).collect()
}

pub(super) fn blocked(id: &str) -> Result<BTreeSet<String>, ()> {
    load(&folder(), id)
}

pub(crate) fn permits(id: &str, key: &str) -> bool {
    valid(key) && blocked(id).is_ok_and(|set| !set.contains(key))
}

fn change(root: &Path, id: &str, key: &str, was_blocked: bool) -> Result<(), ()> {
    if !valid(key) {
        return Err(());
    }
    fs::create_dir_all(root).map_err(|_| ())?;
    let lock = fs::File::options().create(true).append(true).open(root.join("changes.lock")).map_err(|_| ())?;
    lock.try_lock().map_err(|_| ())?;
    let mut keys = load(root, id)?;
    if keys.contains(key) != was_blocked {
        return Err(());
    }
    if was_blocked {
        keys.remove(key);
    } else {
        keys.insert(key.to_owned());
    }
    let mut text = String::from("v1\n");
    for key in &keys {
        text.push_str(key);
        text.push('\n');
    }
    crate::atomic_file::write(&root.join(format!("{id}.blocked")), text.as_bytes(), crate::atomic_file::PRIVATE).map_err(|_| ())?;
    if load(root, id)? != keys {
        return Err(());
    }
    Ok(())
}

pub(super) fn toggle(id: &str, key: &str, was_blocked: bool) -> Result<(), ()> {
    change(&folder(), id, key, was_blocked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_names_round_trip_without_guessing_the_server() {
        let key = tool("mcp__node_repl_js_reset").unwrap();
        assert!(valid(&key));
        assert_ne!(Some(key), tool("mcp__node__repl_js_reset"));
        for malformed in ["mcp__server", "mcp__x_", "mcp__a_b extra", "mcp__a_/path"] {
            assert!(tool(malformed).is_none());
        }
    }

    #[test]
    fn a_busy_writer_cannot_remove_a_denial_and_retry_checks_the_current_state() {
        let root = std::env::temp_dir().join(format!("toolbox-lock-{}", std::process::id()));
        let key = tool("mcp__node_repl_js").unwrap();
        change(&root, "a", &key, false).unwrap();
        let lock = fs::File::options().append(true).open(root.join("changes.lock")).unwrap();
        lock.try_lock().unwrap();
        assert!(change(&root, "a", &key, true).is_err());
        assert!(load(&root, "a").unwrap().contains(&key));
        drop(lock);
        change(&root, "a", &key, true).unwrap();
        assert!(change(&root, "a", &key, true).is_err());
        assert!(load(&root, "a").unwrap().is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn reconnect_retry_and_isolation() {
        let root = std::env::temp_dir().join(format!("toolbox-{}-{:?}", std::process::id(), std::thread::current().id()));
        let skill = command(" /build arg").unwrap();
        let read = tool("mcp__docs__read").unwrap();
        assert_eq!(tool("Tool: docs/read").unwrap(), read);
        assert!(change(&root, "../a", &skill, false).is_err());
        change(&root, "a", &skill, false).unwrap();
        change(&root, "a", &read, false).unwrap();
        assert!(change(&root, "a", &read, false).is_err());
        assert!(load(&root, "b").unwrap().is_empty());
        assert!(load(&root, "a").unwrap().contains(&skill));
        change(&root, "a", &skill, true).unwrap();
        assert_eq!(load(&root, "a").unwrap(), BTreeSet::from([read]));
        let file = root.join("a.blocked");
        crate::atomic_file::write(&file, b"broken", crate::atomic_file::PRIVATE).unwrap();
        assert!(load(&root, "a").is_err());
        assert!(change(&root, "a", &skill, false).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
