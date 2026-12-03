//! The models of omp to switch to, as the picker lists them (`/model`, and the model chip of an omp Thread): a row for each model with the
//! figures that omp's own picker has (intelligence, speed, window, price), the badges, the roles each model is set for, and under the list
//! the lit model's facts. The figures are what the catalog of omp says (`chat::ModelFact`, kept by `acp::omp_facts`), and a model that omp
//! says nothing of is a row with no figures. Nothing here draws or asks omp anything: a pick is the Thread's existing way of setting a model.

use super::picker::{Action, Badge, Chip, Column, Do, Glance, Group, Item, Layout, Mood, Props, Size};
use crate::assets;
use crate::chat::ModelFact;
use crate::chat_ui::model_marks::{self, Lead};
use std::collections::BTreeMap;

/// A role of omp's own (`smol`, `slow`, `plan` ...) and the model that the person's config gives it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::chat_ui) struct Role {
    pub name: String,
    /// The model as the config writes it: `provider/id`.
    pub model: String,
    /// The level of thinking written after a colon (`high`), or none.
    pub thinking: String,
}

/// The roles in a config's own order of the five that omp names first, then the rest by name. A value is `provider/id` with a level after a
/// colon where there is one (`anthropic/claude-x:high`); a value that names no model is skipped.
pub(super) fn roles_of(config: &BTreeMap<String, String>) -> Vec<Role> {
    let first = crate::acp::omp_rpc::CANONICAL_OMP_ROLES.iter().copied();
    let names: Vec<&str> = first.chain(config.keys().map(String::as_str).filter(|name| !crate::acp::omp_rpc::CANONICAL_OMP_ROLES.contains(name))).collect();
    names
        .into_iter()
        .filter_map(|name| {
            let value = config.get(name)?.trim();
            if value.is_empty() {
                return None;
            }
            let (model, thinking) = match value.rsplit_once(':') {
                // The level is the word after the last colon when it is one of omp's; a model id may carry a colon of its own (`:free`).
                Some((model, level)) if is_level(level) => (model, level),
                _ => (value, ""),
            };
            Some(Role { name: name.to_string(), model: model.to_string(), thinking: thinking.to_string() })
        })
        .collect()
}

fn is_level(word: &str) -> bool {
    matches!(word, "off" | "auto" | "minimal" | "low" | "medium" | "high" | "xhigh" | "inherit")
}

/// A count of tokens in the short way: `900`, `8k`, `8.5k`, `131k`, `1M`, `1.5M`. From ten thousand the thousands are whole.
pub(super) fn count_words(tokens: u64) -> String {
    match tokens {
        0..=999 => tokens.to_string(),
        1_000..=9_999 => format!("{:.1}k", tokens as f64 / 1_000.0).replace(".0k", "k"),
        10_000..=999_499 => format!("{}k", (tokens as f64 / 1_000.0).round() as u64),
        _ => {
            // Millions, with one decimal that is dropped when it is a zero. The letter is pushed on its own, so that the words lint does not read it
            // as a time.
            let mut text = format!("{:.1}", tokens as f64 / 1_000_000.0);
            if text.ends_with(".0") {
                text.truncate(text.len() - 2);
            }
            text.push('M');
            text
        }
    }
}

/// The speed the catalog estimates, an integer from ten up and one decimal below, with a `~` in front: it is the catalog's own figure, not
/// what omp measured.
pub(super) fn speed_words(tps: f64) -> String {
    if tps >= 10.0 { format!("~{}", tps.round() as u64) } else { format!("~{tps:.1}") }
}

/// One leg of a price per million tokens: `3`, `0.25`, `12.5`; at most two places, none that are zeros, more where the price is under a cent.
pub(super) fn price_leg(value: f64) -> String {
    if value > 0.0 && value < 0.01 {
        return format!("{value}");
    }
    let text = if value >= 100.0 {
        format!("{}", value.round() as u64)
    } else if value >= 10.0 {
        format!("{value:.1}")
    } else {
        format!("{value:.2}")
    };
    if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').to_string() } else { text }
}

