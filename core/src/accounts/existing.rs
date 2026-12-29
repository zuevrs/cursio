use super::*;

/// The words for a folder of an account that is a link and not a folder: it is left alone, since what it points at is not the accounts' own.
fn link_words(profile: &str, dir: &Path) -> String {
    format!("The folder of {profile} is a link, not a folder, so it is left alone: {}", dir.display())
}

/// What is at the folder of an account, looked at without following a link: `Ok(true)` for a folder, `Ok(false)` for no folder at all (an account that only the store
/// knows), and an error, in the words of the window, for a link or a file, which an account is not and which are never moved or deleted.
pub(super) fn account_folder(profile: &str, dir: &Path) -> Result<bool, String> {
    match std::fs::symlink_metadata(dir) {
        Ok(meta) if meta.file_type().is_symlink() => Err(link_words(profile, dir)),
        #[cfg(windows)]
        Ok(meta) if std::os::windows::fs::MetadataExt::file_attributes(&meta) & 0x400 != 0 => Err(link_words(profile, dir)),
        Ok(meta) if meta.is_dir() => Ok(true),
        Ok(_) => Err(format!("{} is a file, not a folder, so it is left alone", dir.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(crate::io_words::cannot("look at", dir.display(), &e)),
    }
}

/// `Switch account` at the press, for a Thread that works in `folder`: it switches to `offered`, the account that the button named when it was drawn, and to no other. What was true when the offer was
/// drawn can be false at the press: the account met its own limit in another Thread since, or the folder's project was given an account of its own. The press then changes nothing and says why. An
/// account that is still working is switched to even if it is no longer the first in line: the person was told which, and what the order says at the press is for the offer that is drawn next.
pub fn switch_to_offered_in(base: &Path, product: Product, folder: Option<&Path>, offered: &str, now: i64) -> Result<ProfileInfo, String> {
    switch_existing(base, product, offered, now, Switch::Click(folder))
}

#[derive(Clone, Copy)]
pub(super) enum Switch<'a> {
    Click(Option<&'a Path>),
    Automatic(Option<&'a str>),
}

/// Automatic handoffs belong to the selection that encountered the limit, including the unmanaged login.
pub(super) fn switch_existing(
    base: &Path,
    product: Product,
    offered: &str,
    now: i64,
    source: Switch<'_>,
) -> Result<ProfileInfo, String> {
    let offered = valid_profile_name(offered)?;
    let _lock = lock_store(base)?;
    let mut store = read_store(base)?;
    if let Switch::Click(Some(folder)) = source
        && project_account_of(base, &store, product, folder).is_some()
    {
        return Err("This project works on an account of its own and stays on it".to_string());
    }
    let active = store.products.get(product_slug(product)).and_then(|ps| ps.active.as_deref());
    if let Switch::Automatic(owner) = source
        && (owner != active || !rotation_enabled(&store, product))
    {
        return Err(tr!("The active account changed").to_string());
    }
    if !profile_names_in(base, &store, product).iter().any(|name| name == offered) {
        return Err(format!("There is no account called {offered}"));
    }
    require_folder(base, product, offered)?;
    let wanted = build_profile_info(base, &store, product, offered, now);
    if wanted.status.is_exhausted(now) {
        return Err(format!("{offered} has reached its limit since this was offered"));
    }
    refuse_a_twin(base, &store, product, offered)?;
    activate_existing(base, &mut store, product, offered, now)
}

/// A delayed result or offer cannot create a login. Only an explicit setup can do that.
pub(super) fn require_folder(base: &Path, product: Product, profile: &str) -> Result<(), String> {
    account_folder(product_slug(product), &base.join(product_slug(product)))?;
    let dir = profile_dir_in(base, product, profile);
    if !account_folder(profile, &dir)? {
        return Err(format!("There is no account called {profile}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atomic_file::kit;

    #[test]
    fn a_restart_rechecks_the_selection_and_the_folder_before_accepting_a_login() {
        let base = kit::folder("login-restart-selection");
        let product = Product::Codex;
        let now = 1_848_297_101;
        let first = add_in(&base, product, "birch", now).unwrap();
        let other = add_in(&base, product, "maple", now).unwrap();
        let separate = add_in(&base, Product::Claude, "birch", now).unwrap();
        let current = |path: &Path| profile_matches(&base, product, None, Some(path));
        assert!(current(&first.dir));
        use_profile_in(&base, product, "maple", now).unwrap();
        assert!(!current(&first.dir));
        assert!(!current(&separate.dir));
        assert!(current(&other.dir));
        let away = base.join("parked");
        std::fs::rename(&other.dir, &away).unwrap();
        assert!(!current(&other.dir));
        assert!(!profile_matches(&base, product, None, None));
        assert!(profile_matches(&base, Product::Claude, None, Some(&separate.dir)));
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&away, &other.dir).unwrap();
            assert!(!current(&other.dir));
            std::fs::remove_file(&other.dir).unwrap();
        }
        std::fs::rename(&away, &other.dir).unwrap();
        assert!(current(&other.dir));
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_delayed_availability_read_cannot_reopen_a_refused_offer_in_the_same_tick() {
        let base = kit::folder("login-limits-tie");
        let product = Product::Claude;
        let now = 1_847_321_087;
        add_in(&base, product, "elm", now).unwrap();
        let next = add_in(&base, product, "pine", now).unwrap();
        let file = next.dir.join("claude-limits.json");
        let tell = |when| {
            let reading = serde_json::json!({
                "rate_limits": { "five_hour": { "used_percentage": 31.0, "resets_at": now + 900 } },
                "seen_at": when
            });
            std::fs::write(&file, reading.to_string()).unwrap();
        };
        tell(now);
        assert!(another_ready_profile_in(&base, product, now).is_some());
        set_status_in(&base, product, "pine", QuotaStatus::Exhausted { reset_at: Some(now + 83) }, now).unwrap();
        assert!(switch_to_offered_in(&base, product, None, "pine", now).is_err());
        assert!(another_ready_profile_in(&base, product, now + 2).is_none());
        tell(now + 3);
        assert_eq!(switch_to_offered_in(&base, product, None, "pine", now + 3).unwrap().dir, next.dir);
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn refresh_failure_does_not_spend_a_project_or_rotate_a_login() {
        let base = kit::folder("refresh-project");
        let product = Product::Claude;
        let now = 1_849_234_191;
        let project = base.join("project");
        std::fs::create_dir_all(&project).unwrap();
        add_in(&base, product, "river", now).unwrap();
        add_in(&base, product, "brook", now).unwrap();
        use_for_project_in(&base, product, &project, Some("brook")).unwrap();
        let failure = "refresh_token_reused (HTTP 429, quota warning)";
        assert_eq!(QuotaStatus::from_error_message(failure, now), None);
        assert!(note_limit_of_project_in(&base, product, Some(&project), Some("brook"), failure, now).is_none());
        assert!(rotate_on_limit_with_error_in(&base, product, "river", Some(failure), now).unwrap().is_none());
        assert!(list_in(&base, Some(product), now).iter().all(|p| p.status == QuotaStatus::Ok));
        assert_eq!(active_profile_in(&base, product, now).unwrap().profile, "river");
        assert!(rotate_on_limit_with_error_in(&base, product, "river", Some("HTTP 429"), now + 1).unwrap().is_some());
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn a_missing_offer_stays_missing_until_restored_and_a_late_result_cannot_register_it() {
        let base = kit::folder("offer-disappears");
        let product = Product::Claude;
        let now = 1_798_900_000;
        add_in(&base, product, "north", now).unwrap();
        let other = add_in(&base, product, "west", now).unwrap();
        add_in(&base, Product::Codex, "west", now).unwrap();
        let away = base.join("away");
        std::fs::rename(&other.dir, &away).unwrap();
        let switch = || switch_to_offered_in(&base, product, None, "west", now);
        assert!(switch().is_err());
        assert!(another_ready_profile_in(&base, product, now).is_none());
        assert!(!standing::standings_in(&base, product, now, 0).iter().any(|row| row.place == standing::Place::Next));
        assert!(use_profile_in(&base, product, "west", now).is_err());
        assert!(!other.dir.exists());
        assert_eq!(active_profile_in(&base, product, now).unwrap().profile, "north");
        std::fs::rename(&away, &other.dir).unwrap();
        assert_eq!(switch().unwrap().dir, other.dir);
        remove_in_a_click(&base, product, "west").unwrap();
        assert!(set_status_in(&base, product, "west", QuotaStatus::Warning, now).is_err());
        assert!(!list_in(&base, Some(product), now).iter().any(|info| info.profile == "west"));
        assert_eq!(active_profile_in(&base, Product::Codex, now).unwrap().status, QuotaStatus::Ok);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn an_automatic_retry_cannot_override_a_new_selection_or_revoked_rotation() {
        let base = kit::folder("offer-owner");
        let product = Product::Claude;
        let now = 1_795_000_000;
        add_in_a_click(&base, product, "lake", now).unwrap();
        add_in_a_click(&base, product, "wood", now).unwrap();
        set_auto_rotate_in(&base, Some(product), true).unwrap();
        use_profile_in(&base, product, "wood", now).unwrap();
        assert!(switch_existing(&base, product, "lake", now, Switch::Automatic(None)).is_err());
        assert!(rotate_for_limit(&base, product, "lake", None, now, true).unwrap().is_none());
        set_auto_rotate_in(&base, Some(product), false).unwrap();
        assert!(switch_existing(&base, product, "lake", now, Switch::Automatic(Some("wood"))).is_err());
        assert_eq!(active_profile_in(&base, product, now).unwrap().profile, "wood");
        assert_eq!(switch_to_offered_in(&base, product, None, "lake", now).unwrap().profile, "lake");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_late_limit_after_deselection_cannot_rotate_the_personal_login() {
        let base = kit::folder("offer-deselected");
        let product = Product::Claude;
        let now = 1_798_500_000;
        add_in(&base, product, "peak", now).unwrap();
        add_in(&base, product, "vale", now).unwrap();
        set_auto_rotate_in(&base, Some(product), true).unwrap();
        remove_in_a_click(&base, product, "peak").unwrap();
        let outcome = on_rate_limit_of_in(&base, product, Some("vale"), "HTTP 429", now).unwrap();
        assert!(!outcome.auto_rotated && outcome.handoff_env.is_none());
        assert!(active_profile_in(&base, product, now).is_none());
        assert!(list_in(&base, Some(product), now).iter().any(|info| info.profile == "vale" && info.status.is_exhausted(now)));
        let _ = std::fs::remove_dir_all(&base);
    }
}
