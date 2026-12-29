//! omp 19.1.0 asks its `ask` tool as ONE `form` request that holds a whole HTML `<form>` (b3661): the form read (`omp_form`), the card that it is asked by, the answer that
//! goes back, and what the bridge does with it. THE COMMON FORM comes first, as the fixture: the one that omp makes of the older shape of questions
//! (`legacyQuestionsHtml`: a `fieldset` and a `legend` for each question, a radio or a checkbox in a `label` for each option, a `textarea` for a question with no options),
//! and every shape of answer is made from it. The shape of omp's own check is what `answered` keeps to (omp throws at an answer that breaks a rule, and the person's turn is
//! lost), so a rule that is broken is a card asked again, never a `data` that omp refuses. No real omp is run by a test: `MODEL_FORM` and `LEGACY` are two pages word for word from a
//! capture of the real omp 19.1.0 (with the `data` that it took), and the other frames are the ones that omp's types say.

use super::*;
use crate::acp::omp_form::{Answered, Retry, answered, card};
use crate::acp::omp_rpc::{OmpRpcBridge, cancel_for_unread_dialog};
use serde_json::Map;

/// What omp's `legacyQuestionsHtml` makes of three questions: one of one choice (the second is recommended), one of many, and one with no options.
const COMMON: &str = concat!(
    "<form>",
    "<fieldset><legend>Which database?</legend>",
    "<label><input type=\"radio\" name=\"db\" value=\"SQLite\" checked> SQLite \u{2014} embedded</label>",
    "<label><input type=\"radio\" name=\"db\" value=\"Postgres\"> Postgres \u{2014} a server</label>",
    "</fieldset>",
    "<fieldset><legend>Which checks?</legend>",
    "<label><input type=\"checkbox\" name=\"checks\" value=\"lint\"> lint</label>",
    "<label><input type=\"checkbox\" name=\"checks\" value=\"tests\" checked> tests</label>",
    "</fieldset>",
    "<fieldset><legend>Anything else?</legend><textarea name=\"notes\"></textarea></fieldset>",
    "</form>"
);

/// The page that the real omp 19.1.0 sent when a model asked with HTML of its own (word for word from a capture): a radio, a group of checkboxes, a text that stands after a line of words, a number.
const MODEL_FORM: &str = concat!(
    "<form><fieldset><legend>Which colour?</legend><label><input type=\"radio\" name=\"colour\" value=\"Red\" checked> Red</label><label><input type=\"radio\" name=\"colour\" value=\"Blue\"> Blue</label></fieldset>",
    "<fieldset><legend>Which sizes?</legend><label><input type=\"checkbox\" name=\"sizes\" value=\"S\"> S</label><label><input type=\"checkbox\" name=\"sizes\" value=\"M\"> M</label><label><input type=\"checkbox\" name=\"sizes\" value=\"L\"> L</label></fieldset>",
    "<p>A note for the order</p><textarea name=\"note\"></textarea><label>How many <input type=\"number\" name=\"count\" min=\"1\" max=\"9\" value=\"2\" required></label></form>"
);

/// What the real omp 19.1.0 made of the older list of `questions` (word for word from a capture): the option's description stands after its label, the recommended one is `checked`.
const LEGACY: &str = concat!(
    "<form><fieldset><legend>Which colour?</legend><label><input type=\"radio\" name=\"colour\" value=\"Red\" checked> Red \u{2014} warm</label><label><input type=\"radio\" name=\"colour\" value=\"Blue\"> Blue</label></fieldset>",
    "<fieldset><legend>Which sizes?</legend><label><input type=\"checkbox\" name=\"sizes\" value=\"S\"> S</label><label><input type=\"checkbox\" name=\"sizes\" value=\"M\"> M</label></fieldset>",
    "<fieldset><legend>A note for the order</legend><textarea name=\"note\"></textarea></fieldset></form>"
);

fn accept(content: Value) -> Value {
    json!({"action": "accept", "content": content})
}

fn properties(page: &str) -> Map<String, Value> {
    card(page, None).expect("a card").schema["properties"].as_object().expect("properties").clone()
}

/// The data that omp is sent for an answer, where it is sent at once.
fn data_of(page: &str, content: Value) -> Value {
    match answered(page, None, &accept(content)) {
        Answered::Data(data) => Value::Object(data),
        other => panic!("data was wanted: {other:?}"),
    }
}

/// The words of what a form is asked again for, by the field.
fn again_of(page: &str, content: Value) -> (Retry, Vec<String>) {
    match answered(page, None, &accept(content)) {
        Answered::Again { retry, lines } => (retry, lines),
        other => panic!("a card asked again was wanted: {other:?}"),
    }
}

fn titles(property: &Value, list: &str) -> Vec<String> {
    property[list].as_array().expect("a list").iter().map(|entry| entry["title"].as_str().expect("a title").to_string()).collect()
}

// ---- the common form, read

#[test]
fn the_common_form_is_one_card_of_three_questions_each_asked_by_the_words_of_its_legend() {
    let card = card(COMMON, None).expect("a card");
    assert_eq!(card.message, "Answer 3 questions", "the words that the questions of omp's own `ask` have");
    let properties = card.schema["properties"].as_object().expect("properties");
    let mut keys: Vec<&str> = properties.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["q0", "q0__other", "q1", "q1__other", "q2"], "a line of words of the person's own beside each group, and none beside a line of text");
    // Mended on purpose (b3681): the card used to list every field as required, whatever the page said, and so no field could be skipped. It lists what the page requires (`required` on a
    // control), and this page requires nothing: `acp/tests/omp_form_skip.rs` pins what a skip does.
    assert_eq!(card.schema["required"], json!([]));
    // A choice of one: the options by the places that they have in the form, the one that is ticked as the one that is recommended.
    let db = &properties["q0"];
    assert_eq!((db["type"].as_str(), db["title"].as_str()), (Some("string"), Some("Which database?")));
    assert_eq!(titles(db, "oneOf"), ["SQLite \u{2014} embedded", "Postgres \u{2014} a server"]);
    assert_eq!(db["oneOf"][1]["const"], "1");
    assert_eq!(db["default"], "0");
    assert!(db.get("description").is_none(), "the legend is the question and is not said twice: {db}");
    // A choice of many.
    let checks = &properties["q1"];
    assert_eq!((checks["type"].as_str(), checks["title"].as_str()), (Some("array"), Some("Which checks?")));
    assert_eq!(titles(&checks["items"], "anyOf"), ["lint", "tests"]);
    assert_eq!(checks["default"], json!(["1"]));
    // The words of the person's own.
    assert_eq!(properties["q0__other"]["title"], "Other (type your own)");
    // A question with no options.
    assert_eq!((properties["q2"]["type"].as_str(), properties["q2"]["title"].as_str()), (Some("string"), Some("Anything else?")));
}

#[test]
fn a_form_of_one_field_is_asked_by_its_question_and_not_by_a_count() {
    let card = card("<form><label>Name <input name=\"who\"></label></form>", None).expect("a card");
    assert_eq!(card.message, "Name");
    assert_eq!(card.schema["properties"]["q0"]["title"], "Name");
}

