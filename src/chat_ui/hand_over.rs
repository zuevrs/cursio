//! An assistant that the person names with `@` in the field of a Thread (`Offer::Assistant`). Choosing it changes nothing in the field and sends nothing: the Thread tells the window what it holds
//! (the words that were written, the text that is selected in the Thread, the files that are attached) and which assistant was chosen, and the window shows that on a card, with who gets it and
//! where it works, before anything is handed over (`Workspace::show_handover`). What the Thread tells is a copy: the card is made again from what the window knows of the assistant, and what goes
//! is what the card lists and nothing of the Thread besides it.
//!
//! Group recipients share the same reviewed context. Only an explicit menu choice can resolve an ambiguous name.

use super::*;

/// How the Thread asks the window which assistants a message can be handed to from here, for the word that is typed after the `@`: none where nothing gave it, which offers none.
pub type Source = std::rc::Rc<dyn Fn(&str, &App) -> Vec<chat_offer::AssistantRow>>;

/// What the Thread tells the window when an assistant is chosen: the parts of the message as they stand now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Handing {
    /// The assistant that was chosen, by its id.
    pub assistant: String,
    /// What was written, without the word that named the assistant and the space after it.
    pub words: String,
    /// What is selected in the Thread, exactly as it stands there; empty where nothing is.
    pub selection: String,
    /// The paths of the files that are attached.
    pub files: Vec<String>,
    /// The word that named the assistant, where it stood in the field and what the field said as a whole then: it is taken out of the field when the hand-over is done, and only where the
    /// field still says what it said (`ChatView::hand_over_done`).
    pub typed: String,
    pub at: usize,
    /// Other spellings resolved to this same recipient when the review opened.
    pub repeats: Vec<std::ops::Range<usize>>,
    pub draft: String,
}

/// A word of the field that names something with `@` in full.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Naming {
    /// Where the word begins, in bytes.
    pub at: usize,
    /// The word as it is written, with its `@`.
    pub word: String,
    /// The name that it says.
    pub name: String,
}

/// The words of `draft` that name something with `@` in full: `@name` that begins a word and ends at a space or the end of the field, or `@"name with spaces"` in the same place. What is inside a word
/// (`me@home`) is no such word, and a mark that goes on after a name (`@kit,`) is part of the name that it says, which no assistant has.
fn candidates(draft: &str) -> Vec<Naming> {
    let mut found = Vec::new();
    let mut from = 0;
    while let Some(next) = draft[from..].find(['@', '`', '"', '“', '«']) {
        let begin = from + next;
        let mark = draft[begin..].chars().next().unwrap();
        from = begin + mark.len_utf8();
        let boundary = draft[..begin].chars().next_back().is_none_or(char::is_whitespace);
        // Code and quoted prose are literal, including names surrounded by spaces.
        if mark == '`' {
            let ticks = draft[begin..].trim_start_matches('`');
            let width = draft.len() - begin - ticks.len();
            let fence = &draft[begin..begin + width];
            let Some(close) = ticks.find(fence) else { break };
            from = begin + width + close + width;
            continue;
        }
        if mark != '@' {
            if boundary {
                let end = match mark { '“' => '”', '«' => '»', _ => '"' };
                if let Some(close) = draft[from..].find(end) {
                    from += close + end.len_utf8();
                }
            }
            continue;
        }
        if !boundary {
            continue;
        }
        let rest = &draft[begin + 1..];
        let (name, taken) = match rest.strip_prefix('"') {
            Some(quoted) => match quoted.find('"') {
                Some(close) => (&quoted[..close], close + 2),
                None => break,
            },
            None => {
                let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
                (&rest[..end], end)
            }
        };
        from = begin + 1 + taken;
        if name.contains(['@', '`']) || rest.get(taken..).and_then(|after| after.chars().next()).is_some_and(|after| !after.is_whitespace()) {
            continue;
        }
        found.push(Naming { at: begin, word: draft[begin..begin + 1 + taken].to_string(), name: name.to_string() });
    }
    found
}

pub(super) fn namings(draft: &str) -> Vec<Naming> {
    candidates(draft).into_iter().filter(|word| !word.name.is_empty()).collect()
}

pub(super) fn chosen_word(draft: &str, range: &std::ops::Range<usize>) -> bool {
    // The list can finish an open quote. Submit still requires a complete address.
    if range.end == draft.len() && draft.get(range.clone()).is_some_and(|s| s.starts_with("@\"") && !s[2..].contains('"')) {
        let closed = format!("{draft}\"");
        return candidates(&closed).iter().any(|word| word.at == range.start && word.at + word.word.len() == closed.len());
    }
    candidates(draft).iter().any(|word| word.at == range.start && word.at + word.word.len() == range.end)
}

