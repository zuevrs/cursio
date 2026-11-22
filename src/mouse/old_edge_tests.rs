//! The old encoding of a mouse report (the one for a program that asked for clicks and did not ask for SGR) has one byte for each number, offset by 32, so the last column or row that
//! it can name is the 223rd (32 + 223 is the byte 255), and the one after it is told to nobody. The 223rd was left out with the ones that do not fit.

use super::*;

fn press(col: usize, row: usize, mode: TermMode) -> Option<Vec<u8>> {
    encode(Action::Press(Button::Left), col, row, &Modifiers::none(), mode)
}

#[test]
fn the_223rd_column_and_row_are_reported_in_the_old_encoding_and_the_ones_after_them_are_not() {
    let mode = TermMode::MOUSE_REPORT_CLICK;
    assert_eq!(press(222, 222, mode), Some(vec![0x1b, b'[', b'M', 32, 255, 255]), "the last cell that a byte can name");
    assert_eq!(press(222, 0, mode), Some(vec![0x1b, b'[', b'M', 32, 255, 33]), "the last column of the first row");
    assert_eq!(press(0, 222, mode), Some(vec![0x1b, b'[', b'M', 32, 33, 255]), "the last row of the first column");
    assert_eq!(press(221, 0, mode), Some(vec![0x1b, b'[', b'M', 32, 254, 33]), "the one before it was always reported");
    assert_eq!(press(223, 0, mode), None, "a column that a byte cannot name");
    assert_eq!(press(0, 223, mode), None, "a row that a byte cannot name");
}

#[test]
fn a_report_in_sgr_has_no_last_column() {
    let mode = TermMode::MOUSE_REPORT_CLICK | TermMode::SGR_MOUSE;
    assert_eq!(press(222, 222, mode), Some(b"\x1b[<0;223;223M".to_vec()));
    assert_eq!(press(5_000, 300, mode), Some(b"\x1b[<0;5001;301M".to_vec()));
}
