//! An agent whose card says that Cursio sets nothing of its hooks up on this system (Hermes on Windows, `VendorHooks::refusal_here`) stands in no way that a head, a page or the first run's list answers
//! with a `Set up`: not when its folder is there, and not when Hermes is here and has made no folder yet; and an agent that is not here has no line at all, as it has none anywhere. The system is the
//! test's to give (`standing_found_where`), so every test runs on every system.

use super::*;
use crate::vendors::hermes_hooks::{refusal_on, standing_on};

fn hermes() -> Agent {
    Agent::from(crate::vendors::VendorId::Hermes)
}

#[test]
fn where_the_hooks_are_refused_an_agent_that_is_here_says_why_and_is_offered_nothing_and_one_that_is_not_has_no_line() {
    let why = refusal_on(true).expect("Windows has words for it");
    let folders = crate::testkit::scratch::Scratch::new("welcome_refused_folder");
    folders.create();
    std::fs::write(folders.join("config.yaml"), "model:\n  default: glm-5.3-flash\n").unwrap();
    let never_run = crate::testkit::scratch::Scratch::new("welcome_refused_never_run");
    for (what, folder) in [("a folder with its config", &*folders), ("no folder yet", &*never_run)] {
        let (hooked, _) = standing_on(true, folder);
        for used in [false, true] {
            let here = standing_found_where(true, hermes(), true, used, &hooked);
            assert_eq!(here, Standing::Trouble(why.to_string()), "{what}: Hermes is here, and what is said is why");
            assert!(!here.can_set_up(), "{what}: no `Set up` is offered where it is refused");
            assert_eq!(standing_found_where(true, hermes(), false, used, &hooked), Standing::Absent, "{what}: not here, no line");
        }
    }
}

#[test]
fn where_the_hooks_are_offered_the_standing_of_hermes_is_what_it_was() {
    let never_run = crate::testkit::scratch::Scratch::new("welcome_offered_never_run");
    let (hooked, _) = standing_on(false, &never_run);
    assert_eq!(hooked, Hooked::NotHere);
    assert_eq!(standing_found_where(false, hermes(), true, false, &hooked), Standing::Open, "the program and no folder yet: it can be set up once it has made its file");
    assert_eq!(standing_found_where(false, hermes(), false, false, &hooked), Standing::Absent, "neither the program nor the folder");
}
