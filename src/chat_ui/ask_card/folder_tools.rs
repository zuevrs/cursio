//! The card of the tool programs that a folder's own files name (`acp::folder_tools`): asked once, in the Thread, before the agent begins.
//!
//! It is no new kind of card. The program says it as a question of two offers, `Allow` and `Not now`, with the two ways that a permission
//! says its two (`allow_once`, `reject_once`); that is what lets the card draw them as the two buttons of a permission, under the question,
//! the quiet line and the sunken block of what would run, and not as two rows to pick from. Nothing else puts `ways` on a question (an
//! agent's own questions have none), so the test below is this card and only it.

use super::*;

/// The two ways that make the card.
const WAYS: [&str; 2] = ["allow_once", "reject_once"];

/// Whether `ask` is the card of a folder's programs.
pub(super) fn is_card(ask: &Ask) -> bool {
    ask.what == AskKind::Question
        && ask.offers.len() == 2
        && ask.shape.ways == WAYS
        && !ask.shape.multi
        && ask.shape.free.is_none()
        && ask.shape.step.is_none()
        && !ask.shape.kept
}

/// The foot of the card: `Not now` quiet at the left of the one primary button, `Allow`. There is no `Always allow`: what is kept (for this
/// folder and exactly these programs) is kept by the program when `Allow` is pressed, and it is not a second button.
pub(super) fn foot_of(ask: &Ask) -> Foot {
    Foot::Permit {
        allow: Verb { label: ask.offers[0].clone(), offer: 0 },
        reject: Some(Verb { label: ask.offers[1].clone(), offer: 1 }),
        always: None,
    }
}

/// What the line that the answered card leaves says of `Allow`: `Allowed`, as a permission's line does. `Not now` is said as it was, and any
/// other ask has no words of this card's.
pub(super) fn allowed_words(ask: &Ask, label: &str) -> Option<&'static str> {
    (is_card(ask) && ask.offers.first().is_some_and(|allow| allow == label)).then_some("Allowed")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(offers: &[&str], ways: &[&str]) -> Ask {
        Ask {
            id: 4,
            what: AskKind::Question,
            title: "This folder starts 2 tool programs for the agent: db, files.\n\nThe agent starts them with your rights.".to_string(),
            details: vec![Detail::Output("db: /opt/db/server --port 4000".to_string())],
            offers: offers.iter().map(|offer| offer.to_string()).collect(),
            shape: chat::Shape { ways: ways.iter().map(|way| way.to_string()).collect(), ..chat::Shape::default() },
            answer: None,
        }
    }

    #[test]
    fn the_card_is_a_question_of_two_offers_that_says_an_allow_and_a_refusal() {
        assert!(is_card(&card(&["Allow", "Not now"], &["allow_once", "reject_once"])));
        for (offers, ways) in [
            (&["Allow", "Not now"][..], &[][..]),
            (&["Allow", "Not now"], &["reject_once", "allow_once"]),
            (&["Allow", "Not now", "Always"], &["allow_once", "reject_once", "allow_always"]),
            (&["Allow"], &["allow_once"]),
        ] {
            assert!(!is_card(&card(offers, ways)), "{offers:?} {ways:?}");
        }
        let mut permission = card(&["Allow", "Not now"], &["allow_once", "reject_once"]);
        permission.what = AskKind::Permission;
        assert!(!is_card(&permission), "a permission has its own card");
        let mut several = card(&["Allow", "Not now"], &["allow_once", "reject_once"]);
        several.shape.multi = true;
        assert!(!is_card(&several), "a question in which several may be chosen is not this one");
    }

    #[test]
    fn the_spec_has_two_buttons_the_question_and_the_quiet_line_and_the_block_and_no_rows() {
        let ask = card(&["Allow", "Not now"], &["allow_once", "reject_once"]);
        let spec = spec_of(&ask, "other", None, None);
        assert_eq!(spec.question, "This folder starts 2 tool programs for the agent: db, files.");
        assert_eq!(spec.notes, ["The agent starts them with your rights."]);
        assert_eq!(spec.code, vec![Detail::Output("db: /opt/db/server --port 4000".to_string())]);
        assert!(spec.rows.is_empty() && spec.other.is_none(), "no rows to pick from and no words to write");
        assert_eq!(
            spec.foot,
            Foot::Permit {
                allow: Verb { label: "Allow".to_string(), offer: 0 },
                reject: Some(Verb { label: "Not now".to_string(), offer: 1 }),
                always: None,
            }
        );
        assert_eq!(spec.permit_acts(), [Act::Reject, Act::Allow], "Not now, then Allow: the one that matters is the last");
    }

    #[test]
    fn the_line_it_leaves_says_allowed_or_what_was_said() {
        let ask = card(&["Allow", "Not now"], &["allow_once", "reject_once"]);
        assert_eq!(answer_words(&ask, &chat::Answer { label: Some("Allow".into()), ok: true }), "Allowed");
        assert_eq!(answer_words(&ask, &chat::Answer { label: Some("Not now".into()), ok: false }), "Not now");
        assert_eq!(answer_words(&ask, &chat::Answer { label: None, ok: false }), "Not answered");
        // Another question that offers `Allow` first is no such card, and its line says what it was.
        let mut other = card(&["Allow", "Not now"], &[]);
        other.shape.ways.clear();
        assert_eq!(answer_words(&other, &chat::Answer { label: Some("Allow".into()), ok: true }), "Allow");
    }
}