/// Where the word `word` that stood at `at` of `draft` goes from the field, with the one space after it that goes with it.
fn span_of(draft: &str, at: usize, word: &str) -> std::ops::Range<usize> {
    let end = at + word.len();
    at..end + draft.get(end..).map_or(0, |rest| usize::from(rest.starts_with([' ', '\t'])))
}

/// `draft` without the `gone` spans of it.
fn without(draft: &str, gone: &[std::ops::Range<usize>]) -> String {
    let mut gone = gone.to_vec();
    gone.sort_by_key(|span| span.start);
    let (mut out, mut at) = (String::new(), 0);
    for span in gone {
        if span.start < at {
            continue;
        }
        out.push_str(draft.get(at..span.start).unwrap_or_default());
        at = span.end;
    }
    out.push_str(draft.get(at..).unwrap_or_default());
    out
}

/// Keep the names when they are part of the sentence. Removing every mention from
/// "Compare @Mira with @Kit" would send the incomplete instruction "Compare with".
fn group_words(draft: &str, spans: &mut [std::ops::Range<usize>]) -> String {
    spans.sort_by_key(|span| span.start);
    let mut at = 0;
    let mut fragments = 0;
    for span in spans.iter() {
        if draft.get(at..span.start).is_some_and(|text| !text.trim().is_empty()) {
            fragments += 1;
        }
        at = span.end;
    }
    if fragments > 1 {
        draft.trim().to_owned()
    } else {
        without(draft, spans).trim().to_owned()
    }
}

impl ChatView {
    /// Gives the Thread the window's answer to which assistants a message can be handed to from here.
    pub fn set_assistants_source(&mut self, source: Source) {
        self.assistants_source = Some(source);
    }

    /// The rows of the assistants that go with `typed`, as the window has them.
    pub(super) fn assistant_rows(&self, typed: &str, cx: &App) -> Vec<chat_offer::AssistantRow> {
        self.assistants_source.as_ref().map(|source| source(typed, cx)).unwrap_or_default()
    }

    /// An assistant was chosen in the list, for the word at `range` of the field (in bytes). A row that cannot be chosen says why in the corner of the pane and does nothing else, where something
    /// would go with it. The field keeps its words, its caret and the keyboard; the window is told what it would hand over (`ChatEvent::HandOver`).
    pub(super) fn hand_over(&mut self, row: &chat_offer::AssistantRow, range: std::ops::Range<usize>, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let draft = self.composer.read(cx).value().to_string();
        if !chosen_word(&draft, &range) {
            return;
        }
        if !self.mentions.reading.is_empty() || !self.path_offers.is_empty() {
            self.terminal.update(cx, |terminal, cx| terminal.note(tr!("Wait for references to finish loading."), cx));
            return;
        }
        if let Some(destination) = &row.destination {
            if let Some(reason) = &row.cannot {
                self.terminal.update(cx, |terminal, cx| terminal.note(reason, cx));
                return;
            }
            let fresh = self.assistant_rows(&row.name, cx);
            let targets = fresh.iter().filter_map(|other| Some((other.id.as_str(), other.destination.as_ref()?, other.cannot.is_none())));
            if destination.resolve(&row.id, targets).is_none() {
                let reason = fresh.iter().find(|other| other.id == row.id).and_then(|other| other.cannot.clone())
                    .unwrap_or_else(|| tr!("Choose the assistant again. Your draft is still here.").to_string());
                self.terminal.update(cx, |terminal, cx| terminal.note(&reason, cx));
                self.offer(cx);
                cx.notify();
                return;
            }
        }
        let typed = &draft[range.clone()];
        // Resolve full names on either side of the chosen word before opening review.
        let mut beside: Vec<(Naming, chat_offer::AssistantRow)> = Vec::new();
        let mut spans = vec![span_of(&draft, range.start, typed)];
        let mut repeats = std::collections::BTreeMap::<String, Vec<std::ops::Range<usize>>>::new();
        let mut ambiguous = false;
        for word in namings(&draft).into_iter().filter(|word| word.at != range.start) {
            let key = crate::assistants::names::typed_key(&word.name);
            let mut rows = self.assistant_rows(&word.name, cx).into_iter()
                .filter(|listed| crate::assistants::names::key(&listed.name) == key);
            let Some(other) = rows.next() else { continue };
            if rows.next().is_some() {
                ambiguous = true;
                continue;
            }
            if let Some(why) = &other.cannot {
                self.terminal.update(cx, |terminal, cx| terminal.note(why, cx));
                return;
            }
            spans.push(span_of(&draft, word.at, &word.word));
            if other.id != row.id && !beside.iter().any(|(_, held)| held.id == other.id) {
                beside.push((word, other));
            } else {
                repeats.entry(other.id).or_default().push(span_of(&draft, word.at, &word.word));
            }
        }
        if ambiguous {
            self.terminal.update(cx, |terminal, cx| terminal.note(tr!("Choose an assistant from the list"), cx));
            return;
        }
        if !beside.is_empty() {
            let words = group_words(&draft, &mut spans);
            self.hand_over_pair(row, &range, &draft, beside, words, repeats, cx);
            return;
        }
        let words = without(&draft, &spans).trim().to_string();
        let (selection, files) = (self.bar_words().unwrap_or_default(), self.attached());
        if let Some(why) = row.cannot.as_ref().filter(|_| !words.is_empty() || !selection.is_empty() || !files.is_empty()) {
            self.terminal.update(cx, |terminal, cx| terminal.note(why, cx));
            return;
        }
        cx.emit(ChatEvent::HandOver(Box::new(Handing {
            assistant: row.id.clone(),
            words,
            selection,
            files,
            typed: typed.to_string(),
            at: range.start,
            repeats: repeats.remove(&row.id).unwrap_or_default(),
            draft: draft.clone(),
        })));
        cx.notify();
    }