// ---- the frames that the real omp sent

#[test]
fn the_form_that_a_model_wrote_is_asked_and_answered_as_the_real_omp_took_it() {
    let asked = properties(MODEL_FORM);
    let mut keys: Vec<&str> = asked.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["q0", "q0__other", "q1", "q1__other", "q2", "q3"]);
    assert_eq!(asked["q0"]["title"], "Which colour?");
    assert_eq!(titles(&asked["q1"]["items"], "anyOf"), ["S", "M", "L"]);
    assert_eq!(asked["q2"]["title"], "A note for the order", "a text is asked by the words that stand before it");
    assert_eq!((asked["q3"]["title"].as_str(), asked["q3"]["type"].as_str()), (Some("How many"), Some("number")));
    assert_eq!((asked["q3"]["minimum"].clone(), asked["q3"]["maximum"].clone(), asked["q3"]["default"].clone()), (json!(1), json!(9), json!(2)));
    // The data that the real omp took (`form_data/answer.json`) and told the model of: "User answers:" and these.
    let data = data_of(MODEL_FORM, json!({"q0": "1", "q1": ["0", "1"], "q2": "by hand", "q3": 3}));
    assert_eq!(data, json!({"colour": "Blue", "sizes": ["S", "M"], "note": "by hand", "count": 3}));
}

#[test]
fn the_older_list_of_questions_that_omp_rebuilds_is_asked_by_its_legends_and_answered_by_its_ids() {
    let card = card(LEGACY, None).expect("a card");
    assert_eq!(card.message, "Answer 3 questions");
    let asked = card.schema["properties"].as_object().expect("properties");
    assert_eq!(titles(&asked["q0"], "oneOf"), ["Red \u{2014} warm", "Blue"], "the description is after the label, as omp wrote it");
    assert_eq!(asked["q0"]["default"], "0", "the one that is `checked` is the one that is recommended");
    assert_eq!(asked["q2"]["title"], "A note for the order");
    let data = data_of(LEGACY, json!({"q0": "1", "q1": ["0", "1"], "q2": "by hand"}));
    assert_eq!(data, json!({"colour": "Blue", "sizes": ["S", "M"], "note": "by hand"}), "the answer of `legacy_questions/answer.json`: the value of an option, not its words");
}

// ---- the answers, by shape

#[test]
fn a_radio_a_group_of_checkboxes_and_a_text_are_answered_as_omp_takes_them() {
    let data = data_of(COMMON, json!({"q0": "1", "q1": ["0", "1"], "q2": "all of it"}));
    assert_eq!(data, json!({"db": "Postgres", "checks": ["lint", "tests"], "notes": "all of it"}), "a radio gives its value, a group a list, a text its text");
    // Nothing ticked in a group is an empty list, which omp's own answer has too; a text that is empty is its empty text.
    let data = data_of(COMMON, json!({"q0": "0", "q1": [], "q2": ""}));
    assert_eq!(data, json!({"db": "SQLite", "checks": [], "notes": ""}));
}

#[test]
fn the_words_of_the_persons_own_stand_in_the_place_of_a_radio_and_join_the_list_of_a_group() {
    let data = data_of(COMMON, json!({"q0__other": "  MySQL  ", "q1": ["0"], "q1__other": "docs", "q2": "x"}));
    assert_eq!(data["db"], "MySQL", "the words stand for the value of a radio, trimmed");
    assert_eq!(data["checks"], json!(["lint", "docs"]), "and are the last of the list of a group");
    // Words that are blank are no answer.
    let data = data_of(COMMON, json!({"q0": "0", "q0__other": "   ", "q1": [], "q1__other": "", "q2": "x"}));
    assert_eq!((data["db"].clone(), data["checks"].clone()), (json!("SQLite"), json!([])));
    // A group in which the words are a value that an option has already says that option once: omp throws at a value that comes twice.
    let data = data_of(COMMON, json!({"q0": "0", "q1": ["0"], "q1__other": "lint", "q2": "x"}));
    assert_eq!(data["checks"], json!(["lint"]), "{data}");
}

#[test]
fn an_answer_that_was_let_go_of_is_nothing_answered() {
    for result in [json!({"action": "cancel"}), json!({"action": "decline"}), json!({"action": "accept"}), json!({"action": "accept", "content": 5}), json!({})] {
        assert_eq!(answered(COMMON, None, &result), Answered::Cancelled, "{result}");
    }
}

#[test]
fn a_single_checkbox_is_a_yes_or_a_no_and_gives_its_value_or_nothing() {
    let page = "<form><label><input type=\"checkbox\" name=\"agree\" value=\"yes\"> I agree to the terms</label></form>";
    let asked = properties(page);
    assert_eq!(asked["q0"]["type"], "boolean");
    assert_eq!(asked["q0"]["title"], "I agree to the terms");
    assert!(!asked.contains_key("q0__other"), "one option has nothing to be other than");
    assert_eq!(data_of(page, json!({"q0": true})), json!({"agree": "yes"}), "the value of the checkbox, as omp's own form gives it");
    assert_eq!(data_of(page, json!({"q0": false})), json!({}), "and nothing where it is not ticked");
    assert_eq!(data_of("<form><input type=\"checkbox\" name=\"on\"></form>", json!({"q0": true})), json!({"on": "on"}), "`on` where it has no value");
    // A single checkbox that is required cannot be answered with a no.
    let page = "<form><label><input type=\"checkbox\" name=\"agree\" required> I agree</label></form>";
    let (retry, lines) = again_of(page, json!({"q0": false}));
    assert_eq!((retry.again.len(), lines), (1, vec!["I agree: Required".to_string()]));
    // Where the question is not the words of the option, the words of the option stand under it.
    let page = "<form><p>Please confirm:</p><label><input type=\"checkbox\" name=\"ok\"> The backup is done</label></form>";
    let asked = properties(page);
    assert_eq!((asked["q0"]["title"].as_str(), asked["q0"]["description"].as_str()), (Some("Please confirm:"), Some("The backup is done")));
}

#[test]
fn a_select_is_a_choice_of_one_with_the_options_that_can_be_chosen_and_no_words_of_its_own() {
    let page = "<form><label for=\"size\">Size</label><select id=\"size\" name=\"size\"><option value=\"\" disabled>Choose</option><option value=\"s\">Small</option><option value=\"m\" selected>Medium</option><option>Large</option></select></form>";
    let asked = properties(page);
    assert_eq!(asked["q0"]["title"], "Size", "the label that names it by `for`");
    assert_eq!(titles(&asked["q0"], "oneOf"), ["Small", "Medium", "Large"], "the one that is disabled is not offered");
    assert_eq!(asked["q0"]["oneOf"][0]["const"], "1", "the place of an option is its place in the form, whether the ones before it are offered or not");
    assert_eq!(asked["q0"]["default"], "2");
    assert!(!asked.contains_key("q0__other"), "a select has no words of the person's own");
    assert_eq!(data_of(page, json!({"q0": "3"})), json!({"size": "Large"}), "an option that has no value gives its words");
    // One that is never chosen has its first option ticked, as omp's own form has it.
    let page = "<form><select name=\"mode\"><option value=\"a\">A</option><option value=\"b\">B</option></select></form>";
    assert_eq!(properties(page)["q0"]["default"], "0");
    // A select of many is a list.
    let page = "<form><select name=\"t\" multiple><option value=\"a\">A</option><option value=\"b\" selected>B</option></select></form>";
    let asked = properties(page);
    assert_eq!((asked["q0"]["type"].as_str(), asked["q0"]["default"].clone()), (Some("array"), json!(["1"])));
    assert_eq!(data_of(page, json!({"q0": ["0", "1"]})), json!({"t": ["a", "b"]}));
}

