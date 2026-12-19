//! Every ask as each agent words it (the audit `night_ask_cards_all_agents`). An agent asks the person four kinds of thing: a permission, a question
//! (alone, or one of a set), a plan to accept, and a choice (a pick, a yes or no, a line of words that is no question about the work: omp's own dialogs
//! and the form of any tool that asks one). Each agent words them in its own dialect, and the engine makes ONE event of each for the window
//! (`Event::Ask`) and ONE answer for the agent. The stand-ins here send what the bridge of the agent sends: Claude Code's and Codex's as the pinned
//! adapters word them (`claude-agent-acp` 0.102.0 and `codex-acp` 2.6.0, their `dist`), Cursor Agent's as `cursor-agent acp` words it, omp's by its own
//! bridge and every permission by the lists of options that OpenCode, Codex and Claude Code give. Nothing runs and no real agent is asked.
//!
//! What each test holds to is what the audit calls a defect: a card that cuts what the agent said, a card that stays when its ask is dead, an answer
//! that the agent never offered, a second ask that takes the place of the first with no word.

use super::hostile::{answers_to, at_work, ends_turn, thread_of};
use super::*;

// ---- what each agent sends

/// An option of a question: the words of it and what is said under them (none, where it has no description).
fn opt(label: &str, words: &str) -> (String, String) {
    (label.to_string(), words.to_string())
}

/// A question of Claude Code's `AskUserQuestion`: what it asks, the short label over it (`header`), its options and whether more than one may be chosen.
type ClaudeQuestion = (String, String, Vec<(String, String)>, bool);

pub(super) fn claude_question(question: &str, header: &str, options: Vec<(String, String)>, multi: bool) -> ClaudeQuestion {
    (question.to_string(), header.to_string(), options, multi)
}

/// What the adapter of Claude Code sends for the questions of one `AskUserQuestion` (`askUserQuestionsToCreateRequest`): ONE form, a field for each question
/// (`question_<n>`, its header as the title, the question as the description unless there is only one, which is the message of the form) and a line
/// of words of the person's own beside each (`question_<n>_custom`).
pub(super) fn claude_asks(id: u64, questions: &[ClaudeQuestion]) -> Value {
    let single = questions.len() == 1;
    let mut properties = serde_json::Map::new();
    for (at, (question, header, options, multi)) in questions.iter().enumerate() {
        let listed: Vec<Value> = options
            .iter()
            .map(|(label, words)| {
                let mut option = json!({"const": label, "title": label});
                if !words.is_empty() {
                    option["description"] = json!(words);
                }
                option
            })
            .collect();
        let mut field = if *multi { json!({"type": "array", "items": {"anyOf": listed}}) } else { json!({"type": "string", "oneOf": listed}) };
        if !header.is_empty() {
            field["title"] = json!(header);
        }
        if !single {
            field["description"] = json!(question);
        }
        properties.insert(format!("question_{at}"), field);
        let own = if *multi {
            "Type your own answer to add to your selection above (optional)."
        } else {
            "Type your own answer, or add a note to the option you chose above (optional)."
        };
        properties.insert(format!("question_{at}_custom"), json!({"type": "string", "title": "Other", "description": own}));
    }
    let message = if single { questions[0].0.clone() } else { "Please answer the following questions.".to_string() };
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "form", "sessionId": "s1", "toolCallId": "ask1", "message": message,
        "requestedSchema": {"type": "object", "properties": properties},
    }})
}

/// A question of Codex's `request_user_input` in its Plan mode: the id, the header, the question, whether an answer of its own is allowed, and its options.
type CodexQuestion = (String, String, String, bool, Vec<(String, String)>);

pub(super) fn codex_question(id: &str, header: &str, question: &str, other: bool, options: Vec<(String, String)>) -> CodexQuestion {
    (id.to_string(), header.to_string(), question.to_string(), other, options)
}

/// What the adapter of Codex sends for them (`buildUserInputSchema`): ONE form whose message is always the same sentence, a field for each question
/// (the question as its title, the header as its description, every one required), the spare row `None of the above` and the field `<id>_note` for a
/// question that allows an answer of its own.
pub(super) fn codex_asks(id: u64, questions: &[CodexQuestion]) -> Value {
    let mut properties = serde_json::Map::new();
    let mut required = Vec::new();
    for (key, header, question, other, options) in questions {
        let mut listed: Vec<Value> = options
            .iter()
            .map(|(label, words)| {
                let mut option = json!({"const": label, "title": label});
                if !words.is_empty() {
                    option["description"] = json!(words);
                }
                option
            })
            .collect();
        let with_note = *other && !options.is_empty();
        if with_note && !options.iter().any(|(label, _)| label == "None of the above") {
            listed.push(json!({"const": "None of the above", "title": "None of the above", "description": "Provide a different answer in the note field."}));
        }
        let title = if !question.is_empty() {
            question.as_str()
        } else if !header.is_empty() {
            header.as_str()
        } else {
            key.as_str()
        };
        let mut field = json!({"title": title, "type": "string", "_meta": {"codex": {"isOther": other, "isSecret": false}}});
        if !header.is_empty() {
            field["description"] = json!(header);
        }
        if !options.is_empty() {
            field["oneOf"] = json!(listed);
        }
        properties.insert(key.clone(), field);
        if with_note {
            properties.insert(
                format!("{key}_note"),
                json!({"type": "string", "title": "Additional answer or note", "_meta": {"codex": {"questionId": key, "role": "user_note", "isSecret": false}}}),
            );
        }
        required.push(json!(key));
    }
    json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": {
        "mode": "form", "sessionId": "s1", "toolCallId": "item1", "message": "Codex needs your input to continue.",
        "requestedSchema": {"type": "object", "properties": properties, "required": required},
        "_meta": {"codex": {"autoResolutionMs": null}},
    }})
}

