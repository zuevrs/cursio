//! What an agent asks of the user with `elicitation/create`, a part of the Agent
//! Client Protocol that is not settled yet: a form of a few fields, which is
//! put to the user one field after the other (a choice, some choices, a yes or
//! no, a line of text, a number), and what was filled in is sent back as one
//! answer. omp asks all of what it asks the user (a question with answers to
//! choose from, a confirmation, a line to type) this way.
//!
//! This is the form read from what the agent sent, and the answer made of
//! what was filled in. What is shown, and how the user answers, is the
//! engine's (`acp`).

use serde_json::{Map, Value, json};

/// What one field of a form asks for.
#[derive(Debug, Clone, PartialEq)]
pub enum Kind {
    /// One of these: the value that is sent, and the words that it is shown by.
    /// `default` is the one that the agent recommends.
    One { options: Vec<(String, String)>, default: Option<usize> },
    /// Any of these. `default` is the places of the ones that the agent ticked beforehand (the `default` of the property is a list of values), in
    /// the order of the options: a value that is none of the options ticks nothing, and one that is said twice ticks its option once. `fewest` is how many
    /// of them the agent says must be ticked at the least (`minItems`); none where it says none, says 0, or says what is no count.
    Many { options: Vec<(String, String)>, default: Vec<usize>, fewest: Option<usize> },
    /// A yes or a no. `default` is the answer that the agent recommends: the list begins on it.
    Yes { default: Option<bool> },
    /// A line of text. `fewest` and `most` are how many letters it may have, where the agent said (`minLength`, `maxLength`); its
    /// `pattern` and `format` are the agent's own to check.
    Text { default: Option<String>, fewest: Option<usize>, most: Option<usize> },
    /// A number; a whole one when `whole`. `least` and `most` are the bounds that the agent said (`minimum`, `maximum`, both inclusive),
    /// and `default` is the one it recommends.
    Number { whole: bool, least: Option<f64>, most: Option<f64>, default: Option<f64> },
}

/// One field of a form.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// What it is called in what is sent back.
    pub key: String,
    /// What it asks.
    pub title: String,
    /// More words about it: a heading, or what the line is for.
    pub note: Option<String>,
    /// The words that go with each of the options, in step with them (empty where there are none).
    pub notes: Vec<String>,
    pub kind: Kind,
    /// Beside a choice, a line of text that stands for the answer that is none of them
    /// ("Other (type your own)"): what it is called in what is sent back, and the words it is shown by.
    pub other: Option<(String, String)>,
    pub pictures: Vec<crate::chat::AskPicture>,
    /// The value of the row that the agent added for the answer that is none of the others, taken out of the options because the row for words of
    /// their own (`other`) stands for it: it is what is sent for the choice when words are typed in its place (Codex's `None of the above`).
    pub spare: Option<String>,
    /// The line of text asks for a secret: the agent's own flag says so (`flagged_secret`), or the words of what it asks do (`says_secret`). What is
    /// typed goes to the agent and to nothing else (`chat::Shape::secret`, `chat::KEPT_PRIVATE`).
    pub secret: bool,
    /// The agent does not require an answer to it: the form says which fields it requires (`required`), and this one is not among them. The person may skip it (`Skip` and
    /// Escape), and the form goes on without it; only a Stop lets the whole form go. A form that does not say which are required has them all required, as it always had.
    pub optional: bool,
}

/// A form: what it says, and what it asks.
#[derive(Debug, Clone, PartialEq)]
pub struct Form {
    pub message: String,
    pub fields: Vec<Field>,
    pub pictures: Vec<crate::chat::AskPicture>,
    /// The agent does not wait for the answer (`_meta.codex.delivery: "async"`, `acp::engine::air_later`): the window shows a capsule that opens into the card, and the card
    /// says that the agent can keep working. Never read from the agent's form by `form_of`: the engine sets it.
    pub later: bool,
    /// The fields are secrets that Cursio itself writes to this file of the project's folder (the tool `request_secret`, `mcp::secret`), and the agent is
    /// not given what is typed: the card says so (`chat::Shape::path`) in the place of the words that say that it goes to the agent. Never read from
    /// the agent's form by `form_of`: the engine sets it.
    pub secret_to: Option<String>,
    /// Where a card read a request of its agent as this form (`vendors::VendorRpcAction::Form`: Grok's question tool is a request of its own, no `elicitation/create`), the request and
    /// the card: the answer is worded by that card (`Form::filled`, `let_go` and `not_shown`) and not in the protocol's words, which every other form is answered in. Never read from the
    /// agent's form by `form_of`: the engine sets it.
    pub asked_as: Option<Box<Asked>>,
}

/// A request that a card read as a form: the card, and the request as the agent sent it, which the card words the answer from (`vendors::VendorAcpQuirks::form_reply`).
#[derive(Debug, Clone, PartialEq)]
pub struct Asked {
    pub card: crate::vendors::VendorId,
    pub request: Value,
}

/// What became of a form that was asked: it was filled in (what each field was given, by the key of the field), the person let go of it, or it was never put to anybody.
#[derive(Debug, Clone, Copy)]
pub enum Outcome<'a> {
    Filled(&'a Map<String, Value>),
    LetGo,
    NotShown,
}

/// The protocol's own words for what became of a form: the answer of every form that no card read as a request of its own.
pub fn protocol_reply(outcome: Outcome<'_>) -> Value {
    match outcome {
        Outcome::Filled(content) => accepted(content.clone()),
        Outcome::LetGo => cancelled(),
        Outcome::NotShown => declined(),
    }
}

impl Asked {
    /// The answer for `outcome`, in the words of the card that read the request.
    pub fn reply(&self, outcome: Outcome<'_>) -> Value {
        self.card.spec().acp_quirks.form_reply(&self.request, outcome)
    }
}

impl Form {
    /// What goes back to the agent for `outcome`: the card's words where a card read the request as this form, the protocol's where none did.
    fn reply(&self, outcome: Outcome<'_>) -> Value {
        match &self.asked_as {
            Some(asked) => asked.reply(outcome),
            None => protocol_reply(outcome),
        }
    }