/// Where the price stands among the facts of a row: the last of the four columns (intelligence, speed, window, price).
pub(super) const PRICE_COLUMN: usize = 3;

/// Whether the model costs nothing: omp says so (`free`), or it gives a price of zero for both what goes in and what comes out.
pub(super) fn is_free(fact: &ModelFact) -> bool {
    match fact.pricing.as_str() {
        "free" => true,
        "" => fact.price_in == Some(0.0) && fact.price_out == Some(0.0),
        _ => false,
    }
}

/// The price column: `free`, the state omp declares (`included`, `varies`), `$3\u{b7}15`, or nothing where omp gave no price.
pub(super) fn price_words(fact: &ModelFact) -> String {
    match fact.pricing.as_str() {
        "free" => return tr!("free").to_string(),
        "included" => return tr!("included").to_string(),
        "variable" => return tr!("varies").to_string(),
        "unknown" => return tr!("unknown").to_string(),
        _ => {}
    }
    if is_free(fact) {
        return tr!("free").to_string();
    }
    match (fact.price_in, fact.price_out) {
        (Some(input), Some(output)) => format!("${}\u{b7}{}", price_leg(input), price_leg(output)),
        _ => String::new(),
    }
}

/// The price in the preview: `$3 in \u{b7} $15 out \u{b7} $0.3 cache`, or the state omp declares in words.
pub(super) fn price_detail(fact: &ModelFact) -> String {
    match fact.pricing.as_str() {
        "free" => return tr!("free").to_string(),
        "included" => return tr!("included").to_string(),
        "variable" => return tr!("price varies").to_string(),
        "unknown" => return tr!("price unknown").to_string(),
        _ => {}
    }
    let mut parts = Vec::new();
    if let Some(input) = fact.price_in {
        parts.push(tr_f!("${} in", price_leg(input)));
    }
    if let Some(output) = fact.price_out {
        parts.push(tr_f!("${} out", price_leg(output)));
    }
    if fact.price_cache.is_some_and(|cache| cache > 0.0) {
        parts.push(tr_f!("${} cache", price_leg(fact.price_cache.unwrap_or_default())));
    }
    parts.join(" \u{b7} ")
}

/// The roles that this model is set for, as chips in the order of `roles`.
fn chips_of(fact: &ModelFact, roles: &[Role]) -> Vec<Chip> {
    roles.iter().filter(|role| role.model == fact.value || role.model == fact.id).map(|role| Chip { text: role.name.clone(), by_hand: true, current: false }).collect()
}

/// What is said of a model under the list: its name, the facts one after the other, the roles it is set for, and a warning where the
/// Thread is longer than the model's window (omp compacts it first).
fn glance_of(fact: &ModelFact, current: bool, roles: &[Role], used: Option<u64>) -> Glance {
    let mut facts: Vec<(String, String)> = Vec::new();
    if let Some(window) = fact.window {
        facts.push((tr!("ctx").to_string(), count_words(window)));
    }
    if let Some(out) = fact.max_out {
        facts.push((tr!("out").to_string(), count_words(out)));
    }
    let price = price_detail(fact);
    if !price.is_empty() {
        facts.push((tr!("price").to_string(), tr_f!("{price} per M", price = price)));
    }
    facts.push((tr!("reasoning").to_string(), if fact.reasoning { tr!("yes") } else { tr!("no") }.to_string()));
    if fact.vision {
        facts.push((tr!("vision").to_string(), tr!("yes").to_string()));
    }
    if let Some(int) = fact.intelligence {
        facts.push((tr!("intelligence").to_string(), format!("{}", int.round() as u64)));
    }
    if let Some(speed) = fact.speed {
        facts.push((tr!("speed").to_string(), tr_f!("{} t/s", speed_words(speed))));
    }
    let mut chips = Vec::new();
    if current {
        chips.push(Chip { text: tr!("current").to_string(), by_hand: true, current: true });
    }
    chips.extend(chips_of(fact, roles));
    let warn = match (used, fact.window) {
        (Some(used), Some(window)) if used > window => {
            tr_f!("The Thread is {} and this model reads {}: omp compacts it first.", count_words(used), count_words(window))
        }
        _ => String::new(),
    };
    let blurb = fact.blurb.trim();
    if !blurb.is_empty() {
        facts.push((tr!("about").to_string(), blurb.to_string()));
    }
    Glance { title: fact.name.clone(), facts, turns: Vec::new(), chips, warn }
}

