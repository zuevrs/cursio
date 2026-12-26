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

#[cfg(test)]
mod tests {
    use super::*;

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
        }
        let mut waiting = vec![row("", "starting", true, 1), row("main", "starting", false, 3)];
        merge_threads(&mut waiting);
        assert_eq!(waiting.len(), 2);
    }
}
