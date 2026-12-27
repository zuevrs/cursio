//! Observe only after dispatch. No action, approval or selector is available to the poller.
use super::backend::{Ancestor, Do, Element, Found, Snapshot};

fn controls(roots: &[Element]) -> Vec<&Element> {
    let mut items = Vec::new();
    let mut pending: Vec<_> = roots.iter().rev().collect();
    while let Some(item) = pending.pop() {
        items.push(item);
        pending.extend(item.children.iter().rev());
    }
    items
}

/// ValuePattern is addressed directly and need not own focus. Never accept
/// an unrelated focus transfer as confirmation of an edit.
fn confirms(prior: &[&Element], after: &Snapshot, target: &Found, action: &Do, window: u64) -> Option<bool> {
    if matches!(action, Do::Invoke) {
        // Invoke may remove the entire group. Only the provider can acknowledge it.
        return Some(!after.roots.is_empty() && clear_focus(after));
    }
    let items = controls(&after.roots);
    let mut matches = items.iter().copied().filter(|item| item.runtime_id == target.runtime_id);
    let Some(item) = matches.next() else { return None };
    if matches.next().is_some() || item.window != window {
        return None;
    }
    let mut branch = after.roots.as_slice();
    for ancestor in &target.ancestors {
        if items.iter().filter(|node| node.runtime_id == ancestor.runtime_id).count() != 1 {
            return None;
        }
        let Some(parent) = branch.iter().find(|node| Ancestor::from(*node) == *ancestor) else { return None };
        branch = &parent.children;
    }
    if !branch.iter().any(|node| std::ptr::eq(node, item)) {
        return None;
    }
    if !target.same_control(item) {
        return None;
    }
    let mut focused = items.iter().copied().filter(|node| node.focused);
    let owner = focused.next();
    if focused.next().is_some() {
        return None;
    }
    if matches!(action, Do::Focus) {
        return Some(item.focusable && item.focused && target.edit_before == item.edit_before);
    }
    let Do::SetValue(text) = action else { return None };
    if !item.patterns.value || item.patterns.read_only || item.role != "Edit" || item.focused != target.focused {
        return None;
    }
    let mut previous = prior.iter().copied().filter(|node| node.focused);
    let same = match (previous.next(), owner) {
        (None, None) => true,
        (Some(old), Some(new)) => !old.runtime_id.is_empty() && Ancestor::from(old) == Ancestor::from(new),
        _ => false,
    };
    if !same || previous.next().is_some() {
        return None;
    }
    Some(item.edit_before.as_deref() == Some(text.as_str()))
}

/// A malformed focus report is already ambiguous before the provider call.
/// Do not try to repair it by focusing a guessed control.
pub(super) fn clear_focus(tree: &Snapshot) -> bool {
    controls(&tree.roots).into_iter().filter(|item| item.focused).nth(1).is_none()
}

/// Keep the one-shot operation outside the observation loop. Once a call
/// has been sent even a lost observation must consume the frame.
pub(super) fn verified(
    send: impl FnOnce() -> Result<(), super::backend::DoError>,
    observe: impl FnOnce() -> bool,
) -> Result<(), super::backend::DoError> {
    send()?;
    if !observe() {
        return Err(super::backend::DoError::Failed("unconfirmed outcome".into()));
    }
    Ok(())
}

