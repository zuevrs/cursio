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
    let (server, name) = crate::chat_tools::server_and_tool(title)?;
    let clean = |part: &str| super::names::identifier(part).filter(|id| id == part);
    Some(format!("{} · {}", clean(server)?, clean(name)?))
}

fn valid(key: &str) -> bool {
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
    let file = root.join(format!("{id}.blocked"));
    let text = match fs::read_to_string(&file) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound && !file.is_symlink() => return Ok(BTreeSet::new()),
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
    for key in keys {
        text.push_str(&key);
        text.push('\n');
    }
    crate::atomic_file::write(&root.join(format!("{id}.blocked")), text.as_bytes(), crate::atomic_file::PRIVATE).map_err(|_| ())
}

pub(super) fn toggle(id: &str, key: &str, was_blocked: bool) -> Result<(), ()> {
    change(&folder(), id, key, was_blocked)
}

#[cfg(test)]
mod tests {
    use super::*;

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
