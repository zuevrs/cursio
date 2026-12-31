#!/bin/sh
# Builds a release binary and wraps it as Cursio.app next to it, so that macOS
# shows the right name in the menu bar and the Dock.
#
#   ./bundle.sh          builds target/Cursio.app
#   open target/Cursio.app
#
# The CPU of the app is CURSIO_MAC_ARCH. arm64 (Macs with Apple silicon) is the build of every release, and what cargo makes on such a Mac when
# the variable is not set. x86_64 is the second build, for Macs with an Intel processor: cargo is told --target x86_64-apple-darwin (the target
# must be installed: rustup target add x86_64-apple-darwin), and the app is the same in every other way. When the variable is set, lipo reads the
# program that cargo made and the script stops if it is for another CPU; when it is not set, what cargo built for this Mac is bundled as it always
# was, and nothing is checked.
#
#   CURSIO_SPEECH_PROGRAM=/path/to/transcribe-cli ./bundle.sh     also puts the approved program that recognizes speech on this computer in the app
#                                                                   (release/speech_package.sh; for an app that you build for yourself, never a release)
set -e
cd "$(dirname "$0")"
# The repository that the app asks which version of Cursio is the newest (src/update_check.rs reads it at build time with option_env!). Only a
# release sets it (OWNER/NAME): there is NO default here, so a bundle that anyone builds for themselves has none and never asks. An empty
# value is no value, and the compile does not see it.
if [ -n "${CURSIO_RELEASE_REPO:-}" ]; then
    export CURSIO_RELEASE_REPO
else
    unset CURSIO_RELEASE_REPO
fi
# A release carries no folder of the account that built it. What cargo writes into a program as the place of a library's source begins with the
# cargo home of that account (a panic in a library prints /Users/NAME/.cargo/registry/src/...); this one flag writes it as /cargo, the flag that
# the Build step of .github/workflows/release.yml sets, and nothing else is added to it (docs/RELEASE.md). A RUSTFLAGS that the caller already has
# is left as it is, which is how that step's own value stays the only one. A bundle that anyone builds for themselves is built as it always was.
cargo_home="${CARGO_HOME:-${HOME:+$HOME/.cargo}}"
if [ -n "${CURSIO_RELEASE_REPO:-}" ] && [ -n "$cargo_home" ] && [ -z "${RUSTFLAGS:-}" ] && [ -z "${CARGO_ENCODED_RUSTFLAGS:-}" ]; then
    export RUSTFLAGS="--remap-path-prefix=$cargo_home=/cargo"
fi
# A release is built whole. With incremental compilation, which `[profile.release]` asks for so that every own build is quick to make again, cargo cuts each crate
# into 256 pieces that are optimised one by one (16 without it), and the program that comes out is bigger (a little under 1% after the strip, 3% before it). The release workflow has it off as
# well (CARGO_INCREMENTAL in the env of its job, and the cache action on GitHub's Macs), for a compile that sees another value builds again. A value that the caller
# has is left as it is, and a bundle that anyone builds for themselves is built as it always was.
if [ -n "${CURSIO_RELEASE_REPO:-}" ]; then
    export CARGO_INCREMENTAL="${CARGO_INCREMENTAL:-0}"
fi

# The workflow prebuilds the app with its own profile. Reuse it unless a smaller build was requested explicitly.
size_profile() {
    export CARGO_PROFILE_RELEASE_OPT_LEVEL=z CARGO_PROFILE_RELEASE_LTO=fat CARGO_PROFILE_RELEASE_CODEGEN_UNITS=1
}
if [ "${CURSIO_FAST:-0}" = 1 ]; then
    export CARGO_PROFILE_RELEASE_OPT_LEVEL=s CARGO_PROFILE_RELEASE_LTO=thin
elif [ "${CURSIO_SIZE:-}" = max ] || [ "${CURSIO_STRIP:-0}" = 1 ]; then
    size_profile
elif [ -n "${CURSIO_RELEASE_REPO:-}" ] && [ -z "${CARGO_PROFILE_RELEASE_OPT_LEVEL:-}" ] && [ -z "${CARGO_PROFILE_RELEASE_LTO:-}" ]; then
    size_profile