    /// The answer of a form that was filled in: `content` is what each field was given, by its key.
    pub fn filled(&self, content: Map<String, Value>) -> Value {
        self.reply(Outcome::Filled(&content))
    }

    /// The answer of a form that the person let go of (a Stop, Escape on a field that is required, a card taken away).
    pub fn let_go(&self) -> Value {
        self.reply(Outcome::LetGo)
    }

    /// The answer of a form that nobody was there to be asked.
    pub fn not_shown(&self) -> Value {
        self.reply(Outcome::NotShown)
    }
}

/// How the words that go with an option are made: `label`, and `description` after it when there is one.
pub fn worded(label: &str, description: &str) -> String {
    if description.is_empty() { label.to_string() } else { format!("{label} \u{2014} {description}") }
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value.get(key).and_then(Value::as_str).filter(|text| !text.is_empty())
}

/// Orders names the way a person would: `q2` before `q10`.
fn natural(a: &str, b: &str) -> std::cmp::Ordering {
    fn chunks(text: &str) -> Vec<(bool, String)> {
        let mut out: Vec<(bool, String)> = Vec::new();
        for ch in text.chars() {
            let digit = ch.is_ascii_digit();
            match out.last_mut() {
                Some((was, run)) if *was == digit => run.push(ch),
                _ => out.push((digit, ch.to_string())),
            }
        }
        out
    }
    let (left, right) = (chunks(a), chunks(b));
    for (x, y) in left.iter().zip(right.iter()) {
        let order = if x.0 && y.0 {
            let (nx, ny) = (x.1.trim_start_matches('0'), y.1.trim_start_matches('0'));
            nx.len().cmp(&ny.len()).then_with(|| nx.cmp(ny))
        } else {
            x.1.cmp(&y.1)
        };
        if order != std::cmp::Ordering::Equal {
            return order;
        }
    }
    left.len().cmp(&right.len())
}

/// What a choice offers: each value with the words for it, and the words that are said about each (perhaps none).
type Offers = (Vec<(String, String)>, Vec<String>);

/// The options of a choice, from `oneOf`/`anyOf` (a value and the words for it, and perhaps more
/// words about it) or from `enum` (the words are the values). An entry that says nothing that can be read is left out, and a value that
/// comes twice is one row, the first one's: two rows that send the same value are no choice, and a list of many that had both marked would
/// send the value twice.
fn options_of(schema: &Value, list: &str) -> Option<Offers> {
    let entries = schema.get(list)?.as_array()?;
    let mut options: Vec<(String, String)> = Vec::new();
    let mut notes = Vec::new();
    // The values that are in `options` already, kept by themselves so that a list of tens of thousands is read in the time of its length and not of its square.
    let mut seen: std::collections::HashSet<&str> = std::collections::HashSet::new();
    for entry in entries {
        let (value, words, note) = match entry {
            Value::String(value) if !value.is_empty() => (value.as_str(), value.as_str(), ""),
            Value::Object(_) => match text(entry, "const").or_else(|| text(entry, "title")) {
                // Devin keeps the words about an option under its own key of `_meta` (`cognition.ai/description`), a real run of 3000.14.30821 on 2026-12-09.
                Some(value) => (
                    value,
                    text(entry, "title").unwrap_or(value),
                    text(entry, "description").or_else(|| entry.get("_meta").and_then(|meta| text(meta, "cognition.ai/description"))).unwrap_or_default(),
                ),
                None => continue,
            },
            _ => continue,
        };
        if !seen.insert(value) {
            continue;
        }
        options.push((value.to_string(), words.to_string()));
        notes.push(note.to_string());
    }
    (!options.is_empty()).then_some((options, notes))
}

/// A count that the agent set: of letters (`minLength`, `maxLength`) or of the ticks of a choice of several (`minItems`).
fn letters(schema: &Value, key: &str) -> Option<usize> {
    schema.get(key).and_then(Value::as_u64).and_then(|count| usize::try_from(count).ok())
}

/// A bound or a default that the agent gave a number (`minimum`, `maximum`, `default`).
fn number(schema: &Value, key: &str) -> Option<f64> {
    schema.get(key).and_then(Value::as_f64).filter(|number| number.is_finite())
}

/// The places, in the order of `options`, of the ones that the `default` of a choice of many ticks. `default` is a list of the values that are ticked
/// (the protocol's `MultiSelectPropertySchema`); a value that is none of the options is left out, a value said twice counts once, and a `default`
/// that is no list ticks nothing.
fn ticked(default: Option<&Value>, options: &[(String, String)]) -> Vec<usize> {
    let wanted = default.and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]);
    // The first place of each value, found by looking it up: a default of tens of thousands against as many options is no square.
    let mut first: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for (place, (have, _)) in options.iter().enumerate() {
        first.entry(have.as_str()).or_insert(place);
    }
    let mut places: Vec<usize> = wanted.iter().filter_map(Value::as_str).filter_map(|value| first.get(value).copied()).collect();
    places.sort_unstable();
    places.dedup();
    places
}

