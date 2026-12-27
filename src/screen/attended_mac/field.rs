//! A field is addressed by its AX object. Reading a sibling with the same
//! label or observing a changed window is never proof of delivery.
use super::AxNode;

pub(crate) fn ordinary(node: &AxNode) -> bool {
    matches!(node.role.as_str(), "AXTextField" | "AXTextArea")
        && matches!(node.subrole.as_deref(), None | Some("AXSearchField"))
        && !node.is_secure()
        && node.enabled == Some(true)
        && node.frame.is_some()
}

pub(super) fn eligible(mut roots: &[AxNode], path: &[usize]) -> bool {
    let Some((&last, parents)) = path.split_last() else { return false };
    for &index in parents {
        let Some(parent) = roots.get(index) else { return false };
        if parent.is_secure() || parent.enabled == Some(false) {
            return false;
        }
        roots = &parent.children;
    }
    roots.get(last).is_some_and(ordinary)
}

pub(crate) fn matches(original: &AxNode, live: &AxNode, expected: &str) -> bool {
    ordinary(original) && ordinary(live) && original.role == live.role && original.subrole == live.subrole
        && original.title == live.title && original.description == live.description
        && original.frame == live.frame && original.focused == live.focused
        && live.value.as_deref() == Some(expected)
}

pub(super) fn valid(text: &str, limit: usize) -> bool {
    !text.is_empty() && text.chars().all(|c| !c.is_control() || matches!(c, '\r' | '\n' | '\t')) && text.chars().count() <= limit
}

/// A failed write can be a timeout after delivery. Never retry or restore
/// the old text. A new look must precede the next decision.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Delivery {
    Blocked,
    Unconfirmed,
    Verified,
}

pub(crate) fn replace<T: PartialEq>(
    previous: &str,
    text: &str,
    mut sample: impl FnMut(&str, bool) -> Option<T>,
    write: impl FnOnce(&T, &str) -> bool,
) -> Delivery {
    let Some(receiver) = sample(previous, false) else { return Delivery::Blocked };
    if !write(&receiver, text) || sample(text, true).as_ref() != Some(&receiver) {
        return Delivery::Unconfirmed;
    }
    Delivery::Verified
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input() -> AxNode {
        AxNode {
            role: "AXTextArea".into(), enabled: Some(true), focused: true,
            frame: Some((2., 3., 90., 20.)), ..AxNode::default()
        }
    }

    #[test]
    fn exact_readback_in_the_original_control() {
        let text = "雪\u{1fab6}e\u{301} ".repeat(320);
        assert!(valid(&text, 2000));
        assert!(!valid(&text, 20));
        assert!(!valid("a\0b", 2000));
        let original = input();
        let mut live = original.clone();
        live.value = Some(text.clone());
        assert!(matches(&original, &live, &text));
        assert!(!matches(&original, &live, text.trim_end()));
        live.focused = false;
        assert!(!matches(&original, &live, &text));
        live.focused = true;
        live.subrole = Some("AXSecureTextField".into());
        assert!(!matches(&original, &live, &text));
        live.children.push(original);
        assert!(!eligible(&[live], &[0, 0]));
    }

    #[test]
    fn a_redraw_cannot_confirm_a_write_and_does_not_cause_a_second_one() {
        let mut writes = 0;
        for (after, expected) in [(None, Delivery::Unconfirmed), (Some((7, 3)), Delivery::Unconfirmed),
            (Some((8, 2)), Delivery::Unconfirmed), (Some((7, 2)), Delivery::Verified)] {
            let mut reads = [Some((7, 2)), after].into_iter();
            let result = replace("old", "\u{1f30d}", |_, _| reads.next().unwrap(), |_, _| { writes += 1; true });
            assert_eq!(result, expected);
        }
        assert_eq!(writes, 4);
        assert_eq!(replace("old", "x", |_, _| Some(()), |_, _| false), Delivery::Unconfirmed);
        assert_eq!(replace::<()>("x", "y", |_, _| None, |_, _| panic!()), Delivery::Blocked);
    }
}
