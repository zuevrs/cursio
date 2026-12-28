//! The narrow grammar: the few short things that can be said to a screen, read from words that a recognizer wrote or a person typed.
//!
//! It is closed on purpose. A recognizer writes what it believes it heard, and a person talks to the Thread about all sorts of things, so only a whole short utterance
//! that is one of the phrases below is a word for the screen; anything else is for the agent, as it always was. A phrase is matched by its letters alone (case, marks and
//! spaces do not count), whole and nothing but whole: `stop` is a word for the screen, `do not stop` and `stop the build` are not.

/// The longest run of words that can be a command. Longer is a sentence.
const MOST_WORDS: usize = 16;

/// What one utterance asks of the screen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Intent {
    /// End the control and take the authority back.
    Stop,
    Pause,
    /// Point at the error that is on the window, and nothing else.
    ShowError,
    Inspect,
    Describe,
    /// Go on, after being held back.
    Resume,
    /// Do the step that was proposed: it is shown first, and the person's yes is given on the screen, never here.
    DoIt,
    /// Repeat the kept steps on its own: it asks for the authority to work the window.
    ReplayAlone,
    /// The same, in a build that was made after a fix: the window is another one, so it is looked for and asked for again.
    ReplayFresh,
}

/// Words that mean nothing to the command that they stand beside: politeness, a hesitation, the name of the app.
const FILLERS: &[&str] = &[
    "ну", "так", "вот", "ладно", "окей", "ок", "пожалуйста", "плиз", "курсио", "а", "э", "ээ", "эм", "м", "мм",
    "please", "okay", "ok", "hey", "cursio", "um", "uh", "er", "hm", "hmm",
];

/// Words that turn a phrase round. A phrase that has one is never a command, whatever else it says: `не останавливайся` is a person asking for the opposite.
const NEGATIONS: &[&str] = &["не", "нет", "ни", "без", "никогда", "no", "not", "dont", "doesnt", "never", "without"];

/// What stops the screen.
const STOP: &[&str] = &[
    "стоп",
    "стой",
    "стой только покажи",
    "стоп только покажи",
    "остановись только покажи",
    "стой только показывай",
    "стоп только показывай",
    "стоп управление",
    "остановись",
    "останови",
    "остановить",
    "останови управление",
    "остановить управление",
    "прекрати",
    "прекратить",
    "хватит",
    "отмена",
    "отмени",
    "отменить",
    "отзови доступ",
    "забери доступ",
    "отключи управление",
    "cancel that", "scratch that", "отмени это", "отбой", "стоп отмена", "stop cancel",
    "stop",
    "stop it",
    "stop that",
    "stop now",
    "stop just show me",
    "stop only show me",
    "stop control",
    "stop controlling",
    "cancel",
    "abort",
    "enough",
    "halt",
    "revoke access",
];

/// What points at the error on the window. Asking where it is, is asking to be shown.
const SHOW_ERROR: &[&str] = &[
    "покажи ошибку",
    "покажи мне ошибку",
    "покажи ошибку на экране",
    "покажи где ошибка",
    "где там ошибка", "где здесь ошибка", "теперь где ошибка", "and now the error", "what about the error", "where is it failing", "wheres the error",
    "где ошибка",
    "где тут ошибка",
    "show the error",
    "show me the error",
    "show error",
    "where is the error",
    "where is the error on the screen",
    "point at the error",
    "highlight the error",
];

/// What lets a held lease go on. Only the person's own explicit word does, and a silence or a regained focus never does.
const RESUME: &[&str] = &[
    "продолжай",
    "продолжи",
    "продолжить",
    "продолжаем",
    "поехали",
    "возобнови",
    "возобновить",
    "давай дальше",
    "resume",
    "continue",
    "go on",
    "carry on",
    "keep going",
];

/// What asks for the proposed step to be done. It is shown first, and nothing is done by the word.
const DO_IT: &[&str] = &["сделай", "сделай это", "делай", "делай это", "выполни", "выполни это", "давай", "do it", "do that", "go ahead", "make it so"];

/// What asks for the kept steps to be repeated without anyone's hand on the window.
const REPLAY_ALONE: &[&str] = &[
    "повтори сам",
    "повтори сама",
    "повтори это сам",
    "повтори самостоятельно",
    "сделай сам",
    "сделай сама",
    "сделай это сам",
    "сделай самостоятельно",
    "replay it yourself",
    "repeat it yourself",
    "do it yourself",
    "run it yourself",
    "repeat on your own",
    "do it on your own",
];

/// What asks for the kept steps to be repeated in the build that was made after a fix.
const REPLAY_FRESH: &[&str] = &[
    "повтори в новой сборке",
    "повтори на новой сборке",
    "повтори в свежей сборке",
    "повтори в новом билде",
    "повтори на новом билде",
    "повтори после исправления",
    "проверь в новой сборке",
    "проверь еще раз в новой сборке",
    "replay on the new build",
    "replay in the new build",
    "repeat on the new build",
    "run it again on the new build",
    "try it again on the new build",
];

/// The words of `text` as the grammar reads them: small letters in one form (`fold::lower`), `ё` as `е`, an apostrophe inside a word taken out (`don't` is `dont`), every other
/// mark a space.
pub(super) fn words(text: &str) -> Vec<String> {
    let lowered = crate::fold::lower(text);
    let mut out = Vec::new();
    let mut word = String::new();
    for letter in lowered.chars() {
        match letter {
            'ё' => word.push('е'),
            '\'' | '’' | 'ʼ' => {}
            letter if letter.is_alphanumeric() => word.push(letter),
            _ => {
                if !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                }
            }
        }
    }
    if !word.is_empty() {
        out.push(word);
    }
    out
}

