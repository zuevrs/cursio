//! Bound a delegated UI action to what the person actually named. This
//! never runs a command. It intersects a V3 handoff with the current
//! accessibility tree, in addition to the ordinary lease and policy.
#[derive(Debug, Clone)]
pub(super) struct Mentions {
    body: String,
    titles: Vec<Target>,
    first: usize,
}

#[derive(Debug, Clone)]
struct Target {
    name: String,
    quoted: bool,
    start: usize,
}

fn action(word: &str) -> bool {
    matches!(word, "select" | "choose" | "pick" | "activate" | "toggle" | "click" | "press" |
        "выбери" | "переключи" | "выберите" | "отметь" | "активируй" | "нажми" | "нажмите")
}

// A connector can describe order, never another operation. Keep it
// outside the label so a missing multiword target cannot become a press
// of one of its visible parts. Quoted labels are parsed before this.
const LINKS: &[&str] = &["and then", "and next", "and after that", "and after it",
    "и затем", "и потом", "а затем", "а потом", "и далее", "а далее",
    "and", "then", "next", "и", "далее", "затем", "потом"];
const RELATIVE: &[&str] = &["after it", "after that", "после него", "после неё", "после нее", "после этого"];

// Only skip a separate pause token next to a known cue. Never rewrite a
// title, or turn a dash on its own into permission for another press.
fn after_pause(text: &str) -> &str {
    text.strip_prefix(['—', '–', '-']).and_then(|s| s.strip_prefix(' ')).map(str::trim_start).unwrap_or(text)
}

fn after_link(text: &str) -> Option<&str> {
    let text = after_pause(text);
    if let Some(after) = text.strip_prefix("а ").or_else(|| text.strip_prefix("и ")) {
        if let Some(tail) = RELATIVE.iter().find_map(|link| after.strip_prefix(link)?.strip_prefix(' ')) {
            return Some(tail.trim_start())
        }
    }
    LINKS.iter().chain(RELATIVE).find_map(|link| text.strip_prefix(link)?.strip_prefix(' ')).map(str::trim_start)
}

// Speech services can drop the punctuation between the order and a request
// for spoken feedback. Recognize only a complete reporting clause. Keep the
// original words for the overlap check against the actual window below.
fn request_body(text: &str) -> Option<&str> {
    for (i, _) in text.match_indices(['.', '!', ',', ' ']) {
        let suffix = text[i+1..].trim_start();
        let mut tail = suffix.split_whitespace();
        if matches!(tail.next()?, "report" | "tell" | "confirm" | "сообщи" | "сообщите" | "скажи" | "скажите" | "подтверди" | "подтвердите") {
            if !tail.clone().any(|w| matches!(w, "result" | "outcome" | "completion" | "status" |
                "результат" | "итог" | "завершении")) { return None }
            let prefix = text[..i].trim_end();
            let joined = [" and", " и", " —", " –"].into_iter().find_map(|part| prefix.strip_suffix(part));
            // "Select monthly report status" could be a single title. Never
            // shorten it without a boundary or an explicit request for audio.
            if text[i..].starts_with(' ') && joined.is_none()
                && !tail.clone().any(|w| matches!(w, "aloud" | "verbally" | "вслух" | "голосом")) { return None }
            if tail.any(|w| !matches!(w, "me" | "the" | "result" | "outcome" | "completion" | "status" | "aloud" | "verbally" |
                "мне" | "результат" | "итог" | "вслух" | "голосом" | "о" | "завершении")) { return None }
            return Some(joined.unwrap_or(prefix).trim_end_matches([',', ' ']))
        }
        if text[i..].starts_with(['.', '!']) { return None }
    }
    Some(text)
}

fn join(word: &str) -> bool {
    LINKS.contains(&word)
}

fn descriptor(word: &str) -> bool {
    matches!(word, "button" | "buttons" | "item" | "option" | "кнопку" | "кнопки" | "пункт" | "вариант")
}

fn name_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '+')
}

fn closing(open: char) -> Option<char> {
    match open {
        '"' | '\'' => Some(open), '«' => Some('»'), '“' => Some('”'), '„' => Some('“'), '‘' => Some('’'),
        _ => None,
    }
}

