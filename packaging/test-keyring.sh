#!/bin/bash
set -euo pipefail
# Build before isolating HOME so rustup and Cargo use the existing toolchain.
binary=$(cargo test --locked --no-run --message-format=json -p tuxshell |
  python3 -c 'import json,sys; print(next(m["executable"] for m in map(json.loads,sys.stdin) if m.get("executable")))')
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
export HOME=$tmp XDG_RUNTIME_DIR=$tmp/run XDG_DATA_HOME=$tmp/share XDG_CONFIG_HOME=$tmp/config XDG_CACHE_HOME=$tmp/cache
mkdir -m 700 "$XDG_RUNTIME_DIR"
unset GNOME_KEYRING_CONTROL
dbus-run-session -- bash -ec '
  printf test | gnome-keyring-daemon --unlock --components=secrets
  TUXSHELL_DISPOSABLE_KEYRING=1 "$1" --ignored --exact vault::linux::secret_service_round_trip
' bash "$binary"
DBUS_SESSION_BUS_ADDRESS="unix:path=$tmp/absent" "$binary" --ignored --exact vault::linux::missing_service
