use super::{AxNode, Look};

/// A window can keep its container hierarchy while rebuilding its content.
fn shell(node: &AxNode) -> bool {
    matches!(node.role.trim(), "AXGroup" | "AXWindow" | "AXScrollArea" | "AXSplitGroup")
        && !node.can_press && node.omitted_children == 0
        && node.children.iter().all(shell)
}

fn transient(roots: &[AxNode]) -> bool {
    roots.iter().any(|node| {
        matches!(node.role.as_str(), "AXMenu" | "AXMenuItem" | "AXSheet" | "AXDialog" | "AXPopover")
            || matches!(node.subrole.as_deref(), Some("AXDialog" | "AXSystemDialog"))
            || transient(&node.children)
    })
}

pub(super) fn placed(node: &AxNode) -> bool {
    node.frame.is_some_and(|(x, y, w, h)| {
        [x, y, w, h, x + w, y + h].into_iter().all(f64::is_finite) && w >= 1.0 && h >= 1.0
    })
}

fn candidate(roots: &[AxNode]) -> bool {
    roots.iter().any(|node| {
        (!node.is_secure() && node.enabled != Some(false) && placed(node)
            && (node.can_press || (super::field::ordinary(node) && (node.focused || node.value.is_some()))
                || (node.role == "AXScrollArea" && node.enabled == Some(true))))
            || candidate(&node.children)
    })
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
        (node.can_press && node.enabled != Some(false) && !placed(node)) || awaiting_layout(&node.children)
    })
}

/// None keeps the single read. Some says whether the confirmation needs
/// the existing AX layout wait. A permanent canvas gets a warm recheck
/// without sleeping again.
pub(super) fn confirmation(previous: Option<u64>, epoch: u64, roots: &[AxNode]) -> Option<bool> {
    let warm = previous == Some(epoch);
    if transient(roots) || roots.iter().all(shell) {
        return Some(!warm);
    }
    if lazy_controls(roots) && !warm { return Some(true) }
    if awaiting_layout(roots) || (previous.is_some() && !warm) {
        return Some(false);
    }
    // A custom surface may report only an image, groups or static labels.
    // Recheck without sleeping. A disabled action alone is already explained.
    (!candidate(roots) && !roots.iter().all(|node| node.enabled == Some(false))).then_some(false)
}

/// A changing second traversal needs confirmation too. Never publish an
/// intermediate set of references or keep polling a busy application.
pub(super) fn stable<E>(
    mut first: Look,
    mut reread: impl FnMut() -> Result<Look, E>,
    stale: E,
) -> Result<Look, E> {
    // A menu may insert its rows and lay them out in separate traversals.
    // Give that transition one extra read, never an unbounded retry.
    let mut popup = transient(&first.roots);
    for read in 0..3 {
        if read == 2 && !popup { break; }
        let mut next = reread()?;
        // A sheet may first appear during the confirmation traversal.
        popup |= transient(&next.roots);
        // The action token deliberately ignores typing. The post-action
        // comparison uses the visible outline, including field values.
        if first.displays != next.displays { return Err(stale) }
        if first.frame == next.frame && first.outline == next.outline && first.snapshot.refs == next.snapshot.refs {
            // The adapter returns the outline as text. Keep the advisory
            // separate from numbered references and never mint a selector.
            if let Some(state) = super::review::guidance(&next) {
                next.outline = format!("{state}\n{}", next.outline);
            }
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

#[cfg(test)]
#[path = "../attended_proof/mac_surface_tests.rs"]
mod surface_tests;
