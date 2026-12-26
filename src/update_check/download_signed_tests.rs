//! The download of a newer Cursio when the build holds the release key (`download.rs`, `vouch`; the signature is `signed.rs`): each rule with a test. What runs is a stand-in for `curl`
//! that stands for GitHub and its asset host, as in `download_tests` (a script of the test's own that writes down how it was asked), and the lists that it serves were signed by OpenSSH
//! with a throwaway key (`signed::fixtures`, the `DL_` lists), whose private half was deleted. No test in here starts the real `curl`, reaches a network or reads the environment.
//! The file that is served is the three bytes `abc`, whose SHA-256 is a number that everybody knows, so no sum in here is made by the code under test.

use super::download::{self, Failure, Outcome, Standing, must_be_signed};
#[cfg(unix)]
use super::download::{System, Tools, fetch_trust_for, updates_dir};
#[cfg(unix)]
use super::signed::fixtures::*;
use super::signed::Trust;
#[cfg(unix)]
use super::signed::ReleaseKey;
use super::Record;
use std::path::PathBuf;

pub(super) const REPO: &str = "cursio-dev/cursio";
pub(super) const VERSION: &str = "9.9.9";
const TAG: &str = "v9.9.9";
const NOW: u64 = 1_800_000_000;

// ---- what is decided with no program ----------------------------------------------------------------------------------------------------

#[test]
fn a_floor_that_names_a_version_asks_for_a_signature_from_that_version_on_and_one_that_is_none_asks_for_nothing() {
    assert!(must_be_signed(Some("9.9.9"), "9.9.9"), "the version of the floor itself");
    assert!(must_be_signed(Some("9.9.9"), "9.9.10"), "a newer one");
    assert!(must_be_signed(Some("v9.9.9"), "9.9.9"), "a floor that is written with a v is the same version");
    assert!(must_be_signed(Some("0.1.0-alpha.9"), "0.1.0-alpha.10"), "pre-releases are compared as versions are");
    assert!(must_be_signed(Some("0.1.0-alpha.9"), "0.1.0"), "the release after its pre-releases");
    assert!(!must_be_signed(Some("9.9.9"), "9.9.8"), "an older one is one that was made before signing");
    assert!(!must_be_signed(Some("0.1.0"), "0.1.0-alpha.9"), "a pre-release of the floor comes before it");
    assert!(!must_be_signed(None, "9.9.9"), "the repository names none yet: the alphas have no signature");
    for junk in ["", " ", "soon", "latest", "9.9.9\n9.9.8", "../9.9.9"] {
        assert!(!must_be_signed(Some(junk), "9.9.9"), "{junk:?} is no version, so it asks for nothing");
    }
    assert!(!must_be_signed(Some("9.9.9"), "soon"), "a version that is none is not asked for either (it is refused before: `Failure::Refused`)");
}

#[test]
fn a_whole_download_keeps_the_word_of_its_signature_beside_its_tag_and_a_failed_one_has_none() {
    let record = Record { answered: NOW, newest: VERSION.into(), ..Record::default() };
    let whole = Outcome::Whole(PathBuf::from("/p"));
    for (trust, word) in [(Trust::Signed, "signed"), (Trust::Unsigned, "unsigned"), (Trust::Unchecked, "")] {
        let learned = download::learn_trust(record.clone(), TAG, &whole, trust, NOW);
        assert_eq!((learned.downloaded.as_str(), learned.download_trust.as_str()), (TAG, word));
        assert_eq!(Trust::from_word(&learned.download_trust), trust, "what is kept reads back as what was said");
    }
    let signed = download::learn_trust(record.clone(), TAG, &whole, Trust::Signed, NOW);
    let had = download::learn_trust(signed.clone(), TAG, &Outcome::Had(PathBuf::from("/p")), Trust::Unsigned, NOW);
    assert_eq!(had.download_trust, "unsigned", "a later try says what it found now");
    let failed = download::learn_trust(signed.clone(), TAG, &Outcome::Failed(Failure::Signature), Trust::Unchecked, NOW);
    assert_eq!((failed.download_failed.as_str(), failed.download_trust.as_str()), (TAG, ""), "a failure leaves no word of trust");
    assert_eq!(download::learn_trust(signed.clone(), TAG, &Outcome::Busy, Trust::Unchecked, NOW), signed, "another window is at it: nothing changes");
    assert_eq!(download::learn(signed.clone(), TAG, &whole, NOW).download_trust, "", "the way that says nothing of the signature says nothing of it");
}