#[test]
fn a_number_a_password_and_a_line_of_text_are_asked_with_what_the_form_says_of_them() {
    let page = concat!(
        "<form>",
        "<label>Port <input type=\"number\" name=\"port\" min=\"1\" max=\"65535\" value=\"8080\" required></label>",
        "<label>Token <input type=\"password\" name=\"token\"></label>",
        "<label>Name <input name=\"who\" value=\"Ann\" minlength=\"2\" maxlength=\"20\" placeholder=\"first name\"></label>",
        "</form>"
    );
    let asked = properties(page);
    assert_eq!((asked["q0"]["type"].as_str(), asked["q0"]["minimum"].clone(), asked["q0"]["maximum"].clone(), asked["q0"]["default"].clone()), (Some("number"), json!(1), json!(65535), json!(8080)));
    assert_eq!(asked["q1"]["writeOnly"], json!(true), "a password is typed masked");
    assert_eq!((asked["q2"]["default"].as_str(), asked["q2"]["minLength"].clone(), asked["q2"]["maxLength"].clone()), (Some("Ann"), json!(2), json!(20)));
    assert_eq!(asked["q2"]["description"], "first name", "the placeholder is said under the question");
    // A number is a number in the data, and a text is its text.
    let data = data_of(page, json!({"q0": 9090, "q1": "s3cret", "q2": "Bob"}));
    assert_eq!(data, json!({"port": 9090, "token": "s3cret", "who": "Bob"}));
    assert_eq!(data_of(page, json!({"q0": 80.0, "q1": "x", "q2": "Bob"}))["port"], json!(80), "a whole number is whole");
    assert_eq!(data_of(page, json!({"q0": 2.5, "q1": "x", "q2": "Bob"}))["port"], json!(2.5));
}

#[test]
fn what_stands_before_a_field_is_its_question_and_the_rest_of_what_stands_around_it_is_its_note() {
    let page = concat!(
        "<form><h2>Deploy</h2><p>Nothing is changed until the end.</p><ul><li>staging</li><li>production</li></ul>",
        "<p>Which target?</p><label><input type=\"radio\" name=\"t\" value=\"a\"> staging</label><label><input type=\"radio\" name=\"t\" value=\"b\"> production</label>",
        "<pre>\n  one\n  two\n</pre><table><tr><th>a</th><th>b</th></tr><tr><td>1</td><td>2</td></tr></table>",
        "<p>Tell us why.</p><input type=\"text\" name=\"why\"></form>"
    );
    let asked = properties(page);
    assert_eq!(asked["q0"]["title"], "Which target?");
    assert_eq!(asked["q0"]["description"], "Deploy\n\nNothing is changed until the end.\n\n- staging\n- production", "the blocks since the field before, apart by an empty line");
    // A text with no label of its own is asked by the text before it, and the name made readable stays out of it.
    let why = &asked["q1"];
    assert_eq!(why["title"], "Tell us why.");
    assert!(why.get("description").is_none_or(|note| !note.as_str().unwrap_or("").contains("Tell us why")), "{why}");
    // What follows the last field is its note: the block of preformatted text and the table that stand after the group.
    let last_note = asked["q1"]["description"].as_str().unwrap_or("");
    assert!(last_note.is_empty() || !last_note.contains("Which target"), "{last_note}");
    let after = asked["q0"]["description"].as_str().unwrap();
    assert!(!after.contains("one") && !after.contains("a | b"), "text that comes after the group is not the group's: {after}");
}

#[test]
fn a_picture_between_a_paragraph_and_a_field_ends_the_paragraph_and_the_name_is_the_last_words() {
    let asked = properties("<form><p>Which one?</p><img src=\"x.png\" alt=\"a chart\"><input name=\"sentry_dsn\"></form>");
    assert_eq!(asked["q0"]["title"], "sentry dsn", "the picture ended the paragraph, so the name made readable is all that is left");
}

#[test]
fn entities_are_the_letters_they_name_and_a_label_is_read_through_its_markup() {
    let page = "<form><fieldset><legend>Tom &amp; Jerry &#x1F600; &copy;</legend><label><input type=radio name=n value=a> <b>One</b> &lt;1&gt;<br>line &nbsp;two</label><label><input type=radio name=n value=b> Two</label></fieldset></form>";
    let asked = properties(page);
    assert_eq!(asked["q0"]["title"], "Tom & Jerry \u{1f600} \u{a9}");
    assert_eq!(titles(&asked["q0"], "oneOf"), ["One <1> line two", "Two"], "the markup is gone, a break and a no-break space are a space");
}

// ---- the rules, before anything is sent

#[test]
fn a_rule_that_is_broken_is_a_card_asked_again_with_the_rule_in_omps_words_and_nothing_is_sent() {
    let cases: [(&str, &str, Value, &str); 9] = [
        ("a number under its least", "<input type=\"number\" name=\"n\" min=\"3\">", json!(2), "Must be at least 3"),
        ("a number over its most", "<input type=\"number\" name=\"n\" max=\"9.5\">", json!(10), "Must be at most 9.5"),
        ("a line that is too short", "<input name=\"n\" minlength=\"3\">", json!("ab"), "Needs at least 3 characters"),
        ("a line that is too long", "<input name=\"n\" maxlength=\"3\">", json!("abcd"), "At most 3 characters"),
        ("an address that is none", "<input type=\"email\" name=\"n\">", json!("not an address"), "Enter an email address"),
        ("a link that is none", "<input type=\"url\" name=\"n\">", json!("example.com"), "Enter a full URL"),
        ("a line that is empty but required", "<input name=\"n\" required>", json!(""), "Required"),
        ("a number that is none", "<input type=\"number\" name=\"n\">", json!("abc"), "Enter a number"),
        ("a group with nothing ticked but required", "<label><input type=\"checkbox\" name=\"n\" value=\"a\" required> A</label><label><input type=\"checkbox\" name=\"n\" value=\"b\"> B</label>", json!([]), "Select at least one"),
    ];
    for (what, controls, said, rule) in cases {
        let page = format!("<form>{controls}</form>");
        let (retry, lines) = again_of(&page, json!({"q0": said}));
        assert_eq!(retry.again, [(0, rule.to_string())], "{what}");
        assert_eq!(lines, [format!("n: {rule}")], "{what}: the Thread is told which field and which rule");
        // The card that comes back asks that field only, with the rule at the head of its note.
        let again = card(&page, Some(&retry)).expect("a card");
        assert_eq!(again.schema["properties"]["q0"]["description"], rule, "{what}");
    }
}

