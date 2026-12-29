//! The reports that a `wait_for` may look at (fix43_e2e_waits_second, b12): a script that has to wait for the scan of its tabs waits for
//! the `facts` report and not for a guess of nine seconds, so the word must be one that `parse_wait` takes.
use super::*;

#[test]
fn a_script_may_wait_for_what_the_tabs_know_about_themselves() {
    assert_eq!(
        parse_wait("facts 30000 Ports: :8080").unwrap(),
        Wait { kind: "facts".into(), limit: Duration::from_millis(30_000), text: "Ports: :8080".into() }
    );
    let why = parse_wait("factz 30000 x").unwrap_err();
    assert!(why.contains("facts"), "the refusal names the words that are taken, `facts` among them: {why}");
}

/// `report_of` had an arm for `facts` that `parse_wait` refused (the word was not in `REPORTS`), so no script could reach it: the two lists, and
/// the paragraph of the doc at the top of the file that names them to the person who writes a script, are one list.
#[test]
fn the_reports_of_a_wait_are_the_arms_of_report_of_and_the_words_of_its_doc() {
    let source = crate::testkit::tree::read("src/harness.rs");
    let body = source.split("fn report_of(").nth(1).and_then(|rest| rest.split("\n}\n").next()).expect("report_of is in the file");
    let mut arms: Vec<&str> = body
        .lines()
        .filter_map(|line| line.trim_start().strip_prefix('"')?.split_once("\" =>").map(|(name, _)| name))
        .collect();
    let mut taken: Vec<&str> = REPORTS.to_vec();
    arms.sort_unstable();
    taken.sort_unstable();
    assert_eq!(arms, taken, "each arm of `report_of` is a word of `REPORTS` and the other way round");

    let doc = source.split("//! wait_for dump").nth(1).and_then(|rest| rest.split("//! bench start").next()).expect("wait_for is in the doc");
    for name in REPORTS {
        assert!(doc.contains(&format!("`{name}`")), "the doc of `wait_for` does not name `{name}`");
    }
}

/// A press on a Copy button is followed by a wait for the text that it should put on the clipboard, and not by a guess of 400 ms: the clipboard is a report like the others, so that
/// `wait_for` takes it by its name.
#[test]
fn a_script_may_wait_for_the_clipboard_to_hold_a_text() {
    assert_eq!(
        parse_wait("clipboard 5000 println!(\"hi\");").unwrap(),
        Wait { kind: "clipboard".into(), limit: Duration::from_millis(5_000), text: "println!(\"hi\");".into() }
    );
    let why = parse_wait("clipboards 5000 x").unwrap_err();
    assert!(why.contains("clipboard"), "the refusal names the words that are taken, `clipboard` among them: {why}");
}

/// What a wait reads of the clipboard is what the `clipboard` step writes into its file: the text, a picture as its kind and its size, and `<none>` when nothing is on it.
#[cfg(feature = "offscreen")]
mod the_clipboard {
    use super::super::{Waited, report_of, verdict};
    use crate::shell::Shell;
    use gpui_kit::{ClipboardItem, Image, ImageFormat, TestAppContext, WeakEntity};
    use std::time::Duration;

    #[gpui_kit::test]
    fn what_a_wait_reads_of_the_clipboard_is_what_the_clipboard_step_writes(cx: &mut TestAppContext) {
        let mut app = cx.to_async();
        let no_shell = WeakEntity::<Shell>::new_invalid();
        assert_eq!(report_of("clipboard", &no_shell, &mut app).as_deref(), Some("<none>"), "nothing has been copied");
        cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string("println!(\"hi\");".to_string())));
        let seen = report_of("clipboard", &no_shell, &mut app);
        assert_eq!(seen.as_deref(), Some("println!(\"hi\");"), "the text that a Copy put there");
        let (limit, soon) = (Duration::from_millis(5_000), Duration::from_millis(100));
        assert_eq!(verdict(seen.as_deref(), "println!(\"hi\");", soon, limit), Waited::Found);
        assert_eq!(verdict(seen.as_deref(), "Some bold and italic words", soon, limit), Waited::Keep, "the clipboard holds another text: the wait goes on");
        let picture = Image::from_bytes(ImageFormat::Png, vec![0; 69]);
        cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_image(&picture)));
        assert_eq!(report_of("clipboard", &no_shell, &mut app).as_deref(), Some("<image png 69 bytes>"), "a picture reads as its kind and its size");
    }
}
