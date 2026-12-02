# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

## Commands

### Backend (Rust, `backend-rs/`)
```bash
cd backend-rs
cargo build                          # debug build → target/debug/tpt-backend
cargo run                            # dev server (reads ../.env via dotenvy; BIND_ADDRESS, default 0.0.0.0:8000)
cargo test                           # unit tests (in-module #[cfg(test)])
cargo fmt --check                    # formatting gate (CI)
cargo clippy --all-targets -- -D warnings   # lints, blocking in CI
cargo run -- seed-demo               # one-off: demo organisation, projects and data (idempotent)
cargo deny check licenses            # licence policy (deny.toml), CI gate
```

### Contract suite (HTTP tests against a running backend)
The suite in `tests/` is black-box: it talks HTTP to a live backend and needs a disposable Postgres.
```bash
# 1. Empty, disposable database. Every table is truncated before each test.
# 2. Start the server with relaxed rate limits:
TESTING=true DATABASE_URL=postgresql://tpt_user:tpt_password@localhost:5432/tpt_db BIND_ADDRESS=127.0.0.1:8000 \
  ./backend-rs/target/debug/tpt-backend
# 3. Run the suite:
TPT_TEST_BASE_URL=http://127.0.0.1:8000 TPT_TEST_DATABASE_URL=postgresql://tpt_user:tpt_password@localhost:5432/tpt_db \
  python -m pytest tests/test_auth.py tests/test_projects.py tests/test_resources.py tests/test_master_data.py tests/test_generation.py tests/test_hardening.py tests/test_coverage_gaps.py tests/test_anomaly.py tests/test_ai_assist.py tests/test_websocket.py tests/test_material_import.py
```
`pytest` needs `pip install pytest httpx sqlalchemy psycopg2-binary`. For a single test, append `::TestClass::test_name` or use `-k "name"`.

### Frontend
```bash
cd frontend
npm install
npm run dev        # dev server on :5173
npm run build      # production build → frontend/dist
npm run lint
```

### Docker
```bash
docker-compose up --build   # postgres + backend (backend-rs/Dockerfile) + nginx serving frontend/dist
```

### Environment
```bash
cp .env.example .env   # then set SECRET_KEY and DATABASE_URL (see the file for every variable)
```

CI (`.github/workflows/ci.yml`) runs: backend (fmt, clippy -D warnings, unit tests, cargo-deny, start server, contract suite) → frontend (lint + build) → Docker image build.

## Architecture

### Backend (`backend-rs/`)

Actix-web 4 + sqlx 0.9 (Postgres) on tokio. Single binary `tpt-backend`.

- `src/main.rs`: module tree, `register_routes` (the full route table), `HttpServer` setup, CORS, JSON/query error handlers (422 `{detail, status_code}`)
- `src/config.rs`: env parsing (`Config::from_env`), AI provider config
- `src/db.rs`: pool, plus `sqlx::migrate!("./migrations")` run at startup
- `src/error.rs`: `ApiError` (serialises to `{"detail", "status_code"}`); handlers return `ApiResult<T>`
- `src/auth.rs`: JWT HS256 (`jsonwebtoken`), bcrypt password hashing, `AuthUser` extractor (protected handlers take `user: AuthUser`)
- `src/state.rs`: `AppState` (pool, config, WebSocket manager, anomaly engine, AI engine, `RateLimiter`)
- `src/middleware.rs`: security headers, JSON request logging (logs error responses too), trusted-host check
- `src/audit.rs`: `audit::record`, `log_create`, `log_update`, `log_delete`; `AuditContext::from_request`
- `src/ws.rs`: `WsManager`: presence, cursors, typing, document locks (in-process, not shared across instances)
- `src/upload.rs`: size-capped multipart reader, extension/MIME/content checks, timestamp parsing
- `src/report.rs`: report document generation
- `src/seed.rs`: demo data for `tpt-backend seed-demo` (port of the original Python seed, now removed)
- `src/dto.rs`: request bodies, `*Row` structs (`sqlx::FromRow`) and the `*_json` response builders. Add new shapes here.
- `src/routes/*.rs`: handlers per resource: auth, projects, materials, tasks (tasks + estimates), procurement, designs, reports, digital_twin, activity, comments (comments + notifications), attachments, engines (compliance, anomaly, assistant, carbon, design generation), ws, common (shared fetch helpers), parties (clients and suppliers, one implementation), team (`GET /api/users`, owner-only role changes), project_templates (templates, `POST /api/projects/from-template`, `save-as-template`)
- `src/template_catalogue.rs`: the built-in project templates, upserted by slug on every start (`ensure_system_templates`)
- `src/engines/*.rs`: compliance (AS/NZS rules), anomaly (rolling baselines), assistant (rule-based Q&A, optional LLM), ai (provider proxy), materials (catalogue, carbon factors), generator (preliminary sizing of a retaining wall, strip foundation, box culvert, road cross-section, stormwater pipeline and detention pond: builds the geometry once, takes quantities from it, prices them from the catalogue, runs a simplified stability, bearing, sizing or storage check, then `compliance::check`). Add a design type by adding a `*_alternatives` function, a `templates()` entry and a `generate` arm there, plus its rules in `compliance.rs` (and a `design_types` entry in `routes/engines.rs`)