/// The questions of omp's `ask` tool as its bridge makes the form of them (`extension_ui_request`, method `ask`, in `--mode rpc-ui`): the bridge, which
/// keeps what it must answer, and the id and the words of the request that it puts to the engine.
fn omp_asks(questions: Vec<Value>) -> (crate::acp::omp_rpc::OmpRpcBridge, Value, Value) {
    let mut bridge = crate::acp::omp_rpc::OmpRpcBridge::new();
    let frame = json!({"type": "extension_ui_request", "id": "ui-ask", "method": "ask", "questions": questions}).to_string();
    let (_, told) = bridge.from_rpc(&frame);
    let (id, params) = told
        .into_iter()
        .find_map(|message| match message {
            crate::acp::wire::Message::Request { id, params, .. } => Some((id, params)),
            _ => None,
        })
        .expect("a form");
    (bridge, id, params)
}

/// The options of a question of Cursor Agent: an id of its own for each, and the words.
fn cursor_options(options: &[(String, String)]) -> Vec<Value> {
    options.iter().enumerate().map(|(at, (label, _))| json!({"id": format!("id{at}"), "label": label})).collect()
}

/// A request of Cursor Agent for a plan to be accepted.
fn cursor_plan(id: u64, name: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": "cursor/create_plan", "params": {
        "toolCallId": "p1", "name": name, "overview": "Two small steps.", "plan": "1. Look\n2. Change",
    }})
}

/// A permission as OpenCode words it: its three answers are `once`, `always` and `reject`.
fn opencode_permission(id: u64) -> Value {
    permission_request(id, "t1", &[("once", "Allow once", "allow_once"), ("always", "Always allow", "allow_always"), ("reject", "Reject", "reject_once")])
}

/// What a window was told of the ask that is asked now: the last one that `told` holds, with its words, its rows and how it is shaped.
fn card_of(told: &[chat::Event]) -> (u64, chat::AskKind, String, Vec<String>, chat::Shape) {
    told.iter()
        .rev()
        .find_map(|event| match event {
            chat::Event::Ask { id, what, title, offers, shape, .. } => Some((*id, *what, title.clone(), offers.clone(), shape.clone())),
            _ => None,
        })
        .unwrap_or_else(|| panic!("an ask in {told:?}"))
}

/// Whether the card has these words, as its title or as the heading that a window sets over it.
fn shows(title: &str, shape: &chat::Shape, words: &str) -> bool {
    title.contains(words) || shape.head.as_deref().is_some_and(|head| head.contains(words))
}

/// What the agent was last sent: the answer to its request.
fn answer(talk: &Talk) -> &Value {
    &talk.sent.last().expect("something was sent")["result"]
}

/// Whether a window takes this event: it takes a frame of at most `osc::REPORT_LIMIT` bytes and drops a longer one whole, and tells nobody.
fn is_taken(event: &chat::Event) -> bool {
    chat::event_command(&key(), event).len() <= crate::osc::REPORT_LIMIT
}

/// The words of a question that are `letters` long.
fn long_words(letters: usize) -> String {
    (0..letters / 5 + 1).map(|n| format!("w{:03} ", n % 1000)).collect::<String>().chars().take(letters).collect()
}

// ---- (a) the card shows the ask whole

#[test]
fn claude_code_asks_one_question_and_the_card_has_all_of_it_and_not_only_its_label() {
    // `AskUserQuestion` always has a header, a word or two over the question, and the adapter sends a lone question as the MESSAGE of the form.
    for question in ["Which authentication method should the new endpoint use?".to_string(), long_words(3000)] {
        let mut talk = at_work();
        talk.hears(claude_asks(90, &[claude_question(&question, "Auth", vec![opt("OAuth", "Use the provider"), opt("API key", "")], false)]));
        let (_, what, title, offers, shape) = card_of(&talk.heard());
        assert_eq!(what, chat::AskKind::Question);
        assert_eq!(offers, ["OAuth", "API key"]);
        assert!(
            shows(&title, &shape, question.trim()),
            "the card has the question of {} letters: title {title:?}, head {:?}",
            question.len(),
            shape.head
        );
    }
}

