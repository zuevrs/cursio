//! When a program began, as the eyes tell it (`Eyes::began`): the Mac says it as the adapter that lends a window does, so that what a list of windows noted when it was made and what is read at the
//! press are one measure; a screen that is not there makes it up, as it makes up its windows; and a number that is nobody's has none.

use super::*;

#[cfg(target_os = "macos")]
#[test]
fn the_mac_says_when_a_program_began_as_the_adapter_that_lends_a_window_does_and_none_for_a_number_that_is_nobodys() {
    let own = std::process::id() as i32;
    let began = Mac.began(own).expect("a program may ask when it began itself");
    assert!(began > 0, "{began}");
    assert_eq!(Some(began), screen::attended_mac::process_started(own), "one measure: the list notes what the press reads");
    assert_eq!(Mac.began(own), Some(began), "a program began once, so the next question has the same answer");
    assert_eq!(Mac.began(0), None, "no program has the number 0");
    assert_eq!(Mac.began(-1), None, "and none has a number below it");
}

#[test]
fn a_screen_that_is_not_there_makes_up_when_its_programs_began_and_a_number_that_is_nobodys_has_none() {
    let eyes = StandIn::sample();
    assert_eq!(eyes.began(4101), Some(StandIn::BEGAN));
    assert_eq!(eyes.began(4102), Some(StandIn::BEGAN));
    assert_eq!(eyes.began(0), None);
    assert_eq!(WithLeave(StandIn::sample(), Leave::Refused).began(4101), Some(StandIn::BEGAN), "eyes that are put over others say what the others say");
}
