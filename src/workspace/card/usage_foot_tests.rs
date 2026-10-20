//! What the Usage foot says in each state (`usage_foot`): limits and a spend, limits and no spend, a spend and no limits, nothing at all, a limit
//! that is near, another computer, and a computer that cannot tell. What it says is read from the window (`describe`, and the controls that are
//! drawn), not from the functions that word it (`usage_words` has its own tests).

use super::panel_foot_tests::{Layout, Scaled, open, told};
use super::*;
use crate::workspace::popover_kit::spots;
use gpui_kit::TestAppContext;
use std::sync::Arc;

/// The window's own lines about the foot (`describe`), one string.
fn said(cx: &mut TestAppContext, host: &Entity<super::panel_foot_tests::PanelHost>) -> String {
    cx.update(|cx| {
        let ws = host.read(cx).ws.clone();
        ws.read(cx).usage_describe()
    })
}

/// A far end that never dials: the window reads what was seeded in the card, and asks it nothing.
fn far_end() -> Arc<Far> {
    Far::over("devbox".to_string(), Duration::from_secs(60), Arc::new(|| Err(std::io::Error::other("no computer in a test"))))
}

/// Draws a panel in the state `prepare` makes and says what the foot is: the line of `describe`, and which of its parts are drawn.
fn foot_in(cx: &mut TestAppContext, prepare: impl FnOnce(&mut Workspace)) -> (String, Vec<String>) {
    let _guard = crate::probe::lock_window();
    let mut layout = Layout::new((1280.0, 800.0));
    layout.sessions = 4;
    let (handle, host) = open(cx, &layout, prepare);
    let drawn = spots(cx, handle, "card-usage");
    let names = ["card-usage", "card-usage-block", "card-usage-meter", "card-usage-words"];
    let parts = names.iter().filter(|name| drawn.contains_key(**name)).map(|name| name.to_string()).collect();
    let line = said(cx, &host).lines().find(|line| line.starts_with("usage foot: ")).unwrap_or_default().to_string();
    (line, parts)
}

fn parts(of: &[&str]) -> Vec<String> {
    of.iter().map(|name| name.to_string()).collect()
}

#[gpui_kit::test]
fn the_foot_has_a_meter_and_the_days_when_it_has_both_and_each_alone_when_it_has_one(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    // Limits and a spend: the word, the nearest limit (Claude's week, 71, not Codex's 38), and what was used today.
    let _limits = usage_foot::told_in_test(vec![told("Claude", 46, 71), told("Codex", 19, 38)]);
    let (line, drawn) = foot_in(cx, |_| {});
    assert_eq!(line, "usage foot: Usage, Claude 71%, 336k today, card shut");
    assert_eq!(drawn, parts(&["card-usage", "card-usage-block", "card-usage-meter", "card-usage-words"]));

    // Limits and nothing used yet: the meter alone, with no words after it.
    let (line, drawn) = foot_in(cx, |ws| ws.files.card.spend = None);
    assert_eq!(line, "usage foot: Usage, Claude 71%, card shut");
    assert_eq!(drawn, parts(&["card-usage", "card-usage-block", "card-usage-meter"]));
    let (line, drawn) = foot_in(cx, |ws| {
        let empty = sessions::Spend { today: 0, days: vec![sessions::Kinds::default(); 7], projects: Vec::new(), models: Vec::new(), sessions: 0 };
        ws.files.card.spend = Some(Spent { week: empty.clone(), month: empty, at: Instant::now() + Duration::from_secs(3600), trouble: None });
    });
    assert_eq!(line, "usage foot: Usage, Claude 71%, card shut", "days with nothing in them are no spend");
    assert_eq!(drawn, parts(&["card-usage", "card-usage-block", "card-usage-meter"]));
}