/// One row for a model, which starts with `lead`: the mark of its company where the list has two companies or more (`props` says).
fn row(fact: &ModelFact, current: bool, roles: &[Role], used: Option<u64>, lead: Lead) -> Item {
    let mut badges: Vec<Badge> = Vec::new();
    if let (Some(used), Some(window)) = (used, fact.window)
        && used > window
    {
        badges.push(Badge::new(&format!("ctx>{}", count_words(window)), Mood::Warn, tr!("The Thread is longer than this model reads: omp compacts it before it switches")));
    }
    if fact.new {
        badges.push(Badge::new(tr!("new"), Mood::New, tr!("A model that was released lately")));
    }
    if fact.beta {
        badges.push(Badge::new(tr!("beta"), Mood::Warn, tr!("A model that is still in preview")));
    }
    if is_free(fact) && fact.pricing != "included" {
        badges.push(Badge::new(tr!("free"), Mood::Good, tr!("This model costs nothing")));
    }
    if fact.recommended {
        badges.push(Badge::new(tr!("recommended"), Mood::Plain, tr!("One of the models its provider recommends")));
    }
    badges.truncate(3);
    let dim_to = if !fact.provider.is_empty() && fact.value.starts_with(&format!("{}/", fact.provider)) { fact.provider.chars().count() + 1 } else { 0 };
    Item {
        id: fact.value.clone(),
        label: fact.value.clone(),
        dim_to,
        mono: true,
        lead,
        facts: vec![
            fact.intelligence.map(|int| format!("{}", int.round() as u64)).unwrap_or_default(),
            fact.speed.map(speed_words).unwrap_or_default(),
            fact.window.map(count_words).unwrap_or_default(),
            price_words(fact),
        ],
        // The price, which is the last of the facts, is good news where the model costs nothing.
        good_facts: if is_free(fact) { vec![PRICE_COLUMN] } else { Vec::new() },
        badges,
        chips: chips_of(fact, roles),
        group: 0,
        tip: fact.name.clone(),
        glance: Some(glance_of(fact, current, roles, used)),
        current,
        also: format!("{} {}", fact.name, if is_free(fact) { "free" } else { "" }),
        role: false,
        ..Item::default()
    }
}

/// A row for a role, which is listed when the search begins with `@`: its name, and the model that it is set for. Picking it switches to that
/// model, as omp's own picker does for a quick role.
fn role_row(role: &Role, models: &[ModelFact], current: &str) -> Item {
    let fact = models.iter().find(|fact| fact.value == role.model || fact.id == role.model);
    let value = fact.map_or_else(|| role.model.clone(), |fact| fact.value.clone());
    let detail = if role.thinking.is_empty() { role.model.clone() } else { format!("{} \u{b7} {}", role.model, role.thinking) };
    Item {
        id: value.clone(),
        label: format!("@{}", role.name),
        detail,
        mono: true,
        current: value == current,
        group: 0,
        tip: tr_f!("The model that the role {} is set for", role.name),
        glance: fact.map(|fact| glance_of(fact, value == current, &[], None)),
        role: true,
        ..Item::default()
    }
}

