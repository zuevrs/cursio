use super::*;

#[test]
fn normal_controls_never_require_activation() {
    for role in ["AXButton", "AXCheckBox", "AXLink"] {
        assert_eq!(delivery(role, false), Delivery::Direct);
    }
    assert_eq!(delivery("AXMenuItem", false), Delivery::Borrow);
    assert_eq!(delivery("AXMenuItem", true), Delivery::Direct);
}

#[test]
fn restore_only_when_the_target_still_owns_the_borrowed_focus() {
    assert!(restore(2, 3, Some(3), true));
    for front in [None, Some(2), Some(4)] {
        assert!(!restore(2, 3, front, true));
    }
    assert!(!restore(2, 3, Some(3), false));
    assert!(!restore(3, 3, Some(3), true));
}