fi
arch="${CURSIO_MAC_ARCH:-}"
case "${arch:-arm64}" in
    arm64) cargo_target="" ;;
    x86_64) cargo_target="x86_64-apple-darwin" ;;
    *)
        echo "bundle.sh: CURSIO_MAC_ARCH is arm64 or x86_64, not '$arch'" >&2
        exit 1
        ;;
esac
target="${CARGO_TARGET_DIR:-target}"
if [ -z "$cargo_target" ]; then
    program="$target/release/cursio"
else
    if [ ! -d "$(rustc --print target-libdir --target "$cargo_target" 2>/dev/null)" ]; then
        echo "bundle.sh: the Rust target $cargo_target is not installed (rustup target add $cargo_target)" >&2
        exit 1
    fi
    program="$target/$cargo_target/release/cursio"
fi
# The Browser's own pages are drawn by the system's web view, which is what `browser_view` is where the file says nothing (src/browser/native/model.rs), and only a program built with
# the feature `native-browser` can show it: the feature gives the window the layer that a view is put in between its content and its menus (Cargo.toml). So the app is built with it.
# CURSIO_NATIVE_BROWSER=0 leaves it out, and the Browser then draws pictures. The programs for Linux below have no window and are built as they were.
features=""
if [ "${CURSIO_NATIVE_BROWSER:-1}" != "0" ]; then
    features="--features native-browser"
fi
# Local arm64 trials share the approved helper with the main checkout, even in a detached worktree.
# An explicit path takes precedence. Set CURSIO_SPEECH_PROGRAM="" to build a trial without it.
# Releases never carry the helper (docs/RELEASE.md, "The speech program").
speech_program="${CURSIO_SPEECH_PROGRAM:-}"
if [ -n "$speech_program" ]; then
    if [ -n "${CURSIO_RELEASE_REPO:-}" ]; then
        echo "bundle.sh: CURSIO_SPEECH_PROGRAM is for an app that you build for yourself: a release does not carry the speech program" >&2
        exit 1
    fi
    sh release/speech_package.sh check "$speech_program" || {
        echo "bundle.sh: the speech program that CURSIO_SPEECH_PROGRAM names cannot go into an app made here, so nothing was built" >&2
        exit 1
    }
elif [ "${CURSIO_FAST:-0}" = 1 ] && [ -z "${CURSIO_RELEASE_REPO:-}" ] && [ -z "${CURSIO_SPEECH_PROGRAM+x}" ] &&
    [ "${arch:-$(uname -m)}" = arm64 ]; then
    common=$(git rev-parse --git-common-dir 2>/dev/null || true)
    if [ -n "$common" ]; then
        cached="$(dirname "$common")/../.par/scratch/transcribe-build/bin/transcribe-cli"
        if [ -f "$cached" ] && sh release/speech_package.sh check "$cached"; then
            speech_program="$cached"
        fi
    fi
fi
sign="${CURSIO_SIGN:-}"
dev=""
dev_keychain="${CURSIO_DEV_KEYCHAIN:-$HOME/Library/Keychains/cursio-dev.keychain-db}"
if [ -z "$sign" ] && [ -f "$dev_keychain" ]; then
    security unlock-keychain -p "" "$dev_keychain" >/dev/null 2>&1 || true
    if security find-identity -v -p codesigning "$dev_keychain" 2>/dev/null | grep -q '"Cursio Dev Signing"'; then
        dev=1
    else
        echo "note: the certificate of ./sign-dev.sh is not trusted yet (./sign-dev.sh --trust); the bundle is signed ad hoc"
    fi
fi
sign_bundle_item() {
    if [ -n "$dev" ]; then
        ./sign-dev.sh --sign "$1"
    else
        codesign --force --sign "${sign:--}" "$1"
    fi
}

