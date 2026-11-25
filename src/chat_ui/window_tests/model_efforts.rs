//! The levels of effort that each model of an agent says it has stand at the end of its row in the list of models, before the model is picked (`chat::Event::Efforts`, the agent's own words:
//! `Low to Max`): a Thread of Claude Code and a Thread of Codex that are told what their bridges say on the entries of their model option, and a Thread whose agent says none. The row's parts
//! are found by their probe names and the words of the levels by how wide they are in the face of the row, never by a size, a colour or a gap that is wanted. No agent runs.

use super::effort_card::without_motion;
use super::menus_and_slash::{chip_of, close_menu, levels_of, models_of, open_part};
use super::model_list_edge::in_a_window;
use super::*;

/// One Thread of the test: who it is with, its settings, what its bridge says of the levels, the models of its list and the models whose rows say levels.
type Thread<'a> = (&'a str, &'a Vec<chat::Setting>, &'a [chat::ModelEfforts], &'a [&'a str], &'a [&'a str]);

fn said(model: &str, values: &[&str], recommended: &str) -> chat::ModelEfforts {
    chat::ModelEfforts { model: model.into(), values: values.iter().map(|value| (*value).to_string()).collect(), recommended: recommended.into() }
}

/// How wide `text` is in the face that a row of a list says its small words in (the window's own).
fn words_width(window: &Window, text: &str) -> f32 {
    let run = window.text_style().to_run(text.len());
    f32::from(window.text_system().shape_line(SharedString::from(text.to_string()), px(META), &[run], None).width)
}

/// The first menu of the model's chip of a Thread of `who` that is told what its models say of their levels, and the list of its models beside the row of `Model`, as it is drawn.
fn open_with_levels(window: &mut Window, cx: &mut App, terminal: &Entity<Terminal>, view: &Entity<ChatView>, who: &str, items: &[chat::Setting], table: &[chat::ModelEfforts]) -> Boxes {
    close_menu(window, cx);
    terminal.update(cx, |terminal, cx| {
        let hello = Event::Hello { who: who.into(), cwd: "/w".into(), ready: true, session: Some("s1".into()) };
        terminal.hears(&[hello, Event::Settings { items: items.to_vec() }, Event::Efforts { table: table.to_vec() }], cx);
    });
    view.update(cx, |_, cx| cx.notify());
    window.render_frame(cx);
    window.click(("setting", chip_of(items, "model")), cx);
    window.render_frame(cx);
    crate::probe::forget();
    window.render_frame(cx);
    // A chip that has more than one thing to choose among opens the first menu, whose row of `Model` opens the list; a narrow one opens the list itself.
    if boxes_drawn().contains_key("chat-model-row-model") {
        return open_part(window, cx, "model");
    }
    boxes_drawn()
}

/// The words that the row of `value` says of its levels, as the control that the chip and the menu are made of keeps them.
fn range_words(who: &str, items: &[chat::Setting], table: &[chat::ModelEfforts], value: &str) -> Option<String> {
    let mut footer = chat_options::footer(who, items);
    footer.efforts(table);
    footer.model.as_ref().and_then(|model| model.range_of(value)).map(|range| range.words())
}

