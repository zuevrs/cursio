//! The stops of a card: which levels of an agent get one, in the agent's own order, and which stop is the agent's own default (`Recommended`).

use crate::chat_options::{self, LevelRow, ModelControl};
use crate::testkit::chat_options::fixtures;
use crate::chat_ui::effort_card::paint::{CARD_PAD, CARD_W, PAD};
use crate::chat_ui::effort_card::stops::{KNOWN_BEFORE_A_NEW_TOP, LEAST_STOPS, MOST_STOPS, Stops, is_own_choice, takes_a_card};

/// The model control of a stand-in agent's settings, as the menu reads it.
fn control(who: &str, said: &serde_json::Value) -> ModelControl {
    chat_options::footer(who, &fixtures::learned(said)).model.expect("the agent has a model control")
}

fn level(value: &str, label: &str, current: bool) -> LevelRow {
    LevelRow { value: value.into(), label: label.into(), tip: None, current }
}

/// A control of Claude's with these levels and the first one lit.
fn with_levels(words: &[(&str, &str)]) -> ModelControl {
    let mut control = control("Claude", &fixtures::claude_code());
    control.levels = words.iter().enumerate().map(|(at, (value, label))| level(value, label, at == 0)).collect();
    control
}

fn names(stops: &Stops) -> Vec<&str> {
    stops.stops.iter().map(|stop| stop.label.as_str()).collect()
}

#[test]
fn the_real_level_sets_of_the_agents_get_a_card_with_the_agents_own_words_in_the_agents_own_order() {
    let claude = Stops::of(&control("Claude", &fixtures::claude_code())).expect("Claude");
    assert_eq!(names(&claude), ["Default", "Low", "Medium", "High", "Max"]);
    let codex = Stops::of(&control("Codex", &fixtures::codex())).expect("Codex");
    assert_eq!(names(&codex), ["Low", "Medium", "High", "Extra High"]);
    let cursor = Stops::of(&control("Cursor", &fixtures::cursor_select())).expect("Cursor with a select");
    assert_eq!(names(&cursor), ["Low", "Medium", "High"]);
    let opencode = Stops::of(&control("OpenCode", &fixtures::opencode())).expect("OpenCode");
    assert_eq!(names(&opencode), ["Default", "High", "Max"]);
    let pi = Stops::of(&control("pi", &fixtures::pi())).expect("pi");
    assert_eq!(pi.len(), 6, "pi: Off to Xhigh, six stops");
    let omp = Stops::of(&control("omp", &fixtures::omp_reasoning())).expect("omp on a model that reasons");
    assert_eq!(omp.stops[0].label, "Off");
    assert_eq!(omp.stops[1].label, "Auto");
    let dsh = Stops::of(&control("dsh", &fixtures::dsh())).expect("dsh");
    assert_eq!(names(&dsh), ["Provider default", "Low", "Medium", "High"]);
}

#[test]
fn the_default_stop_is_the_agents_own_choice_and_an_agent_that_names_none_has_none() {
    let at = |who: &str, said: &serde_json::Value| Stops::of(&control(who, said)).expect(who).default;
    assert_eq!(at("Claude", &fixtures::claude_code()), Some(0), "Claude's Default is the first stop");
    assert_eq!(at("OpenCode", &fixtures::opencode()), Some(0), "OpenCode's Default");
    assert_eq!(at("dsh", &fixtures::dsh()), Some(0), "dsh's Provider default");
    assert_eq!(at("omp", &fixtures::omp_reasoning()), Some(1), "omp's Auto is the second stop, after Off");
    assert_eq!(at("Codex", &fixtures::codex()), None, "Codex names no default: nothing is called Recommended");
    assert_eq!(at("Cursor", &fixtures::cursor_select()), None, "Cursor names none");
    assert_eq!(at("pi", &fixtures::pi()), None, "pi names none");
}

#[test]
fn the_lit_level_is_the_stop_the_handle_starts_at() {
    for (who, said) in [("Claude", fixtures::claude_code()), ("Codex", fixtures::codex()), ("dsh", fixtures::dsh())] {
        let control = control(who, &said);
        let stops = Stops::of(&control).expect(who);
        let lit = control.levels.iter().position(|level| level.current).expect("a lit level");
        assert_eq!(stops.current, lit, "{who}");
        assert_eq!(stops.id, control.levels_id.clone().expect("an id"), "{who}: the card asks for a level by the id the agent gave");
    }
}

