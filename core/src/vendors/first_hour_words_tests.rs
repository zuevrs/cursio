//! What a PC is shown to get an agent, and what it is told of Node.js (`build264`): the first screen and the band of a Thread that is not installed show the
//! line that a PowerShell can run, or, where no line has been proved for Windows, words that say where to look, and never a line that was made up. Each
//! function here takes the system as a value, so that these tests read the Windows shape on every system.

use super::VendorId;
use super::first_hour::InstallWay;
use super::windows::install_for;
use crate::firstrun::{GetIt, get_it_for};
use crate::welcome::Agent;

fn names(lines: &[InstallWay]) -> Vec<(&'static str, &'static str)> {
    lines.iter().map(|way| (way.label, way.line)).collect()
}

/// The first of the two things a PC was shown wrongly: the first line of Claude Code's card is `curl ... | bash` and the only line of Cursor Agent's is the same,
/// and a PowerShell can run neither. Claude Code is shown its npm line (its card has it); Cursor Agent has no line that anyone here has proved for Windows, so it
/// is shown where its page is and the word that says to look there. Another system is shown the cards as they were.
#[test]
fn a_pc_is_shown_the_npm_line_of_claude_code_and_the_page_of_cursor_agent_never_a_line_for_a_unix_shell() {
    let claude = VendorId::Claude.spec();
    assert_eq!(names(install_for(claude, true)), [("npm", "npm install -g @anthropic-ai/claude-code")], "Windows: the npm line and no other");
    assert_eq!(get_it_for(Agent::Claude, true), Some(GetIt::Line("npm install -g @anthropic-ai/claude-code")), "the first screen and the band of a Thread read this");
    assert!(names(claude.install).contains(&("npm", "npm install -g @anthropic-ai/claude-code")), "it is a line the card holds, word for word");
    assert_eq!(names(install_for(claude, false)), names(claude.install), "another system: the card as it was");
    assert_eq!(get_it_for(Agent::Claude, false), Some(GetIt::Line(claude.install[0].line)), "another system: the first line of the card, as ever");

    let cursor = VendorId::Cursor.spec();
    assert!(install_for(cursor, true).is_empty(), "no line that nobody here has proved for Windows: {:?}", names(install_for(cursor, true)));
    let words = cursor.windows.words().expect("a card that has no line for Windows has words that say where to look");
    assert_eq!(get_it_for(Agent::Cursor, true), Some(GetIt::Words(words)), "the first screen and the band of a Thread are given the words");
    assert_eq!(names(install_for(cursor, false)), names(cursor.install), "another system: the card as it was");
    assert_eq!(get_it_for(Agent::Cursor, false), Some(GetIt::Line(cursor.install[0].line)), "another system: its line");

    // Mended to the new fact (the real look of 2026-11-21): this list of the agents that have no way anywhere, shown nothing on either system, is empty. Grok left it on 2026-11-19, when its card
    // named the npm package (`grok_tune_tests` says which line it is shown); dsh and Hermes Agent were the last two and have a line now. dsh's is the npm line of its package and a PC is shown it as
    // it stands, as for Grok and pi (npm runs there); Hermes Agent's is `curl ... | bash`, which its installer refuses on Windows, so there a PC is given words that say where its other installer
    // is and no line.
    let dsh = VendorId::Dsh.spec();
    assert_eq!(get_it_for(Agent::Dsh, false), Some(GetIt::Line("npm install -g @deepseek-ai/dsh")));
    assert_eq!(get_it_for(Agent::Dsh, true), Some(GetIt::Line("npm install -g @deepseek-ai/dsh")), "the one line of dsh is npm's, which a PC runs too");
    assert_eq!(names(install_for(dsh, true)), names(dsh.install));
    let hermes = VendorId::Hermes.spec();
    assert_eq!(get_it_for(Agent::from(VendorId::Hermes), false), Some(GetIt::Line("curl -fsSL https://hermes-agent.nousresearch.com/install.sh | bash")));
    let words = hermes.windows.words().expect("Hermes Agent's card says where its installer for Windows is");
    assert_eq!(get_it_for(Agent::from(VendorId::Hermes), true), Some(GetIt::Words(words)), "a PC is given the words and not the line of a Unix shell");
}

