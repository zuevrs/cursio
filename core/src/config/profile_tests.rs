//! `[[profile]]` (build150, t2): the words of a profile as the file says them, what is left out and told, and what a card says of the power of
//! its mode. What the Settings card, the `+` menu, `agent list` and `agent start --profile` do with them is tested where they are.

use super::profile::{MOST_PROFILE_NAME, MOST_PROFILE_WHEN, MOST_PROFILES};
use super::*;
use crate::vendors::{VendorId, power::Level};

const SAMPLE: &str = "\
[[profile]]
name = \"Review\"
agent = \"claude\"
model = \"opus\"
effort = \"high\"
mode = \"plan\"
when_to_use = \"A second look at a change before it is merged\"

[[profile]]
name = \"Quick fix\"
agent = \"Codex\"
";

fn names(config: &Config) -> Vec<&str> {
    config.profiles.iter().map(|profile| profile.name.as_str()).collect()
}

#[test]
fn a_file_with_no_profile_has_none_and_one_that_has_them_keeps_their_words_in_the_order_written() {
    assert!(Config::default().profiles.is_empty());
    assert!(Config::parse("").unwrap().profiles.is_empty());
    let config = Config::parse(SAMPLE).unwrap();
    assert_eq!(names(&config), ["Review", "Quick fix"]);
    let review = &config.profiles[0];
    assert_eq!(review.agent, "claude");
    assert_eq!((review.model.as_deref(), review.effort.as_deref(), review.mode.as_deref()), (Some("opus"), Some("high"), Some("plan")));
    assert_eq!(review.when_to_use.as_deref(), Some("A second look at a change before it is merged"));
    let quick = &config.profiles[1];
    assert_eq!((quick.model.clone(), quick.effort.clone(), quick.mode.clone(), quick.when_to_use.clone()), (None, None, None, None), "what is left out is the agent's own");
    assert_eq!(review.card(), Some(VendorId::Claude));
    assert_eq!(quick.card(), Some(VendorId::Codex), "an agent is known by its name in any case, as the cards know it");
}

#[test]
fn a_key_that_is_not_known_is_not_an_error_and_a_wrong_value_leaves_that_profile_out_with_its_line_and_column() {
    let newer = "[[profile]]\nname = \"Later\"\nagent = \"claude\"\ncolour = \"green\"\n";
    assert_eq!(names(&Config::parse(newer).unwrap()), ["Later"], "a key of a newer build is read past, as the other tables do");

    let text = "[[profile]]\nname = 3\nagent = \"claude\"\n\n[[profile]]\nname = \"Good\"\nagent = \"codex\"\n";
    let (config, left_out) = Config::parse_keeping_the_good_keys(text).unwrap();
    assert_eq!(names(&config), ["Good"], "the one that is wrong is not kept, the other is");
    assert_eq!(left_out.len(), 1, "{left_out:?}");
    assert_eq!((left_out[0].line, left_out[0].column), (2, 8), "where its value begins: {left_out:?}");
    assert!(left_out[0].key.starts_with("profile"), "{}", left_out[0].key);
    assert!(Config::parse(text).is_err(), "the strict reader says it as an error, as it does for every table");

    let (config, left_out) = Config::parse_keeping_the_good_keys("profile = 3\ntheme = \"dark\"\n").unwrap();
    assert!(config.profiles.is_empty() && left_out.len() == 1 && left_out[0].key == "profile", "{left_out:?}");
}

#[test]
fn a_name_is_one_in_any_case_and_an_entry_that_cannot_be_told_apart_or_started_from_is_left_out() {
    let long = "x".repeat(MOST_PROFILE_NAME + 1);
    let text = format!(
        "[[profile]]\nname = \"Review\"\nagent = \"claude\"\n\
         [[profile]]\nname = \"  review \"\nagent = \"codex\"\n\
         [[profile]]\nname = \"\"\nagent = \"claude\"\n\
         [[profile]]\nname = \"No agent\"\nagent = \"  \"\n\
         [[profile]]\nname = \"{long}\"\nagent = \"claude\"\n\
         [[profile]]\nname = \"Bell\\u0007\"\nagent = \"claude\"\n\
         [[profile]]\nname = \"Plan\"\nagent = \"omp\"\n"
    );
    let config = Config::parse(&text).unwrap();
    assert_eq!(names(&config), ["Review", "Plan"], "the first of a name wins; no name, no agent, a long name and a control character are left out");
    assert_eq!(config.profiles[0].agent, "claude", "and the first is the one that stayed whole");
    assert_eq!(ProfileConfig::find(&config.profiles, " REVIEW ").map(|profile| profile.agent.as_str()), Some("claude"), "found in any case");
    assert!(ProfileConfig::find(&config.profiles, "nobody").is_none() && ProfileConfig::find(&config.profiles, "  ").is_none());
}

