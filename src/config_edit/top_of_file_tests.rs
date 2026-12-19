//! What stands at the very top of the settings file when its first thing is taken out (`Change::Unset`, a reset for a project or an agent, a corrected word of dictation): a note of the person's and the
//! comments of the template are the file's and not that thing's, so they stay, whether a blank line sets them apart or not; what stands over any other thing still goes with it.

use super::voice_terms::TermEdit;
use super::*;
use crate::config::VoiceTerm;

fn taken_out(text: &str, table: &'static str, key: &'static str) -> String {
    apply(text, &[Change::Unset { table, key }]).expect("the writer takes it out")
}

#[test]
fn the_words_at_the_top_of_the_file_stay_when_its_first_setting_goes_and_go_before_the_next_thing() {
    let setting = |text: &str| taken_out(text, "", "keep_awake");
    let apart = "# the template\n# says what each key does\n\nkeep_awake = \"while_working\"\nshow_status_bar = false\n";
    assert_eq!(setting(apart), "# the template\n# says what each key does\n\nshow_status_bar = false\n", "words that stand apart stay, and no blank line is asked for twice");
    let touching = "# my note\nkeep_awake = \"while_working\"\nshow_status_bar = false\n";
    assert_eq!(setting(touching), "# my note\nshow_status_bar = false\n", "a note over the first setting is the file's too");
    // The next thing may be a table, and keeps what it had over it.
    let table = "# the template\n\nkeep_awake = \"while_working\"\n\n# my fonts\n[font]\nsize = 14\n";
    assert_eq!(setting(table), "# the template\n\n# my fonts\n[font]\nsize = 14\n");
}

#[test]
fn a_table_that_is_first_and_left_empty_leaves_the_words_over_it_too() {
    let text = "# the template\n\n[font]\nsize = 14\n\n[terminal]\nscrollback = 5000\n";
    let after = taken_out(text, "font", "size");
    assert_eq!(after, "# the template\n\n[terminal]\nscrollback = 5000\n");
    assert!(Config::parse(&after).is_ok(), "{after}");
}

#[test]
fn the_words_are_all_that_is_left_of_a_file_whose_only_setting_goes() {
    for (text, table, key) in [
        ("# the template\n\nkeep_awake = \"while_working\"\n", "", "keep_awake"),
        ("# the template\n\n[font]\nsize = 14\n", "font", "size"),
    ] {
        let after = taken_out(text, table, key);
        assert_eq!(after.trim_end(), "# the template", "{text:?}");
        assert!(after.ends_with('\n') && Config::parse(&after).is_ok(), "{after:?}");
    }
    assert_eq!(taken_out("keep_awake = \"while_working\"\n", "", "keep_awake"), "", "a file that had no words has none");
}

#[test]
fn what_stands_over_a_setting_that_is_not_the_first_goes_with_it_as_it_always_did() {
    let text = "theme = \"dark\"\n# about awake\nkeep_awake = \"while_working\"\n\n[font]\nsize = 14\n";
    assert_eq!(taken_out(text, "", "keep_awake"), "theme = \"dark\"\n\n[font]\nsize = 14\n");
    let own = "# the template\n\ntheme = \"dark\"\n\n[font]\nsize = 14\n";
    assert_eq!(taken_out(own, "font", "size"), "# the template\n\ntheme = \"dark\"\n", "the words stay with the setting that stands under them");
    assert_eq!(taken_out("# only a note\n", "", "keep_awake"), "# only a note\n", "a thing that is not there changes nothing");
}

// `[projects."folder"]` makes `projects` a table with no header of its own, and the words at the top of the file stand over the first table in it. They are the file's, as they are for any first thing.

/// A file that is saved with Notepad has CRLF at every line end.
fn with_crlf(text: &str) -> String {
    text.replace('\n', "\r\n")
}

