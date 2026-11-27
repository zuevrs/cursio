//! What the page `Places` is made of (b2703): a card of facts and a card of limits for each row of the table, each limit a row with its amount in words, a title for each row that no other row
//! has, and a row that is added to the table is on the page with no line of the page written for it. The page in its window is in `window_tests/places_page.rs`, its place in the list in
//! `tests/places.rs`.

use super::*;
use crate::plugin_host::places::{Limit, PERMISSION, Take};
use crate::settings_kit_rules as rules;

/// The names of the places in a plan, in order: a heading that stands over a line about the place (the cards of limits have a heading and no line).
fn places_named(plan: &[Part]) -> Vec<&'static str> {
    plan.windows(2).filter_map(|pair| if let [Part::Heading(title), Part::About(_)] = pair { Some(*title) } else { None }).collect()
}

/// Every row of a plan, in order, whatever card it is in.
fn rows_of(plan: &[Part]) -> Vec<&Planned> {
    plan.iter().filter_map(|part| if let Part::Row(row) = part { Some(row) } else { None }).collect()
}

/// The cards of a plan in order, each as its heading and how many rows it has.
fn cards_of(plan: &[Part]) -> Vec<(&'static str, usize)> {
    let mut cards: Vec<(&'static str, usize)> = Vec::new();
    for part in plan {
        match part {
            Part::Heading(title) => cards.push((*title, 0)),
            Part::About(_) => {}
            Part::Row(_) => cards.last_mut().expect("a heading comes before the rows").1 += 1,
        }
    }
    cards
}

#[test]
fn the_plan_is_one_block_for_each_row_of_the_table_in_its_order_and_nothing_else() {
    let plan = plan_of(&places::TABLE);
    assert_eq!(places_named(&plan), places::TABLE.iter().map(|place| place.id).collect::<Vec<_>>(), "a block for each place, by its id, in the order of the table");
    for place in &places::TABLE {
        let at = plan.iter().position(|part| matches!(part, Part::Heading(title) if *title == place.id)).expect("a heading");
        let Some(Part::About(about)) = plan.get(at + 1) else { panic!("{}: a line under the id says what the place is", place.id) };
        assert!(about.chars().next().is_some_and(char::is_uppercase) && about.ends_with('.'), "{}: a sentence: {about}", place.id);
    }
    // A heading, its line, four rows (how it is filled, the data, the rule, the permission), a heading for the limits and a row for each limit: the page has no part that the table does not say.
    let parts: usize = places::TABLE.iter().map(|place| 6 + 1 + (place.limits)().len()).sum();
    assert_eq!(plan.len(), parts, "the page is the table and nothing else");
}

#[test]
fn a_block_says_how_its_place_is_filled_its_data_its_rule_its_permission_and_every_limit_by_the_table() {
    for place in &places::TABLE {
        let plan = plan_of(std::slice::from_ref(place));
        let rows = rows_of(&plan);
        let limits = (place.limits)();
        assert_eq!(rows.len(), 4 + limits.len(), "{}", place.id);
        let slug = place.id.replace('.', "-");
        // How it is filled: with a call, or by the table of the manifest that the place names.
        let filled = rows[0].value.as_ref().expect("what it is filled with");
        assert_eq!(rows[0].title, format!("How {} is filled", place.id));
        match place.fill {
            Fill::Call => assert_eq!(filled.0, "ui.place.set", "{}", place.id),
            Fill::Manifest(table) => assert_eq!(filled.0, format!("{table} in plugin.toml"), "{}", place.id),
        }
        assert_eq!(filled.1, format!("place-{slug}-fill"));
        // The data and the rule are words under their titles, with no control at the right.
        assert_eq!((rows[1].title, rows[1].detail.as_deref(), rows[1].value.is_none()), (format!("Data of {}", place.id).as_str(), Some(place.shape), true), "{}", place.id);
        assert_eq!((rows[2].title, rows[2].detail.as_deref(), rows[2].value.is_none()), (format!("Rule of {}", place.id).as_str(), Some(place.rule), true), "{}", place.id);
        // The permission: the word that a plugin declares, and how it is written.
        assert_eq!(rows[3].title, format!("Permission for {}", place.id));
        assert_eq!(rows[3].value, Some((place.permission.to_string(), format!("place-{slug}-permission"))), "{}", place.id);
        assert_eq!(rows[3].detail.as_deref(), Some(format!("Written as capabilities = [\"{}\"] in plugin.toml.", place.permission).as_str()), "{}", place.id);
        // Every limit is a row, by its name and its amount, in the order of the table.
        for (at, limit) in limits.iter().enumerate() {
            let row = rows[4 + at];
            assert_eq!(row.title, limit.what, "{}: limit {at}", place.id);
            assert_eq!(row.value, Some((amount_words(limit.amount), format!("place-{slug}-limit-{at}"))), "{}: limit {at}", place.id);
            assert!(row.detail.is_none(), "a limit is a name and an amount");
        }
    }
}

#[test]
fn a_row_added_to_the_table_is_on_the_page_with_its_own_numbers_and_no_line_of_the_page_was_written_for_it() {
    fn pockets() -> Vec<Limit> {
        vec![Limit { what: "Pockets of a badge", amount: Amount::Count(3) }, Limit { what: "Words of a badge", amount: Amount::Letters(1) }]
    }
    let badge = Place { id: "tab.badge", what: "a badge on a tab", fill: Fill::Call, shape: "{ text }", take: Take::NOTHING, rule: "It is short.", limits: pockets, permission: PERMISSION };
    let table = [places::BACKGROUND, places::PANE_CHIP, badge];
    let plan = plan_of(&table);
    assert_eq!(places_named(&plan), ["thread.background", "pane.chip", "tab.badge"], "the new place has its block, after the others");
    let alone = plan_of(&[badge]);
    let rows = rows_of(&alone);
    assert_eq!(
        rows.iter().map(|row| row.title).collect::<Vec<_>>(),
        ["How tab.badge is filled", "Data of tab.badge", "Rule of tab.badge", "Permission for tab.badge", "Pockets of a badge", "Words of a badge"],
        "its facts are rows by their titles, and its limits are the rows of its own table"
    );
    assert_eq!(cards_of(&alone), [("tab.badge", 4), ("Limits of tab.badge", 2)], "its facts are a card and its limits another");
    assert_eq!(rows[0].value.as_ref().map(|value| value.0.as_str()), Some("ui.place.set"));
    assert_eq!((rows[1].detail.as_deref(), rows[2].detail.as_deref()), (Some("{ text }"), Some("It is short.")));
    assert_eq!(rows[4].value, Some(("3".to_string(), "place-tab-badge-limit-0".to_string())));
    assert_eq!(rows[5].value, Some(("1 letter".to_string(), "place-tab-badge-limit-1".to_string())));
    // The words that find it in a search carry its id and what it is, so that no row of it is found only by the words that every place has.
    assert!(rows.iter().all(|row| row.words.contains("tab.badge") && row.words.contains("a badge on a tab")));
    // The blocks of the others are as they were.
    for place in [places::BACKGROUND, places::PANE_CHIP] {
        assert_eq!(rows_of(&plan_of(&[place])).len(), 4 + (place.limits)().len(), "{}", place.id);
    }
}

/// A place with `N` limits, to read what the page makes of any number of them.
fn limits_of<const N: usize>() -> Vec<Limit> {
    (0..N).map(|at| Limit { what: kept(&format!("Limit number {at}")), amount: Amount::Count(at as u64 + 1) }).collect()
}

#[test]
fn whatever_the_number_of_limits_of_a_place_every_card_of_the_page_has_two_rows_to_eight() {
    assert_eq!(CARD_MOST, rules::CARD_ROWS.1, "the page cuts its cards where the kit's rule does");
    let makers: [fn() -> Vec<Limit>; 10] =
        [limits_of::<0>, limits_of::<1>, limits_of::<2>, limits_of::<3>, limits_of::<7>, limits_of::<8>, limits_of::<9>, limits_of::<16>, limits_of::<17>, limits_of::<30>];
    for limits in makers {
        let place = Place { id: "tab.badge", what: "a badge on a tab", fill: Fill::Call, shape: "{ text }", take: Take::NOTHING, rule: "It is short.", limits, permission: PERMISSION };
        let plan = plan_of(&[place]);
        let count = limits().len();
        assert_eq!(rows_of(&plan).len(), 4 + count, "{count} limits: a row for each, and none twice");
        for (head, rows) in cards_of(&plan) {
            assert!((rules::CARD_ROWS.0..=rules::CARD_ROWS.1).contains(&rows), "{count} limits: the card `{head}` has {rows} rows");
        }
    }
}

#[test]
fn an_amount_is_said_the_way_a_person_says_it() {
    assert_eq!(amount_words(Amount::Count(16)), "16");
    assert_eq!(amount_words(Amount::PerSecond(10)), "10 a second");
    assert_eq!(amount_words(Amount::Letters(1)), "1 letter");
    assert_eq!(amount_words(Amount::Letters(120)), "120 letters");
    assert_eq!(amount_words(Amount::Bytes(1)), "1 byte");
    assert_eq!(amount_words(Amount::Bytes(128)), "128 bytes");
    assert_eq!(amount_words(Amount::MiB(2)), "2 MiB");
    assert_eq!(amount_words(Amount::Mpx(4)), "4 megapixels");
    assert_eq!(amount_words(Amount::Steps(8.0)), "from 0 to 8");
    assert_eq!(amount_words(Amount::Points(40.0)), "40 points");
    assert_eq!(amount_words(Amount::Points(2.5)), "2.5 points", "a number with a fraction keeps it");
}

#[test]
fn a_place_has_limits_that_say_what_they_hold_and_no_two_of_its_limits_have_one_name() {
    for place in &places::TABLE {
        let limits = (place.limits)();
        assert!(!limits.is_empty(), "{}: a place has limits", place.id);
        let mut names: Vec<&str> = limits.iter().map(|limit| limit.what).collect();
        assert!(names.iter().all(|name| !name.is_empty() && name.chars().next().is_some_and(char::is_uppercase)), "{}: a limit says what it holds, with a capital: {names:?}", place.id);
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), limits.len(), "{}: a limit has a name of its own", place.id);
        for limit in &limits {
            let counted = match limit.amount {
                Amount::Count(n) | Amount::PerSecond(n) | Amount::Letters(n) | Amount::Bytes(n) | Amount::MiB(n) | Amount::Mpx(n) => n as f32,
                Amount::Steps(n) | Amount::Points(n) => n,
            };
            assert!(counted > 0.0, "{}: {} holds nothing: a limit of none is no limit but a refusal", place.id, limit.what);
        }
    }
}

