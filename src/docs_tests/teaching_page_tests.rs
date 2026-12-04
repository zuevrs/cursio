//! What the page for installing says that **Continue** on the first screen gives each agent: a short skill, and a short note at the start of each session. `welcome::plan::Gets` is what the
//! first screen and `cursio hooks install` read from the cards of the agents (`skills_subdir`, `can_take_session_start_hint`), so a card that gains a skills folder or the note changes who is
//! named on the page.
use crate::welcome::Agent;
use crate::welcome::plan::Gets;

/// The text of the page, with one kind of line end.
fn page() -> String {
    let path = crate::testkit::tree::root().join("docs/INSTALL.md");
    std::fs::read_to_string(&path).unwrap_or_else(|error| panic!("docs/INSTALL.md: {error}")).replace("\r\n", "\n")
}

fn line_that_begins(page: &str, start: &str) -> String {
    page.lines().find(|line| line.starts_with(start)).unwrap_or_else(|| panic!("docs/INSTALL.md has no line that begins `{start}`: mend this test with the page")).to_string()
}

/// The words of a text with no mark between them, as a list of one space each, so that a name is found whole (`pi` is not in `pick`).
fn plain(text: &str) -> String {
    let words: Vec<&str> = text.split(|ch: char| !ch.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
    format!(" {} ", words.join(" "))
}

/// The agents, as the first screen names them, that a text names.
fn named_in(text: &str) -> Vec<&'static str> {
    let said = plain(text);
    let mut named: Vec<&'static str> = Agent::all().iter().map(|agent| agent.title()).filter(|title| said.contains(&plain(title))).collect();
    named.sort_unstable();
    named
}

fn titles(chosen: impl Fn(Gets) -> bool) -> Vec<&'static str> {
    let mut titles: Vec<&'static str> = Agent::all().iter().filter(|agent| chosen(Gets::of(**agent))).map(|agent| agent.title()).collect();
    titles.sort_unstable();
    titles
}

#[test]
fn the_names_in_a_line_are_found_whole() {
    // Mended to the new fact: the card of Grok is called Grok Build since it is one program with Cursor Agent (`vendors/grok.rs`).
    assert_eq!(named_in("Gemini CLI, Grok Build and dsh, which Cursio watches"), ["Gemini CLI", "Grok Build", "dsh"]);
    assert!(named_in("a pick of the company, a cursor and a code").is_empty(), "`pi`, `omp` and `Codex` are not found inside another word");
}

#[test]
fn the_page_for_installing_names_the_agents_that_are_given_no_skill_as_the_cards_say() {
    let line = line_that_begins(&page(), "- A short skill");
    let except = line.split(" except ").nth(1).expect("the line says which agents have none after `except`");
    let said = named_in(except);
    let held = titles(|gets| !gets.skill);
    assert_eq!(said, held, "docs/INSTALL.md says that {said:?} have no skill, and the cards of the agents say {held:?}: {line}");
}

#[test]
fn the_page_for_installing_names_the_agents_that_are_given_the_note_at_the_start_of_a_session_as_the_cards_say() {
    let line = line_that_begins(&page(), "- A short note");
    let sentence = line.split(". ").find(|sentence| sentence.ends_with(" get it")).expect("a sentence of the line names the agents that get the note and ends `get it`");
    let said = named_in(sentence);
    let held = titles(|gets| gets.note);
    assert_eq!(said, held, "docs/INSTALL.md says that {said:?} get the note, and the cards of the agents say {held:?}: {line}");
}