#[test]
fn a_url_that_the_standard_reads_is_not_refused_and_one_that_it_does_not_is() {
    let page = "<form><input type=\"url\" name=\"u\"></form>";
    for good in ["https://example.com", "http://localhost:3000/x?y=1#z", "mailto:a@b.c", "localhost:3000", "file:///tmp/x", "ftp://u:p@host/", "HTTP://EXAMPLE.COM"] {
        assert!(matches!(answered(page, None, &accept(json!({"q0": good}))), Answered::Data(_)), "{good}");
    }
    for bad in ["example.com", "http://", "https:///", "http://exa mple.com", "//example.com", "://x", "1http://x", "http://host:99999"] {
        assert!(matches!(answered(page, None, &accept(json!({"q0": bad}))), Answered::Again { .. }), "{bad}");
    }
}

#[cfg(feature = "gui")]
#[test]
fn a_pattern_is_anchored_as_html_has_it_and_one_that_does_not_compile_is_left_alone() {
    let page = "<form><input name=\"zip\" pattern=\"\\d{5}\"></form>";
    assert!(matches!(answered(page, None, &accept(json!({"q0": "12345"}))), Answered::Data(_)));
    for bad in ["1234", "123456", "12345 ", "abcde", "\u{663}\u{663}\u{663}\u{663}\u{663}"] {
        let (retry, _) = again_of(page, json!({"q0": bad}));
        assert_eq!(retry.again[0].1, "Must match \\d{5}", "{bad:?}");
    }
    // A pattern too long to be said whole is said cut, as omp says it.
    let long = "a".repeat(60);
    let page = format!("<form><input name=\"t\" pattern=\"{long}\"></form>");
    let (retry, _) = again_of(&page, json!({"q0": "b"}));
    assert_eq!(retry.again[0].1, format!("Must match {}\u{2026}", "a".repeat(39)));
    // omp ignores a pattern that is not a pattern: so is it here.
    assert!(matches!(answered("<form><input name=\"t\" pattern=\"(\"></form>", None, &accept(json!({"q0": "anything"}))), Answered::Data(_)));
}