#[test]
fn claude_code_asks_four_questions_and_the_card_has_the_words_of_each_when_it_comes_to_it() {
    let questions = [
        claude_question("Which database should hold the sessions?", "Storage", vec![opt("SQLite", "Embedded"), opt("Postgres", "A server")], false),
        claude_question("Which of these checks should run in CI?", "Checks", vec![opt("lint", ""), opt("tests", "unit and window"), opt("audit", "")], true),
        claude_question("Which region should it be deployed to?", "Region", vec![opt("eu", ""), opt("us", "")], false),
        claude_question("Ship it on Friday?", "Friday", vec![opt("Yes", ""), opt("No", "")], false),
    ];
    let mut talk = at_work();
    talk.hears(claude_asks(91, &questions));
    let mut told = talk.heard();
    let (ask, _, _, _, shape) = card_of(&told);
    assert_eq!(shape.step, Some((0, 4)), "a set of four");
    for (at, (question, header, options, multi)) in questions.iter().enumerate() {
        if at > 0 {
            talk.says(chat::Input::Step { ask, to: at, chosen: vec![], text: None });
            told = talk.heard();
        }
        let (id, _, title, offers, shape) = card_of(&told);
        assert_eq!((id, shape.step, shape.multi), (ask, Some((at, 4)), *multi), "question {at}");
        assert!(shows(&title, &shape, question), "question {at}: its words are on the card: title {title:?}, head {:?}", shape.head);
        assert!(shows(&title, &shape, header), "question {at}: its header is on the card: title {title:?}, head {:?}", shape.head);
        assert_eq!(offers, options.iter().map(|(label, _)| label.as_str()).collect::<Vec<_>>(), "question {at}");
        assert_eq!(shape.free.as_deref(), Some("Other"), "question {at}: the line of the person's own words");
    }
}

#[test]
fn codex_asks_in_its_plan_mode_and_the_card_has_each_question_its_rows_and_a_line_of_its_own() {
    let mut talk = at_work();
    talk.hears(codex_asks(
        92,
        &[
            codex_question("q1", "Deploy", "Which environment should this deploy to?", true, vec![opt("Staging", "Pre-prod"), opt("Prod", "Live")]),
            codex_question("q2", "Notes", "Anything that the release notes must say?", false, vec![]),
        ],
    ));
    let told = talk.heard();
    let (ask, _, title, offers, shape) = card_of(&told);
    assert_eq!(title, "Which environment should this deploy to?");
    assert_eq!(offers, ["Staging", "Prod"], "`None of the above` is the line for words of one's own and not a row");
    assert_eq!((shape.free.as_deref(), shape.step), (Some("Other"), Some((0, 2))));
    talk.says(chat::Input::Step { ask, to: 1, chosen: vec![], text: None });
    let (_, _, title, offers, shape) = card_of(&talk.heard());
    assert_eq!(title, "Anything that the release notes must say?");
    assert!(offers.is_empty() && shape.free.is_some(), "a line to write on: {offers:?} {shape:?}");
}

/// Sixty options, some with no description, some with markdown in them.
fn sixty() -> Vec<(String, String)> {
    (0..60)
        .map(|n| match n % 4 {
            0 => opt(&format!("Option {n}"), ""),
            1 => opt(&format!("Option {n}"), &format!("the **{n}th** way, see `src/lib.rs`")),
            2 => opt(&format!("**Bold {n}** and `code`"), "markdown in the label"),
            _ => opt(&format!("Option {n}"), "plain words"),
        })
        .collect()
}

#[test]
fn sixty_options_with_no_description_and_with_markdown_reach_the_card_whole_and_in_order_for_every_agent() {
    let options = sixty();
    let labels: Vec<&str> = options.iter().map(|(label, _)| label.as_str()).collect();
    let asks: [(&str, Value); 3] = [
        ("claude", claude_asks(93, &[claude_question("Which?", "Pick", options.clone(), false)])),
        ("codex", codex_asks(93, &[codex_question("q1", "Pick", "Which?", false, options.clone())])),
        (
            "cursor",
            cursor_asks(93, json!([{"id": "q1", "prompt": "Which?", "options": cursor_options(&options)}])),
        ),
    ];
    for (agent, request) in asks {
        let mut talk = at_work();
        talk.hears(request);
        let (_, _, _, offers, shape) = card_of(&talk.heard());
        assert_eq!(offers, labels, "{agent}: all sixty rows, as written, in order");
        if agent != "cursor" {
            let notes: Vec<&str> = options.iter().map(|(_, words)| words.as_str()).collect();
            assert_eq!(shape.notes, notes, "{agent}: the words under each row, and none under the ones that have none");
        }
    }
}