// Keep punctuation as syntax. In particular a quoted title is one literal,
// even when it contains a conjunction or a word used as a control verb.
fn targets(body: &str) -> Result<Vec<Target>, &'static str> {
    let mut rest = body;
    let mut titles: Vec<Target> = Vec::new();
    while !rest.is_empty() {
        // A descriptor cannot stand in for a missing target.
        if titles.is_empty() {
            let lead = after_pause(rest);
            if let Some(tail) = lead.strip_prefix("first ").or_else(|| lead.strip_prefix("сначала ")) {
                rest = after_pause(tail.trim_start());
            }
        }
        let word = rest.split(' ').next().unwrap_or_default();
        if matches!(word, "a" | "an" | "the") { rest = rest[word.len()..].trim_start() }
        let word = rest.split(' ').next().unwrap_or_default();
        if descriptor(word) { rest = rest[word.len()..].trim_start() }
        let open = rest.chars().next().ok_or("missing_title")?;
        let (title, tail, quoted) = match closing(open) {
            Some(close) => {
                let (title, tail) = rest[open.len_utf8()..].split_once(close).ok_or("unclosed_title")?;
                if !tail.is_empty() && !tail.starts_with([' ', ',']) { return Err("after_quote") }
                (title, tail, true)
            }
            None => {
                let clause = rest.split(',').next().unwrap_or_default();
                let mut end = clause.len();
                for (offset, _) in clause.match_indices(' ') {
                    if after_link(&clause[offset + 1..]).is_some() {
                        end = offset;
                        break;
                    }
                }
                let title = clause[..end].trim_end();
                if descriptor(title) || matches!(title, "the" | "a" | "an") { return Err("descriptor") }
                // Immediately after the verb, Next can be a whole button name.
                // At the end of a list it remains an unfinished continuation.
                let first_name = titles.is_empty() && matches!(title, "next" | "далее");
                if title.split_whitespace().any(|w| action(w) || (!first_name && join(w)) || matches!(w,
                    "read" | "describe" | "explain" | "report" | "tell" | "confirm" | "сообщи" | "подтверди" | "скажите" | "type" | "press" | "click" |
                    "прочитай" | "опиши" | "скажи" | "введи" | "нажми" |
                    "when" | "until" | "while" | "maybe" | "perhaps" | "twice" | "again" | "after" | "otherwise" |
                    "когда" | "пока" | "возможно" | "дважды" | "снова" | "после" | "иначе" | "а")) { return Err("mixed_intent") }
                (title, &rest[end..], false)
            }
        };
        if !title.contains(char::is_alphanumeric) || title.trim() != title { return Err("empty_title") }
        if let Some(mark) = title.chars().find(|c| !name_char(*c)) {
            return Err(match mark {
                '—' | '–' => "dash_position",
                ':' | ';' => "separator_position",
                '«' | '»' | '“' | '”' | '"' | '\'' | '„' => "quote_position",
                _ => "invalid_title",
            });
        }
        if titles.iter().any(|prior| prior.name == title) || titles.len() == 8 { return Err("duplicate_or_limit") }
        titles.push(Target { name: title.to_owned(), quoted, start: body.len() - rest.len() });
        if tail.is_empty() { break }
        let tail = tail.trim_start();
        let comma = tail.strip_prefix(',');
        let tail = comma.unwrap_or(tail).trim_start();
        // Dictation can punctuate a pause after an explicit connector.
        // A dash alone never creates an action or splits a title. Keep it
        // in the original body for the overlapping label check.
        rest = if let Some(after) = after_link(tail) {
            after_pause(after)
        } else {
            comma.map(|_| tail).ok_or("missing_link")?
        };
        let word = rest.split_whitespace().next().ok_or("unfinished_order")?;
        if action(word) { rest = rest[word.len()..].trim_start() }
        if rest.is_empty() { return Err("unfinished_order") }
    }
    if titles.is_empty() { return Err("empty_order") }
    Ok(titles)
}