/// One field, read from the schema of a property; none when it is of a kind that cannot be asked as it was meant. The protocol has five kinds of
/// property (a line of text or a choice of one, a number, a whole number, a yes or a no, a choice of many) and says that a client must not draw
/// any other as one of them, so a `type` that is none of the five is not read, as is a choice that offers nothing to choose from (a list
/// that is empty or has no entry that can be read, an array with no values): a line of text in its place would send the agent a value of a
/// kind that it does not take.
fn field_of(key: &str, schema: &Value) -> Option<Field> {
    // What a field is called when it has no words of its own: the key, which can be blank too (`form_of` then asks by what the form says).
    let title = text(schema, "title").filter(|title| !title.trim().is_empty()).unwrap_or(key).to_string();
    let note = text(schema, "description").map(str::to_string);
    let mut notes = Vec::new();
    let line = || Kind::Text { default: text(schema, "default").map(str::to_string), fewest: letters(schema, "minLength"), most: letters(schema, "maxLength") };
    let kind = match text(schema, "type") {
        Some("boolean") => Kind::Yes { default: schema.get("default").and_then(Value::as_bool) },
        Some(named @ ("number" | "integer")) => {
            Kind::Number { whole: named == "integer", least: number(schema, "minimum"), most: number(schema, "maximum"), default: number(schema, "default") }
        }
        Some("array") => {
            let items = schema.get("items")?;
            let (options, found) = options_of(items, "anyOf").or_else(|| options_of(items, "oneOf")).or_else(|| options_of(items, "enum"))?;
            notes = found;
            let default = ticked(schema.get("default"), &options);
            // How many must be ticked at the least (`minItems`): none where the agent says none, says 0, or says what is no count.
            Kind::Many { options, default, fewest: letters(schema, "minItems").filter(|count| *count > 0) }
        }
        Some("string") | None => match options_of(schema, "oneOf").or_else(|| options_of(schema, "enum")) {
            Some((options, found)) => {
                notes = found;
                let default = text(schema, "default").and_then(|wanted| options.iter().position(|(value, _)| value == wanted));
                Kind::One { options, default }
            }
            // A list that was declared and offers nothing is not a line of text.
            None if ["oneOf", "enum"].iter().any(|list| schema.get(list).is_some_and(|declared| !declared.is_null())) => return None,
            None => line(),
        },
        Some(_) => return None,
    };
    let secret = matches!(kind, Kind::Text { .. }) && (flagged_secret(schema) || says_secret(&title) || note.as_deref().is_some_and(says_secret));
    Some(Field { key: key.to_string(), title, note, notes, kind, other: None, pictures: Vec::new(), spare: None, secret, optional: false })
}

/// Whether the agent's own schema of a field says that it is a secret: JSON Schema's `writeOnly`, the `password` format, or a flag of its own.
fn flagged_secret(schema: &Value) -> bool {
    let on = |key: &str| schema.get(key).and_then(Value::as_bool) == Some(true);
    on("writeOnly") || on("secret") || on("sensitive") || on("isSecret") || on("x-secret") || text(schema, "format").is_some_and(|format| format.eq_ignore_ascii_case("password"))
}

/// Whether the words of a question ask for a secret: a token, a password, a key of an account, a code to sign in with. Where it is not sure it
/// says yes, because a field that hides what is typed costs a person nothing, and one that shows a password shows it to whoever looks at the
/// screen. A word of the list is a secret wherever it stands; `key` only after a word that makes it one of an account (`api key`), and `code`
/// only beside a word of signing in (`login code`) or as the whole question (`Enter the code`), so that `Paste the code you want reviewed` is
/// an ordinary line.
pub fn says_secret(words: &str) -> bool {
    const ALONE: &[&str] = &["token", "tokens", "password", "passwords", "passphrase", "passcode", "secret", "secrets", "otp", "2fa", "mfa", "credential", "credentials"];
    const OF_AN_ACCOUNT: &[&str] = &["api", "secret", "private", "access", "ssh", "license", "licence"];
    // What a code is beside when somebody types it from somewhere else: where it comes from, and what it is for.
    const SIGNING_IN: &[&str] = &[
        "login", "signin", "sign", "verification", "verify", "auth", "authorization", "authentication", "authenticator", "one", "time", "device", "security", "sms",
        "confirmation", "digit", "digits", "sent", "shown", "received", "email", "phone", "pairing", "activation", "invite", "invitation", "approval",
    ];
    const FILLER: &[&str] = &["the", "your", "a", "enter", "type", "input", "give", "send", "please", "here"];
    let lower = words.to_lowercase();
    let list: Vec<&str> = lower.split(|ch: char| !ch.is_alphanumeric()).filter(|word| !word.is_empty()).collect();
    if list.iter().any(|word| ALONE.contains(word) || *word == "apikey") {
        return true;
    }
    if list.windows(2).any(|pair| pair[1] == "key" && OF_AN_ACCOUNT.contains(&pair[0])) {
        return true;
    }
    let has_code = list.iter().any(|word| matches!(*word, "code" | "codes"));
    has_code && (list.iter().any(|word| SIGNING_IN.contains(word)) || list.iter().all(|word| matches!(*word, "code" | "codes") || FILLER.contains(word)))
}

/// The suffixes under which agents add a free-text companion property beside a choice property:
/// omp uses `<key>__other`, Claude Code uses `<key>_custom`, and Codex uses `<key>_note`.
fn other_base<'a>(key: &'a str, properties: &Map<String, Value>) -> Option<&'a str> {
    for suffix in ["__other", "_custom", "_note"] {
        if let Some(base) = key.strip_suffix(suffix)
            && let Some(parent) = properties.get(base)
            && (parent.get("oneOf").is_some()
                || parent.get("enum").is_some()
                || parent.get("items").is_some_and(|items| {
                    items.get("anyOf").is_some() || items.get("oneOf").is_some() || items.get("enum").is_some()
                }))
        {
            return Some(base);
        }
    }
    None
}

/// Whether this last row of a choice is the one that Codex's adapter adds beside the note field for the answer that is none of the others (its
/// `isOther`): `Other` in what it said first, and `None of the above` in codex-acp 2.3.0, with its own sentence `Provide a different answer in the
/// note field` as the words that go with it (the real card of 2026-11-03 had it beside the Thread's own row for words, `fix185` t2, b741). The row is
/// known by its value `Other`, by its name `None of the above` (alone, or before a dash and more words, in any case), or by the sentence, wherever
/// the adapter puts it; a row that only begins with the same words (`None of the above files`) is the agent's own option. It is asked only of the
/// last row of a choice that has a note field beside it, so a question with no such field keeps every row it was given.
fn is_the_notes_row(value: &str, title: &str, description: &str) -> bool {
    const NONE: &str = "none of the above";
    const SENTENCE: &str = "provide a different answer in the note field";
    let plain = |words: &str| words.trim().trim_end_matches(['.', '!']).trim().to_lowercase();
    let none_of_them = |words: &str| {
        let plain = plain(words);
        plain == NONE || plain.strip_prefix(NONE).is_some_and(|rest| rest.trim_start().starts_with(['-', '\u{2014}', ':']))
    };
    value == "Other" || none_of_them(value) || none_of_them(title) || [value, title, description].iter().any(|words| plain(words).contains(SENTENCE))
}