#[test]
fn two_options_with_one_label_each_answer_with_what_their_agent_listed() {
    // Cursor Agent names an option by an id of its own: two with one label are two rows, and the second answers with the second's id.
    let mut talk = at_work();
    talk.hears(cursor_asks(
        94,
        json!([{"id": "q1", "prompt": "Which one?", "options": [{"id": "a", "label": "Same"}, {"id": "b", "label": "Same"}]}]),
    ));
    let (ask, _, _, offers, _) = card_of(&talk.heard());
    assert_eq!(offers, ["Same", "Same"]);
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    assert_eq!(answer(&talk)["outcome"]["answers"][0]["selectedOptionIds"], json!(["b"]));
    // A permission whose two answers are worded alike is answered by the id of the one that was pressed.
    let mut talk = at_work();
    talk.hears(permission_request(95, "t1", &[("x", "Allow", "allow_once"), ("y", "Allow", "allow_once"), ("n", "Reject", "reject_once")]));
    let (ask, ..) = card_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    assert_eq!(answer(&talk), &json!({"outcome": {"outcome": "selected", "optionId": "y"}}));
    // Claude Code's option IS its label (the `const` of the choice), so two with one label are one value and one row: the agent could not tell them apart.
    let mut talk = at_work();
    talk.hears(claude_asks(96, &[claude_question("Which one?", "Pick", vec![opt("Same", "the first"), opt("Same", "the second"), opt("Other thing", "")], false)]));
    let (ask, _, _, offers, _) = card_of(&talk.heard());
    assert_eq!(offers, ["Same", "Other thing"]);
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(answer(&talk), &json!({"action": "accept", "content": {"question_0": "Same"}}));
}

#[test]
fn omp_asks_in_its_rpc_ui_mode_and_the_card_has_the_questions_and_omp_is_answered_in_its_own_frame() {
    let (mut bridge, id, params) = omp_asks(vec![
        json!({"id": "work", "question": "What should the agent work on first?", "recommended": 1,
               "options": [{"label": "Clean", "description": "Check what is in progress"}, {"label": "Review"}]}),
        json!({"id": "parts", "question": "Which parts of it?", "multi": true, "options": [{"label": "Docs"}, {"label": "Tests"}]}),
    ]);
    let mut talk = at_work();
    talk.hears(json!({"jsonrpc": "2.0", "id": id, "method": "elicitation/create", "params": params}));
    let (ask, _, title, offers, shape) = card_of(&talk.heard());
    assert!(shows(&title, &shape, "What should the agent work on first?"), "title {title:?}, head {:?}", shape.head);
    assert_eq!((offers, shape.step), (vec!["Clean".to_string(), "Review".to_string()], Some((0, 2))));
    assert_eq!(shape.notes, ["Check what is in progress", ""], "the words under each row, and none under the one that has none");
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    let (_, _, title, offers, shape) = card_of(&talk.heard());
    assert!(shows(&title, &shape, "Which parts of it?") && shape.multi, "title {title:?}");
    assert_eq!(offers, ["Docs", "Tests"]);
    talk.says(chat::Input::Pick { ask, chosen: vec![1], text: Some("and fmt".into()) });
    // omp is answered in its own frame, once, with the labels that it listed and the words in the place that it has for them.
    let (to_omp, _) = bridge.from_engine(&talk.sent.last().unwrap().to_string());
    assert_eq!(to_omp.len(), 1, "{to_omp:?}");
    let sent: Value = serde_json::from_str(&to_omp[0]).expect("a frame");
    assert_eq!((sent["type"].as_str(), sent["id"].as_str()), (Some("extension_ui_response"), Some("ui-ask")), "{sent}");
    assert_eq!(sent["answers"][0]["id"], "work");
    assert_eq!(sent["answers"][0]["selectedOptions"], json!(["Review"]));
    assert_eq!(sent["answers"][1]["selectedOptions"], json!(["Tests"]));
    assert!(sent.to_string().contains("and fmt"), "{sent}");
}

// ---- what a window can take of an ask

/// The asks that make the biggest event for the window, each a kind of agent's own words for a list of `n` choices of `letters` letters.
fn long_asks(n: usize, letters: usize) -> Vec<(&'static str, Value)> {
    let options: Vec<(String, String)> = (0..n).map(|at| opt(&format!("{at:05} {}", long_words(letters)), &long_words(letters))).collect();
    vec![
        ("claude", claude_asks(97, &[claude_question("Which?", "Pick", options.clone(), false)])),
        ("codex", codex_asks(97, &[codex_question("q1", "Pick", "Which?", false, options.clone())])),
        (
            "cursor",
            cursor_asks(97, json!([{"id": "q1", "prompt": "Which?", "options": cursor_options(&options)}])),
        ),
    ]
}

#[test]
fn an_ask_of_more_choices_than_a_window_takes_is_told_in_the_part_that_it_takes_and_the_rest_is_said() {
    for (agent, request) in long_asks(3000, 30) {
        let mut talk = at_work();
        talk.hears(request);
        let told = talk.heard();
        for event in told.iter().filter(|event| matches!(event, chat::Event::Ask { .. })) {
            assert!(is_taken(event), "{agent}: the window drops an event of more than {} bytes and the agent waits for ever", crate::osc::REPORT_LIMIT);
        }
        let (ask, _, _, offers, _) = card_of(&told);
        assert!(!offers.is_empty() && offers.len() < 3000, "{agent}: {} rows", offers.len());
        assert!(
            told.iter().any(|event| matches!(event, chat::Event::Note { text, .. } if text.contains("3,000"))),
            "{agent}: the Thread says how many were offered and how many are shown: {told:?}"
        );
        // The last row that the window has answers with its own words, not with another's.
        let last = offers.len() - 1;
        talk.says(chat::Input::Answer { ask, choice: Some(last) });
        let sent = answer(&talk).to_string();
        assert!(sent.contains(&format!("{last:05} ")) || sent.contains(&format!("id{last}\"")), "{agent}: {sent}");
    }
}

