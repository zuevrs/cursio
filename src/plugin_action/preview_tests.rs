//! The yes that puts words where they go: once, as they were shown, and only where nothing that the words depend on has changed.

use super::anchors::mask;
use super::bind::{Binding, Stale, words_revision};
use super::outcome::Made;
use super::preview::{Delivery, Plan, Put, Shown};
use crate::plugin_host::actions::{Kind, Offer, Provider, Target};
use crate::scrollsave::SavedChip;

fn offer(target: Target) -> Offer {
    Offer { provider: Provider { plugin: "notes".into(), kind: Kind::Message, id: "task".into() }, plugin_name: "Notes".into(), title: "Task draft".into(), target }
}

fn binding() -> Binding {
    Binding { thread: "s#1".into(), account: "a".into(), revision: words_revision("the plan"), selection: None }
}

fn made(text: &str) -> Made {
    Made { text: text.into(), note: "from the plan".into(), hidden: 2 }
}

fn put_of(delivery: Result<Delivery, Stale>) -> Put {
    delivery.expect("a yes with nothing changed").put()
}

#[test]
fn a_yes_delivers_the_words_as_they_were_shown_to_the_place_of_the_line() {
    for (target, expect) in [
        (Target::Draft, Put::Draft("Task: fix it".into())),
        (Target::NewThread, Put::NewThread("Task: fix it".into())),
        (Target::Clipboard, Put::Clipboard("Task: fix it".into())),
    ] {
        let shown = Shown::new(binding(), offer(target), Plan::Put { target }, made("Task: fix it"), "12 characters".into());
        assert_eq!(shown.text(), "Task: fix it");
        assert_eq!((shown.target(), shown.note(), shown.hidden(), shown.given()), (target, "from the plan", 2, "12 characters"));
        assert_eq!(put_of(shown.accept(&binding())), expect);
    }
}

#[test]
fn every_place_has_its_own_words_for_where_and_for_the_way_on() {
    let words = |target| {
        let shown = Shown::new(binding(), offer(target), Plan::Put { target }, made("x"), String::new());
        (shown.goes_words(), shown.go_label())
    };
    let seen = [words(Target::Draft), words(Target::NewThread), words(Target::Clipboard)];
    for (at, (goes, go)) in seen.iter().enumerate() {
        assert!(!goes.is_empty() && !go.is_empty());
        for (other, (goes_other, go_other)) in seen.iter().enumerate() {
            assert!(at == other || (goes != goes_other && go != go_other), "two places that read alike are a place that cannot be told");
        }
    }
}

#[test]
fn a_late_answer_is_dropped_whole_whatever_moved_and_nothing_is_delivered() {
    let make = || Shown::new(binding(), offer(Target::Clipboard), Plan::Put { target: Target::Clipboard }, made("words"), String::new());
    assert_eq!(make().accept(&Binding { thread: "s#2".into(), ..binding() }).err(), Some(Stale::Thread));
    assert_eq!(make().accept(&Binding { account: "b".into(), ..binding() }).err(), Some(Stale::Account));
    assert_eq!(make().accept(&Binding { revision: words_revision("another"), ..binding() }).err(), Some(Stale::Words));
    assert_eq!(make().accept(&Binding { selection: Some(0..1), ..binding() }).err(), Some(Stale::Selection));
    assert!(make().accept(&binding()).is_ok());
}

#[test]
fn a_rewrite_is_shown_as_the_draft_will_hold_it_and_is_delivered_as_the_stretch_and_the_chips() {
    let text = "bug @a.rs here";
    let at = text.find('@').expect("a mention");
    let chips = vec![SavedChip { start: at, end: at + "@a.rs ".len(), id: "file:a.rs".into(), label: "a.rs".into() }];
    let masked = mask(text, 0..text.len(), &chips).expect("masked");
    let rebuilt = masked.rebuild(&format!("Bug report\n\nSee {}now", masked.anchors[0].mark)).expect("rebuilt");
    let plan = Plan::Replace { whole: true, range: 0..text.len(), was: text.to_string(), now: rebuilt.clone() };
    let shown = Shown::new(binding(), offer(Target::Draft), plan, made("a mark is in the words the plugin made"), String::new());
    assert_eq!(shown.text(), "Bug report\n\nSee @a.rs now", "the card says the words of the chip where the mark stood, not the mark");
    assert_eq!(shown.target(), Target::Draft);
    let whole = 0..text.len();
    match put_of(shown.accept(&binding())) {
        Put::Replace { range, now } => {
            assert_eq!(range, whole);
            assert_eq!(now, rebuilt);
            assert_eq!(now.text, "Bug report\n\nSee @a.rs now");
            assert_eq!(now.chips.len(), 1);
            assert_eq!(&now.text[now.chips[0].start..now.chips[0].end], "@a.rs ");
        }
        other => panic!("a rewrite goes back as a stretch and chips, not as {other:?}"),
    }
}
