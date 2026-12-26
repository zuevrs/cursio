//! The line under the title of a Thread's row for `list_rows = "with_model"` (build138, t3; research31c I08): the agent's word and the model it runs on,
//! `Claude Code, Sonnet 5.5`. These are the words only, with no window in them: the places that draw a row (`workspace/sidebar.rs` for a tab,
//! `workspace/card/session_rows.rs` for a session that is over) read what they know and put it through `line`, so that both say it the same way and the cut
//! is one (`chat_options::short`, which asks `graphemes`: between whole clusters, never inside a family of emoji or a letter with its accents).

#[path = "chat_ui/model_menu/catalog.rs"]
pub(crate) mod catalog;

use crate::chat_options::{self, Footer};
use crate::sessions::{self, ByModel};

/// How many `char`s the line keeps before the ellipsis. The width of the row cuts it further (`truncate`); this is for a name that is longer than any row.
pub const MOST: usize = 56;

/// How much taller a row of the Sessions panel is with the line: what the eye's row has over a session's (`scale::Row::Agent` over `scale::Row::Session`: 44 over 30, and 38 over
/// 26 in the compact density), so that the one line costs the same room in both lists and in both densities.
pub fn session_room() -> f32 {
    crate::scale::row_height(crate::scale::Row::Agent) - crate::scale::row_height(crate::scale::Row::Session)
}

/// `Claude Code, Sonnet 5.5`: the agent's word and the model, a comma between. Either may be missing: a Thread whose agent lists no model has the agent's word
/// alone, and an agent that did not say its name has the model alone; with neither there is no line (none), so that the row stays what it was.
pub fn line(agent: &str, model: Option<&str>) -> Option<String> {
    let agent = agent.trim();
    let model = model.map(str::trim).filter(|model| !model.is_empty());
    let words = match (agent.is_empty(), model) {
        (true, None) => return None,
        (true, Some(model)) => model.to_string(),
        (false, None) => agent.to_string(),
        (false, Some(model)) => format!("{agent}, {model}"),
    };
    Some(chat_options::short(&words, MOST))
}

/// The model a Thread that is open runs on, in the words its agent gives it (the chip of its model control). None while the agent has not said a model:
/// a Thread whose agent lists none still has a chip, and it is the agent's own name, which the line says already and which is no model.
pub fn live_model(footer: &Footer) -> Option<String> {
    let model = footer.model.as_ref().filter(|model| !model.id.is_empty())?;
    let chip = model.chip.trim();
    (!chip.is_empty()).then(|| chip.to_string())
}

/// The model a session that is over used most, said short as the Usage block says its models (`pricing::short_name`: `sonnet 4.5`), with the family of a
/// Claude model begun with a capital as the agents word theirs. None where the file of the session was not read (or said no model).
pub fn used_model(parts: &[ByModel]) -> Option<String> {
    let mut best: Option<(&str, u64)> = None;
    for part in parts {
        let Some(name) = part.model.as_deref().and_then(sessions::model_named) else { continue };
        let used = part.usage.total();
        // The first of two that used the same is the one that stays: the parts are in the order of the models' names, the same wherever they are read.
        if best.is_none_or(|(_, most)| used > most) {
            best = Some((name, used));
        }
    }
    best.map(|(name, _)| told(name))
}

