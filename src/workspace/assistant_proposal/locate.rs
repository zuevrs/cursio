use crate::chat::Item;
use crate::chat_restart::fork_at::fingerprint;

/// Replay omits live footers (ChatLog::history). Never cross a turn boundary,
/// accept a partial live reply, or break a tie by the old message number.
pub(super) fn locate(items: &[Item], history: usize, prompt: &str, reply: &str) -> Option<usize> {
    let mut found = None;
    for (at, row) in items.iter().enumerate() {
        let Item::User { queued: false, text, files } = row else { continue };
        if !files.is_empty() || fingerprint(text) != prompt {
            continue;
        }
        let tail = &items[at + 1..];
        let boundary = tail.iter().position(|row| matches!(row, Item::User { queued: false, .. })).unwrap_or(tail.len());
        let replay = at < history;
        let length = if replay { boundary.min(history - at - 1) } else { boundary };
        if let Some((offset, words)) = super::answer::speech(&tail[..length], replay)
            && fingerprint(words) == reply
        {
            if found.is_some() {
                return None;
            }
            found = Some(at + 1 + offset);
        }
    }
    found
}

/// Resolve the user row only after validating the corresponding speech.
pub(super) fn question(items: &[Item], answer: usize, prompt: &str) -> Option<usize> {
    let at = items.get(..answer)?.iter().rposition(|row| matches!(row, Item::User { queued: false, .. }))?;
    let Item::User { text, files, .. } = &items[at] else { return None };
    (files.is_empty() && fingerprint(text) == prompt).then_some(at)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::How;

    #[test]
    fn replay_and_live_rows_have_the_same_destination_or_fail_closed() {
        let ask = || Item::User { queued: false, text: "Δ?".into(), files: Vec::new() };
        let say = || Item::Said("Keep both branches".into());
        let end = |how| Item::Footer { how, words: String::new(), secs: 2 };
        let find = |items: &[Item], history| locate(items, history, &fingerprint("Δ?"), &fingerprint("Keep both branches"));
        let mut rows = vec![ask(), Item::Said("Other".into()), ask(), Item::Thought(String::new()), say()];
        assert_eq!(find(&rows, 2), None);
        rows.push(end(How::Fine));
        assert_eq!(find(&rows, 2), Some(4));
        assert_eq!(question(&rows, 4, &fingerprint("Δ?")), Some(2));
        assert_eq!(question(&rows, 4, &fingerprint("different")), None);
        assert_eq!(question(&rows, usize::MAX, &fingerprint("Δ?")), None);
        rows.pop();
        rows.push(end(How::Failed));
        assert_eq!(find(&rows, 2), None);
        rows.pop();
        rows.push(ask());
        assert_eq!(find(&rows, rows.len()), Some(4));
        rows.push(say());
        assert_eq!(find(&rows, rows.len()), None);
        rows.remove(4);
        assert_eq!(find(&rows, rows.len()), Some(5));
        rows[4] = Item::User { queued: false, text: "Changed".into(), files: Vec::new() };
        assert_eq!(find(&rows, rows.len()), None);
        rows[4] = ask();
        assert_eq!(find(&rows, rows.len()), Some(5));
        assert_eq!(find(&[ask(), say(), say()], 3), None);
    }
    #[test]
    fn revealing_older_history_recomputes_the_item_without_using_the_saved_position() {
        let prompt = fingerprint("Plan the migration");
        let reply = fingerprint("Preserve identifiers");
        let mut rows = vec![Item::Said("Preserve identifiers".into())];
        assert_eq!(locate(&rows, rows.len(), &prompt, &reply), None);
        rows.insert(0, Item::User { queued: false, text: "Plan the migration".into(), files: Vec::new() });
        assert_eq!(locate(&rows, rows.len(), &prompt, &reply), Some(1));
        rows.insert(0, Item::Said("Preserve identifiers".into()));
        assert_eq!(locate(&rows, rows.len(), &prompt, &reply), Some(2));
        rows[2] = Item::Said("Preserve only active identifiers".into());
        assert_eq!(locate(&rows, rows.len(), &prompt, &reply), None);
        rows[2] = Item::Said("Preserve identifiers".into());
        assert_eq!(locate(&rows, rows.len(), &prompt, &reply), Some(2));
        if let Item::User { queued, .. } = &mut rows[1] {
            *queued = true;
        }
        assert_eq!(locate(&rows, rows.len(), &prompt, &reply), None);
    }

}
