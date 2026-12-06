#!/bin/sh
# Starts the AppImage on a system without mpv, as root in a container: sh scripts/appimage-smoke.sh <AppImage>
# Installs only what a desktop always has (X, Mesa with GLES, fonts, HarfBuzz, FriBidi, ALSA, com_err,
# gpg-error, CA certificates), which AppImages leave to the system.
set -eu
app=$(realpath "$1")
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
if ldconfig -p | grep -q 'libmpv\.so\.2 '; then echo "libmpv is installed here: this proves nothing"; exit 1; fi

work=$(mktemp -d)
cd "$work"
cp "$app" Nightglass.AppImage
chmod +x Nightglass.AppImage
./Nightglass.AppImage --appimage-extract >/dev/null
lib=squashfs-root/usr/lib
missing=$(for elf in squashfs-root/usr/bin/* $lib/libmpv.so.2; do LD_LIBRARY_PATH=$lib ldd "$elf"; done | sed -n 's/^\s*\(\S*\) => not found$/\1/p' | sort -u)
if [ -n "$missing" ]; then echo "libraries missing:"; echo "$missing"; exit 1; fi

Xvfb :99 -screen 0 1280x720x24 >/dev/null 2>&1 &
export DISPLAY=:99 GDK_BACKEND=x11 HOME="$work/home" WEBKIT_DISABLE_SANDBOX_THIS_IS_DANGEROUS=1
mkdir -p "$HOME"
sleep 2
./squashfs-root/AppRun >app.log 2>&1 &
pid=$!
sleep 20
cat app.log
# The app exits when its setup cannot load libmpv.
if ! kill -0 "$pid" 2>/dev/null; then echo "the app exited"; exit 1; fi
kill "$pid"
echo "the AppImage runs on $PRETTY_NAME"
