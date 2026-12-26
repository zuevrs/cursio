/// Resolve the spoken order only against its original client. Ownership of
/// the lease and the current visible button are checked again by the host.
pub(super) fn recipient<T: Eq>(
    original: Option<&T>,
    current: Option<&T>,
    chat: Option<(String, bool)>,
    focused: Option<String>,
) -> Option<String> {
    let (thread, account_moved) = chat?;
    if account_moved || original? != current? {
        return None;
    }
    focused.filter(|name| name == &thread)
}

#[cfg(test)]
mod tests {
    use super::recipient;

    #[test]
    fn only_the_same_visible_client_can_receive_successive_orders() {
        let target = |current, moved, focused: &str| {
            recipient(Some(&1), current, Some(("a".into(), moved)), Some(focused.into()))
        };
        for _ in 0..3 {
            assert!(target(Some(&1), false, "a").is_some());
        }
        assert!(target(Some(&2), false, "a").is_none());
        assert!(target(None, false, "a").is_none());
        assert!(target(Some(&1), true, "a").is_none());
        assert!(target(Some(&1), false, "b").is_none());
        assert!(recipient::<u8>(None, None, Some(("a".into(), false)), Some("a".into())).is_none());
    }
}
