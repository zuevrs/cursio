//! The lines that install an agent, with the control that types each into a new shell tab (build31, ob2): the control of each line has a
//! name that the scripts know, a press asks the window for that line, whole and only that, and the controls are stops of the Tab key as
//! the card's other buttons are. Cursio runs nothing: what is asked is that a line be typed.

use super::*;
use gpui_kit::Keystroke;

/// The name of the control of an agent's line. These are the names that a script clicks (`ctl agent-install-terminal-codex`).
/// Mended to the new fact (fix164, t8): the control was `first-tab-install-ID` and said `Run in a new terminal tab`; it is now `Install in a terminal`
/// and has the one name that the same button has on the Agents page and in the Thread's band. The name of the box that holds the agent's name over
/// its line (`first-tab-install-name-ID`) is not a control and is unchanged.
fn control(agent: Agent) -> &'static str {
    match agent {
        Agent::Claude => "agent-install-terminal-claude-code",
        Agent::Codex => "agent-install-terminal-codex",
        Agent::Gemini => "agent-install-terminal-gemini-cli",
        Agent::Cursor => "agent-install-terminal-cursor-agent",
        // Added with the line that Grok's card has since 2026-11-19 (`vendors::grok_tune_tests`); the name is the one the Agents page and the Thread's band give it. Mended to the new fact: the
        // name is made from the card's name, which is Grok Build now.
        Agent::Grok => "agent-install-terminal-grok-build",
        Agent::OpenCode => "agent-install-terminal-opencode",
        Agent::Pi => "agent-install-terminal-pi",
        Agent::Omp => "agent-install-terminal-omp",
        // Mended to the new fact (the card of Droid): it has a card and no named constant, so it is found by its word.
        other if other.word() == "droid" => "agent-install-terminal-droid",
        // The twelfth card has no constant of its own among the names of `Agent` (the nine that have were there first): it is known by its card.
        _ if agent.id() == crate::vendors::VendorId::Antigravity => "agent-install-terminal-antigravity",
        // Devin CLI (its card): the agents that were named first are constants of `Agent`, and the ones that came with a card are told by their card.
        other if other == Agent::from(crate::vendors::VendorId::Devin) => "agent-install-terminal-devin",
        // Added with the lines that the cards of dsh and Hermes Agent have since the real look of 2026-11-21 (item 4): the name is the slug of the card's name, as the Agents page and the Thread's band give it.
        Agent::Dsh => "agent-install-terminal-dsh",
        other if other == Agent::from(crate::vendors::VendorId::Hermes) => "agent-install-terminal-hermes-agent",
        _ => panic!("{agent:?} has no install line"),
    }
}

#[gpui_kit::test]
fn each_install_line_has_a_control_that_asks_for_that_line_to_be_typed_in_a_new_tab_and_nothing_more(cx: &mut TestAppContext) {
    let (home, places) = home_of("install-controls");
    let (_guard, handle, view) = welcome_window(cx, none_found(), Some(places), WIDE);
    let (heard, _listening) = listen(cx, &view);
    let lines = crate::testkit::firstrun::install_lines();
    // Eleven agents have a line that is known on a Mac and Linux (mended to the new fact, with the cards of Droid, Antigravity and Devin, below): Codex and OpenCode have a native build on Windows and their cards give the npm line (`vendors::windows`, `build228` t1b). Mended to the
    // new fact (build264, item 1): on Windows Cursor Agent has none (its card has a line for a Unix shell only, and says where to look), so there seven have a line, and the
    // row of Cursor Agent has its words in the box and no control. Mended again to a deliberate change (2026-11-19): Grok's card has the npm line of its registry entry, which was
    // seven and six before; its card says nothing of Windows, so its line is shown there as it stands.
    // Mended to the new fact (the card of Droid): its card has a line for a Unix shell and, on Windows, words and no line (as Cursor Agent's has), so nine have a line and, on Windows, still seven.
    // Mended to the new fact (the Antigravity pack, item 4): the twelfth card holds the installer line of a Unix shell too, so ten agents have a line on a Mac and Linux; on Windows it is not shown and the card
    // names its page, as Cursor Agent's does, so there it stays seven.
    // Mended again (the card of Devin CLI): both lines of Devin are for a Unix shell and its card says where to look on Windows, as Cursor Agent's does, so it is the eleventh agent with a line off Windows and
    // none on it.
    // Mended to the new fact (the real look of 2026-11-21, item 4): the last two cards that had no line have one, so all thirteen agents have a line on a Mac and Linux; dsh's is the npm line of its package, which a
    // PC is shown as it stands (so eight there), and Hermes Agent's is `curl ... | bash`, which its installer refuses on Windows, where its card says where its other installer is, as Cursor Agent's does.
    assert_eq!(lines.len(), if cfg!(windows) { 8 } else { 13 }, "the agents that have a line that is known: {lines:?}");

    // The controls wait for the press-down that shows the lines, as the lines do.
    for (agent, _) in &lines {
        assert!(!is_drawn(cx, handle, control(*agent)), "{agent:?}");
    }
    click(cx, handle, &view, "first-tab-install");
    for (agent, _) in &lines {
        assert!(is_drawn(cx, handle, control(*agent)), "{agent:?}: {:?}", drawn(cx, handle));
    }

    // A press on each asks for its own line, whole: the first press asks for the first and nothing else. Mended to the new fact (b4741): the ask names the agent as well
    // (`Install(agent, line)`, it was `TypeInNewTab(line)`), for the window brings the card back when the program that is run in that tab ends.
    for (agent, line) in &lines {
        click(cx, handle, &view, control(*agent));
        assert_eq!(heard.borrow().last(), Some(&Heard::Install(*agent, (*line).to_string())), "{agent:?}");
    }
    let heard = std::mem::take(&mut *heard.borrow_mut());
    let asked: Vec<Heard> = lines.iter().map(|(agent, line)| Heard::Install(*agent, (*line).to_string())).collect();
    assert_eq!(heard, asked, "one ask for each press, and no Continue, no sign-in");

    // The card itself wrote nothing, started nothing and copied nothing: only the window can type a line, and it leaves the Return.
    let left: Vec<String> = std::fs::read_dir(&home).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert_eq!(left, ["library"], "{left:?}");
    finish(&home);
}

