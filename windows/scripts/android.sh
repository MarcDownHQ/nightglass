#!/bin/sh
# Builds (and installs) the Android phone and TV app. Usage, from windows/:
#   sh scripts/android.sh build [armv7|aarch64]     signed APK -> apk/nightglass-<abi>.apk   (default: armv7, 32-bit boxes)
#   sh scripts/android.sh migration [armv7|aarch64] the same app under the old ID -> apk/nightglass-<abi>-migration.apk
#   sh scripts/android.sh apks [armv7|aarch64]      both APKs from one compilation, as CI does
#   sh scripts/android.sh install [armv7|aarch64]   build, then `adb install -r` on the connected device
#   sh scripts/android.sh dev <x86_64|x86>          debug app on the running emulator, its page served by Vite (hot reload)
#   sh scripts/android.sh bundle                    signed Android TV bundle for Google Play
#   sh scripts/android.sh check                     only report what is missing
# x86_64 and x86 are the emulators' ABIs: a phone image is x86_64, the Android TV image is 32-bit x86.
# Needs: JDK 17, the Android SDK with NDK 27.2.12479018 and platform 36, rustup, node, adb. Looks in the usual places;
# JAVA_HOME, ANDROID_HOME and NDK_HOME override.
set -eu
cd "$(dirname "$0")/.."
cmd=${1:-build}
if [ "$cmd" = dev ] && [ -z "${2:-}" ]; then
  echo "usage: sh scripts/android.sh dev <x86_64|x86|armv7|aarch64> [options]" >&2
  exit 2
fi
configure_android_target() {
  abi=$1
  case "$abi" in
    armv7) triple=armv7-linux-androideabi; android_abi=armeabi-v7a ;;
    aarch64) triple=aarch64-linux-android; android_abi=arm64-v8a ;;
    x86_64) triple=x86_64-linux-android; android_abi=x86_64 ;;
    x86) triple=i686-linux-android; android_abi=x86 ;;
    *) echo "abi: armv7, aarch64, x86_64 or x86"; exit 1 ;;
  esac
  case "$abi" in x86) target=i686 ;; *) target=$abi ;; esac
  # BoringSSL (the browser handshakes of nightglass-core) is built with CMake: through the NDK's toolchain, for this ABI.
  toolchain=$PWD/target/ndk-shims/android-$abi.cmake
  printf 'set(ANDROID_ABI %s)\nset(ANDROID_PLATFORM 24)\ninclude("%s/build/cmake/android.toolchain.cmake")\n' "$android_abi" "$NDK_HOME" > "$toolchain"
  if [ "$cmd" != check ]; then rustup target add "$triple" >/dev/null; fi
  export ANDROID_NDK_HOME="$NDK_HOME" "CMAKE_TOOLCHAIN_FILE_$(echo "$triple" | tr - _)=$toolchain"
}

fail() { echo "missing: $1"; echo "  -> $2"; missing=1; }
missing=0

: "${ANDROID_HOME:=${ANDROID_SDK_ROOT:-$HOME/Library/Android/sdk}}"
[ -d "$ANDROID_HOME" ] || [ ! -d "$HOME/Android/Sdk" ] || ANDROID_HOME=$HOME/Android/Sdk
: "${NDK_HOME:=$ANDROID_HOME/ndk/27.2.12479018}"
if [ -z "${JAVA_HOME:-}" ]; then
  for j in "$HOME"/android-tools/jdk-17*/Contents/Home /Library/Java/JavaVirtualMachines/*17*/Contents/Home /usr/lib/jvm/*17* "$HOME"/.local/share/mise/installs/java/temurin-17; do [ -x "$j/bin/java" ] && JAVA_HOME=$j && break; done
fi
export ANDROID_HOME NDK_HOME JAVA_HOME="${JAVA_HOME:-}"
export PATH="$JAVA_HOME/bin:$HOME/.cargo/bin:$ANDROID_HOME/platform-tools:$PATH"

[ -x "${JAVA_HOME:-/nonexistent}/bin/java" ] || fail "JDK 17" "install Temurin 17 (adoptium.net) and set JAVA_HOME"
[ -d "$NDK_HOME" ] || fail "NDK 27.2.12479018 in $NDK_HOME" "sdkmanager 'ndk;27.2.12479018'"
[ -d "$ANDROID_HOME/platforms/android-36" ] || fail "Android platform 36" "sdkmanager 'platforms;android-36' 'build-tools;36.0.0' 'platform-tools'"
command -v rustup >/dev/null || fail "rustup" "https://rustup.rs"
command -v node >/dev/null || fail "node" "install Node 24"
[ "$missing" = 0 ] || exit 1

# The OpenSSL that reqwest builds with the NDK looks for <triple>-ar and <triple>-ranlib, which the NDK names llvm-ar and llvm-ranlib.
bin=$(ls -d "$NDK_HOME"/toolchains/llvm/prebuilt/*/bin)
shim=$PWD/target/ndk-shims
mkdir -p "$shim"
for t in arm-linux-androideabi armv7a-linux-androideabi aarch64-linux-android x86_64-linux-android i686-linux-android; do
  ln -sf "$bin/llvm-ar" "$shim/$t-ar"
  ln -sf "$bin/llvm-ranlib" "$shim/$t-ranlib"
