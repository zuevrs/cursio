//! What the server asks of a person: a decision on an operation (`approval/request`) and a question of the agent's (`user-question/ask`), put to the Thread as its own cards, and what the
//! person answers carried back to the server.
//!
//! A decision is a `session/request_permission` of ACP, with two choices and no third: the server grants ONE operation (`allowed-once`) and no grant outlives it, so there is no `allow_always`
//! to offer. A question is an `elicitation/create` form of the same shape that omp's `ask` is shown as (one field for each question, the choices as `oneOf`, the words of the person's own in
//! `<key>__other`), which the Thread already draws, and the answer is read back by the label of each choice, which is what the server's answers name (`selected` holds labels).
//!
//! Both are asked of the engine as requests with ids of the bridge's own, and every answer is matched by that id: an answer for an id that nobody asked is left alone, a second answer to
//! one is left alone, and the question that the server stops waiting for (`user-question.cancelled`) is taken back from the Thread (`$/cancel_request`), whose late answer is dropped.
//!
//! One question is the review of a plan: the tool that leaves plan mode (`exit_plan_mode`) puts the plan to the person as a question that has the plan as its detail and says in its intent that it is
//! a review (`plan-review`, with the label that approves). It is shown as the card that every agent's plan has, which a permission to leave planning is shown as (`session/request_permission` of
//! the kind `switch_mode`, the plan in `rawInput`): `Implement` is the label that approves, `Keep planning` the first label that does not, and a card that is let go of is the question cancelled,
//! which the server answers by ending the turn with plan mode still on. Approving answers the review and no more: the plan is in the server's hands already, and a message of the person's is the
//! way to say what to change.

use super::*;

/// The most asks that wait for a person at once; one past it is refused at the server (`cancelled`), which fails closed.
pub(super) const MOST_OPEN: usize = 64;

/// What the ids of the asks that go to the Thread begin with.
const ID_PREFIX: &str = "dsh-ask-";

/// The most characters of what a card says of the operation or of a question.
const MOST_WORDS: usize = 600;

/// What the server waits for, by the id that the Thread was asked under.
enum Open {
    Approval { server_id: Value },
    Question { server_id: Value, request_id: String, questions: Vec<Value> },
    /// The review of a plan, shown as the card of a plan: the id of its question, and the labels that approve it and that ask for more planning (none where the question has no other).
    Review { server_id: Value, request_id: String, question: String, approve: String, decline: Option<String> },
}

/// A question that is the review of a plan, read from what the server said of it.
struct Review {
    question: String,
    plan: String,
    call: Option<String>,
    approve: String,
    decline: Option<String>,
}

/// The review that a question is, where it is one: its intent says `plan-review` and the label that approves, that label is one of its choices, and its detail is the plan with words in it.
fn review_of(question: &Value) -> Option<Review> {
    let intent = question.get("intent")?;
    if text(intent, "kind") != Some("plan-review") {
        return None;
    }
    let approve = text(intent, "approve").filter(|label| !label.is_empty())?;
    let labels: Vec<&str> = question.get("options").and_then(Value::as_array).into_iter().flatten().filter_map(label_of).collect();
    if !labels.contains(&approve) {
        return None;
    }
    let plan = text(question, "detail").filter(|plan| !plan.trim().is_empty())?;
    Some(Review {
        question: text(question, "id").unwrap_or_default().to_string(),
        plan: plan.to_string(),
        call: text(intent, "callId").map(str::trim).filter(|call| !call.is_empty()).map(str::to_string),
        approve: approve.to_string(),
        decline: labels.iter().find(|label| **label != approve).map(|label| label.to_string()),
    })
}

/// The asks that wait.
#[derive(Default)]
pub(super) struct Asks {
    next: u64,
    open: HashMap<String, Open>,
    /// The ids of asks that were taken back, so that their late answers are known for what they are and dropped.
    withdrawn: Vec<String>,
}

/// What an ask came to: a card for the Thread, or the line to answer the server with at once where there is none to show.
pub(super) enum Asked {
    Card(Message),
    Answer(String),
}

