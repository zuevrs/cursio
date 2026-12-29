//! What an update can be given to a copy of an agent (`give::can_give`, `give::offered_newest`): one table of cells (each card of the census, each way a copy can have come by, each state of the
//! feed against what the way brings), and what a record makes of it (`agents::offer_of` and the lists made from it: `newer`, `stuck`, `held`). Logic only: nothing is run, read from a person's
//! disk or asked of a network here, and no sentence of the window is pinned: words are read for the versions that they must carry and for being said at all.

use super::agents::{AgentLook, Facts, Look, Reach, held, learn_with, newer, offer_of, stuck};
use super::give::{Cause, Give, Reason, Source, can_give, offered_newest};
use super::way::{Came, line_for, npm_package, typed_for};
use super::Record;
use crate::vendors::{VendorId, by_key};

/// The census of the cards, written by hand from what each card installs and updates with: whether the card has a line for a copy that came by its own installer, by Homebrew and by npm.
const CENSUS: [(&str, [bool; 3]); 13] = [
    ("claude", [true, false, true]),
    ("codex", [true, false, true]),
    ("omp", [true, false, false]),
    ("pi", [true, false, true]),
    ("cursor", [true, false, false]),
    ("opencode", [true, false, true]),
    ("gemini", [true, true, true]),
    ("grok", [true, false, true]),
    ("dsh", [true, false, true]),
    ("droid", [true, false, false]),
    ("hermes", [true, false, false]),
    ("antigravity", [true, false, false]),
    ("devin", [true, true, false]),
];

/// The ways of the census, in the order of its cells.
const WAYS: [Came; 3] = [Came::Own, Came::Homebrew, Came::Npm];

/// Whose newest a way is named by in the words of a row: Homebrew's formula and npm's package for every card, and for a copy of the agent's own installer only the channel of the one card that
/// has one (Claude Code's `stable`).
fn named_by(key: &str, way: Came) -> Option<Source> {
    match way {
        Came::Homebrew => Some(Source::Homebrew),
        Came::Npm => Some(Source::Npm),
        Came::Own => (key == "claude").then_some(Source::Channel("stable")),
    }
}

fn spec_of(key: &str) -> &'static crate::vendors::VendorSpec {
    by_key(key).expect("a card").spec()
}

#[test]
fn the_census_has_every_card_and_each_card_has_the_lines_it_names_and_no_other() {
    assert_eq!(CENSUS.len(), VendorId::ALL.len());
    for vendor in VendorId::ALL {
        assert!(CENSUS.iter().any(|(key, _)| *key == vendor.spec().key), "{} is in the census", vendor.spec().key);
    }
    for (key, cells) in CENSUS {
        for (way, has) in WAYS.into_iter().zip(cells) {
            assert_eq!(line_for(spec_of(key), way).is_some(), has, "{key} by {way:?}");
        }
    }
    // A line of Homebrew is made of what the card installs with, and nothing is guessed for a card that installs no such way.
    assert_eq!(line_for(spec_of("gemini"), Came::Homebrew).as_deref(), Some("brew upgrade gemini-cli"));
    assert_eq!(line_for(spec_of("devin"), Came::Homebrew).as_deref(), Some("brew upgrade --cask devin-cli"));
    // What a tab is typed for a way that the card has no line for is the agent's own line, which says by itself what is to be done; a card that has a line for the way is typed that.
    assert_eq!(typed_for(spec_of("claude"), Came::Homebrew).as_deref(), Some("claude update"));
    assert_eq!(typed_for(spec_of("gemini"), Came::Homebrew).as_deref(), Some("brew upgrade gemini-cli"));
    assert_eq!(typed_for(spec_of("codex"), Came::Npm).as_deref(), Some("npm install -g @openai/codex"));
    assert_eq!(npm_package(spec_of("codex")), Some("@openai/codex"));
    assert_eq!(npm_package(spec_of("omp")), None);
}

