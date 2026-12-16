//! Where a plain reference begins and ends, and that the words round it keep their sense once it is written as a link. The link puts a bracket where the first letter of the
//! reference was and a parenthesis after its last digit: the words beside it keep their bytes, and these tests ask that they keep their meaning too. The Markdown library reads the
//! words before and after (`reading`), and the two readings must be the same but for the anchors of GitHub's pages.
//!
//! The tables are of templates. `$R` is a reference in plain text that GitHub has answered for, and `$C` is the same reference where it must stay as it was written (in code, in a
//! link, or touching a word that it would join). A template is said as it stands and must come back with each `$R` written as its link and each `$C` untouched.

use super::*;
use crate::chat_ui::issue_chip::{Known, Standing};

/// How the Markdown library reads `words`, as HTML, with the anchors of GitHub's pages taken out: a reference that is written as a link reads as the words it was, and a link that
/// stood there already goes the same way on both sides.
fn reading(words: &str) -> String {
    let mut options = markdown::Options::gfm();
    options.parse.constructs.math_text = true;
    options.parse.constructs.math_flow = true;
    let mut html = markdown::to_html_with_options(words, &options).unwrap_or_default();
    while let Some(open) = html.find("<a href=\"https://github.com/") {
        let close = html[open..].find("\">").map_or(html.len(), |end| open + end + 2);
        html.replace_range(open..close, "");
    }
    html.replace("</a>", "")
}

/// A reference that GitHub has answered for (an issue of `owner/widgets`), with the link that it is written as.
struct Answered {
    words: String,
    link: String,
}

impl Answered {
    /// Records the answer. Each test has an owner of its own: the cache is the process's.
    fn new(owner: &str, number: u64) -> Answered {
        let each = Ref { owner: owner.into(), repo: "widgets".into(), number, pull: false };
        issue_chip::remember(&each, Known { pull: false, title: "A title".into(), standing: Standing::Open });
        let words = format!("{owner}/widgets#{number}");
        Answered { link: format!("[{words}](https://github.com/{owner}/widgets/issues/{number})"), words }
    }

    /// The template as it is said: the reference at each mark.
    fn put(&self, template: &str) -> String {
        template.replace("$R", &self.words).replace("$C", &self.words)
    }

    /// The template as it must come back: the link at `$R`, the words as they were at `$C`.
    fn linked(&self, template: &str) -> String {
        template.replace("$R", &self.link).replace("$C", &self.words)
    }

    /// The template as it would come back if every reference in it were written as a link.
    fn every(&self, template: &str) -> String {
        template.replace("$R", &self.link).replace("$C", &self.link)
    }

    /// Each template comes back as `linked` says, with the words round the references read as before, and the references that are asked for are the ones at `$R`.
    fn check(&self, templates: &[&str]) {
        for template in templates {
            let words = self.put(template);
            let said = given(&words);
            let want = self.linked(template);
            assert_eq!(said, want, "{template:?}");
            if want == words {
                assert!(matches!(said, Cow::Borrowed(_)), "words with nothing to change are the very string: {template:?}");
            }
            assert_eq!(reading(&said), reading(&words), "the words round the reference are read another way once it is a link: {template:?}");
            assert_eq!(refs_at(&words).len(), template.matches("$R").count(), "the asking and the drawing take one decision: {template:?}");
        }
    }
}

#[test]
fn a_candidate_is_exactly_the_bytes_of_the_reference_whatever_stands_beside_it() {
    let words = "\u{e9} a/b#12\u{2014}(c-d/e_f.g#3) \u{65e5}\u{672c} h/i#4\u{3002}";
    let found: Vec<(&str, u64)> = candidates(words).into_iter().map(|(at, each)| (&words[at], each.number)).collect();
    assert_eq!(found, [("a/b#12", 12), ("c-d/e_f.g#3", 3), ("h/i#4", 4)]);
}

#[test]
fn a_reference_is_a_link_wherever_a_blank_a_bracket_a_quote_or_a_stop_is_round_it() {
    Answered::new("bound-a", 4).check(&[
        "$R",
        "see $R now",
        "($R)",
        "[$R]",
        "{$R}",
        "\"$R\"",
        "'$R'",
        "$R.",
        "$R,",
        "$R:",
        "$R;",
        "$R!",
        "$R?",
        "$R...",
        "$R\n$R",
        "- $R",
        "1. $R",
        "> $R",
        "# $R",
    ]);
}

#[test]
fn emphasis_that_wraps_a_reference_is_kept_and_the_reference_is_a_link_inside_it() {
    Answered::new("bound-b", 5).check(&[
        "*$R*",
        "**$R**",
        "~~$R~~",
        "_$R",
        "$R*",
        "$R**",
        "$R~~",
        "(*$R*)",
        "x *$R* y",
        "*x $R* y",
        "**x $R**.",
        "*$R*.",
        "*$R*,",
        "foo*bar* $R",
        "\u{201c}**$R**\u{201d}",
    ]);
}

