//! The system's word that it is short of memory (`pressure.rs`): which level its flags name, what is let go of at each level, and the list of what hears it. The system itself cannot be
//! made short of memory by a test, so the notice is covered where it is turned into a level, and a smoke test makes the real source and reads the real level.

use super::*;
use std::sync::{Arc, Mutex};

#[test]
fn the_flags_name_the_worst_level_that_is_set() {
    assert_eq!(of_flags(0x01), Some(Pressure::Normal));
    assert_eq!(of_flags(0x02), Some(Pressure::Warn));
    assert_eq!(of_flags(0x04), Some(Pressure::Critical));
    assert_eq!(of_flags(0x01 | 0x02), Some(Pressure::Warn));
    assert_eq!(of_flags(0x02 | 0x04), Some(Pressure::Critical));
    assert_eq!(of_flags(0x01 | 0x02 | 0x04), Some(Pressure::Critical));
    assert_eq!(of_flags(0), None, "no flag names nothing");
    assert_eq!(of_flags(0x08), None, "a flag that is not known names nothing");
}

#[test]
fn a_notice_that_names_one_level_is_that_level_and_one_that_names_many_is_where_the_system_stands() {
    assert_eq!(of_notice(0x02, Some(Pressure::Normal)), Some(Pressure::Warn), "one flag is the notice, whatever the system reads now");
    assert_eq!(of_notice(0x01, Some(Pressure::Critical)), Some(Pressure::Normal), "and so is the word that there is room again");
    // The program was not looking while the system went to critical and back: both flags are in the word, and the room there is now is what counts.
    assert_eq!(of_notice(0x01 | 0x04, Some(Pressure::Normal)), Some(Pressure::Normal));
    assert_eq!(of_notice(0x01 | 0x04, Some(Pressure::Warn)), Some(Pressure::Warn));
    assert_eq!(of_notice(0x02 | 0x04, None), Some(Pressure::Critical), "with no reading to go by, the worst of them stands");
    assert_eq!(of_notice(0, Some(Pressure::Warn)), Some(Pressure::Warn), "a word with no flag in it is the reading");
    assert_eq!(of_notice(0, None), None);
}

#[test]
fn nothing_is_let_go_of_with_room_and_more_at_each_step_of_trouble() {
    // Mended to the new fact: the answer also says whether the decoded pictures that no Thread draws go (`far_pictures`, `idle_pictures`), and with room none does.
    assert_eq!(
        Pressure::Normal.answer(),
        Answer { lighten_hidden: false, pages_hidden_for: None, agents_quiet_for: None, far_pictures: false, idle_pictures: false },
        "with room a program holds what it holds"
    );
    let warn = Pressure::Warn.answer();
    assert!(warn.far_pictures && !warn.idle_pictures, "the pictures that no Thread's last frame draws go at the first word of trouble, and none that was drawn lately");
    assert!(warn.lighten_hidden, "the history of what is out of view goes at the first word of trouble");
    assert!(warn.pages_hidden_for.is_some_and(|hidden| hidden > Duration::ZERO), "a Browser that was hidden a moment ago keeps its pages at the first word of trouble");
    assert_eq!(warn.agents_quiet_for, None, "no agent goes to sleep before the last word");
    let critical = Pressure::Critical.answer();
    assert!(critical.far_pictures && critical.idle_pictures, "at the last word every picture that no frame has drawn for a moment goes, whoever holds it");
    assert!(critical.lighten_hidden);
    assert_eq!(critical.pages_hidden_for, Some(Duration::ZERO), "at the last word every Browser that is not in front goes");
    assert!(critical.agents_quiet_for.is_some_and(|quiet| quiet > Duration::ZERO), "and a Thread that has been quiet for a while is put to sleep, never one that has just been");
}

