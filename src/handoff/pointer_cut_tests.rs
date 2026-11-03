//! A title that is only a cut of a pointer (`fix181_agents_by_hand`, t3, b715): what `is_cut_of_a_pointer` calls one, and what it leaves alone.

use super::*;

fn pointer() -> String {
    first_prompt("omp", "/Users/zuevrs", Where::File(Path::new("/data/handoffs/20261103T101500Z-omp-to-codex.md")))
}

/// What an agent that names a session after its first message makes of it: its first `letters` letters and an ellipsis.
fn cut(text: &str, letters: usize) -> String {
    format!("{}\u{2026}", text.chars().take(letters).collect::<String>().trim_end())
}

#[test]
fn what_an_agent_makes_of_the_pointer_by_its_first_letters_is_a_cut_of_it() {
    let pointer = pointer();
    for letters in [CUT_LEAST, 24, 44, 77, 120, 200, pointer.chars().count()] {
        let title = cut(&pointer, letters);
        assert!(is_cut_of_a_pointer(&title, [pointer.as_str()]), "{title}");
    }
    // The three dots of a plain text, and no ending at all.
    let seventy_seven: String = pointer.chars().take(77).collect();
    assert!(is_cut_of_a_pointer(&format!("{seventy_seven}..."), [pointer.as_str()]));
    assert!(is_cut_of_a_pointer(&seventy_seven, [pointer.as_str()]));
    // The cut of the inline form, and of the message that the person's first words went with (the agent names the session after the whole of it).
    let inline = first_prompt("omp", "/p", Where::Inline("# Handoff brief\n\nbody"));
    assert!(is_cut_of_a_pointer(&cut(&inline, 60), [inline.as_str()]));
    let with_words = format!("{}\n\nfix the lexer\nand the parser", quiet_prelude(&pointer));
    let flattened = cut(&with_words, with_words.chars().count() - 8).replace('\n', " ");
    assert!(is_cut_of_a_pointer(&flattened, [with_words.as_str()]), "an agent that makes one line of the message: {flattened}");
}

#[test]
fn a_title_that_is_not_the_beginning_of_a_pointer_of_this_thread_is_a_title() {
    let pointer = pointer();
    assert!(!is_cut_of_a_pointer("Lexer fixes in the parser module", [pointer.as_str()]));
    assert!(!is_cut_of_a_pointer("Continue Claude Code handoff", [pointer.as_str()]), "that is the other rule's, of the words");
    // Letters of the pointer that are not its first.
    let from_the_middle: String = pointer.chars().skip(8).take(60).collect();
    assert!(!is_cut_of_a_pointer(&from_the_middle, [pointer.as_str()]));
    // The pointer of another Thread says another place: its cut is not a cut of this one's.
    let other = first_prompt("Claude Code", "/work/other", Where::File(Path::new("/data/handoffs/x.md")));
    assert!(!is_cut_of_a_pointer(&cut(&other, 77), [pointer.as_str()]));
}

#[test]
fn a_persons_own_message_that_begins_with_the_same_words_is_no_pointer_and_its_cut_is_a_title() {
    let pointer = pointer();
    let own = "You are continuing work that was started in a new job, and I need a CV that says so. Please begin with the skills.";
    assert!(carried_from(own).is_none(), "the words of the person's own: no message of a switch");
    assert!(!is_cut_of_a_pointer(&cut(own, 77), [pointer.as_str(), own]), "a cut of it, with the pointer beside it");
    assert!(!is_cut_of_a_pointer(&cut(own, 40), [own]), "even a cut of it that is only the lead: it names no folder and no brief");
    // A message that has the lead and a place but no brief is no pointer either: every word of the form has to be there.
    let half = "You are continuing work that was started in omp, in /x. And that is all I have to say.";
    assert!(carried_from(half).is_none());
    assert!(!is_cut_of_a_pointer(&cut(half, 40), [half]));
}

#[test]
fn a_cut_of_fewer_than_the_least_letters_and_texts_that_are_nothing_are_not_looked_at() {
    let pointer = pointer();
    assert!(!is_cut_of_a_pointer(&cut(&pointer, CUT_LEAST - 1), [pointer.as_str()]));
    for title in ["", "   ", "\u{2026}", "...", "\n\n", "\u{200b}"] {
        assert!(!is_cut_of_a_pointer(title, [pointer.as_str()]), "{title:?}");
    }
    assert!(!is_cut_of_a_pointer(&pointer, []), "no message of a switch in the Thread: nothing is a cut of one");
    let huge = "You are continuing work that was started in ".repeat(500);
    assert!(!is_cut_of_a_pointer(&huge, [pointer.as_str()]), "a title is a line, and a text this long is not one");
}

#[test]
fn hostile_texts_change_nothing_and_never_panic() {
    let pointer = pointer();
    for (_, text) in crate::testkit::hostile::texts() {
        let _ = is_cut_of_a_pointer(&text, [pointer.as_str()]);
        let _ = is_cut_of_a_pointer(&cut(&pointer, 77), [text.as_str()]);
        let _ = is_cut_of_a_pointer(&text, [text.as_str()]);
    }
}
