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
        // A joined name can exceed the limit for an individual part.
        // Validate that at least one split fits without persisting that guess.
        if raw.len() > 257 {
            return None;
        }
        for (at, _) in raw.match_indices('_') {
            if named_tool(&raw[..at], &raw[at + 1..]).is_some() {
                return Some(title.to_owned());
            }
        }
        return None;
    }
    let (server, name) = crate::chat_tools::server_and_tool(title)?;
    named_tool(server, name)
}

pub(super) fn named_tool(server: &str, name: &str) -> Option<String> {
    let clean = |part: &str| super::names::identifier(part).filter(|id| id == part);
    Some(format!("{} · {}", clean(server)?, clean(name)?))
}

// Outside both wire namespaces. Reset clears this restriction alongside live blocks.
pub(super) const NO_LAUNCH_TOOLS: &str = "launch:none";

fn valid(key: &str) -> bool {
    if key == NO_LAUNCH_TOOLS {
        return true;
    }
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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(in crate::workspace) struct Policy {
    pub(super) keys: BTreeSet<String>,
    revision: u64,
    // A reviewed restart or agent switch carries this snapshot instead of calling launch again.
    owner: Option<String>,
}

impl Policy {
    pub(in crate::workspace) fn blocks_launch_tools(&self) -> bool {
        self.keys.contains(NO_LAUNCH_TOOLS)
    }
}

fn regular(path: &Path) -> Result<bool, ()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_file() => Ok(true),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(false),
        _ => Err(()),
    }
}

fn load(root: &Path, id: &str) -> Result<Policy, ()> {
    if !crate::agents::valid_assistant_id(id) || root.is_symlink() {
        return Err(());
    }
    let file = root.join(format!("{id}.blocked"));
    if !regular(&file)? {
        return Ok(Policy { owner: Some(id.to_owned()), ..Policy::default() });
    }
    let text = fs::read_to_string(file).map_err(|_| ())?;
    let (header, body) = text.split_once('\n').ok_or(())?;
    if !text.ends_with('\n') {
        return Err(());
    }
    let (revision, count) = if header == "v1" {
        (0, None)
    } else {
        let (owner, version) = header.strip_prefix("v2 ").and_then(|line| line.split_once(' ')).ok_or(())?;
        if owner != id {
            return Err(());
        }
        let (version, count) = version.split_once(' ').ok_or(())?;
        (version.parse::<u64>().map_err(|_| ())?, Some(count.parse::<usize>().map_err(|_| ())?))
    };
    let mut keys = BTreeSet::new();
    for key in body.lines() {
        if !valid(key) || !keys.insert(key.to_owned()) {
            return Err(());
        }
    }
    if count.is_some_and(|count| count != keys.len() || revision == 0) {
        return Err(());
    }
    Ok(Policy { keys, revision, owner: Some(id.to_owned()) })
}

pub(in crate::workspace) fn blocked(id: &str) -> Result<Policy, ()> {
    load(&folder(), id)
}

// Apply the ceiling after resolving the assistant, before normal project defaults.
// The last Cursio scope wins. Never edit adapter arguments or a quoted separator.
pub(in crate::workspace) fn restrict_line(policy: Result<Policy, ()>, line: String) -> Option<String> {
    let Ok(policy) = policy else { return without_tools(line) };
    let line = match policy.owner {
        Some(ref owner) => crate::agents::with_assistant(line, owner)?,
        None => line,
    };
    if policy.blocks_launch_tools() { without_tools(line) } else { Some(line) }
}

pub(in crate::workspace) fn without_tools(line: String) -> Option<String> {
    insert_option(line, " --tools none")
}

fn insert_option(mut line: String, option: &str) -> Option<String> {
    crate::agents::acp_command_of(&line)?;
    let mut rest = line.as_str();
    loop {
        let (word, quoted, tail) = crate::agents::first_word(rest)?;
        if !quoted && word == "--" {
            let at = line.len() - rest.len();
            line.insert_str(at, option);
            return Some(line);
        }
        rest = tail;
    }
}

pub(crate) fn launch(id: &str, line: String) -> Option<String> {
    match blocked(id) {
        Ok(policy) => restrict_line(Ok(policy), line),
        Err(()) => without_tools(crate::agents::with_assistant(line, id)?),
    }
}

/// A queued worker cannot change its launch scope after ACP has started.
/// Even a reset followed by another block invalidates the old decision.
pub(super) fn worker(id: &str, line: String) -> Option<(String, Policy)> {
    let policy = blocked(id).ok()?;
    let line = restrict_line(Ok(policy.clone()), line)?;
    Some((line, policy))
}