#[test]
fn no_more_are_kept_than_a_list_that_a_person_can_read_and_a_manager_can_be_told() {
    let many: String = (0..MOST_PROFILES + 5).map(|n| format!("[[profile]]\nname = \"p{n}\"\nagent = \"claude\"\n")).collect();
    let config = Config::parse(&many).unwrap();
    assert_eq!(config.profiles.len(), MOST_PROFILES);
    assert_eq!(config.profiles[0].name, "p0");
}

#[test]
fn the_words_are_one_line_each_cut_at_a_whole_letter_and_a_control_character_leaves_the_word_out() {
    let family = "\u{1F468}\u{200D}\u{1F469}\u{200D}\u{1F467}";
    let when = format!("{}{family}", "a".repeat(MOST_PROFILE_WHEN - 2));
    let text = format!(
        "[[profile]]\nname = \"One\"\nagent = \"claude\"\nwhen_to_use = \"look\\nat   it\\ttwice\"\nmodel = \"  \"\neffort = \"high\\u0007\"\nmode = \"plan\"\n\
         [[profile]]\nname = \"Two\"\nagent = \"claude\"\nwhen_to_use = \"{when}\"\n"
    );
    let config = Config::parse(&text).unwrap();
    let (one, two) = (&config.profiles[0], &config.profiles[1]);
    assert_eq!(one.when_to_use.as_deref(), Some("look at it twice"), "one line");
    assert_eq!((one.model.clone(), one.effort.clone(), one.mode.as_deref()), (None, None, Some("plan")), "blank is the agent's own, and a control character is no word");
    let kept = two.when_to_use.as_deref().unwrap();
    assert_eq!(kept, "a".repeat(MOST_PROFILE_WHEN - 2), "a family of emoji is never cut in two: it goes whole or not at all");
}

/// b2735: a character that turns the text round (`wire::is_turning`) is left out of every word of a profile, as it is of the other words that a person reads and somebody else wrote: the name that
/// a menu and a row show, the agent's name that the card is found by, and the model, the effort, the mode and the words of when to use it.
#[test]
fn a_character_that_turns_the_text_round_is_left_out_of_every_word_of_a_profile() {
    let text = "[[profile]]\nname = \"Re\\u202eview\\u2069\"\nagent = \"cla\\u202aude\"\nmodel = \"op\\u2066us\"\neffort = \"hi\\u202bgh\"\nmode = \"pl\\u202can\"\nwhen_to_use = \"A \\u202esecond\\u202c look\"\n";
    let config = Config::parse(text).unwrap();
    assert_eq!(config.profiles.len(), 1, "{:?}", config.profiles);
    let profile = &config.profiles[0];
    assert_eq!((profile.name.as_str(), profile.agent.as_str()), ("Review", "claude"));
    assert_eq!((profile.model.as_deref(), profile.effort.as_deref(), profile.mode.as_deref()), (Some("opus"), Some("high"), Some("plan")));
    assert_eq!(profile.when_to_use.as_deref(), Some("A second look"));
    assert_eq!(profile.card(), Some(VendorId::Claude), "the agent is known by its name once the character is gone");
    assert_eq!(ProfileConfig::find(&config.profiles, "review").map(|found| found.name.as_str()), Some("Review"), "and the profile by the name that is shown");
    // A word of nothing else is no word, and a name or an agent of nothing else is none.
    let text = "[[profile]]\nname = \"P\"\nagent = \"claude\"\nmodel = \"\\u202e\\u2069\"\nwhen_to_use = \"\\u2066\"\n[[profile]]\nname = \"\\u202e\"\nagent = \"claude\"\n[[profile]]\nname = \"Q\"\nagent = \"\\u2067\"\n";
    let config = Config::parse(text).unwrap();
    assert_eq!(names(&config), ["P"], "no name and no agent leave the entry out");
    assert_eq!((config.profiles[0].model.clone(), config.profiles[0].when_to_use.clone()), (None, None));
}

