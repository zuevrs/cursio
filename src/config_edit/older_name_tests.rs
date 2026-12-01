//! A key that the reader reads under an older name too (`min_contrast` for `terminal.terminal_min_contrast`): the row of Settings that writes the key takes the older name out of the file with it.
//! Both names in one table are the key given twice, which the reader refuses, and a change that leaves a file that is not read is not made: the switch of the row would never move.

use super::*;

#[test]
fn the_switch_of_the_contrast_floor_of_a_pane_moves_in_a_file_that_has_the_key_under_its_older_name() {
    for before in ["[terminal]\nmin_contrast = false\n", "[terminal]\nscrollback = 5000\nmin_contrast = true\n"] {
        for on in [true, false] {
            let after = apply(before, &Pick::TerminalMinContrast(on).changes()).unwrap_or_else(|why| panic!("{before:?} to {on}: {why}"));
            let read = Config::parse(&after).unwrap();
            assert_eq!(read.terminal.terminal_min_contrast, on, "{after}");
            assert_eq!(read.terminal.scrollback, Config::parse(before).unwrap().terminal.scrollback, "what else the table says stays: {after}");
            assert!(!after.lines().any(|line| line.starts_with("min_contrast")), "the older name is out of the file: {after}");
        }
    }
}