#[test]
fn a_copy_is_given_update_or_the_terminal_by_its_way_and_nothing_where_nothing_newer_is_out_or_its_way_has_not_got_it() {
    for (key, has) in CENSUS {
        let spec = spec_of(key);
        for (way, line) in WAYS.into_iter().zip(has) {
            let at = format!("{key} by {way:?}");
            let offered = if line { Give::Update } else { Give::Terminal(Cause::Way) };
            let give = |installed: &str, newest: &str, reach: Option<&str>| can_give(spec, way, installed, newest, reach);
            // Nothing newer is out: the feed has what runs, an older one, or says nothing that is a version. What the way brings does not matter then.
            for (installed, newest) in [("1.2.3", "1.2.3"), ("1.2.4", "1.2.3"), ("1.2.3", ""), ("1.2.3", "latest")] {
                for reach in [None, Some("1.2.3"), Some("9.9.9")] {
                    assert_eq!(give(installed, newest, reach), Give::Quiet(Reason::Nothing), "{at}: {installed} and {newest:?}, reach {reach:?}");
                }
            }
            // A newer one is out and nothing is known of the way: the card's line for the way decides.
            assert_eq!(give("1.2.3", "1.2.5", None), offered, "{at}");
            // The way brings something newer than what runs: up to the feed's newest, or past it, or no version at all, the same.
            for reach in ["1.2.4", "1.2.5", "1.2.6", "soon", ""] {
                assert_eq!(give("1.2.3", "1.2.5", Some(reach)), offered, "{at}: reach {reach:?}");
            }
            // The way brings no more than what runs: nothing is offered, and where the way can be named the row says whose newest it is. Where it cannot be named the limit is not believed.
            for reach in ["1.2.3", "1.2.2", "0.9.0"] {
                let said = match named_by(key, way) {
                    Some(source) => Give::Quiet(Reason::Behind { source, have: reach.to_string(), newest: "1.2.5".to_string() }),
                    None => offered.clone(),
                };
                assert_eq!(give("1.2.3", "1.2.5", Some(reach)), said, "{at}: reach {reach}");
            }
        }
    }
}

#[test]
fn a_jump_to_a_newer_major_line_that_the_card_has_its_own_way_across_is_never_held_back_by_what_the_way_brings() {
    let opencode = spec_of("opencode");
    // npm has the 1 line while its feed names a 2: the card's own way across is what the row offers.
    assert_eq!(can_give(opencode, Came::Npm, "1.19.6", "2.5.1", Some("1.19.6")), Give::Update);
    assert_eq!(offered_newest(opencode, Came::Npm, "1.19.6", "2.5.1", Some("1.19.9")), "2.5.1");
    // Inside one line the reach holds, as for every card.
    assert!(matches!(can_give(opencode, Came::Npm, "1.19.5", "1.19.6", Some("1.19.5")), Give::Quiet(Reason::Behind { .. })));
    // A card with no way across has a newer major line held back like any other newer version.
    assert!(matches!(can_give(spec_of("codex"), Came::Npm, "0.9.0", "1.0.0", Some("0.9.0")), Give::Quiet(Reason::Behind { .. })));
}

#[test]
fn the_version_that_an_offer_names_is_the_one_its_way_brings_where_that_is_between_what_runs_and_the_feeds_newest() {
    let claude = spec_of("claude");
    let named = |way: Came, reach: Option<&str>| offered_newest(claude, way, "2.1.300", "2.1.346", reach);
    for way in WAYS {
        assert_eq!(named(way, Some("2.1.332")), "2.1.332", "{way:?}: what the way brings is what a press gives");
        for reach in [None, Some("2.1.346"), Some("2.1.400"), Some("2.1.300"), Some("2.1.200"), Some("soon"), Some("")] {
            assert_eq!(named(way, reach), "2.1.346", "{way:?}, reach {reach:?}: the feed's newest stands");
        }
    }
    // A limit that cannot be named is not believed: a copy of the agent's own installer of a card with no channel is offered the feed's newest.
    assert_eq!(offered_newest(spec_of("cursor"), Came::Own, "1.0.0", "1.2.0", Some("1.1.0")), "1.2.0");
    assert_eq!(offered_newest(spec_of("cursor"), Came::Homebrew, "1.0.0", "1.2.0", Some("1.1.0")), "1.1.0");
}

