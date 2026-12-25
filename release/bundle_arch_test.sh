#!/bin/sh
# The cases of the CPU that bundle.sh builds the app for (CURSIO_MAC_ARCH: arm64, x86_64, or nothing, which is the build of this Mac as it always was).
# A stand-in `cargo` writes where cargo would put the program, a real Mach-O of the CPU it was asked for (clang makes one of each, so `lipo -archs` says
# what it says on a real file), and a stand-in `rustc` says which Rust targets are installed. What is looked at is how bundle.sh calls cargo, which program
# it puts into the app, which SDK that program says it was linked with, and when it refuses. No real build is made, and the app is made in a folder of the test's own. The last cases are of a
# RELEASE (CURSIO_RELEASE_REPO is set): the flag that writes the cargo home as /cargo, the symbols that the app's program does not keep, and the
# folder of the builder, which the stand-in programs carry in their debug entries (clang -g), as a program that is built with debug information does.
#
#   sh release/bundle_arch_test.sh [BUNDLE]     prints one line for each case, and exits 1 when one went the wrong way
#
# BUNDLE is another copy of bundle.sh that stands in the root of the repository (to see a case fail on an older script). Without clang the test says
# so and stops with 0: it has nothing to make a program of each CPU with.
set -eu

here=$(cd "$(dirname "$0")" && pwd)
bundle=${1:-$(dirname "$here")/bundle.sh}
tmp=$(mktemp -d "${TMPDIR:-/tmp}/bundle-arch.XXXXXX")
trap 'rm -rf "$tmp"' EXIT
bad=0
total=0
runs=0

if ! command -v clang >/dev/null 2>&1 || ! command -v lipo >/dev/null 2>&1; then
    echo "SKIPPED: clang and lipo are needed to make a program of each CPU"
    exit 0
fi

# One program of each CPU, one of both, and a file that stands for a program for Linux.
standin="$tmp/standin"
builder="$tmp/builder"
mkdir -p "$standin" "$tmp/bin" "$builder"
printf 'int main(void) { return 0; }\n' > "$tmp/main.c"
# -g, with the object file made in the builder's folder: the program keeps that folder's name in its debug entries until it is stripped.
TMPDIR="$builder" clang -g -arch arm64 -o "$standin/arm64" "$tmp/main.c"
TMPDIR="$builder" clang -g -arch x86_64 -o "$standin/x86_64" "$tmp/main.c"
lipo -create "$standin/arm64" "$standin/x86_64" -output "$standin/universal"
printf 'a program for Linux\n' > "$standin/linux"

# Architecture checks do not need Cargo's crate cache or source overrides.
cat > "$tmp/bin/python3" <<'PYTHON'
#!/bin/sh
if [ "$*" = "tools/textarea/build.py prepare" ]; then
    echo paths.toml
else
    exec "$REAL_PYTHON" "$@"
fi
PYTHON
chmod +x "$tmp/bin/python3"
REAL_PYTHON=$(command -v python3)
export REAL_PYTHON
# cargo: one line for each start (what it was told), and the program it was asked for, in the place that cargo writes it: target/release for the
# build of this Mac, target/TRIPLE/release for a build with --target. MADE_HOST and MADE_X86 name the program that comes out of those two ways.
cat > "$tmp/bin/cargo" <<'CARGO'
#!/bin/sh
echo "$*" >> "$CALLS"
echo "RUSTFLAGS=${RUSTFLAGS-unset} STRIP=${CARGO_PROFILE_RELEASE_STRIP-unset}" >> "$ENVS"
echo "${CARGO_INCREMENTAL-unset}" >> "$ENVS.incremental"
triple=""
dir="$CARGO_TARGET_DIR"
while [ $# -gt 0 ]; do
    case "$1" in
        --target) triple=$2; shift ;;
        --target-dir) dir=$2; shift ;;
    esac
    shift
done
case "$triple" in
    x86_64-apple-darwin) made=${MADE_X86:-x86_64} ;;
    *-unknown-linux-musl) made=linux ;;
    *) made=${MADE_HOST:-arm64} ;;
