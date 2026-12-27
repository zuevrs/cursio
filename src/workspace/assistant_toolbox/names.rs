//! Keep identifiers only. Never display server configuration, paths or agent descriptions.
use std::collections::BTreeSet;

pub(crate) fn identifier(raw: &str) -> Option<String> {
    let name = raw.strip_prefix('/').unwrap_or(raw);
    let allowed = |c: char| c.is_alphanumeric() || "_.:-".contains(c);
    (!name.is_empty() && name.len() <= 128 && name.chars().all(allowed)).then(|| name.to_owned())
}

pub(crate) fn unique(names: impl IntoIterator<Item = String>) -> Vec<String> {
    names.into_iter().filter_map(|name| identifier(&name)).collect::<BTreeSet<_>>().into_iter().collect()
}

/// Only mounts reported in the current run may be attributed to this assistant.
pub(crate) fn reported(live: bool, switched: bool, fork: bool, carried: usize) -> bool {
    live && !switched && !fork && carried == 0
}

/// The same filtered pairs feed both the count and the expandable list.
pub(crate) fn inventory(mounts: &[(String, Vec<String>)]) -> (Vec<String>, Vec<String>) {
    let mut servers = BTreeSet::new();
    let mut entries = BTreeSet::new();
    for (server, tools) in mounts {
        let Some(server) = identifier(server) else { continue };
        for tool in tools.iter().filter_map(|tool| identifier(tool)) {
            entries.insert(format!("{server} · {tool}"));
        }
        servers.insert(server);
    }
    (servers.into_iter().collect(), entries.into_iter().collect())
}

pub(crate) fn local_files(items: impl IntoIterator<Item = (String, bool)>) -> Vec<String> {
    items.into_iter().filter_map(|(raw, project)| {
        let name = identifier(&raw)?;
        Some(if project { format!("{name} · {}", tr!("Project")) } else { name })
    }).collect::<BTreeSet<_>>().into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refresh_discards_old_mounts_and_keeps_empty_servers() {
        let first = vec![("old".into(), vec!["read".into()])];
        let second = vec![("new".into(), vec!["invalid option".into()])];
        assert_eq!(inventory(&first).1.len(), 1);
        assert_eq!(inventory(&[]), (vec![], vec![]));
        assert_eq!(inventory(&second), (vec!["new".into()], vec![]));
        assert_eq!(inventory(&first).0, ["old"]);
    }

    #[test]
    fn project_and_personal_files_with_the_same_name_are_distinct() {
        let files = [("one".into(), true), ("one".into(), false), ("one".into(), true), ("a/b".into(), false)];
        assert_eq!(local_files(files).len(), 2);
    }

    #[test]
    fn the_same_tool_on_two_servers_is_two_choices() {
        let mounts = vec![
            ("one".into(), vec!["read".into(), "read".into(), "bad name".into()]),
            ("two".into(), vec!["read".into()]),
            ("https://example.org".into(), vec!["other".into()]),
        ];
        assert_eq!(inventory(&mounts).1.len(), 2);
    }


    #[test]
    fn avoid_inheriting_connections_from_an_earlier_agent() {
        assert!(reported(true, false, false, 0));
        assert!(!reported(false, false, false, 0));
        assert!(!reported(true, true, false, 0));
        assert!(!reported(true, false, true, 0));
        assert!(!reported(true, false, false, 1));
    }

    #[test]
    fn omit_addresses_options_and_control_characters() {
        for raw in ["https://user:pass@example.org", "key=token", "connect --token x", "two\nlines", "/home/user", ""] {
            assert!(identifier(raw).is_none());
        }
    }

    #[test]
    fn a_localized_command_keeps_its_letters() {
        assert_eq!(identifier("/сводка"), Some("сводка".to_string()));
        assert!(identifier("//host").is_none());
    }

    #[test]
    fn repeated_advertisements_count_once_but_keep_namespaces() {
        assert_eq!(unique(["/review", "review", "org:review", "org:review"].map(String::from)), ["org:review", "review"]);
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Group {
    Mcp,
    Skill,
    Command,
}

pub(super) fn group(key: &str, skills: &[String]) -> Group {
    let Some(name) = key.strip_prefix('/') else { return Group::Mcp };
    if skills.iter().any(|entry| entry.split(" · ").next().is_some_and(|part| part.eq_ignore_ascii_case(name))) {
        Group::Skill
    } else {
        Group::Command
    }
}

pub(super) fn matches_query(name: &str, query: &str) -> bool {
    let folded = name.to_lowercase();
    query.split_whitespace().all(|word| folded.contains(word))
}

#[cfg(test)]
#[test]
fn shortcuts_never_turn_into_server_permissions() {
    let skills = local_files([("check".into(), true)]);
    assert_eq!(group("/check", &skills), Group::Skill);
    assert_eq!(group("/CHECK", &skills), Group::Skill);
    assert_eq!(group("/check-all", &skills), Group::Command);
    assert_eq!(group("docs · check", &skills), Group::Mcp);
    assert!(matches_query("Docs · Check", "check doc"));
    assert!(!matches_query("Docs · Check", "check build"));
}
