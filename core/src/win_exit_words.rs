//! What Windows ends a program with when it crashes, is stopped from the keyboard or cannot be loaded, said in words that a person can look up (b2228). `ExitStatus::code` gives the 32 bits of
//! such a status as a negative number (`-1073741515`) that nobody can look up, and the system's own documents write it in hex (`0xC0000135`). The table and the function of the number are plain,
//! with nothing of the system in them, so that a test on any computer holds them: only Windows ends a program with such a status, and `acp::exit_words` asks here on Windows and nowhere else.

/// A status that Windows ended a program with (the top four bits `C` are an error, `8` a warning) as `0xC0000135, a library it needs was not found`: in hex, as the system's own documents write
/// it, and with its name where it has one. A status that has none here keeps its hex alone (`0xC0000374`): a number is never turned into a guess at what it meant. None for any other code, which is a
/// program's own (1, 2, 127, -1).
pub fn words(code: i32) -> Option<String> {
    // Each status with the signed number that `ExitStatus::code` gives for it, which is the one that a log shows: -1073741819, -1073741510, -1073741515, -1073741502, -1073740791, -1073741571.
    const NAMED: [(u32, &str); 6] = [
        (0xC000_0005, tr_const!("access violation")),
        (0xC000_013A, tr_const!("stopped with Ctrl-C")),
        (0xC000_0135, tr_const!("a library it needs was not found")),
        (0xC000_0142, tr_const!("a library it needs did not start")),
        // `__fastfail`: what the C runtime, the heap and Rust's own abort end a program with when it has found a fault in itself that it cannot go on after. The system names it `stack buffer overrun`,
        // which is only one of the faults that end this way.
        (0xC000_0409, tr_const!("it stopped itself after a fatal error")),
        (0xC000_00FD, tr_const!("stack overflow")),
    ];
    let status = code as u32;
    if !matches!(status >> 28, 0x8 | 0xC) {
        return None;
    }
    Some(match NAMED.iter().find(|(known, _)| *known == status) {
        Some(&(_, name)) => format!("0x{status:08X}, {}", tr!(name)),
        None => format!("0x{status:08X}"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_statuses_that_come_most_are_said_in_hex_and_words_and_one_that_is_not_known_is_never_guessed_at() {
        // The numbers that a log shows, as `ExitStatus::code` gives them.
        assert_eq!(words(-1073741819).as_deref(), Some("0xC0000005, access violation"));
        assert_eq!(words(-1073741515).as_deref(), Some("0xC0000135, a library it needs was not found"));
        assert_eq!(words(-1073741510).as_deref(), Some("0xC000013A, stopped with Ctrl-C"));
        // The rest of the table.
        assert_eq!(words(-1073741502).as_deref(), Some("0xC0000142, a library it needs did not start"));
        assert_eq!(words(-1073740791).as_deref(), Some("0xC0000409, it stopped itself after a fatal error"));
        assert_eq!(words(-1073741571).as_deref(), Some("0xC00000FD, stack overflow"));
        // A status with no name here (0xC0000374 is a heap that was found damaged) keeps its hex and is given no words of a guess, and so does a warning.
        assert_eq!(words(-1073740940).as_deref(), Some("0xC0000374"));
        assert_eq!(words(-2147483645).as_deref(), Some("0x80000003"));
        // What a program says of itself is no status, whatever its number.
        for code in [0, 1, 2, 3, 126, 127, 137, 255, -1, -2, i32::MAX] {
            assert_eq!(words(code), None, "{code}");
        }
    }
}