/// The file `text` (said with LF) made to the changes, and the same file with CRLF made to them: the second is the first with CRLF, and both are settings that are read. Gives the first.
fn changed_with_either_line_end(text: &str, changes: &[Change]) -> String {
    let lf = apply(text, changes).expect("the writer makes the change");
    let crlf = apply(&with_crlf(text), changes).expect("the writer makes the change of a file with CRLF");
    assert_eq!(crlf, with_crlf(&lf), "a file with CRLF keeps it");
    assert!(Config::parse(&lf).is_ok(), "{lf}");
    lf
}

fn reset(folder: &str, table: &'static str, key: &'static str) -> Change {
    Change::ResetForProject { folder: folder.to_string(), table, key }
}

#[test]
fn the_words_at_the_top_stay_when_the_first_thing_is_a_table_with_no_header_of_its_own_and_it_goes() {
    // `Unset` of the name `projects` is how this asks for that table to go.
    let text = "# the template\n\n[projects.\"/work/alpha\"]\n# only for this project\ncheckpoints = false\n\n# my fonts\n[font]\nsize = 14\n";
    let after = changed_with_either_line_end(text, &[Change::Unset { table: "", key: "projects" }]);
    assert_eq!(after, "# the template\n\n# my fonts\n[font]\nsize = 14\n", "the words at the top stay, what stood in the table goes with it, and the next table keeps its own words");
    // Where it is not the first thing, what stands over it goes with it, as it always did.
    let text = "# the template\n\ntheme = \"dark\"\n\n# about alpha\n[projects.\"/work/alpha\"]\ncheckpoints = false\n";
    assert_eq!(changed_with_either_line_end(text, &[Change::Unset { table: "", key: "projects" }]), "# the template\n\ntheme = \"dark\"\n");
}

#[test]
fn the_words_at_the_top_go_before_a_next_thing_that_is_a_table_with_no_header_of_its_own() {
    let project = "# the template\n\ntheme = \"dark\"\n\n[projects.\"/work/alpha\"]\ncheckpoints = false\n";
    assert_eq!(changed_with_either_line_end(project, &[Change::Unset { table: "", key: "theme" }]), "# the template\n\n[projects.\"/work/alpha\"]\ncheckpoints = false\n", "a project's table");
    let only_a_table = "# the template\n\ntheme = \"dark\"\n\n[projects.\"/work/alpha\".notifications]\nbell = false\n";
    assert_eq!(changed_with_either_line_end(only_a_table, &[Change::Unset { table: "", key: "theme" }]), "# the template\n\n[projects.\"/work/alpha\".notifications]\nbell = false\n", "a project that has only a table of its own");
}

#[test]
fn the_words_at_the_top_stay_when_the_first_table_of_a_project_is_reset() {
    // The template is only comments; where a project says something its table is made after them, and is the first thing of the file.
    let template = "# the template\n# says what each key does\n";
    let said = apply(template, &[Change::SetForProject { folder: "/work/alpha".to_string(), table: "", key: "checkpoints", value: Setting::Bool(false) }]).expect("the project says it");
    assert!(said.starts_with(template) && said.contains("[projects.\"/work/alpha\"]"), "{said}");
    assert_eq!(changed_with_either_line_end(&said, &[reset("/work/alpha", "", "checkpoints")]), template, "the file is as it was before the project said it");
}

#[test]
fn the_words_at_the_top_and_the_next_table_stay_when_the_first_table_of_a_project_is_reset() {
    let text = "# the template\n\n[projects.\"/work/alpha\"]\n# only for this project\ncheckpoints = false\n\n# my fonts\n[font]\nsize = 14\n\n[terminal]\nscrollback = 5000\n";
    assert_eq!(
        changed_with_either_line_end(text, &[reset("/work/alpha", "", "checkpoints")]),
        "# the template\n\n# my fonts\n[font]\nsize = 14\n\n[terminal]\nscrollback = 5000\n",
        "what stood in the project's table goes with it, and the tables after it are as they were"
    );
    // A project that has only a table of its own.
    let only_a_table = "# the template\n\n[projects.\"/work/alpha\".notifications]\nbell = false\n\n# my fonts\n[font]\nsize = 14\n";
    assert_eq!(changed_with_either_line_end(only_a_table, &[reset("/work/alpha", "notifications", "bell")]), "# the template\n\n# my fonts\n[font]\nsize = 14\n");
}

