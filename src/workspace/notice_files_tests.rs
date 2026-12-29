//! The notices of more files that name the computer that the program is on. A PC is told `this PC` where a Mac is told `this Mac` (`this_computer`), and a notice that types the
//! Mac's word is read by a PC as it stands: a link to a session that this computer does not have, a window of another computer that has no list of recent paths to give, and the
//! card of a sign-in that has no other agent to go on with. The files that `os_words::tests` reads are the first of them; these are the rest.

/// The files of these notices, each as the program has it.
fn files_text() -> [(&'static str, &'static str); 4] {
    [
        ("src/workspace/thread_link.rs", include_str!("thread_link.rs")),
        ("src/workspace/recent_path_list.rs", crate::testkit::tree::read("src/workspace/recent_path_list.rs")),
        ("src/workspace/go_to_directory.rs", include_str!("go_to_directory.rs")),
        ("src/chat_ui/ask_card.rs", crate::testkit::tree::read("src/chat_ui/ask_card.rs")),
    ]
}

/// A notice of these files that says `this Mac` says it through `this_computer` (`in_a_sentence`, and `in_a_list` where the word begins a sentence), and no line of them types the
/// Mac's word. The tests of these files are in files of their own, so the whole of each is what the program says; a comment is not what a notice says, and each file says the
/// computer through the word at least once, so that a notice that was taken out of one is found out.
#[test]
fn the_notices_of_these_files_that_name_this_computer_say_it_through_the_one_word_and_type_no_mac_of_their_own() {
    let mut problems = Vec::new();
    for (name, text) in files_text() {
        let mut through_the_word = 0;
        for (at, line) in text.lines().enumerate() {
            let line = line.trim_start();
            if line.starts_with("//") {
                continue;
            }
            let said = line.split("//").next().unwrap_or(line);
            if said.contains("in_a_sentence()") || said.contains("in_a_list()") {
                through_the_word += 1;
            }
            if said.contains("this Mac") || said.contains("This Mac") || said.contains("your Mac") {
                problems.push(format!("{name}:{}: the Mac's word is typed in a notice: {line}", at + 1));
            }
        }
        if through_the_word == 0 {
            problems.push(format!("{name}: no line says the computer through `this_computer`: the part that is read has no notice that names it, or the notice does not say it"));
        }
    }
    assert!(problems.is_empty(), "a PC reads these as a Mac's: say the computer through `crate::this_computer::in_a_sentence()` (`in_a_list()` at the head of a sentence):\n{}", problems.join("\n"));
}