esac
out="$dir/release"
[ -z "$triple" ] || out="$dir/$triple/release"
mkdir -p "$out"
cp "$STANDIN/$made" "$out/cursio"
CARGO
# rustc: `--print target-libdir --target T` names a folder that is there when T is one of INSTALLED.
cat > "$tmp/bin/rustc" <<'RUSTC'
#!/bin/sh
triple=""
while [ $# -gt 0 ]; do
    if [ "$1" = --target ]; then triple=$2; shift; fi
    shift
done
echo "$LIBS/$triple"
case " $INSTALLED " in *" $triple "*) mkdir -p "$LIBS/$triple" ;; esac
RUSTC
chmod +x "$tmp/bin/cargo" "$tmp/bin/rustc"

# run [VAR=value ...]: bundle.sh with a target folder that is new (an old build of the other CPU lies where a plain cargo writes), the stand-ins first
# on the PATH and no CURSIO_MAC_ARCH unless it is given, and none of the words that make a release or a flag (the shell that runs this may have them).
# Sets rc, said, target, calls (the lines cargo was started with), envs (for each start, what it found of RUSTFLAGS and of the strip) and incremental (what it found of CARGO_INCREMENTAL, a word for each start).
run() {
    runs=$((runs + 1))
    target="$tmp/target-$runs"
    calls="$tmp/calls-$runs"
    envs="$tmp/envs-$runs"
    : > "$calls"
    : > "$envs"
    : > "$envs.incremental"
    mkdir -p "$target/release"
    cp "$standin/arm64" "$target/release/cursio"
    rc=0
    said=$(env -u CURSIO_MAC_ARCH -u CURSIO_LINUX -u CURSIO_WINDOWS_EXE -u CURSIO_RELEASE_REPO -u CURSIO_NATIVE_BROWSER -u CURSIO_LINK_SDK -u RUSTFLAGS -u CARGO_ENCODED_RUSTFLAGS -u CARGO_PROFILE_RELEASE_STRIP -u CARGO_INCREMENTAL -u CARGO_HOME \
        PATH="$tmp/bin:$PATH" CARGO_TARGET_DIR="$target" CALLS="$calls" ENVS="$envs" STANDIN="$standin" LIBS="$tmp/libs-$runs" \
        INSTALLED="x86_64-apple-darwin" CURSIO_DEV_KEYCHAIN="$tmp/no-keychain" CURSIO_LINUX=0 "$@" sh "$bundle" 2>&1) || rc=$?
    calls=$(cat "$calls")
    incremental=$(tr '\n' ' ' < "$envs.incremental")
    envs=$(cat "$envs")
}

# expect NAME GOT WANT
expect() {
    total=$((total + 1))
    if [ "$2" = "$3" ]; then
        printf 'ok   %s\n' "$1"
    else
        bad=$((bad + 1))
        printf 'FAIL %s\n     got:  %s\n     want: %s\n' "$1" "$2" "$3"
    fi
}

# has NAME TEXT WORD: the text says the word.
has() {
    case "$2" in
        *"$3"*) expect "$1" yes yes ;;
        *) expect "$1" "no: $2" "a text with '$3' in it" ;;
    esac
}

# The CPU of the program in the app that the last run made.
app_cpu() {
    lipo -archs "$target/Cursio.app/Contents/MacOS/cursio" 2>/dev/null || echo "no program"
}

run
# Every app includes the styled field. CURSIO_NATIVE_BROWSER=0 leaves out only the system Browser.
expect "nothing said: cargo is run with the feature of the native page, and with no --target" "$rc $calls" "0 build --release --locked --features native-browser --features kit-styles --config paths.toml"
run CURSIO_NATIVE_BROWSER=0
expect "CURSIO_NATIVE_BROWSER=0: only the Browser feature is left out" "$rc $calls" "0 build --release --locked --features kit-styles --config paths.toml"
run
expect "nothing said: the app has the program of target/release" "$(app_cpu)" arm64
run MADE_HOST=x86_64
expect "nothing said on an Intel Mac: its own build is bundled and nothing is checked" "$rc $calls $(app_cpu)" "0 build --release --locked --features native-browser --features kit-styles --config paths.toml x86_64"
run CURSIO_MAC_ARCH=
expect "an empty CURSIO_MAC_ARCH says nothing" "$rc $calls $(app_cpu)" "0 build --release --locked --features native-browser --features kit-styles --config paths.toml arm64"

