#!/bin/sh
# The cases of the CPU that bundle.sh builds the app for (CURSIO_MAC_ARCH: arm64, x86_64, or nothing, which is the build of this Mac as it always was).
# A stand-in `cargo` writes where cargo would put the program, a real Mach-O of the CPU it was asked for (clang makes one of each, so `lipo -archs` says
# what it says on a real file), and a stand-in `rustc` says which Rust targets are installed. What is looked at is how bundle.sh calls cargo, which program
# it puts into the app, and when it refuses. No real build is made, and the app is made in a folder of the test's own.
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
mkdir -p "$standin" "$tmp/bin"
printf 'int main(void) { return 0; }\n' > "$tmp/main.c"
clang -arch arm64 -o "$standin/arm64" "$tmp/main.c"
clang -arch x86_64 -o "$standin/x86_64" "$tmp/main.c"
lipo -create "$standin/arm64" "$standin/x86_64" -output "$standin/universal"
printf 'a program for Linux\n' > "$standin/linux"

# cargo: one line for each start (what it was told), and the program it was asked for, in the place that cargo writes it: target/release for the
# build of this Mac, target/TRIPLE/release for a build with --target. MADE_HOST and MADE_X86 name the program that comes out of those two ways.
cat > "$tmp/bin/cargo" <<'CARGO'
#!/bin/sh
echo "$*" >> "$CALLS"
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
# on the PATH and no CURSIO_MAC_ARCH unless it is given. Sets rc, said, target and calls (the lines cargo was started with).
run() {
    runs=$((runs + 1))
    target="$tmp/target-$runs"
    calls="$tmp/calls-$runs"
    : > "$calls"
    mkdir -p "$target/release"
    cp "$standin/arm64" "$target/release/cursio"
    rc=0
    said=$(env -u CURSIO_MAC_ARCH -u CURSIO_LINUX PATH="$tmp/bin:$PATH" CARGO_TARGET_DIR="$target" CALLS="$calls" STANDIN="$standin" LIBS="$tmp/libs-$runs" \
        INSTALLED="x86_64-apple-darwin" CURSIO_DEV_KEYCHAIN="$tmp/no-keychain" CURSIO_LINUX=0 "$@" sh "$bundle" 2>&1) || rc=$?
    calls=$(cat "$calls")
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
expect "nothing said: cargo is run as it always was, with no --target" "$rc $calls" "0 build --release"
expect "nothing said: the app has the program of target/release" "$(app_cpu)" arm64
run MADE_HOST=x86_64
expect "nothing said on an Intel Mac: its own build is bundled and nothing is checked" "$rc $calls $(app_cpu)" "0 build --release x86_64"
run CURSIO_MAC_ARCH=
expect "an empty CURSIO_MAC_ARCH says nothing" "$rc $calls $(app_cpu)" "0 build --release arm64"

run CURSIO_MAC_ARCH=arm64
expect "arm64: the same cargo, the program of target/release" "$rc $calls $(app_cpu)" "0 build --release arm64"
run CURSIO_MAC_ARCH=x86_64
expect "x86_64: cargo is given the Intel target, and the app has the program of that target, not the arm64 one that lay in target/release" \
    "$rc $calls $(app_cpu)" "0 build --release --target x86_64-apple-darwin x86_64"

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
expect "both apps carry both programs for Linux" "$(ls "$intel_app/Contents/Resources/remote" | tr '\n' ' ')|$(ls "$arm_app/Contents/Resources/remote" | tr '\n' ' ')" \
    "cursio-linux-aarch64 cursio-linux-x86_64 |cursio-linux-aarch64 cursio-linux-x86_64 "
expect "Resources are the same in both apps" "$(diff -r "$intel_app/Contents/Resources" "$arm_app/Contents/Resources" >/dev/null && echo same || echo different)" same
expect "Info.plist is the same in both apps" "$(cmp -s "$intel_app/Contents/Info.plist" "$arm_app/Contents/Info.plist" && echo same || echo different)" same
expect "the app of each CPU is signed" "$(codesign --verify --deep --strict "$arm_app" 2>&1 && codesign --verify --deep --strict "$intel_app" 2>&1 && echo signed)" signed

echo
echo "$((total - bad)) of $total cases went as they should"
[ "$bad" = 0 ]
