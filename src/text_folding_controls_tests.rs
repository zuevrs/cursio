//! What becomes of a name or a title that somebody else wrote, at the place where it enters: a tab's name, a title that a program sets, the name
//! of a pane, a task's name, a session's title, a line that a plugin's folder says. The entry is held against one list of the characters that are
//! not for the eye or that act (a line feed, an escape, a NUL, a next line, a line separator, an override that turns the text round, an isolate, a
//! zero width space, a joiner, a mark of the byte order, a tag character), and what is left in what it gives is told by the class of each
//! character that is left. Each entry has its own list of what it leaves, and a character that comes or goes without the list being told is a change
//! of what a person sees. Nothing here draws: the drawing takes what the entry gives.
use crate::graphemes::is_unseen;
use crate::wire::is_turning;

/// A text that is hostile in one way, and its name.
const HOSTILE: &[(&str, &str)] = &[
    ("a line feed", "build\nrm -rf /"),
    ("a carriage return", "done\rEVIL"),
    ("an escape and a colour", "build\u{1b}[31m red"),
    ("an OSC that sets a title", "x\u{1b}]0;evil\u{7}y"),
    ("a NUL", "build\0done"),
    ("a delete and a C1 control", "a\u{7f}b\u{9b}c"),
    ("a next line", "a\u{85}b"),
    ("a line separator", "a\u{2028}b"),
    ("a paragraph separator", "a\u{2029}b"),
    ("an override", "\u{202e}gpj.txt"),
    ("an isolate", "a\u{2066}b\u{2069}c"),
    ("an arabic letter mark", "a\u{61c}b"),
    ("a zero width space", "he\u{200b}llo"),
    ("a zero width joiner in a family", "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}"),
    ("a zero width non-joiner in a Persian word", "\u{645}\u{6cc}\u{200c}\u{62e}\u{648}\u{627}\u{647}\u{645}"),
    ("a word joiner", "a\u{2060}b"),
    ("a byte order mark", "\u{feff}name"),
    ("a tag character", "a\u{e0041}b"),
    ("a soft hyphen", "a\u{ad}b"),
    ("blanks and unseen only", " \u{200b}\u{feff} "),
];

/// The classes of what is left in a text: the names of the kinds of character, once each, in a fixed order.
fn left_in(text: &str) -> Vec<&'static str> {
    let mut left = Vec::new();
    let mut note = |name: &'static str, on: bool| {
        if on && !left.contains(&name) {
            left.push(name);
        }
    };
    for ch in text.chars() {
        note("control", ch.is_control());
        note("line separator", matches!(ch, '\u{2028}' | '\u{2029}'));
        note("turning", is_turning(ch));
        note("unseen", is_unseen(ch) && !is_turning(ch));
        note("tag", ('\u{e0000}'..='\u{e007f}').contains(&ch));
        note("soft hyphen", ch == '\u{ad}');
        note("blank that is not a space", ch.is_whitespace() && ch != ' ' && !matches!(ch, '\u{2028}' | '\u{2029}') && !ch.is_control());
    }
    left.sort_unstable();
    left
}

/// Runs an entry over the list: what is left in each text it gives, told by class, must be what `allowed` says (the classes that it leaves
/// anywhere, and nothing else). Prints the row of the entry.
fn hold(entry: &str, allowed: &[&str], gives: impl Fn(&str) -> Option<String>) {
    let mut left: Vec<&'static str> = Vec::new();
    for (what, text) in HOSTILE {
        let Some(out) = gives(text) else { continue };
        for class in left_in(&out) {
            if !left.contains(&class) {
                left.push(class);
            }
        }
        println!("FOLDING controls | {entry} | {what} | {out:?}");
    }
    left.sort_unstable();
    let mut allowed: Vec<&str> = allowed.to_vec();
    allowed.sort_unstable();
    println!("FOLDING controls | {entry} | what is left | {left:?}");
    assert_eq!(left, allowed, "{entry}: the classes of character that it leaves in a name");
}

#[cfg(feature = "gui")]
#[test]
fn the_name_of_a_tab_and_the_title_of_a_program_leave_only_what_is_for_the_eye_but_for_the_tags_and_the_soft_hyphen() {
    // Left: what `graphemes::is_unseen` does not name (a tag character, a soft hyphen), and the joiners that hold two letters or two emoji together (`graphemes::without_unseen_keeping_joiners`: the
    // half-space of a Persian word, the family). Mended to the new fact (b4904, rule 8): every joiner went, so a family of emoji was four people and the Persian word another word.
    hold("tab name", &["soft hyphen", "tag", "unseen"], crate::tabs::clean_name);
    hold("program title", &["soft hyphen", "tag", "unseen"], crate::tabs::clean_title);
}

#[test]
fn the_name_of_a_pane_and_what_an_agent_says_of_itself_leave_the_joiners_and_the_zero_width_marks_that_they_do_not_name() {
    // Left: all that is not a control, a blank or one of the nine that turn the text round.
    let left = ["soft hyphen", "tag", "unseen"];
    hold("pane name", &left, crate::wire::tidy_name);
    hold("agent message", &left, crate::wire::tidy_message);
    hold("agent task", &left, crate::wire::tidy_task);
    hold("agent name", &left, crate::wire::tidy_name_of_agent);
}

