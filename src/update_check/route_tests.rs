//! Which way a request goes: one table for each source of a proxy, with the words of a shell and the words of `scutil --proxy` that a test gives. No network, and no shell of the person's own.

use super::route::*;

/// What a login shell prints for the variables that are set, as `transport` asks for them, with the lines that a startup file prints on its own around them.
fn shell(lines: &[&str]) -> String {
    let mut text = String::from("Last login: Sat Dec 12 on ttys001\nwelcome back\n");
    for line in lines {
        text.push_str(&format!("{MARK}{line}\n"));
    }
    text.push_str("done loading nvm\n");
    text
}

fn proxy(text: &str) -> Proxy {
    Proxy::parse(text).unwrap_or_else(|| panic!("{text} is a proxy"))
}

fn via(text: &str) -> Found {
    Found::Proxy(proxy(text))
}

#[test]
fn the_variables_of_the_login_shell_give_the_proxy_in_the_order_https_then_all_and_no_proxy_is_honoured_for_the_host() {
    let table: Vec<(&[&str], Found)> = vec![
        (&["https_proxy=http://127.0.0.1:7890"], via("http://127.0.0.1:7890")),
        (&["HTTPS_PROXY=http://127.0.0.1:7890"], via("http://127.0.0.1:7890")),
        (&["https_proxy=127.0.0.1:7890"], via("http://127.0.0.1:7890")),
        (&["all_proxy=socks5h://127.0.0.1:1080"], via("socks5h://127.0.0.1:1080")),
        (&["ALL_PROXY=socks5://127.0.0.1:1080"], via("socks5://127.0.0.1:1080")),
        // https_proxy before HTTPS_PROXY before all_proxy before ALL_PROXY, whatever the order of the lines.
        (&["ALL_PROXY=http://d:4", "all_proxy=http://c:3", "HTTPS_PROXY=http://b:2", "https_proxy=http://a:1"], via("http://a:1")),
        (&["ALL_PROXY=http://d:4", "all_proxy=http://c:3", "HTTPS_PROXY=http://b:2"], via("http://b:2")),
        (&["ALL_PROXY=http://d:4", "all_proxy=http://c:3"], via("http://c:3")),
        // An address that is no address is passed over for the next.
        (&["https_proxy=not a proxy", "all_proxy=http://c:3"], via("http://c:3")),
        (&["https_proxy=", "all_proxy=http://c:3"], via("http://c:3")),
        // no_proxy that names the host sends it straight, whatever else is said; one that names others does not.
        (&["https_proxy=http://a:1", "no_proxy=localhost,github.com"], Found::Bypass),
        (&["https_proxy=http://a:1", "NO_PROXY=.github.com"], Found::Bypass),
        (&["https_proxy=http://a:1", "no_proxy=localhost,127.0.0.1,.internal"], via("http://a:1")),
    ];
    for (lines, want) in table {
        assert_eq!(from_shell(&shell(lines), "github.com"), want, "{lines:?}");
    }
}

#[test]
fn a_shell_that_names_no_proxy_says_nothing_even_where_no_proxy_is_set() {
    assert_eq!(from_shell("", "github.com"), Found::Nothing);
    assert_eq!(from_shell(&shell(&[]), "github.com"), Found::Nothing);
    assert_eq!(from_shell(&shell(&["no_proxy=github.com"]), "github.com"), Found::Nothing);
    assert_eq!(from_shell(&shell(&["https_proxy=ftp://a:1"]), "github.com"), Found::Nothing);
    // A line that is not one of the variables, or says one that is not asked for, is no word of the shell's.
    assert_eq!(from_shell("https_proxy=http://a:1\nhttp_proxy=http://a:1\n", "github.com"), Found::Nothing);
    assert_eq!(from_shell(&shell(&["http_proxy=http://a:1"]), "github.com"), Found::Nothing);
}

const SYSTEM_HTTPS: &str = "<dictionary> {
  ExceptionsList : <array> {
    0 : *.local
    1 : 169.254/16
    2 : intranet.example
  }
  FTPPassive : 1
  HTTPEnable : 1
  HTTPPort : 7890
  HTTPProxy : 127.0.0.1
  HTTPSEnable : 1
  HTTPSPort : 7891
  HTTPSProxy : 127.0.0.2
}
";

const SYSTEM_SOCKS: &str = "<dictionary> {
  ExceptionsList : <array> {
    0 : *.local
  }
  HTTPEnable : 0
  HTTPSEnable : 0
  SOCKSEnable : 1
  SOCKSPort : 1081
  SOCKSProxy : 127.0.0.3
}
";

