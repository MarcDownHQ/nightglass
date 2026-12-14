#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."

command -v bwrap >/dev/null || { echo "Bubblewrap is required for keyring tests" >&2; exit 1; }
binary=$(cargo test --offline --locked -p nightglass --lib --no-run --message-format=json-render-diagnostics |
  python3 -c '
import json, sys
[binary] = [a["executable"] for a in map(json.loads, sys.stdin)
            if a.get("executable") and a["target"]["name"] == "nightglass_lib"]
print(binary)')

exec bwrap --die-with-parent --unshare-all --new-session --clearenv \
  --ro-bind /usr /usr --symlink usr/bin /bin --ro-bind /lib /lib --ro-bind-try /lib64 /lib64 \
  --dev /dev --proc /proc --tmpfs /tmp --tmpfs /run \
  --ro-bind /etc/passwd /etc/passwd --ro-bind /etc/group /etc/group \
  --ro-bind /etc/machine-id /etc/machine-id --ro-bind-try /etc/ld.so.cache /etc/ld.so.cache \
  --ro-bind "$binary" /tests --chdir /tmp \
  --setenv PATH /usr/bin:/bin --setenv TMPDIR /tmp/nightglass/tmp \
  --setenv HOME /tmp/nightglass/home --setenv XDG_DATA_HOME /tmp/nightglass/data \
  --setenv XDG_CONFIG_HOME /tmp/nightglass/config --setenv XDG_CACHE_HOME /tmp/nightglass/cache \
  --setenv XDG_STATE_HOME /tmp/nightglass/state --setenv XDG_RUNTIME_DIR /tmp/nightglass/run \
  --setenv GNOME_KEYRING_CONTROL /tmp/nightglass/run/keyring \
  --setenv DBUS_SYSTEM_BUS_ADDRESS unix:path=/tmp/nightglass/run/no-system \
  --setenv DBUS_SESSION_BUS_ADDRESS unix:path=/tmp/nightglass/run/bus \
  /usr/bin/bash -seuo pipefail <<'SANDBOX'
umask 077
mkdir -p "$HOME" "$XDG_DATA_HOME" "$XDG_CONFIG_HOME" "$XDG_CACHE_HOME" "$XDG_STATE_HOME" \
  "$XDG_RUNTIME_DIR" "$GNOME_KEYRING_CONTROL" "$TMPDIR"
cd /tmp/nightglass
[[ ! -e /home && ! -e /run/user && ! -e /tmp/.X11-unix && ! -v DISPLAY && ! -v WAYLAND_DISPLAY ]]
/tests --exact sources::tests::round_trip_is_encrypted | tee result
grep -q 'test result: ok. 1 passed' result
[[ ! -e "$XDG_DATA_HOME/keyrings" && ! -e "$HOME/.local/share/keyrings" ]]

# No service activation directories, including prompt helpers.
cat >bus.conf <<'BUS'
<busconfig>
  <type>session</type>
  <listen>unix:path=/tmp/nightglass/run/bus</listen>
  <auth>EXTERNAL</auth>
  <policy context="default"><allow send_destination="*" /><allow receive_sender="*" /><allow own="*" /></policy>
</busconfig>
BUS
exec dbus-run-session --config-file="$PWD/bus.conf" -- bash -seuo pipefail <<'SESSION'
[[ ${DBUS_SESSION_BUS_ADDRESS%%,*} == unix:path="$XDG_RUNTIME_DIR/bus" && -S $XDG_RUNTIME_DIR/bus ]]
head -c 32 /dev/urandom | base64 | tr -d '\n' |
  gnome-keyring-daemon --foreground --unlock --components=secrets \
    --control-directory="$GNOME_KEYRING_CONTROL" >/dev/null &
daemon=$!
trap 'kill "$daemon" 2>/dev/null || true' EXIT
for i in {1..100}; do
  kill -0 "$daemon"
  if [[ -S $GNOME_KEYRING_CONTROL/control ]] &&
    gdbus call --address "$DBUS_SESSION_BUS_ADDRESS" --dest org.freedesktop.DBus \
      --object-path /org/freedesktop/DBus --method org.freedesktop.DBus.NameHasOwner \
      org.freedesktop.secrets | grep -q true; then
    timeout 20 /tests --ignored --exact sources::keychain::isolated_secret_service | tee result
    grep -q 'test result: ok. 1 passed' result
    exit 0
  fi
  sleep .05
done
echo 'Private Secret Service failed to start' >&2
exit 1
SESSION
SANDBOX
