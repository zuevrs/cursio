//! A call in a transcript proves only that the agent tried that name.
//! Keep it separate even when its server has the same name as ours.

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Entry {
    pub name: String,
    pub title: String,
}

/// Intersect the descriptions with the server's own filtered list. In
/// particular a tool compiled into the app may be withheld on this OS.
pub(super) fn offered<'a>(names: &[String], metadata: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<Entry> {
    let titles: std::collections::HashMap<_, _> = metadata.into_iter().collect();
    names.iter().map(|name| Entry {
        name: name.clone(),
        title: titles.get(name.as_str()).copied().unwrap_or_default().to_owned(),
    }).collect()
}

/// Preserve first use and the server's spelling. Take only the identity,
/// never arguments, output or the rest of a human-readable call title.
pub(super) fn history<'a>(calls: impl IntoIterator<Item = (&'a str, &'a str)>) -> Vec<Entry> {
    let mut seen = std::collections::HashSet::new();
    let mut entries = Vec::new();
    for (server, name) in calls {
        let (server, name) = (server.trim(), name.trim());
        if server.is_empty() || name.is_empty() || !seen.insert((server, name)) {
            continue;
        }
        entries.push(Entry { name: name.to_owned(), title: server.to_owned() });
    }
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn withheld_and_restored_tools_follow_each_new_snapshot() {
        let metadata = [("list", "a"), ("send", "b")];
        for names in [vec!["list"], vec![], vec!["send", "list"], vec!["list"]] {
            let requested = names.iter().map(|name| name.to_string()).collect::<Vec<_>>();
            let entries = offered(&requested, metadata);
            assert_eq!(entries.iter().map(|entry| entry.name.as_str()).collect::<Vec<_>>(), names);
            for entry in entries {
                assert_eq!(entry.title, metadata.iter().find(|pair| pair.0 == entry.name).unwrap().1);
            }
        }
        assert!(offered(&["new".into()], metadata)[0].title.is_empty());
    }

    #[test]
    fn repeated_calls_and_assistant_changes_do_not_mix_servers() {
        let a = [("one", "find"), ("one", " find "), ("two", "find"), (" ", "a"), ("one", "")];
        let first = history(a);
        assert_eq!(first.len(), 2);
        assert_ne!(first[0].title, first[1].title);
        assert!(history([]).is_empty());
        assert_eq!(history([("other", "fetch")]).len(), 1);
        assert_eq!(history(a), first);
    }
}
