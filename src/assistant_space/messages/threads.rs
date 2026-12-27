//! Live and saved rows can arrive in either order. The composer belongs to
//! the live row even when a saved reply has a later timestamp.
use super::super::Chat;

pub(crate) fn merge_threads(chats: &mut Vec<Chat>) {
    chats.sort_by(|a, b| a.binding.cmp(&b.binding)
        .then(b.here.cmp(&a.here))
        .then(b.at.cmp(&a.at))
        .then_with(|| a.title.cmp(&b.title)));
    chats.dedup_by(|later, kept| {
        if later.binding != kept.binding {
            return false;
        }
        kept.at = kept.at.max(later.at);
        true
    });
    if chats.iter().any(|chat| chat.here && !chat.binding.is_empty()) {
        chats.retain(|chat| !chat.binding.is_empty());
    }
    chats.sort_by(|a, b| b.here.cmp(&a.here).then(b.at.cmp(&a.at)).then_with(|| a.binding.cmp(&b.binding)));
}

pub(crate) fn numbered_title(number: usize, title: &str) -> String {
    format!("#{number} · {title}")
}

/// Apply only to the finished Home projection, after coalescing live and saved rows.
pub(crate) fn label_threads(chats: &mut [Chat]) {
    let labels = sibling_numbers(chats.iter().map(|chat| (chat.binding.as_str(), chat.title.as_str())));
    for chat in chats {
        if let Some(number) = labels.get(&chat.binding) {
            chat.title = numbered_title(*number, &chat.title);
        }
    }
}

/// Keep the editable name separate from the label. Rank equal names by
/// binding, so a visit, a pin or an incoming reply cannot swap their labels.
pub(crate) fn sibling_numbers<'a>(rows: impl Iterator<Item = (&'a str, &'a str)>) -> std::collections::HashMap<String, usize> {
    let mut groups = std::collections::HashMap::new();
    for (key, title) in rows {
        groups.entry(title).or_insert_with(Vec::new).push(key);
    }
    let mut numbers = std::collections::HashMap::new();
    for (title, siblings) in groups.iter().filter(|(_, keys)| keys.len() > 1) {
        let mut keys = siblings.clone();
        keys.sort_unstable();
        let mut number = 0;
        for key in keys {
            number += 1;
            // A person can give another Thread the proposed display label.
            while groups.contains_key(numbered_title(number, title).as_str()) {
                number += 1;
            }
            numbers.insert(key.to_owned(), number);
        }
    }
    numbers
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_manual_name_cannot_impersonate_a_numbered_sibling() {
        let peers = [("a", "Σ"), ("b", "Σ")];
        let first = sibling_numbers(peers.into_iter());
        let manual = numbered_title(first["a"], peers[0].1);
        let labels = sibling_numbers(peers.into_iter().chain([("c", manual.as_str())]));
        assert_ne!(labels["a"], first["a"]);
        assert_ne!(labels["a"], labels["b"]);
        assert!(!labels.contains_key("c"));
    }

    #[test]
    fn display_numbers_follow_identity_after_reordering_and_clear_after_rename() {
        let mut rows = [("north", "分析"), ("east", "分析"), ("west", "Δ")];
        let before = sibling_numbers(rows.iter().copied());
        assert_ne!(before["north"], before["east"]);
        assert!(!before.contains_key("west"));
        rows.reverse();
        assert_eq!(before, sibling_numbers(rows.iter().copied()));
        let mut renamed = rows;
        renamed[1].1 = "Δ";
        let after = sibling_numbers(renamed.iter().copied());
        assert!(!after.contains_key("north"));
        assert_ne!(after["west"], after["east"]);
        assert_eq!(before, sibling_numbers(rows.iter().copied()));
    }

    #[test]
    fn late_reply_keeps_live_selection_and_sibling_with_the_same_title() {
        let row = |binding: &str, title: &str, here, at| Chat {
            binding: binding.into(), title: title.into(), here, at: Some(at),
            project: "shared".into(), agent: "local".into(), retired: false,
        };
        let mut input = vec![
            row("", "starting", true, 10), row("child", "renamed", true, 2),
            row("main", "renamed", false, 12), row("child", "old", false, 15),
        ];
        for _ in 0..input.len() {
            input.rotate_left(1);
            let mut rows = input.clone();
            merge_threads(&mut rows);
            assert_eq!(rows, [row("child", "renamed", true, 15), row("main", "renamed", false, 12)]);
            let once = rows.clone();
            merge_threads(&mut rows);
            assert_eq!(rows, once);
            label_threads(&mut rows);
            assert_ne!(rows[0].title, rows[1].title);
            assert!(rows[0].here);
            assert_eq!(rows[0].binding, once[0].binding);
        }
        let mut waiting = vec![row("", "starting", true, 1), row("main", "starting", false, 3)];
        merge_threads(&mut waiting);
        assert_eq!(waiting.len(), 2);
    }
}
