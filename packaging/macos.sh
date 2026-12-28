#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
version=${1:-0.1.0}
arch=${2:-aarch64}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]]
[[ $arch == x86_64 || $arch == aarch64 ]]
mkdir -p target/dist
folder=$(mktemp -d "$PWD/target/mac.XXXXXX")
app="$folder/SkillDock.app"
image="target/dist/SkillDock-$version-macos-$arch.dmg"
mkdir -p "$app/Contents/MacOS"
install -m755 "target/$arch-apple-darwin/release/skilldock" "$app/Contents/MacOS/skilldock"
ln -s /Applications "$folder/Applications"
cat > "$app/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleExecutable</key><string>skilldock</string>
<key>CFBundleName</key><string>SkillDock</string>
<key>CFBundleIdentifier</key><string>io.skilldock.SkillDock</string>
<key>CFBundleShortVersionString</key><string>$version</string>
<key>CFBundleVersion</key><string>$version</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>NSHighResolutionCapable</key><true/>
</dict></plist>
PLIST
plutil -lint "$app/Contents/Info.plist"
if [[ -n ${APPLE_P12_BASE64:-} ]]; then
  keychain="$folder.keychain-db"
  pass=$(openssl rand -hex 24)
  security create-keychain -p "$pass" "$keychain"
  trap 'security delete-keychain "$keychain"' EXIT
  security unlock-keychain -p "$pass" "$keychain"
  printf '%s' "$APPLE_P12_BASE64" | base64 -D > "$folder.p12"
  security import "$folder.p12" -k "$keychain" -P "$APPLE_P12_PASSWORD" -T /usr/bin/codesign
  security set-key-partition-list -S apple-tool:,apple: -s -k "$pass" "$keychain"
  identity=$(security find-identity -v -p codesigning "$keychain" | awk '/Developer ID Application/ {print $2; exit}')
  test -n "$identity"
  codesign --force --keychain "$keychain" --timestamp --options runtime --sign "$identity" "$app"
else
  codesign --force --sign - "$app"
fi
codesign --verify --strict "$app"
hdiutil create -ov -format UDZO -volname SkillDock -srcfolder "$folder" "$image"
if [[ -n ${APPLE_P12_BASE64:-} ]]; then
  codesign --force --keychain "$keychain" --timestamp --sign "$identity" "$image"
  if [[ -n ${APPLE_ID:-} ]]; then
    xcrun notarytool submit "$image" --apple-id "$APPLE_ID" --password "$APPLE_APP_PASSWORD" --team-id "$APPLE_TEAM_ID" --wait
    xcrun stapler staple "$image"
    xcrun stapler validate "$image"
  fi
fi
hdiutil verify "$image"
