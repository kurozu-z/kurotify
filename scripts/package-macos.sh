#!/bin/bash
# Builds Kurotify.app, a DMG and a ZIP from universal (or single-arch) Mach-O
# binaries. Run on macOS (locally or in GitHub Actions).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="${VERSION:-$(grep '^version = "' "$ROOT/Cargo.toml" | head -1 | cut -d'"' -f2)}"
# macOS allows only numbers and dots in the versions of a bundle.
BUNDLE_VERSION="${VERSION%%[-+]*}"
ARCH="${ARCH:-universal}"
BIN="${1:-$ROOT/dist/mac/Kurotify}"
CLI="${2:-$ROOT/dist/mac/kurotify-cli}"
OUT="${OUT:-$ROOT/dist/macos}"

test -f "$BIN" || { echo "missing binary: $BIN"; exit 1; }
test -f "$CLI" || { echo "missing CLI: $CLI"; exit 1; }
mkdir -p "$OUT"

APP="$OUT/Kurotify.app"
rm -rf "$APP" "$OUT/dmg-stage"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"

install -m 755 "$BIN" "$APP/Contents/MacOS/Kurotify"
install -m 755 "$CLI" "$APP/Contents/MacOS/kurotify-cli"
install -m 644 "$ROOT/assets/kurotify.icns" "$APP/Contents/Resources/kurotify.icns"
install -m 644 "$ROOT/MACOS.md" "$APP/Contents/Resources/README.md" 2>/dev/null || true

# The icon of macOS 26 is made of layers, and only Xcode 26 can build it. Older systems take the .icns, and
# so does a build without that Xcode, where macOS 26 puts it on a gray tile.
layered_icon() {
    [ -d "$ROOT/assets/macos/Kurotify.icon" ] || return 1
    local dev major out="$OUT/icon"
    while read -r dev; do
        major=$(DEVELOPER_DIR="$dev" xcodebuild -version 2>/dev/null | awk 'NR == 1 { print int($2) }')
        [ "${major:-0}" -ge 26 ] || continue
        rm -rf "$out" && mkdir -p "$out"
        DEVELOPER_DIR="$dev" xcrun actool "$ROOT/assets/macos/Kurotify.icon" --compile "$out" \
            --app-icon Kurotify --platform macosx --target-device mac --minimum-deployment-target 12.0 \
            --output-partial-info-plist "$out/partial.plist" --errors --warnings >&2 || continue
        # It says nothing when it made nothing.
        [ -f "$out/Assets.car" ] || continue
        install -m 644 "$out/Assets.car" "$APP/Contents/Resources/Assets.car"
        rm -rf "$out"
        return 0
    done < <(xcode-select -p 2>/dev/null; ls -d /Applications/Xcode_26*.app/Contents/Developer 2>/dev/null | sort -rV)
    return 1
}
ICON_NAME=""
if layered_icon; then
    ICON_NAME="<key>CFBundleIconName</key><string>Kurotify</string>"
elif [ "${LAYERED_ICON:-}" = required ]; then
    echo "the layered icon was not built"
    exit 1
fi

cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key>
    <string>en</string>
    <key>CFBundleDisplayName</key>
    <string>Kurotify</string>
    <key>CFBundleExecutable</key>
    <string>Kurotify</string>
    <key>CFBundleIconFile</key>
    <string>kurotify.icns</string>
    ${ICON_NAME}
    <key>CFBundleIdentifier</key>
    <string>com.kurotify.Kurotify</string>
    <key>CFBundleInfoDictionaryVersion</key>
    <string>6.0</string>
    <key>CFBundleName</key>
    <string>Kurotify</string>
    <key>CFBundlePackageType</key>
    <string>APPL</string>
    <key>CFBundleShortVersionString</key>
    <string>${BUNDLE_VERSION}</string>
    <key>CFBundleVersion</key>
    <string>${BUNDLE_VERSION}</string>
    <key>LSApplicationCategoryType</key>
    <string>public.app-category.music</string>
    <key>LSMinimumSystemVersion</key>
    <string>12.0</string>
    <key>NSHumanReadableCopyright</key>
    <string>Copyright © 2026 Kurozu (Kurozu Heavy)</string>
    <key>NSHighResolutionCapable</key>
    <true/>
    <key>NSPrincipalClass</key>
    <string>NSApplication</string>
</dict>
</plist>
EOF

if command -v codesign >/dev/null 2>&1; then
    # Ad-hoc signature so Apple Silicon can run the app locally without a
    # Developer ID. For public distribution without Gatekeeper warnings,
    # sign with a Developer ID and notarize the DMG.
    codesign --force --sign - --timestamp=none "$APP/Contents/MacOS/kurotify-cli" >/dev/null 2>&1 || true
    codesign --force --sign - --timestamp=none "$APP" >/dev/null 2>&1 || true
    codesign --verify --strict "$APP"
fi

DMG="$OUT/Kurotify-${VERSION}-macos-${ARCH}.dmg"
ZIP="$OUT/Kurotify-${VERSION}-macos-${ARCH}.zip"
rm -f "$DMG" "$ZIP"
if python3 -c 'import dmgbuild' 2>/dev/null; then
    python3 -m dmgbuild -s "$ROOT/scripts/dmg-settings.py" -D app="$APP" -D assets="$ROOT/assets" "Kurotify ${VERSION}" "$DMG"
else
    # The same image without the picture behind the icons.
    mkdir -p "$OUT/dmg-stage"
    cp -R "$APP" "$OUT/dmg-stage/"
    ln -s /Applications "$OUT/dmg-stage/Applications"
    hdiutil create -fs HFS+ -volname "Kurotify ${VERSION}" -srcfolder "$OUT/dmg-stage" -ov -format UDZO "$DMG" >/dev/null
    rm -rf "$OUT/dmg-stage"
fi
ditto -c -k --sequesterRsrc --keepParent "$APP" "$ZIP"
echo "Created:"
ls -lh "$DMG" "$ZIP"
