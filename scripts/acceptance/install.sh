#!/usr/bin/env bash
# Install acceptance test: a fresh Laravel Rust app, AlfaKit installed the documented way, the
# generators run against a real table, then the panel walked in Chrome.
#
#   scripts/acceptance/install.sh [work-dir] [port] [react|vue|svelte]
#
# The renderer defaults to react, which the installer reads from the starter's package.json;
# vue and svelte are installed with `alfakit:install --renderer=<name>` (the Laravel Rust
# starter is React only), and the second run, without the option, must keep them.
#
# Needs the Laravel CLI (`laravel new --rust`), Rust, Node and npm (network for npm and crates),
# and Playwright from the AlfaKit monorepo (see browser.mjs). Exits non-zero on the first failure.
#
# The app is SQLite, like the playground. To run it on a server, give an empty database and a
# command that runs SQL from stdin on it:
#
#   ACCEPTANCE_DATABASE_URL=mariadb://root@127.0.0.1:3306/alfakit_acceptance \
#   ACCEPTANCE_SQL="mariadb -h 127.0.0.1 -u root alfakit_acceptance" scripts/acceptance/install.sh
#
# (`postgres://…` with `psql …`, `mysql://…` with `mysql …` work the same way.)
set -euo pipefail

REPO="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
WORK="${1:-$(mktemp -d "${TMPDIR:-/tmp}/alfakit-acceptance.XXXXXX")}"
PORT="${2:-8207}"
RENDERER="${3:-react}"
case "$RENDERER" in react | vue | svelte) ;; *) echo "renderer must be react, vue or svelte" >&2; exit 1 ;; esac
ENTRY="resources/js/alfakit/app.$([ "$RENDERER" = react ] && echo tsx || echo ts)"
APP="$WORK/app"
SERVER_PID=""

step() { printf '\n\033[1;34m==> %s\033[0m\n' "$*"; }
fail() { printf '\033[1;31mFAIL: %s\033[0m\n' "$*"; exit 1; }
cleanup() { [ -n "$SERVER_PID" ] && kill "$SERVER_PID" 2>/dev/null || true; }
trap cleanup EXIT

mkdir -p "$WORK"
rm -rf "$APP"

step "Create a fresh Laravel Rust app in $APP"
(cd "$WORK" && laravel new app --rust </dev/null)
cd "$APP"

DATABASE_URL="${ACCEPTANCE_DATABASE_URL:-sqlite://database/database.sqlite?mode=rwc}"
case "$DATABASE_URL" in
    postgres*) FEATURE=database-postgres CONNECTION=pgsql ;;
    mysql*|mariadb*) FEATURE=database-mysql CONNECTION=mysql ;;
    *) FEATURE=database-sqlite CONNECTION=sqlite ;;
esac
SQL="${ACCEPTANCE_SQL:-sqlite3 database/database.sqlite}"

step "Use $CONNECTION ($DATABASE_URL)"
sed -i.bak "s/\"database-postgres\"/\"$FEATURE\"/" Cargo.toml && rm Cargo.toml.bak
sed -i.bak "s|^DB_CONNECTION=.*|DB_CONNECTION=$CONNECTION|; s|^DATABASE_URL=.*|DATABASE_URL=$DATABASE_URL|" .env && rm .env.bak

step "Add the crate and its service provider (the two manual steps)"
cargo add alfakit --path "$REPO/crates/alfakit"
perl -0pi -e 's/(    Application::configure\(\)\n)/$1        .with_providers(|providers| {\n            providers.add(alfakit::AlfakitServiceProvider);\n        })\n/' src/app.rs
grep -q 'alfakit::AlfakitServiceProvider' src/app.rs || fail "could not register the provider in src/app.rs"
git init -q 2>/dev/null || true
git add -A && git -c user.name=acceptance -c user.email=acceptance@example.com commit -qm "Fresh app with alfakit"

step "alfakit:install ($RENDERER)"
if [ "$RENDERER" = react ]; then laravel alfakit:install; else laravel alfakit:install --renderer="$RENDERER"; fi
for file in "$ENTRY" resources/css/alfakit.css resources/views/alfakit.html \
    src/admin/mod.rs "node_modules/@alfakit/$RENDERER/package.json"; do
    [ -e "$file" ] || fail "alfakit:install did not create $file"
