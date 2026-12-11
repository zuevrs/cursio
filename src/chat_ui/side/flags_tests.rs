//! What holds a side to reading where its agent has no mode that does (`SideWay::flags`, `fix174`, t4): omp's two flags and pi's allowlist, and nobody else's.

use super::line::start_line;
use crate::vendors::VendorId;
use crate::vendors::power::{Level, asked_by};

#[test]
fn only_omps_and_pis_sides_carry_flags_and_they_take_the_tools_away_or_name_the_ones_that_look() {
    for vendor in VendorId::ALL {
        let card = vendor.spec();
        let Some(way) = card.side else { continue };
        match vendor {
            VendorId::Omp => assert_eq!(way.flags, ["--no-tools", "--no-extensions"], "omp has no mode that only reads over its own protocol"),
            // Mended to the new fact, over the line: pi has no mode that only reads either, and its side is held by the one allowlist of the tools that look.
            VendorId::Pi => assert_eq!(way.flags, ["--tools", "read,grep,find,ls"], "pi has no mode that only reads over its own protocol"),
            _ => assert!(way.flags.is_empty(), "{}: a card that has a mode that only reads needs no flag to hold its side", card.key),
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

#[test]
fn the_line_of_a_pi_side_is_on_pis_own_protocol_and_ends_with_the_tools_that_look_whatever_the_thread_was_started_with() {
    let card = VendorId::Pi.spec();
    let way = card.side.expect("pi has a way to a side");
    // The Thread of the card has the adapter's own line: its side is started on pi's own protocol, the one that the allowlist is given to, and is held to reading by it.
    let thread = "\"$CURSIO_BIN\" acp --name pi -- npx -y pi-acp@0.0.35";
    let line = start_line(Some(thread), "s9", &way, card).expect("a line");
    assert_eq!(line, "\"$CURSIO_BIN\" acp --name pi --approve ask --tools none --fork s9 --side mode=plan -- pi --mode rpc --tools read,grep,find,ls");
    assert!(matches!(asked_by(&line), Level::Safe | Level::Unknown), "{line}");
    // The Thread was on pi's own protocol already, with a list of tools of its own in each of the ways to write one, or with the flag and no list: the side has the card's list, once, after the rest.
    for own in ["--tools bash,edit,write", "--tools=bash", "--tools read,bash", "--tools \"read,write\"", "--tools read,grep,find,ls", "--tools"] {
        let thread = format!("\"$CURSIO_BIN\" acp --name pi --tools all -- pi --mode rpc {own} --model x/y");
        let line = start_line(Some(&thread), "s9", &way, card).expect("a line");
        assert!(line.ends_with(" -- pi --mode rpc --model x/y --tools read,grep,find,ls"), "{own}: {line}");
        assert_eq!(line.matches("read,grep,find,ls").count(), 1, "{own}: {line}");
        assert!(!line.contains("bash") && !line.contains("write") && !line.contains("--tools all"), "{own}: {line}");
    }
    // A line that the person wrote is theirs: the adapter with a word of its own is not swapped for pi's protocol, and the allowlist is put after it all the same (the engine finds no mode and refuses the side in words).
    let own = "\"$CURSIO_BIN\" acp --name pi -- npx -y pi-acp@0.0.35 --verbose";
    let line = start_line(Some(own), "s9", &way, card).expect("a line");
    assert!(line.ends_with(" -- npx -y pi-acp@0.0.35 --verbose --tools read,grep,find,ls"), "{line}");
}
