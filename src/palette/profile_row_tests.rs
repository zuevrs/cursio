//! The row of a profile that a person made (`Choice::Profile`): where it stands among the rows and what finds it. The profile is a named way to start an agent, so its row is one of the agents
//! to start, and a person finds it by its name, by the agent it starts and by the word that Settings, Agents calls it by, in English and in a Russian window.
use super::*;
use crate::i18n::Lang;
use crate::testkit::i18n::forced::speak;

fn review() -> Entry {
    Entry::profile("Quick review", "Claude Code \u{b7} opus \u{b7} high")
}

/// How many rows `query` finds among the row of the profile and a few that are not it.
fn finds(entries: &[Entry], query: &str) -> bool {
    rank(entries, query).iter().any(|hit| matches!(entries[hit.entry].choice, Choice::Profile(_)))
}

#[test]
fn a_profile_is_one_of_the_agents_to_start_and_is_kept_nowhere_among_what_was_picked_lately() {
    let row = review();
    assert_eq!(row.choice.kind(), Some(Kind::Agent));
    assert_eq!(row.choice.key(), None, "a profile can be edited or taken away, so it is not remembered");
    assert_eq!(probe_name(&row.choice, &mut HashMap::new()), "palette-profile-0");
}

#[test]
fn a_profile_is_found_by_its_name_by_the_agent_it_starts_and_by_the_word_profile() {
    let entries = vec![review(), Entry::command(Command::NewChat)];
    for query in ["quick review", "review", "quick", "profile", "preset", "claude", "opus"] {
        assert!(finds(&entries, query), "{query:?} does not find the profile");
    }
}

#[test]
fn in_a_russian_window_a_profile_is_found_by_the_russian_words_for_it_and_still_by_the_english_ones() {
    let _speaking = speak(Lang::Ru);
    let entries = vec![review(), Entry::command(Command::NewChat)];
    for query in ["quick review", "профиль", "пресет", "profile"] {
        assert!(finds(&entries, query), "{query:?} does not find the profile in a Russian window");
    }
}