#[test]
fn the_name_of_a_task_is_refused_whole_for_a_control_or_a_mark_that_is_not_for_the_eye() {
    // An `Err` leaves nothing; what is accepted may still have a tag character or a soft hyphen in it. A control that is a blank (a tab, a new
    // line, the next-line mark) is turned into a dash like a space, and every other one, and each mark that is not for the eye, refuses the name.
    hold("task name", &["soft hyphen", "tag"], |text| crate::worktree::tidy_name(text).ok());
    for (what, text) in HOSTILE {
        let refused = crate::worktree::tidy_name(text).is_err();
        let has = text.chars().any(|ch| (ch.is_control() && !ch.is_whitespace()) || is_unseen(ch));
        assert!(!has || refused, "{what}: {text:?} was taken as a task's name");
    }
}

#[test]
fn the_title_of_a_session_leaves_the_zero_width_marks_that_it_does_not_name_but_no_control_or_override() {
    // Left: the joiners, the zero width space and the mark of the byte order, which a title that is read can have, and a tag character.
    hold("session title", &["soft hyphen", "tag", "unseen"], crate::sessions::title_of);
}

#[test]
fn a_line_of_what_a_plugin_says_leaves_only_what_is_for_the_eye_but_for_the_tags_and_the_soft_hyphen() {
    hold("plugin line", &["soft hyphen", "tag"], |text| Some(crate::plugin_proto::shown(text, 300)));
}

/// File names that act or deceive, which a disk keeps whole.
const HOSTILE_FILE_NAMES: &[&str] =
    &["evil\u{202e}gpj.exe", "tab\there", "zero\u{200b}width", "line\u{2028}break", "esc\u{1b}[31mred", "isolate\u{2066}x\u{2069}", "bom\u{feff}name"];

#[test]
fn the_name_of_a_file_with_a_control_or_an_override_in_it_reaches_the_tree_as_the_disk_gave_it() {
    // The listing gives the name as the disk has it, so that what is acted on (opened, staged, renamed) is the file that is there. The Files tree draws it through
    // `graphemes::on_one_line` (`files_list.rs`, `TreeItem::new`): a control is a sign, and a mark that turns the text round is left out of what is drawn.
    let scratch = crate::testkit::scratch::Scratch::new("text-folding-raw-names");
    let dir = scratch.create().to_path_buf();
    let made: Vec<&str> = HOSTILE_FILE_NAMES.iter().copied().filter(|name| std::fs::write(dir.join(name), b"x").is_ok()).collect();
    assert!(made.len() >= 3, "the disk takes most of the names: {made:?}");
    let listed: Vec<String> = crate::disk::list(&dir).entries.into_iter().map(|entry| entry.name).collect();
    println!("FOLDING controls | files tree | {listed:?}");
    for name in &made {
        assert!(listed.iter().any(|one| one == name), "{name:?} is given to the tree as the disk has it: {listed:?}");
    }
}

/// A Persian name with a half-space (U+200C) between its two words, as it is typed.
const PERSIAN: &str = "\u{645}\u{6cc}\u{200c}\u{62e}\u{648}\u{627}\u{647}\u{645}";

#[test]
fn the_same_persian_name_is_kept_by_the_pane_the_session_and_the_tab_and_is_a_blank_in_a_plugin_line() {
    // Mended to the new fact (b4904, rule 8): a tab's name took the half-space out so that the letters joined into another word, as it took the joiners out of a family of emoji, and the
    // pin said it was three different texts. A pane's name, a session's title and a tab's name keep the half-space now; a plugin's line makes it a blank.
    assert_eq!(crate::wire::tidy_name(PERSIAN).as_deref(), Some(PERSIAN));
    assert_eq!(crate::sessions::title_of(PERSIAN).as_deref(), Some(PERSIAN));
    assert_eq!(crate::plugin_proto::shown(PERSIAN, 300), PERSIAN.replace('\u{200c}', " "));
    #[cfg(feature = "gui")]
    {
        assert_eq!(crate::tabs::clean_name(PERSIAN), Some(PERSIAN.to_string()), "the half-space is the word's own");
        let family = "\u{1F468}\u{200d}\u{1F469}\u{200d}\u{1F467}\u{200d}\u{1F466}";
        assert_eq!(crate::tabs::clean_name(family), Some(family.to_string()), "a family of emoji is one picture in a tab's name");
    }
}

#[test]
fn the_name_of_a_task_made_from_decomposed_text_keeps_the_letter_and_the_id_of_an_agent_is_left_as_it_was() {
    // MENDED to the new fact: a task's name is made of the text in the one form (`fold::form`), so `й` as one character and as `и` and a breve are the same word to a reader and
    // one name here. The id of an agent (`catalogue::slug`) is a key that is saved (the order of the agents and the ones that the `+` menu hides), so it is left as it was: a mark is
    // not `is_alphanumeric()`, and a word ends at it.
    assert_eq!(crate::worktree::name_from_prompt("\u{419}\u{43e}\u{434} \u{43d}\u{43e}\u{432}\u{44b}\u{439}").as_deref(), Some("\u{439}\u{43e}\u{434}-\u{43d}\u{43e}\u{432}\u{44b}\u{439}"));
    assert_eq!(
        crate::worktree::name_from_prompt("\u{418}\u{306}\u{43e}\u{434} \u{43d}\u{43e}\u{432}\u{44b}\u{438}\u{306}").as_deref(),
        Some("\u{439}\u{43e}\u{434}-\u{43d}\u{43e}\u{432}\u{44b}\u{439}")
    );
    assert_eq!(crate::catalogue::slug("\u{419}\u{43e}\u{434}"), "\u{439}\u{43e}\u{434}");
    assert_eq!(crate::catalogue::slug("\u{418}\u{306}\u{43e}\u{434}"), "\u{438}-\u{43e}\u{434}");
}
