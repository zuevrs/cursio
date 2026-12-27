//! Window identity and the native control attributes bound to a look.
use super::AxNode;

/// The outline flattens whitespace and clips long names. Keep the two
/// native attributes distinct even when their displayed labels coincide.
pub(super) fn name(node: &AxNode) -> (&str, &str) {
    (&node.title, &node.description)
}

/// Only the frame digest gets this state. Text edits and caret movement
/// should not invalidate references, but a toggle or selection can reverse
/// the effect of pressing the same control at the same path.
pub(super) fn control_value(node: &AxNode) -> Option<&str> {
    if !node.can_press || node.is_secure() || matches!(node.role.trim(), "AXTextField" | "AXTextArea" | "AXComboBox") {
        return None;
    }
    node.value.as_deref()
}

pub(super) fn unique<T>(windows: &[T], id: u32, number: impl Fn(&T) -> u32) -> Option<&T> {
    let mut matching = windows.iter().filter(|window| number(window) == id);
    let first = matching.next()?;
    (id != 0 && matching.next().is_none()).then_some(first)
}

pub(super) fn matches_ax(id: u32, number: Option<i64>, expected: [f64; 4], observed: Option<[f64; 4]>) -> bool {
    id != 0 && number == Some(i64::from(id)) && expected[2] > 0.0 && expected[3] > 0.0
        && observed.is_some_and(|bounds| {
            bounds[2] > 0.0 && bounds[3] > 0.0 && bounds.into_iter().zip(expected).all(|(a, b)| (a - b).abs() <= 2.0)
        })
}

/// The sampled interior is closed at its first point. Window server
/// rectangles exclude their right and bottom edges.
pub(super) fn covers_interior([x, y, w, h]: [f64; 4], [left, top, width, height]: [f64; 4]) -> bool {
    left <= x + w * 0.75 && left + width > x + w * 0.25
        && top <= y + h * 0.75 && top + height > y + h * 0.25
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_nonsecret_action_contributes_its_value() {
        let mut node = AxNode { role: "AXSwitch".into(), can_press: true, value: Some("1".into()), ..AxNode::default() };
        assert_eq!(control_value(&node), node.value.as_deref());
        node.subrole = Some(" AXSecureTextField ".into());
        assert_eq!(control_value(&node), None);
        node.subrole = None;
        node.can_press = false;
        assert_eq!(control_value(&node), None);
        node.can_press = true;
        node.role = "AXTextField".into();
        assert_eq!(control_value(&node), None);
    }

    #[test]
    fn narrow_cover_between_samples_and_touching_edges() {
        let button = [-100., 10., 80., 28.];
        assert!(covers_interior(button, [-73., 19., 4., 5.]));
        assert!(!covers_interior(button, [-90., 10., 10., 28.]));
        assert!(!covers_interior(button, [-80., 32., 40., 4.]));
    }

    #[test]
    fn only_a_unique_nonzero_number_selects_a_row() {
        let rows = [(0, 1), (12, 1), (12, 2), (112, 3)];
        let select = |id| unique(&rows, id, |row| row.0);
        assert_eq!(select(112), Some(&rows[3]));
        for id in [0, 12, 2] {
            assert_eq!(select(id), None);
        }
    }

    #[test]
    fn incomplete_or_invalid_geometry_cannot_authorize_an_action() {
        let bounds = [20., 40., 500., 600.];
        assert!(!matches_ax(42, Some(42), bounds, None));
        for invalid in [0., -1., f64::NAN, f64::INFINITY] {
            let frame = [20., 40., invalid, 600.];
            assert!(!matches_ax(42, Some(42), frame, Some(frame)));
        }
    }

    #[test]
    fn moving_needs_new_bounds_and_bounds_never_identify_a_replacement() {
        let old = [0., 0., 400., 400.];
        let now = [-800., 40., 800., 800.];
        assert!(!matches_ax(42, Some(42), old, None));
        assert!(!matches_ax(42, Some(42), old, Some(now)));
        assert!(matches_ax(42, Some(42), now, Some(now)));
        for number in [None, Some(142), Some(-1)] {
            assert!(!matches_ax(42, number, now, Some(now)));
        }
    }
}
