# The public demo

The playground runs as the public AlfaKit Rust demo at **https://demo-rust.alfakit.dev**: anyone
can sign in with the shared account and try every page, and the data starts again from the
sample data at the start of every hour. One release binary under systemd, SQLite, Nginx in front
(Cloudflare in front of Nginx), the React renderer (`@alfakit/react`, the playground's default).

Everything demo-specific is switched on by `DEMO_MODE=true`; without it the playground behaves
as before (its tests and browser tests run that way).

## What the demo mode changes

| | |
| --- | --- |
| Sign-in | One shared account, **`demo@alfakit.dev` / `password`**, shown on the login page of both panels with a button that fills it in (`auth.login.form.before` slot; English and Arabic, `lang/demo.json`). |
| Account pages | No registration, password reset or profile page: a visitor could otherwise change the shared account's email or password and lock everyone out. No reset emails are ever sent. |
| Sample data | `database/seeders/demo.rs`: the demo account, nine authors, 150 posts over the past year (published, in review, draft, archived, a few trashed), about 280 comments, 14 tags, 6 categories, 24 showcase items, three notifications. The same rows on every reset. |
| Reset | `demo:reset` (hourly, see below) empties the upload disks and runs `migrate:fresh --seeder=demo`. Sessions, cache and rate-limit counters are tables in the same database, so everyone is signed out and the counters start again. |
| Maintenance page | While the reset runs (a second or two), every request except `/up` gets a `503` "Back shortly" page that reloads itself (flag file `storage/framework/demo-reset`; a flag older than ten minutes, left by a crashed reset, is ignored). |
| Countdown | Signed-in users see "The demo data resets in N minutes" at the bottom of the sidebar (`sidebar.footer` slot). |
| Rate limits | Per visitor IP (not per user: everyone is the same user): 90 writes a minute and 1,500 an hour on any non-GET request; uploads 20 a minute and 100 an hour. Sign-in: five wrong passwords per email *and IP* lock that IP out for a minute (others can still sign in). Limits keyed by *user* are shared by all visitors: the post page's Archive action (twice a minute) and the password confirmation it asks for. |
| Upload size | Request bodies 2 MB (Laravel Rust's default), multipart forms 5 MB; the showcase's cover and attachments take at most 4 MB per file, editor images 2 MB. |
| Home page | `/` redirects to `/admin`. |
| Outbound traffic | None from the server: `MAIL_MAILER=log`, `QUEUE_CONNECTION=sync`, `BROADCAST_CONNECTION=log`, no AI or webhook features. (The root view links the Bunny Fonts stylesheet, which visitors' browsers load.) |

## Requirements

- Linux (x86-64 or arm64). Measured on macOS: the release server used about 23 MB of memory
  after the walkthrough below; an 8 GB VPS has ample room.
- To build: Rust 1.99+ (`rustup`), Node 22+ and npm, and probably a C compiler
  (`build-essential`) for native dependencies (not checked on Linux).
- Nginx, and Cloudflare (or any TLS) in front of it

> The Linux build, the systemd units and the Nginx config below were written for this set-up but
> not run (testing was on macOS). The application side, the `.env`, the reset and the headers
> Nginx sends were tested; see [Checking it](#checking-it).

## Build

From a checkout of the repository (the playground uses the `alfakit` crate from `../crates`):

```bash
git clone https://github.com/alfasixbh/alfakit-rust.git /srv/alfakit-rust
cd /srv/alfakit-rust
git checkout demo/public                          # until the demo branch is merged into main
cargo build --release -p alfakit-playground       # target/release/alfakit-playground
cd playground
npm ci && npm run build                           # public/build (no Vite dev server, no public/hot)
```

## Install

The binary reads `public/`, `resources/views/`, `storage/` and `.env` from its working
directory, so run it from `playground/`:

```bash
useradd --system --home /srv/alfakit-rust --shell /usr/sbin/nologin alfakit
cd /srv/alfakit-rust/playground
cp ../target/release/alfakit-playground ./alfakit-playground
cp .env.demo.example .env
sed -i "s|^APP_KEY=.*|APP_KEY=$(./alfakit-playground key:generate --show)|" .env
mkdir -p storage/framework
./alfakit-playground demo:reset                   # creates database/demo.sqlite and seeds it
chown -R alfakit:alfakit database storage         # the service user writes both
```

`demo:reset` refuses to run unless `DEMO_MODE=true` (it rebuilds the whole database).

### Environment (`.env.demo.example`)

| Key | Value | Why |
| --- | --- | --- |
| `APP_ENV` / `APP_DEBUG` | `production` / `false` | Error pages without details. Production also answers only the host in `APP_URL` (others get `400`). |
| `APP_URL` | `https://demo-rust.alfakit.dev` | The trusted host, and URLs built outside a request. |
| `APP_KEY` | `key:generate --show` | Session and context-token encryption. |
| `SERVER_HOST` / `SERVER_PORT` | `127.0.0.1` / `8201` | Only Nginx reaches the binary. |
| `DEMO_MODE` | `true` | Everything in the table above. |
| `TRUSTED_PROXIES` | `127.0.0.1,::1` | Trust `X-Forwarded-For` and `X-Forwarded-Proto` from Nginx only, so client IPs (rate limits) and `https://` URLs are right. |
| `DATABASE_URL` | `sqlite://database/demo.sqlite?mode=rwc&journal_mode=wal&synchronous=normal&busy_timeout=5000` | WAL lets pages read while the reset writes; writers wait up to 5 s instead of failing. Outside `storage/app`, which the reset empties. |
| `SESSION_DRIVER` / `CACHE_STORE` | `database` / `database` | Dropped by the reset; the cache holds the rate-limit counters. |
| `SESSION_SECURE_COOKIE` | `true` | HTTPS only. |
| `QUEUE_CONNECTION` / `MAIL_MAILER` / `BROADCAST_CONNECTION` | `sync` / `log` / `log` | No worker, no mail, no outbound calls. |

## systemd

```ini
# /etc/systemd/system/alfakit-rust-demo.service
[Unit]
Description=AlfaKit Rust demo (demo-rust.alfakit.dev)
After=network.target

[Service]
User=alfakit
Group=alfakit
WorkingDirectory=/srv/alfakit-rust/playground
ExecStart=/srv/alfakit-rust/playground/alfakit-playground serve
Restart=always
RestartSec=2
# Laravel Rust finishes in-flight requests on SIGTERM for up to 20 s (SERVER_SHUTDOWN_TIMEOUT).
TimeoutStopSec=30
NoNewPrivileges=true
ProtectSystem=strict
ProtectHome=true
PrivateTmp=true
ReadWritePaths=/srv/alfakit-rust/playground/database /srv/alfakit-rust/playground/storage

[Install]
WantedBy=multi-user.target
```

### The hourly reset

A timer runs the reset at the start of every hour, UTC (the sidebar's countdown counts to the
full hour of the server clock in UTC):

```ini
# /etc/systemd/system/alfakit-rust-demo-reset.service
[Unit]
Description=Reset the AlfaKit Rust demo

[Service]
Type=oneshot
User=alfakit
Group=alfakit
WorkingDirectory=/srv/alfakit-rust/playground
ExecStart=/srv/alfakit-rust/playground/alfakit-playground demo:reset
```

```ini
# /etc/systemd/system/alfakit-rust-demo-reset.timer
[Unit]
Description=Reset the AlfaKit Rust demo every hour

[Timer]
OnCalendar=*-*-* *:00:00 UTC
AccuracySec=1s
Persistent=true

[Install]
WantedBy=timers.target
```

```bash
systemctl daemon-reload
systemctl enable --now alfakit-rust-demo.service alfakit-rust-demo-reset.timer
systemctl list-timers alfakit-rust-demo-reset.timer
```

The application's scheduler has the same task (`src/console/mod.rs`, only with `DEMO_MODE=true`;
`./alfakit-playground schedule:list` shows `demo:reset  0 * * * *`), so instead of the timer you
may use the usual cron entry (`schedule:run` itself was not run in testing). Use one or the
other, not both:

```cron
* * * * * cd /srv/alfakit-rust/playground && ./alfakit-playground schedule:run >> /dev/null 2>&1
```

The server keeps running during a reset: it doesn't need a restart.

## Nginx

The binary listens on `127.0.0.1:8201`. Nginx terminates TLS (a Cloudflare origin certificate,
SSL mode "Full (strict)"), restores the visitor's IP from Cloudflare's header and passes it on as
the only `X-Forwarded-For` entry, so the app (trusting `127.0.0.1` only) sees the real client:

```nginx
# /etc/nginx/sites-available/demo-rust.alfakit.dev
upstream alfakit_rust_demo {
    server 127.0.0.1:8201;
    keepalive 16;
}

server {
    listen 443 ssl;
    listen [::]:443 ssl;
    http2 on;                    # Nginx 1.25.1+; older: `listen 443 ssl http2;` instead
    server_name demo-rust.alfakit.dev;

    ssl_certificate     /etc/ssl/cloudflare/alfakit.dev.pem;
    ssl_certificate_key /etc/ssl/cloudflare/alfakit.dev.key;

    # The visitor's address from Cloudflare. Without this every visitor arrives with a
    # Cloudflare address: they would share one rate-limit budget and one sign-in lock.
    # Keep the ranges current: https://www.cloudflare.com/ips-v4 and /ips-v6.
    set_real_ip_from 173.245.48.0/20;
    set_real_ip_from 103.21.244.0/22;
    set_real_ip_from 103.22.200.0/22;
    set_real_ip_from 103.31.4.0/22;
    set_real_ip_from 141.101.64.0/18;
    set_real_ip_from 108.162.192.0/18;
    set_real_ip_from 190.93.240.0/20;
    set_real_ip_from 188.114.96.0/20;
    set_real_ip_from 197.234.240.0/22;
    set_real_ip_from 198.41.128.0/17;
    set_real_ip_from 162.158.0.0/15;
    set_real_ip_from 104.16.0.0/13;
    set_real_ip_from 104.24.0.0/14;
    set_real_ip_from 172.64.0.0/13;
    set_real_ip_from 131.0.72.0/22;
    set_real_ip_from 2400:cb00::/32;
    set_real_ip_from 2606:4700::/32;
    set_real_ip_from 2803:f800::/32;
    set_real_ip_from 2405:b500::/32;
    set_real_ip_from 2405:8100::/32;
    set_real_ip_from 2a06:98c0::/29;
    set_real_ip_from 2c0f:f248::/32;
    real_ip_header CF-Connecting-IP;

    client_max_body_size 6m;

    location / {
        proxy_pass http://alfakit_rust_demo;
        proxy_http_version 1.1;
        proxy_set_header Connection "";
        proxy_set_header Host $host;
        proxy_set_header X-Forwarded-For $remote_addr;
        proxy_set_header X-Forwarded-Proto https;
        proxy_set_header X-Forwarded-Host $host;
        proxy_read_timeout 60s;
    }
}

server {
    listen 80;
    listen [::]:80;
    server_name demo-rust.alfakit.dev;
    return 301 https://$host$request_uri;
}
```

`proxy_read_timeout` stays below the app's `SERVER_IDLE_TIMEOUT` (75 s). `/up` answers `200`
for uptime checks, also during a reset.

## Updating

```bash
cd /srv/alfakit-rust && git pull
cargo build --release -p alfakit-playground
cd playground && npm ci && npm run build
cp ../target/release/alfakit-playground ./alfakit-playground
systemctl restart alfakit-rust-demo
sudo -u alfakit ./alfakit-playground demo:reset   # new migrations or seed data
```

## Checking it

What was tested before launch (macOS, release build, this exact `.env` on `127.0.0.1:8201`):
`demo:reset` in 0.6 s; signing in with the demo account and opening every page of both panels
through Nginx-like headers (`Host: demo-rust.alfakit.dev`, `X-Forwarded-Proto: https`): all `200`,
`/admin/profile` and `/admin/register` `404`, Secure session cookies; a reset while four clients
kept requesting pages (only `200` and `503`, no `500`) after which an old session lands on the
login page and a new sign-in works; a PNG cover uploaded in the browser is stored under
`storage/app/public/covers`, served at `https://demo-rust.alfakit.dev/storage/covers/…` as
`image/png`, and gone after the next reset (an SVG is refused); six wrong passwords from one IP lock only that IP; the 91st
write in a minute from one IP gets `429`; a 6 MB upload gets `413`; the browser walk
`tests/browser-demo/walkthrough.mjs` (run against a copy with `APP_URL=http://127.0.0.1:8202`
and `SESSION_SECURE_COOKIE=false`, since browsers keep Secure cookies off plain HTTP). The
playground's own `smoke.mjs` and `panel.mjs` still pass without `DEMO_MODE`.

```bash
curl -fsS http://127.0.0.1:8201/up
curl -sI -H 'Host: demo-rust.alfakit.dev' -H 'X-Forwarded-Proto: https' http://127.0.0.1:8201/admin/login
journalctl -u alfakit-rust-demo-reset --since today    # "Demo reset. Sign in with demo@alfakit.dev / password."
```