#[test]
fn the_fields_that_were_mended_are_sent_with_what_was_answered_well_before() {
    let page = "<form><input name=\"a\" value=\"keep\"><input type=\"number\" name=\"b\" min=\"3\"><input name=\"c\" required></form>";
    let (retry, lines) = again_of(page, json!({"q0": "kept", "q1": 1, "q2": ""}));
    assert_eq!(lines, ["b: Must be at least 3", "c: Required"]);
    assert_eq!(retry.round, 1);
    assert_eq!(retry.again.iter().map(|(place, _)| *place).collect::<Vec<_>>(), [1, 2]);
    assert_eq!(retry.held.get("a"), Some(&json!("kept")), "what was answered well is kept, and is not asked again");
    // Only the two that broke a rule are asked.
    let again = card(page, Some(&retry)).expect("a card");
    let keys: Vec<&str> = again.schema["properties"].as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, ["q1", "q2"]);
    assert_eq!(again.message, "Answer 2 questions");
    // Mended, the data is the whole of the form.
    let result = accept(json!({"q1": 4, "q2": "now"}));
    match answered(page, Some(&retry), &result) {
        Answered::Data(data) => assert_eq!(Value::Object(data), json!({"a": "kept", "b": 4, "c": "now"})),
        other => panic!("{other:?}"),
    }
    // Mended in part, only what is still broken is asked again, and the round is counted.
    match answered(page, Some(&retry), &accept(json!({"q1": 4, "q2": ""}))) {
        Answered::Again { retry: next, .. } => {
            assert_eq!((next.round, next.again.iter().map(|(place, _)| *place).collect::<Vec<_>>()), (2, vec![2]));
            assert_eq!(next.held.get("b"), Some(&json!(4)), "b was mended and is kept now");
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_form_that_keeps_breaking_a_rule_is_let_go_of_after_four_rounds_with_the_reason() {
    let page = "<form><input type=\"number\" name=\"n\" min=\"3\"></form>";
    let mut retry: Option<Retry> = None;
    for round in 1..=4 {
        match answered(page, retry.as_ref(), &accept(json!({"q0": 1}))) {
            Answered::Again { retry: next, .. } => {
                assert_eq!(next.round, round);
                retry = Some(next);
            }
            other => panic!("round {round}: {other:?}"),
        }
    }
    match answered(page, retry.as_ref(), &accept(json!({"q0": 1}))) {
        Answered::Gave(words) => assert!(words.contains("n: Must be at least 3"), "the field and the rule that stopped it are in the reason: {words}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_rule_that_asking_cannot_mend_lets_the_form_go_at_once() {
    // The only way to answer the select is one that is disabled: it is not asked, and omp would throw at a form that has no answer for it.
    let page = "<form><input name=\"a\"><select name=\"s\" required><option value=\"1\" disabled>One</option></select></form>";
    assert_eq!(card(page, None).expect("a card").schema["properties"].as_object().unwrap().len(), 1, "only the line is asked");
    match answered(page, None, &accept(json!({"q0": "x"}))) {
        Answered::Gave(words) => assert!(words.contains("s: Required"), "{words}"),
        other => panic!("{other:?}"),
    }
}

// ---- the names

#[test]
fn the_names_of_the_answer_are_the_forms_own_whatever_the_page_or_the_card_calls_them() {
    let page = concat!(
        "<form><input type=\"hidden\" name=\"csrf\" value=\"t0k\">",
        "<input name=\"__proto__\"><input name=\"constructor\"><input name=\"a b\"><input name=\"\u{1f600}\"><input name='q\"1'><input name=\"\"><input>",
        "<input type=\"submit\" name=\"go\" value=\"Go\"><button name=\"btn\">x</button><input type=\"file\" name=\"f\"></form>"
    );
    let asked = properties(page);
    let keys: Vec<&str> = asked.keys().map(String::as_str).collect();
    assert_eq!(keys.len(), 5, "the five that have a name and are questions: {keys:?}");
    assert!(keys.iter().all(|key| key.starts_with('q') && key[1..].chars().all(|ch| ch.is_ascii_digit())), "a name of the page is never a key of the card: {keys:?}");
    // The card answers with names of its own and with names that the page does not have: only the form's names are in what goes back.
    let data = data_of(page, json!({"q0": "p", "q1": "c", "q2": "ab", "q3": "e", "q4": "q", "q5": "x", "evil": "1", "__proto__": "y", "q99": "z", "go": "pressed"}));
    let data = data.as_object().expect("an object");
    let mut names: Vec<&str> = data.keys().map(String::as_str).collect();
    names.sort_unstable();
    assert_eq!(names, ["__proto__", "a b", "constructor", "csrf", "q\"1", "\u{1f600}"], "the hidden value comes back too, as omp's own form has it");
    assert_eq!((data["csrf"].as_str(), data["__proto__"].as_str(), data["a b"].as_str()), (Some("t0k"), Some("p"), Some("ab")));
}

#[test]
fn fields_that_share_a_name_are_asked_once_and_not_twice() {
    // A group of radios and a line of text of the one name, and two lines of one name.
    let page = "<form><label><input type=\"radio\" name=\"x\" value=\"a\"> A</label><label><input type=\"radio\" name=\"x\" value=\"b\"> B</label><input name=\"x\"><input name=\"y\"><input name=\"y\"></form>";
    let asked = properties(page);
    let mut keys: Vec<&str> = asked.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["q0", "q0__other", "q2"], "one card for each name: the places are those of the fields, and the second `y` is the fourth");
    let data = data_of(page, json!({"q0": "1", "q2": "why"}));
    assert_eq!(data["x"], "b", "the text of the same name takes the entry too and has no rule that it breaks");
    assert_eq!(data["y"], "why");
}

#[test]
fn a_form_with_nothing_that_can_be_asked_has_no_card() {
    for page in [
        "",
        "plain text",
        "<form></form>",
        "<form><input type=\"hidden\" name=\"h\" value=\"1\"><input type=\"submit\"><button>x</button></form>",
        "<form><input name=\"\"><input></form>",
        "<form><fieldset><legend>Which?</legend><label><input type=\"radio\" name=\"r\" value=\"a\" disabled> A</label></fieldset></form>",
        "<form><select name=\"s\"></select></form>",
    ] {
        assert!(card(page, None).is_none(), "{page}");
    }
}

#[test]
fn only_the_first_form_of_a_page_is_read_and_a_page_with_none_is_read_whole() {
    let page = "<p>Before</p><form><input name=\"in\"></form><form><input name=\"second\"></form><input name=\"after\">";
    assert_eq!(properties(page).len(), 1);
    assert_eq!(properties("<div><input name=\"a\"><input name=\"b\"></div>").len(), 2);
    // A form inside a form is the form that is open already, and the first `</form>` closes it, as a browser reads it: what stands after is no part of the form.
    assert_eq!(properties("<form><input name=\"a\"><form><input name=\"b\"></form><input name=\"c\"></form>").len(), 2);
    // A page that is only part of a form is read as far as it goes.
    assert!(card("<form><fieldset><legend>Which", None).is_none(), "a legend with no field under it is nothing to ask");
    assert_eq!(properties("<form><input name=\"a\"><input name=\"b").len(), 1, "a tag that was not finished is no tag");
}

// ---- hostile pages

/// A pile of pages made by what a bad or broken agent writes: none may panic or hold a thread, and each that has a card is answered by every kind of answer.
fn hostile_pages() -> Vec<String> {
    let mut pages: Vec<String> = [
        "<",
        "<<<<<<",
        "<form",
        "<form><input",
        "<form><input name=\"a",
        "<form><input name=a value='",
        "</form></form></div></p>",
        "</>",
        "<!--",
        "<!-- <form><input name=a>",
        "<!-->",
        "<!--->",
        "<!DOCTYPE",
        "<?xml <input name=a>",
        "<form><input name=a /><input name = 'b' / ><input name=c/>",
        "<form><select name=s><option>a<option>b<optgroup><option>c</select><input name=after>",
        "<form><textarea name=t><input name=inside></textarea><input name=outside>",
        "<form><textarea name=t>never ended <input name=x>",
        "<form><script>document.write('<input name=x>')</script><style>input{}</style><input name=y>",
        "<form><table><tr><td><input name=a><td><input name=b><tr><td><input name=c></table>",
        "<form><ul><li><input name=a><li><input name=b></ul><ol><li>one<li>two</ol>",
        "<form><fieldset><fieldset><fieldset><legend>x</legend><input name=a></fieldset></fieldset></fieldset>",
        "&#x110000;&#0;&#xD800;&#99999999999;&#x;&#;&amp&lt;&bogus;&#65;&#x41;",
        "<form><input name=a value=\"&#0;&#x110000;&amp;&bogus;&\">",
        "<svg><title>t</title></svg><form><svg/><input name=a><math><mi>x</mi></math><img src=x></form>",
        "\u{0}<form>\u{0}<input name=\"\u{0}\">\u{0}</form>",
        "<FORM><INPUT NAME=A TYPE=RADIO VALUE=1><INPUT NAME=A TYPE=RADIO VALUE=2></FORM>",
        "<form><input type=radio name=r value=a><input type=radio name=r value=a><input type=radio name=r value=\"\"><input type=radio name=r></form>",
        "<form><label for=x>A</label><label for=x>B</label><input id=x name=x><label>C <input name=y><input name=z></label></form>",
        "<form><details><summary>S</summary><input name=a></details><dl><dt>t<dd>d</dl></form>",
        "<form><input type=number name=n min=NaN max=Infinity minlength=-1 maxlength=1e400 value=1e999></form>",
        "<form><input type=number name=n min=9 max=1 required value=5></form>",
        "<form><input name=a minlength=999999999999 maxlength=0></form>",
        "<form><input name=a pattern='(((((((((('></form>",
        // The cards of a deck (omp 19.4's `<booldeck>`): never ended, nested, with the controls and pictures that a card drops, and with names that are taken or none.
        "<booldeck>",
        "<booldeck><card>",
        "<booldeck><card name=a><card name=b><booldeck><card name=c></booldeck>",
        "<form><booldeck yes=\"\" no=\"&#0;\"><card name=a yes=x><pre>\n</pre><svg/><img src=x alt=y><input name=z><fieldset><legend>l</legend><p>p</card></booldeck>",
        "<card name=a><p>outside a deck</card>",
        "<form><booldeck><card name=a><p>q</p></card><card name=a><p>again</p></card><card name=\"\"><p>none</p></card></booldeck><input name=a></form>",
        "<form><booldeck><card name=a><svg><title>t</title></svg></card><card name=b><svg aria-label=\"\"><title>\u{0}</title></svg></card><card name=c><img src=\" \" alt=\"x\"></card></booldeck></form>",
    ]
    .iter()
    .map(|page| page.to_string())
    .collect();
    pages.push("<div>".repeat(20_000));
    pages.push(format!("{}<input name=deep>{}", "<div>".repeat(20_000), "</div>".repeat(20_000)));
    pages.push("<form>".repeat(5_000));
    pages.push("<fieldset>".repeat(5_000));
    pages.push("<p>".repeat(20_000));
    pages.push("<li>".repeat(20_000));
    pages.push("<table>".repeat(5_000));
    pages.push(format!("<form>{}</form>", "<input name=a>".repeat(3_000)));
    pages.push(format!("<form>{}</form>", (0..3_000).map(|at| format!("<input name=n{at}>")).collect::<String>()));
    pages.push(format!("<form><booldeck>{}</booldeck></form>", (0..3_000).map(|at| format!("<card name=k{at}><p>question {at}</p></card>")).collect::<String>()));
    pages.push(format!("<booldeck>{}", "<card name=a>".repeat(5_000)));
    pages.push(format!("<form><select name=s>{}</select></form>", "<option>o</option>".repeat(3_000)));
    pages.push(format!("<form>{}</form>", "<label><input type=radio name=r value=v> o</label>".repeat(2_000)));
    pages.push(format!("<form>{}</form>", (0..1_500).map(|at| format!("<label><input type=radio name=g{at} value=a> a</label><p>between</p><label><input type=radio name=g{at} value=b> b</label>")).collect::<String>()));
    pages.push(format!("<form><p>{}</p><input name=a></form>", "text ".repeat(300_000)));
    pages.push(format!("<form><input name=a value=\"{}\"></form>", "&amp;".repeat(200_000)));
    pages.push(format!("<form><input {}></form>", (0..2_000).map(|at| format!("a{at}=v ")).collect::<String>()));
    pages.push("&".repeat(500_000));
    pages.push("<a ".repeat(100_000));
    pages.push("<!--".repeat(100_000));
    // Pages made of a little of everything by a count of their own: the same pages every run.
    let alphabet: Vec<&str> = vec!["<", ">", "/", "=", "\"", "'", " ", "&", "#", ";", "x", "a", "form", "input", "select", "option", "label", "fieldset", "legend", "textarea", "table", "tr", "td", "name", "type", "radio", "checkbox", "value", "checked", "required", "\n", "<!--", "-->", "\u{1f600}", "&amp;", "&#x41;"];
    let mut state: u64 = 0x2545_f491_4f6c_dd1d;
    for _ in 0..400 {
        let mut page = String::new();
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        for _ in 0..(state >> 58) * 6 + 5 {
            state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            page.push_str(alphabet[(state >> 33) as usize % alphabet.len()]);
        }
        pages.push(page);
    }
    pages
}

#[test]
fn hostile_pages_are_read_to_their_end_and_never_panic() {
    let contents = [
        json!({}),
        json!({"q0": "0", "q1": ["0", "1", "7", "x", 5, null], "q2": "x", "q0__other": "o", "q1__other": 5}),
        json!({"q0": 5, "q1": "0", "q2": ["a"], "q3": {"a": 1}, "q4": null, "q5": true, "q6": -1.5e300}),
        json!({"q0": "99999999999999999999", "q1": ["-1", "1.5", ""], "q2": "\u{1f600}".repeat(500)}),
        // The answers of the cards of a deck: its two sides, and what is neither.
        json!({"c0": "yes", "c1": "no", "c2": "maybe", "c3": ["yes"], "c4": 5, "c5": null, "c999999999999": "yes", "k1": true}),
    ];
    // Both bounds are the thread's own CPU time, not the wall clock: the pages are read on this thread and that is the work that a bound is for. A gate that
    // shares its cores with other runs gave this thread a fraction of one, and the nesting page (`<div>` 20,000 times) took 21 s of the wall clock over a bound of
    // 20 s. Alone, at the opt-level of the tests, the slowest page (220,017 bytes) takes 2.4 s of CPU time, the nesting one 1.7 s and the whole test 8 s, so a bound
    // of 20 s and one of 120 s still catch a reader that grows faster than its page.
    let started = crate::testkit::mutate::thread_cpu_time();
    for (at, page) in hostile_pages().iter().enumerate() {
        let one = crate::testkit::mutate::thread_cpu_time();
        let asked = card(page, None);
        for content in &contents {
            let result = accept(content.clone());
            let outcome = answered(page, None, &result);
            // A round again of whatever the answer was is an answer too.
            if let Answered::Again { retry, .. } = outcome {
                assert!(card(page, Some(&retry)).is_some() || asked.is_none(), "page {at}: a form that is asked again has a card");
                let _ = answered(page, Some(&retry), &result);
            }
        }
        let _ = answered(page, None, &json!({"action": "cancel"}));
        let took = crate::testkit::mutate::thread_cpu_time().saturating_sub(one);
        assert!(took < crate::testkit::slack_for(std::time::Duration::from_secs(20)), "page {at} ({} bytes) took {took:?} of CPU time", page.len());
    }
    let whole = crate::testkit::mutate::thread_cpu_time().saturating_sub(started);
    assert!(whole < crate::testkit::slack_for(std::time::Duration::from_secs(120)), "{whole:?} of CPU time");
}

#[test]
fn what_a_card_is_made_of_is_never_longer_than_a_person_reads() {
    let page = format!("<form><p>{}</p><label>{} <input name=\"a\"></label></form>", "word ".repeat(5_000), "q".repeat(5_000));
    let asked = properties(&page);
    assert!(asked["q0"]["title"].as_str().unwrap().chars().count() <= 400);
    assert!(asked["q0"].get("description").is_none_or(|note| note.as_str().unwrap_or("").chars().count() <= 4_000));
    let page = format!("<form><label><input type=\"radio\" name=\"r\" value=\"a\"> {}</label><label><input type=\"radio\" name=\"r\" value=\"b\"> b</label></form>", "o".repeat(5_000));
    assert!(titles(&properties(&page)["q0"], "oneOf")[0].chars().count() <= 300);
}

// ---- the bridge

fn frame(id: &str, html: &str) -> String {
    json!({"type": "extension_ui_request", "id": id, "method": "form", "html": html, "timeout": 120000}).to_string()
}

fn parsed(lines: &[String]) -> Vec<Value> {
    lines.iter().map(|line| serde_json::from_str(line).expect("a line of JSON")).collect()
}

/// The request for the person's answer that the bridge put to the engine: its id and what it asks.
fn request_of(told: &[Message]) -> (Value, Value) {
    told.iter()
        .find_map(|message| match message {
            Message::Request { id, method, params } if method == "elicitation/create" => Some((id.clone(), params.clone())),
            _ => None,
        })
        .expect("a card was asked of the engine")
}

fn reply(id: &Value, result: Value) -> String {
    json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string()
}

/// The notes that the bridge told the engine, as (level, words).
fn notes_of(told: &[Message]) -> Vec<(String, String)> {
    told.iter()
        .filter_map(|message| match message {
            Message::Notice { params, .. } if params["update"]["sessionUpdate"] == "notice" => Some((params["update"]["level"].as_str().unwrap_or("").to_string(), params["update"]["message"].as_str().unwrap_or("").to_string())),
            _ => None,
        })
        .collect()
}

#[test]
fn a_form_is_one_card_for_the_engine_and_nothing_for_omp_until_the_person_has_answered() {
    let mut bridge = OmpRpcBridge::new();
    let (to_omp, told) = bridge.from_rpc(&frame("f1", COMMON));
    assert!(to_omp.is_empty(), "omp waits: {to_omp:?}");
    assert_eq!(told.len(), 1, "{told:?}");
    let (_, params) = request_of(&told);
    assert_eq!((params["mode"].as_str(), params["message"].as_str()), (Some("form"), Some("Answer 3 questions")));
    assert_eq!(bridge.pending_elicit_count(), 1);
}

#[test]
fn an_answered_card_is_one_response_with_data_by_the_id_of_the_form() {
    let mut bridge = OmpRpcBridge::new();
    let (_, told) = bridge.from_rpc(&frame("f1", COMMON));
    let (id, _) = request_of(&told);
    let line = reply(&id, accept(json!({"q0": "1", "q1": ["1"], "q1__other": "docs", "q2": "ok"})));
    let (to_omp, _) = bridge.from_engine(&line);
    assert_eq!(parsed(&to_omp), [json!({"type": "extension_ui_response", "id": "f1", "data": {"db": "Postgres", "checks": ["tests", "docs"], "notes": "ok"}})]);
    assert!(bridge.from_engine(&line).0.is_empty(), "the form is answered once");
    assert_eq!(bridge.pending_elicit_count(), 0);
}

#[test]
fn a_card_that_was_not_accepted_is_cancelled_and_so_is_one_that_failed() {
    for (what, result) in [
        ("a cancel", Ok(json!({"action": "cancel"}))),
        ("a decline", Ok(json!({"action": "decline"}))),
        ("an accept with no content", Ok(json!({"action": "accept"}))),
        ("an error", Err("boom")),
    ] {
        let mut bridge = OmpRpcBridge::new();
        let (_, told) = bridge.from_rpc(&frame("f1", COMMON));
        let (id, _) = request_of(&told);
        let line = match result {
            Ok(result) => reply(&id, result),
            Err(message) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32603, "message": message}}).to_string(),
        };
        let (to_omp, told) = bridge.from_engine(&line);
        assert_eq!(parsed(&to_omp), [json!({"type": "extension_ui_response", "id": "f1", "cancelled": true})], "{what}");
        // omp ends the turn at a cancelled form (the real omp sent the model nothing more), so the Thread says that the question is over and the turn with it.
        let notes = notes_of(&told);
        assert!(matches!(notes.as_slice(), [(level, words)] if level == "info" && !words.is_empty()), "one note at the level of information, with words: {what}: {notes:?}");
    }
}