#[test]
fn a_question_of_a_hundred_thousand_letters_is_told_to_a_window_in_the_part_that_it_takes() {
    let words = long_words(100_000);
    let asks = [
        ("claude", claude_asks(98, &[claude_question(&words, "Big", vec![opt("A", ""), opt("B", "")], false)])),
        ("codex", codex_asks(98, &[codex_question("q1", "Big", &words, false, vec![opt("A", ""), opt("B", "")])])),
        ("cursor", cursor_asks(98, json!([{"id": "q1", "prompt": words, "options": [{"id": "a", "label": "A"}, {"id": "b", "label": "B"}]}]))),
    ];
    for (agent, request) in asks {
        let mut talk = at_work();
        talk.hears(request);
        let told = talk.heard();
        for event in told.iter().filter(|event| matches!(event, chat::Event::Ask { .. })) {
            assert!(is_taken(event), "{agent}: the window drops an event of more than {} bytes", crate::osc::REPORT_LIMIT);
        }
        let (ask, ..) = card_of(&told);
        // What is answered is what the agent listed, whatever was cut of the words on the card.
        talk.says(chat::Input::Answer { ask, choice: Some(1) });
        let sent = answer(&talk).to_string();
        assert!(sent.contains("\"B\"") || sent.contains("\"b\""), "{agent}: {sent}");
    }
}

/// A permission to run a command of `lines` lines, as an agent words it: the call comes with the question, the lines are the command's own.
fn permission_for_lines(id: u64, lines: usize) -> Value {
    let command = (1..=lines).map(|n| format!("echo step{n}")).collect::<Vec<_>>().join("\n");
    json!({"jsonrpc": "2.0", "id": id, "method": "session/request_permission", "params": {
        "sessionId": "s1",
        "toolCall": {"toolCallId": "t1", "title": "echo step1", "kind": "execute", "status": "pending", "rawInput": {"command": command}},
        "options": ALLOW_OR_NOT.iter().map(|(id, name, kind)| json!({"optionId": id, "name": name, "kind": kind})).collect::<Vec<_>>(),
    }})
}

#[test]
fn a_command_of_many_lines_has_every_line_either_in_the_card_or_counted_as_left_out_of_it() {
    // A person who allows a command allows all of its lines. The card keeps the first lines and the last few and says how many lie between, but
    // the command that was cut at forty lines before that said "24 lines left out" for one of a hundred and the person was never told of the rest.
    for lines in [3usize, 17, 40, 41, 100, 5_000] {
        let mut talk = at_work();
        talk.hears(permission_for_lines(107, lines));
        let told = talk.heard();
        let details = told
            .iter()
            .rev()
            .find_map(|event| match event {
                chat::Event::Ask { details, .. } => Some(details.clone()),
                _ => None,
            })
            .expect("a permission");
        let (kept, left) = chat::count_lines(&details);
        assert_eq!(kept + left, lines, "a command of {lines} lines: {kept} lines in the card and {left} said to be left out of it");
        for event in told.iter().filter(|event| matches!(event, chat::Event::Ask { .. })) {
            assert!(is_taken(event), "and a window takes it");
        }
    }
}

// ---- (b) the answer goes back in the agent's own words

#[test]
fn claude_code_is_answered_with_the_labels_it_listed_and_the_words_in_the_field_it_made_for_them() {
    let one = || claude_asks(100, &[claude_question("Which?", "Pick", vec![opt("SQLite", ""), opt("Postgres", "")], false)]);
    // A pick.
    let mut talk = at_work();
    talk.hears(one());
    let (ask, ..) = card_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    assert_eq!(answer(&talk), &json!({"action": "accept", "content": {"question_0": "Postgres"}}));
    // Words of the person's own.
    let mut talk = at_work();
    talk.hears(one());
    let (ask, ..) = card_of(&talk.heard());
    talk.says(chat::Input::Reply { ask, text: "MariaDB".into() });
    let content = &answer(&talk)["content"];
    assert!(content["question_0_custom"] == "MariaDB" && content.get("question_0").is_none(), "{content}");
    // Several, with a line of their own.
    let mut talk = at_work();
    talk.hears(claude_asks(101, &[claude_question("Which?", "Pick", vec![opt("lint", ""), opt("tests", ""), opt("audit", "")], true)]));
    let (ask, ..) = card_of(&talk.heard());
    talk.says(chat::Input::Pick { ask, chosen: vec![0, 2], text: Some("and fmt".into()) });
    assert_eq!(answer(&talk), &json!({"action": "accept", "content": {"question_0": ["lint", "audit"], "question_0_custom": "and fmt"}}));
    // A set of two goes to the agent once, when the last is answered, each in the field of its own.
    let mut talk = at_work();
    talk.hears(claude_asks(
        102,
        &[
            claude_question("First?", "One", vec![opt("a", ""), opt("b", "")], false),
            claude_question("Second?", "Two", vec![opt("c", ""), opt("d", "")], false),
        ],
    ));
    let (ask, ..) = card_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    assert_eq!(answers_to(&talk, &json!(102)), 0, "nothing goes to the agent before the last");
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(answer(&talk), &json!({"action": "accept", "content": {"question_0": "b", "question_1": "c"}}));
}

