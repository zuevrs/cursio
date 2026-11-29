//! Control and C in the card of a side question (b4310). On a Mac the copy is Command and C, and Control and C only stops the answer that is on its way. On a PC Control and C is
//! the copy, so a person who selects a sentence of the answer (or of what is typed in the field) and presses it means to take it, and it must not end the answer they are reading;
//! with nothing selected it stops the answer, as it does on a Mac.

/// What the key does in the card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ControlC {
    /// The words that are selected are copied: the key goes on to the copy that the field and the rows have, and nothing is stopped.
    Copy,
    /// The answer that is on its way is ended.
    Stop,
}

/// What Control and C does: `pc` is whether Control is the key of the copy (`keymap::windows::windows_keys`), `selected` whether words are selected in the card, in its
/// rows or in its field. Said with both as arguments so that one test says every case.
pub(super) fn control_c(pc: bool, selected: bool) -> ControlC {
    if pc && selected { ControlC::Copy } else { ControlC::Stop }
}
