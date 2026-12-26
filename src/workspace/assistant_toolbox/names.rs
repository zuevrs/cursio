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

/// Count a tool once per server, following the same filtering as the inventory.
pub(crate) fn tool_count(mounts: &[(String, Vec<String>)]) -> usize {
    mounts.iter().filter_map(|(server, tools)| Some((identifier(server)?, tools)))
        .flat_map(|(server, tools)| tools.iter().filter_map(move |tool| Some((server.clone(), identifier(tool)?))))
        .collect::<BTreeSet<_>>().len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_tool_on_two_servers_is_two_choices() {
        let mounts = vec![
            ("one".into(), vec!["read".into(), "read".into(), "bad name".into()]),
            ("two".into(), vec!["read".into()]),
            ("https://example.org".into(), vec!["other".into()]),
        ];
        assert_eq!(tool_count(&mounts), 2);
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
