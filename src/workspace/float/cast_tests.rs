//! What a float and its chip cast, and what lies between two casts (`float/cast.rs`): one shadow of black that is the same numbers back, is the one at each end and the average half way,
//! and that is darker over a dark look than over a light one.

use super::*;

fn some() -> Cast {
    Cast { alpha: 0.2, blur: 8.0, down: 2.0, spread: -1.0 }
}

#[test]
fn a_cast_that_is_dark_at_all_is_one_shadow_and_one_that_is_not_is_none() {
    assert_eq!(some().shadow().len(), 1);
    assert!(Cast { alpha: 0.0, ..some() }.shadow().is_empty());
    assert!(Cast::NONE.shadow().is_empty());
}

#[test]
fn a_cast_says_its_numbers_back_in_points() {
    let shadow = some().shadow();
    let back = Cast::of(&shadow[0]);
    for (said, kept) in [(back.alpha, 0.2), (back.blur, 8.0), (back.down, 2.0), (back.spread, -1.0)] {
        assert!((said - kept).abs() < 1e-4, "{back:?}");
    }
}

#[test]
fn a_cast_mixed_is_the_one_at_each_end_and_the_average_half_way() {
    let (from, to) = (some(), Cast { alpha: 0.4, blur: 4.0, down: 6.0, spread: 1.0 });
    assert_eq!(from.mix(to, 0.0), from);
    assert_eq!(from.mix(to, 1.0), to);
    let half = from.mix(to, 0.5);
    for (said, average) in [(half.alpha, 0.3), (half.blur, 6.0), (half.down, 4.0), (half.spread, 0.0)] {
        assert!((said - average).abs() < 1e-5, "{half:?}");
    }
}

#[test]
fn a_blur_below_nothing_is_held_at_nothing() {
    let shadow = Cast { blur: -3.0, ..some() }.shadow();
    assert_eq!(f32::from(shadow[0].blur_radius), 0.0);
}

#[test]
fn a_float_casts_more_over_a_dark_look_than_over_a_light_one() {
    let (dark, light) = (Theme::new(Appearance::Dark), Theme::new(Appearance::Light));
    assert!(float_cast(&dark).alpha > float_cast(&light).alpha, "the same black reads fainter on a dark ground, so Rex gives it more there");
}