/// Require consecutive matching observations. Check cancellation on both
/// sides of each potentially blocking provider read, including the last.
pub(super) fn settled(
    before: &Snapshot,
    target: &Found,
    action: &Do,
    mut active: impl FnMut() -> bool,
    mut observe: impl FnMut() -> Option<Snapshot>,
    mut wait: impl FnMut(),
) -> bool {
    let prior = controls(&before.roots);
    let mut selected = prior.iter().copied().filter(|item| item.runtime_id == target.runtime_id);
    let Some(original) = selected.next() else { return false };
    if selected.next().is_some() || original.window == 0 || !target.still_matches(original) {
        return false;
    }
    let mut previous = None;
    for attempt in 0..8 {
        if !active() {
            return false;
        }
        if attempt > 0 {
            wait();
            if !active() {
                return false;
            }
        }
        let Some(tree) = observe() else { return false };
        if !active() {
            return false;
        }
        let Some(ready) = confirms(&prior, &tree, target, action, original.window) else { return false };
        if ready {
            if previous.as_ref() == Some(&tree) {
                return active();
            }
            previous = Some(tree);
        } else {
            previous = None;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::super::backend::{Patterns, Rect};
    use std::cell::Cell;

    fn field() -> Element {
        Element {
            runtime_id: vec![93, -18], window: 904, pid: 73, role: "Edit".into(), name: "δ".into(),
            enabled: true, focusable: true, edit_before: Some("initial".into()),
            rect: Some(Rect::new(8, 15, 70, 23)), patterns: Patterns { value: true, ..Default::default() },
            ..Default::default()
        }
    }

    fn bind(item: &Element) -> Found {
        Found {
            native: item.native, ancestors: vec![], owner_pid: item.pid, runtime_id: item.runtime_id.clone(),
            role: item.role.clone(), name: item.name.clone(), id: item.automation_id.clone(),
            rect: item.rect.unwrap(), focused: item.focused, edit_before: item.edit_before.clone(),
        }
    }

    fn observe(before: &Snapshot, target: &Found, action: Do, states: &[Snapshot]) -> bool {
        let mut reads = states.iter();
        settled(before, target, &action, || true, || reads.next().cloned(), || {})
    }

    #[test]
    fn fresh_binding_survives_reordering_but_not_replacement_or_lost_focus() {
        let edit = field();
        let initial = Snapshot { roots: vec![edit.clone()] };
        let mut other = edit.clone();
        other.runtime_id.push(9);
        let mut next = Snapshot { roots: vec![other, edit.clone()] };
        next.roots[1].focused = true;
        assert!(observe(&initial, &bind(&edit), Do::Focus, &[initial.clone(), next.clone(), next.clone()]));
        let picked = bind(&next.roots[1]);
        let write = Do::SetValue("Ω 🛶".into());
        let mut changed = next.clone();
        changed.roots[1].edit_before = Some("Ω 🛶".into());
        let pair = [changed.clone(), changed.clone()];
        assert!(!observe(&next, &bind(&edit), write.clone(), &pair));
        assert!(observe(&next, &picked, write.clone(), &pair));
        for mutate in [
            |tree: &mut Snapshot| tree.roots[1].runtime_id.push(3),
            |tree: &mut Snapshot| tree.roots[1].password = true,
            |tree: &mut Snapshot| tree.roots[1].window += 1,
            |tree: &mut Snapshot| tree.roots[1].pid += 1,
            |tree: &mut Snapshot| tree.roots[0].focused = true,
            |tree: &mut Snapshot| tree.roots[1].focused = false,
            |tree: &mut Snapshot| tree.roots[1].patterns.read_only = true,
            |tree: &mut Snapshot| tree.roots[1].edit_before = Some("partial".into()),
        ] {
            let mut bad = changed.clone();
            mutate(&mut bad);
            assert!(!observe(&next, &picked, write.clone(), &[bad.clone(), bad]));
        }
        assert!(clear_focus(&changed));
        let mut competing = changed.clone();
        competing.roots[0].focused = true;
        assert!(!clear_focus(&competing));
        let mut duplicate = changed.clone();
        duplicate.roots.push(changed.roots[1].clone());
        assert!(!observe(&next, &picked, write, &[duplicate, changed.clone(), changed]));
    }

    #[test]
    fn interruption_during_last_read_and_perpetual_changes_never_publish_success() {
        let before = Snapshot { roots: vec![field()] };
        let target = bind(&before.roots[0]);
        let reads = Cell::new(0);
        let cancelled = Cell::new(false);
        assert!(!settled(&before, &target, &Do::Invoke, || !cancelled.get(), || {
            reads.set(reads.get() + 1);
            cancelled.set(reads.get() == 2);
            Some(before.clone())
        }, || {}));
        assert_eq!(reads.get(), 2);
        let mut changing = before.clone();
        assert!(!settled(&before, &target, &Do::Invoke, || true, || {
            changing.roots[0].name.push('x');
            Some(changing.clone())
        }, || {}));
        assert!(observe(&before, &target, Do::Invoke, &[before.clone(), before.clone()]));
    }

    #[test]
    fn ambiguous_dispatch_is_final_and_a_fresh_step_can_recover() {
        use super::super::backend::DoError;
        let calls = Cell::new(0);
        let before = Snapshot { roots: vec![field()] };
        let target = bind(&before.roots[0]);
        let send = || {
            calls.set(calls.get() + 1);
            Ok(())
        };
        let failed = verified(|| Err(DoError::Failed("provider".into())), || panic!("no polling after error"));
        assert!(matches!(failed, Err(DoError::Failed(_))));
        let unconfirmed = verified(send, || observe(&before, &target, Do::Focus, &[before.clone(), before.clone()]));
        assert!(matches!(unconfirmed, Err(DoError::Failed(_))));
        assert_eq!(calls.get(), 1);
        let mut selected = before.clone();
        selected.roots[0].focused = true;
        let fresh = bind(&selected.roots[0]);
        let mut written = selected.clone();
        written.roots[0].edit_before = Some("緑".into());
        let result = verified(send, || observe(&selected, &fresh, Do::SetValue("緑".into()), &[written.clone(), written]));
        assert!(result.is_ok());
        assert_eq!(calls.get(), 2);
    }
}
