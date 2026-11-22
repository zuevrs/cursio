//! How fast a carried tab scrolls the strip near either end of it (`edge_zone`, `edge_speed`, `edge_pull`, `pulled_offset`): none outside the zone, the most at the end, and more the nearer.
//! The number is a function of where the pointer is, so it is read here without a window; `workspace/strip_pull_tests.rs` has the window that scrolls by it.

use super::*;

#[test]
fn the_zone_at_each_end_is_the_last_36_points_or_a_third_of_the_strip_where_that_is_less() {
    assert_eq!(edge_zone(1000.0), 36.0);
    assert_eq!(edge_zone(108.0), 36.0, "a third of 108 is 36");
    assert_eq!(edge_zone(90.0), 30.0, "a strip of 90 has a third of it");
    assert_eq!(edge_zone(0.0), 0.0, "a strip of no width has no zone");
    assert_eq!(edge_zone(-5.0), 0.0);
}

#[test]
fn the_speed_is_the_most_at_the_end_half_of_it_in_the_middle_of_the_zone_and_none_outside_it() {
    let zone = edge_zone(1000.0);
    assert_eq!(edge_speed(0.0, zone), 480.0, "at the end");
    assert_eq!(edge_speed(zone / 2.0, zone), 240.0, "in the middle of the zone");
    assert_eq!(edge_speed(zone, zone), 0.0, "where the zone ends");
    assert_eq!(edge_speed(zone + 1.0, zone), 0.0, "outside it");
    assert_eq!(edge_speed(500.0, zone), 0.0, "far outside it");
    assert_eq!(edge_speed(-20.0, zone), 480.0, "a pointer past the end is at the end");
    assert_eq!(edge_speed(0.0, 0.0), 0.0, "no zone, no speed");
    // The nearer the end the faster, and never more than the most.
    let speeds: Vec<f32> = (0..=36).rev().map(|distance| edge_speed(distance as f32, zone)).collect();
    assert!(speeds.windows(2).all(|pair| pair[0] <= pair[1]), "{speeds:?}");
    assert!(speeds.iter().all(|speed| (0.0..=EDGE_SPEED).contains(speed)));
    assert_eq!(edge_speed(9.0, zone), 360.0, "a quarter of the zone in");
}

#[test]
fn a_pointer_near_the_start_pulls_back_one_near_the_end_pulls_on_and_the_middle_pulls_nowhere() {
    let (left, right) = (100.0, 700.0);
    assert_eq!(edge_pull(100.0, left, right), -480.0, "at the start");
    assert_eq!(edge_pull(118.0, left, right), -240.0, "in the middle of its zone");
    assert_eq!(edge_pull(136.0, left, right), 0.0, "where the zone ends");
    assert_eq!(edge_pull(400.0, left, right), 0.0, "in the middle of the strip");
    assert_eq!(edge_pull(664.0, left, right), 0.0, "where the zone at the end begins");
    assert_eq!(edge_pull(682.0, left, right), 240.0, "in the middle of the zone at the end");
    assert_eq!(edge_pull(700.0, left, right), 480.0, "at the end");
    assert_eq!(edge_pull(740.0, left, right), 480.0, "past the end");
    assert_eq!(edge_pull(60.0, left, right), -480.0, "past the start");
    // A narrow strip has zones of a third of it: 30 of 90, and the middle third pulls nowhere.
    assert_eq!(edge_pull(45.0, 0.0, 90.0), 0.0);
    assert_eq!(edge_pull(15.0, 0.0, 90.0), -240.0);
    assert_eq!(edge_pull(75.0, 0.0, 90.0), 240.0);
}

#[test]
fn the_offset_moves_by_the_speed_for_the_time_and_stays_inside_the_strip() {
    assert_eq!(pulled_offset(0.0, 480.0, 0.25, 1000.0), 120.0, "a quarter of a second at the most");
    assert_eq!(pulled_offset(500.0, -240.0, 0.5, 1000.0), 380.0, "back");
    assert_eq!(pulled_offset(10.0, -480.0, 1.0, 1000.0), 0.0, "not before the start");
    assert_eq!(pulled_offset(990.0, 480.0, 1.0, 1000.0), 1000.0, "not past the end");
    assert_eq!(pulled_offset(0.0, 480.0, 1.0, 0.0), 0.0, "a strip that does not scroll stays");
    assert_eq!(pulled_offset(40.0, 480.0, 0.0, 1000.0), 40.0, "no time, no move");
}
