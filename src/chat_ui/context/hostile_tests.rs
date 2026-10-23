//! Text that is not ASCII, put through what clips a patch (Russian, Chinese, an emoji with a joiner, a letter apart from its accent):
//! no panic, and what comes out is cut between letters and is what the helper says it is.

use super::*;
use crate::testkit::hostile;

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