/// Where the keyboard is after each press of Tab, from the card itself, until it comes back to a stop that it had: how many stops the Tab
/// key goes through.
fn stops_of_tab(cx: &mut TestAppContext, handle: AnyWindowHandle, view: &Entity<WelcomeView>) -> usize {
    let held = cx.update(|cx| view.read(cx).focus.clone());
    cx.update_window(handle, |_, window, cx| {
        window.focus(&held, cx);
        window.render_frame(cx);
        window.render_frame(cx);
    })
    .expect("the window is open");
    let mut seen: Vec<gpui_kit::FocusHandle> = Vec::new();
    for _ in 0..40 {
        let at = cx
            .update_window(handle, |_, window, cx| {
                window.dispatch_keystroke(Keystroke::parse("tab").expect("a keystroke"), cx);
                window.render_frame(cx);
                window.render_frame(cx);
                window.focused(cx)
            })
            .expect("the window is open")
            .expect("the keyboard is somewhere in the card");
        if seen.contains(&at) {
            break;
        }
        seen.push(at);
    }
    seen.len()
}

#[gpui_kit::test]
fn the_controls_of_the_install_lines_are_stops_of_the_tab_key_one_for_each_line(cx: &mut TestAppContext) {
    let (_guard, handle, view) = welcome_window(cx, none_found(), None, WIDE);
    // Show how to install and Continue are the card's stops while the lines are away.
    let without = stops_of_tab(cx, handle, &view);
    assert_eq!(without, 2, "Show how to install and Continue");
    click(cx, handle, &view, "first-tab-install");
    let with = stops_of_tab(cx, handle, &view);
    assert_eq!(with - without, crate::testkit::firstrun::install_lines().len(), "each line's control is a stop of its own: {without} stops, then {with}");
}

/// The name of the box that holds the agent's name over its line.
fn name_of(agent: Agent) -> String {
    control(agent).replace("agent-install-terminal-", "first-tab-install-name-")
}

#[gpui_kit::test]
fn in_a_narrow_card_each_line_is_read_whole_with_the_name_uncut_and_its_control_is_inside_the_window(cx: &mut TestAppContext) {
    let lines = crate::testkit::firstrun::install_lines();
    let mut names: Vec<(f32, Vec<f32>)> = Vec::new();
    for width in [720.0, 360.0, 300.0] {
        let (_guard, handle, view) = welcome_window(cx, none_found(), None, (width, 760.0));
        click(cx, handle, &view, "first-tab-install");
        let spots = spots(cx, handle);
        for (agent, _) in &lines {
            let [x, _, w, _] = spots[control(*agent)];
            assert!(x >= 0.0 && x + w <= width + 0.5, "{agent:?} at {width}: the control is at {x}, {w} wide, in a window {width} wide");
        }
        // The controls come one under another, in the order of the lines.
        let tops: Vec<f32> = lines.iter().map(|(agent, _)| spots[control(*agent)][1]).collect();
        assert!(tops.windows(2).all(|pair| pair[0] < pair[1]), "{tops:?}");
        names.push((width, lines.iter().map(|(agent, _)| spots[name_of(*agent).as_str()][2]).collect()));
        drop(view);
    }
    // A name is as wide in a narrow card as it is where there is room: the row wraps and the name is never cut ("Claud..." at 300 pt).
    let (_, whole) = names[0].clone();
    for (width, seen) in &names[1..] {
        for (((agent, _), seen), whole) in lines.iter().zip(seen).zip(&whole) {
            assert!((seen - whole).abs() < 0.6, "{agent:?} at {width}: the name is {seen} wide, and {whole} where there is room");
        }
    }
}