#[test]
fn what_a_track_cannot_say_keeps_the_rows_of_the_list() {
    // MENDED for build86 (e2), to the NEW fact: the most is eight and no longer six. Seven levels (`off` to `max`) and the eight words `none` to `ultra`
    // are drawn as a track (their stops are 38.7 and 33.1 points apart on the card, over the 28 that a finger needs: `window_tests/effort_card.rs`
    // presses every point of them), and nine are the new limit: the rows say them.
    let seven = with_levels(&[("off", "Off"), ("minimal", "Minimal"), ("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Xhigh"), ("max", "Max")]);
    assert!(takes_a_card(&seven), "seven levels are drawn since build86");
    assert!(takes_a_card(&with_levels(&EIGHT)), "eight are the most");
    let mut nine = EIGHT.to_vec();
    nine.insert(1, ("minimum2", "Mid"));
    assert!(!takes_a_card(&with_levels(&nine)), "nine levels (a word out of its place besides)");
    let mut ten = with_levels(&EIGHT);
    ten.levels.insert(0, level("default", "Default", false));
    ten.levels.push(level("turbo", "Turbo", false));
    assert!(!takes_a_card(&ten), "ten levels, a new top word and a default among them: more than eight are the rows of the list");
    assert!(takes_a_card(&with_levels(&[("off", "Off"), ("minimal", "Minimal"), ("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Xhigh")])), "six");
    // A name that is on no scale, a level out of its place and two of the same height have no track to stand along.
    let mut turbo = control("Claude", &fixtures::claude_code());
    turbo.levels.insert(2, level("turbo", "turbo", false));
    assert!(!takes_a_card(&turbo), "a word that is on no scale");
    assert!(!takes_a_card(&with_levels(&[("high", "High"), ("low", "Low"), ("medium", "Medium")])), "high before low");
    assert!(!takes_a_card(&with_levels(&[("low", "Low"), ("low2", "low"), ("high", "High")])), "two lows");
    assert!(!takes_a_card(&with_levels(&[("slow", "Slow"), ("fast", "Fast"), ("faster", "Faster")])), "words of no order");
    assert!(!takes_a_card(&with_levels(&[("max", "Max"), ("ultra", "Ultra"), ("high", "High")])), "ultra is over max, so high after them is out of its place");
    // One level with a rank and a ring is no scale either, and two levels are a switch or two rows, never a track.
    assert!(!takes_a_card(&with_levels(&[("default", "Default"), ("auto", "Auto"), ("high", "High")])), "a ring, a ring and one rank");
    assert!(!takes_a_card(&with_levels(&[("low", "Low"), ("high", "High")])), "two levels");
    assert!(!takes_a_card(&control("Cursor", &fixtures::cursor_boolean())), "Cursor's On and Off");
    assert!(!takes_a_card(&control("omp", &fixtures::omp_non_reasoning())), "omp's Off and Auto on a model that does not reason");
    assert_eq!((LEAST_STOPS, MOST_STOPS, KNOWN_BEFORE_A_NEW_TOP), (3, 8, 3));
}

#[test]
fn no_level_lit_and_no_id_have_no_card() {
    let mut unlit = control("Claude", &fixtures::claude_code());
    unlit.levels.iter_mut().for_each(|level| level.current = false);
    assert!(!takes_a_card(&unlit), "no level in use: no place to put the handle");
    let mut nameless = control("Claude", &fixtures::claude_code());
    nameless.levels_id = None;
    assert!(!takes_a_card(&nameless), "no id to send the choice under");
}

#[test]
fn the_places_of_the_stops_are_even_along_the_track() {
    let stops = Stops::of(&control("Claude", &fixtures::claude_code())).expect("Claude");
    let places: Vec<f32> = (0..stops.len()).map(|index| stops.place(index)).collect();
    assert_eq!(places, [0.0, 0.25, 0.5, 0.75, 1.0]);
    let codex = Stops::of(&control("Codex", &fixtures::codex())).expect("Codex");
    assert_eq!((0..codex.len()).map(|index| codex.place(index)).collect::<Vec<_>>(), [0.0, 1.0 / 3.0, 2.0 / 3.0, 1.0]);
}

