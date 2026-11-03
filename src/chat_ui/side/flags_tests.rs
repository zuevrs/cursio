//! What holds a side to reading where its agent has no mode that does (`SideWay::flags`, `fix174`, t4): omp's two flags, and nobody else's.

use super::line::start_line;
use crate::vendors::VendorId;
use crate::vendors::power::{Level, asked_by};

#[test]
fn only_omps_side_carries_flags_and_they_are_the_two_that_take_its_tools_and_its_extensions_away() {
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let Some(way) = card.side else { continue };
        if vendor == VendorId::Omp {
            assert_eq!(way.flags, ["--no-tools", "--no-extensions"], "omp has no mode that only reads over its own protocol");
        } else {
            assert!(way.flags.is_empty(), "{}: a card that has a mode that only reads needs no flag to hold its side", card.key);
        }
    }
}

#[test]
fn the_line_of_an_omp_side_ends_with_its_flags_once_whatever_the_thread_was_started_with() {
    let card = VendorId::Omp.spec();
    let way = card.side.expect("omp has a way to a side");
    // The Thread was started with a flag the side needs too, and one that raises it above reading.
    let thread = "\"$CURSIO_BIN\" acp --name omp --omp-rpc --approve all -- omp --auto-approve --no-tools";
    let line = start_line(Some(thread), "s9", &way, card).expect("a line");
    // Mended to the new fact (fix176, `--name` is kept): the side keeps the name the Thread was started under, so the card of the side says
    // `omp` and not `omp rpc`; everything else of the line is as fix174 made it.
    assert_eq!(
        line,
        "\"$CURSIO_BIN\" acp --name omp --omp-rpc --approve ask --tools none --fork s9 --side mode=plan -- omp --no-tools --no-extensions"
    );
    assert!(matches!(asked_by(&line), Level::Safe | Level::Unknown), "{line}");
    // A plain Thread gets both.
    let plain = "\"$CURSIO_BIN\" acp --name omp --omp-rpc -- omp";
    assert!(start_line(Some(plain), "s9", &way, card).unwrap().ends_with(" -- omp --no-tools --no-extensions"));
}

#[test]
fn the_line_of_an_omp_side_never_types_the_folder_flag_it_is_put_in_when_the_line_runs() {
    // The flag that keeps omp in the home folder (`vendors::launch_folder`, fix181 t2) is put into the command by `cursio acp` when the side starts, where
    // the folder of the copy is known: the line of the card is the same for a side anywhere, so it never carries the flag, and it is never typed twice.
    let card = VendorId::Omp.spec();
    let way = card.side.expect("omp has a way to a side");
    let line = start_line(Some("\"$CURSIO_BIN\" acp --name omp --omp-rpc -- omp"), "s9", &way, card).expect("a line");
    assert!(!line.contains("--cwd"), "{line}");
}
