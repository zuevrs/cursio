//! What a window is told of an ask is cut to what it can take (the audit `night_ask_cards_all_agents`).
//!
//! A window takes an event of at most `osc::REPORT_LIMIT` bytes and drops a longer one whole, telling nobody: the card never came, and the agent
//! waited for an answer to it for good. An agent may offer as many choices, and ask a question as long, as a message can hold (a list of three
//! thousand rows with a line under each is more than a window takes; so is a question of a hundred thousand letters). The card, for its part, holds
//! no more than `chat::MOST_OFFERS` rows. So what is told is the first part of the ask that fits, a row never cut in the middle of a letter, and what
//! was left out is said in a row of the Thread (`said`), once, where the card is first drawn. The answer of a row that is told is the answer of the
//! row of the same place in what the agent offered, whatever was left after it, as the pending ask holds all of them. The two lists that an agent says whole,
//! each time (`Event::Settings` and `Event::Commands`), are told in the part of them that a window takes in the same way (`fit_list`).

use super::*;

/// The most bytes of the question that are told: what the card clamps its question to (`ask_card::MOST_QUESTION` letters), as bytes.
const MOST_QUESTION_BYTES: usize = 20_000;
/// The least that is told of a question, however long its rows are: a few paragraphs.
const LEAST_QUESTION_BYTES: usize = 1_000;
/// The most bytes of the words of one row, of what is said under it, and of the heading over the question: a row is a line or two, not a page.
const MOST_WORDS_BYTES: usize = 2_000;

/// How many bytes an event is as the JSON that a window is told.
fn size(event: &chat::Event) -> usize {
    serde_json::to_string(event).map_or(usize::MAX, |json| json.len())
}

/// The words, or the start of them that has `most` bytes, ending in an ellipsis where it was cut (it is the card's own sign of a cut line).
fn cut_words(words: &mut String, most: usize) {
    if words.len() > most {
        let kept = crate::graphemes::head_bytes(words, most.saturating_sub('\u{2026}'.len_utf8())).len();
        words.truncate(kept);
        words.push('\u{2026}');
    }
}

/// The ask as a window is told of it: the rows and the words cut to what it takes. An event that is no ask is told as it is.
pub(super) fn fit(mut event: chat::Event) -> chat::Event {
    let mut rows = chat::MOST_OFFERS;
    let mut question = MOST_QUESTION_BYTES;
    loop {
        if let chat::Event::Ask { title, offers, shape, .. } = &mut event {
            cut_words(title, question);
            if offers.len() > rows {
                offers.truncate(rows);
            }
            for words in offers.iter_mut().chain(shape.notes.iter_mut()) {
                cut_words(words, MOST_WORDS_BYTES);
            }
            shape.notes.truncate(rows);
            shape.ways.truncate(rows);
            shape.picked.retain(|at| *at < rows);
            shape.pick = shape.pick.filter(|at| *at < rows);
            for words in shape.head.iter_mut().chain(shape.typed.iter_mut()).chain(shape.free.iter_mut()) {
                cut_words(words, MOST_WORDS_BYTES);
            }
        } else {
            return event;
        }
        if size(&event) <= MOST_JSON {
            return event;
        }
        // Still more than a window takes: the rows go first, by halves, as they are what the bytes are; then the question; then what a picture of
        // the ask carries inline, which is no part of what was said.
        if rows > 1 {
            rows = rows.div_ceil(2);
        } else if question > LEAST_QUESTION_BYTES {
            question = (question / 2).max(LEAST_QUESTION_BYTES);
        } else if let chat::Event::Ask { shape, .. } = &mut event
            && shape.pictures.iter().any(|picture| picture.data_uri.is_some())
        {
            shape.pictures.iter_mut().for_each(|picture| picture.data_uri = None);
        } else {
            return event;
        }
    }
}

/// How many values a setting has, at the most, or how many commands there are: the length of the longest list that the event tells.
fn longest(event: &chat::Event) -> usize {
    match event {
        chat::Event::Settings { items } => items.iter().map(|setting| setting.choices.len()).max().unwrap_or(0),
        chat::Event::Commands { items } => items.len(),
        _ => 0,
    }
}