#[test]
fn omp_taking_the_form_back_closes_the_card_and_what_comes_after_is_nothing() {
    let mut bridge = OmpRpcBridge::new();
    let (_, told) = bridge.from_rpc(&frame("f1", COMMON));
    let (id, _) = request_of(&told);
    let (to_omp, told) = bridge.from_rpc(&json!({"type": "extension_ui_request", "id": "c1", "method": "cancel", "targetId": "f1"}).to_string());
    assert!(to_omp.is_empty(), "{to_omp:?}");
    assert_eq!(told, [Message::Notice { method: "$/cancel_request".to_string(), params: json!({"requestId": id}) }], "the card is closed by the id that it was asked under");
    assert_eq!(bridge.pending_elicit_count(), 0);
    assert!(bridge.from_engine(&reply(&id, accept(json!({"q0": "0"})))).0.is_empty(), "an answer that comes late is sent to nobody");
    // A cancel that names another id closes nothing.
    let mut bridge = OmpRpcBridge::new();
    bridge.from_rpc(&frame("f1", COMMON));
    let (_, told) = bridge.from_rpc(&json!({"type": "extension_ui_request", "id": "c1", "method": "cancel", "targetId": "other"}).to_string());
    assert!(told.is_empty() && bridge.pending_elicit_count() == 1);
}