/// The words of an utterance with what carries no meaning taken off both ends and a word that was said twice in a row (`стоп стоп стоп`) said once. `None` when what is left is
/// too long to be a command or has a word that turns it round.
fn core(words: &[String]) -> Option<Vec<&str>> {
    let mut core: Vec<&str> = Vec::new();
    for word in words.iter().map(String::as_str) {
        if core.last() != Some(&word) {
            core.push(word);
        }
    }
    while core.first().is_some_and(|word| FILLERS.contains(word)) {
        core.remove(0);
    }
    while core.last().is_some_and(|word| FILLERS.contains(word)) {
        core.pop();
    }
    if core.is_empty() || core.len() > MOST_WORDS || core.iter().any(|word| NEGATIONS.contains(word)) {
        return None;
    }
    Some(core)
}

/// Whether the words, whole, are one of the phrases.
fn is_one_of(core: &[&str], phrases: &[&str]) -> bool {
    phrases.iter().any(|phrase| {
        let phrase = words(phrase);
        phrase.len() == core.len() && phrase.iter().zip(core).all(|(a, b)| a == b)
    })
}

/// Revocation can name the share itself. Require a complete object so
/// discussion of sharing files or another person's screen remains talk.
fn ends_share(turn: &[&str]) -> bool {
    match turn {
        ["stop" | "end", "sharing"] => true,
        ["stop" | "end", "sharing" | "showing", "my" | "the", "screen" | "window"] => true,
        ["stop" | "end", "screen" | "window", "sharing" | "share"] => true,
        ["stop" | "end", "the", "screen" | "window", "share"] => true,
        ["останови" | "прекрати" | "заверши" | "отключи", "показ" | "демонстрацию" | "трансляцию", "экрана" | "окна"] => true,
        ["перестань" | "прекрати" | "хватит", "показывать", "экран" | "окно"] => true,
        _ => false,
    }
}

/// What the words ask of the screen, or `None` when they are not for it.
pub(super) fn classify(words: &[String]) -> Option<Intent> {
    // These cancellations contain a negation themselves. Match the entire
    // utterance before the general guard against negated commands.
    if matches!(words.join(" ").as_str(), "не надо" | "нет отмени" | "нет отмена" | "never mind" | "no cancel" | "no cancel that") {
        return Some(Intent::Stop);
    }
    let core = core(words)?;
    // Courtesy may occur inside a complete clause. Keep the original
    // words for the proposal grammar so it cannot acquire new approvals.
    let interruption: Vec<_> = core.iter().copied().filter(|w| !matches!(*w, "please" | "пожалуйста")).collect();
    if ends_share(&interruption) || is_one_of(&interruption, STOP) {
        return Some(Intent::Stop);
    }
    // A partial interruption must still hold the window immediately. Only the final
    // utterance distinguishes a temporary hold from a request to revoke access.
    if is_one_of(&interruption, &["wait a moment", "погоди минутку", "pause", "hang on", "wait a second", "секунду", "погоди ка", "подожди", "погоди", "поставь на паузу", "пауза", "wait", "hold on", "pause control"]) {
        return Some(Intent::Pause);
    }
    if let Some(intent) = super::directives::parse(&interruption) {
        return Some(intent);
    }
    if is_one_of(&core, SHOW_ERROR) {
        return Some(Intent::ShowError);
    }
    if is_one_of(&core, RESUME) {
        return Some(Intent::Resume);
    }
    if is_one_of(&core, REPLAY_ALONE) {
        return Some(Intent::ReplayAlone);
    }
    if is_one_of(&core, REPLAY_FRESH) {
        return Some(Intent::ReplayFresh);
    }
    if is_one_of(&core, DO_IT) {
        return Some(Intent::DoIt);
    }
    None
}

/// A recognizer can revise a stop into a longer sentence. While input is
/// outstanding, hold it reversibly and leave revocation to the final turn.
pub(super) fn should_hold(words: &[String], active_step: bool) -> bool {
    match classify(words) {
        Some(Intent::Stop) => active_step,
        Some(Intent::Pause) => true,
        _ => !may_become_a_command(words),
    }
}

/// Whether partial words may still turn into one of the phrases: what is said so far is the start of one, with the last word perhaps cut short, or it is a phrase with only
/// politeness after it. What can still be a command is not yet a clarification, so nothing is held back for it until it is said whole. Nothing said yet (or only politeness)
/// may still become one; a word that turns the phrase round, or words that start no phrase, cannot.
pub(super) fn may_become_a_command(heard: &[String]) -> bool {
    let mut said: Vec<&str> = Vec::new();
    for word in heard.iter().map(String::as_str) {
        if said.last() != Some(&word) {
            said.push(word);
        }
    }
    while said.first().is_some_and(|word| FILLERS.contains(word)) {
        said.remove(0);
    }
    if said.is_empty() {
        return true;
    }
    if said.iter().any(|word| NEGATIONS.contains(word)) {
        return false;
    }
    [STOP, SHOW_ERROR, RESUME, REPLAY_ALONE, REPLAY_FRESH, DO_IT].iter().flat_map(|phrases| phrases.iter()).any(|phrase| starts(&said, &words(phrase)))
}

/// Whether `said` is the start of `phrase`, or the whole of it and then only politeness (cut short or not).
fn starts(said: &[&str], phrase: &[String]) -> bool {
    if said.len() > phrase.len() {
        let (head, tail) = said.split_at(phrase.len());
        return head.iter().zip(phrase).all(|(a, b)| *a == b.as_str()) && tail.iter().all(|word| FILLERS.iter().any(|filler| filler.starts_with(word)));
    }
    let last = said.len() - 1;
    said.iter().zip(phrase).enumerate().all(|(at, (a, b))| if at == last { b.starts_with(a) } else { *a == b.as_str() })
}