    /// Return anywhere in a draft with full names opens the same review as a menu choice.
    pub(super) fn review_mentions(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let draft = self.draft(cx);
        for word in namings(&draft) {
            let key = crate::assistants::names::typed_key(&word.name);
            let mut rows = self.assistant_rows(&word.name, cx).into_iter()
                .filter(|row| crate::assistants::names::key(&row.name) == key);
            let Some(row) = rows.next() else { continue };
            if rows.next().is_some() {
                self.terminal.update(cx, |terminal, cx| terminal.note(tr!("Choose an assistant from the list"), cx));
            } else {
                self.hand_over(&row, word.at..word.at + word.word.len(), window, cx);
            }
            return true;
        }
        false
    }

    fn hand_over_pair(
        &mut self,
        row: &chat_offer::AssistantRow,
        range: &std::ops::Range<usize>,
        draft: &str,
        beside: Vec<(Naming, chat_offer::AssistantRow)>,
        words: String,
        mut repeats: std::collections::BTreeMap<String, Vec<std::ops::Range<usize>>>,
        cx: &mut Context<Self>,
    ) {
        let say = |words: &str, cx: &mut Context<Self>| self.terminal.update(cx, |terminal, cx| terminal.note(words, cx));
        let typed = draft.get(range.clone()).unwrap_or_default().to_string();
        let (selection, files) = (self.bar_words().unwrap_or_default(), self.attached());
        if words.is_empty() && selection.is_empty() && files.is_empty() {
            say(tr!("There is nothing to hand over: write something, select some text or attach a file"), cx);
            return;
        }
        if let Some(why) = &row.cannot {
            say(why, cx);
            return;
        }
        if let Some((_, other_row)) = beside.iter().find(|(_, other)| other.cannot.is_some()) {
            let why = other_row.cannot.as_deref().unwrap_or_default();
            say(&format!("{}: {why}", other_row.name), cx);
            return;
        }
        let mut make = |assistant: &str, word: &str, at: usize| Handing {
            assistant: assistant.to_string(),
            words: words.clone(),
            selection: selection.clone(),
            files: files.clone(),
            typed: word.to_string(),
            at,
            repeats: repeats.remove(assistant).unwrap_or_default(),
            draft: draft.to_string(),
        };
        let mut both = vec![make(&row.id, &typed, range.start)];
        both.extend(beside.iter().map(|(word, other)| make(&other.id, &word.word, word.at)));
        both.sort_by_key(|handing| handing.at);
        cx.emit(ChatEvent::HandOverPair(both.into_boxed_slice()));
        cx.notify();
    }

    /// The message was handed over: the word that named the assistant is taken out of the field, but only where the field still says what it said when the assistant was chosen. What the person
    /// has written since is theirs and stays.
    pub fn hand_over_done(&mut self, handing: &Handing, window: &mut Window, cx: &mut Context<Self>) {
        self.hand_over_group_done(handing, &mut Vec::new(), window, cx);
    }

