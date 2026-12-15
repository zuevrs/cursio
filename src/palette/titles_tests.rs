//! The palette's rows read in sentence case (audit of 2026-10-20, S3-8): `Rename tab`, not `Rename Tab`. Title Case is for the native menu
//! bar alone (`src/app.rs`). A new command that is written in Title Case fails here, with the word that gave it away.
use super::*;

/// The words that keep their capitals in the middle of a title: names of products, editors and forms (`Thread`, `Terminal`: `fix6_thread_capital`), and initials.
/// `Worktree` joined the list in build99 for `Clear build output of this Worktree`: the window's word for a Task's checkout is written with its capital
/// (the owner's words of 2026-10-17), so the pin is mended to that one new fact and every other Title Case word in a title still fails here.
/// `MCP` joined the list in build172 (C6) for `Customize: MCP`: an initialism, as `ID` and `PR` are.
/// `Manager` joined the list in build214 (t5) for `New Manager`: the window's word for an agent that leads others is written with its capital, as `Thread` and
/// `Worktree` are, and the plan of the row names it so; the pin is mended to that one new fact.
/// `Browser` joined the list in build294 for `New Browser tab`: the Browser is a kind of tab as the Terminal and the Thread are, and the window's word for the kind is
/// written with its capital as theirs are; the pin is mended to that one new fact.
/// `Look` joined the list in b3544 for `Quick Look the links on the screen`: Quick Look is the name of the system's own panel and is written with both capitals as the
/// system writes it, so the pin is mended to that one new fact. `SSH` joined the list in b3581 for `Open SSH config file`: an initialism, as `ID`, `PR` and `MCP` are.
/// `Zen` joined the list in b3644 for `Enter Zen mode`: the mode is called by that name in every editor it comes from, so it keeps its capital as `Zed` does; the pin is mended to that one new fact.
/// `URL` joined the list for `Copy remote URL`: an initialism too, and the word that git hosts give a person for the address of a page; the pin is mended to that one new fact.
/// `JSON` joined the list for `Format JSON output`: an initialism as `SSH` and `URL` are, the name of the text that the command lays out; the pin is mended to that one new fact,
/// and stays a guard of sentence case for every other title.
/// `Markdown` joined the list for `Export Thread as Markdown…`: the name of the format that the command writes, which is spelt with its capital wherever it is named, as `JSON` is; the pin
/// is mended to that one new fact.
/// `Board` joined the list for `Show the Board`: the overview of every tab is the Board, the window's own word for it as `Browser` is for a kind of tab, and the menu and the key table
/// write it with its capital; the pin is mended to that one new fact.
/// `Glass` joined the list for `Interface style: Glass`: it is the name of one of the window's two looks, written with its capital where the window says it, and the title names the look that
/// the command goes to. `Settings` joined it for `Set up agents in Settings`: it is the window's own name for its page of settings, as the menu and the other lines of the window write it;
/// `Open settings` and the others that name an act stay in sentence case. Every other word that is written with a capital in the middle of a title still fails here.
/// `Quick` was on the list for `Show Quick Terminal` and the others of the panel, and left it when the feature was written `Quick terminal` as `Quick entry` is
/// (one case for one name); `Quick Look` is the system's own name and is written as the system writes it.
/// `CI` joined the list for `Fix CI`: an initialism too, as `ID`, `PR` and `SSH` are, and the word that the button of a card of the Board has, which the palette's row is named after; the pin is mended to that one new fact.
const KEEP: &[&str] =
    &["Cursio", "Cursio's", "Cursor", "Zed", "Zen", "VS", "Code", "Thread", "Threads", "Terminal", "ID", "PR", "CI", "Worktree", "MCP", "Manager", "Browser", "Look", "SSH", "URL", "JSON", "Markdown", "Board", "Glass", "Settings"];

/// The words of `title` after the first that begin with a capital and are not on the list above.
fn capitals_in(title: &str) -> Vec<&str> {
    title
        .split(' ')
        .skip(1)
        .filter(|word| word.chars().next().is_some_and(|first| first.is_uppercase()) && !KEEP.contains(&word.trim_end_matches('\u{2026}')))
        .collect()
}

#[test]
fn every_command_title_reads_in_sentence_case() {
    let mut offenders = Vec::new();
    for command in Command::ALL {
        let title = command.title();
        let capitals = capitals_in(title);
        if !capitals.is_empty() {
            offenders.push(format!("{title:?} is in Title Case: {capitals:?}"));
        }
    }
    assert!(offenders.is_empty(), "every title in Title Case, at once:\n{}", offenders.join("\n"));
}

#[test]
fn every_setup_row_reads_in_sentence_case() {
    for setup in Setup::ALL {
        let title = setup.title();
        assert!(capitals_in(title).is_empty(), "{title:?} is in Title Case: {:?}", capitals_in(title));
    }
}

#[test]
fn the_check_sees_title_case_and_lets_a_sentence_through() {
    assert_eq!(capitals_in("Rename Tab"), ["Tab"]);
    assert_eq!(capitals_in("Set Up Agent Status"), ["Up", "Agent", "Status"]);
    assert!(capitals_in("Rename tab").is_empty());
    assert!(capitals_in("Open in VS Code").is_empty());
    assert!(capitals_in("Update Cursio on a Computer").len() == 1);
}
