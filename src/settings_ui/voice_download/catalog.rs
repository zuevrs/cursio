//! Offline previews. Only an exact plan can opt into Hugging Face redirects.
use super::store::{Plan, Source};

#[derive(serde::Deserialize)]
pub(super) struct Voice<'a> {
    pub id: &'a str,
    pub name: &'a str,
    path: &'a str,
    #[serde(borrow)]
    hashes: [&'a str; 2],
    sizes: [u64; 2],
}

impl Voice<'_> {
    pub(super) fn language(&self) -> &str {
        self.path.split('/').next().unwrap_or_default()
    }

    pub fn plan(&self) -> Plan {
        Plan {
            source: Source {
                url: format!("https://huggingface.co/rhasspy/piper-voices/resolve/{REVISION}/{}", self.path),
                hashes: self.hashes.map(str::to_owned),
            },
            sizes: self.sizes,
        }
    }
}

pub(super) fn find(key: &str) -> Option<&'static Voice<'static>> {
    let (model, config) = key.split_once('-')?;
    VOICES.iter().find(|voice| voice.hashes == [model, config])
}

pub(super) const REVISION: &str = "6992629d6fdfcf57cbf19cae34e747a532a390f6";

pub(super) static VOICES: std::sync::LazyLock<Vec<Voice<'static>>> = std::sync::LazyLock::new(|| {
    serde_json::from_str(include_str!("piper.json")).expect("invalid bundled voice catalog")
});

#[test]
fn catalog_choices_are_unambiguous_and_meet_the_download_contract() {
    let mut keys = std::collections::HashSet::new();
    let mut ids = std::collections::HashSet::new();
    assert!(!VOICES.is_empty());
    for choice in VOICES.iter() {
        let plan = choice.plan();
        let [model, config] = choice.hashes;
        assert_eq!(Source::parse([&plan.source.url, model, config]).unwrap(), plan.source);
        assert!(plan.sizes.iter().all(|size| *size > 0));
        assert!(keys.insert(plan.source.key()) && ids.insert(choice.id));
        assert_eq!(find(&plan.source.key()).unwrap().id, choice.id);
    }
}
