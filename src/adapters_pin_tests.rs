//! What a pinned adapter does (fix153 t1): the card names `npx -y PACKAGE@VERSION`, the version that was tried with the real agent, so that
//! version is what is installed and the registry is never asked which one is the newest. The stand-in `npm` here logs what it was asked, and its
//! `latest` is a number that no card pins, so a version that is taken from it is seen at once.

use super::*;
#[cfg(unix)]
use crate::testkit::scratch::Scratch;
#[cfg(unix)]
use crate::testkit::stage;

/// A stand-in `npm`: `view` says `latest`, `install --prefix DIR PACKAGE@VERSION` writes the package where a real install does, and every call is
/// one line of `log`.
#[cfg(unix)]
const NPM: &str = r#"#!/bin/sh
here=$(dirname "$0")
echo "$@" >> "$here/log"
case "$1" in
  view) cat "$here/latest"; exit 0 ;;
  install)
    shift
    prefix=""; spec=""
    while [ $# -gt 0 ]; do
      case "$1" in
        --prefix) prefix="$2"; shift 2 ;;
        --*) shift ;;
        *) spec="$1"; shift ;;
      esac
    done
    pkg="${spec%@*}"
    ver="${spec##*@}"
    if [ "$ver" = latest ]; then ver=$(cat "$here/latest"); fi
    dir="$prefix/node_modules/$pkg"
    mkdir -p "$dir/dist" "$prefix/node_modules/.bin"
    short="${pkg##*/}"
    printf '{"name":"%s","version":"%s","bin":{"%s":"dist/index.js"}}' "$pkg" "$ver" "$short" > "$dir/package.json"
    echo "// stand-in $ver" > "$dir/dist/index.js"
    exit 0 ;;
esac
exit 3
"#;

/// The newest version on the stand-in's registry: no card pins it.
#[cfg(unix)]
const NEWEST: &str = "9.9.9";

#[cfg(unix)]
struct Machine {
    root: Scratch,
    bin: PathBuf,
}

#[cfg(unix)]
impl Machine {
    #[cfg(unix)]
    fn new(name: &str) -> Machine {
        let root = Scratch::new(name);
        root.create();
        let bin = root.join("bin");
        fs::create_dir_all(&bin).unwrap();
        stage::executable(&bin.join("npx"), "#!/bin/sh\nexit 0\n");
        stage::executable(&bin.join("node"), "#!/bin/sh\nexit 0\n");
        stage::executable(&bin.join("npm"), NPM);
        fs::write(bin.join("latest"), NEWEST).unwrap();
        Machine { root, bin }
    }

    fn w(&self) -> Where {
        Where { home: self.root.join("adapters"), path: self.bin.clone().into() }
    }

    fn log(&self) -> String {
        fs::read_to_string(self.bin.join("log")).unwrap_or_default()
    }

    /// How many calls of `npm VERB` the stand-in has had.
    fn asked(&self, verb: &str) -> usize {
        self.log().lines().filter(|line| line.split_whitespace().next() == Some(verb)).count()
    }
}

#[cfg(unix)]
fn nothing() -> impl FnMut(Duration) {
    |_| {}
}

/// The adapter as its card has it.
fn pinned(name: &str) -> Adapter {
    known().into_iter().find(|adapter| adapter.name == name).unwrap()
}

fn pin_of(adapter: &Adapter) -> String {
    adapter.pin.clone().unwrap_or_else(|| panic!("the card of {} pins its adapter", adapter.name))
}

#[cfg(unix)]
fn words(line: &str) -> Vec<String> {
    line.split_whitespace().map(str::to_string).collect()
}

#[test]
fn what_npm_is_asked_to_install_is_the_package_at_the_pin_and_the_newest_where_a_line_names_none() {
    let codex = pinned("codex");
    assert_eq!(codex.spec(), format!("@agentclientprotocol/codex-acp@{}", pin_of(&codex)));
    let unpinned = Adapter { pin: None, ..codex };
    assert_eq!(unpinned.spec(), "@agentclientprotocol/codex-acp@latest");
}

#[cfg(unix)]
#[test]
fn a_pinned_adapter_is_installed_at_its_pin_and_the_registry_is_never_asked_which_is_the_newest() {
    let machine = Machine::new("adapters_pin_install");
    let w = machine.w();
    for name in ["claude", "codex", "pi"] {
        let card = pinned(name);
        let pin = pin_of(&card);
        assert_eq!(ensure(&w, &card, &mut nothing()), Ok(format!("{name}-{pin}")), "{name}");
        assert!(machine.log().contains(&format!("{}@{pin}", card.package)), "{name}: {}", machine.log());
        // The daily look has nothing to look for: the folder that is current is the pin.
        assert_eq!(update(&w, &card, SystemTime::now(), true, &mut nothing()), Ok(Looked::UpToDate), "{name}");
    }
    assert_eq!(machine.asked("view"), 0, "no card pins a version that needs the registry to say which is the newest: {}", machine.log());
    assert_eq!(machine.asked("install"), 3, "one install for each adapter and none for a look: {}", machine.log());
    assert!(!machine.log().contains(NEWEST), "the newest version was never taken: {}", machine.log());
}

