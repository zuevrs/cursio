//! The install lines of an agent are ONE field of its card (`fix164`, A1: `VendorSpec::install`). The first screen, the Thread's band of an agent that
//! is not installed and the Agents page read that field and no table of their own, so they show the same lines in the same order, and a person who
//! finds a line in one of them finds it word for word in the others. Before it there were two tables, `firstrun::install_line` (one line for
//! each) and the page's `catalogue::META` (more lines, with a label), joined at run time.

use super::*;

/// What each card holds, word for word as the three places showed it before the field was made: the move changed no word and no order. The
/// label is the word that heads a line on the Agents page, which is the tool that runs it.
/// Mended to the new fact (the card of Droid): a tenth row, and the table said nine. Droid's one line is the installer that its catalogue row already gave.
const LINES: [(VendorId, &[(&str, &str)]); 13] = [
    (VendorId::Claude, &[("curl", "curl -fsSL https://claude.ai/install.sh | bash"), ("npm", "npm install -g @anthropic-ai/claude-code")]),
    (VendorId::Codex, &[("npm", "npm install -g @openai/codex")]),
    (VendorId::Gemini, &[("npm", "npm install -g @google/gemini-cli"), ("brew", "brew install gemini-cli")]),
    (VendorId::Cursor, &[("curl", "curl https://cursor.com/install -fsS | bash")]),
    // Mended to the new fact (OpenCode 2): the installer of the 2 line is the first line, as the vendor's pages give it, and the two that were the card's are the 1 line's, second and third.
    (
        VendorId::OpenCode,
        &[("curl", "curl -fsSL https://opencode.ai/v2/install | bash"), ("curl", "curl -fsSL https://opencode.ai/install | bash"), ("npm", "npm install -g opencode-ai")],
    ),
    (VendorId::Pi, &[("npm", "npm install -g @earendil-works/pi-coding-agent")]),
    (VendorId::Omp, &[("bun", "bun install -g @oh-my-pi/pi-coding-agent")]),
    // Mended to a deliberate change (2026-11-19): Grok's card names the npm package of the registry's entry (the program that its install gives is the `grok` that answered `initialize`).
    (VendorId::Grok, &[("npm", "npm install -g @xai-official/grok")]),
    // Mended to the new fact (the real look of 2026-11-21): dsh is the npm package `@deepseek-ai/dsh`, whose program is `dsh`, so its card holds the npm line (it held none, for no way was known to be right).
    (VendorId::Dsh, &[("npm", "npm install -g @deepseek-ai/dsh")]),
    (VendorId::Droid, &[("curl", "curl -fsSL https://app.factory.ai/cli | sh")]),
    // Mended to the new fact (the real look of 2026-11-21): Hermes Agent's installer is the script at its own address, which the line pipes to `bash` (and which refuses Windows, where the card says where
    // its other installer is, in words); the row said that the saved page of it names no line, so the card held none.
    (VendorId::Hermes, &[("curl", "curl -fsSL https://hermes-agent.nousresearch.com/install.sh | bash")]),
    // Antigravity, the twelfth card. Mended to the new fact (the Antigravity pack, item 4): the card holds the installer line that the real program was put on a Mac with
    // (a real probe of 2026-11-18). On Windows that line is not shown, and a sentence names the homepage in its place (`install_words`).
    (VendorId::Antigravity, &[("curl", "curl -fsSL https://antigravity.google/cli/install.sh | bash")]),
    // Its page of commands and its registry entry: the installer script that ends by asking for a login, and the Homebrew cask.
    (VendorId::Devin, &[("curl", "curl -fsSL https://cli.devin.ai/install.sh | bash"), ("brew", "brew install --cask devin-cli")]),
];

fn held(vendor: VendorId) -> Vec<(&'static str, &'static str)> {
    vendor.spec().install.iter().map(|way| (way.label, way.line)).collect()
}

/// The lines the places show on THIS system: the card's own, except that on Windows a card that names its line for it (`install_with`: the npm line of Claude Code
/// and of OpenCode, where their first line is for a Unix shell) shows that line only, one that says where to look in the place of a line (`install_words`: Cursor Agent,
/// Droid, Hermes Agent, Antigravity and Devin, whose cards have a line for a Unix shell only) is shown none, and so is one that says it has no native way (`NeedsWsl`, no card today)
/// (`windows::install_here`, `build180` t1, `build228` t1b, mended to the new fact by `build264` item 1: the pins below read this function, so they follow it).
/// A Mac and Linux show what `held` is.
fn shown_here(vendor: VendorId) -> Vec<(&'static str, &'static str)> {
    windows::install_here(vendor.spec()).iter().map(|way| (way.label, way.line)).collect()
}

#[test]
fn each_card_holds_the_lines_that_the_three_places_showed_before() {
    assert_eq!(LINES.len(), VendorId::ALL.len(), "every card is in the table");
    for (vendor, lines) in LINES {
        assert_eq!(held(vendor), lines, "{}", vendor.spec().display_name);
    }
}

#[test]
fn a_line_is_one_line_with_no_return_and_each_label_is_the_tool_that_runs_it() {
    for vendor in VendorId::ALL {
        let spec = vendor.spec();
        for (at, way) in spec.install.iter().enumerate() {
            assert!(!way.line.is_empty() && !way.line.contains(['\n', '\r']), "{}: {:?}", spec.display_name, way.line);
            assert_eq!(way.line, way.line.trim(), "{}: a line is typed whole, with no space at its ends", spec.display_name);
            assert_eq!(way.line.split_whitespace().next(), Some(way.label), "{}: the label is the first word of its line", spec.display_name);
            assert!(spec.install[at + 1..].iter().all(|later| later.line != way.line), "{}: {:?} is listed twice", spec.display_name, way.line);
        }
    }
}