/// The lists of the event with no more than `most` values to a setting, or `most` commands: the first that the agent listed, and the value that the
/// session holds, which takes the place of the last of a setting's values where it was listed later (`fewer_choices`).
fn cut_lists(event: &chat::Event, most: usize) -> chat::Event {
    match event {
        chat::Event::Settings { items } => chat::Event::Settings {
            items: items.iter().map(|setting| chat::Setting { choices: fewer_choices(setting.choices.clone(), &setting.current, most), ..setting.clone() }).collect(),
        },
        chat::Event::Commands { items } => chat::Event::Commands { items: items.iter().take(most).cloned().collect() },
        other => other.clone(),
    }
}

/// The settings and the commands of the agent as a window is told of them. Each is said whole, each time, and a window takes an event of at most
/// `osc::REPORT_LIMIT` bytes and drops a longer one whole, telling nobody: an agent that lists every model of a few providers (three hundred names with a
/// line under each are more than that) had no choice of a model drawn, and no choice of a mode or of an effort beside it. So what is told is the most
/// values to a setting (or commands) that fit in `MOST_JSON`, the first that the agent listed, and the value that is held is among them. What is not a
/// list of these is told as it is, and so is a list that fits. The engine keeps all that the agent said: a value that is not told is one that the
/// window cannot pick, and the one that the session holds is still the agent's.
pub(super) fn fit_list(event: chat::Event) -> chat::Event {
    if !matches!(event, chat::Event::Settings { .. } | chat::Event::Commands { .. }) {
        return event;
    }
    let whole = size(&event);
    if whole <= MOST_JSON {
        return event;
    }
    // What a list weighs is about what it has of values, so the first try is the share of them that fits, and what is still too much is taken by an eighth.
    let mut most = (longest(&event) * MOST_JSON / whole).max(1);
    loop {
        let cut = cut_lists(&event, most);
        if most == 1 || size(&cut) <= MOST_JSON {
            return cut;
        }
        most -= most.div_ceil(8);
    }
}

/// How many models an event of settings lists: the values of its model setting, as the engine read them (none for an event that is no list of settings, or for an agent that has no model
/// setting).
pub(super) fn models_in(event: &chat::Event) -> Option<usize> {
    let chat::Event::Settings { items } = event else {
        return None;
    };
    items.iter().find(|setting| setting.category == "model" || setting.id == "model").map(|setting| setting.choices.len())
}

/// What a window is told of the cut of the models once the settings were told in the part that it takes (`fit_list`): how many models the agent listed (`listed`, counted before the cut) and
/// how many the window has, where they are fewer; and once more, with the two the same, where the list was cut before (`was_cut`) and is not now, so that the window stops saying it.
/// Nothing for what is no list of settings.
pub(super) fn models_cut(listed: Option<usize>, told: &chat::Event, was_cut: bool) -> Option<chat::Event> {
    if !matches!(told, chat::Event::Settings { .. }) {
        return None;
    }
    let (offered, held) = (listed.unwrap_or(0), models_in(told).unwrap_or(0));
    (offered > held || was_cut).then_some(chat::Event::ModelsCut { offered, held })
}

/// What the Thread says where the card was told in part: how many choices the agent offered and how many the card has, and how long its question
/// was. `whole` is what the pending ask holds, as the number of its offers and the letters of its question; `told` is what the window was told.
pub(super) fn said(whole: (usize, usize), told: &chat::Event) -> Option<String> {
    let chat::Event::Ask { title, offers, .. } = told else {
        return None;
    };
    let mut said = Vec::new();
    if offers.len() < whole.0 {
        said.push(format!("The agent offered {} choices; the card has the first {}", crate::diff::thousands_en(whole.0), crate::diff::thousands_en(offers.len())));
    }
    let letters = title.chars().count();
    if letters < whole.1 {
        said.push(format!("The question is {} letters long; the card has the first {}", crate::diff::thousands_en(whole.1), crate::diff::thousands_en(letters.saturating_sub(1))));
    }
    (!said.is_empty()).then(|| said.join(". "))
}