#[test]
fn a_file_that_someone_filled_cannot_make_the_record_say_signed_in_other_words() {
    let root = crate::testkit::scratch::fresh("update-signed-record");
    let path = root.join("update.json");
    for (kept, back) in [("signed", "signed"), ("unsigned", "unsigned"), ("", ""), ("Signed", ""), ("signed ", ""), ("verified by Apple", ""), ("signed\nsigned", "")] {
        Record { download_trust: kept.into(), ..Record::default() }.save(&path);
        assert_eq!(Record::load(&path).download_trust, back, "{kept:?}");
    }
    // A record of an earlier Cursio has no such key at all.
    std::fs::write(&path, br#"{"answered": 5, "downloaded": "v9.9.9"}"#).unwrap();
    let old = Record::load(&path);
    assert_eq!((old.answered, old.downloaded.as_str(), old.download_trust.as_str()), (5, "v9.9.9", ""));
}

#[test]
fn what_a_signature_said_changes_the_line_of_a_whole_download_and_no_other_state() {
    let whole = Standing::Whole(PathBuf::from("/p"));
    let said = |trust| whole.sentence_with(trust);
    assert_eq!(said(Trust::Unchecked), whole.sentence(), "nothing asked: the line is what it was");
    assert!(said(Trust::Signed).is_some() && said(Trust::Unsigned).is_some());
    assert_ne!(said(Trust::Signed), said(Trust::Unsigned), "a signed release and one with no signature are told apart");
    assert_ne!(said(Trust::Unsigned), whole.sentence(), "a release with no signature says so");
    for other in [Standing::Nothing, Standing::Waiting, Standing::Going, Standing::Failed("The download did not finish".into())] {
        for trust in [Trust::Unchecked, Trust::Unsigned, Trust::Signed] {
            assert_eq!(other.sentence_with(trust), other.sentence(), "{other:?}: a signature is said of a file, and there is none");
        }
    }
}

// ---- what is asked of GitHub and what is kept, with a stand-in for curl ----------------------------------------------------------------------------------

#[cfg(unix)]
/// The stand-in `curl` and the release that it serves, which `official_tests` uses too.
pub(super) mod net {
    use super::*;
    use crate::testkit::stage;
    use std::path::Path;

    pub(in super::super) const NAME: &str = "Cursio-9.9.9-arm64.dmg";
    const BODY: &[u8] = b"abc";
    /// The SHA-256 of `abc`.
    const SUM: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";

    /// A `curl` that stands for GitHub, as the one of `download_tests` does, and for the four files of a release that is signed: the dmg (`dmg.bin`), its `.sha256` (`sum.bin`), the list
    /// (`list.bin`) and its signature (`sig.bin`). A file `only` that lists names says the release has those and no others (a head of any other name is the 404 that GitHub sends); a file
    /// `head-KIND` is what the head of that kind answers instead of the redirect; `exit-KIND` is what a get of that kind ends with. Each start is written down: the arguments, a line for each, then `--end`.
    fn stand_in(dir: &Path) -> PathBuf {
        let here = dir.display();
        stage::executable(
            &dir.join("curl"),
            format!(
                r#"#!/bin/sh
here='{here}'
printf '%s\n' "$@" >> "$here/calls"
printf -- '--end\n' >> "$here/calls"
head=no; out=; url=
while [ $# -gt 0 ]; do
  case "$1" in
    --head) head=yes ;;
    -o) shift; out="$1" ;;
    -C) shift ;;
    --) shift; url="$1"; break ;;
  esac
  shift
done
case "$url" in
  *.sha256*) kind=sum ;;
  *SHA256SUMS.sig*) kind=sig ;;
  *SHA256SUMS*) kind=list ;;
  *) kind=dmg ;;