/// The form that an `elicitation/create` asks for; none when it is not one that this can show
/// (it is not a form, or there is nothing in it to ask). A form of more than `MOST_FIELDS` fields is asked for the first of them. The program reads `form_cut`, which also says
/// how many fields it left out, so this one is for the tests that read a form and nothing else.
#[cfg(test)]
pub fn form_of(params: &Value) -> Option<Form> {
    form_cut(params).map(|(form, _)| form)
}

/// `form_of`, and how many fields were left out for being past `MOST_FIELDS` (b2831): the fields that are past it are not read at all, so a form that has a field
/// that cannot be asked, far down its list, is not refused for it.
pub fn form_cut(params: &Value) -> Option<(Form, usize)> {
    if text(params, "mode").is_some_and(|mode| mode != "form") {
        return None;
    }
    let properties = params.get("requestedSchema")?.get("properties")?.as_object()?;
    let mut keys: Vec<&String> = properties.keys().collect();
    keys.sort_by(|a, b| natural(a, b));
    // Which fields the form requires, where it says: the rest may be skipped. A form with no such list (or one that is no list of names) requires all of them.
    let required: Option<Vec<&str>> = params.get("requestedSchema").and_then(|schema| schema.get("required")).and_then(Value::as_array).map(|list| list.iter().filter_map(Value::as_str).collect());
    let mut fields: Vec<Field> = Vec::new();
    let mut left_out = 0;
    for key in &keys {
        // `q0__other` (omp), `question_0_custom` (Claude Code), and `q0_note` (Codex) are the line of text beside the choice.
        if other_base(key, properties).is_some() {
            continue;
        }
        // The fields past the bound are not read: they are left out, and counted.
        if fields.len() == MOST_FIELDS {
            left_out += 1;
            continue;
        }
        // A form with a field that cannot be asked as it was meant is not asked at all: the rest of it would send what the agent cannot use.
        let mut field = field_of(key, &properties[key.as_str()])?;
        field.optional = required.as_ref().is_some_and(|required| !required.contains(&key.as_str()));
        for suffix in ["__other", "_custom", "_note"] {
            let beside = format!("{key}{suffix}");
            if let Some(other) = properties.get(&beside)
                && matches!(field.kind, Kind::One { .. } | Kind::Many { .. })
            {
                if suffix == "_note"
                    && let Kind::One { options, default } = &mut field.kind
                    && let Some((value, title)) = options.last()
                    && is_the_notes_row(value, title, field.notes.last().map_or("", String::as_str))
                {
                    field.spare = Some(value.clone());
                    options.pop();
                    field.notes.pop();
                    if *default == Some(options.len()) {
                        *default = None;
                    }
                }
                let label = if suffix == "_note" {
                    "Other"
                } else {
                    text(other, "title").unwrap_or("Other")
                };
                field.other = Some((beside, label.to_string()));
                break;
            }
        }
        fields.push(field);
    }
    if fields.is_empty() {
        return None;
    }
    let message = text(params, "message").unwrap_or_default().to_string();
    // A field that has neither a title nor a key to be called by is asked by what the form says; a form that says nothing either leaves a
    // question with no words in it, which nobody can answer.
    for field in fields.iter_mut().filter(|field| field.title.trim().is_empty()) {
        if message.trim().is_empty() {
            return None;
        }
        field.title = message.trim().to_string();
    }
    // A form of one field that has no words of its own for it is asked by what the form says (`asking`): the secret is in those words.
    if let [only] = fields.as_mut_slice()
        && only.title == only.key
        && matches!(only.kind, Kind::Text { .. })
        && says_secret(&message)
    {
        only.secret = true;
    }
    Some((Form { message, fields, pictures: Vec::new(), later: false, secret_to: None, asked_as: None }, left_out))
}