#[test]
fn a_rule_that_is_broken_sends_omp_nothing_and_asks_the_field_again_in_the_thread() {
    let page = "<form><input name=\"a\" value=\"keep\"><input type=\"number\" name=\"port\" min=\"1024\" max=\"65535\"></form>";
    let mut bridge = OmpRpcBridge::new();
    let (_, told) = bridge.from_rpc(&frame("f9", page));
    let (id, _) = request_of(&told);
    let (to_omp, told) = bridge.from_engine(&reply(&id, accept(json!({"q0": "keep", "q1": 80}))));
    assert!(to_omp.is_empty(), "nothing is sent while a rule is broken: {to_omp:?}");
    assert_eq!(notes_of(&told), [("warning".to_string(), "port: Must be at least 1024".to_string())], "the Thread is told which field and which rule");
    let (again_id, params) = request_of(&told);
    assert_ne!(again_id, id, "a new card");
    assert_eq!(params["message"], "port", "one field is asked");
    assert_eq!(params["requestedSchema"]["properties"]["q1"]["description"], "Must be at least 1024");
    assert_eq!(params["requestedSchema"]["properties"].as_object().unwrap().len(), 1);
    assert_eq!(bridge.pending_elicit_count(), 1);
    // Answered well, the whole form goes, by the id that omp gave it.
    let (to_omp, told) = bridge.from_engine(&reply(&again_id, accept(json!({"q1": 8080}))));
    assert!(told.is_empty(), "{told:?}");
    assert_eq!(parsed(&to_omp), [json!({"type": "extension_ui_response", "id": "f9", "data": {"a": "keep", "port": 8080}})]);
    assert_eq!(bridge.pending_elicit_count(), 0);
    // The card that was asked again is closed by omp's cancel as the first was.
    let mut bridge = OmpRpcBridge::new();
    let (_, told) = bridge.from_rpc(&frame("f9", page));
    let (id, _) = request_of(&told);
    let (_, told) = bridge.from_engine(&reply(&id, accept(json!({"q0": "keep", "q1": 80}))));
    let (again_id, _) = request_of(&told);
    let (_, told) = bridge.from_rpc(&json!({"type": "extension_ui_request", "id": "c2", "method": "cancel", "targetId": "f9"}).to_string());
    assert_eq!(told, [Message::Notice { method: "$/cancel_request".to_string(), params: json!({"requestId": again_id}) }]);
}

#[test]
fn a_form_that_keeps_breaking_a_rule_is_cancelled_after_four_rounds_and_the_thread_says_why() {
    let page = "<form><input type=\"number\" name=\"n\" min=\"3\"></form>";
    let mut bridge = OmpRpcBridge::new();
    let (_, mut told) = bridge.from_rpc(&frame("f1", page));
    for round in 1..=4 {
        let (id, _) = request_of(&told);
        let (to_omp, next) = bridge.from_engine(&reply(&id, accept(json!({"q0": 1}))));
        assert!(to_omp.is_empty(), "round {round}: {to_omp:?}");
        told = next;
    }
    let (id, _) = request_of(&told);
    let (to_omp, told) = bridge.from_engine(&reply(&id, accept(json!({"q0": 1}))));
    assert_eq!(parsed(&to_omp), [json!({"type": "extension_ui_response", "id": "f1", "cancelled": true})]);
    let notes = notes_of(&told);
    assert!(matches!(notes.as_slice(), [(level, words)] if level == "warning" && words.contains("n: Must be at least 3")), "one warning that says which field and which rule: {notes:?}");
    assert_eq!(bridge.pending_elicit_count(), 0);
}

#[test]
fn a_form_with_nothing_to_ask_is_cancelled_at_once_and_the_thread_says_so() {
    let mut bridge = OmpRpcBridge::new();
    let (to_omp, told) = bridge.from_rpc(&frame("f1", "<form><input type=\"hidden\" name=\"h\"></form>"));
    assert_eq!(parsed(&to_omp), [json!({"type": "extension_ui_response", "id": "f1", "cancelled": true})]);
    assert_eq!(notes_of(&told).len(), 1, "{told:?}");
    assert!(told.iter().all(|message| !matches!(message, Message::Request { .. })), "{told:?}");
    // A frame that has no html at all is the same.
    let (to_omp, told) = bridge.from_rpc(&json!({"type": "extension_ui_request", "id": "f2", "method": "form"}).to_string());
    assert_eq!(parsed(&to_omp), [json!({"type": "extension_ui_response", "id": "f2", "cancelled": true})]);
    assert_eq!(notes_of(&told).len(), 1);
}