run CURSIO_MAC_ARCH=arm64
expect "arm64: the same cargo, the program of target/release" "$rc $calls $(app_cpu)" "0 build --release --locked --features native-browser --features kit-styles --config paths.toml arm64"
run CURSIO_MAC_ARCH=x86_64
expect "x86_64: cargo is given the Intel target, and the app has the program of that target, not the arm64 one that lay in target/release" \
    "$rc $calls $(app_cpu)" "0 build --release --locked --features native-browser --target x86_64-apple-darwin --features kit-styles --config paths.toml x86_64"

run CURSIO_MAC_ARCH=x86_64 MADE_X86=arm64
expect "x86_64 asked, an arm64 program made: refused" "$rc" 1
has "x86_64 asked, an arm64 program made: it says which is which" "$said" "the program is arm64, and CURSIO_MAC_ARCH says x86_64"
expect "x86_64 asked, an arm64 program made: no app is left" "$([ -e "$target/Cursio.app" ] && echo "an app" || echo none)" none
run CURSIO_MAC_ARCH=arm64 MADE_HOST=x86_64
expect "arm64 asked, an Intel program made (a plain cargo on an Intel Mac): refused" "$rc" 1
has "arm64 asked, an Intel program made: it says which is which" "$said" "the program is x86_64, and CURSIO_MAC_ARCH says arm64"
run CURSIO_MAC_ARCH=arm64 MADE_HOST=universal
expect "arm64 asked, a program for both CPUs made: refused" "$rc" 1
run CURSIO_MAC_ARCH=x86_64 MADE_X86=universal
expect "x86_64 asked, a program for both CPUs made: refused" "$rc" 1

run CURSIO_MAC_ARCH=x86_64 INSTALLED=
expect "x86_64 with no Rust target for it: refused, and cargo is not started" "$rc ${calls:-no call}" "1 no call"
has "x86_64 with no Rust target for it: it says how to add it" "$said" "rustup target add x86_64-apple-darwin"
run CURSIO_MAC_ARCH=riscv64
expect "another CPU: refused, and cargo is not started" "$rc ${calls:-no call}" "1 no call"
has "another CPU: it says what is asked for" "$said" "arm64 or x86_64"

# Everything but the program is the same for both CPUs: the two programs for Linux (built by cargo with the same words), the icons, Info.plist.
run CURSIO_LINUX=1 INSTALLED="x86_64-unknown-linux-musl aarch64-unknown-linux-musl x86_64-apple-darwin" CURSIO_MAC_ARCH=arm64
arm_app="$target/Cursio.app"
arm_linux=$(printf '%s\n' "$calls" | grep unknown-linux-musl | sed "s|$target|TARGET|")
run CURSIO_LINUX=1 INSTALLED="x86_64-unknown-linux-musl aarch64-unknown-linux-musl x86_64-apple-darwin" CURSIO_MAC_ARCH=x86_64
intel_app="$target/Cursio.app"
intel_linux=$(printf '%s\n' "$calls" | grep unknown-linux-musl | sed "s|$target|TARGET|")
expect "the programs for Linux are built with the same words for both CPUs" "$intel_linux" "$arm_linux"
expect "the programs for Linux are two" "$(printf '%s\n' "$arm_linux" | grep -c .)" 2
expect "the programs for Linux are built without the native page: they have no window" "$(printf '%s\n' "$arm_linux" | grep -c native-browser || true)" 0
expect "both apps carry both programs for Linux" "$(ls "$intel_app/Contents/Resources/remote" | tr '\n' ' ')|$(ls "$arm_app/Contents/Resources/remote" | tr '\n' ' ')" \
    "cursio-linux-aarch64 cursio-linux-x86_64 |cursio-linux-aarch64 cursio-linux-x86_64 "