#[gpui_kit::test]
fn the_foot_with_no_limit_told_has_the_tokens_and_no_meter_and_with_nothing_told_it_is_not_there(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    // No agent told its limits: what was used today, and no scale.
    let (line, drawn) = foot_in(cx, |_| {});
    assert_eq!(line, "usage foot: Usage, 336k today, card shut");
    assert_eq!(drawn, parts(&["card-usage", "card-usage-block", "card-usage-words"]));
    // A spend of 30 days says today's figure as the 7 did: today is today.
    let (line, _) = foot_in(cx, |ws| ws.files.card.usage_month = true);
    assert_eq!(line, "usage foot: Usage, 1.4M today, card shut");
    // Nothing told at all: no foot, no block, and no line.
    let (line, drawn) = foot_in(cx, |ws| ws.files.card.spend = None);
    assert_eq!(line, "");
    assert_eq!(drawn, Vec::<String>::new());
}

#[gpui_kit::test]
fn from_eighty_percent_the_foot_has_the_reset_in_the_place_of_its_words_and_the_week_is_told_by_the_clock(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    // 79: all as before. 80: no word `Usage` and no tokens, the reset instead: in what is left for the 5 hours, on the clock for the week.
    {
        let _limits = usage_foot::told_in_test(vec![told("Claude", 79, 10)]);
        let (line, _) = foot_in(cx, |_| {});
        assert_eq!(line, "usage foot: Usage, Claude 79%, 336k today, card shut");
    }
    {
        let _limits = usage_foot::told_in_test(vec![told("Claude", 80, 10)]);
        let (line, drawn) = foot_in(cx, |_| {});
        assert_eq!(line, "usage foot: Claude 80%, resets in 1h 12m, card shut");
        assert_eq!(drawn, parts(&["card-usage", "card-usage-block", "card-usage-meter", "card-usage-words"]));
    }
    {
        let _limits = usage_foot::told_in_test(vec![told("Claude", 20, 84), told("Codex", 50, 60)]);
        let (line, _) = foot_in(cx, |_| {});
        assert_eq!(line, "usage foot: Claude 84%, resets Sun 21:32, card shut");
    }
    // With no spend at all the reset is still there: it is the limit's, and not the days'.
    {
        let _limits = usage_foot::told_in_test(vec![told("Claude", 95, 10)]);
        let (line, _) = foot_in(cx, |ws| ws.files.card.spend = None);
        assert_eq!(line, "usage foot: Claude 95%, resets in 1h 12m, card shut");
    }
}

#[gpui_kit::test]
fn another_computer_has_no_limit_of_this_one_and_says_why_when_it_cannot_tell(cx: &mut TestAppContext) {
    let _scaled = Scaled;
    // The limits are of this computer's agents: told for it, they are not shown over a project of another, whatever they say.
    let _limits = usage_foot::told_in_test(vec![told("Claude", 90, 95)]);
    let (line, drawn) = foot_in(cx, |ws| {
        ws.machine = Some("devbox".to_string());
        ws.far = Some(far_end());
    });
    assert_eq!(line, "usage foot: Usage, 336k today, card shut");
    assert_eq!(drawn, parts(&["card-usage", "card-usage-block", "card-usage-words"]), "no meter for a computer that is not this one");
    // A computer whose Cursio is older than this one cannot tell what its agents used: the foot says why, in the words it was given.
    let (line, drawn) = foot_in(cx, |ws| {
        ws.machine = Some("devbox".to_string());
        ws.far = Some(far_end());
        let empty = sessions::Spend::default();
        ws.files.card.spend = Some(Spent {
            week: empty.clone(),
            month: empty,
            at: Instant::now() + Duration::from_secs(3600),
            trouble: Some("Cursio on me@older is older than this one".to_string()),
        });
    });
    assert_eq!(line, "usage foot: Usage, Cursio on me@older is older than this one, card shut");
    assert_eq!(drawn, parts(&["card-usage", "card-usage-block", "card-usage-words"]));
    // A computer that the config does not name any more has nothing to be asked: no foot.
    let (line, drawn) = foot_in(cx, |ws| ws.machine = Some("gone".to_string()));
    assert_eq!(line, "");
    assert_eq!(drawn, Vec::<String>::new());
}
