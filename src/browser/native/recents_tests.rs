//! What the start page may remember of the pages that were opened: which addresses are kept at all, what a row calls them, and which list a page is in.

use super::recents::{label_of, safe_page, Recents, Scope, PAGES, SCOPES};

fn scope(computer: Option<&str>, project: Option<&str>) -> Scope {
    Scope { computer: computer.map(str::to_string), project: project.map(str::to_string), profile: "person".to_string() }
}

fn urls(recents: &Recents, scope: &Scope) -> Vec<String> {
    recents.list(scope).iter().map(|seen| seen.url.clone()).collect()
}

#[test]
fn an_address_of_the_web_is_kept_as_its_place_and_nothing_more() {
    let page = safe_page("http://localhost:5173/").expect("a dev server's page is kept");
    assert_eq!((page.url.as_str(), page.host.as_str(), page.path.as_str()), ("http://localhost:5173/", "localhost:5173", ""));
    let page = safe_page("  HTTPS://Example.COM:443/docs/intro  ").expect("the scheme and the host are the same in any case, and the default port is not said");
    assert_eq!((page.url.as_str(), page.host.as_str(), page.path.as_str()), ("https://example.com/docs/intro", "example.com", "/docs/intro"));
    assert_eq!(safe_page("http://example.com:80/").map(|page| page.host), Some("example.com".to_string()));
    assert_eq!(safe_page("http://[::1]:3000/app").map(|page| page.host), Some("[::1]:3000".to_string()), "an address in brackets keeps them");
    assert_eq!(safe_page("http://127.0.0.1:8080").map(|page| page.url), Some("http://127.0.0.1:8080/".to_string()), "no path is the root");
}

#[test]
fn what_is_not_a_page_of_the_web_is_not_kept() {
    for address in [
        "file:///Users/someone/notes.txt",
        "javascript:alert(1)",
        "data:text/html,<p>hi</p>",
        "about:blank",
        "blob:http://localhost:3000/7f5e1c",
        "ftp://example.com/pub",
        "chrome://settings",
        "localhost:3000",
        "",
        "   ",
        "http://",
        "http:///path",
        "https://:8080/",
        "http://localhost:99999/",
        "http://local host/",
        "http://localhost:3000/a b",
        "http://exa\u{7}mple.com/",
    ] {
        assert!(safe_page(address).is_none(), "{address:?} is no page that may be kept");
    }
}

#[test]
fn a_user_name_a_password_a_query_or_a_fragment_keep_the_page_out() {
    for address in [
        "https://user:secret@example.com/",
        "https://user@example.com/",
        "https://example.com@elsewhere.test/",
        "http://localhost:3000/?q=1",
        "http://localhost:3000/search?q=my+private+thing",
        "http://localhost:3000/#/settings",
        "http://localhost:3000/docs#install",
        "http://localhost:3000/?",
        "http://localhost:3000/a\\b",
    ] {
        assert!(safe_page(address).is_none(), "{address:?} carries more than a place");
    }
}

#[test]
fn a_way_of_signing_in_a_code_or_a_secret_keeps_the_page_out_in_whatever_form_it_is_written() {
    for address in [
        "https://example.com/login",
        "https://example.com/Login/",
        "https://example.com/users/sign-in",
        "https://example.com/users/Sign_In",
        "https://example.com/logout",
        "https://example.com/oauth/callback",
        "https://example.com/oauth2/authorize",
        "https://example.com/api/auth/session",
        "https://example.com/sso/saml",
        "https://example.com/account/reset-password",
        "https://example.com/settings/tokens",
        "https://example.com/verify",
        "https://example.com/checkout",
        "https://example.com/%6cogin",
        "https://example.com/login.html",
        "https://example.com/s/a1b2c3d4e5f6a7b8c9d0e1f2",
        "https://example.com/files/eyJhbGciOiJIUzI1NiJ9",
        "https://example.com/.env",
        "https://example.com/.git/config",
        "https://example.com/%2e%2e/etc",
        "https://example.com/a%2fb",
        "https://example.com/100%",
        "https://accounts.example.com/",
        "https://auth.localhost:9000/",
        "http://login.example.com/home",
    ] {
        assert!(safe_page(address).is_none(), "{address:?} is about signing in, a code or a secret");
    }
}

#[test]
fn an_ordinary_page_with_a_word_that_only_looks_like_one_of_them_is_kept() {
    for address in ["http://localhost:3000/keyboard", "http://localhost:3000/settings/profile", "http://localhost:3000/dashboard/overview", "http://localhost:3000/author/12", "http://localhost:3000/a-long-but-plain-article-title"] {
        assert!(safe_page(address).is_some(), "{address:?} says no sensitive word");
    }
}

#[test]
fn a_title_is_the_label_where_it_reads_as_a_title_and_the_place_where_it_does_not() {
    let page = safe_page("http://localhost:5173/settings/profile").unwrap();
    assert_eq!(label_of("Profile settings", &page), "Profile settings");
    assert_eq!(label_of("Profile\n  settings\t page", &page), "Profile settings page", "a title is one line");
    for title in ["", "   ", "Sign in", "Sign-in to continue", "Reset your password", "alice@example.com - Inbox", "https://example.com/x", "Your code is 482913", "www.example.com"] {
        assert_eq!(label_of(title, &page), "localhost:5173/settings/profile", "{title:?} is not what a row says");
    }
    let long = "w".repeat(300);
    assert_eq!(label_of(&long, &page).chars().count(), 80, "a long title is cut");
    let root = safe_page("http://localhost:5173/").unwrap();
    assert_eq!(label_of("", &root), "localhost:5173", "the root is its host");
}