/// The words of Cursor Agent say where its page is (the one the Agents page gives it) and the word that says to look there; they hold nothing that could be run
/// or typed, and no way that has not been proved.
#[test]
fn the_words_of_cursor_agent_name_its_page_and_say_to_look_there_and_hold_nothing_to_run() {
    let words = VendorId::Cursor.spec().windows.words().expect("words");
    let page = crate::catalogue::builtin().into_iter().find(|entry| entry.name == "Cursor Agent").expect("Cursor Agent is on the Agents page").homepage;
    assert!(!page.is_empty() && words.contains(&page), "the page is the homepage of the Agents page ({page}): {words:?}");
    assert_eq!(words.matches("://").count(), 1, "one address: {words:?}");
    assert!(words.starts_with("Look at") && words.contains("Windows"), "it says to look there, and that it is for Windows: {words:?}");
    for command in ["curl", "irm ", "iex", "|", "&&", "bash", "powershell", "winget", "npm", "scoop"] {
        assert!(!words.to_lowercase().contains(command), "no way that nobody here has proved: {command} in {words:?}");
    }
}

/// Item 2: the Thread of Claude Code, Codex and pi starts an npm adapter with `node`, and only the card of pi said that Node.js is needed. The cards of the other two
/// say it in what they say of what is needed, and the row of each of the three on the Agents page says it once, in one plain sentence; no other card or row does.
#[test]
fn the_cards_and_rows_of_claude_code_codex_and_pi_say_the_thread_needs_node_js_once_in_one_plain_sentence_and_no_other_does() {
    let sentence = crate::catalogue::NODE_NEEDED;
    assert!(sentence.contains("Node.js") && sentence.ends_with('.') && !sentence.trim_end_matches('.').contains(". "), "ONE plain sentence: {sentence:?}");
    let page = crate::catalogue::builtin();
    let mut through_node = Vec::new();
    for id in VendorId::ALL {
        let spec = id.spec();
        let starts_with_node = crate::agents_health::adapter_of(spec).is_some();
        assert_eq!(spec.windows.needs.is_some_and(|needs| needs.contains("Node.js")), starts_with_node, "{id:?}: the card says what it needs: {:?}", spec.windows.needs);
        let Some(entry) = page.iter().find(|entry| entry.name == spec.display_name) else {
            assert!(!starts_with_node, "{id:?} has an adapter and is not on the Agents page");
            continue;
        };
        assert_eq!(entry.notes.matches(sentence).count(), usize::from(starts_with_node), "{id:?}: the note of its row: {:?}", entry.notes);
        if starts_with_node {
            through_node.push(id);
        }
    }
    assert_eq!(through_node.len(), 3, "{through_node:?}");
    for id in [VendorId::Claude, VendorId::Codex, VendorId::Pi] {
        assert!(through_node.contains(&id), "{id:?}: its Thread starts an npm adapter");
    }
}

/// dsh is a Node program, and its release 0.2.3-alpha.2 runs on Node 24.22.3 or later within 24.x, or 26.13.1 or later; its npm line says no Node, so a person with an older one met dsh's own
/// refusal under `Details` of the ended band. The card holds ONE plain sentence for the line (the `note` of its way) that the first screen, the band and the Agents page put under it, on every system
/// that is shown the line.
#[test]
fn the_npm_line_of_dsh_has_one_plain_sentence_under_it_that_names_both_nodes() {
    let note = crate::firstrun::install_note_for(Agent::Dsh, false).expect("dsh's card says which Node its npm line needs");
    assert!(note.contains("24.22.3") && note.contains("26.13.1"), "both numbers: {note:?}");
    assert!(note.ends_with('.') && !note.trim_end_matches('.').contains(". "), "ONE plain sentence: {note:?}");
    assert_eq!(crate::firstrun::install_note_for(Agent::Dsh, true), Some(note), "a PC is shown the same npm line, so it is told the same");
    assert!(matches!(get_it_for(Agent::Dsh, false), Some(GetIt::Line(line)) if line.starts_with("npm ")), "the sentence is about the npm line");
}

/// What a line needs on the computer, by its command: an npm line a Node.js (which brings npm), a bun line a Bun. Any other first word (`curl`, `brew`) needs nothing that a card's sentence could name.
fn needs_of(line: &str) -> Option<&'static str> {
    match line.split_whitespace().next()? {
        "npm" => Some("Node"),
        "bun" => Some("Bun"),
        _ => None,
    }
}