# Sign before hashing. Never modify the staged original or re-sign the copy after cargo has pinned it.
resident=""
if [ -n "$speech_program" ] && [ -f "$(dirname "$speech_program")/transcribe-resident" ]; then
    speech_tmp=$(mktemp -d "${TMPDIR:-/tmp}/cursio-speech.XXXXXXXX")
    trap 'rm -rf "$speech_tmp"' EXIT
    resident="$speech_tmp/transcribe-resident"
    cp -X "$(dirname "$speech_program")/transcribe-resident" "$resident"
    chmod 755 "$resident"
    sign_bundle_item "$resident"
    digest=$(shasum -a 256 "$resident")
    export CURSIO_SPEECH_RESIDENT_SHA256="${digest%% *}"
fi
styles=$(python3 tools/textarea/build.py prepare)
cargo build --release --locked $features ${cargo_target:+--target "$cargo_target"} --features kit-styles --config "$styles"
if [ -n "$arch" ] && [ "$(lipo -archs "$program" 2>/dev/null)" != "$arch" ]; then
    echo "bundle.sh: the program is $(lipo -archs "$program" 2>/dev/null || echo 'not there'), and CURSIO_MAC_ARCH says $arch" >&2
    exit 1
fi
app="$target/Cursio.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$program" "$app/Contents/MacOS/cursio"
# A release has no symbols either. `strip -S -x` takes out of the program IN THE APP the local symbols (the name of every function, which is the
# larger part of the program's size that a release does not need) and any debug entries (a build with debug information names the folder of every
# object file there); the program that cargo made stays as it was, so that its time and the cache of the next build are not touched (the release
# workflow looks at that time). The signature is made at the end of this script, after it.
if [ -n "${CURSIO_RELEASE_REPO:-}" ] || [ "${CURSIO_STRIP:-0}" = 1 ]; then
    strip -S -x "$app/Contents/MacOS/cursio"
fi
# The SDK that the program says it was linked with (the field `sdk` of its LC_BUILD_VERSION). A Mac with macOS 26 draws a program that says an older SDK the old way: the window's three buttons
# at 12 points on a pitch of 20, and not the 14 on a pitch of 23 of the new look, which is the one Rex has (the capsule behind them is made for whatever the system draws: sidebar/reveal.rs, `LightsSize`).
# The minis and the CI's image are macOS 15 with SDK 15.5, so what they link says 15.5; here the program is made to say the newer number. Only the field is set (the program is the very same one, and
# `minos`, the oldest system it runs on, stays what the link wrote); on a Mac older than 26 nothing is drawn differently. This is the ONE place the number is written. CURSIO_LINK_SDK=0 leaves the
# field as the link wrote it, and a Mac with no `vtool` says so and does the same. The signature is made at the end of this script, after it (a changed program has no valid one).
link_sdk="${CURSIO_LINK_SDK:-26.2}"
if [ "$link_sdk" != "0" ]; then
    if command -v vtool >/dev/null 2>&1; then
        minos="$(otool -l "$app/Contents/MacOS/cursio" | awk '/LC_BUILD_VERSION/{f=1} f&&$1=="minos"{print $2; exit}')"
        vtool -set-build-version macos "${minos:-11.0}" "$link_sdk" -replace -output "$app/Contents/MacOS/cursio" "$app/Contents/MacOS/cursio" >/dev/null 2>&1 || {
            echo "bundle.sh: vtool could not set the SDK of the program to $link_sdk" >&2
            exit 1
        }
    else
        echo "note: there is no vtool, so the program says the SDK that it was linked with"
    fi
fi
# Stage the approved helper and licence texts before signing, where src/speech/local/pins.rs looks for them.
# It is looked at again once it is there, and the signature at the end of this script covers it. Whether the app uses it is `pins::program`'s to say, not this script's.
if [ -n "$speech_program" ]; then
    sh release/speech_package.sh put "$speech_program" "$app" ${resident:+"$resident"} || {
        echo "bundle.sh: the speech program could not be put in the app" >&2
        exit 1
    }