/// The picker of the models. `facts` are what omp says of its models, in its order; `current` is the model in use (`provider/id`);
/// `roles` come from the person's config; `used` is how many tokens the Thread holds now, where the agent says.
pub(super) fn props(facts: &[ModelFact], current: &str, roles: &[Role], used: Option<u64>) -> Props {
    // The company of each model is read by the one rule that the menu's list reads by (`model_marks::marks_among`): a window of models of one
    // company has no mark, one of two or more has the mark of each, and a model whose company has no logo keeps the place of one.
    let marks = model_marks::marks_among(&facts.iter().map(|fact| (fact.provider.as_str(), fact.value.as_str(), fact.name.as_str())).collect::<Vec<_>>());
    let has_marks = model_marks::any_mark(&marks);
    let mut items: Vec<Item> =
        facts.iter().zip(&marks).map(|(fact, mark)| row(fact, fact.value == current, roles, used, model_marks::lead_of(*mark, has_marks))).collect();
    items.extend(roles.iter().map(|role| role_row(role, facts, current)));
    Props {
        title: tr!("Switch model").to_string(),
        subtitle: tr!("Session only. A role's model is set in Settings.").to_string(),
        placeholder: tr!("Search models, @ for roles\u{2026}").to_string(),
        icon: assets::ZAP,
        noun: tr_const!("models"),
        size: Size::Md,
        layout: Layout::Rows,
        columns: vec![
            Column { head: tr!("Int"), width: 32.0 },
            Column { head: "t/s", width: 40.0 },
            Column { head: tr!("Ctx"), width: 40.0 },
            Column { head: "$/M", width: 76.0 },
        ],
        groups: vec![Group { label: String::new() }],
        items,
        actions: actions(),
        empty: tr!("No models to list").to_string(),
        ..Props::default()
    }
}

/// The buttons of the foot: Close, and Use for session, the main one. omp's own window has a third, `Task model`, at the left; it is not drawn
/// here: omp has no call over RPC that sets the model of its tasks (a role is a line of its config, set in Settings), and a button that is drawn
/// and does nothing is worse than none (`build72_omp_windows_2` q1).
pub(super) fn actions() -> Vec<Action> {
    vec![
        Action { what: Do::Close, label: tr!("Close").to_string(), key: tr!("Esc"), primary: false, left: false, off: None },
        Action { what: Do::Pick, label: tr!("Use for session").to_string(), key: "\u{21b5}", primary: true, left: false, off: None },
    ]
}

