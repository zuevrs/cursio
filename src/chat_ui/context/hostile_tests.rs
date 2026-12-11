//! Text that is not ASCII, put through what clips a patch (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;
use std::time::{Duration, UNIX_EPOCH};

#[test]
fn a_patch_is_clipped_at_the_end_of_a_line_before_so_many_bytes_whatever_it_is_written_in() {
    hostile::each_cut(60, |text, limit| {
        for patch in [text.to_string(), format!("{text}\n{text}\n{text}"), text.repeat(30)] {
            let out = clip_patch(&patch, limit);
            if patch.len() <= limit {
                assert_eq!(out, patch);
            } else {
                let kept = out.split("\n... the patch goes on").next().unwrap_or_default();
                assert!(patch.starts_with(kept) && kept.len() <= limit, "{kept:?}");
            }
        }
    });
}

#[test]
fn the_text_of_a_page_is_cut_between_whole_clusters_and_says_it_was_cut() {
    hostile::each_cluster_at_the_cut(MOST_PAGE_TEXT, " and the rest of the page", |what, line, kept| {
        let text = url_snapshot("https://example.com/notes.txt", line.as_bytes()).unwrap().text;
        let end: String = text.chars().rev().take(80).collect::<Vec<_>>().into_iter().rev().collect();
        assert!(text.ends_with(&format!("\n{kept}\n\n... the page goes on: it was cut here\n")), "{what}: ends {end:?}");
    });
}

#[test]
fn a_page_with_words_in_any_script_is_its_text_and_never_a_panic() {
    let page = "<html><head><title>Title</title><meta name=\"description\" content=\"About it\"></head><body><h1>Heading</h1><p>One &amp; two &#1087; <a href=\"/x?a=b\">link</a></p><ul><li>item</li></ul><script>var a = '<b>';</script><!-- note --></body></html>";
    hostile::each_splice(page, |html| {
        let _ = page_text(html);
    });
    hostile::each_cut(0, |text, _| {
        for html in [text.to_string(), format!("<p>{text}</p>"), format!("<title>{text}</title><meta name=description content=\"{text}\">"), format!("<a href=\"{text}\">{text}")] {
            let _ = page_text(&html);
        }
    });
}

/// A commit or a branch that git dates with a number that no Windows clock holds. The list of `@git:` told how long ago each row was by adding the seconds to 1970, and a Windows
/// clock counts 100 ns from 1601 and ends in the year 30828, so `UNIX_EPOCH + Duration::from_secs(922_337_203_686)` panics there: the list of a clone with one such commit in it
/// stopped the window as it was opened. A Mac holds all of these seconds (it holds up to `i64::MAX`) and says `just now` for a time that is ahead of the clock, as it does for the
/// next year's; this is what Windows says too.
#[test]
fn a_commit_or_a_branch_dated_past_the_end_of_the_clock_is_just_now_and_is_not_a_panic() {
    let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    for time in ["922337203686", "1099511627776", "9223372036854775807"] {
        let commits = gitops::parse_log(&format!("{}\x1f{}\x1fAda\x1f{time}\x1fFix the loader\x1e\n", "a".repeat(40), "a".repeat(7)));
        let branches = gitops::parse_branches(&format!(" \x1frefs/heads/main\x1fmain\x1f\x1f\x1f{}\x1f{time}\x1fFix the loader\x1e\n", "b".repeat(40)));
        assert_eq!((commits.len(), branches.len()), (1, 1), "{time}");
        let rows = git_refs_of(&commits, &branches, now);
        let about: Vec<&str> = rows.iter().map(|row| row.about.as_str()).collect();
        assert_eq!(about, ["Ada \u{b7} just now", "just now"], "{time}");
    }
}