esac
if [ "$head" = yes ]; then
  if [ -f "$here/only" ] && ! grep -qxF "${{url##*/}}" "$here/only"; then printf 'HTTP/2 404 \r\n\r\n'; exit 0; fi
  if [ -f "$here/head-$kind" ]; then cat "$here/head-$kind"; else
    printf 'HTTP/2 302 \r\nlocation: https://release-assets.githubusercontent.com/asset/%s\r\n\r\n' "${{url##*/}}"
  fi
  exit 0
fi
if [ -f "$here/exit-$kind" ]; then exit "$(cat "$here/exit-$kind")"; fi
cat "$here/$kind.bin" > "$out" || exit 23
exit 0
"#
            ),
        )
    }

    /// The world of one test: a folder with the stand-in and what it serves, the folder of Cursio's data, and the key that the build holds.
    pub(in super::super) struct Release {
        pub(in super::super) dir: PathBuf,
        pub(in super::super) root: PathBuf,
        pub(in super::super) curl: PathBuf,
        pub(in super::super) key: ReleaseKey,
    }

    impl Release {
        /// A release that is signed: the list and its signature are `DL_LIST` and its own.
        pub(in super::super) fn signed(name: &str) -> Release {
            let release = Release::unsigned(name);
            release.serve_list(DL_LIST, DL_LIST_SIG);
            release
        }

        /// A release with the dmg and its sum and nothing else: what every alpha before signing is.
        pub(in super::super) fn unsigned(name: &str) -> Release {
            let dir = crate::testkit::scratch::fresh(&format!("update-signed-{name}"));
            assert!(!dir.to_string_lossy().contains('\''), "the script quotes the folder in single quotes");
            let root = dir.join("data");
            std::fs::create_dir_all(&root).unwrap();
            std::fs::write(dir.join("dmg.bin"), BODY).unwrap();
            std::fs::write(dir.join("sum.bin"), format!("{SUM}  {NAME}\n")).unwrap();
            let curl = stand_in(&dir);
            let key = ReleaseKey::parse(DL_KEY).expect("the key of the fixtures is a key");
            let release = Release { dir, root, curl, key };
            release.only(&[NAME, &format!("{NAME}.sha256")]);
            release
        }

        pub(in super::super) fn put(&self, file: &str, text: impl AsRef<[u8]>) {
            std::fs::write(self.dir.join(file), text).unwrap();
        }

        /// The names that the release has: a head of any other is a 404.
        pub(in super::super) fn only(&self, names: &[&str]) {
            self.put("only", names.join("\n"));
        }

        pub(in super::super) fn serve_list(&self, list: &str, signature: &str) {
            self.put("list.bin", list);
            self.put("sig.bin", signature);
            self.only(&[NAME, &format!("{NAME}.sha256"), "SHA256SUMS", "SHA256SUMS.sig"]);
        }

        /// The fetch of a Mac with Apple silicon by a build that holds `key` and asks for a signature from `floor` on.
        fn fetch_as(&self, key: Option<&ReleaseKey>, floor: Option<&str>) -> (Outcome, Trust) {
            let tools = Tools { key, required_from: floor, ..Tools::new(self.curl.as_os_str()) };
            fetch_trust_for(System::Mac, &tools, REPO, VERSION, &self.root)
        }

        /// The fetch of a build that holds the key and has no floor (the alphas that are out have no signature).
        fn fetch(&self) -> (Outcome, Trust) {
            self.fetch_as(Some(&self.key), None)
        }

        fn tag_dir(&self) -> PathBuf {
            updates_dir(&self.root).join(TAG)
        }

        /// The names of what the folder of the version holds now.
        fn kept(&self) -> Vec<String> {
            let mut names: Vec<String> = std::fs::read_dir(self.tag_dir()).map(|entries| entries.flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect()).unwrap_or_default();
            names.sort();
            names
        }

        /// The files that were asked for, in order, as the stand-in was started with them (`head` or the get that takes the file), by the name that they end in.
        pub(in super::super) fn asked(&self, head: bool) -> Vec<String> {
            let text = std::fs::read_to_string(self.dir.join("calls")).unwrap_or_default();
            let mut runs = vec![Vec::new()];
            for line in text.lines() {
                if line == "--end" {
                    runs.push(Vec::new());
                } else {
                    runs.last_mut().unwrap().push(line.to_string());
                }
            }
            runs.pop();
            runs.into_iter()
                .filter(|run| run.iter().any(|word| word == "--head") == head)
                .map(|run| run.last().cloned().unwrap_or_default().rsplit('/').next().unwrap_or_default().to_string())
                .collect()
        }

        pub(in super::super) fn forget_calls(&self) {
            let _ = std::fs::remove_file(self.dir.join("calls"));
        }
    }

    fn whole_kept() -> Vec<String> {
        let mut kept = vec![NAME.to_string(), format!("{NAME}.sha256"), "SHA256SUMS".to_string(), "SHA256SUMS.sig".to_string()];
        kept.sort();
        kept
    }

    #[test]
    fn signed_download_survives_a_failed_install_and_a_second_start() {
        let release = Release::signed("mac-restart");
        let fetch = || release.fetch_as(Some(&release.key), Some(VERSION));
        release.put("sig.bin", SIG_OTHER_KEY);
        assert!(matches!(fetch(), (Outcome::Failed(Failure::Signature), _)));
        assert!(!release.tag_dir().join(NAME).exists());
        release.serve_list(DL_LIST, DL_LIST_SIG);
        let (Outcome::Whole(image), Trust::Signed) = fetch() else { panic!("expected a signed image") };
        crate::mac_install::kit::restart_after_failure(&release.root, &image, VERSION, || {
            assert_eq!(fetch(), (Outcome::Had(image.clone()), Trust::Signed));
        });
    }

    #[test]
    fn signed_parts_resume_on_either_side_of_the_checksum_rename() {
        let release = Release::signed("cut-before-publish");
        let dir = release.tag_dir();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("SHA256SUMS"), DL_LIST).unwrap();
        std::fs::write(dir.join("SHA256SUMS.sig"), DL_LIST_SIG).unwrap();
        let image = dir.join(NAME);
        let part = dir.join(format!("{NAME}.part"));
        let sum = dir.join(format!("{NAME}.sha256"));
        for suffix in [".sha256.part", ".sha256"] {
            std::fs::write(&part, BODY).unwrap();
            std::fs::write(dir.join(format!("{NAME}{suffix}")), format!("{SUM}  {NAME}\n")).unwrap();
            let tools = Tools { key: Some(&release.key), required_from: Some(VERSION), ..Tools::new(release.curl.as_os_str()) };
            let retry = || fetch_trust_for(System::Mac, &tools, REPO, VERSION, &release.root);
            assert_eq!(retry(), (Outcome::Whole(image.clone()), Trust::Signed));
            assert_eq!(retry(), (Outcome::Had(image.clone()), Trust::Signed));
            assert!(release.asked(false).is_empty() && release.asked(true).is_empty());
            std::fs::remove_file(&image).unwrap();
            std::fs::remove_file(&sum).unwrap();
        }
    }

    #[test]
    fn a_release_whose_list_is_signed_by_the_key_is_taken_and_told_signed_and_the_pair_is_kept() {
        let release = Release::signed("signed");
        let (outcome, trust) = release.fetch();
        assert!(matches!(outcome, Outcome::Whole(_)), "{outcome:?}");
        assert_eq!(trust, Trust::Signed);
        assert_eq!(release.kept(), whole_kept(), "the file, its sum, the list and the signature that vouched for it");
        assert_eq!(std::fs::read(release.tag_dir().join(NAME)).unwrap(), BODY);
        assert_eq!(std::fs::read_to_string(release.tag_dir().join("SHA256SUMS")).unwrap(), DL_LIST, "the list is kept as it came, byte for byte");
        // The sum, the signature and the list are asked for before the file, so that a release that does not vouch costs no download.
        let order = [format!("{NAME}.sha256"), "SHA256SUMS.sig".to_string(), "SHA256SUMS".to_string(), NAME.to_string()];
        assert_eq!(release.asked(true), order, "the heads");
        assert_eq!(release.asked(false), order, "the files");
    }

    #[test]
    fn a_build_with_no_key_asks_for_no_signature_and_takes_the_file_on_its_sum_as_it_always_did() {
        let release = Release::signed("nokey");
        let (outcome, trust) = release.fetch_as(None, None);
        assert!(matches!(outcome, Outcome::Whole(_)), "{outcome:?}");
        assert_eq!(trust, Trust::Unchecked);
        assert_eq!(release.asked(false), [format!("{NAME}.sha256"), NAME.to_string()], "the sum and the file, and no more");
        assert_eq!(release.kept(), [NAME.to_string(), format!("{NAME}.sha256")]);
        // A floor with no key asks for nothing either: there is nothing to check a signature with.
        let other = Release::unsigned("nokey-floor");
        let (outcome, trust) = other.fetch_as(None, Some("0.0.1"));
        assert!(matches!(outcome, Outcome::Whole(_)), "{outcome:?}");
        assert_eq!(trust, Trust::Unchecked);
    }

    #[test]
    fn a_release_that_has_no_signature_is_taken_and_told_unsigned_as_the_alphas_that_are_out_are() {
        let release = Release::unsigned("unsigned");
        let (outcome, trust) = release.fetch();
        assert!(matches!(outcome, Outcome::Whole(_)), "{outcome:?}");
        assert_eq!(trust, Trust::Unsigned);
        assert_eq!(release.kept(), [NAME.to_string(), format!("{NAME}.sha256")], "no list and no signature are kept: there were none");
        assert_eq!(release.asked(true), [format!("{NAME}.sha256"), "SHA256SUMS.sig".to_string(), NAME.to_string()], "one head for the signature, which GitHub answered with a 404");
        assert_eq!(release.asked(false), [format!("{NAME}.sha256"), NAME.to_string()], "and it is not asked for again");
    }

    #[test]
    fn a_release_from_the_floor_on_that_has_no_signature_is_refused_and_one_before_it_is_not() {
        for (floor, refused) in [("9.9.9", true), ("9.9.8", true), ("0.1.0-alpha.1", true), ("9.9.10", false), ("10.0.0", false), ("soon", false)] {
            let release = Release::unsigned(&format!("floor-{floor}"));
            let (outcome, trust) = release.fetch_as(Some(&release.key), Some(floor));
            if refused {
                assert_eq!(outcome, Outcome::Failed(Failure::NoSignature), "floor {floor}");
                assert_eq!(trust, Trust::Unchecked);
                assert!(release.kept().is_empty(), "floor {floor}: nothing is kept of a release that does not vouch: {:?}", release.kept());
                assert!(!release.asked(false).contains(&NAME.to_string()), "floor {floor}: the file is not downloaded");
            } else {
                assert!(matches!(outcome, Outcome::Whole(_)), "floor {floor}: {outcome:?}");
                assert_eq!(trust, Trust::Unsigned, "floor {floor}");
            }
        }
    }

    #[test]
    fn a_signature_that_does_not_hold_refuses_the_release_before_the_file_is_asked_for_and_keeps_nothing() {
        let tampered = DL_LIST.replacen("THIRD", "THURD", 1);
        assert_ne!(tampered, DL_LIST);
        let wrong_name = DL_LIST_SIG.replacen("U1NIU0lH", "U1NIU0lI", 1);
        for (why, list, signature) in [
            ("signed by another key", DL_LIST, DL_LIST_SIG_BY_OTHER_KEY),
            ("a list that was changed after it was signed", tampered.as_str(), DL_LIST_SIG),
            ("the signature of another list", DL_LIST_WRONG_SUM, DL_LIST_SIG),
            ("a signature that is not one", DL_LIST, "this is not a signature\n"),
            ("a signature with its first letters changed", DL_LIST, wrong_name.as_str()),
            ("an empty signature file", DL_LIST, ""),
        ] {
            let release = Release::unsigned("bad");
            release.serve_list(list, signature);
            let (outcome, trust) = release.fetch();
            assert_eq!(outcome, Outcome::Failed(Failure::Signature), "{why}");
            assert_eq!(trust, Trust::Unchecked, "{why}");
            assert!(release.kept().is_empty(), "{why}: nothing is kept: {:?}", release.kept());
            assert!(!release.asked(false).contains(&NAME.to_string()), "{why}: the file is not downloaded");
        }
    }

    #[test]
    fn a_signature_with_no_list_to_hold_it_to_is_not_one_that_holds() {
        let release = Release::unsigned("nolist");
        release.put("sig.bin", DL_LIST_SIG);
        release.only(&[NAME, &format!("{NAME}.sha256"), "SHA256SUMS.sig"]);
        let (outcome, _) = release.fetch();
        assert_eq!(outcome, Outcome::Failed(Failure::Signature));
        assert!(release.kept().is_empty(), "{:?}", release.kept());
        // The same for a list that came as nothing.
        let empty = Release::signed("emptylist");
        empty.put("list.bin", "");
        assert_eq!(empty.fetch().0, Outcome::Failed(Failure::Signature));
        assert!(empty.kept().is_empty(), "{:?}", empty.kept());
    }

    #[test]
    fn a_signed_list_that_gives_the_file_another_sum_or_none_refuses_it_in_words_of_its_own() {
        let release = Release::unsigned("othersum");
        release.serve_list(DL_LIST_WRONG_SUM, DL_LIST_WRONG_SUM_SIG);
        let (outcome, trust) = release.fetch();
        assert_eq!(outcome, Outcome::Failed(Failure::NotTheSigned), "the list that is signed gives the dmg another checksum than the one beside it");
        assert_eq!(trust, Trust::Unchecked);
        assert!(release.kept().is_empty() && !release.asked(false).contains(&NAME.to_string()), "{:?}", release.kept());

        let missing = Release::unsigned("nodmg");
        missing.serve_list(DL_LIST_NO_DMG, DL_LIST_NO_DMG_SIG);
        assert_eq!(missing.fetch().0, Outcome::Failed(Failure::NotListed), "the list that is signed does not name the dmg");
        assert!(missing.kept().is_empty() && !missing.asked(false).contains(&NAME.to_string()), "{:?}", missing.kept());
    }

    #[test]
    fn only_the_line_of_the_file_decides_and_the_other_lines_of_a_signed_list_do_not() {
        // A list with no line for the program inside the app, one with another line for it, and the list of the first test: the dmg is vouched for by its own line in each.
        for (list, signature) in [(DL_LIST_NO_PROGRAM, DL_LIST_NO_PROGRAM_SIG), (DL_LIST_OTHER_PROGRAM, DL_LIST_OTHER_PROGRAM_SIG), (DL_LIST, DL_LIST_SIG)] {
            let release = Release::unsigned("lines");
            release.serve_list(list, signature);
            let (outcome, trust) = release.fetch();
            assert!(matches!(outcome, Outcome::Whole(_)), "{outcome:?}");
            assert_eq!(trust, Trust::Signed);
        }
    }

    #[test]
    fn a_kept_pair_that_no_longer_vouches_for_the_sum_is_not_held_against_the_release() {
        // A pair that an earlier try kept holds (it is the key's) and gives the file another sum: the release was published again since. The release's own pair is asked for and settles it.
        let release = Release::signed("republished");
        std::fs::create_dir_all(release.tag_dir()).unwrap();
        std::fs::write(release.tag_dir().join("SHA256SUMS"), DL_LIST_WRONG_SUM).unwrap();
        std::fs::write(release.tag_dir().join("SHA256SUMS.sig"), DL_LIST_WRONG_SUM_SIG).unwrap();
        let (outcome, trust) = release.fetch();
        assert!(matches!(outcome, Outcome::Whole(_)), "{outcome:?}");
        assert_eq!(trust, Trust::Signed);
        assert_eq!(std::fs::read_to_string(release.tag_dir().join("SHA256SUMS")).unwrap(), DL_LIST, "the pair as the release has it now took the place of the old one");
    }

    #[test]
    fn a_sum_that_was_replaced_beside_a_signed_release_is_caught_by_the_list() {
        // Whoever replaces the file and its `.sha256` makes them agree: the list that they cannot sign is what disagrees.
        let release = Release::signed("replaced");
        let forged = "d".repeat(64);
        release.put("sum.bin", format!("{forged}  {NAME}\n"));
        let (outcome, _) = release.fetch();
        assert_eq!(outcome, Outcome::Failed(Failure::NotTheSigned));
        assert!(!release.asked(false).contains(&NAME.to_string()), "and the file is not downloaded");
    }

    #[test]
    fn a_whole_file_is_vouched_for_again_from_the_pair_in_its_folder_with_no_network_and_a_pair_that_no_longer_holds_is_asked_for_again() {
        let release = Release::signed("again");
        assert_eq!(release.fetch().1, Trust::Signed);
        release.forget_calls();
        let (outcome, trust) = release.fetch();
        assert!(matches!(outcome, Outcome::Had(_)), "{outcome:?}");
        assert_eq!(trust, Trust::Signed, "the kept pair holds, offline");
        assert!(release.asked(true).is_empty() && release.asked(false).is_empty(), "nothing is asked of the network: {:?}", release.asked(true));
        // The disk changed the list: the pair is not believed, the release is asked for it again, and it is whole again.
        let kept_list = release.tag_dir().join("SHA256SUMS");
        std::fs::write(&kept_list, DL_LIST.replacen("THIRD", "THURD", 1)).unwrap();
        let (outcome, trust) = release.fetch();
        assert!(matches!(outcome, Outcome::Had(_)), "{outcome:?}");
        assert_eq!(trust, Trust::Signed);
        assert_eq!(release.asked(false), ["SHA256SUMS.sig".to_string(), "SHA256SUMS".to_string()], "the signature and the list, and not the file");
        assert_eq!(std::fs::read_to_string(&kept_list).unwrap(), DL_LIST);
    }

    #[test]
    fn a_whole_file_that_the_signed_list_does_not_stand_behind_is_taken_away_and_one_that_could_not_be_asked_about_stays() {
        // A file that an earlier try made whole, with no pair kept (a Cursio that asked for no signature fetched it), and a release whose list gives it another sum.
        let release = Release::unsigned("whole-bad");
        release.serve_list(DL_LIST_WRONG_SUM, DL_LIST_WRONG_SUM_SIG);
        std::fs::create_dir_all(release.tag_dir()).unwrap();
        std::fs::write(release.tag_dir().join(NAME), BODY).unwrap();
        std::fs::write(release.tag_dir().join(format!("{NAME}.sha256")), format!("{SUM}  {NAME}\n")).unwrap();
        let (outcome, _) = release.fetch();
        assert_eq!(outcome, Outcome::Failed(Failure::NotTheSigned));
        assert!(release.kept().is_empty(), "the file that the list does not vouch for is removed: {:?}", release.kept());

        // The road to GitHub failed for the signature: the file is as good as it was, and the next day asks again.
        let trouble = Release::signed("whole-trouble");
        std::fs::create_dir_all(trouble.tag_dir()).unwrap();
        std::fs::write(trouble.tag_dir().join(NAME), BODY).unwrap();
        std::fs::write(trouble.tag_dir().join(format!("{NAME}.sha256")), format!("{SUM}  {NAME}\n")).unwrap();
        trouble.put("head-sig", "HTTP/2 503 \r\n\r\n");
        let (outcome, trust) = trouble.fetch();
        assert!(matches!(outcome, Outcome::Failed(Failure::Net(_))), "{outcome:?}");
        assert_eq!(trust, Trust::Unchecked);
        assert!(trouble.tag_dir().join(NAME).is_file(), "the file stays");
    }

    #[test]
    fn a_road_that_failed_for_the_signature_refuses_the_release_with_the_words_of_the_road_and_asks_again_the_next_day() {
        let release = Release::signed("road");
        release.put("head-sig", "HTTP/2 503 \r\n\r\n");
        let (outcome, _) = release.fetch();
        assert!(matches!(outcome, Outcome::Failed(Failure::Net(_))), "{outcome:?}");
        assert!(release.kept().is_empty(), "{:?}", release.kept());
        // A 503 for the signature is not the 404 of a release that has none: it is not taken as an old release.
        assert!(!release.asked(false).contains(&NAME.to_string()));
        // The next try, with the road back, takes it whole.
        std::fs::remove_file(release.dir.join("head-sig")).unwrap();
        assert_eq!(release.fetch().1, Trust::Signed);
    }

    #[test]
    fn the_key_that_the_build_holds_is_the_one_that_decides_and_a_second_key_is_another_signer() {
        let release = Release::signed("keys");
        let other = ReleaseKey::parse(DL_OTHER_KEY).unwrap();
        let (outcome, _) = release.fetch_as(Some(&other), None);
        assert_eq!(outcome, Outcome::Failed(Failure::Signature), "the list is signed by the other key, which this build does not hold");
        assert_ne!(other.fingerprint(), release.key.fingerprint());
    }
}