done
export PATH="$shim:$PATH"
if [ "$cmd" = bundle ]; then
  [ "$#" = 1 ] || { echo "usage: sh scripts/android.sh bundle" >&2; exit 2; }
  : "${NIGHTGLASS_ANDROID_KEYSTORE:?}" "${NIGHTGLASS_ANDROID_KEYSTORE_PASSWORD:?}"
  bundle_password=$NIGHTGLASS_ANDROID_KEYSTORE_PASSWORD
  unset NIGHTGLASS_ANDROID_KEYSTORE_PASSWORD
  configure_android_target aarch64
  configure_android_target armv7
else
  configure_android_target "${2:-armv7}"
fi
echo "ok: JDK $JAVA_HOME, SDK $ANDROID_HOME, NDK $NDK_HOME"
[ "$cmd" = check ] && exit 0

[ -d node_modules ] || npm ci
if [ "$cmd" = bundle ]; then
  node --input-type=module -e '
    import { loadEnv } from "vite";
    if (Object.keys(loadEnv("production", process.cwd(), "NIGHTGLASS_PUBLIC_")).length) {
      console.error("Build the Play bundle without NIGHTGLASS_PUBLIC_* presets.");
      process.exit(1);
    }
  '
  ORG_GRADLE_PROJECT_nightglassPlay=true ORG_GRADLE_PROJECT_nightglassMigration=false \
    npm run tauri android build -- --target aarch64 armv7 --aab --ci
  mkdir -p apk
  NIGHTGLASS_ANDROID_KEYSTORE_PASSWORD=$bundle_password \
    jarsigner -keystore "$NIGHTGLASS_ANDROID_KEYSTORE" -storepass:env NIGHTGLASS_ANDROID_KEYSTORE_PASSWORD \
      -signedjar apk/nightglass.aab src-tauri/gen/android/app/build/outputs/bundle/universalRelease/app-universal-release.aab nightglass
  jarsigner -verify apk/nightglass.aab
  echo "built: apk/nightglass.aab"
  exit 0
fi
if [ "$cmd" = dev ]; then
  shift 2
  exec npm run tauri android dev -- "$@"
fi
# Release build (stripped, ~60 MB instead of ~350 MB). Signed with the release key when NIGHTGLASS_ANDROID_KEYSTORE (a PKCS12
# file, alias nightglass) and NIGHTGLASS_ANDROID_KEYSTORE_PASSWORD are set, otherwise with the debug key: an APK only replaces
# an installed one signed with the same key.
sign_apk() {
  package=$1
  name=$2
  unsigned=$(ls src-tauri/gen/android/app/build/outputs/apk/universal/release/*.apk | head -1)
  aapt=$(ls "$ANDROID_HOME"/build-tools/*/aapt2 | sort | tail -1)
  if [ "$("$aapt" dump packagename "$unsigned")" != "$package" ]; then
    echo "Expected Android package $package" >&2
    exit 1
  fi
  if [ -n "${NIGHTGLASS_ANDROID_KEYSTORE:-}" ]; then
    key=$NIGHTGLASS_ANDROID_KEYSTORE alias=nightglass pass=pass:${NIGHTGLASS_ANDROID_KEYSTORE_PASSWORD:?}
  else
    key=$HOME/.android/debug.keystore alias=androiddebugkey pass=pass:android
    if [ ! -f "$key" ]; then
      mkdir -p "$HOME/.android"
      keytool -genkeypair -keystore "$key" -storepass android -keypass android -alias androiddebugkey -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Android Debug,O=Android,C=US"
    fi
  fi
  apksigner=$(ls "$ANDROID_HOME"/build-tools/*/apksigner | sort | tail -1)
  mkdir -p apk
  "$apksigner" sign --ks "$key" --ks-pass "$pass" --key-pass "$pass" --ks-key-alias "$alias" --out "apk/$name.apk" "$unsigned"
  echo "built: apk/$name.apk"
}

if [ "$cmd" = migration ]; then
  ORG_GRADLE_PROJECT_nightglassMigration=true npm run tauri android build -- --target "$target" --apk
  sign_apk com.marcdownhq.nightglass "nightglass-$abi-migration"
  exit 0
fi
ORG_GRADLE_PROJECT_nightglassMigration=false npm run tauri android build -- --target "$target" --apk
sign_apk dev.marcdown.nightglass "nightglass-$abi"
if [ "$cmd" = apks ]; then
  # The migration app differs only in its manifest and resources: package it again around the library just built.
  case "$abi" in
    armv7) arch=arm rust=rustBuildArmRelease ;;
    aarch64) arch=arm64 rust=rustBuildArm64Release ;;
    x86_64) arch=x86_64 rust=rustBuildX86_64Release ;;
    x86) arch=x86 rust=rustBuildX86Release ;;
  esac
  rm -r src-tauri/gen/android/app/build/outputs/apk
  (cd src-tauri/gen/android && ./gradlew :app:assembleUniversalRelease -PnightglassMigration=true \
    -PabiList="$android_abi" -ParchList="$arch" -PtargetList="$target" -x "$rust")
  sign_apk com.marcdownhq.nightglass "nightglass-$abi-migration"
fi
if [ "$cmd" = install ]; then
  adb devices
  adb install -r "apk/$name.apk"
fi