#[test]
fn a_step_goes_one_stop_and_stops_at_the_ends() {
    let stops = Stops::of(&control("Codex", &fixtures::codex())).expect("Codex");
    assert_eq!(stops.step(0, 1), 1);
    assert_eq!(stops.step(1, -1), 0);
    assert_eq!(stops.step(0, -1), 0, "no stop before the first");
    assert_eq!(stops.step(stops.top(), 1), stops.top(), "none after the last");
    assert_eq!(stops.top(), 3);
}

#[test]
fn the_agents_own_choices_are_default_provider_default_and_auto() {
    assert!(is_own_choice(&level("default", "Default", false)));
    assert!(is_own_choice(&level("default", "Provider default", false)));
    assert!(is_own_choice(&level("auto", "Auto", false)));
    assert!(!is_own_choice(&level("low", "Low", false)));
    assert!(!is_own_choice(&level("off", "Off", false)), "Off is the bottom of the scale, not the agent's choice");
}

/// The least that two stops may be apart, in points: `build86_effort_like_the_video` (e2) allows eight levels only while the track keeps this much between them.
const BETWEEN_STOPS: f32 = 28.0;

/// The eight words that make the longest list, in the order the agents say them.
const EIGHT: [(&str, &str); 8] =
    [("none", "None"), ("minimal", "Minimal"), ("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Xhigh"), ("max", "Max"), ("ultra", "Ultra")];

/// What Codex's menu shows on the owner's screenshot of 2026-10-27 (model `6.1 Sol`, `Effort  Ultra`, the list `Low, Medium, High, Xhigh, Max, Ultra`
/// with `Ultra` ticked): the adapter's own words, each with the value it is asked for by. It is `codex_new`'s control with the six levels put in.
fn codex_six() -> ModelControl {
    let mut control = control("Codex", &fixtures::codex_new());
    let words = [("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Xhigh"), ("max", "Max"), ("ultra", "Ultra")];
    control.levels = words.iter().map(|(value, label)| level(value, label, *value == "ultra")).collect();
    control
}

#[test]
fn codex_with_low_to_ultra_gets_the_track_and_the_agents_own_six_words_in_its_own_order() {
    // The fault of the owner's screenshot: `rank_of` knew no place for `ultra`, the list was "not in order" and the menu kept the old row and list.
    let control = codex_six();
    let codex = Stops::of(&control).expect("Codex's six levels have a card");
    assert_eq!(names(&codex), ["Low", "Medium", "High", "Xhigh", "Max", "Ultra"]);
    assert_eq!((codex.len(), codex.current, codex.top()), (6, 5, 5), "the handle is at the top stop, which is Ultra, the one that is lit");
    assert_eq!(codex.default, None, "Codex names no default: nothing is called Recommended");
    assert_eq!(codex.id, control.levels_id.clone().expect("an id"), "a level is asked for by the id the agent gave");
    assert_eq!(codex.stops.iter().map(|stop| stop.value.as_str()).collect::<Vec<_>>(), ["low", "medium", "high", "xhigh", "max", "ultra"], "the values are the agent's");
    // The same words as the old list, in the order that says `ultra` is above `max`: it is the one rank that was missing.
    assert!(takes_a_card(&with_levels(&[("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Xhigh"), ("max", "Max"), ("ultra", "Ultra")])));
    assert!(!takes_a_card(&with_levels(&[("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Xhigh"), ("ultra", "Ultra"), ("max", "Max")])), "ultra then max is out of order");
}

#[test]
fn eight_levels_make_a_track_whose_stops_are_a_finger_apart_and_seven_are_a_little_wider() {
    // The geometry is the card's: a track of CARD_W less its two pads and the line, the first and the last stop half a handle and the air (PAD) inside its ends.
    let way = CARD_W - 2.0 * CARD_PAD - 2.0 - 2.0 * PAD;
    // (Mended for the thin strip, A868 to A874: the air at the end of the track is 2 points and not 4, so the way is 238 and not 230.)
    assert_eq!(way, 238.0);
    let eight = Stops::of(&with_levels(&EIGHT)).expect("eight");
    assert_eq!((eight.len(), eight.top()), (8, 7));
    assert!((way / eight.top() as f32 - 34.0).abs() < 0.01, "eight stops are 34.0 points apart");
    assert!(way / eight.top() as f32 >= BETWEEN_STOPS, "and that is at least the {BETWEEN_STOPS} points that the brief keeps (the finger needs {})", crate::controls::HIT);
    let seven = Stops::of(&with_levels(&EIGHT[1..])).expect("seven");
    assert_eq!(seven.len(), 7);
    assert!((way / seven.top() as f32 - 39.67).abs() < 0.01, "seven stops are 39.7 points apart");
    assert!(way / seven.top() as f32 > way / eight.top() as f32, "seven are further apart than eight");
    // The places are even and the keys step one stop, as for any other list.
    assert_eq!(eight.place(7), 1.0);
    assert_eq!((eight.step(3, 1), eight.step(0, -1), eight.step(7, 1)), (4, 0, 7));
}

