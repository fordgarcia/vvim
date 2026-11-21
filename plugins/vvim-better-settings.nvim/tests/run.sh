#!/bin/sh
# Runs both checks in a throwaway config: save.lua changes settings, reload.lua restarts and reads them back.
set -e
plugin=$(dirname "$(dirname "$(realpath "$0")")")
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
for t in save reload broken; do
  out=$(env -u NVIM_APPNAME XDG_CONFIG_HOME="$tmp/c" XDG_DATA_HOME="$tmp/d" XDG_STATE_HOME="$tmp/s" timeout 30 \
    nvim --headless --clean --cmd "set rtp^=$plugin" --cmd "runtime plugin/vvim-better-settings.lua" -c "luafile $plugin/tests/$t.lua" 2>&1)
  echo "$out"
  case "$out" in *PASS*) ;; *) echo "FAIL: $t" >&2; exit 1 ;; esac
done
