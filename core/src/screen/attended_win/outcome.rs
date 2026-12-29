//! Observe only after dispatch. No action, approval or selector is available to the poller.
use super::backend::{Ancestor, Do, Element, Expansion, Found, Snapshot};

fn controls(roots: &[Element]) -> Vec<&Element> {
    let mut items = Vec::new();
    let mut pending: Vec<_> = roots.iter().rev().collect();
    while let Some(item) = pending.pop() {
        items.push(item);
        pending.extend(item.children.iter().rev());
    }
    items
}

/// The action may replace all descendants or change the title. The UIA
/// provider at the approved HWND must still be the one we addressed.
fn same_root(before: &Snapshot, after: &Snapshot, target: &Found, window: u64) -> bool {
    let ([old], [new]) = (before.roots.as_slice(), after.roots.as_slice()) else { return false };
    old.window == window && new.window == window && old.pid == target.owner_pid && new.pid == target.owner_pid
        && old.native == new.native && !old.runtime_id.is_empty() && old.runtime_id == new.runtime_id
}

/// ValuePattern is addressed directly and need not own focus. Never accept
/// an unrelated focus transfer as confirmation of an edit.
fn confirms(prior: &[&Element], after: &Snapshot, target: &Found, action: &Do, window: u64) -> Option<bool> {
    if matches!(action, Do::Invoke | Do::Key(_)) {
        // Invoke may remove the entire group. Only the provider can acknowledge it.
        return Some(clear_focus(after));
    }
    let items = controls(&after.roots);
    let mut matches = items.iter().copied().filter(|item| item.runtime_id == target.runtime_id);
    let Some(item) = matches.next() else { return None };
    if matches.next().is_some() || item.window != window {
        return None;
    }
    let mut branch = after.roots.as_slice();
    for ancestor in &target.ancestors {
        // A matching leaf cannot attest to a replaced or blocked container.
        let mut providers = items.iter().copied().filter(|node| node.runtime_id == ancestor.runtime_id);
        let parent = providers.next()?;
        if ancestor.runtime_id.is_empty() || providers.next().is_some()
            || parent.pid != target.owner_pid || parent.window != window
            || !parent.enabled || parent.offscreen || parent.password
            || !branch.iter().any(|node| std::ptr::eq(node, parent))
            || Ancestor::from(parent) != *ancestor {
            return None;
        }
        branch = &parent.children;
    }
    if !branch.iter().any(|node| std::ptr::eq(node, item)) {
        return None;
    }
    if !target.same_control(item) {
        return None;
    }
    if items.iter().any(|node| node.cut != 0) {
        return None;
    }
    let mut focused = items.iter().copied().filter(|node| node.focused);
    let owner = focused.next();
    if focused.next().is_some() {
        return None;
    }
    if matches!(action, Do::Expand | Do::Collapse) {
        if target.expansion.and_then(Expansion::next).as_ref() != Some(action) {
            return None;
        }
        let state = item.patterns.expansion()?;
        return (state != Expansion::LeafNode).then_some(state.confirms(action));
    }
    if matches!(action, Do::Toggle | Do::Select) {
        let old = target.edit_before.as_deref()?;
        let new = item.edit_before.as_deref()?;
        return Some(matches!(old, "0" | "1" | "2") && matches!(new, "0" | "1" | "2") && old != new);
    }
    if matches!(action, Do::Focus) {
        return Some(item.focusable && item.focused && target.edit_before == item.edit_before);
    }

    if matches!(action, Do::SetValue(_)) && (!item.patterns.value || item.patterns.read_only || item.role != "Edit" || item.focused != target.focused) {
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
    if let Do::Scroll(lines) = action {
        if item.focused != target.focused || item.edit_before != target.edit_before {
            return None;
        }
        let start = target.vertical?;
        let end = item.patterns.vertical?;
        return if start == end { Some(false) } else { start.moved(end, *lines).then_some(true) };
    }
    let Do::SetValue(text) = action else { return None };
    Some(item.edit_before.as_deref() == Some(text.as_str()))
}

/// A malformed focus report is already ambiguous before the provider call.
/// Do not try to repair it by focusing a guessed control.
pub(super) fn clear_focus(tree: &Snapshot) -> bool {
    // A truncated branch can hide a second keyboard owner or runtime ID.
    let items = controls(&tree.roots);
    items.iter().all(|item| item.cut == 0) && items.into_iter().filter(|item| item.focused).nth(1).is_none()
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
    if prior.iter().any(|node| node.cut != 0) || selected.next().is_some() || original.window == 0 || !target.still_matches(original) {
        return false;
    }
    let needs_stable_tree = matches!(action, Do::Invoke | Do::Scroll(_) | Do::Key(_) | Do::Toggle | Do::Select | Do::Expand | Do::Collapse);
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
        if needs_stable_tree && !same_root(before, &tree, target, original.window) {
            return false;
        }
        let Some(ready) = confirms(&prior, &tree, target, action, original.window) else { return false };
        if ready {
            // Focus and edits have an explicit postcondition checked on every
            // read. A changing status label elsewhere need not settle too.
            // Invoke and scrolling may replace the contents. Require two
            // stable trees in addition to the scroll position check.
            if previous.is_some() && (!needs_stable_tree || previous.as_ref() == Some(&tree)) {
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
            expansion: item.patterns.expansion(), vertical: item.patterns.vertical, native: item.native, ancestors: vec![], owner_pid: item.pid, runtime_id: item.runtime_id.clone(),
            role: item.role.clone(), name: item.name.clone(), id: item.automation_id.clone(),
            rect: item.rect.unwrap(), focused: item.focused, edit_before: item.edit_before.clone(),
        }
    }

    fn observe(before: &Snapshot, target: &Found, action: Do, states: &[Snapshot]) -> bool {
        let mut reads = states.iter();
        settled(before, target, &action, || true, || reads.next().cloned(), || {})
    }

    #[test]
    fn expansion_requires_the_requested_endpoint_on_the_original_branch_before_timeout() {
        use Expansion::{Collapsed, Expanded, LeafNode, PartiallyExpanded};
        let mut root = field();
        root.role = "Window".into();
        root.runtime_id = vec![40, 73];
        let mut item = field();
        item.role = "TreeItem".into();
        item.edit_before = None;
        item.patterns = Patterns { expand: true, ..Default::default() };
        root.children.push(item);
        let tree = |state| {
            let mut root = root.clone();
            root.children[0].patterns.expansion = state;
            Snapshot { roots: vec![root] }
        };
        for (start, action, end) in [(Collapsed, Do::Expand, Expanded), (PartiallyExpanded, Do::Expand, Expanded), (Expanded, Do::Collapse, Collapsed)] {
            let before = tree(Some(start));
            let mut target = bind(&before.roots[0].children[0]);
            target.ancestors.push(Ancestor::from(&before.roots[0]));
            let after = tree(Some(end));
            let run = |states: &[Snapshot]| observe(&before, &target, action.clone(), states);
            assert!(run(&[before.clone(), after.clone(), after.clone()]));
            assert!(!run(&[after.clone()]));
            assert!(!settled(&before, &target, &action, || true, || Some(before.clone()), || {}));
            let partial = tree(Some(PartiallyExpanded));
            assert!(!run(&[partial.clone(), partial]));
            for replace in [
                (|root: &mut Element| root.children[0].patterns.expansion = None) as fn(&mut Element),
                |root| root.children[0].patterns.expansion = Some(LeafNode),
                |root| root.children[0].runtime_id.push(1),
                |root| root.children[0].native += 1,
                |root| root.runtime_id.push(1),
            ] {
                let mut changed = after.clone();
                replace(&mut changed.roots[0]);
                assert!(!run(&[changed, after.clone(), after.clone()]));
            }
            let reads = Cell::new(0);
            assert!(!settled(&before, &target, &action, || reads.get() < 2, || {
                reads.set(reads.get() + 1);
                Some(after.clone())
            }, || {}));
            assert_eq!(reads.get(), 2);
        }
    }

    #[test]
    fn scroll_requires_two_consistent_directional_readings_on_the_original_provider() {
        use super::super::backend::Vertical;
        let mut pane = field();
        pane.role = "Pane".into();
        pane.patterns = Patterns { vertical: Vertical::read(38.75), ..Default::default() };
        let target = bind(&pane);
        let before = Snapshot { roots: vec![pane] };
        let mut down = before.clone();
        down.roots[0].patterns.vertical = Vertical::read(42.125);
        let mut up = before.clone();
        up.roots[0].patterns.vertical = Vertical::read(33.0);
        for (lines, next) in [(1, &down), (-1, &up)] {
            let run = |states: &[Snapshot]| observe(&before, &target, Do::Scroll(lines), states);
            assert!(!run(&[before.clone(), before.clone()]));
            assert!(!run(&[next.clone()]));
            assert!(run(&[before.clone(), next.clone(), next.clone()]));
            for change in [
                (|item: &mut Element| item.patterns.vertical = None) as fn(&mut Element),
                |item| item.password = true,
                |item| item.window += 1,
                |item| item.pid += 1,
                |item| item.runtime_id.push(72),
                |item| item.focused = true,
                |item| item.offscreen = true,
            ] {
                let mut bad = next.clone();
                change(&mut bad.roots[0]);
                assert!(!run(&[next.clone(), bad, next.clone(), next.clone()]));
            }
            assert!(!observe(&before, &target, Do::Scroll(-lines), &[next.clone(), next.clone()]));
        }
        assert!(!observe(&down, &target, Do::Scroll(-1), &[up.clone(), up]));
        for invalid in [f64::NAN, f64::INFINITY, -1.0, 100.1] {
            assert!(Vertical::read(invalid).is_none());
        }
        assert!(!Vertical::read(100.0).unwrap().allows(1));
        assert!(!Vertical::read(0.0).unwrap().allows(-1));
    }

    #[test]
    fn an_omitted_sibling_invalidates_confirmation_until_a_fresh_complete_read() {
        let edit = field();
        let mut group = Element::default();
        group.runtime_id = vec![27];
        let before = Snapshot { roots: vec![edit.clone(), group] };
        let mut written = before.clone();
        written.roots[0].edit_before = Some("霧".into());
        let mut partial = written.clone();
        partial.roots[1].cut = 1;
        let action = Do::SetValue("霧".into());
        assert!(!clear_focus(&partial));
        assert!(!observe(&before, &bind(&edit), action.clone(), &[written.clone(), partial.clone(), written.clone(), written.clone()]));
        assert!(!observe(&partial, &bind(&partial.roots[0]), action.clone(), &[written.clone(), written.clone()]));
        assert!(observe(&before, &bind(&edit), action, &[written.clone(), written]));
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

    #[test]
    fn navigation_can_replace_children_but_cannot_confirm_another_provider() {
        let mut root = field();
        root.role = "Window".into();
        root.native = root.window;
        root.runtime_id = vec![40, 73];
        let mut button = field();
        button.role = "Button".into();
        button.patterns = Patterns { invoke: true, ..Default::default() };
        let mut target = bind(&button);
        target.ancestors.push(Ancestor::from(&root));
        root.children.push(button);
        let before = Snapshot { roots: vec![root] };
        let mut next = before.clone();
        let child = &mut next.roots[0].children[0];
        child.runtime_id.push(12);
        child.name = "承認する".into();
        child.focused = true;
        let result = |tree: &Snapshot| observe(&before, &target, Do::Invoke, &[tree.clone(), tree.clone()]);
        for replace in [
            (|root: &mut Element| root.runtime_id.push(4)) as fn(&mut Element),
            |root| root.pid += 1,
            |root| root.native += 1,
            |root| root.window += 1,
        ] {
            let mut swapped = next.clone();
            replace(&mut swapped.roots[0]);
            assert!(!result(&swapped));
        }
        assert!(result(&next));
        let mut fresh = bind(&next.roots[0].children[0]);
        fresh.ancestors = target.ancestors.clone();
        assert!(!observe(&next, &target, Do::Invoke, &[next.clone(), next.clone()]));
        assert!(observe(&next, &fresh, Do::Invoke, &[next.clone(), next.clone()]));
    }

    #[test]
    fn edit_and_focus_follow_the_bound_field_while_unrelated_content_changes() {
        let mut root = field();
        root.runtime_id.push(1);
        root.role = "Window".into();
        let mut status = field();
        status.runtime_id.push(2);
        root.children = vec![status, field()];
        let mut target = bind(&root.children[1]);
        target.ancestors.push(Ancestor::from(&root));
        let before = Snapshot { roots: vec![root] };
        let mut first = before.clone();
        first.roots[0].children[1].focused = true;
        let mut second = first.clone();
        second.roots[0].children.reverse();
        second.roots[0].children[1].name.push('λ');
        assert!(observe(&before, &target, Do::Focus, &[first, second.clone()]));
        let mut focused = bind(&second.roots[0].children[0]);
        focused.ancestors = target.ancestors;
        let write = Do::SetValue("নদী".into());
        let mut updated = second.clone();
        updated.roots[0].children[0].edit_before = Some("নদী".into());
        let mut later = updated.clone();
        later.roots[0].children[1].name.push('π');
        // An identical field can move under a different owner or be reported
        // beside a duplicate provider while the value is settling.
        for change in [
            (|node: &mut Element| node.pid += 1) as fn(&mut Element),
            |node| node.window += 1,
            |node| node.enabled = false,
            |node| node.offscreen = true,
            |node| node.password = true,
        ] {
            let mut swapped = later.clone();
            change(&mut swapped.roots[0]);
            assert!(!observe(&second, &focused, write.clone(), &[updated.clone(), swapped]));
        }
        let mut duplicate = later.clone();
        let mut peer = duplicate.roots[0].clone();
        peer.children.clear();
        duplicate.roots[0].children.push(peer);
        assert!(!observe(&second, &focused, write.clone(), &[updated.clone(), duplicate]));
        for change in [
            (|node: &mut Element| node.enabled = false) as fn(&mut Element),
            |node| node.focused = false,
            |node| node.patterns.read_only = true,
            |node| node.password = true,
            |node| node.runtime_id.push(5),
        ] {
            let mut invalid = later.clone();
            change(&mut invalid.roots[0].children[0]);
            assert!(!observe(&second, &focused, write.clone(), &[updated.clone(), invalid]));
        }
        assert!(observe(&second, &focused, write, &[updated, later]));
    }
}