/// A model's id as a person says it: short, and a family that is one of Claude's with its first letter a capital.
fn told(model: &str) -> String {
    let short = crate::pricing::short_name(model);
    let first = short.split(' ').next().unwrap_or("");
    if ["sonnet", "opus", "haiku"].contains(&first) {
        let mut letters = short.chars();
        match letters.next() {
            Some(head) => head.to_uppercase().chain(letters).collect(),
            None => short,
        }
    } else {
        short
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testkit::chat_options::fixtures;
    use crate::sessions::Usage;
    use unicode_segmentation::UnicodeSegmentation;

    fn part(model: Option<&str>, fresh: u64, out: u64) -> ByModel {
        ByModel { model: model.map(String::from), usage: Usage { fresh, out, ..Default::default() } }
    }

    #[test]
    fn the_line_is_the_agent_and_the_model_with_a_comma_between() {
        assert_eq!(line("Claude Code", Some("Sonnet 5.5")).as_deref(), Some("Claude Code, Sonnet 5.5"));
        assert_eq!(line("  Codex ", Some(" gpt-5-codex ")).as_deref(), Some("Codex, gpt-5-codex"), "spaces at the ends are not kept");
    }

    #[test]
    fn a_missing_word_is_left_out_and_with_neither_there_is_no_line() {
        assert_eq!(line("Claude Code", None).as_deref(), Some("Claude Code"));
        assert_eq!(line("Claude Code", Some("   ")).as_deref(), Some("Claude Code"), "a model of spaces is none");
        assert_eq!(line("", Some("Sonnet 5.5")).as_deref(), Some("Sonnet 5.5"));
        assert_eq!(line("  ", None), None);
        assert_eq!(line("", Some("")), None);
    }

    #[test]
    fn a_long_line_is_cut_between_whole_clusters_with_an_ellipsis() {
        // A family is seven `char`s and one cluster: a cut that counts `char`s must not leave half of one.
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}\u{200d}\u{1f466}";
        let said = line("A", Some(&family.repeat(20))).unwrap();
        assert!(said.ends_with('\u{2026}'), "{said}");
        let body = said.trim_end_matches('\u{2026}').strip_prefix("A, ").expect("the agent stands first");
        assert!(!body.is_empty() && body.graphemes(true).all(|cluster| cluster == family), "only whole families are left: {body:?}");
        assert!(said.chars().count() <= MOST, "{} letters", said.chars().count());
        // The accents of a letter go with it.
        let accented = format!("A, {}", "e\u{301}".repeat(80));
        let cut = line("A", Some(&"e\u{301}".repeat(80))).unwrap();
        assert!(cut.chars().count() <= MOST && cut.ends_with('\u{2026}'), "{cut}");
        assert!(cut.trim_end_matches('\u{2026}').strip_prefix("A, ").unwrap().graphemes(true).all(|cluster| cluster == "e\u{301}"), "{cut:?} of {accented:?}");
        // A name that fits is not touched.
        assert_eq!(line("Claude Code", Some("Sonnet 5.5")).unwrap().chars().count(), "Claude Code, Sonnet 5.5".chars().count());
    }

    #[test]
    fn a_thread_that_lists_models_says_the_chip_of_its_model_and_one_that_lists_none_says_none() {
        let listed = chat_options::footer("Claude Code", &fixtures::learned(&fixtures::claude_code()));
        let chip = listed.model.as_ref().expect("Claude Code lists models").chip.clone();
        assert_eq!(live_model(&listed), Some(chip.clone()));
        assert_eq!(line("Claude Code", live_model(&listed).as_deref()), Some(format!("Claude Code, {chip}")));
        // b886: Claude Code names its default model `Default (recommended)` and the line keeps the agent's own words; the row cuts what is too long for it
        // (`truncate`), never a name that fits.
        assert_eq!(line("Claude Code", live_model(&listed).as_deref()).as_deref(), Some("Claude Code, Default (recommended)"));
        // No setting of a model: the chip is the agent's own name, which is no model.
        let bare = chat_options::footer("Claude Code", &[]);
        assert_eq!(bare.model.as_ref().map(|model| model.chip.as_str()), Some("Claude Code"), "the chip of a Thread with no model is the agent's name");
        assert_eq!(live_model(&bare), None);
        assert_eq!(line("Claude Code", live_model(&bare).as_deref()).as_deref(), Some("Claude Code"));
    }

    #[test]
    fn a_session_that_is_over_says_the_model_that_used_most() {
        let parts = [part(Some("claude-haiku-4-5-20251001"), 1_000, 100), part(Some("claude-sonnet-4-5-20250929"), 40_000, 3_000), part(None, 900_000, 0)];
        assert_eq!(used_model(&parts).as_deref(), Some("Sonnet 4.5"), "the model with most is the one told, a part with no model is not one");
        assert_eq!(used_model(&[part(Some("gpt-5-codex"), 10, 5)]).as_deref(), Some("gpt-5-codex"), "an id of another kind is said as it is");
        assert_eq!(used_model(&[part(Some("<synthetic>"), 10, 5)]), None, "what a program made up itself is no model");
        assert_eq!(used_model(&[part(None, 10, 5)]), None);
        assert_eq!(used_model(&[]), None, "a session whose file was not read says none");
    }

    #[test]
    fn of_two_that_used_the_same_the_first_stays_so_that_two_reads_say_one_thing() {
        let twins = [part(Some("claude-opus-4-1-20250805"), 100, 10), part(Some("claude-sonnet-4-5-20250929"), 100, 10)];
        assert_eq!(used_model(&twins).as_deref(), Some("Opus 4.1"));
        let swapped = [twins[1].clone(), twins[0].clone()];
        assert_eq!(used_model(&swapped).as_deref(), Some("Sonnet 4.5"), "the parts are in the order of the models' names when they are read, so this order is the file's");
    }
}