#[test]
fn the_first_screen_and_the_agents_page_start_with_the_line_of_the_card_for_each_agent() {
    let page = crate::catalogue::builtin();
    for vendor in VendorId::ALL {
        let spec = vendor.spec();
        // The line the first screen shows is the first the card shows on this system: on Windows none for an agent with no native way (`shown_here`).
        let first = windows::install_here(spec).first().map(|way| way.line);
        assert_eq!(crate::firstrun::install_line(crate::welcome::Agent::from(vendor)), first, "{}: the first screen", spec.display_name);
        // The page lists the card's lines in the card's order, with the card's labels; an agent that has no line has none there either.
        match page.iter().find(|entry| entry.name == spec.display_name) {
            Some(entry) => {
                let shown: Vec<(&str, &str)> = entry.how_to_install.iter().map(|hint| (hint.label.as_str(), hint.command.as_str())).collect();
                assert_eq!(shown, shown_here(vendor), "{}: the Agents page", spec.display_name);
            }
            None => assert!(spec.install.is_empty(), "{} has lines and is not on the Agents page", spec.display_name),
        }
    }
}

#[test]
fn the_band_of_a_thread_whose_program_is_not_there_starts_with_the_line_of_the_card_by_its_name_and_by_its_command() {
    for vendor in VendorId::ALL {
        let spec = vendor.spec();
        // The band shows what the first screen shows: the first line of the card on this system (`shown_here`).
        let first = windows::install_here(spec).first().map(|way| way.line);
        assert_eq!(crate::thread_states::install_line_of(spec.display_name, None), first, "{}: by the name the Thread has for it", spec.display_name);
        let command = format!("/tmp/cursio acp -- {} acp", spec.tui_binary);
        assert_eq!(crate::thread_states::install_line_of("", Some(&command)), first, "{}: by the program its command starts", spec.display_name);
    }
}

/// The installers that were read on 2026-11-21 with the real pages and programs, as a person is shown them on each system (the functions take the system as a value, so a Mac reads the shape of
/// Windows too): dsh is an npm package, so its one line is npm's everywhere and never a `brew` line (`brew info dsh` is another program); Hermes Agent has the line of its installer, which that script
/// refuses on Windows; and four cards say where their installer for Windows is, in words that no button types: three give the address of a script and no way to run it (that form is on no page that was
/// read), and Droid quotes Factory's own line for PowerShell, which a tab of a PC is not known to be.
#[test]
fn the_installers_that_were_read_are_lines_where_a_unix_shell_runs_them_and_words_on_windows_where_a_tab_may_not_be_powershell() {
    use crate::firstrun::{GetIt, get_it_for};
    use crate::welcome::Agent;
    let shown = |id: VendorId, windows: bool| get_it_for(Agent::from(id), windows);

    const NPM: &str = "npm install -g @deepseek-ai/dsh";
    assert_eq!(held(VendorId::Dsh), [("npm", NPM)]);
    for windows in [false, true] {
        assert_eq!(shown(VendorId::Dsh, windows), Some(GetIt::Line(NPM)), "dsh on windows={windows}: the line of an npm package, which every shell that has npm runs");
    }
    assert!(VendorId::Dsh.spec().install.iter().all(|way| !way.line.contains("brew")), "`brew info dsh` is another program, never a line for this one");

    const CURL: &str = "curl -fsSL https://hermes-agent.nousresearch.com/install.sh | bash";
    assert_eq!(held(VendorId::Hermes), [("curl", CURL)]);
    assert_eq!(shown(VendorId::Hermes, false), Some(GetIt::Line(CURL)));

    // Each card that says where its installer for Windows is: the address that was seen (the sentence around it is the window's own and is not pinned), and no line for a PC.
    let installers = [
        (VendorId::Droid, "https://app.factory.ai/cli/windows"),
        (VendorId::Hermes, "https://hermes-agent.nousresearch.com/install.ps1"),
        (VendorId::Antigravity, "https://antigravity.google/cli/install.ps1"),
        (VendorId::Devin, "https://cli.devin.ai/install.ps1"),
    ];
    for (id, address) in installers {
        let spec = id.spec();
        let words = spec.windows.install_words.unwrap_or_else(|| panic!("{}: its card says where its installer for Windows is", spec.display_name));
        assert!(words.contains(address) && words.matches("://").count() == 1, "{}: {words}", spec.display_name);
        assert!(windows::install_for(spec, true).is_empty(), "{}: a PC is shown no line that a Unix shell runs, and none is made up", spec.display_name);
        assert_eq!(shown(id, true), Some(GetIt::Words(words)), "{}: the first screen and the band of a Thread are given the words on Windows", spec.display_name);
        assert!(matches!(shown(id, false), Some(GetIt::Line(line)) if line == spec.install[0].line), "{}: every other system is given the first line of the card", spec.display_name);
        let quotes_a_command = words.contains('|');
        assert_eq!(quotes_a_command, id == VendorId::Droid, "{}: only Factory's own line is quoted, for the form that runs the others is on no page that was read: {words}", spec.display_name);
    }
    assert!(VendorId::Droid.spec().windows.install_words.is_some_and(|words| words.ends_with("irm https://app.factory.ai/cli/windows | iex")), "Factory's own line, as it stands");
}