**Middleware order** (outermost first): CORS → trusted host (`ALLOWED_HOSTS`) → gzip → security headers → request logging → handler.

**SQL rule**: every query is a literal, or is built only from the module-level `*_COLUMNS` constants and wrapped in `AssertSqlSafe(...)`. sqlx 0.9 rejects other dynamic strings at compile time. Never interpolate request data into SQL; bind it.

**Request transactions** (`src/tx.rs`, `middleware::transaction`): every API request runs in one transaction, as Python's `TransactionMiddleware` did. The response status decides: below 400 commits, otherwise rolls back (handler errors and panics too). Handlers take a `db: Db` argument and run each statement as `&mut **db.conn().await`. The guard is a temporary, so never hold two at once: a second `conn()` while one is alive waits forever. Keep each `db.conn()` in its own statement. `/health` and `/api/ws/*` do not get a transaction. The WebSocket holds its own pool connection, because a socket can stay open for hours.

**After-commit work**: broadcasts and live pushes go through `db.on_commit(move || ...)`. They run only if the request commits, so clients never hear about a rolled-back row.

**Rate limiting**: `RateLimiter::check(key, limit)` in `state.rs`, applied per route in `routes/auth.rs` (login 10/min, register 5/min). Bypassed when `TESTING=true`. Add a check to new sensitive endpoints.

**Licence policy**: no dependency that is Apache-2.0 only. `backend-rs/deny.toml` enforces it. Rejected: axum/tower, reqwest, actix-multipart, governor, ring, openssl/native-tls. Run `cargo deny check licenses` before adding a dependency.

### Database & Migrations

`backend-rs/migrations/` holds the sqlx migrations. `0001_initial.sql` is the baseline schema, written to be idempotent (`IF NOT EXISTS`). Migrations run automatically on server start. Add a new migration as `migrations/NNNN_description.sql`, and never edit an applied one.

The schema uses UUID primary keys (`BIGSERIAL` for comments, mentions, audit logs and readings) and no PostGIS. Latitude and longitude are plain `FLOAT` columns.

Key relationships:
- `users` → `organisations` (many-to-one)
- `projects` → `organisations`, `users` (created_by)
- `project_versions`: JSONB snapshot written on every project update
- `project_comments` → `user_mentions` + `notifications` when `@[name](uuid)` mentions are parsed
- `audit_logs`: append-only, written through `audit.rs`
- `sensor_definitions` → `sensor_readings` (digital twin)

### Frontend (`frontend/src/`)

**Routing**: React Router v7. `App.tsx` defines all routes. Protected routes wrap in `ProtectedRoute`, which reads `useAuthStore(state => state.isAuthenticated)`.

**Auth flow**: `AppProviders.tsx` calls `checkAuth()` on mount (checks the localStorage token), then `fetchCurrentUser()` to validate it. Until that resolves, a full-screen loading spinner is shown. On a 401 from any API call, the Axios response interceptor clears the token and redirects to `/login`.

**State**: single Zustand store at `store/authStore.ts` for auth. Feature data is fetched via TanStack Query (staleTime 5 min, retry 1, no refetch-on-focus). The query hooks live in `src/hooks/` (`useProjects`, `useMaterials`, `useParties`, `useTeam`, `useProjectTemplates`). Older pages still use `useState` and `useEffect`.