#[test]
fn a_mark_of_emphasis_that_a_word_touches_does_not_open_a_reference() {
    let it = Answered::new("bound-c", 6);
    // Written as a link, these are read another way: the mark that stood inside a word has a bracket beside it now, and pairs with the mark at the other end.
    let changed = ["x*$C*", "x**$C**", "x~~$C~~", "e*$C*e", "foo*$C bar*", "_my_$C", "_a_b_$C", "x*$C*y*"];
    // These are read as they were either way: it is only that a word goes on through the mark.
    let same = ["my_$C", "snake_case_$C", "foo__$C", "x*$C", "2*$C", "x~$C", "x**$C", "*x*$C", "**x**$C", "~~x~~$C"];
    it.check(&[changed.as_slice(), same.as_slice()].concat());
    for template in changed {
        assert_ne!(reading(&it.every(template)), reading(&it.put(template)), "a link would change what the words say: {template:?}");
    }
}

#[test]
fn a_mark_of_emphasis_that_a_word_follows_does_not_close_a_reference() {
    let it = Answered::new("bound-d", 7);
    let changed = ["*$C*x", "*x $C*y", "**x $C**y", "**$C**x", "*$C*e"];
    let same = ["$C*x", "$C~x", "$C**x", "$C*_x", "$C~~x"];
    it.check(&[changed.as_slice(), same.as_slice()].concat());
    for template in changed {
        assert_ne!(reading(&it.every(template)), reading(&it.put(template)), "a link would change what the words say: {template:?}");
    }
}

#[test]
fn a_mark_that_joins_the_last_digit_is_a_part_of_the_number_and_the_reference_is_left_as_written() {
    let it = Answered::new("bound-e", 8);
    it.check(&["$C\u{301}", "$C\u{20e3}", "$C\u{200d}", "$C\u{fe0f}\u{20e3}", "$C\u{1f3fb}", "($C\u{301})", "$C\u{301}."]);
    // Where nothing joins the digit the same reference is a link: before a stop, before a mark of its own and before an emoji.
    it.check(&["$R.", "$R\u{2026}", "$R\u{200b}", "$R\u{1f44d}"]);
}

#[test]
fn the_words_round_a_reference_keep_every_byte_whatever_script_or_punctuation_they_are_in() {
    let it = Answered::new("bound-f", 9);
    let templates = [
        "\u{65e5}\u{672c}\u{8a9e} $R \u{65e5}\u{672c}\u{8a9e}",
        "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467} $R \u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}",
        "\u{e9} $R \u{e9}",
        "e\u{301} $R e\u{301}",
        "\u{5e9}\u{5dc}\u{5d5}\u{5dd} $R \u{5e2}\u{5d5}\u{5dc}\u{5dd}",
        "\u{201c}$R\u{201d}",
        "\u{2018}$R\u{2019}",
        "\u{ab}$R\u{bb}",
        "$R\u{2026}",
        "$R\u{3002}",
        "$R\u{3001}",
        "$R\u{ff01}",
        "$R\u{ff09}",
        "$R\u{2014}",
        "$R\u{b7}",
        "$R\u{1f44d}",
        "\u{1f44d} $R",
        "\u{a0}$R",
        "$R\u{a0}",
        "x\u{a0}$R\u{a0}y",
    ];
    it.check(&templates);
    for template in templates {
        let words = it.put(template);
        assert_eq!(given(&words).replace(&it.link, &it.words), words, "nothing but the reference moved: {template:?}");
    }
}

#[test]
fn an_escape_is_never_broken_by_the_link_written_for_a_reference() {
    let it = Answered::new("bound-g", 10);
    it.check(&[
        // A backslash before the bracket would escape it, and one at the end of a line is a break.
        "\\$C",
        "$C\\.",
        "$C\\\nnext",
        "\\*$C\\*",
        "\\[$C\\]",
        // An escaped mark is no mark: it opens nothing and closes nothing.
        "\\*$R*",
        "x\\_$R",
        "\\_$R",
        // An entity after it stays one.
        "$R&amp;",
        "$R&nbsp; x",
    ]);
    for words in ["bound-g/widgets\\#10", "bound-g/widgets&#35;10", "bound-g/widgets&num;10"] {
        assert!(matches!(given(words), Cow::Borrowed(same) if std::ptr::eq(same, words)), "an escaped hash is no reference: {words:?}");
    }
}

#[test]
fn code_and_fenced_examples_stay_as_they_were_written_whatever_they_stand_in() {
    Answered::new("bound-h", 11).check(&[
        "`$C`",
        "``a ` $C``",
        "`` `$C` ``",
        "` $C `",
        "x `$C` y",
        "```\n$C\n```",
        "~~~\n$C\n~~~",
        "````\n```\n$C\n```\n````",
        "```rust\nlet x = \"$C\";\n```",
        "```\n$C",
        "    $C",
        "- item\n\n      $C",
        "> ```\n> $C\n> ```",
        "  ```\n  $C\n  ```",
        "1. ```\n   $C\n   ```",
        "<!-- $C -->",
        "<div>\n$C\n</div>\n",
        "$$\n$C\n$$",
        "$$C$",
        // Prose beside the code is still prose, and a tick that closes nothing is no code.
        "`$C` is $R",
        "$R and `$C`",
        "before $R\n\n```\n$C\n```\n\nafter $R",
        "a ` b $R",
        "`a $R",
        "$R `",
    ]);
}