pub(crate) fn resume(id: &str, model: Option<&str>, past: &crate::sessions::Past, line: Option<String>) -> Option<Option<String>> {
    let line = line.or_else(|| past.product.resume_as_chat(&past.id))?;
    launch(id, resume_line(model, line)?).map(Some)
}

fn resume_line(model: Option<&str>, mut line: String) -> Option<String> {
    if let Some(model) = model {
        if !super::super::assistant_models::usable(model) {
            return None;
        }
        line = insert_option(line, &format!(" --model {}", crate::agents::quoted(model)))?;
    }
    Some(line)
}

pub(crate) fn permits(id: &str, key: &str) -> bool {
    valid(key) && blocked(id).is_ok_and(|policy| !denied(&policy, key))
}

// Some adapters advertise a pair but ask with a flattened name (or vice
// versa). An ambiguous wire spelling cannot prove the call is a different tool.
pub(in crate::workspace) fn denied(policy: &Policy, key: &str) -> bool {
    blocking_key(&policy.keys, key).is_some()
}

/// Return the actual stored spelling so a search for the current name can
/// remove that exact restriction, even after an adapter changes its spelling.
pub(super) fn blocking_key<'a>(keys: &'a BTreeSet<String>, key: &str) -> Option<&'a str> {
    if let Some(saved) = keys.get(key) {
        return Some(saved);
    }
    // The slash menu resolves ASCII case variants to the same shortcut.
    if key.starts_with('/') {
        return keys.iter().find(|saved| saved.eq_ignore_ascii_case(key)).map(String::as_str);
    }
    if let Some((server, name)) = key.split_once(" · ") {
        // Both spellings can be ambiguous when underscores occur inside
        // either part. A pair can also collide with a differently split pair.
        let flat = format!("mcp__{server}_{name}");
        return keys.get(&flat).map(String::as_str)
            .or_else(|| matching_wire(keys, &flat["mcp__".len()..]))
            .or_else(|| matching_wire(keys, &format!("{server}__{name}")));
    }
    matching_wire(keys, key.strip_prefix("mcp__")?)
}

fn matching_wire<'a>(keys: &'a BTreeSet<String>, raw: &str) -> Option<&'a str> {
    keys.iter().find_map(|stored| {
        let (server, name) = stored.split_once(" · ")?;
        let tail = raw.strip_prefix(server)?;
        (tail.strip_prefix('_') == Some(name) || tail.strip_prefix("__") == Some(name)).then_some(stored.as_str())
    })
}

// None is the separately confirmed reset. No operation creates a grant.
fn change(root: &Path, id: &str, expected: &Policy, key: Option<&str>, current: impl FnOnce() -> bool) -> Result<(), ()> {
    if root.is_symlink() || key.is_some_and(|key| !valid(key)) {
        return Err(());
    }
    fs::create_dir_all(root).map_err(|_| ())?;
    let path = root.join("changes.lock");
    regular(&path)?;
    let lock = fs::File::options().create(true).append(true).open(path).map_err(|_| ())?;
    lock.try_lock().map_err(|_| ())?;
    let mut policy = load(root, id)?;
    if policy != *expected {
        return Err(());
    }
    match key {
        Some(key) => {
            if !policy.keys.remove(key) {
                policy.keys.insert(key.to_owned());
            }
        }
        None if policy.keys.is_empty() => return Err(()),
        None => policy.keys.clear(),
    }
    policy.revision = policy.revision.checked_add(1).ok_or(())?;
    let mut text = format!("v2 {id} {} {}\n", policy.revision, policy.keys.len());
    for key in &policy.keys {
        text.push_str(key);
        text.push('\n');
    }
    let file = root.join(format!("{id}.blocked"));
    crate::atomic_file::write_checked(&file, text.as_bytes(), crate::atomic_file::PRIVATE, |_| {
        if current() && load(root, id).as_ref() == Ok(expected) {
            Ok(())
        } else {
            Err(std::io::ErrorKind::InvalidData.into())
        }
    }).map_err(|_| ())?;
    (load(root, id)? == policy).then_some(()).ok_or(())
}