#[test]
fn a_last_level_that_no_table_knows_is_a_top_when_at_least_three_known_levels_rise_before_it() {
    // The agent's newest name for its highest level (the next model's `Ultra`) is drawn as the agent words it, and only on a list that is a scale.
    let known = [("low", "Low"), ("medium", "Medium"), ("high", "High")];
    let with_top = |top: (&'static str, &'static str), before: &[(&'static str, &'static str)]| {
        let mut words = before.to_vec();
        words.push(top);
        with_levels(&words)
    };
    let drawn = Stops::of(&with_top(("hyperdrive", "Hyperdrive"), &known)).expect("three known levels and a new top");
    assert_eq!(names(&drawn), ["Low", "Medium", "High", "Hyperdrive"], "the word is the agent's and is not renamed or capitalised by the card");
    assert_eq!(drawn.stops[3].value, "hyperdrive");
    assert!(!drawn.stops[3].own, "a new top is a point of the scale and not the agent's own choice");
    // Two known levels are not enough: it is not told that the word is the top of a scale.
    assert!(!takes_a_card(&with_top(("hyperdrive", "Hyperdrive"), &known[..2])), "two known levels and a new word");
    assert!(!takes_a_card(&with_top(("hyperdrive", "Hyperdrive"), &[("default", "Default"), ("low", "Low"), ("medium", "Medium")])), "a default is not a rank: two known levels");
    // An agent's own default among them is not counted, but it is a stop: Default, three known levels, a new top.
    let with_default = with_top(("hyperdrive", "Hyperdrive"), &[("default", "Default"), ("low", "Low"), ("medium", "Medium"), ("high", "High")]);
    let drawn = Stops::of(&with_default).expect("a default, three known levels and a new top");
    assert_eq!((drawn.len(), drawn.default), (5, Some(0)));
    // Only the LAST level may be a word that nobody knows: one in the middle, or two new words, or a new word before an own choice keep the rows.
    let mut middle = with_top(("max", "Max"), &known);
    middle.levels.insert(1, level("hyperdrive", "Hyperdrive", false));
    assert!(!takes_a_card(&middle), "a new word in the middle");
    assert!(!takes_a_card(&with_top(("hyperdrive2", "Hyperdrive Two"), &[("low", "Low"), ("medium", "Medium"), ("high", "High"), ("hyperdrive", "Hyperdrive")])), "two new words in a row");
    let mut before_default = with_top(("hyperdrive", "Hyperdrive"), &known);
    before_default.levels.push(level("default", "Default", false));
    assert!(!takes_a_card(&before_default), "the new word is not the last level when an own choice follows it");
    // A known top before the new one keeps its rank: the new word may stand after `max` as well as after `high`.
    assert!(takes_a_card(&with_top(("hyperdrive", "Hyperdrive"), &[("low", "Low"), ("medium", "Medium"), ("high", "High"), ("xhigh", "Xhigh"), ("max", "Max")])));
    // And a list of eight with a new word at the end is a track too, nine are not.
    assert!(takes_a_card(&with_top(("hyperdrive", "Hyperdrive"), &EIGHT[..7])), "seven known levels and a new top: eight");
    assert!(!takes_a_card(&with_top(("hyperdrive", "Hyperdrive"), &EIGHT)), "eight known levels and a new top: nine");
}

/// One row of the table of the agents' real level words: who says them, where Cursio has them from, the words in the agent's order, and either that
/// they get a track or the reason that they do not.
pub(super) struct Row {
    pub(super) who: &'static str,
    source: &'static str,
    levels: Vec<&'static str>,
    pub(super) why_not: Option<&'static str>,
}