impl Field {
    /// Why a line that was written does not do for this field, in the words of an error (none where it does): it has more or fewer letters than
    /// the agent said it may, or a number outside the bounds that the agent said. What a line is for the agent to check (`pattern`, `format`) is
    /// not looked at.
    pub fn refused(&self, line: &str) -> Option<String> {
        match &self.kind {
            Kind::Text { fewest, most, .. } => {
                let have = line.chars().count();
                match (fewest, most) {
                    (_, Some(most)) if have > *most => Some(format!("the agent takes at most {most} letters here, and this is {have}")),
                    (Some(fewest), _) if have < *fewest => Some(format!("the agent takes at least {fewest} letters here, and this is {have}")),
                    _ => None,
                }
            }
            Kind::Number { whole, least, most, .. } => {
                let given = number_of(line, *whole)?.as_f64()?;
                let said = |bound: &f64| number_words(*bound);
                match (least, most) {
                    (Some(least), Some(most)) if given < *least || given > *most => Some(format!("the agent takes a number from {} to {} here", said(least), said(most))),
                    (Some(least), None) if given < *least => Some(format!("the agent takes a number of {} or more here", said(least))),
                    (None, Some(most)) if given > *most => Some(format!("the agent takes a number of {} or less here", said(most))),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

/// A bound or a default as it is written: `3` and not `3.0` where it is whole.
pub fn number_words(number: f64) -> String {
    if number.fract() == 0.0 && number.abs() < 1e15 { format!("{}", number as i64) } else { format!("{number}") }
}

impl Form {
    /// Extracts pictures from the form's message and each field's title and description using `extract`,
    /// leaving option labels untouched.
    pub fn take_pictures(&mut self, mut extract: impl FnMut(&str) -> (String, Vec<crate::chat::AskPicture>)) {
        let (message, form_pics) = extract(&self.message);
        self.message = message;
        self.pictures = form_pics;
        for field in &mut self.fields {
            let mut pictures = Vec::new();
            let (title, title_pics) = extract(&field.title);
            field.title = if title.is_empty() { field.key.clone() } else { title };
            pictures.extend(title_pics);
            if let Some(note) = field.note.take() {
                let (cleaned, note_pics) = extract(&note);
                if !cleaned.is_empty() {
                    field.note = Some(cleaned);
                }
                for pic in note_pics {
                    if pictures.len() < 4 {
                        pictures.push(pic);
                    }
                }
            }
            field.pictures = pictures;
        }
    }
}

/// What a form says it is asking, as a title: the message when there is one, or what its field is called.
pub fn title_of(form: &Form) -> String {
    if !form.message.trim().is_empty() {
        form.message.trim().to_string()
    } else {
        form.fields[0].title.clone()
    }
}

/// Whether the form is the one that Claude Code makes of a lone question: the question is the MESSAGE of the form, and its one field carries
/// the header (a word or two over the question) as its title, with the line for the person's own words (`<key>_custom`) beside it and nothing
/// else to say. Read as any other form is read, the title of the field is the question, and the question that the agent asked is on the card
/// nowhere at all.
fn asks_in_message(form: &Form, at: usize) -> bool {
    let field = &form.fields[at];
    form.fields.len() == 1
        && field.note.is_none()
        && !field.title.trim().is_empty()
        && field.title != field.key
        && form.message.trim() != field.title.trim()
        && !form.message.trim().is_empty()
        && field.other.as_ref().is_some_and(|(key, _)| key.ends_with("_custom"))
}

/// The quiet title over the question of a field: what the field says of itself, and for the lone question of Claude Code the header that its
/// field carries as its title.
pub fn heading(form: &Form, at: usize) -> Option<String> {
    if asks_in_message(form, at) {
        return Some(form.fields[at].title.clone());
    }
    form.fields[at].note.clone()
}

/// The question that is put for a field: what the field asks.
pub fn asking(form: &Form, at: usize) -> String {
    let field = &form.fields[at];
    if asks_in_message(form, at) {
        return form.message.trim().to_string();
    }
    // A field that has no words of its own (a form of one whose title is its key, or a title that the pictures took everything out of) is asked by
    // what the form says.
    if !form.message.trim().is_empty() && (field.title.trim().is_empty() || (form.fields.len() == 1 && field.title == field.key)) {
        form.message.trim().to_string()
    } else {
        field.title.clone()
    }
}

/// The answer that sends what was filled in.
pub fn accepted(content: Map<String, Value>) -> Value {
    json!({"action": "accept", "content": content})
}

/// The answer of a user who did not fill it in.
pub fn cancelled() -> Value {
    json!({"action": "cancel"})
}

/// The answer of a client that cannot show the form.
pub fn declined() -> Value {
    json!({"action": "decline"})
}

/// The most fields of one form that are asked. A form that an agent builds from a list it read (the files of a folder, the columns of a table) has a field for each
/// row, and each of them is a card to answer: fifty is more than anybody answers in one go, and the rest are left out (`form_cut` says how many).
pub const MOST_FIELDS: usize = 50;

/// The most that an address may be long. It is shown whole to the person who is asked whether it may be opened, so one that would
/// not fit in front of them is not one to open.
pub const MOST_URL: usize = 2048;

/// The most of the words that go with a link that are shown.
pub const MOST_MESSAGE: usize = 300;

/// What an `elicitation/create` of `mode: "url"` asks: to have this address opened, for this reason.
#[derive(Debug, Clone, PartialEq)]
pub struct Link {
    /// The address, as the agent sent it, and as it is opened.
    pub url: String,
    /// Where it leads, as a person reads it: the host and the port, if there is one.
    pub domain: String,
    /// Why the agent wants it opened, in one line (empty when it said nothing).
    pub message: String,
}

/// The words on the row that opens a link, and on the one that does not.
pub const OPEN: &str = "Open link";
pub const CANCEL: &str = "Cancel";

/// The answer of a person who agreed to open a link: they go to it themselves, so no content comes back.
pub fn agreed() -> Value {
    json!({"action": "accept"})
}

/// The link that an `elicitation/create` of `mode: "url"` asks to have opened, when its address may be shown whole and opened: a plain
/// `http` or `https` one (see `domain_of`). The agent's words are made one line that can be read.
pub fn link_of(params: &Value) -> Option<Link> {
    if text(params, "mode") != Some("url") {
        return None;
    }
    let url = text(params, "url")?;
    let domain = domain_of(url)?;
    let said = crate::wire::without_turning(text(params, "message").unwrap_or_default()).split_whitespace().collect::<Vec<_>>().join(" ");
    let mut message: String = said.chars().filter(|ch| !ch.is_control()).collect();
    if message.chars().count() > MOST_MESSAGE {
        message = crate::graphemes::head(&message, MOST_MESSAGE - 1).to_string();
        message.push('\u{2026}');
    }
    Some(Link { url: url.to_string(), domain, message })
}

/// Where a plain web address leads, as a person reads it: the host, and the port when there is one. It is none for an address that is
/// not worth opening on an agent's word: not `http` or `https`; too long to be shown whole; not all printable ASCII (a blank, a control
/// character, a letter that only looks like another); a backslash, which a browser reads as a slash; no host, or one that is not a name
/// or a number; a name before the host (`https://good.example@evil.example` leads to the second and reads as the first).
fn domain_of(url: &str) -> Option<String> {
    if url.len() > MOST_URL || !url.bytes().all(|byte| byte.is_ascii_graphic()) || url.contains('\\') {
        return None;
    }
    let (scheme, rest) = url.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    let authority = &rest[..rest.find(['/', '?', '#']).unwrap_or(rest.len())];
    if authority.contains('@') {
        return None;
    }
    let (host, port) = match authority.strip_prefix('[') {
        Some(inner) => {
            let (inside, _) = inner.split_once(']')?;
            if inside.is_empty() || !inside.bytes().all(|byte| byte.is_ascii_hexdigit() || byte == b':' || byte == b'.') {
                return None;
            }
            authority.split_at(inside.len() + 2)
        }
        None => {
            let host = authority.split_at(authority.find(':').unwrap_or(authority.len()));
            if host.0.is_empty()
                || host.0.starts_with(['.', '-'])
                || !host.0.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'.')
            {
                return None;
            }
            host
        }
    };
    let digits = if port.is_empty() { "" } else { port.strip_prefix(':')? };
    if digits.len() > 5 || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    Some(if digits.is_empty() { host.to_string() } else { format!("{host}:{digits}") })
}

/// A number, as the line that was written says it, if it is one of the kind that was asked.
pub fn number_of(text: &str, whole: bool) -> Option<Value> {
    let text = text.trim();
    if whole {
        text.parse::<i64>().ok().map(Value::from)
    } else {
        text.parse::<f64>().ok().filter(|number| number.is_finite()).and_then(serde_json::Number::from_f64).map(Value::Number)
    }
}

/// What the agent asked for an answer to `yes` or `no`: the words.
pub const YES: &str = "Yes";
pub const NO: &str = "No";

#[cfg(test)]
mod devin_notes_tests;
#[cfg(test)]
mod hostile_tests;
#[cfg(test)]
mod kinds_tests;
#[cfg(test)]
mod min_items_tests;
#[cfg(test)]
mod secret_tests;
#[cfg(test)]
mod tests {
    use super::*;

    /// What omp sends for a question with answers to choose from, and one that may have more than one answer.
    fn ask_dialog() -> Value {
        json!({
            "mode": "form",
            "sessionId": "s1",
            "message": "Answer 2 questions",
            "requestedSchema": {
                "type": "object",
                "properties": {
                    "q0": {
                        "type": "string",
                        "title": "What to work on?",
                        "description": "mp-skills",
                        "oneOf": [
                            {"const": "Clean", "title": "Clean", "description": "Check what is in progress"},
                            {"const": "Review", "title": "Review"}
                        ],
                        "default": "Review"
                    },
                    "q0__other": {"type": "string", "title": "Other (type your own)"},
                    "q1": {
                        "type": "array",
                        "title": "Which parts?",
                        "items": {"anyOf": [{"const": "docs", "title": "Docs"}, {"const": "tests", "title": "Tests"}]}
                    },
                    "q1__other": {"type": "string", "title": "Other (type your own)"},
                    "q10": {"type": "boolean", "title": "Sure?"},
                    "q2": {"type": "integer", "title": "How many?"}
                }
            }
        })
    }

    #[test]
    fn a_form_is_read_from_what_omp_sends_for_its_questions() {
        let form = form_of(&ask_dialog()).expect("a form");
        let keys: Vec<&str> = form.fields.iter().map(|field| field.key.as_str()).collect();
        // In the order of the questions, and q10 after q2; the lines beside are not fields of their own.
        assert_eq!(keys, ["q0", "q1", "q2", "q10"]);
        let first = &form.fields[0];
        assert_eq!(first.title, "What to work on?");
        assert_eq!(first.note.as_deref(), Some("mp-skills"));
        assert_eq!(first.other, Some(("q0__other".to_string(), "Other (type your own)".to_string())));
        assert_eq!(first.notes, ["Check what is in progress", ""]);
        match &first.kind {
            Kind::One { options, default } => {
                assert_eq!(options[0], ("Clean".to_string(), "Clean".to_string()));
                assert_eq!(*default, Some(1));
            }
            other => panic!("not a choice: {other:?}"),
        }
        // A choice of many now carries the boxes that the agent ticked beforehand; omp's own question has no `default`, so none is ticked.
        assert!(matches!(&form.fields[1].kind, Kind::Many { options, default, .. } if options.len() == 2 && default.is_empty()));
        assert!(form.fields[1].other.is_some());
        // No bound and no default were said for it, so none is read (the same facts as before the bounds were read).
        assert_eq!(form.fields[2].kind, Kind::Number { whole: true, least: None, most: None, default: None });
        assert_eq!(form.fields[3].kind, Kind::Yes { default: None });
        assert_eq!(title_of(&form), "Answer 2 questions");
        assert_eq!(asking(&form, 1), "Which parts?");
    }

    #[test]
    fn what_omp_sends_for_a_select_a_confirmation_and_a_line_is_a_form_of_one_field() {
        let select = form_of(&json!({"mode": "form", "message": "Pick one", "requestedSchema": {"type": "object", "properties": {"value": {"type": "string", "enum": ["a", "b"]}}, "required": ["value"]}})).unwrap();
        assert!(matches!(&select.fields[0].kind, Kind::One { options, default: None } if options[1] == ("b".to_string(), "b".to_string())));
        // The field has no words of its own, so what is asked is what the form says.
        assert_eq!(asking(&select, 0), "Pick one");

        let confirm = form_of(&json!({"mode": "form", "message": "Delete it?", "requestedSchema": {"properties": {"value": {"type": "boolean"}}}})).unwrap();
        assert_eq!(confirm.fields[0].kind, Kind::Yes { default: None });

        let line = form_of(&json!({"mode": "form", "message": "Name?", "requestedSchema": {"properties": {"value": {"type": "string", "description": "a name", "default": "x"}}}})).unwrap();
        assert_eq!(line.fields[0].kind, Kind::Text { default: Some("x".to_string()), fewest: None, most: None });
        assert_eq!(line.fields[0].note.as_deref(), Some("a name"));
    }

    #[test]
    fn what_is_no_form_is_none() {
        assert!(form_of(&json!({"mode": "url", "message": "Sign in", "url": "https://x"})).is_none());
        assert!(form_of(&json!({"mode": "form", "message": "x", "requestedSchema": {"properties": {}}})).is_none());
        assert!(form_of(&json!({"mode": "form", "message": "x"})).is_none());
    }

    fn asked_to_open(url: &str) -> Option<Link> {
        link_of(&json!({"mode": "url", "sessionId": "s1", "elicitationId": "e1", "message": "Sign in to GitHub", "url": url}))
    }

    #[test]
    fn a_link_is_an_address_that_may_be_shown_whole_and_opened() {
        let link = asked_to_open("https://github.com/login/oauth/authorize?client_id=x&state=y#top").expect("a link");
        assert_eq!(link.url, "https://github.com/login/oauth/authorize?client_id=x&state=y#top");
        assert_eq!((link.domain.as_str(), link.message.as_str()), ("github.com", "Sign in to GitHub"));
        // The port is part of where it leads, and so is how a host that is an address is written.
        assert_eq!(asked_to_open("http://localhost:8080/cb").unwrap().domain, "localhost:8080");
        assert_eq!(asked_to_open("HTTPS://Example.COM").unwrap().domain, "Example.COM");
        assert_eq!(asked_to_open("https://[::1]:3000/x").unwrap().domain, "[::1]:3000");
        assert_eq!(asked_to_open("http://127.0.0.1").unwrap().domain, "127.0.0.1");
        assert_eq!(asked_to_open("https://example.com?q=1").unwrap().domain, "example.com");
    }

    #[test]
    fn what_is_not_a_plain_web_address_is_no_link() {
        let not = [
            // Not the web.
            "file:///etc/passwd", "javascript:alert(1)", "ftp://x.org/a", "data:text/html,hi", "//example.com", "example.com", "",
            // No host, or one that is not one.
            "https://", "https:///path", "https://-bad.com", "https://.bad.com", "https://exa_mple.com", "https://%65vil.com",
            "https://[::1", "https://[]/", "https://[zz]/",
            // A name before the host reads as the place it leads to.
            "https://good.com@evil.example/", "https://good.com:pw@evil.example/", "https://example.com\\@evil.example/",
            // What cannot be read as it is: blanks, controls, what is not ASCII (a look-alike of a letter).
            "https://exa mple.com", "https://example.com/\u{7}", "https://example.com/\n", "https://exämple.com", "https://example.com/é",
            // A port that is no port.
            "https://example.com:99999999", "https://example.com:port/",
        ];
        for url in not {
            assert!(asked_to_open(url).is_none(), "{url:?}");
        }
        assert!(asked_to_open(&format!("https://example.com/{}", "a".repeat(MOST_URL))).is_none());
        assert!(asked_to_open(&format!("https://example.com/{}", "a".repeat(MOST_URL - 21))).is_some());
        // A form is no link, and a link that says nothing of what it is is no form.
        assert!(link_of(&json!({"mode": "form", "message": "x", "url": "https://example.com"})).is_none());
        assert!(link_of(&json!({"message": "x", "url": "https://example.com"})).is_none());
        assert!(link_of(&json!({"mode": "url", "message": "x"})).is_none());
    }

    #[test]
    fn what_is_said_with_a_link_is_one_line_that_can_be_read() {
        let said = |message: Value| link_of(&json!({"mode": "url", "url": "https://example.com", "message": message})).unwrap().message;
        assert_eq!(said(json!("  Sign in\n\nto   the\tthing\u{7} ")), "Sign in to the thing");
        let long = said(json!("word ".repeat(200)));
        assert_eq!(long.chars().count(), MOST_MESSAGE);
        assert!(long.ends_with('\u{2026}'));
        assert_eq!(said(json!(null)), "");
        assert_eq!(link_of(&json!({"mode": "url", "url": "https://example.com"})).unwrap().message, "");
    }

    #[test]
    fn names_are_ordered_as_a_person_orders_them() {
        let mut names = vec!["q10", "q2", "q1", "q1__other", "a", "q02"];
        names.sort_by(|a, b| natural(a, b));
        assert_eq!(names, ["a", "q1", "q1__other", "q2", "q02", "q10"]);
    }

    #[test]
    fn numbers_are_what_was_asked_for_or_none() {
        assert_eq!(number_of(" 12 ", true), Some(json!(12)));
        assert_eq!(number_of("1.5", true), None);
        assert_eq!(number_of("1.5", false), Some(json!(1.5)));
        assert_eq!(number_of("abc", false), None);
        assert_eq!(number_of("NaN", false), None);
    }

    #[test]
    fn claude_code_custom_and_codex_note_companion_fields_pair_as_other_on_the_choice() {
        let claude = form_of(&json!({
            "mode": "form",
            "message": "Which database?",
            "requestedSchema": {
                "type": "object",
                "properties": {
                    "question_0": {
                        "type": "string",
                        "title": "Which database?",
                        "description": "Storage",
                        "oneOf": [
                            {"const": "SQLite", "title": "SQLite", "description": "Embedded"},
                            {"const": "Postgres", "title": "Postgres", "description": "Server"}
                        ]
                    },
                    "question_0_custom": {
                        "type": "string",
                        "title": "Other",
                        "description": "Provide a custom answer (leave empty to use your selection above)"
                    }
                },
                "required": ["question_0"]
            }
        }))
        .expect("claude form");
        assert_eq!(claude.fields.len(), 1);
        assert_eq!(claude.fields[0].key, "question_0");
        assert_eq!(claude.fields[0].other, Some(("question_0_custom".to_string(), "Other".to_string())));

        let codex = form_of(&json!({
            "mode": "form",
            "message": "Codex needs your input to continue.",
            "requestedSchema": {
                "type": "object",
                "properties": {
                    "q_env": {
                        "type": "string",
                        "title": "Which environment?",
                        "description": "Deploy",
                        "oneOf": [
                            {"const": "Staging", "title": "Staging", "description": "Pre-prod"},
                            {"const": "Prod", "title": "Prod", "description": "Live"},
                            {"const": "Other", "title": "Other", "description": "Provide a different answer in the note field."}
                        ]
                    },
                    "q_env_note": {
                        "type": "string",
                        "title": "Additional answer or note",
                        "_meta": {"codex": {"questionId": "q_env", "role": "user_note"}}
                    }
                },
                "required": ["q_env"]
            }
        }))
        .expect("codex form");
        assert_eq!(codex.fields.len(), 1);
        assert_eq!(codex.fields[0].key, "q_env");
        assert_eq!(codex.fields[0].other, Some(("q_env_note".to_string(), "Other".to_string())));
        match &codex.fields[0].kind {
            Kind::One { options, .. } => assert_eq!(options.len(), 2, "duplicate Other option popped: {options:?}"),
            other => panic!("unexpected kind: {other:?}"),
        }
    }

    /// What codex-acp 2.3.0 asks for a question that allows an answer of its own (`fix185` t2, b741): the last row is `None of the above`, not `Other`.
    fn codex_form(last_row: Value, with_note_field: bool) -> Form {
        let mut properties = json!({
            "q_env": {
                "type": "string",
                "title": "Which environment?",
                "oneOf": [
                    {"const": "Staging", "title": "Staging", "description": "Pre-prod"},
                    {"const": "Prod", "title": "Prod", "description": "Live"},
                    last_row,
                ]
            }
        });
        if with_note_field {
            properties["q_env_note"] = json!({"type": "string", "title": "Additional answer or note", "_meta": {"codex": {"questionId": "q_env", "role": "user_note"}}});
        }
        form_of(&json!({"mode": "form", "message": "Codex needs your input to continue.", "requestedSchema": {"type": "object", "properties": properties}})).expect("a form")
    }

    fn rows_of(form: &Form) -> Vec<String> {
        match &form.fields[0].kind {
            Kind::One { options, .. } => options.iter().map(|(value, _)| value.clone()).collect(),
            other => panic!("unexpected kind: {other:?}"),
        }
    }

    #[test]
    fn the_row_for_an_answer_of_its_own_that_codex_2_3_0_words_none_of_the_above_is_popped_like_other() {
        let none = json!({"const": "None of the above", "title": "None of the above", "description": "Provide a different answer in the note field."});
        let form = codex_form(none, true);
        assert_eq!(rows_of(&form), ["Staging", "Prod"], "the free row beside the choice stands for it");
        assert_eq!(form.fields[0].notes, ["Pre-prod", "Live"], "its words go with it");
        assert_eq!(form.fields[0].other, Some(("q_env_note".to_string(), "Other".to_string())));
        assert_eq!(form.fields[0].spare.as_deref(), Some("None of the above"), "what goes back for the choice when words are typed in its place");
        // What the adapter worded `Other` before is popped as it was, and goes back as it did.
        let other = codex_form(json!({"const": "Other", "title": "Other", "description": "Provide a different answer in the note field."}), true);
        assert_eq!(rows_of(&other), ["Staging", "Prod"]);
        assert_eq!(other.fields[0].spare.as_deref(), Some("Other"));
    }

    #[test]
    fn the_spare_row_is_known_by_its_name_or_by_the_adapters_sentence_and_by_nothing_that_only_looks_like_it() {
        for (row, popped) in [
            (json!({"const": "None of the above", "title": "None of the above"}), true),
            (json!({"const": "none of the above", "title": "None Of The Above."}), true),
            (json!({"const": "None of the above", "title": "None of the above - Provide a different answer in the note field"}), true),
            (json!({"const": "x", "title": "None of the above \u{2014} write it in the note"}), true),
            (json!({"const": "Something else", "title": "Something else", "description": "Provide a different answer in the note field."}), true),
            (json!({"const": "none", "title": "None of the above files", "description": "Leave every file as it is"}), false),
            (json!({"const": "other", "title": "Others", "description": "The other files"}), false),
            (json!({"const": "Neither", "title": "Neither of them"}), false),
        ] {
            let form = codex_form(row.clone(), true);
            assert_eq!(rows_of(&form).len(), if popped { 2 } else { 3 }, "{row}");
            assert_eq!(form.fields[0].spare.is_some(), popped, "{row}");
        }
    }

    #[test]
    fn no_row_is_popped_where_there_is_no_note_field_beside_the_choice() {
        let none = json!({"const": "None of the above", "title": "None of the above", "description": "Provide a different answer in the note field."});
        let form = codex_form(none, false);
        assert_eq!(rows_of(&form), ["Staging", "Prod", "None of the above"], "it is the agent's own option, and nothing says what words are for");
        assert_eq!(form.fields[0].other, None);
        assert_eq!(form.fields[0].spare, None);
    }

    #[test]
    fn the_answers_are_what_the_protocol_says() {
        let mut content = Map::new();
        content.insert("value".to_string(), json!("a"));
        assert_eq!(accepted(content), json!({"action": "accept", "content": {"value": "a"}}));
        assert_eq!(cancelled(), json!({"action": "cancel"}));
        assert_eq!(declined(), json!({"action": "decline"}));
        assert_eq!(worded("A", "does a"), "A \u{2014} does a");
        assert_eq!(worded("A", ""), "A");
    }

    #[test]
    fn form_of_in_extracts_pictures_from_message_title_and_description_without_touching_options() {
        let opt_label = "Option A ![ignore](/tmp/one.png)".to_string();
        let mut form = form_of(&json!({
            "mode": "form",
            "message": "Pick layout\n\n![Header](/tmp/one.png)",
            "requestedSchema": {
                "type": "object",
                "properties": {
                    "q0": {
                        "type": "string",
                        "title": "Which layout?",
                        "description": "Compare carefully\n\n![Detail](/tmp/two.png)",
                        "oneOf": [
                            {"const": "a", "title": opt_label},
                            {"const": "b", "title": "Option B"}
                        ]
                    }
                }
            }
        }))
        .expect("form");
        form.take_pictures(|text| match text.split_once("\n\n![") {
            Some((before, rest)) => {
                let (alt, path) = rest.strip_suffix(')').unwrap().split_once("](").unwrap();
                (
                    before.to_string(),
                    vec![crate::chat::AskPicture { alt: alt.to_string(), uri: crate::acp::file_uri(std::path::Path::new(path)), data_uri: None }],
                )
            }
            None => (text.to_string(), Vec::new()),
        });

        assert_eq!(form.message, "Pick layout");
        assert_eq!(form.pictures.len(), 1);
        assert_eq!(form.pictures[0].alt, "Header");
        assert_eq!(form.fields[0].note.as_deref(), Some("Compare carefully"));
        assert_eq!(form.fields[0].pictures.len(), 1);
        assert_eq!(form.fields[0].pictures[0].alt, "Detail");
        match &form.fields[0].kind {
            Kind::One { options, .. } => assert_eq!(options[0].1, opt_label, "option labels must not be modified"),
            other => panic!("unexpected kind: {other:?}"),
        }
    }
}