impl Mentions {
    pub(super) fn from_request(line: &str) -> Option<Self> {
        // Never put screen titles or any part of the utterance in the probe.
        let refused = |stage: &'static str| {
            if std::env::var_os("CURSIO_VOICE_PROBE_WORDS").is_some() {
                println!("Window parse {stage}");
            }
            None
        };
        if line.len() > 512 || line.contains(char::is_control) { return None }
        let text = line.trim().to_lowercase().replace(['\u{a0}', '\u{202f}'], " ");
        let text = text.trim_end_matches(['.', '!']);
        let Some(request) = request_body(text) else { return refused("boundary") };
        let mut full = text.split(|c: char| !c.is_alphanumeric());
        // Never allow a negative, a choice, an explanation or conditional
        // instructions to become an order by dropping the surrounding words.
        if full.any(|w| matches!(w,
            "or" | "not" | "no" | "never" | "dont" | "don" | "avoid" | "skip" | "stop" | "cancel" |
            "unless" | "if" | "either" | "except" | "without" | "instead" | "before" | "how" | "whether" |
            "не" | "нет" | "ни" | "ли" | "либо" | "или" | "если" | "кроме" | "вместо" | "никогда" | "как" |
            "отмена" | "отмени" | "стоп" | "без" | "пропусти" | "нельзя" | "объясни" | "почему"
        )) { return refused("condition") }
        let mut rest = request;
        loop {
            let word = rest.split([' ', ',', ':']).next()?;
            rest = &rest[word.len()..];
            if action(word) { break }
            if !matches!(word,
                "please" | "first" | "in" | "on" | "the" | "this" | "that" | "window" | "selected" |
                "shared" | "current" | "active" | "here" | "now" | "пожалуйста" | "сначала" | "теперь" | "в" | "на" |
                "окне" | "этом" | "текущем" | "открытом" | "выбранном" | "здесь" | "сейчас"
            ) { return refused("intent") }
            rest = rest.strip_prefix(',').unwrap_or(rest).trim_start();
        }
        // A speech service may punctuate the imperative before the object.
        // Only consume one punctuation mark and only at this boundary. In
        // particular a comma between two literal titles remains significant.
        let boundary = rest.strip_prefix([',', ':']).unwrap_or(rest);
        let Some(after) = boundary.strip_prefix(' ') else { return refused("separator") };
        let body = after.trim_start();
        let offset = request.len() - body.len();
        let titles = match targets(body) {
            Ok(titles) => titles,
            Err(reason) => return refused(reason),
        };
        Some(Self { body: text[offset..].to_owned(), titles, first: 0 })
    }

    // Only the next whole title is eligible. A shorter control on a new
    // frame cannot inherit the missing title's place in the sequence.
    pub(super) fn first_visible<'a>(&self, labels: impl Iterator<Item = &'a str>) -> Option<String> {
        let next = self.titles.get(self.first)?;
        let end = next.start + next.name.len();
        let mut found = false;
        for label in labels {
            let name = label.to_lowercase();
            // A distinct label with the same spacing after transcription
            // is not evidence that the speaker meant the plain version.
            if name.contains(['\u{a0}', '\u{202f}']) && name.replace(['\u{a0}', '\u{202f}'], " ") == next.name { return None }
            if name == next.name {
                if found { return None }
                found = true;
            } else if !next.quoted && name.contains(char::is_alphanumeric) {
                // A visible title can also bridge the spoken separator.
                // Check every overlap regardless of accessibility tree order.
                let starts = std::iter::once(0).chain(self.body.match_indices([' ', ',']).map(|(i, _)| i + 1));
                for at in starts.take_while(|&at| at < end) {
                    if at + name.len() <= next.start { continue }
                    if let Some(tail) = self.body[at..].strip_prefix(&name)
                        && (tail.is_empty() || tail.starts_with([' ', ','])) {
                        return None;
                    }
                }
            }
        }
        found.then(|| next.name.clone())
    }

    pub(super) fn exhausted(&self) -> bool {
        self.first == self.titles.len()
    }

    pub(super) fn spend(&mut self, label: &str) -> bool {
        if self.titles.get(self.first).is_none_or(|target| target.name != label.to_lowercase()) { return false }
        self.first += 1;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_a_named_control_on_each_current_frame_can_be_spent_in_order() {
        let mut m = Mentions::from_request("Please choose red velvet and then Marigold. Report completion.").unwrap();
        assert_eq!(m.first_visible(["marigold", "Red Velvet", "Complete"].into_iter()).as_deref(), Some("red velvet"));
        assert!(m.first_visible(["Velvet", "Red Velvet"].into_iter()).is_none());
        assert!(m.spend("red velvet"));
        assert!(!m.spend("Red Velvet"));
        assert_eq!(m.first_visible(["Report", "Marigold"].into_iter()).as_deref(), Some("marigold"));
        assert!(m.spend("Marigold"));
        assert!(m.first_visible(["Report", "Marigold", "Completion"].into_iter()).is_none());
        assert!(!m.spend("old"));
    }

    #[test]
    fn no_prefix_conditions_repetitions_or_ambiguous_names() {
        for s in ["Please do not select Gold", "select cold or warm", "Tell me how to select April",
            "выбери вкладку только если можно", "Select Bronze?", "пропусти первый и выбери дом",
            "Pick Art and Art", "Select Shade and read Art"] {
            assert!(Mentions::from_request(s).is_none());
        }
        for s in ["Pick Arthur", "Choose Art-Blue", "Pick Salt then Art"] {
            assert!(Mentions::from_request(s).unwrap().first_visible(["Art"].into_iter()).is_none());
        }
    }

    #[test]
    fn dictation_can_pause_on_either_side_of_an_ordering_word() {
        for request in [
            "Select first — Blue — then Indigo. Tell me the result.",
            "Choose — first Blue, then Indigo",
            "Choose first – Blue and then — Indigo — report completion aloud",
            "В этом окне выбери сначала — Blue, а затем — Indigo. Сообщи итог.",
            "Выберите сначала Blue — а потом Indigo — скажите результат вслух.",
            "Select first — ‘Blue’ — then ‘Indigo’",
        ] {
            let mut plan = Mentions::from_request(request).expect(request);
            assert!(plan.spend("Blue"));
            assert!(plan.spend("Indigo"));
            assert!(plan.exhausted());
        }
        for line in ["Select Blue — Indigo", "Select Blue — then —", "Select first — Blue — if ready then Indigo",
            "Select first — Blue — send report", "Select first — — Blue", "Select Blue — then do not select Indigo"] {
            assert!(Mentions::from_request(line).is_none(), "{line}");
        }
        let plan = Mentions::from_request("Select first — Blue then Indigo").unwrap();
        assert!(plan.first_visible(["Blue", "— Blue"].into_iter()).is_none());
    }

    #[test]
    fn a_pause_after_an_instruction_does_not_create_an_empty_button() {
        for line in [
            "Choose, first Lake, then Harbour",
            "Choose, Lake and then Harbour",
            "Please choose: first Lake then Harbour",
            "В этом окне выбери, сначала Lake, затем Harbour",
            "Выберите: сначала Lake, затем — Harbour",
            "Нажми, сначала Lake, а после него — Harbour. Скажи итог.",
        ] {
            let mut plan = Mentions::from_request(line).expect(line);
            assert!(plan.spend("Lake"));
            assert!(plan.spend("Harbour"));
            assert!(plan.exhausted());
        }
        for line in ["Select,", "Select, not Home", "Select, never Send", "Select,, Light",
            "Select, if ready, Home", "Выбери, не нажимай Отправить", "Select, first, ",
            "Choose, first Lake then", "Select: /run", "Select, Delete or Cancel"] {
            assert!(Mentions::from_request(line).is_none(), "{line}");
        }
        let mut literal = Mentions::from_request("Select First, Second").unwrap();
        assert!(literal.spend("First"));
        assert!(literal.spend("Second"));
        assert!(literal.exhausted());
    }

    #[test]
    fn quoted_titles_respect_both_ends_of_the_same_delimiter() {
        for line in ["Select ‘North and South’ then 'City'", "Pick „North and South“ then - „City“"] {
            let mut plan = Mentions::from_request(line).unwrap();
            assert!(plan.first_visible(["North", "South"].into_iter()).is_none());
            assert!(plan.spend("North and South"));
            assert!(plan.spend("City"));
            assert!(plan.exhausted());
        }
        for line in ["Select ‘North then South", "Select „North”", "Select 'North' 'South'", "Select ‘North’ then - "] {
            assert!(Mentions::from_request(line).is_none());
        }
    }

    #[test]
    fn pauses_between_a_connector_and_a_title_are_not_part_of_the_control_name() {
        for line in [
            "Выберите «Вход», а после него — «Мои проекты».",
            "Выбери Вход и затем – Мои проекты",
            "Select Вход then — Мои проекты",
            "Choose Вход and after that\u{a0}—\u{a0}Мои проекты",
        ] {
            let mut plan = Mentions::from_request(line).expect(line);
            assert!(plan.spend("Вход"));
            assert!(plan.first_visible(["Проекты"].into_iter()).is_none());
            assert!(plan.spend("Мои проекты"));
            assert!(plan.exhausted());
        }
        for line in ["Select Alpha — Beta", "Select Alpha then —", "Select Alpha then — do not press Beta",
            "Выбери Запрос, затем — если можно Удалить", "Select Alpha then — — Beta", "Select Alpha then —Beta"] {
            assert!(Mentions::from_request(line).is_none(), "{line}");
        }
        let mut plan = Mentions::from_request("Click Green then — Start").unwrap();
        assert!(plan.spend("Green"));
        assert!(plan.first_visible(["Start", "— Start"].into_iter()).is_none());
        let plan = Mentions::from_request("Pick Blue Ridge").unwrap();
        assert!(plan.first_visible(["Blue Ridge", "Blue\u{a0}Ridge"].into_iter()).is_none());
    }

    #[test]
    fn connectors_cannot_hide_a_missing_qualifier_or_become_a_confirmation() {
        for (request, first, second) in [
            // A complete sequence is ordered. An unfinished connector still fails before any press.
            ("Выбери Дым, а потом Лёд", "Дым", "Лёд"),
            ("Choose first Dark Blue, and after that Slate. Tell me the status.", "Dark Blue", "Slate"),
            ("Выберите сначала Медный мост, затем Каменный дом. Скажите результат.", "Медный мост", "Каменный дом"),
        ] {
            let mut plan = Mentions::from_request(request).unwrap();
            let fragment = first.split_whitespace().next().unwrap();
            if fragment != first { assert!(plan.first_visible([fragment, second].into_iter()).is_none()); }
            assert!(plan.first_visible([second].into_iter()).is_none());
            assert_eq!(plan.first_visible([second, first].into_iter()), Some(first.to_lowercase()));
            assert!(plan.spend(first));
            assert!(plan.spend(second));
            assert!(plan.exhausted());
        }
    }

    #[test]
    fn spoken_feedback_cannot_add_a_target_with_or_without_a_sentence_break() {
        for request in ["Выбери Маяк а после него Порт, сообщи итог.", "Выбери Маяк, а после него Порт. Скажи итог!",
            "Выбери Маяк и после него Порт!", "Choose Маяк and after it Порт, report the outcome."] {
            let mut plan = Mentions::from_request(request).unwrap();
            assert!(plan.spend("Маяк"));
            assert!(plan.spend("Порт"));
            assert!(plan.exhausted());
            assert!(!plan.spend("Сообщи итог"));
        }
        for request in ["Pick Lake, confirm", "Pick Lake, confirm payment", "Pick Lake then confirm",
            "Pick Lake. Report status then choose Bay", "Выбери Порт, подтверди покупку", "Выбери Порт а после него",
            "Выбери Порт, скажи итог и выбери Маяк"] {
            assert!(Mentions::from_request(request).is_none(), "{request}");
        }
    }

    #[test]
    fn dictation_need_not_supply_the_sentence_break_before_spoken_feedback() {
        for (request, first, last) in [
            ("Click Next then Review and report the outcome", "Next", "Review"),
            ("Выбери май и октябрь скажи результат голосом", "Май", "Октябрь"),
            ("Нажмите Формат, затем Цвет и сообщите результат", "Формат", "Цвет"),
            ("Press Details then Status report the result aloud", "Details", "Status"),
        ] {
            let mut plan = Mentions::from_request(request).unwrap_or_else(|| panic!("{request}"));
            for name in [first, last] {
                assert_eq!(plan.first_visible([name, "History"].into_iter()), Some(name.to_lowercase()));
                assert!(plan.spend(name));
            }
            assert!(plan.exhausted());
        }
        for text in ["Select monthly report status", "Click Place and confirm payment", "Click Enter unless disabled",
            "Click Save and report the outcome then click Buy", "Press Share and do not confirm", "Нажми Карту и подтверди покупку"] {
            assert!(Mentions::from_request(text).is_none(), "{text}");
        }
        let both = Mentions::from_request("Click Next and report the result").unwrap();
        assert!(both.first_visible(["Next", "Next and report the result"].into_iter()).is_none());
    }

    #[test]
    fn exact_names_survive_reordering_but_cannot_be_substituted() {
        let mut order = Mentions::from_request("Activate the option Blue-Green then choose Blue_2").unwrap();
        for name in ["Blue", "Blue Green", "Blue_2", "Green", "Blue-Green+"] {
            assert!(order.first_visible([name].into_iter()).is_none());
            assert!(!order.spend(name));
        }
        assert_eq!(order.first_visible(["Blue_2", "Blue-Green"].into_iter()).as_deref(), Some("blue-green"));
        assert!(order.spend("Blue-Green"));
        assert_eq!(order.first_visible(["Blue-Green", "Blue_2"].into_iter()).as_deref(), Some("blue_2"));
    }

    #[test]
    fn only_a_whole_unambiguous_name_can_start_a_sequence() {
        let plan = Mentions::from_request("Toggle Cedar Ridge and River").unwrap();
        for frame in [["Cedar", "River"], ["River", "Ridge"], ["Cedar Ridge", "CEDAR RIDGE"],
            ["Cedar Ridge and River", "Cedar Ridge"], ["Cedar Ridge", "Ridge and River"]] {
            assert!(plan.first_visible(frame.into_iter()).is_none());
            assert!(plan.first_visible(frame.into_iter().rev()).is_none());
        }
        let mut order = plan.clone();
        assert!(!order.spend("River"));
        assert!(!order.spend("Cedar"));
        assert!(order.spend("Cedar Ridge"));
        assert!(order.first_visible(["Cedar Ridge", "Other"].into_iter()).is_none());
        assert_eq!(order.first_visible(["Other", "River"].into_iter()).as_deref(), Some("river"));
        assert!(order.spend("River"));
        assert!(order.exhausted());
        assert!(!plan.exhausted());
    }

    #[test]
    fn quoted_names_keep_their_boundaries_across_frames() {
        let mut order = Mentions::from_request("Pick the button “Ink and Paper”, then «Paper Tray»").unwrap();
        assert!(order.first_visible(["Ink", "Paper", "Paper Tray"].into_iter()).is_none());
        assert_eq!(order.first_visible(["Ink", "Ink and Paper"].into_iter()).as_deref(), Some("ink and paper"));
        assert!(order.spend("Ink and Paper"));
        assert!(!order.spend("Paper"));
        assert_eq!(order.first_visible(["Paper Tray", "Tray"].into_iter()).as_deref(), Some("paper tray"));
        assert!(order.spend("Paper Tray"));
        assert!(order.exhausted());
    }

    #[test]
    fn uncertain_continuations_cannot_authorize_even_the_first_step() {
        for line in ["Select Drift then", "Choose Drift and describe Sand", "Pick Drift when ready",
            "Choose Drift, maybe Sand", "Toggle Drift. Wait for Sand", "Choose Drift and then the button",
            "Выбери Дым, а потом", "Отметь Дым, когда появится Лёд", "Select Drift, then DRIFT",
            "Toggle Drift then «Sand", "Pick \"Drift\" Sand", "Choose Drift? Then Sand", "Select Drift or Sand"] {
            assert!(Mentions::from_request(line).is_none(), "{line}");
        }
    }

    #[test]
    fn matches_labels_revealed_later_in_a_different_language() {
        let mut m = Mentions::from_request("Пожалуйста, отметь янтарь, малахит и опал").unwrap();
        for name in ["Янтарь","Малахит","Опал"] {
            assert_eq!(m.first_visible(["Да", name, "Очистить"].into_iter()),Some(name.to_lowercase()));
            assert!(m.spend(name));
        }
        assert!(m.first_visible(["Очистить"].into_iter()).is_none());
    }
}