fi
# The icons are drawn by icon/make_icon.py; the results are kept next to it. The
# Light one is the app's icon. The Dark one is for the Dock when the Mac is in
# its dark look: the app sets it itself (src/dock_icon.rs), so it is only here.
cp icon/AppIcon.icns "$app/Contents/Resources/AppIcon.icns"
cp icon/AppIconDark.icns "$app/Contents/Resources/AppIconDark.icns"
# Only the named files go into the signed app. Keep source artwork and generator output out.
resources="$app/Contents/Resources"
mkdir -p "$resources/fonts" "$resources/app-icons/tiles" "$resources/i18n"
install -m 644 assets/fonts/SymbolsNerdFontMono-Regular.ttf "$resources/fonts/"
install -m 644 assets/app-icons/ember.png assets/app-icons/moss.png assets/app-icons/slate.png "$resources/app-icons/"
install -m 644 assets/app-icons/tiles/light.png assets/app-icons/tiles/dark.png assets/app-icons/tiles/ember.png \
    assets/app-icons/tiles/moss.png assets/app-icons/tiles/slate.png "$resources/app-icons/tiles/"
install -m 644 i18n/ru.tsv "$resources/i18n/"

# The programs "Install Cursio" (Settings, Computers) puts on a Linux
# server: the part of Cursio that has no window, built for musl so that it
# needs nothing of the system and runs on any Linux. Linking is done by the
# linker that comes with Rust, so the only things needed are the two targets:
#
#   rustup target add x86_64-unknown-linux-musl aarch64-unknown-linux-musl
#
# Without them the app is made without these programs, and says so. Another
# kind of computer is given the program of this app (when it is a Mac like
# this one) or has to build Cursio itself. CURSIO_LINUX=0 leaves them out.
mkdir -p "$app/Contents/Resources/remote"
if [ "${CURSIO_LINUX:-1}" != "0" ]; then
    if [ -n "${CURSIO_RELEASE_REPO:-}" ] && [ "${CURSIO_FAST:-0}" != 1 ]; then
        size_profile
    fi
    for arch in x86_64 aarch64; do
        triple="$arch-unknown-linux-musl"
        if [ ! -d "$(rustc --print target-libdir --target "$triple" 2>/dev/null)" ]; then
            echo "note: no program for Linux $arch in the app (rustup target add $triple)"
            continue
        fi
        linker="CARGO_TARGET_$(echo "$triple" | tr 'a-z-' 'A-Z_')_LINKER"
        # The programs for Linux are made in a folder of their own, so a release can ask cargo to strip them there (the strip of a Mac does not read them).
        strip_linux=""
        [ -z "${CURSIO_RELEASE_REPO:-}" ] || strip_linux="CARGO_PROFILE_RELEASE_STRIP=symbols"
        if env "$linker=rust-lld" $strip_linux cargo build --release --no-default-features \
            --target "$triple" --target-dir "$target/linux"; then
            cp "$target/linux/$triple/release/cursio" "$app/Contents/Resources/remote/cursio-linux-$arch"
        else
            echo "note: the program for Linux $arch could not be built; the app is made without it"
        fi
    done
fi
# The program "Install Cursio" puts on a Windows PC, in the same folder: the part of Cursio that has no window, built for Windows. A Mac cannot link it (the
# linker of Windows is part of Visual Studio), so it is the file that a Windows computer made of this very commit,
#
#   cargo build --locked --release --no-default-features        (target\release\cursio.exe)
#
# and CURSIO_WINDOWS_EXE names it. It costs its size in the app and in the dmg. The file is looked at before it is put in: one that does not begin with the two
# letters of a Windows program (a Mac's or a Linux's program, a page of an error that a download kept) would be sent to every PC that is set up from this app.
# Without the variable the app is made without it, as it is without the programs for Linux, and a release says so; a PC is then told which file it needs.
if [ -n "${CURSIO_WINDOWS_EXE:-}" ]; then
    if [ ! -f "$CURSIO_WINDOWS_EXE" ] || [ "$(head -c 2 "$CURSIO_WINDOWS_EXE" | od -An -c | tr -d ' ')" != "MZ" ]; then
        echo "bundle.sh: CURSIO_WINDOWS_EXE is not the program of a Windows computer (a file that begins with MZ): $CURSIO_WINDOWS_EXE" >&2
        exit 1
    fi
    mkdir -p "$app/Contents/Resources/remote"
    cp "$CURSIO_WINDOWS_EXE" "$app/Contents/Resources/remote/cursio-windows-x86_64.exe"
    echo "the program for Windows is in the app: $(wc -c < "$app/Contents/Resources/remote/cursio-windows-x86_64.exe" | tr -d ' ') bytes"