/// b4740: omp's `bun install -g` line said nothing of the Bun it runs on (omp ends at once with its own refusal under 1.4.4), and the npm lines of Codex, pi, Gemini CLI and Grok said nothing of Node.js
/// (a computer with no Node.js has no npm), where dsh's card said it. b4944: the sentence is the `note` of a WAY, not of the card's first line, so the second way of Claude Code and of OpenCode (npm, on a
/// Mac, where the Agents page lists it under the `curl` line) says Node.js too. The rule is about EVERY way a card holds: where a way is npm's or bun's it has ONE plain sentence that names Node or Bun,
/// and where it is a `curl` or a `brew` line it has none. What a card says is the card's own words (a version only where the card keeps one: pi's `needs`, omp's refusal, dsh's release), so this rule reads
/// the cards and pins no sentence.
#[test]
fn every_install_way_that_runs_on_node_or_bun_has_one_plain_sentence_beside_it_and_no_other_way_has_one() {
    for id in VendorId::ALL {
        let agent = Agent::from(id);
        for way in id.spec().install {
            let note = crate::firstrun::install_note_of_line(agent, way.line);
            match (needs_of(way.line), note) {
                (Some(runtime), Some(note)) => {
                    assert!(note.contains(runtime), "{id:?}: the sentence names what {:?} runs on ({runtime}): {note:?}", way.line);
                    assert!(note.ends_with('.') && !note.trim_end_matches('.').contains(". "), "{id:?}: ONE plain sentence: {note:?}");
                }
                (None, None) => {}
                (needs, note) => panic!("{id:?}: the way {:?} needs {needs:?} and the card says {note:?}", way.line),
            }
        }
        // The first screen and the band of a Thread put the sentence of the FIRST way on the system beside the one line they show; no line shown, no sentence.
        for windows in [false, true] {
            let first = install_for(id.spec(), windows).first().map(|way| way.line);
            let expected = first.and_then(|line| crate::firstrun::install_note_of_line(agent, line));
            assert_eq!(crate::firstrun::install_note_for(agent, windows), expected, "{id:?}, windows {windows}: the sentence of the first way ({first:?}), and none where no line is shown");
        }
    }
    // The Agents page lists every way of a card (`catalogue::builtin` holds them), and puts under each the sentence of THAT way: a hint that is npm's carries Node.js whether it stands first or second.
    for entry in crate::catalogue::builtin() {
        let Some(id) = VendorId::ALL.into_iter().find(|id| id.spec().display_name == entry.name) else { continue };
        for hint in &entry.how_to_install {
            let said = crate::firstrun::install_note_of_line(Agent::from(id), &hint.command);
            let runs_on = id.spec().install.iter().any(|way| way.line == hint.command && needs_of(way.line).is_some());
            assert_eq!(said.is_some(), runs_on, "{}: the Agents page's line {:?} says what it needs exactly where it runs on node or bun: {said:?}", entry.name, hint.command);
        }
    }
    // Claude Code and OpenCode: the first line on a Mac is a `curl ... | bash` (nothing is said of it), the only line on a PC is npm's (Node.js is said), and the second way on a Mac is npm's, which says it too
    // (b4944: it said nothing before, wherever it was shown).
    for agent in [Agent::Claude, Agent::OpenCode] {
        assert_eq!(crate::firstrun::install_note_for(agent, false), None, "{agent:?}: a Mac is shown a curl line first, which needs nothing said");
        assert!(crate::firstrun::install_note_for(agent, true).is_some_and(|note| note.contains("Node")), "{agent:?}: a PC is shown an npm line, and is told what it needs");
        let npm = agent.spec().install.iter().find(|way| way.label == "npm").unwrap_or_else(|| panic!("{agent:?} has an npm way"));
        assert!(crate::firstrun::install_note_of_line(agent, npm.line).is_some_and(|note| note.contains("Node")), "{agent:?}: its npm way says Node.js on a Mac as the second line");
        let curl = agent.spec().install.iter().find(|way| way.label == "curl").unwrap_or_else(|| panic!("{agent:?} has a curl way"));
        assert_eq!(crate::firstrun::install_note_of_line(agent, curl.line), None, "{agent:?}: its curl way needs nothing said");
    }
    // The five that were named, by what they run on.
    for (agent, runtime) in [(Agent::Omp, "Bun"), (Agent::Codex, "Node"), (Agent::Pi, "Node"), (Agent::Gemini, "Node"), (Agent::Grok, "Node"), (Agent::Dsh, "Node")] {
        let note = crate::firstrun::install_note_for(agent, false).unwrap_or_else(|| panic!("{agent:?} has its sentence"));
        assert!(note.contains(runtime), "{agent:?}: {note:?}");
    }
}