#[test]
fn codex_is_answered_with_the_label_it_listed_and_a_line_of_its_own_with_its_spare_row_and_its_note() {
    let ask_of_codex = || codex_asks(103, &[codex_question("q1", "Deploy", "Which environment?", true, vec![opt("Staging", ""), opt("Prod", "")])]);
    let mut talk = at_work();
    talk.hears(ask_of_codex());
    let (ask, ..) = card_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    assert_eq!(answer(&talk), &json!({"action": "accept", "content": {"q1": "Staging"}}));
    // Words of the person's own: the spare row that the adapter listed is the value, and the words are the note beside it.
    let mut talk = at_work();
    talk.hears(ask_of_codex());
    let (ask, ..) = card_of(&talk.heard());
    talk.says(chat::Input::Reply { ask, text: "the demo box".into() });
    assert_eq!(answer(&talk), &json!({"action": "accept", "content": {"q1": "None of the above", "q1_note": "the demo box"}}));
}

#[test]
fn cursor_agent_is_answered_with_the_ids_it_listed_and_the_words_of_the_person_as_free_text() {
    let mut talk = at_work();
    talk.hears(cursor_asks(104, two_questions()));
    let (ask, ..) = card_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(1) });
    talk.says(chat::Input::Pick { ask, chosen: vec![0, 1], text: Some("both, please".into()) });
    assert_eq!(
        answer(&talk),
        &json!({"outcome": {"outcome": "answered", "answers": [
            {"questionId": "mode", "selectedOptionIds": ["plan"]},
            {"questionId": "tests", "selectedOptionIds": ["yes", "no"], "freeformText": "both, please"},
        ]}})
    );
}

#[test]
fn a_permission_is_answered_with_the_id_of_an_option_that_the_agent_listed_whichever_way_it_is_dismissed() {
    let sets: [(&str, Value); 2] = [
        ("claude and codex", permission_request(105, "t1", &ALLOW_OR_NOT)),
        ("opencode", opencode_permission(105)),
    ];
    for (agent, request) in sets {
        let listed: Vec<String> = request["params"]["options"].as_array().unwrap().iter().map(|option| option["optionId"].as_str().unwrap().to_string()).collect();
        for (press, label) in [(Some(0), "the first"), (Some(1), "the second"), (Some(2), "the third"), (None, "Esc")] {
            let mut talk = at_work();
            talk.hears(request.clone());
            let (ask, ..) = card_of(&talk.heard());
            talk.says(chat::Input::Answer { ask, choice: press });
            let sent = answer(&talk);
            let id = sent["outcome"]["optionId"].as_str();
            assert!(id.is_some_and(|id| listed.iter().any(|one| one == id)), "{agent}, {label}: an id that the agent never listed: {sent}");
            if press.is_none() {
                assert_eq!(sent["outcome"]["outcome"], "selected", "{agent}: Esc is the agent's own `reject`, the way that it listed for no");
                assert_eq!(id, listed.last().map(String::as_str), "{agent}");
            }
        }
    }
}

#[test]
fn a_plan_is_answered_in_the_words_of_its_agent_and_a_dismissed_one_is_answered_cancelled() {
    for (press, outcome) in [(Some(0), "accepted"), (Some(1), "rejected"), (None, "cancelled")] {
        let mut talk = at_work();
        talk.hears(cursor_plan(106, "Tidy up"));
        let (ask, what, ..) = card_of(&talk.heard());
        assert_eq!(what, chat::AskKind::Plan);
        talk.says(chat::Input::Answer { ask, choice: press });
        assert_eq!(answer(&talk)["outcome"]["outcome"], outcome);
    }
}

// ---- (c) a second ask while one is open

type Request = fn(u64) -> Value;

fn a_permission(id: u64) -> Value {
    permission_request(id, "t1", &ALLOW_OR_NOT)
}

fn a_claude_question(id: u64) -> Value {
    claude_asks(id, &[claude_question("Which database?", "Database", vec![opt("SQLite", ""), opt("Postgres", "")], false)])
}

fn a_codex_question(id: u64) -> Value {
    codex_asks(id, &[codex_question("q1", "Region", "Which region?", true, vec![opt("eu", ""), opt("us", "")])])
}

fn a_cursor_question(id: u64) -> Value {
    cursor_asks(id, two_questions())
}

fn a_cursor_plan(id: u64) -> Value {
    cursor_plan(id, "Rename the module")
}