#[test]
fn a_form_that_cannot_be_read_as_a_frame_is_cancelled_by_its_id_by_the_line_that_reads_omps_output() {
    for line in [
        json!({"type": "extension_ui_request", "id": "f1", "method": "form", "html": 5}),
        json!({"type": "extension_ui_request", "id": "f1", "method": "form", "html": ["<form>"], "timeout": "soon"}),
    ] {
        let line = line.to_string();
        let sent = cancel_for_unread_dialog(&line).expect("a cancel by the id");
        assert_eq!(serde_json::from_str::<Value>(&sent).unwrap(), json!({"type": "extension_ui_response", "id": "f1", "cancelled": true}));
    }
}

#[test]
fn a_hostile_id_comes_back_as_one_line() {
    let hostile = "x\"}\r\n{\"type\":\"abort\"}\u{2028}";
    let mut bridge = OmpRpcBridge::new();
    let (_, told) = bridge.from_rpc(&json!({"type": "extension_ui_request", "id": hostile, "method": "form", "html": COMMON}).to_string());
    let (id, _) = request_of(&told);
    let (to_omp, _) = bridge.from_engine(&reply(&id, accept(json!({"q0": "0", "q1": [], "q2": ""}))));
    let [line] = <[String; 1]>::try_from(to_omp).expect("one line");
    assert!(!line.contains(['\n', '\r']), "{line:?}: a second line would be a command that omp reads");
    assert_eq!(serde_json::from_str::<Value>(&line).unwrap()["id"].as_str(), Some(hostile));
}

// ---- through the engine

fn card_in(told: &[chat::Event]) -> Option<(u64, String, Vec<String>)> {
    told.iter().rev().find_map(|event| match event {
        chat::Event::Ask { id, title, offers, .. } => Some((*id, title.clone(), offers.clone())),
        _ => None,
    })
}

/// What the engine asks of the person for a form that the bridge made of `html`, and the bridge that holds the form.
fn asked_of_engine(talk: &mut Talk, html: &str) -> (OmpRpcBridge, Value) {
    let mut bridge = OmpRpcBridge::new();
    let (_, told) = bridge.from_rpc(&frame("f1", html));
    let (id, params) = request_of(&told);
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": params}));
    (bridge, id)
}

#[test]
fn the_common_form_is_asked_by_the_engine_card_by_card_and_comes_back_as_omp_takes_it() {
    let mut talk = thread();
    let (mut bridge, _) = asked_of_engine(&mut talk, COMMON);
    let (ask, title, offers) = card_in(&talk.heard()).expect("the first question");
    assert_eq!(title, "Which database?");
    assert_eq!(&offers[..2], ["SQLite \u{2014} embedded", "Postgres \u{2014} a server"], "the words of the options: {offers:?}");
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    let (ask, title, offers) = card_in(&talk.heard()).expect("the second question");
    assert_eq!((title.as_str(), &offers[..2]), ("Which checks?", &["lint".to_string(), "tests".to_string()][..]));
    talk.says(chat::Input::Pick { ask, chosen: vec![0, 1], text: None });
    let (ask, title, _) = card_in(&talk.heard()).expect("the third question");
    assert_eq!(title, "Anything else?");
    talk.says(chat::Input::Reply { ask, text: "fine".into() });
    let answer = talk.sent.last().expect("an answer").clone();
    assert_eq!(answer["result"]["content"], json!({"q0": "1", "q1": ["0", "1"], "q2": "fine"}));
    let (to_omp, _) = bridge.from_engine(&answer.to_string());
    assert_eq!(parsed(&to_omp), [json!({"type": "extension_ui_response", "id": "f1", "data": {"db": "Postgres", "checks": ["lint", "tests"], "notes": "fine"}})]);
}

#[test]
fn a_stop_answers_the_form_cancelled_and_omp_is_told_so() {
    let mut talk = thread();
    let (mut bridge, id) = asked_of_engine(&mut talk, COMMON);
    assert!(card_in(&talk.heard()).is_some());
    talk.says(chat::Input::Cancel);
    let answer = talk.sent.iter().rev().find(|sent| sent["id"] == id && sent.get("result").is_some()).expect("the form is answered").clone();
    assert_ne!(answer["result"]["action"], "accept", "{answer}");
    let (to_omp, _) = bridge.from_engine(&answer.to_string());
    assert_eq!(parsed(&to_omp), [json!({"type": "extension_ui_response", "id": "f1", "cancelled": true})]);
    assert!(talk.asks_is_empty());
}

/// A Stop is told by the line that ends it, so the form that it cancels brings no note that says the turn is over a second time. The engine tells omp to stop first and answers the
/// card `cancelled` after it (`cancel_turn`), and the bridge goes by that order. A form of the run that follows, which the person lets go of, is told by the note again.
#[test]
fn a_stop_that_cancels_the_form_adds_no_note_to_the_line_that_says_stopped() {
    let mut talk = thread();
    let (mut bridge, id) = asked_of_engine(&mut talk, COMMON);
    assert!(card_in(&talk.heard()).is_some());
    let from = talk.sent.len();
    talk.says(chat::Input::Cancel);
    let (mut to_omp, mut notes) = (Vec::new(), Vec::new());
    for line in talk.sent[from..].iter().filter(|sent| sent["method"] == "session/cancel" || (sent["id"] == id && sent.get("result").is_some())) {
        let (lines, told) = bridge.from_engine(&line.to_string());
        to_omp.extend(parsed(&lines));
        notes.extend(notes_of(&told));
    }
    assert!(to_omp.contains(&json!({"type": "extension_ui_response", "id": "f1", "cancelled": true})), "omp is told that the form was cancelled: {to_omp:?}");
    assert!(notes.is_empty(), "the line that ends the Stop says that the turn is over, and a note after it says it twice: {notes:?}");
    bridge.from_rpc(&json!({"type": "agent_start"}).to_string());
    let (_, told) = bridge.from_rpc(&frame("f2", COMMON));
    let (id, _) = request_of(&told);
    let (_, told) = bridge.from_engine(&reply(&id, json!({"action": "cancel"})));
    assert_eq!(notes_of(&told).len(), 1, "a card that the person let go of is told by its note: {told:?}");
}

#[test]
fn the_words_that_stand_around_a_field_are_in_the_card_that_the_person_reads() {
    let mut talk = thread();
    let page = "<form><h3>Rollout</h3><p>Production is live.</p><p>Which ring?</p><label><input type=\"radio\" name=\"ring\" value=\"1\"> ring one</label><label><input type=\"radio\" name=\"ring\" value=\"2\"> ring two</label></form>";
    asked_of_engine(&mut talk, page);
    let told = talk.heard();
    let (_, title, offers) = card_in(&told).expect("a question");
    assert_eq!(title, "Which ring?");
    assert_eq!(&offers[..2], ["ring one", "ring two"]);
    let shown = format!("{told:?}");
    assert!(shown.contains("Production is live."), "the paragraph before the question is said with it: {shown}");
}