#[test]
fn the_next_project_keeps_its_own_words_and_gets_the_words_at_the_top_when_the_first_is_reset() {
    let text = "# the template\n\n[projects.\"/work/alpha\"]\ncheckpoints = false\n\n# about beta\n[projects.\"/work/beta\"]\ncheckpoints = true\n";
    assert_eq!(
        changed_with_either_line_end(text, &[reset("/work/alpha", "", "checkpoints")]),
        "# the template\n\n# about beta\n[projects.\"/work/beta\"]\ncheckpoints = true\n",
        "beta is first now, with the words at the top and its own"
    );
    // The second goes: what stands over it goes with it, and the first, with the words at the top, is as it was.
    assert_eq!(changed_with_either_line_end(text, &[reset("/work/beta", "", "checkpoints")]), "# the template\n\n[projects.\"/work/alpha\"]\ncheckpoints = false\n");
}

#[test]
fn what_stands_over_a_project_that_is_not_the_first_thing_goes_with_it_as_it_always_did() {
    let text = "# the template\n\ntheme = \"dark\"\n\n# about alpha\n[projects.\"/work/alpha\"]\ncheckpoints = false\n\n# my fonts\n[font]\nsize = 14\n";
    assert_eq!(changed_with_either_line_end(text, &[reset("/work/alpha", "", "checkpoints")]), "# the template\n\ntheme = \"dark\"\n\n# my fonts\n[font]\nsize = 14\n");
}

#[test]
fn the_words_at_the_top_stay_when_the_first_table_of_an_agent_is_reset() {
    // `[agent_start]` has no header of its own while it holds only the tables of agents, as `[projects]` has none.
    let template = "# the template\n";
    let said = apply(template, &[Change::SetForAgent { agent: "claude", key: "resume", value: Setting::Bool(true) }]).expect("the agent says it");
    assert!(said.starts_with(template) && said.contains("[agent_start.claude]"), "{said}");
    let reset_agent = |text: &str| changed_with_either_line_end(text, &[Change::ResetForAgent { agent: "claude", key: "resume" }]);
    assert_eq!(reset_agent(&said), template, "the file is as it was before the agent said it");
    let first = "# the template\n\n[agent_start.claude]\nresume = true\n\n# my fonts\n[font]\nsize = 14\n";
    assert_eq!(reset_agent(first), "# the template\n\n# my fonts\n[font]\nsize = 14\n", "the next table keeps its own words");
    // Where the table is not the first thing, what stands over it goes with it, as it always did.
    let second = "# the template\n\ntheme = \"dark\"\n\n# about claude\n[agent_start.claude]\nresume = true\n\n# my fonts\n[font]\nsize = 14\n";
    assert_eq!(reset_agent(second), "# the template\n\ntheme = \"dark\"\n\n# my fonts\n[font]\nsize = 14\n");
}

#[test]
fn the_words_at_the_top_stay_when_the_first_table_goes_as_a_key_of_its_parent() {
    // `Unset` of a folder from `projects` takes the first table of the file out before the parent, which is left empty, is looked at.
    let one = "# the template\n\n[projects.\"/work/alpha\"]\ncheckpoints = false\n\n# my fonts\n[font]\nsize = 14\n";
    assert_eq!(changed_with_either_line_end(one, &[Change::Unset { table: "projects", key: "/work/alpha" }]), "# the template\n\n# my fonts\n[font]\nsize = 14\n");
    let two = "# the template\n\n[projects.\"/work/alpha\"]\ncheckpoints = false\n\n# about beta\n[projects.\"/work/beta\"]\ncheckpoints = true\n";
    assert_eq!(
        changed_with_either_line_end(two, &[Change::Unset { table: "projects", key: "/work/alpha" }]),
        "# the template\n\n# about beta\n[projects.\"/work/beta\"]\ncheckpoints = true\n",
        "the second project is first now, with the words at the top and its own"
    );
}

