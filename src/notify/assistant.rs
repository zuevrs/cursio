//! Filter only system delivery. A pane's attention mark and the permission queue have their own lifetime.
use crate::assistant_notifications::{self, Kind};
use crate::notify;

pub(crate) fn allowed(id: &str, event: notify::Kind) -> bool {
    let kind = match event {
        notify::Kind::Waiting => Some(Kind::Approval),
        notify::Kind::Finished => Some(Kind::Completed),
        notify::Kind::Failed => Some(Kind::Failed),
        notify::Kind::Bell | notify::Kind::Message | notify::Kind::Reset | notify::Kind::Told | notify::Kind::Working => None,
    };
    assistant_notifications::allows(id, kind)
}

/// Only locally selected event words may cross the lock-screen boundary.
pub(crate) fn body(event: notify::Kind) -> String {
    match event {
        notify::Kind::Waiting => tr!("Permission needed").to_string(),
        notify::Kind::Finished => tr!("Task completed").to_string(),
        notify::Kind::Failed => tr!("Task failed").to_string(),
        _ => tr!("Notifications").to_string(),
    }
}

/// Updates can replace only an outstanding request. Repeating the raise
/// must neither make another sound nor reinstall old permission buttons.
pub(crate) fn accept_ask(fresh: bool, shown: bool) -> bool {
    fresh != shown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raise_update_remove_and_retry() {
        assert!(accept_ask(true, false));
        assert!(!accept_ask(true, true));
        assert!(accept_ask(false, true));
        assert!(!accept_ask(false, false));
    }

    #[test]
    fn native_filter_reloads_the_recipient_on_every_event() {
        let a = "asst-1aa00000000000000000000000000006";
        let b = "asst-1aa00000000000000000000000000007";
        for (event, switch) in [
            (notify::Kind::Waiting, Kind::Approval),
            (notify::Kind::Finished, Kind::Completed),
            (notify::Kind::Failed, Kind::Failed),
        ] {
            assistant_notifications::set_enabled(a, switch, false).unwrap();
            assert!(!allowed(a, event));
            assert!(allowed(b, event));
            assistant_notifications::set_muted(a, true).unwrap();
            assert!(!allowed(a, notify::Kind::Message));
            assistant_notifications::set_muted(a, false).unwrap();
            assert!(!allowed(a, event));
            assistant_notifications::set_enabled(a, switch, true).unwrap();
            assert!(allowed(a, event));
        }
    }
}
