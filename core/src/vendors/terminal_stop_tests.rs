//! The keys of a Stop typed into an agent's own screen are the agent's fact (`VendorSpec::terminal_stop`): OpenCode only arms on its first
//! Escape and stops on a second 0.4 s later (found with a real OpenCode 1.19.0), every other agent ends its turn on one. Both the window
//! and the session server find the card from the program in the pane and from the name the agent's hooks gave (`terminal_stop_of`).

use super::*;
use std::time::Duration;

#[test]
fn opencode_is_stopped_by_two_escapes_a_gap_apart_and_every_other_agent_by_one() {
    for &vendor in all() {
        let stop = vendor.spec().terminal_stop();
        if vendor == VendorId::OpenCode {
            assert_eq!(stop, TerminalStop { presses: 2, gap_ms: 400 }, "the one gap measured with the real OpenCode");
            assert_eq!((stop.presses(), stop.gap()), (2, Duration::from_millis(400)));
        } else {
            assert_eq!(stop, TerminalStop::ONE, "{vendor:?}: one Escape ended its turn in the live check, so its card says nothing more");
            assert_eq!((stop.presses(), stop.gap()), (1, Duration::ZERO), "{vendor:?}");
        }
    }
}

#[test]
fn a_card_that_says_no_presses_is_pressed_once() {
    assert_eq!(TerminalStop { presses: 0, gap_ms: 400 }.presses(), 1, "a Stop is always at least one press");
    assert_eq!(TerminalStop::ONE.presses(), 1);
}

#[test]
fn the_card_is_found_from_the_program_in_the_pane() {
    for program in ["opencode", "/usr/local/bin/opencode", "OpenCode", "opencode --continue", "/Users/me/.opencode/bin/opencode", "opencode-acp"] {
        assert_eq!(terminal_stop_of(Some(program), None), opencode::TERMINAL_STOP, "{program}");
    }
}

#[test]
fn the_card_is_found_from_the_name_the_agents_hooks_gave_when_the_program_in_front_is_not_its_name() {
    for program in ["node", "bun", "python3", "fake_agent.py", "cursio"] {
        for said in ["opencode", "OpenCode", "open-code"] {
            assert_eq!(terminal_stop_of(Some(program), Some(said)), opencode::TERMINAL_STOP, "{program} said {said}");
        }
    }
    assert_eq!(terminal_stop_of(None, Some("opencode")), opencode::TERMINAL_STOP, "no program is known, the agent's word is");
}

#[test]
fn the_program_in_front_wins_over_what_an_agent_once_said() {
    assert_eq!(terminal_stop_of(Some("claude"), Some("opencode")), TerminalStop::ONE, "Claude Code is in front now: one Escape");
    assert_eq!(terminal_stop_of(Some("opencode"), Some("Claude Code")), opencode::TERMINAL_STOP, "OpenCode is in front: two");
}

#[test]
fn a_program_with_no_card_and_no_word_is_pressed_once() {
    assert_eq!(terminal_stop_of(None, None), TerminalStop::ONE);
    assert_eq!(terminal_stop_of(Some(""), Some("")), TerminalStop::ONE);
    assert_eq!(terminal_stop_of(Some("   "), Some("  ")), TerminalStop::ONE);
    assert_eq!(terminal_stop_of(Some("zsh"), None), TerminalStop::ONE);
    assert_eq!(terminal_stop_of(Some("python3"), Some("some other agent")), TerminalStop::ONE);
}

#[test]
fn every_other_agent_is_pressed_once_whether_it_is_found_by_its_program_or_by_its_word() {
    for &vendor in all().iter().filter(|vendor| **vendor != VendorId::OpenCode) {
        let spec = vendor.spec();
        for binary in spec.binaries {
            assert_eq!(terminal_stop_of(Some(binary), None), TerminalStop::ONE, "{vendor:?} program {binary}");
        }
        for word in [spec.key, spec.display_name, spec.chip_label] {
            assert_eq!(terminal_stop_of(Some("node"), Some(word)), TerminalStop::ONE, "{vendor:?} said {word}");
        }
    }
}