#[test]
fn the_words_at_the_top_stay_when_the_first_project_is_a_windows_folder() {
    // The key of the table is a folder with backslashes, said as a literal string.
    let text = "# the template\n\n[projects.'C:\\Synth1591\\One']\ncheckpoints = false\n\n[font]\nsize = 14\n";
    let want = "# the template\n\n[font]\nsize = 14\n";
    assert_eq!(changed_with_either_line_end(text, &[reset(r"C:\Synth1591\One", "", "checkpoints")]), want, "the way the settings take a project's table out");
    assert_eq!(changed_with_either_line_end(text, &[Change::Unset { table: "", key: "projects" }]), want, "by the name of `projects`");
    assert_eq!(changed_with_either_line_end(text, &[Change::Unset { table: "projects", key: r"C:\Synth1591\One" }]), want, "as a key of its parent");
}

#[test]
fn a_reset_that_leaves_the_first_table_of_a_project_changes_that_key_only_and_one_that_finds_nothing_changes_nothing() {
    let text = "# the template\n\n[projects.\"/work/alpha\"]\ncheckpoints = false\nchat_tools = \"none\"\n";
    assert_eq!(changed_with_either_line_end(text, &[reset("/work/alpha", "", "checkpoints")]), "# the template\n\n[projects.\"/work/alpha\"]\nchat_tools = \"none\"\n");
    assert_eq!(changed_with_either_line_end(text, &[reset("/work/alpha", "", "worktree_idle_days")]), text, "a key that is not there");
    assert_eq!(changed_with_either_line_end(text, &[reset("/work/gamma", "", "checkpoints")]), text, "a project that is not there");
}

fn word(heard: &str, text: &str) -> VoiceTerm {
    VoiceTerm { heard: heard.to_string(), text: text.to_string(), project: None, machine: None }
}

/// The entry for these words taken out of the corrected words, as the Settings page asks for it.
fn taken_word(heard: &str) -> Change {
    Change::VoiceTerm(TermEdit::Remove(word(heard, "")))
}

#[test]
fn the_words_at_the_top_stay_when_the_first_corrected_word_is_taken_out_of_a_file_that_was_only_comments() {
    // The template is only comments; the first word that is kept is made after them, and is the first thing of the file.
    let template = "# the template\n# says what each key does\n";
    let kept = apply(template, &[Change::VoiceTerm(TermEdit::Add(word("курсио", "Cursio")))]).expect("the word is kept");
    assert!(kept.starts_with(template) && kept.contains("[[voice_term]]"), "{kept}");
    assert_eq!(changed_with_either_line_end(&kept, &[taken_word("курсио")]), template, "the file is as it was before the word was kept");
    // A note that touches the first entry is the file's too, and a file that had no words has none.
    let note = "# my note\n[[voice_term]]\nheard = \"курсио\"\ntext = \"Cursio\"\n";
    assert_eq!(changed_with_either_line_end(note, &[taken_word("курсио")]), "# my note\n");
    assert_eq!(changed_with_either_line_end("[[voice_term]]\nheard = \"курсио\"\ntext = \"Cursio\"\n", &[taken_word("курсио")]), "");
}

#[test]
fn the_words_at_the_top_go_before_the_next_entry_and_what_stands_over_an_entry_that_is_not_first_goes_with_it() {
    let text = "# the template\n\n[[voice_term]]\nheard = \"курсио\"\ntext = \"Cursio\"\n\n# about cursor\n[[voice_term]]\nheard = \"курсор\"\ntext = \"Cursor\"\n";
    assert_eq!(
        changed_with_either_line_end(text, &[taken_word("курсио")]),
        "# the template\n\n# about cursor\n[[voice_term]]\nheard = \"курсор\"\ntext = \"Cursor\"\n",
        "the next entry is first now, with the words at the top and its own"
    );
    assert_eq!(changed_with_either_line_end(text, &[taken_word("курсор")]), "# the template\n\n[[voice_term]]\nheard = \"курсио\"\ntext = \"Cursio\"\n");
    // Where something else is first, the words stay with it, and what stood over the entry goes with the entry.
    let under = "# the template\n\ntheme = \"dark\"\n\n# about cursio\n[[voice_term]]\nheard = \"курсио\"\ntext = \"Cursio\"\n\n[font]\nsize = 14\n";
    assert_eq!(changed_with_either_line_end(under, &[taken_word("курсио")]), "# the template\n\ntheme = \"dark\"\n\n[font]\nsize = 14\n");
}

