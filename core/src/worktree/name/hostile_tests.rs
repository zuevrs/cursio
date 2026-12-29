//! A task is named from the words a person typed to its agent, in any script (or none). Whatever comes out is a name that the backend
//! takes, no longer than a name may be, and a name that is taken gets a number that still fits.

use super::*;
use crate::testkit::hostile;

#[test]
fn every_hostile_prompt_makes_a_name_the_backend_takes_or_none_when_it_has_no_letter() {
    for (name, prompt) in hostile::texts() {
        let made = name_from_prompt(&prompt);
        assert_eq!(made.is_some(), prompt.chars().any(char::is_alphanumeric), "`{name}` made {made:?}");
        if let Some(made) = made {
            assert_eq!(tidy_name(&made).as_deref(), Ok(made.as_str()), "`{name}` made {made:?}");
            assert!(made.chars().count() <= MOST_NAME, "`{name}` made {} letters", made.chars().count());
        }
        let for_it = name_for(&prompt, |_| false);
        assert_eq!(tidy_name(&for_it).as_deref(), Ok(for_it.as_str()), "`{name}` is named {for_it:?}");
    }
}

#[test]
fn a_prompt_that_is_cut_where_it_is_typed_is_named_at_every_cut() {
    hostile::each_cut(0, |prompt, _| {
        let for_it = name_for(prompt, |_| false);
        assert_eq!(tidy_name(&for_it).as_deref(), Ok(for_it.as_str()), "{prompt:?} is named {for_it:?}");
    });
}

#[test]
fn a_name_of_the_longest_length_in_letters_of_two_bytes_still_gets_a_number_that_fits() {
    for (name, prompt) in hostile::texts() {
        let base = name_for(&prompt, |_| false);
        let used: Vec<String> = std::iter::once(base.clone()).chain((2..=5).map(|number| format!("{}-{number}", base.chars().take(MOST_NAME - 2).collect::<String>().trim_end_matches('-')))).collect();
        let next = name_for(&prompt, |candidate| used.iter().any(|taken| taken == candidate));
        assert!(!used.contains(&next), "`{name}`: {next:?} is taken");
        assert!(next.chars().count() <= MOST_NAME, "`{name}`: {next:?} is too long");
        assert_eq!(tidy_name(&next).as_deref(), Ok(next.as_str()), "`{name}`: {next:?}");
    }
    let long = "ж".repeat(MOST_NAME);
    let second = unique_name(&long, |candidate| candidate == long);
    assert_eq!(second.chars().count(), MOST_NAME);
    assert!(second.ends_with("-2"));
}

#[test]
fn a_name_that_is_always_taken_ends_in_a_name_and_not_a_panic() {
    for (name, prompt) in hostile::texts().into_iter().filter(|(_, text)| text.len() <= 160) {
        let made = name_for(&prompt, |_| true);
        assert_eq!(tidy_name(&made).as_deref(), Ok(made.as_str()), "`{name}`: {made:?}");
    }
}