#[test]
fn what_a_mode_lets_the_agent_do_is_what_its_card_says_and_a_mode_nobody_names_is_not_guessed() {
    let level = |agent: &str, mode: Option<&str>| ProfileConfig { name: "p".into(), agent: agent.into(), mode: mode.map(str::to_string), ..Default::default() }.mode_level();
    assert_eq!(level("claude", Some("plan")), Level::Safe);
    assert_eq!(level("claude", Some("acceptEdits")), Level::Edits);
    assert_eq!(level("Claude Code", Some("bypassPermissions")), Level::Full, "by the name of the card as well as by its key");
    assert_eq!(level("claude", Some("no-such-mode")), Level::Unknown, "a mode that the card does not name is not guessed");
    assert_eq!(level("claude", None), Level::Unknown, "no mode asks for nothing of its own");
    assert_eq!(level("no-such-agent", Some("plan")), Level::Unknown);
}

#[test]
fn an_agent_that_is_no_card_is_kept_for_the_settings_card_to_say_so_and_names_no_vendor() {
    let config = Config::parse("[[profile]]\nname = \"Mine\"\nagent = \"my-own-agent\"\n").unwrap();
    assert_eq!(names(&config), ["Mine"]);
    assert_eq!(config.profiles[0].card(), None, "the nine cards are the only list of agents: a profile names one, and never adds one");
}

#[test]
fn the_template_has_the_table_as_a_sample_that_reads_and_the_reference_names_it() {
    assert!(TEMPLATE.contains("# [[profile]]"));
    let at = TEMPLATE.find("# [[profile]]").unwrap();
    let sample: String = TEMPLATE[at..].lines().take_while(|line| line.starts_with('#')).map(|line| format!("{}\n", line.trim_start_matches("# ").trim_start_matches('#'))).collect();
    let config = Config::parse(&sample).unwrap();
    assert_eq!(names(&config), ["Review"], "{sample}");
    assert_eq!(config.profiles[0].mode.as_deref(), Some("plan"));
}

#[test]
fn a_profile_that_the_card_adds_is_written_beside_what_is_there_with_only_the_words_given_and_read_back_as_typed() {
    use crate::config_edit::{Pick, apply};
    let before = "# my config\nfont_size = 14 # keep this\nunknown_future_key = 3\n\n[[machine]]\nname = \"box\"\nhost = \"me@box\"\n";
    let review = Pick::AddProfile {
        name: "Review".into(),
        agent: "claude".into(),
        model: Some("opus".into()),
        effort: None,
        mode: Some("plan".into()),
        when_to_use: Some("A second look".into()),
    };
    let one = apply(before, &review.changes()).unwrap();
    for kept in ["# my config", "font_size = 14 # keep this", "unknown_future_key = 3", "[[machine]]", "host = \"me@box\""] {
        assert!(one.contains(kept), "{kept} is kept: {one}");
    }
    assert!(!one.contains("effort"), "a word that was not given is not written: {one}");
    let config = Config::parse(&one).unwrap();
    assert_eq!(names(&config), ["Review"]);
    let read = &config.profiles[0];
    assert_eq!((read.agent.as_str(), read.model.as_deref(), read.effort.as_deref(), read.mode.as_deref()), ("claude", Some("opus"), None, Some("plan")));
    assert_eq!(read.when_to_use.as_deref(), Some("A second look"));
    // A second one stands after the first, and each is forgotten by its name alone.
    let quick = Pick::AddProfile { name: "Quick fix".into(), agent: "codex".into(), model: None, effort: None, mode: None, when_to_use: None };
    let two = apply(&one, &quick.changes()).unwrap();
    assert_eq!(names(&Config::parse(&two).unwrap()), ["Review", "Quick fix"]);
    let less = apply(&two, &Pick::ForgetProfile("Review".into()).changes()).unwrap();
    assert_eq!(names(&Config::parse(&less).unwrap()), ["Quick fix"], "only that one went: {less}");
    assert_eq!(apply(&less, &Pick::ForgetProfile("Nothing".into()).changes()).unwrap(), less, "a name that is not there changes nothing");
    let none = apply(&less, &Pick::ForgetProfile("Quick fix".into()).changes()).unwrap();
    assert!(!none.contains("[[profile]]") && none.contains("# my config") && none.contains("[[machine]]"), "the last one takes its table with it: {none}");
    assert!(Config::parse(&none).unwrap().profiles.is_empty());
}
