//! An AX child can belong to a sheet or be reparented into a sibling while
//! the original window still has focus. Compare the receiver's own window
//! with the retained AX object. Run the interlock after all attribute reads.
pub(super) fn press<W: PartialEq, R>(
    shared: &W,
    owner: Option<&W>,
    enabled: Option<bool>,
    authorized: impl FnOnce() -> bool,
    send: impl FnOnce() -> R,
) -> Option<R> {
    if owner != Some(shared) || enabled == Some(false) || !authorized() {
        return None;
    }
    Some(send())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_partial_chain_never_redirects_or_repeats_a_press() {
        // Same process and server number, distinct retained AX objects.
        let shared = (951, 63, 1);
        let replacement = (951, 63, 2);
        let sibling = (951, 27, 1);
        let mut received = Vec::new();
        let mut attempt = |owner, enabled, live| {
            press(&shared, owner, enabled, || live, || received.push(owner.copied()))
        };
        assert_eq!(attempt(Some(&shared), Some(true), true), Some(()));
        for owner in [Some(&replacement), Some(&sibling), None] {
            assert_eq!(attempt(owner, Some(true), true), None);
        }
        assert_eq!(attempt(Some(&shared), Some(false), true), None);
        assert_eq!(attempt(Some(&shared), Some(true), false), None);
        assert_eq!(attempt(Some(&shared), Some(true), true), Some(()));
        assert_eq!(received, [Some(shared), Some(shared)]);
    }
}