expect "Resources are the same in both apps" "$(diff -r "$intel_app/Contents/Resources" "$arm_app/Contents/Resources" >/dev/null && echo same || echo different)" same
expect "Info.plist is the same in both apps" "$(cmp -s "$intel_app/Contents/Info.plist" "$arm_app/Contents/Info.plist" && echo same || echo different)" same
expect "the app of each CPU is signed" "$(codesign --verify --deep --strict "$arm_app" 2>&1 && codesign --verify --deep --strict "$intel_app" 2>&1 && echo signed)" signed

# A release: the cargo home is written as /cargo, the program in the app has no symbols and names no folder of the builder, and the program that cargo made
# is as it was. What anyone builds for themselves is built as it always was.
# named FILE: how many lines of the file name the builder's folder (grep -a reads a program as text; the `strings` of a Mac skips its symbol table).
named() { LC_ALL=C grep -a -c -F "$builder" "$1" || true; }
app_program() { echo "$target/Cursio.app/Contents/MacOS/cursio"; }
cargo_made() { echo "$target/release/cursio"; }
says() { if [ "$(named "$1")" -gt 0 ]; then echo "names the builder's folder"; else echo "names no folder"; fi; }
home_flag="RUSTFLAGS=--remap-path-prefix=${HOME}/.cargo=/cargo"

run
expect "no release: cargo is given no flag and no strip" "$envs" "RUSTFLAGS=unset STRIP=unset"
expect "no release: the program in the app is the one that cargo made, symbols and all" "$(says "$(app_program)")" "names the builder's folder"
expect "no release: the program in the app keeps every symbol of the program of cargo" "$(nm -a "$(app_program)" | wc -l | tr -d ' ')" "$(nm -a "$(cargo_made)" | wc -l | tr -d ' ')"
run CURSIO_RELEASE_REPO=
expect "an empty CURSIO_RELEASE_REPO is no release: no flag, no strip" "$envs $(says "$(app_program)")" "RUSTFLAGS=unset STRIP=unset names the builder's folder"

run CURSIO_RELEASE_REPO=owner/name
expect "a release: cargo is given the remap of the cargo home, one flag" "$rc $envs" "0 $home_flag STRIP=unset"
expect "a release: cargo is started with the same words as any build" "$calls" "build --release --locked --features native-browser --features kit-styles --config paths.toml"
expect "a release: the program in the app names no folder of the builder" "$(says "$(app_program)")" "names no folder"
expect "a release: the program that cargo made is as it was, which is how the check above can fail" "$(says "$(cargo_made)")" "names the builder's folder"
expect "a release: the program in the app is still arm64" "$(app_cpu)" arm64
expect "a release: the app is signed after the strip" "$(codesign --verify --deep --strict "$target/Cursio.app" 2>&1 && echo signed)" signed
run CURSIO_RELEASE_REPO=owner/name CURSIO_MAC_ARCH=x86_64
expect "a release for Intel: the flag, the Intel target, and an Intel program with no folder of the builder" "$rc $envs $calls $(app_cpu) $(says "$(app_program)")" \
    "0 $home_flag STRIP=unset build --release --locked --features native-browser --target x86_64-apple-darwin --features kit-styles --config paths.toml x86_64 names no folder"
run CURSIO_RELEASE_REPO=owner/name CARGO_HOME=/somewhere/cargo
expect "a release: the flag names the cargo home that the build uses" "$envs" "RUSTFLAGS=--remap-path-prefix=/somewhere/cargo=/cargo STRIP=unset"

run CURSIO_RELEASE_REPO=owner/name RUSTFLAGS="--cfg a_flag_of_the_caller"
expect "a release with a RUSTFLAGS of the caller (the workflow is one): left as it is, nothing added" "$envs" "RUSTFLAGS=--cfg a_flag_of_the_caller STRIP=unset"
run CURSIO_RELEASE_REPO=owner/name CARGO_ENCODED_RUSTFLAGS="--cfg=a_flag_of_the_caller"
expect "a release with a CARGO_ENCODED_RUSTFLAGS of the caller: no RUSTFLAGS is added over it" "$envs" "RUSTFLAGS=unset STRIP=unset"
expect "a release with flags of the caller: the program in the app is stripped all the same" "$(says "$(app_program)")" "names no folder"