#[test]
fn the_words_of_a_link_a_picture_and_a_definition_stay_as_written_and_nested_brackets_do_not_stop_the_prose_beside_them() {
    Answered::new("bound-i", 12).check(&[
        "[$C](https://example.com/a)",
        "[fix of $C](https://example.com/a)",
        "[**$C**](https://example.com/a)",
        "![$C](https://example.com/i.png)",
        "[$C][1]\n\n[1]: https://example.com/a",
        "[$C]\n\n[$C]: https://example.com/a",
        "[a][$C]\n\n[$C]: https://example.com/a",
        "[a]($C)",
        "[a]($C \"title $C\")",
        "![a]($C)",
        "[a](https://example.com/x \"see $C\")",
        "[a ($C)](https://example.com/x)",
        "[a](https://example.com/a_(b)) and ($R)",
        "[a](<https://example.com/(x)>) ($R)",
        "[a](https://example.com/x) $R",
        "<https://example.com/a> $R",
        "(see ($R))",
        "(($R))",
        "[($R)]",
        "($R (and more))",
        "($R",
        "$R)",
        "(a (b $R) c)",
    ]);
}

#[test]
fn words_that_nothing_answers_for_come_back_as_the_very_string_at_every_frame() {
    let it = Answered::new("bound-j", 13);
    for words in [
        "Fixed bound-j/widgets#99 and bound-j/other#13.".to_string(),
        "Only in code: `bound-j/widgets#13`.".to_string(),
        it.put("```\n$C\n```"),
        it.put("[$C](https://example.com/a)"),
        "Issue #12, C#, a #hashtag and the heading below.\n\n# Title".to_string(),
        "bound-j/widgets# and bound-j/widgets#0 and bound-j/widgets#1234567890".to_string(),
        String::new(),
    ] {
        assert!(matches!(given(&words), Cow::Borrowed(same) if std::ptr::eq(same, words.as_str())), "the very string: {words:?}");
        let kept = SharedString::from(words.clone());
        assert_eq!(shared(kept.clone()).as_ptr(), kept.as_ptr(), "the same allocation at every frame: {words:?}");
        assert_eq!(shared(kept.clone()).as_ptr(), kept.as_ptr(), "and again: {words:?}");
    }
}

#[test]
fn words_kept_from_a_frame_are_read_again_when_an_answer_comes_for_a_reference_in_them() {
    let words = SharedString::from("Fixed bound-k/widgets#14 today.");
    assert_eq!(shared(words.clone()).as_ptr(), words.as_ptr(), "no answer yet: the very words");
    let it = Answered::new("bound-k", 14);
    assert_eq!(&*shared(words.clone()), format!("Fixed {} today.", it.link));
}

#[test]
fn a_reference_said_many_times_is_a_link_each_time_when_only_some_of_the_references_are_answered() {
    let it = Answered::new("bound-l", 1);
    let pull = Ref { owner: "bound-l".into(), repo: "gadgets".into(), number: 1, pull: true };
    issue_chip::remember(&pull, Known { pull: true, title: "A title".into(), standing: Standing::Merged });
    let words = "bound-l/widgets#1 then bound-l/widgets#2, bound-l/widgets#1 again, bound-l/widgets#10, BOUND-L/Widgets#1, bound-l/gadgets#1 and `bound-l/widgets#1`.";
    let upper = "[BOUND-L/Widgets#1](https://github.com/BOUND-L/Widgets/issues/1)";
    let gadgets = "[bound-l/gadgets#1](https://github.com/bound-l/gadgets/pull/1)";
    let want = format!("{0} then bound-l/widgets#2, {0} again, bound-l/widgets#10, {upper}, {gadgets} and `bound-l/widgets#1`.", it.link);
    assert_eq!(given(words), want, "each one that is answered, as often as it is said; the ones that are not, as they were");
    let asked: Vec<(usize, String)> = refs_at(words).into_iter().map(|(at, each)| (at, each.key())).collect();
    let at = |word: &str, nth: usize| words.match_indices(word).nth(nth).map(|(at, _)| at).unwrap();
    assert_eq!(
        asked,
        [
            (at("bound-l/widgets#1 ", 0), "bound-l/widgets#1".to_string()),
            (at("bound-l/widgets#2", 0), "bound-l/widgets#2".to_string()),
            (at("bound-l/widgets#1 ", 1), "bound-l/widgets#1".to_string()),
            (at("bound-l/widgets#10", 0), "bound-l/widgets#10".to_string()),
            (at("BOUND-L/Widgets#1", 0), "bound-l/widgets#1".to_string()),
            (at("bound-l/gadgets#1", 0), "bound-l/gadgets#1".to_string()),
        ],
        "the asking side names every plain one, answered or not, as it stands, and none in code"
    );
}
