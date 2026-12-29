use super::*;

#[test]
fn a_snapshot_goes_through_the_wire_and_back_whole() {
    let snapshot = Snapshot {
        at: 1_797_388_187_000,
        basis: Basis { who: Some("Claude Code".into()), session: Some("s-1".into()), model: Some("sonnet".into()) },
        source: Source::ClaudeContext,
        scope: Scope::Window,
        window: Some(200_000),
        total: Some(21_600),
        free: Some(145_000),
        buffer: Some(33_000),
        categories: vec![Category {
            id: Known::TOOLS.into(),
            name: "System tools".into(),
            tokens: Some(8_100),
            measure: Measure::Estimated,
            items: vec![Item { id: "tools/1".into(), name: "Read".into(), kind: Kind::Tool, tokens: Some(420), measure: Measure::Estimated, detail: None, turn: None }],
        }],
        partial: true,
    };
    let wire = serde_json::to_string(&snapshot).expect("serialises");
    assert_eq!(serde_json::from_str::<Snapshot>(&wire).expect("reads"), snapshot);
}

#[test]
fn a_snapshot_that_says_little_is_read_with_nothing_made_up_for_what_it_leaves_out() {
    let snapshot: Snapshot = serde_json::from_str(r#"{"categories":[{"id":"x-messages","name":"Messages"}]}"#).expect("reads");
    assert_eq!((snapshot.window, snapshot.total, snapshot.free, snapshot.buffer), (None, None, None, None));
    assert_eq!(snapshot.categories[0].tokens, None, "a count that was not said is not a count of nothing");
    assert_eq!(snapshot.basis, Basis::default());
}

#[test]
fn a_snapshot_from_a_newer_program_is_read_by_this_one_for_what_it_knows() {
    let wire = r#"{"at":5,"source":"a_new_source","scope":"somewhere_else","a_new_field":[1,2,3],
        "categories":[{"id":"x-a","name":"A","tokens":10,"measure":"sampled","items":[{"id":"x-a/1","name":"n","kind":"a_new_kind","extra":true}]}]}"#;
    let snapshot: Snapshot = serde_json::from_str(wire).expect("an unknown word is a fallback and no failure");
    assert_eq!((snapshot.source, snapshot.scope), (Source::Unknown, Scope::Window));
    assert_eq!(snapshot.categories[0].measure, Measure::Estimated, "what is not known to have been counted is an estimate, never a count");
    assert_eq!(snapshot.categories[0].items[0].kind, Kind::Other);
}

#[test]
fn a_snapshot_is_of_the_thread_the_agent_and_the_model_that_made_it() {
    let made = Basis { who: Some("omp".into()), session: Some("s-1".into()), model: Some("m-1".into()) };
    assert!(made.fits(&made.clone()));
    assert!(!made.fits(&Basis { session: Some("s-2".into()), ..made.clone() }), "another session");
    assert!(!made.fits(&Basis { who: Some("Claude Code".into()), ..made.clone() }), "another agent");
    assert!(!made.fits(&Basis { model: Some("m-2".into()), ..made.clone() }), "another model");
    assert!(made.fits(&Basis::default()), "a part that is not known yet is no part that differs");
    assert!(Basis::default().fits(&made), "and neither is one that was not known when it was made");
}

#[test]
fn an_agents_own_category_gets_a_stable_id_from_its_words() {
    assert_eq!(own_id("Memory files"), "x-memory-files");
    assert_eq!(own_id("  System   context! "), "x-system-context");
    assert_eq!(own_id("Память"), "x-память");
    assert_eq!(own_id(" -- "), "x-unnamed");
    assert!(!Known::has(&own_id("Rules")), "an own id is never one of the nine");
    assert!(Known::has(Known::OTHER) && Known::has("rules") && !Known::has("x-rules"));
}