elif [ -n "${CURSIO_RELEASE_REPO:-}" ]; then
    echo "note: no program for Windows in the app (CURSIO_WINDOWS_EXE names the cursio.exe that a Windows computer built of this commit)"
fi
rmdir "$app/Contents/Resources/remote" 2>/dev/null || true
# The plugins that come with the app. plugins/SHIPPED names them, one folder of plugins/ a line, and of each folder only its manifest, its Luau files and its
# pictures go in (a tools/ folder, which holds the scripts that make the pictures, stays in the repository). The other folders of plugins/ are not in the
# app, and neither is plugins/index.toml, which lists them: the app has an index.toml of its own, with the plugins it carries and no others. The program
# reads this folder as a second place for plugins, one that it never writes to (src/plugin_included.rs). CURSIO_SHIPPED_PLUGINS=0 leaves it out.
if [ "${CURSIO_SHIPPED_PLUGINS:-1}" != "0" ]; then
    shipped="$app/Contents/Resources/plugins"
    names=$(sed -e 's/[[:space:]]*$//' -e '/^#/d' -e '/^$/d' plugins/SHIPPED)
    mkdir -p "$shipped"
    printf '# The plugins that come with this app\n\n' > "$shipped/index.toml"
    for name in $names; do
        case "$name" in
            */*|.*)
                echo "bundle.sh: plugins/SHIPPED names '$name', which is not a folder of plugins/" >&2
                exit 1
                ;;
        esac
        src="plugins/$name"
        if [ ! -f "$src/plugin.toml" ]; then
            echo "bundle.sh: plugins/SHIPPED names $name, and $src/plugin.toml is not there" >&2
            exit 1
        fi
        mkdir -p "$shipped/$name"
        cp "$src/plugin.toml" "$shipped/$name/plugin.toml"
        (cd "$src" && find . -path ./tools -prune -o -type f \( -name '*.luau' -o \( -path './img/*' ! -name '.*' \) \) -print) | while IFS= read -r file; do
            mkdir -p "$shipped/$name/$(dirname "$file")"
            cp "$src/$file" "$shipped/$name/$file"
        done
        title=$(sed -n 's/^name = "\(.*\)"$/\1/p' "$src/plugin.toml" | head -1)
        about=$(sed -n 's/^description = "\(.*\)"$/\1/p' "$src/plugin.toml" | head -1)
        printf '[[plugin]]\nid = "%s"\nname = "%s"\ndescription = "%s"\nsource = "plugins/%s"\n\n' "$name" "$title" "$about" "$name" >> "$shipped/index.toml"
    done
    for name in $names; do
        if [ ! -f "$shipped/$name/plugin.toml" ]; then
            echo "bundle.sh: the plugin $name is not in the app after the copy" >&2
            exit 1
        fi
    done
fi
# The new form of the icon, which macOS 26 draws in the Mac's own look: icon/put_icon.sh says how it is made, and what is taken when
# there is no actool here. It sets icon_name, the line of Info.plist below that names the icon, and leaves it empty when the old form
# of the icon (the .icns above) is all there is.
. icon/put_icon.sh
put_icon "$app"
version=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundleDevelopmentRegion</key><string>en</string>
    <key>CFBundleLocalizations</key><array><string>en</string><string>ru</string></array>
    <key>CFBundleName</key><string>Cursio</string>
    <key>CFBundleDisplayName</key><string>Cursio</string>
    <key>CFBundleIdentifier</key><string>dev.cursio.terminal</string>
    <key>CFBundleExecutable</key><string>cursio</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleIconFile</key><string>AppIcon</string>
    $icon_name
    <key>CFBundleShortVersionString</key><string>$version</string>
    <key>CFBundleVersion</key><string>$version</string>
    <key>LSMinimumSystemVersion</key><string>15.0</string>
    <key>LSApplicationCategoryType</key><string>public.app-category.developer-tools</string>
    <key>NSPrincipalClass</key><string>NSApplication</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSSupportsAutomaticGraphicsSwitching</key><true/>
    <key>NSMicrophoneUsageDescription</key><string>Cursio uses the microphone for dictation and voice calls. In hands-free mode, you can speak without holding a key.</string>
    <key>NSSpeechRecognitionUsageDescription</key><string>Cursio uses speech recognition for dictation, messages to your agent and spoken commands during calls.</string>
    <key>NSLocalNetworkUsageDescription</key><string>A program running in a Cursio terminal wants to use the local network. That may be ssh to a computer at home or a dev server. Cursio itself uses it to wake a computer and to connect to one of yours.</string>
    <key>NSFocusStatusUsageDescription</key><string>Cursio holds its own sounds back while a Focus is on. It asks the Mac only whether one is on, and nothing else about it.</string>
    <key>CFBundleDocumentTypes</key>
    <array>
        <dict>
            <key>CFBundleTypeName</key><string>Folder</string>
            <key>CFBundleTypeRole</key><string>Viewer</string>
            <key>LSHandlerRank</key><string>Alternate</string>
            <key>LSItemContentTypes</key><array><string>public.folder</string></array>
        </dict>
    </array>
    <key>CFBundleURLTypes</key>
    <array>
        <dict>
            <key>CFBundleURLName</key><string>dev.cursio.terminal</string>
            <key>CFBundleTypeRole</key><string>Viewer</string>
            <key>CFBundleURLSchemes</key><array><string>cursio</string></array>
        </dict>
    </array>
    <key>NSServices</key>
    <array>
        <dict>
            <key>NSMenuItem</key><dict><key>default</key><string>Open in Cursio</string></dict>
            <key>NSMessage</key><string>openInCursio</string>
            <key>NSPortName</key><string>Cursio</string>
            <key>NSSendFileTypes</key><array><string>public.folder</string></array>
        </dict>
        <dict>
            <key>NSMenuItem</key><dict><key>default</key><string>Ask the agent in Cursio</string></dict>
            <key>NSMessage</key><string>askInCursio</string>
            <key>NSPortName</key><string>Cursio</string>
            <key>NSSendTypes</key><array><string>public.utf8-plain-text</string><string>NSStringPboardType</string></array>
        </dict>
        <dict>
            <key>NSMenuItem</key><dict><key>default</key><string>Attach to a Cursio Thread</string></dict>
            <key>NSMessage</key><string>attachToCursio</string>
            <key>NSPortName</key><string>Cursio</string>
            <key>NSSendFileTypes</key><array><string>public.data</string></array>
        </dict>
    </array>
</dict>
</plist>
PLIST
# Signed as a whole, so that the system sees the bundle, with its identifier
# and Info.plist, as one thing: notifications are given to the bundle, and
# need it. What the system lets an ad-hoc signed app do (the microphone,
# speech recognition, the screen) is remembered for that one build and has to
# be allowed again after the next; with a certificate it is kept. So the
# certificate that ./sign-dev.sh makes (once, in a keychain file of its own) is
# used when it is there and trusted; CURSIO_SIGN names another one from the
# keychain (a self-signed one will do); without either the signature is ad hoc.
if [ -n "$resident" ]; then
    # The helper and the app must keep the same identity. A failed signature cannot silently change it.
    sign_bundle_item "$app"
elif [ -n "$dev" ]; then
    # ./sign-dev.sh puts the keychain file in the list for as long as `codesign` takes, and puts the list back.
    if ! ./sign-dev.sh --sign "$app" >/dev/null 2>&1; then
        echo "note: the bundle could not be signed with the certificate; it is signed ad hoc"
        codesign --force --sign - "$app" >/dev/null 2>&1 || echo "note: the bundle could not be signed"
    fi
else
    codesign --force --sign "${sign:--}" "$app" >/dev/null 2>&1 || echo "note: the bundle could not be signed"
fi
echo "built $app"
