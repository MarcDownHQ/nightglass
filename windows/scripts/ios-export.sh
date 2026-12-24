#!/bin/sh
set -eu
cd "$(dirname "$0")/.."

: "${APPLE_DEVELOPMENT_TEAM:?Set the team that owns dev.marcdown.nightglass}"
build=src-tauri/gen/apple/build
archive="$build/nightglass_iOS.xcarchive"
app="$archive/Products/Applications/Nightglass.app"
test "$(plutil -extract CFBundleIdentifier raw "$app/Info.plist")" = dev.marcdown.nightglass
options="$build/distribution.plist"
plutil -create xml1 "$options"
plutil -insert destination -string export "$options"
plutil -insert method -string app-store-connect "$options"
plutil -insert signingStyle -string automatic "$options"
plutil -insert teamID -string "$APPLE_DEVELOPMENT_TEAM" "$options"
plutil -insert manageAppVersionAndBuildNumber -bool NO "$options"
xcodebuild -exportArchive -allowProvisioningUpdates -archivePath "$archive" \
  -exportOptionsPlist "$options" -exportPath "$build/distribution"
