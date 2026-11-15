//! The empty `@` of a clone that has a terminal beside the Thread and earlier Threads of its own (b1808): eight ways to name something stand before the files (`@diff`,
//! `@diff:branch`, `@terminal`, `@folder:`, `@symbol:`, `@url:`, `@git:`, and the row that says the earlier Threads are there, `@thread:`), and the list shows
//! `OFFERS_SHOWN` rows at a time. It showed seven, so the last of the ways and every file were behind the scroll of the very first menu a person sees after the `@`.
//! No agent runs; the sessions and the terminal's words are given by hand.

use super::composer_and_bar::boxes_drawn;
use super::*;
use crate::sessions::{Past, Product};
use std::sync::Arc;
use std::time::Duration;

#[gpui_kit::test]
fn the_empty_at_of_a_clone_with_a_terminal_and_earlier_threads_draws_every_one_of_its_ways_to_name_something(cx: &mut TestAppContext) {
    let (_guard, handle, terminal, view) = chat_window(cx, true, Vec::new());
    let dir = a_project("at-eight-ways");
    std::fs::create_dir_all(dir.join(".git")).unwrap();
    terminal.update(cx, |terminal, _| terminal.cwd = Some(dir.clone()));
    let at = crate::sessions::wall_now() - Duration::from_secs(5 * 3600);
    let earlier = vec![Past { product: Product::Cursor, id: "c1".into(), title: "What Cursor Agent said it has".into(), cwd: dir.clone(), at, file: None, archived: false, named: false }];
    view.update(cx, |view, _| {
        view.set_terminal_source(std::rc::Rc::new(|_, _| Some(("zsh".to_string(), "$ cargo test\nok\n".to_string()))));
        view.set_history_source(Arc::new(|_| Vec::new()));
        view.set_threads_source(Arc::new(move |_| earlier.clone()));
    });
    cx.update_window(handle, |_, window, cx| {
        view.update(cx, |view, cx| {
            view.composer.update(cx, |input, cx| {
                input.set_value("", window, cx);
                input.insert("see @".to_string(), window, cx);
            })
        })
    })
    .unwrap();
    cx.run_until_parked();
    let rows: Vec<String> = cx.update(|cx| view.read(cx).offers().map(|(rows, _)| rows).unwrap_or_default());
    let ways = rows.iter().take_while(|row| row.starts_with('@')).count();
    let boxes = cx
        .update_window(handle, |_, window, cx| {
            for _ in 0..4 {
                window.render_frame(cx);
            }
            boxes_drawn()
        })
        .unwrap();
    // Each of them is a row that is drawn (`offer-N`), the last of them too: what is behind the scroll is the files and the Threads.
    let missing: Vec<String> = (0..ways).filter(|at| !boxes.contains_key(&format!("offer-{at}"))).map(|at| format!("{at} ({})", rows[at])).collect();
    assert!(missing.is_empty(), "ways that are offered and not drawn: {missing:?}; drawn: {:?}; offered: {rows:?}", boxes.keys().filter(|name| name.starts_with("offer-")).collect::<Vec<_>>());
    assert_eq!(rows[..ways], ["@diff", "@diff:branch", "@terminal", "@folder:", "@symbol:", "@url:", "@git:", "@thread:"], "the ways, as the menu offers them: {rows:?}");
}
