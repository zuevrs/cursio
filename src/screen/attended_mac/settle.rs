use super::AxNode;

pub(super) fn pending(roots: &[AxNode]) -> bool {
    roots.is_empty() || roots.iter().any(|node| {
        let lazy_zoom = node.subrole.as_deref() == Some("AXZoomButton")
            && node.children.iter().any(|child| child.role == "AXGroup" && child.children.is_empty());
        lazy_zoom || (!node.children.is_empty() && pending(&node.children))
    })
}

/// A changing second traversal needs confirmation too. Never publish an
/// intermediate set of references or keep polling a busy application.
pub(super) fn stable<T, E>(
    mut first: T,
    frame: impl Fn(&T) -> &str,
    mut reread: impl FnMut() -> Result<T, E>,
    stale: E,
) -> Result<T, E> {
    for _ in 0..2 {
        let next = reread()?;
        if frame(&first) == frame(&next) {
            return Ok(next);
        }
        first = next;
    }
    Err(stale)
}
