#!/usr/bin/env bash
# Runs the playground's browser scripts against a playground, each on a freshly migrated and
# seeded database, and stops the server it starts:
#
#   scripts/browser-tests.sh [app-dir] [port] [script.mjs…]
#
# app-dir is `playground` (React) or a copy made by scripts/renderer-playground.sh (Vue,
# Svelte); the scripts default to every playground/tests/browser/*.mjs. The server is the
# playground binary (ALFAKIT_PLAYGROUND_BIN, default target/debug/alfakit-playground). Needs
# sqlite3, and Playwright as the scripts load it (PLAYWRIGHT_FROM).
#
# The database is the app's (SQLite); DB_CONNECTION and DATABASE_URL pick a server instead,
# e.g. DB_CONNECTION=pgsql DATABASE_URL=postgres://postgres@127.0.0.1:5432/alfakit_browser.
set -uo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIR="$(cd "${1:-$REPO/playground}" && pwd)"
PORT="${2:-8091}"
shift $(($# > 2 ? 2 : $#))
BIN="${ALFAKIT_PLAYGROUND_BIN:-$REPO/target/debug/alfakit-playground}"
URL="http://127.0.0.1:$PORT"
# panel.mjs runs the queue worker to send the password reset mail.
export QUEUE_WORKER="${QUEUE_WORKER:-$BIN}"
SCRIPTS=()
for script in "$@"; do SCRIPTS+=("$(cd "$(dirname "$script")" && pwd)/$(basename "$script")"); done
[ ${#SCRIPTS[@]} -eq 0 ] && SCRIPTS=("$REPO"/playground/tests/browser/*.mjs)
LOG="${SERVE_LOG:-$DIR/storage/logs/serve-$PORT.log}"
SERVER_PID=""

cleanup() { [ -n "$SERVER_PID" ] && kill "$SERVER_PID" 2>/dev/null && wait "$SERVER_PID" 2>/dev/null; true; }
trap cleanup EXIT

cd "$DIR"
mkdir -p "$(dirname "$LOG")"
if [ "${DB_CONNECTION:-sqlite}" != sqlite ]; then
    # A database server (a CI service container) may still be starting.
    for _ in $(seq 1 60); do "$BIN" migrate:status > /dev/null 2>&1 && break; sleep 2; done
fi
"$BIN" migrate:fresh --seed > /dev/null 2>&1 || exit 1
APP_URL="$URL" "$BIN" serve --host 127.0.0.1 --port "$PORT" > "$LOG" 2>&1 &
SERVER_PID=$!
for _ in $(seq 1 60); do curl -fsS -o /dev/null "$URL/up" 2>/dev/null && break; sleep 1; done
curl -fsS -o /dev/null "$URL/up" || { tail -50 "$LOG"; echo "the server did not start on $URL" >&2; exit 1; }
# Another server already on the port answers /up too: make sure it is ours.
sleep 2
kill -0 "$SERVER_PID" 2>/dev/null || { tail -5 "$LOG"; echo "the server exited (is $PORT in use?)" >&2; exit 1; }

status=0
summary=()
for script in "${SCRIPTS[@]}"; do
    "$BIN" migrate:fresh --seed > /dev/null 2>&1
    # Signing in repeatedly trips the login throttle: start each script with an empty cache.
    if [ "${DB_CONNECTION:-sqlite}" = sqlite ]; then
        sqlite3 database/database.sqlite "delete from cache; delete from cache_locks"
    else
        "$BIN" cache:clear > /dev/null 2>&1
    fi
    [ -n "${GITHUB_ACTIONS:-}" ] && echo "::group::$(basename "$script")"
    output="$(node "$script" "$URL" 2>&1)"
    code=$?
    echo "$output"
    [ -n "${GITHUB_ACTIONS:-}" ] && echo "::endgroup::"
    passed=$(grep -c '^PASS' <<< "$output")
    failed=$(grep -c '^FAIL' <<< "$output")
    summary+=("$(basename "$script"): $passed passed, $failed failed$([ $code -ne 0 ] && echo " (exit $code)")")
    [ $code -ne 0 ] && status=1
done

echo; printf '%s\n' "${summary[@]}"
exit $status
