#!/bin/sh
# Builds a release binary and wraps it as Cursio.app next to it, so that macOS
# shows the right name in the menu bar and the Dock.
#
#   ./bundle.sh          builds target/Cursio.app
#   open target/Cursio.app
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
cargo build --release
target="${CARGO_TARGET_DIR:-target}"
app="$target/Cursio.app"
rm -rf "$app"
mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
cp "$target/release/cursio" "$app/Contents/MacOS/cursio"
# The icons are drawn by icon/make_icon.py; the results are kept next to it. The
# Light one is the app's icon. The Dark one is for the Dock when the Mac is in
# its dark look: the app sets it itself (src/dock_icon.rs), so it is only here.
cp icon/AppIcon.icns "$app/Contents/Resources/AppIcon.icns"
cp icon/AppIconDark.icns "$app/Contents/Resources/AppIconDark.icns"
# The programs "Install there" (Settings, Other computers) puts on a Linux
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
    for arch in x86_64 aarch64; do
        triple="$arch-unknown-linux-musl"
        if [ ! -d "$(rustc --print target-libdir --target "$triple" 2>/dev/null)" ]; then
            echo "note: no program for Linux $arch in the app (rustup target add $triple)"
            continue
        fi
        linker="CARGO_TARGET_$(echo "$triple" | tr 'a-z-' 'A-Z_')_LINKER"
        if env "$linker=rust-lld" cargo build --release --no-default-features \
            --target "$triple" --target-dir "$target/linux"; then
            cp "$target/linux/$triple/release/cursio" "$app/Contents/Resources/remote/cursio-linux-$arch"
        else
            echo "note: the program for Linux $arch could not be built; the app is made without it"
        fi
    done
fi
rmdir "$app/Contents/Resources/remote" 2>/dev/null || true
# macOS 26 draws an icon in the old form (the .icns above) as it is, when the
# picture has its own plate; one without a plate it puts on a plate of its own.
# The new form is made in Icon Composer: icon/make_icon.py writes the package
# icon/AppIcon.icon, and actool, a tool of Xcode 26, compiles it to Assets.car,
# which the system draws in the Mac's own look (light, dark, tinted, clear) and
# finds by CFBundleIconName. DEVELOPER_DIR names the Xcode to take actool from,
# else xcrun finds one. It compiles into a folder of its own and only Assets.car
# is taken from it: actool also writes an AppIcon.icns, with four sizes, that
# would be put over the one drawn by hand; and when it cannot read the package
# (an Xcode older than 26) it says "warning" and still exits with 0 and no
# Assets.car, so what is looked for is the file and the warning, not the status.
# The old form stays in the bundle in every case: macOS 15 and older do not read
# the new one (src/dock_icon.rs gives them the dark file in a dark look), and
# with no Xcode, or one that cannot compile the package, it is all there is.
icon_name=""
if [ -d icon/AppIcon.icon ]; then
    actool=""
    if [ -n "${DEVELOPER_DIR:-}" ] && [ -x "$DEVELOPER_DIR/usr/bin/actool" ]; then
        actool="$DEVELOPER_DIR/usr/bin/actool"
    else
        actool="$(xcrun --find actool 2>/dev/null || true)"
    fi
    if [ -z "$actool" ]; then
        echo "note: no actool (Xcode) here; the old form of the icon is used"
    else
        compiled="$(mktemp -d)"
        if "$actool" icon/AppIcon.icon --compile "$compiled" \
            --output-format human-readable-text --notices --warnings --errors \
            --output-partial-info-plist "$compiled/icon.plist" --app-icon AppIcon \
            --include-all-app-icons --enable-on-demand-resources NO \
            --development-region en --target-device mac \
            --minimum-deployment-target 15.0 --platform macosx >"$compiled/said" 2>&1 \
            && [ -f "$compiled/Assets.car" ] && ! grep -q 'warning:' "$compiled/said"; then
            cp "$compiled/Assets.car" "$app/Contents/Resources/Assets.car"
            icon_name='<key>CFBundleIconName</key><string>AppIcon</string>'
        else
            echo "note: icon/AppIcon.icon could not be compiled ($(grep -m1 -i -e 'warning:' -e 'error:' "$compiled/said" || echo 'no Assets.car')); the old form of the icon is used"
        fi
        rm -rf "$compiled"
    fi
fi
version=$(sed -n 's/^version *= *"\(.*\)"/\1/p' Cargo.toml | head -1)
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundleDevelopmentRegion</key><string>en</string>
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
    <key>NSMicrophoneUsageDescription</key><string>Cursio listens while you hold the dictation key, and only then, to type what you say into the terminal you are in.</string>
    <key>NSSpeechRecognitionUsageDescription</key><string>Cursio has the system turn what you say into text, to type it into the terminal you are in.</string>
    <key>NSLocalNetworkUsageDescription</key><string>A program running in a Cursio terminal wants to use the local network. That may be ssh to a computer at home or a dev server. Cursio itself uses it to wake a computer and to connect to one of yours.</string>
    <key>CFBundleDocumentTypes</key>
    <array>
        <dict>
            <key>CFBundleTypeName</key><string>Folder</string>
            <key>CFBundleTypeRole</key><string>Viewer</string>
            <key>LSHandlerRank</key><string>Alternate</string>
            <key>LSItemContentTypes</key><array><string>public.folder</string></array>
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
if [ -n "$dev" ]; then
    # ./sign-dev.sh puts the keychain file in the list for as long as `codesign` takes, and puts the list back.
    if ! ./sign-dev.sh --sign "$app" >/dev/null 2>&1; then
        echo "note: the bundle could not be signed with the certificate; it is signed ad hoc"
        codesign --force --sign - "$app" >/dev/null 2>&1 || echo "note: the bundle could not be signed"
    fi
else
    codesign --force --sign "${sign:--}" "$app" >/dev/null 2>&1 || echo "note: the bundle could not be signed"
fi
echo "built $app"