#[test]
fn a_corrected_word_that_is_changed_or_added_leaves_the_words_at_the_top_where_they_are() {
    let text = "# the template\n\n[[voice_term]]\nheard = \"курсио\"\ntext = \"Cursio\"\n";
    let edit = TermEdit::Replace { was: word("курсио", "Cursio"), now: word("курсио", "Cursio IDE") };
    let edited = changed_with_either_line_end(text, &[Change::VoiceTerm(edit)]);
    assert!(edited.starts_with("# the template\n\n[[voice_term]]\n") && edited.contains("\"Cursio IDE\"") && !edited.contains("\"Cursio\""), "{edited}");
    let more = changed_with_either_line_end(text, &[Change::VoiceTerm(TermEdit::Add(word("курсор", "Cursor")))]);
    assert!(more.starts_with(text) && more.contains("\"курсор\""), "{more}");
}

// A list of tables that the settings take an entry out of (`Change::RemoveEntry`: the computers, the forwards, the agents of the person and the profiles) is as likely to hold the first thing of the file as
// the corrected words are, and what stands at the top is the file's in the same way.

/// The file `text` with the entry that `pick` takes out gone, said with LF and with CRLF (`changed_with_either_line_end`).
fn forgotten(text: &str, pick: Pick) -> String {
    changed_with_either_line_end(text, &pick.changes())
}

#[test]
fn the_words_at_the_top_stay_when_the_first_computer_is_forgotten_and_go_before_the_next_one() {
    let text = "# my computers\n\n[[machine]]\nname = \"box\"\nhost = \"me@box\"\n\n# the lab\n[[machine]]\nname = \"lab\"\nhost = \"me@lab\"\n";
    assert_eq!(
        forgotten(text, Pick::ForgetMachine("box".into())),
        "# my computers\n\n# the lab\n[[machine]]\nname = \"lab\"\nhost = \"me@lab\"\n",
        "the next computer is first now, with the words at the top and its own"
    );
    assert_eq!(forgotten(text, Pick::ForgetMachine("lab".into())), "# my computers\n\n[[machine]]\nname = \"box\"\nhost = \"me@box\"\n", "what stood over the second goes with it");
    assert_eq!(forgotten(text, Pick::ForgetMachine("nobody".into())), text, "a computer that is not there changes nothing");
}

#[test]
fn the_words_at_the_top_stay_when_what_leads_to_a_forgotten_computer_is_the_first_thing_of_the_file() {
    // A computer goes with its forwards and the corrected words of its projects, which may be the first thing of the file: each is taken out in its turn, and the words stay through all of them.
    let ports = "# my ports\n\n[[forward]]\nmachine = \"box\"\nlocal = 4000\n\n[[machine]]\nname = \"box\"\nhost = \"me@box\"\n\n[[machine]]\nname = \"lab\"\nhost = \"me@lab\"\n";
    assert_eq!(forgotten(ports, Pick::ForgetMachine("box".into())), "# my ports\n\n[[machine]]\nname = \"lab\"\nhost = \"me@lab\"\n");
    let words = "# my settings\n\n[[voice_term]]\nheard = \"бокс\"\ntext = \"Box\"\nproject = \"/w/app\"\nmachine = \"box\"\n\n[[machine]]\nname = \"box\"\nhost = \"me@box\"\n";
    assert_eq!(forgotten(words, Pick::ForgetMachine("box".into())), "# my settings\n", "nothing is left of the file but the words that stood at its top");
}