#[test]
fn no_two_rows_of_the_page_have_one_title_because_the_search_goes_to_a_row_by_its_title() {
    // The red run of this was the walk of every row (`lit_rows_walk`): the rows `Data`, `Rule` and `Permission` of the two places had one title each, the search lit both, and the light
    // that the walk read was the second one's, a page below the window.
    let mut titles: Vec<&str> = rows_of(&plan_of(&places::TABLE)).iter().map(|row| row.title).collect();
    let total = titles.len();
    titles.sort_unstable();
    titles.dedup();
    assert_eq!(titles.len(), total, "a title that two rows have is a row that the search cannot go to");
}

#[test]
fn a_probe_is_named_by_its_place_and_no_two_rows_share_one() {
    let mut probes: Vec<String> = places_plan()
        .into_iter()
        .filter_map(|part| if let Part::Row(row) = part { row.value.map(|(_, probe)| probe) } else { None })
        .collect();
    assert!(probes.iter().all(|probe| probe.starts_with("place-")), "{probes:?}");
    assert!(probes.contains(&"place-thread-background-fill".to_string()) && probes.contains(&"place-pane-chip-permission".to_string()), "{probes:?}");
    let total = probes.len();
    probes.sort();
    probes.dedup();
    assert_eq!(probes.len(), total, "a name that is two rows' is a press that cannot tell them apart");
}