fn cut_words(words: &str) -> String {
    cut(words.trim(), MOST_WORDS)
}

impl Asks {
    fn id(&mut self) -> String {
        self.next += 1;
        format!("{ID_PREFIX}{}", self.next)
    }


    /// An `approval/request`: the tool, the call it is for where the server names one, and why where the asker said. A decision that cannot be shown (too many wait) is answered `cancelled`.
    pub(super) fn approval(&mut self, session: &str, server_id: &Value, params: &Value) -> Asked {
        if self.open.len() >= MOST_OPEN {
            return Asked::Answer(wire::answer_line(server_id, json!({"outcome": "cancelled"})));
        }
        let tool = text(params, "toolName").map(str::trim).filter(|name| !name.is_empty()).unwrap_or("tool");
        let call = text(params, "callId").map(str::trim).filter(|call| !call.is_empty()).map(str::to_string).unwrap_or_else(|| format!("approval-{}", self.next + 1));
        let mut tool_call = json!({"toolCallId": call, "title": cut_words(tool), "kind": super::events::kind_of(tool), "status": "pending"});
        if let Some(reason) = text(params, "reason").map(str::trim).filter(|reason| !reason.is_empty()) {
            tool_call["content"] = json!([{"type": "content", "content": {"type": "text", "text": cut_words(reason)}}]);
        }
        let id = self.id();
        self.open.insert(id.clone(), Open::Approval { server_id: server_id.clone() });
        Asked::Card(Message::Request {
            id: json!(id),
            method: "session/request_permission".to_string(),
            params: json!({
                "sessionId": session,
                "toolCall": tool_call,
                "options": [
                    {"optionId": "allow", "name": tr!("Allow once"), "kind": "allow_once"},
                    {"optionId": "reject", "name": tr!("Reject"), "kind": "reject_once"},
                ],
            }),
        })
    }

    /// A `user-question/ask`: the form of its questions. A request that holds none that can be asked is answered as a dismissal, which the server takes as `ASK_CANCELLED` and not as an answer.
    pub(super) fn question(&mut self, session: &str, server_id: &Value, params: &Value) -> Asked {
        let questions: Vec<Value> = params.get("questions").and_then(Value::as_array).map(|list| list.iter().filter(|item| text(item, "question").is_some_and(|words| !words.trim().is_empty())).cloned().collect()).unwrap_or_default();
        if questions.is_empty() || self.open.len() >= MOST_OPEN {
            return Asked::Answer(wire::answer_line(server_id, json!({"cancelled": true})));
        }
        let request_id = text(params, "requestId").map(str::to_string).unwrap_or_default();
        let id = self.id();
        if let [only] = questions.as_slice()
            && let Some(review) = review_of(only)
        {
            return Asked::Card(self.review(session, &id, server_id, request_id, review));
        }
        let params = form_of(session, &questions);
        self.open.insert(id.clone(), Open::Question { server_id: server_id.clone(), request_id, questions });
        Asked::Card(Message::Request { id: json!(id), method: "elicitation/create".to_string(), params })
    }

    /// The card of a plan that is put to the person for review: a permission to leave planning (`switch_mode`) with the plan as it was written.
    fn review(&mut self, session: &str, id: &str, server_id: &Value, request_id: String, review: Review) -> Message {
        let call = review.call.clone().unwrap_or_else(|| format!("plan-{id}"));
        let decline = review.decline.clone().unwrap_or_else(|| tr!("Keep planning").to_string());
        let params = json!({
            "sessionId": session,
            "toolCall": {"toolCallId": call, "title": tr!("Plan ready"), "kind": "switch_mode", "status": "pending", "rawInput": {"plan": review.plan}},
            "options": [
                {"optionId": "allow", "name": review.approve, "kind": "allow_once"},
                {"optionId": "reject", "name": decline, "kind": "reject_once"},
            ],
        });
        self.open.insert(id.to_string(), Open::Review { server_id: server_id.clone(), request_id, question: review.question, approve: review.approve, decline: review.decline });
        Message::Request { id: json!(id), method: "session/request_permission".to_string(), params }
    }

