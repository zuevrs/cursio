//! The name of the lit level in the head of the block (`build43_effort_in_menu`): whole where it is the agent's own short word, cut WHOLE where an
//! agent has given a long one, and drawn by the grapheme cluster, so that nothing a person reads is torn (a family of emoji, a flag or a letter
//! with its accents is one letter to the card, as it is to `src/graphemes.rs`).

use crate::chat_options::{self, ModelControl};
use crate::testkit::chat_options::fixtures;
use crate::chat_ui::effort_card::card::{NAME_MOST, shown_name};
use crate::chat_ui::effort_card::stops::Stops;
use crate::testkit::hostile;
use unicode_segmentation::UnicodeSegmentation;

const FAMILY: &str = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";
const ELLIPSIS: &str = "\u{2026}";

fn control(who: &str, said: &serde_json::Value) -> ModelControl {
    chat_options::footer(who, &fixtures::learned(said)).model.expect("the agent has a model control")
}

#[test]
fn the_real_names_of_every_agents_levels_and_the_word_of_the_top_stop_are_shown_whole() {
    let agents = [
        ("Claude", fixtures::claude_code()),
        ("Codex", fixtures::codex()),
        ("Cursor", fixtures::cursor_select()),
        ("OpenCode", fixtures::opencode()),
        ("pi", fixtures::pi()),
        ("omp", fixtures::omp_reasoning()),
        ("dsh", fixtures::dsh()),
    ];
    let mut longest = 0;
    for (who, said) in agents {
        let stops = Stops::of(&control(who, &said)).expect(who);
        for stop in &stops.stops {
            assert_eq!(shown_name(&stop.label), stop.label, "{who}: the level `{}` is shown as the agent says it", stop.label);
            longest = longest.max(stop.label.chars().count());
        }
    }
    assert_eq!(shown_name("Ultrathink"), "Ultrathink", "Claude's word for its top stop");
    assert!(longest < NAME_MOST, "the longest real name ({longest} letters) leaves room under the most that the head holds ({NAME_MOST})");
}

#[test]
fn a_name_of_the_most_is_whole_and_one_letter_more_is_cut_with_the_ellipsis_in_the_last_place() {
    let most = "abcdefghij".repeat(NAME_MOST / 10);
    assert_eq!(most.chars().count(), NAME_MOST);
    assert_eq!(shown_name(&most), most);
    let cut = shown_name(&format!("{most}k"));
    assert_eq!(cut.chars().count(), NAME_MOST, "the cut name is no longer than the most");
    assert_eq!(cut, format!("{}{ELLIPSIS}", &most[..NAME_MOST - 1]));
}

#[test]
fn a_family_of_emoji_at_the_cut_is_whole_or_gone_and_a_space_never_stands_before_the_ellipsis() {
    // The family is seven chars. With 13 letters before it, it would end at the twentieth place, one past what is kept (the ellipsis has the last).
    let name = format!("{}{FAMILY} and more", "a".repeat(13));
    assert_eq!(shown_name(&name), format!("{}{ELLIPSIS}", "a".repeat(13)), "half a family is not shown");
    // One letter earlier it ends at the nineteenth and is kept whole.
    let name = format!("{}{FAMILY} and more", "a".repeat(12));
    assert_eq!(shown_name(&name), format!("{}{FAMILY}{ELLIPSIS}", "a".repeat(12)));
    // The cut falls on a space: the name ends at the last letter, so that the ellipsis is not a word apart.
    assert_eq!(shown_name("abcdefghijklmnopqr stuvwxyz"), format!("abcdefghijklmnopqr{ELLIPSIS}"));
}

#[test]
fn every_hostile_name_is_kept_whole_or_cut_between_clusters_and_is_never_longer_than_the_most() {
    for (case, text) in hostile::texts() {
        let shown = shown_name(&text);
        assert!(shown.chars().count() <= NAME_MOST, "`{case}`: {shown:?} is longer than the most");
        if text.chars().count() <= NAME_MOST {
            assert_eq!(shown, text, "`{case}`: a name that fits is kept whole");
            continue;
        }
        let kept = shown.strip_suffix(ELLIPSIS).unwrap_or_else(|| panic!("`{case}`: a cut name ends with the ellipsis: {shown:?}"));
        let edges: Vec<usize> = text.grapheme_indices(true).map(|(at, _)| at).chain(std::iter::once(text.len())).collect();
        assert!(text.starts_with(kept) && edges.contains(&kept.len()), "`{case}`: {kept:?} does not end where a cluster of {text:?} does");
        assert!(!kept.ends_with(char::is_whitespace), "`{case}`: {kept:?} ends in a space");
    }
}
