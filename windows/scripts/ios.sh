#!/bin/sh
set -eu
cd "$(dirname "$0")/.."

: "${APPLE_DEVELOPMENT_TEAM:?Set the team that owns dev.marcdown.nightglass}"
export IPHONEOS_DEPLOYMENT_TARGET=15.0
export TAURI_ENV_PLATFORM=ios
project=src-tauri/gen/apple
if [ ! -d "$project/nightglass.xcodeproj" ]; then
  npm run tauri ios init -- --ci --skip-targets-install
fi
rsync -a --delete src-tauri/ios/AppIcon.appiconset/ "$project/Assets.xcassets/AppIcon.appiconset/"
(
  cd "$project"
  if ! grep -q 'sdk: libresolv.tbd' project.yml; then
    sed -i '' '/- sdk: Security.framework/a\
      - sdk: SystemConfiguration.framework\
      - sdk: libresolv.tbd\
      - sdk: AVFoundation.framework
' project.yml
    xcodegen generate
  fi
)
npm run tauri ios build -- --ci --target aarch64 --no-sign --archive-only --export-method app-store-connect
sh scripts/ios-export.sh