# The programs for Linux are stripped by cargo for a release, and only for one; the Mac's own program is never given that word.
linux_libs="x86_64-unknown-linux-musl aarch64-unknown-linux-musl x86_64-apple-darwin"
run CURSIO_RELEASE_REPO=owner/name CURSIO_LINUX=1 INSTALLED="$linux_libs"
expect "a release: cargo strips the two programs for Linux, and not the Mac's" "$(printf '%s\n' "$envs" | sed 's|^RUSTFLAGS=[^ ]* ||' | tr '\n' ' ')" "STRIP=unset STRIP=symbols STRIP=symbols "
expect "a release: both programs for Linux are in the app" "$(ls "$target/Cursio.app/Contents/Resources/remote" | tr '\n' ' ')" "cursio-linux-aarch64 cursio-linux-x86_64 "
run CURSIO_LINUX=1 INSTALLED="$linux_libs"
expect "no release: no program for Linux is stripped by cargo" "$(printf '%s\n' "$envs" | tr '\n' ' ')" "RUSTFLAGS=unset STRIP=unset RUSTFLAGS=unset STRIP=unset RUSTFLAGS=unset STRIP=unset "

# A release is built whole, with no incremental compilation (the program is bigger with it), for the Mac's program and for each of the two for Linux, and a word of
# the caller's stays; the bundle that anyone builds for themselves is told nothing of it, so that their own build stays quick to make again.
run
expect "no release: cargo is told nothing of incremental compilation" "$incremental" "unset "
run CURSIO_RELEASE_REPO=owner/name
expect "a release: cargo is told to build whole" "$incremental" "0 "
run CURSIO_RELEASE_REPO=owner/name CARGO_INCREMENTAL=1
expect "a release with a CARGO_INCREMENTAL of the caller: left as it is" "$incremental" "1 "
run CURSIO_RELEASE_REPO=owner/name CURSIO_LINUX=1 INSTALLED="$linux_libs"
expect "a release: the two programs for Linux are built whole as well" "$incremental" "0 0 0 "
run CURSIO_LINUX=1 INSTALLED="$linux_libs"
expect "no release: the programs for Linux are told nothing of it either" "$incremental" "unset unset unset "

# The program for Windows is the file that a Windows computer made: bundle.sh builds nothing for it (a Mac cannot link one), looks at its first two letters, and
# puts it beside the programs for Linux as it is. Without it the app is made as before, and only a release says so.
printf 'MZ the program of a Windows computer\n' > "$standin/windows.exe"
printf 'a page that a download kept in place of the program\n' > "$standin/page.html"
remote_of() { ls "$target/Cursio.app/Contents/Resources/remote" 2>/dev/null | tr '\n' ' '; }
run CURSIO_WINDOWS_EXE="$standin/windows.exe"
expect "CURSIO_WINDOWS_EXE: the app has the program for Windows in its remote folder and nothing else is built for it" "$rc $(remote_of)| $calls" "0 cursio-windows-x86_64.exe | build --release --locked --features native-browser --features kit-styles --config paths.toml"
expect "the program for Windows is put in as it is" "$(cmp -s "$standin/windows.exe" "$target/Cursio.app/Contents/Resources/remote/cursio-windows-x86_64.exe" && echo same || echo different)" same
has "the build says that the program for Windows is in the app, with its size" "$said" "the program for Windows is in the app: $(wc -c < "$standin/windows.exe" | tr -d ' ') bytes"
run CURSIO_WINDOWS_EXE="$standin/windows.exe" CURSIO_LINUX=1 INSTALLED="$linux_libs"
expect "with the programs for Linux: all three are in the app" "$(remote_of)" "cursio-linux-aarch64 cursio-linux-x86_64 cursio-windows-x86_64.exe "
run CURSIO_WINDOWS_EXE="$standin/page.html"
expect "a file that is not the program of a Windows computer stops the build, and no app is made of it" "$rc $(test -e "$target/Cursio.app/Contents/Info.plist" && echo app || echo no-app)" "1 no-app"
has "the words say what the file has to be" "$said" "begins with MZ"
run CURSIO_WINDOWS_EXE="$tmp/there-is-no-such-file.exe"
expect "a file that is not there stops the build as well" "$rc" 1
run CURSIO_WINDOWS_EXE=
expect "an empty CURSIO_WINDOWS_EXE says nothing: no remote folder is left in the app" "$rc $(remote_of)" "0 "
run
case "$said" in *Windows*) expect "a build that is not a release is silent about Windows" "$said" "no word of it" ;; *) expect "a build that is not a release is silent about Windows" yes yes ;; esac
run CURSIO_RELEASE_REPO=owner/name
has "a release without the program says so" "$said" "no program for Windows in the app"
run CURSIO_RELEASE_REPO=owner/name CURSIO_WINDOWS_EXE="$standin/windows.exe"
missing=silent
case "$said" in *"no program for Windows"*) missing=said ;; esac
expect "a release with the program has it in the app, and says nothing of its being missing" "$(remote_of)|$missing" "cursio-windows-x86_64.exe |silent"