done
grep -q "from '@alfakit/$RENDERER'" "$ENTRY" || fail "$ENTRY does not use @alfakit/$RENDERER"
grep -q "@alfakit/$RENDERER/styles.css" resources/css/alfakit.css || fail "the stylesheet does not import @alfakit/$RENDERER"
grep -q "vite(\"$ENTRY\")" resources/views/alfakit.html || fail "the root view does not load $ENTRY"
grep -q "'$ENTRY'" vite.config.ts || fail "vite.config.ts does not build $ENTRY"
if [ "$RENDERER" != react ]; then
    plugin="$([ "$RENDERER" = vue ] && echo @vitejs/plugin-vue || echo @sveltejs/vite-plugin-svelte)"
    grep -q "$plugin" vite.config.ts || fail "vite.config.ts does not load $plugin"
    grep -q vite_react_refresh resources/views/alfakit.html && fail "the $RENDERER root view loads React's refresh preamble"
    # One @inertiajs/core for the starter's React adapter, the new one and AlfaKit.
    [ ! -e "node_modules/@inertiajs/$([ "$RENDERER" = vue ] && echo vue3 || echo svelte)/node_modules/@inertiajs/core" ] || fail "the $RENDERER Inertia adapter has its own @inertiajs/core"
fi
[ "$RENDERER" != svelte ] || [ -e svelte.config.js ] || fail "alfakit:install did not write svelte.config.js"
grep -q '.login()' src/admin/mod.rs || fail "the panel should use AlfaKit's own sign-in page"
[ ! -e src/admin/auth.rs ] && [ ! -e resources/js/pages/Alfakit/Login.tsx ] || fail "alfakit:install wrote a sign-in page of the application's own"
git add -A && git -c user.name=acceptance -c user.email=acceptance@example.com commit -qm "alfakit:install"

step "alfakit:install again changes nothing"
laravel alfakit:install
[ -z "$(git status --porcelain)" ] || { git status --short; fail "a second alfakit:install changed files"; }

step "Migrate and seed (test@example.com / password)"
cp "$REPO/scripts/acceptance/fixtures/"*.rs database/migrations/
laravel migrate
laravel db:seed

step "alfakit:doctor passes with warnings (no resource yet, not built)"
laravel alfakit:doctor || fail "doctor failed after install"
if laravel alfakit:doctor --strict; then fail "doctor --strict should warn: no resource, frontend not built"; fi

step "make:alfakit-resource Article --generate --view"
laravel make:alfakit-resource Article --generate --view
grep -q 'mod article;' src/admin/mod.rs || fail "resource not declared in the panel"
grep -q '.resource(article::ArticleResource)' src/admin/mod.rs || fail "resource not registered on the panel"
grep -q 'Select::make("user_id").relationship("user").searchable().preload()' src/admin/article.rs || fail "foreign key did not become a relationship select"
grep -q 'RichEditor::make("body")' src/admin/article.rs || fail "body did not become a rich editor"
grep -q 'Textarea::make("summary")' src/admin/article.rs || fail "summary did not become a textarea"
grep -q 'TextInput::make("views").integer()' src/admin/article.rs || fail "integer column not an integer input"
grep -q 'TextInput::make("price").numeric()' src/admin/article.rs || fail "decimal column not a numeric input"
grep -q 'DatePicker::make("published_on")' src/admin/article.rs || fail "date column not a date picker"
grep -q 'DateTimePicker::make("published_at")' src/admin/article.rs || fail "timestamp column not a date-time picker"
grep -q 'TimePicker::make("reminder")' src/admin/article.rs || fail "time column not a time picker"
grep -q 'FileUpload::make("cover_image").image()' src/admin/article.rs || fail "image column not an image upload"
grep -q 'ColorPicker::make("accent_color")' src/admin/article.rs || fail "colour column not a colour picker"
grep -q 'use alfakit::forms::{' src/admin/article.rs || fail "the fields outside the prelude are not imported"
grep -q '.cast("published_on", Cast::Date)' src/admin/article.rs || fail "date column not cast"
if [ "$CONNECTION" != sqlite ]; then
    # SQLite reports JSON columns as text; the servers say json (MariaDB through its check).
    grep -q 'KeyValue::make("meta")' src/admin/article.rs || fail "json column not a key-value field"
    grep -q '.cast("meta", Cast::Json)' src/admin/article.rs || fail "json column not cast"