#[test]
fn what_stands_with_an_offer_or_with_its_absence_says_why_and_carries_the_two_versions() {
    let mut said = Vec::new();
    for source in [Source::Homebrew, Source::Npm, Source::Channel("stable")] {
        let words = Give::Quiet(Reason::Behind { source, have: "1.2.3".into(), newest: "1.2.4".into() }).words().expect("a way that has not got it says so");
        assert!(words.contains("1.2.3") && words.contains("1.2.4"), "both versions are in it: {words}");
        said.push(words);
    }
    said.dedup();
    assert_eq!(said.len(), 3, "each way is said as itself");
    assert!(Give::Terminal(Cause::Way).words().is_some(), "a way that the card has no line for says so");
    for nothing_to_say in [Give::Update, Give::Terminal(Cause::Tried), Give::Quiet(Reason::Nothing)] {
        assert_eq!(nothing_to_say.words(), None);
    }
    assert!(Give::Update.is_offered() && !Give::Update.is_terminal());
    for terminal in [Give::Terminal(Cause::Way), Give::Terminal(Cause::Tried)] {
        assert!(terminal.is_offered() && terminal.is_terminal());
    }
    assert!(!Give::Quiet(Reason::Nothing).is_offered() && !Give::Quiet(Reason::Nothing).is_terminal());
}

#[test]
fn the_way_that_a_record_keeps_is_read_back_and_what_is_not_one_is_the_agents_own() {
    let record = Record {
        agents_ways: ["claude own 2.1.332", "codex brew", "gemini npm 0.72.0", "pi weird", "grok npm soon", "dsh"].map(str::to_string).to_vec(),
        ..Record::default()
    };
    assert_eq!(record.way_of("claude"), (Came::Own, Some("2.1.332")));
    assert_eq!(record.way_of("codex"), (Came::Homebrew, None));
    assert_eq!(record.way_of("gemini"), (Came::Npm, Some("0.72.0")));
    assert_eq!(record.way_of("pi"), (Came::Own, None), "a word that is none of the ways is the agent's own");
    assert_eq!(record.way_of("grok"), (Came::Npm, None), "a reach that is no version is none");
    assert_eq!(record.way_of("dsh"), (Came::Own, None));
    assert_eq!(record.way_of("droid"), (Came::Own, None), "an agent that has no entry");
    assert_eq!(Record::default().way_of("claude"), (Came::Own, None), "a record of an older build says nothing of any");
}

#[test]
fn what_was_tried_is_kept_for_one_version_of_each_agent_and_can_be_let_go_of() {
    let mut record = Record::default();
    record.by_hand("claude", "2.1.9");
    record.by_hand("codex", "0.2.0");
    assert!(record.is_by_hand("claude", "2.1.9") && record.is_by_hand("codex", "0.2.0"));
    assert!(!record.is_by_hand("claude", "2.2.0") && !record.is_by_hand("gemini", "2.1.9"));
    record.by_hand("claude", "2.2.0");
    assert_eq!(record.agents_by_hand, ["codex 0.2.0", "claude 2.2.0"], "one entry for each agent, and the newer replaces the older");
    record.stick("claude", "2.2.0");
    assert!(record.is_stuck("claude", "2.2.0"));
    assert!(record.unstick("claude"), "there was something to let go of");
    assert!(!record.unstick("claude"), "and then there is not");
    assert!(!record.is_stuck("claude", "2.2.0") && record.is_by_hand("claude", "2.2.0"), "the two memories are apart");
}