#[cfg(unix)]
#[test]
fn a_computer_that_has_another_version_gets_the_pin_beside_it_and_takes_it_on_the_next_start() {
    // Both an older version (what the install of an earlier Cursio put there) and a newer one (what its daily look took).
    for (name, had) in [("adapters_pin_older", "1.0.0"), ("adapters_pin_newer", NEWEST)] {
        let machine = Machine::new(name);
        let w = machine.w();
        let codex = pinned("codex");
        let pin = pin_of(&codex);
        let line = words("npx -y @agentclientprotocol/codex-acp");
        // What an earlier Cursio did: it asked for the newest and the folder is named for what it got.
        fs::write(machine.bin.join("latest"), had).unwrap();
        let earlier = Adapter { pin: None, ..codex.clone() };
        assert_eq!(ensure(&w, &earlier, &mut nothing()), Ok(format!("codex-{had}")));
        let views = machine.asked("view");
        // The look puts the pinned one beside it, and asks the registry nothing.
        assert_eq!(update(&w, &codex, SystemTime::now(), true, &mut nothing()), Ok(Looked::Installed(format!("codex-{pin}"))), "{had}");
        assert_eq!(machine.asked("view"), views, "{had}: {}", machine.log());
        assert_eq!(fs::read_to_string(w.home.join("codex.current")).unwrap().trim(), format!("codex-{had}"), "the old one is what is written until the pinned one has answered");
        assert_eq!(fs::read_to_string(w.home.join("codex.next")).unwrap().trim(), format!("codex-{pin}"));
        // The next start tries it, and it is the one that starts when it answers.
        match start_in(&w, &line) {
            Start::Direct { in_use, .. } => assert_eq!((in_use.folder.as_str(), in_use.trial), (format!("codex-{pin}").as_str(), true), "{had}"),
            other => panic!("{other:?}"),
        }
        // The look of the next day finds the pin where it belongs and installs nothing.
        let installs = machine.asked("install");
        assert_eq!(update(&w, &codex, SystemTime::now(), true, &mut nothing()), Ok(Looked::UpToDate), "{had}");
        assert_eq!(machine.asked("install"), installs, "{had}");
    }
}

#[cfg(unix)]
#[test]
fn a_pinned_adapter_that_did_not_start_is_not_installed_again_and_a_newer_version_does_not_replace_it() {
    let machine = Machine::new("adapters_pin_skip");
    let w = machine.w();
    let codex = pinned("codex");
    let pin = pin_of(&codex);
    ensure(&w, &codex, &mut nothing()).unwrap();
    // The pinned folder ended before it answered: it is not used again, and the look does not put it there again behind a person's back.
    distrust(&w, &codex, &format!("codex-{pin}"));
    let installs = machine.asked("install");
    assert_eq!(update(&w, &codex, SystemTime::now(), true, &mut nothing()), Ok(Looked::UpToDate));
    assert_eq!(machine.asked("install"), installs, "{}", machine.log());
    assert_eq!(machine.asked("view"), 0, "{}", machine.log());
    assert!(!w.home.join(format!("codex-{pin}")).exists());
}

#[cfg(unix)]
#[test]
fn the_listing_says_the_pin_of_each_adapter_in_its_table_and_in_its_data() {
    let machine = Machine::new("adapters_pin_listing");
    let w = machine.w();
    let codex = pinned("codex");
    ensure(&w, &codex, &mut nothing()).unwrap();
    let listed = rows(&w);
    for row in &listed {
        let card = pinned(row.name);
        assert_eq!(row.pinned, card.pin, "{}", row.name);
    }
    let text = table(&listed, SystemTime::now());
    for name in ["claude", "codex", "pi"] {
        let pin = pin_of(&pinned(name));
        let line = text.lines().find(|line| line.starts_with(name)).unwrap_or_else(|| panic!("{name} in:\n{text}"));
        assert!(line.contains(&format!("pinned at {pin}, a newer one is not looked for")), "{text}");
    }
    let json = serde_json::to_value(&listed).unwrap();
    let row = json.as_array().unwrap().iter().find(|row| row["name"] == "codex").unwrap();
    assert_eq!(row["pinned"], pin_of(&codex), "a script reads the pin by its name");
}
