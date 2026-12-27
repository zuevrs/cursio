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

#[test]
fn a_frozen_device_clock_cannot_be_kept_alive_by_new_pcm() {
    let clock = super::Progress::default();
    let start = super::Instant::now();
    assert!(!clock.expired(None, start));
    assert!(!clock.expired(Some(0.), start + super::GRACE / 2));
    assert!(!clock.expired(Some(37.), start + super::GRACE));
    assert!(!clock.expired(None, start + super::GRACE * 3 / 2));
    assert!(clock.expired(Some(37.), start + super::GRACE * 2));
    assert!(clock.expired(None, start + super::GRACE * 2));
}