#[test]
fn the_system_settings_give_the_https_proxy_first_then_the_socks_one_as_socks5h_and_pac_gives_none() {
    let both = format!("{}  SOCKSEnable : 1\n  SOCKSPort : 1081\n  SOCKSProxy : 127.0.0.3\n}}\n", SYSTEM_HTTPS.trim_end().trim_end_matches('}'));
    let https_off = both.replace("HTTPSEnable : 1", "HTTPSEnable : 0");
    let pac = "<dictionary> {\n  HTTPEnable : 0\n  HTTPSEnable : 0\n  ProxyAutoConfigEnable : 1\n  ProxyAutoConfigURLString : http://pac.example/proxy.pac\n}\n";
    let http_only = "<dictionary> {\n  HTTPEnable : 1\n  HTTPPort : 7890\n  HTTPProxy : 127.0.0.1\n}\n";
    let no_port = SYSTEM_HTTPS.replace("  HTTPSPort : 7891\n", "");
    let table: Vec<(&str, Found)> = vec![
        (SYSTEM_HTTPS, via("http://127.0.0.2:7891")),
        (SYSTEM_SOCKS, via("socks5h://127.0.0.3:1081")),
        (both.as_str(), via("http://127.0.0.2:7891")),
        (https_off.as_str(), via("socks5h://127.0.0.3:1081")),
        (pac, Found::Nothing),
        (http_only, Found::Nothing),
        (no_port.as_str(), Found::Nothing),
        ("", Found::Nothing),
        ("No proxy information was found\n", Found::Nothing),
    ];
    for (text, want) in table {
        assert_eq!(from_system(text, "github.com"), want, "{text}");
    }
}

#[test]
fn the_exceptions_of_the_system_settings_send_the_host_straight() {
    let with = |entry: &str| SYSTEM_HTTPS.replace("2 : intranet.example", &format!("2 : {entry}"));
    assert_eq!(from_system(SYSTEM_HTTPS, "github.com"), via("http://127.0.0.2:7891"));
    assert_eq!(from_system(&with("github.com"), "github.com"), Found::Bypass);
    assert_eq!(from_system(&with("*.github.com"), "github.com"), Found::Bypass);
    assert_eq!(from_system(&with("*.github.com"), "api.github.com"), Found::Bypass);
    assert_eq!(from_system(&with("*.githubusercontent.com"), "objects.githubusercontent.com"), Found::Bypass);
    assert_eq!(from_system(&with("*.githubusercontent.com"), "github.com"), via("http://127.0.0.2:7891"));
    assert_eq!(from_system(&with("GITHUB.COM"), "github.com"), Found::Bypass);
}

#[test]
fn no_proxy_holds_a_host_by_its_name_its_domain_or_a_star() {
    for (list, host, holds) in [
        ("*", "github.com", true),
        ("github.com", "github.com", true),
        ("github.com", "api.github.com", true),
        (".github.com", "api.github.com", true),
        ("*.github.com", "api.github.com", true),
        ("example.com, github.com", "github.com", true),
        ("example.com github.com", "github.com", true),
        ("GitHub.COM", "github.com", true),
        ("github.com:443", "github.com", true),
        ("hub.com", "github.com", false),
        ("notgithub.com", "github.com", false),
        ("localhost,127.0.0.1", "github.com", false),
        ("", "github.com", false),
        (".", "github.com", false),
        (",,", "github.com", false),
    ] {
        assert_eq!(no_proxy_has(list, host), holds, "{list} for {host}");
    }
}

#[test]
fn a_proxy_address_is_read_with_its_scheme_host_and_port_and_a_missing_scheme_is_http() {
    for (text, url, shown) in [
        ("http://127.0.0.1:7890", "http://127.0.0.1:7890", "127.0.0.1:7890"),
        ("127.0.0.1:7890", "http://127.0.0.1:7890", "127.0.0.1:7890"),
        ("  http://127.0.0.1:7890\n", "http://127.0.0.1:7890", "127.0.0.1:7890"),
        ("HTTP://Proxy.Example.com:3128/", "http://Proxy.Example.com:3128", "Proxy.Example.com:3128"),
        ("https://proxy.example.com:443/path?x=1", "https://proxy.example.com:443", "proxy.example.com:443"),
        ("socks5h://127.0.0.1:1080", "socks5h://127.0.0.1:1080", "127.0.0.1:1080"),
        ("socks4a://127.0.0.1:1080", "socks4a://127.0.0.1:1080", "127.0.0.1:1080"),
        ("http://proxy.example.com", "http://proxy.example.com", "proxy.example.com:1080"),
        ("http://[::1]:8080", "http://[::1]:8080", "[::1]:8080"),
    ] {
        let read = proxy(text);
        assert_eq!((read.url(), read.shown()), (url, shown), "{text}");
    }
}

