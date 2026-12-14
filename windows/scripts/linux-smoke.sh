#!/bin/sh
# Installs a Linux package and starts the app, as root in a container: sh scripts/linux-smoke.sh <.deb|.rpm|.pkg.tar.zst|.AppImage>
# Installs first only what a desktop always has (X, Mesa with GLES, fonts, HarfBuzz, FriBidi, ALSA, com_err,
# gpg-error, CA certificates): the .deb, .rpm and Arch package must bring the rest through their dependencies, libmpv and WebKit
# among them, and the AppImage must carry it.
set -eu
package=$(realpath "$1")
work=$(mktemp -d /tmp/nightglass-smoke.XXXXXXXX)
unset DISPLAY WAYLAND_DISPLAY XAUTHORITY SSH_AUTH_SOCK GNOME_KEYRING_PID DBUS_STARTER_ADDRESS DBUS_STARTER_BUS_TYPE
export HOME="$work/home" XDG_DATA_HOME="$work/data" XDG_CONFIG_HOME="$work/config"
export XDG_CACHE_HOME="$work/cache" XDG_STATE_HOME="$work/state" XDG_RUNTIME_DIR="$work/run"
export GNOME_KEYRING_CONTROL="$work/run/keyring" DBUS_SESSION_BUS_ADDRESS="unix:path=$work/run/bus"
export DBUS_SYSTEM_BUS_ADDRESS="unix:path=$work/run/no-system" TMPDIR="$work/tmp"
mkdir -m 700 "$HOME" "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME" "$XDG_STATE_HOME" \
  "$XDG_RUNTIME_DIR" "$GNOME_KEYRING_CONTROL" "$TMPDIR"

. /etc/os-release
case "$ID" in
  ubuntu | debian)
    apt-get update -qq
    DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends \
      xvfb libgl1 libegl1 libgles2 libgbm1 fontconfig fonts-dejavu-core libharfbuzz0b libfribidi0 libasound2t64 libcom-err2 libgpg-error0 ca-certificates >/dev/null ;;
  fedora) dnf install -y -q xorg-x11-server-Xvfb mesa-libGL mesa-libEGL libglvnd-gles mesa-libgbm fontconfig dejavu-sans-fonts harfbuzz fribidi alsa-lib libcom_err libgpg-error ;;
  arch) pacman -Syu --noconfirm --needed -q xorg-server-xvfb mesa fontconfig ttf-dejavu harfbuzz fribidi alsa-lib libglvnd e2fsprogs libgpg-error >/dev/null ;;
  *) echo "unknown distribution: $ID"; exit 1 ;;
esac
if ldconfig -p | grep -q 'libmpv\.so\.2 '; then echo "libmpv is installed before the package: this proves nothing"; exit 1; fi

cd "$work"
case "$package" in
  *.deb)
    DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends "$package" >/dev/null
    elves="/usr/bin/nightglass /usr/bin/nightglass-widevine"
    run=/usr/bin/nightglass ;;
  *.rpm)
    dnf install -y -q "$package"
    elves="/usr/bin/nightglass /usr/bin/nightglass-widevine"
    run=/usr/bin/nightglass ;;
  *.pkg.tar.zst)
    pacman -U --noconfirm "$package" >/dev/null
    elves="/usr/bin/nightglass /usr/bin/nightglass-widevine"
    run=/usr/bin/nightglass ;;
  *.AppImage)
    cp "$package" Nightglass.AppImage
    chmod +x Nightglass.AppImage
    ./Nightglass.AppImage --appimage-extract >/dev/null
    export LD_LIBRARY_PATH="$work/squashfs-root/usr/lib"
    elves="$(echo squashfs-root/usr/bin/*) $LD_LIBRARY_PATH/libmpv.so.2"
    run=./squashfs-root/AppRun ;;
  *) echo "not a package: $package"; exit 1 ;;
esac
for elf in $elves; do [ -f "$elf" ] || { echo "missing: $elf"; exit 1; }; done
# shellcheck disable=SC2086
missing=$(for elf in $elves; do ldd "$elf"; done | sed -n 's/^\s*\(\S*\) => not found$/\1/p' | sort -u)
if [ -n "$missing" ]; then echo "libraries missing:"; echo "$missing"; exit 1; fi
unset LD_LIBRARY_PATH
case "$package" in *.AppImage) ;; *) ldconfig -p | grep -q 'libmpv\.so\.2 ' || { echo "the package did not bring libmpv"; exit 1; } ;; esac

Xvfb :99 -screen 0 1280x720x24 >/dev/null 2>&1 &
export DISPLAY=:99 GDK_BACKEND=x11 WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1
sleep 2
"$run" >app.log 2>&1 &
pid=$!
sleep 20
cat app.log
# The app exits when its setup cannot load libmpv.
if ! kill -0 "$pid" 2>/dev/null; then echo "the app exited"; exit 1; fi
kill "$pid"
echo "$(basename "$package") runs on $PRETTY_NAME"