**API client** (`lib/api.ts`): `ApiClient` singleton wraps Axios. Base URL from the `VITE_API_URL` env var, or `http://localhost:8000`. A request interceptor injects `Authorization: Bearer {token}`. Paginated responses include the `X-Total-Count` header. Login uses `application/x-www-form-urlencoded` (OAuth2 form) with fields `username` and `password`.

**Key UI subsystems**:
- Generated designs: `components/design/` (`DrawingView` SVG section and plan, `ModelView` Three.js model, `DesignViewer` tabs, `SavedDesigns` for the Drawings and 3D screens). Geometry comes from the backend; the frontend only draws it
- Drawing board: Fabric.js v7 sketch canvas (`components/DrawingBoard.tsx`), not mounted in any route
- Not mounted and not working yet: `Viewer3D.tsx` and `SceneViewer3D.tsx` (empty scenes), `DxfImporter.tsx` (counts entities). There is no IFC import
- Pickers: `components/ui/Combobox.tsx` (searchable, keyboard and ARIA) and `components/pickers/` (`ProjectPicker`, `ClientPicker`, `SupplierPicker`, `MaterialPicker`, `AssigneePicker`). Use them instead of a plain `<select>` for any record. The client and supplier pickers offer "+ New" inline
- Formatting: use only the helpers in `lib/utils.ts` (`formatDate` dd/mm/yyyy, `formatCurrency` NZD, `formatNumber`, `formatPercent`, `formatTime`). Do not call `toLocaleString` or build `$` strings by hand
- Charts: Recharts (`components/DashboardCharts.tsx`)
- CAD import: `dxf-parser` for DXF, web-ifc-three for IFC
- Keyboard shortcuts: `providers/KeyboardShortcuts.tsx`: Ctrl+1–7 nav, Ctrl+K search, Shift+? help modal
- i18n: i18next configured in `lib/i18n.ts` with an English namespace only. Wired, but not yet called from components

### Testing

- **Contract suite** (`tests/`): pytest + httpx against a live backend and a real Postgres. `tests/conftest.py` truncates the database before each test and fails fast if `TPT_TEST_BASE_URL` or `TPT_TEST_DATABASE_URL` is unset. Covers auth, projects, resources (materials, tasks, estimates, purchase orders, BOMs, designs, reports), master data (clients, suppliers, team, search, the foreign-key links, the 0002 backfill, project templates) and design generation. The DATABASE URL driver may need `postgresql+psycopg2://` with newer SQLAlchemy.
- **Unit tests**: `cargo test` (in-module tests for upload checks, timestamps and middleware helpers).
- **Load tests**: `tests/load_testing/` (Locust; logs in at `/auth/login`).
- **E2E**: Playwright is not written yet.

Standard test user: `test@tpt.local` / `TestPassword123!`. The tests register their own users with fixed emails, and the database is reset before each test.

## Key Conventions

- **Organisation isolation**: every list endpoint filters by the caller's `organisation_id` (`IS NOT DISTINCT FROM` for nullable orgs). Never return cross-org data. Fetch single rows through the org-scoped helpers in `routes/common.rs`, and return 404 for foreign ids.
- **Soft deletes**: projects and attachments use `is_archived = TRUE`, not hard deletes. Sensors, readings and designs are hard-deleted, as in the original Python backend.
- **Project versioning**: always write a `project_versions` row (JSONB snapshot) when a project is updated.
- **Roles**: stored as text in `users.role`: OWNER, ENGINEER, SURVEYOR, PROJECT_MANAGER, DRAFTSMAN, CONTRACTOR, SUPPLIER, VIEWER. The creator of a new organisation is OWNER.
- **Pagination**: list endpoints take `skip` and `limit` (default 50, with a per-endpoint max) and return `X-Total-Count` (`projects::total_header`).
- **Errors**: return `ApiError` variants. Validation failures are 422, missing or foreign resources 404, bad auth 401, forbidden 403.
- **Audit and broadcast**: write the audit row with `audit::log_*` inside the request transaction. Register the broadcast with `db.on_commit` so it fires only after the commit.
- **Route order**: literal segments (for example `/api/materials/prices/live`) must be registered before their `{id}` siblings.
- **Response shapes are the contract**: the frontend depends on field names and types. Change a `*_json` builder only with the frontend and the contract suite in mind.