/// The table, oldest list first: of two rows of one agent the later is the list that the agent says now (`real_levels.rs` reads it so).
pub(super) fn rows() -> Vec<(Row, ModelControl)> {
    let from = |who: &'static str, source: &'static str, said: serde_json::Value, why_not: Option<&'static str>| {
        let control = control(who, &said);
        let levels = control.levels.iter().map(|level| level.label.clone()).map(|label| &*Box::leak(label.into_boxed_str())).collect();
        (Row { who, source, levels, why_not }, control)
    };
    let mut table = vec![
        from("Claude", "chat_options::fixtures::claude_code (claude-agent-acp: `effort`)", fixtures::claude_code(), None),
        from("Codex", "fixtures::codex (the adapter of 2026-10: `reasoning_effort`)", fixtures::codex(), None),
        from("Codex", "fixtures::codex_new (codex-acp 2.2.2: `Xhigh` on the capitalised effort)", fixtures::codex_new(), None),
        from("Cursor", "fixtures::cursor_select (`effort` as a select)", fixtures::cursor_select(), None),
        from("Cursor", "fixtures::cursor_boolean (`thinking` is a boolean: no list of levels)", fixtures::cursor_boolean(), Some("Cursor's thinking is an On and an Off, a switch with no levels")),
        from("OpenCode", "fixtures::opencode (the variants of a model: `effort`, titled Thinking)", fixtures::opencode(), None),
        from("pi", "fixtures::pi (pi-acp 0.0.25: `thought_level`, `Thinking: off` to `Thinking: xhigh`)", fixtures::pi(), None),
        from("omp", "fixtures::omp_reasoning (a model that reasons: Off, Auto, then the levels)", fixtures::omp_reasoning(), None),
        from(
            "omp",
            "fixtures::omp_non_reasoning (a model that does not reason)",
            fixtures::omp_non_reasoning(),
            Some("Off and Auto only: two levels, and Auto is the agent's own choice, so there is no scale to put a track along"),
        ),
        from("dsh", "fixtures::dsh (`reasoning_effort`: Provider default, Low, Medium, High)", fixtures::dsh(), None),
    ];
    // Gemini and Grok say no thought_level at all (the cards of `vendors` keep their look for the day that they do): nothing to draw a track for.
    let gemini = chat_options::footer("Gemini", &fixtures::learned(&fixtures::gemini())).model.expect("Gemini has a model control");
    table.push((Row { who: "Gemini", source: "fixtures::gemini (no configOptions: models and modes only)", levels: Vec::new(), why_not: Some("no thought_level option: the agent says no levels") }, gemini));
    let codex_six = codex_six();
    table.push((
        Row {
            who: "Codex",
            source: "the owner's screenshot of 2026-10-27 (6.1 Sol)",
            levels: codex_six.levels.iter().map(|level| &*Box::leak(level.label.clone().into_boxed_str())).collect(),
            why_not: None,
        },
        codex_six,
    ));
    table
}

#[test]
fn every_real_level_list_that_cursio_knows_has_a_track_or_a_reason_that_it_has_not() {
    let mut said = Vec::new();
    for (row, control) in rows() {
        let card = takes_a_card(&control);
        match row.why_not {
            None => assert!(card, "{} ({}): {:?} has no track, and no reason is given for it", row.who, row.source, row.levels),
            Some(why) => assert!(!card, "{} ({}): {:?} has a track, against the reason `{why}`", row.who, row.source, row.levels),
        }
        said.push(format!("{} | {} | {}", row.who, row.levels.join(", "), row.why_not.map_or_else(|| format!("a track of {} stops", control.levels.len()), |why| format!("no track: {why}"))));
    }
    // The table is the report's: the words in each agent's order, and how many stops each track has.
    let table = said.join("\n");
    assert!(table.contains("Codex | Low, Medium, High, Xhigh, Max, Ultra | a track of 6 stops"), "{table}");
    assert!(table.contains("Claude | Default, Low, Medium, High, Max | a track of 5 stops"), "{table}");
    assert!(table.contains("pi | Off, Minimal, Low, Medium, High, Xhigh | a track of 6 stops"), "{table}");
    assert!(table.contains("Gemini |  | no track"), "{table}");
}