# The SDK that the program in the app says it was linked with (his A1142b: macOS 26 draws the window's buttons at 14 points for a program that says 26 and at 12 for one that says 15.5, which is what
# the minis' link writes): the newer number unless told otherwise, the oldest system as the link wrote it, and the app signed after the change. The stand-in programs say what this Mac's clang says, so
# the case of a number given uses one no SDK has yet (27.0), and the case that leaves the field alone compares with the stand-in itself.
sdk_line() { otool -l "$1" 2>/dev/null | awk '/LC_BUILD_VERSION/{f=1} f&&$1=="minos"{m=$2} f&&$1=="sdk"{s=$2; f=0} END{printf "minos %s, sdk %s", m, s}'; }
minos_of() { sdk_line "$1" | sed 's/, sdk.*//'; }
run
expect "the program in the app says the SDK of the new look and keeps the minimum that the link wrote" "$rc $(sdk_line "$(app_program)")" "0 $(minos_of "$standin/arm64"), sdk 26.2"
expect "the app is signed after the SDK is set" "$(codesign --verify --deep --strict "$target/Cursio.app" 2>&1 && echo signed)" signed
expect "the program that cargo made keeps what the link wrote (only the copy in the app is set)" "$(sdk_line "$(cargo_made)")" "$(sdk_line "$standin/arm64")"
run CURSIO_LINK_SDK=27.0
expect "a number of CURSIO_LINK_SDK is the number that is set, and the minimum stays" "$rc $(sdk_line "$(app_program)")" "0 $(minos_of "$standin/arm64"), sdk 27.0"
run CURSIO_LINK_SDK=0
expect "CURSIO_LINK_SDK=0 leaves the field as the link wrote it" "$rc $(sdk_line "$(app_program)")" "0 $(sdk_line "$standin/arm64")"
expect "CURSIO_LINK_SDK=0: the app is signed all the same" "$(codesign --verify --deep --strict "$target/Cursio.app" 2>&1 && echo signed)" signed
run CURSIO_RELEASE_REPO=owner/name CURSIO_LINK_SDK=27.0
expect "a release: the stripped program says the number too, and the app is signed" "$rc $(sdk_line "$(app_program)") $(codesign --verify --deep --strict "$target/Cursio.app" 2>&1 && echo signed)" \
    "0 $(minos_of "$standin/arm64"), sdk 27.0 signed"
run CURSIO_MAC_ARCH=x86_64 MADE_X86=x86_64 CURSIO_LINK_SDK=27.0
expect "an Intel program says the number as well, and keeps its own minimum" "$rc $(sdk_line "$(app_program)")" "0 $(minos_of "$standin/x86_64"), sdk 27.0"

echo
echo "$((total - bad)) of $total cases went as they should"
[ "$bad" = 0 ]
