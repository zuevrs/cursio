//! When a sign-in is over, as plain values: what is in front of the tab, how far the sign-in has got, and what the banner says of it.

use super::*;

const IN_FRONT: [Seen; 2] = [Seen::Front(Front::Shell), Seen::Front(Front::Program)];

#[test]
fn the_shell_saying_that_its_command_is_over_is_the_end_even_where_no_program_was_seen_in_front() {
    // A line that ended between two looks at the front, or a pipe whose first program ended while the rest went on (`curl … | bash`), is never seen: the shell's word is the end.
    for course in [Course::Starting, Course::Running, Course::Over] {
        assert_eq!(course.after(Seen::Command), Course::Over, "{course:?}");
    }
}

#[test]
fn a_shell_that_has_not_yet_been_followed_by_a_program_is_not_the_end() {
    // The tab's shell is still starting, and its line is typed after it is ready: a shell in front first is not a program that ended.
    assert_eq!(Course::Starting.after(Seen::Front(Front::Shell)), Course::Starting);
    assert_eq!(Course::Starting.after(Seen::Front(Front::Program)), Course::Running);
    assert_eq!(Course::Running.after(Seen::Front(Front::Program)), Course::Running);
}

#[test]
fn the_shell_coming_back_in_front_after_the_program_is_the_end() {
    assert_eq!(Course::Running.after(Seen::Front(Front::Shell)), Course::Over);
    // The whole way, as a sign-in goes: the shell, the program, the shell again.
    let course = [Front::Shell, Front::Shell, Front::Program, Front::Program, Front::Shell]
        .into_iter()
        .fold((Course::Starting, vec![]), |(course, mut seen), front| {
            let next = course.after(Seen::Front(front));
            seen.push(next);
            (next, seen)
        })
        .1;
    assert_eq!(course, [Course::Starting, Course::Starting, Course::Running, Course::Running, Course::Over]);
}

#[test]
fn the_end_of_the_pane_is_the_end_wherever_the_sign_in_was() {
    for course in [Course::Starting, Course::Running, Course::Over] {
        assert_eq!(course.after(Seen::Ended), Course::Over, "{course:?}");
    }
}

#[test]
fn a_sign_in_that_is_over_stays_over_so_that_it_comes_back_once() {
    for seen in IN_FRONT.into_iter().chain([Seen::Command, Seen::Ended]) {
        assert_eq!(Course::Over.after(seen), Course::Over, "{seen:?}");
    }
}

#[test]
fn what_is_in_front_is_a_program_unless_it_is_a_shell() {
    for shell in ["zsh", "-zsh", "bash", "fish", "sh", "login"] {
        assert_eq!(Front::of(shell), Front::Shell, "{shell}");
    }
    // A sign-in program may be the agent's own, an interpreter or a stand-in that waits: all that is not a shell is a program.
    for program in ["claude", "codex", "node", "python3", "sleep", "perl"] {
        assert_eq!(Front::of(program), Front::Program, "{program}");
    }
}

#[test]
fn the_banner_says_what_now_happens_and_no_longer_sends_the_person_to_the_palette() {
    // The first screen comes back by itself, so nothing says to go and find it.
    for &agent in Agent::all() {
        let note = crate::firstrun::sign_in_note(agent);
        assert!(note.contains("comes back"), "{agent:?}: {note}");
        assert!(!note.contains("Set Up Agents") && !note.contains("palette"), "{agent:?}: {note}");
    }
    // Mended to the new fact (every card has a line of its own in `firstrun::own_sign_in_note`, so no card is told the general words that these three were told): an agent with a command that
    // ends still says that the card comes back WHEN IT IS DONE, and Claude Code and Codex say that nobody has seen how their sign-in asks, in words.
    assert_eq!(
        crate::firstrun::sign_in_note(Agent::Claude),
        "Go through what it asks there; Cursio has not seen this sign-in yet. This card comes back when it is done."
    );
    assert_eq!(crate::firstrun::sign_in_note(Agent::Codex), crate::firstrun::sign_in_note(Agent::Claude));
    // Grok has a command for it since its card says `grok login` (2026-11-19: mended to that deliberate change, it asked on its first screen before), and its enterprise page says that the command
    // opens the browser (mended again on 2026-11-20 to say so: it was told what Claude Code is told). Mended once more to the new fact: its card sends the sign-in of a Thread to a terminal
    // (`SignInRoute::AtTerminal`), because the page may end in a code to paste, so the note says what to do on its own screen, in the words of Settings and of the Thread's card.
    // Mended to the new fact: the agent is named Grok Build now, and the note says the name its card has.
    assert_eq!(
        crate::firstrun::sign_in_note(Agent::Grok),
        "Opens Grok Build\u{2019}s own screen: sign in there, paste the code from the browser if it asks. This card comes back when it is done."
    );
    // The two that sign in inside the agent and the one that asks on its first screen keep their own first sentence; Gemini CLI, which asked on its first screen too, is one of the four that say what to do
    // on the agent's own screen now (mended to the same fact as Grok's). Mended to the new fact (b4745, b4746): all of these programs go on after the sign-in, so the notes say that it is quit (the first words of the
    // note are what the pin keeps, no more), and Gemini CLI's says what its screen asks and not `sign in there`.
    for agent in [Agent::Pi, Agent::Omp] {
        let note = crate::firstrun::sign_in_note(agent);
        assert!(note.starts_with("Type /login in it") && note.contains("then quit it"), "{agent:?}: {note}");
    }
    let dsh = crate::firstrun::sign_in_note(Agent::Dsh);
    assert!(dsh.starts_with("It asks how to sign in on its first screen") && dsh.contains("then quit it"), "{:?}: {dsh}", Agent::Dsh);
    assert!(crate::firstrun::sign_in_note(Agent::Gemini).starts_with("Opens Gemini CLI\u{2019}s own screen: "), "{:?}", Agent::Gemini);
}
