//! The first pages of the Windows build say what is true (`build264`, item 3). The README's part for Windows, the first lines of `docs/WINDOWS.md` and the changelog of the version
//! were written while a thing was not done yet, and went on saying so after the code did it. What the code can be asked is held to it here, as the text of the pages and of the
//! cards, and every system reads it.

use super::{read, unix};
use crate::vendors::VendorId;
use std::collections::BTreeSet;

/// The text of a page after `heading`, up to the next `next`.
fn part<'a>(text: &'a str, heading: &str, next: &str) -> &'a str {
    let rest = text.split(heading).nth(1).unwrap_or_else(|| panic!("the page has no {heading:?}"));
    rest.split(next).next().unwrap_or(rest)
}

/// The agents whose card offers a way for Windows: those that show their `npm` line there, and those that say where to look in the place of a line. What a PC is shown is `windows::install_for`:
/// the one line that a card names for Windows, and every line of a card that says nothing of Windows (Grok's, pi's and dsh's only line is `npm`, and it is shown there as it is).
fn cards_named_for_windows() -> (BTreeSet<&'static str>, Vec<&'static str>) {
    let cards = VendorId::ALL.iter().map(|id| id.spec());
    let npm = cards.clone().filter(|spec| crate::vendors::windows::install_for(spec, true).iter().any(|way| way.label == "npm")).map(|spec| spec.display_name).collect();
    let look = cards.filter(|spec| spec.windows.install_words.is_some()).map(|spec| spec.display_name).collect();
    (npm, look)
}

#[test]
fn the_first_pages_say_that_windows_runs_it_which_cards_offer_what_and_that_open_and_reveal_are_written_and_not_that_they_do_nothing() {
    // Mended to the new place (A881): the part for Windows is `docs/WINDOWS.md`'s `## What does not work yet` (it was the README's `## On Windows`, which
    // the README no longer holds: it keeps one sentence and a link).
    let readme = unix(&read("docs/WINDOWS.md"));
    let windows = part(&readme, "\n## What does not work yet\n", "\n## ");
    let gaps = windows.split("What does not work on Windows yet:\n").nth(1).expect("the Windows part lists what does not work yet");

    // The code has a door for Windows: Explorer shows a path or opens a file that does not run, Notepad shows a program, a script or a shortcut as text, and the editor that
    // was named opens the file (`files.rs`). The list says that it is written and not seen, and no longer that Open in Editor, Reveal and Open do nothing.
    assert!(read("src/files.rs").contains("fn windows_door("), "src/files.rs has no door for Windows any more: the line of the README about Reveal, Open and Open in Editor is to be read again");
    assert!(!gaps.contains("do nothing yet"), "the list says that something does nothing on Windows: it said so of Open in Editor, Reveal and Open, which `files.rs` does for Windows");
    let line = gaps.lines().find(|line| line.contains("Reveal, Open and Open in Editor")).expect("a line of the list says what Reveal, Open and Open in Editor do on Windows");
    assert!(line.contains("written for Windows") && line.contains("not seen on a PC") && line.contains("Explorer") && line.contains("Notepad"), "{line}");

    // What the cards offer a PC is what the page says they offer: the cards that show their `npm` line there, the one that names its page and no line, and the ones that name their installer and no line. Mended to the new fact (b2827): the
    // set is what a PC is shown (`install_for`) and no longer the cards that name `npm` for Windows, which left out the two that say nothing of Windows and have `npm` for their only line
    // (Grok and pi), and the sentence of the page left them out too.
    let (npm, look) = cards_named_for_windows();
    let sentence = windows.lines().find(|line| line.contains(" offer their `npm` line")).expect("a line says which cards offer their npm line");
    let clause = sentence.split("The cards of ").nth(1).and_then(|rest| rest.split(" offer their `npm` line").next()).expect("the cards, in a clause");
    let named: BTreeSet<&str> = clause.split(", ").flat_map(|names| names.split(" and ")).collect();
    assert_eq!(named, npm, "the cards that the page says offer their npm line are the cards that show it on Windows");
    assert!(!look.is_empty(), "a card says where to look for Windows");
    // Mended to the new fact (the real look of 2026-11-21): the words of four cards say where the agent's installer for Windows is (Droid's quote Factory's own line), and not where its page is, so the page
    // says "names its installer" for them and keeps "names its page" for the card whose words still do. Which card is which is a fact about the cards, kept here as a list of names: the sentence of the
    // words is the window's own and is not read, so a card that moves from one kind to the other fails this line until the page says it.
    const NAMES_ITS_PAGE: [&str; 1] = ["Cursor Agent"];
    for name in look {
        let said = if NAMES_ITS_PAGE.contains(&name) { "names its page and no line" } else { "names its installer and no line" };
        assert!(sentence.contains(&format!("{name}'s card {said}")), "{name}: the README says what its card offers on Windows ({said})");
    }

    // The files that tell the state of pi and OpenCode have a way for Windows, and the README names them and says what it is only while they do (`plugins.rs` pins the same in
    // their text).
    let files: Vec<&str> = crate::plugins::Which::all().iter().map(|which| which.title()).collect();
    for which in crate::plugins::Which::all() {
        let source = which.source();
        assert!(source.contains("process.platform === \"win32\"") && source.contains("process.stdout.write("), "{}: its file has no way for Windows any more: the README says that it sends the state through standard output", which.word());
    }
    let said = format!("The files that tell the state of {} send it through standard output on Windows", crate::firstrun::and_list(&files));
    assert!(sentence.contains(&said), "{said:?} is not in {sentence}");

    // The page for whoever writes the code no longer says that Windows does not run it.
    let page = unix(&read("docs/WINDOWS.md"));
    let first = page.split("\n\n").nth(1).expect("the first paragraph after the title");
    // Mended to the new fact (A881): the paragraph used to send a reader to the README's part `On Windows` (`README.md`); that part is now the one below
    // it, so the paragraph links `#what-does-not-work-yet` and no longer names the README.
    assert!(!first.contains("does not run it") && first.contains("runs on Windows") && first.contains("(#what-does-not-work-yet)"), "{first}");

    // The changelog of the version says in one line what a PC is shown to get an agent and what it is told of Node.js, and its older line about the cards that offer their
    // `npm` line names Claude Code with the other two.
    // Mended to the new fact at alpha.6's cut: the newest section is alpha.6's, which tells what changed on Windows since alpha.5 and has no line about Node.js (that line is alpha.5's), so the
    // section is taken by its heading and not by its place.
    let changelog = unix(&read("CHANGELOG.md"));
    let version = part(&changelog, "\n## 0.1.0-alpha.5 - ", "\n## ");
    let section = part(version, "\n### Windows\n", "\n### ");
    let node: Vec<&str> = section.lines().filter(|line| line.contains("Node.js")).collect();
    let [one] = node.as_slice() else { panic!("one line of the Windows part of the changelog speaks of Node.js: {node:?}") };
    let cursor_page = crate::catalogue::builtin().into_iter().find(|entry| entry.name == "Cursor Agent").expect("Cursor Agent is on the Agents page").homepage;
    assert!(one.contains(&cursor_page) && one.contains("`npm` line") && one.contains("`node`"), "{one}");
    let older = section.lines().find(|line| line.contains(" offer their `npm` line")).expect("the line of the changelog that names the cards with an npm line");
    assert!(older.contains("the cards of Claude Code, Codex and OpenCode offer their `npm` line"), "{older}");
}