#[test]
fn a_second_ask_waits_behind_the_first_of_any_kind_and_both_are_seen_in_order_and_none_is_lost() {
    let kinds: [(&str, Request, &str); 5] = [
        ("a permission", a_permission, ""),
        ("a Claude Code question", a_claude_question, "Which database?"),
        ("a Codex question", a_codex_question, "Which region?"),
        ("a Cursor Agent set", a_cursor_question, "Which mode?"),
        ("a Cursor Agent plan", a_cursor_plan, "Rename the module"),
    ];
    for (first_name, first, first_words) in kinds {
        for (second_name, second, second_words) in kinds {
            let name = format!("{first_name}, then {second_name}");
            let mut talk = at_work();
            let mut log = chat::ChatLog::default();
            talk.hears(first(200));
            talk.hears(second(201));
            let told = talk.heard();
            let (front, _, title, _, shape) = card_of(&told);
            assert_eq!(shape.behind, 1, "{name}: the card is told that one waits behind it");
            assert!(title.contains(first_words) || shape.head.as_deref().unwrap_or_default().contains(first_words), "{name}: the first stays: {title:?}");
            for event in told {
                log.apply(event);
            }
            assert_eq!((answers_to(&talk, &json!(200)), answers_to(&talk, &json!(201))), (0, 0), "{name}: neither is answered yet");
            // The first is dismissed (Esc), and the second is the card now, with its own words.
            talk.says(chat::Input::Answer { ask: front, choice: None });
            assert_eq!((answers_to(&talk, &json!(200)), answers_to(&talk, &json!(201))), (1, 0), "{name}: the first is answered once and the second waits");
            let told = talk.heard();
            let (next, _, title, _, shape) = card_of(&told);
            assert_ne!(next, front, "{name}: the second is a card of its own");
            assert_eq!(shape.behind, 0, "{name}");
            assert!(title.contains(second_words) || shape.head.as_deref().unwrap_or_default().contains(second_words), "{name}: its own words: {title:?}");
            for event in told {
                log.apply(event);
            }
            assert_eq!(log.asked().map(|ask| ask.id), Some(next), "{name}: the window holds the second");
            talk.says(chat::Input::Answer { ask: next, choice: None });
            thread_of(&mut talk, &mut log);
            assert_eq!((answers_to(&talk, &json!(200)), answers_to(&talk, &json!(201))), (1, 1), "{name}: each answered once");
            assert!(talk.asks_is_empty() && log.asked().is_none(), "{name}");
        }
    }
}

// ---- (e) a cancel in the middle

#[test]
fn stop_in_the_middle_of_any_ask_tells_the_agent_and_takes_the_card_away() {
    let cancelled = json!({"outcome": {"outcome": "cancelled"}});
    let kinds: [(&str, Request, Value); 5] = [
        ("a permission", a_permission, cancelled.clone()),
        ("a Claude Code question", a_claude_question, json!({"action": "cancel"})),
        ("a Codex question", a_codex_question, json!({"action": "cancel"})),
        ("a Cursor Agent set", a_cursor_question, cancelled.clone()),
        ("a Cursor Agent plan", a_cursor_plan, cancelled),
    ];
    for (name, request, told_to_the_agent) in kinds {
        let mut talk = at_work();
        let mut log = chat::ChatLog::default();
        talk.hears(request(300));
        thread_of(&mut talk, &mut log);
        assert!(log.asked().is_some(), "{name}");
        talk.says(chat::Input::Cancel);
        thread_of(&mut talk, &mut log);
        assert!(log.asked().is_none() && talk.asks_is_empty(), "{name}: the card goes");
        assert_eq!(answers_to(&talk, &json!(300)), 1, "{name}: the agent is answered once");
        let sent = &talk.sent;
        let at_reply = sent.iter().position(|value| value.get("method").is_none() && value["id"] == 300).unwrap();
        let at_cancel = sent.iter().position(|value| value["method"] == "session/cancel").expect("the agent is told to stop");
        assert!(at_cancel < at_reply, "{name}: the agent is told to stop before the ask is answered");
        assert_eq!(sent[at_reply]["result"], told_to_the_agent, "{name}");
        // The turn ends as the agent ends it, and the next message goes.
        let id = last_prompt(&talk);
        ends_turn(&mut talk, id);
        talk.says(chat::Input::Say { text: "next".into(), files: vec![] });
        assert_eq!(talk.sent.last().unwrap()["method"], "session/prompt", "{name}");
    }
}

#[test]
fn an_ask_of_any_kind_that_comes_while_the_turn_is_being_stopped_is_given_up_once_and_put_to_nobody() {
    let cancelled = json!({"outcome": {"outcome": "cancelled"}});
    let kinds: [(&str, Request, Value); 5] = [
        ("a permission", a_permission, cancelled.clone()),
        ("a Claude Code question", a_claude_question, json!({"action": "cancel"})),
        ("a Codex question", a_codex_question, json!({"action": "cancel"})),
        ("a Cursor Agent set", a_cursor_question, cancelled.clone()),
        ("a Cursor Agent plan", a_cursor_plan, cancelled),
    ];
    for (name, request, told_to_the_agent) in kinds {
        let mut talk = at_work();
        let mut log = chat::ChatLog::default();
        talk.says(chat::Input::Cancel);
        thread_of(&mut talk, &mut log);
        // The request was on its way when the Stop was pressed: it is for a turn that is over.
        talk.hears(request(301));
        thread_of(&mut talk, &mut log);
        assert!(log.asked().is_none() && talk.asks_is_empty(), "{name}: no card is drawn for what comes after a Stop");
        assert_eq!(answers_to(&talk, &json!(301)), 1, "{name}: the agent is answered once");
        let at_reply = talk.sent.iter().position(|value| value.get("method").is_none() && value["id"] == 301).unwrap();
        assert_eq!(talk.sent[at_reply]["result"], told_to_the_agent, "{name}");
        // What an agent says after it was answered so is no answer: its turn is the person's Stop.
        let id = last_prompt(&talk);
        ends_turn(&mut talk, id);
        let told = talk.heard();
        assert!(told.iter().any(|event| matches!(event, chat::Event::Done { how: chat::How::Stopped, .. })), "{name}: the turn ends as a stopped one: {told:?}");
    }
}

