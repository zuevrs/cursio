use super::*;

#[test]
fn cancel_retry_install_and_removal_follow_the_matching_verified_pair() {
    let first = &catalog::VOICES[0];
    let key = first.plan().source.key();
    let other = catalog::VOICES[1].plan().source.key();
    let partial = format!(".partial-{key}");
    assert_eq!(next_step(&[], &key, false), Step::Download);
    assert_eq!(next_step(&[], &key, true), Step::Retry);
    assert_eq!(next_step(std::slice::from_ref(&partial), &key, true), Step::Resume);
    assert_eq!(next_step(std::slice::from_ref(&partial), &other, false), Step::Download);
    let mut packs = vec![key.clone(), other.clone()];
    assert_eq!(next_step(&packs, &key, false), Step::Installed);
    assert!(selected_pack(&key, &format!("pack:{}", first.id)));
    assert!(!selected_pack(&partial, &format!("pack:{}", first.id)));
    packs.retain(|one| one != &key);
    assert_eq!(next_step(&packs, &key, false), Step::Download);
    assert_eq!(next_step(&packs, &other, false), Step::Installed);
}

#[test]
fn every_bundled_pack_is_reachable_by_its_language() {
    for voice in catalog::VOICES.iter() {
        assert!(matches!(voice.language(), "en" | "ru" | "de"));
        assert!(voice.plan().source.url.contains(&format!("/{}/", voice.language())));
    }
}