#[gpui_kit::test]
fn a_models_levels_stand_after_its_name_before_it_is_picked_and_a_model_that_says_none_has_none(cx: &mut TestAppContext) {
    let slug = |value: &str| crate::probe::slug(value, || "value".to_string());
    // Claude Code's models, and what its bridge says of two of them; the third says nothing.
    let claude = vec![models_of(&[("", "claude-sonnet", "Sonnet", ""), ("", "claude-opus", "Opus", ""), ("", "claude-haiku", "Haiku", "")], "claude-sonnet"), levels_of("high")];
    let claude_says = [said("claude-sonnet", &["low", "medium", "high", "xhigh", "max"], "high"), said("claude-opus", &["low", "medium", "high"], "medium")];
    // Codex's: every model says its levels, from low up to ultra.
    let codex = vec![models_of(&[("", "gpt-big", "GPT Big", ""), ("", "gpt-small", "GPT Small", "")], "gpt-big"), levels_of("high")];
    let codex_says = [said("gpt-big", &["low", "medium", "high", "xhigh", "max", "ultra"], "xhigh"), said("gpt-small", &["low", "medium", "high"], "medium")];
    let (_guard, handle, terminal, view) = in_a_window(cx);
    let mut wrong = Vec::new();
    without_motion(cx, |cx| {
        // (who, its settings, what its bridge says, the models of its list, the models whose rows say levels)
        let threads: [Thread<'_>; 4] = [
            ("Claude Code", &claude, &claude_says, &["claude-sonnet", "claude-opus", "claude-haiku"], &["claude-sonnet", "claude-opus"]),
            ("Codex", &codex, &codex_says, &["gpt-big", "gpt-small"], &["gpt-big", "gpt-small"]),
            // An agent that says none (omp, OpenCode, Cursor Agent, dsh send no such key): its rows are the rows that they were.
            ("dsh", &claude, &[], &["claude-sonnet", "claude-opus", "claude-haiku"], &[]),
            // A bridge whose table names a model that its list does not have: no row of the list says anything for it.
            ("Claude Code", &claude, &[said("not-in-the-list", &["low", "high"], "low")], &["claude-sonnet", "claude-opus", "claude-haiku"], &[]),
        ];
        for (who, items, table, listed, saying) in threads {
            // The narrower the list, the less room the name has, and the levels stay at the end of the line.
            for width in [860.0f32, 410.0, 300.0] {
                // The menu of the width before is closed in an update of its own: a chip that is pressed while the old menu is still there is a press outside it, which closes the menu that was to open.
                cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
                let drawn = cx
                    .update_window(handle, |_, window, cx| {
                        window.resize(gpui_kit::size(px(width), px(760.0)));
                        window.bounds_changed(cx);
                        open_with_levels(window, cx, &terminal, &view, who, items, table)
                    })
                    .unwrap();
                // Where the levels of each row end: the rows that say levels say them against one edge, which is the star's place or the row's end.
                let mut ends: Vec<(&str, f32)> = Vec::new();
                for value in listed {
                    let (row, title) = (drawn.get(&format!("chat-setting-model-{}", slug(value))).copied(), drawn.get(&format!("chat-menu-model-{}-title", slug(value))).copied());
                    let (Some(row), Some(title)) = (row, title) else {
                        wrong.push(format!("{who} at {width}: the row of {value} is not drawn: {:?}", drawn.keys().filter(|name| name.contains("model")).collect::<Vec<_>>()));
                        continue;
                    };
                    let levels = drawn.get(&format!("chat-menu-model-{}-efforts", slug(value))).copied();
                    if !saying.contains(value) {
                        if levels.is_some() {
                            wrong.push(format!("{who} at {width}: the row of {value} says levels that its agent did not say: {levels:?}"));
                        }
                        continue;
                    }
                    let Some(levels) = levels else {
                        wrong.push(format!("{who} at {width}: the row of {value} says no levels: row {row:?}, name {title:?}"));
                        continue;
                    };
                    if levels.0 + 0.5 < title.0 + title.2 {
                        wrong.push(format!("{who} at {width}: the levels of {value} are not after its name: {levels:?} against {title:?}"));
                    }
                    if levels.0 + 0.5 < row.0 || levels.0 + levels.2 > row.0 + row.2 + 0.5 || levels.1 + 0.5 < row.1 || levels.1 + levels.3 > row.1 + row.3 + 0.5 {
                        wrong.push(format!("{who} at {width}: the levels of {value} are not inside its row: {levels:?} against {row:?}"));
                    }
                    ends.push((value, levels.0 + levels.2));
                    // The star of a row stands after its levels, never over them.
                    if let Some(star) = drawn.get(&format!("chat-model-star-{}", slug(value)))
                        && levels.0 + levels.2 > star.0 + 0.5
                    {
                        wrong.push(format!("{who} at {width}: the levels of {value} run under its star: {levels:?} against {star:?}"));
                    }
                    // The words are the model's own: the box is as wide as the words that the control of the chip says for this row, in the face of the row.
                    let Some(words) = range_words(who, items, table, value) else {
                        wrong.push(format!("{who} at {width}: the control says no levels for {value}"));
                        continue;
                    };
                    let wanted = cx.update_window(handle, |_, window, _| words_width(window, &words)).unwrap();
                    if (levels.2 - wanted).abs() > 1.0 {
                        wrong.push(format!("{who} at {width}: the levels of {value} are {} wide, and `{words}` is {wanted}", levels.2));
                    }
                }
                if let Some((first, edge)) = ends.first()
                    && let Some((other, end)) = ends.iter().find(|(_, end)| (end - edge).abs() > 0.5)
                {
                    wrong.push(format!("{who} at {width}: the levels of {first} and of {other} do not end at one edge: {edge} and {end}"));
                }
                if width == 860.0 && saying.len() == 2 {
                    // Two models that say different words say them in boxes of their own widths.
                    let (first, second) = (drawn.get(&format!("chat-menu-model-{}-efforts", slug(saying[0]))), drawn.get(&format!("chat-menu-model-{}-efforts", slug(saying[1]))));
                    if let (Some(first), Some(second)) = (first, second)
                        && (first.2 - second.2).abs() < 0.5
                    {
                        wrong.push(format!("{who}: two models that say other levels say them as wide: {first:?} and {second:?}"));
                    }
                }
            }
        }
        cx.update_window(handle, |_, window, cx| close_menu(window, cx)).unwrap();
    });
    assert!(wrong.is_empty(), "{} faults:\n{}", wrong.len(), wrong.join("\n"));
}
