use super::{AxNode, Look};

/// A window can keep its container hierarchy while rebuilding its content.
fn shell(node: &AxNode) -> bool {
    matches!(node.role.trim(), "AXGroup" | "AXWindow" | "AXScrollArea" | "AXSplitGroup")
        && !node.can_press && node.omitted_children == 0
        && node.children.iter().all(shell)
}

fn lazy_controls(roots: &[AxNode]) -> bool {
    roots.iter().any(|node| {
        let lazy_zoom = node.subrole.as_deref() == Some("AXZoomButton")
            && node.children.iter().any(|child| child.role == "AXGroup" && child.children.is_empty());
        lazy_zoom || lazy_controls(&node.children)
    })
}

pub(super) fn pending(roots: &[AxNode]) -> bool {
    roots.iter().all(shell) || lazy_controls(roots)
}

// AX can expose the action before layout supplies a usable rectangle.
// Confirm the traversal without treating every offscreen row as a slow load.
fn awaiting_layout(roots: &[AxNode]) -> bool {
    roots.iter().any(|node| {
        let missing = node.frame.is_none_or(|(x, y, w, h)| {
            ![x, y, w, h].into_iter().all(f64::is_finite) || w < 1.0 || h < 1.0
        });
        (node.can_press && node.enabled != Some(false) && missing) || awaiting_layout(&node.children)
    })
}

/// None keeps the single read. Some says whether the confirmation needs
/// the existing AX layout wait. A permanent canvas gets a warm recheck
/// without sleeping again.
pub(super) fn confirmation(previous: Option<u64>, epoch: u64, roots: &[AxNode]) -> Option<bool> {
    let delayed = pending(roots);
    let warm = previous == Some(epoch);
    if delayed {
        return Some(!warm || roots.is_empty());
    }
    (previous.is_some() && !warm || awaiting_layout(roots)).then_some(false)
}

/// A changing second traversal needs confirmation too. Never publish an
/// intermediate set of references or keep polling a busy application.
pub(super) fn stable<E>(
    mut first: Look,
    mut reread: impl FnMut() -> Result<Look, E>,
    stale: E,
) -> Result<Look, E> {
    for _ in 0..2 {
        let next = reread()?;
        // The action token deliberately ignores typing. The post-action
        // comparison uses the visible outline, including field values.
        if first.frame == next.frame && first.outline == next.outline {
            return Ok(next);
        }
        first = next;
    }
    Err(stale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recheck_layout_without_waiting_for_disabled_or_hidden_rows() {
        let mut action = AxNode { can_press: true, ..AxNode::default() };
        let check = |node: &AxNode| confirmation(Some(15), 15, std::slice::from_ref(node));
        assert_eq!(check(&action), Some(false));
        action.enabled = Some(false);
        assert_eq!(check(&action), None);
        action.enabled = Some(true);
        action.frame = Some((-70., 30., 0., 10.));
        assert_eq!(check(&action), Some(false));
        action.frame = Some((-70., 30., 24., 10.));
        assert_eq!(check(&action), None);
        assert_eq!(confirmation(Some(15), 16, &[action]), Some(false));
    }

    #[test]
    fn only_a_wholly_empty_hierarchy_is_a_shell() {
        let mut group = AxNode { role: "AXGroup".into(), ..AxNode::default() };
        group.children.push(AxNode { role: "AXScrollArea".into(), ..AxNode::default() });
        assert!(pending(std::slice::from_ref(&group)));
        group.children.push(AxNode { role: "AXStaticText".into(), ..AxNode::default() });
        assert!(!pending(&[group]));
    }
}
