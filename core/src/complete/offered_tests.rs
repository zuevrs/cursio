//! What Tab offers is typed into a shell, and is made of what a folder, a repository and a shell say: a name that a shell reads as more than a name, a list that is
//! long, a link that leads back, a shell that goes on talking. None of them may make the line that is typed say more than the name, or make the asking last for as long
//! as the input is long.

use super::*;
use crate::testkit::odd::Odd;

fn words_of(list: &[Candidate]) -> Vec<&str> {
    list.iter().map(|candidate| candidate.word.as_str()).collect()
}

#[test]
fn what_the_script_says_has_no_control_character_in_a_word_and_none_in_a_note() {
    let said = "ok\tfine\t\t-default-\t\n\
        bad\u{1b}[2Jname\tnote\t\t-default-\t\n\
        carriage\rreturn\tnote\t\t\t\n\
        noted\tmade\u{1b}[31mred\u{7}\t\t\t\n";
    let found = parse(said);
    assert_eq!(words_of(&found), ["ok", "noted"], "a name with an escape or a carriage return in it is not offered");
    assert_eq!(found[1].note, "made [31mred");
}

#[test]
fn a_name_is_quoted_against_everything_that_a_shell_reads_as_more_than_the_name() {
    for (name, quoted) in [
        ("file[1].txt", "file\\[1\\].txt"),
        ("*", "\\*"),
        ("what?", "what\\?"),
        ("a>b", "a\\>b"),
        ("a<b", "a\\<b"),
        ("{a,b}", "\\{a,b\\}"),
        ("!!", "\\!\\!"),
        ("a^b", "a\\^b"),
        ("#note", "\\#note"),
        ("~user", "\\~user"),
        ("=cmd", "\\=cmd"),
        ("two words", "two\\ words"),
        // What is only a letter in the middle of a word is left as it is.
        ("a=b", "a=b"),
        ("file.txt~", "file.txt~"),
        ("a#b", "a#b"),
        ("100%", "100%"),
        ("plain-name_1.txt", "plain-name_1.txt"),
    ] {
        assert_eq!(escape_shell_word(name), quoted, "{name}");
        assert_eq!(unescaped(&escape_shell_word(name)), name, "{name} comes back as it was");
    }
}

#[test]
fn a_file_whose_name_has_the_marks_that_a_shell_reads_is_offered_with_each_one_quoted() {
    let odd = Odd::new("complete-awkward");
    odd.awkward(odd.path(), "x");
    let offered = complete_in_process_with(odd.path(), "ls a", None, Some(odd.path()), Some(""));
    assert_eq!(words_of(&offered), ["a\\ \\[1\\]\\ #2\\ %3\\ \\&\\ \\^4\\ \\!5\\ \\$6\\ \\`7.txt"]);
}

#[test]
fn a_list_of_sixty_thousand_words_is_arranged_in_the_time_of_a_list_and_not_of_its_square() {
    // A folder of this many files: each word was looked for among all that came before it, a billion and a half looks in all.
    let found: Vec<Candidate> = (0..60_000).map(|number| Candidate::new(&format!("name-{number:05}"), "")).collect();
    let began = Instant::now();
    let arranged = arrange(found);
    let took = began.elapsed();
    assert_eq!(arranged.len(), LIMIT);
    assert_eq!(arranged[0].word, "name-00000");
    assert!(took < crate::testkit::slack_for(Duration::from_secs(3)), "{took:?} for 60,000 words");
}

#[test]
fn a_link_among_the_refs_of_a_repository_is_not_walked_into() {
    let odd = Odd::new("complete-refs-link");
    let refs = odd.path().join(".git").join("refs");
    let heads = refs.join("heads");
    std::fs::create_dir_all(&heads).unwrap();
    std::fs::write(heads.join("main"), "0000\n").unwrap();
    // A link in `heads` to the folder above it: a walk that follows it finds `heads` again, and a name for every turn that it takes.
    if !odd.link(&refs, &heads.join("up")) {
        return;
    }
    let found = git_refs_in(odd.path());
    assert_eq!(words_of(&found), ["main"]);
}

#[test]
fn a_shell_that_goes_on_talking_is_not_read_to_the_end_of_what_it_says() {
    // More than is read is no answer. The stream is finite here (64 MB), so that a read without a bound ends too.
    assert!(read_at_most(std::io::repeat(b'x').take(64 << 20), MOST_OUTPUT).is_empty());
    assert_eq!(read_at_most(&b"words\n"[..], MOST_OUTPUT), b"words\n");
    let exact = vec![b'y'; 1000];
    assert_eq!(read_at_most(&exact[..], 1000), exact);
    assert!(read_at_most(&vec![b'z'; 1001][..], 1000).is_empty());
}
