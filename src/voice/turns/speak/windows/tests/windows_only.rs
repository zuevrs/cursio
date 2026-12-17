//! The calls of SAPI that only Windows has: built here, and tried only as far as a test may go without touching the PC that runs it. No voice is listed, no output is opened and nothing is said; what is checked is
//! what the calls are made of. On a Mac this module is not built, for there is no SAPI to build it against; the plain parts of the voice are tried there by the other modules of these tests.

use super::super::WindowsVoice;
use super::super::engine::Engine;
use super::super::sapi::{SAY, SILENCE, Sapi};
use windows::Win32::Media::Speech::{SPF_ASYNC, SPF_IS_NOT_XML, SPF_IS_XML, SPF_PARSE_MASK, SPF_PURGEBEFORESPEAK};

fn is_an_engine<E: Engine>() {}

#[test]
fn the_voice_of_this_pc_is_built_on_sapi_as_an_engine() {
    is_an_engine::<Sapi>();
    let _system: fn() -> WindowsVoice = WindowsVoice::system;
}

#[test]
fn a_text_is_said_as_plain_text_without_waiting_and_in_the_place_of_what_was_queued() {
    assert_ne!(SAY & SPF_IS_NOT_XML.0 as u32, 0, "never read as markup");
    assert_eq!(SAY & SPF_IS_XML.0 as u32, 0);
    assert_eq!(SAY & SPF_PARSE_MASK.0 as u32, 0, "no tag of SAPI's own is looked for");
    assert_ne!(SAY & SPF_ASYNC.0 as u32, 0, "the call returns at once");
    assert_ne!(SAY & SPF_PURGEBEFORESPEAK.0 as u32, 0, "and a text replaces what was queued");
    assert_eq!(SILENCE, SPF_PURGEBEFORESPEAK.0 as u32, "silence is a purge and nothing else");
}