#[test]
fn the_words_at_the_top_stay_when_the_first_forward_is_taken_out() {
    let text = "# my ports\n\n[[forward]]\nmachine = \"box\"\nlocal = 4000\n\n# docs\n[[forward]]\nmachine = \"box\"\nlocal = 4100\nlabel = \"docs\"\n\n[[machine]]\nname = \"box\"\nhost = \"me@box\"\n";
    assert_eq!(
        forgotten(text, Pick::ForgetForward("box:4000".into())),
        "# my ports\n\n# docs\n[[forward]]\nmachine = \"box\"\nlocal = 4100\nlabel = \"docs\"\n\n[[machine]]\nname = \"box\"\nhost = \"me@box\"\n",
        "the next forward is first now, with the words at the top and its own"
    );
    assert_eq!(
        forgotten(text, Pick::ForgetForward("box:4100".into())),
        "# my ports\n\n[[forward]]\nmachine = \"box\"\nlocal = 4000\n\n[[machine]]\nname = \"box\"\nhost = \"me@box\"\n",
        "what stood over the second goes with it, and the words at the top stay where they were"
    );
}

#[test]
fn the_words_at_the_top_stay_when_the_first_agent_of_the_person_goes() {
    let text = "# my agents\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n\n# the other\n[[agents]]\nname = \"other\"\ncommand = \"other --go\"\n";
    assert_eq!(forgotten(text, Pick::ForgetAgent("mine".into())), "# my agents\n\n# the other\n[[agents]]\nname = \"other\"\ncommand = \"other --go\"\n");
    assert_eq!(forgotten(text, Pick::ForgetAgent("other".into())), "# my agents\n\n[[agents]]\nname = \"mine\"\ncommand = \"mine --go\"\n");
    // An agent that speaks the protocol is the first and only thing of a file that begins with the words of the template: the words are all that is left when it goes.
    let acp = "# the template\n\n[[acp_agent]]\nname = \"Helper\"\ncommand = \"helper\"\nargs = [\"--acp\"]\n";
    assert_eq!(forgotten(acp, Pick::ForgetAcpAgent("Helper".into())), "# the template\n");
}

#[test]
fn the_words_at_the_top_stay_when_the_first_profile_goes_and_nothing_else_is_lost() {
    let text = "# my profiles\n\n[[profile]]\nname = \"Review\"\nagent = \"claude\"\n\n# fast\n[[profile]]\nname = \"Quick fix\"\nagent = \"codex\"\n";
    assert_eq!(forgotten(text, Pick::ForgetProfile("Review".into())), "# my profiles\n\n# fast\n[[profile]]\nname = \"Quick fix\"\nagent = \"codex\"\n");
    assert_eq!(forgotten(text, Pick::ForgetProfile("Quick fix".into())), "# my profiles\n\n[[profile]]\nname = \"Review\"\nagent = \"claude\"\n");
    // The last entry takes its list with it, and a note that touched it is the file's too.
    assert_eq!(forgotten("# my note\n[[profile]]\nname = \"Review\"\nagent = \"claude\"\n", Pick::ForgetProfile("Review".into())), "# my note\n");
    assert_eq!(forgotten("[[profile]]\nname = \"Review\"\nagent = \"claude\"\n", Pick::ForgetProfile("Review".into())), "", "a file that had no words has none");
    // Where something else is first, the words stay with it and what stood over the entry goes with the entry, as it always did.
    let under = "# the template\n\ntheme = \"dark\"\n\n# about review\n[[profile]]\nname = \"Review\"\nagent = \"claude\"\n\n[font]\nsize = 14\n";
    assert_eq!(forgotten(under, Pick::ForgetProfile("Review".into())), "# the template\n\ntheme = \"dark\"\n\n[font]\nsize = 14\n");
    assert_eq!(forgotten(under, Pick::ForgetProfile("Nobody".into())), under, "a profile that is not there changes nothing");
}