    /// Keep the reviewed offsets, even if an assistant is renamed before its reply.
    /// Apply them right to left so later occurrences cannot move earlier ones.
    pub(crate) fn hand_over_group_done(&mut self, handing: &Handing, removed: &mut Vec<std::ops::Range<usize>>, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.draft(cx);
        let mut mine = handing.repeats.clone();
        mine.push(span_of(&handing.draft, handing.at, &handing.typed));
        mine.sort_unstable_by_key(|span| std::cmp::Reverse(span.start));
        let Some(ranges) = remaining_spans(&handing.draft, &now, &mine, removed) else { return };
        let units = |upto: usize| now[..upto].encode_utf16().count();
        self.composer.update(cx, |composer, cx| {
            for range in ranges {
                composer.replace_text_in_range(Some(units(range.start)..units(range.end)), "", window, cx);
            }
        });
        removed.extend(mine);
        self.draft_save_now(cx);
        cx.notify();
    }

    #[cfg(test)]
    pub fn hand_over_done_beside(&mut self, handing: &Handing, other: &Handing, window: &mut Window, cx: &mut Context<Self>) {
        let mut removed = Vec::new();
        if self.draft(cx) != handing.draft {
            removed.push(span_of(&other.draft, other.at, &other.typed));
            removed.extend(other.repeats.iter().cloned());
        }
        self.hand_over_group_done(handing, &mut removed, window, cx);
    }
}

fn remaining_spans(
    draft: &str,
    now: &str,
    mine: &[std::ops::Range<usize>],
    removed: &[std::ops::Range<usize>],
) -> Option<Vec<std::ops::Range<usize>>> {
    if now != without(draft, removed) || mine.iter().any(|span| removed.contains(span)) {
        return None;
    }
    mine.iter().map(|span| {
        let shift: usize = removed.iter().filter(|old| old.end <= span.start).map(|old| old.len()).sum();
        let range = span.start.checked_sub(shift)?..span.end.checked_sub(shift)?;
        now.get(range.clone()).map(|_| range)
    }).collect()
}

#[cfg(test)]
mod group_tests {
    use super::*;

    #[test]
    fn inline_names_and_quoted_names_keep_non_recipient_text() {
        let draft = "check @Mira with @\"Helper two\" and @Kit now mail@host";
        let names = namings(draft);
        assert_eq!(names.iter().map(|one| one.name.as_str()).collect::<Vec<_>>(), ["Mira", "Helper two", "Kit"]);
        let spans: Vec<_> = names.iter().map(|one| span_of(draft, one.at, &one.word)).collect();
        assert_eq!(without(draft, &spans), "check with and now mail@host");
        assert_eq!(group_words(draft, &mut spans.clone()), draft);
        assert_eq!(group_words("@A check @B", &mut [9..11, 0..3]), "check");
    }

    #[test]
    fn literal_and_partial_addresses_stay_in_the_message() {
        let draft = "почта a@Kit `use @Kit here` «ask @Kit now» ```rs\n@Kit\n``` @МиРа @\"Ada Kit\"";
        let names = namings(draft);
        assert_eq!(names.iter().map(|word| word.name.as_str()).collect::<Vec<_>>(), ["МиРа", "Ada Kit"]);
        for (at, _) in draft.match_indices("@Kit") {
            assert!(!chosen_word(draft, &(at..at + 4)));
        }
        assert!(!chosen_word(draft, &(names[1].at..names[1].at + 5)));
        assert!(chosen_word(draft, &(names[1].at..draft.len())));
        for literal in ["@\"Ada @Kit now", "@\"Ada\"suffix", "@Kit@mail", "@@Kit", "`code @Kit"] {
            assert!(namings(literal).is_empty());
        }
        assert!(chosen_word("@", &(0..1)));
        assert!(namings("@").is_empty());
    }

    #[test]
    fn completion_order_and_edits() {
        let draft = "Я @A check @B with @C now";
        let spans: Vec<_> = namings(draft).iter().map(|word| span_of(draft, word.at, &word.word)).collect();
        for order in [[1, 0, 2], [2, 1, 0], [0, 2, 1]] {
            let mut removed = Vec::new();
            let mut now = draft.to_string();
            for index in order {
                let mine = spans[index].clone();
                assert!(remaining_spans(draft, "edited", std::slice::from_ref(&mine), &removed).is_none());
                let range = remaining_spans(draft, &now, std::slice::from_ref(&mine), &removed).unwrap().remove(0);
                now.replace_range(range, "");
                removed.push(mine.clone());
                assert!(remaining_spans(draft, &now, &[mine], &removed).is_none());
            }
            assert_eq!(now, "Я check with now");
        }
    }
}
