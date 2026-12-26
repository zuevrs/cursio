use super::{Fault, pick_voice};

#[test]
fn unreadable_default_is_safe_only_until_a_custom_voice_is_set() {
    let mut set = None;
    pick_voice::<String>(&mut set, None, None, |_| unreachable!(), |_| unreachable!()).unwrap();
    pick_voice(&mut set, Some("A"), None, |id| Ok(id.to_owned()), |_| Ok(())).unwrap();
    for _ in 0..2 {
        let result = pick_voice::<String>(&mut set, None, None, |_| unreachable!(), |_| unreachable!());
        assert_eq!(result, Err(Fault::Unavailable));
        assert_eq!(set.as_deref(), Some("A"));
    }
}

#[test]
fn only_a_successful_restore_clears_the_custom_id() {
    let mut set = Some("A".to_owned());
    let own = String::from("system");
    let refused = Fault::Failed("refused".into());
    let result = pick_voice(&mut set, None, Some(&own), |_| unreachable!(), |_| Err(refused.clone()));
    assert_eq!(result, Err(refused));
    assert_eq!(set.as_deref(), Some("A"));
    pick_voice(&mut set, None, Some(&own), |_| unreachable!(), |token| {
        assert_eq!(token, &own);
        Ok(())
    }).unwrap();
    assert_eq!(set, None);
}
