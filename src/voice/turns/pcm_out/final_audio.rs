use super::drain;

#[test]
fn the_last_buffer_and_device_clock_must_both_confirm_delivery() {
    for evidence in [None, Some(false)] {
        assert_eq!(drain(true, evidence, false), None);
        assert_eq!(drain(true, evidence, true), Some(false));
    }
    assert_eq!(drain(false, Some(true), false), None);
    assert_eq!(drain(false, Some(true), true), Some(false));
    assert_eq!(drain(true, Some(true), false), Some(true));
    assert_eq!(drain(true, Some(true), true), Some(true));
}
