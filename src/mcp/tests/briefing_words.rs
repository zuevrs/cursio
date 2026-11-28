//! What the tool server says first (`instructions`) is the briefing of `briefing`, the one source that the start note, the skill and a Thread are built from (`pack_agents_one_briefing`). This counts FACTS
//! (`briefing::Fact`) and never matches a sentence, so a word that is mended in `briefing` needs no edit here: the server says exactly the facts that the person's lines keep, at every level of
//! tools, each once and ahead of the paragraphs about its tools, and none that only a Thread can know.

use super::*;
use crate::briefing::{Fact, Inputs, Surface, briefing, fact_words, with_kept};
use crate::hint::{Kept, Line};

/// The levels of tools a client may be given, as the words after `cursio mcp` (none: what a new Thread starts with).
const LEVELS: [&[&str]; 4] = [&[], &["--tools", "read"], &["--tools", "panes"], &["--tools", "all"]];

/// The `instructions` that `initialize` sends at the level `level`.
fn instructions_at(level: &[&str]) -> String {
    let options = Options::parse(&words(level)).expect("a level of tools");
    server(&options, &Fake::saying("")).instructions()
}

#[test]
fn the_instructions_begin_with_the_briefing_of_the_lines_that_the_person_keeps_at_every_level_of_tools() {
    for kept in [Kept::TODAY, Kept::TODAY.with(Line::Name, true), Kept::TODAY.with(Line::Plugins, false), Kept::NONE.with(Line::Where, true)] {
        let said = briefing(Surface::Either, &Inputs::of_lines(kept));
        assert!(!said.is_empty(), "a kept line is a fact");
        for level in LEVELS {
            let text = with_kept(kept, || instructions_at(level));
            assert!(text.starts_with(&said.text()), "{level:?}: the instructions do not begin with the briefing of the lines that are kept");
        }
    }
}

#[test]
fn a_line_that_the_person_turns_off_is_not_said_and_a_note_with_no_line_is_no_text_at_all() {
    for level in LEVELS {
        let none = with_kept(Kept::NONE, || instructions_at(level));
        for fact in Fact::IN_ORDER {
            let words = fact_words(fact, Surface::Either);
            assert!(!none.contains(&words), "{level:?}: {fact:?} is said though no line is kept");
        }
        // One line off takes its facts out and leaves the others.
        let kept = Kept::TODAY.with(Line::Pictures, false);
        let text = with_kept(kept, || instructions_at(level));
        assert!(!text.contains(&fact_words(Fact::Pictures, Surface::Either)), "{level:?}");
        assert!(text.contains(&fact_words(Fact::Where, Surface::Either)), "{level:?}");
    }
}

#[test]
fn each_fact_is_said_once_by_the_instructions_and_a_fact_that_only_a_thread_knows_is_not_said() {
    for level in LEVELS {
        let text = instructions_at(level);
        for fact in Fact::IN_ORDER {
            let words = fact_words(fact, Surface::Either);
            let said = text.matches(&words).count();
            let wanted = usize::from(briefing(Surface::Either, &Inputs::of_lines(Kept::TODAY)).facts().contains(&fact));
            assert_eq!(said, wanted, "{level:?}: {fact:?} is said {said} times, and the server is to say it {wanted}");
        }
    }
}
