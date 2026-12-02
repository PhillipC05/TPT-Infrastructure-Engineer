# TPT Infrastructure Engineer

An end-to-end infrastructure engineering platform for project management, cost estimation, scheduling, CAD/BIM workflows, and real-time collaboration. Built for civil engineers, project managers, quantity surveyors, and contractors.

[![CI](https://github.com/PhillipC05/tpt-infrastructure-engineer/actions/workflows/ci.yml/badge.svg)](https://github.com/PhillipC05/tpt-infrastructure-engineer/actions/workflows/ci.yml)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/License-MIT%20OR%20Apache--2.0-blue.svg)](LICENSE-MIT)

---

## Features

| Module | Description |
|--------|-------------|
| Project Workspace | CRUD, version control, activity feed, file attachments, commenting |
| Master data | Clients, suppliers, team, materials and project templates, each with its own screen. Searchable dropdowns pick them everywhere else |
| Project templates | 47 built-in starting points for common infrastructure projects (roads, three waters, structures, flood, utilities, buildings), each with a starter schedule and estimate. Save your own |
| Design Generator | Preliminary sizing of a retaining wall (concrete or gabion), strip foundation, box culvert, road cross-section, stormwater pipeline or detention pond into economy, balanced and robust options, with a 2D section and plan, a 3D model, quantities, cost, carbon and compliance checks. Rule-based, not AI, and not a structural design |
| Design Comparison | Side-by-side dimensions, cost, carbon and compliance of the generated options |
| Materials Database | AS/NZS-rated library with regional pricing, supplier info, carbon tracking |
| Cost Estimator | Quantity take-off, overhead/profit, contingency, escalation |
| CPM Scheduler | Gantt chart, critical path, resource levelling, milestone tracking |
| Feasibility Engine | Geotechnical, environmental, hydrological, traffic analysis |
| Risk Analysis | Risk register, Monte Carlo simulation, mitigation planning |
| Report Generator | PDF/Excel/Word export with approval workflow |
| Procurement | BOM, tender packages, purchase orders, supplier comparison |
| Carbon Dashboard | Scope 1/2/3 emissions breakdown and benchmark comparison |
| Compliance Checker | Validate designs against AS/NZS structural and environmental standards |
| AI Assistant | Rule-based Q&A; LLM-powered when an `AI_PROVIDER` and `AI_API_KEY` are set |
| Digital Twin | Sensor definitions, readings, CSV import |
| Real-time Collaboration | WebSocket presence, live cursors, document locking |
| Role-based Access | Owner, Engineer, PM, Surveyor, Draftsman, Contractor, Supplier, Viewer |
| Audit Trail | Full create/update/delete audit log per organisation |
| i18n | English only. The i18n framework is wired, but no screen uses it yet |

---

## Tech Stack

| Layer | Technology |
|-------|-----------|
| Frontend | React 19, TypeScript, Tailwind CSS v4, Vite |
| Drawing | Fabric.js v7 |
| 3D / BIM | Three.js r170 + web-ifc-three |
| Charts | Recharts |
| State | Zustand + TanStack Query |
| Backend | Rust, Actix-web 4, Tokio |
| Database | PostgreSQL 16 (sqlx 0.9 with embedded migrations) |
| Auth | JWT HS256 (jsonwebtoken) + bcrypt |
| Realtime | actix-ws (WebSocket presence, locks, notifications) |
| Containers | Docker + docker-compose (nginx serves the frontend) |
| CI/CD | GitHub Actions |

---

## Which way to run it

| Path | You need | Best for | Status |
|---|---|---|---|
| Single-file exe (Windows) | PostgreSQL 16+ | Trying it out on one machine | Built and run locally |
| Docker Compose | Docker Desktop | A server or a shared trial | Written, not yet verified end to end |
| Development | Rust, Node.js 20+, PostgreSQL | Changing the code | Used daily; see the sections below |

## Try it in 3 minutes

If PostgreSQL is already installed and running:

1. Download or build `TPT-Infrastructure-Engineer.exe` (see Quick Start below).
2. Double-click it. The browser opens at `http://127.0.0.1:8000`.
3. Register an account. The first account creates an organisation and becomes its owner.
4. Open **Templates**, start a project from a template, then open **Designs** and generate a retaining wall or a culvert.

Set `TPT_NO_BROWSER=1` to keep it from opening the browser.

## Quick Start

### Single-file program (Windows)

The backend serves the web UI too, so the program is one file: `TPT-Infrastructure-Engineer.exe`.

- **To build it:** install Node.js 20+ and Rust (`winget install Rustlang.Rustup`), then run
  `powershell -ExecutionPolicy Bypass -File scripts\build-exe.ps1`. The result is `release\TPT-Infrastructure-Engineer.exe`.
- **To run it:** install PostgreSQL 16 or later, then double-click the exe. On first run it writes
  `.env` next to itself (with a generated `SECRET_KEY`), creates its database `tpt_engineer`, and opens
  `http://127.0.0.1:8000` in your browser. If PostgreSQL is not reachable, it says so and waits for Enter.
- The default database login is `postgres` / `postgres` on `localhost`. Edit `.env` if yours differs.

Set `TPT_NO_BROWSER=1` to stop it opening the browser.

For Docker, a LAN or a public VPS with HTTPS, see [docs/DEPLOYMENT_RUNBOOK.md](docs/DEPLOYMENT_RUNBOOK.md). The rest of this section is for development.


### Prerequisites

- Rust (stable, via [rustup](https://rustup.rs))
- Node.js 20+
- PostgreSQL 16

### 1. Clone and configure

```bash
git clone https://github.com/PhillipC05/tpt-infrastructure-engineer.git
cd tpt-infrastructure-engineer
cp .env.example .env
# Edit .env: set SECRET_KEY (openssl rand -hex 32) and DATABASE_URL
```

### 2. Database

Create the role and an empty database that match the `DATABASE_URL` above (the defaults are
`tpt_user`, `tpt_password` and `tpt_db`). Migrations run automatically when the backend starts.

```bash
psql -U postgres -c "CREATE ROLE tpt_user LOGIN PASSWORD 'tpt_password' CREATEDB;"
psql -U postgres -c "CREATE DATABASE tpt_db OWNER tpt_user;"
```

Change the password for anything beyond a laptop, and keep `.env` in step with it.

### 3. Backend

```bash
cd backend-rs
cargo run
```

API: `http://127.0.0.1:8000` (health check: `/health`). The first build takes a few minutes.

Optional demo data (run once, against an empty database): `cargo run -- seed-demo` creates the login `demo@tpt.local` / `Demo1234!` with four sample projects.

### 4. Frontend

```bash
cd frontend
npm install
npm run dev
```

App: `http://localhost:5173`

### 5. Docker (full stack)

```bash
cp .env.example .env   # fill in credentials
docker-compose up --build
```

Frontend on `http://localhost:5173`, API on `http://localhost:8000`.

---

## Project Structure

```
tpt-infrastructure-engineer/
├── backend-rs/
│   ├── src/
│   │   ├── main.rs          Route table, server setup, CORS
│   │   ├── config.rs        Environment configuration
│   │   ├── auth.rs          JWT + bcrypt, AuthUser extractor
│   │   ├── dto.rs           Request bodies, row types, JSON builders
│   │   ├── middleware.rs    Security headers, request logging, trusted hosts
│   │   ├── ws.rs            WebSocket presence, locks, notifications
│   │   ├── upload.rs        Multipart uploads and attachment checks
│   │   ├── audit.rs         Audit trail
│   │   ├── report.rs        Report document generation
│   │   ├── routes/          Handlers per resource
│   │   └── engines/         Compliance, anomaly detection, assistant, AI, materials
│   ├── migrations/          sqlx migrations (0001 = baseline schema)
│   ├── Dockerfile
│   └── deny.toml            Licence policy
├── frontend/src/
│   ├── App.tsx              Routes + layout
│   ├── pages/               Feature pages (Dashboard, Projects, etc.)
│   ├── components/          Shared UI + drawing/3D components
│   ├── store/               Zustand auth store
│   ├── lib/                 API client, i18n, utilities
│   └── providers/           React context providers
├── tests/                   HTTP contract suite (pytest + httpx, live backend)
├── docs/                    Deployment and runbook docs
├── .env.example             Every configuration variable, documented
├── docker-compose.yml
└── CLAUDE.md                Guidance for AI coding assistants
```

---

## Environment Variables

Copy `.env.example` to `.env` in the repository root and configure. The backend reads it at startup.

| Variable | Required | Description |
|----------|----------|-------------|
| `SECRET_KEY` | Required | JWT signing key. The server refuses to start without it (only `TESTING=true` runs without one) |
| `DATABASE_URL` | Yes | PostgreSQL connection string |
| `BIND_ADDRESS` | No | Listen address (default `0.0.0.0:8000`) |
| `TPT_TOKEN_EXPIRE_MINUTES` | No | Access token lifetime in minutes (default 480) |
| `CORS_ORIGINS` | No | Comma-separated allowed browser origins |
| `ALLOWED_HOSTS` | No | Comma-separated trusted Host headers (supports `*.example.com`) |
| `STORAGE_LOCAL_PATH` | No | Attachment storage directory (default `./uploads`) |
| `AI_PROVIDER`, `AI_API_KEY`, `AI_MODEL` | No | Hosted LLM provider (`anthropic`, `grok`, `openrouter`). Without them, features run in rule-based mode |
| `AI_ENABLED`, `AI_API_URL` | No | Local or OpenAI-compatible endpoint (for example Ollama at `http://localhost:11434/v1`) |
| `RUST_LOG` | No | Log filter, for example `info` or `tpt_backend=debug` |

For the frontend, copy `frontend/.env.example` to `frontend/.env`:

| Variable | Required | Description |
|----------|----------|-------------|
| `VITE_API_URL` | No | Backend URL (default: `http://localhost:8000`) |

---

## Running Tests

The backend has unit tests, and the HTTP contract suite runs against a live server with a disposable database:

```bash
cd backend-rs
cargo test                      # unit tests
cargo fmt --check               # formatting
cargo deny check licenses       # licence policy
```

Contract suite (the server must run with `TESTING=true`; `TPT_TEST_DATABASE_URL` is truncated before every test, so use a throwaway database):

```bash
pip install pytest httpx sqlalchemy psycopg2-binary
TPT_TEST_BASE_URL=http://127.0.0.1:8000 \
TPT_TEST_DATABASE_URL=postgresql://postgres:postgres@localhost/tpt_test \
python -m pytest tests/test_auth.py tests/test_projects.py tests/test_resources.py tests/test_master_data.py tests/test_generation.py tests/test_hardening.py tests/test_coverage_gaps.py tests/test_anomaly.py tests/test_ai_assist.py tests/test_websocket.py tests/test_material_import.py
```

Load testing:

```bash
cd tests/load_testing
locust -f locustfile.py
```

---

## API Documentation

The route table lives in `backend-rs/src/main.rs`, and each handler is in `backend-rs/src/routes/`. The response shapes are defined by the `*_json` builders in `backend-rs/src/dto.rs`. The Python backend's interactive `/docs` Swagger UI is not available in the Rust backend. An OpenAPI document is a planned improvement.

---

## Innovative Roadmap

Planned for future releases:

- **PWA / Offline Mode**: service worker so field engineers can annotate without connectivity
- **Live Materials Pricing**: supplier price feed integration for real-time unit rates
- **Drone Survey Import**: LAS/LAZ point cloud to 3D mesh pipeline
- **Digital Twin Sync**: push design changes to IoT sensor networks
- **QR Site Signs**: one-click printable QR-coded project information boards

---

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for development workflow, code standards, and PR process.

## Changelog

See [CHANGELOG.md](CHANGELOG.md) for release history.

## License

Dual-licensed under either of

- [MIT License](LICENSE-MIT)
- [Apache License, Version 2.0](LICENSE-APACHE)

at your option. © 2026 TPT Solutions
