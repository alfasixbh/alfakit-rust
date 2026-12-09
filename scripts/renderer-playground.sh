#!/usr/bin/env bash
# The playground with another renderer: a copy of `playground/` whose panels are drawn by
# @alfakit/vue or @alfakit/svelte, set up by `alfakit:install --renderer=<name>` itself, built,
# migrated and seeded. The server is the playground binary (`cargo build -p alfakit-playground`),
# run from the copy:
#
#   scripts/renderer-playground.sh vue [dir]
#   cd <dir> && ../../target/debug/alfakit-playground serve --port 8092   # path printed at the end
#   node <repo>/playground/tests/browser/smoke.mjs http://127.0.0.1:8092
#
# The copy keeps the playground's own React entry for its non-panel pages (welcome, errors);
# panel pages load the renderer's entry, as in an application set up by the installer.
# `react` makes a copy too, set up the same way, as a control.
set -euo pipefail

RENDERER="${1:?usage: scripts/renderer-playground.sh <react|vue|svelte> [dir]}"
REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DIR="${2:-$REPO/target/playground-$RENDERER}"
BIN="${ALFAKIT_PLAYGROUND_BIN:-$REPO/target/debug/alfakit-playground}"

case "$RENDERER" in react | vue | svelte) ;; *) echo "renderer must be react, vue or svelte" >&2; exit 1 ;; esac
[ -x "$BIN" ] || { echo "no playground binary at $BIN: run cargo build -p alfakit-playground" >&2; exit 1; }

step() { printf '\n\033[1;34m==> %s\033[0m\n' "$*"; }

step "Copy the playground to $DIR"
mkdir -p "$DIR"
rsync -a --delete \
    --exclude node_modules --exclude public/build --exclude public/hot --exclude 'database/*.sqlite*' \
    --exclude 'storage/logs/*' --exclude 'storage/framework/*' --exclude .env \
    "$REPO/playground/" "$DIR/"
cd "$DIR"
cp .env.example .env
[ -n "${APP_URL:-}" ] && echo "APP_URL=$APP_URL" >> .env
"$BIN" key:generate

step "alfakit:install --renderer=$RENDERER"
"$BIN" alfakit:install --renderer="$RENDERER" --no-npm
"$BIN" alfakit:install --no-npm > /dev/null
grep -q "\"@alfakit/$RENDERER\"" package.json || { echo "alfakit:install did not add @alfakit/$RENDERER" >&2; exit 1; }

# The playground's panels use its own root view (`app`): load the renderer's entry there for
# panel pages, as `resources/views/alfakit.html` does.
ENTRY="resources/js/alfakit/app.$([ "$RENDERER" = react ] && echo tsx || echo ts)"
perl -0pi -e "s|        \\{\\{ vite_react_refresh\\(\\) \\}\\}\\n        \\{\\{ vite\\(\"resources/js/app.tsx\"\\) \\}\\}|        {% if page.props.alfakit is defined %}{{ vite(\"$ENTRY\") }}{% else %}{{ vite_react_refresh() }}\\n        {{ vite(\"resources/js/app.tsx\") }}{% endif %}|" resources/views/app.html
grep -q "$ENTRY" resources/views/app.html || { echo "could not point resources/views/app.html at $ENTRY" >&2; exit 1; }

step "npm install and build"
npm install --no-audit --no-fund
npm run build

step "Migrate and seed"
"$BIN" migrate:fresh --seed

step "alfakit:doctor"
"$BIN" alfakit:doctor

step "Ready: cd $DIR && $BIN serve --host 127.0.0.1 --port <port>"
