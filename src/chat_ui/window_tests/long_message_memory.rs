//! What one very long message holds in the window, step by step: in the field (put in whole, and typed key by key), and as a row of the Thread once it is sent. A message of 800 KB was found to
//! leave the program about 200 MB heavier (about 250 bytes for each byte typed and sent). The test reads it at sizes of a test: the bytes that the thread holds at the end of each step for each
//! byte of the message, and the resident size of the program, which is what a person sees. The numbers are printed and not asserted (a run that shares its process with other tests holds what they hold
//! too); what is asserted is that the words are in the field whole and that the field is empty once they are sent. `WHOLE_KB` and `TYPED_KB` are the sizes: set them to 100 and 400, and 20 and 40, to
//! measure at the size of the message that was found, which takes minutes in a test build. What the window does about it is the test after it: the field says that it was emptied of a very long
//! message, and the window gives the freed pages back a little after (`field_freed`).

use super::*;
use crate::testkit::alloc::{held_now, peak_of};

/// The sizes of the messages that are put in whole (the first is taken twice) and of those that are typed, in KB.
const WHOLE_KB: [usize; 3] = [16, 16, 64];
const TYPED_KB: [usize; 2] = [2, 4];

/// Words of the length asked, with spaces between them, as a paragraph of prose is (no line ends: the whole of it is one line to the field).
fn words(bytes: usize) -> String {
    let unit = "the quick brown fox jumps over the lazy dog and says a few more words about it ";
    let mut text = unit.repeat(bytes / unit.len() + 1);
    text.truncate(bytes);
    text
}

fn frames(cx: &mut TestAppContext, handle: AnyWindowHandle) {
    cx.update_window(handle, |_, window, cx| {
        for _ in 0..3 {
            window.render_frame(cx);
        }
    })
    .expect("the window is open");
}

/// What this program holds in memory now, in bytes, as the system tells it (the resident size); 0 where it cannot be told.
fn resident() -> i128 {
    crate::project::proc_stat_of(std::process::id(), 0).map_or(0, |stat| stat.rss_bytes as i128)
}

fn mb(bytes: i128) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

#[gpui_kit::test]
fn what_one_long_message_holds_in_the_field_and_in_the_thread(cx: &mut TestAppContext) {
    // The first size is taken twice: what the second adds is what a message of that size costs, and what the first adds more is what the program pays once.
    for kb in WHOLE_KB {
        let bytes = kb << 10;
        let text = words(bytes);
        let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
        frames(cx, handle);
        let (base, rss_base) = (held_now(), resident());
        // The words are put in the field whole, as a draft that comes back or a message that is taken back for a change is.
        let ((), peak_field) = peak_of(|| {
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value(text.clone(), window, cx)));
            })
            .expect("the window is open");
            frames(cx, handle);
        });
        let (in_field, rss_field) = (held_now() - base, resident() - rss_base);
        let put = view.read_with(cx, |view, cx| view.composer.read(cx).value().len());
        assert_eq!(put, bytes, "the whole of the message ({kb} KB) is in the field");
        // They are sent: the field is empty, and the conversation has the message as the session says it back.
        let ((), peak_sent) = peak_of(|| {
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| view.composer.update(cx, |input, cx| input.set_value("", window, cx)));
            })
            .expect("the window is open");
            let said = vec![Event::User { text: text.clone(), queued: false, files: Vec::new() }, Event::Started, Event::Said { text: "Done.".into(), fresh: true }];
            cx.update(|cx| terminal.update(cx, |terminal, cx| terminal.hears(&said, cx)));
            frames(cx, handle);
        });
        let (after_send, rss_sent) = (held_now() - base, resident() - rss_base);
        crate::memory::give_back();
        let rss_given = resident() - rss_base;
        let in_log = terminal.read_with(cx, |terminal, _| terminal.chat().map_or(0, |log| log.items.iter().map(|item| if let Item::User { text, .. } = item { text.len() } else { 0 }).sum::<usize>()));
        let per = |held: isize| held as f64 / bytes as f64;
        eprintln!(
            "MEASURE long message | {kb} KB put in whole | in the field: {:.0} bytes held for each byte (at most {:.0}), resident +{:.1} MB | sent, the field empty: {:.0} held for each byte (at most {:.0}), resident +{:.1} MB, +{:.1} MB once the allocator is asked | the log holds {in_log} bytes of it",
            per(in_field),
            peak_field as f64 / bytes as f64,
            mb(rss_field),
            per(after_send),
            peak_sent as f64 / bytes as f64,
            mb(rss_sent),
            mb(rss_given)
        );
    }
    // The same words typed one character at a time, as keys give them, and sent with the field's own send: what the history of typing costs, and what is left once the message is away.
    for kb in TYPED_KB {
        let bytes = kb << 10;
        let text = words(bytes);
        let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
        frames(cx, handle);
        let (base, rss_base) = (held_now(), resident());
        let ((), peak_typed) = peak_of(|| {
            cx.update_window(handle, |_, window, cx| {
                view.update(cx, |view, cx| {
                    view.composer.update(cx, |input, cx| {
                        for at in 0..text.len() {
                            input.replace_text_in_range(None, &text[at..at + 1], window, cx);
                        }
                    })
                });
            })
            .expect("the window is open");
            frames(cx, handle);
        });
        let (typed, rss_typed) = (held_now() - base, resident() - rss_base);
        let in_field_typed = view.read_with(cx, |view, cx| view.composer.read(cx).value().len());
        assert_eq!(in_field_typed, bytes, "every key of the message ({kb} KB) went into the field");
        cx.update_window(handle, |_, window, cx| view.update(cx, |view, cx| view.send(window, cx))).expect("the window is open");
        frames(cx, handle);
        let (sent, rss_sent) = (held_now() - base, resident() - rss_base);
        crate::memory::give_back();
        let rss_given = resident() - rss_base;
        let items = terminal.read_with(cx, |terminal, _| terminal.chat().map_or(0, |log| log.items.len()));
        let left = view.read_with(cx, |view, cx| view.composer.read(cx).value().len());
        assert_eq!(left, 0, "the field is empty once the message ({kb} KB typed) is sent");
        let per = |held: isize| held as f64 / bytes as f64;
        eprintln!(
            "MEASURE long message | {kb} KB typed one character at a time | in the field: {:.0} bytes held for each byte (at most {:.0}), resident +{:.1} MB | sent: {:.0} held for each byte, resident +{:.1} MB, +{:.1} MB once the allocator is asked | {left} bytes are left in the field and the Thread has {items} items",
            per(typed),
            peak_typed as f64 / bytes as f64,
            mb(rss_typed),
            per(sent),
            mb(rss_sent),
            mb(rss_given)
        );
    }
}

#[gpui_kit::test]
fn a_field_that_held_a_very_long_message_tells_the_window_when_it_is_emptied_and_one_of_a_few_lines_does_not(cx: &mut TestAppContext) {
    let (_guard, handle, _terminal, view) = chat_window(cx, true, Vec::new());
    let _ = crate::chat_ui::field_freed::take();
    for (text, told) in [("hello there".to_string(), false), (words(crate::chat_ui::field_freed::BIG + 1), true)] {
        cx.update_window(handle, |_, window, cx| {
            view.update(cx, |view, cx| {
                view.composer.update(cx, |input, cx| input.set_value(text.clone(), window, cx));
                view.clear_field(window, cx);
            });
        })
        .expect("the window is open");
        assert_eq!(crate::chat_ui::field_freed::take(), told, "a field of {} bytes", text.len());
        assert!(view.read_with(cx, |view, cx| view.composer.read(cx).value().is_empty()), "the field is empty");
    }
}