#[test]
fn the_levels_are_in_order_and_a_program_that_cannot_tell_has_room() {
    assert!(Pressure::Normal < Pressure::Warn && Pressure::Warn < Pressure::Critical);
    assert_eq!(Pressure::default(), Pressure::Normal);
    assert_eq!([Pressure::Normal.word(), Pressure::Warn.word(), Pressure::Critical.word()], ["normal", "warn", "critical"]);
}

#[test]
fn what_hears_the_word_is_told_each_level_and_forgotten_once_it_says_it_is_done() {
    let log = Arc::new(Mutex::new(Vec::new()));
    let mut hearers = Hearers::default();
    let always = log.clone();
    hearers.0.push(Box::new(move |level| {
        always.lock().unwrap().push(("always", level));
        true
    }));
    let once = log.clone();
    hearers.0.push(Box::new(move |level| {
        once.lock().unwrap().push(("once", level));
        false
    }));
    hearers.tell(Pressure::Warn);
    hearers.tell(Pressure::Critical);
    assert_eq!(*log.lock().unwrap(), vec![("always", Pressure::Warn), ("once", Pressure::Warn), ("always", Pressure::Critical)]);
    assert_eq!(hearers.0.len(), 1, "the one that was done is gone, which is how a window that closed stops being told");
}

#[cfg(target_os = "macos")]
#[test]
fn the_system_is_asked_how_it_stands() {
    // What the level is depends on the machine that runs the test, and a sandbox may refuse the read; the call has to come back with one of the three.
    assert!(matches!(now(), Pressure::Normal | Pressure::Warn | Pressure::Critical));
    if let Some(level) = system::level() {
        assert!(matches!(level, Pressure::Normal | Pressure::Warn | Pressure::Critical));
    }
}

#[cfg(all(target_os = "macos", feature = "gui"))]
#[test]
fn the_source_of_the_system_is_made_once_for_all_that_hear() {
    // Nothing can be said to it here, so what is checked is that it is made and that a second ask gets the same answer.
    let made = listen(|_| false);
    assert_eq!(listen(|_| false), made);
}

#[test]
fn the_shortest_wait_is_the_one_the_last_word_of_trouble_asks() {
    assert_eq!(SHORTEST_QUIET, Duration::from_secs(120));
    assert_eq!(Pressure::Critical.answer().agents_quiet_for, Some(SHORTEST_QUIET), "one number, not two");
}

#[test]
fn the_number_of_agents_kept_awake_is_six_at_sixteen_gigabytes_and_grows_with_the_memory_between_four_and_twenty_four() {
    const GIB: u64 = 1 << 30;
    assert_eq!(limit_for(Some(16 * GIB)), 6, "where it starts");
    assert_eq!(limit_for(None), 6, "a computer that does not say has the start");
    assert_eq!(limit_for(Some(0)), 6, "and so has one that says nothing useful");
    assert_eq!(limit_for(Some(8 * GIB)), 4, "never fewer than four");
    assert_eq!(limit_for(Some(18 * GIB)), 6);
    assert_eq!(limit_for(Some(32 * GIB)), 12);
    assert_eq!(limit_for(Some(64 * GIB)), 24);
    assert_eq!(limit_for(Some(512 * GIB)), 24, "never more than twenty-four");
    assert_eq!(limit_for(Some(u64::MAX)), 24, "a number too big for the sum is the most");
    // A test is told no memory, so the number it sees is the start on every computer.
    assert_eq!(awake_limit(), 6);
}

#[test]
fn the_memory_of_a_linux_computer_is_its_total_line_in_bytes() {
    assert_eq!(mem_total("MemTotal:       16000000 kB\nMemFree:  1 kB\n"), Some(16_000_000 * 1024));
    assert_eq!(mem_total("MemFree: 12 kB\nMemTotal: 7 kB\n"), Some(7 * 1024), "the line is found wherever it stands");
    assert_eq!(mem_total("MemFree: 12 kB\n"), None);
    assert_eq!(mem_total("MemTotal: lots kB\n"), None);
    assert_eq!(mem_total("MemTotal:\n"), None);
}
