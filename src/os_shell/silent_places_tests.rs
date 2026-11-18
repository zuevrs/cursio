//! The places that `cursio doctor` says the hooks are silent for (b2461): the places that the line of a hook outside a pane cannot be written with (`hook_line_outside`), and no others. The
//! doctor asks `hook_places_refused`, which asks `plain_place` as the line does, so that what the line takes and what the doctor says cannot part.

use super::*;

const BIN: &str = r"C:\Users\me\AppData\Local\Programs\Cursio\cursio.exe";
const SOCKET: &str = r"C:\Users\me\AppData\Local\cursio\server.sock";

#[test]
fn a_place_is_refused_exactly_when_the_line_of_a_hook_outside_a_pane_is_not_written_with_it() {
    // A home with a mark that a shell reads for itself (`&` of cmd, `%`, `^`, `!`, `$`, a bracket, a semicolon), one that is not a drive's (a network folder), and the plain ones.
    for place in [
        BIN,
        SOCKET,
        r"C:\Users\Роман Иванов\AppData\Local\cursio\server.sock",
        r"C:\Users\A&B\AppData\Local\cursio\server.sock",
        r"C:\Users\100%\AppData\Local\cursio\server.sock",
        r"C:\Users\a^b\AppData\Local\cursio\server.sock",
        r"C:\Users\a!b\AppData\Local\cursio\server.sock",
        r"C:\Users\a$b\AppData\Local\cursio\server.sock",
        r"C:\Users\a;b\AppData\Local\cursio\server.sock",
        r"C:\Users\a(b)\AppData\Local\cursio\server.sock",
        r"\\server\share\me\cursio\server.sock",
    ] {
        let written = hook_line_outside("claude", BIN, place).is_some();
        assert_eq!(hook_places_refused(&[place]).is_empty(), written, "{place}: the doctor and the line say the same of a place");
        let written = hook_line_outside("claude", place, SOCKET).is_some();
        assert_eq!(hook_places_refused(&[place]).is_empty(), written, "{place}, as the program: the doctor and the line say the same of a place");
    }
}

#[test]
fn the_places_that_are_refused_are_given_back_as_they_were_given_and_none_where_all_are_written() {
    const MARKED: &str = r"C:\Users\A&B\AppData\Local\cursio\server.sock";
    assert!(hook_places_refused(&[BIN, SOCKET]).is_empty(), "a home of plain letters is written with");
    assert_eq!(hook_places_refused(&[BIN, MARKED]), [MARKED]);
    assert_eq!(hook_places_refused(&[MARKED, BIN]), [MARKED]);
    let both = r"C:\Users\A&B\AppData\Local\Programs\Cursio\cursio.exe";
    assert_eq!(hook_places_refused(&[both, MARKED]), [both, MARKED], "in the order that they were given");
    assert!(hook_line_outside("claude", both, MARKED).is_none(), "and the line is none for them");
    assert!(hook_places_refused(&[]).is_empty());
}