#[test]
fn a_page_is_in_the_list_of_the_scope_it_was_seen_in_and_in_no_other() {
    let mut recents = Recents::default();
    let (here, there) = (scope(None, Some("/work/app")), scope(Some("devbox"), Some("/work/app")));
    assert!(recents.note(&here, "http://localhost:3000/", "App"));
    assert!(recents.note(&there, "http://localhost:3000/", "Their app"));
    assert_eq!(urls(&recents, &here), ["http://localhost:3000/"], "the same port on two Computers is two pages");
    assert_eq!(recents.list(&here)[0].label, "App");
    assert_eq!(recents.list(&there)[0].label, "Their app");
    let other_project = scope(None, Some("/work/other"));
    assert!(recents.list(&other_project).is_empty(), "another Project is offered nothing of this one");
    let no_project = scope(None, None);
    assert!(recents.list(&no_project).is_empty(), "a tab in no Project is not offered what a Project saw");
    let mut agent = here.clone();
    agent.profile = "pictures".to_string();
    assert!(recents.list(&agent).is_empty(), "another browser's pages are not this one's");
    assert_eq!(recents.len(), 2);
}

#[test]
fn the_page_seen_last_is_first_and_a_page_is_in_a_list_once() {
    let mut recents = Recents::default();
    let one = scope(None, Some("/work/app"));
    for address in ["http://localhost:3000/", "http://localhost:3000/a", "http://localhost:3000/b"] {
        assert!(recents.note(&one, address, ""));
    }
    assert_eq!(urls(&recents, &one), ["http://localhost:3000/b", "http://localhost:3000/a", "http://localhost:3000/"]);
    assert!(recents.note(&one, "http://localhost:3000/a", ""), "a page that comes back moves up");
    assert_eq!(urls(&recents, &one), ["http://localhost:3000/a", "http://localhost:3000/b", "http://localhost:3000/"]);
    assert!(!recents.note(&one, "http://localhost:3000/a", ""), "the page at the top that is seen again changes nothing");
    assert!(recents.note(&one, "http://localhost:3000", ""), "the root with and without its slash is one page, which moves up");
    assert_eq!(recents.list(&one).len(), 3);
    assert_eq!(recents.list(&one)[0].url, "http://localhost:3000/");
}

#[test]
fn a_title_that_comes_later_names_the_page_and_a_page_seen_again_without_one_keeps_its_name() {
    let mut recents = Recents::default();
    let one = scope(None, Some("/work/app"));
    assert!(recents.note(&one, "http://localhost:3000/inbox", ""));
    assert_eq!(recents.list(&one)[0].label, "localhost:3000/inbox", "until the page says its title, the place names it");
    assert!(recents.note(&one, "http://localhost:3000/inbox", "Inbox"));
    assert_eq!(recents.list(&one)[0].label, "Inbox");
    assert!(!recents.note(&one, "http://localhost:3000/inbox", "Inbox"), "the same title is nothing new");
    assert!(!recents.note(&one, "http://localhost:3000/inbox", ""), "a page that says nothing keeps its name");
    assert!(!recents.note(&one, "http://localhost:3000/inbox", "Sign in"), "a title that is not a title does not rename it");
    assert_eq!(recents.list(&one)[0].label, "Inbox");
}

#[test]
fn a_page_that_may_not_be_kept_changes_nothing() {
    let mut recents = Recents::default();
    let one = scope(None, Some("/work/app"));
    assert!(recents.note(&one, "http://localhost:3000/", "App"));
    for address in ["http://localhost:3000/login", "http://localhost:3000/?code=abc", "file:///etc/hosts", "https://u:p@localhost/"] {
        assert!(!recents.note(&one, address, "Anything"), "{address:?}");
    }
    assert_eq!(urls(&recents, &one), ["http://localhost:3000/"]);
    let none = scope(None, None);
    assert!(!recents.note(&none, "http://localhost:3000/login", ""));
    assert!(recents.list(&none).is_empty(), "and no list is made for it");
}

#[test]
fn a_list_and_the_number_of_lists_are_bounded() {
    let mut recents = Recents::default();
    let one = scope(None, Some("/work/app"));
    for n in 0..PAGES + 10 {
        recents.note(&one, &format!("http://localhost:3000/p{n}"), "");
    }
    assert_eq!(recents.list(&one).len(), PAGES);
    assert_eq!(recents.list(&one)[0].url, format!("http://localhost:3000/p{}", PAGES + 9), "the oldest are the ones that go");
    for n in 0..SCOPES + 5 {
        recents.note(&scope(None, Some(&format!("/work/p{n}"))), "http://localhost:3000/", "");
    }
    assert!(recents.list(&one).is_empty(), "the list that was used longest ago went");
    assert!(!recents.list(&scope(None, Some(&format!("/work/p{}", SCOPES + 4)))).is_empty());
    assert!(recents.len() <= SCOPES * PAGES);
}

#[test]
fn clearing_and_retaining_take_what_they_name_away() {
    let mut recents = Recents::default();
    let (a, b) = (scope(None, Some("/work/a")), scope(Some("devbox"), Some("/work/b")));
    recents.note(&a, "http://localhost:3000/", "A");
    recents.note(&b, "http://localhost:3000/", "B");
    recents.retain(|scope| scope.computer.is_none());
    assert_eq!(urls(&recents, &a), ["http://localhost:3000/"]);
    assert!(recents.list(&b).is_empty(), "a Computer that is gone leaves nothing");
    recents.clear();
    assert!(recents.is_empty());
    assert!(recents.list(&a).is_empty(), "clearing the browsing data takes everything");
}