pub(super) fn apply(id: &str, expected: &Policy, key: Option<&str>, current: impl FnOnce() -> bool) -> Result<(), ()> {
    change(&folder(), id, expected, key, current)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resuming_an_explicit_model_preserves_confinement_and_adapter_options() {
        let start = r#"cursio acp --resume local-94 --mode review -- driver --model local --tools extra"#;
        let mut policy = Policy { owner: Some("bot_1".into()), ..Policy::default() };
        policy.keys.insert(NO_LAUNCH_TOOLS.into());
        let again = |model| restrict_line(Ok(policy.clone()), resume_line(model, start.into())?);
        for model in ["cloud/pro-8", "alternate:compact", "cloud/pro-8"] {
            let line = again(Some(model)).unwrap();
            assert_eq!(line, start.replace(" -- driver", &format!(" --model {model} --assistant bot_1 --tools none -- driver")));
        }
        assert_eq!(again(None), Some(start.replace(" -- driver", " --assistant bot_1 --tools none -- driver")));
        assert!(again(Some("provider\n--tools all")).is_none());
        assert!(resume_line(Some("m"), "cursio acp --name '--'".into()).is_none());
    }

    #[test]
    fn bot_launch_and_resume_keep_the_owner_even_without_an_explicit_line_or_model() {
        let id = crate::assistants::id::AssistantId::fresh(|_| false).unwrap();
        let past = crate::sessions::Past {
            product: crate::sessions::Product::Claude, id: "local-94".into(), cwd: "/tmp".into(),
            title: String::new(), file: None, at: std::time::UNIX_EPOCH, archived: false, named: false,
        };
        let line = resume(id.as_str(), None, &past, None).unwrap().unwrap();
        let fresh = crate::workspace::forms::exact_chat_command(past.product, Some(&line)).unwrap();
        assert_eq!(fresh, launch(id.as_str(), past.product.chat(None).unwrap()).unwrap());
        assert_eq!(launch(id.as_str(), fresh.clone()), Some(fresh.clone()));
        assert!(fresh.contains(&format!(" --assistant {id} -- ")));
        assert!(launch("other", fresh.clone()).is_none());
        assert!(launch("../bad", fresh).is_none());
    }

    #[test]
    fn launch_cap_survives_reload_and_reset_restores_the_original_adapter() {
        let root = std::env::temp_dir().join(format!("toolbox-launch-{}", std::process::id()));
        let line = r#"cursio acp --name "Label -- extra" --tools read -- adapter --tools all"#;
        let run = |id| restrict_line(load(&root, id), line.to_owned()).unwrap();
        change(&root, "alpha", NO_LAUNCH_TOOLS, false).unwrap();
        let capped = run("alpha");
        assert_eq!(capped, run("alpha"));
        // Reset removes only the workspace ceiling. The owner still limits Library access.
        assert_eq!(capped, line.replace(" -- adapter", " --assistant alpha --tools none -- adapter"));
        assert_eq!(run("beta"), line.replace(" -- adapter", " --assistant beta -- adapter"));
        assert!(restrict_line(Err(()), "other -- adapter".into()).is_none());
        assert_eq!(restrict_line(Err(()), line.into()).unwrap(), line.replace(" -- adapter", " --tools none -- adapter"));
        let before = load(&root, "alpha").unwrap();
        assert!(super::change(&root, "alpha", &before, None, || false).is_err());
        assert_eq!(run("alpha"), capped);
        super::change(&root, "alpha", &before, None, || true).unwrap();
        assert_eq!(run("alpha"), line.replace(" -- adapter", " --assistant alpha -- adapter"));
        fs::remove_dir_all(root).unwrap();
    }

    fn change(root: &Path, id: &str, key: &str, denied: bool) -> Result<(), ()> {
        let snapshot = load(root, id)?;
        if snapshot.keys.contains(key) != denied {
            return Err(());
        }
        super::change(root, id, &snapshot, Some(key), || true)
    }

    #[test]
    fn copied_or_truncated_policy_cannot_be_treated_as_inherited() {
        let root = std::env::temp_dir().join(format!("toolbox-invalid-{}", std::process::id()));
        change(&root, "a", "/run", false).unwrap();
        let data = fs::read_to_string(root.join("a.blocked")).unwrap();
        let header = data.split_once('\n').unwrap().0;
        for (owner, bytes) in [("b", data.clone()), ("a", format!("{header}\n"))] {
            crate::atomic_file::write(&root.join(format!("{owner}.blocked")), bytes.as_bytes(), crate::atomic_file::PRIVATE).unwrap();
            assert!(load(&root, owner).is_err());
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn reset_rejects_stale_views_even_after_a_round_trip() {
        let root = std::env::temp_dir().join(format!("toolbox-reset-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        crate::atomic_file::write(&root.join("a.blocked"), b"v1\n/build\n", crate::atomic_file::PRIVATE).unwrap();
        let initial = load(&root, "a").unwrap();
        assert!(super::change(&root, "a", &initial, None, || false).is_err());
        for denied in [false, true] {
            change(&root, "a", "/test", denied).unwrap();
        }
        assert!(super::change(&root, "a", &initial, None, || true).is_err());
        let latest = load(&root, "a").unwrap();
        assert_eq!(initial.keys, latest.keys);
        assert!(super::change(&root, "b", &latest, None, || true).is_err());
        super::change(&root, "a", &latest, None, || true).unwrap();
        assert!(load(&root, "a").unwrap().keys.is_empty());
        fs::remove_dir_all(root).unwrap();
    }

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
        assert!(load(&root, "a").unwrap().keys.contains(&key));
        drop(lock);
        change(&root, "a", &key, true).unwrap();
        assert!(change(&root, "a", &key, true).is_err());
        assert!(load(&root, "a").unwrap().keys.is_empty());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn ambiguous_wire_names_cannot_escape_a_server_block() {
        let wire = tool("mcp__atlas_map_lookup").unwrap();
        let pairs = [tool("Tool: atlas/map_lookup").unwrap(), tool("mcp__atlas_map__lookup").unwrap()];
        let mut policy = Policy::default();
        for pair in &pairs {
            policy.keys.insert(pair.clone());
            assert!(denied(&policy, &wire));
            assert!(!denied(&policy, "other · lookup"));
            policy.keys.clear();
        }
        policy.keys.insert(wire);
        assert!(pairs.iter().all(|pair| denied(&policy, pair)));
        assert!(!denied(&Policy::default(), &pairs[0]));
    }

    #[test]
    fn wire_limit_applies_to_each_side_of_the_separator() {
        let server = "zone".repeat(29);
        let name = "read".repeat(28);
        let wire = tool(&format!("mcp__{server}_{name}")).unwrap();
        let mut policy = Policy::default();
        policy.keys.insert(named_tool(&server, &name).unwrap());
        assert!(denied(&policy, &wire));
        assert!(valid(&wire));
        assert!(tool(&format!("mcp__{server}_{name}{name}")).is_none());
        assert!(tool("mcp__/outside_read").is_none());
    }

    #[test]
    fn joins_at_underscores_do_not_bypass_a_block_in_either_direction() {
        for (pair, call) in [
            ("Tool: vault/_scan", "mcp__vault__scan"),
            ("Tool: vault_/scan", "mcp__vault__scan"),
            ("Tool: vault/cache__scan", "mcp__vault_cache__scan"),
            ("Tool: vault__cache/scan", "mcp__vault__cache__scan"),
        ] {
            let pair = tool(pair).unwrap();
            let wire = tool(call).unwrap();
            for (stored, requested) in [(&pair, &wire), (&wire, &pair)] {
                let mut policy = Policy::default();
                policy.keys.insert(stored.clone());
                assert!(denied(&policy, requested));
                assert!(!denied(&policy, "vault · scan_more"));
                assert!(!denied(&policy, "/scan"));
                assert!(!denied(&Policy::default(), requested));
            }
        }
    }

    #[test]
    fn renamed_shortcuts_and_repartitioned_wire_names_preserve_blocks_until_review() {
        let root = std::env::temp_dir().join(format!("toolbox-alias-{}", std::process::id()));
        for (saved, other, unrelated) in [
            ("/Stage", "/stage", "/stage-all"),
            ("Tool: red_team/report", "Tool: red/team_report", "Tool: red/team_reports"),
            ("Tool: hub__archive/fetch", "mcp__hub__archive__fetch", "Tool: hub/fetch"),
        ] {
            let parse = |value: &str| command(value).or_else(|| tool(value)).unwrap();
            let original = parse(saved);
            let alias = parse(other);
            for (stored, requested) in [(&original, &alias), (&alias, &original)] {
                let before = load(&root, "west").unwrap();
                super::change(&root, "west", &before, Some(stored), || true).unwrap();
                let reloaded = load(&root, "west").unwrap();
                assert_eq!(blocking_key(&reloaded.keys, requested), Some(stored.as_str()));
                assert!(!denied(&reloaded, &parse(unrelated)));
                assert!(!denied(&load(&root, "east").unwrap(), requested));
                assert!(super::change(&root, "west", &before, Some(stored), || true).is_err());
                super::change(&root, "west", &reloaded, Some(stored), || true).unwrap();
                assert!(!denied(&load(&root, "west").unwrap(), requested));
            }
        }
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
        assert!(load(&root, "b").unwrap().keys.is_empty());
        assert!(load(&root, "a").unwrap().keys.contains(&skill));
        change(&root, "a", &skill, true).unwrap();
        assert_eq!(load(&root, "a").unwrap().keys, BTreeSet::from([read]));
        let file = root.join("a.blocked");
        crate::atomic_file::write(&file, b"broken", crate::atomic_file::PRIVATE).unwrap();
        assert!(load(&root, "a").is_err());
        assert!(change(&root, "a", &skill, false).is_err());
        fs::remove_dir_all(root).unwrap();
    }
}
