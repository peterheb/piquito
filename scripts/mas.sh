#!/bin/bash
# The Mac App Store's copy of the app: the same program as piquito.net's,
# signed to run in macOS's App Sandbox (scripts/mas.entitlements), which is
# what makes it the store's copy (src/scoped.rs, sandboxed). It differs in
# what the sandbox does not allow:
#
# - no piquito-cli in the bundle, and no Install Command Line Tool in the
#   menu: every program in a store bundle is sandboxed, and a sandboxed
#   command line could read no file named to it;
# - no ffmpeg for what AVFoundation cannot read (decode.rs, ffmpeg);
# - its data, the models among them, in the app's container,
#   ~/Library/Containers/net.pktito.app.
#
#     scripts/mas.sh try            a sandboxed copy to run on this Mac:
#                                   build/mas/Piquito.app, signed with the
#                                   Developer ID
#     scripts/mas.sh upload BUILD   the same, as build number BUILD, sent
#                                   to App Store Connect (TestFlight)
#
# upload wraps the app in an Xcode archive and has xcodebuild export it,
# as ios/ does: Xcode's account on this Mac signs it with the team's
# distribution certificates and makes the profile, so no certificate or
# key is kept here.
set -euo pipefail
cd "$(dirname "$0")/.."
mode=${1:-}
build=${2:-}
team=3J348J67ZD
case "$mode" in
try) ;;
upload) [ -n "$build" ] || { echo "mas.sh: upload needs a build number" >&2; exit 2; } ;;
*) sed -n '2,/^set -/p' "$0" | sed '$d; s/^# \{0,1\}//'; exit 2 ;;
esac

(cd src-tauri && cargo tauri build --bundles app --no-sign)
out=build/mas
rm -rf "$out"
mkdir -p "$out"
app=$out/Piquito.app
ditto src-tauri/target/release/bundle/macos/Piquito.app "$app"
rm "$app/Contents/MacOS/piquito-cli"
plist=$app/Contents/Info.plist
# the app makes no encryption of its own: TLS is macOS's (the question
# App Store Connect otherwise asks of every build)
/usr/libexec/PlistBuddy -c "Add :ITSAppUsesNonExemptEncryption bool false" "$plist"
if [ "$mode" = upload ]; then
    /usr/libexec/PlistBuddy -c "Set :CFBundleVersion $build" "$plist"
fi
version=$(/usr/libexec/PlistBuddy -c "Print :CFBundleShortVersionString" "$plist")

if [ "$mode" = try ]; then
    codesign --force --options runtime --timestamp=none \
        --entitlements scripts/mas.entitlements \
        --sign "Developer ID Application: SendHawk, LLC ($team)" "$app"
    codesign --verify --strict "$app"
    echo "mas.sh: $app ($version, sandboxed, for this Mac)"
    exit 0
fi

# signed for development first: the export signs it again for the store
# and keeps these entitlements
codesign --force --options runtime --timestamp=none \
    --entitlements scripts/mas.entitlements \
    --sign "Apple Development" "$app"
archive=$out/Piquito.xcarchive
mkdir -p "$archive/Products/Applications"
mv "$app" "$archive/Products/Applications/"
cat >"$archive/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>ApplicationProperties</key>
	<dict>
		<key>ApplicationPath</key>
		<string>Applications/Piquito.app</string>
		<key>Architectures</key>
		<array><string>arm64</string></array>
		<key>CFBundleIdentifier</key>
		<string>net.pktito.app</string>
		<key>CFBundleShortVersionString</key>
		<string>$version</string>
		<key>CFBundleVersion</key>
		<string>$build</string>
		<key>Team</key>
		<string>$team</string>
	</dict>
	<key>ArchiveVersion</key>
	<integer>2</integer>
	<key>CreationDate</key>
	<date>$(date -u +%Y-%m-%dT%H:%M:%SZ)</date>
	<key>Name</key>
	<string>Piquito</string>
	<key>SchemeName</key>
	<string>Piquito</string>
</dict>
</plist>
PLIST
cat >"$out/export.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>method</key>
	<string>app-store-connect</string>
	<key>destination</key>
	<string>upload</string>
	<key>teamID</key>
	<string>$team</string>
	<key>signingStyle</key>
	<string>automatic</string>
	<key>manageAppVersionAndBuildNumber</key>
	<false/>
</dict>
</plist>
PLIST
xcodebuild -exportArchive -archivePath "$archive" -exportPath "$out/export" \
    -exportOptionsPlist "$out/export.plist" -allowProvisioningUpdates
echo "mas.sh: $version ($build) sent to App Store Connect"