/// What omp says of the model that the menu offers as `value`: its facts where it told them, else a model with a name and no figures.
pub(super) fn fact_for(value: &str, title: &str, facts: &[ModelFact]) -> ModelFact {
    if let Some(found) = facts.iter().find(|fact| fact.value == value) {
        return found.clone();
    }
    let (provider, id) = value.split_once('/').unwrap_or(("", value));
    ModelFact { value: value.to_string(), provider: provider.to_string(), id: id.to_string(), name: if title.is_empty() { id.to_string() } else { title.to_string() }, ..ModelFact::default() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fact(value: &str) -> ModelFact {
        let (provider, id) = value.split_once('/').unwrap_or(("", value));
        ModelFact { value: value.into(), provider: provider.into(), id: id.into(), name: id.into(), ..ModelFact::default() }
    }

    fn catalog() -> Vec<ModelFact> {
        vec![
            ModelFact { intelligence: Some(24.4), speed: Some(48.2), window: Some(1_000_000), max_out: Some(131_072), price_in: Some(0.0), price_out: Some(0.0), reasoning: true, ..fact("nvidia/glm-5.2") },
            ModelFact {
                intelligence: Some(61.0),
                speed: Some(85.0),
                window: Some(200_000),
                price_in: Some(3.0),
                price_out: Some(15.0),
                price_cache: Some(0.3),
                new: true,
                recommended: true,
                vision: true,
                ..fact("anthropic/claude-x")
            },
            ModelFact { window: Some(8_000), price_in: Some(0.15), price_out: Some(0.5), beta: true, ..fact("local/small-8k") },
            fact("openai/gpt-no-figures"),
        ]
    }

    #[test]
    fn a_count_of_tokens_is_said_short() {
        for (tokens, said) in [(0, "0"), (900, "900"), (1_000, "1k"), (8_000, "8k"), (131_072, "131k"), (200_000, "200k"), (999_499, "999k"), (1_000_000, "1M"), (1_500_000, "1.5M"), (2_000_000, "2M")] {
            assert_eq!(count_words(tokens), said, "{tokens}");
        }
    }

    #[test]
    fn the_speed_is_a_whole_number_from_ten_and_has_a_decimal_under_it_and_is_marked_as_the_catalogs() {
        assert_eq!((speed_words(48.2).as_str(), speed_words(85.0).as_str(), speed_words(9.46).as_str(), speed_words(0.5).as_str()), ("~48", "~85", "~9.5", "~0.5"));
    }

    #[test]
    fn a_price_leg_has_no_trailing_zeros_and_a_small_price_keeps_its_places() {
        for (value, said) in [(3.0, "3"), (15.0, "15"), (0.15, "0.15"), (0.5, "0.5"), (12.5, "12.5"), (0.3, "0.3"), (150.0, "150"), (0.001, "0.001"), (10.0, "10")] {
            assert_eq!(price_leg(value), said, "{value}");
        }
    }

    #[test]
    fn the_price_column_says_free_the_declared_state_or_the_two_legs() {
        let facts = catalog();
        assert_eq!(price_words(&facts[0]), "free", "a price of zero both ways");
        assert_eq!(price_words(&facts[1]), "$3\u{b7}15");
        assert_eq!(price_words(&facts[2]), "$0.15\u{b7}0.5");
        assert_eq!(price_words(&facts[3]), "", "no price said is no price shown, and not free");
        assert_eq!(price_words(&ModelFact { pricing: "included".into(), ..fact("a/b") }), "included");
        assert_eq!(price_words(&ModelFact { pricing: "variable".into(), ..fact("a/b") }), "varies");
        assert_eq!(price_words(&ModelFact { pricing: "free".into(), ..fact("a/b") }), "free");
    }

    #[test]
    fn the_price_in_the_preview_names_each_leg() {
        assert_eq!(price_detail(&catalog()[1]), "$3 in \u{b7} $15 out \u{b7} $0.3 cache");
        assert_eq!(price_detail(&catalog()[2]), "$0.15 in \u{b7} $0.5 out");
        assert_eq!(price_detail(&ModelFact { pricing: "variable".into(), ..fact("a/b") }), "price varies");
    }

    // The test of the initials squares (`the_mark_of_a_provider_is_two_letters`) is gone with them, by f6 of `fix110`: the window draws the logo of the
    // company that made the model, by the one rule of `model_marks` that the menu's list has, and this is the test of how the rows come by it.
    #[test]
    fn the_rows_have_the_mark_of_their_company_where_the_models_are_of_two_companies_or_more_and_none_where_they_are_of_one() {
        use crate::chat_ui::model_marks::Provider;
        let leads = |facts: &[ModelFact]| props(facts, "", &[], None).items.iter().map(|item| item.lead).collect::<Vec<_>>();
        // GLM is Zhipu's (a company, with no logo in the set), Claude Anthropic's, a local model has no company, GPT is OpenAI's.
        assert_eq!(
            leads(&catalog()),
            [Lead::Place, Lead::Mark(Provider::Anthropic, "cursio/logo-claude.svg"), Lead::Place, Lead::Mark(Provider::OpenAi, "cursio/logo-codex.svg")]
        );
        let one = [fact("anthropic/claude-x"), fact("anthropic/claude-y")];
        assert!(leads(&one).iter().all(|lead| *lead == Lead::Nothing), "models of one company have no mark: {:?}", leads(&one));
        assert!(leads(&[]).is_empty());
    }

    #[test]
    fn a_row_has_the_four_figures_in_the_columns_and_a_blank_where_omp_said_none() {
        let p = props(&catalog(), "anthropic/claude-x", &[], None);
        let glm = &p.items[0];
        assert_eq!(glm.facts, ["24", "~48", "1M", "free"]);
        assert_eq!(p.items[1].facts, ["61", "~85", "200k", "$3\u{b7}15"]);
        assert_eq!(p.items[3].facts, ["", "", "", ""], "a model with no figures has empty cells and no zeros");
        assert_eq!(p.columns.iter().map(|column| column.head).collect::<Vec<_>>(), ["Int", "t/s", "Ctx", "$/M"]);
    }

    #[test]
    fn the_provider_part_of_the_label_is_the_part_that_is_dim() {
        let p = props(&catalog(), "", &[], None);
        assert_eq!((p.items[0].label.as_str(), p.items[0].dim_to), ("nvidia/glm-5.2", "nvidia/".len()));
        let routed = props(&[ModelFact { provider: "openrouter".into(), ..fact("vendor/model:free") }], "", &[], None);
        assert_eq!(routed.items[0].dim_to, 0, "a router's own slash is not the provider's");
    }

    #[test]
    fn the_badges_are_free_new_beta_and_recommended_and_no_row_has_more_than_three() {
        let p = props(&catalog(), "", &[], None);
        let words = |at: usize| p.items[at].badges.iter().map(|badge| badge.text.as_str()).collect::<Vec<_>>();
        assert_eq!(words(0), ["free"]);
        assert_eq!(words(1), ["new", "recommended"]);
        assert_eq!(words(2), ["beta"]);
        assert!(words(3).is_empty());
        let loud = ModelFact { new: true, beta: true, recommended: true, pricing: "free".into(), window: Some(1_000), ..fact("a/b") };
        let loud = props(&[loud], "", &[], Some(5_000)).items.remove(0);
        assert_eq!(loud.badges.len(), 3, "cut at three, the warning first");
        assert_eq!(loud.badges[0].text, "ctx>1k");
    }

    #[test]
    fn a_model_that_is_longer_than_the_thread_can_hold_says_ctx_over_its_window_and_the_preview_says_why() {
        let p = props(&catalog(), "", &[], Some(300_000));
        let words = |at: usize| p.items[at].badges.iter().map(|badge| badge.text.clone()).collect::<Vec<_>>();
        assert_eq!(words(1)[0], "ctx>200k", "the window is 200k and the Thread is 300k");
        assert!(!words(0).contains(&"ctx>1M".to_string()), "the window of 1M holds it");
        let glance = p.items[1].glance.as_ref().unwrap();
        assert_eq!(glance.warn, "The Thread is 300k and this model reads 200k: omp compacts it first.");
        assert!(props(&catalog(), "", &[], None).items[1].glance.as_ref().unwrap().warn.is_empty(), "no usage said, no warning");
    }

    #[test]
    fn the_model_in_use_is_marked_and_says_current() {
        let p = props(&catalog(), "anthropic/claude-x", &[], None);
        assert_eq!(p.items.iter().filter(|item| item.current).count(), 1);
        assert!(p.items[1].current);
        assert_eq!(p.items[1].glance.as_ref().unwrap().chips[0], Chip { text: "current".into(), by_hand: true, current: true });
    }

    #[test]
    fn the_roles_come_from_the_config_the_five_first_and_a_level_is_split_from_the_model() {
        let mut config = BTreeMap::new();
        config.insert("slow".to_string(), "openai/gpt-x:high".to_string());
        config.insert("default".to_string(), "anthropic/claude-x".to_string());
        config.insert("zeta".to_string(), "vendor/model:free".to_string());
        config.insert("smol".to_string(), "  ".to_string());
        let roles = roles_of(&config);
        assert_eq!(roles.iter().map(|role| role.name.as_str()).collect::<Vec<_>>(), ["default", "slow", "zeta"], "the canonical order, an empty value skipped, the rest after");
        assert_eq!((roles[1].model.as_str(), roles[1].thinking.as_str()), ("openai/gpt-x", "high"));
        assert_eq!((roles[2].model.as_str(), roles[2].thinking.as_str()), ("vendor/model:free", ""), "a colon that is not a level is the model's own");
    }

    #[test]
    fn a_model_has_a_chip_for_each_role_that_is_set_to_it() {
        let roles = vec![
            Role { name: "default".into(), model: "anthropic/claude-x".into(), thinking: String::new() },
            Role { name: "smol".into(), model: "nvidia/glm-5.2".into(), thinking: String::new() },
            Role { name: "plan".into(), model: "anthropic/claude-x".into(), thinking: "high".into() },
        ];
        let p = props(&catalog(), "", &roles, None);
        assert_eq!(p.items[1].chips.iter().map(|chip| chip.text.as_str()).collect::<Vec<_>>(), ["default", "plan"]);
        assert_eq!(p.items[0].chips.len(), 1);
        assert!(p.items[3].chips.is_empty());
        assert!(p.items.iter().filter(|item| !item.role).all(|item| item.chips.iter().all(|chip| chip.by_hand)), "only the roles the config sets are drawn: omp's own pick is not told over RPC");
    }

    #[test]
    fn the_roles_are_rows_of_their_own_that_the_at_sign_lists() {
        let roles = vec![Role { name: "smol".into(), model: "nvidia/glm-5.2".into(), thinking: "low".into() }];
        let p = props(&catalog(), "", &roles, None);
        let role = p.items.iter().find(|item| item.role).expect("a row for the role");
        assert_eq!((role.label.as_str(), role.id.as_str(), role.detail.as_str()), ("@smol", "nvidia/glm-5.2", "nvidia/glm-5.2 \u{b7} low"));
        assert_eq!(p.items.iter().filter(|item| !item.role).count(), 4, "the models are still four");
    }

    #[test]
    fn the_foot_has_two_buttons_and_the_main_one_is_last_and_task_model_is_not_drawn() {
        // Mended to the NEW fact (q1 of `build72_omp_windows_2`): the foot had three buttons, and the first, `Task model`, was drawn off because omp
        // has no call for it; a button that does nothing is gone, and the line says so here rather than loosening the pin.
        let foot = actions();
        let labels: Vec<&str> = foot.iter().map(|action| action.label.as_str()).collect();
        assert_eq!(labels, ["Close", "Use for session"]);
        assert!(actions().last().is_some_and(|action| action.primary && action.what == Do::Pick));
        assert!(foot.iter().all(|action| action.off.is_none() && !action.left), "no button of the foot is drawn off, and none stands apart at the left");
        assert!(foot.iter().all(|action| action.what != Do::PickOther), "the window has no other way of picking");
    }

    #[test]
    fn a_model_that_omp_told_nothing_of_is_a_row_with_a_name_and_no_figures() {
        let facts = catalog();
        assert_eq!(fact_for("anthropic/claude-x", "ignored", &facts).intelligence, Some(61.0));
        let bare = fact_for("vendor/other", "Other model", &facts);
        assert_eq!((bare.value.as_str(), bare.provider.as_str(), bare.id.as_str(), bare.name.as_str()), ("vendor/other", "vendor", "other", "Other model"));
        assert!(bare.intelligence.is_none() && bare.window.is_none() && bare.price_in.is_none());
        assert_eq!(fact_for("plain", "", &[]).name, "plain");
        let row = props(&[bare], "", &[], None).items.remove(0);
        assert_eq!(row.facts, ["", "", "", ""]);
    }

    #[test]
    fn no_row_has_a_figure_that_is_not_a_figure_of_its_model() {
        // A hostile catalog: zero, huge and missing figures must not make a row that reads wrong.
        let odd = ModelFact { window: Some(u64::MAX), speed: Some(0.0), intelligence: Some(1e300), ..fact("a/b") };
        let row = props(&[odd], "", &[], Some(u64::MAX)).items.remove(0);
        assert_eq!(row.facts.len(), 4);
        assert!(row.badges.len() <= 3);
    }
}
