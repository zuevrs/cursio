//! Window test that a rail card of a Thread whose usage says `CNY` (or `EUR`) has no `$` figure, and one that says `USD` (or an empty
//! currency) shows it (`fix19_dsh_blue_rail_currency`). MENDED to the new fact (`build167_surfaces_strip_and_rail_card`, s5): the figure is a word of the
//! one quiet line of facts under the words (`Block::Facts`, probe `rail-card-facts`), and the black chip it was (`rail-card-cost`, in a strip of limits that
//! it made) is gone.

use super::super::door_tests::{quiet_workspace, tab_of};
use super::super::popover_kit::window;
use super::*;
use crate::rail_ui::{CardView, RailState};
use gpui_kit::TestAppContext;
use gpui_kit::test::TestWindowExt as _;

#[gpui_kit::test]
fn a_rail_card_of_a_thread_whose_usage_says_cny_has_no_dollar_figure_and_one_that_says_usd_has_it(cx: &mut TestAppContext) {
    let (_guard, _ws_handle, workspace) = window(cx, |window, cx| {
        let mut ws = quiet_workspace(window, cx);
        ws.machine = Some("rail-currency-test".to_string());
        tab_of(&mut ws, &[1], "dsh", window, cx);
        ws.panes[&1].terminal.update(cx, |term, cx| {
            term.process = Some("dsh".to_string());
            term.hears(
                &[
                    crate::chat::Event::Reset,
                    crate::chat::Event::Hello { who: "dsh".into(), cwd: "/tmp/project".into(), ready: true, session: None },
                    crate::chat::Event::Started,
                    crate::chat::Event::Working { doing: Some("Thinking".into()), secs: 1 },
                ],
                cx,
            );
        });
        ws
    });

    let give_cost = |cx: &mut TestAppContext, amount: f64, currency: &str| -> rail::Agent {
        cx.update(|cx| {
            workspace.update(cx, |ws, cx| {
                ws.panes[&1].terminal.update(cx, |term, cx| {
                    term.hears(
                        &[crate::chat::Event::Usage {
                            used: 4_000,
                            size: 128_000,
                            cost: Some(crate::chat::Cost { amount, currency: currency.to_string() }),
                        }],
                        cx,
                    );
                });
                ws.agents(cx).into_iter().find(|agent| agent.key.1 == 1).expect("dsh agent")
            })
        })
    };

    let card_for = |agent: rail::Agent| rail::Card {
        agent,
        menu: None,
        tail: Vec::new(),
        pending: None,
        runs: Vec::new(),
        stack: Default::default(),
    };

    // 1. Thread usage reports CNY: no USD cost on the slot, no Limits block, no `$` in the line of facts, and no chip in the card window.
    let cny_agent = give_cost(cx, 2.50, "CNY");
    assert_eq!(cny_agent.cost_usd(), None, "CNY must not be stored as USD on the rail slot");
    assert_eq!(cny_agent.cost_words(), None, "CNY must not format as a `$` figure");
    let cny_card = card_for(cny_agent.clone());
    let cny_blocks = rail::blocks_of(&cny_card, rail::limits_told(&cny_card.agent));
    assert!(!cny_blocks.contains(&rail::Block::Limits), "no Limits block when only CNY was reported");
    // MENDED to the new fact (design21_rail_card_calm): the facts are no block of the body any more, they are the line under the head (`rail::facts_line`).
    assert!(
        !rail::facts_line(&cny_card.agent).is_some_and(|line| line.text().contains('$')),
        "a CNY Thread's line of facts has no `$` figure: {:?}",
        rail::facts_line(&cny_card.agent)
    );

    let theme = crate::theme::Theme::new(crate::theme::Appearance::Dark);
    let state = cx.new(|_| RailState {
        theme,
        mono: "Menlo".into(),
        agents: vec![cny_agent],
        card: Some(cny_card),
        side: rail::Side::Right,
        tucked: false,
        peek: None,
    });
    let card_handle = cx.update(|cx| {
        let (handle, _view) = gpui_kit::open_window(gpui_kit::WindowOptions::default(), cx, |window, cx| {
            cx.new(|cx| CardView::new(state.clone(), window, cx))
        })
        .expect("a rail card window");
        handle
    });

    cx.update_window(card_handle, |_, window, cx| {
        window.resize(gpui_kit::size(px(368.0), px(300.0)));
        crate::probe::forget_named("rail-");
        window.render_frame(cx);
        assert_eq!(crate::probe::centre("rail-card-cost"), None, "no Thread draws a cost chip on the rail card any more");
        assert_eq!(crate::probe::centre("rail-card-facts-cost"), None, "and a CNY Thread has no cost text in the line of facts");
    })
    .unwrap();

    // 2. Thread usage reports USD: the slot has `$0.42`, and the line of facts says it (`rail-card-facts`); no strip of limits is made for it.
    let usd_agent = give_cost(cx, 0.42, "USD");
    assert_eq!(usd_agent.cost_usd(), Some(0.42));
    assert_eq!(usd_agent.cost_words().as_deref(), Some("$0.42"));
    let usd_card = card_for(usd_agent.clone());
    let usd_blocks = rail::blocks_of(&usd_card, rail::limits_told(&usd_card.agent));
    assert_eq!(
        rail::facts_line(&usd_card.agent).and_then(|line| line.cost).as_deref(),
        Some("$0.42"),
        "USD cost is the last fact of the rail card's line"
    );
    assert!(!usd_blocks.contains(&rail::Block::Limits), "and it makes no strip of limits: {usd_blocks:?}");
    // MENDED to the new fact (the card that is about the answer): the `$0.42` is no word of the line under the head any more, it is a line of the details of the card (`rail::details`),
    // behind the row that opens them; the line under the head is where the agent is and for how long.
    assert!(
        rail::details::rows_of(&usd_card.agent, None).contains(&(rail::details::Detail::Cost, "$0.42".to_string())),
        "the `$0.42` is a line of the details of the card: {:?}",
        rail::details::rows_of(&usd_card.agent, None)
    );

    cx.update_window(card_handle, |_, window, cx| {
        state.update(cx, |state, cx| {
            state.agents = vec![usd_agent];
            state.card = Some(usd_card);
            cx.notify();
        });
        crate::probe::forget_named("rail-");
        window.render_frame(cx);
        assert!(crate::probe::centre("rail-card-details").is_some(), "a USD Thread has the row that opens its details, and the `$0.42` is behind it");
        assert_eq!(crate::probe::centre("rail-card-cost"), None, "and no chip");
        assert_eq!(crate::probe::centre("rail-card-facts-cost"), None, "and the `$0.42` is no word of the line under the head");
    })
    .unwrap();

    // 3. Thread usage with empty currency counts as USD too (`$0.18`).
    let empty_agent = give_cost(cx, 0.18, "");
    assert_eq!(empty_agent.cost_words().as_deref(), Some("$0.18"));

    // 4. Switching to EUR clears the rail slot's dollar cost again.
    let eur_agent = give_cost(cx, 1.15, "EUR");
    assert_eq!(eur_agent.cost_usd(), None);
    assert_eq!(eur_agent.cost_words(), None);
}
