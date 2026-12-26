//! An update must leave a readable draft under the same keys that the next window will ask for.
use crate::scrollsave::{self, ChatDraft, NotKept};
use std::io;
use std::path::Path;

pub(super) fn field(state: &Path, keys: &[String], draft: &ChatDraft) -> io::Result<()> {
    if !keys.iter().any(|key| !key.is_empty()) {
        return if draft.is_empty() { Ok(()) } else { Err(io::ErrorKind::NotConnected.into()) };
    }
    if draft.is_empty() {
        scrollsave::clear_draft_in(state, keys);
        for key in keys.iter().filter(|key| !key.is_empty()) {
            if scrollsave::draft_path(state, key).try_exists()? {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
        }
        return Ok(());
    }
    scrollsave::write_chat_draft_whole_in(state, keys, draft).map_err(|why| match why {
        NotKept::TooMuch => io::Error::from(io::ErrorKind::FileTooLarge),
        NotKept::Failed(error) => error,
    })?;
    // The usual reader may skip a record it cannot decode or a file removed by the storage limit.
    for key in keys.iter().filter(|key| !key.is_empty()) {
        if scrollsave::read_chat_draft_in(state, std::slice::from_ref(key)).as_ref() != Some(draft) {
            return Err(io::ErrorKind::InvalidData.into());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restart_retries_a_blocked_alias_and_keeps_the_other_account_separate() {
        let dir = crate::testkit::scrollsave::use_test_draft_dir("restart-alias");
        let state = dir.path();
        let other = vec!["account-b/session".to_owned()];
        let keys = vec!["account-a/session".to_owned(), "account-a/pane".to_owned()];
        let before = ChatDraft { text: "earlier".into(), ..Default::default() };
        let changed = ChatDraft { text: "queued\n\nΔelta".into(), files: vec!["notes.md".into()], ..Default::default() };
        field(state, &other, &before).unwrap();
        field(state, &keys[..1], &before).unwrap();
        let blocked = scrollsave::draft_path(state, &keys[1]);
        std::fs::create_dir(&blocked).unwrap();
        assert!(field(state, &keys, &changed).is_err());
        assert_eq!(scrollsave::read_chat_draft_in(state, &keys), Some(before.clone()));
        std::fs::remove_dir(blocked).unwrap();
        for _ in 0..2 {
            field(state, &keys, &changed).unwrap();
            assert_eq!(scrollsave::read_chat_draft_in(state, &keys[1..]), Some(changed.clone()));
        }
        assert!(field(state, &[], &changed).is_err());
        field(state, &keys, &ChatDraft::default()).unwrap();
        assert_eq!(scrollsave::read_chat_draft_in(state, &keys), None);
        assert_eq!(scrollsave::read_chat_draft_in(state, &other), Some(before));
    }
}
