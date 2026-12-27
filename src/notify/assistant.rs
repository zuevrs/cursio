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

// Keep the routing requirement in the opaque system name. The in-memory
// address can be evicted or lost on restart while the OS still has the banner.
pub(crate) fn banner_name(tag: &str, serial: u64, bound: bool) -> String {
    let prefix = if bound { "r" } else { "" };
    format!("{tag}#{prefix}{serial}")
}

pub(crate) fn ask_name(id: &str, bound: bool) -> String {
    if bound && let Some((pane, number)) = id.rsplit_once('#') {
        return format!("cursio:{pane}#r{number}");
    }
    format!("cursio:{id}")
}

pub(crate) fn serial(suffix: &str) -> bool {
    let digits = suffix.strip_prefix('r').unwrap_or(suffix);
    !digits.is_empty() && digits.bytes().all(|byte| byte.is_ascii_digit())
}

pub(crate) fn can_open(name: &str, has_recipient: bool) -> bool {
    has_recipient || !name.rsplit_once('#').is_some_and(|(_, suffix)| suffix.starts_with('r'))
}

/// A rejected Open may explain how to recover, but the incoming name is
/// never a source of authority for a pane, a machine or an answer.
pub(crate) fn lost_banner(name: &str, action: Option<&str>) -> bool {
    action.is_none_or(|id| id == notify::Action::Open.id())
        && !can_open(name, false)
        && name.rsplit_once('#').is_some_and(|(_, suffix)| serial(suffix))
        && notify::untag(name).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_bound_open_can_offer_recovery() {
        let tag = notify::tag(None, 108);
        let name = banner_name(&tag, 192, true);
        assert!(lost_banner(&name, None));
        assert!(lost_banner(&name, Some(notify::Action::Open.id())));
        assert!(!lost_banner(&name, Some(notify::Action::Allow.id())));
        assert!(!lost_banner(&banner_name(&tag, 193, false), None));
        assert!(!lost_banner(&format!("{name}/.."), None));
        assert!(!lost_banner("outside#r15", None));
    }

    #[test]
    fn a_lost_address_must_not_reveal_a_reused_pane() {
        let pane = notify::tag(None, 93);
        let bound = banner_name(&pane, 781, true);
        let ordinary = banner_name(&pane, 782, false);
        assert!(can_open(&ordinary, false));
        assert!(can_open(&bound, true));
        assert!(!can_open(&bound, false));
        assert_eq!(notify::untag(&bound), Some((None, 93)));
        let ask = ask_name(":93#888", true);
        assert!(!can_open(&ask, false));
        assert_eq!(notify::untag(&ask), Some((None, 93)));
        assert!(!serial("r"));
        assert!(!serial("r9/2"));
    }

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