    /// The answer of the Thread to one of the asks, as the line for the server; none where nobody asked it or it was taken back.
    pub(super) fn answered(&mut self, id: &Value, result: &Result<Value, Failure>) -> Option<String> {
        let key = id.as_str()?.to_string();
        if let Some(at) = self.withdrawn.iter().position(|gone| *gone == key) {
            self.withdrawn.remove(at);
            return None;
        }
        let open = self.open.remove(&key)?;
        Some(match open {
            Open::Approval { server_id } => wire::answer_line(&server_id, json!({"outcome": outcome_of(result)})),
            Open::Question { server_id, questions, .. } => wire::answer_line(&server_id, answers_of(&questions, result)),
            Open::Review { server_id, question, approve, decline, .. } => wire::answer_line(&server_id, review_answer(&question, &approve, decline.as_deref(), result)),
        })
    }

    /// The server stops waiting for a question: the card is taken back from the Thread, and its late answer, if one comes, is dropped.
    pub(super) fn cancelled(&mut self, request_id: &str) -> Option<Message> {
        let key = self.open.iter().find_map(|(key, open)| matches!(open, Open::Question { request_id: asked, .. } | Open::Review { request_id: asked, .. } if !request_id.is_empty() && asked == request_id).then(|| key.clone()))?;
        self.open.remove(&key);
        if self.withdrawn.len() >= MOST_OPEN {
            self.withdrawn.remove(0);
        }
        self.withdrawn.push(key.clone());
        Some(Message::Notice { method: "$/cancel_request".to_string(), params: json!({"requestId": key}) })
    }

    /// Every card that waits is taken back from the Thread, as a process that is gone leaves none to answer; nothing is said to the server, which is not there to hear.
    pub(super) fn withdraw_all(&mut self) -> Vec<Message> {
        let mut keys: Vec<String> = self.open.drain().map(|(key, _)| key).collect();
        keys.sort();
        keys.into_iter().map(|key| Message::Notice { method: "$/cancel_request".to_string(), params: json!({"requestId": key}) }).collect()
    }
}

/// What the Thread answered to a decision, as the server's three outcomes: `allowed-once` only for the choice that grants, `rejected` for the one that refuses, and `cancelled` for a card that
/// was let go of or a failure (nothing is granted by default).
fn outcome_of(result: &Result<Value, Failure>) -> &'static str {
    let Ok(result) = result else { return "cancelled" };
    let outcome = result.get("outcome");
    match (outcome.and_then(|outcome| text(outcome, "outcome")), outcome.and_then(|outcome| text(outcome, "optionId"))) {
        (Some("selected"), Some("allow")) => "allowed-once",
        (Some("selected"), Some("reject")) => "rejected",
        _ => "cancelled",
    }
}

/// What the Thread answered to the card of a plan, as the server's answer to the review: the label that approves for the button that approves, the label that asks for more planning for the
/// other (the dismissal where the question has none), and the dismissal for a card that was let go of or a failure (`ASK_CANCELLED`: nothing is approved by default).
fn review_answer(question: &str, approve: &str, decline: Option<&str>, result: &Result<Value, Failure>) -> Value {
    let chosen = match outcome_of(result) {
        "allowed-once" => Some(approve),
        "rejected" => decline,
        _ => None,
    };
    match chosen {
        Some(label) => json!({"answers": [{"id": question, "selected": [label]}]}),
        None => json!({"cancelled": true}),
    }
}

/// The label of a choice as the form offers it.
fn label_of(option: &Value) -> Option<&str> {
    option.as_str().or_else(|| text(option, "label")).filter(|label| !label.is_empty())
}