#[test]
fn a_record_keeps_the_ways_and_what_was_tried_in_its_file_and_one_of_an_older_build_loads_with_none() {
    let scratch = crate::testkit::scratch::Scratch::new("give-record");
    let dir = scratch.create().to_path_buf();
    let file = dir.join("update.json");
    let mut record = Record { agents_ways: vec!["claude own 2.1.332".into(), "codex brew".into()], ..Record::default() };
    record.by_hand("claude", "2.1.346");
    record.save(&file);
    let back = Record::load(&file);
    assert_eq!(back.way_of("claude"), (Came::Own, Some("2.1.332")));
    assert_eq!(back.way_of("codex"), (Came::Homebrew, None));
    assert!(back.is_by_hand("claude", "2.1.346"));
    std::fs::write(&file, r#"{"agents":[{"key":"claude","installed":"2.1.2","newest":"2.1.9"}],"agents_stuck":["claude 2.1.9"]}"#).unwrap();
    let older = Record::load(&file);
    assert!(older.agents_ways.is_empty() && older.agents_by_hand.is_empty());
    assert_eq!(older.way_of("claude"), (Came::Own, None));
    assert!(older.is_stuck("claude", "2.1.9"));
    // A file that someone filled does not grow what is held.
    let many: Vec<String> = (0..100).map(|at| format!("claude own 1.0.{at}")).collect();
    std::fs::write(&file, serde_json::to_vec(&Record { agents_ways: many.clone(), agents_by_hand: many, ..Record::default() }).unwrap()).unwrap();
    let cut = Record::load(&file);
    assert_eq!((cut.agents_ways.len(), cut.agents_by_hand.len()), (VendorId::ALL.len(), VendorId::ALL.len()));
}

fn claude(installed: &str, newest: &str, ways: &[&str]) -> Record {
    Record {
        agents: vec![AgentLook { key: "claude".into(), installed: installed.into(), newest: newest.into() }],
        agents_ways: ways.iter().map(|way| way.to_string()).collect(),
        ..Record::default()
    }
}

#[test]
fn a_record_that_names_no_way_offers_what_it_always_did() {
    let record = claude("2.1.2", "2.1.9", &[]);
    let rows = newer(&record);
    assert_eq!((rows.len(), rows[0].vendor, rows[0].installed.as_str(), rows[0].newest.as_str(), rows[0].give.clone()), (1, VendorId::Claude, "2.1.2", "2.1.9", Give::Update));
    assert!(stuck(&record).is_empty() && held(&record).is_empty());
    let offer = offer_of(&record, VendorId::Claude).expect("an offer");
    assert!(!offer.kept && offer.give == Give::Update);
    assert!(offer_of(&record, VendorId::Codex).is_none(), "an agent that has no look has no offer");
}

#[test]
fn a_copy_that_no_line_of_its_card_reaches_is_the_terminals_from_the_start_and_is_still_counted() {
    for way in ["claude brew", "claude brew 2.1.332"] {
        let record = claude("2.1.2", "2.1.9", &[way]);
        let rows = newer(&record);
        assert_eq!(rows.len(), 1, "{way}");
        assert_eq!(rows[0].give, Give::Terminal(Cause::Way), "{way}");
    }
    // A card that does have a line for Homebrew gives `Update` for the same copy.
    let devin = Record {
        agents: vec![AgentLook { key: "devin".into(), installed: "1.0.0".into(), newest: "1.1.0".into() }],
        agents_ways: vec!["devin brew".into()],
        ..Record::default()
    };
    assert_eq!(newer(&devin)[0].give, Give::Update);
}

#[test]
fn a_copy_on_a_channel_that_trails_the_feed_is_offered_what_the_channel_has_and_is_quiet_once_it_has_it() {
    let behind = claude("2.1.300", "2.1.346", &["claude own 2.1.332"]);
    let rows = newer(&behind);
    assert_eq!((rows.len(), rows[0].newest.as_str(), rows[0].give.clone()), (1, "2.1.332", Give::Update), "the offer names what the press gives");
    // It is on what the channel has: nothing is offered and nothing is counted, and the page is told where it stands.
    let level = claude("2.1.332", "2.1.346", &["claude own 2.1.332"]);
    assert!(newer(&level).is_empty() && stuck(&level).is_empty());
    let quiet = held(&level);
    assert_eq!(quiet.len(), 1);
    assert_eq!(quiet[0].newest, "2.1.346", "what is held names the feed's newest");
    assert!(matches!(&quiet[0].give, Give::Quiet(Reason::Behind { source: Source::Channel("stable"), have, newest }) if have == "2.1.332" && newest == "2.1.346"), "{:?}", quiet[0].give);
    // The channel goes on to a version newer than what runs: the offer is back, for that version.
    let moved = claude("2.1.332", "2.1.346", &["claude own 2.1.340"]);
    assert_eq!(newer(&moved)[0].newest, "2.1.340");
    // A way that is known to bring nothing, on a computer that is on the newest, is no row and no word either.
    let current = claude("2.1.346", "2.1.346", &["claude own 2.1.332"]);
    assert!(newer(&current).is_empty() && held(&current).is_empty());
}

#[test]
fn a_line_that_changed_nothing_is_kept_for_the_version_that_the_way_brings_and_not_for_the_feeds_newest() {
    let mut record = claude("2.1.300", "2.1.346", &["claude own 2.1.332"]);
    record.stick("claude", "2.1.332");
    assert!(newer(&record).is_empty());
    assert_eq!(stuck(&record).len(), 1);
    // The feed moves on and the channel does not: the same press would do the same, so nothing is offered afresh.
    record.agents[0].newest = "2.1.347".into();
    assert!(newer(&record).is_empty());
    assert_eq!(stuck(&record).len(), 1);
    // The channel moves on: that is a version that was not tried.
    record.agents_ways = vec!["claude own 2.1.340".into()];
    assert_eq!(newer(&record).len(), 1);
    assert!(stuck(&record).is_empty());
}

#[test]
fn a_line_that_needed_the_person_makes_the_offer_the_terminals_for_that_version_only() {
    let mut record = claude("2.1.2", "2.1.9", &[]);
    record.by_hand("claude", "2.1.9");
    assert_eq!(newer(&record)[0].give, Give::Terminal(Cause::Tried));
    // A newer version is offered afresh, with its `Update`.
    record.agents[0].newest = "2.2.0".into();
    assert_eq!(newer(&record)[0].give, Give::Update);
    // What was tried says nothing where nothing is offered: nothing newer is out.
    let mut level = claude("2.1.9", "2.1.9", &[]);
    level.by_hand("claude", "2.1.9");
    assert!(newer(&level).is_empty() && stuck(&level).is_empty());
    // A copy that no line reaches stays the Terminal's for that reason, and a way that has not got the version stays quiet.
    let mut brew = claude("2.1.2", "2.1.9", &["claude brew"]);
    brew.by_hand("claude", "2.1.9");
    assert_eq!(newer(&brew)[0].give, Give::Terminal(Cause::Way));
    let mut quiet = claude("2.1.332", "2.1.346", &["claude own 2.1.332"]);
    quiet.by_hand("claude", "2.1.346");
    assert!(newer(&quiet).is_empty());
}

#[test]
fn what_a_look_found_of_the_copies_is_kept_for_the_agents_it_read_and_a_page_that_said_nothing_keeps_what_was_known() {
    let told = |installed: &str, newest: &str| Look::Told { installed: installed.into(), newest: newest.into() };
    let looks = vec![
        (VendorId::Claude, told("2.1.300", "2.1.346")),
        (VendorId::Codex, told("0.160.0", "0.164.0")),
        (VendorId::Gemini, Look::Unread),
        (VendorId::Pi, told("1.0.0", "1.1.0")),
    ];
    let found = vec![
        (VendorId::Claude, Facts { came: Came::Own, reach: Reach::Is("2.1.332".into()) }),
        (VendorId::Codex, Facts { came: Came::Homebrew, reach: Reach::Open }),
        (VendorId::Gemini, Facts { came: Came::Npm, reach: Reach::Is("0.72.0".into()) }),
        (VendorId::Pi, Facts { came: Came::Own, reach: Reach::Open }),
    ];
    let record = learn_with(Record::default(), &looks, &found, 100);
    assert_eq!(record.agents_ways, ["claude own 2.1.332", "codex brew"], "an agent that was not read has none, and one that is its own with nothing known has none");
    // The page said nothing this time: what was known of the agent stays, and none is believed where there was none.
    let unsaid = vec![(VendorId::Claude, Facts { came: Came::Own, reach: Reach::Unsaid }), (VendorId::Codex, Facts { came: Came::Npm, reach: Reach::Unsaid })];
    let again = learn_with(Record { agents_answered: 0, ..record }, &looks[..2], &unsaid, 200);
    assert_eq!(again.agents_ways, ["claude own 2.1.332", "codex npm"]);
    // An agent that is gone from the look has no way kept.
    let gone = learn_with(again, &looks[..1], &found, 300);
    assert_eq!(gone.agents_ways, ["claude own 2.1.332"]);
}
