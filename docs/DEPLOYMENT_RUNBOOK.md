# TPT Infrastructure Engineer: Deployment Runbook

This covers running the platform (Rust backend, React frontend, PostgreSQL 16). Every setting is in [`.env.example`](../.env.example).

## Choosing a method

| Method | Best for | Needs | HTTPS |
|---|---|---|---|
| [Windows single exe](#1-windows-single-exe) | One PC, no Docker | PostgreSQL 16+ installed | No (localhost) |
| [Docker Compose](#2-docker-compose-desktop-or-lan) | A desktop or trusted LAN | Docker | No |
| [VPS](#3-vps-production) | Public or team use over the internet | A server, a domain name, Docker | Yes (Caddy, automatic) |
| Development | Changing the code | Rust, Node 20+, PostgreSQL 16 | No |

The development setup is in the [README](../README.md#quick-start).

Two properties shape every production setup:

- **Run one backend instance.** Presence, cursors and document locks live in the process (`src/ws.rs`), so a second instance would not see the first one's users. Scale up the machine, not the instance count.
- **Migrations run at startup.** There is no separate migration step. Back up before upgrading.

---

## 1. Windows single exe

The backend embeds the built web UI, so the program is one file.

Build (on a machine with Node.js 20+ and Rust):

```powershell
powershell -ExecutionPolicy Bypass -File scripts\build-exe.ps1
```

The result is `release\TPT-Infrastructure-Engineer.exe`.

Run (on the target PC): install PostgreSQL 16 or later, then double-click the exe. On first run it:

1. writes `.env` next to itself, with a generated `SECRET_KEY` and `DATABASE_URL=postgresql://postgres:postgres@localhost/tpt_engineer`
2. creates the `tpt_engineer` database
3. opens `http://127.0.0.1:8000`

If your PostgreSQL login is not `postgres` / `postgres`, edit `DATABASE_URL` in that `.env`. Set `TPT_NO_BROWSER=1` to stop the browser opening. If PostgreSQL is unreachable, the program says so and waits for Enter.

---

## 2. Docker Compose (desktop or LAN)

For a machine you trust. The defaults are not safe on the public internet: Postgres is published on port 5432 with the password `tpt_password`, and the host allow-list is `localhost`.

```bash
cp .env.example .env            # set SECRET_KEY: openssl rand -hex 32
cd frontend && npm install && npm run build && cd ..
docker compose up -d --build
```

| URL | What |
|---|---|
| http://localhost:5173 | The application (nginx serves the UI and proxies `/api`, `/auth` and the WebSocket) |
| http://localhost:8000/health | Backend health check |

Reaching it from another PC on the LAN needs its hostname or IP added to `ALLOWED_HOSTS` and `CORS_ORIGINS` in `docker-compose.yml`. The backend returns an error for any other `Host` header. For anything beyond a trusted LAN, use the VPS method.

After a code change, rebuild `frontend/dist` and run `docker compose up -d --build`.

---

## 3. VPS (production)

Docker Compose behind Caddy. Caddy gets and renews a Let's Encrypt certificate by itself and is the only thing reachable from the internet. A server with 1 vCPU and 2 GB RAM is enough for a small team.

> **Not yet tested on a live server.** `docker-compose.prod.yml` and `deploy/Caddyfile` are written to the same pattern as the tested base stack, but the certificate issuance and the systemd unit below have not been run end to end. Report anything that differs.

### Prerequisites

- A Linux VPS (Debian or Ubuntu LTS) with Docker Engine and the Compose plugin, **Compose v2.24 or newer** (`docker compose version`). The override file uses `!reset`.
- A domain name with an **A record pointing at the server's IP**, in place before the first start. Caddy cannot get a certificate otherwise.
- Ports 80 and 443 open (needed for certificate issuance and renewal). With UFW: `ufw allow OpenSSH && ufw allow 80,443/tcp && ufw enable`. Do not open 5432 or 8000: the production file does not publish them.

### Install

```bash
git clone https://github.com/PhillipC05/tpt-infrastructure-engineer.git
cd tpt-infrastructure-engineer
cp .env.example .env
```

Edit `.env` and set:

```
DOMAIN=tpt.example.com
SECRET_KEY=<openssl rand -hex 32>
POSTGRES_PASSWORD=<openssl rand -hex 24>
```

Compose refuses to start if any of these is empty. Leave `POSTGRES_USER` and `POSTGRES_DB` unset: the Postgres healthcheck in the base file is written for the default `tpt_user` / `tpt_db`.

Build the web UI, then start. Either build it on the server (needs Node.js 20+):

```bash
cd frontend && npm ci && npm run build && cd ..
```

or build on your own machine and copy it over: `rsync -a --delete frontend/dist/ user@server:/path/to/tpt-infrastructure-engineer/frontend/dist/`.

```bash
docker compose -f docker-compose.yml -f docker-compose.prod.yml up -d --build
```

The first backend build takes several minutes (it compiles Rust inside Docker).

To avoid typing the file list each time: `export COMPOSE_FILE=docker-compose.yml:docker-compose.prod.yml`.

### Check it

```bash
curl -fsS https://tpt.example.com/health
docker compose ps                      # all services Up, app and postgres healthy
docker compose logs -f app caddy
```

Register the first user in the browser. The user who creates the organisation becomes its OWNER. Optional demo data: `docker compose exec app tpt-backend seed-demo` (once, on an empty database).

### Things to know

- **Client addresses behind the proxy.** The production file puts Caddy and nginx on the fixed subnet `172.28.0.0/24` and sets `TRUSTED_PROXIES=172.28.0.0/24`. The backend then reads the visitor's address from `X-Forwarded-For` (`src/client_ip.rs`), which is used for the login and register rate limits and for audit-log IP addresses. Only requests arriving from that subnet are trusted to set the header, so a visitor cannot spoof their address. If you change the subnet, change `TRUSTED_PROXIES` to match, or every visitor will appear as the proxy again.
- **Do not set `TRUSTED_PROXIES` on a server with no proxy in front.** Without a proxy the header can be forged, so trusting it lets anyone bypass the login rate limit.
- **AI features** work in rule-based mode with no setup. To use an LLM, set `AI_PROVIDER` and `AI_API_KEY` (or `AI_ENABLED`, `AI_API_URL`, `AI_MODEL` for a local endpoint) in `.env` and run `docker compose up -d`.
- **Do not set `TESTING=true`.** It disables rate limiting.

### Without Docker (alternative)

The release binary embeds the UI, so a server needs only the binary, a `.env`, PostgreSQL and a TLS proxy. Untested sketch:

1. Build with `cd frontend && npm ci && npm run build && cd ../backend-rs && cargo build --release`. Copy `target/release/tpt-backend` to `/opt/tpt/`.
2. Install PostgreSQL 16, create a role and an empty database.
3. Write `/opt/tpt/.env` with `DATABASE_URL`, `SECRET_KEY`, `BIND_ADDRESS=127.0.0.1:8000`, `ALLOWED_HOSTS=tpt.example.com`, `CORS_ORIGINS=https://tpt.example.com`, `STORAGE_LOCAL_PATH=/var/lib/tpt/uploads`.
4. Run it as a service, for example `/etc/systemd/system/tpt.service`:

   ```ini
   [Unit]
   Description=TPT Infrastructure Engineer
   After=network.target postgresql.service

   [Service]
   User=tpt
   WorkingDirectory=/opt/tpt
   ExecStart=/opt/tpt/tpt-backend
   Restart=on-failure

   [Install]
   WantedBy=multi-user.target
   ```

5. Install Caddy with a Caddyfile of `tpt.example.com { reverse_proxy 127.0.0.1:8000 }`. It handles WebSocket upgrades without extra configuration.

---

## Configuration reference

Set in `.env` (read by the backend and by Docker Compose). Defaults are in [`.env.example`](../.env.example).

| Variable | Purpose |
|---|---|
| `SECRET_KEY` | JWT signing key. Required: the server refuses to start without it. Generate with `openssl rand -hex 32`. Changing it signs everyone out |
| `DATABASE_URL` | PostgreSQL connection string |
| `BIND_ADDRESS` | Listen address. `127.0.0.1:8000` outside Docker, `0.0.0.0:8000` in the container |
| `ALLOWED_HOSTS` | Allowed `Host` headers (comma-separated, `*.example.com` supported). Anything else is rejected |
| `CORS_ORIGINS` | Allowed browser origins |
| `TRUSTED_PROXIES` | Comma-separated IPs or CIDR ranges of reverse proxies whose `X-Forwarded-For` is believed. Empty (the default) means the connection address is used. Set only behind a proxy |
| `TPT_TOKEN_EXPIRE_MINUTES` | Login lifetime, default 480 |
| `STORAGE_LOCAL_PATH` | Where uploaded attachments are stored. `/app/uploads` in Docker (the `app_uploads` volume) |
| `RUST_LOG` | Log level filter, default `info` |
| `AI_PROVIDER`, `AI_API_KEY`, `AI_MODEL`, `AI_ENABLED`, `AI_API_URL` | Optional LLM assistant |
| `DOMAIN`, `POSTGRES_PASSWORD` | Used by `docker-compose.prod.yml` only |
| `TESTING` | Test runs only. Disables rate limiting |

There is no object-storage (S3) option: uploads go to the local directory.

---

## Operations

### Health and logs

- `GET /health` is the only health endpoint. The Docker healthchecks already use it.
- Logs are JSON, one line per request, written to stdout: `docker compose logs app`. Error responses are logged too. Docker keeps these with its own log rotation settings; configure `max-size` for the `json-file` driver if the disk is small.
- There is no metrics endpoint.

### Backups

Two things hold state: the PostgreSQL database and the uploads volume. Back up both, and copy the files off the server.

```bash
# Database (run from the repository directory)
docker compose exec -T postgres pg_dump -U tpt_user tpt_db | gzip > /backups/tpt-$(date +%F).sql.gz

# Uploaded attachments
docker run --rm -v tpt-infrastructure-engineer_app_uploads:/data -v /backups:/out alpine \
  tar czf /out/tpt-uploads-$(date +%F).tar.gz -C /data .
```

Check the volume name with `docker volume ls`; Compose prefixes it with the project directory name. Run these from cron daily, keep several days, and test a restore from time to time. Also keep a copy of `.env`: without the same `SECRET_KEY` everyone is signed out.

### Restore

```bash
docker compose stop app
gunzip -c /backups/tpt-YYYY-MM-DD.sql.gz | docker compose exec -T postgres psql -U tpt_user -d tpt_db
docker compose start app
```

Restore into an empty database (drop and recreate `tpt_db` first). Then extract the uploads archive into the volume the same way as it was made.

### Upgrade

```bash
# 1. backup (above)
git pull
cd frontend && npm ci && npm run build && cd ..
docker compose -f docker-compose.yml -f docker-compose.prod.yml up -d --build
curl -fsS https://tpt.example.com/health
docker compose logs --tail=100 app      # look for migration or startup errors
```

Migrations are applied by the new backend when it starts. To see what has run: `docker compose exec postgres psql -U tpt_user -d tpt_db -c "SELECT version, description, success FROM _sqlx_migrations;"`. The restart takes the site offline for a few seconds; there is no zero-downtime update because of the single-instance rule above.

To roll back: restore the pre-upgrade backup and `git checkout` the previous version. Migrations are not reversible.

### Before each release

1. `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, `cargo deny check licenses` and the contract suite pass (CI runs all of them).
2. Back up.
3. Deploy, check `/health`, read the logs for a few minutes.