#[test]
fn esc_in_the_middle_of_a_set_leaves_the_whole_of_it_and_goes_to_the_agent_as_the_word_that_it_knows() {
    // A Claude Code set: Esc after the first answer leaves the form, and the agent gets the one answer that it takes for it.
    let mut talk = at_work();
    talk.hears(claude_asks(
        310,
        &[
            claude_question("First?", "One", vec![opt("a", ""), opt("b", "")], false),
            claude_question("Second?", "Two", vec![opt("c", ""), opt("d", "")], false),
        ],
    ));
    let (ask, ..) = card_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    talk.says(chat::Input::Answer { ask, choice: None });
    assert_eq!(answer(&talk), &json!({"action": "cancel"}));
    assert_eq!(answers_to(&talk, &json!(310)), 1);
    // A Cursor Agent set: the same Esc is `skipped`.
    let mut talk = at_work();
    talk.hears(cursor_asks(311, two_questions()));
    let (ask, ..) = card_of(&talk.heard());
    talk.says(chat::Input::Answer { ask, choice: Some(0) });
    talk.says(chat::Input::Answer { ask, choice: None });
    assert_eq!(answer(&talk)["outcome"]["outcome"], "skipped");
    assert_eq!(answers_to(&talk, &json!(311)), 1);
}

// ---- (f) the agent stops waiting

#[test]
fn an_ask_that_the_agent_withdraws_is_taken_away_and_answered_and_the_next_is_drawn() {
    let kinds: [(&str, Request); 5] = [
        ("a permission", a_permission),
        ("a Claude Code question", a_claude_question),
        ("a Codex question", a_codex_question),
        ("a Cursor Agent set", a_cursor_question),
        ("a Cursor Agent plan", a_cursor_plan),
    ];
    for (name, request) in kinds {
        let mut talk = at_work();
        let mut log = chat::ChatLog::default();
        talk.hears(request(400));
        talk.hears(a_permission(401));
        thread_of(&mut talk, &mut log);
        let first = log.asked().map(|ask| ask.id).expect("the first is drawn");
        talk.hears(json!({"jsonrpc": "2.0", "method": "$/cancel_request", "params": {"requestId": 400}}));
        thread_of(&mut talk, &mut log);
        assert_eq!(answers_to(&talk, &json!(400)), 1, "{name}: the agent is answered, as ACP says a receiver MUST answer a request that was cancelled");
        let reply = talk.sent.iter().find(|value| value.get("method").is_none() && value["id"] == 400).unwrap();
        assert_eq!(reply["error"]["code"], -32800, "{name}: {reply}");
        let now = log.asked().map(|ask| ask.id).expect("the next is the card");
        assert_ne!(now, first, "{name}: the card that was withdrawn is gone and the one that waited is drawn");
        // An answer of the person to the card that went is nothing: the agent is not answered twice.
        talk.says(chat::Input::Answer { ask: first, choice: Some(0) });
        assert_eq!(answers_to(&talk, &json!(400)), 1, "{name}: not answered twice");
        assert_eq!(answers_to(&talk, &json!(401)), 0, "{name}: and the answer that was for the dead card is not the next one's");
    }
}

#[test]
fn an_ask_that_outlives_its_turn_is_taken_away_and_the_agent_is_answered_as_when_the_person_gives_up() {
    let kinds: [(&str, Request); 5] = [
        ("a permission", a_permission),
        ("a Claude Code question", a_claude_question),
        ("a Codex question", a_codex_question),
        ("a Cursor Agent set", a_cursor_question),
        ("a Cursor Agent plan", a_cursor_plan),
    ];
    for (name, request) in kinds {
        let mut talk = at_work();
        let mut log = chat::ChatLog::default();
        talk.hears(request(410));
        thread_of(&mut talk, &mut log);
        assert!(log.asked().is_some(), "{name}");
        // The agent gave up waiting without a word and ended its turn.
        let id = last_prompt(&talk);
        ends_turn(&mut talk, id);
        thread_of(&mut talk, &mut log);
        assert!(log.asked().is_none() && talk.asks_is_empty(), "{name}: the card is not left live");
        assert_eq!(answers_to(&talk, &json!(410)), 1, "{name}: and the agent that may be waiting still is answered");
    }
}
