#!/usr/bin/env bash
# Runs a command on a small desktop of its own: a screen, a session bus and an open password store,
# without the files of this person's apps. Needs `xvfb`, `dbus` and `gnome-keyring`.
set -euo pipefail

if [[ -z "${ROLODEX_DESKTOP:-}" ]]; then
  ROLODEX_DESKTOP="$(mktemp -d)"
  export ROLODEX_DESKTOP
  trap 'rm -rf "$ROLODEX_DESKTOP"' EXIT
  mkdir -m 700 "$ROLODEX_DESKTOP/run"
  # Playwright keeps its browsers in the cache of this person.
  export PLAYWRIGHT_BROWSERS_PATH="${PLAYWRIGHT_BROWSERS_PATH:-${XDG_CACHE_HOME:-$HOME/.cache}/ms-playwright}"
  export XDG_RUNTIME_DIR="$ROLODEX_DESKTOP/run" XDG_DATA_HOME="$ROLODEX_DESKTOP/data"
  export XDG_CONFIG_HOME="$ROLODEX_DESKTOP/config" XDG_CACHE_HOME="$ROLODEX_DESKTOP/cache"
  xvfb-run -a -s "-screen 0 1280x900x24" dbus-run-session -- bash "$0" "$@"
  exit
fi
printf 'test' | gnome-keyring-daemon --unlock --components=secrets >/dev/null
"$@"