#[test]
fn what_is_no_safe_proxy_address_is_none() {
    for text in [
        "",
        "   ",
        "ftp://proxy.example.com:21",
        "file:///etc/passwd",
        "http://",
        "http://:8080",
        "http://proxy.example.com:0",
        "http://proxy.example.com:70000",
        "http://proxy.example.com:80a",
        "http://proxy.example.com:",
        "http://pro xy.example.com:80",
        "http://pro\"xy.example.com:80",
        "http://pro\\xy.example.com:80",
        "http://proxy.example.com:80\nproxy = \"http://evil.example:1\"",
        "http://@proxy.example.com:80",
        "http://pro,xy.example.com:80",
        "http://[::1:80",
        "http://[zz]:80",
    ] {
        assert_eq!(Proxy::parse(text), None, "{text:?}");
    }
}

#[test]
fn the_user_name_and_password_of_a_proxy_go_to_curl_and_are_never_shown() {
    let read = proxy("http://alice:s3cret%40pass@proxy.example.com:8080");
    assert_eq!(read.url(), "http://alice:s3cret%40pass@proxy.example.com:8080");
    assert_eq!(read.shown(), "proxy.example.com:8080");
    for printed in [format!("{read:?}"), format!("{:?}", Route::Via(read.clone())), format!("{:?}", via("http://alice:s3cret@proxy.example.com:8080"))] {
        assert!(!printed.contains("alice") && !printed.contains("s3cret"), "{printed}");
        assert!(printed.contains("proxy.example.com:8080"), "{printed}");
    }
    // An at sign in the password is the last one that counts.
    assert_eq!(proxy("http://alice:p@ss@proxy.example.com:8080").shown(), "proxy.example.com:8080");
}

#[test]
fn the_sources_are_asked_in_order_and_the_first_that_names_a_proxy_decides() {
    let environment = shell(&["https_proxy=http://env:1"]);
    let from_shell_text = shell(&["https_proxy=http://shell:2"]);
    let must_not_ask = || -> Option<String> { panic!("a source after the one that decided was asked") };

    // The window's own environment first: the shell and the system are not asked.
    let said = Said::read(environment.clone(), must_not_ask, must_not_ask);
    assert_eq!(said.route("github.com"), Route::Via(proxy("http://env:1")));

    // Then the login shell: the system is not asked.
    let said = Said::read(String::new(), || Some(from_shell_text.clone()), must_not_ask);
    assert_eq!(said.route("github.com"), Route::Via(proxy("http://shell:2")));

    // Then the system's settings, when the shell said nothing, or did not answer.
    for shell_said in [Some(shell(&[])), Some(String::new()), None] {
        let said = Said::read(String::new(), || shell_said.clone(), || Some(SYSTEM_HTTPS.to_string()));
        assert_eq!(said.route("github.com"), Route::Via(proxy("http://127.0.0.2:7891")), "{shell_said:?}");
    }

    // Nothing anywhere is the direct road.
    assert_eq!(Said::read(String::new(), || None, || None).route("github.com"), Route::Direct);
    assert_eq!(Said::read(String::new(), || Some(shell(&[])), || Some("No proxy information was found\n".to_string())).route("github.com"), Route::Direct);
}

#[test]
fn a_source_that_sends_the_host_straight_is_the_last_word() {
    let said = Said::read(shell(&["https_proxy=http://env:1", "no_proxy=github.com"]), || None, || Some(SYSTEM_HTTPS.to_string()));
    assert_eq!(said.route("github.com"), Route::Direct);
    // Another host of the same run is not on the list, and goes through the proxy.
    assert_eq!(said.route("objects.githubusercontent.com"), Route::Via(proxy("http://env:1")));
    let said = Said::read(String::new(), || None, || Some(SYSTEM_HTTPS.replace("2 : intranet.example", "2 : github.com")));
    assert_eq!(said.route("github.com"), Route::Direct);
}

#[test]
fn the_host_of_an_address_is_what_stands_between_the_scheme_and_the_path() {
    for (url, host) in [
        ("https://github.com/cursio-dev/cursio/releases/latest", "github.com"),
        ("https://objects.githubusercontent.com/x?y=z", "objects.githubusercontent.com"),
        ("https://release-assets.githubusercontent.com", "release-assets.githubusercontent.com"),
        ("http://127.0.0.1:8080/a", "127.0.0.1"),
        ("https://user@github.com/x", "github.com"),
        ("github.com/x", "github.com"),
    ] {
        assert_eq!(host_of(url), host, "{url}");
    }
}
