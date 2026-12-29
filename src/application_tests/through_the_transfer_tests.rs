use crate::testkit::{install::hold_for_reading, scratch::names_in};
use crate::settings_transfer::apply::{self, Fault};
use crate::settings_transfer::fixtures_tests::{Place, doc_text};
use crate::settings_transfer::preview::Preview;
use std::time::{Duration, Instant};

const FIRST_FILE: &str = "# the first file\ntheme = \"dark\"\nui_scale = 100\nlocal_note = \"first\"\n";
const INCOMING: &str = "[appearance]\ntheme = \"nord\"\nui_scale = 110\n";
const LATER: &str = "[appearance]\ntheme = \"nord\"\nui_scale = 125\n";
const WAY_BACK: &str = "settings-transfer-undo.json";

fn preview(text: &str, place: &Place) -> Preview {
    Preview::build(&doc_text(text, "mac"), place.text().as_deref(), None).expect("the file is previewed")
}

/// A second transfer that is refused after its way back was kept, with the settings held so that the replacement waits and is then refused. `grab`: a program opens the new way back as soon as it is there, and holds it.
/// Gives what the transfer said, the way back of the first transfer, and what is kept now.
fn second_transfer_refused(grab: bool) -> (Result<apply::Applied, Fault>, String, Option<String>, Place) {
    let place = Place::new(Some(FIRST_FILE));
    apply::apply_in(&place.config, &place.data, &preview(INCOMING, &place)).expect("the first transfer is made");
    let record = place.data.join(WAY_BACK);
    let first = std::fs::read_to_string(&record).expect("the first transfer kept a way back");
    let later = preview(LATER, &place);
    let settings_held = hold_for_reading(&place.config);
    let watcher = grab.then(|| {
        let (record, first) = (record.clone(), first.clone());
        std::thread::spawn(move || {
            let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(30));
            loop {
                if std::fs::read_to_string(&record).is_ok_and(|now| now != first) {
                    return hold_for_reading(&record);
                }
                assert!(Instant::now() < until, "the transfer never kept a way back of its own");
                std::thread::sleep(Duration::from_millis(1));
            }
        })
    });
    let result = apply::apply_in(&place.config, &place.data, &later);
    let record_held = watcher.map(|watcher| watcher.join().expect("the program that holds the new way back saw it"));
    let kept = std::fs::read_to_string(&record).ok();
    drop((settings_held, record_held));
    (result, first, kept, place)
}

#[test]
fn a_second_transfer_that_is_refused_late_leaves_the_way_back_of_the_first_unless_a_program_has_the_new_one_open_and_then_it_says_so() {
    let (result, first, kept, place) = second_transfer_refused(false);
    let Err(Fault::Words(said)) = result else { panic!("a transfer that was refused is told in words: {result:?}") };
    assert!(said.contains("nothing was changed") && !said.contains("could not be taken away"), "{said}");
    assert_eq!(kept.as_deref(), Some(first.as_str()), "the way back of the first transfer is given back");
    assert_eq!(names_in(&place.data), [WAY_BACK]);
    let (result, first, kept, place) = second_transfer_refused(true);
    let Err(Fault::Words(said)) = result else { panic!("a transfer that was refused is told in words: {result:?}") };
    assert!(said.contains("nothing was changed") && said.contains("could not be taken away"), "the refusal says that what was kept for taking it back stays: {said}");
    assert_ne!(kept.as_deref(), Some(first.as_str()), "the way back of the first transfer is lost: what stays is the one of the transfer that was refused");
    assert!(apply::has_undo(&place.data), "and it is still there to be used");
}
