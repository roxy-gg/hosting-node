#!/usr/bin/env bash
# Disposable Linux CI runner only. Exercise the packaged entry point and both
# sockets without a live provider account or the runner's desktop settings.
set -euo pipefail
umask 077
socket=/run/roxy/runtime.sock
helper=/run/roxy/git.sock
[[ ! -e $socket && ! -e $helper ]]
scratch=$(mktemp -d)
export HOME="$scratch"
export CREDENTIALS_DIRECTORY="$HOME/credentials" XDG_CONFIG_HOME="$HOME/config" ROXY_TRACK_DISABLE=1
mkdir "$CREDENTIALS_DIRECTORY"
openssl rand -out "$CREDENTIALS_DIRECTORY/vault" 32
dist/linux-unpacked/roxy --hosted --disable-gpu --no-sandbox &
pid=$!
cleanup() {
  if [[ -n $pid ]]; then
    kill -KILL "$pid" 2>/dev/null || true
    wait "$pid" || true
  fi
  rm -rf -- "$scratch"
}
trap cleanup EXIT

for attempt in {1..60}; do
  kill -0 "$pid"
  if [[ -S $socket && -S $helper ]] && [[ $(stat -c %a "$socket") == 660 ]]; then break; fi
  sleep 1
done
[[ $(stat -c %a "$socket") == 660 && $(stat -c %a "$helper") == 600 ]]
call() {
  curl --noproxy '*' --max-time 10 --unix-socket "$socket" -sS -d "$1" http://localhost/v1/call "${@:2}"
}
call '{"op":"list"}' -f | jq -e '.desktopSignIn == true and .gitAccounts == [] and .accounts == []'
echo 'Hosted runtime ready; checking grant validation'
# Desktop-only requests and incomplete grants must not be accepted over the wire.
for body in '{"op":"signInGit","provider":"github","method":{"type":"device"}}' \
            '{"op":"installGit","grant":{"provider":"github","accessToken":""}}' \
            '{"op":"installSubscription","profile":{"name":"Test","seedId":"github-copilot"},"grant":{"type":"codex","access_token":"fixture"}}'; do
  result=$(call "$body" -w '%{http_code}')
  [[ $result == '{}400' ]]
done
stale='{"op":"disconnectGit","provider":"github","revision":"d640f478-a74b-45fb-85ab-fd0bb9166c08"}'
[[ $(call "$stale" -w '%{http_code}') == '{}412' ]]
echo 'Grant validation passed; checking unconfigured Git helper'
node --input-type=module <<'JS'
import assert from 'node:assert/strict'
import { createConnection } from 'node:net'
const socket = createConnection('/run/roxy/git.sock')
socket.setTimeout(5000, () => socket.destroy(Error('Git helper timed out')))
socket.end('get\nprotocol=https\nhost=github.com\n\n')
let bytes = 0
for await (const chunk of socket) bytes += chunk.length
assert.equal(bytes, 0, 'Unconfigured Git must not supply a credential')
JS
echo 'Git helper check passed; checking update reservation'
control() {
  curl --noproxy '*' --max-time 10 --unix-socket "$socket" -sS -X POST -w '%{http_code}' "http://localhost/internal/$1"
}
[[ $(control ready) == ready-v1200 ]]
ticket=$(call '{"op":"beginUpload","project":"update-test"}' -f | jq -er .ticket)
[[ $(control drain) == '{}423' ]]
call "$(jq -nc --arg ticket "$ticket" '{op:"abortUpload",ticket:$ticket}')" -f
[[ $(control drain) == drained-v1200 ]]
[[ $(call '{"op":"list"}' -w '%{http_code}') == '{}503' ]]
[[ $(control drain) == '{}423' ]]
echo 'Update reservation passed; stopping test runtime'
kill -TERM "$pid"
for attempt in {1..50}; do
  kill -0 "$pid" 2>/dev/null || break
  sleep 0.2
done
if kill -0 "$pid" 2>/dev/null; then
  echo '::error::Hosted runtime did not shut down within 10 seconds'
  exit 1
fi
wait "$pid"
pid=''
echo 'Hosted runtime exited cleanly'