/// The form for the questions: one field for each, named `q0`, `q1`... (the id of a question is the server's and is kept for the answer), the choices of one as `oneOf` (as an array of them where it
/// takes more than one), and the words of the person's own beside it.
fn form_of(session: &str, questions: &[Value]) -> Value {
    let mut properties = serde_json::Map::new();
    let mut required = Vec::new();
    for (place, question) in questions.iter().enumerate() {
        let key = format!("q{place}");
        let title = cut_words(text(question, "question").unwrap_or_default());
        let options: Vec<Value> = question
            .get("options")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|option| {
                let label = label_of(option)?;
                let mut choice = json!({"const": label, "title": label});
                if let Some(description) = text(option, "description").map(str::trim).filter(|description| !description.is_empty()) {
                    choice["description"] = json!(cut_words(description));
                }
                Some(choice)
            })
            .collect();
        let many = question.get("multiSelect").and_then(Value::as_bool).unwrap_or(false);
        let mut field = if options.is_empty() {
            json!({"type": "string", "title": title})
        } else if many {
            json!({"type": "array", "title": title, "items": {"type": "string", "oneOf": options}})
        } else {
            json!({"type": "string", "title": title, "oneOf": options})
        };
        // The heading and the detail go under the question, as what the agent said of it.
        let said: Vec<&str> = ["header", "detail"].iter().filter_map(|key| text(question, key)).map(str::trim).filter(|words| !words.is_empty()).collect();
        if !said.is_empty() {
            field["description"] = json!(cut_words(&said.join("\n")));
        }
        let has_choices = field.get("oneOf").is_some() || field.get("items").is_some();
        properties.insert(key.clone(), field);
        if has_choices {
            properties.insert(format!("{key}__other"), json!({"type": "string", "title": "Other (type your own)"}));
        }
        required.push(key);
    }
    let message = match questions {
        [only] => cut_words(text(only, "question").unwrap_or_default()),
        _ => tr!("Answer these questions").to_string(),
    };
    json!({"mode": "form", "sessionId": session, "message": message, "requestedSchema": {"type": "object", "properties": properties, "required": required}})
}

/// What the Thread answered to a question, as the server's answer: every question once (`answers` names every id exactly once), with the labels that were chosen (of that question's own choices, none
/// twice, one only where it takes one) and the person's own words as `custom`. A card that was let go of, or a failure, is the dismissal (`{cancelled: true}`), which is never an answer.
fn answers_of(questions: &[Value], result: &Result<Value, Failure>) -> Value {
    let Ok(result) = result else { return json!({"cancelled": true}) };
    if text(result, "action") != Some("accept") {
        return json!({"cancelled": true});
    }
    let Some(content) = result.get("content").and_then(Value::as_object) else { return json!({"cancelled": true}) };
    let words_of = |key: &str| content.get(key).and_then(Value::as_str).map(str::trim).filter(|words| !words.is_empty()).map(str::to_string);
    let answers: Vec<Value> = questions
        .iter()
        .enumerate()
        .map(|(place, question)| {
            let key = format!("q{place}");
            let labels: Vec<&str> = question.get("options").and_then(Value::as_array).into_iter().flatten().filter_map(label_of).collect();
            let many = question.get("multiSelect").and_then(Value::as_bool).unwrap_or(false);
            let mut custom = words_of(&format!("{key}__other"));
            let mut selected: Vec<String> = Vec::new();
            match content.get(&key) {
                Some(Value::String(words)) if labels.is_empty() => custom = custom.or_else(|| Some(words.trim().to_string()).filter(|words| !words.is_empty())),
                Some(Value::String(label)) if labels.contains(&label.as_str()) => selected.push(label.clone()),
                Some(Value::Array(chosen)) => {
                    for label in chosen.iter().filter_map(Value::as_str) {
                        if labels.contains(&label) && !selected.iter().any(|kept| kept == label) {
                            selected.push(label.to_string());
                        }
                    }
                }
                _ => {}
            }
            // A question of one choice that has a choice and words together is answered by the words: they are what the person added to say that none of the choices is it.
            if !many {
                selected.truncate(1);
                if custom.is_some() {
                    selected.clear();
                }
            }
            let mut answer = json!({"id": text(question, "id").unwrap_or_default(), "selected": selected});
            if let Some(words) = custom {
                answer["custom"] = json!(words);
            }
            answer
        })
        .collect();
    json!({"answers": answers})
}