fi
grep -q '.soft_deletes()' src/admin/article.rs || fail "deleted_at did not turn on soft deletes"
grep -q '.cast("is_featured", Cast::Boolean)' src/admin/article.rs || fail "boolean column not cast"
grep -q 'IconColumn::make("is_featured").boolean()' src/admin/article.rs || fail "boolean column not an icon column"
grep -q 'TextColumn::make("user.name").searchable().sortable()' src/admin/article.rs || fail "relationship column not sortable"
grep -q 'SelectFilter::make("user").relationship("user")' src/admin/article.rs || fail "no relationship filter"
grep -q 'TernaryFilter::make("is_featured")' src/admin/article.rs || fail "no boolean filter"
grep -q 'TrashedFilter::make()' src/admin/article.rs || fail "no trashed filter"
grep -q 'RestoreBulkAction::make()' src/admin/article.rs || fail "no restore bulk action"
grep -q 'IconEntry::make("is_featured").boolean()' src/admin/article.rs || fail "--view did not add an infolist"
git add -A && git -c user.name=acceptance -c user.email=acceptance@example.com commit -qm "Article resource"
laravel make:alfakit-resource Article --generate --view
[ -z "$(git status --porcelain)" ] || { git status --short; fail "generating the resource again changed files without --force"; }
if laravel make:alfakit-resource Missing --generate; then fail "a resource for a missing table should fail"; fi

step "alfakit:install again, with and without --force, keeps the registered resource"
laravel alfakit:install
laravel alfakit:install --force
grep -q '.resource(article::ArticleResource)' src/admin/mod.rs || fail "alfakit:install dropped the panel's resources"
[ -z "$(git status --porcelain)" ] || { git status --short; git diff; fail "alfakit:install changed files after the resource was added"; }

step "The other generators and a second panel still compile"
laravel make:alfakit-page Reports
laravel make:alfakit-widget StatsOverview
laravel make:alfakit-relation-manager Article comments
laravel make:alfakit-panel team
[ -e src/admin/reports.rs ] && [ -e src/admin/stats_overview.rs ] && [ -e src/admin/article_comments.rs ] || fail "a stub was not written"
grep -q '.page(reports::ReportsPage)' src/admin/mod.rs || fail "the custom page was not registered on the panel"
grep -q '.login()' src/team/mod.rs || fail "the second panel should have its own sign-in page"
grep -q 'impl HasPanelUser for' src/team/mod.rs && fail "the second panel should not implement HasPanelUser again"
# The first resource of a panel without `mod` lines yet; a nested resource needs its parent on
# the same panel (`Panel::validate` refuses the routes otherwise).
laravel make:alfakit-resource Article --panel=team --generate
grep -q '.resource(article::ArticleResource)' src/team/mod.rs || fail "the parent resource was not registered on the team panel"
# A resource without --generate, nested, with a view page.
laravel make:alfakit-resource Post --panel=team --table=articles --soft-deletes --view --nested=Article
grep -q '.resource(post::PostResource)' src/team/mod.rs || fail "the plain resource was not registered on the team panel"
grep -q 'TableSource::new("articles").soft_deletes()' src/team/post.rs || fail "--table / --soft-deletes not applied"
grep -q 'ParentResource::new("articles", "articles")' src/team/post.rs || fail "--nested did not set the parent"
grep -q 'fn infolist' src/team/post.rs || fail "--view did not add an infolist"
cargo build

step "Frontend: type check and build"
npm run types:check
npm run build

step "alfakit:doctor passes"
laravel alfakit:doctor || fail "doctor failed on a complete setup"
laravel alfakit:doctor --strict || fail "doctor --strict failed on a complete setup"
mv resources/css/alfakit.css resources/css/alfakit.css.off
if laravel alfakit:doctor; then fail "doctor should fail without resources/css/alfakit.css"; fi
mv resources/css/alfakit.css.off resources/css/alfakit.css

step "An article that belongs to the seeded user (relationship column)"
echo "insert into articles (title, slug, status, is_featured, views, user_id, created_at, updated_at) values ('Seeded article', 'seeded-article', 'draft', false, 0, (select id from users where email = 'test@example.com'), '2026-12-08 10:00:00', '2026-12-08 10:00:00')" | $SQL

step "Serve on port $PORT and walk the panel in Chrome"
BIN="$(pwd)/target/debug/app"
[ -x "$BIN" ] || fail "no binary at $BIN"
"$BIN" serve --host 127.0.0.1 --port "$PORT" >"$WORK/serve.log" 2>&1 &
SERVER_PID=$!
for _ in $(seq 1 60); do
    curl -fsS "http://127.0.0.1:$PORT/up" >/dev/null 2>&1 && break
    sleep 0.5
done
curl -fsS "http://127.0.0.1:$PORT/up" >/dev/null || { cat "$WORK/serve.log"; fail "the server did not start"; }
node "$REPO/scripts/acceptance/browser.mjs" "http://127.0.0.1:$PORT"

step "All passed ($APP)"
